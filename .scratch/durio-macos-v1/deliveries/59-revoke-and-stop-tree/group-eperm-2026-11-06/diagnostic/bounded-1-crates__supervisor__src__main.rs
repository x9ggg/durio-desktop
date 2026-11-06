//! 执行监督器（票 21、票 25；P0 只做 shell 往返与普通资源收束）。
//!
//! 每 Run 一个，由宿主拉起：经环境变量取得控制 socket、一次性 token 与 Run 身份，连接后握手，
//! 之后按宿主的命令执行 `/bin/bash -c`。每条命令只经 `/usr/bin/sandbox-exec` 在宿主授权编译成的 Seatbelt profile
//! 内启动（[`durio_supervisor::seatbelt`]，票 55）；进不了边界的命令记为未启动，没有不带边界的退路。
//! 命令的环境只有宿主给出的那一份（不继承本进程环境，所以控制 token 不会下传）；stdout 与 stderr 合并到
//! 同一管道，按写出顺序回报。本进程的 stdout／stderr 只作日志，不承载控制协议。
//!
//! 资源收束（票 59）：命令的进程组是声明的收束范围。命令进程启动即回报组长与启动时刻；收到 Stop 时先请整组
//! 协作退出，宽限期满仍有运行中的成员再反复强制终止（尚未启动的不再启动）；命令自行结束后，组里残留的成员
//! 一并强制终止；控制通道结束（宿主退出或收束本 Run）时强制终止所有仍在运行的命令后退出。组长退出后先不回收，
//! 直到组里已没有运行中的成员（或到期）：期间组号不会被复用，信号不会落到无关进程上。结果分开回报组长的实际退出
//! 与收束结果，组长退出不当作整组已收束。
//! 交互进程（票 64，[`interactive`]）：同一授权、边界与收束，输入、尺寸与输出持续交换；只有它能用监督器为它开的
//! 伪终端。不做后台作业或进程树崩溃恢复：一次性命令的 profile 不授予伪终端，`setsid` 脱离进程组的进程不在收束范围内。

mod interactive;

use std::collections::HashMap;
use std::io::Read;
use std::process::ExitCode;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use durio_platform::{
    ExitCause, GroupStop, Leader, Platform, StopPlan, confirm_owned_group, stop_group,
};
use durio_protocol::supervisor::{
    ENV_SUPERVISOR_RUN, ENV_SUPERVISOR_SOCKET, ENV_SUPERVISOR_TOKEN, ExecExit, ExecutionGrant,
    ProcessCollection, SupervisorCommand, SupervisorFrame,
};
use durio_protocol::{PROTOCOL_VERSION, frame_line};
use durio_supervisor::{collection_of, seatbelt};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::net::UnixStream;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::{mpsc, oneshot};

/// 强制终止后等组里没有运行中成员的上限；到期仍有即回报未能确认收束。
const KILL_WAIT: Duration = Duration::from_secs(2);
/// 收束未能确认时，再等输出管道关闭的上限：仍有成员持有写端时只回报已读到的输出。
const OUTPUT_DRAIN: Duration = Duration::from_millis(200);

/// 已收到的命令，按 `exec_id`：收到 Exec 即登记，命令进程组启动后记下交付停止请求的通道。
#[derive(Clone, Default)]
struct Running(Arc<Mutex<HashMap<u64, Slot>>>);

enum Slot {
    /// 已收到、尚未启动；`killed`：启动前已收到停止，不再启动。
    Accepted { killed: bool },
    /// 已启动；停止请求（宽限期）交给执行它的任务，只交一次。
    Started(Option<oneshot::Sender<Duration>>),
}

impl Running {
    fn lock(&self) -> MutexGuard<'_, HashMap<u64, Slot>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn accept(&self, exec_id: u64) {
        self.lock()
            .insert(exec_id, Slot::Accepted { killed: false });
    }

    /// 启动已收到的命令；启动前已收到停止时不启动。判定与登记在同一临界区内，停止不会落空。
    /// 返回子进程与交付停止请求的接收端。
    fn start(
        &self,
        exec_id: u64,
        spawn: impl FnOnce() -> Result<tokio::process::Child, String>,
    ) -> Result<(tokio::process::Child, oneshot::Receiver<Duration>), String> {
        let mut running = self.lock();
        if let Some(Slot::Accepted { killed: true }) = running.get(&exec_id) {
            return Err("启动前已收到终止请求，命令未启动".into());
        }
        let child = spawn()?;
        let (stop, stopped) = oneshot::channel();
        running.insert(exec_id, Slot::Started(Some(stop)));
        Ok((child, stopped))
    }

    fn stop(&self, exec_id: u64, grace: Duration) {
        if let Some(slot) = self.lock().get_mut(&exec_id) {
            stop(slot, grace);
        }
    }

    /// 控制通道结束：全部强制终止。
    fn stop_all(&self) {
        self.lock()
            .values_mut()
            .for_each(|slot| stop(slot, Duration::ZERO));
    }
}

/// 已启动的命令把停止请求交给执行它的任务；尚未启动的不再启动。
fn stop(slot: &mut Slot, grace: Duration) {
    match slot {
        Slot::Accepted { killed } => *killed = true,
        Slot::Started(stop) => {
            if let Some(stop) = stop.take() {
                let _ = stop.send(grace);
            }
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let var = |name| std::env::var(name).ok();
    let (Some(socket), Some(token), Some(run_id)) = (
        var(ENV_SUPERVISOR_SOCKET),
        var(ENV_SUPERVISOR_TOKEN),
        var(ENV_SUPERVISOR_RUN),
    ) else {
        eprintln!("[supervisor] 缺少控制通道环境变量");
        return ExitCode::from(2);
    };
    let (lines, write) = match connect(&socket, token, &run_id).await {
        Ok(channel) => channel,
        Err(detail) => {
            eprintln!("[supervisor] Run {run_id}：{detail}");
            return ExitCode::from(3);
        }
    };
    let ended = serve(lines, write).await;
    eprintln!("[supervisor] Run {run_id} 控制通道结束（{ended}），已终止仍在运行的命令");
    ExitCode::SUCCESS
}

type Commands = Lines<BufReader<OwnedReadHalf>>;

/// 连接宿主并握手；被拒绝或握手未完成时返回原因。
async fn connect(
    socket: &str,
    token: String,
    run_id: &str,
) -> Result<(Commands, OwnedWriteHalf), String> {
    let stream = UnixStream::connect(socket)
        .await
        .map_err(|e| format!("无法连接控制通道：{e}"))?;
    let (read, mut write) = stream.into_split();
    let mut lines = BufReader::new(read).lines();
    let hello = SupervisorFrame::Hello {
        protocol_version: PROTOCOL_VERSION,
        run_id: run_id.to_owned(),
        token,
    };
    write_frame(&mut write, &hello)
        .await
        .map_err(|e| format!("无法发送 Hello：{e}"))?;
    match next_command(&mut lines).await {
        Ok(SupervisorCommand::Welcome) => Ok((lines, write)),
        Ok(SupervisorCommand::Rejected { detail }) => Err(format!("宿主拒绝握手：{detail}")),
        Ok(_) => Err("握手阶段收到了其他命令".into()),
        Err(detail) => Err(detail),
    }
}

/// 握手后的命令循环；返回控制通道结束的原因。返回前终止所有仍在运行的命令。
async fn serve(mut lines: Commands, mut write: OwnedWriteHalf) -> String {
    let running = Running::default();
    let (frames, mut outgoing) = mpsc::unbounded_channel::<SupervisorFrame>();
    let writer = tokio::spawn(async move {
        while let Some(frame) = outgoing.recv().await {
            if write_frame(&mut write, &frame).await.is_err() {
                return;
            }
        }
    });
    let mut commands = tokio::task::JoinSet::new();
    let mut interactive = interactive::Interactives::default();
    let ended = loop {
        match next_command(&mut lines).await {
            Ok(SupervisorCommand::Exec {
                exec_id,
                command,
                cwd,
                env,
                grant,
            }) => {
                // 收到即登记：紧随其后的 Kill 在命令启动前也能生效。
                running.accept(exec_id);
                let exec = Exec {
                    exec_id,
                    command,
                    cwd,
                    env,
                    grant,
                };
                commands.spawn(exec.run(running.clone(), frames.clone()));
            }
            Ok(SupervisorCommand::Stop { exec_id, grace_ms }) => {
                running.stop(exec_id, Duration::from_millis(grace_ms));
            }
            Ok(
                command @ (SupervisorCommand::Spawn { .. }
                | SupervisorCommand::Input { .. }
                | SupervisorCommand::Resize { .. }),
            ) => interactive.handle(command, &running, &frames, &mut commands),
            Ok(_) => break "握手后收到了握手命令".to_owned(),
            Err(detail) => break detail,
        }
    };
    running.stop_all();
    // 等每条命令收束完自己的进程组再返回：任务若随运行时一起丢弃，组里漏网的成员就无人收束。
    commands.join_all().await;
    writer.abort();
    ended
}

/// 宿主要求执行的一条命令。
struct Exec {
    exec_id: u64,
    command: String,
    cwd: String,
    env: Vec<(String, String)>,
    grant: ExecutionGrant,
}

impl Exec {
    /// 执行并回报结果帧。
    async fn run(self, running: Running, frames: mpsc::UnboundedSender<SupervisorFrame>) {
        let exec_id = self.exec_id;
        let frame = match execute(self, &running, &frames).await {
            Ok(Executed {
                exit,
                output,
                collection,
            }) => SupervisorFrame::Finished {
                exec_id,
                exit,
                output,
                collection,
            },
            Err(detail) => SupervisorFrame::StartFailed { exec_id, detail },
        };
        running.lock().remove(&exec_id);
        let _ = frames.send(frame);
    }
}

/// 进入边界的确认：命令行最前面先在标准输入（此时是确认管道的写端）写一个字节，再把标准输入换成
/// `/dev/null`，之后才是宿主给的命令。sandbox-exec 拒绝 profile 或启动不了 bash 时，确认管道里什么都没有。
const ENTERED: &str = "printf . >&0; exec 0</dev/null\n";

/// 一条已启动命令的结果：组长的实际退出（到期仍未退出时为 None）、合并输出与进程组的收束结果。
struct Executed {
    exit: Option<ExecExit>,
    output: String,
    collection: ProcessCollection,
}

/// 在授权编译成的 Seatbelt profile 内执行一条命令直到结束并收束其进程组。命令未能启动（含进不了边界）时返回原因。
async fn execute(
    exec: Exec,
    running: &Running,
    frames: &mpsc::UnboundedSender<SupervisorFrame>,
) -> Result<Executed, String> {
    let platform = durio_platform::current();
    let exec_id = exec.exec_id;
    let Sandboxed {
        mut command,
        mut output,
        mut entered,
    } = sandboxed(exec)?;
    platform.own_process_group(&mut command);
    let spawned = running.start(exec_id, || {
        command.spawn().map_err(|e| format!("无法启动命令：{e}"))
    });
    // 本进程不再持有管道写端：命令及其子进程都结束后，读端才会读到 EOF。
    drop(command);
    let (mut child, stopped) = spawned?;
    let leader = child.id().expect("刚拉起的子进程有 pid");
    report_start(exec_id, leader, frames);
    let read = tokio::task::spawn_blocking(move || {
        let mut bytes = Vec::new();
        let _ = output.read_to_end(&mut bytes);
        bytes
    });
    let (collection, _, _) = collect(leader, stopped).await;
    // 组长已退出才回收（此前一直未回收，组号不会被复用）。
    let status = match platform.child_exited(leader) {
        Ok(true) => Some(child.wait().await),
        _ => None,
    };
    let output = drained(read, &collection).await;
    // 确认管道的写端只在进入边界前的那一刻由 bash 持有，它已退出，这里不会阻塞。
    if status.is_some() && !entered.read_to_end(&mut Vec::new()).is_ok_and(|n| n > 0) {
        return Err(format!("无法进入执行边界，命令未运行：{}", output.trim()));
    }
    Ok(Executed {
        exit: exit_of(status)?,
        output,
        collection: collection_of(collection),
    })
}

/// 合并输出：收束后管道已关闭，读到底；收束未能确认时仍可能有成员持有写端，只取限时内读到的。
async fn drained(read: tokio::task::JoinHandle<Vec<u8>>, collection: &GroupStop) -> String {
    let bytes = match collection {
        GroupStop::Collected { .. } => read.await.unwrap_or_default(),
        _ => tokio::time::timeout(OUTPUT_DRAIN, read)
            .await
            .ok()
            .and_then(Result::ok)
            .unwrap_or_default(),
    };
    String::from_utf8_lossy(&bytes).into_owned()
}

/// 回报命令进程已启动：组长与它的启动时刻（读不到时为 None）。
fn report_start(exec_id: u64, leader: u32, frames: &mpsc::UnboundedSender<SupervisorFrame>) {
    let started_micros = durio_platform::current()
        .running_process(leader)
        .ok()
        .flatten()
        .map(|p| p.identity.started_micros);
    let _ = frames.send(SupervisorFrame::Started {
        exec_id,
        leader,
        started_micros,
    });
}

/// 已回收的组长的退出；组长未退出（未回收）为 None。取不到退出状态时为原因。
fn exit_of(
    status: Option<std::io::Result<std::process::ExitStatus>>,
) -> Result<Option<ExecExit>, String> {
    let platform = durio_platform::current();
    match status.map(|s| s.map(|s| platform.exit_cause(s))) {
        None => Ok(None),
        Some(Ok(ExitCause::Code(code))) => Ok(Some(ExecExit::Code { code })),
        Some(Ok(ExitCause::Signal(signal))) => Ok(Some(ExecExit::Signal { signal })),
        Some(Err(e)) => Err(format!("无法取得命令的退出状态：{e}")),
    }
}

/// 等组长退出或收到停止请求，然后收束整个进程组；组长只观察、不回收。
/// 停止：先协作、宽限期满再强制。自行结束：组里残留的成员强制终止（没有后台作业）。
/// 同时返回所用的宽限期（交互进程收束会话时沿用）与是否因停止请求而收束。
async fn collect(leader: u32, stopped: oneshot::Receiver<Duration>) -> (GroupStop, StopPlan, bool) {
    let platform = durio_platform::current();
    let mut exit = tokio::task::spawn_blocking(move || {
        let _ = durio_platform::current().wait_child_exited(leader);
    });
    let (grace, requested) = tokio::select! {
        _ = &mut exit => (Duration::ZERO, false),
        grace = stopped => (grace.as_ref().map_or(Duration::ZERO, |g| *g), grace.is_ok()),
    };
    let plan = StopPlan {
        grace,
        kill_wait: KILL_WAIT,
    };
    let collection = stop_group(&platform, leader, Leader::Owned, plan).await;
    eprintln!("[DEBUG-59-EPERM] stop_group leader={leader} collection={collection:?}");
    // 组的收束与组长的实际退出是两件事实。退出窗口里组探测可能仍未确认，独立限时等 waitid；组长仍未回收，
    // 此时只读重核不会遇到 PID／组号复用。拿到组长退出本身不把残留提升为已收束。
    wait_for_exit(&mut exit).await;
    let collection = confirm_owned_group(&platform, leader, collection);
    eprintln!("[DEBUG-59-EPERM] confirm_owned_group leader={leader} collection={collection:?}");
    (collection, plan, requested)
}

async fn wait_for_exit(exit: &mut tokio::task::JoinHandle<()>) {
    if !exit.is_finished() {
        let _ = tokio::time::timeout(KILL_WAIT, exit).await;
    }
}

/// 尚未启动的边界内命令，及其合并输出与进入边界确认的读端。
struct Sandboxed {
    command: tokio::process::Command,
    output: std::io::PipeReader,
    entered: std::io::PipeReader,
}

/// 以 sandbox-exec 与授权编译成的 profile 包起这条命令：环境只有宿主给的那一份，标准输入是确认管道的写端。
fn sandboxed(exec: Exec) -> Result<Sandboxed, String> {
    let Exec {
        command,
        cwd,
        env,
        grant,
        ..
    } = exec;
    let pipe = |what| move |e| format!("无法建立{what}管道：{e}");
    let (output, writer) = std::io::pipe().map_err(pipe("输出"))?;
    let stdout = writer.try_clone().map_err(pipe("输出"))?;
    let (entered, confirm) = std::io::pipe().map_err(pipe("确认"))?;
    let mut cmd = tokio::process::Command::new(seatbelt::SANDBOX_EXEC);
    cmd.arg("-p")
        .arg(seatbelt::profile(&grant, None))
        .args(["/bin/bash", "-c"])
        .arg(format!("{ENTERED}{command}"))
        .current_dir(cwd)
        .env_clear()
        .envs(env)
        .stdin(confirm)
        .stdout(stdout)
        .stderr(writer);
    Ok(Sandboxed {
        command: cmd,
        output,
        entered,
    })
}

async fn next_command(lines: &mut Commands) -> Result<SupervisorCommand, String> {
    match lines.next_line().await {
        Ok(Some(line)) => {
            serde_json::from_str(&line).map_err(|e| format!("宿主发来不合协议的帧：{e}"))
        }
        Ok(None) => Err("宿主已关闭控制通道".into()),
        Err(e) => Err(format!("读取控制通道失败：{e}")),
    }
}

async fn write_frame(write: &mut OwnedWriteHalf, frame: &SupervisorFrame) -> std::io::Result<()> {
    write.write_all(&frame_line(frame)).await
}

#[cfg(test)]
mod collection_tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn waiting_for_a_leader_has_its_own_finite_deadline() {
        let mut exit = tokio::spawn(std::future::pending::<()>());
        let start = tokio::time::Instant::now();
        wait_for_exit(&mut exit).await;
        assert_eq!(
            start.elapsed(),
            Duration::from_secs(2),
            "leader wait has an independent bound"
        );
        assert!(!exit.is_finished(), "waiting did not stop the leader");
        exit.abort();
    }

    #[tokio::test(start_paused = true)]
    async fn an_exit_already_observed_is_not_polled_or_delayed_again() {
        let mut exit = tokio::spawn(async {});
        (&mut exit).await.unwrap();
        let start = tokio::time::Instant::now();
        wait_for_exit(&mut exit).await;
        assert_eq!(start.elapsed(), Duration::ZERO);
    }
}
