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
use durio_protocol::supervisor::{ExecutionGrant, OutputStream, ProcessCollection, TermSize};
use durio_protocol::terminal::{
    InstanceOwner, ServiceState, ServiceView, StartTerminal, TerminalAnswer, TerminalChanged,
    TerminalChunk, TerminalInstanceView, TerminalMode, TerminalOutput, TerminalState, TerminalView,
};
use futures_util::FutureExt;
use tokio::sync::{mpsc, watch};

use crate::buffers::Notify;
use crate::run_manager::UiEvent;
use crate::shared::unpoisoned;
use crate::store::{CoreStore, NewInstance, NewJob, NewSession, TerminalEnd, TerminalRecord};
use crate::supervisor::{
    Authorized, ExecOutcome, Interactive, KILL_WAIT, STOP_GRACE, Supervisor, SupervisorHub,
};
use crate::toolchain::Toolchain;
use crate::workspace::Workbench;
use crate::workspace_execution::{self, Prepared};
use service::{Check, Checks};

/// 宿主为何要求停止一个实例。
pub const USER_STOP: &str = "用户请求停止";
pub const RESTART: &str = "用户重启";
pub const REVOKED: &str = "授权已撤销";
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
    pub notify: Notify,
    /// 宿主在外部浏览器打开开发服务器的地址（票 65）。
    pub open_url: OpenUrl,
}

pub type OpenUrl = Arc<dyn Fn(&str) -> std::io::Result<()> + Send + Sync>;

type LiveTable = Arc<Mutex<HashMap<String, Live>>>;
type Outputs = Arc<Mutex<HashMap<String, Output>>>;
/// 实例收束之前一直持有的东西（Run 的开发服务器持有该 Run 的写入归属，票 65）。
pub type Hold = Box<dyn std::any::Any + Send + Sync>;

/// 收束未确认或持久化失败时继续保留的写入归属记录，保留原归属与范围供暂停释锁核验（票 172）。
struct KeptHold {
    run_id: Option<String>,
    workspace_scope: crate::write_lease::WriteScope,
    is_background_job: bool,
    _hold: Hold,
}

/// 正在异步核对进程组收束的实例元数据（供暂停释锁核验；票 172）。
struct SettlingMeta {
    run_id: Option<String>,
    workspace_scope: crate::write_lease::WriteScope,
    is_background_job: bool,
}

type Kept = Arc<Mutex<Vec<KeptHold>>>;
type SettlingTable = Arc<Mutex<HashMap<String, SettlingMeta>>>;

pub struct Terminals {
    store: Arc<Mutex<CoreStore>>,
    quarantine: Arc<crate::storage_gate::RevocationQuarantine>,
    supervisors: Arc<SupervisorHub>,
    pub(crate) toolchain: Arc<Toolchain>,
    workbench: Arc<Workbench>,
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
    workspace_scope: crate::write_lease::WriteScope,
    is_background_job: Arc<AtomicBool>,
    rules: Vec<i64>,
    approvals: Vec<String>,
    /// 收束已启动，即使停止请求无法持久化也不再接受新的交互或接管。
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

/// 实例由谁启动：用户，或某个 Run（持有它的写入归属）。
enum Starter {
    User,
    Run { run_id: String, hold: Hold },
}

impl Terminals {
    /// 上次运行时仍未记下结局的实例由宿主启动时的核对记为丢失（票 72，[`crate::store::CoreStore::reconcile_last_run`]）。
    pub fn new(deps: TerminalDeps) -> Arc<Self> {
        let quarantine = CoreStore::lock(&deps.store)
            .expect("初始化 Terminals 时核心库锁可用")
            .quarantine();
        Arc::new(Self {
            store: deps.store,
            quarantine,
            supervisors: deps.supervisors,
            toolchain: deps.toolchain,
            workbench: deps.workbench,
            notify: deps.notify,
            open_url: deps.open_url,
            live: Arc::default(),
            outputs: Arc::default(),
            checks: Arc::default(),
            kept: Arc::default(),
            settling: Arc::default(),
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

    /// 在指定 Workspace 根目录启动一个新的终端会话（票 147）。宿主核对存在、未移除且目录可用；不能启动时返回原因，不留下记录。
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
        };
        self.begin(&admission, launch, workspace_id, None).await
    }

    /// 重启会话：停止仍在运行的实例并等它收束，再以同一命令启动新实例（`size` 为伪终端的尺寸）。
    /// 旧实例收束未确认时不启动；Run 的 Agent 启动的实例不在这里重启。
    pub async fn restart(
        &self,
        session_id: &str,
        size: Option<TermSize>,
    ) -> Result<TerminalView, String> {
        let admission = self.supervisors.lifecycle.enter()?;
        let previous = self.record(session_id)?;
        user_owned(&previous.view.instance.owner)?;
        self.verify_active_workspace(&previous.view.workspace_id)?;
        let previous_id = &previous.view.instance.instance_id;
        self.settled(previous_id).await?;
        let launch = Launch {
            session_id,
            command: &previous.view.command,
            size: previous.view.pty.then(|| size.unwrap_or(DEFAULT_SIZE)),
            service_port: previous.service.map(|s| s.port),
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
        // 先拉起执行监督器：它建好本实例的临时目录之后，授权里的路径才是实际路径（之后核对待重启时一致）。
        let supervisor = self
            .supervisors
            .spawn_admitted(&instance_id, admission)
            .await?;
        #[cfg(test)]
        if let Some(reached) = self.before_user_dispatch.get() {
            reached();
        }
        admission.commit(|| {
            // 与删规则共用实例表的锁：取授权、登记与 Spawn 在同一侧，不能漏掉尚未进入实例表的命令。
            let mut live = unpoisoned(&self.live);
            self.verify_active_workspace(workspace_id)?;
            let mut prepared = self.prepare(workspace_id, &instance_id)?;
            prepared.authorized.grant.listen = launch.service_port.into_iter().collect();
            let instance = new_instance(&instance_id, launch.session_id, &prepared, None);
            let session_id = launch.session_id;
            self.record_user_terminal(&launch, &instance, workspace_id, previous)?;
            self.launch(
                &mut live,
                &instance_id,
                launch,
                prepared,
                Arc::new(supervisor),
                Starter::User,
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
            InstanceOwner::Job { source_run_id, .. } if source_run_id == run_id => Ok(None),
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
        let run_id = match self.instance_view(instance_id)?.instance.owner {
            InstanceOwner::Run { run_id } => run_id,
            InstanceOwner::Job { .. } => return self.instance_view(instance_id),
            InstanceOwner::User => {
                return Err("这是用户在工作台启动的终端，不归属任何 Run，不需要接管".into());
            }
        };
        source(&run_id)?;
        let session_id = self.claim(instance_id, &run_id, granted_by)?;
        (self.notify)(UiEvent::TerminalChanged(TerminalChanged { session_id }));
        self.instance_view(instance_id)
    }

    /// 在实例表的锁内接管（与停止互斥）：实例仍在运行且没有停止请求时写下作业，再改归作业。返回会话身份。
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
        let mut store = self.store()?;
        let record = store
            .terminal_instance(instance_id)
            .map_err(|e| format!("读取终端记录失败：{e}"))?
            .ok_or_else(|| format!("实例 {instance_id} 不存在"))?;
        let job_id = uuid::Uuid::now_v7().to_string();
        let access = job_access(&record.view.instance.access, &job_id);
        let job = NewJob {
            id: &job_id,
            instance_id,
            source_run_id: run_id,
            grant: &record.grant,
            access: &access,
        };
        store.hand_over_instance(&job).map_err(|e| {
            format!("接管记录没能写下，服务仍归属 Run {run_id}、随该 Run 收束：{e}")
        })?;
        entry.run_id = None;
        entry.is_background_job.store(true, Ordering::SeqCst);
        entry.approvals = granted_by.map(str::to_owned).into_iter().collect();
        Ok(entry.session_id.clone())
    }

    /// 票 172 暂停释锁核验：若该 Run 仍有未交接的运行中／收束未决服务，或同重叠 `WriteScope` 上存在活跃可写
    /// `BackgroundJob`，返回保留写入归属的原因；均不存在时为 None。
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
                    && entry.workspace_scope.overlaps(scope)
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
            if settling
                .values()
                .any(|entry| entry.is_background_job && entry.workspace_scope.overlaps(scope))
            {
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
        if kept
            .iter()
            .any(|entry| entry.is_background_job && entry.workspace_scope.overlaps(scope))
        {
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

    /// 用户停止实例：先尝试记下停止请求，再请监督器先协作、宽限期满再强制终止进程组；
    /// 即使满盘／核心库写入失败，也记录缺口并照常发出停止信号，绝不静默拒绝（票 171 P0-3）。
    pub fn stop(&self, instance_id: &str) -> TerminalAnswer {
        match self.stop_live_outcome(instance_id, USER_STOP, Unrecorded::StopAndReportGap) {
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

    /// 首次确认退出只停止这个已捕获的实例；控制 Hub 保留，取消之后仍能接受新的实例。
    /// 即使满盘／写库失败也照常发出停止信号，并返回写库失败原因供退出流程记入缺口（票 171 P0-3）。
    pub(crate) fn request_quit_stop(&self, instance_id: &str) -> Result<(), String> {
        match self.stop_live_outcome(
            instance_id,
            "用户确认退出，请求停止实例",
            Unrecorded::StopAndReportGap,
        )? {
            Some(StopLiveOutcome {
                persistence_gap: Some(gap),
                ..
            }) => Err(format!(
                "已尝试停止实例 {instance_id}，但退出停止请求未能写入核心库：{gap}"
            )),
            _ => Ok(()),
        }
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

    /// 此刻的有效授权（与 Run 的命令相同的默认范围＋重验通过的 Workspace 规则）。指定 Workspace 不可用或
    /// 工具链与登记不一致时为原因；隔离自检由拉起执行监督器时核对。
    fn prepare(&self, workspace_id: &str, instance_id: &str) -> Result<Prepared, String> {
        workspace_execution::prepare(
            &self.store,
            &self.supervisors,
            &self.toolchain,
            workspace_id,
            instance_id,
        )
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
        let approvals = prepared
            .access
            .iter()
            .filter_map(|a| match &a.source {
                AccessSource::Approval { approval_id } => Some(approval_id.clone()),
                AccessSource::Rule { .. } | AccessSource::Job { .. } => None,
            })
            .collect();
        let (run_id, hold) = match starter {
            Starter::User => (None, None),
            Starter::Run { run_id, hold } => (Some(run_id), Some(hold)),
        };
        let identity = self
            .store()
            .ok()
            .and_then(|s| s.workspace_root(&prepared.workspace_id).ok().flatten())
            .and_then(|(_, identity)| identity);
        let workspace_scope = crate::write_lease::WriteScope::new(&prepared.root, identity);
        let is_background_job = Arc::new(AtomicBool::new(false));
        let instance_id = instance_id.to_owned();
        unpoisoned(&self.outputs).insert(instance_id.clone(), Output::default());
        let live = Live {
            session_id: launch.session_id.to_owned(),
            supervisor,
            exec_id,
            pty: launch.size.is_some(),
            run_id: run_id.clone(),
            workspace_scope: workspace_scope.clone(),
            is_background_job: is_background_job.clone(),
            rules,
            approvals,
            stopping: None,
            ended: ended.clone(),
        };
        table.insert(instance_id.clone(), live);
        let follow = Follow {
            store: self.store.clone(),
            outputs: self.outputs.clone(),
            notify: self.notify.clone(),
            session_id: launch.session_id.to_owned(),
            instance_id,
            run_id,
            workspace_scope,
            is_background_job,
            service: launch
                .service_port
                .map(|port| (port, self.checks.clone(), ended.clone())),
            hold: Mutex::new(hold),
            kept: self.kept.clone(),
            settling: self.settling.clone(),
            completion: self.completion.clone(),
            #[cfg(test)]
            watch_exit: unpoisoned(&self.next_watch_exit).take(),
        };
        self.spawn_follow(follow, events, ended_tx);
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
        let follow_task = tokio::spawn(async move {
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
                s.storage_full()
                    .observe_sqlite_error(None, &e, "终端实例停止请求写入失败");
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
        target.supervisor.stop(target.exec_id, STOP_GRACE);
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
        let instance = &mut view.instance;
        instance.restart_pending = !workspace_removed
            && instance.ended_at.is_none()
            && self
                .prepare(&view.workspace_id, grant_identity(instance))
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

/// Run 的实例不在工作台重启：那等于从 Run 接管它（票 66）。
fn user_owned(owner: &InstanceOwner) -> Result<(), String> {
    match owner {
        InstanceOwner::User => Ok(()),
        InstanceOwner::Run { run_id } => Err(format!(
            "这个开发服务器由 Run {run_id} 的 Agent 启动、归属该 Run，不在工作台重启（保留或接管见票 66）"
        )),
        InstanceOwner::Job {
            job_id,
            source_run_id,
            ..
        } => Err(format!(
            "这个开发服务器是后台作业 {job_id}（接管自 Run {source_run_id}），不在工作台重启"
        )),
    }
}

/// 实例授权里的执行侧临时目录按谁的身份形成：用户的实例按它自己；Run 启动的（含已接管为作业的）沿用该 Run 的授权，
/// 临时目录是该 Run 的。此刻的授权按同一身份形成才可比较。
fn grant_identity(instance: &TerminalInstanceView) -> &str {
    match &instance.owner {
        InstanceOwner::User => &instance.instance_id,
        InstanceOwner::Run { run_id } => run_id,
        InstanceOwner::Job { source_run_id, .. } => source_run_id,
    }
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
    store: Arc<Mutex<CoreStore>>,
    outputs: Outputs,
    notify: Notify,
    session_id: String,
    instance_id: String,
    run_id: Option<String>,
    workspace_scope: crate::write_lease::WriteScope,
    is_background_job: Arc<AtomicBool>,
    /// 开发服务器：端口、就绪核对结论表与实例结束的信号。
    service: Option<(u16, Checks, watch::Receiver<bool>)>,
    /// 收束确认之前一直持有的东西（Run 的写入归属）；收束未确认又没有可核对进程组时交给 `kept`。
    hold: Mutex<Option<Hold>>,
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
        let task = tokio::spawn(watch.run());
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
        let run_id = if is_job { None } else { self.run_id.clone() };
        match (&collection, process) {
            (Some(ProcessCollection::Pending { running, .. }), Some(process)) => {
                self.settle(process.leader, !running.is_empty(), hold, run_id, is_job);
            }
            (Some(ProcessCollection::Pending { .. }), None) => {
                if let Some(hold) = hold {
                    unpoisoned(&self.kept).push(KeptHold {
                        run_id,
                        workspace_scope: self.workspace_scope.clone(),
                        is_background_job: is_job,
                        _hold: hold,
                    });
                }
            }
            _ if !ended_recorded => {
                // 结束结局写入失败（例如满盘）：保留占用不静默释放，供恢复与收束核对（票 171）。
                if let Some(hold) = hold {
                    unpoisoned(&self.kept).push(KeptHold {
                        run_id,
                        workspace_scope: self.workspace_scope.clone(),
                        is_background_job: is_job,
                        _hold: hold,
                    });
                }
            }
            _ => drop(hold),
        }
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
    ) {
        let (store, notify) = (self.store.clone(), self.notify.clone());
        let (instance_id, session_id) = (self.instance_id.clone(), self.session_id.clone());
        let completion = self.completion.clone();
        let kept = self.kept.clone();
        let settling = self.settling.clone();
        let workspace_scope = self.workspace_scope.clone();
        unpoisoned(&settling).insert(
            instance_id.clone(),
            SettlingMeta {
                run_id: run_id.clone(),
                workspace_scope: workspace_scope.clone(),
                is_background_job,
            },
        );
        let task = tokio::spawn(async move {
            let platform = durio_platform::current();
            while !settled(&platform, group) {
                tokio::time::sleep(SETTLE_PROBE).await;
            }
            let settled = ProcessCollection::Collected { forced };
            let recorded = CoreStore::lock(&store).and_then(|mut s| {
                s.settle_terminal_collection(&instance_id, &settled)
                    .map_err(|e| {
                        s.storage_full()
                            .observe_sqlite_error(None, &e, "终端实例收束结果写入失败");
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
                        workspace_scope,
                        is_background_job,
                        _hold: hold,
                    });
                }
            } else {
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
                s.storage_full()
                    .observe_sqlite_error(None, &e, "终端实例记录写入失败");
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

mod service;
#[cfg(test)]
mod tests;
