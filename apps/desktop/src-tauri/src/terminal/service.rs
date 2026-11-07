//! 开发服务器（票 65；票 10 长期服务、票 08／25 本机例外）：终端会话声明一个 loopback 端口，宿主核对它的实例是否
//! 就绪。
//!
//! - 本机例外只放行这一个端口的 listen 与入站（方向），随实例的 Seatbelt profile 固定、随实例结束失效（期限），
//!   记在该实例的有效授权里（归属）。端口此刻已有进程在 loopback 上接受连接时不启动，不终止或接管那个进程；
//!   换端口要以新端口重新启动，新端口才有例外。
//! - 就绪不凭端口上有人监听：监听要属于这个实例的会话里的进程、在 loopback 地址上，宿主再经该地址得到 HTTP
//!   应答。Seatbelt 不能区分 loopback 与通配地址，监听在其他网络接口上由这里核对出来，不算就绪。
//! - 核对期限内未就绪为启动中；之后、或就绪后核对不再成立时为未确认，并继续核对；监听越出例外立即为未确认。
//!   就绪之后只核对监听归属，不再发 HTTP 请求。首次就绪的实际地址记入核心库。

use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use durio_platform::Platform;
use durio_protocol::terminal::{
    ServiceState, TerminalChanged, TerminalInstanceView, TerminalState,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::watch;

use crate::buffers::Notify;
use crate::run_manager::UiEvent;
use crate::shared::unpoisoned;
use crate::store::CoreStore;

/// 核对的间隔与就绪的期限：期限内没核对到就绪为启动中，之后为未确认。
#[cfg(not(test))]
pub(super) const PROBE_INTERVAL: Duration = Duration::from_millis(500);
#[cfg(not(test))]
const READY_DEADLINE: Duration = Duration::from_secs(60);
#[cfg(test)]
pub(super) const PROBE_INTERVAL: Duration = Duration::from_millis(50);
/// 测试里比实际短，但留出负载下拉起监督器与合成服务的余量（Run 的 `dev_server` 等到此刻才说未确认）。
#[cfg(test)]
const READY_DEADLINE: Duration = Duration::from_secs(3);
/// 一次连接或 HTTP 应答最多等这么久。
const ANSWER_WAIT: Duration = Duration::from_secs(2);

/// 运行中实例此刻的核对结论（只在宿主内存里）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Check {
    Checking,
    Ready(SocketAddr),
    Unconfirmed(String),
}

pub(super) type Checks = Arc<Mutex<std::collections::HashMap<String, Check>>>;

/// 端口此刻已有进程在 loopback（v4 或 v6）上接受连接。
pub(super) async fn port_taken(port: u16) -> bool {
    for ip in [Ipv4Addr::LOCALHOST.into(), Ipv6Addr::LOCALHOST.into()] {
        let address = SocketAddr::new(ip, port);
        if let Ok(Ok(_)) = tokio::time::timeout(ANSWER_WAIT, TcpStream::connect(address)).await {
            return true;
        }
    }
    false
}

pub(super) fn occupied(port: u16) -> String {
    format!(
        "端口 {port} 已被其他进程占用：未启动，也不会终止或接管那个进程；改用其他端口要以新端口重新启动"
    )
}

/// 宿主在外部浏览器打开的地址。
pub(super) fn url(address: SocketAddr) -> String {
    format!("http://{address}/")
}

/// 服务状态：实例的实际结局优先；运行中按核对结论。
pub(super) fn state(
    instance: &TerminalInstanceView,
    ready_address: Option<&str>,
    check: Option<&Check>,
) -> ServiceState {
    match &instance.state {
        TerminalState::Starting => ServiceState::Starting,
        TerminalState::Running => running(check),
        TerminalState::Exited { .. } if ready_address.is_some() => ServiceState::Exited,
        TerminalState::Exited { .. } => ServiceState::Failed {
            detail: "就绪之前已退出".into(),
        },
        TerminalState::StartFailed { detail } => ServiceState::Failed {
            detail: detail.clone(),
        },
        TerminalState::Lost { detail } => ServiceState::Unconfirmed {
            detail: detail.clone(),
        },
    }
}

fn running(check: Option<&Check>) -> ServiceState {
    match check {
        Some(Check::Ready(address)) => ServiceState::Ready { url: url(*address) },
        Some(Check::Unconfirmed(detail)) => ServiceState::Unconfirmed {
            detail: detail.clone(),
        },
        Some(Check::Checking) | None => ServiceState::Starting,
    }
}

/// 一个运行中实例的就绪核对：按间隔核对，直到实例结束。
pub(super) struct Watch {
    pub store: Arc<Mutex<CoreStore>>,
    pub checks: Checks,
    pub notify: Notify,
    pub session_id: String,
    pub instance_id: String,
    pub port: u16,
    /// 实例的组长；它开的会话就是实例的全部进程。
    pub leader: u32,
    pub ended: watch::Receiver<bool>,
    #[cfg(test)]
    pub exit_probe: Option<Arc<crate::test_support::ExitTaskState>>,
}

impl Watch {
    pub(super) async fn run(mut self) {
        let platform = durio_platform::current();
        let since = Instant::now();
        let mut ready = false;
        loop {
            let found = probe(&platform, self.leader, self.port, ready).await;
            let check = conclude(found, ready, since.elapsed() >= READY_DEADLINE);
            if let Check::Ready(address) = check
                && !ready
            {
                ready = true;
                self.record(address);
            }
            self.publish(check);
            let ended = self.ended.wait_for(|ended| *ended);
            if tokio::time::timeout(PROBE_INTERVAL, ended).await.is_ok() {
                break;
            }
        }
        #[cfg(test)]
        if let Some(probe) = self.exit_probe {
            probe.before_return().await;
        }
        unpoisoned(&self.checks).remove(&self.instance_id);
    }

    fn record(&self, address: SocketAddr) {
        let recorded = CoreStore::lock(&self.store).and_then(|mut s| {
            s.set_service_ready(&self.instance_id, &address.to_string())
                .map_err(|e| e.to_string())
        });
        if let Err(e) = recorded {
            eprintln!(
                "[durio] 开发服务器实例 {} 的就绪地址没能记下：{e}",
                self.instance_id
            );
        }
    }

    /// 结论变了才通知界面。
    fn publish(&self, check: Check) {
        let previous = unpoisoned(&self.checks).insert(self.instance_id.clone(), check.clone());
        if previous != Some(check) {
            (self.notify)(UiEvent::TerminalChanged(TerminalChanged {
                session_id: self.session_id.clone(),
            }));
        }
    }
}

/// 核对不成立：缺了哪一项。`beyond`：监听已越出本机例外，不是还没起来。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct NotReady {
    pub detail: String,
    pub beyond: bool,
}

impl NotReady {
    fn missing(detail: String) -> Self {
        Self {
            detail,
            beyond: false,
        }
    }
}

/// 一次核对的结论：`ready`——之前已就绪过；`overdue`——已过核对期限。
pub(super) fn conclude(found: Result<SocketAddr, NotReady>, ready: bool, overdue: bool) -> Check {
    match found {
        Ok(address) => Check::Ready(address),
        Err(not) if not.beyond || ready || overdue => Check::Unconfirmed(not.detail),
        Err(_) => Check::Checking,
    }
}

/// 本实例在 `port` 上的 loopback 监听，且经它得到了 HTTP 应答；否则为缺了哪一项。已就绪过（`answered`）
/// 之后只核对监听仍属于本实例，不再向服务发请求。
async fn probe(
    platform: &impl Platform,
    leader: u32,
    port: u16,
    answered: bool,
) -> Result<SocketAddr, NotReady> {
    let address = owned(platform, leader, port)?;
    if !answered {
        answers(address).await.map_err(NotReady::missing)?;
    }
    Ok(address)
}

/// 本实例会话里的进程在 `port` 上的监听地址（同时有 v4 与 v6 时取 v4）。监听在 loopback 之外不算。
pub(super) fn owned(
    platform: &impl Platform,
    leader: u32,
    port: u16,
) -> Result<SocketAddr, NotReady> {
    let unseen = |e: std::io::Error| NotReady::missing(format!("无法查看本实例进程的监听：{e}"));
    let mut addresses = Vec::new();
    for pid in platform.session_members(leader).map_err(unseen)? {
        let listening = platform.listening_sockets(pid).map_err(unseen)?;
        addresses.extend(listening.into_iter().filter(|a| a.port() == port));
    }
    if let Some(open) = addresses.iter().find(|a| !a.ip().is_loopback()) {
        return Err(NotReady {
            detail: format!(
                "本实例在 {open} 上监听，超出本机例外（对其他网络接口开放）；请让它只监听 127.0.0.1 或 localhost"
            ),
            beyond: true,
        });
    }
    addresses
        .into_iter()
        .min_by_key(SocketAddr::is_ipv6)
        .ok_or_else(|| NotReady::missing(format!("本实例的进程没有在端口 {port} 上监听")))
}

/// 经 `address` 发一个 HTTP 请求，应答以 `HTTP/` 开头。
async fn answers(address: SocketAddr) -> Result<(), String> {
    let exchange = async {
        let mut stream = TcpStream::connect(address).await.ok()?;
        let request = format!("GET / HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n");
        stream.write_all(request.as_bytes()).await.ok()?;
        let mut head = [0u8; 5];
        stream.read_exact(&mut head).await.ok()?;
        (&head == b"HTTP/").then_some(())
    };
    tokio::time::timeout(ANSWER_WAIT, exchange)
        .await
        .ok()
        .flatten()
        .ok_or_else(|| format!("{address} 上的监听没有给出 HTTP 应答"))
}
