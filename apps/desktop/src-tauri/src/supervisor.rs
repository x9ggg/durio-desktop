//! 宿主拉起并管理每 Run 一个的执行监督器（票 21 星形拓扑、票 25、票 55）。
//!
//! 宿主在应用数据区 `run/supervisor.sock` 监听；每次拉起铸造一次性 token，监督器连接后以 Hello 出示
//! Run 身份与 token，核对一致才回 Welcome。stdio 只作日志（`logs/supervisor.log`）。
//!
//! 每条命令的环境与有效授权由这里构造（[`SupervisorHub::authorize`]）：HOME、TMPDIR 与 XDG 指向执行侧数据区，
//! PATH 取自登记的工具链；授权交给监督器编译成 Seatbelt profile。监督器本身只拿到控制通道参数，不接收上游
//! 凭证或中继 token。启动时做一次隔离自检（[`SupervisorHub::self_check`]），通过之前不为任何 Run 拉起监督器。
//! 监督器不可用、断开或进不了边界时如实报告，不退回其他执行方式。[`Supervisor`] 丢弃或
//! [`Supervisor::close`] 时关闭控制通道并收束其进程组。
//!
//! 停止（票 59）：[`Supervisor::stop`] 请监督器先协作、宽限期满再强制终止该命令的进程组；结果分开带回组长的实际
//! 退出与收束结果。控制通道在结果到达前结束时，宿主按监督器回报的组长身份自己核对它的进程组：组长仍是记录的
//! 那个进程才发信号，否则只观察；核对不了即为收束未确认，不当作已停止。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use durio_platform::{Leader, Platform, ProcessIdentity, StopPlan, stop_group};
use durio_protocol::app::{ExecutionBasis, IsolationCheck};
use durio_protocol::supervisor::{
    ENV_SUPERVISOR_RUN, ENV_SUPERVISOR_SOCKET, ENV_SUPERVISOR_TOKEN, ExecExit, ExecutionGrant,
    OutputStream, ProcessCollection, ProcessCommand, SupervisorCommand, SupervisorFrame, TermSize,
};
use durio_protocol::{PROTOCOL_VERSION, frame_line};
use futures_util::FutureExt;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{mpsc, oneshot};

use crate::data_area::AppDataArea;
use crate::gateway::{
    Collected, collect_exited_child, mint_token, observe_child_exit, terminate, write_log,
};
use crate::shared::{constant_time_eq, unpoisoned};

mod git_environment;
mod launch;

/// P0 项目命令的 PATH：只有系统路径（工具链资源登记是 P1／P2 的事，票 21、票 25）。
pub const EXEC_PATH: &str = "/usr/bin:/bin:/usr/sbin:/sbin";
/// 监督器连接并完成握手的时限。
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_HELLO_BYTES: u64 = 64 * 1024;
const CHANNEL_ENDED: &str = "执行监督器控制通道已结束";
const RUN_ENDED: &str = "Run 已结束，执行监督器已收束";
/// 控制通道关闭后等待监督器自行终止命令并退出的时限（须长于监督器强制终止后的等待）。
const SELF_EXIT_GRACE: Duration = Duration::from_secs(3);
/// 停止命令的有效宽限：先请命令协作退出，期满仍有运行中的成员再强制终止（票 10、票 59 实现默认值）。
#[cfg(not(test))]
pub const STOP_GRACE: Duration = Duration::from_secs(3);
#[cfg(test)]
pub const STOP_GRACE: Duration = Duration::from_millis(500);
/// 强制终止后等组里没有运行中成员的上限。
pub const KILL_WAIT: Duration = Duration::from_secs(2);

#[derive(Clone)]
pub struct SupervisorLaunch {
    /// 监督器可执行文件；开发模式是同一 Cargo 目标目录下的 debug 构建。
    pub program: PathBuf,
    /// 执行侧数据区：替代 home 与每 Run 临时目录，与应用数据区和 Workspace 分离（票 25）。
    pub exec_area: PathBuf,
}

impl SupervisorLaunch {
    /// 开发拓扑（票 21：监督器 debug 构建）：与宿主可执行文件同在 Cargo 目标目录下。
    #[cfg(test)]
    pub fn development(exec_area: PathBuf) -> Self {
        let exe = std::env::current_exe().expect("宿主可执行文件路径可读");
        Self::alongside_host(exec_area, &exe)
    }

    /// `.app` 的 externalBin 与开发构建的独立监督器都位于宿主可执行文件旁。
    pub fn alongside_host(exec_area: PathBuf, exe: &Path) -> Self {
        Self {
            program: exe.with_file_name("durio-supervisor"),
            exec_area,
        }
    }
}

/// 一次命令的结局。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecOutcome {
    /// 命令已结束：组长的实际退出（收束到期仍未退出时为 None）、合并输出与其进程组的收束结果。
    Finished {
        exit: Option<ExecExit>,
        output: String,
        collection: ProcessCollection,
        process: Option<ExecProcess>,
    },
    /// 命令未能启动。
    StartFailed(String),
    /// 命令已交出，但控制通道在结果到达前结束：结果未知。`collection` 是宿主自己核对其进程组的结果。
    Lost {
        detail: String,
        collection: ProcessCollection,
        process: Option<ExecProcess>,
    },
}

/// 交互进程（票 64，[`Supervisor::spawn`]）依次发生的事：启动（组长身份）、按读到顺序的输出，最后是结局。
/// 结局与一次性命令相同，只是 [`ExecOutcome::Finished`] 的 `output` 为空（输出已经逐段交出）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Interactive {
    Started(ExecProcess),
    Output { stream: OutputStream, data: Vec<u8> },
    Suspended,
    Resumed,
    Ended(ExecOutcome),
}

/// 命令进程：组长（其 pid 即进程组号）与它的启动时刻（读不到时为 None）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExecProcess {
    pub leader: u32,
    pub started_micros: Option<u64>,
}

/// 等待监督器握手的 Run：一次性 token 与交出连接的通道。
struct Pending {
    token: String,
    connection: oneshot::Sender<UnixStream>,
}

/// 一条命令的执行依据：宿主构造的环境与有效授权（Seatbelt profile 的依据）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Authorized {
    pub env: Vec<(String, String)>,
    pub grant: ExecutionGrant,
}

#[cfg(test)]
pub(crate) type TestProcesses = Arc<Mutex<Vec<Result<durio_platform::RunningProcess, String>>>>;

#[cfg(test)]
type HandshakeExit = Arc<Mutex<Option<Arc<crate::test_support::ExitTaskState>>>>;

pub struct SupervisorHub {
    #[cfg(test)]
    test_processes: TestProcesses,
    #[cfg(test)]
    handshake_exit: HandshakeExit,
    pub(crate) lifecycle: Arc<crate::lifecycle::Lifecycle>,
    area: Arc<AppDataArea>,
    launch: SupervisorLaunch,
    socket_path: PathBuf,
    pending: Arc<Mutex<HashMap<String, Pending>>>,
    accept: Mutex<Option<tokio::task::JoinHandle<()>>>,
    completion: Arc<Mutex<Completion>>,
    closing: tokio::sync::watch::Sender<bool>,
    /// 账户记录中的主目录：授权之外不可见。
    home: PathBuf,
    /// 本次启动的隔离自检结果；通过之前不拉起任何 Run 的执行监督器。
    isolation: Mutex<IsolationCheck>,
    #[cfg(test)]
    test_queued_loopback: Option<fn(&std::net::TcpListener) -> std::net::TcpStream>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct SupervisorReport {
    pub exits: Vec<SupervisorExit>,
    pub logs: Vec<SupervisorLog>,
    pub pending: Vec<String>,
    pub problems: Vec<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct SupervisorExit {
    pub pid: u32,
    pub collection: Collected,
    pub cleanup: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct SupervisorLog {
    pub pid: u32,
    pub result: Result<(), String>,
}

impl SupervisorReport {
    pub fn problems(&self) -> Vec<String> {
        let mut problems = self.problems.clone();
        for exit in &self.exits {
            match exit.collection {
                Collected::OnTerminate | Collected::AfterKill => {}
                other => problems.push(format!("执行监督器 {} 收束未确认：{other:?}", exit.pid)),
            }
            problems.extend(exit.cleanup.iter().cloned());
        }
        problems.extend(self.logs.iter().filter_map(|log| {
            log.result
                .as_ref()
                .err()
                .map(|error| format!("监督器 {} 日志：{error}", log.pid))
        }));
        problems.extend(self.pending.iter().map(|label| format!("仍在等待 {label}")));
        problems
    }
}

#[derive(Default)]
struct Completion {
    waiting: Vec<OwnedTask>,
    report: SupervisorReport,
}
enum OwnedTask {
    Launch(String, tokio::task::JoinHandle<()>),
    Log(u32, tokio::task::JoinHandle<Result<(), String>>),
    Channel(u32, tokio::task::JoinHandle<SupervisorExit>),
    Accept(tokio::task::JoinHandle<()>),
    Handshake {
        task: tokio::task::JoinHandle<()>,
        #[cfg(test)]
        probe: Option<Arc<crate::test_support::ExitTaskState>>,
    },
}

enum Completed {
    Log(SupervisorLog),
    Channel(Result<SupervisorExit, String>),
    Accept(Result<(), String>),
    Launch(Result<(), String>),
}

impl OwnedTask {
    /// 同步 poll 完成的 JoinHandle，未完成者仍归 hub；等待调用被取消也不会丢掉所有权。
    fn completed(&mut self) -> Option<Completed> {
        match self {
            Self::Launch(id, task) => {
                poll_join(task, || format!("监督器 {id} 启动收束任务失败")).map(Completed::Launch)
            }
            Self::Log(pid, task) => {
                poll_join(task, || "监督器日志任务失败".to_owned()).map(|result| {
                    Completed::Log(SupervisorLog {
                        pid: *pid,
                        result: result.and_then(std::convert::identity),
                    })
                })
            }
            Self::Channel(pid, task) => {
                poll_join(task, || format!("监督器 {pid} 通道任务失败")).map(Completed::Channel)
            }
            Self::Accept(task) => accept_completion(task).map(Completed::Accept),
            Self::Handshake {
                task,
                #[cfg(test)]
                probe,
            } => {
                #[cfg(test)]
                if let Some(probe) = probe {
                    return probe
                        .wait_borrowed(task)
                        .now_or_never()
                        .map(Completed::Accept);
                }
                poll_join(task, || "监督器握手任务没有完成".to_owned()).map(Completed::Accept)
            }
        }
    }

    fn label(&self) -> String {
        match self {
            Self::Launch(id, _) => format!("监督器 {id} 启动或取消后的实际收束"),
            Self::Log(pid, _) => format!("监督器 {pid} 日志完成"),
            Self::Channel(pid, _) => format!("监督器 {pid} 实际收束"),
            Self::Accept(_) => "监督器接收通道结束".into(),
            Self::Handshake { .. } => "监督器握手连接结束".into(),
        }
    }
}

fn poll_join<T>(
    task: &mut tokio::task::JoinHandle<T>,
    label: impl FnOnce() -> String,
) -> Option<Result<T, String>> {
    task.now_or_never()
        .map(|result| result.map_err(|error| format!("{}：{error}", label())))
}

fn accept_completion(task: &mut tokio::task::JoinHandle<()>) -> Option<Result<(), String>> {
    task.now_or_never().map(|result| match result {
        Ok(()) => Ok(()),
        Err(error) if error.is_cancelled() => Ok(()),
        Err(error) => Err(format!("监督器接收任务失败：{error}")),
    })
}

impl Drop for SupervisorHub {
    fn drop(&mut self) {
        self.close();
    }
}

impl SupervisorHub {
    /// 监听监督器的控制 socket；控制入口不可用时保留隔离失败的结果。
    pub fn start(area: Arc<AppDataArea>, launch: SupervisorLaunch, home: PathBuf) -> Self {
        let run_dir = area.run_dir();
        let socket_path = run_dir.join("supervisor.sock");
        let pending: Arc<Mutex<HashMap<String, Pending>>> = Arc::default();
        let completion: Arc<Mutex<Completion>> = Arc::default();
        let (closing, closed) = tokio::sync::watch::channel(false);
        #[cfg(test)]
        let handshake_exit: HandshakeExit = Arc::default();
        let (accept, isolation) = match open_control_socket(&run_dir, &socket_path) {
            Ok(listener) => (
                Some(tokio::spawn(accept_loop(
                    listener,
                    pending.clone(),
                    completion.clone(),
                    closed,
                    #[cfg(test)]
                    handshake_exit.clone(),
                ))),
                IsolationCheck::Pending,
            ),
            Err(error) => (
                None,
                IsolationCheck::Failed {
                    detail: format!("无法建立执行监督器控制 socket：{error}"),
                },
            ),
        };
        Self {
            lifecycle: Arc::default(),
            area,
            launch,
            socket_path,
            pending,
            accept: Mutex::new(accept),
            completion,
            closing,
            home,
            isolation: Mutex::new(isolation),
            #[cfg(test)]
            test_processes: Default::default(),
            #[cfg(test)]
            handshake_exit,
            #[cfg(test)]
            test_queued_loopback: None,
        }
    }

    /// 本次启动的隔离自检结果。
    pub fn isolation(&self) -> IsolationCheck {
        unpoisoned(&self.isolation).clone()
    }

    /// 启动时的一次隔离自检（票 25）：经真实的执行监督器与 Seatbelt profile 做阳性／阴性对照，结果决定本次
    /// 启动能否拉起 Run 的执行监督器。不论结果，对照用的目录与 canary 都在返回前删除。
    pub async fn self_check(&self) -> IsolationCheck {
        let isolation = self.isolation();
        if isolation != IsolationCheck::Pending {
            return isolation;
        }
        let id = format!("{SELF_CHECK_PREFIX}{}", uuid::Uuid::now_v7());
        let check = SelfCheck {
            workspace: self.launch.exec_area.join("self-check").join(&id),
            forbidden: self.area.root().join("self-check"),
            id,
        };
        let result = match self.probe(&check).await {
            Ok(()) => IsolationCheck::Passed,
            Err(detail) => IsolationCheck::Failed { detail },
        };
        check.clean_up();
        eprintln!("[durio] 隔离自检：{result:?}");
        *unpoisoned(&self.isolation) = result.clone();
        result
    }

    /// 自检的对照，按顺序；第一处不符即为结果。
    async fn probe(&self, check: &SelfCheck) -> Result<(), String> {
        let (supervisor, workspace, authorized) = self.prepare_probe(check).await?;
        let run = |command: String| {
            let exec_id = supervisor.next_exec_id();
            supervisor.exec(exec_id, &command, &workspace, &authorized)
        };
        let positive = run(format!(
            "cat {SELF_CHECK_CANARY} && echo written > written.txt"
        ))
        .await;
        check.allowed(positive)?;
        let forbidden = check.forbidden.join(SELF_CHECK_CANARY);
        refused(
            "应用数据区",
            run(format!("cat {}", sh_quote(&forbidden))).await,
        )?;
        refused(
            "用户主目录",
            run(format!("ls -a {}", sh_quote(&self.home))).await,
        )?;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .and_then(tokio::net::TcpListener::into_std)
            .map_err(|e| format!("无法建立 loopback 对照：{e}"))?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let loopback = run(format!("exec 3<>/dev/tcp/127.0.0.1/{port}")).await;
        #[cfg(test)]
        let _queued_connection = self.test_queued_loopback.map(|connect| connect(&listener));
        if listener.accept().is_ok() {
            return Err("边界内的命令连上了 loopback".into());
        }
        refused("loopback", loopback)
    }

    async fn prepare_probe(
        &self,
        check: &SelfCheck,
    ) -> Result<(Supervisor, String, Authorized), String> {
        check
            .prepare()
            .map_err(|e| format!("无法准备自检目录：{e}"))?;
        let supervisor = self.launch_supervisor(&check.id).await?;
        let workspace = check.workspace.display().to_string();
        let authorized = self.authorize(&check.id, &workspace, &system_basis())?;
        Ok((supervisor, workspace, authorized))
    }

    /// 一条命令的环境与有效授权（票 25 HOME 替换与文件边界）：HOME、ZDOTDIR 与 XDG 目录在执行侧数据区的
    /// 替代 home（全 durio 共享），TMPDIR 为本 Run 的临时目录，PATH 与附加变量取自登记工具链的执行依据；
    /// 不含宿主、Gateway 或监督器自身的任何变量。授权只放行该 Workspace、替代 home、本 Run 临时目录与
    /// 工具链要求的字面路径（读写）及登记的工具链资源（只读），应用数据区与凭证库列为禁区。
    /// 路径按真实路径写入授权：Seatbelt 按解析后的路径判定。
    pub fn authorize(
        &self,
        run_id: &str,
        workspace_root: &str,
        basis: &ExecutionBasis,
    ) -> Result<Authorized, String> {
        self.authorize_with_mode(run_id, workspace_root, basis, false)
    }

    /// 构造命令的环境与有效授权；`workspace_read_only == true` 时将 Workspace 根置于 `read_only`
    /// 而非 `read_write`（仅保留替代 home、本实例独立临时目录与工具链必需可写路径，票 174）。
    pub fn authorize_with_mode(
        &self,
        run_id: &str,
        workspace_root: &str,
        basis: &ExecutionBasis,
        workspace_read_only: bool,
    ) -> Result<Authorized, String> {
        let exec_area = &self.launch.exec_area;
        let home = substitute_home(exec_area);
        let tmp = run_tmp(exec_area, run_id);
        prepare_run_dirs(exec_area, run_id)
            .map_err(|error| format!("无法准备执行目录：{error}"))?;
        let git_config = git_environment::prepare(&self.home, &tmp, workspace_root)?;
        let text = |path: &Path| path.display().to_string();
        let real = |path: &Path| text(&std::fs::canonicalize(path).unwrap_or(path.to_path_buf()));
        let under_home = |sub: &str| text(&home.join(sub));
        let mut env: Vec<(String, String)> = [
            ("HOME", text(&home)),
            ("ZDOTDIR", text(&home)),
            ("XDG_CONFIG_HOME", under_home(".config")),
            ("XDG_CACHE_HOME", under_home(".cache")),
            ("XDG_DATA_HOME", under_home(".local/share")),
            ("XDG_STATE_HOME", under_home(".local/state")),
            ("TMPDIR", format!("{}/", text(&tmp))),
            ("PATH", basis.path.join(":")),
        ]
        .map(|(name, value)| (name.to_owned(), value))
        .into();
        env.extend(basis.env.iter().cloned());
        env.extend([
            ("GIT_CONFIG_GLOBAL".to_owned(), text(&git_config)),
            ("GIT_CONFIG_NOSYSTEM".to_owned(), "1".to_owned()),
        ]);
        let workspace_real = real(Path::new(workspace_root));
        let mut read_write: Vec<String> = [&home, &tmp]
            .into_iter()
            .map(|path| real(path))
            .chain(basis.writable.iter().cloned())
            .collect();
        let mut read_only = basis.read_only.clone();
        if workspace_read_only {
            read_only.insert(0, workspace_real);
        } else {
            read_write.insert(0, workspace_real);
        }
        let grant = ExecutionGrant {
            read_write,
            read_only,
            home: real(&self.home),
            denied: self.denied(),
            mach_services: basis.mach_services.clone(),
            listen: vec![],
        };
        Ok(Authorized { env, grant })
    }

    /// 账户记录中主目录的 Git 配置；只经 libgit2 读取。
    pub(crate) fn account_git_config(&self) -> Result<git2::Config, git2::Error> {
        git_environment::account(&self.home)
    }

    /// 禁区（实际路径）：应用数据区（含控制 socket）与凭证库。即使授权放行也拒绝，也不能经审批开放（票 25、票 57）。
    pub fn denied(&self) -> Vec<String> {
        let credentials = durio_platform::current().credential_store(&self.home);
        [self.area.root(), credentials.as_path()]
            .map(|path| {
                let real = std::fs::canonicalize(path).unwrap_or(path.to_path_buf());
                real.display().to_string()
            })
            .into()
    }

    /// 不再接受监督器连接并移除 socket 文件（应用退出时；已连接的监督器不受影响）。
    pub fn close(&self) {
        self.closing.send_replace(true);
        if let Some(accept) = unpoisoned(&self.accept).take() {
            accept.abort();
            unpoisoned(&self.completion)
                .waiting
                .push(OwnedTask::Accept(accept));
            if let Err(error) = std::fs::remove_file(&self.socket_path)
                && error.kind() != std::io::ErrorKind::NotFound
            {
                unpoisoned(&self.completion).report.problems.push(format!(
                    "无法移除监督器 socket {}：{error}",
                    self.socket_path.display()
                ));
            }
        }
    }

    pub(crate) fn completion(&self) -> SupervisorReport {
        let mut state = unpoisoned(&self.completion);
        let waiting = std::mem::take(&mut state.waiting);
        for mut task in waiting {
            match task.completed() {
                Some(Completed::Log(log)) => state.report.logs.push(log),
                Some(Completed::Channel(Ok(exit))) => state.report.exits.push(exit),
                Some(
                    Completed::Channel(Err(problem))
                    | Completed::Accept(Err(problem))
                    | Completed::Launch(Err(problem)),
                ) => state.report.problems.push(problem),
                Some(Completed::Accept(Ok(())) | Completed::Launch(Ok(()))) => {}
                None => state.waiting.push(task),
            }
        }
        let mut report = state.report.clone();
        report.pending = state.waiting.iter().map(OwnedTask::label).collect();
        report
    }

    pub(crate) async fn wait_completion(&self) -> SupervisorReport {
        let deadline = tokio::time::Instant::now()
            + SELF_EXIT_GRACE
            + STOP_GRACE
            + KILL_WAIT
            + Duration::from_secs(1);
        loop {
            let report = self.completion();
            if report.pending.is_empty() || tokio::time::Instant::now() >= deadline {
                return report;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    /// 为 Run 拉起执行监督器并等它完成握手。隔离自检尚未通过时不拉起；失败时返回原因（监督器不可用）。
    pub async fn spawn(&self, run_id: &str) -> Result<Supervisor, String> {
        let admission = self.lifecycle.enter()?;
        self.spawn_admitted(run_id, &admission).await
    }

    /// Terminal 的 ticket 取自用户入口第一次 await 前；重启等旧实例之后也不能换成新一轮受理。
    pub(crate) async fn spawn_admitted(
        &self,
        run_id: &str,
        admission: &crate::lifecycle::Admission,
    ) -> Result<Supervisor, String> {
        match self.isolation() {
            IsolationCheck::Passed => launch::start(self, run_id, admission.clone()).await,
            IsolationCheck::Pending => Err("隔离自检尚未完成，不执行命令".into()),
            IsolationCheck::Failed { detail } => {
                Err(format!("隔离自检未通过，不执行命令：{detail}"))
            }
        }
    }

    async fn launch_supervisor(&self, run_id: &str) -> Result<Supervisor, String> {
        launch::start(self, run_id, self.lifecycle.enter()?).await
    }
}

fn open_control_socket(run_dir: &Path, socket: &Path) -> std::io::Result<UnixListener> {
    durio_platform::current().create_private_dir(run_dir)?;
    match std::fs::remove_file(socket) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => UnixListener::bind(socket),
    }
}

fn cleanup_tmp(tmp: &Path) -> Option<String> {
    std::fs::remove_dir_all(tmp)
        .err()
        .filter(|error| error.kind() != std::io::ErrorKind::NotFound)
        .map(|error| format!("无法删除 Run 临时目录 {}：{error}", tmp.display()))
}

/// 本 Run 的临时目录（执行侧数据区 `tmp/<run>`）；Run 结束、监督器收束后删除。
fn run_tmp(exec_area: &Path, run_id: &str) -> PathBuf {
    exec_area.join("tmp").join(run_id)
}

/// 执行侧数据区里的替代 home（全 durio 共享）。
pub fn substitute_home(exec_area: &Path) -> PathBuf {
    exec_area.join("home")
}

/// 自检用的 Run 身份前缀。
const SELF_CHECK_PREFIX: &str = "self-check-";
const SELF_CHECK_CANARY: &str = "canary.txt";
const CANARY_TEXT: &str = "DURIO_SELF_CHECK_CANARY";

/// 一次自检的目录：边界内的 Workspace（执行侧数据区）与禁区里的 canary（应用数据区）。
struct SelfCheck {
    id: String,
    workspace: PathBuf,
    forbidden: PathBuf,
}

impl SelfCheck {
    fn prepare(&self) -> std::io::Result<()> {
        for dir in [&self.workspace, &self.forbidden] {
            std::fs::create_dir_all(dir)?;
            std::fs::write(dir.join(SELF_CHECK_CANARY), format!("{CANARY_TEXT}\n"))?;
        }
        Ok(())
    }

    /// 阳性对照：命令在 Workspace 里读到 canary，并写出了文件。
    fn allowed(&self, outcome: ExecOutcome) -> Result<(), String> {
        let written = std::fs::read_to_string(self.workspace.join("written.txt")).ok();
        match &outcome {
            ExecOutcome::Finished {
                exit: Some(ExecExit::Code { code: 0 }),
                output,
                ..
            } if output.contains(CANARY_TEXT) && written.as_deref() == Some("written\n") => Ok(()),
            _ => Err(format!("边界内读写 Workspace 失败：{outcome:?}")),
        }
    }

    fn clean_up(&self) {
        let checks = self.workspace.parent().expect("自检目录在 self-check/ 下");
        for dir in [checks, &self.forbidden] {
            if let Err(e) = std::fs::remove_dir_all(dir) {
                eprintln!("[durio] 无法删除自检目录 {}：{e}", dir.display());
            }
        }
    }
}

/// 只有系统路径的执行依据：自检不依赖登记的工具链。
fn system_basis() -> ExecutionBasis {
    ExecutionBasis {
        path: EXEC_PATH.split(':').map(str::to_owned).collect(),
        read_only: vec![],
        writable: vec![],
        mach_services: vec![],
        env: vec![],
    }
}

/// 阴性对照：命令须已运行且被拒绝（非零退出、输出里没有 canary）。
fn refused(what: &str, outcome: ExecOutcome) -> Result<(), String> {
    match &outcome {
        ExecOutcome::Finished {
            exit: Some(exit),
            output,
            ..
        } if *exit != (ExecExit::Code { code: 0 }) && !output.contains(CANARY_TEXT) => Ok(()),
        _ => Err(format!("边界内对{what}的访问没有被拒绝：{outcome:?}")),
    }
}

/// bash 单引号字面量。
fn sh_quote(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', r"'\''"))
}

/// 建好执行侧数据区里的替代 home（全 durio 共享）与本 Run 的临时目录。
fn prepare_run_dirs(exec_area: &Path, run_id: &str) -> std::io::Result<()> {
    let platform = durio_platform::current();
    platform.create_private_dir(&substitute_home(exec_area))?;
    platform.create_private_dir(&run_tmp(exec_area, run_id))
}

async fn accept_loop(
    listener: UnixListener,
    pending: Arc<Mutex<HashMap<String, Pending>>>,
    completion: Arc<Mutex<Completion>>,
    closing: tokio::sync::watch::Receiver<bool>,
    #[cfg(test)] handshake_exit: HandshakeExit,
) {
    while let Ok((stream, _)) = listener.accept().await {
        let pending = pending.clone();
        let closing = closing.clone();
        #[cfg(test)]
        let probe = unpoisoned(&handshake_exit).take();
        #[cfg(test)]
        let task_probe = probe.clone();
        let task = tokio::spawn(async move {
            handshake(stream, pending, closing).await;
            #[cfg(test)]
            if let Some(probe) = task_probe {
                probe.before_return().await;
            }
        });
        #[cfg(test)]
        if let Some(probe) = &probe {
            probe.register(&task);
        }
        unpoisoned(&completion).waiting.push(OwnedTask::Handshake {
            task,
            #[cfg(test)]
            probe,
        });
    }
}

/// 读首帧，核对协议版本、Run 身份与一次性 token；通过则回 Welcome 并把连接交给等待中的拉起者。
async fn handshake(
    stream: UnixStream,
    pending: Arc<Mutex<HashMap<String, Pending>>>,
    mut closing: tokio::sync::watch::Receiver<bool>,
) {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    let read = {
        let mut hello = (&mut reader).take(MAX_HELLO_BYTES);
        tokio::select! {
            result = hello.read_line(&mut line) => result,
            _ = closing.wait_for(|closed| *closed) => return,
        }
    };
    if read.is_err() {
        return;
    }
    let mut stream = reader.into_inner();
    let Ok(SupervisorFrame::Hello {
        protocol_version,
        run_id,
        token,
    }) = serde_json::from_str(&line)
    else {
        return reject(&mut stream, "首帧不是 Hello").await;
    };
    // 不论结果，这个 Run 的一次性 token 都已用掉。
    let expected = unpoisoned(&pending).remove(&run_id);
    let Some(expected) = expected else {
        return reject(&mut stream, "没有等待握手的 Run").await;
    };
    if protocol_version != PROTOCOL_VERSION
        || !constant_time_eq(token.as_bytes(), expected.token.as_bytes())
    {
        return reject(&mut stream, "协议版本或 token 不符").await;
    }
    if send(&mut stream, &SupervisorCommand::Welcome).await.is_ok() {
        let _ = expected.connection.send(stream);
    }
}

async fn reject(stream: &mut UnixStream, detail: &str) {
    let _ = send(
        stream,
        &SupervisorCommand::Rejected {
            detail: detail.to_owned(),
        },
    )
    .await;
}

async fn send<W: AsyncWriteExt + Unpin>(
    write: &mut W,
    command: &SupervisorCommand,
) -> std::io::Result<()> {
    write.write_all(&frame_line(command)).await
}

/// 把一条命令写给监督器；Exec 写出后才等待其结果，写失败时该命令记为未启动。
async fn forward<W: AsyncWriteExt + Unpin>(
    op: Op,
    write: &mut W,
    waiting: &mut Waiting,
) -> std::io::Result<()> {
    let (exec_id, command, cwd, authorized, reply, started) = match op {
        Op::Stop {
            exec_id,
            grace,
            force_if_suspended,
        } => {
            let grace_ms = grace.as_millis() as u64;
            return send(
                write,
                &SupervisorCommand::Stop {
                    exec_id,
                    grace_ms,
                    force_if_suspended,
                },
            )
            .await;
        }
        Op::Control(command) => return send(write, &command).await,
        Op::Spawn(spawn) => return forward_spawn(spawn, write, &mut waiting.streams).await,
        Op::Exec {
            exec_id,
            command,
            cwd,
            authorized,
            reply,
            started,
        } => (exec_id, command, cwd, authorized, reply, started),
    };
    let Authorized { env, grant } = authorized;
    let frame = SupervisorCommand::Exec {
        exec_id,
        command,
        cwd,
        env,
        grant,
    };
    match send(write, &frame).await {
        Ok(()) => {
            waiting.results.insert(exec_id, reply);
            if let Some(started) = started {
                waiting.started.insert(exec_id, started);
            }
            Ok(())
        }
        Err(e) => {
            let _ = reply.send(ExecOutcome::StartFailed(format!("{CHANNEL_ENDED}：{e}")));
            Err(e)
        }
    }
}

/// 把一个交互进程交给监督器；写出后才登记它的事件通道，写失败时它记为未启动。
async fn forward_spawn<W: AsyncWriteExt + Unpin>(
    spawn: SpawnOp,
    write: &mut W,
    streams: &mut HashMap<u64, mpsc::UnboundedSender<Interactive>>,
) -> std::io::Result<()> {
    let SpawnOp {
        exec_id,
        command,
        cwd,
        authorized: Authorized { env, grant },
        terminal,
        events,
    } = spawn;
    let frame = SupervisorCommand::Spawn {
        exec_id,
        command,
        cwd,
        env,
        grant,
        terminal,
    };
    match send(write, &frame).await {
        Ok(()) => {
            streams.insert(exec_id, events);
            Ok(())
        }
        Err(e) => {
            let failed = ExecOutcome::StartFailed(format!("{CHANNEL_ENDED}：{e}"));
            let _ = events.send(Interactive::Ended(failed));
            Err(e)
        }
    }
}

/// 等结果的命令（按 `exec_id`）：一次性命令等一个结果，交互进程收一串事件。
#[derive(Default)]
struct Waiting {
    results: HashMap<u64, oneshot::Sender<ExecOutcome>>,
    streams: HashMap<u64, mpsc::UnboundedSender<Interactive>>,
    /// 一次性命令的启动回报交给谁（票 72：宿主在结局之前记下进程身份）。
    started: HashMap<u64, oneshot::Sender<ExecProcess>>,
}

struct SpawnOp {
    exec_id: u64,
    command: ProcessCommand,
    cwd: String,
    authorized: Authorized,
    terminal: Option<TermSize>,
    events: mpsc::UnboundedSender<Interactive>,
}

enum Op {
    Spawn(SpawnOp),
    /// 交给交互进程的输入或尺寸（原样写给监督器）。
    Control(SupervisorCommand),
    Exec {
        exec_id: u64,
        command: String,
        cwd: String,
        authorized: Authorized,
        reply: oneshot::Sender<ExecOutcome>,
        started: Option<oneshot::Sender<ExecProcess>>,
    },
    Stop {
        exec_id: u64,
        grace: Duration,
        force_if_suspended: bool,
    },
}

/// 一个 Run 的执行监督器。丢弃或 [`Supervisor::close`] 后控制通道关闭，未完成的命令结局为 Lost（附宿主自己
/// 核对其进程组的结果）。
pub struct Supervisor {
    pid: u32,
    next_exec: AtomicU64,
    ops: mpsc::UnboundedSender<Op>,
    close: Mutex<Option<oneshot::Sender<String>>>,
}

impl Supervisor {
    fn serve(
        connection: UnixStream,
        child: tokio::process::Child,
        pid: u32,
        tmp: PathBuf,
    ) -> (Self, tokio::task::JoinHandle<SupervisorExit>) {
        let (ops, rx) = mpsc::unbounded_channel();
        let (close, closed) = oneshot::channel();
        let channel = Channel {
            connection,
            child,
            pid,
            tmp,
        };
        let task = tokio::spawn(run_channel(channel, rx, closed));
        (
            Self {
                pid,
                next_exec: AtomicU64::new(1),
                ops,
                close: Mutex::new(Some(close)),
            },
            task,
        )
    }

    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// 为下一条命令分配标识；以它执行与终止。
    pub fn next_exec_id(&self) -> u64 {
        self.next_exec.fetch_add(1, Ordering::Relaxed)
    }

    /// 以宿主构造的环境与授权（[`SupervisorHub::authorize`]）在 `cwd` 执行一条命令。调用时即排入控制通道
    /// （之后的 [`Supervisor::kill`] 排在它后面）；返回的 future 等到命令结束或控制通道结束。
    pub fn exec(
        &self,
        exec_id: u64,
        command: &str,
        cwd: &str,
        authorized: &Authorized,
    ) -> impl Future<Output = ExecOutcome> + use<> {
        self.exec_observed(exec_id, command, cwd, authorized, None)
    }

    /// 同 [`Supervisor::exec`]；`started` 在监督器回报命令进程启动时收到它的身份（不等结局，票 72）。
    pub fn exec_observed(
        &self,
        exec_id: u64,
        command: &str,
        cwd: &str,
        authorized: &Authorized,
        started: Option<oneshot::Sender<ExecProcess>>,
    ) -> impl Future<Output = ExecOutcome> + use<> {
        let (reply, outcome) = oneshot::channel();
        let op = Op::Exec {
            exec_id,
            command: command.to_owned(),
            cwd: cwd.to_owned(),
            authorized: authorized.clone(),
            reply,
            started,
        };
        let queued = self.ops.send(op).is_ok();
        async move {
            if !queued {
                return ExecOutcome::StartFailed(CHANNEL_ENDED.into());
            }
            // 通道任务对每条交出的命令都会回复；回复端被丢弃只可能是任务异常结束，结果与收束都未知。
            outcome.await.unwrap_or_else(|_| ExecOutcome::Lost {
                detail: CHANNEL_ENDED.into(),
                collection: unidentified(),
                process: None,
            })
        }
    }

    /// 以同样的环境与授权在 `cwd` 启动一个交互进程（票 64）：`terminal` 有尺寸时在新伪终端里运行。调用时即排入
    /// 控制通道；返回的通道依次收到启动、输出与结局（控制通道结束时结局为 Lost，附宿主自己核对进程组的结果）。
    pub fn spawn(
        &self,
        exec_id: u64,
        command: &str,
        cwd: &str,
        authorized: &Authorized,
        terminal: Option<TermSize>,
    ) -> mpsc::UnboundedReceiver<Interactive> {
        self.spawn_command(
            exec_id,
            ProcessCommand::Shell {
                script: command.to_owned(),
            },
            cwd,
            authorized,
            terminal,
        )
    }

    /// 参数数组直接交给边界内程序；管道输入输出复用终端通路，没有 shell、伪终端或继承环境。
    pub fn spawn_program(
        &self,
        exec_id: u64,
        program: &str,
        args: Vec<String>,
        cwd: &str,
        authorized: &Authorized,
    ) -> mpsc::UnboundedReceiver<Interactive> {
        let command = ProcessCommand::Program {
            program: program.to_owned(),
            args,
        };
        self.spawn_command(exec_id, command, cwd, authorized, None)
    }

    fn spawn_command(
        &self,
        exec_id: u64,
        command: ProcessCommand,
        cwd: &str,
        authorized: &Authorized,
        terminal: Option<TermSize>,
    ) -> mpsc::UnboundedReceiver<Interactive> {
        let (events, received) = mpsc::unbounded_channel();
        let op = Op::Spawn(SpawnOp {
            exec_id,
            command,
            cwd: cwd.to_owned(),
            authorized: authorized.clone(),
            terminal,
            events: events.clone(),
        });
        if self.ops.send(op).is_err() {
            let _ = events.send(Interactive::Ended(ExecOutcome::StartFailed(
                CHANNEL_ENDED.into(),
            )));
        }
        received
    }

    /// 写给交互进程标准输入的字节；`close` 随后关闭它。
    pub fn input(&self, exec_id: u64, data: Vec<u8>, close: bool) {
        let input = SupervisorCommand::Input {
            exec_id,
            data,
            close,
        };
        let _ = self.ops.send(Op::Control(input));
    }

    /// 调整交互进程伪终端的尺寸。
    pub fn resize(&self, exec_id: u64, size: TermSize) {
        let _ = self
            .ops
            .send(Op::Control(SupervisorCommand::Resize { exec_id, size }));
    }

    /// 挂起该交互进程的进程组（`SIGSTOP`，经 `(pid, started_micros)` 核实，票 174）。
    pub fn suspend(&self, exec_id: u64) {
        let _ = self
            .ops
            .send(Op::Control(SupervisorCommand::Suspend { exec_id }));
    }

    /// 继续已挂起交互进程的进程组（`SIGCONT`，经 `(pid, started_micros)` 核实，票 174）。
    pub fn resume(&self, exec_id: u64) {
        let _ = self
            .ops
            .send(Op::Control(SupervisorCommand::Resume { exec_id }));
    }

    /// 停止该命令：先请其进程组协作退出，`grace` 期满仍有运行中的成员再强制终止；尚未启动的不再启动。
    pub fn stop(&self, exec_id: u64, grace: Duration) {
        self.stop_with_policy(exec_id, grace, false);
    }

    /// 停止该命令并指定挂起态双策略（票 174）：
    /// - `force_if_suspended == false`：挂起非写保护进程发 `SIGTERM + SIGCONT` 协作收束、宽限满升级 `SIGKILL`；
    /// - `force_if_suspended == true`：挂起写入进程直接核身 `SIGKILL`（绝不发 `SIGCONT` 放任继续写盘）。
    pub fn stop_with_policy(&self, exec_id: u64, grace: Duration, force_if_suspended: bool) {
        let _ = self.ops.send(Op::Stop {
            exec_id,
            grace,
            force_if_suspended,
        });
    }

    /// 关闭控制通道：监督器终止仍在运行的命令后退出，宿主随后收束其进程组。
    pub fn close(&self) {
        self.close_for(RUN_ENDED);
    }

    /// 同 [`Supervisor::close`]，并说明为何关闭：未完成命令的结局（Lost）里写的就是它。
    pub fn close_for(&self, why: &str) {
        if let Some(close) = unpoisoned(&self.close).take() {
            let _ = close.send(why.to_owned());
        }
    }
}

impl Drop for Supervisor {
    fn drop(&mut self) {
        self.close();
    }
}

/// 一个监督器进程及其控制连接与本 Run 的临时目录。
struct Channel {
    connection: UnixStream,
    child: tokio::process::Child,
    pid: u32,
    tmp: PathBuf,
}

/// 一个监督器的控制通道：转发命令、记下命令进程的身份、按 `exec_id` 交付结果；结束时收束监督器的进程组，
/// 再核对未完成命令的进程组后记为 Lost；最后删除本 Run 的临时目录。
async fn run_channel(
    channel: Channel,
    mut ops: mpsc::UnboundedReceiver<Op>,
    mut closed: oneshot::Receiver<String>,
) -> SupervisorExit {
    let Channel {
        connection,
        mut child,
        pid,
        tmp,
    } = channel;
    let (read, mut write) = connection.into_split();
    let mut lines = BufReader::new(read).lines();
    let mut waiting = Waiting::default();
    let mut started: HashMap<u64, ExecProcess> = HashMap::new();
    let ended = loop {
        tokio::select! {
            op = ops.recv() => {
                // 句柄已丢弃：关闭时带了原因（与关闭同时到达、先被选中）就用它。
                let Some(op) = op else {
                    break closed.try_recv().unwrap_or_else(|_| RUN_ENDED.to_owned());
                };
                if let Err(e) = forward(op, &mut write, &mut waiting).await {
                    break format!("向执行监督器写入失败：{e}");
                }
            }
            line = lines.next_line() => {
                let Ok(Some(line)) = line else { break "执行监督器控制通道已关闭".to_owned() };
                let Ok(frame) = serde_json::from_str(&line) else {
                    break "执行监督器发来不合协议的帧".to_owned();
                };
                if let Err(detail) = deliver(frame, &mut waiting, &mut started) {
                    break detail;
                }
            }
            why = &mut closed => break why.unwrap_or_else(|_| RUN_ENDED.to_owned()),
        }
    };
    // 还在队列里的命令没有交出，记为未启动。
    reject_queued_ops(&mut ops, &ended);
    // 关闭控制通道：监督器读到 EOF 后先终止仍在运行的命令再退出。先等它自己退出，
    // 到期仍在才收束其进程组——过早发信号会让它来不及终止命令。
    drop((lines, write));
    let collected = collect_supervisor(&mut child, pid).await;
    eprintln!("[durio] 执行监督器进程组 {pid} 收束（{ended}）：{collected:?}");
    // 已交给监督器的命令结果未知；监督器已不在，宿主自己核对它们的进程组。
    let lost = async |exec_id| {
        let process = started.get(&exec_id).copied();
        ExecOutcome::Lost {
            detail: format!("{ended}；命令结果未知"),
            collection: collect_orphan(process).await,
            process,
        }
    };
    for (exec_id, reply) in waiting.results.drain() {
        let _ = reply.send(lost(exec_id).await);
    }
    for (exec_id, events) in waiting.streams.drain() {
        let _ = events.send(Interactive::Ended(lost(exec_id).await));
    }
    let cleanup = cleanup_tmp(&tmp);
    SupervisorExit {
        pid,
        collection: collected,
        cleanup,
    }
}

fn reject_queued_ops(ops: &mut mpsc::UnboundedReceiver<Op>, ended: &str) {
    ops.close();
    while let Ok(op) = ops.try_recv() {
        let never = || ExecOutcome::StartFailed(format!("{ended}；命令未交给执行监督器"));
        match op {
            Op::Exec { reply, .. } => {
                let _ = reply.send(never());
            }
            Op::Spawn(spawn) => {
                let _ = spawn.events.send(Interactive::Ended(never()));
            }
            Op::Stop { .. } | Op::Control(_) => {}
        }
    }
}

async fn collect_supervisor(child: &mut tokio::process::Child, pid: u32) -> Collected {
    let platform = durio_platform::current();
    let _ = tokio::time::timeout(SELF_EXIT_GRACE, observe_child_exit(&platform, pid)).await;
    terminate(&platform, child, pid).await
}

/// 交付监督器的一帧：记下命令进程的身份，或把结果交给等它的命令。帧不合协议时为原因。
fn deliver(
    frame: SupervisorFrame,
    waiting: &mut Waiting,
    started: &mut HashMap<u64, ExecProcess>,
) -> Result<(), String> {
    match frame {
        SupervisorFrame::Started {
            exec_id,
            leader,
            started_micros,
        } => {
            let process = ExecProcess {
                leader,
                started_micros,
            };
            started.insert(exec_id, process);
            if let Some(observer) = waiting.started.remove(&exec_id) {
                let _ = observer.send(process);
            }
            waiting.event(exec_id, Interactive::Started(process));
        }
        SupervisorFrame::Output {
            exec_id,
            stream,
            data,
        } => waiting.event(exec_id, Interactive::Output { stream, data }),
        SupervisorFrame::Suspended { exec_id } => waiting.event(exec_id, Interactive::Suspended),
        SupervisorFrame::Resumed { exec_id } => waiting.event(exec_id, Interactive::Resumed),
        SupervisorFrame::Hello { .. } => return Err("执行监督器发来不合协议的帧".to_owned()),
        result => {
            let (exec_id, outcome) = outcome_of(result, started);
            waiting.finish(exec_id, outcome);
        }
    }
    Ok(())
}

/// 结果帧 → 该命令的结局（交互进程的输出已逐段交出，结局里的输出为空）。
fn outcome_of(
    frame: SupervisorFrame,
    started: &mut HashMap<u64, ExecProcess>,
) -> (u64, ExecOutcome) {
    let finished = |exit, output, collection, process| ExecOutcome::Finished {
        exit,
        output,
        collection,
        process,
    };
    match frame {
        SupervisorFrame::Exited {
            exec_id,
            exit,
            collection,
        } => {
            let process = started.remove(&exec_id);
            (exec_id, finished(exit, String::new(), collection, process))
        }
        SupervisorFrame::Finished {
            exec_id,
            exit,
            output,
            collection,
        } => {
            let process = started.remove(&exec_id);
            (exec_id, finished(exit, output, collection, process))
        }
        SupervisorFrame::StartFailed { exec_id, detail } => {
            started.remove(&exec_id);
            (exec_id, ExecOutcome::StartFailed(detail))
        }
        other => unreachable!("不是结果帧：{other:?}"),
    }
}

impl Waiting {
    /// 交互进程的一个事件（它的事件通道仍在时）。
    fn event(&self, exec_id: u64, event: Interactive) {
        if let Some(events) = self.streams.get(&exec_id) {
            let _ = events.send(event);
        }
    }

    /// 交付结局：一次性命令交给等它的一方，交互进程作为最后一个事件。
    fn finish(&mut self, exec_id: u64, outcome: ExecOutcome) {
        if let Some(reply) = self.results.remove(&exec_id) {
            let _ = reply.send(outcome);
        } else if let Some(events) = self.streams.remove(&exec_id) {
            let _ = events.send(Interactive::Ended(outcome));
        }
    }
}

/// 监督器不在之后收束一条命令的进程组：组长仍是回报的那个进程（pid 与启动时刻都相同）才发信号；
/// 身份不明（没收到启动回报或读不到启动时刻）时不发信号，收束未确认。
pub async fn collect_orphan(process: Option<ExecProcess>) -> ProcessCollection {
    let Some(ExecProcess {
        leader,
        started_micros: Some(started_micros),
    }) = process
    else {
        return unidentified();
    };
    let recorded = ProcessIdentity {
        pid: leader,
        started_micros,
    };
    let plan = StopPlan {
        grace: STOP_GRACE,
        kill_wait: KILL_WAIT,
    };
    let platform = durio_platform::current();
    durio_supervisor::collection_of(
        stop_group(&platform, leader, Leader::Recorded(recorded), plan).await,
    )
}

fn unidentified() -> ProcessCollection {
    ProcessCollection::Pending {
        running: Vec::new(),
        detail: "命令进程的身份不明，无法核对它的进程组".into(),
    }
}

/// 测试参数接缝：在自检、授权之前指定夹具自己的账户目录；生产仍由 Platform 提供。
#[cfg(test)]
impl SupervisorHub {
    pub(crate) fn hold_next_handshake_return_for_test(&self) -> crate::test_support::ExitTaskProbe {
        crate::test_support::ExitTaskState::arm_next(&self.handshake_exit)
    }

    pub(crate) fn control_socket_for_test(&self) -> &Path {
        &self.socket_path
    }

    /// 只观察正常 owned Child 的启动身份，不控制启动、收束或派发。
    pub(crate) fn test_processes(&self) -> TestProcesses {
        self.test_processes.clone()
    }

    pub(crate) fn test_account_home(&mut self, home: PathBuf) {
        self.home = home;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{nested_supervisor, supervisor_program};

    mod probe;
    mod quit;

    /// 应用数据区、执行侧数据区与 Workspace 各一个临时目录。
    struct Dirs {
        data: tempfile::TempDir,
        exec_area: tempfile::TempDir,
        work: tempfile::TempDir,
    }

    impl Dirs {
        fn new() -> Self {
            Self {
                data: tempfile::tempdir().unwrap(),
                exec_area: tempfile::tempdir().unwrap(),
                work: tempfile::tempdir().unwrap(),
            }
        }

        fn hub(&self, program: PathBuf) -> SupervisorHub {
            let area = Arc::new(AppDataArea::acquire(self.data.path()).unwrap());
            let launch = SupervisorLaunch {
                program,
                exec_area: self.exec_area.path().to_path_buf(),
            };
            let home = self.data.path().join("synthetic-account-home");
            std::fs::create_dir_all(&home).unwrap();
            SupervisorHub::start(area, launch, home)
        }

        /// 自检已通过的监督器 hub。
        async fn checked_hub(&self) -> SupervisorHub {
            let hub = self.hub(supervisor_program());
            assert_eq!(hub.self_check().await, IsolationCheck::Passed);
            hub
        }

        fn cwd(&self) -> &str {
            self.work.path().to_str().unwrap()
        }
    }

    /// 只有系统路径的执行依据（没有登记工具链资源时的形状）。
    fn system_basis() -> ExecutionBasis {
        ExecutionBasis {
            path: EXEC_PATH.split(':').map(str::to_owned).collect(),
            read_only: vec![],
            writable: vec![],
            mach_services: vec![],
            env: vec![],
        }
    }

    fn real(path: &Path) -> String {
        path.canonicalize().unwrap().display().to_string()
    }

    #[tokio::test]
    async fn a_closed_dispatch_queue_replies_not_started_to_both_command_kinds() {
        let dirs = Dirs::new();
        let hub = dirs.hub(supervisor_program());
        let authorized = hub
            .authorize("queued", dirs.cwd(), &system_basis())
            .unwrap();
        let (ops, mut queued) = mpsc::unbounded_channel();
        let supervisor = Supervisor {
            pid: std::process::id(),
            next_exec: AtomicU64::new(1),
            ops,
            close: Mutex::new(None),
        };
        let outcome = supervisor.exec(1, "echo never handed off", dirs.cwd(), &authorized);
        let mut stream =
            supervisor.spawn(2, "echo never handed off", dirs.cwd(), &authorized, None);
        supervisor.stop(1, Duration::ZERO);
        supervisor.input(2, Vec::new(), true);
        reject_queued_ops(&mut queued, "synthetic disconnect before dispatch");
        let one = tokio::time::timeout(KILL_WAIT, outcome).await.unwrap();
        let two = tokio::time::timeout(KILL_WAIT, stream.recv())
            .await
            .unwrap()
            .unwrap();
        assert!(
            matches!(one, ExecOutcome::StartFailed(ref reason) if reason.contains("synthetic disconnect before dispatch"))
        );
        assert!(
            matches!(two, Interactive::Ended(ExecOutcome::StartFailed(ref reason)) if reason.contains("synthetic disconnect before dispatch"))
        );
        let later = tokio::time::timeout(
            KILL_WAIT,
            supervisor.exec(3, "true", dirs.cwd(), &authorized),
        )
        .await
        .unwrap();
        assert!(
            matches!(later, ExecOutcome::StartFailed(_)),
            "the closed queue must reject later dispatch too"
        );
    }

    #[tokio::test]
    async fn an_early_supervisor_exit_collects_its_finite_descendant_before_returning() {
        use std::os::unix::fs::PermissionsExt;
        let dirs = Dirs::new();
        let directory = dirs.work.path();
        let program = directory.join("finite-supervisor");
        std::fs::write(&program, format!(
            "#!{}\nconst fs = require('node:fs');
             setTimeout(() => {{ fs.writeFileSync({directory:?} + '/leader-expired', 'deadline'); process.exit(92); }}, 12000);
             const child = require('node:child_process').spawn(process.execPath, ['-e', {}, 'ignore'],
               {{ cwd: {directory:?}, stdio: ['ignore', 'ignore', 'ignore', 'ipc'] }});
             child.once('message', () => process.exit(7));",
            crate::test_support::pinned_node().display(),
            serde_json::to_string(crate::test_support::BOUNDED_CHILD_SCRIPT).unwrap(),
        )).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
        let hub = dirs.hub(program);
        let result = hub.launch_supervisor("early-exit").await;
        let pid: u32 = std::fs::read_to_string(directory.join("ready"))
            .unwrap()
            .parse()
            .unwrap();
        let platform = durio_platform::current();
        let survived = platform.running_process(pid).unwrap().is_some();
        let expired =
            directory.join("expired").exists() || directory.join("leader-expired").exists();
        std::fs::write(directory.join("release"), "release").unwrap();
        tokio::time::timeout(KILL_WAIT, async {
            while platform.running_process(pid).unwrap().is_some() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap();
        assert!(result.as_ref().is_err_and(|e| e.contains("握手前退出")));
        assert!(!expired, "natural fixture expiry is not collection");
        assert!(
            !survived,
            "the pre-handshake supervisor exit must collect its finite descendant before returning"
        );
    }

    #[tokio::test]
    async fn a_supervisor_exit_wait_keeps_the_group_owned_until_collection() {
        let platform = durio_platform::current();
        let mut command = tokio::process::Command::new("/bin/sh");
        command
            .args(["-c", "exit 7"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        platform.own_process_group(&mut command);
        let mut child = command.spawn().unwrap();
        let pid = child.id().unwrap();
        let collection = collect_supervisor(&mut child, pid).await;
        assert_eq!(
            platform.exit_cause(child.wait().await.unwrap()),
            durio_platform::ExitCause::Code(7)
        );
        assert_eq!(
            collection,
            Collected::OnTerminate,
            "the supervisor exit wait must not reap ownership before collection"
        );
    }

    #[tokio::test]
    async fn concurrent_commands_of_one_run_each_get_their_own_result() {
        let dirs = Dirs::new();
        let hub = dirs.checked_hub().await;
        let supervisor = hub.spawn("run-1").await.unwrap();
        let authorized = hub.authorize("run-1", dirs.cwd(), &system_basis()).unwrap();

        let (slow, fast) = (supervisor.next_exec_id(), supervisor.next_exec_id());
        let (slow, fast) = tokio::join!(
            supervisor.exec(slow, "sleep 0.3; echo SLOW", dirs.cwd(), &authorized),
            supervisor.exec(fast, "echo FAST; exit 4", dirs.cwd(), &authorized),
        );

        let result = |outcome| match outcome {
            ExecOutcome::Finished {
                exit,
                output,
                collection,
                process,
            } => (exit, output, collection, process.is_some()),
            other => panic!("expected Finished: {other:?}"),
        };
        let finished = |code, output: &str| {
            let collected = ProcessCollection::Collected { forced: false };
            (
                Some(ExecExit::Code { code }),
                output.to_owned(),
                collected,
                true,
            )
        };
        assert_eq!(result(slow), finished(0, "SLOW\n"));
        assert_eq!(result(fast), finished(4, "FAST\n"));
    }

    #[tokio::test]
    async fn a_supervisor_that_cannot_start_leaves_no_run_directory_behind() {
        let dirs = Dirs::new();
        let hub = dirs.hub(dirs.exec_area.path().join("no-such-supervisor"));
        // 只看拉起失败本身：自检视为已通过。
        *unpoisoned(&hub.isolation) = IsolationCheck::Passed;

        let refused = hub.spawn("run-1").await;

        let Err(reason) = refused else {
            panic!("a missing supervisor cannot start");
        };
        assert!(reason.contains("no-such-supervisor"));
        assert!(!dirs.exec_area.path().join("tmp").join("run-1").exists());
    }

    #[tokio::test]
    async fn abandoning_a_handshake_ends_only_the_owned_finite_supervisor() {
        use std::os::unix::fs::PermissionsExt;
        let dirs = Dirs::new();
        let program = dirs.work.path().join("finite-handshake");
        let started = dirs.work.path().join("started");
        std::fs::write(
            &program,
            format!(
                "#!/bin/sh\necho $$ > '{}'\nexec /bin/sleep 3\n",
                started.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
        let hub = dirs.hub(program);
        let mut launching = Box::pin(hub.launch_supervisor("cancelled-handshake"));
        let pid = loop {
            tokio::select! {
                result = &mut launching => panic!("the finite supervisor should still be waiting for its handshake: {:?}", result.map(|_| ())),
                _ = tokio::time::sleep(Duration::from_millis(10)) => {
                    if let Some(pid) = std::fs::read_to_string(&started)
                        .ok()
                        .and_then(|written| written.trim().parse::<u32>().ok())
                    {
                        break pid;
                    }
                }
            }
        };
        let platform = durio_platform::current();
        let identity = platform.running_process(pid).unwrap().unwrap().identity;
        assert_eq!(identity.pid, pid);
        drop(launching);
        tokio::time::sleep(Duration::from_millis(150)).await;
        let still_running = platform.running_process(pid).unwrap().is_some();
        // 变异时 kill_on_drop 不再生效，也只等这个三秒自然到期的自有 child，不补发信号。
        tokio::time::sleep(Duration::from_secs(3)).await;
        assert!(platform.running_process(pid).unwrap().is_none());
        assert!(
            !still_running,
            "abandoning the handshake must not leave its owned supervisor running"
        );
    }

    #[tokio::test]
    async fn a_command_after_the_supervisor_is_gone_is_reported_as_never_started() {
        let dirs = Dirs::new();
        let hub = dirs.checked_hub().await;
        let supervisor = hub.spawn("run-1").await.unwrap();
        std::process::Command::new("/bin/kill")
            .args(["-9", &supervisor.pid().to_string()])
            .status()
            .unwrap();
        for _ in 0..200 {
            let alive = std::process::Command::new("/bin/kill")
                .args(["-0", &supervisor.pid().to_string()])
                .stderr(Stdio::null())
                .status()
                .unwrap()
                .success();
            if !alive {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }

        let id = supervisor.next_exec_id();
        let authorized = hub.authorize("run-1", dirs.cwd(), &system_basis()).unwrap();
        let outcome = supervisor
            .exec(id, "echo SHOULD_NOT_RUN > ran.txt", dirs.cwd(), &authorized)
            .await;

        assert!(
            matches!(outcome, ExecOutcome::StartFailed(_)),
            "the command was never handed over: {outcome:?}"
        );
        assert!(!dirs.work.path().join("ran.txt").exists());
    }

    #[tokio::test]
    async fn a_command_is_authorized_for_its_workspace_and_the_registered_toolchain_only() {
        let dirs = Dirs::new();
        let hub = dirs.hub(supervisor_program());
        prepare_run_dirs(dirs.exec_area.path(), "run-1").unwrap();
        let basis = ExecutionBasis {
            path: vec!["/opt/tools/bin".into(), "/usr/bin".into(), "/bin".into()],
            read_only: vec!["/opt/tools".into()],
            writable: vec!["/private/tmp/pnpm-store-operation-locks-501".into()],
            mach_services: vec!["com.apple.trustd.agent".into()],
            env: vec![("COREPACK_HOME".into(), "/x/corepack".into())],
        };

        let Authorized { mut env, grant } = hub.authorize("run-1", dirs.cwd(), &basis).unwrap();

        let exec = dirs.exec_area.path();
        let home = exec.join("home").display().to_string();
        let tmp = exec.join("tmp/run-1");
        let config = env
            .remove(
                env.iter()
                    .position(|(key, _)| key == "GIT_CONFIG_GLOBAL")
                    .unwrap(),
            )
            .1;
        assert!(Path::new(&config).starts_with(&tmp));
        assert!(Path::new(&config).is_file());
        assert_eq!(
            env,
            [
                ("HOME", home.clone()),
                ("ZDOTDIR", home.clone()),
                ("XDG_CONFIG_HOME", format!("{home}/.config")),
                ("XDG_CACHE_HOME", format!("{home}/.cache")),
                ("XDG_DATA_HOME", format!("{home}/.local/share")),
                ("XDG_STATE_HOME", format!("{home}/.local/state")),
                ("TMPDIR", format!("{}/", tmp.display())),
                ("PATH", "/opt/tools/bin:/usr/bin:/bin".to_owned()),
                ("COREPACK_HOME", "/x/corepack".to_owned()),
                ("GIT_CONFIG_NOSYSTEM", "1".to_owned()),
            ]
            .map(|(k, v)| (k.to_owned(), v))
        );
        let account_home = dirs.data.path().join("synthetic-account-home");
        assert_eq!(
            grant,
            ExecutionGrant {
                read_write: vec![
                    real(dirs.work.path()),
                    real(&exec.join("home")),
                    real(&tmp),
                    "/private/tmp/pnpm-store-operation-locks-501".into(),
                ],
                read_only: vec!["/opt/tools".into()],
                home: real(&account_home),
                denied: vec![
                    real(dirs.data.path()),
                    account_home.join("Library/Keychains").display().to_string(),
                ],
                mach_services: vec!["com.apple.trustd.agent".into()],
                listen: vec![],
            }
        );
    }

    #[tokio::test]
    async fn no_run_gets_a_supervisor_before_the_self_check_has_passed() {
        let dirs = Dirs::new();
        let hub = dirs.hub(supervisor_program());
        assert_eq!(hub.isolation(), IsolationCheck::Pending);

        let refused = hub.spawn("run-1").await;

        let Err(reason) = refused.map(|_| ()) else {
            panic!("nothing runs before the self-check");
        };
        assert!(reason.contains("隔离自检"), "{reason}");
        assert!(!dirs.exec_area.path().join("tmp").join("run-1").exists());
    }

    #[tokio::test]
    async fn the_self_check_passes_through_the_real_boundary_and_leaves_nothing_behind() {
        let dirs = Dirs::new();
        let hub = probe::isolated_hub(&dirs);

        let observed = probe::capture(async {
            let checked = hub.self_check().await;
            let isolation = hub.isolation();
            let spawned = hub.spawn("run-1").await.map(drop);
            (checked, isolation, spawned)
        })
        .await;
        let (checked, isolation, spawned) = probe::finish(hub, &dirs, observed).await;

        assert_eq!(checked, IsolationCheck::Passed);
        assert_eq!(isolation, IsolationCheck::Passed);
        assert!(spawned.is_ok(), "{spawned:?}");
        assert!(!dirs.data.path().join("self-check").exists());
        assert!(!dirs.exec_area.path().join("self-check").exists());
    }

    #[tokio::test]
    async fn a_self_check_that_cannot_enter_the_boundary_fails_and_refuses_every_run() {
        let dirs = Dirs::new();
        let hub = dirs.hub(nested_supervisor(dirs.data.path()));

        let checked = hub.self_check().await;

        let IsolationCheck::Failed { detail } = &checked else {
            panic!("a boundary that cannot be entered fails the self-check: {checked:?}");
        };
        assert!(detail.contains("无法进入执行边界"), "{detail}");
        assert_eq!(hub.isolation(), checked);
        let Err(reason) = hub.spawn("run-1").await.map(|_| ()) else {
            panic!("no run gets a supervisor after a failed self-check");
        };
        assert!(reason.contains("隔离自检未通过"), "{reason}");
        assert!(reason.contains("无法进入执行边界"), "{reason}");
    }

    /// 对照的判定：阳性须既读到 canary 又写出文件；阴性须非零退出且输出里没有 canary，缺一不算。
    #[test]
    fn each_probe_needs_every_part_of_its_expected_outcome() {
        let dirs = Dirs::new();
        let check = SelfCheck {
            id: "self-check-x".into(),
            workspace: dirs.work.path().to_path_buf(),
            forbidden: dirs.data.path().to_path_buf(),
        };
        let finished = |code, output: &str| ExecOutcome::Finished {
            exit: Some(ExecExit::Code { code }),
            output: output.into(),
            collection: ProcessCollection::Collected { forced: false },
            process: None,
        };
        let canary = format!("{CANARY_TEXT}\n");

        let read_only = check.allowed(finished(0, &canary));
        std::fs::write(dirs.work.path().join("written.txt"), "written\n").unwrap();
        let wrote_without_reading = check.allowed(finished(0, ""));
        let both = check.allowed(finished(0, &canary));

        assert!(read_only.is_err() && wrote_without_reading.is_err());
        assert_eq!(both, Ok(()));
        assert!(
            refused("x", finished(1, &canary)).is_err(),
            "the canary leaked"
        );
        assert!(refused("x", finished(0, "")).is_err(), "it was not refused");
        let mut unknown_exit = finished(1, "Operation not permitted");
        if let ExecOutcome::Finished { exit, .. } = &mut unknown_exit {
            *exit = None;
        }
        assert!(
            refused("x", unknown_exit).is_err(),
            "a missing command exit cannot prove the negative isolation check"
        );
        let mut signalled = finished(1, "Operation not permitted");
        if let ExecOutcome::Finished { exit, .. } = &mut signalled {
            *exit = Some(ExecExit::Signal { signal: 9 });
        }
        assert_eq!(
            refused("x", signalled),
            Ok(()),
            "an observed signal keeps its existing non-success semantics"
        );
        assert_eq!(refused("x", finished(1, "Operation not permitted")), Ok(()));
    }

    #[tokio::test]
    async fn a_self_check_without_a_supervisor_fails_with_the_reason() {
        let dirs = Dirs::new();
        let hub = dirs.hub(dirs.exec_area.path().join("no-such-supervisor"));

        let checked = hub.self_check().await;

        let IsolationCheck::Failed { detail } = checked else {
            panic!("no supervisor, no boundary");
        };
        assert!(detail.contains("no-such-supervisor"), "{detail}");
    }

    /// 本机实测（票 55 交接自票 54）：按与产品相同的发现与核对取得本机 Homebrew 工具链的执行依据（只读、不登记到
    /// 真实数据区），经真实监督器在 Seatbelt 内运行登记的工具、CLT 的 git、`fs.watch`（FSEvents 例外）、
    /// 系统 DNS 与 HTTPS（mDNSResponder 与 trustd 例外）、pnpm 锁目录；同时确认 `/private/tmp` 的其余部分被拒。
    /// 会运行本机工具链并访问公网 registry 的 ping 端点，所以默认忽略，手动执行并保存输出。
    #[tokio::test]
    #[ignore = "运行本机 Homebrew 工具链并访问 registry.npmjs.org/-/ping；手动执行"]
    async fn the_registered_homebrew_toolchain_runs_inside_the_boundary() {
        use crate::store::CoreStore;
        use crate::toolchain::{Locations, Toolchain};
        let dirs = Dirs::new();
        let hub = dirs.checked_hub().await;
        let store_area = tempfile::tempdir().unwrap();
        let area = Arc::new(AppDataArea::acquire(store_area.path()).unwrap());
        let store = Arc::new(Mutex::new(CoreStore::open(area.clone()).unwrap().0));
        let home = durio_platform::current().user_home().unwrap();
        let mut locations = Locations::system(
            home,
            area.root(),
            PathBuf::from("/nonexistent/bundled/node"),
            substitute_home(dirs.exec_area.path()),
        );
        locations.login_shell.program = Err("只用已知安装根".into());
        let toolchain = Toolchain::new(store, locations);
        let found = toolchain.discover().await;
        let pick: Vec<_> = found
            .candidates
            .iter()
            .filter(|c| c.command.starts_with("/opt/homebrew/bin/"))
            .cloned()
            .collect();
        toolchain.register(&pick);
        let view = toolchain.view().unwrap();
        let basis = view
            .execution
            .expect("本机 Homebrew 的 node／npm／pnpm 已登记且一致");
        eprintln!("basis = {basis:#?}");
        let supervisor = hub.spawn("run-1").await.unwrap();
        let authorized = hub.authorize("run-1", dirs.cwd(), &basis).unwrap();
        let uid = durio_platform::current().user_id();
        let script = format!(
            r#"node --version; npm --version
git --version && git init -q && git status --short && echo GIT_OK
node -e "const fs=require('fs');const w=fs.watch('.',e=>{{console.log('WATCH',e);w.close();process.exit(0)}});setTimeout(()=>fs.writeFileSync('w.txt','x'),200);setTimeout(()=>{{console.log('WATCH_TIMEOUT');process.exit(1)}},5000)"
node -e "require('dns').lookup('registry.npmjs.org',(e,a)=>console.log('DNS',e?e.code:'ok'))"
for i in 1 2 3; do node -e "require('https').get('https://registry.npmjs.org/-/ping',r=>{{console.log('NODE_HTTPS',r.statusCode);r.resume()}}).on('error',e=>console.log('NODE_HTTPS_ERR',e.code))"; done
node -e "require('net').connect(443,'registry.npmjs.org').on('connect',function(){{console.log('TCP ok',this.remoteAddress);this.end()}}).on('error',e=>console.log('TCP',e.code))"
curl -sS -o /dev/null -w 'CURL_HTTPS %{{http_code}}
' https://registry.npmjs.org/-/ping
mkdir -p /private/tmp/pnpm-store-operation-locks-{uid}/durio-probe && echo PNPM_LOCKS_OK && rmdir /private/tmp/pnpm-store-operation-locks-{uid}/durio-probe
touch /private/tmp/durio-probe-elsewhere || echo TMP_REFUSED
echo DONE"#
        );

        let exec_id = supervisor.next_exec_id();
        let outcome = supervisor
            .exec(exec_id, &script, dirs.cwd(), &authorized)
            .await;

        eprintln!("{outcome:#?}");
        let ExecOutcome::Finished { output, .. } = outcome else {
            panic!("the probe ran");
        };
        for seen in [
            "GIT_OK",
            "WATCH",
            "DNS ok",
            "NODE_HTTPS 200",
            "CURL_HTTPS 200",
            "PNPM_LOCKS_OK",
            "TMP_REFUSED",
            "DONE",
        ] {
            assert!(output.contains(seen), "{seen} missing: {output}");
        }
        assert!(!output.contains("WATCH_TIMEOUT"), "{output}");
    }
}
