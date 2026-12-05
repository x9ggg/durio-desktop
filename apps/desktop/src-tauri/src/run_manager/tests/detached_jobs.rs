//! 票 176 端到端与负对照测试：
//! - 已 `armed` 独立后台作业在宿主崩溃（含真实 `SIGKILL` 子进程与 PID-1 过继）后存活、启动先全量占锁再开写入入口、
//!   两段式 token 轮换重连（含 `prepare` 后与 `commit` 后二次崩溃幂等重连与旧 token 立即退役）；
//! - `staged` 阶段崩溃按未脱离核对收束；
//! - 崩溃期间组长自然退出时先验 Supervisor 再安全补录真实退出码、回放离线输出、清理文件并释放写入归属；
//! - 旧 `supervisor_pid` 复用／篡改 `.token` 零信号拒接、跨重启持锁并支持独立实例（`source_run_id = NULL`）人工释放与按原授权重启；
//! - 离线 `grant_expires_at_ms` 自停与 `#171` 撤权隔离／过期授权 `stop_only` 收束；
//! - 干净确认退出先 `quit_disarmed` + `DisableDetachOnCrash` 再停止（零残留）vs 强制退出保留未决；
//! - 旧协议脱离监督器经兼容只停止通道认证并受控停止；
//! - 同 Workspace 多作业共享批次启动预锁无自互锁；
//! - 长／多字节 `sun_path` >= 104 字节显式拒绝且不截断误绑。

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc as StdArc;
use std::time::Duration;

use durio_platform::{Platform, ProcessIdentity};
use durio_protocol::recovery::{ConfirmProcessRelease, RecoveryTarget};
use durio_protocol::supervisor::{ExecExit, ProcessCollection, SupervisorCommand, SupervisorFrame};
use durio_protocol::terminal::{
    DetachStage, InstanceOwner, StartTerminal, TerminalAnswer, TerminalMode, TerminalState,
    TerminalView,
};
use futures_util::FutureExt;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};

use super::*;
use crate::detached_jobs;
use crate::host::{Host, Launched};
use crate::model_service::ModelSources;
use crate::run_manager::recovery::{
    ReattachFault, arm_reattach_fault_for_test, clear_reattach_fault_for_test,
};
use crate::store::{NewInstance, NewJob, NewSession};
use crate::test_support::{KilledChild, report_and_die, supervisor_program};
use crate::write_lease::WriteScope;

/// 严格按 `(pid, started_micros)` 回收测试创建的进程组，避免异常退出遗留孤儿进程且绝不误杀复用 PID。
#[derive(Default)]
struct ProcessGroupGuard {
    tracked: Vec<ProcessIdentity>,
}

impl ProcessGroupGuard {
    fn track_pid(&mut self, pid: u32) {
        let platform = durio_platform::current();
        if let Ok(Some(proc_info)) = platform.running_process(pid) {
            self.tracked.push(proc_info.identity);
        }
    }
}

impl Drop for ProcessGroupGuard {
    fn drop(&mut self) {
        let platform = durio_platform::current();
        for id in self.tracked.drain(..).rev() {
            let still_same = platform
                .running_process(id.pid)
                .ok()
                .flatten()
                .is_some_and(|p| p.identity == id);
            if still_same {
                unsafe {
                    libc::kill(-(id.pid as libc::pid_t), libc::SIGKILL);
                    libc::kill(id.pid as libc::pid_t, libc::SIGKILL);
                }
            }
        }
    }
}

struct FaultCleanup(String);

impl Drop for FaultCleanup {
    fn drop(&mut self) {
        clear_reattach_fault_for_test(&self.0);
    }
}

fn short_tempdir() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("d176-")
        .tempdir_in("/tmp")
        .unwrap()
}

/// 准备带已登记 Workspace 与合成工具链的全新数据区，返回 `(data, exec, project, tools, workspace_id, root)`。
async fn prepare_host_dirs() -> (
    tempfile::TempDir,
    tempfile::TempDir,
    tempfile::TempDir,
    tempfile::TempDir,
    String,
    PathBuf,
) {
    let data = short_tempdir();
    let exec = short_tempdir();
    let project = short_tempdir();
    let tools = short_tempdir();
    let root = project.path().canonicalize().unwrap();
    let area = StdArc::new(AppDataArea::acquire(data.path()).unwrap());
    let (mut store, _) = CoreStore::open(area.clone()).unwrap();
    let workspace = store.register_workspace(root.to_str().unwrap()).unwrap();
    drop(store);
    drop(area);
    let host = launch_host(data.path(), exec.path()).await;
    let fixture = crate::test_support::registered_toolchain(
        tools.path(),
        &host.runs.area,
        exec.path(),
        &host.runs.store,
    )
    .await;
    let known = fixture.discover().await;
    let selection: Vec<_> = known
        .candidates
        .iter()
        .map(|candidate| {
            host.toolchain
                .candidate_for_test(candidate.kind, std::path::Path::new(&candidate.command))
                .unwrap()
        })
        .collect();
    assert!(matches!(
        host.toolchain.register(&selection),
        durio_protocol::app::RegisterToolchain::Registered { .. }
    ));
    host.shutdown().await;
    (data, exec, project, tools, workspace.id, root)
}

async fn launch_host(data: &Path, exec: &Path) -> Box<Host> {
    let home = exec.join("account-home");
    std::fs::create_dir_all(home.join("Library/Keychains")).unwrap();
    let area = StdArc::new(AppDataArea::reacquire(data).unwrap());
    let Launched::Ready(host) = Host::start_with_home(
        area,
        GatewayLaunch::development,
        SupervisorLaunch {
            program: supervisor_program(),
            exec_area: exec.to_path_buf(),
        },
        ModelSources::unconfigured(),
        Box::new(|_| {}),
        home,
    )
    .await
    .unwrap() else {
        panic!("ready synthetic store must launch Host");
    };
    host
}

fn pipes_req(workspace_id: &str, command: &str) -> StartTerminal {
    StartTerminal {
        workspace_id: workspace_id.to_owned(),
        command: command.to_owned(),
        mode: TerminalMode::Pipes,
        service_port: None,
        read_only: None,
    }
}

fn job_id_of(view: &TerminalView) -> String {
    match &view.instance.owner {
        InstanceOwner::Job { job_id, .. } => job_id.clone(),
        other => panic!("expected InstanceOwner::Job, got {other:?}"),
    }
}

async fn wait_leader(host: &Host, instance_id: &str) -> u32 {
    for _ in 0..400 {
        if let Ok(Some(rec)) = host
            .runs
            .store
            .lock()
            .unwrap()
            .terminal_instance(instance_id)
            && let Some(leader) = rec.view.instance.leader
        {
            return leader;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("terminal instance {instance_id} never reported leader PID");
}

async fn wait_instance_ended(host: &Host, instance_id: &str) -> TerminalView {
    for _ in 0..400 {
        if let Ok(Some(rec)) = host
            .runs
            .store
            .lock()
            .unwrap()
            .terminal_instance(instance_id)
            && rec.view.instance.ended_at.is_some()
        {
            return rec.view;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("instance {instance_id} never ended");
}

fn decode_output_text(out: &durio_protocol::terminal::TerminalOutput) -> String {
    use base64::Engine;
    let mut bytes = Vec::new();
    for chunk in &out.chunks {
        if let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(&chunk.data) {
            bytes.extend_from_slice(&decoded);
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

async fn wait_output_contains(host: &Host, instance_id: &str, needle: &str) {
    for _ in 0..400 {
        let out = host.terminals.output(instance_id);
        let text = decode_output_text(&out);
        if text.contains(needle) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!(
        "output for {instance_id} never contained {needle:?}: {:?}",
        decode_output_text(&host.terminals.output(instance_id))
    );
}

fn write_held_now(host: &Host, root: &Path) -> bool {
    host.runs
        .writes()
        .has_overlapping_hold(&WriteScope::new(root, None))
}

fn write_acquirable_now(host: &Host, root: &Path) -> bool {
    host.runs
        .writes()
        .acquire(WriteScope::new(root, None))
        .now_or_never()
        .is_some()
}

fn jobs_dir_entries(data: &Path) -> Vec<String> {
    let dir = data.join("jobs");
    let Ok(rd) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = rd
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    names.sort();
    names
}

fn pid_alive(pid: u32) -> bool {
    durio_platform::current()
        .running_process(pid)
        .ok()
        .flatten()
        .is_some()
}

async fn start_and_promote_armed_job(
    host: &Host,
    ws_id: &str,
    command: &str,
    expires_in_ms: Option<i64>,
) -> (String, String, u32, u32, String) {
    let started = host
        .terminals
        .start(&pipes_req(ws_id, command))
        .await
        .unwrap();
    let instance_id = started.instance.instance_id.clone();
    let leader = wait_leader(host, &instance_id).await;
    let expires_at = expires_in_ms.map(|delta| crate::shared::now_millis() + delta);
    let promoted = host
        .terminals
        .promote_to_job(&instance_id, expires_at)
        .unwrap();
    let job_id = job_id_of(&promoted);
    host.terminals
        .wait_detach_armed_for_test(&job_id)
        .await
        .unwrap();
    let sup_pid = host
        .terminals
        .supervisor_pid_for_test(&instance_id)
        .expect("armed job has live supervisor pid");
    let rel = host
        .runs
        .store
        .lock()
        .unwrap()
        .background_job_record(&job_id)
        .unwrap()
        .unwrap()
        .detached_socket
        .expect("armed job has detached_socket");
    (job_id, instance_id, sup_pid, leader, rel)
}

/// 1. 独立可写后台作业 `staged -> armed` 后模拟宿主崩溃：
/// - 监督器与组长存活；
/// - 重启在开放任何写入入口前即占住 `WriteCoordinator`（`source_run_id = NULL`）；
/// - 保留 `suspended` 态、轮换 token、回放输出、支持恢复与停止，停止后零残留并释放写锁。
#[tokio::test]
async fn armed_standalone_job_survives_host_crash_prelocks_writes_rotates_token_and_preserves_controls()
 {
    let mut guard = ProcessGroupGuard::default();
    let (data, exec, _project, _tools, ws_id, root) = prepare_host_dirs().await;

    let (job_id, instance_id, sup_pid, leader, rel, old_token) = {
        let host = launch_host(data.path(), exec.path()).await;
        let (job_id, instance_id, sup_pid, leader, rel) = start_and_promote_armed_job(
            &host,
            &ws_id,
            "echo BEFORE_CRASH; sleep 1; echo AFTER_RESUME_TICK; sleep 120",
            None,
        )
        .await;
        guard.track_pid(sup_pid);
        guard.track_pid(leader);
        wait_output_contains(&host, &instance_id, "BEFORE_CRASH").await;

        // 核验 core.db 绝不存明文 token，.token 权限为 0600，live-registry.json 含该作业。
        let token_path = detached_jobs::token_path_for_socket(&host.runs.area, &rel).unwrap();
        let meta = std::fs::symlink_metadata(&token_path).unwrap();
        assert_eq!(meta.permissions().mode() & 0o777, 0o600);
        let old_token = std::fs::read_to_string(&token_path)
            .unwrap()
            .trim()
            .to_owned();
        let stored = host
            .runs
            .store
            .lock()
            .unwrap()
            .background_job_record(&job_id)
            .unwrap()
            .unwrap();
        assert_eq!(stored.detach_stage, DetachStage::Armed);
        assert_eq!(
            stored.reattach_token_sha256.as_deref(),
            Some(detached_jobs::sha256_hex(old_token.as_bytes()).as_str())
        );
        assert_eq!(stored.token_generation, 1);
        assert!(detached_jobs::live_registry_path(&host.runs.area).exists());
        let db_bytes = std::fs::read(host.runs.area.core_db()).unwrap();
        assert!(
            !db_bytes
                .windows(old_token.len())
                .any(|w| w == old_token.as_bytes()),
            "core.db must never store plaintext reattach token"
        );

        // 崩溃前挂起，核验重连后保留 suspended 态。
        assert!(matches!(
            host.terminals.suspend(&instance_id),
            TerminalAnswer::Accepted
        ));
        for _ in 0..200 {
            if host
                .runs
                .store
                .lock()
                .unwrap()
                .terminal_instance(&instance_id)
                .unwrap()
                .unwrap()
                .view
                .instance
                .suspended_at
                .is_some()
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }

        // 模拟宿主崩溃：不执行 quit disarm，直接断开监督器通道并丢弃宿主（保留异常退出标记）。
        host.simulate_crash_for_test().await;
        (job_id, instance_id, sup_pid, leader, rel, old_token)
    };

    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(pid_alive(sup_pid), "detached supervisor must survive crash");
    assert!(pid_alive(leader), "detached job leader must survive crash");

    let host2 = launch_host(data.path(), exec.path()).await;
    // 启动返回瞬间即已全量预锁（覆盖 source_run_id = NULL 无批次作业）。
    assert!(
        write_held_now(&host2, &root),
        "standalone reattached writable job must pre-lock WriteCoordinator before write entries open"
    );

    let rec = host2
        .runs
        .store
        .lock()
        .unwrap()
        .terminal_instance(&instance_id)
        .unwrap()
        .unwrap();
    assert_eq!(rec.view.instance.state, TerminalState::Running);
    assert!(
        rec.view.instance.suspended_at.is_some(),
        "suspended state must be preserved across crash reattach"
    );
    match &rec.view.instance.owner {
        InstanceOwner::Job {
            detach_stage,
            reattached_at,
            ..
        } => {
            assert_eq!(*detach_stage, DetachStage::Armed);
            assert!(
                reattached_at.is_some(),
                "reattached_at must be populated after crash reattach"
            );
        }
        other => panic!("expected Job owner, got {other:?}"),
    }

    // 核验 token 已推进至 generation 2 且 .next.token 已清理。
    let stored2 = host2
        .runs
        .store
        .lock()
        .unwrap()
        .background_job_record(&job_id)
        .unwrap()
        .unwrap();
    assert_eq!(stored2.token_generation, 2);
    assert!(stored2.pending_tx_id.is_none());
    assert!(stored2.pending_token_sha256.is_none());
    let token_path = detached_jobs::token_path_for_socket(&host2.runs.area, &rel).unwrap();
    let new_token = std::fs::read_to_string(&token_path)
        .unwrap()
        .trim()
        .to_owned();
    assert_ne!(new_token, old_token, "reattach must rotate the token");
    assert!(
        !detached_jobs::next_token_path_for_socket(&host2.runs.area, &rel)
            .unwrap()
            .exists(),
        ".next.token must be promoted and removed after finalize"
    );

    // 恢复运行并确认仍可正常接收实时输出，再停止并核验零残留与写锁释放。
    assert!(matches!(
        host2.terminals.resume(&instance_id),
        TerminalAnswer::Accepted
    ));
    wait_output_contains(&host2, &instance_id, "AFTER_RESUME_TICK").await;
    assert!(matches!(
        host2.terminals.stop(&instance_id),
        TerminalAnswer::Accepted
    ));
    let ended = wait_instance_ended(&host2, &instance_id).await;
    assert!(
        matches!(
            ended.instance.collection,
            Some(ProcessCollection::Collected { .. })
        ),
        "stopped reattached job must settle Collected: {:?}",
        ended.instance.collection
    );
    for _ in 0..200 {
        if write_acquirable_now(&host2, &root) && jobs_dir_entries(data.path()).is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert!(
        write_acquirable_now(&host2, &root),
        "write lock must be released once reattached job is Collected"
    );
    assert!(
        jobs_dir_entries(data.path()).is_empty(),
        "jobs/ must have zero leftovers after job settlement: {:?}",
        jobs_dir_entries(data.path())
    );
    host2.shutdown().await;
}

/// 2. 两段式轮换二次崩溃（`prepare` 后崩溃、`commit` 后崩溃）均幂等完成，且旧 token 立即永久失效。
#[tokio::test]
async fn double_crash_after_prepare_and_after_commit_both_recover_idempotently_and_revoke_old_token()
 {
    let mut guard = ProcessGroupGuard::default();
    let (data, exec, _project, _tools, ws_id, root) = prepare_host_dirs().await;

    let (job_id, instance_id, sup_pid, rel, token_v1) = {
        let host = launch_host(data.path(), exec.path()).await;
        let (job_id, instance_id, sup_pid, leader, rel) =
            start_and_promote_armed_job(&host, &ws_id, "echo DOUBLE_CRASH; sleep 120", None).await;
        guard.track_pid(sup_pid);
        guard.track_pid(leader);
        let token_path = detached_jobs::token_path_for_socket(&host.runs.area, &rel).unwrap();
        let token_v1 = std::fs::read_to_string(&token_path)
            .unwrap()
            .trim()
            .to_owned();
        host.simulate_crash_for_test().await;
        (job_id, instance_id, sup_pid, rel, token_v1)
    };
    let _cleanup = FaultCleanup(job_id.clone());

    // 2a. 在 prepare 后、commit 前崩溃：应落盘 .next.token 与 pending_tx_id，且仍保持 armed。
    arm_reattach_fault_for_test(&job_id, ReattachFault::AfterPrepare);
    let pending_tx_1 = {
        let host = launch_host(data.path(), exec.path()).await;
        assert!(write_held_now(&host, &root));
        let stored = host
            .runs
            .store
            .lock()
            .unwrap()
            .background_job_record(&job_id)
            .unwrap()
            .unwrap();
        assert_eq!(stored.detach_stage, DetachStage::Armed);
        assert!(
            stored.pending_tx_id.is_some(),
            "AfterPrepare must leave pending_tx_id in core.db"
        );
        assert!(
            detached_jobs::next_token_path_for_socket(&host.runs.area, &rel)
                .unwrap()
                .exists(),
            "AfterPrepare must leave .next.token on disk"
        );
        let tx = stored.pending_tx_id.unwrap();
        host.simulate_crash_for_test().await;
        tx
    };

    // 2b. 在 commit 后、finalize 前崩溃：监督器已接受同一 tx_id 与候选摘要，但未收到 CommitTokenRotation。
    arm_reattach_fault_for_test(&job_id, ReattachFault::AfterCommit);
    {
        let host = launch_host(data.path(), exec.path()).await;
        assert!(write_held_now(&host, &root));
        let stored = host
            .runs
            .store
            .lock()
            .unwrap()
            .background_job_record(&job_id)
            .unwrap()
            .unwrap();
        assert_eq!(
            stored.pending_tx_id.as_deref(),
            Some(pending_tx_1.as_str()),
            "AfterCommit must preserve same pending_tx_id until finalize"
        );
        assert_eq!(stored.token_generation, 1);
        host.simulate_crash_for_test().await;
    }

    // 2c. 正常重启：幂等重试同一 tx_id 并完成 finalize -> generation = 2。
    clear_reattach_fault_for_test(&job_id);
    {
        let host = launch_host(data.path(), exec.path()).await;
        assert!(write_held_now(&host, &root));
        let stored = host
            .runs
            .store
            .lock()
            .unwrap()
            .background_job_record(&job_id)
            .unwrap()
            .unwrap();
        assert_eq!(stored.token_generation, 2);
        assert!(stored.pending_tx_id.is_none());
        assert!(stored.reattached_at.is_some());
        host.simulate_crash_for_test().await;
    }

    // 2d. 验证旧 token_v1 已永久失效（直接连脱离 socket 送 token_v1 必须收到 ReattachRejected）。
    tokio::time::sleep(Duration::from_millis(120)).await;
    assert!(pid_alive(sup_pid));
    let sock_path = data.path().join(&rel);
    {
        let stream = tokio::time::timeout(Duration::from_secs(5), UnixStream::connect(&sock_path))
            .await
            .expect("connect to detached sock")
            .unwrap();
        let (read_half, mut write_half) = stream.into_split();
        let mut reader = BufReader::new(read_half);
        let mut hello_line = String::new();
        tokio::time::timeout(Duration::from_secs(5), reader.read_line(&mut hello_line))
            .await
            .expect("read DetachHello")
            .unwrap();
        let hello: SupervisorFrame = serde_json::from_str(&hello_line).unwrap();
        assert!(matches!(hello, SupervisorFrame::DetachHello { .. }));

        let stale_cmd = SupervisorCommand::Reattach {
            job_id: job_id.clone(),
            token: token_v1,
            next_token_sha256: detached_jobs::sha256_hex(b"attempt-v3"),
            next_generation: 3,
            tx_id: "tx-stale".into(),
            stop_only: false,
        };
        let mut raw = serde_json::to_vec(&stale_cmd).unwrap();
        raw.push(b'\n');
        write_half.write_all(&raw).await.unwrap();
        let mut reply_line = String::new();
        tokio::time::timeout(Duration::from_secs(5), reader.read_line(&mut reply_line))
            .await
            .expect("read ReattachRejected")
            .unwrap();
        let reply: SupervisorFrame = serde_json::from_str(&reply_line).unwrap();
        assert!(
            matches!(reply, SupervisorFrame::ReattachRejected { .. }),
            "old token_v1 must be rejected after CommitTokenRotation, got {reply:?}"
        );
    }

    // 2e. 宿主用已晋升的 token_v2 再次重启仍可成功重连（generation = 3），再干净停止。
    let host_final = launch_host(data.path(), exec.path()).await;
    let stored_final = host_final
        .runs
        .store
        .lock()
        .unwrap()
        .background_job_record(&job_id)
        .unwrap()
        .unwrap();
    assert_eq!(stored_final.token_generation, 3);
    assert!(matches!(
        host_final.terminals.stop(&instance_id),
        TerminalAnswer::Accepted
    ));
    let _ = wait_instance_ended(&host_final, &instance_id).await;
    host_final.shutdown().await;
}

/// 3. 崩溃在 `staged` 阶段时按未脱离核对收束，并清理残留 `.token` 文件与预锁写入归属。
#[tokio::test]
async fn staged_crash_reconciles_as_non_detached_and_cleans_stale_files() {
    let (data, exec, _project, _tools, ws_id, root) = prepare_host_dirs().await;
    let rel = detached_jobs::mint_detached_socket_rel();
    let tok_path = data.path().join("jobs").join(format!(
        "{}.token",
        detached_jobs::validate_detached_socket_rel(&rel).unwrap()
    ));
    {
        let area = StdArc::new(AppDataArea::reacquire(data.path()).unwrap());
        let platform = durio_platform::current();
        area.prepare_jobs_dir(&platform).unwrap();
        let tok = detached_jobs::mint_reattach_token();
        detached_jobs::write_private_atomic(&tok_path, tok.as_bytes()).unwrap();
        let (mut store, _) = CoreStore::open(area).unwrap();
        let grant = durio_protocol::supervisor::ExecutionGrant {
            read_write: vec![root.display().to_string()],
            read_only: vec![],
            home: data.path().display().to_string(),
            denied: vec![],
            mach_services: vec![],
            listen: vec![],
        };
        store
            .begin_terminal(
                &NewSession {
                    id: "s-staged",
                    workspace_id: &ws_id,
                    command: "sleep 30",
                    pty: false,
                    service_port: None,
                },
                &NewInstance {
                    id: "i-staged",
                    session_id: "s-staged",
                    grant: &grant,
                    access: &[],
                    run_id: None,
                },
            )
            .unwrap();
        store
            .hand_over_instance(&NewJob {
                id: "j-staged",
                grant_id: "g-staged",
                instance_id: "i-staged",
                source_run_id: None,
                workspace_id: &ws_id,
                command_json: r#"{"kind":"shell","script":"sleep 30"}"#,
                cwd: root.to_str().unwrap(),
                grant: &grant,
                access: &[],
                write_scope_json: "{}",
                read_only_verified: false,
                grant_expires_at: None,
            })
            .unwrap();
        store
            .stage_job_detach(
                "j-staged",
                "i-staged",
                &rel,
                &detached_jobs::sha256_hex(tok.as_bytes()),
                1,
                &platform.boot_id().unwrap(),
            )
            .unwrap();
    }

    let host = launch_host(data.path(), exec.path()).await;
    assert!(
        write_held_now(&host, &root),
        "staged standalone job reconciled as unidentified pending must pre-lock writes"
    );
    let rec = host
        .runs
        .store
        .lock()
        .unwrap()
        .terminal_instance("i-staged")
        .unwrap()
        .unwrap();
    assert!(matches!(
        rec.view.instance.state,
        TerminalState::Lost { .. }
    ));
    assert!(matches!(
        rec.view.instance.collection,
        Some(ProcessCollection::Pending { .. })
    ));
    let job = host
        .runs
        .store
        .lock()
        .unwrap()
        .background_job_record("j-staged")
        .unwrap()
        .unwrap();
    assert_eq!(job.detach_stage, DetachStage::None);
    assert!(
        !tok_path.exists(),
        "stale .token from staged crash must be cleaned up"
    );
    host.shutdown().await;
}

/// 4. 宿主崩溃期间组长自然退出：重启先验 Supervisor 身份并取回真实退出码 42 与离线输出、清理文件、释放写锁。
#[tokio::test]
async fn leader_natural_exit_during_host_crash_records_real_exit_code_cleans_files_and_releases_writes()
 {
    let mut guard = ProcessGroupGuard::default();
    let (data, exec, _project, _tools, ws_id, root) = prepare_host_dirs().await;

    let (job_id, instance_id, sup_pid) = {
        let host = launch_host(data.path(), exec.path()).await;
        let (job_id, instance_id, sup_pid, leader, _rel) = start_and_promote_armed_job(
            &host,
            &ws_id,
            "echo BOOT_OK; sleep 0.6; echo CRASH_NATURAL_EXIT; exit 42",
            None,
        )
        .await;
        guard.track_pid(sup_pid);
        guard.track_pid(leader);
        wait_output_contains(&host, &instance_id, "BOOT_OK").await;
        host.simulate_crash_for_test().await;
        (job_id, instance_id, sup_pid)
    };

    // 等待宿主离线期间子进程自然以退出码 42 结束，而监督器仍保活等待宿主取走退出事实。
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert!(
        pid_alive(sup_pid),
        "detached supervisor must stay alive after leader natural exit until host collects result"
    );

    let host2 = launch_host(data.path(), exec.path()).await;
    let rec = host2
        .runs
        .store
        .lock()
        .unwrap()
        .terminal_instance(&instance_id)
        .unwrap()
        .unwrap();
    assert_eq!(
        rec.view.instance.state,
        TerminalState::Exited {
            exit: Some(ExecExit::Code { code: 42 }),
        },
        "host must record real exit code 42 from verified supervisor"
    );
    assert!(matches!(
        rec.view.instance.collection,
        Some(ProcessCollection::Collected { .. })
    ));
    let out = host2.terminals.output(&instance_id);
    let text = decode_output_text(&out);
    assert!(
        text.contains("CRASH_NATURAL_EXIT"),
        "offline buffered output before natural exit must be replayed: {text:?}"
    );
    let job = host2
        .runs
        .store
        .lock()
        .unwrap()
        .background_job_record(&job_id)
        .unwrap()
        .unwrap();
    assert_eq!(job.detach_stage, DetachStage::None);
    assert!(
        write_acquirable_now(&host2, &root),
        "write lock must be released after natural exit is Collected"
    );
    assert!(
        jobs_dir_entries(data.path()).is_empty(),
        "jobs/ must be clean after natural exit collection: {:?}",
        jobs_dir_entries(data.path())
    );
    host2.shutdown().await;
}

/// 5. 旧 `supervisor_pid` 复用：零信号拒接、落 `lost + Pending + recovery_unverified = 1`、
/// 跨多次重启持锁、禁止未释放前重启，并支持 `source_run_id = NULL` 逐实例人工释放后按原授权重启（seq 2）。
#[tokio::test]
async fn pid_reuse_emits_zero_signals_holds_lock_across_restarts_and_allows_standalone_release_and_restart()
 {
    let mut guard = ProcessGroupGuard::default();
    let (data, exec, _project, _tools, ws_id, root) = prepare_host_dirs().await;

    // 启动无关无辜进程冒充“复用旧 PID 的新进程”（Stdio::null + guard）。
    let mut innocent = Command::new("/bin/sleep")
        .arg("120")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let innocent_pid = innocent.id();
    guard.track_pid(innocent_pid);
    let platform = durio_platform::current();
    let actual_started = platform
        .running_process(innocent_pid)
        .unwrap()
        .unwrap()
        .identity
        .started_micros;

    let rel = detached_jobs::mint_detached_socket_rel();
    let tok = detached_jobs::mint_reattach_token();
    let job_id = "j-reused";
    let instance_id = "i-reused";
    let session_id = "s-reused";
    {
        let area = StdArc::new(AppDataArea::reacquire(data.path()).unwrap());
        area.prepare_jobs_dir(&platform).unwrap();
        let tok_path = detached_jobs::token_path_for_socket(&area, &rel).unwrap();
        detached_jobs::write_private_atomic(&tok_path, tok.as_bytes()).unwrap();
        let (mut store, _) = CoreStore::open(area).unwrap();
        let grant = durio_protocol::supervisor::ExecutionGrant {
            read_write: vec![root.display().to_string()],
            read_only: vec![],
            home: data.path().display().to_string(),
            denied: vec![],
            mach_services: vec![],
            listen: vec![],
        };
        let scope_json = serde_json::to_string(&crate::terminal::job_grant::build_write_scope(
            &ws_id,
            root.to_str().unwrap(),
            None,
            &[],
            None,
        ))
        .unwrap();
        store
            .begin_terminal(
                &NewSession {
                    id: session_id,
                    workspace_id: &ws_id,
                    command: "echo RESTARTED_OK; sleep 60",
                    pty: false,
                    service_port: None,
                },
                &NewInstance {
                    id: instance_id,
                    session_id,
                    grant: &grant,
                    access: &[],
                    run_id: None,
                },
            )
            .unwrap();
        // 故意记下已存在的 process_leader 与 process_started，验证 recovery_unverified 跨二次重启也不发信号。
        store
            .set_terminal_process(instance_id, innocent_pid, Some(actual_started))
            .unwrap();
        store
            .hand_over_instance(&NewJob {
                id: job_id,
                grant_id: "g-reused",
                instance_id,
                source_run_id: None,
                workspace_id: &ws_id,
                command_json: r#"{"kind":"shell","script":"echo RESTARTED_OK; sleep 60"}"#,
                cwd: root.to_str().unwrap(),
                grant: &grant,
                access: &[],
                write_scope_json: &scope_json,
                read_only_verified: false,
                grant_expires_at: None,
            })
            .unwrap();
        store
            .stage_job_detach(
                job_id,
                instance_id,
                &rel,
                &detached_jobs::sha256_hex(tok.as_bytes()),
                1,
                &platform.boot_id().unwrap(),
            )
            .unwrap();
        // 记录刻意错配的 started_micros（模拟 PID 复用）。
        store
            .arm_job_detach(
                job_id,
                instance_id,
                1,
                innocent_pid,
                actual_started.saturating_sub(999_999),
            )
            .unwrap();
    }

    // 第一次重启：拒绝重连、零信号、持写锁、禁止未释放重启。
    {
        let host1 = launch_host(data.path(), exec.path()).await;
        assert!(
            innocent.try_wait().unwrap().is_none(),
            "PID reuse must send ZERO signals to unrelated process"
        );
        assert!(
            write_held_now(&host1, &root),
            "unverified PID-reused standalone job must hold workspace write lock"
        );
        let rec = host1
            .runs
            .store
            .lock()
            .unwrap()
            .terminal_instance(instance_id)
            .unwrap()
            .unwrap();
        assert!(matches!(
            rec.view.instance.state,
            TerminalState::Lost { .. }
        ));
        assert!(matches!(
            rec.view.instance.collection,
            Some(ProcessCollection::Pending { .. })
        ));
        assert!(
            host1
                .terminals
                .restart_background_job(job_id, None)
                .await
                .is_err(),
            "must refuse restart_background_job before manual release"
        );
        host1.shutdown().await;
    }

    // 第二次重启：依旧零信号且仍持有写锁，并可通过 instance_process_recovery 人工释放后按原授权重启。
    let host2 = launch_host(data.path(), exec.path()).await;
    assert!(
        innocent.try_wait().unwrap().is_none(),
        "second restart must still send ZERO signals to unverified process"
    );
    assert!(
        write_held_now(&host2, &root),
        "write lock must persist across second restart until confirmed release"
    );
    let recovery = host2
        .runs
        .instance_process_recovery(instance_id)
        .unwrap()
        .expect("standalone PID-reused job must have instance_process_recovery record");
    assert_eq!(recovery.run_id, None);
    assert_eq!(recovery.job_id.as_deref(), Some(job_id));
    assert!(recovery.can_confirm);

    let confirmed = host2
        .runs
        .confirm_process_release(&ConfirmProcessRelease {
            recovery_id: recovery.id.clone(),
            run_id: None,
            target: RecoveryTarget::Instance {
                session_id: session_id.into(),
                instance_id: instance_id.into(),
            },
            processes_stopped: true,
            note: "已核实旧作业进程不存在".into(),
        })
        .unwrap();
    assert!(confirmed.release.as_ref().is_some_and(|r| r.applies));
    assert!(
        write_acquirable_now(&host2, &root),
        "workspace write lock must release immediately after confirmed release"
    );

    // 按原独立作业授权重启：创建 seq 2 新实例并保留 seq 1 历史实例。
    let restarted = host2
        .terminals
        .restart_background_job(job_id, None)
        .await
        .unwrap();
    let new_inst = restarted.instance.instance_id.clone();
    assert_ne!(new_inst, instance_id);
    assert_eq!(restarted.instance.seq, 2);
    let new_leader = wait_leader(&host2, &new_inst).await;
    guard.track_pid(new_leader);
    if let Some(sp) = host2.terminals.supervisor_pid_for_test(&new_inst) {
        guard.track_pid(sp);
    }
    wait_output_contains(&host2, &new_inst, "RESTARTED_OK").await;
    assert_eq!(
        host2
            .runs
            .store
            .lock()
            .unwrap()
            .job_instance_ids(job_id)
            .unwrap(),
        vec![instance_id.to_owned(), new_inst.clone()]
    );
    assert!(matches!(
        host2.terminals.stop(&new_inst),
        TerminalAnswer::Accepted
    ));
    let _ = wait_instance_ended(&host2, &new_inst).await;
    host2.shutdown().await;
    let _ = innocent.kill();
    let _ = innocent.wait();
}

/// 6. 篡改 `.token` + 真实存活监督器：零信号拒接、保留活作业阻塞保护与写锁。
#[tokio::test]
async fn tampered_token_rejects_reattach_with_zero_signals_and_holds_write_lock() {
    let mut guard = ProcessGroupGuard::default();
    let (data, exec, _project, _tools, ws_id, root) = prepare_host_dirs().await;

    let (instance_id, sup_pid, leader, rel) = {
        let host = launch_host(data.path(), exec.path()).await;
        let (_job_id, instance_id, sup_pid, leader, rel) =
            start_and_promote_armed_job(&host, &ws_id, "sleep 120", None).await;
        guard.track_pid(sup_pid);
        guard.track_pid(leader);
        let tok_path = detached_jobs::token_path_for_socket(&host.runs.area, &rel).unwrap();
        detached_jobs::write_private_atomic(&tok_path, b"tampered-invalid-token").unwrap();
        host.simulate_crash_for_test().await;
        (instance_id, sup_pid, leader, rel)
    };

    let host2 = launch_host(data.path(), exec.path()).await;
    assert!(
        pid_alive(sup_pid),
        "tampered token must not signal supervisor"
    );
    assert!(pid_alive(leader), "tampered token must not signal leader");
    assert!(
        write_held_now(&host2, &root),
        "tampered token must keep workspace write lock held"
    );
    let rec = host2
        .runs
        .store
        .lock()
        .unwrap()
        .terminal_instance(&instance_id)
        .unwrap()
        .unwrap();
    assert!(matches!(
        rec.view.instance.state,
        TerminalState::Lost { .. }
    ));
    assert!(
        data.path().join(&rel).exists(),
        "live socket must not be blindly unlinked when supervisor is still alive"
    );
    host2.shutdown().await;
}

/// 7. 离线 `grant_expires_at_ms` 监督器自停 + 已撤销/隔离授权重启走 `stop_only` 通道安全收束。
#[tokio::test]
async fn offline_expiry_auto_stops_and_revoked_grant_triggers_stop_only_on_reattach() {
    let mut guard = ProcessGroupGuard::default();

    // 7a. 离线到期自停。
    {
        let (data, exec, _project, _tools, ws_id, root) = prepare_host_dirs().await;
        let (instance_id, leader) = {
            let host = launch_host(data.path(), exec.path()).await;
            let (_job_id, instance_id, sup_pid, leader, _rel) =
                start_and_promote_armed_job(&host, &ws_id, "sleep 120", Some(900)).await;
            guard.track_pid(sup_pid);
            guard.track_pid(leader);
            host.simulate_crash_for_test().await;
            (instance_id, leader)
        };
        for _ in 0..120 {
            if !pid_alive(leader) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(
            !pid_alive(leader),
            "detached supervisor must autonomously stop job leader when grant_expires_at_ms expires offline"
        );
        let host2 = launch_host(data.path(), exec.path()).await;
        let rec = host2
            .runs
            .store
            .lock()
            .unwrap()
            .terminal_instance(&instance_id)
            .unwrap()
            .unwrap();
        assert!(rec.view.instance.ended_at.is_some());
        assert!(matches!(
            rec.view.instance.collection,
            Some(ProcessCollection::Collected { .. })
        ));
        assert!(write_acquirable_now(&host2, &root));
        host2.shutdown().await;
    }

    // 7b. 授权被撤销（或隔离）后重启：经已验真监督器走 stop_only: true 收束。
    {
        let (data, exec, _project, _tools, ws_id, root) = prepare_host_dirs().await;
        let (job_id, instance_id, leader) = {
            let host = launch_host(data.path(), exec.path()).await;
            let (job_id, instance_id, sup_pid, leader, _rel) =
                start_and_promote_armed_job(&host, &ws_id, "sleep 120", None).await;
            guard.track_pid(sup_pid);
            guard.track_pid(leader);
            let grant_id = host
                .runs
                .store
                .lock()
                .unwrap()
                .background_job_record(&job_id)
                .unwrap()
                .unwrap()
                .grant_id;
            host.runs
                .store
                .lock()
                .unwrap()
                .inject_failure_for_test(&format!(
                    "UPDATE background_job_grant SET revoked_at = 12345, revoke_reason = '测试撤权' WHERE id = '{grant_id}';"
                ));
            host.simulate_crash_for_test().await;
            (job_id, instance_id, leader)
        };

        let host2 = launch_host(data.path(), exec.path()).await;
        assert!(
            !pid_alive(leader),
            "revoked grant must trigger stop_only: true on reattach and stop leader"
        );
        let rec = host2
            .runs
            .store
            .lock()
            .unwrap()
            .terminal_instance(&instance_id)
            .unwrap()
            .unwrap();
        assert!(rec.view.instance.ended_at.is_some());
        assert!(matches!(
            rec.view.instance.collection,
            Some(ProcessCollection::Collected { .. })
        ));
        let job = host2
            .runs
            .store
            .lock()
            .unwrap()
            .background_job_record(&job_id)
            .unwrap()
            .unwrap();
        assert_eq!(job.detach_stage, DetachStage::None);
        assert!(write_acquirable_now(&host2, &root));
        assert!(jobs_dir_entries(data.path()).is_empty());
        host2.shutdown().await;
    }

    // 7c. #171 满盘撤权隔离标记（workspace 规则被写入本地撤权隔离文件）后重启：经已验真监督器走 stop_only: true 收束。
    {
        let (data, exec, _project, _tools, ws_id, root) = prepare_host_dirs().await;
        let extra_dir = short_tempdir();
        let extra_path = extra_dir.path().canonicalize().unwrap();
        let (job_id, instance_id, leader) = {
            let host = launch_host(data.path(), exec.path()).await;
            host.runs
                .store
                .lock()
                .unwrap()
                .inject_failure_for_test(&format!(
                    "PRAGMA foreign_keys = OFF;
                     INSERT INTO workspace_rule (id, workspace_id, path, action, purpose, approval_id, saved_at)
                     VALUES (777, '{ws_id}', '{}', 'read', 'test quarantine', 'apr-777', 1);
                     INSERT INTO workspace_rule_set (workspace_id, version) VALUES ('{ws_id}', 1)
                     ON CONFLICT (workspace_id) DO UPDATE SET version = version + 1;
                     PRAGMA foreign_keys = ON;",
                    extra_path.display()
                ));
            let (job_id, instance_id, sup_pid, leader, _rel) =
                start_and_promote_armed_job(&host, &ws_id, "sleep 120", None).await;
            guard.track_pid(sup_pid);
            guard.track_pid(leader);
            host.runs
                .quarantine
                .record_rule(777, &ws_id, crate::shared::now_millis())
                .unwrap();
            host.simulate_crash_for_test().await;
            (job_id, instance_id, leader)
        };

        let host2 = launch_host(data.path(), exec.path()).await;
        assert!(
            !pid_alive(leader),
            "quarantined rule must trigger stop_only: true on reattach and stop leader"
        );
        let rec = host2
            .runs
            .store
            .lock()
            .unwrap()
            .terminal_instance(&instance_id)
            .unwrap()
            .unwrap();
        assert!(rec.view.instance.ended_at.is_some());
        assert!(matches!(
            rec.view.instance.collection,
            Some(ProcessCollection::Collected { .. })
        ));
        let job = host2
            .runs
            .store
            .lock()
            .unwrap()
            .background_job_record(&job_id)
            .unwrap()
            .unwrap();
        assert_eq!(job.detach_stage, DetachStage::None);
        assert!(write_acquirable_now(&host2, &root));
        host2.shutdown().await;
    }
}

/// 8. 主动确认退出先 `quit_disarmed` + `DisableDetachOnCrash` 再停止（零残留），强制退出不伪造 `Collected`。
#[tokio::test]
async fn clean_quit_disarms_and_leaves_zero_leftovers_while_force_quit_preserves_pending() {
    let mut guard = ProcessGroupGuard::default();

    // 8a. 干净确认退出。
    {
        let (data, exec, _project, _tools, ws_id, _root) = prepare_host_dirs().await;
        let host = launch_host(data.path(), exec.path()).await;
        let (job_id, instance_id, sup_pid, leader, _rel) =
            start_and_promote_armed_job(&host, &ws_id, "sleep 120", None).await;
        guard.track_pid(sup_pid);
        guard.track_pid(leader);

        let requested = host.request_quit().unwrap();
        let quit_id = requested.id.expect("quit request id");
        let _ = host.confirm_quit(&quit_id).await.unwrap();
        let _ = host.final_quit(&quit_id, false, &[]).await.unwrap();

        assert!(
            !pid_alive(leader),
            "clean quit must stop armed background job"
        );
        assert!(
            jobs_dir_entries(data.path()).is_empty(),
            "clean quit must leave zero files in jobs/: {:?}",
            jobs_dir_entries(data.path())
        );
        let stored = host
            .runs
            .store
            .lock()
            .unwrap()
            .background_job_record(&job_id)
            .unwrap()
            .unwrap();
        assert_eq!(stored.detach_stage, DetachStage::None);
        let rec = host
            .runs
            .store
            .lock()
            .unwrap()
            .terminal_instance(&instance_id)
            .unwrap()
            .unwrap();
        assert!(matches!(
            rec.view.instance.collection,
            Some(ProcessCollection::Collected { .. })
        ));
    }

    // 8b. 强制退出不伪造已收束。
    {
        let (data, exec, _project, _tools, ws_id, _root) = prepare_host_dirs().await;
        let host = launch_host(data.path(), exec.path()).await;
        let (_job_id, instance_id, sup_pid, leader, _rel) =
            start_and_promote_armed_job(&host, &ws_id, "sleep 120", None).await;
        guard.track_pid(sup_pid);
        guard.track_pid(leader);
        let _ = host.terminals.force_close();
        let rec = host
            .runs
            .store
            .lock()
            .unwrap()
            .terminal_instance(&instance_id)
            .unwrap()
            .unwrap();
        assert!(
            !matches!(
                rec.view.instance.collection,
                Some(ProcessCollection::Collected { .. })
            ),
            "force_close must never fabricate Collected"
        );
    }
}

/// 9. 旧协议（v18）存活脱离监督器：宿主经升级兼容只停止通道核验 OS 身份与 token，下发 `stop_only: true` 并回收结局。
#[tokio::test]
async fn legacy_protocol_detached_supervisor_uses_authenticated_stop_only_upgrade_channel() {
    let (data, exec, _project, _tools, ws_id, root) = prepare_host_dirs().await;
    let platform = durio_platform::current();
    let my_pid = std::process::id();
    let my_started = platform
        .running_process(my_pid)
        .unwrap()
        .unwrap()
        .identity
        .started_micros;
    let boot_id = platform.boot_id().unwrap();
    let rel = detached_jobs::mint_detached_socket_rel();
    let tok = detached_jobs::mint_reattach_token();
    let job_id = "j-legacy-v18";
    let instance_id = "i-legacy-v18";

    let sock_path = {
        let area = StdArc::new(AppDataArea::reacquire(data.path()).unwrap());
        area.prepare_jobs_dir(&platform).unwrap();
        let tok_path = detached_jobs::token_path_for_socket(&area, &rel).unwrap();
        detached_jobs::write_private_atomic(&tok_path, tok.as_bytes()).unwrap();
        let sock_path = detached_jobs::resolve_detached_socket_path(&area, &rel).unwrap();
        let (mut store, _) = CoreStore::open(area).unwrap();
        let grant = durio_protocol::supervisor::ExecutionGrant {
            read_write: vec![root.display().to_string()],
            read_only: vec![],
            home: data.path().display().to_string(),
            denied: vec![],
            mach_services: vec![],
            listen: vec![],
        };
        store
            .begin_terminal(
                &NewSession {
                    id: "s-legacy",
                    workspace_id: &ws_id,
                    command: "sleep 60",
                    pty: false,
                    service_port: None,
                },
                &NewInstance {
                    id: instance_id,
                    session_id: "s-legacy",
                    grant: &grant,
                    access: &[],
                    run_id: None,
                },
            )
            .unwrap();
        store
            .hand_over_instance(&NewJob {
                id: job_id,
                grant_id: "g-legacy",
                instance_id,
                source_run_id: None,
                workspace_id: &ws_id,
                command_json: r#"{"kind":"shell","script":"sleep 60"}"#,
                cwd: root.to_str().unwrap(),
                grant: &grant,
                access: &[],
                write_scope_json: "{}",
                read_only_verified: false,
                grant_expires_at: None,
            })
            .unwrap();
        store
            .stage_job_detach(
                job_id,
                instance_id,
                &rel,
                &detached_jobs::sha256_hex(tok.as_bytes()),
                1,
                &boot_id,
            )
            .unwrap();
        store
            .arm_job_detach(job_id, instance_id, 1, my_pid, my_started)
            .unwrap();
        sock_path
    };

    // 模拟旧协议（v18）脱离监督器监听 socket。
    let listener = UnixListener::bind(&sock_path).unwrap();
    let expected_tok = tok.clone();
    let legacy_task = tokio::spawn(async move {
        let (stream, _) = tokio::time::timeout(Duration::from_secs(5), listener.accept())
            .await
            .expect("host must connect to legacy detached supervisor within 5s")
            .unwrap();
        let (read_half, mut write_half) = stream.into_split();
        let mut reader = BufReader::new(read_half);
        let hello = SupervisorFrame::DetachHello {
            job_id: job_id.into(),
            protocol_version: durio_protocol::PROTOCOL_VERSION - 1,
        };
        let mut raw = serde_json::to_vec(&hello).unwrap();
        raw.push(b'\n');
        write_half.write_all(&raw).await.unwrap();

        let mut line = String::new();
        reader.read_line(&mut line).await.unwrap();
        let cmd: SupervisorCommand = serde_json::from_str(&line).unwrap();
        match cmd {
            SupervisorCommand::Reattach {
                job_id: j,
                token,
                stop_only,
                tx_id,
                ..
            } => {
                assert_eq!(j, job_id);
                assert_eq!(token, expected_tok);
                assert!(
                    stop_only,
                    "host must automatically enforce stop_only: true against legacy protocol supervisor"
                );
                let reply = SupervisorFrame::Reattached {
                    job_id: job_id.into(),
                    exec_id: 1,
                    leader: my_pid,
                    started_micros: Some(my_started),
                    alive: false,
                    suspended: false,
                    exit: Some(ExecExit::Signal { signal: 15 }),
                    collection: Some(ProcessCollection::Collected { forced: false }),
                    buffered_output: Vec::new(),
                    dropped_bytes: 0,
                    tx_id,
                };
                let mut out = serde_json::to_vec(&reply).unwrap();
                out.push(b'\n');
                write_half.write_all(&out).await.unwrap();
            }
            other => panic!("expected Reattach command, got {other:?}"),
        }
    });

    let host = launch_host(data.path(), exec.path()).await;
    tokio::time::timeout(Duration::from_secs(5), legacy_task)
        .await
        .expect("legacy supervisor stop-only handshake must complete within 5s")
        .unwrap();

    let rec = host
        .runs
        .store
        .lock()
        .unwrap()
        .terminal_instance(instance_id)
        .unwrap()
        .unwrap();
    assert_eq!(
        rec.view.instance.state,
        TerminalState::Exited {
            exit: Some(ExecExit::Signal { signal: 15 }),
        }
    );
    assert!(matches!(
        rec.view.instance.collection,
        Some(ProcessCollection::Collected { forced: false })
    ));
    assert!(write_acquirable_now(&host, &root));
    assert!(jobs_dir_entries(data.path()).is_empty());
    host.shutdown().await;
}

/// 10. 同 Workspace 共享旧批次的多作业启动预锁无自互锁，且在开放写入入口前同步持锁。
#[tokio::test]
async fn startup_prelock_handles_co_resident_jobs_and_batch_without_self_deadlock() {
    let (data, exec, _project, _tools, ws_id, root) = prepare_host_dirs().await;
    {
        let area = StdArc::new(AppDataArea::reacquire(data.path()).unwrap());
        let (mut store, _) = CoreStore::open(area).unwrap();
        let binding = durio_protocol::app::ProviderBinding {
            service_id: None,
            agent_provider: "pi-sdk".into(),
            sdk_package: "pi".into(),
            sdk_version: "1.4.0".into(),
            adapter_version: "1".into(),
            model_service: "svc".into(),
            model_id: "fake".into(),
            protocol: "openai-responses".into(),
            upstream_base_url: "http://127.0.0.1:1/v1".into(),
            relay_endpoint: "http://127.0.0.1:2/runs/r-shared/v1".into(),
            credential_source: None,
            model_source: None,
            parameters: None,
        };
        store
            .accept_run(crate::store::NewRun {
                run_id: "r-shared",
                workspace_id: &ws_id,
                input: "shared batch",
                binding: &binding,
            })
            .unwrap();
        let batch = store.begin_change_batch("r-shared").unwrap();
        store
            .record_baseline(
                &batch,
                root.to_str().unwrap(),
                &crate::baseline::Capture::default(),
            )
            .unwrap();
        let grant = durio_protocol::supervisor::ExecutionGrant {
            read_write: vec![root.display().to_string()],
            read_only: vec![],
            home: data.path().display().to_string(),
            denied: vec![],
            mach_services: vec![],
            listen: vec![],
        };
        for (idx, source_run) in [
            ("1", Some("r-shared")),
            ("2", Some("r-shared")),
            ("3", None),
        ] {
            let sid = format!("s-co-{idx}");
            let iid = format!("i-co-{idx}");
            let jid = format!("j-co-{idx}");
            let gid = format!("g-co-{idx}");
            store
                .begin_terminal(
                    &NewSession {
                        id: &sid,
                        workspace_id: &ws_id,
                        command: "sleep 30",
                        pty: false,
                        service_port: None,
                    },
                    &NewInstance {
                        id: &iid,
                        session_id: &sid,
                        grant: &grant,
                        access: &[],
                        run_id: source_run,
                    },
                )
                .unwrap();
            store
                .hand_over_instance(&NewJob {
                    id: &jid,
                    grant_id: &gid,
                    instance_id: &iid,
                    source_run_id: source_run,
                    workspace_id: &ws_id,
                    command_json: r#"{"kind":"shell","script":"sleep 30"}"#,
                    cwd: root.to_str().unwrap(),
                    grant: &grant,
                    access: &[],
                    write_scope_json: "{}",
                    read_only_verified: false,
                    grant_expires_at: None,
                })
                .unwrap();
        }
    }

    // 必须在超时内完成启动（无自互锁），且启动完成瞬间即已持有写锁。
    let host = tokio::time::timeout(
        Duration::from_secs(15),
        launch_host(data.path(), exec.path()),
    )
    .await
    .expect("co-resident jobs and shared batch must never self-deadlock during startup pre-lock");
    assert!(write_held_now(&host, &root));
    host.shutdown().await;
}

/// 11. 长／多字节路径导致 `sun_path` >= 104 字节：显式拒绝且不产生半成品文件，保持 `detach_stage = 'none'`。
#[test]
fn long_multibyte_app_data_path_rejects_sun_path_exceeding_104_bytes() {
    let base = short_tempdir();
    // 构造多字节 UTF-8 路径，使 `<dir>/jobs/<16-hex>.sock` + `\0` >= 104 字节。
    let deep = base
        .path()
        .join("中文长目录路径测试一二三四五六七八九十")
        .join("继续嵌套多字节目录确保超过百字节");
    std::fs::create_dir_all(&deep).unwrap();
    let area = AppDataArea::acquire(&deep).unwrap();
    let rel = detached_jobs::mint_detached_socket_rel();
    let err = detached_jobs::resolve_detached_socket_path(&area, &rel).unwrap_err();
    assert!(
        err.contains("104"),
        "error must explain 104-byte sun_path limit: {err}"
    );
    assert!(
        jobs_dir_entries(&deep).is_empty(),
        "rejected sun_path must not leave partial files"
    );
}

/// 12a. 子进程：启动真实宿主并武装独立后台作业后，直接 `SIGKILL` 杀掉宿主进程（使监督器过继给 PID 1）。
#[tokio::test]
#[ignore = "由 real_sigkill_host_leaves_armed_detached_job_alive_and_reattachable 以子进程运行"]
async fn sigkill_host_with_armed_detached_job_child() {
    let (data, exec, project, tools, ws_id, _root) = prepare_host_dirs().await;
    let host = launch_host(data.path(), exec.path()).await;
    let (_job_id, instance_id, sup_pid, leader, _rel) = start_and_promote_armed_job(
        &host,
        &ws_id,
        "echo SIGKILL_BEFORE; sleep 1; echo SIGKILL_ALIVE; sleep 120",
        None,
    )
    .await;
    wait_output_contains(&host, &instance_id, "SIGKILL_BEFORE").await;
    // 把 instance_id 写入 data/test-instance-id 供父进程校验，随即真实 SIGKILL 自杀。
    std::fs::write(data.path().join("test-instance-id"), &instance_id).unwrap();
    report_and_die(
        &[sup_pid, leader],
        &[data.path(), exec.path(), project.path(), tools.path()],
    );
}

/// 12b. 真实 `SIGKILL` 崩溃与 PID-1 过继重连：监督器在宿主真实 `SIGKILL` 后不因 stderr EPIPE 崩溃，
/// 新宿主成功验真、轮换 token、回放离线输出、接续控制，停止后干净退出无 `ECHILD` 且零残留。
#[test]
fn real_sigkill_host_leaves_armed_detached_job_alive_and_reattachable() {
    let child = KilledChild::run(
        "run_manager::tests::detached_jobs::sigkill_host_with_armed_detached_job_child",
    );
    let sup_pid = child.pids[0];
    let leader = child.pids[1];
    let (data, exec, workspace) = (
        child.leftovers[0].clone(),
        child.leftovers[1].clone(),
        child.leftovers[2].clone(),
    );
    let root = workspace.canonicalize().unwrap();
    let instance_id = std::fs::read_to_string(data.join("test-instance-id"))
        .unwrap()
        .trim()
        .to_owned();

    assert!(
        pid_alive(sup_pid),
        "armed detached supervisor {sup_pid} must survive real host SIGKILL"
    );
    assert!(
        pid_alive(leader),
        "armed detached job leader {leader} must survive real host SIGKILL"
    );

    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let host = launch_host(&data, &exec).await;
        assert!(
            write_held_now(&host, &root),
            "reattached PID-1 supervisor job must pre-lock writes before write entries open"
        );
        wait_output_contains(&host, &instance_id, "SIGKILL_ALIVE").await;
        assert!(matches!(
            host.terminals.stop(&instance_id),
            TerminalAnswer::Accepted
        ));
        let ended = wait_instance_ended(&host, &instance_id).await;
        assert!(matches!(
            ended.instance.collection,
            Some(ProcessCollection::Collected { .. })
        ));
        for _ in 0..200 {
            if write_acquirable_now(&host, &root) && jobs_dir_entries(&data).is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        assert!(write_acquirable_now(&host, &root));
        assert!(jobs_dir_entries(&data).is_empty());
        let report = host.shutdown().await;
        assert!(
            report.problems.is_empty(),
            "stopping a PID-1 reparented reattached supervisor must have zero ECHILD/shutdown problems: {:?}",
            report.problems
        );
    });
}

/// 13（#117 B3 & #118 #2）：DB `finalize_job_reattach_live` 刚推进 `current = sha(T2)` 但尚未 `promote_next_token`
/// 即发生二次崩溃，随后第三次重启在 `prepare_reattach_rotation` 写完新 `.next.token = T3` 后、发 `Reattach` 前再崩溃：
/// 必须先将 `.next.token` 里的 `T2` 原子镜像到 `.token`（0600），绝不抹掉磁盘上唯一有效令牌；并验证 `CommitTokenRotation` 后崩溃窗口。
#[tokio::test]
async fn double_crash_after_finalize_before_promote_preserves_t2_and_recovers_after_third_crash() {
    let mut guard = ProcessGroupGuard::default();
    let (data, exec, _project, _tools, ws_id, root) = prepare_host_dirs().await;

    let (job_id, instance_id, rel) = {
        let host = launch_host(data.path(), exec.path()).await;
        let (job_id, instance_id, sup_pid, leader, rel) =
            start_and_promote_armed_job(&host, &ws_id, "echo B3_START; sleep 60", None).await;
        guard.track_pid(sup_pid);
        guard.track_pid(leader);
        wait_output_contains(&host, &instance_id, "B3_START").await;
        host.simulate_crash_for_test().await;
        (job_id, instance_id, rel)
    };
    let _cleanup = FaultCleanup(job_id.clone());

    // Restart 1：在 DB finalize_job_reattach_live 提交（current = sha(T2), gen = 2, pending = NULL）后、
    // promote_next_token 前崩溃！此时磁盘仍为 .token = T1, .next.token = T2；监督器仍为 current = T1, pending = T2。
    arm_reattach_fault_for_test(&job_id, ReattachFault::AfterFinalizeBeforePromote);
    let sha_t2 = {
        let host = launch_host(data.path(), exec.path()).await;
        assert!(write_held_now(&host, &root));
        let stored = host
            .runs
            .store
            .lock()
            .unwrap()
            .background_job_record(&job_id)
            .unwrap()
            .unwrap();
        assert_eq!(stored.token_generation, 2);
        assert!(stored.pending_token_sha256.is_none());
        let sha_t2 = stored.reattach_token_sha256.clone().unwrap();
        let next_path = detached_jobs::next_token_path_for_socket(&host.runs.area, &rel).unwrap();
        let next_tok = detached_jobs::read_private_file(&next_path)
            .unwrap()
            .expect(".next.token must still hold T2");
        assert_eq!(detached_jobs::sha256_hex(next_tok.as_bytes()), sha_t2);
        host.simulate_crash_for_test().await;
        sha_t2
    };

    // Restart 2：在 prepare_reattach_rotation 写出新 .next.token = T3 后、Reattach 到达监督器前再次崩溃（AfterPrepare）！
    // 若未将 T2 先镜像到 .token，则会把磁盘上唯一的 T2 覆盖成 T3，导致 Restart 3 永久认证失败！
    arm_reattach_fault_for_test(&job_id, ReattachFault::AfterPrepare);
    {
        let host = launch_host(data.path(), exec.path()).await;
        assert!(write_held_now(&host, &root));
        let cur_path = detached_jobs::token_path_for_socket(&host.runs.area, &rel).unwrap();
        let cur_tok = detached_jobs::read_private_file(&cur_path)
            .unwrap()
            .expect(".token must hold mirrored T2");
        assert_eq!(
            detached_jobs::sha256_hex(cur_tok.as_bytes()),
            sha_t2,
            "prepare_reattach_rotation must atomically mirror T2 to .token before overwriting .next.token"
        );
        assert_eq!(
            std::fs::metadata(&cur_path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        host.simulate_crash_for_test().await;
    }

    // Restart 3：在 CommitTokenRotation 之后、attach_reconnected_job 之前崩溃（AfterCommitTokenRotation）：
    // 监督器已推进到 T3，DB 与磁盘 .token 也已是 T3。
    arm_reattach_fault_for_test(&job_id, ReattachFault::AfterCommitTokenRotation);
    {
        let host = launch_host(data.path(), exec.path()).await;
        assert!(write_held_now(&host, &root));
        let stored = host
            .runs
            .store
            .lock()
            .unwrap()
            .background_job_record(&job_id)
            .unwrap()
            .unwrap();
        assert_eq!(stored.token_generation, 3);
        host.simulate_crash_for_test().await;
    }

    // Restart 4：正常重启必须使用 T3 成功重连并推进到 generation = 4，绝不掉入 recovery_unverified！
    clear_reattach_fault_for_test(&job_id);
    let host_final = launch_host(data.path(), exec.path()).await;
    let stored_final = host_final
        .runs
        .store
        .lock()
        .unwrap()
        .background_job_record(&job_id)
        .unwrap()
        .unwrap();
    assert_eq!(stored_final.token_generation, 4);
    assert!(matches!(
        host_final.terminals.stop(&instance_id),
        TerminalAnswer::Accepted
    ));
    let _ = wait_instance_ended(&host_final, &instance_id).await;
    host_final.shutdown().await;
}

/// 14（#117 B5）：已持久化 `stop_requested_at` 的 `armed` 脱离作业在宽限期内宿主崩溃后，
/// 重启必须强制走 `stop_only: true` 完成收束，绝不以可交互 `Live { stopping: None }` 重连。
#[tokio::test]
async fn persisted_stop_requested_at_across_crash_forces_stop_only_and_never_reattaches_live() {
    let mut guard = ProcessGroupGuard::default();
    let (data, exec, _project, _tools, ws_id, root) = prepare_host_dirs().await;

    let (job_id, instance_id) = {
        let host = launch_host(data.path(), exec.path()).await;
        // 捕获 SIGTERM 以便 stop_target 落盘 stop_requested_at 后进程在宽限期内仍存活。
        let (job_id, instance_id, sup_pid, leader, _rel) = start_and_promote_armed_job(
            &host,
            &ws_id,
            "trap '' TERM; echo TRAP_TERM_READY; sleep 60",
            None,
        )
        .await;
        guard.track_pid(sup_pid);
        guard.track_pid(leader);
        wait_output_contains(&host, &instance_id, "TRAP_TERM_READY").await;

        assert_eq!(host.terminals.stop(&instance_id), TerminalAnswer::Accepted);
        let rec = host
            .runs
            .store
            .lock()
            .unwrap()
            .terminal_instance(&instance_id)
            .unwrap()
            .unwrap();
        assert!(
            rec.view.instance.stop_requested_at.is_some(),
            "stop_requested_at must be persisted before simulated crash"
        );
        // 立即模拟宿主崩溃（在 2s SIGTERM 宽限期满前）。
        host.simulate_crash_for_test().await;
        (job_id, instance_id)
    };

    let host2 = launch_host(data.path(), exec.path()).await;
    let rec = host2
        .runs
        .store
        .lock()
        .unwrap()
        .terminal_instance(&instance_id)
        .unwrap()
        .unwrap();
    assert!(
        rec.view.instance.ended_at.is_some(),
        "stopped armed job must be terminated via stop_only on restart, not reattached live: {:?}",
        rec.view.instance
    );
    assert!(
        matches!(
            rec.view.instance.collection,
            Some(ProcessCollection::Collected { .. })
        ),
        "stop_only must collect process group: {:?}",
        rec.view.instance.collection
    );
    assert!(
        matches!(
            host2.terminals.input(&instance_id, "should-fail\n", false),
            TerminalAnswer::Refused { .. }
        ),
        "stopped job must never accept interactive input after restart"
    );
    let stored = host2
        .runs
        .store
        .lock()
        .unwrap()
        .background_job_record(&job_id)
        .unwrap()
        .unwrap();
    assert_eq!(stored.detach_stage, DetachStage::None);
    assert!(write_acquirable_now(&host2, &root));
    host2.shutdown().await;
}

/// 15（#117 B7）：离线自然退出作业在宿主重连写库（`finalize_job_reattach_exited`）失败时，
/// 宿主绝不提前确认 `CommitTokenRotation`，监督器保留 `.sock`、退出码与离线输出；下次重启写库恢复后完整落盘。
#[tokio::test]
async fn exited_reattach_db_commit_failure_keeps_supervisor_alive_and_recovers_exit_and_output_on_retry()
 {
    let mut guard = ProcessGroupGuard::default();
    let (data, exec, _project, _tools, ws_id, root) = prepare_host_dirs().await;

    let (job_id, instance_id, sup_pid, rel) = {
        let host = launch_host(data.path(), exec.path()).await;
        let (job_id, instance_id, sup_pid, leader, rel) = start_and_promote_armed_job(
            &host,
            &ws_id,
            "echo BOOT_OK; sleep 0.5; echo PRESERVE_ON_DB_FAIL; exit 42",
            None,
        )
        .await;
        guard.track_pid(sup_pid);
        guard.track_pid(leader);
        wait_output_contains(&host, &instance_id, "BOOT_OK").await;
        host.simulate_crash_for_test().await;
        (job_id, instance_id, sup_pid, rel)
    };
    let _cleanup = FaultCleanup(job_id.clone());

    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert!(pid_alive(sup_pid));

    // Restart 1：注入 finalize_job_reattach_exited 写库失败。
    arm_reattach_fault_for_test(&job_id, ReattachFault::FailExitedDbCommit);
    {
        let host2 = launch_host(data.path(), exec.path()).await;
        assert!(
            write_held_now(&host2, &root),
            "write lock must stay retained when exited DB commit fails"
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(
            pid_alive(sup_pid),
            "detached supervisor must stay alive when host DB commit fails without CommitTokenRotation"
        );
        assert!(
            data.path().join(&rel).exists(),
            "detached socket must stay intact for retry"
        );
        host2.simulate_crash_for_test().await;
    }

    // Restart 2：恢复写库，必须完整取回退出码 42 与离线输出 PRESERVE_ON_DB_FAIL 并释放写锁与文件！
    clear_reattach_fault_for_test(&job_id);
    let host3 = launch_host(data.path(), exec.path()).await;
    let rec = host3
        .runs
        .store
        .lock()
        .unwrap()
        .terminal_instance(&instance_id)
        .unwrap()
        .unwrap();
    assert_eq!(
        rec.view.instance.state,
        TerminalState::Exited {
            exit: Some(ExecExit::Code { code: 42 }),
        },
        "retry after DB commit failure must recover real exit code 42"
    );
    let out_text = decode_output_text(&host3.terminals.output(&instance_id));
    assert!(
        out_text.contains("PRESERVE_ON_DB_FAIL"),
        "retry after DB commit failure must preserve offline output: {out_text:?}"
    );
    assert!(write_acquirable_now(&host3, &root));
    assert!(jobs_dir_entries(data.path()).is_empty());
    host3.shutdown().await;
}

/// 16（#118 O3b）：离线自然退出但回报 `collection == Pending` 时，必须保留写入归属占用直至残留成员收束，
/// 绝不因主进程已自然退出而提前释放写锁。
#[tokio::test]
async fn natural_leader_exit_with_pending_collection_retains_write_lock() {
    let mut guard = ProcessGroupGuard::default();
    let (data, exec, _project, _tools, ws_id, root) = prepare_host_dirs().await;
    let platform = durio_platform::current();
    let my_pid = std::process::id();
    let my_started = platform
        .running_process(my_pid)
        .unwrap()
        .unwrap()
        .identity
        .started_micros;
    let boot_id = platform.boot_id().unwrap();
    let rel = detached_jobs::mint_detached_socket_rel();
    let tok = detached_jobs::mint_reattach_token();
    let job_id = "j-nat-pending";
    let instance_id = "i-nat-pending";

    // 启动一个存活的独立进程组（Stdio::null + guard），模拟仍未收束的残留进程组。
    let mut lingering = Command::new("/bin/sleep")
        .arg("120")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let lingering_pid = lingering.id();
    guard.track_pid(lingering_pid);
    let lingering_started = platform
        .running_process(lingering_pid)
        .unwrap()
        .unwrap()
        .identity
        .started_micros;

    let sock_path = {
        let area = StdArc::new(AppDataArea::reacquire(data.path()).unwrap());
        area.prepare_jobs_dir(&platform).unwrap();
        let tok_path = detached_jobs::token_path_for_socket(&area, &rel).unwrap();
        detached_jobs::write_private_atomic(&tok_path, tok.as_bytes()).unwrap();
        let sock_path = detached_jobs::resolve_detached_socket_path(&area, &rel).unwrap();
        let (mut store, _) = CoreStore::open(area).unwrap();
        let grant = durio_protocol::supervisor::ExecutionGrant {
            read_write: vec![root.display().to_string()],
            read_only: vec![],
            home: data.path().display().to_string(),
            denied: vec![],
            mach_services: vec![],
            listen: vec![],
        };
        store
            .begin_terminal(
                &NewSession {
                    id: "s-nat-pending",
                    workspace_id: &ws_id,
                    command: "sleep 60",
                    pty: false,
                    service_port: None,
                },
                &NewInstance {
                    id: instance_id,
                    session_id: "s-nat-pending",
                    grant: &grant,
                    access: &[],
                    run_id: None,
                },
            )
            .unwrap();
        store
            .hand_over_instance(&NewJob {
                id: job_id,
                grant_id: "g-nat-pending",
                instance_id,
                source_run_id: None,
                workspace_id: &ws_id,
                command_json: r#"{"kind":"shell","script":"sleep 60"}"#,
                cwd: root.to_str().unwrap(),
                grant: &grant,
                access: &[],
                write_scope_json: "{}",
                read_only_verified: false,
                grant_expires_at: None,
            })
            .unwrap();
        store
            .stage_job_detach(
                job_id,
                instance_id,
                &rel,
                &detached_jobs::sha256_hex(tok.as_bytes()),
                1,
                &boot_id,
            )
            .unwrap();
        store
            .arm_job_detach(job_id, instance_id, 1, my_pid, my_started)
            .unwrap();
        sock_path
    };

    // 模拟脱离监督器回报组长自然退出（code 0）但 collection == Pending（且未知启动时刻，需要人工释放保持持锁）。
    let listener = UnixListener::bind(&sock_path).unwrap();
    let expected_tok = tok.clone();
    let mock_sup = tokio::spawn(async move {
        let (stream, _) = tokio::time::timeout(Duration::from_secs(5), listener.accept())
            .await
            .unwrap()
            .unwrap();
        let (read_half, mut write_half) = stream.into_split();
        let mut reader = BufReader::new(read_half);
        let hello = SupervisorFrame::DetachHello {
            job_id: job_id.into(),
            protocol_version: durio_protocol::PROTOCOL_VERSION,
        };
        let mut raw = serde_json::to_vec(&hello).unwrap();
        raw.push(b'\n');
        write_half.write_all(&raw).await.unwrap();

        let mut line = String::new();
        reader.read_line(&mut line).await.unwrap();
        let cmd: SupervisorCommand = serde_json::from_str(&line).unwrap();
        let tx_id = match cmd {
            SupervisorCommand::Reattach { token, tx_id, .. } => {
                assert_eq!(token, expected_tok);
                tx_id
            }
            other => panic!("expected Reattach, got {other:?}"),
        };
        let reply = SupervisorFrame::Reattached {
            job_id: job_id.into(),
            exec_id: 1,
            leader: lingering_pid,
            // 省略 started_micros（身份不明）确保 settle_left 必须持续持有写锁直至人工释放或进程收束。
            started_micros: None,
            alive: false,
            suspended: false,
            exit: Some(ExecExit::Code { code: 0 }),
            collection: Some(ProcessCollection::Pending {
                running: vec![lingering_pid],
                detail: "组长已自然退出但子成员仍在运行".into(),
            }),
            buffered_output: Vec::new(),
            dropped_bytes: 0,
            tx_id: tx_id.clone(),
        };
        let mut out = serde_json::to_vec(&reply).unwrap();
        out.push(b'\n');
        write_half.write_all(&out).await.unwrap();

        let mut commit_line = String::new();
        if let Ok(Ok(n)) =
            tokio::time::timeout(Duration::from_secs(3), reader.read_line(&mut commit_line)).await
            && n > 0
        {
            let ack = SupervisorFrame::TokenRotationCommitted {
                job_id: job_id.into(),
                tx_id,
            };
            let mut ack_raw = serde_json::to_vec(&ack).unwrap();
            ack_raw.push(b'\n');
            let _ = write_half.write_all(&ack_raw).await;
        }
    });

    let _ = lingering_started;
    let host = launch_host(data.path(), exec.path()).await;
    tokio::time::timeout(Duration::from_secs(5), mock_sup)
        .await
        .unwrap()
        .unwrap();

    let rec = host
        .runs
        .store
        .lock()
        .unwrap()
        .terminal_instance(instance_id)
        .unwrap()
        .unwrap();
    assert_eq!(
        rec.view.instance.state,
        TerminalState::Exited {
            exit: Some(ExecExit::Code { code: 0 }),
        }
    );
    assert!(matches!(
        rec.view.instance.collection,
        Some(ProcessCollection::Pending { .. })
    ));
    assert!(
        write_held_now(&host, &root),
        "natural leader exit with collection == Pending MUST retain write lock"
    );

    let _ = lingering.kill();
    let _ = lingering.wait();
    host.shutdown().await;
}

/// 17（#118 #1）：从非 Tokio OS 线程（模拟同步 Tauri 命令 `keep_service`）调用 `host.runs.keep_service`，
/// 验证完整走完 `staged -> armed` 并写入 `jobs/live-registry.json`。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sync_non_tokio_thread_keep_service_completes_armed_and_writes_live_registry() {
    let (data, exec, _project, _tools, ws_id, root) = prepare_host_dirs().await;
    let host = launch_host(data.path(), exec.path()).await;

    let binding = durio_protocol::app::ProviderBinding {
        agent_provider: "pi-sdk".into(),
        sdk_package: "@earendil-works/pi-coding-agent".into(),
        sdk_version: "1.4.0".into(),
        adapter_version: "0.1.0".into(),
        service_id: None,
        model_service: "synthetic".into(),
        model_id: "fake-model".into(),
        protocol: "openai-responses".into(),
        upstream_base_url: "http://127.0.0.1:1/v1".into(),
        relay_endpoint: "http://127.0.0.1:2/runs/run-sync-keep/v1".into(),
        credential_source: None,
        model_source: None,
        parameters: None,
    };
    let run_id = host
        .runs
        .store
        .lock()
        .unwrap()
        .accept_run(crate::store::NewRun {
            run_id: "run-sync-keep",
            workspace_id: &ws_id,
            input: "sync keep_service test",
            binding: &binding,
        })
        .unwrap()
        .id;

    let instance_id = "inst-sync-keep".to_owned();
    let basis = crate::workspace_execution::basis(&host.toolchain).unwrap();
    let mut authorized = host
        .runs
        .supervisors
        .authorize(&instance_id, root.to_str().unwrap(), &basis)
        .unwrap();
    let port = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    authorized.grant.listen = vec![port];
    let sup = StdArc::new(host.runs.supervisors.spawn(&instance_id).await.unwrap());
    let ws_scope = WriteScope::new(&root, None);
    let lease = host.runs.writes.try_acquire_immediate(ws_scope).unwrap();

    let _session_id = host
        .terminals
        .launch_for_run(
            &instance_id,
            crate::terminal::RunService {
                run_id,
                workspace_id: ws_id.clone(),
                root: root.to_str().unwrap().to_owned(),
                command: "sleep 30".into(),
                port,
                authorized,
                access: Vec::new(),
                hold: Box::new(lease),
            },
            sup,
        )
        .unwrap();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while host
        .terminals
        .list_active()
        .unwrap()
        .iter()
        .find(|t| t.instance.instance_id == instance_id)
        .is_none_or(|t| t.instance.state != TerminalState::Running)
    {
        assert!(tokio::time::Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    let terminals = host.terminals.clone();
    let inst_for_thread = instance_id.clone();
    let kept = std::thread::spawn(move || {
        assert!(
            tokio::runtime::Handle::try_current().is_err(),
            "keep_service thread must run outside Tokio runtime"
        );
        terminals
            .hand_over(&inst_for_thread, |_| Ok(()), None)
            .expect("sync keep_service handover outside Tokio runtime must succeed")
    })
    .join()
    .expect("non-Tokio thread must not panic");

    let InstanceOwner::Job { job_id, .. } = &kept.instance.owner else {
        panic!("expected Job owner: {:?}", kept.instance.owner);
    };
    host.terminals
        .wait_detach_armed_for_test(job_id)
        .await
        .expect("keep_service from non-Tokio thread must finish staged -> armed");
    let stored = host
        .runs
        .store
        .lock()
        .unwrap()
        .background_job_record(job_id)
        .unwrap()
        .unwrap();
    assert_eq!(stored.detach_stage, DetachStage::Armed);
    assert!(stored.supervisor_pid.is_some());
    let reg_raw =
        std::fs::read_to_string(detached_jobs::live_registry_path(&host.runs.area)).unwrap();
    assert!(reg_raw.contains(job_id));

    assert_eq!(host.terminals.stop(&instance_id), TerminalAnswer::Accepted);
    let _ = wait_instance_ended(&host, &instance_id).await;
    host.shutdown().await;
}
