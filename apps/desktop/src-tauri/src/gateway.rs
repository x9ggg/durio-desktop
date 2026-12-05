//! 宿主拉起并监督每应用实例一个的长驻 Gateway（票 21 启动序列 ④、控制通道）。
//!
//! 一次拉起＝一个控制 socket、一个一次性 token、一个控制连接。握手结果、之后的断开都由这里观测，
//! 经 `watch` 通道发布；本模块是 [`GatewayStatusUpdate`] 的唯一写入者。
//! 握手成功后，宿主经 [`GatewayLink`] 发帧，Gateway 的帧经 [`Gateway::take_frames`] 交给宿主。
//! 控制连接存续期间，同一 socket 只再接受工具输出的读取短连接（票 21 补充）：首帧必须是本实例的
//! [`GatewayFrame::ReadToolOutput`]，经 [`Gateway::take_tool_reads`] 交给宿主核对与应答；再次握手一律拒绝。

use std::collections::VecDeque;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use durio_platform::{
    ExitCause, GroupStop, Leader, Platform, ProcessIdentity, StopPlan, confirm_owned_group,
    stop_group,
};
use durio_protocol::app::{GatewayFailure, GatewayStartup, GatewayStatus, GatewayStatusUpdate};
use durio_protocol::control::{
    Capabilities, ENV_INSTANCE, ENV_SOCKET, ENV_TOKEN, GatewayFrame, HostFrame, RejectReason,
    ToolOutputHeader,
};
use durio_protocol::{PROTOCOL_VERSION, frame_line};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{UnixListener, UnixStream};
use tokio::process::{Child, ChildStderr, ChildStdout};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;

use crate::data_area::AppDataArea;
use crate::diagnostics::RollingLog;
use crate::execution_gate::{
    EpochSnapshot, ExecutionGate, HEARTBEAT_INTERVAL, HEARTBEAT_MAX_MISSED, PowerPhase,
};
use crate::redact::Redactor;
use crate::shared::{now_millis, unpoisoned};

/// 普通数据／派发帧通道容量（票 175：有界背压，避免无界内存堆积并防止饿死高优控制帧）。
const NORMAL_OUTGOING_CAPACITY: usize = 1024;

/// Gateway 心跳、观测门禁与宿主核对策略配置（票 175）；默认采用单源常量，测试可注入短心跳周期。
#[derive(Clone)]
pub struct GatewayOptions {
    pub execution_gate: Arc<ExecutionGate>,
    pub heartbeat_interval: Duration,
    pub heartbeat_max_missed: u32,
    /// `true`（`RunManager` 接管帧流时）：失联观测态或唤醒核对态须经宿主核对 `run_event_high_water` 后调用
    /// [`GatewayLink::confirm_reconciled`] 才恢复 `Connected`；`false`（独立 `Gateway` 测例）收到当前代次 `Pong` 即恢复。
    pub require_host_reconcile: bool,
}

impl Default for GatewayOptions {
    fn default() -> Self {
        Self {
            execution_gate: Arc::new(ExecutionGate::new()),
            heartbeat_interval: HEARTBEAT_INTERVAL,
            heartbeat_max_missed: HEARTBEAT_MAX_MISSED,
            require_host_reconcile: false,
        }
    }
}

const STARTUP_RETRY_DELAYS: &[Duration] = &[
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
];

pub struct GatewayLaunch {
    /// 控制 socket 与日志所在的应用数据区；Gateway 存活期间一直持有它的独占权。
    pub area: Arc<AppDataArea>,
    pub program: PathBuf,
    pub args: Vec<OsString>,
    pub entrypoint: Option<PathBuf>,
    pub handshake_timeout: Duration,
    /// 首次握手前的重试间隔，与运行中崩溃预算分别计算（票 74-A）。
    pub startup_delays: &'static [Duration],
    /// 连接之后崩溃时的重启规则；None 时不重启（断开即止）。
    pub restart: Option<RestartPolicy>,
}

/// Gateway 运行中崩溃后的重启规则（票 21 启动序列 ④：退避 1、2、4、8 s，5 分钟内第 6 次崩溃停止重启并降级）。
/// 只用于曾成功握手的 Gateway。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestartPolicy {
    /// 窗口内第 n 次崩溃后等待 `delays[n - 1]`；超出的沿用最后一个。
    pub delays: Vec<Duration>,
    /// 只数这段时间内的崩溃。
    pub window: Duration,
    /// 窗口内第几次崩溃时停止重启。
    pub limit: usize,
}

impl RestartPolicy {
    /// 部署决议的默认值（票 21）。
    pub fn deployment() -> Self {
        Self {
            delays: [1, 2, 4, 8].map(Duration::from_secs).to_vec(),
            window: Duration::from_secs(5 * 60),
            limit: 6,
        }
    }

    /// 记下 `now` 的一次崩溃：返回这是窗口内第几次及重启前的等待；达到上限时为 None（不再重启）。
    fn after_crash(
        &self,
        crashes: &mut std::collections::VecDeque<std::time::Instant>,
        now: std::time::Instant,
    ) -> Option<(u32, Duration)> {
        while crashes
            .front()
            .is_some_and(|&at| now.duration_since(at) >= self.window)
        {
            crashes.pop_front();
        }
        crashes.push_back(now);
        let count = crashes.len();
        if count >= self.limit {
            return None;
        }
        let delay = self.delays[(count - 1).min(self.delays.len() - 1)];
        Some((count as u32, delay))
    }
}

impl GatewayLaunch {
    /// 开发拓扑（票 21）：`sidecars/` 里钉住的 Node 直接运行 Gateway 源码（Node 原生类型剥离）。
    pub fn development(area: Arc<AppDataArea>) -> Self {
        let desktop = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("src-tauri 位于 apps/desktop 下");
        let repo = desktop.join("../..");
        Self::script(
            area,
            durio_platform::current().node_executable(&desktop.join("sidecars")),
            repo.join("packages/gateway/src/main.ts"),
        )
    }

    pub fn application(area: Arc<AppDataArea>, executable: &Path) -> Self {
        let Some(contents) = bundle_contents(executable) else {
            return Self::development(area);
        };
        Self::script(
            area,
            contents.join("Helpers/node"),
            contents.join("Resources/durio/gateway/dist/main.mjs"),
        )
    }

    fn script(area: Arc<AppDataArea>, program: PathBuf, entrypoint: PathBuf) -> Self {
        Self {
            area,
            program,
            args: vec![entrypoint.clone().into()],
            entrypoint: Some(entrypoint),
            handshake_timeout: Duration::from_secs(5),
            startup_delays: STARTUP_RETRY_DELAYS,
            restart: Some(RestartPolicy::deployment()),
        }
    }
}

fn bundle_contents(executable: &Path) -> Option<&Path> {
    let macos = executable.parent().filter(|path| path.ends_with("MacOS"))?;
    let contents = macos.parent().filter(|path| path.ends_with("Contents"))?;
    contents
        .parent()?
        .extension()?
        .to_str()?
        .eq_ignore_ascii_case("app")
        .then_some(contents)
}

pub struct Gateway {
    status: watch::Receiver<GatewayStatusUpdate>,
    startup: watch::Receiver<Option<GatewayStartup>>,
    link: GatewayLink,
    frames: std::sync::Mutex<Option<mpsc::UnboundedReceiver<GatewayFrame>>>,
    tool_reads: std::sync::Mutex<Option<mpsc::UnboundedReceiver<ToolOutputRead>>>,
    shutdown: oneshot::Sender<()>,
    task: JoinHandle<GatewayShutdown>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct GatewayShutdown {
    pub outcomes: Vec<GatewayExit>,
    pub problems: Vec<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct GatewayExit {
    pub pid: u32,
    pub collection: Collected,
    pub log: Result<(), String>,
}

impl GatewayShutdown {
    pub fn problems(&self) -> Vec<String> {
        let mut problems = self.problems.clone();
        for outcome in &self.outcomes {
            if !matches!(
                outcome.collection,
                Collected::OnTerminate | Collected::AfterKill
            ) {
                problems.push(format!(
                    "Gateway 进程组 {} 收束未确认：{:?}",
                    outcome.pid, outcome.collection
                ));
            }
            if let Err(error) = &outcome.log {
                problems.push(error.clone());
            }
        }
        problems
    }
}

/// 普通通道出站帧：携带入队时的代次，写出前由 writer 核对是否过时（票 175）。
struct NormalOutbound {
    frame: HostFrame,
    enforce_epoch: bool,
    disconnect_epoch: u64,
    power_epoch: u64,
}

/// 活控制连接对应的 Gateway 实例元信息（用于观测态与 `Connected` 之间无损切换）。
#[derive(Clone)]
struct LiveGatewayInfo {
    gateway_instance_id: String,
    pid: u32,
    protocol_version: u32,
    node_version: String,
    capabilities: Capabilities,
}

impl LiveGatewayInfo {
    fn from_connected(status: &GatewayStatus) -> Option<Self> {
        let GatewayStatus::Connected {
            gateway_instance_id,
            pid,
            protocol_version,
            node_version,
            capabilities,
        } = status
        else {
            return None;
        };
        Some(Self {
            gateway_instance_id: gateway_instance_id.clone(),
            pid: *pid,
            protocol_version: *protocol_version,
            node_version: node_version.clone(),
            capabilities: capabilities.clone(),
        })
    }

    fn status_for(&self, snap: &EpochSnapshot, missed_heartbeats: u32) -> GatewayStatus {
        match snap.power_phase {
            PowerPhase::Sleeping => GatewayStatus::Sleeping {
                gateway_instance_id: self.gateway_instance_id.clone(),
                pid: self.pid,
                protocol_version: self.protocol_version,
                node_version: self.node_version.clone(),
                capabilities: self.capabilities.clone(),
                power_epoch: snap.power_epoch,
            },
            PowerPhase::Rechecking => GatewayStatus::Rechecking {
                gateway_instance_id: self.gateway_instance_id.clone(),
                pid: self.pid,
                protocol_version: self.protocol_version,
                node_version: self.node_version.clone(),
                capabilities: self.capabilities.clone(),
                power_epoch: snap.power_epoch,
                connection_epoch: snap.connection_epoch,
                detail: snap
                    .detail
                    .clone()
                    .unwrap_or_else(|| "唤醒核对中，正在核验连接、进程与授权".into()),
            },
            PowerPhase::Awake if !snap.gateway_healthy => GatewayStatus::ObservingDisconnected {
                gateway_instance_id: self.gateway_instance_id.clone(),
                pid: self.pid,
                protocol_version: self.protocol_version,
                node_version: self.node_version.clone(),
                capabilities: self.capabilities.clone(),
                connection_epoch: snap.connection_epoch,
                missed_heartbeats,
                detail: snap
                    .detail
                    .clone()
                    .unwrap_or_else(|| "Gateway 连续心跳未应答，进入失联观测态".into()),
            },
            PowerPhase::Awake => GatewayStatus::Connected {
                gateway_instance_id: self.gateway_instance_id.clone(),
                pid: self.pid,
                protocol_version: self.protocol_version,
                node_version: self.node_version.clone(),
                capabilities: self.capabilities.clone(),
            },
        }
    }
}

/// 判断状态是否对应仍开启的活控制 socket（非 EOF／退出／失败）。
pub fn is_live_socket(status: &GatewayStatus) -> bool {
    matches!(
        status,
        GatewayStatus::Connected { .. }
            | GatewayStatus::ObservingDisconnected { .. }
            | GatewayStatus::Sleeping { .. }
            | GatewayStatus::Rechecking { .. }
    )
}

fn is_high_priority_frame(frame: &HostFrame) -> bool {
    matches!(
        frame,
        HostFrame::Ping { .. }
            | HostFrame::PowerState { .. }
            | HostFrame::PauseRun { .. }
            | HostFrame::AbortRun { .. }
    )
}

fn is_dispatch_frame(frame: &HostFrame) -> bool {
    matches!(
        frame,
        HostFrame::StartRun { .. } | HostFrame::ResumeRun { .. } | HostFrame::FollowUp { .. }
    )
}

/// 向已连接的 Gateway 发帧的句柄（高优控制／心跳通道与有界普通通道分离，票 175）。
#[derive(Clone)]
pub struct GatewayLink {
    high_outgoing: mpsc::UnboundedSender<HostFrame>,
    normal_outgoing: mpsc::Sender<NormalOutbound>,
    status: watch::Receiver<GatewayStatusUpdate>,
    execution_gate: Arc<ExecutionGate>,
    reconcile_acks: mpsc::UnboundedSender<u64>,
    probe_pings: mpsc::UnboundedSender<u64>,
    live_identity: Arc<Mutex<Option<ProcessIdentity>>>,
    #[cfg_attr(not(test), allow(dead_code))]
    dropped_stale: Arc<AtomicU64>,
}

impl GatewayLink {
    /// 按优先级路由发帧：
    /// - 高优控制／心跳帧（`Ping`/`PowerState`/`PauseRun`/`AbortRun`）只要 socket 存活即放行并优先写出；
    /// - 新派发帧（`StartRun`/`ResumeRun`/`FollowUp`）要求连接健康且处于 `Awake`，并携带代次供 writer 二次核对；
    /// - 事件确认与工具回复（`RunEventsAcked`/`ToolExecFinished`）在活 socket 上经普通通道发送。
    pub fn send(&self, frame: HostFrame) -> Result<(), String> {
        let current = self.status.borrow().status.clone();
        if !is_live_socket(&current) {
            return Err("Gateway 未连接".into());
        }
        if is_high_priority_frame(&frame) {
            return self
                .high_outgoing
                .send(frame)
                .map_err(|_| "Gateway 控制通道已关闭".into());
        }
        let enforce_epoch = is_dispatch_frame(&frame);
        let snap = self.execution_gate.snapshot();
        if enforce_epoch
            && (!snap.can_dispatch() || !matches!(current, GatewayStatus::Connected { .. }))
        {
            return Err(snap
                .blocking_reason()
                .unwrap_or_else(|| "Gateway 当前处于失联观测或休眠核对态，暂停派发".into()));
        }
        self.normal_outgoing
            .try_send(NormalOutbound {
                frame,
                enforce_epoch,
                disconnect_epoch: snap.disconnect_epoch,
                power_epoch: snap.power_epoch,
            })
            .map_err(|err| match err {
                mpsc::error::TrySendError::Full(_) => {
                    "Gateway 普通通道写背压已满，请稍后重试".into()
                }
                mpsc::error::TrySendError::Closed(_) => "Gateway 控制通道已关闭".into(),
            })
    }

    pub fn status(&self) -> watch::Receiver<GatewayStatusUpdate> {
        self.status.clone()
    }

    pub fn execution_gate(&self) -> &Arc<ExecutionGate> {
        &self.execution_gate
    }

    /// 宿主核对 `run_event_high_water` 通过后，按匹配 `connection_epoch` 解除失联观测态。
    pub fn confirm_reconciled(&self, connection_epoch: u64) {
        let _ = self.execution_gate.on_gateway_reconciled(connection_epoch);
        let _ = self.reconcile_acks.send(connection_epoch);
    }

    /// 请求立即在当前 `connection_epoch` 下向 Gateway 发送一次高优 `Ping`（用于唤醒核对）。
    pub fn request_probe_ping(&self, connection_epoch: u64) {
        let _ = self.probe_pings.send(connection_epoch);
    }

    /// 当前活 Gateway 进程的 OS 身份 `(pid, started_micros)`；未连接时为 None。
    pub fn live_process_identity(&self) -> Option<ProcessIdentity> {
        *unpoisoned(&self.live_identity)
    }

    /// 因旧代次被 writer 拦截丢弃的派发帧计数（供自动化测试核对）。
    #[cfg(test)]
    pub fn dropped_stale_count(&self) -> u64 {
        self.dropped_stale.load(Ordering::SeqCst)
    }

    /// 测试接缝：绕过入口拦截直接把携带指定代次的派发帧排入普通发送队列，验证 writer 侧旧代次拒发。
    #[cfg(test)]
    pub fn enqueue_stale_dispatch_for_test(
        &self,
        frame: HostFrame,
        disconnect_epoch: u64,
        power_epoch: u64,
    ) -> Result<(), String> {
        self.normal_outgoing
            .try_send(NormalOutbound {
                frame,
                enforce_epoch: true,
                disconnect_epoch,
                power_epoch,
            })
            .map_err(|e| format!("无法排入测试派发帧：{e}"))
    }
}

impl Gateway {
    /// 在当前 Tokio 运行时上拉起 Gateway 并开始监督（默认单源心跳常量）。
    #[cfg(test)]
    pub fn start(launch: GatewayLaunch) -> Self {
        Self::start_with_options(launch, GatewayOptions::default())
    }

    /// 使用指定的执行门禁、心跳周期与核对策略拉起 Gateway（票 175）。
    pub fn start_with_options(launch: GatewayLaunch, options: GatewayOptions) -> Self {
        let (status_tx, status) = watch::channel(GatewayStatusUpdate {
            revision: 0,
            status: GatewayStatus::Starting,
        });
        let (shutdown, shutdown_rx) = oneshot::channel();
        let (startup_tx, startup) = watch::channel(None);
        let (high_tx, high_rx) = mpsc::unbounded_channel();
        let (normal_tx, normal_rx) = mpsc::channel(NORMAL_OUTGOING_CAPACITY);
        let (frames_tx, frames) = mpsc::unbounded_channel();
        let (reads_tx, tool_reads) = mpsc::unbounded_channel();
        let (reconcile_tx, reconcile_rx) = mpsc::unbounded_channel();
        let (probe_tx, probe_rx) = mpsc::unbounded_channel();
        let live_identity = Arc::new(Mutex::new(None));
        let dropped_stale = Arc::new(AtomicU64::new(0));
        let link = GatewayLink {
            high_outgoing: high_tx,
            normal_outgoing: normal_tx,
            status: status.clone(),
            execution_gate: options.execution_gate.clone(),
            reconcile_acks: reconcile_tx,
            probe_pings: probe_tx,
            live_identity: live_identity.clone(),
            dropped_stale: dropped_stale.clone(),
        };
        let channel = Channel {
            outbound: Some(OutboundReceivers {
                high: high_rx,
                normal: normal_rx,
            }),
            frames: frames_tx,
            tool_reads: reads_tx,
            reconcile_acks: reconcile_rx,
            probe_pings: probe_rx,
            live_identity,
            dropped_stale,
        };
        let task = tokio::spawn(supervise(
            launch,
            options,
            status_tx,
            startup_tx,
            shutdown_rx,
            channel,
        ));
        Self {
            status,
            startup,
            link,
            frames: std::sync::Mutex::new(Some(frames)),
            tool_reads: std::sync::Mutex::new(Some(tool_reads)),
            shutdown,
            task,
        }
    }

    pub fn status(&self) -> watch::Receiver<GatewayStatusUpdate> {
        self.status.clone()
    }

    /// 第一次握手成功或启动预算用尽时的结论。运行中断开不会覆盖它。
    pub async fn startup(&self) -> GatewayStartup {
        let mut report = self.startup.clone();
        let settled = report.wait_for(Option::is_some).await;
        settled
            .ok()
            .and_then(|value| value.clone())
            .unwrap_or_else(|| GatewayStartup::Failed {
                attempts: 0,
                failure: GatewayFailure::ControlChannel {
                    detail: "Gateway 监控任务未交回启动结果".into(),
                },
            })
    }

    pub fn link(&self) -> GatewayLink {
        self.link.clone()
    }

    /// Gateway 发给宿主的帧（握手之后）；只能取一次。
    pub fn take_frames(&self) -> Option<mpsc::UnboundedReceiver<GatewayFrame>> {
        self.frames.lock().ok()?.take()
    }

    /// Gateway 在控制连接存续期间打开的工具输出读取请求；只能取一次。
    pub fn take_tool_reads(&self) -> Option<mpsc::UnboundedReceiver<ToolOutputRead>> {
        self.tool_reads.lock().ok()?.take()
    }

    /// 收束本次拉起的 Gateway 进程组；返回时进程组已收束（或已强制终止）。确认整组消失时
    /// stdio 日志也已写完；否则最多再等 1s。
    pub async fn shutdown(self) -> GatewayShutdown {
        let _ = self.shutdown.send(());
        self.task.await.unwrap_or_else(|error| GatewayShutdown {
            outcomes: Vec::new(),
            problems: vec![format!("Gateway 收束任务没有完成：{error}")],
        })
    }
}

struct OutboundReceivers {
    high: mpsc::UnboundedReceiver<HostFrame>,
    normal: mpsc::Receiver<NormalOutbound>,
}

impl OutboundReceivers {
    fn drain(&mut self) {
        while self.high.try_recv().is_ok() {}
        while self.normal.try_recv().is_ok() {}
    }
}

/// 握手后控制通道的两个方向，以及同一 socket 上的读取请求与核对信号。
struct Channel {
    outbound: Option<OutboundReceivers>,
    frames: mpsc::UnboundedSender<GatewayFrame>,
    tool_reads: mpsc::UnboundedSender<ToolOutputRead>,
    reconcile_acks: mpsc::UnboundedReceiver<u64>,
    probe_pings: mpsc::UnboundedReceiver<u64>,
    live_identity: Arc<Mutex<Option<ProcessIdentity>>>,
    #[cfg_attr(not(test), allow(dead_code))]
    dropped_stale: Arc<AtomicU64>,
}

impl Channel {
    fn drain_stale(&mut self) {
        if let Some(outbound) = self.outbound.as_mut() {
            outbound.drain();
        }
        while self.reconcile_acks.try_recv().is_ok() {}
        while self.probe_pings.try_recv().is_ok() {}
    }
}

/// Gateway 打开的一次工具输出读取（协议版本与实例身份已核对），连同该连接。宿主核对归属后以
/// [`answer_tool_read`] 应答。
pub struct ToolOutputRead {
    pub run_id: String,
    pub call_id: String,
    pub blob_id: String,
    pub read_token: String,
    pub stream: UnixStream,
}

async fn supervise(
    launch: GatewayLaunch,
    options: GatewayOptions,
    status: watch::Sender<GatewayStatusUpdate>,
    startup_report: watch::Sender<Option<GatewayStartup>>,
    mut shutdown: oneshot::Receiver<()>,
    mut channel: Channel,
) -> GatewayShutdown {
    let publish = |next: GatewayStatus| {
        eprintln!("[durio] gateway status: {next:?}");
        status.send_modify(|update| {
            update.revision += 1;
            update.status = next;
        });
    };
    let stopped = |report| {
        publish(GatewayStatus::Disconnected {
            detail: "应用已关闭 Gateway 控制面".into(),
        });
        report
    };
    let mut startup = InitialLaunch {
        attempts: 1,
        delays: launch.startup_delays,
        report: startup_report,
    };
    let mut crashes = VecDeque::new();
    let mut report = GatewayShutdown::default();
    loop {
        let outcome_index = report.outcomes.len();
        let ended = launch_once(
            &launch,
            &options,
            &|next| startup.publish(next, &publish),
            &mut shutdown,
            &mut channel,
            &mut report.outcomes,
        )
        .await;
        let next = match ended {
            Ended::Shutdown => return stopped(report),
            Ended::Failed(failure) if startup.pending() => {
                startup.after_failure(failure, report.outcomes.get(outcome_index), &publish)
            }
            Ended::Failed(failure) => restart_delay(
                launch.restart.as_ref(),
                &mut crashes,
                format!("{failure:?}"),
                &publish,
            ),
            Ended::Disconnected(detail) => {
                restart_delay(launch.restart.as_ref(), &mut crashes, detail, &publish)
            }
        };
        let Some(delay) = next else {
            return report;
        };
        tokio::select! {
            () = tokio::time::sleep(delay) => {}
            _ = &mut shutdown => return stopped(report),
        }
        // 发给上一个实例而没写出去的高低优帧与探针均清空，不交给新实例（原执行已随上一个实例结束）。
        channel.drain_stale();
        publish(GatewayStatus::Starting);
    }
}

struct InitialLaunch {
    attempts: u32,
    delays: &'static [Duration],
    report: watch::Sender<Option<GatewayStartup>>,
}

impl InitialLaunch {
    fn pending(&self) -> bool {
        self.report.borrow().is_none()
    }

    fn publish(&self, status: GatewayStatus, publish: &impl Fn(GatewayStatus)) {
        let ready = match &status {
            GatewayStatus::Connected {
                protocol_version,
                node_version,
                ..
            } if self.pending() => Some(GatewayStartup::Connected {
                attempts: self.attempts,
                protocol_version: *protocol_version,
                node_version: node_version.clone(),
            }),
            _ => None,
        };
        publish(status);
        if ready.is_some() {
            self.report.send_replace(ready);
        }
    }

    fn after_failure(
        &mut self,
        mut failure: GatewayFailure,
        exit: Option<&GatewayExit>,
        publish: &impl Fn(GatewayStatus),
    ) -> Option<Duration> {
        if let Some(exit) = exit.filter(|exit| {
            !matches!(
                exit.collection,
                Collected::OnTerminate | Collected::AfterKill
            )
        }) {
            failure = GatewayFailure::ControlChannel {
                detail: format!(
                    "初次握手失败（{failure:?}），Gateway 进程组 {} 尚未确认收束：{:?}",
                    exit.pid, exit.collection
                ),
            };
            publish(GatewayStatus::Failed {
                failure: failure.clone(),
            });
        } else if let Some((&delay, rest)) = self.delays.split_first() {
            self.attempts += 1;
            self.delays = rest;
            return Some(delay);
        }
        self.report.send_replace(Some(GatewayStartup::Failed {
            attempts: self.attempts,
            failure,
        }));
        None
    }
}

fn restart_delay(
    policy: Option<&RestartPolicy>,
    crashes: &mut VecDeque<Instant>,
    detail: String,
    publish: &impl Fn(GatewayStatus),
) -> Option<Duration> {
    let policy = policy?;
    let Some((attempt, delay)) = policy.after_crash(crashes, Instant::now()) else {
        publish(GatewayStatus::Failed {
            failure: GatewayFailure::RestartsExhausted {
                crashes: policy.limit as u32,
                window_minutes: (policy.window.as_secs() / 60) as u32,
                last: detail,
            },
        });
        return None;
    };
    publish(GatewayStatus::Restarting {
        detail,
        attempt,
        delay_ms: delay.as_millis() as u64,
    });
    Some(delay)
}

/// 拉起的进程组：子进程、它的 pid（即组号）与 stdio 日志写入者。
type LogWriter = JoinHandle<Result<(), String>>;
type Spawned = (Child, u32, LogWriter);

/// 一次拉起的准备：确认运行时存在、建控制 socket、铸造本实例的身份、拉起进程组。
fn prepare(
    platform: &impl Platform,
    launch: &GatewayLaunch,
) -> Result<(ControlSocket, ExpectedPeer, Spawned), GatewayFailure> {
    if !launch.program.is_file() {
        return Err(GatewayFailure::RuntimeMissing {
            path: launch.program.display().to_string(),
        });
    }
    if let Some(entrypoint) = &launch.entrypoint
        && !entrypoint.is_file()
    {
        return Err(GatewayFailure::SpawnFailed {
            detail: format!("找不到 Gateway 入口 {}", entrypoint.display()),
        });
    }
    let socket = ControlSocket::bind(platform, &launch.area).map_err(|e| {
        GatewayFailure::ControlChannel {
            detail: e.to_string(),
        }
    })?;
    let peer = ExpectedPeer {
        token: mint_token(),
        instance_id: uuid::Uuid::now_v7().to_string(),
    };
    let spawned =
        spawn(platform, launch, &socket.path, &peer).map_err(|e| GatewayFailure::SpawnFailed {
            detail: e.to_string(),
        })?;
    Ok((socket, peer, spawned))
}

/// 写不进去之后，把连接里余下的帧读完交给宿主：读到结尾、不合协议的帧或 [`EXIT_AFTER_CLOSE`] 内没有新内容为止。
async fn read_rest<R: tokio::io::AsyncBufRead + Unpin>(
    lines: &mut tokio::io::Lines<R>,
    frames: &mpsc::UnboundedSender<GatewayFrame>,
) {
    while let Ok(Ok(Some(line))) = tokio::time::timeout(EXIT_AFTER_CLOSE, lines.next_line()).await {
        match serde_json::from_str::<GatewayFrame>(&line) {
            Ok(GatewayFrame::Hello { .. } | GatewayFrame::ReadToolOutput { .. }) | Err(_) => return,
            Ok(frame) => {
                let _ = frames.send(frame);
            }
        }
    }
}

/// 控制通道关闭之后等进程退出状态的上限（只为写清断开原因，不影响收束）。
const EXIT_AFTER_CLOSE: Duration = Duration::from_millis(300);

/// 一次拉起的结束方式。
enum Ended {
    /// 应用退出要求收束。
    Shutdown,
    /// 没能连上（原因已发布为 Failed）。
    Failed(GatewayFailure),
    /// 连上之后断开（原因已发布为 Disconnected）。
    Disconnected(String),
}

/// 一次拉起：建 socket、拉起、握手、服务控制通道，直到断开、失败或收束要求；返回前收束本次的进程组。
async fn launch_once(
    launch: &GatewayLaunch,
    options: &GatewayOptions,
    publish: &impl Fn(GatewayStatus),
    shutdown: &mut oneshot::Receiver<()>,
    channel: &mut Channel,
    outcomes: &mut Vec<GatewayExit>,
) -> Ended {
    let failed = |failure: GatewayFailure| {
        publish(GatewayStatus::Failed {
            failure: failure.clone(),
        });
        Ended::Failed(failure)
    };
    let platform = durio_platform::current();
    // 启动失败返回时 `socket` 被丢弃，socket 文件随之移除。
    let (socket, peer, (mut child, pid, log)) = match prepare(&platform, launch) {
        Ok(prepared) => prepared,
        Err(failure) => return failed(failure),
    };
    let identity = platform
        .running_process(pid)
        .ok()
        .flatten()
        .map(|p| p.identity);
    let instance_id = peer.instance_id.clone();
    let reader_instance = peer.instance_id.clone();
    let mut collected = None;

    let handshake =
        tokio::time::timeout(launch.handshake_timeout, handshake(&socket.listener, peer));
    let (connection, live_info, mut ended) = tokio::select! {
        result = handshake => {
            let (next, connection) = handshake_outcome(result, launch.handshake_timeout, instance_id, pid);
            let live_info = LiveGatewayInfo::from_connected(&next);
            let ended = match &next {
                GatewayStatus::Failed { failure } => Ended::Failed(failure.clone()),
                _ => Ended::Shutdown,
            };
            if live_info.is_some() {
                *unpoisoned(&channel.live_identity) = identity;
                let snap = options.execution_gate.on_gateway_connected();
                let initial = live_info
                    .as_ref()
                    .map(|info| info.status_for(&snap, 0))
                    .unwrap_or(next);
                publish(initial);
            } else {
                publish(next);
            }
            (connection, live_info, ended)
        }
        exit = observe_child_exit(&platform, pid) => {
            let (collection, exit) = collect_exited_child(&platform, &mut child, pid, exit).await;
            collected = Some(collection);
            let exit = describe_exit(&platform, exit);
            (None, None, failed(GatewayFailure::ExitedBeforeHandshake { exit }))
        }
        _ = &mut *shutdown => (None, None, Ended::Shutdown),
    };

    if let (Some(connection), Some(live_info)) = (connection, live_info) {
        let reads = serve_tool_reads(
            &socket.listener,
            &reader_instance,
            channel.tool_reads.clone(),
        );
        let gone = |detail: String| {
            publish(GatewayStatus::Disconnected {
                detail: detail.clone(),
            });
            Ended::Disconnected(detail)
        };
        let closed = tokio::select! {
            detail = serve_channel(connection, live_info, options, publish, channel) => Some(detail),
            _ = &mut *shutdown => None,
            () = reads => None,
        };
        *unpoisoned(&channel.live_identity) = None;
        ended = match closed {
            // 通道关闭往往是进程退出的结果：稍等它的退出状态，原因写成实际的退出。
            Some(detail) => {
                match tokio::time::timeout(EXIT_AFTER_CLOSE, observe_child_exit(&platform, pid))
                    .await
                {
                    Ok(exit) => {
                        let (collection, exit) =
                            collect_exited_child(&platform, &mut child, pid, exit).await;
                        collected = Some(collection);
                        gone(format!(
                            "Gateway 进程已退出（{}）：{detail}",
                            describe_exit(&platform, exit)
                        ))
                    }
                    Err(_) => gone(detail),
                }
            }
            None => Ended::Shutdown,
        };
    }
    *unpoisoned(&channel.live_identity) = None;
    // 控制连接已结束（或从未建立）：不再接受任何连接，移除 socket 文件。
    drop(socket);

    outcomes.push(finish_collection(&platform, &mut child, pid, log, collected).await);
    ended
}

async fn finish_collection(
    platform: &impl Platform,
    child: &mut Child,
    pid: u32,
    log: LogWriter,
    collected: Option<Collected>,
) -> GatewayExit {
    let collected = match collected {
        Some(collection) => collection,
        None => terminate(platform, child, pid).await,
    };
    eprintln!("[durio] gateway 进程组 {pid} 收束：{collected:?}");
    // 整组已消失时没有成员占着 stdio 管道，日志写入者写完余下的行就会结束，等它写完（耗时只取决于
    // 余下的数据量与负载）；组里可能还有成员时，管道可能一直不关，只等有限时间。
    let log = drain_log(collected, log).await;
    GatewayExit {
        pid,
        collection: collected,
        log,
    }
}

async fn drain_log(collected: Collected, log: LogWriter) -> Result<(), String> {
    let joined = if matches!(collected, Collected::OnTerminate | Collected::AfterKill) {
        log.await
    } else {
        tokio::time::timeout(Duration::from_secs(1), log)
            .await
            .map_err(|_| "子进程组尚未确认，日志在宽限期内未写完".to_owned())?
    };
    joined.map_err(|error| format!("子进程日志写入任务没有完成：{error}"))?
}

/// 拉起 Gateway 进程组，并接上它的 stdio 日志写入者。
fn spawn(
    platform: &impl Platform,
    launch: &GatewayLaunch,
    socket_path: &Path,
    peer: &ExpectedPeer,
) -> std::io::Result<Spawned> {
    // Gateway 不继承宿主环境：宿主环境里可能有模型凭证或其他秘密（票 25 凭证流向）。
    // HOME 位于 `<app_data_dir>/providers.noindex/gateway-home` 并排除 Time Machine，
    // 同时一次性安全清理升级前遗留的旧 `providers/gateway-home`（票 145）。
    let home = launch.area.prepare_gateway_home(platform)?;
    let mut command = tokio::process::Command::new(&launch.program);
    command
        .args(&launch.args)
        .env_clear()
        .env("HOME", home)
        .env(ENV_SOCKET, socket_path)
        .env(ENV_TOKEN, &peer.token)
        .env(ENV_INSTANCE, &peer.instance_id)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    platform.own_process_group(&mut command);
    let mut child = command.spawn()?;
    let pid = child.id().expect("刚拉起的子进程有 pid");
    let log = write_log(
        child.stdout.take().expect("stdout 已设为 piped"),
        child.stderr.take().expect("stderr 已设为 piped"),
        pid,
        launch.area.logs().gateway.clone(),
        peer.token.clone(),
    );
    Ok((child, pid, log))
}

type HandshakeResult =
    Result<Result<(Connection, String, Capabilities), RejectReason>, tokio::time::error::Elapsed>;

/// 握手结果对应的宿主状态；成功时一并交出连接。
fn handshake_outcome(
    result: HandshakeResult,
    timeout: Duration,
    instance_id: String,
    pid: u32,
) -> (GatewayStatus, Option<Connection>) {
    let failed = |failure| (GatewayStatus::Failed { failure }, None);
    match result {
        Ok(Ok((connection, node_version, capabilities))) => (
            GatewayStatus::Connected {
                gateway_instance_id: instance_id,
                pid,
                protocol_version: PROTOCOL_VERSION,
                node_version,
                capabilities,
            },
            Some(connection),
        ),
        Ok(Err(reason)) => failed(GatewayFailure::Rejected { reason }),
        Err(_) => failed(GatewayFailure::HandshakeTimeout {
            seconds: u32::try_from(timeout.as_secs()).unwrap_or(u32::MAX),
        }),
    }
}

/// 首帧上限；超过即视为畸形 Hello。
const MAX_HELLO_BYTES: u64 = 64 * 1024;
/// SIGTERM 后等待整组协作退出的宽限期。
pub(crate) const TERMINATE_GRACE: Duration = Duration::from_secs(3);
/// SIGKILL 后等待整组消失的上限。
pub(crate) const KILL_WAIT: Duration = Duration::from_secs(2);

/// 本次拉起铸造的对端身份。按值移入 [`handshake`]，用过即消耗。
struct ExpectedPeer {
    token: String,
    instance_id: String,
}

pub(crate) fn mint_token() -> String {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).expect("系统随机源可用");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// 本次拉起独有的控制 socket。只能在持有应用数据区独占权时建立，所以路径上的旧文件只可能是
/// 本数据区上次运行的残留；丢弃时移除 socket 文件。
struct ControlSocket {
    listener: UnixListener,
    path: PathBuf,
}

impl ControlSocket {
    fn bind(platform: &impl Platform, area: &AppDataArea) -> std::io::Result<Self> {
        let run_dir = area.run_dir();
        platform.create_private_dir(&run_dir)?;
        let path = run_dir.join("gateway.sock");
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        let listener = UnixListener::bind(&path)?;
        Ok(Self { listener, path })
    }
}

impl Drop for ControlSocket {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

type Connection = BufReader<UnixStream>;

/// 接受唯一一个对端，读首帧并回复 Welcome 或 Rejected。
async fn handshake(
    listener: &UnixListener,
    peer: ExpectedPeer,
) -> Result<(Connection, String, Capabilities), RejectReason> {
    let io_failure = |e: std::io::Error| RejectReason::MalformedHello {
        detail: format!("读取首帧失败：{e}"),
    };
    let (stream, _) = listener.accept().await.map_err(io_failure)?;
    let mut connection = BufReader::new(stream);
    let mut line = String::new();
    (&mut connection)
        .take(MAX_HELLO_BYTES)
        .read_line(&mut line)
        .await
        .map_err(io_failure)?;

    let verdict = check_hello(&line, &peer);
    let reply = match &verdict {
        Ok(_) => HostFrame::Welcome {
            protocol_version: PROTOCOL_VERSION,
            gateway_instance_id: peer.instance_id,
        },
        Err(reason) => HostFrame::Rejected {
            reason: reason.clone(),
        },
    };
    let mut frame = serde_json::to_vec(&reply).expect("协议帧可序列化");
    frame.push(b'\n');
    // 对端已断开时回复失败不改变结论。
    let _ = connection.get_mut().write_all(&frame).await;
    verdict.map(|(node_version, capabilities)| (connection, node_version, capabilities))
}

/// 先比协议版本（不同版本的 Hello 形状可能不同），再解析并核对身份。
fn check_hello(line: &str, peer: &ExpectedPeer) -> Result<(String, Capabilities), RejectReason> {
    let value: serde_json::Value = serde_json::from_str(line).map_err(malformed_hello)?;
    let version = value
        .get("protocolVersion")
        .and_then(serde_json::Value::as_u64);
    if version != Some(u64::from(PROTOCOL_VERSION)) {
        return Err(RejectReason::ProtocolIncompatible {
            host_protocol_version: PROTOCOL_VERSION,
            gateway_protocol_version: version.and_then(|v| u32::try_from(v).ok()),
        });
    }
    let GatewayFrame::Hello {
        gateway_instance_id,
        token,
        node_version,
        capabilities,
        ..
    } = serde_json::from_value(value).map_err(malformed_hello)?
    else {
        return Err(RejectReason::MalformedHello {
            detail: "首帧不是 Hello".into(),
        });
    };
    if token != peer.token || gateway_instance_id != peer.instance_id {
        return Err(RejectReason::AuthFailed);
    }
    // 元数据会进入宿主日志和 UI 状态；含 token 的元数据整帧拒绝，不脱敏改写 Gateway 的声明。
    let metadata = serde_json::to_string(&(&node_version, &capabilities)).expect("可序列化");
    if metadata.contains(&peer.token) {
        return Err(RejectReason::MalformedHello {
            detail: "首帧的 nodeVersion 或 capabilities 含控制 token".into(),
        });
    }
    Ok((node_version, capabilities))
}

fn malformed_hello(error: serde_json::Error) -> RejectReason {
    RejectReason::MalformedHello {
        detail: format!("首帧{}", describe_serde_error(&error, "Hello")),
    }
}

/// serde 的错误信息会回显输入值（其中可能有 token 或秘密），这里只保留错误类别与位置。
fn describe_serde_error(error: &serde_json::Error, expected: &str) -> String {
    use serde_json::error::Category;
    let kind = match error.classify() {
        Category::Io => "读取失败".to_owned(),
        Category::Syntax => "不是合法 JSON".to_owned(),
        Category::Data => format!("不是有效的 {expected}（字段缺失、类型不符或类型未知）"),
        Category::Eof => "内容不完整".to_owned(),
    };
    format!("{kind}，第 {} 列", error.column())
}

/// 在 `serve_channel` 因退出被 drop 时确保读写子任务立即取消，不泄漏后台任务。
struct ChannelCancelGuard {
    cancel: watch::Sender<bool>,
    reader: tokio::task::AbortHandle,
    writer: tokio::task::AbortHandle,
    armed: bool,
}

impl ChannelCancelGuard {
    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for ChannelCancelGuard {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        self.cancel.send_replace(true);
        self.reader.abort();
        self.writer.abort();
    }
}

/// Gateway 独立写任务：高优控制帧 > 合并单槽 Ping > 有界普通帧（写前按代次拦截旧派发，票 175）。
async fn run_gateway_writer(
    mut write: OwnedWriteHalf,
    mut outbound: OutboundReceivers,
    mut ping_rx: watch::Receiver<Option<HostFrame>>,
    gate: Arc<ExecutionGate>,
    dropped_stale: Arc<AtomicU64>,
    mut cancel: watch::Receiver<bool>,
) -> (OutboundReceivers, Option<String>) {
    loop {
        let Some(frame) = next_writer_frame(
            &mut outbound,
            &mut ping_rx,
            &gate,
            &dropped_stale,
            &mut cancel,
        )
        .await
        else {
            let _ = write.shutdown().await;
            return (outbound, None);
        };
        let line = frame_line(&frame);
        let written = tokio::select! {
            biased;
            _ = cancel.wait_for(|c| *c) => None,
            res = write.write_all(&line) => Some(res),
        };
        let Some(written) = written else {
            let _ = write.shutdown().await;
            return (outbound, None);
        };
        if let Err(e) = written {
            return (outbound, Some(format!("向 Gateway 写入失败：{e}")));
        }
    }
}

async fn next_writer_frame(
    outbound: &mut OutboundReceivers,
    ping_rx: &mut watch::Receiver<Option<HostFrame>>,
    gate: &ExecutionGate,
    dropped_stale: &AtomicU64,
    cancel: &mut watch::Receiver<bool>,
) -> Option<HostFrame> {
    loop {
        tokio::select! {
            biased;
            _ = cancel.wait_for(|c| *c) => return None,
            Some(frame) = outbound.high.recv() => return Some(frame),
            Ok(()) = ping_rx.changed() => {
                let Some(frame) = ping_rx.borrow_and_update().clone() else { continue };
                if let HostFrame::Ping { connection_epoch, .. } = &frame
                    && *connection_epoch < gate.snapshot().connection_epoch
                {
                    continue;
                }
                return Some(frame);
            }
            Some(normal) = outbound.normal.recv() => {
                if normal.enforce_epoch && is_stale_normal_dispatch(&normal, &gate.snapshot()) {
                    dropped_stale.fetch_add(1, Ordering::SeqCst);
                    continue;
                }
                return Some(normal.frame);
            }
            else => return None,
        }
    }
}

fn is_stale_normal_dispatch(normal: &NormalOutbound, snap: &EpochSnapshot) -> bool {
    !snap.can_dispatch()
        || normal.disconnect_epoch != snap.disconnect_epoch
        || normal.power_epoch != snap.power_epoch
}

/// Gateway 独立读任务：永远不被写阻塞拖死；writer 失败触发取消时仍会 `read_rest` 排空对端关闭前写出的帧。
async fn run_gateway_reader(
    leftover: Vec<u8>,
    read: OwnedReadHalf,
    frames: mpsc::UnboundedSender<GatewayFrame>,
    pongs: mpsc::UnboundedSender<(u64, u64)>,
    forward_pong: bool,
    mut drain_on_write_error: watch::Receiver<bool>,
) -> String {
    let chained = std::io::Cursor::new(leftover).chain(read);
    let mut lines = BufReader::new(chained).lines();
    let mut drained = false;
    let reason = loop {
        tokio::select! {
            biased;
            Ok(_) = drain_on_write_error.wait_for(|v| *v) => {
                drained = true;
                break "写入失败后已排空余下帧".into();
            }
            line = lines.next_line() => {
                match decode_gateway_line(line) {
                    Ok(GatewayFrame::Pong { seq, connection_epoch, run_event_high_water }) => {
                        if forward_pong {
                            let _ = frames.send(GatewayFrame::Pong {
                                seq,
                                connection_epoch,
                                run_event_high_water,
                            });
                        }
                        let _ = pongs.send((seq, connection_epoch));
                    }
                    Ok(frame) => {
                        let _ = frames.send(frame);
                    }
                    Err(reason) => break reason,
                }
            }
        }
    };
    if drained {
        read_rest(&mut lines, &frames).await;
    }
    reason
}

fn decode_gateway_line(line: std::io::Result<Option<String>>) -> Result<GatewayFrame, String> {
    let line = match line {
        Ok(Some(line)) => line,
        Ok(None) => return Err("控制通道已关闭".into()),
        Err(e) => return Err(format!("控制通道读取失败：{e}")),
    };
    match serde_json::from_str::<GatewayFrame>(&line) {
        Ok(GatewayFrame::Hello { .. }) => {
            Err("Gateway 发来不合协议的帧：握手后再次发送 Hello".into())
        }
        Ok(GatewayFrame::ReadToolOutput { .. }) => {
            Err("Gateway 发来不合协议的帧：读取请求只能作为读取连接的首帧".into())
        }
        Ok(frame) => Ok(frame),
        Err(e) => Err(format!(
            "Gateway 发来不合协议的帧：{}",
            describe_serde_error(&e, "Gateway 帧")
        )),
    }
}

struct HeartbeatState {
    ping_seq: u64,
    awaiting_pong: Option<(u64, u64)>,
    missed: u32,
    observing_disconnected: bool,
    last_published: GatewayStatus,
}

impl HeartbeatState {
    fn new(initial: GatewayStatus) -> Self {
        Self {
            ping_seq: 0,
            awaiting_pong: None,
            missed: 0,
            observing_disconnected: matches!(initial, GatewayStatus::ObservingDisconnected { .. }),
            last_published: initial,
        }
    }

    fn send_ping(
        &mut self,
        gate: &ExecutionGate,
        connection_epoch: u64,
        ping_tx: &watch::Sender<Option<HostFrame>>,
    ) {
        self.ping_seq = self.ping_seq.saturating_add(1);
        let seq = self.ping_seq;
        self.awaiting_pong = Some((seq, connection_epoch));
        ping_tx.send_replace(Some(HostFrame::Ping {
            seq,
            sent_monotonic_ms: gate.monotonic_ms(),
            connection_epoch,
        }));
    }

    fn sync_status(
        &mut self,
        live: &LiveGatewayInfo,
        snap: &EpochSnapshot,
        publish: &impl Fn(GatewayStatus),
    ) {
        let next = live.status_for(snap, self.missed);
        if next != self.last_published {
            self.last_published = next.clone();
            publish(next);
        }
    }

    fn on_tick(
        &mut self,
        live: &LiveGatewayInfo,
        options: &GatewayOptions,
        ping_tx: &watch::Sender<Option<HostFrame>>,
        publish: &impl Fn(GatewayStatus),
    ) {
        let snap = options.execution_gate.snapshot();
        if snap.power_phase != PowerPhase::Awake {
            return;
        }
        if self.awaiting_pong.is_some() {
            self.missed = self.missed.saturating_add(1);
            if self.missed >= options.heartbeat_max_missed && !self.observing_disconnected {
                self.observing_disconnected = true;
                let detail = format!("Gateway 连续 {} 次心跳未应答，进入失联观测态", self.missed);
                let next_snap = options.execution_gate.on_gateway_heartbeat_missed(detail);
                self.sync_status(live, &next_snap, publish);
            }
        }
        let current_epoch = options.execution_gate.snapshot().connection_epoch;
        self.send_ping(&options.execution_gate, current_epoch, ping_tx);
    }

    fn on_pong(
        &mut self,
        connection_epoch: u64,
        live: &LiveGatewayInfo,
        options: &GatewayOptions,
        publish: &impl Fn(GatewayStatus),
    ) {
        let snap = options.execution_gate.snapshot();
        if connection_epoch != snap.connection_epoch {
            return;
        }
        self.missed = 0;
        self.awaiting_pong = None;
        if self.observing_disconnected
            && !options.require_host_reconcile
            && let Some(next_snap) = options
                .execution_gate
                .on_gateway_reconciled(connection_epoch)
        {
            self.observing_disconnected = false;
            self.sync_status(live, &next_snap, publish);
        }
    }

    fn on_gate_change(
        &mut self,
        snap: &EpochSnapshot,
        live: &LiveGatewayInfo,
        gate: &ExecutionGate,
        ping_tx: &watch::Sender<Option<HostFrame>>,
        publish: &impl Fn(GatewayStatus),
    ) {
        match snap.power_phase {
            PowerPhase::Sleeping => {
                self.missed = 0;
                self.awaiting_pong = None;
            }
            PowerPhase::Rechecking => {
                self.missed = 0;
                self.send_ping(gate, snap.connection_epoch, ping_tx);
            }
            PowerPhase::Awake => {
                self.observing_disconnected = !snap.gateway_healthy;
                if snap.gateway_healthy {
                    self.missed = 0;
                    self.awaiting_pong = None;
                } else {
                    self.send_ping(gate, snap.connection_epoch, ping_tx);
                }
            }
        }
        self.sync_status(live, snap, publish);
    }
}

/// 握手后的控制通道（票 175）：拆分独立读任务、高优优先写任务与单向心跳观测器。
/// 仅在真实 EOF、写错误或协议错误时退出；连续心跳超时转 `ObservingDisconnected` 观测态而不关连接。
async fn serve_channel(
    connection: Connection,
    live: LiveGatewayInfo,
    options: &GatewayOptions,
    publish: &impl Fn(GatewayStatus),
    channel: &mut Channel,
) -> String {
    let leftover = connection.buffer().to_vec();
    let (read_half, write_half) = connection.into_inner().into_split();
    let outbound = channel
        .outbound
        .take()
        .expect("出站接收端仅在活跃控制通道期间借出");
    let (ping_tx, ping_rx) = watch::channel(None);
    let (pongs_tx, mut pongs_rx) = mpsc::unbounded_channel::<(u64, u64)>();
    let (writer_cancel_tx, writer_cancel_rx) = watch::channel(false);
    let (reader_drain_tx, reader_drain_rx) = watch::channel(false);

    let mut reader = tokio::spawn(run_gateway_reader(
        leftover,
        read_half,
        channel.frames.clone(),
        pongs_tx,
        options.require_host_reconcile,
        reader_drain_rx,
    ));
    let mut writer = tokio::spawn(run_gateway_writer(
        write_half,
        outbound,
        ping_rx,
        options.execution_gate.clone(),
        channel.dropped_stale.clone(),
        writer_cancel_rx,
    ));
    let mut guard = ChannelCancelGuard {
        cancel: writer_cancel_tx.clone(),
        reader: reader.abort_handle(),
        writer: writer.abort_handle(),
        armed: true,
    };

    let initial_snap = options.execution_gate.snapshot();
    let mut hb = HeartbeatState::new(live.status_for(&initial_snap, 0));
    let mut gate_rx = options.execution_gate.subscribe();
    let first_tick = tokio::time::Instant::now() + options.heartbeat_interval;
    let mut ticker = tokio::time::interval_at(first_tick, options.heartbeat_interval);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    let reason = loop {
        tokio::select! {
            reader_res = &mut reader => {
                writer_cancel_tx.send_replace(true);
                if let Ok((returned, _)) = writer.await {
                    channel.outbound = Some(returned);
                }
                break reader_res.unwrap_or_else(|e| format!("Gateway 读取任务异常结束：{e}"));
            }
            writer_res = &mut writer => {
                reader_drain_tx.send_replace(true);
                let _ = reader.await;
                break match writer_res {
                    Ok((returned, err)) => {
                        channel.outbound = Some(returned);
                        err.unwrap_or_else(|| "Gateway 写通道已关闭".into())
                    }
                    Err(e) => format!("Gateway 写入任务异常结束：{e}"),
                };
            }
            Some((_, epoch)) = pongs_rx.recv() => {
                hb.on_pong(epoch, &live, options, publish);
            }
            Some(epoch) = channel.reconcile_acks.recv() => {
                let snap = options.execution_gate.snapshot();
                if snap.connection_epoch == epoch && snap.gateway_healthy {
                    hb.observing_disconnected = false;
                    hb.missed = 0;
                    hb.awaiting_pong = None;
                    hb.sync_status(&live, &snap, publish);
                }
            }
            Some(epoch) = channel.probe_pings.recv() => {
                hb.send_ping(&options.execution_gate, epoch, &ping_tx);
            }
            Ok(()) = gate_rx.changed() => {
                let snap = gate_rx.borrow_and_update().clone();
                hb.on_gate_change(&snap, &live, &options.execution_gate, &ping_tx, publish);
            }
            _ = ticker.tick() => {
                hb.on_tick(&live, options, &ping_tx, publish);
            }
        }
    };
    guard.disarm();
    reason
}

/// 读取连接首帧的等待上限。
const READ_OPEN_TIMEOUT: Duration = Duration::from_secs(5);

/// 控制连接存续期间受理同一 socket 上的读取短连接；每条连接独立处理，不影响控制连接。
/// 只在控制阶段结束时随之被丢弃（在途的首帧读取一并取消）。
async fn serve_tool_reads(
    listener: &UnixListener,
    instance_id: &str,
    reads: mpsc::UnboundedSender<ToolOutputRead>,
) {
    let mut opening = tokio::task::JoinSet::new();
    loop {
        tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok((stream, _)) => {
                    opening.spawn(open_tool_read(stream, instance_id.to_owned(), reads.clone()));
                }
                Err(e) => {
                    eprintln!("[durio] 不再受理工具输出读取连接：{e}");
                    return std::future::pending().await;
                }
            },
            Some(_) = opening.join_next() => {}
        }
    }
}

/// 读首帧：本实例的 ReadToolOutput 交给宿主；再次握手按认证失败拒绝；其他首帧拒绝。
async fn open_tool_read(
    stream: UnixStream,
    instance_id: String,
    reads: mpsc::UnboundedSender<ToolOutputRead>,
) {
    let mut connection = BufReader::new(stream);
    let mut line = String::new();
    let mut limited = (&mut connection).take(MAX_HELLO_BYTES);
    let first = tokio::time::timeout(READ_OPEN_TIMEOUT, limited.read_line(&mut line)).await;
    if !matches!(first, Ok(Ok(_))) {
        return;
    }
    let mut stream = connection.into_inner();
    let refusal = match serde_json::from_str::<GatewayFrame>(&line) {
        Ok(GatewayFrame::ReadToolOutput {
            protocol_version,
            gateway_instance_id,
            run_id,
            call_id,
            blob_id,
            read_token,
        }) if protocol_version == PROTOCOL_VERSION && gateway_instance_id == instance_id => {
            let read = ToolOutputRead {
                run_id,
                call_id,
                blob_id,
                read_token,
                stream,
            };
            let Err(mpsc::error::SendError(read)) = reads.send(read) else {
                return;
            };
            return answer_tool_read(read.stream, Err("宿主不再受理读取".into())).await;
        }
        Ok(GatewayFrame::Hello { .. }) => {
            let rejected = HostFrame::Rejected {
                reason: RejectReason::AuthFailed,
            };
            let _ = stream.write_all(&frame_line(&rejected)).await;
            return;
        }
        _ => "首帧不是本 Gateway 实例的工具输出读取请求",
    };
    answer_tool_read(stream, Err(refusal.into())).await;
}

/// 应答一次读取：一行 [`ToolOutputHeader`]，成功时随后是 Blob 的全部字节，然后关闭写方向。
pub(crate) async fn answer_tool_read(
    mut stream: UnixStream,
    answer: Result<(String, Vec<u8>), String>,
) {
    let header = match &answer {
        Ok((blob_id, bytes)) => ToolOutputHeader::Ok {
            blob_id: blob_id.clone(),
            byte_len: bytes.len() as u64,
        },
        Err(detail) => ToolOutputHeader::Refused {
            detail: detail.clone(),
        },
    };
    if stream.write_all(&frame_line(&header)).await.is_err() {
        return;
    }
    if let Ok((_, bytes)) = &answer {
        let _ = stream.write_all(bytes).await;
    }
    let _ = stream.shutdown().await;
}

/// 进程组实际是怎样收束的。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Collected {
    /// 宽限期内整组响应 SIGTERM 退出，未发 SIGKILL。
    OnTerminate,
    AfterKill,
    /// SIGKILL 后仍有成员未消失。
    Lingering,
    /// 无法确认整组是否消失（探测被拒绝或失败），不能当作已收束。
    Unconfirmed(std::io::ErrorKind),
}

/// 先请求整组协作退出；宽限期内整组未收束（不只看组长）再反复强制终止，直到组里没有运行中的成员或到期
/// （票 59，[`stop_group`]）。子进程对象与 waitid 均核实组长仍归本进程所有；收束和只读确认完成之前不回收，
/// 保证组号不会被复用。已回收或身份不可核实则不再发信号。
pub(crate) async fn terminate(platform: &impl Platform, child: &mut Child, pid: u32) -> Collected {
    if child.id() != Some(pid) {
        return Collected::Unconfirmed(std::io::ErrorKind::NotFound);
    }
    if let Err(error) = platform.child_exited(pid) {
        return Collected::Unconfirmed(error.kind());
    }
    let plan = StopPlan {
        grace: TERMINATE_GRACE,
        kill_wait: KILL_WAIT,
    };
    let stopped = stop_group(platform, pid, Leader::Owned, plan).await;
    let stopped = confirm_after_exit(platform, pid, stopped).await;
    // 收束之后才回收组长（仍在运行时不阻塞）。
    let _ = child.try_wait();
    match stopped {
        GroupStop::Collected { forced: false } => Collected::OnTerminate,
        GroupStop::Collected { forced: true } => Collected::AfterKill,
        GroupStop::Lingering(_) => Collected::Lingering,
        GroupStop::Unconfirmed { kind, .. } => Collected::Unconfirmed(kind),
    }
}

/// waitid(WNOWAIT) 只观察自有 child。异步轮询可随 select 取消，不留下阻塞等待线程，也不回收组长。
pub(crate) async fn observe_child_exit(platform: &impl Platform, pid: u32) -> std::io::Result<()> {
    while !platform.child_exited(pid)? {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    Ok(())
}

/// 权限拒绝可能发生在内核退出窗口；先独立限时等待组长退出，再按已有平台契约只读核对整组。
async fn confirm_after_exit(platform: &impl Platform, pid: u32, stopped: GroupStop) -> GroupStop {
    if matches!(
        stopped,
        GroupStop::Unconfirmed {
            kind: std::io::ErrorKind::PermissionDenied,
            ..
        }
    ) {
        let _ = tokio::time::timeout(KILL_WAIT, observe_child_exit(platform, pid)).await;
        confirm_owned_group(platform, pid, stopped)
    } else {
        stopped
    }
}

/// 实际退出先收束整组，再读退出状态；select 的其他分支同样将未回收的 child 交给 terminate。
pub(crate) async fn collect_exited_child(
    platform: &impl Platform,
    child: &mut Child,
    pid: u32,
    observed: std::io::Result<()>,
) -> (Collected, std::io::Result<std::process::ExitStatus>) {
    let collected = terminate(platform, child, pid).await;
    let exit = observed.and_then(|()| {
        child
            .try_wait()?
            .ok_or_else(|| std::io::Error::other("组长退出状态尚未可回收"))
    });
    (collected, exit)
}

fn describe_exit(
    platform: &impl Platform,
    exit: std::io::Result<std::process::ExitStatus>,
) -> String {
    match exit.map(|status| platform.exit_cause(status)) {
        Ok(ExitCause::Code(code)) => format!("退出码 {code}"),
        Ok(ExitCause::Signal(signal)) => format!("信号 {signal}"),
        Err(e) => format!("无法取得退出状态：{e}"),
    }
}

/// 日志文件的唯一写入者：同时读 stdout 与 stderr，逐行写成 JSON Lines；
/// 宿主已知的控制 token 在落盘前替换掉。两路都 EOF、已写的行全部落盘后结束。
pub(crate) fn write_log(
    stdout: ChildStdout,
    stderr: ChildStderr,
    pid: u32,
    log: Arc<RollingLog>,
    token: String,
) -> LogWriter {
    tokio::spawn(drain_pipes(
        stdout,
        stderr,
        pid,
        log,
        Redactor::new([token]),
    ))
}

async fn drain_pipes(
    stdout: ChildStdout,
    stderr: ChildStderr,
    pid: u32,
    log: Arc<RollingLog>,
    redactor: Redactor,
) -> Result<(), String> {
    let target = log.clone();
    let initialized = tokio::task::spawn_blocking(move || target.prepare())
        .await
        .map_err(|error| error.to_string())?;
    initialized.map_err(|error| {
        let error = format!("无法打开子进程日志 {}：{error}", log.path().display());
        eprintln!("[durio] {error}");
        error
    })?;
    let mut out = BufReader::new(stdout).lines();
    let mut err = BufReader::new(stderr).lines();
    let (mut out_open, mut err_open) = (true, true);
    while out_open || err_open {
        // next_line 可安全取消：未选中的一路不丢数据。
        let (stream, line) = tokio::select! {
            line = out.next_line(), if out_open => ("stdout", line),
            line = err.next_line(), if err_open => ("stderr", line),
        };
        let line =
            line.map_err(|error| format!("子进程 {pid} 的 {stream} 日志读取失败：{error}"))?;
        let Some(line) = line else {
            if stream == "stdout" {
                out_open = false;
            } else {
                err_open = false;
            }
            continue;
        };
        let record = serde_json::json!({
            "ts": now_millis(),
            "pid": pid,
            "stream": stream,
            "line": log.child_line(&line, &redactor),
        });
        let target = log.clone();
        tokio::task::spawn_blocking(move || target.append(record, false))
            .await
            .map_err(|error| error.to_string())?
            .map_err(|error| format!("子进程日志 {} 写入失败：{error}", log.path().display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::BOUNDED_CHILD_SCRIPT;
    use durio_platform::GroupSignal;

    struct Fixture {
        _data: tempfile::TempDir,
        app_data: PathBuf,
        area: Arc<AppDataArea>,
    }

    fn fixture() -> Fixture {
        let data = tempfile::tempdir().unwrap();
        let app_data = data.path().to_path_buf();
        let area = Arc::new(AppDataArea::acquire(&app_data).unwrap());
        Fixture {
            _data: data,
            app_data,
            area,
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            crate::test_support::kill_fakes(&self.app_data);
        }
    }

    impl Fixture {
        /// 用钉住的 Node 运行一段假 Gateway 脚本；`hello(overrides)` 按协议发首帧。
        /// 脚本带着 [`Self::guard`]：失去宿主后自行退出，夹具丢弃时被结束。
        fn fake(&self, script: &str) -> GatewayLaunch {
            let guard = self.guard();
            let prelude = format!(
                "{guard}
                 const net = require('node:net'); const env = process.env;
                 function hello(overrides) {{
                   const s = net.connect(env.{ENV_SOCKET}, () => s.write(JSON.stringify({{
                     type: 'hello', protocolVersion: {PROTOCOL_VERSION},
                     gatewayInstanceId: env.{ENV_INSTANCE}, token: env.{ENV_TOKEN},
                     nodeVersion: process.version, capabilities: {{ agentProviders: [] }}, ...overrides,
                   }}) + '\\n'));
                   s.on('data', () => {{}});
                   return fakeGuard(s);
                 }}"
            );
            GatewayLaunch {
                args: vec!["-e".into(), format!("{prelude}\n{script}").into()],
                ..self.launch()
            }
        }

        /// 假进程（含假 Gateway 拉起的子进程脚本）的开头，见 [`crate::test_support::fake_guard_js`]。
        fn guard(&self) -> String {
            crate::test_support::fake_guard_js(&self.app_data)
        }

        /// 不重启：既有用例观察的是一次拉起；重启另有用例（票 72）。
        fn launch(&self) -> GatewayLaunch {
            GatewayLaunch {
                startup_delays: &[],
                restart: None,
                ..GatewayLaunch::development(self.area.clone())
            }
        }

        fn log(&self) -> String {
            std::fs::read_to_string(self.app_data.join("logs/gateway.log")).unwrap_or_default()
        }
    }

    /// 等到状态离开 `Starting`（或离开 `skip`）。
    async fn next_status(
        rx: &mut watch::Receiver<GatewayStatusUpdate>,
        skip: fn(&GatewayStatus) -> bool,
    ) -> GatewayStatus {
        let settled =
            tokio::time::timeout(Duration::from_secs(15), rx.wait_for(|u| !skip(&u.status)));
        settled
            .await
            .expect("gateway status did not settle")
            .unwrap()
            .status
            .clone()
    }

    fn starting(s: &GatewayStatus) -> bool {
        matches!(s, GatewayStatus::Starting)
    }

    fn connected(s: &GatewayStatus) -> bool {
        matches!(s, GatewayStatus::Starting | GatewayStatus::Connected { .. })
    }

    async fn gone_within(pid: u32, limit: Duration) -> bool {
        let deadline = tokio::time::Instant::now() + limit;
        while tokio::time::Instant::now() < deadline {
            if !alive_probe(pid) {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        false
    }

    /// 不发信号地探测进程是否存在。
    fn alive_probe(pid: u32) -> bool {
        std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .status()
            .unwrap()
            .success()
    }

    fn pinned_node_version() -> String {
        let sidecars = Path::new(env!("CARGO_MANIFEST_DIR")).join("../sidecars");
        let node = durio_platform::current().node_executable(&sidecars);
        let out = std::process::Command::new(&node)
            .arg("--version")
            .output()
            .expect("pinned node; run `pnpm sidecars:fetch`");
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    }

    #[tokio::test]
    async fn real_gateway_connects_on_pinned_node_and_declares_the_pi_sdk_it_loaded() {
        let fx = fixture();
        let gateway = Gateway::start(fx.launch());
        let mut status = gateway.status();

        let GatewayStatus::Connected {
            pid,
            protocol_version,
            node_version,
            capabilities,
            gateway_instance_id,
        } = next_status(&mut status, starting).await
        else {
            panic!("expected connected, got {:?}", status.borrow().status);
        };

        assert_eq!(protocol_version, PROTOCOL_VERSION);
        assert_eq!(node_version, pinned_node_version());
        let [pi] = capabilities.agent_providers.as_slice() else {
            panic!("{capabilities:?}");
        };
        assert_eq!(
            (
                pi.id.as_str(),
                pi.sdk_package.as_str(),
                pi.sdk_version.as_str()
            ),
            ("pi-sdk", "@earendil-works/pi-coding-agent", "1.4.0")
        );

        gateway.shutdown().await;
        assert!(
            !alive_probe(pid),
            "gateway process group should be gone after shutdown"
        );
        assert!(
            fx.log()
                .contains(&format!("gateway {gateway_instance_id} connected")),
            "log: {}",
            fx.log()
        );
    }

    #[tokio::test]
    async fn bundled_gateway_uses_the_app_resources_and_reports_a_missing_entrypoint() {
        let fx = fixture();
        let app = tempfile::tempdir().unwrap();
        let contents = app.path().join("Durio Fixture.app/Contents");
        let executable = contents.join("MacOS/durio");
        let node = contents.join("Helpers/node");
        let entry = contents.join("Resources/durio/gateway/dist/main.mjs");
        for path in [&node, &entry] {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        }
        std::os::unix::fs::symlink(crate::test_support::pinned_node(), &node).unwrap();
        std::fs::write(&entry, format!(r#"
            import net from 'node:net';
            const socket = net.connect(process.env.{ENV_SOCKET}, () => socket.write(JSON.stringify({{
                type: 'hello', protocolVersion: {PROTOCOL_VERSION},
                gatewayInstanceId: process.env.{ENV_INSTANCE}, token: process.env.{ENV_TOKEN},
                nodeVersion: 'bundled-entry-fixture', capabilities: {{ agentProviders: [] }},
            }}) + '\n'));
            socket.on('data', () => {{}});
        "#)).unwrap();
        let launch = || GatewayLaunch {
            startup_delays: &[],
            restart: None,
            ..GatewayLaunch::application(fx.area.clone(), &executable)
        };
        let gateway = Gateway::start(launch());
        assert!(matches!(gateway.startup().await,
            GatewayStartup::Connected { attempts: 1, node_version, .. } if node_version == "bundled-entry-fixture"
        ));
        gateway.shutdown().await;

        std::fs::remove_file(&entry).unwrap();
        let missing = Gateway::start(launch());
        assert!(matches!(missing.startup().await,
            GatewayStartup::Failed { attempts: 1, failure: GatewayFailure::SpawnFailed { detail } }
                if detail.contains(&entry.display().to_string())
        ));
        missing.shutdown().await;
    }

    /// 在 Gateway 的 socket 上另开一条连接，发一行首帧，读回首行回复与之后的全部字节。
    async fn open_with(socket: &Path, first: serde_json::Value) -> (String, Vec<u8>) {
        let mut stream = UnixStream::connect(socket).await.unwrap();
        stream
            .write_all(format!("{first}\n").as_bytes())
            .await
            .unwrap();
        let mut received = Vec::new();
        tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut received))
            .await
            .expect("the host answers and closes")
            .unwrap();
        let end = received
            .iter()
            .position(|&b| b == b'\n')
            .expect("a header line");
        let rest = received.split_off(end + 1);
        (String::from_utf8(received).unwrap(), rest)
    }

    #[tokio::test]
    async fn after_the_handshake_the_socket_only_opens_tool_output_reads_of_this_instance() {
        let fx = fixture();
        let gateway = Gateway::start(fx.launch());
        let mut reads = gateway.take_tool_reads().unwrap();
        let mut status = gateway.status();
        let GatewayStatus::Connected {
            gateway_instance_id,
            ..
        } = next_status(&mut status, starting).await
        else {
            panic!("connected");
        };
        let socket = fx.app_data.join("run/gateway.sock");
        let read = |instance: &str| {
            serde_json::json!({
                "type": "readToolOutput", "protocolVersion": PROTOCOL_VERSION,
                "gatewayInstanceId": instance, "runId": "run-1", "callId": "call_1|fc_1",
                "blobId": "b", "readToken": "r",
            })
        };

        let hello = serde_json::json!({
            "type": "hello", "protocolVersion": PROTOCOL_VERSION, "gatewayInstanceId": gateway_instance_id,
            "token": "guess", "nodeVersion": "v0", "capabilities": { "agentProviders": [] },
        });
        let (second_hello, _) = open_with(&socket, hello).await;
        let (other_instance, _) = open_with(&socket, read("someone-else")).await;
        let (garbage, _) = open_with(&socket, serde_json::json!({ "type": "nonsense" })).await;
        let answered = tokio::spawn(async move {
            let request = reads.recv().await.unwrap();
            assert_eq!(
                (
                    request.run_id.as_str(),
                    request.call_id.as_str(),
                    request.blob_id.as_str(),
                    request.read_token.as_str()
                ),
                ("run-1", "call_1|fc_1", "b", "r")
            );
            answer_tool_read(request.stream, Ok(("b".into(), b"BYTES".to_vec()))).await;
        });
        let (header, bytes) = open_with(&socket, read(&gateway_instance_id)).await;
        answered.await.unwrap();

        assert_eq!(
            serde_json::from_str::<HostFrame>(&second_hello).unwrap(),
            HostFrame::Rejected {
                reason: RejectReason::AuthFailed
            },
            "a second control handshake is refused"
        );
        for refused in [&other_instance, &garbage] {
            assert!(
                matches!(
                    serde_json::from_str(refused).unwrap(),
                    ToolOutputHeader::Refused { .. }
                ),
                "{refused}"
            );
        }
        assert_eq!(
            serde_json::from_str::<ToolOutputHeader>(&header).unwrap(),
            ToolOutputHeader::Ok {
                blob_id: "b".into(),
                byte_len: 5
            }
        );
        assert_eq!(bytes, b"BYTES");
        assert!(
            matches!(status.borrow().status, GatewayStatus::Connected { .. }),
            "the control connection is untouched"
        );
        gateway.shutdown().await;
        assert!(
            UnixStream::connect(&socket).await.is_err(),
            "nothing is accepted once the control connection is gone"
        );
    }

    #[tokio::test]
    async fn real_gateway_exits_when_the_host_disappears() {
        let fx = fixture();
        let gateway = Gateway::start(fx.launch());
        let mut status = gateway.status();
        let GatewayStatus::Connected { pid, .. } = next_status(&mut status, starting).await else {
            panic!("expected connected");
        };

        gateway.task.abort(); // 宿主消失：控制通道 EOF，没有收束信号。

        assert!(
            gone_within(pid, Duration::from_secs(5)).await,
            "gateway should exit on control channel EOF"
        );
    }

    /// 子进程：拉起真实 Gateway，握手后以 SIGKILL 结束自己（宿主崩溃，没有任何收束）。
    #[tokio::test]
    #[ignore = "由 real_gateway_exits_when_its_host_process_is_killed 以子进程运行"]
    async fn real_gateway_then_killed_host_process() {
        let fx = fixture();
        let gateway = Gateway::start(fx.launch());
        let GatewayStatus::Connected { pid, .. } =
            next_status(&mut gateway.status(), starting).await
        else {
            panic!("expected connected");
        };
        crate::test_support::report_and_die(&[pid], &[&fx.app_data]);
    }

    #[test]
    fn real_gateway_exits_when_its_host_process_is_killed() {
        let child = crate::test_support::KilledChild::run(
            "gateway::tests::real_gateway_then_killed_host_process",
        );

        assert_eq!(
            child.survivors_after(Duration::from_secs(5)),
            Vec::<u32>::new(),
            "the gateway should not outlive its host"
        );
    }

    /// 子进程：拉起三种假 Gateway（已握手的、从不握手的、带着无视 SIGTERM 的子进程的），
    /// 然后以 SIGKILL 结束自己（mutator 超时强杀测试进程）。
    #[tokio::test]
    #[ignore = "由 fake_gateways_do_not_outlive_a_killed_test_process 以子进程运行"]
    async fn fake_gateways_then_killed_test_process() {
        let (connected, silent, parent) = (fixture(), fixture(), fixture());
        let gateway = Gateway::start(connected.fake("hello({}); setInterval(() => {}, 1000)"));
        let GatewayStatus::Connected { pid, .. } =
            next_status(&mut gateway.status(), starting).await
        else {
            panic!("expected connected");
        };
        let silent_pid = silent.app_data.join("fake.pid");
        let _silent = Gateway::start(silent.fake(&format!(
            "require('node:fs').writeFileSync({silent_pid:?}, String(process.pid)); setInterval(() => {{}}, 1000)"
        )));
        let descendant_pid = parent.app_data.join("descendant.pid");
        let descendant = format!(
            "{}\nprocess.on('SIGTERM', () => {{}}); require('node:fs').writeFileSync({descendant_pid:?}, String(process.pid)); setInterval(() => {{}}, 1000)",
            parent.guard()
        );
        let with_child = Gateway::start(parent.fake(&format!(
            "hello({{}}); require('node:child_process').spawn(process.execPath, ['-e', {}], {{ stdio: 'ignore' }}); setInterval(() => {{}}, 1000)",
            serde_json::to_string(&descendant).unwrap()
        )));
        let GatewayStatus::Connected {
            pid: parent_pid, ..
        } = next_status(&mut with_child.status(), starting).await
        else {
            panic!("expected connected");
        };
        let pids = [
            pid,
            written_pid(&silent_pid).await,
            parent_pid,
            written_pid(&descendant_pid).await,
        ];
        crate::test_support::report_and_die(
            &pids,
            &[&connected.app_data, &silent.app_data, &parent.app_data],
        );
    }

    #[test]
    fn fake_gateways_do_not_outlive_a_killed_test_process() {
        let child = crate::test_support::KilledChild::run(
            "gateway::tests::fake_gateways_then_killed_test_process",
        );

        assert_eq!(
            child.survivors_after(Duration::from_secs(10)),
            Vec::<u32>::new(),
            "fake gateways and their children should exit once the test process is gone"
        );
    }

    #[test]
    fn a_panicking_test_takes_its_fake_gateways_down_with_it() {
        let pids = std::sync::Mutex::new(Vec::new());
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(async {
                let (connected, silent) = (fixture(), fixture());
                let gateway =
                    Gateway::start(connected.fake("hello({}); setInterval(() => {}, 1000)"));
                if let GatewayStatus::Connected { pid, .. } =
                    next_status(&mut gateway.status(), starting).await
                {
                    pids.lock().unwrap().push(pid);
                }
                let silent_pid = silent.app_data.join("fake.pid");
                let _silent = Gateway::start(silent.fake(&format!(
                    "require('node:fs').writeFileSync({silent_pid:?}, String(process.pid)); setInterval(() => {{}}, 1000)"
                )));
                let silent_pid = written_pid(&silent_pid).await;
                pids.lock().unwrap().push(silent_pid);
                panic!("a failing assertion while fake gateways run");
            })
        }));
        let pids = pids.into_inner().unwrap();
        // 少于假进程自己失去宿主后的宽限期：在这之内消失，只能是夹具结束了它们。
        let survivors: Vec<u32> = pids
            .iter()
            .copied()
            .filter(|&pid| !crate::test_support::gone_within(pid, Duration::from_secs(2)))
            .collect();
        survivors.iter().for_each(|&pid| kill_if_alive(pid));

        assert!(panicked.is_err());
        assert_eq!(pids.len(), 2, "both fakes started: {pids:?}");
        assert_eq!(survivors, Vec::<u32>::new(), "fakes outlived the panic");
    }

    /// 等假进程把自己的 pid 写进 `file`。
    async fn written_pid(file: &Path) -> u32 {
        let ready = tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if let Some(pid) = std::fs::read_to_string(file)
                    .ok()
                    .and_then(|s| s.parse().ok())
                {
                    return pid;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        });
        ready.await.expect("the fake writes its pid")
    }

    #[tokio::test]
    async fn missing_runtime_is_reported_as_such() {
        let fx = fixture();
        let launch = GatewayLaunch {
            program: fx.app_data.join("no-such/node"),
            ..fx.launch()
        };
        let gateway = Gateway::start(launch);
        let mut status = gateway.status();

        assert!(matches!(
            next_status(&mut status, starting).await,
            GatewayStatus::Failed { failure: GatewayFailure::RuntimeMissing { path } } if path.ends_with("no-such/node")
        ));
        gateway.shutdown().await;
    }

    #[tokio::test]
    async fn exit_before_handshake_is_reported_with_the_exit_status() {
        let fx = fixture();
        let gateway = Gateway::start(fx.fake("process.exit(7)"));
        let mut status = gateway.status();

        assert!(matches!(
            next_status(&mut status, starting).await,
            GatewayStatus::Failed { failure: GatewayFailure::ExitedBeforeHandshake { exit } } if exit.contains('7')
        ));
        gateway.shutdown().await;
    }

    #[tokio::test]
    async fn wrong_token_is_rejected_as_auth_failure() {
        let fx = fixture();
        let gateway = Gateway::start(fx.fake("hello({ token: 'guessed' })"));
        let mut status = gateway.status();

        assert_eq!(
            next_status(&mut status, starting).await,
            GatewayStatus::Failed {
                failure: GatewayFailure::Rejected {
                    reason: RejectReason::AuthFailed
                }
            }
        );
        gateway.shutdown().await;
    }

    #[tokio::test]
    async fn incompatible_protocol_version_is_rejected_with_both_versions() {
        let fx = fixture();
        let gateway = Gateway::start(fx.fake("hello({ protocolVersion: 999 })"));
        let mut status = gateway.status();

        assert_eq!(
            next_status(&mut status, starting).await,
            GatewayStatus::Failed {
                failure: GatewayFailure::Rejected {
                    reason: RejectReason::ProtocolIncompatible {
                        host_protocol_version: PROTOCOL_VERSION,
                        gateway_protocol_version: Some(999),
                    },
                },
            }
        );
        gateway.shutdown().await;
    }

    #[tokio::test]
    async fn silent_gateway_times_out_and_is_terminated() {
        let fx = fixture();
        let pid_file = fx.app_data.join("fake.pid");
        let script = format!(
            "require('node:fs').writeFileSync({pid_file:?}, String(process.pid)); setInterval(() => {{}}, 1000)"
        );
        let launch = GatewayLaunch {
            handshake_timeout: Duration::from_millis(1500),
            ..fx.fake(&script)
        };
        let gateway = Gateway::start(launch);
        let mut status = gateway.status();

        assert_eq!(
            next_status(&mut status, starting).await,
            GatewayStatus::Failed {
                failure: GatewayFailure::HandshakeTimeout { seconds: 1 }
            }
        );
        let pid: u32 = std::fs::read_to_string(&pid_file).unwrap().parse().unwrap();
        assert!(
            gone_within(pid, Duration::from_secs(5)).await,
            "timed-out gateway should be terminated"
        );
        gateway.shutdown().await;
    }

    #[tokio::test]
    async fn gateway_exit_after_connecting_is_observed_as_disconnected() {
        let fx = fixture();
        let gateway = Gateway::start(fx.fake("hello({}); setTimeout(() => process.exit(0), 300)"));
        let mut status = gateway.status();

        assert!(matches!(
            next_status(&mut status, starting).await,
            GatewayStatus::Connected { .. }
        ));
        assert!(matches!(
            next_status(&mut status, connected).await,
            GatewayStatus::Disconnected { .. }
        ));
        gateway.shutdown().await;
    }

    #[tokio::test]
    async fn gateway_closing_the_channel_while_alive_is_disconnected_and_collected() {
        let fx = fixture();
        let pid_file = fx.app_data.join("fake.pid");
        let script = format!(
            "require('node:fs').writeFileSync({pid_file:?}, String(process.pid));
             const s = hello({{}}); setTimeout(() => s.destroy(), 300); setInterval(() => {{}}, 1000)"
        );
        let gateway = Gateway::start(fx.fake(&script));
        let mut status = gateway.status();

        assert!(matches!(
            next_status(&mut status, starting).await,
            GatewayStatus::Connected { .. }
        ));
        assert_eq!(
            next_status(&mut status, connected).await,
            GatewayStatus::Disconnected {
                detail: "控制通道已关闭".into()
            }
        );
        let pid: u32 = std::fs::read_to_string(&pid_file).unwrap().parse().unwrap();
        assert!(
            gone_within(pid, Duration::from_secs(5)).await,
            "a gateway without a channel should be collected"
        );
        gateway.shutdown().await;
    }

    #[tokio::test]
    async fn control_token_is_redacted_from_gateway_logs() {
        let fx = fixture();
        let gateway = Gateway::start(fx.fake(&format!(
            "console.error('token=' + env.{ENV_TOKEN}); process.exit(1)"
        )));
        let mut status = gateway.status();
        next_status(&mut status, starting).await;
        gateway.shutdown().await;

        let log = fx.log();
        assert!(log.contains("token=[REDACTED]"), "log: {log}");
    }

    /// 测试自建进程的兜底清理：无论断言结果如何都先调用。
    fn kill_if_alive(pid: u32) {
        let _ = std::process::Command::new("kill")
            .args(["-9", &pid.to_string()])
            .stderr(Stdio::null())
            .status();
    }

    #[tokio::test]
    async fn shutdown_collects_descendants_that_ignore_terminate_after_the_leader_exits() {
        let fx = fixture();
        let pid_file = fx.app_data.join("descendant.pid");
        let descendant = format!(
            "{}\nprocess.on('SIGTERM', () => {{}}); require('node:fs').writeFileSync({pid_file:?}, String(process.pid)); setInterval(() => {{}}, 1000)",
            fx.guard()
        );
        let script = format!(
            "hello({{}}); require('node:child_process').spawn(process.execPath, ['-e', {}], {{ stdio: 'ignore' }}); setInterval(() => {{}}, 1000)",
            serde_json::to_string(&descendant).unwrap()
        );
        let gateway = Gateway::start(fx.fake(&script));
        let mut status = gateway.status();
        assert!(matches!(
            next_status(&mut status, starting).await,
            GatewayStatus::Connected { .. }
        ));
        let ready = tokio::time::timeout(Duration::from_secs(5), async {
            while std::fs::read_to_string(&pid_file).map_or(true, |s| s.is_empty()) {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        });
        ready.await.expect("descendant should start");
        let descendant: u32 = std::fs::read_to_string(&pid_file).unwrap().parse().unwrap();

        gateway.shutdown().await;
        let survived = alive_probe(descendant);
        kill_if_alive(descendant);

        assert!(!survived, "descendant {descendant} outlived shutdown");
    }

    #[tokio::test]
    async fn hello_carrying_the_token_is_rejected_without_echoing_it() {
        for overrides in [
            // 解析失败的 Hello
            "{ type: env.TOKEN_ECHO }",
            "{ capabilities: env.TOKEN_ECHO }",
            // 认证通过、形状合法，但元数据里带着 token
            "{ nodeVersion: env.TOKEN_ECHO }",
            "{ capabilities: { agentProviders: ['pi', 'x-' + env.TOKEN_ECHO] } }",
        ] {
            let fx = fixture();
            let token_file = fx.app_data.join("token");
            let script = format!(
                "require('node:fs').writeFileSync({token_file:?}, env.{ENV_TOKEN}); env.TOKEN_ECHO = env.{ENV_TOKEN}; hello({overrides})"
            );
            let gateway = Gateway::start(fx.fake(&script));
            let mut status = gateway.status();
            let settled = next_status(&mut status, starting).await;
            gateway.shutdown().await;
            let token = std::fs::read_to_string(&token_file).unwrap();

            assert!(
                matches!(
                    &settled,
                    GatewayStatus::Failed {
                        failure: GatewayFailure::Rejected {
                            reason: RejectReason::MalformedHello { .. }
                        }
                    }
                ),
                "{overrides}: {settled:?}"
            );
            let host_log = format!("{settled:?}");
            let ui_payload = serde_json::to_string(&settled).unwrap();
            for exposed in [&host_log, &ui_payload, &fx.log()] {
                assert!(
                    !exposed.contains(&token),
                    "{overrides}: token leaked into {exposed}"
                );
            }
        }
    }

    #[tokio::test]
    async fn the_gateway_inherits_no_host_environment() {
        let fx = fixture();
        let env_file = fx.app_data.join("env.json");
        let script = format!(
            "require('node:fs').writeFileSync({env_file:?}, JSON.stringify(Object.keys(process.env).sort())); hello({{}})"
        );
        let gateway = Gateway::start(fx.fake(&script));
        let mut status = gateway.status();
        next_status(&mut status, starting).await;
        gateway.shutdown().await;

        let keys: Vec<String> =
            serde_json::from_str(&std::fs::read_to_string(&env_file).unwrap()).unwrap();
        // macOS 在进程启动时自行补上文本编码变量，不来自宿主环境。
        let keys: Vec<String> = keys
            .into_iter()
            .filter(|k| k != "__CF_USER_TEXT_ENCODING")
            .collect();
        assert_eq!(
            keys,
            vec![ENV_SOCKET, ENV_TOKEN, ENV_INSTANCE, "HOME"]
                .into_iter()
                .map(String::from)
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>()
        );
        assert!(
            std::env::vars().count() > keys.len(),
            "the test process itself has more variables"
        );
    }

    #[tokio::test]
    async fn after_the_handshake_host_frames_reach_the_gateway_and_its_frames_reach_the_host() {
        let fx = fixture();
        // 假 Gateway：收到 startRun 后回报开始，再回一条输出。
        let script = r"const s = hello({}); let buf = '';
            s.on('data', (d) => {
              buf += d;
              for (const line of buf.split('\n').slice(0, -1)) {
                const f = JSON.parse(line);
                if (f.type === 'startRun') {
                  s.write(JSON.stringify({ type: 'runEvent', runId: f.runId, seq: 1, event: { type: 'started' } }) + '\n');
                  s.write(JSON.stringify({ type: 'runEvent', runId: f.runId, seq: 2, event: { type: 'output', delta: f.input } }) + '\n');
                }
              }
              buf = buf.slice(buf.lastIndexOf('\n') + 1);
            });
            setInterval(() => {}, 1000)";
        let gateway = Gateway::start(fx.fake(script));
        let mut frames = gateway.take_frames().unwrap();
        let mut status = gateway.status();
        assert!(matches!(
            next_status(&mut status, starting).await,
            GatewayStatus::Connected { .. }
        ));

        gateway
            .link()
            .send(HostFrame::StartRun {
                run_id: "run-1".into(),
                provider: "pi-sdk".into(),
                workspace_root: "/tmp".into(),
                provider_state_dir: fx
                    .area
                    .provider_dir("pi-sdk", "ws-1")
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .to_owned(),
                input: "hello".into(),
                context: durio_protocol::control::RunContext {
                    instructions: vec![],
                    project_facts: None,
                    history: vec![],
                },
                model: Box::new(durio_protocol::control::RunModel {
                    id: "m".into(),
                    api: "openai-responses".into(),
                    base_url: "http://127.0.0.1:1/runs/run-1/v1".into(),
                    relay_token: "t".into(),
                    limits: crate::model_service::ADAPTER_LIMITS,
                }),
                tool_output_token: "r".into(),
            })
            .unwrap();
        let first = tokio::time::timeout(Duration::from_secs(5), frames.recv())
            .await
            .unwrap();
        let second = tokio::time::timeout(Duration::from_secs(5), frames.recv())
            .await
            .unwrap();
        gateway.shutdown().await;

        assert_eq!(
            first,
            Some(GatewayFrame::RunEvent {
                run_id: "run-1".into(),
                seq: 1,
                event: durio_protocol::control::RunEvent::Started,
            })
        );
        assert_eq!(
            second,
            Some(GatewayFrame::RunEvent {
                run_id: "run-1".into(),
                seq: 2,
                event: durio_protocol::control::RunEvent::Output {
                    delta: "hello".into()
                },
            })
        );
    }

    #[tokio::test]
    async fn a_frame_that_breaks_the_protocol_after_the_handshake_disconnects_the_gateway() {
        let fx = fixture();
        let gateway = Gateway::start(fx.fake(
            r#"const s = hello({}); setTimeout(() => s.write('{"type":"bogus"}\n'), 200); setInterval(() => {}, 1000)"#,
        ));
        let mut status = gateway.status();
        assert!(matches!(
            next_status(&mut status, starting).await,
            GatewayStatus::Connected { .. }
        ));

        let after = next_status(&mut status, connected).await;
        gateway.shutdown().await;

        assert!(
            matches!(&after, GatewayStatus::Disconnected { detail } if detail.contains("不合协议")),
            "{after:?}"
        );
    }

    #[tokio::test]
    async fn frames_cannot_be_sent_once_the_gateway_is_gone() {
        let fx = fixture();
        let gateway = Gateway::start(fx.fake("process.exit(3)"));
        let link = gateway.link();
        let mut status = gateway.status();
        next_status(&mut status, starting).await;
        gateway.shutdown().await;

        assert!(
            link.send(HostFrame::AbortRun {
                run_id: "r".into(),
                reason: "x".into()
            })
            .is_err()
        );
    }

    #[tokio::test]
    async fn spawn_failure_releases_the_control_socket_and_a_retry_connects() {
        let fx = fixture();
        let not_executable = fx.app_data.join("not-executable");
        std::fs::write(&not_executable, "not a program").unwrap();
        let gateway = Gateway::start(GatewayLaunch {
            program: not_executable,
            ..fx.launch()
        });
        let mut status = gateway.status();

        assert!(matches!(
            next_status(&mut status, starting).await,
            GatewayStatus::Failed {
                failure: GatewayFailure::SpawnFailed { .. }
            }
        ));
        gateway.shutdown().await;
        assert!(
            !fx.app_data.join("run/gateway.sock").exists(),
            "spawn failure left the socket behind"
        );

        let retry = Gateway::start(fx.launch());
        let mut status = retry.status();
        assert!(matches!(
            next_status(&mut status, starting).await,
            GatewayStatus::Connected { .. }
        ));
        retry.shutdown().await;
    }

    #[tokio::test]
    async fn both_output_streams_reach_the_log_as_complete_records() {
        let fx = fixture();
        let script = "for (let i = 0; i < 300; i++) { \
             require('node:fs').writeSync(1, `out-${i}-${'x'.repeat(200)}\\n`); \
             require('node:fs').writeSync(2, `err-${i}-${'y'.repeat(200)}\\n`); \
           } process.exit(0)";
        let gateway = Gateway::start(fx.fake(script));
        let mut status = gateway.status();
        next_status(&mut status, starting).await;
        gateway.shutdown().await;

        let records: Vec<serde_json::Value> = fx
            .log()
            .lines()
            .map(|l| serde_json::from_str(l).expect("every log line is one JSON record"))
            .collect();
        for (stream, prefix, pad) in [("stdout", "out", 'x'), ("stderr", "err", 'y')] {
            let lines: Vec<String> = records
                .iter()
                .filter(|r| r["stream"] == stream)
                .map(|r| r["line"].as_str().unwrap().to_owned())
                .collect();
            let expected: Vec<String> = (0..300)
                .map(|i| format!("{prefix}-{i}-{}", pad.to_string().repeat(200)))
                .collect();
            assert_eq!(
                lines, expected,
                "{stream} records incomplete or out of order"
            );
        }
    }

    #[tokio::test]
    async fn every_published_status_carries_a_newer_revision() {
        let fx = fixture();
        let gateway = Gateway::start(fx.fake("hello({}); setTimeout(() => process.exit(0), 300)"));
        let mut rx = gateway.status();
        let mut seen = vec![rx.borrow_and_update().clone()];
        while !matches!(
            seen.last().unwrap().status,
            GatewayStatus::Disconnected { .. }
        ) {
            tokio::time::timeout(Duration::from_secs(15), rx.changed())
                .await
                .unwrap()
                .unwrap();
            seen.push(rx.borrow_and_update().clone());
        }
        gateway.shutdown().await;

        let revisions: Vec<u64> = seen.iter().map(|u| u.revision).collect();
        assert!(
            revisions.windows(2).all(|w| w[0] < w[1]),
            "revisions {revisions:?}"
        );
    }

    #[tokio::test]
    async fn a_gateway_that_exits_on_terminate_is_not_killed_and_shutdown_returns_promptly() {
        let fx = fixture();
        let marker = fx.app_data.join("cooperative-exit");
        let script = format!(
            "hello({{}}); process.on('SIGTERM', () => setTimeout(() => {{ require('node:fs').writeFileSync({marker:?}, 'done'); process.exit(0); }}, 200)); setInterval(() => {{}}, 1000)"
        );
        let gateway = Gateway::start(fx.fake(&script));
        let mut status = gateway.status();
        assert!(matches!(
            next_status(&mut status, starting).await,
            GatewayStatus::Connected { .. }
        ));

        let started = std::time::Instant::now();
        gateway.shutdown().await;
        let took = started.elapsed();

        assert!(
            marker.exists(),
            "the gateway should finish its own SIGTERM handling"
        );
        assert!(
            took < Duration::from_millis(1500),
            "shutdown waited {took:?} after the group was gone"
        );
    }

    #[tokio::test]
    async fn the_log_writer_finishes_once_both_streams_close() {
        let fx = fixture();
        let mut child = tokio::process::Command::new("/bin/sh")
            .args(["-c", "echo out-line; echo err-line >&2"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let writer = write_log(
            child.stdout.take().unwrap(),
            child.stderr.take().unwrap(),
            child.id().unwrap(),
            fx.area.logs().gateway.clone(),
            "unused-token".into(),
        );
        child.wait().await.unwrap();

        tokio::time::timeout(Duration::from_secs(2), writer)
            .await
            .expect("log writer should end after both streams close")
            .unwrap()
            .unwrap();
        let log = fx.log();
        assert!(
            log.contains("\"line\":\"out-line\"") && log.contains("\"line\":\"err-line\""),
            "{log}"
        );
    }

    #[tokio::test]
    async fn a_child_log_rolls_at_ten_megabytes_and_keeps_at_most_ten_files() {
        const LOG_BYTES: u64 = 10 * 1024 * 1024;
        let fx = fixture();
        let active = fx.area.logs().gateway.path().to_path_buf();
        std::fs::create_dir_all(active.parent().unwrap()).unwrap();
        std::fs::File::create(&active)
            .unwrap()
            .set_len(LOG_BYTES)
            .unwrap();
        let oldest = active.with_extension("log.9");
        std::fs::write(&oldest, b"oldest archive\n").unwrap();

        let mut child = tokio::process::Command::new("/bin/sh")
            .args(["-c", "echo most-recent-event"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let writer = write_log(
            child.stdout.take().unwrap(),
            child.stderr.take().unwrap(),
            child.id().unwrap(),
            fx.area.logs().gateway.clone(),
            "synthetic-token".into(),
        );
        child.wait().await.unwrap();
        writer.await.unwrap().unwrap();

        assert!(
            active.metadata().unwrap().len() < LOG_BYTES,
            "child log never rolled at its cap"
        );
        assert!(
            std::fs::read_to_string(&active)
                .unwrap()
                .contains("most-recent-event")
        );
        assert_eq!(
            active.with_extension("log.1").metadata().unwrap().len(),
            LOG_BYTES
        );
        assert!(
            !oldest.exists(),
            "rotation drops the tenth archive so one process keeps at most ten files"
        );
    }

    #[tokio::test]
    async fn child_logs_remove_authorization_fields_before_writing_to_disk() {
        let fx = fixture();
        let gateway = Gateway::start(fx.fake(
            r#"console.error(JSON.stringify({ event: 'fixture-upstream', headers: { Authorization: 'Bearer synthetic-secret-never-exported' } }));
               console.log('unrelated public line');
               process.exit(7)"#,
        ));
        let mut status = gateway.status();
        assert!(matches!(
            next_status(&mut status, starting).await,
            GatewayStatus::Failed { .. }
        ));
        gateway.shutdown().await;

        let log = fx.log();
        assert!(
            !log.contains("synthetic-secret-never-exported"),
            "an Authorization value reached the persistent child log"
        );
        assert!(log.contains("fixture-upstream") && log.contains("[REDACTED]"));
        assert!(log.contains("unrelated public line"));
    }

    #[test]
    fn the_log_writer_ends_only_after_its_last_line_is_on_disk() {
        // tokio 的文件写入在阻塞线程池里完成：只给一个阻塞线程并占住它，没等到的写入必然还没落盘。
        let runtime = tokio::runtime::Builder::new_current_thread()
            .max_blocking_threads(1)
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let fx = fixture();
            let mut child = tokio::process::Command::new("/bin/sh")
                .args(["-c", "read go; echo out-line"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            let mut writer = write_log(
                child.stdout.take().unwrap(),
                child.stderr.take().unwrap(),
                child.id().unwrap(),
                fx.area.logs().gateway.clone(),
                "unused-token".into(),
            );
            while !fx.area.logs().gateway.path().exists() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            // 日志文件已打开；之后的写入排在占住唯一阻塞线程的任务后面。
            let (release, held) = std::sync::mpsc::channel::<()>();
            let _blocker = tokio::task::spawn_blocking(move || held.recv());
            let mut stdin = child.stdin.take().unwrap();
            stdin.write_all(b"go\n").await.unwrap();
            drop(stdin);
            child.wait().await.unwrap();

            // 写入者在阻塞线程被占住时就结束，说明它没等最后一行落盘；
            // 否则它一直等着，放开阻塞线程后再看它结束时的文件。
            let log = match tokio::time::timeout(Duration::from_millis(500), &mut writer).await {
                Ok(ended) => {
                    ended.unwrap().unwrap();
                    fx.log()
                }
                Err(_) => {
                    drop(release);
                    writer.await.unwrap().unwrap();
                    fx.log()
                }
            };
            assert!(
                log.contains("\"line\":\"out-line\""),
                "the log writer ended before its last line reached the file: {log:?}"
            );
        });
    }

    #[test]
    fn shutdown_returns_only_after_every_line_the_gateway_printed_is_in_the_log() {
        // 同上占住唯一的阻塞线程：Gateway 的最后一行写不进文件，日志写入者就结束不了。
        let runtime = tokio::runtime::Builder::new_current_thread()
            .max_blocking_threads(1)
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let fx = fixture();
            let go = fx.app_data.join("go");
            let script = format!(
                "const fs = require('node:fs');
                 const wait = setInterval(() => {{
                   if (!fs.existsSync({go:?})) return;
                   clearInterval(wait);
                   fs.writeSync(1, 'last-line\\n');
                   process.exit(0);
                 }}, 5)"
            );
            let gateway = Gateway::start(fx.fake(&script));
            while !fx.area.logs().gateway.path().exists() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            let (release, held) = std::sync::mpsc::channel::<()>();
            let _blocker = tokio::task::spawn_blocking(move || held.recv());
            std::fs::write(&go, "").unwrap();
            let mut status = gateway.status();
            assert!(matches!(
                next_status(&mut status, starting).await,
                GatewayStatus::Failed {
                    failure: GatewayFailure::ExitedBeforeHandshake { .. }
                }
            ));

            // 进程组已自行退出、收束立即完成。阻塞线程仍被占住时 shutdown 就返回，说明它没等日志写完；
            // 否则它一直等着，放开阻塞线程后再看它返回时的文件。
            let mut shutdown = std::pin::pin!(gateway.shutdown());
            let log = match tokio::time::timeout(Duration::from_secs(3), &mut shutdown).await {
                Ok(report) => {
                    assert!(report.problems().is_empty(), "{report:?}");
                    fx.log()
                }
                Err(_) => {
                    drop(release);
                    let report = shutdown.await;
                    assert!(report.problems().is_empty(), "{report:?}");
                    fx.log()
                }
            };
            assert!(
                log.contains("\"line\":\"last-line\""),
                "shutdown returned before the gateway's last line reached the log: {log:?}"
            );
        });
    }

    #[tokio::test]
    async fn terminate_kills_only_a_group_that_ignores_terminate() {
        let platform = durio_platform::current();
        for (ignores_term, expected, exit) in [
            (false, Collected::OnTerminate, ExitCause::Signal(15)),
            (true, Collected::AfterKill, ExitCause::Signal(9)),
        ] {
            let mut process = BoundedChild::ready(ignores_term).await;
            let collected = terminate(&platform, &mut process.child, process.pid).await;
            process.assert_exit(exit).await;
            assert_eq!(collected, expected);
        }
    }

    /// 信号真实送达后，第一次成员观测被拒绝；随后只在组长真实退出的基础上重核整组。
    #[tokio::test]
    async fn terminate_rechecks_the_owned_exit_after_a_probe_denial() {
        let mut results = Vec::new();
        for (ignores_term, signal, expected, exit) in [
            (
                false,
                GroupSignal::Terminate,
                Collected::OnTerminate,
                ExitCause::Signal(15),
            ),
            (
                true,
                GroupSignal::Kill,
                Collected::AfterKill,
                ExitCause::Signal(9),
            ),
        ] {
            let mut process = BoundedChild::ready(ignores_term).await;
            let platform = ProbeDenied::new(Some(signal));
            let collected = terminate(&platform, &mut process.child, process.pid).await;
            process.assert_exit(exit).await;
            assert!(platform.denied.load(std::sync::atomic::Ordering::SeqCst));
            results.push((collected, expected));
        }
        assert_eq!(
            results.iter().map(|r| r.0).collect::<Vec<_>>(),
            results.iter().map(|r| r.1).collect::<Vec<_>>(),
            "a confirmed exit must retain the actual signal fact"
        );
    }

    #[tokio::test]
    async fn terminate_refuses_a_group_without_its_owned_child() {
        let mut results = Vec::new();
        for reaped in [false, true] {
            let mut child = BoundedChild::ready(false).await;
            if reaped {
                child.release().await;
            }
            // 故意传另一个仍归本测试所有的组号，避免旧实现的 RED 向未知 PID 发信号。
            let mut other = BoundedChild::ready(true).await;
            let platform = ProbeDenied::new(Some(GroupSignal::Terminate));
            let stopped = terminate(&platform, &mut child.child, other.pid).await;
            other.release().await;
            if !reaped {
                child.release().await;
            }
            results.push((stopped, platform.signals.into_inner().unwrap()));
        }
        assert!(
            results.iter().all(|r| r.1.is_empty()),
            "a reaped or different child does not own this group: {results:?}"
        );
        assert!(
            results
                .iter()
                .all(|r| r.0 == Collected::Unconfirmed(std::io::ErrorKind::NotFound))
        );
    }

    #[tokio::test]
    async fn terminate_does_not_signal_when_the_os_cannot_confirm_child_ownership() {
        let mut process = BoundedChild::ready(true).await;
        let mut platform = ProbeDenied::new(Some(GroupSignal::Terminate));
        platform.ownership_error = Some(std::io::ErrorKind::PermissionDenied);
        let stopped = terminate(&platform, &mut process.child, process.pid).await;
        process.release().await;
        assert_eq!(
            stopped,
            Collected::Unconfirmed(std::io::ErrorKind::PermissionDenied)
        );
        assert!(
            platform.signals.into_inner().unwrap().is_empty(),
            "an unverified child cannot pin a signal target"
        );
    }

    #[tokio::test]
    async fn owned_exit_observation_waits_without_reaping_and_can_be_cancelled() {
        let mut process = BoundedChild::ready(false).await;
        let platform = durio_platform::current();
        let mut observed = Box::pin(observe_child_exit(&platform, process.pid));
        assert!(
            tokio::time::timeout(Duration::from_millis(20), &mut observed)
                .await
                .is_err(),
            "a live ready child has not exited"
        );
        drop(observed);
        std::fs::write(process.files.path().join("release"), "release").unwrap();
        tokio::time::timeout(KILL_WAIT, observe_child_exit(&platform, process.pid))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(process.child.id(), Some(process.pid));
        assert!(
            platform.child_exited(process.pid).unwrap(),
            "the exited child is still waitable"
        );
        process.assert_exit(ExitCause::Code(0)).await;
    }

    /// 两个真实退出入口分别执行，失败不会阻止另一入口被检查。
    #[tokio::test]
    async fn an_exit_before_handshake_collects_its_finite_descendant() {
        exited_gateway_collects_descendant(false).await;
    }

    #[tokio::test]
    async fn an_exit_after_channel_close_collects_its_finite_descendant() {
        exited_gateway_collects_descendant(true).await;
    }

    async fn exited_gateway_collects_descendant(connected_first: bool) {
        let fx = fixture();
        let directory = &fx.app_data;
        let script = format!(
            "const fs = require('node:fs');
             setTimeout(() => {{ fs.writeFileSync({directory:?} + '/leader-expired', 'deadline'); process.exit(92); }}, 12000);
             function startChild() {{
               const child = require('node:child_process').spawn(process.execPath, ['-e', {}, 'ignore'],
                 {{ cwd: {directory:?}, stdio: ['ignore', 'ignore', 'ignore', 'ipc'] }});
               child.once('message', () => setInterval(() => {{
                 if (fs.existsSync({directory:?} + '/leader-exit')) process.exit(7);
               }}, 5));
             }}
             {}",
            serde_json::to_string(BOUNDED_CHILD_SCRIPT).unwrap(),
            if connected_first { "hello({}).once('data', startChild)" } else { "startChild()" },
        );
        let gateway = Gateway::start(fx.fake(&script));
        let mut status = gateway.status();
        if connected_first {
            assert!(matches!(
                next_status(&mut status, starting).await,
                GatewayStatus::Connected { .. }
            ));
        }
        let descendant = written_pid(&directory.join("ready")).await;
        std::fs::write(directory.join("leader-exit"), "exit").unwrap();
        let exit = next_status(
            &mut status,
            if connected_first { connected } else { starting },
        )
        .await;
        gateway.shutdown().await;
        let survived = durio_platform::current()
            .running_process(descendant)
            .unwrap()
            .is_some();
        let expired =
            directory.join("expired").exists() || directory.join("leader-expired").exists();
        // 失败路径也经文件正常释放后代；只读轮询，不以未知 PID 信号清理。
        std::fs::write(directory.join("release"), "release").unwrap();
        tokio::time::timeout(KILL_WAIT, async {
            while durio_platform::current()
                .running_process(descendant)
                .unwrap()
                .is_some()
            {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap();
        assert!(
            !expired,
            "natural fixture expiry is not successful collection"
        );
        assert!(
            !survived,
            "an exited gateway's finite descendant outlived collection (connected={connected_first})"
        );
        let reported_exit = match exit {
            GatewayStatus::Failed {
                failure: GatewayFailure::ExitedBeforeHandshake { exit },
            } => exit,
            GatewayStatus::Disconnected { detail } => detail,
            other => panic!("expected the real leader exit, got {other:?}"),
        };
        assert!(
            reported_exit.contains("退出码 7"),
            "the descendant's collection signal cannot replace the leader's real exit: {reported_exit}"
        );
    }

    #[tokio::test]
    async fn an_unconfirmed_collection_still_drains_a_log_that_finishes_within_its_bound() {
        let mut process = BoundedChild::ready(false).await;
        let marker = process.files.path().join("last-log-line");
        let output = marker.clone();
        let (finished, done) = oneshot::channel();
        tokio::time::pause();
        let log = tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(25)).await;
            std::fs::write(output, "last line").unwrap();
            let _ = finished.send(());
            Ok(())
        });
        finish_collection(
            &durio_platform::current(),
            &mut process.child,
            process.pid,
            log,
            Some(Collected::Unconfirmed(std::io::ErrorKind::PermissionDenied)),
        )
        .await;
        let drained_before_return = marker.exists();
        tokio::time::resume();
        tokio::time::timeout(KILL_WAIT, done)
            .await
            .unwrap()
            .unwrap();
        process.release().await;
        assert!(
            drained_before_return,
            "an uncertain group must still allow its finite log drain to finish"
        );
        assert_eq!(std::fs::read_to_string(marker).unwrap(), "last line");
    }

    /// 夹具只有一个进程；TERM handler 就绪之后才交出 pid。到期会写标记且以 91 退出，绝不算收束成功。
    struct BoundedChild {
        child: Child,
        pid: u32,
        files: tempfile::TempDir,
    }

    impl BoundedChild {
        async fn ready(ignores_term: bool) -> Self {
            let files = tempfile::Builder::new()
                .prefix("gateway-collection-")
                .tempdir_in(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target"))
                .unwrap();
            let mut command = tokio::process::Command::new(
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../sidecars/node/bin/node"),
            );
            command
                .args([
                    "-e",
                    BOUNDED_CHILD_SCRIPT,
                    if ignores_term { "ignore" } else { "cooperate" },
                ])
                .current_dir(files.path())
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            durio_platform::current().own_process_group(&mut command);
            let child = command.spawn().unwrap();
            let process = Self {
                pid: child.id().unwrap(),
                child,
                files,
            };
            tokio::time::timeout(Duration::from_secs(5), async {
                while !process.files.path().join("ready").exists() {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
            })
            .await
            .expect("the finite child installed its TERM policy");
            process
        }

        async fn assert_exit(&mut self, expected: ExitCause) {
            let exit = tokio::time::timeout(KILL_WAIT, self.child.wait())
                .await
                .expect("collection must exit before fixture release or deadline")
                .unwrap();
            assert!(
                !self.files.path().join("expired").exists(),
                "natural fixture deadline is not collection"
            );
            assert_eq!(durio_platform::current().exit_cause(exit), expected);
        }

        async fn release(&mut self) {
            std::fs::write(self.files.path().join("release"), "release").unwrap();
            self.assert_exit(ExitCause::Code(0)).await;
        }
    }

    impl Drop for BoundedChild {
        fn drop(&mut self) {
            // 断言失败同样通知单进程自行退出；进程也有独立硬截止，不用清理组信号。
            let _ = std::fs::write(self.files.path().join("release"), "release");
        }
    }

    /// 票 59：macOS 上一次 killpg 会漏掉与它同时正在 fork 出来的子进程（见 deliveries/p1-fix-supervisor-stop-flake）。
    /// 这里的平台让组里一个成员躲过第一次强制终止：收束要再发，直到组里没有运行中的成员才报告已收束。
    #[tokio::test]
    async fn terminate_keeps_killing_until_a_member_that_escaped_the_first_kill_is_gone() {
        let mut process = BoundedChild::ready(false).await;
        let platform = Escapee {
            group: process.pid,
            kills: Default::default(),
        };

        let collected = terminate(&platform, &mut process.child, process.pid).await;
        process.release().await;

        assert_eq!(collected, Collected::AfterKill);
        assert!(
            *platform.kills.lock().unwrap() >= 2,
            "killed again after the escape"
        );
    }

    /// 组里只有一个（虚构的）成员：忽略 SIGTERM，躲过第一次 SIGKILL，第二次才消失。
    struct Escapee {
        group: u32,
        kills: std::sync::Mutex<u32>,
    }

    impl Escapee {
        fn running(&self) -> bool {
            *self.kills.lock().unwrap() < 2
        }
    }

    impl Platform for Escapee {
        fn signal_process_group(&self, _leader: u32, signal: GroupSignal) -> std::io::Result<bool> {
            if signal == GroupSignal::Kill {
                *self.kills.lock().unwrap() += 1;
            }
            Ok(self.running())
        }
        fn process_group_alive(&self, _leader: u32) -> std::io::Result<bool> {
            Ok(self.running())
        }
        fn process_group_members(&self, _group: u32) -> std::io::Result<Vec<u32>> {
            Ok(if self.running() {
                vec![1_000_001]
            } else {
                vec![]
            })
        }
        fn running_process(
            &self,
            pid: u32,
        ) -> std::io::Result<Option<durio_platform::RunningProcess>> {
            Ok(self.running().then_some(durio_platform::RunningProcess {
                identity: durio_platform::ProcessIdentity {
                    pid,
                    started_micros: 1,
                },
                group: self.group,
            }))
        }
        fn exit_cause(&self, status: std::process::ExitStatus) -> ExitCause {
            durio_platform::current().exit_cause(status)
        }
        fn child_exited(&self, _pid: u32) -> std::io::Result<bool> {
            Ok(!self.running())
        }
        fn wait_child_exited(&self, _pid: u32) -> std::io::Result<()> {
            unreachable!()
        }
        fn node_executable(&self, _: &Path) -> PathBuf {
            unreachable!()
        }
        fn create_private_dir(&self, _: &Path) -> std::io::Result<()> {
            unreachable!()
        }
        fn exclude_from_backup(&self, _: &Path) -> std::io::Result<()> {
            unreachable!()
        }
        fn own_process_group(&self, _: &mut tokio::process::Command) {
            unreachable!()
        }
        fn own_session(&self, _: &mut tokio::process::Command, _: bool, _: std::os::fd::OwnedFd) {
            unreachable!()
        }
        fn session_members(&self, _: u32) -> std::io::Result<Vec<u32>> {
            unreachable!()
        }
        fn listening_sockets(&self, _: u32) -> std::io::Result<Vec<std::net::SocketAddr>> {
            unreachable!()
        }
        fn signal_process(&self, _: u32, _: GroupSignal) -> std::io::Result<bool> {
            unreachable!()
        }
        fn open_terminal(&self, _: u16, _: u16) -> std::io::Result<durio_platform::Terminal> {
            unreachable!()
        }
        fn resize_terminal(
            &self,
            _: std::os::fd::BorrowedFd<'_>,
            _: u16,
            _: u16,
        ) -> std::io::Result<()> {
            unreachable!()
        }
        fn user_home(&self) -> std::io::Result<PathBuf> {
            unreachable!()
        }
        fn login_shell(&self) -> std::io::Result<PathBuf> {
            unreachable!()
        }
        fn user_id(&self) -> u32 {
            unreachable!()
        }
        fn credential_store(&self, _: &Path) -> PathBuf {
            unreachable!()
        }
        fn system_location(&self, _: &Path) -> Option<durio_platform::SystemLocation> {
            unreachable!()
        }
        fn access_failure(&self, _: &std::io::Error) -> durio_platform::AccessFailure {
            unreachable!()
        }
        fn directory_identity(
            &self,
            _: &Path,
            _: &std::fs::Metadata,
        ) -> std::io::Result<durio_platform::Identified> {
            unreachable!()
        }
        fn open_externally(&self, _: &Path, _: bool) -> std::io::Result<()> {
            unreachable!()
        }
        fn rename_exclusive(&self, _: &Path, _: &Path) -> std::io::Result<()> {
            unreachable!()
        }
        fn move_to_trash(&self, _: &Path) -> std::io::Result<()> {
            unreachable!()
        }
    }

    /// 信号照常送达、但组探测总被拒绝（如沙箱禁止发信号时的 EPERM）的平台。
    struct ProbeDenied {
        after: Option<GroupSignal>,
        signals: std::sync::Mutex<Vec<GroupSignal>>,
        denied: std::sync::atomic::AtomicBool,
        exit_observation_deferred: std::sync::atomic::AtomicBool,
        ownership_error: Option<std::io::ErrorKind>,
    }

    impl ProbeDenied {
        fn new(after: Option<GroupSignal>) -> Self {
            Self {
                after,
                signals: Default::default(),
                denied: Default::default(),
                exit_observation_deferred: Default::default(),
                ownership_error: None,
            }
        }
    }

    impl Platform for ProbeDenied {
        fn node_executable(&self, sidecars: &Path) -> PathBuf {
            durio_platform::current().node_executable(sidecars)
        }
        fn create_private_dir(&self, dir: &Path) -> std::io::Result<()> {
            durio_platform::current().create_private_dir(dir)
        }
        fn exclude_from_backup(&self, path: &Path) -> std::io::Result<()> {
            durio_platform::current().exclude_from_backup(path)
        }
        fn own_process_group(&self, command: &mut tokio::process::Command) {
            durio_platform::current().own_process_group(command);
        }
        fn own_session(&self, _: &mut tokio::process::Command, _: bool, _: std::os::fd::OwnedFd) {
            unreachable!()
        }
        fn session_members(&self, _: u32) -> std::io::Result<Vec<u32>> {
            unreachable!()
        }
        fn listening_sockets(&self, _: u32) -> std::io::Result<Vec<std::net::SocketAddr>> {
            unreachable!()
        }
        fn signal_process(&self, _: u32, _: GroupSignal) -> std::io::Result<bool> {
            unreachable!()
        }
        fn open_terminal(&self, _: u16, _: u16) -> std::io::Result<durio_platform::Terminal> {
            unreachable!()
        }
        fn resize_terminal(
            &self,
            _: std::os::fd::BorrowedFd<'_>,
            _: u16,
            _: u16,
        ) -> std::io::Result<()> {
            unreachable!()
        }
        fn signal_process_group(&self, leader: u32, signal: GroupSignal) -> std::io::Result<bool> {
            self.signals.lock().unwrap().push(signal);
            durio_platform::current().signal_process_group(leader, signal)
        }
        fn process_group_alive(&self, leader: u32) -> std::io::Result<bool> {
            if self.after.is_none() {
                return Err(std::io::ErrorKind::PermissionDenied.into());
            }
            durio_platform::current().process_group_alive(leader)
        }
        fn process_group_members(&self, group: u32) -> std::io::Result<Vec<u32>> {
            if self.after.is_none()
                || (self.signals.lock().unwrap().contains(&self.after.unwrap())
                    && !self.denied.swap(true, std::sync::atomic::Ordering::SeqCst))
            {
                return Err(std::io::ErrorKind::PermissionDenied.into());
            }
            durio_platform::current().process_group_members(group)
        }
        fn exited_member(
            &self,
            pid: u32,
            group: u32,
        ) -> std::io::Result<Option<durio_platform::ProcessIdentity>> {
            durio_platform::current().exited_member(pid, group)
        }
        fn running_process(
            &self,
            pid: u32,
        ) -> std::io::Result<Option<durio_platform::RunningProcess>> {
            durio_platform::current().running_process(pid)
        }
        fn child_exited(&self, pid: u32) -> std::io::Result<bool> {
            if let Some(kind) = self.ownership_error {
                return Err(kind.into());
            }
            // 内核退出窗口至少跨一次观察：只延迟 true，从不捏造真实退出。
            if self
                .after
                .is_some_and(|signal| self.signals.lock().unwrap().contains(&signal))
                && !self
                    .exit_observation_deferred
                    .swap(true, std::sync::atomic::Ordering::SeqCst)
            {
                return Ok(false);
            }
            durio_platform::current().child_exited(pid)
        }
        fn wait_child_exited(&self, pid: u32) -> std::io::Result<()> {
            durio_platform::current().wait_child_exited(pid)
        }
        fn exit_cause(&self, status: std::process::ExitStatus) -> ExitCause {
            durio_platform::current().exit_cause(status)
        }
        fn user_home(&self) -> std::io::Result<PathBuf> {
            durio_platform::current().user_home()
        }
        fn login_shell(&self) -> std::io::Result<PathBuf> {
            durio_platform::current().login_shell()
        }
        fn user_id(&self) -> u32 {
            durio_platform::current().user_id()
        }
        fn credential_store(&self, home: &Path) -> PathBuf {
            durio_platform::current().credential_store(home)
        }
        fn system_location(&self, real: &Path) -> Option<durio_platform::SystemLocation> {
            durio_platform::current().system_location(real)
        }
        fn access_failure(&self, error: &std::io::Error) -> durio_platform::AccessFailure {
            durio_platform::current().access_failure(error)
        }
        fn directory_identity(
            &self,
            dir: &Path,
            metadata: &std::fs::Metadata,
        ) -> std::io::Result<durio_platform::Identified> {
            durio_platform::current().directory_identity(dir, metadata)
        }
        fn open_externally(&self, path: &Path, reveal: bool) -> std::io::Result<()> {
            durio_platform::current().open_externally(path, reveal)
        }
        fn rename_exclusive(&self, from: &Path, to: &Path) -> std::io::Result<()> {
            durio_platform::current().rename_exclusive(from, to)
        }
        fn move_to_trash(&self, path: &Path) -> std::io::Result<()> {
            durio_platform::current().move_to_trash(path)
        }
    }

    #[tokio::test]
    async fn a_group_that_cannot_be_probed_is_not_reported_as_collected() {
        for exited in [false, true] {
            let mut process = BoundedChild::ready(false).await;
            if exited {
                std::fs::write(process.files.path().join("release"), "release").unwrap();
                tokio::time::timeout(
                    KILL_WAIT,
                    observe_child_exit(&durio_platform::current(), process.pid),
                )
                .await
                .unwrap()
                .unwrap();
                assert_eq!(
                    process.child.id(),
                    Some(process.pid),
                    "exit observation must not reap the group leader"
                );
            }
            let platform = ProbeDenied::new(None);
            let collected = terminate(&platform, &mut process.child, process.pid).await;
            if !exited {
                assert!(
                    durio_platform::current()
                        .running_process(process.pid)
                        .unwrap()
                        .is_some()
                );
                process.release().await;
            } else {
                process.assert_exit(ExitCause::Code(0)).await;
            }
            assert_eq!(
                collected,
                Collected::Unconfirmed(std::io::ErrorKind::PermissionDenied),
                "leader exit alone does not prove the unobservable group is collected"
            );
            assert!(platform.signals.into_inner().unwrap().is_empty());
        }
    }

    // ---- 票 72：运行中崩溃后的退避重启 ----

    fn quick(delays_ms: &[u64], limit: usize) -> RestartPolicy {
        RestartPolicy {
            delays: delays_ms
                .iter()
                .copied()
                .map(Duration::from_millis)
                .collect(),
            window: Duration::from_secs(60),
            limit,
        }
    }

    #[test]
    fn crashes_back_off_one_two_four_eight_seconds_and_the_sixth_within_five_minutes_stops_restarting()
     {
        let policy = RestartPolicy::deployment();
        let mut crashes = std::collections::VecDeque::new();
        let t0 = std::time::Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);

        let seen: Vec<_> = (0..5)
            .map(|i| policy.after_crash(&mut crashes, at(i * 10)))
            .collect();

        let secs = Duration::from_secs;
        assert_eq!(
            seen,
            [
                Some((1, secs(1))),
                Some((2, secs(2))),
                Some((3, secs(4))),
                Some((4, secs(8))),
                Some((5, secs(8))),
            ]
        );
        assert_eq!(
            policy.after_crash(&mut crashes, at(50)),
            None,
            "the sixth crash within five minutes stops restarting"
        );
    }

    #[test]
    fn crashes_older_than_the_window_no_longer_count() {
        let policy = RestartPolicy::deployment();
        let mut crashes = std::collections::VecDeque::new();
        let t0 = std::time::Instant::now();
        for s in 0..5 {
            policy.after_crash(&mut crashes, t0 + Duration::from_secs(s));
        }

        // 第 0、1 秒的两次已满五分钟：窗口里只剩 2、3、4 秒的三次，这是第四次。
        assert_eq!(
            policy.after_crash(&mut crashes, t0 + Duration::from_secs(301)),
            Some((4, Duration::from_secs(8)))
        );
    }

    /// 等到状态满足 `wanted`，返回它。
    async fn status_where(
        rx: &mut watch::Receiver<GatewayStatusUpdate>,
        wanted: impl Fn(&GatewayStatus) -> bool,
    ) -> GatewayStatus {
        tokio::time::timeout(Duration::from_secs(20), rx.wait_for(|u| wanted(&u.status)))
            .await
            .expect("the gateway never reached the wanted status")
            .unwrap()
            .status
            .clone()
    }

    fn launches(file: &Path) -> Vec<u32> {
        std::fs::read_to_string(file)
            .unwrap_or_default()
            .lines()
            .map(|l| l.parse().unwrap())
            .collect()
    }

    /// 假 Gateway：把 pid 追加到 `file`，握手；`first` 为真时（第一次拉起）握手后 200 ms 以 3 退出。
    fn crashing_script(file: &Path, every_time: bool) -> String {
        format!(
            "const fs = require('node:fs'); fs.appendFileSync({file:?}, process.pid + '\\n');
             const first = fs.readFileSync({file:?}, 'utf8').trim().split('\\n').length === 1;
             hello({{}}); if ({every_time} || first) setTimeout(() => process.exit(3), 200);
             setInterval(() => {{}}, 1000)"
        )
    }

    /// In each real child, record its monotonic launch time before deciding whether to handshake.
    fn startup_fixture(fx: &Fixture, file: &Path, ready_on: usize) -> GatewayLaunch {
        GatewayLaunch {
            startup_delays: STARTUP_RETRY_DELAYS,
            restart: Some(RestartPolicy::deployment()),
            ..fx.fake(&format!(
                "const fs = require('node:fs'); fs.appendFileSync({file:?}, process.hrtime.bigint() + '\\n');
                 const count = fs.readFileSync({file:?}, 'utf8').trim().split('\\n').length;
                 if (count !== {ready_on}) process.exit(7);
                 hello({{}}); setInterval(() => {{}}, 1000)"
            ))
        }
    }

    #[tokio::test]
    async fn first_start_can_connect_on_the_fourth_attempt_after_three_separate_delays() {
        let fx = fixture();
        let file = fx.app_data.join("startup-launches");
        let gateway = Gateway::start(startup_fixture(&fx, &file, 4));
        let mut status = gateway.status();
        let connected = tokio::time::timeout(
            Duration::from_secs(20),
            status.wait_for(|u| matches!(u.status, GatewayStatus::Connected { .. })),
        )
        .await
        .expect("initial attempts did not finish");
        let times: Vec<u64> = std::fs::read_to_string(&file)
            .unwrap()
            .lines()
            .map(|line| line.parse().unwrap())
            .collect();
        assert_eq!(
            times.len(),
            4,
            "initial Gateway stopped before its three retries"
        );
        for (pair, minimum) in times.windows(2).zip([1, 2, 4]) {
            assert!(
                Duration::from_nanos(pair[1] - pair[0]) >= Duration::from_secs(minimum),
                "Gateway retried before waiting {minimum} seconds"
            );
        }
        assert!(connected.is_ok(), "the fourth handshake should connect");
        drop(connected);
        assert!(matches!(
            gateway.startup().await,
            GatewayStartup::Connected { attempts: 4, .. }
        ));
        gateway.shutdown().await;
    }

    #[tokio::test]
    async fn initial_failures_stop_after_four_attempts_without_a_runtime_crash_budget() {
        let fx = fixture();
        let file = fx.app_data.join("startup-launches");
        let gateway = Gateway::start(startup_fixture(&fx, &file, 0));
        let mut status = gateway.status();
        tokio::time::timeout(Duration::from_secs(20), async {
            while status.changed().await.is_ok() {}
        })
        .await
        .expect("initial retries did not stop after the configured delays");
        let times = std::fs::read_to_string(&file).unwrap();
        assert_eq!(
            times.lines().count(),
            4,
            "initial failures have a four-attempt budget"
        );
        assert!(matches!(
            status.borrow().status,
            GatewayStatus::Failed {
                failure: GatewayFailure::ExitedBeforeHandshake { .. }
            }
        ));
        assert!(matches!(
            gateway.startup().await,
            GatewayStartup::Failed {
                attempts: 4,
                failure: GatewayFailure::ExitedBeforeHandshake { .. }
            }
        ));
        gateway.shutdown().await;
    }

    #[tokio::test]
    async fn a_gateway_that_crashes_after_connecting_is_restarted_after_the_backoff_as_a_new_instance()
     {
        let fx = fixture();
        let file = fx.app_data.join("launches");
        let gateway = Gateway::start(GatewayLaunch {
            restart: Some(quick(&[300], 6)),
            ..fx.fake(&crashing_script(&file, false))
        });
        let mut status = gateway.status();
        let GatewayStatus::Connected {
            gateway_instance_id: first,
            pid: first_pid,
            ..
        } = next_status(&mut status, starting).await
        else {
            panic!("expected connected");
        };

        let restarting = status_where(&mut status, |s| {
            matches!(s, GatewayStatus::Restarting { .. })
        })
        .await;
        let waiting = std::time::Instant::now();
        let GatewayStatus::Connected {
            gateway_instance_id: second,
            pid: second_pid,
            ..
        } = status_where(&mut status, |s| {
            matches!(s, GatewayStatus::Connected { .. })
        })
        .await
        else {
            unreachable!()
        };

        assert!(
            matches!(&restarting, GatewayStatus::Restarting { attempt: 1, delay_ms: 300, detail } if detail.contains("退出码 3")),
            "{restarting:?}"
        );
        assert!(
            waiting.elapsed() >= Duration::from_millis(250),
            "restarted before the backoff: {:?}",
            waiting.elapsed()
        );
        assert_ne!(second, first, "a restart is a new instance");
        assert_ne!(second_pid, first_pid);
        assert!(
            !alive_probe(first_pid),
            "the crashed instance was collected"
        );
        assert_eq!(launches(&file), [first_pid, second_pid]);
        gateway.shutdown().await;
    }

    #[tokio::test]
    async fn crashing_again_and_again_stops_at_the_limit_and_degrades_without_another_launch() {
        let fx = fixture();
        let file = fx.app_data.join("launches");
        let gateway = Gateway::start(GatewayLaunch {
            restart: Some(quick(&[20], 3)),
            ..fx.fake(&crashing_script(&file, true))
        });
        let mut status = gateway.status();

        let failed = status_where(&mut status, |s| matches!(s, GatewayStatus::Failed { .. })).await;
        tokio::time::sleep(Duration::from_millis(500)).await;

        assert!(
            matches!(
                &failed,
                GatewayStatus::Failed {
                    failure: GatewayFailure::RestartsExhausted { crashes: 3, window_minutes: 1, last }
                } if last.contains("退出码 3")
            ),
            "{failed:?}"
        );
        assert_eq!(
            launches(&file).len(),
            3,
            "nothing is launched after the limit"
        );
        gateway.shutdown().await;
    }

    #[tokio::test]
    async fn a_gateway_that_never_connected_is_not_restarted() {
        let fx = fixture();
        let file = fx.app_data.join("launches");
        let gateway = Gateway::start(GatewayLaunch {
            restart: Some(quick(&[20], 6)),
            ..fx.fake(&format!(
                "require('node:fs').appendFileSync({file:?}, process.pid + '\\n'); process.exit(7)"
            ))
        });
        let mut status = gateway.status();

        assert!(matches!(
            next_status(&mut status, starting).await,
            GatewayStatus::Failed {
                failure: GatewayFailure::ExitedBeforeHandshake { .. }
            }
        ));
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert_eq!(
            launches(&file).len(),
            1,
            "startup failures are not retried here"
        );
        gateway.shutdown().await;
    }

    #[tokio::test]
    async fn shutting_down_while_waiting_to_restart_returns_promptly_and_launches_nothing_more() {
        let fx = fixture();
        let file = fx.app_data.join("launches");
        let gateway = Gateway::start(GatewayLaunch {
            restart: Some(quick(&[30_000], 6)),
            ..fx.fake(&crashing_script(&file, true))
        });
        let mut status = gateway.status();
        status_where(&mut status, |s| {
            matches!(s, GatewayStatus::Restarting { .. })
        })
        .await;

        tokio::time::timeout(Duration::from_secs(3), gateway.shutdown())
            .await
            .expect("shutdown waits for no backoff");

        assert_eq!(launches(&file).len(), 1);
    }

    /// 实际强杀（票 72 验收第 6 条）：以 SIGKILL 结束运行中的真实 Gateway，宿主按退避以新实例重启它并重新握手。
    #[tokio::test]
    async fn a_real_gateway_killed_with_sigkill_is_restarted_as_a_new_instance() {
        let fx = fixture();
        let gateway = Gateway::start(GatewayLaunch {
            restart: Some(quick(&[100], 6)),
            ..fx.launch()
        });
        let mut status = gateway.status();
        let GatewayStatus::Connected {
            gateway_instance_id: first,
            pid,
            ..
        } = next_status(&mut status, starting).await
        else {
            panic!("expected connected");
        };

        kill_if_alive(pid);

        let restarting = status_where(&mut status, |s| {
            matches!(s, GatewayStatus::Restarting { .. })
        })
        .await;
        let GatewayStatus::Connected {
            gateway_instance_id: second,
            ..
        } = status_where(&mut status, |s| {
            matches!(s, GatewayStatus::Connected { .. })
        })
        .await
        else {
            unreachable!()
        };
        assert!(
            matches!(&restarting, GatewayStatus::Restarting { detail, .. } if detail.contains("信号 9")),
            "{restarting:?}"
        );
        assert_ne!(second, first);
        gateway.shutdown().await;
    }

    /// 写给 Gateway 失败（它已关闭连接）之后，它在关闭前写出、仍在连接里的帧照样交给宿主；读到不合协议的帧即止。
    #[tokio::test]
    async fn frames_left_in_the_connection_after_a_failed_write_still_reach_the_host() {
        let finished = r#"{"type":"runEvent","runId":"r","seq":2,"event":{"type":"finished","outcome":{"kind":"completed","text":"DONE"}}}"#;
        let input = format!(
            "{}\n{finished}\nnot a frame\n{finished}\n",
            r#"{"type":"runEvent","runId":"r","seq":1,"event":{"type":"started"}}"#
        );
        let mut lines = BufReader::new(input.as_bytes()).lines();
        let (frames_tx, mut frames) = mpsc::unbounded_channel();

        read_rest(&mut lines, &frames_tx).await;

        let mut seqs = Vec::new();
        while let Ok(GatewayFrame::RunEvent { seq, .. }) = frames.try_recv() {
            seqs.push(seq);
        }
        assert_eq!(
            seqs,
            [1, 2],
            "read up to the frame that breaks the protocol"
        );
    }

    /// 票 145：Gateway 进程 HOME 位于 `<data>/providers.noindex/gateway-home` 并设 Time Machine 排除，
    /// 拉起时一次性安全清理升级前遗留的旧 `providers/gateway-home`。
    #[tokio::test]
    async fn gateway_spawns_with_excluded_noindex_home_and_cleans_legacy_gateway_home() {
        let fx = fixture();
        let legacy_home = fx.area.root().join("providers").join("gateway-home");
        std::fs::create_dir_all(legacy_home.join("pi-agent")).unwrap();
        std::fs::write(legacy_home.join("pi-agent/legacy.json"), "{}").unwrap();

        let report = fx.area.root().join("reported-home.txt");
        let script = format!(
            "require('node:fs').writeFileSync({:?}, process.env.HOME || ''); hello({{}}); setInterval(() => {{}}, 1000);",
            report.to_str().unwrap()
        );
        let gateway = Gateway::start(fx.fake(&script));
        let mut status = gateway.status();
        assert!(matches!(
            next_status(&mut status, starting).await,
            GatewayStatus::Connected { .. }
        ));

        let expected_home = fx.area.gateway_home();
        assert_eq!(
            expected_home,
            fx.area
                .root()
                .join("providers.noindex")
                .join("gateway-home")
        );
        assert_eq!(
            std::fs::read_to_string(&report).unwrap(),
            expected_home.to_str().unwrap()
        );
        assert!(durio_platform::is_excluded_from_backup(&fx.area.providers_dir()).unwrap());
        assert!(durio_platform::is_excluded_from_backup(&expected_home).unwrap());
        assert!(
            !legacy_home.exists(),
            "legacy providers/gateway-home cleaned"
        );
        assert!(
            !fx.area.root().join("providers").exists(),
            "empty legacy providers/ removed"
        );
        gateway.shutdown().await;
    }

    struct SigContGuard(u32);
    impl Drop for SigContGuard {
        fn drop(&mut self) {
            unsafe {
                libc::kill(self.0 as libc::pid_t, libc::SIGCONT);
            }
        }
    }

    /// 票 175：向真实 Gateway 发送 `SIGSTOP` 冻结进程：
    /// 1. 连续 3 次心跳未应答进入 `ObservingDisconnected`（不走 EOF 崩溃/重启，进程 PID 不变）；
    /// 2. 失联期间阻断新派发，且预堆积的旧代次派发帧在 `SIGCONT` 恢复后被 writer 拦截丢弃不误执行；
    /// 3. `SIGCONT` 后经匹配 `connection_epoch` 的 `Pong` 恢复 `Connected`。
    #[tokio::test]
    async fn sigstop_gateway_enters_observing_disconnected_drops_stale_dispatch_and_recovers_on_sigcont()
     {
        let fx = fixture();
        let seen_dispatches = fx.area.root().join("seen-dispatches.log");
        let script = format!(
            r#"
const fs = require('node:fs');
const s = hello({{}});
let buf = '';
s.on('data', chunk => {{
  buf += chunk.toString('utf8');
  for (;;) {{
    const nl = buf.indexOf('\n');
    if (nl < 0) break;
    const line = buf.slice(0, nl);
    buf = buf.slice(nl + 1);
    if (!line) continue;
    const msg = JSON.parse(line);
    if (msg.type === 'ping') {{
      s.write(JSON.stringify({{ type: 'pong', seq: msg.seq, connectionEpoch: msg.connectionEpoch, runEventHighWater: [] }}) + '\n');
    }} else if (msg.type === 'startRun' || msg.type === 'followUp') {{
      fs.appendFileSync({:?}, msg.type + ':' + msg.runId + '\n');
    }}
  }}
}});
setInterval(() => {{}}, 1000);
"#,
            seen_dispatches.to_str().unwrap()
        );
        let gate = Arc::new(ExecutionGate::new());
        let gateway = Gateway::start_with_options(
            fx.fake(&script),
            GatewayOptions {
                execution_gate: gate.clone(),
                heartbeat_interval: Duration::from_millis(120),
                heartbeat_max_missed: 3,
                require_host_reconcile: false,
            },
        );
        let mut status = gateway.status();
        let GatewayStatus::Connected { pid, .. } = next_status(&mut status, starting).await else {
            panic!("expected connected fake gateway");
        };
        let link = gateway.link();
        let pre_disconnect_epoch = gate.snapshot().disconnect_epoch;
        let pre_power_epoch = gate.snapshot().power_epoch;

        // 1. SIGSTOP 冻结 Gateway 进程，等待 3 次心跳超时进入 ObservingDisconnected 观测态。
        let guard = SigContGuard(pid);
        assert_eq!(unsafe { libc::kill(pid as libc::pid_t, libc::SIGSTOP) }, 0);
        let observing = status_where(&mut status, |s| {
            matches!(s, GatewayStatus::ObservingDisconnected { .. })
        })
        .await;
        let GatewayStatus::ObservingDisconnected {
            pid: obs_pid,
            missed_heartbeats,
            ..
        } = observing
        else {
            unreachable!();
        };
        assert_eq!(
            obs_pid, pid,
            "observation disconnect must keep same Gateway process"
        );
        assert!(missed_heartbeats >= 3);
        assert!(!gate.can_dispatch());

        // 2. 失联期间普通新派发被入口拦截，且绕过入口排入旧代次缓冲帧也必须被 writer 拒发。
        let stale_frame = HostFrame::FollowUp {
            run_id: "r-stale".into(),
            followup_id: "fu-stale".into(),
            turn_id: "t-stale".into(),
            input: "must not execute after sigcont".into(),
            attachments: Vec::new(),
            rules: Vec::new(),
        };
        assert!(
            link.send(stale_frame.clone()).is_err(),
            "new dispatch must be blocked while ObservingDisconnected"
        );
        assert!(
            link.enqueue_stale_dispatch_for_test(
                stale_frame,
                pre_disconnect_epoch,
                pre_power_epoch
            )
            .is_ok()
        );

        // 3. SIGCONT 恢复进程：匹配代次 Pong 恢复 Connected，旧代次缓冲派发被拦截计数 >= 1 且从未送达 Gateway。
        drop(guard);
        let recovered = status_where(&mut status, |s| {
            matches!(s, GatewayStatus::Connected { .. })
        })
        .await;
        let GatewayStatus::Connected { pid: rec_pid, .. } = recovered else {
            unreachable!();
        };
        assert_eq!(rec_pid, pid);
        assert!(gate.can_dispatch());
        tokio::time::sleep(Duration::from_millis(120)).await;
        assert!(
            link.dropped_stale_count() >= 1,
            "stale pre-disconnect dispatch must be dropped by writer"
        );
        assert!(
            !seen_dispatches.exists(),
            "stale dispatch must never reach Gateway after SIGCONT"
        );
        gateway.shutdown().await;
    }

    /// 票 175：普通通道大量 `RunEventsAcked` 洪泛下，高优 `AbortRun` 与 `Ping` 抢占优先写出、不被饿死。
    #[tokio::test]
    async fn high_priority_abort_and_ping_preempt_normal_lane_flood() {
        let fx = fixture();
        let order_log = fx.area.root().join("frame-order.log");
        let script = format!(
            r#"
const fs = require('node:fs');
const s = hello({{}});
let buf = '';
s.on('data', chunk => {{
  buf += chunk.toString('utf8');
  for (;;) {{
    const nl = buf.indexOf('\n');
    if (nl < 0) break;
    const line = buf.slice(0, nl);
    buf = buf.slice(nl + 1);
    if (!line) continue;
    const msg = JSON.parse(line);
    if (msg.type === 'ping') {{
      fs.appendFileSync({:?}, 'ping\n');
      s.write(JSON.stringify({{ type: 'pong', seq: msg.seq, connectionEpoch: msg.connectionEpoch, runEventHighWater: [] }}) + '\n');
    }} else if (msg.type === 'abortRun') {{
      fs.appendFileSync({:?}, 'abortRun\n');
    }} else if (msg.type === 'runEventsAcked') {{
      fs.appendFileSync({:?}, 'ack:' + msg.seq + '\n');
    }}
  }}
}});
setInterval(() => {{}}, 1000);
"#,
            order_log.to_str().unwrap(),
            order_log.to_str().unwrap(),
            order_log.to_str().unwrap()
        );
        let gate = Arc::new(ExecutionGate::new());
        let gateway = Gateway::start_with_options(
            fx.fake(&script),
            GatewayOptions {
                execution_gate: gate.clone(),
                heartbeat_interval: Duration::from_secs(30),
                heartbeat_max_missed: 3,
                require_host_reconcile: false,
            },
        );
        let mut status = gateway.status();
        assert!(matches!(
            next_status(&mut status, starting).await,
            GatewayStatus::Connected { .. }
        ));
        let link = gateway.link();
        for seq in 1..=200 {
            let _ = link.send(HostFrame::RunEventsAcked {
                run_id: "flood".into(),
                seq,
            });
        }
        link.send(HostFrame::AbortRun {
            run_id: "flood".into(),
            reason: "priority stop".into(),
        })
        .unwrap();
        link.request_probe_ping(gate.snapshot().connection_epoch);

        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        let content = loop {
            let text = std::fs::read_to_string(&order_log).unwrap_or_default();
            if text.contains("abortRun\n") && text.contains("ping\n") {
                break text;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "high-priority abortRun/ping starved under normal flood: {text}"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        };
        let lines: Vec<&str> = content.lines().collect();
        let abort_pos = lines.iter().position(|&l| l == "abortRun").unwrap();
        let ping_pos = lines.iter().position(|&l| l == "ping").unwrap();
        assert!(
            abort_pos < 200 && ping_pos < 200,
            "high-priority frames must preempt queued normal frames: abort@{abort_pos}, ping@{ping_pos}, total={}",
            lines.len()
        );
        gateway.shutdown().await;
    }
}
