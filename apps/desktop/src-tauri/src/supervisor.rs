//! 宿主拉起并管理每 Run 一个的执行监督器（票 21 星形拓扑、票 25；P0 不带 Seatbelt）。
//!
//! 宿主在应用数据区 `run/supervisor.sock` 监听；每次拉起铸造一次性 token，监督器连接后以 Hello 出示
//! Run 身份与 token，核对一致才回 Welcome。stdio 只作日志（`logs/supervisor.log`）。
//!
//! 命令的环境由这里显式构造（[`execution_env`]）：HOME 与 TMPDIR 指向执行侧数据区、固定的系统 PATH；
//! 监督器本身只拿到控制通道参数，不接收上游凭证或中继 token。监督器不可用或断开时如实报告，
//! 不退回其他执行方式。[`Supervisor`] 丢弃或 [`Supervisor::close`] 时关闭控制通道并收束其进程组。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use durio_platform::Platform;
use durio_protocol::supervisor::{
    ENV_SUPERVISOR_RUN, ENV_SUPERVISOR_SOCKET, ENV_SUPERVISOR_TOKEN, ExecExit, SupervisorCommand,
    SupervisorFrame,
};
use durio_protocol::{PROTOCOL_VERSION, frame_line};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{mpsc, oneshot};

use crate::data_area::AppDataArea;
use crate::gateway::{mint_token, terminate, write_log};
use crate::shared::{constant_time_eq, unpoisoned};

/// P0 项目命令的 PATH：只有系统路径（工具链资源登记是 P1／P2 的事，票 21、票 25）。
pub const EXEC_PATH: &str = "/usr/bin:/bin:/usr/sbin:/sbin";
/// 监督器连接并完成握手的时限。
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_HELLO_BYTES: u64 = 64 * 1024;
const CHANNEL_ENDED: &str = "执行监督器控制通道已结束";
const RUN_ENDED: &str = "Run 已结束，执行监督器已收束";
/// 控制通道关闭后等待监督器自行终止命令并退出的时限。
const SELF_EXIT_GRACE: Duration = Duration::from_secs(3);

#[derive(Clone)]
pub struct SupervisorLaunch {
    /// 监督器可执行文件；开发模式是同一 Cargo 目标目录下的 debug 构建。
    pub program: PathBuf,
    /// 执行侧数据区：替代 home 与每 Run 临时目录，与应用数据区和 Workspace 分离（票 25）。
    pub exec_area: PathBuf,
}

impl SupervisorLaunch {
    /// 开发拓扑（票 21：监督器 debug 构建）：与宿主可执行文件同在 Cargo 目标目录下。
    pub fn development(exec_area: PathBuf) -> Self {
        let exe = std::env::current_exe().expect("宿主可执行文件路径可读");
        Self {
            program: exe.with_file_name("durio-supervisor"),
            exec_area,
        }
    }
}

/// 一次命令的结局。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecOutcome {
    Finished {
        exit: ExecExit,
        output: String,
    },
    /// 命令未能启动。
    StartFailed(String),
    /// 命令已交出，但控制通道在结果到达前结束：结果未知。
    Lost(String),
}

/// 等待监督器握手的 Run：一次性 token 与交出连接的通道。
struct Pending {
    token: String,
    connection: oneshot::Sender<UnixStream>,
}

pub struct SupervisorHub {
    area: Arc<AppDataArea>,
    launch: SupervisorLaunch,
    socket_path: PathBuf,
    pending: Arc<Mutex<HashMap<String, Pending>>>,
    accept: tokio::task::JoinHandle<()>,
}

impl Drop for SupervisorHub {
    fn drop(&mut self) {
        self.close();
    }
}

impl SupervisorHub {
    /// 在应用数据区 `run/` 下监听监督器的控制 socket。
    pub fn start(area: Arc<AppDataArea>, launch: SupervisorLaunch) -> std::io::Result<Self> {
        let platform = durio_platform::current();
        let run_dir = area.run_dir();
        platform.create_private_dir(&run_dir)?;
        let socket_path = run_dir.join("supervisor.sock");
        match std::fs::remove_file(&socket_path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        let listener = UnixListener::bind(&socket_path)?;
        let pending: Arc<Mutex<HashMap<String, Pending>>> = Arc::default();
        let accept = tokio::spawn(accept_loop(listener, pending.clone()));
        Ok(Self {
            area,
            launch,
            socket_path,
            pending,
            accept,
        })
    }

    /// 不再接受监督器连接并移除 socket 文件（应用退出时；已连接的监督器不受影响）。
    pub fn close(&self) {
        self.accept.abort();
        let _ = std::fs::remove_file(&self.socket_path);
    }

    /// 为 Run 拉起执行监督器并等它完成握手。失败时返回原因（监督器不可用）。
    pub async fn spawn(&self, run_id: &str) -> Result<Supervisor, String> {
        let program = &self.launch.program;
        let token = mint_token();
        let (tx, rx) = oneshot::channel();
        unpoisoned(&self.pending).insert(
            run_id.to_owned(),
            Pending {
                token: token.clone(),
                connection: tx,
            },
        );
        let platform = durio_platform::current();
        // 监督器不继承宿主环境：宿主环境里可能有模型凭证（票 25 凭证流向）。
        let mut command = tokio::process::Command::new(program);
        command
            .env_clear()
            .env(ENV_SUPERVISOR_SOCKET, &self.socket_path)
            .env(ENV_SUPERVISOR_TOKEN, &token)
            .env(ENV_SUPERVISOR_RUN, run_id)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        platform.own_process_group(&mut command);
        let spawned = command.spawn();
        let mut child = match spawned {
            Ok(child) => child,
            Err(e) => {
                unpoisoned(&self.pending).remove(run_id);
                return Err(format!("无法启动执行监督器 {}：{e}", program.display()));
            }
        };
        let pid = child.id().expect("刚拉起的子进程有 pid");
        write_log(
            child.stdout.take().expect("stdout 已设为 piped"),
            child.stderr.take().expect("stderr 已设为 piped"),
            pid,
            self.area.supervisor_log(),
            token,
        );
        let handshake = tokio::time::timeout(HANDSHAKE_TIMEOUT, rx);
        let connection = tokio::select! {
            result = handshake => match result {
                Ok(Ok(connection)) => Ok(connection),
                Ok(Err(_)) => Err("执行监督器握手被拒绝".to_owned()),
                Err(_) => Err(format!("执行监督器 {}s 内未完成握手", HANDSHAKE_TIMEOUT.as_secs())),
            },
            exit = child.wait() => Err(format!("执行监督器在握手前退出（{exit:?}）")),
        };
        unpoisoned(&self.pending).remove(run_id);
        // 监督器连上之后才建本 Run 的临时目录：启动失败不留下目录。
        let ready = connection.and_then(|connection| {
            execution_env(&self.launch.exec_area, run_id)
                .map(|env| (connection, env))
                .map_err(|e| format!("无法准备执行侧数据区：{e}"))
        });
        match ready {
            Ok((connection, env)) => {
                let tmp = run_tmp(&self.launch.exec_area, run_id);
                Ok(Supervisor::serve(connection, child, pid, env, tmp))
            }
            Err(detail) => {
                terminate(&platform, &mut child, pid).await;
                Err(detail)
            }
        }
    }
}

/// 本 Run 的临时目录（执行侧数据区 `tmp/<run>`）；Run 结束、监督器收束后删除。
fn run_tmp(exec_area: &Path, run_id: &str) -> PathBuf {
    exec_area.join("tmp").join(run_id)
}

/// 执行侧数据区里的替代 home（全 durio 共享）。
pub fn substitute_home(exec_area: &Path) -> PathBuf {
    exec_area.join("home")
}

/// 项目命令的环境（票 25 HOME 替换）：HOME 与 XDG 目录在执行侧数据区的替代 home（全 durio 共享），
/// TMPDIR 为本 Run 的临时目录，PATH 为固定的系统路径。不含宿主、Gateway 或监督器自身的任何变量。
pub fn execution_env(exec_area: &Path, run_id: &str) -> std::io::Result<Vec<(String, String)>> {
    let platform = durio_platform::current();
    let home = substitute_home(exec_area);
    let tmp = run_tmp(exec_area, run_id);
    platform.create_private_dir(&home)?;
    platform.create_private_dir(&tmp)?;
    let under_home = |sub: &str| home.join(sub).to_string_lossy().into_owned();
    Ok(vec![
        ("HOME".into(), home.to_string_lossy().into_owned()),
        ("XDG_CONFIG_HOME".into(), under_home(".config")),
        ("XDG_CACHE_HOME".into(), under_home(".cache")),
        ("XDG_DATA_HOME".into(), under_home(".local/share")),
        ("XDG_STATE_HOME".into(), under_home(".local/state")),
        ("TMPDIR".into(), format!("{}/", tmp.to_string_lossy())),
        ("PATH".into(), EXEC_PATH.into()),
    ])
}

async fn accept_loop(listener: UnixListener, pending: Arc<Mutex<HashMap<String, Pending>>>) {
    while let Ok((stream, _)) = listener.accept().await {
        tokio::spawn(handshake(stream, pending.clone()));
    }
}

/// 读首帧，核对协议版本、Run 身份与一次性 token；通过则回 Welcome 并把连接交给等待中的拉起者。
async fn handshake(stream: UnixStream, pending: Arc<Mutex<HashMap<String, Pending>>>) {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    if (&mut reader)
        .take(MAX_HELLO_BYTES)
        .read_line(&mut line)
        .await
        .is_err()
    {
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
    env: &[(String, String)],
    waiting: &mut HashMap<u64, oneshot::Sender<ExecOutcome>>,
) -> std::io::Result<()> {
    let (exec_id, command, cwd, reply) = match op {
        Op::Kill { exec_id } => return send(write, &SupervisorCommand::Kill { exec_id }).await,
        Op::Exec {
            exec_id,
            command,
            cwd,
            reply,
        } => (exec_id, command, cwd, reply),
    };
    let frame = SupervisorCommand::Exec {
        exec_id,
        command,
        cwd,
        env: env.to_vec(),
    };
    match send(write, &frame).await {
        Ok(()) => {
            waiting.insert(exec_id, reply);
            Ok(())
        }
        Err(e) => {
            let _ = reply.send(ExecOutcome::StartFailed(format!("{CHANNEL_ENDED}：{e}")));
            Err(e)
        }
    }
}

enum Op {
    Exec {
        exec_id: u64,
        command: String,
        cwd: String,
        reply: oneshot::Sender<ExecOutcome>,
    },
    Kill {
        exec_id: u64,
    },
}

/// 一个 Run 的执行监督器。丢弃或 [`Supervisor::close`] 后控制通道关闭，未完成的命令结局为 Lost。
pub struct Supervisor {
    pid: u32,
    next_exec: AtomicU64,
    ops: mpsc::UnboundedSender<Op>,
    close: Mutex<Option<oneshot::Sender<()>>>,
}

impl Supervisor {
    fn serve(
        connection: UnixStream,
        child: tokio::process::Child,
        pid: u32,
        env: Vec<(String, String)>,
        tmp: PathBuf,
    ) -> Self {
        let (ops, rx) = mpsc::unbounded_channel();
        let (close, closed) = oneshot::channel();
        let channel = Channel {
            connection,
            child,
            pid,
            env,
            tmp,
        };
        tokio::spawn(run_channel(channel, rx, closed));
        Self {
            pid,
            next_exec: AtomicU64::new(1),
            ops,
            close: Mutex::new(Some(close)),
        }
    }

    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// 为下一条命令分配标识；以它执行与终止。
    pub fn next_exec_id(&self) -> u64 {
        self.next_exec.fetch_add(1, Ordering::Relaxed)
    }

    /// 在 `cwd` 执行一条命令。调用时即排入控制通道（之后的 [`Supervisor::kill`] 排在它后面）；
    /// 返回的 future 等到命令结束或控制通道结束。
    pub fn exec(
        &self,
        exec_id: u64,
        command: &str,
        cwd: &str,
    ) -> impl Future<Output = ExecOutcome> + use<> {
        let (reply, outcome) = oneshot::channel();
        let op = Op::Exec {
            exec_id,
            command: command.to_owned(),
            cwd: cwd.to_owned(),
            reply,
        };
        let queued = self.ops.send(op).is_ok();
        async move {
            if !queued {
                return ExecOutcome::StartFailed(CHANNEL_ENDED.into());
            }
            // 通道任务对每条交出的命令都会回复；回复端被丢弃只可能是任务异常结束，结果按未知处理。
            outcome
                .await
                .unwrap_or_else(|_| ExecOutcome::Lost(CHANNEL_ENDED.into()))
        }
    }

    /// 终止该命令的整个进程组。
    pub fn kill(&self, exec_id: u64) {
        let _ = self.ops.send(Op::Kill { exec_id });
    }

    /// 关闭控制通道：监督器终止仍在运行的命令后退出，宿主随后收束其进程组。
    pub fn close(&self) {
        if let Some(close) = unpoisoned(&self.close).take() {
            let _ = close.send(());
        }
    }
}

impl Drop for Supervisor {
    fn drop(&mut self) {
        self.close();
    }
}

/// 一个监督器进程及其控制连接、命令环境与本 Run 的临时目录。
struct Channel {
    connection: UnixStream,
    child: tokio::process::Child,
    pid: u32,
    env: Vec<(String, String)>,
    tmp: PathBuf,
}

/// 一个监督器的控制通道：转发命令、按 `exec_id` 交付结果；结束时未完成的命令记为 Lost，
/// 收束进程组后删除本 Run 的临时目录。
async fn run_channel(
    channel: Channel,
    mut ops: mpsc::UnboundedReceiver<Op>,
    mut closed: oneshot::Receiver<()>,
) {
    let Channel {
        connection,
        mut child,
        pid,
        env,
        tmp,
    } = channel;
    let (read, mut write) = connection.into_split();
    let mut lines = BufReader::new(read).lines();
    let mut waiting: HashMap<u64, oneshot::Sender<ExecOutcome>> = HashMap::new();
    let ended = loop {
        tokio::select! {
            op = ops.recv() => {
                let Some(op) = op else { break RUN_ENDED.to_owned() };
                if let Err(e) = forward(op, &mut write, &env, &mut waiting).await {
                    break format!("向执行监督器写入失败：{e}");
                }
            }
            line = lines.next_line() => {
                let Ok(Some(line)) = line else { break "执行监督器控制通道已关闭".to_owned() };
                let (exec_id, outcome) = match serde_json::from_str(&line) {
                    Ok(SupervisorFrame::Finished { exec_id, exit, output }) => (exec_id, ExecOutcome::Finished { exit, output }),
                    Ok(SupervisorFrame::StartFailed { exec_id, detail }) => (exec_id, ExecOutcome::StartFailed(detail)),
                    _ => break "执行监督器发来不合协议的帧".to_owned(),
                };
                if let Some(reply) = waiting.remove(&exec_id) {
                    let _ = reply.send(outcome);
                }
            }
            _ = &mut closed => break RUN_ENDED.to_owned(),
        }
    };
    // 已交给监督器的命令结果未知；还在队列里的命令没有交出，记为未启动。
    for (_, reply) in waiting.drain() {
        let _ = reply.send(ExecOutcome::Lost(format!("{ended}；命令结果未知")));
    }
    ops.close();
    while let Ok(op) = ops.try_recv() {
        if let Op::Exec { reply, .. } = op {
            let _ = reply.send(ExecOutcome::StartFailed(format!(
                "{ended}；命令未交给执行监督器"
            )));
        }
    }
    // 关闭控制通道：监督器读到 EOF 后先终止仍在运行的命令再退出。先等它自己退出，
    // 到期仍在才收束其进程组——过早发信号会让它来不及终止命令。
    drop((lines, write));
    let _ = tokio::time::timeout(SELF_EXIT_GRACE, child.wait()).await;
    let collected = terminate(&durio_platform::current(), &mut child, pid).await;
    eprintln!("[durio] 执行监督器进程组 {pid} 收束（{ended}）：{collected:?}");
    if let Err(e) = std::fs::remove_dir_all(&tmp) {
        eprintln!("[durio] 无法删除 Run 临时目录 {}：{e}", tmp.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::supervisor_program;

    #[tokio::test]
    async fn concurrent_commands_of_one_run_each_get_their_own_result() {
        let data = tempfile::tempdir().unwrap();
        let exec_area = tempfile::tempdir().unwrap();
        let work = tempfile::tempdir().unwrap();
        let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
        let launch = SupervisorLaunch {
            program: supervisor_program(),
            exec_area: exec_area.path().to_path_buf(),
        };
        let hub = SupervisorHub::start(area, launch).unwrap();
        let supervisor = hub.spawn("run-1").await.unwrap();
        let cwd = work.path().to_str().unwrap();

        let (slow, fast) = (supervisor.next_exec_id(), supervisor.next_exec_id());
        let (slow, fast) = tokio::join!(
            supervisor.exec(slow, "sleep 0.3; echo SLOW", cwd),
            supervisor.exec(fast, "echo FAST; exit 4", cwd),
        );

        let finished = |code, output: &str| ExecOutcome::Finished {
            exit: ExecExit::Code { code },
            output: output.into(),
        };
        assert_eq!(slow, finished(0, "SLOW\n"));
        assert_eq!(fast, finished(4, "FAST\n"));
    }

    #[tokio::test]
    async fn a_supervisor_that_cannot_start_leaves_no_run_directory_behind() {
        let data = tempfile::tempdir().unwrap();
        let exec_area = tempfile::tempdir().unwrap();
        let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
        let launch = SupervisorLaunch {
            program: exec_area.path().join("no-such-supervisor"),
            exec_area: exec_area.path().to_path_buf(),
        };
        let hub = SupervisorHub::start(area, launch).unwrap();

        let refused = hub.spawn("run-1").await;

        let Err(reason) = refused else {
            panic!("a missing supervisor cannot start");
        };
        assert!(reason.contains("no-such-supervisor"));
        assert!(!exec_area.path().join("tmp").join("run-1").exists());
    }

    #[tokio::test]
    async fn a_command_after_the_supervisor_is_gone_is_reported_as_never_started() {
        let data = tempfile::tempdir().unwrap();
        let exec_area = tempfile::tempdir().unwrap();
        let work = tempfile::tempdir().unwrap();
        let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
        let launch = SupervisorLaunch {
            program: supervisor_program(),
            exec_area: exec_area.path().to_path_buf(),
        };
        let hub = SupervisorHub::start(area, launch).unwrap();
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
        let outcome = supervisor
            .exec(
                id,
                "echo SHOULD_NOT_RUN > ran.txt",
                work.path().to_str().unwrap(),
            )
            .await;

        assert!(
            matches!(outcome, ExecOutcome::StartFailed(_)),
            "the command was never handed over: {outcome:?}"
        );
        assert!(!work.path().join("ran.txt").exists());
    }
}
