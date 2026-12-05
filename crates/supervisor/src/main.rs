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

mod detach;
mod interactive;

use std::collections::HashMap;
use std::io::{Read, Write};
use std::process::ExitCode;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use detach::{DetachState, DetachedAcceptOutcome, FrameHub, handle_detached_connection};

use durio_platform::{
    ExitCause, GroupSignal, GroupStop, Leader, Platform, ProcessIdentity, StopPlan,
    SuspendedStopPolicy, confirm_owned_group, signal_verified_group, stop_group_with_policy,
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
use tokio::sync::{mpsc, oneshot, watch};

/// 强制终止后等组里没有运行中成员的上限；到期仍有即回报未能确认收束。
const KILL_WAIT: Duration = Duration::from_secs(2);
/// 收束未能确认时，再等输出管道关闭的上限：仍有成员持有写端时只回报已读到的输出。
const OUTPUT_DRAIN: Duration = Duration::from_millis(200);
/// 离线到期墙钟核查周期：独立于单调时钟，休眠唤醒后首个周期立即触发到期收束（票 176）。
const EXPIRY_POLL_INTERVAL: Duration = Duration::from_millis(200);
/// 离线到期自动停止宽限。
const EXPIRY_STOP_GRACE: Duration = Duration::from_millis(500);

/// 写往 stderr 的无 panic 日志：宿主崩溃（SIGKILL）关闭 stderr 管道后 `EPIPE` 不得引发监督器 panic（票 176）。
fn log_line(message: impl std::fmt::Display) {
    let mut stderr = std::io::stderr();
    let _ = writeln!(stderr, "{message}");
}

/// 交付给正在执行的命令任务的停止请求：宽限期与挂起态收束策略（票 174）。
pub(crate) struct StopRequest {
    grace: Duration,
    policy: SuspendedStopPolicy,
}

/// 已收到的命令，按 `exec_id`：收到 Exec／Spawn 即登记，单一状态机序列化 Suspend／Resume／Stop。
#[derive(Clone, Default)]
struct Running(Arc<Mutex<HashMap<u64, Slot>>>);

enum Slot {
    /// 已收到、尚未启动；`killed`：启动前已收到停止，不再启动。
    Accepted { killed: bool },
    /// 已启动且尚未进入停止阶段；挂起、继续与停止走同一临界区和代次。
    Live {
        leader: u32,
        started_micros: Option<u64>,
        suspended: bool,
        control_gen: u64,
        stop: oneshot::Sender<StopRequest>,
    },
    /// 已进入停止阶段：拒绝全部迟到的 Suspend／Resume。
    Stopping,
    /// 子进程与进程组已收束，终态帧（Finished／Exited／StartFailed）已入队等待写任务真正写往控制通道；
    /// 在写任务写出终态帧前仍计入 `active_exec_ids()`，防止高优 `Pong` 超车终态帧误报 `ExecOutcome::Lost`（票 175）。
    Finishing,
}

impl Running {
    fn lock(&self) -> MutexGuard<'_, HashMap<u64, Slot>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn accept(&self, exec_id: u64) {
        self.lock()
            .insert(exec_id, Slot::Accepted { killed: false });
    }

    /// 启动已收到的命令；启动前已收到停止时不启动。判定、身份读取与登记在同一临界区内，停止与挂起不会落空。
    /// 返回子进程、组长 pid、启动微秒与交付停止请求的接收端。
    fn start(
        &self,
        exec_id: u64,
        spawn: impl FnOnce() -> Result<tokio::process::Child, String>,
    ) -> Result<
        (
            tokio::process::Child,
            u32,
            Option<u64>,
            oneshot::Receiver<StopRequest>,
        ),
        String,
    > {
        let mut running = self.lock();
        if let Some(Slot::Accepted { killed: true }) = running.get(&exec_id) {
            return Err("启动前已收到终止请求，命令未启动".into());
        }
        let child = spawn()?;
        let leader = child.id().expect("刚拉起的子进程有 pid");
        let started_micros = durio_platform::current()
            .running_process(leader)
            .ok()
            .flatten()
            .map(|p| p.identity.started_micros);
        let (stop, stopped) = oneshot::channel();
        running.insert(
            exec_id,
            Slot::Live {
                leader,
                started_micros,
                suspended: false,
                control_gen: 1,
                stop,
            },
        );
        Ok((child, leader, started_micros, stopped))
    }

    /// 对已核实 `(pid, started_micros)` 且未进入停止阶段的进程组执行挂起或继续。
    fn transition_suspend(&self, exec_id: u64, target_suspended: bool) -> bool {
        let platform = durio_platform::current();
        let mut running = self.lock();
        let Some(Slot::Live {
            leader,
            started_micros: Some(started_micros),
            suspended,
            control_gen,
            ..
        }) = running.get_mut(&exec_id)
        else {
            return false;
        };
        if *suspended == target_suspended {
            return false;
        }
        let sig = if target_suspended {
            GroupSignal::Suspend
        } else {
            GroupSignal::Resume
        };
        let identity = ProcessIdentity {
            pid: *leader,
            started_micros: *started_micros,
        };
        if signal_verified_group(&platform, *leader, Leader::Recorded(identity), sig)
            .is_ok_and(|sent| sent)
        {
            *suspended = target_suspended;
            *control_gen = control_gen.saturating_add(1);
            true
        } else {
            false
        }
    }

    fn stop(&self, exec_id: u64, grace: Duration, force_if_suspended: bool) {
        if let Some(slot) = self.lock().get_mut(&exec_id) {
            stop_slot(slot, grace, force_if_suspended);
        }
    }

    /// 控制通道结束：全部强制终止（即使处于挂起态也立即 SIGKILL）。
    fn stop_all(&self) {
        self.stop_all_with(Duration::ZERO, true);
    }

    /// 按指定宽限与挂起策略停止全部运行中的命令（离线到期自动停止使用；票 176）。
    fn stop_all_with(&self, grace: Duration, force_if_suspended: bool) {
        self.lock()
            .values_mut()
            .for_each(|slot| stop_slot(slot, grace, force_if_suspended));
    }

    /// 标记命令已收束且终态帧正准备写出：保留在 `active_exec_ids()` 中直至 `spawn_writer` 真正写出该帧。
    fn mark_finishing(&self, exec_id: u64) {
        self.lock().insert(exec_id, Slot::Finishing);
    }

    /// 终态帧已写出控制通道（或当前已离线无需经写任务写出）：移出活跃追踪表。
    fn finish_sent(&self, exec_id: u64) {
        let mut running = self.lock();
        if matches!(running.get(&exec_id), Some(Slot::Finishing)) {
            running.remove(&exec_id);
        }
    }

    /// 返回当前仍在追踪的活跃 `exec_id`（升序），供 [`SupervisorFrame::Pong`] 回报宿主核对（票 175）。
    fn active_exec_ids(&self) -> Vec<u64> {
        let mut ids: Vec<u64> = self.lock().keys().copied().collect();
        ids.sort_unstable();
        ids
    }
}

/// 已启动的命令原位切入 `Stopping` 并把停止请求与挂起收束策略交给执行任务；尚未启动的不再启动。
fn stop_slot(slot: &mut Slot, grace: Duration, force_if_suspended: bool) {
    match slot {
        Slot::Accepted { killed } => *killed = true,
        Slot::Stopping | Slot::Finishing => {}
        Slot::Live { .. } => {
            let previous = std::mem::replace(slot, Slot::Stopping);
            if let Slot::Live {
                suspended, stop, ..
            } = previous
            {
                let policy = if !suspended {
                    SuspendedStopPolicy::Normal
                } else if force_if_suspended {
                    SuspendedStopPolicy::ForceKill
                } else {
                    SuspendedStopPolicy::CooperativeResume
                };
                let _ = stop.send(StopRequest { grace, policy });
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
        log_line("[supervisor] 缺少控制通道环境变量");
        return ExitCode::from(2);
    };
    let (lines, write) = match connect(&socket, token, &run_id).await {
        Ok(channel) => channel,
        Err(detail) => {
            log_line(format!("[supervisor] Run {run_id}：{detail}"));
            return ExitCode::from(3);
        }
    };
    let ended = serve(lines, write).await;
    log_line(format!(
        "[supervisor] Run {run_id} 控制通道结束（{ended}），已终止仍在运行的命令"
    ));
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

/// 握手后的命令循环；支持未启用脱离时 EOF 立即停止，以及已 `armed` 单作业监督器在宿主崩溃后保持存活、
/// 缓冲输出、执行墙钟到期自动停止并等待宿主经两段式验证重连（票 176）。
async fn serve(lines: Commands, write: OwnedWriteHalf) -> String {
    let running = Running::default();
    let (high_frames, high_outgoing) = mpsc::unbounded_channel::<SupervisorFrame>();
    let (frames, outgoing) = mpsc::unbounded_channel::<SupervisorFrame>();
    let hub = FrameHub::new(high_frames, frames);
    let mut commands = tokio::task::JoinSet::new();
    let mut interactive = interactive::Interactives::default();
    let mut detach = DetachState::default();
    let mut expiry_tick = tokio::time::interval(EXPIRY_POLL_INTERVAL);
    expiry_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    let mut current = Some((lines, write, high_outgoing, outgoing));
    let mut last_reason = String::new();

    while let Some((mut lines, write, high_outgoing, outgoing)) = current.take() {
        let (writer_cancel_tx, writer_cancel_rx) = watch::channel(false);
        let writer = spawn_writer(
            write,
            high_outgoing,
            outgoing,
            running.clone(),
            hub.clone(),
            writer_cancel_rx,
        );
        let ended = serve_connected(
            &mut lines,
            &running,
            &hub,
            &mut interactive,
            &mut commands,
            &mut detach,
            &mut expiry_tick,
        )
        .await;
        hub.detach();
        writer_cancel_tx.send_replace(true);
        let _ = writer.await;
        last_reason = ended;

        if !detach.is_armed() || hub.is_exit_written() {
            detach.disarm_and_cleanup();
            break;
        }

        // 已 armed 且子进程未向宿主回报退出：进入崩溃脱离态，继续监测离线墙钟到期并等待宿主重连。
        current =
            wait_for_reattach(&mut detach, &running, &hub, &mut commands, &mut expiry_tick).await;
    }

    detach.disarm_and_cleanup();
    running.stop_all();
    // 等每条命令收束完自己的进程组再返回：任务若随运行时一起丢弃，组里漏网的成员就无人收束。
    commands.join_all().await;
    last_reason
}

fn spawn_writer(
    mut write: OwnedWriteHalf,
    mut high_outgoing: mpsc::UnboundedReceiver<SupervisorFrame>,
    mut outgoing: mpsc::UnboundedReceiver<SupervisorFrame>,
    running: Running,
    hub: FrameHub,
    mut cancel: watch::Receiver<bool>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        loop {
            if *cancel.borrow() {
                hub.detach_and_rebuffer(None, outgoing);
                return;
            }
            let frame = tokio::select! {
                biased;
                changed = cancel.changed() => {
                    if changed.is_err() || *cancel.borrow() {
                        hub.detach_and_rebuffer(None, outgoing);
                        return;
                    }
                    continue;
                }
                Some(frame) = high_outgoing.recv() => frame,
                Some(frame) = outgoing.recv() => frame,
                else => {
                    hub.detach_and_rebuffer(None, outgoing);
                    return;
                }
            };
            let finished_exec_id = match &frame {
                SupervisorFrame::Finished { exec_id, .. }
                | SupervisorFrame::Exited { exec_id, .. }
                | SupervisorFrame::StartFailed { exec_id, .. } => Some(*exec_id),
                _ => None,
            };
            let is_terminal = matches!(
                frame,
                SupervisorFrame::Exited { .. } | SupervisorFrame::StartFailed { .. }
            );
            let write_result = tokio::select! {
                biased;
                res = write_frame(&mut write, &frame) => Some(res),
                changed = cancel.changed() => {
                    if changed.is_err() || *cancel.borrow() {
                        None
                    } else {
                        Some(write_frame(&mut write, &frame).await)
                    }
                }
            };
            match write_result {
                Some(Ok(())) => {
                    if let Some(exec_id) = finished_exec_id {
                        running.finish_sent(exec_id);
                    }
                    if is_terminal {
                        hub.mark_exit_written();
                    }
                }
                Some(Err(_)) | None => {
                    hub.detach_and_rebuffer(Some(frame), outgoing);
                    return;
                }
            }
        }
    })
}

async fn serve_connected(
    lines: &mut Commands,
    running: &Running,
    hub: &FrameHub,
    interactive: &mut interactive::Interactives,
    commands: &mut tokio::task::JoinSet<()>,
    detach: &mut DetachState,
    expiry_tick: &mut tokio::time::Interval,
) -> String {
    loop {
        tokio::select! {
            cmd = next_command(lines) => match cmd {
                Ok(command) => {
                    if let Some(reason) = dispatch_command(
                        command,
                        running,
                        hub,
                        interactive,
                        commands,
                        detach,
                    ) {
                        return reason;
                    }
                }
                Err(detail) => return detail,
            },
            _ = expiry_tick.tick(), if detach.is_armed() => {
                if detach.check_and_mark_expired() {
                    running.stop_all_with(EXPIRY_STOP_GRACE, true);
                }
            }
        }
    }
}

fn dispatch_command(
    command: SupervisorCommand,
    running: &Running,
    hub: &FrameHub,
    interactive: &mut interactive::Interactives,
    commands: &mut tokio::task::JoinSet<()>,
    detach: &mut DetachState,
) -> Option<String> {
    match command {
        SupervisorCommand::Ping {
            seq,
            connection_epoch,
            ..
        } => {
            let active_execs = running.active_exec_ids();
            hub.send_high(SupervisorFrame::Pong {
                seq,
                connection_epoch,
                active_execs,
            });
        }
        SupervisorCommand::Exec {
            exec_id,
            command,
            cwd,
            env,
            grant,
        } => {
            // 收到即登记：紧随其后的 Kill 在命令启动前也能生效。
            running.accept(exec_id);
            let exec = Exec {
                exec_id,
                command,
                cwd,
                env,
                grant,
            };
            commands.spawn(exec.run(running.clone(), hub.clone()));
        }
        SupervisorCommand::Stop {
            exec_id,
            grace_ms,
            force_if_suspended,
        } => {
            running.stop(exec_id, Duration::from_millis(grace_ms), force_if_suspended);
        }
        SupervisorCommand::Suspend { exec_id } => {
            if running.transition_suspend(exec_id, true) {
                hub.send_high(SupervisorFrame::Suspended { exec_id });
            }
        }
        SupervisorCommand::Resume { exec_id } => {
            if running.transition_suspend(exec_id, false) {
                hub.send_high(SupervisorFrame::Resumed { exec_id });
            }
        }
        SupervisorCommand::EnableDetachOnCrash {
            job_id,
            listen_socket,
            token_sha256,
            generation,
            grant_expires_at_ms,
        } => {
            let reply = detach.enable(
                job_id,
                listen_socket,
                token_sha256,
                generation,
                grant_expires_at_ms,
            );
            hub.send_high(reply);
        }
        SupervisorCommand::DisableDetachOnCrash { job_id } => {
            detach.disable(&job_id);
        }
        SupervisorCommand::CommitTokenRotation { job_id, tx_id } => {
            if let Some(reply) = detach.commit_rotation(&job_id, tx_id) {
                hub.send_high(reply);
            }
        }
        command @ (SupervisorCommand::Spawn { .. }
        | SupervisorCommand::Input { .. }
        | SupervisorCommand::Resize { .. }) => {
            interactive.handle(command, running, hub, commands);
        }
        _ => return Some("握手后收到了握手或未预期命令".to_owned()),
    }
    None
}

type ReattachedChannel = (
    Commands,
    OwnedWriteHalf,
    mpsc::UnboundedReceiver<SupervisorFrame>,
    mpsc::UnboundedReceiver<SupervisorFrame>,
);

async fn wait_for_reattach(
    detach: &mut DetachState,
    running: &Running,
    hub: &FrameHub,
    commands: &mut tokio::task::JoinSet<()>,
    expiry_tick: &mut tokio::time::Interval,
) -> Option<ReattachedChannel> {
    loop {
        if detach.check_and_mark_expired() {
            running.stop_all_with(EXPIRY_STOP_GRACE, true);
        }
        tokio::select! {
            accepted = detach.accept() => {
                let Ok(stream) = accepted else {
                    return None;
                };
                match handle_detached_connection(stream, detach, running, hub, commands).await {
                    DetachedAcceptOutcome::Rejected => {}
                    DetachedAcceptOutcome::Reattached {
                        lines,
                        write,
                        high_outgoing,
                        outgoing,
                    } => return Some((lines, write, high_outgoing, outgoing)),
                    DetachedAcceptOutcome::FinishedAndExit => return None,
                }
            }
            _ = expiry_tick.tick() => {
                if detach.check_and_mark_expired() {
                    running.stop_all_with(EXPIRY_STOP_GRACE, true);
                }
            }
        }
    }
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
    async fn run(self, running: Running, hub: FrameHub) {
        let exec_id = self.exec_id;
        let frame = match execute(self, &running, &hub).await {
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
        running.mark_finishing(exec_id);
        if !hub.send_normal(frame) {
            running.finish_sent(exec_id);
        }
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
async fn execute(exec: Exec, running: &Running, hub: &FrameHub) -> Result<Executed, String> {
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
    let (mut child, leader, started_micros, stopped) = spawned?;
    report_start(exec_id, leader, started_micros, hub);
    let read = tokio::task::spawn_blocking(move || {
        let mut bytes = Vec::new();
        let _ = output.read_to_end(&mut bytes);
        bytes
    });
    let (collection, _, _, _) = collect(leader, stopped).await;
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
fn report_start(exec_id: u64, leader: u32, started_micros: Option<u64>, hub: &FrameHub) {
    hub.send_normal(SupervisorFrame::Started {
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
/// 停止：先协作、宽限期满再强制（挂起态按策略决定协作唤醒或直接强制）。自行结束：组里残留的成员强制终止。
/// 同时返回所用的宽限期、挂起策略（交互进程收束会话时沿用）与是否因停止请求而收束。
async fn collect(
    leader: u32,
    stopped: oneshot::Receiver<StopRequest>,
) -> (GroupStop, StopPlan, SuspendedStopPolicy, bool) {
    let platform = durio_platform::current();
    let mut exit = tokio::task::spawn_blocking(move || {
        let _ = durio_platform::current().wait_child_exited(leader);
    });
    let (grace, policy, requested) = tokio::select! {
        _ = &mut exit => (Duration::ZERO, SuspendedStopPolicy::Normal, false),
        req = stopped => match req {
            Ok(req) => (req.grace, req.policy, true),
            Err(_) => (Duration::ZERO, SuspendedStopPolicy::ForceKill, false),
        },
    };
    let plan = StopPlan {
        grace,
        kill_wait: KILL_WAIT,
    };
    let collection = stop_group_with_policy(&platform, leader, Leader::Owned, plan, policy).await;
    // 组的收束与组长的实际退出是两件事实。退出窗口里组探测可能仍未确认，独立限时等 waitid；组长仍未回收，
    // 此时只读重核不会遇到 PID／组号复用。拿到组长退出本身不把残留提升为已收束。
    wait_for_exit(&mut exit).await;
    (
        confirm_owned_group(&platform, leader, collection),
        plan,
        policy,
        requested,
    )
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
