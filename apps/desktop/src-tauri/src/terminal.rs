//! 用户在工作台运行的终端（票 64；票 10「终端、Shell 与进程控制」、票 08、票 25）。
//!
//! - Terminal Session 是一条命令在当前 Workspace 的记录，与对话 Session、Run 分开；每次运行是一个进程实例，
//!   重启先停止并收束旧实例，再建立新实例（新的身份与执行监督器）。
//! - 每个实例由它自己的执行监督器在 Seatbelt 边界内运行，授权与 Run 的命令相同：默认范围（Workspace、执行侧数据区、
//!   登记的工具链，[`SupervisorHub::authorize`]）＋该 Workspace 重验通过的规则；隔离自检未通过、工具链与登记不一致时
//!   不启动。授权在启动时形成并记下：之后扩大的授权不进入运行中的实例，显示待重启
//!   （`TerminalInstanceView::restart_pending`）；它依赖的规则被删除时实例随即停止。
//! - 输入、尺寸与停止都指名实例：只交给当前仍在运行的那个实例，旧实例、已结束的实例一律拒绝。
//! - 停止复用监督器的 Stop（先协作、宽限期满再强制、核对进程组成员）；停止请求先记下，实际结局与收束结果另记。
//!   收束未确认时该会话保持占用（不能重启），宿主按间隔核对到组里已没有运行中的成员才记为已收束。
//! - 输出在宿主内存中按实例保留（有上限，丢弃最早的段并记下字节数），逐段推给界面；关闭视图不影响进程，重新打开时
//!   读回同一实例的输出。核心库不存输出。
//! - Workspace 写入归属只协调 Agent 的写入者（票 09）：用户的终端与用户的编辑器一样不排队，也不建立 Change Batch。
//! - Run 的开发服务器（票 65 方案 A，[`Terminals::launch_for_run`]）：Agent 经宿主工具 `dev_server` 启动的服务实例
//!   归属该 Run，授权是该 Run 的有效授权加上这一个端口的监听例外；实例持有该 Run 的写入归属直到它的进程组与会话
//!   确认已收束（票 10 第 78 行），收束未确认时一直持有。该 Run 结束且未被接管时随之收束（[`Terminals::end_run`]），
//!   它依赖的批准被撤销时停止；Agent 的停止与查看只作用于本 Run 的实例；不在工作台重启（那等于接管，票 66）。

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine;
use durio_platform::Platform;
use durio_protocol::app::{AccessSource, FileRefusal, GrantedAccess};
use durio_protocol::supervisor::{
    BufferedChunk, ExecutionGrant, OutputStream, ProcessCollection, TermSize,
};
use durio_protocol::terminal::{
    InstanceOwner, ServiceState, ServiceView, StartTerminal, TerminalAnswer, TerminalChanged,
    TerminalChunk, TerminalInstanceView, TerminalMode, TerminalOutput, TerminalState, TerminalView,
};
use futures_util::FutureExt;
use tokio::sync::{mpsc, watch};

use crate::buffers::Notify;
use crate::data_area::AppDataArea;
use crate::detached_jobs::{self, LiveDetachedJobEntry};
use crate::run_manager::UiEvent;
use crate::shared::{now_millis, unpoisoned};
use crate::store::{CoreStore, NewInstance, NewJob, NewSession, TerminalEnd, TerminalRecord};
use crate::supervisor::{
    Authorized, ExecOutcome, Interactive, KILL_WAIT, STOP_GRACE, Supervisor, SupervisorHub,
};
use crate::toolchain::Toolchain;
use crate::workspace::Workbench;
use crate::workspace_execution::{self, Prepared};
use crate::write_lease::WriteCoordinator;
pub use capacity::CapReservation;
#[cfg(test)]
pub use capacity::{MAX_ACTIVE_BACKGROUND_JOBS, MAX_ACTIVE_TERMINALS};
use service::{Check, Checks};

/// 宿主为何要求停止一个实例。
pub const USER_STOP: &str = "用户请求停止";
pub const RESTART: &str = "用户重启";
pub const REVOKED: &str = "授权已撤销";
/// 独立作业授权到期自动收束原因（票 174）。
pub const EXPIRED: &str = "独立作业授权已到期";
/// 任务级停止关联作业原因（票 174）。
pub const TASK_STOP: &str = "任务级停止";
/// Agent 经 `dev_server` 停止本 Run 的服务实例（票 65）。
pub const AGENT_STOP: &str = "Agent 请求停止";
/// 应用退出时仍在运行的实例为何结局未知（其执行监督器随之关闭）。
const APP_QUIT: &str = "应用退出，终端实例的执行监督器已关闭";
/// 宿主启动时仍未记下结局的实例为何结局未知。
pub(crate) const RESTARTED: &str = "宿主已重新启动，实例的结局未知";
/// 每个实例保留的输出上限（字节）；超出时丢弃最早的段。
const OUTPUT_KEEP: usize = 4 * 1024 * 1024;
/// 重启时等旧实例收束：停止宽限、强制终止后的等待，再加这点余量。
const RESTART_MARGIN: Duration = Duration::from_secs(1);
/// 伪终端重启时界面没给尺寸就用这个。
const DEFAULT_SIZE: TermSize = TermSize { rows: 24, cols: 80 };
/// 收束未确认的进程组的核对间隔。
#[cfg(not(test))]
const SETTLE_PROBE: Duration = Duration::from_secs(1);
#[cfg(test)]
const SETTLE_PROBE: Duration = Duration::from_millis(50);

pub struct TerminalDeps {
    pub store: Arc<Mutex<CoreStore>>,
    pub supervisors: Arc<SupervisorHub>,
    /// 项目工具链：给出构造环境与授权的依据（与 Run 的命令相同）。
    pub toolchain: Arc<Toolchain>,
    /// 当前 Workspace：终端在它的根目录运行。
    pub workbench: Arc<Workbench>,
    /// 与 RunManager 共享的受管写入归属协调者（票 174：可写后台作业原子互斥）。
    pub writes: Arc<WriteCoordinator>,
    pub notify: Notify,
    /// 宿主在外部浏览器打开开发服务器的地址（票 65）。
    pub open_url: OpenUrl,
}

pub type OpenUrl = Arc<dyn Fn(&str) -> std::io::Result<()> + Send + Sync>;

type LiveTable = Arc<Mutex<HashMap<String, Live>>>;
type Outputs = Arc<Mutex<HashMap<String, Output>>>;
/// 实例收束之前一直持有的东西（Run 的开发服务器与可写独立后台作业持有写入归属，票 65、票 174）。
pub type Hold = Box<dyn std::any::Any + Send + Sync>;

/// 收束未确认或持久化失败时继续保留的写入归属记录，保留原归属与全部可写范围供暂停释锁核验（票 172、票 174）。
struct KeptHold {
    run_id: Option<String>,
    write_scopes: Vec<crate::write_lease::WriteScope>,
    is_background_job: bool,
    read_only_verified: bool,
    _hold: Hold,
}

/// 正在异步核对进程组收束的实例元数据（供暂停释锁核验；票 172、票 174）。
struct SettlingMeta {
    run_id: Option<String>,
    write_scopes: Vec<crate::write_lease::WriteScope>,
    is_background_job: bool,
    read_only_verified: bool,
}

type Kept = Arc<Mutex<Vec<KeptHold>>>;
type SettlingTable = Arc<Mutex<HashMap<String, SettlingMeta>>>;
/// 实例当前持有的全部受管写入范围（主工作目录 ＋ 额外可写路径 ＋ 共享 Git 元数据根），由 `Live` 与 `Follow` 共享（票 174）。
type SharedWriteScopes = Arc<Mutex<Vec<crate::write_lease::WriteScope>>>;
/// 正在或已完成崩溃脱离武装的作业关联 `(job_id, detached_socket_rel)`，由 `Live` 与 `Follow` 共享以便收束时零残留清理（票 176）。
type SharedDetachMeta = Arc<Mutex<Option<(String, String)>>>;

/// 两段式脱离武装阶段通知（供测试与启动确定性等待 `staged -> armed` 完成）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DetachArmState {
    Staged,
    Armed,
    Failed(String),
}

pub struct Terminals {
    runtime: tokio::runtime::Handle,
    area: Arc<AppDataArea>,
    store: Arc<Mutex<CoreStore>>,
    quarantine: Arc<crate::storage_gate::RevocationQuarantine>,
    supervisors: Arc<SupervisorHub>,
    pub(crate) toolchain: Arc<Toolchain>,
    workbench: Arc<Workbench>,
    writes: Arc<WriteCoordinator>,
    capacity: Arc<capacity::CapacityGate>,
    notify: Notify,
    open_url: OpenUrl,
    /// 仍在运行的实例，按实例身份。
    live: LiveTable,
    /// 运行中的开发服务器实例此刻的就绪核对结论。
    checks: Checks,
    /// 各实例保留的输出（实例结束后仍保留，供重新打开视图）。
    outputs: Outputs,
    /// 收束未确认、又没有可核对进程组（身份不明）的实例持有的东西：一直保持。
    kept: Kept,
    /// 正在轮询核对进程组收束的实例（尚未释放其 `Hold`）。
    settling: SettlingTable,
    /// 按 `job_id` 追踪两段式 `staged -> armed` 状态通知（票 176）。
    detach_armed: Arc<Mutex<HashMap<String, watch::Sender<DetachArmState>>>>,
    completion: Arc<Mutex<Completion>>,
    #[cfg(test)]
    next_follow_exit: Mutex<Option<Arc<crate::test_support::ExitTaskState>>>,
    #[cfg(test)]
    next_follow_outcome: Mutex<Option<Arc<crate::test_support::ExitTaskState>>>,
    #[cfg(test)]
    next_watch_exit: Mutex<Option<Arc<crate::test_support::ExitTaskState>>>,
    #[cfg(test)]
    pub(crate) before_user_dispatch: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>>,
    #[cfg(test)]
    pub(crate) agent_stop_boundary: std::sync::OnceLock<AgentStopProbe>,
}

#[cfg(test)]
type AgentStopProbe = Box<dyn Fn(AgentStopBoundary) + Send + Sync>;

#[cfg(test)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum AgentStopBoundary {
    BeforeRequest,
    AfterRequest,
}

#[cfg(test)]
pub(crate) enum FollowBoundary {
    BeforeEnd,
    AfterEnd,
}

/// 一个仍在运行的实例：它的执行监督器与命令标识、所属会话、所属 Run（Agent 启动的开发服务器）、授权依赖的规则与
/// 批准，以及结束的信号。
struct Live {
    session_id: String,
    supervisor: Arc<Supervisor>,
    exec_id: u64,
    pty: bool,
    run_id: Option<String>,
    job_id: Option<String>,
    write_scopes: SharedWriteScopes,
    is_background_job: Arc<AtomicBool>,
    read_only_verified: Arc<AtomicBool>,
    /// 是否持有受管写保护（Run `dev_server` 或可写 `BackgroundJob`）：挂起态停止须直发 `SIGKILL` 阻止继续写盘。
    write_protected: Arc<AtomicBool>,
    /// 监督器是否已回报组长身份（`Started` 之前拒绝挂起／继续）。
    started: Arc<AtomicBool>,
    /// 与 `Follow` 共享的写入归属占用槽（用户受管终端提升为可写作业时在 `live` 锁内原子挂入）。
    hold: Arc<Mutex<Option<Hold>>>,
    /// 与 `Follow` 共享的崩溃脱离元数据 `(job_id, detached_socket_rel)`（票 176）。
    detach_meta: SharedDetachMeta,
    rules: Vec<i64>,
    approvals: Vec<String>,
    /// 独立后台作业的绝对墙钟授权过期时刻（票 174／175：休眠不冻结授权期限）。
    grant_expires_at: Option<i64>,
    /// 收束已启动，即使停止请求无法持久化也不再接受新的交互、挂起、继续或接管。
    stopping: Option<String>,
    ended: watch::Receiver<bool>,
}

struct StopReceipt {
    session_id: String,
    ended: watch::Receiver<bool>,
    persistence_gap: Option<String>,
}

struct StopLiveOutcome {
    ended: watch::Receiver<bool>,
    persistence_gap: Option<String>,
}

#[derive(Default)]
struct Completion {
    forcing: bool,
    waiting: Vec<TerminalTask>,
    problems: Vec<String>,
}

struct TerminalTask {
    label: &'static str,
    instance_id: String,
    handle: tokio::task::JoinHandle<()>,
    #[cfg(test)]
    probe: Option<Arc<crate::test_support::ExitTaskState>>,
}

impl TerminalTask {
    fn completed(&mut self) -> Option<Result<(), String>> {
        #[cfg(test)]
        if let Some(probe) = &self.probe {
            return probe.wait_borrowed(&mut self.handle).now_or_never();
        }
        (&mut self.handle)
            .now_or_never()
            .map(|result| result.map_err(|error| error.to_string()))
    }
}

impl Completion {
    fn keep(&mut self, task: TerminalTask) {
        self.reap();
        if self.forcing {
            task.handle.abort();
        }
        self.waiting.push(task);
    }

    fn reap(&mut self) {
        let problems = &mut self.problems;
        self.waiting.retain_mut(|task| {
            let Some(result) = task.completed() else {
                return true;
            };
            problems.extend(result.err().map(|error| {
                format!(
                    "终端实例 {} 的{}任务没有完成：{error}",
                    task.instance_id, task.label
                )
            }));
            false
        });
    }

    fn problems(&mut self) -> Vec<String> {
        self.reap();
        self.problems
            .iter()
            .cloned()
            .chain(
                self.waiting
                    .iter()
                    .map(|task| format!("仍在等待终端实例 {} 的{}", task.instance_id, task.label)),
            )
            .collect()
    }
}

/// 一个实例保留的输出。
#[derive(Default)]
struct Output {
    chunks: VecDeque<(TerminalChunk, usize)>,
    next: u64,
    kept: usize,
    dropped: u64,
}

impl Output {
    fn push(&mut self, instance_id: &str, stream: OutputStream, data: &[u8]) -> TerminalChunk {
        let chunk = TerminalChunk {
            instance_id: instance_id.to_owned(),
            index: self.next,
            stream,
            data: base64::engine::general_purpose::STANDARD.encode(data),
        };
        self.next += 1;
        self.kept += data.len();
        self.chunks.push_back((chunk.clone(), data.len()));
        while self.kept > OUTPUT_KEEP
            && let Some((_, len)) = self.chunks.pop_front()
        {
            self.kept -= len;
            self.dropped += len as u64;
        }
        chunk
    }
}

/// Run 的 Agent 经 `dev_server` 启动的一个服务实例（票 65）。
pub struct RunService {
    pub run_id: String,
    pub workspace_id: String,
    pub root: String,
    pub command: String,
    pub port: u16,
    /// 该 Run 此刻的有效授权，监听只放行 `port`。
    pub authorized: Authorized,
    /// 其中默认范围之外的部分及来源（批准或规则）。
    pub access: Vec<GrantedAccess>,
    /// 实例收束之前一直持有：该 Run 的写入归属。
    pub hold: Hold,
}

/// 实例由谁启动：用户、某个 Run（持有它的写入归属），或按独立授权重启的 Background Job（票 174）。
enum Starter {
    User {
        read_only_verified: bool,
    },
    Run {
        run_id: String,
        hold: Hold,
    },
    Job {
        job_id: String,
        hold: Option<Hold>,
        write_scopes: Vec<crate::write_lease::WriteScope>,
        read_only_verified: bool,
        keep_approval_id: Option<String>,
        grant_expires_at: Option<i64>,
    },
}

impl Terminals {
    /// 上次运行时仍未记下结局的实例由宿主启动时的核对记为丢失（票 72，[`crate::store::CoreStore::reconcile_last_run`]）。
    pub fn new(deps: TerminalDeps) -> Arc<Self> {
        let runtime = tokio::runtime::Handle::current();
        let (area, quarantine) = {
            let locked = CoreStore::lock(&deps.store).expect("初始化 Terminals 时核心库锁可用");
            (locked.area().clone(), locked.quarantine())
        };
        Arc::new(Self {
            runtime,
            area,
            store: deps.store,
            quarantine,
            supervisors: deps.supervisors,
            toolchain: deps.toolchain,
            workbench: deps.workbench,
            writes: deps.writes,
            capacity: Arc::default(),
            notify: deps.notify,
            open_url: deps.open_url,
            live: Arc::default(),
            outputs: Arc::default(),
            checks: Arc::default(),
            kept: Arc::default(),
            settling: Arc::default(),
            detach_armed: Arc::default(),
            completion: Arc::default(),
            #[cfg(test)]
            next_follow_exit: Mutex::new(None),
            #[cfg(test)]
            next_follow_outcome: Mutex::new(None),
            #[cfg(test)]
            next_watch_exit: Mutex::new(None),
            #[cfg(test)]
            before_user_dispatch: Default::default(),
            #[cfg(test)]
            agent_stop_boundary: Default::default(),
        })
    }

    /// 供 Run `dev_server` 在拉起专属单实例监督器之前原子预约受管终端上限槽位（票 174）。
    pub fn reserve_terminal_slot(&self, instance_id: &str) -> Result<CapReservation, String> {
        self.capacity.reserve_terminal(&self.store, instance_id)
    }

    #[cfg(test)]
    pub(crate) fn capacity_counts_for_test(&self) -> Result<(usize, usize), String> {
        self.capacity.counts(&self.store)
    }

    /// 在指定 Workspace 根目录启动一个新的终端会话（票 147、票 174）。宿主核对存在、未移除、目录可用且未超上限；
    /// 不能启动时返回原因，不留下记录。
    pub async fn start(&self, request: &StartTerminal) -> Result<TerminalView, String> {
        let admission = self.supervisors.lifecycle.enter()?;
        let workspace_id = request.workspace_id.trim();
        if workspace_id.is_empty() {
            return Err("未指定目标 Workspace，未启动".into());
        }
        self.verify_active_workspace(workspace_id)?;
        let session_id = uuid::Uuid::now_v7().to_string();
        let service_port = request.service_port.map(std::num::NonZeroU16::get);
        let size = match request.mode {
            TerminalMode::Pty { size } => Some(size),
            TerminalMode::Pipes => None,
        };
        let launch = Launch {
            session_id: &session_id,
            command: &request.command,
            size,
            service_port,
            workspace_read_only: request.read_only.unwrap_or(false),
        };
        self.begin(&admission, launch, workspace_id, None).await
    }

    /// 重启会话：停止仍在运行的实例并等它收束，再以同一命令启动新实例（`size` 为伪终端的尺寸）。
    /// 旧实例收束未确认时不启动；Run 的 Agent 启动的实例与独立后台作业不在这里重启（后台作业走 `restart_background_job`）。
    pub async fn restart(
        &self,
        session_id: &str,
        size: Option<TermSize>,
    ) -> Result<TerminalView, String> {
        let admission = self.supervisors.lifecycle.enter()?;
        let previous = self.record(session_id)?;
        user_owned(&previous.view.instance.owner)?;
        self.verify_active_workspace(&previous.view.workspace_id)?;
        let workspace_read_only =
            self.is_grant_read_only(&previous.view.workspace_id, &previous.grant);
        let previous_id = &previous.view.instance.instance_id;
        self.settled(previous_id).await?;
        let launch = Launch {
            session_id,
            command: &previous.view.command,
            size: previous.view.pty.then(|| size.unwrap_or(DEFAULT_SIZE)),
            service_port: previous.service.map(|s| s.port),
            workspace_read_only,
        };
        self.begin(
            &admission,
            launch,
            &previous.view.workspace_id,
            Some(previous_id),
        )
        .await
    }

    /// 只停止并核对本次重启指向的旧实例；后来成为最新的实例不受影响。
    async fn settled(&self, instance_id: &str) -> Result<(), String> {
        wait_for_end(self.stop_live(instance_id, RESTART, Unrecorded::Refuse)?).await;
        let instance = self.instance_record(instance_id)?.view.instance;
        match (instance.ended_at, &instance.collection, &instance.state) {
            (None, ..) => Err("旧实例尚未结束，未启动新实例".into()),
            (Some(_), Some(ProcessCollection::Collected { .. }), _) => Ok(()),
            // 没有启动：没有可收束的进程组，不占用。
            (Some(_), None, TerminalState::StartFailed { .. }) => Ok(()),
            _ => Err("旧实例的进程组收束未确认，未启动新实例".into()),
        }
    }

    /// 为会话建立一个新实例：拉起它的执行监督器、形成授权、经 `record` 写下记录，再交给监督器。
    /// 任何一步失败都不启动，也不留下实例记录。
    async fn begin(
        &self,
        admission: &crate::lifecycle::Admission,
        launch: Launch<'_>,
        workspace_id: &str,
        previous: Option<&str>,
    ) -> Result<TerminalView, String> {
        let instance_id = uuid::Uuid::now_v7().to_string();
        if let Some(port) = launch.service_port
            && service::port_taken(port).await
        {
            return Err(service::occupied(port));
        }
        // 票 174：在异步拉起专属监督器前原子预约受管终端名额（四态计入，失败或取消自动退还）。
        let reservation = self.capacity.reserve_terminal(&self.store, &instance_id)?;
        // 先拉起执行监督器（可转为后台作业的受管终端使用可脱离模式，未 armed 时 EOF 仍立即收束；票 176）。
        let supervisor = self
            .supervisors
            .spawn_detachable_admitted(&instance_id, admission)
            .await?;
        #[cfg(test)]
        if let Some(reached) = self.before_user_dispatch.get() {
            reached();
        }
        admission.commit(|| {
            // 与删规则共用实例表的锁：取授权、登记与 Spawn 在同一侧，不能漏掉尚未进入实例表的命令。
            let mut live = unpoisoned(&self.live);
            self.verify_active_workspace(workspace_id)?;
            let mut prepared =
                self.prepare_with_mode(workspace_id, &instance_id, launch.workspace_read_only)?;
            prepared.authorized.grant.listen = launch.service_port.into_iter().collect();
            let read_only_verified =
                self.is_grant_read_only(workspace_id, &prepared.authorized.grant);
            let instance = new_instance(&instance_id, launch.session_id, &prepared, None);
            let session_id = launch.session_id;
            self.record_user_terminal(&launch, &instance, workspace_id, previous)?;
            reservation.commit();
            self.launch(
                &mut live,
                &instance_id,
                launch,
                prepared,
                Arc::new(supervisor),
                Starter::User { read_only_verified },
            );
            drop(live);
            self.view(session_id)
        })
    }

    fn record_user_terminal(
        &self,
        launch: &Launch<'_>,
        instance: &NewInstance<'_>,
        workspace_id: &str,
        previous: Option<&str>,
    ) -> Result<(), String> {
        let failed = |e| format!("终端记录没能写下，未启动：{e}");
        let mut store = self.store()?;
        if let Some(previous) = previous {
            if !store
                .restart_terminal_instance(instance, previous)
                .map_err(failed)?
            {
                return Err("旧实例已被另一次重启替换，未启动新实例".into());
            }
        } else {
            let session = NewSession {
                id: launch.session_id,
                workspace_id,
                command: launch.command,
                pty: launch.size.is_some(),
                service_port: launch.service_port,
            };
            store.begin_terminal(&session, instance).map_err(failed)?;
        }
        Ok(())
    }

    /// 开发服务器的端口此刻能否使用：已有进程在 loopback 上接受连接时为原因（不终止或接管那个进程）。
    pub async fn port_free(port: u16) -> Result<(), String> {
        match service::port_taken(port).await {
            true => Err(service::occupied(port)),
            false => Ok(()),
        }
    }

    /// 为 Run 启动一个开发服务器实例（票 65）：写下会话与实例（归属该 Run），交给已拉起的执行监督器。同步完成，
    /// 由 Run 的唯一派发点在派发锁内调用。返回会话身份；记录写不下来时不启动。
    pub fn launch_for_run(
        &self,
        instance_id: &str,
        service: RunService,
        supervisor: Arc<Supervisor>,
    ) -> Result<String, String> {
        let session_id = uuid::Uuid::now_v7().to_string();
        let prepared = Prepared {
            workspace_id: service.workspace_id,
            root: service.root,
            authorized: service.authorized,
            access: service.access,
        };
        let session = NewSession {
            id: &session_id,
            workspace_id: &prepared.workspace_id,
            command: &service.command,
            pty: false,
            service_port: Some(service.port),
        };
        let instance = new_instance(instance_id, &session_id, &prepared, Some(&service.run_id));
        self.store()?
            .begin_terminal(&session, &instance)
            .map_err(|e| format!("开发服务器的记录没能写下，未启动：{e}"))?;
        let launch = Launch {
            session_id: &session_id,
            command: &service.command,
            size: None,
            service_port: Some(service.port),
            workspace_read_only: false,
        };
        let starter = Starter::Run {
            run_id: service.run_id,
            hold: service.hold,
        };
        self.launch(
            &mut unpoisoned(&self.live),
            instance_id,
            launch,
            prepared,
            supervisor,
            starter,
        );
        Ok(session_id)
    }

    /// 等 Run 刚启动的开发服务器有了结论：就绪、失败、已退出或未确认（核对期限已过、监听越出例外或控制丢失）；
    /// `halted` 先完成时不再等。返回此刻的记录与服务状态。
    pub async fn service_concluded(
        &self,
        instance_id: &str,
        halted: impl Future<Output = String>,
    ) -> Result<(TerminalView, Option<String>), String> {
        let mut halted = std::pin::pin!(halted);
        loop {
            let view = self.instance_view(instance_id)?;
            let starting = matches!(
                view.service.as_ref().map(|s| &s.state),
                Some(ServiceState::Starting)
            );
            if !starting {
                return Ok((view, None));
            }
            tokio::select! {
                why = &mut halted => return Ok((self.instance_view(instance_id)?, Some(why))),
                () = tokio::time::sleep(service::PROBE_INTERVAL) => {}
            }
        }
    }

    /// Run 的 Agent 查看本 Run 的服务实例；不是本 Run 启动的实例时为原因。
    pub fn run_instance(&self, instance_id: &str, run_id: &str) -> Result<TerminalView, String> {
        Ok(self.noted(self.run_record(instance_id, run_id)?))
    }

    fn run_record(&self, instance_id: &str, run_id: &str) -> Result<TerminalRecord, String> {
        let record = self
            .instance_record(instance_id)
            .map_err(|_| not_owned(instance_id))?;
        match &record.view.instance.owner {
            InstanceOwner::Run { run_id: owner } if owner == run_id => Ok(record),
            _ => Err(not_owned(instance_id)),
        }
    }

    /// Run 的 Agent 请求保留的实例（`dev_server keep`）：本 Run 的实例为它此刻的记录；已由本 Run 保留为作业时为 None
    /// （不再审批）；其余（别的 Run 或用户的实例、不存在）为原因。
    pub fn keepable(
        &self,
        instance_id: &str,
        run_id: &str,
    ) -> Result<Option<TerminalView>, String> {
        let view = self
            .instance_view(instance_id)
            .map_err(|_| not_owned(instance_id))?;
        match &view.instance.owner {
            InstanceOwner::Run { run_id: owner } if owner == run_id => Ok(Some(view)),
            InstanceOwner::Job {
                source_run_id,
                current_instance: true,
                ..
            } if source_run_id.as_deref() == Some(run_id) => Ok(None),
            _ => Err(not_owned(instance_id)),
        }
    }

    /// 在最终派发点停止本 Run 的服务；校验归属、登记停止和交出都与 Keep 互斥。
    pub fn request_run_stop(
        &self,
        instance_id: &str,
        run_id: &str,
    ) -> Result<Option<watch::Receiver<bool>>, String> {
        self.stop_live_checked(instance_id, AGENT_STOP, Unrecorded::Refuse, || {
            self.run_record(instance_id, run_id).map(|_| ())
        })
    }

    /// 离开派发锁之后等实际结局；等待结束只表示可以读回此刻已知的事实。
    pub async fn run_stop_outcome(
        &self,
        instance_id: &str,
        ended: Option<watch::Receiver<bool>>,
    ) -> Result<TerminalView, String> {
        #[cfg(test)]
        if ended.is_some() {
            self.observe_agent_stop(AgentStopBoundary::AfterRequest);
        }
        wait_for_end(ended).await;
        self.instance_view(instance_id)
    }

    #[cfg(test)]
    pub(crate) fn observe_agent_stop(&self, boundary: AgentStopBoundary) {
        if let Some(reached) = self.agent_stop_boundary.get() {
            reached(boundary);
        }
    }

    /// 把 Run 的服务实例接管为 Background Job（票 66）。`source` 核对来源 Run 仍在执行（它的临时授权尚未到期），
    /// 调用方在 Run 的派发锁内调用，与 Run 结束互斥。实例仍在运行、没有停止请求时，先写下作业与它自己的授权，再把
    /// 实例改归作业：之后 Run 结束、撤销那次 Run 的批准都不再停止它，写入归属仍由它持有到收束确认。已是作业时返回
    /// 原作业；记录写不下时不接管，实例仍归属原 Run、随它收束。`granted_by` 是用户批准这次保留的审批（Agent 经
    /// `dev_server keep` 请求时，票 66 裁定 Q1）：作业的授权依赖它，撤销它即停止作业；用户在工作台直接保留时为 None。
    pub fn hand_over(
        &self,
        instance_id: &str,
        source: impl FnOnce(&str) -> Result<(), String>,
        granted_by: Option<&str>,
    ) -> Result<TerminalView, String> {
        let view = self.instance_view_or_reject_bash(instance_id)?;
        let run_id = match view.instance.owner {
            InstanceOwner::Run { run_id } => run_id,
            InstanceOwner::Job {
                current_instance: true,
                ..
            } => return Ok(view),
            InstanceOwner::Job {
                current_instance: false,
                ..
            } => return Err("这是后台作业的历史旧实例，不能再次接管".into()),
            InstanceOwner::User => {
                return Err("这是用户在工作台启动的终端，不归属任何 Run，不需要接管".into());
            }
        };
        source(&run_id)?;
        let session_id = self.claim(instance_id, &run_id, granted_by)?;
        (self.notify)(UiEvent::TerminalChanged(TerminalChanged { session_id }));
        self.instance_view(instance_id)
    }

    /// 在实例表的锁内接管（与停止互斥）：核对独立作业上限、运行中授权等价性与只读证明后写下持久化作业与独立授权，
    /// 再改归作业。返回会话身份。
    fn claim(
        &self,
        instance_id: &str,
        run_id: &str,
        granted_by: Option<&str>,
    ) -> Result<String, String> {
        let mut live = unpoisoned(&self.live);
        let entry = live
            .get_mut(instance_id)
            .ok_or("这个开发服务器已不在运行，不能接管")?;
        if let Some(reason) = &entry.stopping {
            return Err(format!("这个开发服务器已请求停止（{reason}），不能接管"));
        }
        let job_id = uuid::Uuid::now_v7().to_string();
        let grant_id = format!("grant-{job_id}");
        // 运行中终端原地接管为作业仅新增 1 个作业名额，不重复计终端名额（锁序：live -> capacity -> store）。
        let reservation = self.capacity.reserve_job_only(&self.store, &job_id)?;
        let mut store = self.store()?;
        let record = store
            .terminal_instance(instance_id)
            .map_err(|e| format!("读取终端记录失败：{e}"))?
            .ok_or_else(|| format!("实例 {instance_id} 不存在"))?;
        let (root, identity) = store
            .workspace_root(&record.view.workspace_id)
            .map_err(|e| format!("读取 Workspace 登记失败：{e}"))?
            .ok_or("目标 Workspace 已移除，不能接管为后台作业")?;
        job_grant::verify_handover_eligibility(
            &store,
            &self.supervisors,
            &record.view.workspace_id,
            &root,
            &record.grant,
            &record.view.instance.access,
            Some(run_id),
        )?;
        let read_only_verified =
            job_grant::verify_read_only_against_workspace(&record.grant, &root, identity);
        let access = job_access(&record.view.instance.access, &job_id);
        let scope = job_grant::build_write_scope(
            &record.view.workspace_id,
            &root,
            identity,
            &access,
            granted_by,
        );
        let all_scopes = job_grant::write_scopes_for(&scope);
        // 来源 Run 的 WriteSlot 已锁定主工作目录（all_scopes[0]）；此处为未被主根覆盖的额外可写路径
        // 与共享 Git 元数据目录原子补齐 WriteCoordinator 写入归属，与现有 WriteSlot 共同持有（票 174 P0-7）。
        let extra_scopes: Vec<crate::write_lease::WriteScope> = if read_only_verified {
            Vec::new()
        } else {
            let primary = all_scopes.first();
            all_scopes
                .iter()
                .skip(1)
                .filter(|s| primary.is_none_or(|p| !s.is_covered_by(p)))
                .cloned()
                .collect()
        };
        let acquired_extra_hold = self.acquire_job_write_hold(
            read_only_verified,
            extra_scopes,
            "目标 Workspace 的额外可写路径或共享 Git 元数据目录当前被其他受管写入者占用或排队中，禁止接管为可写后台作业",
        )?;
        let write_scope_json =
            serde_json::to_string(&scope).expect("PersistedWriteScope serializes");
        let command_json = job_grant::command_spec_json(
            &record.view.command,
            record.view.pty,
            record.service.as_ref().map(|s| s.port),
        );
        let job = NewJob {
            id: &job_id,
            grant_id: &grant_id,
            instance_id,
            source_run_id: Some(run_id),
            workspace_id: &record.view.workspace_id,
            command_json: &command_json,
            cwd: &root,
            grant: &record.grant,
            access: &access,
            write_scope_json: &write_scope_json,
            read_only_verified,
            grant_expires_at: None,
        };
        store.hand_over_instance(&job).map_err(|e| {
            format!("接管记录没能写下，服务仍归属 Run {run_id}、随该 Run 收束：{e}")
        })?;
        drop(store);
        reservation.commit();
        if let Some(extra_hold) = acquired_extra_hold {
            let mut hold_slot = unpoisoned(&entry.hold);
            let existing = hold_slot.take();
            *hold_slot = Some(Box::new((existing, extra_hold)));
        }
        *unpoisoned(&entry.write_scopes) = all_scopes;
        entry.run_id = None;
        entry.job_id = Some(job_id.clone());
        entry.grant_expires_at = None;
        entry.is_background_job.store(true, Ordering::SeqCst);
        entry
            .read_only_verified
            .store(read_only_verified, Ordering::SeqCst);
        entry
            .write_protected
            .store(!read_only_verified, Ordering::SeqCst);
        entry.approvals = granted_by.map(str::to_owned).into_iter().collect();
        let arm_ctx = DetachArmContext {
            job_id,
            instance_id: instance_id.to_owned(),
            session_id: entry.session_id.clone(),
            workspace_id: record.view.workspace_id.clone(),
            workspace_root: root,
            command: record.view.command.clone(),
            grant_expires_at: None,
            supervisor: entry.supervisor.clone(),
            detach_meta: entry.detach_meta.clone(),
        };
        let session_id = entry.session_id.clone();
        drop(live);
        self.begin_arm_job_detach(arm_ctx);
        Ok(session_id)
    }

    /// 将用户受管长命令终端原地提升为独立后台作业（`source_run_id = NULL`，票 174 P0-6／P0-7）：
    /// - 拒绝普通 Run 一次性 `bash` 命令、归属 Run 的服务（须走 `keep_service`）、旧历史实例与非运行中实例；
    /// - 仅新增 1 个独立后台作业名额（不重复计终端名额）；
    /// - 不可证明只读（`read_only_verified == false`）时原子非阻塞获取 `WriteCoordinator` 写入归属，若存在重叠持有者或等待者直接拒绝。
    pub fn promote_to_job(
        self: &Arc<Self>,
        instance_id: &str,
        grant_expires_at: Option<i64>,
    ) -> Result<TerminalView, String> {
        self.supervisors.lifecycle.decide(|| {
            if let Some(expires_at) = grant_expires_at
                && expires_at <= now_millis()
            {
                return Err("独立作业授权过期时间必须晚于当前时刻".into());
            }
            let view = self.instance_view_or_reject_bash(instance_id)?;
            match view.instance.owner {
                InstanceOwner::Job {
                    current_instance: true,
                    ..
                } => return Ok(view),
                InstanceOwner::Job {
                    current_instance: false,
                    ..
                } => return Err("这是后台作业的历史旧实例，不能再次转为后台作业".into()),
                InstanceOwner::Run { .. } => {
                    return Err(
                        "这是归属 Run 的开发服务器，请使用「保留为后台作业」完成接管".into(),
                    );
                }
                InstanceOwner::User => {}
            }
            let (session_id, ended) = self.promote_user_live(instance_id, grant_expires_at)?;
            if let Some(expires_at) = grant_expires_at {
                self.watch_grant_expiry(instance_id.to_owned(), expires_at, ended);
            }
            (self.notify)(UiEvent::TerminalChanged(TerminalChanged { session_id }));
            self.instance_view(instance_id)
        })?
    }

    fn promote_user_live(
        &self,
        instance_id: &str,
        grant_expires_at: Option<i64>,
    ) -> Result<(String, watch::Receiver<bool>), String> {
        let mut live = unpoisoned(&self.live);
        let entry = live
            .get_mut(instance_id)
            .ok_or("这个终端实例已不在运行，不能转为后台作业")?;
        if let Some(reason) = &entry.stopping {
            return Err(format!(
                "这个终端实例已请求停止（{reason}），不能转为后台作业"
            ));
        }
        let job_id = uuid::Uuid::now_v7().to_string();
        let reservation = self.capacity.reserve_job_only(&self.store, &job_id)?;
        let record = self.instance_record(instance_id)?;
        self.verify_active_workspace(&record.view.workspace_id)?;
        let (read_only_verified, acquired_hold, write_scopes, workspace_root) =
            self.persist_user_promotion(&record, &job_id, instance_id, grant_expires_at)?;
        reservation.commit();
        if let Some(hold) = acquired_hold {
            *unpoisoned(&entry.hold) = Some(hold);
        }
        *unpoisoned(&entry.write_scopes) = write_scopes;
        entry.job_id = Some(job_id.clone());
        entry.grant_expires_at = grant_expires_at;
        entry.is_background_job.store(true, Ordering::SeqCst);
        entry
            .read_only_verified
            .store(read_only_verified, Ordering::SeqCst);
        entry
            .write_protected
            .store(!read_only_verified, Ordering::SeqCst);
        let arm_ctx = DetachArmContext {
            job_id,
            instance_id: instance_id.to_owned(),
            session_id: entry.session_id.clone(),
            workspace_id: record.view.workspace_id.clone(),
            workspace_root,
            command: record.view.command.clone(),
            grant_expires_at,
            supervisor: entry.supervisor.clone(),
            detach_meta: entry.detach_meta.clone(),
        };
        let session_id = entry.session_id.clone();
        let ended = entry.ended.clone();
        drop(live);
        self.begin_arm_job_detach(arm_ctx);
        Ok((session_id, ended))
    }

    fn persist_user_promotion(
        &self,
        record: &TerminalRecord,
        job_id: &str,
        instance_id: &str,
        grant_expires_at: Option<i64>,
    ) -> Result<
        (
            bool,
            Option<Hold>,
            Vec<crate::write_lease::WriteScope>,
            String,
        ),
        String,
    > {
        let grant_id = format!("grant-{job_id}");
        let mut store = self.store()?;
        let (root, identity) = store
            .workspace_root(&record.view.workspace_id)
            .map_err(|e| format!("读取 Workspace 登记失败：{e}"))?
            .ok_or("目标 Workspace 不存在或已移除，不能转为后台作业")?;
        job_grant::verify_handover_eligibility(
            &store,
            &self.supervisors,
            &record.view.workspace_id,
            &root,
            &record.grant,
            &record.view.instance.access,
            None,
        )?;
        let read_only_verified =
            job_grant::verify_read_only_against_workspace(&record.grant, &root, identity);
        let access = job_access(&record.view.instance.access, job_id);
        let scope =
            job_grant::build_write_scope(&record.view.workspace_id, &root, identity, &access, None);
        let write_scopes = job_grant::write_scopes_for(&scope);
        let acquired_hold = self.acquire_job_write_hold(
            read_only_verified,
            write_scopes.clone(),
            "目标 Workspace 或关联写入范围当前被其他受管写入者占用或排队中，禁止将可写终端直接转为后台作业",
        )?;
        let write_scope_json =
            serde_json::to_string(&scope).expect("PersistedWriteScope serializes");
        let command_json = job_grant::command_spec_json(
            &record.view.command,
            record.view.pty,
            record.service.as_ref().map(|s| s.port),
        );
        let job = NewJob {
            id: job_id,
            grant_id: &grant_id,
            instance_id,
            source_run_id: None,
            workspace_id: &record.view.workspace_id,
            command_json: &command_json,
            cwd: &root,
            grant: &record.grant,
            access: &access,
            write_scope_json: &write_scope_json,
            read_only_verified,
            grant_expires_at,
        };
        store
            .hand_over_instance(&job)
            .map_err(|e| format!("独立后台作业记录没能写下，未转为后台作业：{e}"))?;
        Ok((read_only_verified, acquired_hold, write_scopes, root))
    }

    fn acquire_job_write_hold(
        &self,
        read_only_verified: bool,
        scopes: Vec<crate::write_lease::WriteScope>,
        conflict_msg: &str,
    ) -> Result<Option<Hold>, String> {
        if read_only_verified || scopes.is_empty() {
            return Ok(None);
        }
        let coalesced = crate::write_lease::WriteScope::coalesce_scopes(scopes);
        let leases = self
            .writes
            .try_acquire_all_immediate(coalesced)
            .ok_or_else(|| conflict_msg.to_owned())?;
        Ok(Some(Box::new(leases)))
    }

    /// 按持久化独立作业授权显式重启已收束的后台作业（票 174 P0-7）：
    /// - 拒绝旧实例仍在运行／挂起／收束未决／经异常恢复手工解除的作业；
    /// - 重验目录身份、规则、保留批准、过期时间与工具链，不创建 Agent Run；
    /// - 在新建专属单实例监督器内启动新 `terminal_instance`，保留全部历史旧实例记录。
    pub async fn restart_background_job(
        self: &Arc<Self>,
        job_id: &str,
        size: Option<TermSize>,
    ) -> Result<TerminalView, String> {
        let admission = self.supervisors.lifecycle.enter()?;
        let job = self
            .store()?
            .background_job_record(job_id)
            .map_err(|e| format!("读取后台作业记录失败：{e}"))?
            .ok_or_else(|| format!("后台作业 {job_id} 不存在"))?;
        self.ensure_job_previous_settled(&job.current_instance_id)?;
        job_grant::preflight_restart(&job, &self.store)?;
        if let Some(port) = job.service_port
            && service::port_taken(port).await
        {
            return Err(service::occupied(port));
        }
        let new_instance_id = uuid::Uuid::now_v7().to_string();
        let reservation =
            self.capacity
                .reserve_terminal_and_job(&self.store, &new_instance_id, job_id)?;
        let supervisor = self
            .supervisors
            .spawn_detachable_admitted(&new_instance_id, &admission)
            .await?;
        let (session_id, ended) = admission.commit(|| {
            self.commit_job_restart(&job, &new_instance_id, size, reservation, supervisor)
        })?;
        if let Some(expires_at) = job.grant_expires_at {
            self.watch_grant_expiry(new_instance_id.clone(), expires_at, ended);
        }
        (self.notify)(UiEvent::TerminalChanged(TerminalChanged { session_id }));
        self.instance_view(&new_instance_id)
    }

    fn commit_job_restart(
        &self,
        job: &crate::store::StoredBackgroundJob,
        new_instance_id: &str,
        size: Option<TermSize>,
        reservation: CapReservation,
        supervisor: Supervisor,
    ) -> Result<(String, watch::Receiver<bool>), String> {
        let mut live = unpoisoned(&self.live);
        self.verify_active_workspace(&job.workspace_id)?;
        self.ensure_job_previous_settled_unlocked(&live, &job.current_instance_id)?;
        let plan = job_grant::build_restart_plan(
            job,
            &self.store,
            &self.supervisors,
            &self.toolchain,
            new_instance_id,
        )?;
        let hold = self.acquire_job_write_hold(
            job.read_only_verified,
            plan.write_scopes.clone(),
            "目标 Workspace 或关联写入范围当前被其他受管写入者占用或排队中，无法重启可写后台作业",
        )?;
        let new_inst = new_instance(new_instance_id, &job.session_id, &plan.prepared, None);
        let replaced = self
            .store()?
            .restart_background_job_instance(&job.job_id, &job.current_instance_id, &new_inst)
            .map_err(|e| format!("后台作业重启记录没能写下，未启动：{e}"))?;
        if !replaced {
            return Err("该后台作业已被另一次并发重启替换，未启动新实例".into());
        }
        reservation.commit();
        let launch = Launch {
            session_id: &job.session_id,
            command: &job.command,
            size: job.pty.then(|| size.unwrap_or(DEFAULT_SIZE)),
            service_port: job.service_port,
            workspace_read_only: job.read_only_verified,
        };
        let supervisor = Arc::new(supervisor);
        let workspace_root = plan.prepared.root.clone();
        self.launch(
            &mut live,
            new_instance_id,
            launch,
            plan.prepared,
            supervisor.clone(),
            Starter::Job {
                job_id: job.job_id.clone(),
                hold,
                write_scopes: plan.write_scopes,
                read_only_verified: job.read_only_verified,
                keep_approval_id: plan.keep_approval_id,
                grant_expires_at: job.grant_expires_at,
            },
        );
        let (ended, detach_meta) = {
            let entry = live
                .get(new_instance_id)
                .expect("刚登记的重启作业实例在运行表中");
            (entry.ended.clone(), entry.detach_meta.clone())
        };
        drop(live);
        self.begin_arm_job_detach(DetachArmContext {
            job_id: job.job_id.clone(),
            instance_id: new_instance_id.to_owned(),
            session_id: job.session_id.clone(),
            workspace_id: job.workspace_id.clone(),
            workspace_root,
            command: job.command.clone(),
            grant_expires_at: job.grant_expires_at,
            supervisor,
            detach_meta,
        });
        Ok((job.session_id.clone(), ended))
    }

    fn ensure_job_previous_settled(&self, previous_instance_id: &str) -> Result<(), String> {
        let live = unpoisoned(&self.live);
        self.ensure_job_previous_settled_unlocked(&live, previous_instance_id)
    }

    fn ensure_job_previous_settled_unlocked(
        &self,
        live: &HashMap<String, Live>,
        previous_instance_id: &str,
    ) -> Result<(), String> {
        if live.contains_key(previous_instance_id) {
            return Err("后台作业当前实例仍在运行或已挂起，请先停止并确认收束后再重启".into());
        }
        let instance = self.instance_record(previous_instance_id)?.view.instance;
        let released = instance.user_release.as_ref().is_some_and(|r| r.applies);
        if released {
            // 票 176：崩溃后因 PID 复用或校验失败标记 lost + Pending 且已经过逐实例人工释放的后台作业，
            // 允许按持久化独立作业授权显式重启（生成全新实例，历史旧实例保持不变）；其他非 lost 人工释放沿用票 174 拒绝语义。
            if matches!(instance.state, TerminalState::Lost { .. })
                && matches!(instance.collection, Some(ProcessCollection::Pending { .. }))
            {
                return Ok(());
            }
            return Err("后台作业旧实例经由异常恢复手工解除占用，不能直接按旧授权重启".into());
        }
        match (instance.ended_at, &instance.collection, &instance.state) {
            (None, ..) => Err("后台作业当前实例尚未结束，不能重启".into()),
            (Some(_), Some(ProcessCollection::Collected { .. }), _) => Ok(()),
            (Some(_), None, TerminalState::StartFailed { .. }) => Ok(()),
            _ => Err("后台作业旧实例的进程组收束未确认，不能重启".into()),
        }
    }

    /// 唤醒巡检：按绝对墙钟时刻立刻收束授权已到期的活跃后台作业（票 175：休眠不冻结授权期限）。
    pub fn sweep_expired_jobs(&self) -> Vec<String> {
        let now = now_millis();
        let expired: Vec<String> = unpoisoned(&self.live)
            .iter()
            .filter(|(_, live)| {
                live.stopping.is_none() && live.grant_expires_at.is_some_and(|exp| now >= exp)
            })
            .map(|(id, _)| id.clone())
            .collect();
        for instance_id in &expired {
            let _ = self.stop_for_task(instance_id, EXPIRED);
        }
        expired
    }

    fn watch_grant_expiry(
        self: &Arc<Self>,
        instance_id: String,
        expires_at: i64,
        mut ended: watch::Receiver<bool>,
    ) {
        let weak = Arc::downgrade(self);
        let tracked_id = instance_id.clone();
        let task = self.runtime.spawn(async move {
            loop {
                let remaining_ms = expires_at.saturating_sub(now_millis());
                if remaining_ms <= 0 {
                    if let Some(terminals) = weak.upgrade() {
                        let _ = terminals.stop_for_task(&instance_id, EXPIRED);
                    }
                    break;
                }
                let slice_ms = (remaining_ms as u64).min(1_000);
                tokio::select! {
                    _ = ended.wait_for(|done| *done) => break,
                    () = tokio::time::sleep(Duration::from_millis(slice_ms)) => {}
                }
            }
        });
        unpoisoned(&self.completion).keep(TerminalTask {
            label: "独立作业到期监控",
            instance_id: tracked_id,
            handle: task,
            #[cfg(test)]
            probe: None,
        });
    }

    fn instance_view_or_reject_bash(&self, instance_id: &str) -> Result<TerminalView, String> {
        match self.instance_view(instance_id) {
            Ok(view) => Ok(view),
            Err(err) => {
                if self
                    .store()
                    .ok()
                    .and_then(|s| s.is_tool_call_id(instance_id).ok())
                    .unwrap_or(false)
                {
                    return Err(format!(
                        "命令 {instance_id} 是普通 Run 一次性工具调用（非专属单实例监督器运行），不支持原地转为独立后台作业"
                    ));
                }
                Err(err)
            }
        }
    }

    /// 票 172／174 暂停释锁核验：若该 Run 仍有未交接的运行中／收束未决服务，或同重叠 `WriteScope` 上存在活跃可写
    /// `BackgroundJob`（已核实只读的作业除外），返回保留写入归属的原因；均不存在时为 None。
    pub(crate) fn pause_write_hold_reason(
        &self,
        run_id: &str,
        scope: &crate::write_lease::WriteScope,
    ) -> Option<String> {
        {
            let live = unpoisoned(&self.live);
            if live
                .values()
                .any(|entry| entry.run_id.as_deref() == Some(run_id))
            {
                return Some("本 Run 仍有未交接的运行中开发服务器".into());
            }
            if live.values().any(|entry| {
                entry.is_background_job.load(Ordering::SeqCst)
                    && !entry.read_only_verified.load(Ordering::SeqCst)
                    && unpoisoned(&entry.write_scopes)
                        .iter()
                        .any(|ws| ws.overlaps(scope))
            }) {
                return Some("同工作目录仍有活跃可写 Background Job".into());
            }
        }
        {
            let settling = unpoisoned(&self.settling);
            if settling
                .values()
                .any(|entry| entry.run_id.as_deref() == Some(run_id))
            {
                return Some("本 Run 仍有收束核对中的开发服务器".into());
            }
            if settling.values().any(|entry| {
                entry.is_background_job
                    && !entry.read_only_verified
                    && entry.write_scopes.iter().any(|ws| ws.overlaps(scope))
            }) {
                return Some("同工作目录仍有收束核对中的可写 Background Job".into());
            }
        }
        let kept = unpoisoned(&self.kept);
        if kept
            .iter()
            .any(|entry| entry.run_id.as_deref() == Some(run_id))
        {
            return Some("本 Run 仍有收束未决的开发服务器".into());
        }
        if kept.iter().any(|entry| {
            entry.is_background_job
                && !entry.read_only_verified
                && entry.write_scopes.iter().any(|ws| ws.overlaps(scope))
        }) {
            return Some("同工作目录仍有收束未决的可写 Background Job".into());
        }
        None
    }

    /// Run 结束（或停止、Gateway 断开）且没有被接管：按原 Run 收束它仍在运行的服务实例（票 65、票 66 ③）。
    pub fn end_run(&self, run_id: &str, why: &str) {
        self.stop_dependent(why, |live| live.run_id.as_deref() == Some(run_id));
    }

    /// 一次批准被撤销（票 59）：授权依赖它的运行中实例随即停止。
    pub fn revoke_approval(&self, approval_id: &str) {
        self.stop_dependent(REVOKED, |live| {
            live.approvals.iter().any(|a| a == approval_id)
        });
    }

    /// 运行中实例赖以运行的授权已失效（Run 结束、批准撤销、规则删除）：`depends` 的实例随即停止，停止请求记不下也
    /// 照样停止并报告缺口（票 66 ③与裁定 Q3，票 10 第 137 行），不让它靠已失效的授权继续存活。
    fn stop_dependent(&self, why: &str, depends: impl Fn(&Live) -> bool) {
        let stopped = self.stop_selected(&mut unpoisoned(&self.live), why, depends);
        for stop in stopped {
            self.announce_stop(stop);
        }
    }

    fn instance_view(&self, instance_id: &str) -> Result<TerminalView, String> {
        Ok(self.noted(self.instance_record(instance_id)?))
    }

    fn instance_record(&self, instance_id: &str) -> Result<TerminalRecord, String> {
        self.store()?
            .terminal_instance(instance_id)
            .map_err(|e| format!("读取终端记录失败：{e}"))?
            .ok_or_else(|| format!("实例 {instance_id} 不存在"))
    }

    /// 写给实例标准输入的文本；`close` 随后关闭它。
    pub fn input(&self, instance_id: &str, data: &str, close: bool) -> TerminalAnswer {
        self.with_live(instance_id, |live| {
            live.supervisor
                .input(live.exec_id, data.as_bytes().to_vec(), close);
            Ok(())
        })
    }

    /// 调整实例伪终端的尺寸。
    pub fn resize(&self, instance_id: &str, size: TermSize) -> TerminalAnswer {
        self.with_live(instance_id, |live| {
            if !live.pty {
                return Err("这个终端经管道运行，没有终端尺寸".into());
            }
            live.supervisor.resize(live.exec_id, size);
            Ok(())
        })
    }

    /// 挂起当前仍在运行实例的已声明进程组（`SIGSTOP`，经 `(pid, started_micros)` 核实，票 174）。
    /// 挂起期间始终保留既有资源与 `WriteLease`（不承诺冻结已脱离进程组的后代）；旧实例或停止中实例一律拒绝。
    pub fn suspend(&self, instance_id: &str) -> TerminalAnswer {
        self.with_live(instance_id, |live| {
            if !live.started.load(Ordering::SeqCst) {
                return Err("进程尚未报告组长身份，暂不能挂起进程组".into());
            }
            live.supervisor.suspend(live.exec_id);
            Ok(())
        })
    }

    /// 继续已挂起实例的进程组（`SIGCONT`，经 `(pid, started_micros)` 核实，票 174）。
    /// 旧实例、已结束或正在停止的实例一律拒绝。
    pub fn resume(&self, instance_id: &str) -> TerminalAnswer {
        self.with_live(instance_id, |live| {
            if !live.started.load(Ordering::SeqCst) {
                return Err("进程尚未报告组长身份，暂不能继续进程组".into());
            }
            live.supervisor.resume(live.exec_id);
            Ok(())
        })
    }

    /// 用户停止实例：先尝试记下停止请求，再请监督器按挂起态双策略收束进程组；
    /// 即使满盘／核心库写入失败，也记录缺口并照常发出停止信号，绝不静默拒绝（票 171 P0-3、票 174）。
    pub fn stop(&self, instance_id: &str) -> TerminalAnswer {
        self.stop_for_task(instance_id, USER_STOP)
    }

    /// 以指定原因停止仍在运行的实例（供用户停止、`stop_task` 与独立作业授权到期复用）。
    pub fn stop_for_task(&self, instance_id: &str, reason: &str) -> TerminalAnswer {
        match self.stop_live_outcome(instance_id, reason, Unrecorded::StopAndReportGap) {
            Ok(Some(StopLiveOutcome {
                persistence_gap: None,
                ..
            })) => TerminalAnswer::Accepted,
            Ok(Some(StopLiveOutcome {
                persistence_gap: Some(gap),
                ..
            })) => TerminalAnswer::AttemptedUnpersisted {
                detail: format!("已尝试停止实例，但停止请求未能写入核心库：{gap}"),
                outcome: durio_protocol::app::ControlOutcomeFacts {
                    dispatch_sealed_or_stop_attempted: true,
                    intent_persisted: false,
                    collection_confirmed: false,
                    persistence_gap: Some(gap),
                },
            },
            Ok(None) => not_running(),
            Err(detail) => TerminalAnswer::Refused { detail },
        }
    }

    /// 首次确认退出只停止这个已捕获的实例；若其为已脱离后台作业，先持久化 `quit_disarmed` 并在高优通道
    /// 严格早于 `Stop` 发送 `DisableDetachOnCrash`（票 176）。即使满盘／写库失败也照常撤防并发出停止信号（票 171 P0-3）。
    pub(crate) fn request_quit_stop(&self, instance_id: &str) -> Result<(), String> {
        let disarm_gap = self.disarm_live_job_for_quit(instance_id);
        let stop_res = self.stop_live_outcome(
            instance_id,
            "用户确认退出，请求停止实例",
            Unrecorded::StopAndReportGap,
        )?;
        match (disarm_gap, stop_res) {
            (
                _,
                Some(StopLiveOutcome {
                    persistence_gap: Some(gap),
                    ..
                }),
            ) => Err(format!(
                "已尝试停止实例 {instance_id}，但退出停止请求未能写入核心库：{gap}"
            )),
            (Some(gap), _) => Err(format!(
                "已发送脱离撤防与停止信号给实例 {instance_id}，但 quit_disarmed 未能写入核心库：{gap}"
            )),
            _ => Ok(()),
        }
    }

    /// 供 `request_quit_stop` 与正常关机 `close()` 共用：持久化 `quit_disarmed` 并在高优 FIFO 队列排入 `DisableDetachOnCrash`。
    fn disarm_live_job_for_quit(&self, instance_id: &str) -> Option<String> {
        let live = unpoisoned(&self.live);
        let target = live.get(instance_id)?;
        let job_id = target.job_id.as_deref()?;
        let gap = self
            .store()
            .and_then(|mut s| {
                s.disarm_job_detach_for_quit(job_id, instance_id)
                    .map(|_| ())
                    .map_err(|e| {
                        s.observe_sqlite_error(&e, "后台作业退出撤防状态写入失败");
                        e.to_string()
                    })
            })
            .err();
        target.supervisor.disable_detach_on_crash(job_id.to_owned());
        gap
    }

    /// 在外部浏览器打开开发服务器实例的实际地址：只对仍在运行、此刻核对为就绪的实例。
    pub fn open_service(&self, instance_id: &str) -> TerminalAnswer {
        let live = unpoisoned(&self.live).contains_key(instance_id);
        let url = match unpoisoned(&self.checks).get(instance_id) {
            Some(Check::Ready(address)) if live => service::url(*address),
            _ => {
                return TerminalAnswer::Refused {
                    detail: "这个实例不是仍在运行且已就绪的开发服务器，不打开浏览器".into(),
                };
            }
        };
        match (self.open_url)(&url) {
            Ok(()) => TerminalAnswer::Accepted,
            Err(e) => TerminalAnswer::Refused {
                detail: format!("没能打开浏览器：{e}"),
            },
        }
    }

    /// 当前项目的全部终端会话与后台作业（含历史已移除 Workspace）；没有当前项目时为空。
    #[cfg(test)]
    pub fn list(&self) -> Result<Vec<TerminalView>, String> {
        self.list_for(None, None)
    }

    /// 按项目（与可选 Workspace 过滤）列出全部终端与后台作业（票 147）；
    /// `project_id` 与 `workspace_id` 都为 None 时回退到当前项目。
    pub fn list_for(
        &self,
        project_id: Option<&str>,
        workspace_id: Option<&str>,
    ) -> Result<Vec<TerminalView>, String> {
        let records = match (project_id, workspace_id) {
            (Some(project_id), workspace_id) => self
                .store()?
                .project_terminals(project_id, workspace_id)
                .map_err(|e| format!("读取终端记录失败：{e}"))?,
            (None, Some(workspace_id)) => self
                .store()?
                .terminals(workspace_id)
                .map_err(|e| format!("读取终端记录失败：{e}"))?,
            (None, None) => {
                let Some(project) = self.workbench.current_project()? else {
                    return Ok(Vec::new());
                };
                self.store()?
                    .project_terminals(&project.project.id, None)
                    .map_err(|e| format!("读取终端记录失败：{e}"))?
            }
        };
        Ok(records.into_iter().map(|r| self.noted(r)).collect())
    }

    /// 跨项目全部仍活跃的终端与后台作业（票 147）：切换 Project 时仍保留活跃终端可见性与停止入口。
    pub fn list_active(&self) -> Result<Vec<TerminalView>, String> {
        let records = self
            .store()?
            .active_terminals()
            .map_err(|e| format!("读取活跃终端记录失败：{e}"))?;
        Ok(records.into_iter().map(|r| self.noted(r)).collect())
    }

    /// 宿主保留的该实例输出。
    pub fn output(&self, instance_id: &str) -> TerminalOutput {
        let outputs = unpoisoned(&self.outputs);
        let output = outputs.get(instance_id);
        TerminalOutput {
            instance_id: instance_id.to_owned(),
            chunks: output.map_or_else(Vec::new, |o| {
                o.chunks.iter().map(|(chunk, _)| chunk.clone()).collect()
            }),
            dropped_bytes: output.map_or(0, |o| o.dropped),
        }
    }

    /// 删除规则与终端实际派发、交互及接管互斥；删除提交或进入满盘撤权隔离后，依赖它的实例立刻停止且不再接收输入（票 171）。
    /// Run 调用者先取得其工具派发锁，然后才进入这里。
    pub fn revoke_rule<T>(
        &self,
        rule_id: i64,
        remove: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        let mut live = unpoisoned(&self.live);
        let result = remove();
        let should_stop = result.is_ok() || self.quarantine.is_rule_revoked(rule_id);
        let stopped = if should_stop {
            self.stop_selected(&mut live, REVOKED, |live| live.rules.contains(&rule_id))
        } else {
            Vec::new()
        };
        drop(live);
        for stop in stopped {
            self.announce_stop(stop);
        }
        result
    }

    /// 应用退出：关闭全部实例的执行监督器（它们终止仍在运行的命令后退出），仍在运行的实例以此为由记为丢失。
    /// 等各实例记下结局（监督器终止命令、宿主核对进程组）再返回：应用随即退出、运行时丢弃，未完成的收束会被
    /// 打断——监督器随句柄被强制结束，来不及收束的交互会话成为孤儿（票 65 诊断）。最多等一次停止的宽限与余量。
    pub async fn close(&self) -> Vec<String> {
        let deadline = tokio::time::Instant::now() + STOP_GRACE + KILL_WAIT + RESTART_MARGIN;
        // 票 176：正常退出／关机先对全部活后台作业落盘 `quit_disarmed` 并发送 `DisableDetachOnCrash` + `Stop`，
        // 等其自然收束并清理 `jobs/` 文件后再关闭其余通道，确保干净退出零残留。
        let job_waits = self.disarm_and_stop_all_jobs_for_clean_close();
        for mut ended in job_waits {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            if remaining.is_zero() {
                break;
            }
            let _ = tokio::time::timeout(remaining, ended.wait_for(|done| *done)).await;
        }
        self.close_live();
        loop {
            let (problems, pending) = {
                let mut completion = unpoisoned(&self.completion);
                (completion.problems(), !completion.waiting.is_empty())
            };
            if !pending || tokio::time::Instant::now() >= deadline {
                return problems;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    fn disarm_and_stop_all_jobs_for_clean_close(&self) -> Vec<watch::Receiver<bool>> {
        let job_instances: Vec<String> = {
            let live = unpoisoned(&self.live);
            live.iter()
                .filter(|(_, entry)| entry.job_id.is_some())
                .map(|(id, _)| id.clone())
                .collect()
        };
        let mut waits = Vec::new();
        for instance_id in job_instances {
            let _ = self.disarm_live_job_for_quit(&instance_id);
            if let Ok(Some(ended)) = self.stop_live(&instance_id, APP_QUIT, Unrecorded::StopAnyway)
            {
                waits.push(ended);
            }
        }
        waits
    }

    fn close_live(&self) {
        let mut live = unpoisoned(&self.live);
        live.values()
            .for_each(|live| live.supervisor.close_for(APP_QUIT));
        live.clear();
    }

    pub(crate) fn force_close(&self) -> Vec<String> {
        self.close_live();
        let mut completion = unpoisoned(&self.completion);
        completion.forcing = true;
        let problems = completion.problems();
        for task in &completion.waiting {
            task.handle.abort();
        }
        problems
    }

    #[cfg(test)]
    pub fn supervisor_pid_for_test(&self, instance_id: &str) -> Option<u32> {
        unpoisoned(&self.live)
            .get(instance_id)
            .map(|live| live.supervisor.pid())
    }

    #[cfg(test)]
    pub(crate) fn hold_next_follow_for_test(
        &self,
        boundary: FollowBoundary,
    ) -> crate::test_support::ExitTaskProbe {
        let slot = match boundary {
            FollowBoundary::BeforeEnd => &self.next_follow_outcome,
            FollowBoundary::AfterEnd => &self.next_follow_exit,
        };
        crate::test_support::ExitTaskState::arm_next(slot)
    }

    #[cfg(test)]
    pub(crate) fn hold_next_service_watch_end_for_test(
        &self,
    ) -> crate::test_support::ExitTaskProbe {
        crate::test_support::ExitTaskState::arm_next(&self.next_watch_exit)
    }

    #[cfg(test)]
    fn prepare(&self, workspace_id: &str, instance_id: &str) -> Result<Prepared, String> {
        self.prepare_with_mode(workspace_id, instance_id, false)
    }

    fn prepare_with_mode(
        &self,
        workspace_id: &str,
        instance_id: &str,
        workspace_read_only: bool,
    ) -> Result<Prepared, String> {
        workspace_execution::prepare_with_mode(
            &self.store,
            &self.supervisors,
            &self.toolchain,
            workspace_id,
            instance_id,
            workspace_read_only,
        )
    }

    fn is_grant_read_only(&self, workspace_id: &str, grant: &ExecutionGrant) -> bool {
        let Ok(store) = self.store() else {
            return false;
        };
        let Ok(Some((root, identity))) = store.workspace_root(workspace_id) else {
            return false;
        };
        job_grant::verify_read_only_against_workspace(grant, &root, identity)
    }

    /// 核对指定 Workspace 存在、未移除（`removed_at IS NULL`）且目录此刻可用（`Available`；票 147）。
    fn verify_active_workspace(&self, workspace_id: &str) -> Result<(), String> {
        match self.workbench.root_of(workspace_id)? {
            Ok(_) => Ok(()),
            Err(FileRefusal::NoWorkspace) => Err("目标 Workspace 不存在或已移除，未启动".into()),
            Err(FileRefusal::WorkspaceUnavailable { problem }) => {
                Err(format!("Workspace 不可用（{problem:?}），未启动"))
            }
            Err(other) => Err(format!("Workspace 不可用（{other:?}），未启动")),
        }
    }

    /// 把已登记的实例交给它的执行监督器，并跟随它的事件直到结束。
    fn launch(
        &self,
        table: &mut HashMap<String, Live>,
        instance_id: &str,
        launch: Launch<'_>,
        prepared: Prepared,
        supervisor: Arc<Supervisor>,
        starter: Starter,
    ) {
        let exec_id = supervisor.next_exec_id();
        let events = supervisor.spawn(
            exec_id,
            launch.command,
            &prepared.root,
            &prepared.authorized,
            launch.size,
        );
        let (ended_tx, ended) = watch::channel(false);
        let rules = workspace_execution::rule_ids(&prepared.access);
        let mut approvals: Vec<String> = prepared
            .access
            .iter()
            .filter_map(|a| match &a.source {
                AccessSource::Approval { approval_id } => Some(approval_id.clone()),
                AccessSource::Rule { .. } | AccessSource::Job { .. } => None,
            })
            .collect();
        let (
            run_id,
            job_id,
            hold,
            job_write_scopes,
            is_job_initial,
            ro_initial,
            write_protected_initial,
            grant_expires_at,
        ) = match starter {
            Starter::User { read_only_verified } => (
                None,
                None,
                None,
                Vec::new(),
                false,
                read_only_verified,
                false,
                None,
            ),
            Starter::Run { run_id, hold } => (
                Some(run_id),
                None,
                Some(hold),
                Vec::new(),
                false,
                false,
                true,
                None,
            ),
            Starter::Job {
                job_id,
                hold,
                write_scopes,
                read_only_verified,
                keep_approval_id,
                grant_expires_at,
            } => {
                if let Some(apr) = keep_approval_id {
                    approvals.push(apr);
                }
                (
                    None,
                    Some(job_id),
                    hold,
                    write_scopes,
                    true,
                    read_only_verified,
                    !read_only_verified,
                    grant_expires_at,
                )
            }
        };
        let identity = self
            .store()
            .ok()
            .and_then(|s| s.workspace_root(&prepared.workspace_id).ok().flatten())
            .and_then(|(_, identity)| identity);
        let initial_scopes = if job_write_scopes.is_empty() {
            vec![crate::write_lease::WriteScope::new(
                &prepared.root,
                identity,
            )]
        } else {
            job_write_scopes
        };
        let write_scopes: SharedWriteScopes = Arc::new(Mutex::new(initial_scopes));
        let is_background_job = Arc::new(AtomicBool::new(is_job_initial));
        let read_only_verified = Arc::new(AtomicBool::new(ro_initial));
        let write_protected = Arc::new(AtomicBool::new(write_protected_initial));
        let started = Arc::new(AtomicBool::new(false));
        let shared_hold = Arc::new(Mutex::new(hold));
        let detach_meta: SharedDetachMeta = Arc::new(Mutex::new(None));
        let instance_id = instance_id.to_owned();
        unpoisoned(&self.outputs).insert(instance_id.clone(), Output::default());
        let live = Live {
            session_id: launch.session_id.to_owned(),
            supervisor: supervisor.clone(),
            exec_id,
            pty: launch.size.is_some(),
            run_id: run_id.clone(),
            job_id,
            write_scopes: write_scopes.clone(),
            is_background_job: is_background_job.clone(),
            read_only_verified: read_only_verified.clone(),
            write_protected: write_protected.clone(),
            started: started.clone(),
            hold: shared_hold.clone(),
            detach_meta: detach_meta.clone(),
            rules,
            approvals,
            grant_expires_at,
            stopping: None,
            ended: ended.clone(),
        };
        table.insert(instance_id.clone(), live);
        let follow = Follow {
            runtime: self.runtime.clone(),
            area: self.area.clone(),
            store: self.store.clone(),
            outputs: self.outputs.clone(),
            notify: self.notify.clone(),
            session_id: launch.session_id.to_owned(),
            instance_id,
            run_id,
            write_scopes,
            is_background_job,
            read_only_verified,
            started,
            service: launch
                .service_port
                .map(|port| (port, self.checks.clone(), ended.clone())),
            hold: shared_hold,
            detach_meta,
            supervisor: Some(supervisor),
            kept: self.kept.clone(),
            settling: self.settling.clone(),
            completion: self.completion.clone(),
            #[cfg(test)]
            watch_exit: unpoisoned(&self.next_watch_exit).take(),
        };
        self.spawn_follow(follow, events, ended_tx);
    }

    /// 票 176：启动重连成功后把已验真的存活脱离后台作业挂回 `Terminals`，回放离线缓冲与截断字节并接续实时流。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn attach_reconnected_job(
        self: &Arc<Self>,
        job: &crate::store::StoredBackgroundJob,
        supervisor: Arc<Supervisor>,
        events: mpsc::UnboundedReceiver<Interactive>,
        exec_id: u64,
        leader: u32,
        detached_socket: Option<String>,
        hold: Option<Hold>,
        buffered_output: Vec<BufferedChunk>,
        dropped_bytes: u64,
        keep_approval_id: Option<String>,
    ) {
        self.seed_output_buffer(&job.current_instance_id, buffered_output, dropped_bytes);
        let (ended_tx, ended) = watch::channel(false);
        let rules = workspace_execution::rule_ids(&job.access);
        let mut approvals: Vec<String> = job
            .access
            .iter()
            .filter_map(|a| match &a.source {
                AccessSource::Approval { approval_id } => Some(approval_id.clone()),
                AccessSource::Rule { .. } | AccessSource::Job { .. } => None,
            })
            .collect();
        if let Some(apr) = keep_approval_id {
            approvals.push(apr);
        }
        let identity = self
            .store()
            .ok()
            .and_then(|s| s.workspace_root(&job.workspace_id).ok().flatten())
            .and_then(|(_, identity)| identity);
        let write_scopes: SharedWriteScopes = Arc::new(Mutex::new(
            job_grant::parse_write_scopes_fallback(&job.cwd, identity, Some(&job.write_scope_json)),
        ));
        let is_background_job = Arc::new(AtomicBool::new(true));
        let read_only_verified = Arc::new(AtomicBool::new(job.read_only_verified));
        let write_protected = Arc::new(AtomicBool::new(!job.read_only_verified));
        let started = Arc::new(AtomicBool::new(true));
        let shared_hold = Arc::new(Mutex::new(hold));
        let detach_meta: SharedDetachMeta = Arc::new(Mutex::new(
            detached_socket.map(|rel| (job.job_id.clone(), rel)),
        ));
        let instance_id = job.current_instance_id.clone();

        {
            let mut table = unpoisoned(&self.live);
            table.insert(
                instance_id.clone(),
                Live {
                    session_id: job.session_id.clone(),
                    supervisor: supervisor.clone(),
                    exec_id,
                    pty: job.pty,
                    run_id: None,
                    job_id: Some(job.job_id.clone()),
                    write_scopes: write_scopes.clone(),
                    is_background_job: is_background_job.clone(),
                    read_only_verified: read_only_verified.clone(),
                    write_protected: write_protected.clone(),
                    started: started.clone(),
                    hold: shared_hold.clone(),
                    detach_meta: detach_meta.clone(),
                    rules,
                    approvals,
                    grant_expires_at: job.grant_expires_at,
                    stopping: None,
                    ended: ended.clone(),
                },
            );
        }

        let follow = Follow {
            runtime: self.runtime.clone(),
            area: self.area.clone(),
            store: self.store.clone(),
            outputs: self.outputs.clone(),
            notify: self.notify.clone(),
            session_id: job.session_id.clone(),
            instance_id: instance_id.clone(),
            run_id: None,
            write_scopes,
            is_background_job,
            read_only_verified,
            started,
            service: job
                .service_port
                .map(|port| (port, self.checks.clone(), ended.clone())),
            hold: shared_hold,
            detach_meta,
            supervisor: Some(supervisor),
            kept: self.kept.clone(),
            settling: self.settling.clone(),
            completion: self.completion.clone(),
            #[cfg(test)]
            watch_exit: unpoisoned(&self.next_watch_exit).take(),
        };
        follow.watch_service(leader);
        self.spawn_follow(follow, events, ended_tx);
        if let Some(expires_at) = job.grant_expires_at {
            self.watch_grant_expiry(instance_id, expires_at, ended);
        }
        (self.notify)(UiEvent::TerminalChanged(TerminalChanged {
            session_id: job.session_id.clone(),
        }));
    }

    /// 票 176：为宕机期间已自然退出或经 `stop_only` 结束的脱离作业回填离线缓冲与截断字节，供界面回看。
    pub(crate) fn seed_output_buffer(
        &self,
        instance_id: &str,
        buffered_output: Vec<BufferedChunk>,
        dropped_bytes: u64,
    ) {
        let mut out = Output {
            dropped: dropped_bytes,
            ..Default::default()
        };
        for chunk in buffered_output {
            let _ = out.push(instance_id, chunk.stream, &chunk.data);
        }
        unpoisoned(&self.outputs).insert(instance_id.to_owned(), out);
    }

    /// 票 176 两段式崩溃脱离武装：`staged`（写 0600 token 与 DB）-> `EnableDetachOnCrash` -> `DetachReady` 后推进 `armed` 并写 `live-registry.json`。
    fn begin_arm_job_detach(&self, ctx: DetachArmContext) {
        let (arm_tx, _) = watch::channel(DetachArmState::Staged);
        unpoisoned(&self.detach_armed).insert(ctx.job_id.clone(), arm_tx.clone());
        match self.stage_job_detach_sync(&ctx) {
            Ok(staged) => {
                let area = self.area.clone();
                let store = self.store.clone();
                let notify = self.notify.clone();
                let completion = self.completion.clone();
                let instance_id = ctx.instance_id.clone();
                let task = async move {
                    complete_arm_job_detach(
                        area,
                        store,
                        notify,
                        completion,
                        ctx,
                        staged.rel,
                        staged.boot_id,
                        staged.ready_rx,
                        arm_tx,
                    )
                    .await;
                };
                // 即使由同步 Tauri IPC 主线程调用（无当前 Tokio 上下文），也始终经捕获的运行时句柄派生武装收尾任务。
                let handle = self.runtime.spawn(task);
                unpoisoned(&self.completion).keep(TerminalTask {
                    label: "后台作业崩溃脱离武装",
                    instance_id,
                    handle,
                    #[cfg(test)]
                    probe: None,
                });
            }
            Err(detail) => {
                eprintln!(
                    "[durio] 后台作业 {} 未启用崩溃脱离保护（保持 detach_stage=none）：{detail}",
                    ctx.job_id
                );
                let _ = arm_tx.send_replace(DetachArmState::Failed(detail));
            }
        }
    }

    fn stage_job_detach_sync(&self, ctx: &DetachArmContext) -> Result<StagedDetach, String> {
        let platform = durio_platform::current();
        self.area
            .prepare_jobs_dir(&platform)
            .map_err(|e| format!("无法准备 jobs/ 目录：{e}"))?;
        let rel = detached_jobs::mint_detached_socket_rel();
        let abs_sock = detached_jobs::resolve_detached_socket_path(&self.area, &rel)?;
        let token = detached_jobs::mint_reattach_token();
        let token_sha = detached_jobs::sha256_hex(token.as_bytes());
        let token_path = detached_jobs::token_path_for_socket(&self.area, &rel)?;
        let boot_id = platform
            .boot_id()
            .map_err(|e| format!("无法读取开机标识：{e}"))?;
        detached_jobs::write_private_atomic(&token_path, token.as_bytes())?;
        let staged = self
            .store()?
            .stage_job_detach(&ctx.job_id, &ctx.instance_id, &rel, &token_sha, 1, &boot_id)
            .map_err(|e| format!("落盘 staged 脱离状态失败：{e}"))?;
        if !staged {
            detached_jobs::cleanup_job_files(&self.area, &rel);
            return Err("后台作业已进入退出撤防或实例已替换，拒绝武装脱离".into());
        }
        *unpoisoned(&ctx.detach_meta) = Some((ctx.job_id.clone(), rel.clone()));
        let expires_ms = ctx.grant_expires_at.map(|v| v.max(0) as u64);
        let ready_rx = ctx.supervisor.enable_detach_on_crash(
            ctx.job_id.clone(),
            abs_sock.display().to_string(),
            token_sha,
            1,
            expires_ms,
        );
        Ok(StagedDetach {
            rel,
            boot_id,
            ready_rx,
        })
    }

    /// 测试辅助：等待指定后台作业完成两段式 `staged -> armed` 武装（票 176）。
    #[cfg(test)]
    pub(crate) async fn wait_detach_armed_for_test(&self, job_id: &str) -> Result<(), String> {
        let mut rx = {
            let map = unpoisoned(&self.detach_armed);
            map.get(job_id)
                .map(watch::Sender::subscribe)
                .ok_or_else(|| format!("找不到后台作业 {job_id} 的脱离武装追踪器"))?
        };
        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        loop {
            match rx.borrow().clone() {
                DetachArmState::Armed => return Ok(()),
                DetachArmState::Failed(err) => return Err(err),
                DetachArmState::Staged => {}
            }
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            if remaining.is_zero() {
                return Err(format!("等待后台作业 {job_id} 脱离武装超时"));
            }
            if tokio::time::timeout(remaining, rx.changed()).await.is_err() {
                return Err(format!("等待后台作业 {job_id} 脱离武装超时"));
            }
        }
    }

    /// 测试辅助：模拟宿主突然崩溃断连而不向已武装的脱离监督器发信号（票 176）。
    #[cfg(test)]
    pub(crate) fn simulate_crash_detach_all_jobs_for_test(&self) {
        let live = unpoisoned(&self.live);
        for entry in live.values() {
            if entry.job_id.is_some() {
                entry.supervisor.simulate_host_crash_detach_for_test();
            }
        }
    }

    fn spawn_follow(
        &self,
        follow: Follow,
        events: mpsc::UnboundedReceiver<Interactive>,
        ended_tx: watch::Sender<bool>,
    ) {
        let table = self.live.clone();
        let followed_instance = follow.instance_id.clone();
        #[cfg(test)]
        let probe = unpoisoned(&self.next_follow_exit).take();
        #[cfg(test)]
        let task_probe = probe.clone();
        #[cfg(test)]
        let outcome_probe = unpoisoned(&self.next_follow_outcome).take();
        let follow_task = self.runtime.spawn(async move {
            let outcome = follow.events(events).await;
            #[cfg(test)]
            if let Some(probe) = outcome_probe {
                probe.before_return().await;
            }
            // 先不再接受输入（丢弃即关闭它的执行监督器），再记下结局。
            unpoisoned(&table).remove(&follow.instance_id);
            follow.end(outcome);
            let _ = ended_tx.send(true);
            #[cfg(test)]
            if let Some(probe) = task_probe {
                probe.before_return().await;
            }
            follow.changed();
        });
        #[cfg(test)]
        if let Some(probe) = &probe {
            probe.register(&follow_task);
        }
        unpoisoned(&self.completion).keep(TerminalTask {
            label: "实际结果处理",
            instance_id: followed_instance,
            handle: follow_task,
            #[cfg(test)]
            probe,
        });
    }

    /// 只对仍在运行的实例执行 `act`；否则拒绝。
    fn with_live(
        &self,
        instance_id: &str,
        act: impl FnOnce(&Live) -> Result<(), String>,
    ) -> TerminalAnswer {
        let live = unpoisoned(&self.live);
        match live
            .get(instance_id)
            .filter(|entry| entry.stopping.is_none())
            .map(act)
        {
            Some(Ok(())) => TerminalAnswer::Accepted,
            Some(Err(detail)) => TerminalAnswer::Refused { detail },
            None => not_running(),
        }
    }

    /// 停止一个仍在运行的实例：先记下停止请求（原因），再交给监督器。返回等它结束的信号；不在运行时为 None。
    /// 停止请求写不进核心库时按 `unrecorded`：拒绝（不生效），或照样停止并报告缺口。
    fn stop_live(
        &self,
        instance_id: &str,
        reason: &str,
        unrecorded: Unrecorded,
    ) -> Result<Option<watch::Receiver<bool>>, String> {
        self.stop_live_outcome(instance_id, reason, unrecorded)
            .map(|opt| opt.map(|outcome| outcome.ended))
    }

    fn stop_live_outcome(
        &self,
        instance_id: &str,
        reason: &str,
        unrecorded: Unrecorded,
    ) -> Result<Option<StopLiveOutcome>, String> {
        let stop = {
            let mut live = unpoisoned(&self.live);
            live.get_mut(instance_id)
                .map(|target| self.stop_target(instance_id, target, reason, unrecorded))
                .transpose()?
        };
        Ok(stop.map(|stop| {
            let persistence_gap = stop.persistence_gap.clone();
            let ended = self.announce_stop(stop);
            StopLiveOutcome {
                ended,
                persistence_gap,
            }
        }))
    }

    fn stop_live_checked(
        &self,
        instance_id: &str,
        reason: &str,
        unrecorded: Unrecorded,
        check: impl FnOnce() -> Result<(), String>,
    ) -> Result<Option<watch::Receiver<bool>>, String> {
        let stop = {
            let mut live = unpoisoned(&self.live);
            check()?;
            live.get_mut(instance_id)
                .map(|target| self.stop_target(instance_id, target, reason, unrecorded))
                .transpose()?
        };
        Ok(stop.map(|stop| self.announce_stop(stop)))
    }

    fn stop_selected(
        &self,
        table: &mut HashMap<String, Live>,
        reason: &str,
        depends: impl Fn(&Live) -> bool,
    ) -> Vec<StopReceipt> {
        table
            .iter_mut()
            .filter(|(_, target)| depends(target))
            .filter_map(|(id, target)| {
                self.stop_target(id, target, reason, Unrecorded::StopAnyway)
                    .ok()
            })
            .collect()
    }

    fn stop_target(
        &self,
        instance_id: &str,
        target: &mut Live,
        reason: &str,
        unrecorded: Unrecorded,
    ) -> Result<StopReceipt, String> {
        let recorded = self.store().and_then(|mut s| {
            s.request_terminal_stop(instance_id, reason).map_err(|e| {
                s.observe_sqlite_error(&e, "终端实例停止请求写入失败");
                e.to_string()
            })
        });
        let persistence_gap = match (recorded, unrecorded) {
            (Ok(_), _) => None,
            (Err(e), Unrecorded::Refuse) => return Err(format!("停止请求没能记下，未生效：{e}")),
            (Err(e), Unrecorded::StopAnyway | Unrecorded::StopAndReportGap) => {
                eprintln!(
                    "[durio] 实例 {instance_id} 的停止请求没能记下，已继续按「{reason}」停止：{e}"
                );
                Some(e)
            }
        };
        target.stopping.get_or_insert_with(|| reason.to_owned());
        let force_if_suspended = target.write_protected.load(Ordering::SeqCst);
        target
            .supervisor
            .stop_with_policy(target.exec_id, STOP_GRACE, force_if_suspended);
        Ok(StopReceipt {
            session_id: target.session_id.clone(),
            ended: target.ended.clone(),
            persistence_gap,
        })
    }

    fn announce_stop(&self, stop: StopReceipt) -> watch::Receiver<bool> {
        let StopReceipt {
            session_id, ended, ..
        } = stop;
        (self.notify)(UiEvent::TerminalChanged(TerminalChanged { session_id }));
        ended
    }

    fn record(&self, session_id: &str) -> Result<TerminalRecord, String> {
        self.store()?
            .terminal(session_id)
            .map_err(|e| format!("读取终端记录失败：{e}"))?
            .ok_or_else(|| "终端会话不存在".to_owned())
    }

    fn view(&self, session_id: &str) -> Result<TerminalView, String> {
        Ok(self.noted(self.record(session_id)?))
    }

    /// 运行中的实例：此刻形成的授权比它启动时的大即待重启。此刻无法形成授权时不标记。
    fn noted(&self, record: TerminalRecord) -> TerminalView {
        let TerminalRecord {
            mut view,
            grant,
            service,
        } = record;
        let checks = unpoisoned(&self.checks);
        let check = checks.get(&view.instance.instance_id);
        view.service = service.map(|s| ServiceView {
            port: s.port,
            state: service::state(&view.instance, s.ready_address.as_deref(), check),
            ready_address: s.ready_address,
        });
        drop(checks);
        let workspace_removed = view.workspace_removed;
        let workspace_read_only = matches!(
            view.instance.owner,
            InstanceOwner::Job {
                read_only_verified: true,
                ..
            }
        ) || self.is_grant_read_only(&view.workspace_id, &grant);
        let instance = &mut view.instance;
        instance.restart_pending = !workspace_removed
            && instance.ended_at.is_none()
            && self
                .prepare_with_mode(
                    &view.workspace_id,
                    grant_identity(instance),
                    workspace_read_only,
                )
                .is_ok_and(|now| widened(&grant, &now.authorized.grant));
        view
    }

    fn store(&self) -> Result<crate::store::CoreStoreGuard<'_>, String> {
        CoreStore::lock(&self.store)
    }
}

async fn wait_for_end(ended: Option<watch::Receiver<bool>>) {
    if let Some(mut ended) = ended {
        let wait = STOP_GRACE + KILL_WAIT + RESTART_MARGIN;
        let _ = tokio::time::timeout(wait, ended.wait_for(|ended| *ended)).await;
    }
}

/// 停止请求写不进核心库时怎么办。
#[derive(Clone, Copy)]
enum Unrecorded {
    /// 不生效：返回原因（重启、Agent 主动停止）。
    Refuse,
    /// 照样停止并把落盘缺口记入收束诊断，返回给调用方诚实告知「已尝试停止但未落盘」（用户停止、退出停止；票 171）。
    StopAndReportGap,
    /// 照样停止并报告缺口：实例赖以运行的授权已失效（Run 结束、撤销），不能让它继续存活。
    StopAnyway,
}

/// 要交给执行监督器的实例。
struct Launch<'a> {
    session_id: &'a str,
    command: &'a str,
    /// 伪终端尺寸；经管道运行时为 None。
    size: Option<TermSize>,
    /// 开发服务器的端口；普通终端为 None。
    service_port: Option<u16>,
    /// 是否以 Workspace 只读模式构造启动 Seatbelt 授权（票 174）。
    workspace_read_only: bool,
}

fn not_running() -> TerminalAnswer {
    TerminalAnswer::Refused {
        detail: "这个实例不是当前仍在运行的实例，输入与控制不会交给它".into(),
    }
}

fn new_instance<'a>(
    id: &'a str,
    session_id: &'a str,
    prepared: &'a Prepared,
    run_id: Option<&'a str>,
) -> NewInstance<'a> {
    NewInstance {
        id,
        session_id,
        grant: &prepared.authorized.grant,
        access: &prepared.access,
        run_id,
    }
}

fn user_owned(owner: &InstanceOwner) -> Result<(), String> {
    match owner {
        InstanceOwner::User => Ok(()),
        InstanceOwner::Run { run_id } => Err(format!(
            "这个开发服务器由 Run {run_id} 的 Agent 启动、归属该 Run，不在工作台重启（保留或接管见票 66）"
        )),
        InstanceOwner::Job { job_id, .. } => Err(format!(
            "这是独立后台作业 {job_id}，请使用「按作业授权重启」而非普通终端重启"
        )),
    }
}

/// 实例授权里的执行侧临时目录按本实例专属监督器身份形成（票 174 P0-6）：
/// 无论用户终端、Run `dev_server` 还是独立后台作业，临时目录均为 `tmp/<instance_id>`，不随来源 Run 清理。
fn grant_identity(instance: &TerminalInstanceView) -> &str {
    &instance.instance_id
}

/// 作业自己的授权中默认范围之外的部分：来源 Run 的批准改由作业授权，重验通过的规则仍依赖该规则。
fn job_access(access: &[GrantedAccess], job_id: &str) -> Vec<GrantedAccess> {
    access
        .iter()
        .map(|a| GrantedAccess {
            source: match &a.source {
                AccessSource::Approval { .. } => AccessSource::Job {
                    job_id: job_id.to_owned(),
                },
                kept => kept.clone(),
            },
            ..a.clone()
        })
        .collect()
}

fn not_owned(instance_id: &str) -> String {
    format!(
        "实例 {instance_id} 不是本 Run 启动的开发服务器：dev_server 只能停止或查看本 Run 启动的实例"
    )
}

/// `now` 是否放行了 `then` 没有放行的路径或服务。
fn widened(then: &ExecutionGrant, now: &ExecutionGrant) -> bool {
    let missing = |now: &[String], then: &[String]| now.iter().any(|p| !then.contains(p));
    missing(&now.read_write, &then.read_write)
        || missing(&now.read_only, &then.read_only)
        || missing(&now.mach_services, &then.mach_services)
}

/// 回报为已收束，而组长开的会话里仍有运行中的进程（例如逃过收束的作业）时，不报告已收束（票 59、票 64）。
fn with_session(collection: Option<ProcessCollection>, leader: u32) -> Option<ProcessCollection> {
    let platform = durio_platform::current();
    match collection {
        Some(ProcessCollection::Collected { .. }) if !session_empty(&platform, leader) => {
            Some(ProcessCollection::Pending {
                running: platform.session_members(leader).unwrap_or_default(),
                detail: "终端会话里仍有进程在运行".into(),
            })
        }
        other => other,
    }
}

/// 进程组与会话里都已没有运行中的成员（查看失败不算）。
fn settled(platform: &impl Platform, group: u32) -> bool {
    durio_platform::running_members(platform, group).is_ok_and(|r| r.is_empty())
        && session_empty(platform, group)
}

fn session_empty(platform: &impl Platform, session: u32) -> bool {
    platform
        .session_members(session)
        .is_ok_and(|r| r.is_empty())
}

/// 跟随一个实例的事件：记下组长、保留并推送输出、记下结局与收束结果。
struct Follow {
    runtime: tokio::runtime::Handle,
    area: Arc<AppDataArea>,
    store: Arc<Mutex<CoreStore>>,
    outputs: Outputs,
    notify: Notify,
    session_id: String,
    instance_id: String,
    run_id: Option<String>,
    write_scopes: SharedWriteScopes,
    is_background_job: Arc<AtomicBool>,
    read_only_verified: Arc<AtomicBool>,
    started: Arc<AtomicBool>,
    /// 开发服务器：端口、就绪核对结论表与实例结束的信号。
    service: Option<(u16, Checks, watch::Receiver<bool>)>,
    /// 收束确认之前一直持有的东西（Run 或可写后台作业的写入归属）；收束未确认又没有可核对进程组时交给 `kept`。
    hold: Arc<Mutex<Option<Hold>>>,
    /// 与 `Live` 共享的崩溃脱离元数据，收束后清理 `.sock`/`.token`/`live-registry.json`（票 176）。
    detach_meta: SharedDetachMeta,
    supervisor: Option<Arc<Supervisor>>,
    kept: Kept,
    settling: SettlingTable,
    completion: Arc<Mutex<Completion>>,
    #[cfg(test)]
    watch_exit: Option<Arc<crate::test_support::ExitTaskState>>,
}

impl Follow {
    /// 跟随到结局为止并返回它。执行监督器的通道对每个交出的交互进程都会交付结局（含控制通道结束时的 Lost）。
    async fn events(&self, mut events: mpsc::UnboundedReceiver<Interactive>) -> ExecOutcome {
        while let Some(event) = events.recv().await {
            match event {
                Interactive::Started(process) => {
                    self.started.store(true, Ordering::SeqCst);
                    self.write(|s| {
                        s.set_terminal_process(
                            &self.instance_id,
                            process.leader,
                            process.started_micros,
                        )
                    });
                    self.watch_service(process.leader);
                    self.changed();
                }
                Interactive::Output { stream, data } => {
                    let chunk = unpoisoned(&self.outputs)
                        .entry(self.instance_id.clone())
                        .or_default()
                        .push(&self.instance_id, stream, &data);
                    (self.notify)(UiEvent::TerminalOutput(chunk));
                }
                Interactive::Suspended => {
                    // 挂起期间始终保留 `self.hold` 与全部资源占用（票 174）。
                    self.write(|s| {
                        s.set_terminal_suspended(&self.instance_id, true)
                            .map(|_| ())
                    });
                    self.changed();
                }
                Interactive::Resumed => {
                    self.write(|s| {
                        s.set_terminal_suspended(&self.instance_id, false)
                            .map(|_| ())
                    });
                    self.changed();
                }
                Interactive::Ended(outcome) => return outcome,
            }
        }
        unreachable!("执行监督器的通道在交付结局之前关闭")
    }

    /// 开发服务器的命令进程已启动：开始核对它的就绪。
    fn watch_service(&self, leader: u32) {
        let Some((port, checks, ended)) = self.service.clone() else {
            return;
        };
        let watch = service::Watch {
            store: self.store.clone(),
            checks,
            notify: self.notify.clone(),
            session_id: self.session_id.clone(),
            instance_id: self.instance_id.clone(),
            port,
            leader,
            ended,
            #[cfg(test)]
            exit_probe: self.watch_exit.clone(),
        };
        let task = self.runtime.spawn(watch.run());
        #[cfg(test)]
        if let Some(probe) = &self.watch_exit {
            probe.register(&task);
        }
        unpoisoned(&self.completion).keep(TerminalTask {
            label: "服务就绪核对",
            instance_id: self.instance_id.clone(),
            handle: task,
            #[cfg(test)]
            probe: self.watch_exit.clone(),
        });
    }

    fn end(&self, outcome: ExecOutcome) {
        let (end, collection, process) = match outcome {
            ExecOutcome::Finished {
                exit,
                collection,
                process,
                ..
            } => (TerminalEnd::Exited(exit), Some(collection), process),
            ExecOutcome::StartFailed(detail) => (TerminalEnd::StartFailed(detail), None, None),
            ExecOutcome::Lost {
                detail,
                collection,
                process,
            } => (TerminalEnd::Lost(detail), Some(collection), process),
        };
        let collection = process.map_or(collection.clone(), |p| with_session(collection, p.leader));
        let ended_recorded =
            self.write(|s| s.end_terminal_instance(&self.instance_id, &end, collection.as_ref()));
        let hold = unpoisoned(&self.hold).take();
        let is_job = self.is_background_job.load(Ordering::SeqCst);
        let read_only_verified = self.read_only_verified.load(Ordering::SeqCst);
        let run_id = if is_job { None } else { self.run_id.clone() };
        match (&collection, process) {
            (Some(ProcessCollection::Pending { running, .. }), Some(process)) => {
                self.settle(
                    process.leader,
                    !running.is_empty(),
                    hold,
                    run_id,
                    is_job,
                    read_only_verified,
                );
            }
            (Some(ProcessCollection::Pending { .. }), None) => {
                if let Some(hold) = hold {
                    unpoisoned(&self.kept).push(KeptHold {
                        run_id,
                        write_scopes: unpoisoned(&self.write_scopes).clone(),
                        is_background_job: is_job,
                        read_only_verified,
                        _hold: hold,
                    });
                }
            }
            _ if !ended_recorded => {
                // 结束结局写入失败（例如满盘）：保留占用不静默释放，供恢复与收束核对（票 171）。
                if let Some(hold) = hold {
                    unpoisoned(&self.kept).push(KeptHold {
                        run_id,
                        write_scopes: unpoisoned(&self.write_scopes).clone(),
                        is_background_job: is_job,
                        read_only_verified,
                        _hold: hold,
                    });
                }
            }
            _ => {
                self.cleanup_detached_after_settled();
                drop(hold);
            }
        }
    }

    fn cleanup_detached_after_settled(&self) {
        let Some((job_id, rel)) = unpoisoned(&self.detach_meta).take() else {
            return;
        };
        if let Some(supervisor) = &self.supervisor {
            supervisor.disable_detach_on_crash(job_id.clone());
        }
        detached_jobs::cleanup_job_files(&self.area, &rel);
        let _ = detached_jobs::remove_live_registry_entry(&self.area, &job_id);
        let _ = self.write(|s| s.clear_job_detach_runtime(&job_id, Some(&self.instance_id)));
    }

    /// 收束未确认：按间隔核对进程组，直到组里已没有运行中的成员才记为已收束（身份不明时保持未确认）。
    /// 只观察、不发信号：组号可能已被复用。
    fn settle(
        &self,
        group: u32,
        forced: bool,
        hold: Option<Hold>,
        run_id: Option<String>,
        is_background_job: bool,
        read_only_verified: bool,
    ) {
        let (store, notify) = (self.store.clone(), self.notify.clone());
        let (instance_id, session_id) = (self.instance_id.clone(), self.session_id.clone());
        let area = self.area.clone();
        let detach_meta = self.detach_meta.clone();
        let supervisor = self.supervisor.clone();
        let completion = self.completion.clone();
        let kept = self.kept.clone();
        let settling = self.settling.clone();
        let write_scopes = unpoisoned(&self.write_scopes).clone();
        unpoisoned(&settling).insert(
            instance_id.clone(),
            SettlingMeta {
                run_id: run_id.clone(),
                write_scopes: write_scopes.clone(),
                is_background_job,
                read_only_verified,
            },
        );
        let task = self.runtime.spawn(async move {
            let platform = durio_platform::current();
            while !settled(&platform, group) {
                tokio::time::sleep(SETTLE_PROBE).await;
            }
            let settled = ProcessCollection::Collected { forced };
            let recorded = CoreStore::lock(&store).and_then(|mut s| {
                s.settle_terminal_collection(&instance_id, &settled)
                    .map_err(|e| {
                        s.observe_sqlite_error(&e, "终端实例收束结果写入失败");
                        e.to_string()
                    })
            });
            if let Err(e) = recorded {
                let problem = format!("终端实例 {instance_id} 的收束结果没能记下：{e}");
                eprintln!("[durio] {problem}");
                unpoisoned(&completion).problems.push(problem);
                // 落盘失败（例如满盘）时保留写入归属占用，绝不静默释放（票 171）。
                if let Some(hold) = hold {
                    unpoisoned(&kept).push(KeptHold {
                        run_id,
                        write_scopes,
                        is_background_job,
                        read_only_verified,
                        _hold: hold,
                    });
                }
            } else {
                if let Some((job_id, rel)) = unpoisoned(&detach_meta).take() {
                    if let Some(supervisor) = &supervisor {
                        supervisor.disable_detach_on_crash(job_id.clone());
                    }
                    detached_jobs::cleanup_job_files(&area, &rel);
                    let _ = detached_jobs::remove_live_registry_entry(&area, &job_id);
                    if let Ok(mut s) = CoreStore::lock(&store) {
                        let _ = s.clear_job_detach_runtime(&job_id, Some(&instance_id));
                    }
                }
                drop(hold);
            }
            unpoisoned(&settling).remove(&instance_id);
            notify(UiEvent::TerminalChanged(TerminalChanged { session_id }));
        });
        unpoisoned(&self.completion).keep(TerminalTask {
            label: "进程收束核对",
            instance_id: self.instance_id.clone(),
            handle: task,
            #[cfg(test)]
            probe: None,
        });
    }

    fn write(&self, op: impl FnOnce(&mut CoreStore) -> rusqlite::Result<()>) -> bool {
        let written = CoreStore::lock(&self.store).and_then(|mut s| {
            op(&mut s).map_err(|e| {
                s.observe_sqlite_error(&e, "终端实例记录写入失败");
                e.to_string()
            })
        });
        if let Err(e) = written {
            let problem = format!("终端实例 {} 的记录没能写下：{e}", self.instance_id);
            eprintln!("[durio] {problem}");
            unpoisoned(&self.completion).problems.push(problem);
            return false;
        }
        true
    }

    fn changed(&self) {
        (self.notify)(UiEvent::TerminalChanged(TerminalChanged {
            session_id: self.session_id.clone(),
        }));
    }
}

type DetachReadyRx =
    tokio::sync::oneshot::Receiver<Result<crate::supervisor::DetachReadyInfo, String>>;

struct StagedDetach {
    rel: String,
    boot_id: String,
    ready_rx: DetachReadyRx,
}

struct DetachArmContext {
    job_id: String,
    instance_id: String,
    session_id: String,
    workspace_id: String,
    workspace_root: String,
    command: String,
    grant_expires_at: Option<i64>,
    supervisor: Arc<Supervisor>,
    detach_meta: SharedDetachMeta,
}

#[allow(clippy::too_many_arguments)]
async fn complete_arm_job_detach(
    area: Arc<AppDataArea>,
    store: Arc<Mutex<CoreStore>>,
    notify: Notify,
    completion: Arc<Mutex<Completion>>,
    ctx: DetachArmContext,
    rel: String,
    boot_id: String,
    ready_rx: tokio::sync::oneshot::Receiver<Result<crate::supervisor::DetachReadyInfo, String>>,
    arm_tx: watch::Sender<DetachArmState>,
) {
    let reply = match tokio::time::timeout(Duration::from_secs(5), ready_rx).await {
        Ok(Ok(Ok(info))) => Ok(info),
        Ok(Ok(Err(detail))) => Err(detail),
        Ok(Err(_)) => Err("监督器在确认脱离就绪前已关闭".into()),
        Err(_) => Err("等待监督器 DetachReady 超时".into()),
    };
    let info = match reply {
        Ok(info) => info,
        Err(detail) => {
            rollback_staged_detach(&area, &store, &ctx, &rel);
            let _ = arm_tx.send_replace(DetachArmState::Failed(detail));
            return;
        }
    };
    let Some(started_micros) = info
        .supervisor_started_micros
        .or_else(|| ctx.supervisor.identity().map(|id| id.started_micros))
    else {
        ctx.supervisor.disable_detach_on_crash(ctx.job_id.clone());
        rollback_staged_detach(&area, &store, &ctx, &rel);
        let _ = arm_tx.send_replace(DetachArmState::Failed(
            "无法取得脱离监督器启动微秒，拒绝武装脱离".into(),
        ));
        return;
    };
    // 先落盘全局活作业登记 jobs/live-registry.json，再把 core.db 推进为 armed（fail-closed：
    // 若登记写盘失败则回滚撤防并上报诊断，绝不让已 armed 作业脱离 BlockedStartup 全局拦截保护）。
    let platform = durio_platform::current();
    if let Err(err) = detached_jobs::upsert_live_registry_entry(
        &area,
        &platform,
        LiveDetachedJobEntry {
            job_id: ctx.job_id.clone(),
            instance_id: ctx.instance_id.clone(),
            session_id: ctx.session_id.clone(),
            workspace_id: ctx.workspace_id.clone(),
            workspace_root: ctx.workspace_root.clone(),
            command: ctx.command.clone(),
            detached_socket: rel.clone(),
            supervisor_pid: info.supervisor_pid,
            supervisor_started_micros: started_micros,
            boot_id,
            armed_at: now_millis(),
        },
    ) {
        let problem = format!(
            "后台作业 {} 写入 jobs/live-registry.json 失败，已撤回脱离武装：{err}",
            ctx.job_id
        );
        eprintln!("[durio] {problem}");
        unpoisoned(&completion).problems.push(problem.clone());
        ctx.supervisor.disable_detach_on_crash(ctx.job_id.clone());
        rollback_staged_detach(&area, &store, &ctx, &rel);
        let _ = arm_tx.send_replace(DetachArmState::Failed(problem));
        return;
    }
    let armed = CoreStore::lock(&store).and_then(|mut s| {
        s.arm_job_detach(
            &ctx.job_id,
            &ctx.instance_id,
            1,
            info.supervisor_pid,
            started_micros,
        )
        .map_err(|e| e.to_string())
    });
    match armed {
        Ok(true) => {
            let _ = arm_tx.send_replace(DetachArmState::Armed);
            notify(UiEvent::TerminalChanged(TerminalChanged {
                session_id: ctx.session_id,
            }));
        }
        Ok(false) => {
            // 与退出撤防（quit_disarmed）或实例结束竞态：立即撤防并清理。
            ctx.supervisor.disable_detach_on_crash(ctx.job_id.clone());
            detached_jobs::cleanup_job_files(&area, &rel);
            let _ = detached_jobs::remove_live_registry_entry(&area, &ctx.job_id);
            let _ = arm_tx.send_replace(DetachArmState::Failed(
                "作业已进入退出撤防或已替换，已撤回脱离武装".into(),
            ));
        }
        Err(detail) => {
            ctx.supervisor.disable_detach_on_crash(ctx.job_id.clone());
            rollback_staged_detach(&area, &store, &ctx, &rel);
            let _ = arm_tx.send_replace(DetachArmState::Failed(detail));
        }
    }
}

fn rollback_staged_detach(
    area: &AppDataArea,
    store: &Arc<Mutex<CoreStore>>,
    ctx: &DetachArmContext,
    rel: &str,
) {
    unpoisoned(&ctx.detach_meta).take();
    detached_jobs::cleanup_job_files(area, rel);
    let _ = detached_jobs::remove_live_registry_entry(area, &ctx.job_id);
    if let Ok(mut s) = CoreStore::lock(store) {
        let _ = s.clear_job_detach_runtime(&ctx.job_id, Some(&ctx.instance_id));
    }
}

mod capacity;
pub(crate) mod job_grant;
mod service;
#[cfg(test)]
mod tests;
