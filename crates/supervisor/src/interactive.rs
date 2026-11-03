//! 交互进程（票 64）：与一次性命令同一授权、Seatbelt 边界与进程组收束，输入输出持续交换。
//!
//! 有伪终端时，监督器为它新开一个伪终端，从设备作标准输入输出并设为新会话的控制终端；profile 只多放行这一个
//! 从设备（[`seatbelt::profile`]）。输出是一条终端字节流，不拆成 stdout／stderr。没有伪终端时，标准输入、stdout、
//! stderr 是三条管道，两路输出分开回报。进入边界的确认改经描述符 3（标准输入要留给进程）。
//! 结束时与一次性命令一样：等组长退出或停止请求，收束整个进程组，分开回报组长的实际退出与收束结果。

use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsFd, OwnedFd};

use durio_platform::{GroupStop, Platform};
use durio_protocol::supervisor::{
    ExecExit, ExecutionGrant, OutputStream, ProcessCollection, SupervisorFrame, TermSize,
};
use durio_supervisor::{collection_of, seatbelt};
use tokio::sync::mpsc;

use super::{OUTPUT_DRAIN, Running, collect, exit_of, report_start};

/// 一次读出的上限：也是一帧输出的上限。
const CHUNK: usize = 8 * 1024;

/// 进入边界的确认：先在描述符 3（确认管道的写端）写一个字节再关闭它，之后才是宿主给的命令。
const ENTERED: &str = "printf . >&3; exec 3>&-\n";

/// 宿主要求启动的一个交互进程。
pub struct Spawn {
    pub exec_id: u64,
    pub command: String,
    pub cwd: String,
    pub env: Vec<(String, String)>,
    pub grant: ExecutionGrant,
    pub terminal: Option<TermSize>,
}

/// 交给运行中交互进程的输入与尺寸。
pub enum Control {
    Input { data: Vec<u8>, close: bool },
    Resize(TermSize),
}

impl Spawn {
    /// 启动、交换输入输出直到结束，回报结果帧。
    pub async fn run(
        self,
        running: Running,
        frames: mpsc::UnboundedSender<SupervisorFrame>,
        controls: mpsc::UnboundedReceiver<Control>,
    ) {
        let exec_id = self.exec_id;
        let frame = match self.execute(&running, &frames, controls).await {
            Ok((exit, collection)) => SupervisorFrame::Exited {
                exec_id,
                exit,
                collection,
            },
            Err(detail) => SupervisorFrame::StartFailed { exec_id, detail },
        };
        running.lock().remove(&exec_id);
        let _ = frames.send(frame);
    }

    async fn execute(
        self,
        running: &Running,
        frames: &mpsc::UnboundedSender<SupervisorFrame>,
        controls: mpsc::UnboundedReceiver<Control>,
    ) -> Result<(Option<ExecExit>, ProcessCollection), String> {
        let platform = durio_platform::current();
        let exec_id = self.exec_id;
        let Prepared {
            mut command,
            outputs,
            input,
            controller,
            mut entered,
        } = self.prepare()?;
        let spawned = running.start(exec_id, || {
            command.spawn().map_err(|e| format!("无法启动命令：{e}"))
        });
        // 本进程不再持有从设备与管道的子进程一端：进程及其子进程都结束后，读端才会结束。
        drop(command);
        let (mut child, stopped) = spawned?;
        let leader = child.id().expect("刚拉起的子进程有 pid");
        report_start(exec_id, leader, frames);
        let readers: Vec<_> = outputs
            .into_iter()
            .map(|(stream, reader)| relay(exec_id, stream, reader, frames.clone()))
            .collect();
        let feeding = tokio::spawn(feed(controls, input, controller));
        let collection = collect(leader, stopped).await;
        feeding.abort();
        let status = match platform.child_exited(leader) {
            Ok(true) => Some(child.wait().await),
            _ => None,
        };
        drain(readers, &collection).await;
        if status.is_some() && !entered.read_to_end(&mut Vec::new()).is_ok_and(|n| n > 0) {
            return Err("无法进入执行边界，命令未运行".into());
        }
        Ok((exit_of(status)?, collection_of(collection)))
    }

    /// 准备边界内的命令与它的输入输出：有伪终端时三者都是从设备；没有时是三条管道。
    fn prepare(self) -> Result<Prepared, String> {
        let platform = durio_platform::current();
        let fail = |what: &str| {
            let what = what.to_owned();
            move |e: std::io::Error| format!("无法建立{what}：{e}")
        };
        let (entered, confirm) = std::io::pipe().map_err(fail("确认管道"))?;
        let mut command = tokio::process::Command::new(seatbelt::SANDBOX_EXEC);
        let (outputs, input, controller, device) = match self.terminal {
            Some(size) => {
                let terminal = platform
                    .open_terminal(size.rows, size.cols)
                    .map_err(fail("伪终端"))?;
                let clone = |fd: &OwnedFd| fd.try_clone().map_err(fail("伪终端"));
                let device = &terminal.device;
                command
                    .stdin(clone(device)?)
                    .stdout(clone(device)?)
                    .stderr(clone(device)?);
                let reader = File::from(clone(&terminal.controller)?);
                let writer = File::from(clone(&terminal.controller)?);
                let path = terminal.path.display().to_string();
                (
                    vec![(OutputStream::Terminal, reader)],
                    Some(writer),
                    Some(terminal.controller),
                    Some(path),
                )
            }
            None => {
                let (stdin, input) = std::io::pipe().map_err(fail("输入管道"))?;
                let (stdout, out) = std::io::pipe().map_err(fail("输出管道"))?;
                let (stderr, err) = std::io::pipe().map_err(fail("输出管道"))?;
                command.stdin(stdin).stdout(out).stderr(err);
                let outputs = vec![
                    (OutputStream::Stdout, File::from(OwnedFd::from(stdout))),
                    (OutputStream::Stderr, File::from(OwnedFd::from(stderr))),
                ];
                (outputs, Some(File::from(OwnedFd::from(input))), None, None)
            }
        };
        command
            .arg("-p")
            .arg(seatbelt::profile(&self.grant, device.as_deref()))
            .args(["/bin/bash", "-c"])
            .arg(format!("{ENTERED}{}", self.command))
            .current_dir(self.cwd)
            .env_clear()
            .envs(self.env);
        platform.own_session(&mut command, device.is_some(), OwnedFd::from(confirm));
        Ok(Prepared {
            command,
            outputs,
            input,
            controller,
            entered,
        })
    }
}

/// 尚未启动的边界内交互进程及其各端。
struct Prepared {
    command: tokio::process::Command,
    outputs: Vec<(OutputStream, File)>,
    /// 写标准输入的一端（伪终端时是主设备）。
    input: Option<File>,
    /// 伪终端主设备（调整尺寸用）；没有伪终端时为 None。
    controller: Option<OwnedFd>,
    entered: std::io::PipeReader,
}

/// 按读到的顺序把一路输出交给宿主，直到读端结束（伪终端在所有从设备关闭后读出 EIO，也是结束）。
fn relay(
    exec_id: u64,
    stream: OutputStream,
    mut reader: File,
    frames: mpsc::UnboundedSender<SupervisorFrame>,
) -> tokio::task::JoinHandle<()> {
    tokio::task::spawn_blocking(move || {
        let mut buffer = vec![0; CHUNK];
        while let Ok(n @ 1..) = reader.read(&mut buffer) {
            let data = buffer[..n].to_vec();
            let _ = frames.send(SupervisorFrame::Output {
                exec_id,
                stream,
                data,
            });
        }
    })
}

/// 依次交付输入与尺寸，直到进程结束（任务被中止）。写入在阻塞线程上做，顺序与收到的一致。
async fn feed(
    mut controls: mpsc::UnboundedReceiver<Control>,
    mut input: Option<File>,
    controller: Option<OwnedFd>,
) {
    while let Some(control) = controls.recv().await {
        match control {
            Control::Input { data, close } => {
                let Some(mut writer) = input.take() else {
                    continue;
                };
                let written =
                    tokio::task::spawn_blocking(move || writer.write_all(&data).map(|()| writer))
                        .await;
                // 写失败（进程已不读）或要求关闭时不再保留写端。
                input = match written {
                    Ok(Ok(writer)) if !close => Some(writer),
                    _ => None,
                };
            }
            Control::Resize(size) => {
                if let Some(controller) = &controller {
                    let _ = durio_platform::current().resize_terminal(
                        controller.as_fd(),
                        size.rows,
                        size.cols,
                    );
                }
            }
        }
    }
}

/// 等输出读完：收束后读端都已结束；收束未能确认时仍可能有成员持有写端，只等一个限时。
async fn drain(readers: Vec<tokio::task::JoinHandle<()>>, collection: &GroupStop) {
    let all = async {
        for reader in readers {
            let _ = reader.await;
        }
    };
    match collection {
        GroupStop::Collected { .. } => all.await,
        _ => {
            let _ = tokio::time::timeout(OUTPUT_DRAIN, all).await;
        }
    }
}
