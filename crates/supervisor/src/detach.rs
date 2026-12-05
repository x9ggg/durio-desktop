//! 单作业执行监督器的崩溃脱离存续、有界输出环形缓冲、两段式 token 轮换与离线到期守卫（票 176）。

use std::collections::VecDeque;
use std::os::fd::AsFd;
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use durio_platform::{Platform, effective_user_id, unix_peer_identity, validate_unix_socket_path};
use durio_protocol::PROTOCOL_VERSION;
use durio_protocol::supervisor::{
    BufferedChunk, ExecExit, OutputStream, ProcessCollection, SupervisorCommand, SupervisorFrame,
};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{Notify, mpsc};

use super::{Commands, Running, next_command, write_frame};

/// 宿主离线期间单作业脱离监督器的有界输出环形缓冲上限（4 MiB；溢出丢弃最旧字节并精确累计 `dropped_bytes`）。
pub(crate) const DETACH_BUFFER_LIMIT_BYTES: usize = 4 * 1024 * 1024;
/// 重连握手读取 `Reattach` 帧的超时上限。
const REATTACH_HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);
/// 已退出或 `stop_only` 回报完 `Reattached` 后等待宿主落盘后确认（`CommitTokenRotation`）的宽限。
const FINAL_REPORT_GRACE: Duration = Duration::from_secs(5);
/// `stop_only` 重连停止运行中子进程时的宽限。
const STOP_ONLY_GRACE: Duration = Duration::from_secs(2);

/// 有界字节环形缓冲：仅在宿主断连离线期间缓冲输出，溢出时从队头丢弃并累计 `dropped_bytes`。
#[derive(Debug)]
pub(crate) struct OutputRing {
    limit: usize,
    chunks: VecDeque<BufferedChunk>,
    bytes: usize,
    dropped_bytes: u64,
}

impl OutputRing {
    pub(crate) fn new(limit: usize) -> Self {
        Self {
            limit,
            chunks: VecDeque::new(),
            bytes: 0,
            dropped_bytes: 0,
        }
    }

    pub(crate) fn push(&mut self, stream: OutputStream, data: Vec<u8>) {
        if data.is_empty() {
            return;
        }
        if self.limit == 0 {
            self.dropped_bytes = self.dropped_bytes.saturating_add(data.len() as u64);
            return;
        }
        if data.len() >= self.limit {
            self.dropped_bytes = self
                .dropped_bytes
                .saturating_add(self.bytes as u64)
                .saturating_add((data.len() - self.limit) as u64);
            self.chunks.clear();
            let start = data.len() - self.limit;
            self.chunks.push_back(BufferedChunk {
                stream,
                data: data[start..].to_vec(),
            });
            self.bytes = self.limit;
            return;
        }
        let mut overflow = (self.bytes + data.len()).saturating_sub(self.limit);
        while overflow > 0 {
            let Some(front) = self.chunks.front_mut() else {
                break;
            };
            if front.data.len() <= overflow {
                let removed = front.data.len();
                self.chunks.pop_front();
                self.bytes -= removed;
                self.dropped_bytes = self.dropped_bytes.saturating_add(removed as u64);
                overflow -= removed;
            } else {
                front.data.drain(..overflow);
                self.bytes -= overflow;
                self.dropped_bytes = self.dropped_bytes.saturating_add(overflow as u64);
                overflow = 0;
            }
        }
        self.bytes += data.len();
        self.chunks.push_back(BufferedChunk { stream, data });
    }

    pub(crate) fn take(&mut self) -> (Vec<BufferedChunk>, u64) {
        let chunks = self.chunks.drain(..).collect();
        let dropped = self.dropped_bytes;
        self.bytes = 0;
        self.dropped_bytes = 0;
        (chunks, dropped)
    }
}

/// 单作业监督器内追踪的权威运行态与退出事实。
#[derive(Debug, Clone)]
pub(crate) struct TrackedExec {
    pub exec_id: u64,
    pub leader: u32,
    pub started_micros: Option<u64>,
    pub alive: bool,
    pub suspended: bool,
    pub exit: Option<ExecExit>,
    pub collection: Option<ProcessCollection>,
}

/// 原子切换输出通道时拍下的快照，保证离线缓冲与后续实时输出零重复、零缺口。
pub(crate) struct ReattachSnapshot {
    pub exec_id: u64,
    pub leader: u32,
    pub started_micros: Option<u64>,
    pub alive: bool,
    pub suspended: bool,
    pub exit: Option<ExecExit>,
    pub collection: Option<ProcessCollection>,
    pub buffered_output: Vec<BufferedChunk>,
    pub dropped_bytes: u64,
}

struct HubState {
    attached_high: Option<mpsc::UnboundedSender<SupervisorFrame>>,
    attached_normal: Option<mpsc::UnboundedSender<SupervisorFrame>>,
    ring: OutputRing,
    tracked: Option<TrackedExec>,
    exit_written: bool,
}

/// 连接态与脱离态共用的帧汇聚中心：连接在时直发，离线时在有界环形缓冲保留输出并保存退出／收束事实。
#[derive(Clone)]
pub(crate) struct FrameHub {
    state: Arc<Mutex<HubState>>,
    exit_notify: Arc<Notify>,
}

impl FrameHub {
    pub(crate) fn new(
        high: mpsc::UnboundedSender<SupervisorFrame>,
        normal: mpsc::UnboundedSender<SupervisorFrame>,
    ) -> Self {
        Self {
            state: Arc::new(Mutex::new(HubState {
                attached_high: Some(high),
                attached_normal: Some(normal),
                ring: OutputRing::new(DETACH_BUFFER_LIMIT_BYTES),
                tracked: None,
                exit_written: false,
            })),
            exit_notify: Arc::new(Notify::new()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, HubState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn send_high(&self, frame: SupervisorFrame) {
        let mut state = self.lock();
        match &frame {
            SupervisorFrame::Suspended { exec_id } => {
                if let Some(tracked) = state.tracked.as_mut()
                    && tracked.exec_id == *exec_id
                {
                    tracked.suspended = true;
                }
            }
            SupervisorFrame::Resumed { exec_id } => {
                if let Some(tracked) = state.tracked.as_mut()
                    && tracked.exec_id == *exec_id
                {
                    tracked.suspended = false;
                }
            }
            _ => {}
        }
        if let Some(tx) = &state.attached_high
            && tx.send(frame).is_err()
        {
            state.attached_high = None;
        }
    }

    pub(crate) fn send_normal(&self, frame: SupervisorFrame) -> bool {
        let mut notify_exit = false;
        let sent;
        {
            let mut state = self.lock();
            match &frame {
                SupervisorFrame::Started {
                    exec_id,
                    leader,
                    started_micros,
                } => {
                    state.tracked = Some(TrackedExec {
                        exec_id: *exec_id,
                        leader: *leader,
                        started_micros: *started_micros,
                        alive: true,
                        suspended: false,
                        exit: None,
                        collection: None,
                    });
                }
                SupervisorFrame::Exited {
                    exec_id,
                    exit,
                    collection,
                } => {
                    if let Some(tracked) = state.tracked.as_mut()
                        && tracked.exec_id == *exec_id
                    {
                        tracked.alive = false;
                        tracked.suspended = false;
                        tracked.exit = *exit;
                        tracked.collection = Some(collection.clone());
                    }
                    notify_exit = true;
                }
                SupervisorFrame::StartFailed { exec_id, .. } => {
                    if let Some(tracked) = state.tracked.as_mut()
                        && tracked.exec_id == *exec_id
                    {
                        tracked.alive = false;
                        tracked.suspended = false;
                    }
                    notify_exit = true;
                }
                _ => {}
            }
            let unsent = if let Some(tx) = &state.attached_normal {
                match tx.send(frame) {
                    Ok(()) => None,
                    Err(mpsc::error::SendError(unsent)) => {
                        state.attached_normal = None;
                        Some(unsent)
                    }
                }
            } else {
                Some(frame)
            };
            sent = unsent.is_none();
            if let Some(SupervisorFrame::Output { stream, data, .. }) = unsent {
                state.ring.push(stream, data);
            }
        }
        if notify_exit {
            self.exit_notify.notify_waiters();
        }
        sent
    }

    pub(crate) fn mark_exit_written(&self) {
        self.lock().exit_written = true;
    }

    pub(crate) fn is_exit_written(&self) -> bool {
        self.lock().exit_written
    }

    /// 连接断开或写出失败时原子切回离线态，将失败帧与通道中未发出的 `Output` 按原始顺序回填至环形缓冲，
    /// 保留已累计的 `dropped_bytes` 且不丢弃在途输出（票 176）。
    pub(crate) fn detach_and_rebuffer(
        &self,
        failed_frame: Option<SupervisorFrame>,
        mut rx: mpsc::UnboundedReceiver<SupervisorFrame>,
    ) {
        let mut state = self.lock();
        state.attached_high = None;
        state.attached_normal = None;
        let (later_chunks, later_dropped) = state.ring.take();
        if let Some(SupervisorFrame::Output { stream, data, .. }) = failed_frame {
            state.ring.push(stream, data);
        }
        while let Ok(frame) = rx.try_recv() {
            if let SupervisorFrame::Output { stream, data, .. } = frame {
                state.ring.push(stream, data);
            }
        }
        state.ring.dropped_bytes = state.ring.dropped_bytes.saturating_add(later_dropped);
        for chunk in later_chunks {
            state.ring.push(chunk.stream, chunk.data);
        }
    }

    /// `Reattached` 写出失败或宿主未完成落盘确认即断开时，原子恢复快照中的 `buffered_output` 与 `dropped_bytes`，
    /// 排在 `normal_rx` 与后续离线缓冲之前，保证二次重连零丢输出、零丢失截断计数（票 176）。
    pub(crate) fn restore_and_rebuffer(
        &self,
        buffered_output: Vec<BufferedChunk>,
        dropped_bytes: u64,
        mut normal_rx: mpsc::UnboundedReceiver<SupervisorFrame>,
    ) {
        let mut state = self.lock();
        state.attached_high = None;
        state.attached_normal = None;
        let (later_chunks, later_dropped) = state.ring.take();
        state.ring.dropped_bytes = dropped_bytes;
        for chunk in buffered_output {
            state.ring.push(chunk.stream, chunk.data);
        }
        while let Ok(frame) = normal_rx.try_recv() {
            if let SupervisorFrame::Output { stream, data, .. } = frame {
                state.ring.push(stream, data);
            }
        }
        state.ring.dropped_bytes = state.ring.dropped_bytes.saturating_add(later_dropped);
        for chunk in later_chunks {
            state.ring.push(chunk.stream, chunk.data);
        }
    }

    pub(crate) fn detach(&self) {
        let mut state = self.lock();
        state.attached_high = None;
        state.attached_normal = None;
    }

    pub(crate) fn tracked_exec_id_if_alive(&self) -> Option<u64> {
        let state = self.lock();
        state
            .tracked
            .as_ref()
            .filter(|t| t.alive)
            .map(|t| t.exec_id)
    }

    pub(crate) async fn wait_until_exited(&self) {
        loop {
            let notified = self.exit_notify.notified();
            if self.tracked_exec_id_if_alive().is_none() {
                return;
            }
            notified.await;
        }
    }

    /// 在同一锁内拍下快照（并清空环形缓冲），若进程仍存活则原子切入新连接的帧发送端。
    pub(crate) fn snapshot_and_maybe_attach(
        &self,
        high: mpsc::UnboundedSender<SupervisorFrame>,
        normal: mpsc::UnboundedSender<SupervisorFrame>,
        attach_if_alive: bool,
    ) -> Option<ReattachSnapshot> {
        let mut state = self.lock();
        let tracked = state.tracked.clone()?;
        let (buffered_output, dropped_bytes) = state.ring.take();
        if attach_if_alive && tracked.alive {
            state.attached_high = Some(high);
            state.attached_normal = Some(normal);
        }
        Some(ReattachSnapshot {
            exec_id: tracked.exec_id,
            leader: tracked.leader,
            started_micros: tracked.started_micros,
            alive: tracked.alive,
            suspended: tracked.suspended,
            exit: tracked.exit,
            collection: tracked.collection,
            buffered_output,
            dropped_bytes,
        })
    }
}

#[derive(Debug, Clone)]
struct PendingRotation {
    tx_id: String,
    next_token_sha256: String,
    next_generation: u64,
}

/// 纯令牌轮换与验证状态机（独立可单元测试，覆盖二次崩溃幂等与旧令牌退役）。
#[derive(Debug, Clone)]
pub(crate) struct TokenAuth {
    job_id: String,
    current_token_sha256: String,
    current_generation: u64,
    pending: Option<PendingRotation>,
}

impl TokenAuth {
    pub(crate) fn new(
        job_id: String,
        token_sha256: String,
        generation: u64,
    ) -> Result<Self, String> {
        if !is_sha256_hex(&token_sha256) {
            return Err("重连令牌摘要必须是 64 位小写十六进制 SHA-256".into());
        }
        Ok(Self {
            job_id,
            current_token_sha256: token_sha256,
            current_generation: generation,
            pending: None,
        })
    }

    pub(crate) fn verify_reattach(
        &mut self,
        job_id: &str,
        token: &str,
        next_token_sha256: &str,
        next_generation: u64,
        tx_id: &str,
        stop_only: bool,
    ) -> Result<(), String> {
        if job_id != self.job_id {
            return Err("重连目标 job_id 与本监督器不匹配".into());
        }
        if !stop_only && !is_sha256_hex(next_token_sha256) {
            return Err("候选重连令牌摘要格式非法".into());
        }
        let presented_sha = sha256_hex(token.as_bytes());

        // 1. 宿主携带已落盘的新令牌重连（上次在 CommitTokenRotation 到达前二次崩溃）：立刻晋升并作废旧令牌。
        if let Some(pending) = self.pending.as_ref()
            && ct_eq(
                presented_sha.as_bytes(),
                pending.next_token_sha256.as_bytes(),
            )
        {
            self.current_token_sha256 = pending.next_token_sha256.clone();
            self.current_generation = pending.next_generation;
            self.pending = None;
            return self.stage_next(next_token_sha256, next_generation, tx_id, stop_only);
        }

        // 2. 宿主携带当前令牌重连：首次或二次崩溃后对同一/新事务幂等重入。
        if ct_eq(
            presented_sha.as_bytes(),
            self.current_token_sha256.as_bytes(),
        ) {
            if !stop_only
                && let Some(pending) = self.pending.as_ref()
                && pending.tx_id == tx_id
                && ct_eq(
                    pending.next_token_sha256.as_bytes(),
                    next_token_sha256.as_bytes(),
                )
                && pending.next_generation == next_generation
            {
                return Ok(());
            }
            return self.stage_next(next_token_sha256, next_generation, tx_id, stop_only);
        }

        Err("重连令牌校验失败".into())
    }

    fn stage_next(
        &mut self,
        next_token_sha256: &str,
        next_generation: u64,
        tx_id: &str,
        stop_only: bool,
    ) -> Result<(), String> {
        if stop_only {
            return Ok(());
        }
        if next_generation <= self.current_generation {
            return Err(format!(
                "候选令牌代次 {next_generation} 必须大于当前代次 {}",
                self.current_generation
            ));
        }
        self.pending = Some(PendingRotation {
            tx_id: tx_id.to_owned(),
            next_token_sha256: next_token_sha256.to_owned(),
            next_generation,
        });
        Ok(())
    }

    pub(crate) fn commit(&mut self, job_id: &str, tx_id: &str) -> Result<(), String> {
        if job_id != self.job_id {
            return Err("CommitTokenRotation 目标 job_id 不匹配".into());
        }
        if let Some(pending) = self.pending.take() {
            if pending.tx_id != tx_id {
                let expected = pending.tx_id.clone();
                self.pending = Some(pending);
                return Err(format!(
                    "CommitTokenRotation tx_id 不匹配（收到 {tx_id}，预期 {expected}）"
                ));
            }
            self.current_token_sha256 = pending.next_token_sha256;
            self.current_generation = pending.next_generation;
        }
        Ok(())
    }
}

struct ArmedDetach {
    auth: TokenAuth,
    listen_socket: PathBuf,
    listener: UnixListener,
    grant_expires_at_ms: Option<u64>,
    expiry_triggered: bool,
}

impl ArmedDetach {
    fn cleanup_socket(&self) {
        remove_socket_no_follow(&self.listen_socket);
    }
}

#[derive(Default)]
pub(crate) struct DetachState {
    armed: Option<ArmedDetach>,
}

impl DetachState {
    pub(crate) fn is_armed(&self) -> bool {
        self.armed.is_some()
    }

    pub(crate) fn enable(
        &mut self,
        job_id: String,
        listen_socket: String,
        token_sha256: String,
        generation: u64,
        grant_expires_at_ms: Option<u64>,
    ) -> SupervisorFrame {
        match self.try_enable(
            &job_id,
            &listen_socket,
            token_sha256,
            generation,
            grant_expires_at_ms,
        ) {
            Ok((supervisor_pid, supervisor_started_micros)) => SupervisorFrame::DetachReady {
                job_id,
                supervisor_pid,
                supervisor_started_micros,
                protocol_version: PROTOCOL_VERSION,
            },
            Err(detail) => SupervisorFrame::DetachFailed { job_id, detail },
        }
    }

    fn try_enable(
        &mut self,
        job_id: &str,
        listen_socket: &str,
        token_sha256: String,
        generation: u64,
        grant_expires_at_ms: Option<u64>,
    ) -> Result<(u32, Option<u64>), String> {
        if self.armed.is_some() {
            return Err("该监督器已处于崩溃脱离待命状态".into());
        }
        let path = PathBuf::from(listen_socket);
        validate_unix_socket_path(&path).map_err(|e| e.to_string())?;
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .ok_or_else(|| "脱离监听路径缺少上级目录".to_owned())?;
        let parent_meta = std::fs::symlink_metadata(parent)
            .map_err(|e| format!("无法核验脱离监听上级目录 {}：{e}", parent.display()))?;
        if !parent_meta.file_type().is_dir() {
            return Err(format!(
                "脱离监听上级路径不是实体目录（拒绝跟随符号链接）：{}",
                parent.display()
            ));
        }
        // 绝不盲删已有 socket／文件／符号链接，避免误删活作业或其他进程占用的路径。
        match std::fs::symlink_metadata(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Ok(_) => {
                return Err(format!("脱离监听路径已存在，拒绝覆盖：{}", path.display()));
            }
            Err(e) => return Err(format!("无法核验脱离监听路径 {}：{e}", path.display())),
        }

        let auth = TokenAuth::new(job_id.to_owned(), token_sha256, generation)?;
        let listener = UnixListener::bind(&path)
            .map_err(|e| format!("无法绑定脱离监听 socket {}：{e}", path.display()))?;
        if let Err(e) = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)) {
            drop(listener);
            remove_socket_no_follow(&path);
            return Err(format!(
                "无法将脱离监听 socket {} 权限收紧为 0600：{e}",
                path.display()
            ));
        }
        let supervisor_pid = std::process::id();
        let supervisor_started_micros = durio_platform::current()
            .running_process(supervisor_pid)
            .ok()
            .flatten()
            .map(|p| p.identity.started_micros);
        self.armed = Some(ArmedDetach {
            auth,
            listen_socket: path,
            listener,
            grant_expires_at_ms,
            expiry_triggered: false,
        });
        Ok((supervisor_pid, supervisor_started_micros))
    }

    pub(crate) fn disable(&mut self, job_id: &str) {
        if self
            .armed
            .as_ref()
            .is_some_and(|armed| armed.auth.job_id == job_id)
            && let Some(armed) = self.armed.take()
        {
            armed.cleanup_socket();
        }
    }

    pub(crate) fn commit_rotation(
        &mut self,
        job_id: &str,
        tx_id: String,
    ) -> Option<SupervisorFrame> {
        let armed = self.armed.as_mut()?;
        match armed.auth.commit(job_id, &tx_id) {
            Ok(()) => Some(SupervisorFrame::TokenRotationCommitted {
                job_id: job_id.to_owned(),
                tx_id,
            }),
            Err(_) => None,
        }
    }

    /// 检查墙钟 `SystemTime` 是否已跨过 `grant_expires_at_ms`（不受 macOS 休眠冻结单调时钟影响）。
    pub(crate) fn check_and_mark_expired(&mut self) -> bool {
        self.check_and_mark_expired_at(now_epoch_ms())
    }

    pub(crate) fn check_and_mark_expired_at(&mut self, now_ms: u64) -> bool {
        let Some(armed) = self.armed.as_mut() else {
            return false;
        };
        if armed.expiry_triggered {
            return false;
        }
        if armed
            .grant_expires_at_ms
            .is_some_and(|deadline| now_ms >= deadline)
        {
            armed.expiry_triggered = true;
            return true;
        }
        false
    }

    pub(crate) async fn accept(&self) -> std::io::Result<UnixStream> {
        let armed = self.armed.as_ref().expect("accept 仅在 armed 状态下调用");
        let (stream, _) = armed.listener.accept().await?;
        Ok(stream)
    }

    pub(crate) fn disarm_and_cleanup(&mut self) {
        if let Some(armed) = self.armed.take() {
            armed.cleanup_socket();
        }
    }
}

/// 离线脱离态接受一次连接后的结局。
pub(crate) enum DetachedAcceptOutcome {
    /// 认证失败或连接中断，继续在脱离监听循环等待合法宿主重连。
    Rejected,
    /// 认证成功且作业仍存活：切换回正常连接循环继续服务。
    Reattached {
        lines: Commands,
        write: tokio::net::unix::OwnedWriteHalf,
        high_outgoing: mpsc::UnboundedReceiver<SupervisorFrame>,
        outgoing: mpsc::UnboundedReceiver<SupervisorFrame>,
    },
    /// 作业已自然退出或经 `stop_only` 收束并已回报最终 `Reattached`，监督器应清理并退出。
    FinishedAndExit,
}

/// 处理脱离 socket 上的单次连接：核验同 UID -> 发 `DetachHello` -> 读并验 `Reattach` -> 原子交接或收束退出。
pub(crate) async fn handle_detached_connection(
    stream: UnixStream,
    detach: &mut DetachState,
    running: &Running,
    hub: &FrameHub,
    commands: &mut tokio::task::JoinSet<()>,
) -> DetachedAcceptOutcome {
    let Some(job_id) = verify_detached_peer_and_job(&stream, detach) else {
        return DetachedAcceptOutcome::Rejected;
    };
    let (read, mut write) = stream.into_split();
    let hello = SupervisorFrame::DetachHello {
        job_id: job_id.clone(),
        protocol_version: PROTOCOL_VERSION,
    };
    if write_frame(&mut write, &hello).await.is_err() {
        return DetachedAcceptOutcome::Rejected;
    }

    let mut lines = BufReader::new(read).lines();
    let Some(req) = read_and_authenticate_reattach(&mut lines, &mut write, detach, &job_id).await
    else {
        return DetachedAcceptOutcome::Rejected;
    };

    prepare_reattach_exec_state(req.stop_only, running, hub, commands).await;

    let (high_tx, high_rx) = mpsc::unbounded_channel();
    let (normal_tx, normal_rx) = mpsc::unbounded_channel();
    let Some(snapshot) = hub.snapshot_and_maybe_attach(high_tx, normal_tx, !req.stop_only) else {
        let _ = write_frame(
            &mut write,
            &SupervisorFrame::ReattachRejected {
                job_id: req.job_id,
                detail: "脱离监督器没有正在追踪的作业实例".into(),
            },
        )
        .await;
        return DetachedAcceptOutcome::Rejected;
    };

    let alive = snapshot.alive;
    let req_job_id = req.job_id.clone();
    let req_tx_id = req.tx_id.clone();
    let frame = SupervisorFrame::Reattached {
        job_id: req.job_id,
        exec_id: snapshot.exec_id,
        leader: snapshot.leader,
        started_micros: snapshot.started_micros,
        alive,
        suspended: snapshot.suspended,
        exit: snapshot.exit,
        collection: snapshot.collection,
        buffered_output: snapshot.buffered_output,
        dropped_bytes: snapshot.dropped_bytes,
        tx_id: req.tx_id,
    };
    if write_frame(&mut write, &frame).await.is_err() {
        if let SupervisorFrame::Reattached {
            buffered_output,
            dropped_bytes,
            ..
        } = frame
        {
            hub.restore_and_rebuffer(buffered_output, dropped_bytes, normal_rx);
        }
        return DetachedAcceptOutcome::Rejected;
    }

    if alive && !req.stop_only {
        return DetachedAcceptOutcome::Reattached {
            lines,
            write,
            high_outgoing: high_rx,
            outgoing: normal_rx,
        };
    }

    // 已退出或 stop_only：必须等待宿主将退出事实与离线输出成功写入 core.db 后发来匹配的
    // CommitTokenRotation 才清理脱离 socket 并退出；若宿主在写库前断开／失败／超时，
    // 恢复快照缓冲并继续留在脱离监听循环等待重试，避免永久丢失退出码与离线输出（票 176）。
    match tokio::time::timeout(FINAL_REPORT_GRACE, next_command(&mut lines)).await {
        Ok(Ok(SupervisorCommand::CommitTokenRotation {
            job_id: commit_job,
            tx_id: commit_tx,
        })) if commit_job == req_job_id && commit_tx == req_tx_id => {
            if let Some(ack) = detach.commit_rotation(&commit_job, commit_tx) {
                let _ = write_frame(&mut write, &ack).await;
            }
            detach.disarm_and_cleanup();
            DetachedAcceptOutcome::FinishedAndExit
        }
        _ => {
            if let SupervisorFrame::Reattached {
                buffered_output,
                dropped_bytes,
                ..
            } = frame
            {
                hub.restore_and_rebuffer(buffered_output, dropped_bytes, normal_rx);
            }
            DetachedAcceptOutcome::Rejected
        }
    }
}

struct AuthenticatedReattach {
    job_id: String,
    tx_id: String,
    stop_only: bool,
}

fn verify_detached_peer_and_job(stream: &UnixStream, detach: &DetachState) -> Option<String> {
    let peer = unix_peer_identity(stream.as_fd()).ok()?;
    if peer.uid != effective_user_id() {
        return None;
    }
    detach.armed.as_ref().map(|a| a.auth.job_id.clone())
}

async fn read_and_authenticate_reattach(
    lines: &mut tokio::io::Lines<BufReader<tokio::net::unix::OwnedReadHalf>>,
    write: &mut tokio::net::unix::OwnedWriteHalf,
    detach: &mut DetachState,
    job_id: &str,
) -> Option<AuthenticatedReattach> {
    let Ok(Ok(command)) =
        tokio::time::timeout(REATTACH_HANDSHAKE_TIMEOUT, next_command(lines)).await
    else {
        return None;
    };
    let SupervisorCommand::Reattach {
        job_id: req_job_id,
        token,
        next_token_sha256,
        next_generation,
        tx_id,
        stop_only,
    } = command
    else {
        let _ = write_frame(
            write,
            &SupervisorFrame::ReattachRejected {
                job_id: job_id.to_owned(),
                detail: "脱离重连握手阶段只接受 Reattach 命令".into(),
            },
        )
        .await;
        return None;
    };
    if let Err(detail) = detach.armed.as_mut().expect("armed").auth.verify_reattach(
        &req_job_id,
        &token,
        &next_token_sha256,
        next_generation,
        &tx_id,
        stop_only,
    ) {
        let _ = write_frame(
            write,
            &SupervisorFrame::ReattachRejected {
                job_id: req_job_id,
                detail,
            },
        )
        .await;
        return None;
    }
    Some(AuthenticatedReattach {
        job_id: req_job_id,
        tx_id,
        stop_only,
    })
}

async fn prepare_reattach_exec_state(
    stop_only: bool,
    running: &Running,
    hub: &FrameHub,
    commands: &mut tokio::task::JoinSet<()>,
) {
    if stop_only {
        if let Some(exec_id) = hub.tracked_exec_id_if_alive() {
            running.stop(exec_id, STOP_ONLY_GRACE, true);
        }
        hub.wait_until_exited().await;
        while commands.join_next().await.is_some() {}
    } else if hub.tracked_exec_id_if_alive().is_none() {
        // 宿主宕机期间主进程已自然退出：等全部输出与收束任务结束，交出真实结局。
        while commands.join_next().await.is_some() {}
    }
}

fn remove_socket_no_follow(path: &Path) {
    if let Ok(meta) = std::fs::symlink_metadata(path)
        && (meta.file_type().is_socket() || meta.file_type().is_file())
    {
        let _ = std::fs::remove_file(path);
    }
}

pub(crate) fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_ring_bounds_memory_and_counts_dropped_bytes_precisely() {
        let mut ring = OutputRing::new(10);
        ring.push(OutputStream::Stdout, b"123456".to_vec());
        ring.push(OutputStream::Stderr, b"abcdef".to_vec()); // total 12 -> drop 2 ("12")
        let (chunks, dropped) = ring.take();
        assert_eq!(dropped, 2);
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[0].stream, OutputStream::Stdout);
        assert_eq!(chunks[0].data, b"3456");
        assert_eq!(chunks[1].stream, OutputStream::Stderr);
        assert_eq!(chunks[1].data, b"abcdef");

        // Single chunk larger than limit keeps trailing limit bytes and counts exact drop.
        ring.push(OutputStream::Terminal, b"0123456789ABCDEF".to_vec());
        let (chunks, dropped) = ring.take();
        assert_eq!(dropped, 6);
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].data, b"6789ABCDEF");
    }

    #[test]
    fn token_auth_handles_double_crash_idempotency_and_revokes_old_token_on_commit() {
        let t1 = "tok-gen-1";
        let t2 = "tok-gen-2";
        let t3 = "tok-gen-3";
        let mut auth = TokenAuth::new("job-1".into(), sha256_hex(t1.as_bytes()), 1).unwrap();

        // Wrong token fails.
        assert!(
            auth.verify_reattach(
                "job-1",
                "wrong",
                &sha256_hex(t2.as_bytes()),
                2,
                "tx1",
                false
            )
            .is_err()
        );
        // Equal generation (next_generation == current_generation) must be rejected.
        assert!(
            auth.verify_reattach("job-1", t1, &sha256_hex(t2.as_bytes()), 1, "tx-eq", false)
                .is_err()
        );
        // First reattach stages pending rotation.
        auth.verify_reattach("job-1", t1, &sha256_hex(t2.as_bytes()), 2, "tx1", false)
            .unwrap();
        // Second crash BEFORE finalize: idempotent retry with t1 & same tx1 succeeds.
        auth.verify_reattach("job-1", t1, &sha256_hex(t2.as_bytes()), 2, "tx1", false)
            .unwrap();
        // Second crash AFTER host persisted t2 but BEFORE CommitTokenRotation: presenting t2 succeeds & promotes!
        auth.verify_reattach("job-1", t2, &sha256_hex(t3.as_bytes()), 3, "tx2", false)
            .unwrap();
        // Old t1 is already revoked now!
        assert!(
            auth.verify_reattach("job-1", t1, &sha256_hex(t3.as_bytes()), 4, "tx3", false)
                .is_err()
        );
        // Commit tx2 revokes t2 permanently.
        auth.commit("job-1", "tx2").unwrap();
        assert!(
            auth.verify_reattach("job-1", t2, &sha256_hex(b"tok-gen-4"), 4, "tx4", false)
                .is_err()
        );
        // t3 works.
        auth.verify_reattach("job-1", t3, &sha256_hex(b"tok-gen-4"), 4, "tx4", false)
            .unwrap();
    }

    #[tokio::test]
    async fn detach_state_expires_at_exact_wall_clock_boundary() {
        let dir = tempfile::Builder::new()
            .prefix("d-exp-")
            .tempdir_in("/tmp")
            .unwrap();
        let sock = dir.path().join("0123456789abcdef.sock");
        let mut state = DetachState::default();
        let frame = state.enable(
            "job-exp".into(),
            sock.display().to_string(),
            sha256_hex(b"tok"),
            1,
            Some(10_000),
        );
        assert!(matches!(frame, SupervisorFrame::DetachReady { .. }));
        assert!(!state.check_and_mark_expired_at(9_999));
        assert!(
            state.check_and_mark_expired_at(10_000),
            "exact wall-clock deadline now_ms == grant_expires_at_ms must trigger expiry"
        );
        assert!(!state.check_and_mark_expired_at(10_001));
        state.disarm_and_cleanup();
    }

    #[test]
    fn frame_hub_restore_and_detach_rebuffer_preserve_order_and_dropped_bytes() {
        let (high_tx, _high_rx) = mpsc::unbounded_channel();
        let (normal_tx, normal_rx) = mpsc::unbounded_channel();
        let hub = FrameHub::new(high_tx, normal_tx);
        hub.send_normal(SupervisorFrame::Started {
            exec_id: 1,
            leader: 42,
            started_micros: Some(100),
        });
        hub.send_normal(SupervisorFrame::Output {
            exec_id: 1,
            stream: OutputStream::Stdout,
            data: b"queued-1-".to_vec(),
        });
        hub.send_normal(SupervisorFrame::Output {
            exec_id: 1,
            stream: OutputStream::Stdout,
            data: b"queued-2".to_vec(),
        });
        // Simulate write failure on failed_frame with queued Output still in normal_rx.
        hub.detach_and_rebuffer(
            Some(SupervisorFrame::Output {
                exec_id: 1,
                stream: OutputStream::Stdout,
                data: b"failed-0-".to_vec(),
            }),
            normal_rx,
        );
        // More offline output arrives while detached.
        hub.send_normal(SupervisorFrame::Output {
            exec_id: 1,
            stream: OutputStream::Stdout,
            data: b"-offline-3".to_vec(),
        });
        // Take snapshot, then simulate write_frame failure with new normal_rx frames & prior dropped_bytes.
        let (h2, _h2r) = mpsc::unbounded_channel();
        let (n2, n2r) = mpsc::unbounded_channel();
        let snap = hub.snapshot_and_maybe_attach(h2, n2, true).unwrap();
        let snap_text: String = snap
            .buffered_output
            .iter()
            .map(|c| String::from_utf8_lossy(&c.data).into_owned())
            .collect();
        assert_eq!(snap_text, "failed-0-queued-1-queued-2-offline-3");
        // Live output emitted into n2 before write_frame failed.
        hub.send_normal(SupervisorFrame::Output {
            exec_id: 1,
            stream: OutputStream::Stdout,
            data: b"-live-4".to_vec(),
        });
        hub.restore_and_rebuffer(snap.buffered_output, 123, n2r);

        let (h3, _h3r) = mpsc::unbounded_channel();
        let (n3, _n3r) = mpsc::unbounded_channel();
        let snap2 = hub.snapshot_and_maybe_attach(h3, n3, true).unwrap();
        let snap2_text: String = snap2
            .buffered_output
            .iter()
            .map(|c| String::from_utf8_lossy(&c.data).into_owned())
            .collect();
        assert_eq!(snap2_text, "failed-0-queued-1-queued-2-offline-3-live-4");
        assert_eq!(snap2.dropped_bytes, 123);
    }
}
