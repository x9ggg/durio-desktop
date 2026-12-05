//! 票 176 执行监督器崩溃脱离存续、有界环形缓冲、两段式 token 轮换、离线到期自动停止与撤防测试。
//! 全部真实拉起 `durio-supervisor` 二进制并带进程组清理守卫，零孤儿进程残留。

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use durio_platform::{Platform, unix_peer_identity};
use durio_protocol::PROTOCOL_VERSION;
use durio_protocol::supervisor::{
    BufferedChunk, ENV_SUPERVISOR_RUN, ENV_SUPERVISOR_SOCKET, ENV_SUPERVISOR_TOKEN, ExecExit,
    ExecutionGrant, ProcessCollection, ProcessCommand, SupervisorCommand, SupervisorFrame,
};
use sha2::{Digest, Sha256};
use std::os::fd::AsFd;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{UnixListener, UnixStream};

const TOKEN: &str = "synthetic-detach-boot-token";

fn sha256_hex(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn coverage_env() -> Option<(&'static str, std::ffi::OsString)> {
    std::env::var_os("LLVM_PROFILE_FILE").map(|v| ("LLVM_PROFILE_FILE", v))
}

/// 保证测试结束或 panic 时回收监督器与其子进程，不留孤儿进程。
struct ProcessGuard {
    pids: Vec<u32>,
}

impl ProcessGuard {
    fn new() -> Self {
        Self { pids: Vec::new() }
    }

    fn track(&mut self, pid: u32) {
        if !self.pids.contains(&pid) {
            self.pids.push(pid);
        }
    }
}

impl Drop for ProcessGuard {
    fn drop(&mut self) {
        let platform = durio_platform::current();
        for &pid in self.pids.iter().rev() {
            let _ = platform.signal_process_group(pid, durio_platform::GroupSignal::Kill);
            let _ = std::process::Command::new("/bin/kill")
                .args(["-9", &pid.to_string()])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
}

struct DetachHost {
    _dir: tempfile::TempDir,
    root: PathBuf,
    work: PathBuf,
    jobs_dir: PathBuf,
    child: Option<tokio::process::Child>,
    supervisor_pid: u32,
    lines: Option<Lines<BufReader<OwnedReadHalf>>>,
    write: Option<OwnedWriteHalf>,
    guard: ProcessGuard,
}

impl DetachHost {
    /// 拉起带 `Stdio::piped()` stderr 的监督器（用于验证宿主关闭 stderr 管道后不会触发 EPIPE panic）。
    async fn start(pipe_stderr: bool) -> (Self, Option<tokio::process::ChildStderr>) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let socket = root.join("ctrl.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        let work = root.join("home/work");
        let jobs_dir = root.join("jobs");
        std::fs::create_dir_all(&work).unwrap();
        std::fs::create_dir_all(&jobs_dir).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&jobs_dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let mut cmd = tokio::process::Command::new(env!("CARGO_BIN_EXE_durio-supervisor"));
        cmd.env_clear()
            .env(ENV_SUPERVISOR_SOCKET, &socket)
            .env(ENV_SUPERVISOR_TOKEN, TOKEN)
            .env(ENV_SUPERVISOR_RUN, "job-run-1")
            .envs(coverage_env())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(if pipe_stderr {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .kill_on_drop(false);
        let mut child = cmd.spawn().unwrap();
        let supervisor_pid = child.id().expect("supervisor pid");
        let stderr = child.stderr.take();
        let mut guard = ProcessGuard::new();
        guard.track(supervisor_pid);

        let (stream, _) = tokio::time::timeout(Duration::from_secs(10), listener.accept())
            .await
            .expect("supervisor connects")
            .unwrap();
        let (read, write) = stream.into_split();
        let mut host = Self {
            _dir: dir,
            root,
            work,
            jobs_dir,
            child: Some(child),
            supervisor_pid,
            lines: Some(BufReader::new(read).lines()),
            write: Some(write),
            guard,
        };
        assert_eq!(
            host.next_frame().await,
            SupervisorFrame::Hello {
                protocol_version: PROTOCOL_VERSION,
                run_id: "job-run-1".into(),
                token: TOKEN.into(),
            }
        );
        host.send(SupervisorCommand::Welcome).await;
        (host, stderr)
    }

    fn grant(&self) -> ExecutionGrant {
        ExecutionGrant {
            read_write: vec![self.work.display().to_string()],
            read_only: vec![],
            home: self.root.join("home").display().to_string(),
            denied: vec![],
            mach_services: vec![],
            listen: vec![],
        }
    }

    fn spawn_shell(&self, exec_id: u64, script: &str) -> SupervisorCommand {
        SupervisorCommand::Spawn {
            exec_id,
            command: ProcessCommand::Shell {
                script: script.into(),
            },
            cwd: self.work.display().to_string(),
            env: vec![
                ("HOME".into(), self.root.join("home").display().to_string()),
                ("PATH".into(), "/usr/bin:/bin".into()),
            ],
            grant: self.grant(),
            terminal: None,
        }
    }

    async fn send(&mut self, command: SupervisorCommand) {
        let mut line = serde_json::to_vec(&command).unwrap();
        line.push(b'\n');
        self.write
            .as_mut()
            .expect("connected")
            .write_all(&line)
            .await
            .unwrap();
    }

    async fn next_frame(&mut self) -> SupervisorFrame {
        let line = tokio::time::timeout(
            Duration::from_secs(15),
            self.lines.as_mut().expect("connected").next_line(),
        )
        .await
        .expect("frame before timeout")
        .unwrap()
        .expect("stream open");
        serde_json::from_str(&line).unwrap()
    }

    async fn wait_started(&mut self) -> (u32, Option<u64>) {
        loop {
            match self.next_frame().await {
                SupervisorFrame::Started {
                    leader,
                    started_micros,
                    ..
                } => {
                    self.guard.track(leader);
                    return (leader, started_micros);
                }
                SupervisorFrame::Output { .. } => {}
                other => panic!("expected Started, got {other:?}"),
            }
        }
    }

    /// 模拟宿主突然崩溃（直接断开控制通道且不发 Stop）。
    fn simulate_host_crash(&mut self) {
        self.write.take();
        self.lines.take();
    }

    /// 连接到脱离 socket，验证 `LOCAL_PEERPID` 与 `DetachHello`，发送 `Reattach` 并返回首帧响应。
    async fn reattach(
        &mut self,
        socket: &Path,
        cmd: SupervisorCommand,
    ) -> (
        SupervisorFrame,
        Lines<BufReader<OwnedReadHalf>>,
        OwnedWriteHalf,
    ) {
        let stream = tokio::time::timeout(Duration::from_secs(5), UnixStream::connect(socket))
            .await
            .expect("connect within timeout")
            .expect("detached socket reachable");
        let peer = unix_peer_identity(stream.as_fd()).expect("peer cred");
        assert_eq!(peer.pid, self.supervisor_pid);

        let (read, mut write) = stream.into_split();
        let mut lines = BufReader::new(read).lines();
        let hello_line = tokio::time::timeout(Duration::from_secs(5), lines.next_line())
            .await
            .expect("hello timeout")
            .unwrap()
            .expect("hello frame");
        let hello: SupervisorFrame = serde_json::from_str(&hello_line).unwrap();
        assert!(matches!(
            hello,
            SupervisorFrame::DetachHello {
                protocol_version,
                ..
            } if protocol_version == PROTOCOL_VERSION
        ));

        let mut payload = serde_json::to_vec(&cmd).unwrap();
        payload.push(b'\n');
        write.write_all(&payload).await.unwrap();

        let reply_line = tokio::time::timeout(Duration::from_secs(10), lines.next_line())
            .await
            .expect("reattach reply timeout")
            .unwrap()
            .expect("reattach reply frame");
        let reply: SupervisorFrame = serde_json::from_str(&reply_line).unwrap();
        (reply, lines, write)
    }

    fn adopt_channel(&mut self, lines: Lines<BufReader<OwnedReadHalf>>, write: OwnedWriteHalf) {
        self.lines = Some(lines);
        self.write = Some(write);
    }
}

fn concat_chunks(chunks: &[BufferedChunk]) -> String {
    let mut all = Vec::new();
    for c in chunks {
        all.extend_from_slice(&c.data);
    }
    String::from_utf8_lossy(&all).into_owned()
}

#[tokio::test]
async fn armed_detached_supervisor_survives_host_eof_and_epipe_buffers_output_and_rotates_token() {
    let (mut host, stderr) = DetachHost::start(true).await;
    let marker = host.work.join("still_running.txt");
    let script = format!(
        "echo BEFORE_CRASH; sleep 0.4; echo DURING_CRASH_1; sleep 0.4; echo DURING_CRASH_2 > {}; echo DURING_CRASH_2; sleep 30",
        marker.display()
    );
    host.send(host.spawn_shell(1, &script)).await;
    let (leader, started_micros) = host.wait_started().await;

    let sock = host.jobs_dir.join("0123456789abcdef.sock");
    let t1 = "reattach-token-gen-1";
    let t2 = "reattach-token-gen-2";
    host.send(SupervisorCommand::EnableDetachOnCrash {
        job_id: "job-1".into(),
        listen_socket: sock.display().to_string(),
        token_sha256: sha256_hex(t1),
        generation: 1,
        grant_expires_at_ms: None,
    })
    .await;

    let ready = loop {
        match host.next_frame().await {
            frame @ SupervisorFrame::DetachReady { .. } => break frame,
            SupervisorFrame::Output { .. } => {}
            other => panic!("expected DetachReady, got {other:?}"),
        }
    };
    assert!(matches!(
        ready,
        SupervisorFrame::DetachReady {
            ref job_id,
            supervisor_pid,
            protocol_version,
            ..
        } if job_id == "job-1" && supervisor_pid == host.supervisor_pid && protocol_version == PROTOCOL_VERSION
    ));

    // 关闭宿主持有的 stderr 管道并模拟宿主直接崩溃断连：监督器不得因 EPIPE panic，且子进程继续存活。
    drop(stderr);
    host.simulate_host_crash();

    // 等子进程在宿主离线期间完成输出写入。
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while !marker.exists() && tokio::time::Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(marker.exists(), "detached child must survive host crash");
    assert!(
        durio_platform::current()
            .running_process(leader)
            .unwrap()
            .is_some(),
        "leader must remain alive while host is gone"
    );

    // 错误 token 必须被拒绝且不影响作业存活。
    let (bad, _, _) = host
        .reattach(
            &sock,
            SupervisorCommand::Reattach {
                job_id: "job-1".into(),
                token: "wrong-token".into(),
                next_token_sha256: sha256_hex(t2),
                next_generation: 2,
                tx_id: "tx-bad".into(),
                stop_only: false,
            },
        )
        .await;
    assert!(matches!(bad, SupervisorFrame::ReattachRejected { .. }));

    // 第一次 Reattach（simulate 2nd crash BEFORE CommitTokenRotation）：应成功并交出离线输出。
    let (reply1, lines1, write1) = host
        .reattach(
            &sock,
            SupervisorCommand::Reattach {
                job_id: "job-1".into(),
                token: t1.into(),
                next_token_sha256: sha256_hex(t2),
                next_generation: 2,
                tx_id: "tx-rot-1".into(),
                stop_only: false,
            },
        )
        .await;
    match reply1 {
        SupervisorFrame::Reattached {
            job_id,
            exec_id,
            leader: got_leader,
            started_micros: got_started,
            alive,
            suspended,
            buffered_output,
            tx_id,
            ..
        } => {
            assert_eq!(job_id, "job-1");
            assert_eq!(exec_id, 1);
            assert_eq!(got_leader, leader);
            assert_eq!(got_started, started_micros);
            assert!(alive);
            assert!(!suspended);
            assert_eq!(tx_id, "tx-rot-1");
            let text = concat_chunks(&buffered_output);
            assert!(
                text.contains("DURING_CRASH_2"),
                "buffered offline output missing: {text:?}"
            );
        }
        other => panic!("expected Reattached, got {other:?}"),
    }

    // 模拟二次崩溃（未发送 CommitTokenRotation 就断开）后幂等重试同一 tx_id。
    drop((lines1, write1));
    tokio::time::sleep(Duration::from_millis(100)).await;
    let (reply2, lines2, write2) = host
        .reattach(
            &sock,
            SupervisorCommand::Reattach {
                job_id: "job-1".into(),
                token: t1.into(),
                next_token_sha256: sha256_hex(t2),
                next_generation: 2,
                tx_id: "tx-rot-1".into(),
                stop_only: false,
            },
        )
        .await;
    assert!(matches!(
        reply2,
        SupervisorFrame::Reattached { alive: true, .. }
    ));

    // 提交 CommitTokenRotation 后，旧 token t1 必须立即作废。
    host.adopt_channel(lines2, write2);
    host.send(SupervisorCommand::CommitTokenRotation {
        job_id: "job-1".into(),
        tx_id: "tx-rot-1".into(),
    })
    .await;
    let committed = loop {
        match host.next_frame().await {
            frame @ SupervisorFrame::TokenRotationCommitted { .. } => break frame,
            SupervisorFrame::Output { .. } => {}
            other => panic!("expected TokenRotationCommitted, got {other:?}"),
        }
    };
    assert_eq!(
        committed,
        SupervisorFrame::TokenRotationCommitted {
            job_id: "job-1".into(),
            tx_id: "tx-rot-1".into(),
        }
    );

    // 再次断开，用旧 token t1 重连必须被拒绝；用新 token t2 重连必须成功。
    host.simulate_host_crash();
    tokio::time::sleep(Duration::from_millis(100)).await;
    let t3 = "reattach-token-gen-3";
    let (revoked, _, _) = host
        .reattach(
            &sock,
            SupervisorCommand::Reattach {
                job_id: "job-1".into(),
                token: t1.into(),
                next_token_sha256: sha256_hex(t3),
                next_generation: 3,
                tx_id: "tx-old".into(),
                stop_only: false,
            },
        )
        .await;
    assert!(
        matches!(revoked, SupervisorFrame::ReattachRejected { .. }),
        "old token must be permanently revoked after CommitTokenRotation"
    );

    let (ok_t2, lines3, write3) = host
        .reattach(
            &sock,
            SupervisorCommand::Reattach {
                job_id: "job-1".into(),
                token: t2.into(),
                next_token_sha256: sha256_hex(t3),
                next_generation: 3,
                tx_id: "tx-rot-2".into(),
                stop_only: false,
            },
        )
        .await;
    assert!(matches!(
        ok_t2,
        SupervisorFrame::Reattached { alive: true, .. }
    ));

    // 主动撤防后停止并退出：socket 清理且进程收束。
    host.adopt_channel(lines3, write3);
    host.send(SupervisorCommand::DisableDetachOnCrash {
        job_id: "job-1".into(),
    })
    .await;
    host.send(SupervisorCommand::Stop {
        exec_id: 1,
        grace_ms: 500,
        force_if_suspended: true,
    })
    .await;
    let exited = loop {
        match host.next_frame().await {
            frame @ SupervisorFrame::Exited { .. } => break frame,
            SupervisorFrame::Output { .. } => {}
            other => panic!("expected Exited, got {other:?}"),
        }
    };
    assert!(matches!(
        exited,
        SupervisorFrame::Exited {
            collection: ProcessCollection::Collected { .. },
            ..
        }
    ));
    assert!(!sock.exists(), "DisableDetachOnCrash must unlink socket");
    host.simulate_host_crash();
    let status = tokio::time::timeout(Duration::from_secs(5), host.child.as_mut().unwrap().wait())
        .await
        .expect("supervisor exits after disarm + EOF")
        .unwrap();
    assert!(status.success());
}

#[tokio::test]
async fn detached_supervisor_reports_natural_exit_and_collection_after_host_downtime() {
    let (mut host, _) = DetachHost::start(false).await;
    host.send(host.spawn_shell(1, "sleep 0.3; echo BYE_EXITED; exit 7"))
        .await;
    let (leader, _) = host.wait_started().await;

    let sock = host.jobs_dir.join("1122334455667788.sock");
    let t1 = "natural-exit-token-1";
    host.send(SupervisorCommand::EnableDetachOnCrash {
        job_id: "job-nat".into(),
        listen_socket: sock.display().to_string(),
        token_sha256: sha256_hex(t1),
        generation: 1,
        grant_expires_at_ms: None,
    })
    .await;
    loop {
        match host.next_frame().await {
            SupervisorFrame::DetachReady { .. } => break,
            SupervisorFrame::Output { .. } => {}
            other => panic!("unexpected: {other:?}"),
        }
    }

    host.simulate_host_crash();
    // 等待主进程在宿主离线期间自然退出。
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while durio_platform::current()
        .running_process(leader)
        .unwrap()
        .is_some()
        && tokio::time::Instant::now() < deadline
    {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    tokio::time::sleep(Duration::from_millis(200)).await;

    let (reply, _, _) = host
        .reattach(
            &sock,
            SupervisorCommand::Reattach {
                job_id: "job-nat".into(),
                token: t1.into(),
                next_token_sha256: sha256_hex("unused-next"),
                next_generation: 2,
                tx_id: "tx-nat".into(),
                stop_only: false,
            },
        )
        .await;
    match reply {
        SupervisorFrame::Reattached {
            alive,
            exit,
            collection,
            buffered_output,
            ..
        } => {
            assert!(!alive, "leader already exited naturally during downtime");
            assert_eq!(exit, Some(ExecExit::Code { code: 7 }));
            assert_eq!(
                collection,
                Some(ProcessCollection::Collected { forced: false })
            );
            assert!(
                concat_chunks(&buffered_output).contains("BYE_EXITED"),
                "output before natural exit must be preserved"
            );
        }
        other => panic!("expected Reattached with natural exit, got {other:?}"),
    }
}

#[tokio::test]
async fn detached_supervisor_auto_stops_when_offline_grant_expires_at_ms_passes() {
    let (mut host, _) = DetachHost::start(false).await;
    host.send(host.spawn_shell(1, "echo EXPIRING; sleep 60"))
        .await;
    let (leader, _) = host.wait_started().await;

    let sock = host.jobs_dir.join("aabbccddeeff0011.sock");
    let t1 = "expiry-token-1";
    let expires_at = now_epoch_ms() + 600;
    host.send(SupervisorCommand::EnableDetachOnCrash {
        job_id: "job-exp".into(),
        listen_socket: sock.display().to_string(),
        token_sha256: sha256_hex(t1),
        generation: 1,
        grant_expires_at_ms: Some(expires_at),
    })
    .await;
    loop {
        match host.next_frame().await {
            SupervisorFrame::DetachReady { .. } => break,
            SupervisorFrame::Output { .. } => {}
            other => panic!("unexpected: {other:?}"),
        }
    }

    // 宿主离线，绝不下发 Stop；监督器必须依据墙钟 grant_expires_at_ms 自行停止作业。
    host.simulate_host_crash();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while durio_platform::current()
        .running_process(leader)
        .unwrap()
        .is_some()
        && tokio::time::Instant::now() < deadline
    {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(
        durio_platform::current()
            .running_process(leader)
            .unwrap()
            .is_none(),
        "detached job must auto-stop offline when grant_expires_at_ms elapses"
    );

    let (reply, _, _) = host
        .reattach(
            &sock,
            SupervisorCommand::Reattach {
                job_id: "job-exp".into(),
                token: t1.into(),
                next_token_sha256: sha256_hex("unused-exp"),
                next_generation: 2,
                tx_id: "tx-exp".into(),
                stop_only: false,
            },
        )
        .await;
    assert!(matches!(
        reply,
        SupervisorFrame::Reattached {
            alive: false,
            collection: Some(ProcessCollection::Collected { .. }),
            ..
        }
    ));
}

#[tokio::test]
async fn enable_detach_rejects_sun_path_exceeding_104_bytes_and_stop_only_collects_live_job() {
    let (mut host, _) = DetachHost::start(false).await;
    host.send(host.spawn_shell(1, "echo STOP_ONLY_TARGET; sleep 30"))
        .await;
    let (leader, _) = host.wait_started().await;

    // 1. 超过 104 字节上限（含多字节中文路径）必须显式返回 DetachFailed，绝不静默截断。
    let too_long = format!(
        "{}/{}/0123456789abcdef.sock",
        host.jobs_dir.display(),
        "中文目录路径".repeat(8)
    );
    host.send(SupervisorCommand::EnableDetachOnCrash {
        job_id: "job-so".into(),
        listen_socket: too_long,
        token_sha256: sha256_hex("t"),
        generation: 1,
        grant_expires_at_ms: None,
    })
    .await;
    let failed = loop {
        match host.next_frame().await {
            frame @ SupervisorFrame::DetachFailed { .. } => break frame,
            SupervisorFrame::Output { .. } => {}
            other => panic!("expected DetachFailed, got {other:?}"),
        }
    };
    assert!(matches!(
        failed,
        SupervisorFrame::DetachFailed { ref detail, .. } if detail.contains("104")
    ));

    // 2. 正常路径启用后，宿主崩溃并以 stop_only: true 重连必须停止并回报收束。
    let sock = host.jobs_dir.join("fedcba9876543210.sock");
    let t1 = "stop-only-token";
    host.send(SupervisorCommand::EnableDetachOnCrash {
        job_id: "job-so".into(),
        listen_socket: sock.display().to_string(),
        token_sha256: sha256_hex(t1),
        generation: 1,
        grant_expires_at_ms: None,
    })
    .await;
    loop {
        match host.next_frame().await {
            SupervisorFrame::DetachReady { .. } => break,
            SupervisorFrame::Output { .. } => {}
            other => panic!("unexpected: {other:?}"),
        }
    }

    host.simulate_host_crash();
    tokio::time::sleep(Duration::from_millis(150)).await;
    let (reply, _, _) = host
        .reattach(
            &sock,
            SupervisorCommand::Reattach {
                job_id: "job-so".into(),
                token: t1.into(),
                next_token_sha256: String::new(),
                next_generation: 2,
                tx_id: "tx-so".into(),
                stop_only: true,
            },
        )
        .await;
    assert!(matches!(
        reply,
        SupervisorFrame::Reattached {
            alive: false,
            collection: Some(ProcessCollection::Collected { .. }),
            ..
        }
    ));
    assert!(
        durio_platform::current()
            .running_process(leader)
            .unwrap()
            .is_none(),
        "stop_only reattach must terminate live detached child"
    );
}

#[tokio::test]
async fn exited_reattach_preserves_socket_exit_and_output_until_commit_token_rotation() {
    let (mut host, _) = DetachHost::start(false).await;
    host.send(host.spawn_shell(1, "echo START_OK; sleep 0.4; echo EXIT_PAYLOAD_42; exit 19"))
        .await;
    let (leader, _) = host.wait_started().await;

    let sock = host.jobs_dir.join("1122334455667788.sock");
    let t1 = "exited-retry-token-1";
    let t2 = "exited-retry-token-2";
    host.send(SupervisorCommand::EnableDetachOnCrash {
        job_id: "job-exit-retry".into(),
        listen_socket: sock.display().to_string(),
        token_sha256: sha256_hex(t1),
        generation: 1,
        grant_expires_at_ms: None,
    })
    .await;
    loop {
        match host.next_frame().await {
            SupervisorFrame::DetachReady { .. } => break,
            SupervisorFrame::Output { .. } => {}
            other => panic!("unexpected: {other:?}"),
        }
    }

    host.simulate_host_crash();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while durio_platform::current()
        .running_process(leader)
        .unwrap()
        .is_some()
        && tokio::time::Instant::now() < deadline
    {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    tokio::time::sleep(Duration::from_millis(200)).await;

    // 第一次重连：收到 Reattached { alive: false, exit: 19, buffered_output }，
    // 但模拟宿主 DB 写库失败直接关闭连接（不发 CommitTokenRotation）！
    {
        let (reply, _lines, _write) = host
            .reattach(
                &sock,
                SupervisorCommand::Reattach {
                    job_id: "job-exit-retry".into(),
                    token: t1.into(),
                    next_token_sha256: sha256_hex(t2),
                    next_generation: 2,
                    tx_id: "tx-exit-1".into(),
                    stop_only: false,
                },
            )
            .await;
        match reply {
            SupervisorFrame::Reattached {
                alive: false,
                exit,
                buffered_output,
                ..
            } => {
                assert_eq!(exit, Some(ExecExit::Code { code: 19 }));
                assert!(concat_chunks(&buffered_output).contains("EXIT_PAYLOAD_42"));
            }
            other => panic!("expected first Reattached(alive=false), got {other:?}"),
        }
        // 直接 drop 连接，不发 CommitTokenRotation！
    }

    // 监督器必须保持存活并保留 .sock，第二次重试依然交回完整退出码 19 与离线输出！
    tokio::time::sleep(Duration::from_millis(250)).await;
    assert!(
        sock.exists(),
        "detached socket must stay alive when host disconnects before CommitTokenRotation"
    );
    let (reply2, mut lines2, mut write2) = host
        .reattach(
            &sock,
            SupervisorCommand::Reattach {
                job_id: "job-exit-retry".into(),
                token: t1.into(),
                next_token_sha256: sha256_hex(t2),
                next_generation: 2,
                tx_id: "tx-exit-1".into(),
                stop_only: false,
            },
        )
        .await;
    match reply2 {
        SupervisorFrame::Reattached {
            alive: false,
            exit,
            collection,
            buffered_output,
            ..
        } => {
            assert_eq!(exit, Some(ExecExit::Code { code: 19 }));
            assert_eq!(
                collection,
                Some(ProcessCollection::Collected { forced: false })
            );
            assert!(
                concat_chunks(&buffered_output).contains("EXIT_PAYLOAD_42"),
                "second retry must still receive full buffered_output"
            );
        }
        other => panic!("expected second Reattached(alive=false), got {other:?}"),
    }

    // 现在发送 CommitTokenRotation（表示宿主 core.db 已提交）：监督器确认后清理 .sock 并退出。
    let commit = SupervisorCommand::CommitTokenRotation {
        job_id: "job-exit-retry".into(),
        tx_id: "tx-exit-1".into(),
    };
    let mut raw = serde_json::to_vec(&commit).unwrap();
    raw.push(b'\n');
    write2.write_all(&raw).await.unwrap();
    let ack_line = tokio::time::timeout(Duration::from_secs(3), lines2.next_line())
        .await
        .expect("ack before timeout")
        .unwrap()
        .expect("ack line");
    let ack: SupervisorFrame = serde_json::from_str(&ack_line).unwrap();
    assert!(matches!(
        ack,
        SupervisorFrame::TokenRotationCommitted { .. }
    ));

    let exit_deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while sock.exists() && tokio::time::Instant::now() < exit_deadline {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(
        !sock.exists(),
        "detached socket must be unlinked after CommitTokenRotation"
    );
}
