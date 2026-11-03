//! 执行监督器（票 21、票 25；P0 只做 shell 往返与普通资源收束）。
//!
//! 每 Run 一个，由宿主拉起：经环境变量取得控制 socket、一次性 token 与 Run 身份，连接后握手，
//! 之后按宿主的命令执行 `/bin/bash -c`。每条命令只经 `/usr/bin/sandbox-exec` 在宿主授权编译成的 Seatbelt profile
//! 内启动（[`durio_supervisor::seatbelt`]，票 55）；进不了边界的命令记为未启动，没有不带边界的退路。
//! 命令的环境只有宿主给出的那一份（不继承本进程环境，所以控制 token 不会下传）；stdout 与 stderr 合并到
//! 同一管道，按写出顺序回报。本进程的 stdout／stderr 只作日志，不承载控制协议。
//!
//! 资源收束：命令结束后终止其进程组里残留的成员；收到 Kill 时终止该命令的整个进程组（尚未启动的不再启动）；
//! 控制通道结束（宿主退出或收束本 Run）时终止所有仍在运行的命令后退出。
//! 不做 PTY、后台作业或进程树崩溃恢复：profile 不授予伪终端，命令结束时进程组里的残留一并终止。

use std::collections::HashMap;
use std::io::Read;
use std::process::ExitCode;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use durio_platform::{ExitCause, GroupSignal, Platform};
use durio_protocol::supervisor::{
    ENV_SUPERVISOR_RUN, ENV_SUPERVISOR_SOCKET, ENV_SUPERVISOR_TOKEN, ExecExit, ExecutionGrant,
    SupervisorCommand, SupervisorFrame,
};
use durio_protocol::{PROTOCOL_VERSION, frame_line};
use durio_supervisor::seatbelt;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::net::UnixStream;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::mpsc;

/// 已收到的命令，按 `exec_id`：收到 Exec 即登记，命令进程组启动后记下组长。
#[derive(Clone, Default)]
struct Running(Arc<Mutex<HashMap<u64, Slot>>>);

#[derive(Clone, Copy)]
enum Slot {
    /// 已收到、尚未启动；`killed`：启动前已收到 Kill，不再启动。
    Accepted { killed: bool },
    /// 已启动，进程组组长。
    Started(u32),
}

impl Running {
    fn lock(&self) -> MutexGuard<'_, HashMap<u64, Slot>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn accept(&self, exec_id: u64) {
        self.lock()
            .insert(exec_id, Slot::Accepted { killed: false });
    }

    /// 启动已收到的命令；启动前已收到 Kill 时不启动。判定与登记组长在同一临界区内，Kill 不会落空。
    fn start(
        &self,
        exec_id: u64,
        spawn: impl FnOnce() -> Result<tokio::process::Child, String>,
    ) -> Result<tokio::process::Child, String> {
        let mut running = self.lock();
        if let Some(Slot::Accepted { killed: true }) = running.get(&exec_id) {
            return Err("启动前已收到终止请求，命令未启动".into());
        }
        let child = spawn()?;
        let leader = child.id().expect("刚拉起的子进程有 pid");
        running.insert(exec_id, Slot::Started(leader));
        Ok(child)
    }

    fn kill(&self, exec_id: u64) {
        if let Some(slot) = self.lock().get_mut(&exec_id) {
            stop(slot);
        }
    }

    fn kill_all(&self) {
        self.lock().values_mut().for_each(stop);
    }
}

/// 已启动的命令终止其整个进程组；尚未启动的不再启动。
fn stop(slot: &mut Slot) {
    match slot {
        Slot::Accepted { killed } => *killed = true,
        Slot::Started(leader) => {
            let _ = durio_platform::current().signal_process_group(*leader, GroupSignal::Kill);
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
            Ok(SupervisorCommand::Kill { exec_id }) => running.kill(exec_id),
            Ok(_) => break "握手后收到了握手命令".to_owned(),
            Err(detail) => break detail,
        }
    };
    running.kill_all();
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
        let frame = match execute(self, &running).await {
            Ok((exit, output)) => SupervisorFrame::Finished {
                exec_id,
                exit,
                output,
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

/// 在授权编译成的 Seatbelt profile 内执行一条命令直到结束。命令未能启动（含进不了边界）时返回原因。
async fn execute(exec: Exec, running: &Running) -> Result<(ExecExit, String), String> {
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
    let mut child = spawned?;
    let leader = child.id().expect("刚拉起的子进程有 pid");
    let read = tokio::task::spawn_blocking(move || {
        let mut bytes = Vec::new();
        let _ = output.read_to_end(&mut bytes);
        bytes
    });
    let status = child.wait().await;
    // 命令结束：收束进程组里残留的成员（没有后台作业），它们持有的管道写端随之关闭。macOS 上一次 killpg
    // 会漏掉与它同时正在 fork 出来的子进程，所以反复收束，直到组里不再有成员收到信号（组已消失或只剩僵尸）。
    while let Ok(true) = platform.signal_process_group(leader, GroupSignal::Kill) {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    let output = String::from_utf8_lossy(&read.await.unwrap_or_default()).into_owned();
    // 确认管道的写端只在进入边界前的那一刻由 bash 持有，它已退出，这里不会阻塞。
    if !entered.read_to_end(&mut Vec::new()).is_ok_and(|n| n > 0) {
        return Err(format!("无法进入执行边界，命令未运行：{}", output.trim()));
    }
    let exit = match status.map(|s| platform.exit_cause(s)) {
        Ok(ExitCause::Code(code)) => ExecExit::Code { code },
        Ok(ExitCause::Signal(signal)) => ExecExit::Signal { signal },
        Err(e) => return Err(format!("无法取得命令的退出状态：{e}")),
    };
    Ok((exit, output))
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
        .arg(seatbelt::profile(&grant))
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
