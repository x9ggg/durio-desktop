//! 宿主重启后对已 `armed` 脱离监督器的两段式 OS 身份验真、重连与旧协议兼容只停止通道（票 176）。

use std::os::fd::AsFd;
use std::os::unix::fs::FileTypeExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use durio_platform::{
    Platform, ProcessIdentity, effective_user_id, unix_peer_identity, validate_unix_socket_path,
};
use durio_protocol::PROTOCOL_VERSION;
use durio_protocol::supervisor::{
    BufferedChunk, ExecExit, ProcessCollection, SupervisorCommand, SupervisorFrame,
};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::net::UnixStream;
use tokio::sync::mpsc;

use super::{
    ExecProcess, Interactive, OwnedTask, Supervisor, SupervisorHub, SupervisorProcess,
    register_live_supervisor, send,
};
use crate::shared::unpoisoned;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const HELLO_TIMEOUT: Duration = Duration::from_secs(5);
const REATTACH_LIVE_TIMEOUT: Duration = Duration::from_secs(10);
const REATTACH_STOP_ONLY_TIMEOUT: Duration = Duration::from_secs(15);

/// `EnableDetachOnCrash` 成功后监督器回报的权威身份信息。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetachReadyInfo {
    pub supervisor_pid: u32,
    pub supervisor_started_micros: Option<u64>,
    pub protocol_version: u32,
}

/// 发起一次脱离监督器重连（或 `stop_only` 收束）所需的预期身份与轮换凭据。
#[derive(Debug, Clone)]
pub struct ReattachRequest {
    pub job_id: String,
    pub socket_path: PathBuf,
    pub expected_supervisor_pid: u32,
    pub expected_supervisor_started_micros: u64,
    pub expected_boot_id: String,
    pub token: String,
    pub next_token_sha256: String,
    pub next_generation: u64,
    pub tx_id: String,
    pub stop_only: bool,
}

/// `!alive || stop_only` 重连后的延迟确认句柄：宿主须在 `finalize_job_reattach_exited` 成功提交 `core.db`
/// 之后调用 [`Self::confirm`] 发送 `CommitTokenRotation`，监督器才允许清理 `.sock` 并退出；
/// 若写库失败或崩溃而直接丢弃此句柄，监督器将保留退出事实与离线输出等待下次重试（票 176）。
pub struct ExitedReattachAck {
    reader: BufReader<tokio::net::unix::OwnedReadHalf>,
    write_half: tokio::net::unix::OwnedWriteHalf,
    job_id: String,
    tx_id: String,
}

impl ExitedReattachAck {
    pub(crate) async fn confirm(mut self) {
        let cmd = SupervisorCommand::CommitTokenRotation {
            job_id: self.job_id,
            tx_id: self.tx_id,
        };
        if send(&mut self.write_half, &cmd).await.is_ok() {
            let _ = read_frame(
                &mut self.reader,
                Duration::from_secs(2),
                "等待脱离监督器退出确认",
            )
            .await;
        }
    }
}

/// 脱离重连经 OS 身份验真与令牌认证后的结局。
pub enum ReattachOutcome {
    /// 作业主进程仍存活且已原子接管控制通道（后续实时帧经 `events` 送达，不丢不重）。
    Live {
        supervisor: Arc<Supervisor>,
        events: mpsc::UnboundedReceiver<Interactive>,
        exec_id: u64,
        leader: u32,
        started_micros: Option<u64>,
        suspended: bool,
        buffered_output: Vec<BufferedChunk>,
        dropped_bytes: u64,
        tx_id: String,
    },
    /// 作业主进程在宿主离线期间已自然退出，或经 `stop_only`（含旧协议兼容只停止通道）完成收束。
    Exited {
        leader: u32,
        started_micros: Option<u64>,
        exit: Option<ExecExit>,
        collection: ProcessCollection,
        buffered_output: Vec<BufferedChunk>,
        dropped_bytes: u64,
        legacy_protocol: bool,
        ack: ExitedReattachAck,
    },
}

/// 脱离重连验证失败（OS 身份不匹配／PID 复用／开机标识不符／令牌被拒／无法连接）：严禁向未知 PID 发信号。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReattachUnverified(pub String);

impl SupervisorHub {
    /// 严格按「开机标识 -> socket 非符号链接 -> OS 进程启动时间 -> connect -> `LOCAL_PEERPID`+`euid` ->
    /// 再次核对 OS 启动时间 -> `DetachHello` 协议协商 -> 发送 `Reattach`」顺序验真并接管脱离监督器。
    pub(crate) async fn reattach_detached(
        &self,
        req: ReattachRequest,
    ) -> Result<ReattachOutcome, ReattachUnverified> {
        let platform = durio_platform::current();
        verify_boot_and_os_process(&platform, &req)?;

        let stream = connect_and_verify_peer(&platform, &req).await?;
        let (read_half, mut write_half) = stream.into_split();
        let mut reader = BufReader::new(read_half);

        let hello_version = read_detach_hello(&mut reader, &req.job_id).await?;
        if hello_version > PROTOCOL_VERSION {
            return Err(ReattachUnverified(format!(
                "脱离监督器协议版本 v{hello_version} 高于当前宿主 v{PROTOCOL_VERSION}，拒绝连接"
            )));
        }
        let legacy_protocol = hello_version < PROTOCOL_VERSION;
        let effective_stop_only = req.stop_only || legacy_protocol;

        let cmd = SupervisorCommand::Reattach {
            job_id: req.job_id.clone(),
            token: req.token.clone(),
            next_token_sha256: if effective_stop_only {
                String::new()
            } else {
                req.next_token_sha256.clone()
            },
            next_generation: req.next_generation,
            tx_id: req.tx_id.clone(),
            stop_only: effective_stop_only,
        };
        send(&mut write_half, &cmd)
            .await
            .map_err(|e| ReattachUnverified(format!("向脱离监督器发送 Reattach 失败：{e}")))?;

        let reply_timeout = if effective_stop_only {
            REATTACH_STOP_ONLY_TIMEOUT
        } else {
            REATTACH_LIVE_TIMEOUT
        };
        let frame = read_frame(&mut reader, reply_timeout, "等待脱离监督器重连响应").await?;
        self.finish_reattach_frame(
            frame,
            &req,
            reader,
            write_half,
            effective_stop_only,
            legacy_protocol,
        )
    }

    fn finish_reattach_frame(
        &self,
        frame: SupervisorFrame,
        req: &ReattachRequest,
        reader: BufReader<tokio::net::unix::OwnedReadHalf>,
        write_half: tokio::net::unix::OwnedWriteHalf,
        effective_stop_only: bool,
        legacy_protocol: bool,
    ) -> Result<ReattachOutcome, ReattachUnverified> {
        match frame {
            SupervisorFrame::ReattachRejected { detail, .. } => Err(ReattachUnverified(format!(
                "脱离监督器拒绝重连凭据：{detail}"
            ))),
            SupervisorFrame::Reattached {
                job_id,
                exec_id,
                leader,
                started_micros,
                alive,
                suspended,
                exit,
                collection,
                buffered_output,
                dropped_bytes,
                tx_id,
            } => {
                if job_id != req.job_id {
                    return Err(ReattachUnverified(format!(
                        "脱离监督器回报的 job_id（{job_id}）与预期（{}）不符",
                        req.job_id
                    )));
                }
                if !alive || effective_stop_only {
                    let collection = collection.unwrap_or_else(|| ProcessCollection::Pending {
                        running: Vec::new(),
                        detail: "脱离监督器未回报完整进程组收束结果".into(),
                    });
                    return Ok(ReattachOutcome::Exited {
                        leader,
                        started_micros,
                        exit,
                        collection,
                        buffered_output,
                        dropped_bytes,
                        legacy_protocol,
                        ack: ExitedReattachAck {
                            reader,
                            write_half,
                            job_id,
                            tx_id,
                        },
                    });
                }
                let identity = ProcessIdentity {
                    pid: req.expected_supervisor_pid,
                    started_micros: req.expected_supervisor_started_micros,
                };
                let (supervisor, events, handle, task) = Supervisor::serve_reattached(
                    reader,
                    write_half,
                    SupervisorProcess::Reattached(identity),
                    identity,
                    exec_id,
                    ExecProcess {
                        leader,
                        started_micros,
                    },
                    self.execution_gate.clone(),
                    self.heartbeat_config(),
                );
                register_live_supervisor(&self.live_supervisors, handle);
                unpoisoned(&self.completion)
                    .waiting
                    .push(OwnedTask::Channel(identity.pid, task));
                Ok(ReattachOutcome::Live {
                    supervisor: Arc::new(supervisor),
                    events,
                    exec_id,
                    leader,
                    started_micros,
                    suspended,
                    buffered_output,
                    dropped_bytes,
                    tx_id,
                })
            }
            other => Err(ReattachUnverified(format!(
                "脱离监督器返回了非预期帧：{other:?}"
            ))),
        }
    }
}

fn verify_boot_and_os_process(
    platform: &impl Platform,
    req: &ReattachRequest,
) -> Result<(), ReattachUnverified> {
    let current_boot = platform
        .boot_id()
        .map_err(|e| ReattachUnverified(format!("无法读取当前开机标识：{e}")))?;
    if current_boot != req.expected_boot_id {
        return Err(ReattachUnverified(
            "系统已重新启动（boot_id 变化），上次开机留下的脱离监督器不再有效".into(),
        ));
    }
    validate_unix_socket_path(&req.socket_path)
        .map_err(|e| ReattachUnverified(format!("脱离 socket 路径非法：{e}")))?;
    let meta = std::fs::symlink_metadata(&req.socket_path).map_err(|e| {
        ReattachUnverified(format!(
            "脱离 socket {} 不存在或不可访问：{e}",
            req.socket_path.display()
        ))
    })?;
    if !meta.file_type().is_socket() {
        return Err(ReattachUnverified(format!(
            "脱离路径 {} 不是实体 Unix socket（拒绝符号链接或伪造文件）",
            req.socket_path.display()
        )));
    }
    verify_running_identity(
        platform,
        req.expected_supervisor_pid,
        req.expected_supervisor_started_micros,
    )
}

fn verify_running_identity(
    platform: &impl Platform,
    expected_pid: u32,
    expected_started_micros: u64,
) -> Result<(), ReattachUnverified> {
    let actual = platform
        .running_process(expected_pid)
        .map_err(|e| ReattachUnverified(format!("无法查询监督器进程 {expected_pid} 身份：{e}")))?;
    let Some(proc_info) = actual else {
        return Err(ReattachUnverified(format!(
            "记录的脱离监督器 PID {expected_pid} 已不存在"
        )));
    };
    if proc_info.identity.started_micros != expected_started_micros {
        return Err(ReattachUnverified(format!(
            "监督器 PID {expected_pid} 已被其他进程复用（启动时间不匹配），拒绝连接且不发任何信号"
        )));
    }
    Ok(())
}

async fn connect_and_verify_peer(
    platform: &impl Platform,
    req: &ReattachRequest,
) -> Result<UnixStream, ReattachUnverified> {
    let stream = tokio::time::timeout(CONNECT_TIMEOUT, UnixStream::connect(&req.socket_path))
        .await
        .map_err(|_| ReattachUnverified("连接脱离监督器 socket 超时".into()))?
        .map_err(|e| ReattachUnverified(format!("无法连接脱离监督器 socket：{e}")))?;
    let peer = unix_peer_identity(stream.as_fd())
        .map_err(|e| ReattachUnverified(format!("无法取得脱离 socket 对端进程凭据：{e}")))?;
    if peer.uid != effective_user_id() {
        return Err(ReattachUnverified(format!(
            "脱离 socket 对端 UID（{}）与当前用户不符，拒绝重连",
            peer.uid
        )));
    }
    if peer.pid != req.expected_supervisor_pid {
        return Err(ReattachUnverified(format!(
            "脱离 socket 对端 PID（{}）与预期监督器 PID（{}）不符，拒绝连接且不发信号",
            peer.pid, req.expected_supervisor_pid
        )));
    }
    // 连接建立后二次核验启动微秒，封闭 connect 窗口内的 PID 复用竞态。
    verify_running_identity(platform, peer.pid, req.expected_supervisor_started_micros)?;
    Ok(stream)
}

async fn read_detach_hello(
    reader: &mut BufReader<tokio::net::unix::OwnedReadHalf>,
    expected_job_id: &str,
) -> Result<u32, ReattachUnverified> {
    let frame = read_frame(reader, HELLO_TIMEOUT, "等待脱离监督器协议宣告").await?;
    match frame {
        SupervisorFrame::DetachHello {
            job_id,
            protocol_version,
        } => {
            if job_id != expected_job_id {
                return Err(ReattachUnverified(format!(
                    "脱离监督器宣告的 job_id（{job_id}）与预期（{expected_job_id}）不符"
                )));
            }
            Ok(protocol_version)
        }
        other => Err(ReattachUnverified(format!(
            "脱离监督器首帧不是 DetachHello：{other:?}"
        ))),
    }
}

async fn read_frame(
    reader: &mut BufReader<tokio::net::unix::OwnedReadHalf>,
    timeout: Duration,
    stage: &str,
) -> Result<SupervisorFrame, ReattachUnverified> {
    let mut line = String::new();
    let n = tokio::time::timeout(timeout, reader.read_line(&mut line))
        .await
        .map_err(|_| ReattachUnverified(format!("{stage}超时")))?
        .map_err(|e| ReattachUnverified(format!("{stage}读取失败：{e}")))?;
    if n == 0 {
        return Err(ReattachUnverified(format!("{stage}时对端已关闭连接")));
    }
    serde_json::from_str(&line)
        .map_err(|e| ReattachUnverified(format!("{stage}收到不合协议的帧：{e}")))
}
