//! 票 175 端到端回归：
//! 1. 真实 Gateway `SIGSTOP` → 3 次心跳未应答进入失联观测态（非 EOF fail，保留活 Run 与并发槽位），
//!    阻断新派发／队列出队／Relay 新请求，且预排队旧代次 Relay 在 `SIGCONT` 恢复后仍被拒发；
//! 2. `Pong` 事件上界发现缺失序号严格记 `TraceGap` 且不伪造恢复；
//! 3. `handle_power_event(WillSleep / DidWake)` 5s 核对状态机：
//!    - 活跃 Run 自动恢复；手动暂停保持 `Paused`；已受理停止 + 迟到 `Started` 保持停止；
//!    - 挂起后台作业保持 `Suspended`；墙钟过期审批与过期作业立即转失效；
//! 4. 边缘竞态：漏收 `WillSleep` 直接 `DidWake`、`Awake` 与缓冲事件乱序、核对期二次休眠、
//!    核对期 `stop`／`revoke`／`quit` 立即抢占胜出。

use std::sync::{Arc, Mutex};
use std::time::Duration;

use durio_protocol::app::{
    ApprovalAnswer, ApprovalDecision, ApprovalState, GatewayStatus, QueueItemState,
    RunControlOutcome, RunFailureStage, RunPause, RunStatus, StopAnswer,
};
use durio_protocol::control::{GatewayFrame, HostFrame, RunEvent, ToolExecResult};
use durio_protocol::terminal::{StartTerminal, TerminalAnswer, TerminalMode, TerminalState};

use super::approvals::OUTSIDE_WRITE;
use super::*;
use crate::execution_gate::{PowerEvent, PowerPhase};
use crate::relay::SendSeam;
use crate::shared::now_millis;

struct SigContGuard(u32);
impl Drop for SigContGuard {
    fn drop(&mut self) {
        unsafe {
            libc::kill(self.0 as libc::pid_t, libc::SIGCONT);
        }
    }
}

fn gateway_pid(fx: &Fx) -> u32 {
    let status = fx
        .gateway
        .as_ref()
        .unwrap()
        .status()
        .borrow()
        .status
        .clone();
    match status {
        GatewayStatus::Connected { pid, .. }
        | GatewayStatus::ObservingDisconnected { pid, .. }
        | GatewayStatus::Sleeping { pid, .. }
        | GatewayStatus::Rechecking { pid, .. } => pid,
        other => panic!("expected live gateway status, got: {other:?}"),
    }
}

async fn wait_gateway_status<F>(fx: &Fx, predicate: F) -> GatewayStatus
where
    F: Fn(&GatewayStatus) -> bool,
{
    let mut rx = fx.gateway.as_ref().unwrap().status();
    tokio::time::timeout(
        Duration::from_secs(10),
        rx.wait_for(|u| predicate(&u.status)),
    )
    .await
    .expect("gateway status did not reach expected state")
    .unwrap()
    .status
    .clone()
}

async fn wait_gate_ready(fx: &Fx) {
    let mut rx = fx.manager.execution_gate().subscribe();
    tokio::time::timeout(
        Duration::from_secs(10),
        rx.wait_for(|s| s.power_phase == PowerPhase::Awake && s.can_dispatch()),
    )
    .await
    .expect("execution gate did not return to Awake + can_dispatch")
    .unwrap();
    let _ = wait_gateway_status(fx, |s| matches!(s, GatewayStatus::Connected { .. })).await;
}

async fn wait_upstream_count(fx: &Fx, expected: usize) {
    for _ in 0..400 {
        if fx.upstream.captured().await.len() >= expected {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!(
        "upstream did not receive {expected} request(s); got {}",
        fx.upstream.captured().await.len()
    );
}

async fn post_relay_request(fx: &Fx, run_id: &str, token: &str) -> reqwest::StatusCode {
    let url = format!("{}/responses", fx.manager.relay_for_test().endpoint(run_id));
    reqwest::Client::new()
        .post(url)
        .bearer_auth(token)
        .header("content-type", "application/json")
        .body(serde_json::json!({ "model": "fake-model", "input": "ping" }).to_string())
        .send()
        .await
        .expect("relay HTTP request completed")
        .status()
}

/// 真实 Gateway `SIGSTOP` 冻结：
/// - 3 次心跳未应答进入 `ObservingDisconnected`（不 drain fail 活 Run、不释放并发槽位）；
/// - 阻塞新 Run 派发、阻塞队列出队、阻塞 Relay 新模型请求（409 Conflict，零上游发送）；
/// - `SIGCONT` 后经匹配 `connection_epoch` 的 `Pong` 核对 `run_event_high_water` 一致后恢复 `Connected`，
///   原活 Run 与排队 Run 均顺利完成。
#[tokio::test]
async fn sigstop_real_gateway_enters_observing_disconnected_blocks_dispatch_queue_relay_and_recovers()
 {
    let fx = fx_with_power_options(Duration::from_millis(500), Duration::from_secs(3)).await;
    // 将并发上限设为 1，让第二条提交稳妥停在持久化队列中。
    fx.manager.set_max_concurrent_runs(1).unwrap();

    let run1 = fx.start("durio-fake:text-held");
    wait_upstream_count(&fx, 1).await;
    let queued = fx.start_queued_in(&fx.workspace_id, "durio-fake:pure-text");
    assert_eq!(queued.state, QueueItemState::Queued);

    let gw_pid = gateway_pid(&fx);
    let guard = SigContGuard(gw_pid);
    assert_eq!(
        unsafe { libc::kill(gw_pid as libc::pid_t, libc::SIGSTOP) },
        0
    );

    let obs = wait_gateway_status(&fx, |s| {
        matches!(s, GatewayStatus::ObservingDisconnected { .. })
    })
    .await;
    assert!(matches!(
        obs,
        GatewayStatus::ObservingDisconnected {
            pid,
            missed_heartbeats,
            ..
        } if pid == gw_pid && missed_heartbeats >= 3
    ));

    // 1. 活 Run 未被误判 Gateway 崩溃失败，且仍占用并发槽位。
    let detail1 = fx.manager.run_detail(&run1.id).unwrap().unwrap();
    assert!(
        matches!(detail1.run.status, RunStatus::Accepted | RunStatus::Running),
        "live run must NOT fail on ObservingDisconnected: {:?}",
        detail1.run.status
    );
    assert_eq!(fx.manager.execution_occupancy().unwrap().active, 1);

    // 2. readiness 与新 Run 派发、追问提交均被阻断；排队项保持 queued 不出队。
    let readiness = fx.manager.readiness();
    assert!(
        readiness
            .blocked
            .as_deref()
            .is_some_and(|b| b.contains("失联")),
        "readiness must report observing disconnect: {readiness:?}"
    );
    assert!(
        fx.manager
            .start_run(&new_turn(
                &fx.workspace_id,
                "blocked while disconnected",
                &key()
            ))
            .is_err()
    );
    assert_eq!(
        fx.store
            .lock()
            .unwrap()
            .queue_item(&queued.id)
            .unwrap()
            .unwrap()
            .state,
        QueueItemState::Queued
    );

    // 3. Relay 新模型请求被立刻拦截（409 Conflict），不发往上游。
    let token = fx
        .manager
        .relay_for_test()
        .token_for_test(&run1.id)
        .expect("live run still has open relay token");
    let before_upstream = fx.upstream.captured().await.len();
    let status = post_relay_request(&fx, &run1.id, &token).await;
    assert_eq!(status, reqwest::StatusCode::CONFLICT);
    assert_eq!(fx.upstream.captured().await.len(), before_upstream);

    // 4. SIGCONT 恢复：Pong 上界核对一致后解除失联观测态，释放上游后 Run1 与排队 Run2 均完成。
    drop(guard);
    let rec = wait_gateway_status(&fx, |s| matches!(s, GatewayStatus::Connected { .. })).await;
    assert!(matches!(rec, GatewayStatus::Connected { pid, .. } if pid == gw_pid));
    assert!(fx.manager.execution_gate().can_dispatch());

    fx.upstream.release().await;
    let done1 = fx.finished(&run1.id).await;
    assert_eq!(done1.run.status, RunStatus::Completed);

    let run2_id = fx.wait_queue_dispatched(&queued.id).await;
    let done2 = fx.finished(&run2_id).await;
    assert_eq!(done2.run.status, RunStatus::Completed);
    fx.shutdown().await;
}

/// 票 175：断联前已在途排队到 Relay `BeforeDecision` 的旧代次模型请求，即使后续 Gateway `SIGCONT`
/// 并恢复 `Connected`，旧代次请求仍被 Relay 最终判定拒绝（409 Conflict），绝不越权发往上游。
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn stale_epoch_relay_request_queued_before_disconnect_is_rejected_after_sigcont_recovery() {
    let fx = fx_with_power_options(Duration::from_millis(500), Duration::from_secs(3)).await;
    let run = fx.start("durio-fake:text-held");
    wait_upstream_count(&fx, 1).await;
    let token = fx
        .manager
        .relay_for_test()
        .token_for_test(&run.id)
        .expect("relay token open");

    let (reached_tx, reached_rx) = tokio::sync::oneshot::channel::<()>();
    let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
    let reached_tx = Arc::new(Mutex::new(Some(reached_tx)));
    let release_rx = Arc::new(Mutex::new(release_rx));
    fx.manager.relay_for_test().set_send_seam(
        SendSeam::BeforeDecision,
        Box::new(move |_| {
            if let Some(tx) = reached_tx.lock().unwrap().take() {
                let _ = tx.send(());
            }
            tokio::task::block_in_place(|| {
                let _ = release_rx.lock().unwrap().recv();
            });
        }),
    );

    let url = format!(
        "{}/responses",
        fx.manager.relay_for_test().endpoint(&run.id)
    );
    let req_task = tokio::spawn(async move {
        reqwest::Client::new()
            .post(url)
            .bearer_auth(token)
            .header("content-type", "application/json")
            .body(serde_json::json!({ "model": "fake-model", "input": "stale-epoch" }).to_string())
            .send()
            .await
            .unwrap()
            .status()
    });
    tokio::time::timeout(Duration::from_secs(5), reached_rx)
        .await
        .expect("relay request reached BeforeDecision")
        .unwrap();

    // 冻结 Gateway 进入 ObservingDisconnected（disconnect_epoch 递增），随后 SIGCONT 恢复 Connected。
    let gw_pid = gateway_pid(&fx);
    let guard = SigContGuard(gw_pid);
    assert_eq!(
        unsafe { libc::kill(gw_pid as libc::pid_t, libc::SIGSTOP) },
        0
    );
    let _ = wait_gateway_status(&fx, |s| {
        matches!(s, GatewayStatus::ObservingDisconnected { .. })
    })
    .await;
    drop(guard);
    let _ = wait_gateway_status(&fx, |s| matches!(s, GatewayStatus::Connected { .. })).await;

    let before_release_upstream = fx.upstream.captured().await.len();
    release_tx.send(()).unwrap();
    let status = tokio::time::timeout(Duration::from_secs(5), req_task)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        status,
        reqwest::StatusCode::CONFLICT,
        "stale pre-disconnect Relay request must be rejected even after SIGCONT recovery"
    );
    assert_eq!(
        fx.upstream.captured().await.len(),
        before_release_upstream,
        "stale Relay request must never reach upstream"
    );

    fx.upstream.release().await;
    let _ = fx.finished(&run.id).await;
    fx.shutdown().await;
}

/// 票 175（#117 B2 / Residual B2 / B8）：经真实 Gateway 帧流与 `SIGSTOP`/`SIGCONT` 触发失联观测态及真实 `Pong` 上界核对：
/// 1. Run 在 Step 1 取得真实并发槽与 `WriteLease` 后，链路丢弃 Step 2（`seq >= drop_from_seq`）的真实 `RunEvent`
///    （含 `FileOpRequested` 与后续 `AbortRun` 触发的 `ToolExecCancelled`），使真实 Gateway 继续持有该活 Run；
/// 2. `SIGSTOP` → `SIGCONT` 后，首轮真实 `Pong` 检出 `MissingRange`、记 `run_event_gap`（起点为已连续入库前缀 + 1
///    而非 1）与 `TraceGap`、关闭中继端点，且拒绝清除 `ObservingDisconnected`；
/// 3. 该缺口 Run 仍留在 Gateway 与 `self.live` 期间，后续多轮真实 `Pong` 与 `DidWake`（`reconcile_gateway_on_wake`）
///    均必须因 `UnresolvedGap` 保持 `ObservingDisconnected`、拒绝误放行，且不得重复刷写 `run_event_gap`；
/// 4. 解除 Gateway 侧等待且 `Finished` 同样在断流上丢失后，后续真实 `Pong` 经 `LostLiveRun -> terminate_lost_live_run`
///    回收活 Run，零泄漏释放并发槽与 `WriteLease`，下一轮 `Pong` 干净恢复 `Connected`。
#[tokio::test]
async fn pong_high_water_gap_records_trace_gap_and_refuses_clean_clear() {
    let fx = fx_with_power_options(Duration::from_millis(500), Duration::from_secs(3)).await;
    fx.manager.set_max_concurrent_runs(1).unwrap();

    // 1. Step 1 经真实 bash 工具执行取得并发槽与 WriteLease，再拦截 Step 2 起的所有真实 RunEvent。
    let run = fx.start("durio-fake:pause-two-batches");
    let pid_file = fx.workspace.join("durio-shell.pid");
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while !pid_file.exists() || fx.manager.acked(&run.id).is_none() {
        assert!(
            tokio::time::Instant::now() < deadline,
            "step 1 bash tool did not start and ack before timeout"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let ingested_before_gap = fx.manager.acked(&run.id).unwrap();
    let drop_from_seq = ingested_before_gap + 1;
    assert_eq!(fx.manager.execution_occupancy().unwrap().active, 1);

    let target_run_id = run.id.clone();
    let dropped_call_id: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let dropped_call_id_hook = dropped_call_id.clone();
    let saw_cancelled = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let saw_cancelled_hook = saw_cancelled.clone();
    let max_dropped_seq = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let max_dropped_seq_hook = max_dropped_seq.clone();
    let pong_with_run_count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let pong_with_run_hook = pong_with_run_count.clone();

    *fx.frame_filter.lock().unwrap() = Some(Box::new(move |frame| {
        match &frame {
            GatewayFrame::RunEvent { run_id, seq, event }
                if run_id == &target_run_id && *seq >= drop_from_seq =>
            {
                max_dropped_seq_hook.fetch_max(*seq, std::sync::atomic::Ordering::SeqCst);
                match event {
                    RunEvent::FileOpRequested { call_id, .. }
                    | RunEvent::ToolExecRequested { call_id, .. } => {
                        *dropped_call_id_hook.lock().unwrap() = Some(call_id.clone());
                    }
                    RunEvent::ToolExecCancelled { .. } => {
                        saw_cancelled_hook.store(true, std::sync::atomic::Ordering::SeqCst);
                    }
                    _ => {}
                }
                return None;
            }
            GatewayFrame::Pong {
                run_event_high_water,
                ..
            } if run_event_high_water
                .iter()
                .any(|w| w.run_id == target_run_id) =>
            {
                pong_with_run_hook.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }
            _ => {}
        }
        Some(frame)
    }));

    // 放行 Step 1 写出 durio-batch1.txt（保留 Open ChangeBatch 的 WriteLease），推进至被丢弃的 Step 2。
    std::fs::write(fx.workspace.join("durio-go"), b"go").unwrap();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    let call_id = loop {
        if let Some(id) = dropped_call_id.lock().unwrap().clone() {
            break id;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "real Gateway must emit dropped Step 2 tool request (seq >= {drop_from_seq})"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    assert_eq!(fx.manager.acked(&run.id), Some(ingested_before_gap));

    // 2. 真实 SIGSTOP 冻结 Gateway，等 3 次心跳未应答自然进入 ObservingDisconnected。
    let gw_pid = gateway_pid(&fx);
    let guard = SigContGuard(gw_pid);
    assert_eq!(
        unsafe { libc::kill(gw_pid as libc::pid_t, libc::SIGSTOP) },
        0
    );
    let _ = wait_gateway_status(&fx, |s| {
        matches!(s, GatewayStatus::ObservingDisconnected { .. })
    })
    .await;

    // 3. SIGCONT 恢复 Gateway：真实 Pong #1 检出缺口、记 TraceGap 与 run_event_gap、下发 AbortRun；
    //    Gateway 发出 ToolExecCancelled（同样丢弃，上界推进一次后稳定）并继续等待 askHost。
    drop(guard);

    let count_gaps = || -> Vec<(u64, u64)> {
        fx.store
            .lock()
            .unwrap()
            .run_events(&run.id)
            .unwrap()
            .gaps
            .into_iter()
            .map(|(from, to, _)| (from, to))
            .collect()
    };

    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        let detail = fx.manager.run_detail(&run.id).unwrap().unwrap();
        if detail.run.trace_gap.is_some() {
            assert!(
                detail
                    .run
                    .trace_gap
                    .as_deref()
                    .is_some_and(|g| g.contains("TraceGap") || g.contains("缺失事件序号")),
                "unexpected gap detail: {:?}",
                detail.run.trace_gap
            );
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "missing seq gap in real Gateway Pong must record TraceGap"
        );
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    // Pong #1 记缺口后，必须保持 ObservingDisconnected，且中继端点已关闭。
    assert!(
        fx.manager
            .execution_gate()
            .snapshot()
            .is_observing_disconnected(),
        "Pong #1 with missing range must NOT clear ObservingDisconnected"
    );
    assert!(
        fx.manager
            .relay_for_test()
            .token_for_test(&run.id)
            .is_none(),
        "gapped Run must have its relay endpoint closed"
    );

    // 等待 AbortRun 触发的 ToolExecCancelled 落入丢弃计数，并由下一轮真实 Pong 记完稳定上界。
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        let saw_cancel = saw_cancelled.load(std::sync::atomic::Ordering::SeqCst);
        let max_seq = max_dropped_seq.load(std::sync::atomic::Ordering::SeqCst);
        let gaps = count_gaps();
        if saw_cancel && gaps.iter().any(|(_, to)| *to >= max_seq) {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "expected ToolExecCancelled and stabilized high-water gap (saw_cancel={saw_cancel}, max_seq={max_seq}, gaps={gaps:?})"
        );
        tokio::time::sleep(Duration::from_millis(25)).await;
    }

    let initial_gaps = count_gaps();
    assert!(
        !initial_gaps.is_empty(),
        "run_event_gap must be recorded in core.db"
    );
    assert!(
        initial_gaps.iter().all(|(from, _)| *from >= drop_from_seq),
        "ingested prefix 1..={ingested_before_gap} must never be re-reported as missing from seq 1: {initial_gaps:?}"
    );
    assert!(
        fx.manager
            .execution_gate()
            .snapshot()
            .is_observing_disconnected(),
        "ObservingDisconnected must remain active after gap upper bound stabilizes"
    );

    // 4. Residual B2 核心验证：该缺口 Run 仍活在 Gateway 与 self.live 时，再等至少 2 轮真实 Pong（Pong #2/#3+）
    //    并跨过 PONG_DRAIN_GRACE，绝不得误清 ObservingDisconnected，也绝不得重复写入 run_event_gap！
    let pongs_before = pong_with_run_count.load(std::sync::atomic::Ordering::SeqCst);
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while pong_with_run_count.load(std::sync::atomic::Ordering::SeqCst) < pongs_before + 2 {
        assert!(
            tokio::time::Instant::now() < deadline,
            "expected at least 2 more real Pongs carrying the still-live gapped Run"
        );
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    tokio::time::sleep(Duration::from_millis(350)).await;

    assert!(
        fx.manager
            .execution_gate()
            .snapshot()
            .is_observing_disconnected(),
        "subsequent Pongs while gapped Run is still live must NOT falsely clear ObservingDisconnected"
    );
    assert_eq!(
        count_gaps(),
        initial_gaps,
        "subsequent Pongs with UnresolvedGap must NOT duplicate run_event_gap rows"
    );
    assert_eq!(
        fx.manager.execution_occupancy().unwrap().active,
        1,
        "gapped Run is still live until Finished or LostLiveRun eviction"
    );

    // 5. DidWake 核对（reconcile_gateway_on_wake）：存在 UnresolvedGap 活 Run 时绝不得误放行回 Connected，
    //    也不得重复写入 run_event_gap！
    fx.manager.handle_power_event(PowerEvent::DidWake);
    let mut gate_rx = fx.manager.execution_gate().subscribe();
    tokio::time::timeout(
        Duration::from_secs(5),
        gate_rx.wait_for(|s| s.power_phase == PowerPhase::Awake),
    )
    .await
    .expect("DidWake reconcile completes")
    .unwrap();
    let after_wake = fx.manager.execution_gate().snapshot();
    assert!(
        after_wake.is_observing_disconnected() && !after_wake.can_dispatch(),
        "DidWake reconcile_gateway_on_wake must NOT falsely pass while UnresolvedGap remains live: {after_wake:?}"
    );
    assert_eq!(
        count_gaps(),
        initial_gaps,
        "DidWake reconcile with UnresolvedGap must NOT duplicate run_event_gap rows"
    );

    // 6. 解除 Gateway 侧 askHost 等待（Finished 同样被断流过滤丢弃），Gateway 删除该 Run 后，
    //    因为宿主保持在 ObservingDisconnected，后续真实 Pong 检出 LostLiveRun -> terminate_lost_live_run
    //    回收活 Run 并释放并发槽与 WriteLease，紧接着的 Pong 干净恢复 Connected！
    fx.gateway
        .as_ref()
        .unwrap()
        .link()
        .send(HostFrame::ToolExecFinished {
            run_id: run.id.clone(),
            call_id,
            result: ToolExecResult::Failed {
                detail: "aborted after trace gap".into(),
            },
        })
        .expect("send ToolExecFinished to unblock aborted Gateway waiter");

    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        let detail = fx.manager.run_detail(&run.id).unwrap().unwrap();
        if matches!(
            detail.run.status,
            RunStatus::Failed {
                stage: RunFailureStage::Gateway,
                ..
            }
        ) {
            assert!(detail.run.trace_gap.is_some());
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "LostLiveRun eviction must terminate gapped Run after Gateway drops it: {:?}",
            detail.run.status
        );
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(
        fx.manager.execution_occupancy().unwrap().active,
        0,
        "LostLiveRun eviction of gapped Run must release concurrency slot"
    );

    let _ = wait_gateway_status(&fx, |s| matches!(s, GatewayStatus::Connected { .. })).await;
    assert!(fx.manager.execution_gate().can_dispatch());
    *fx.frame_filter.lock().unwrap() = None;

    // 7. 同一 Workspace 上新写入 Run 立即取得已释放的并发槽与 WriteLease 并顺利完成（零泄漏验证）。
    fx.wait_workspace_idle(&fx.workspace_id).await;
    let run2 = fx.start("durio-fake:shell-ok");
    let done2 = fx.finished(&run2.id).await;
    assert_eq!(done2.run.status, RunStatus::Completed);
    fx.shutdown().await;
}

/// 票 175（Residual B2 正常 `Finished` 退出路径）：缺口 Run 在 `UnresolvedGap` 期间阻断多轮 `Pong` 误清失联态后，
/// 若 Gateway 正常中止发出的 `RunEvent::Finished` 抵达宿主并令该 Run 经 `end_run` 离开 `self.live`，
/// 后续真实 `Pong` 必须干净恢复 `Connected` 且零泄漏并发槽与 `WriteLease`。
#[tokio::test]
async fn unresolved_gap_clears_cleanly_after_normal_abort_finished() {
    let fx = fx_with_power_options(Duration::from_millis(800), Duration::from_secs(3)).await;
    fx.manager.set_max_concurrent_runs(1).unwrap();

    let run = fx.start("durio-fake:pause-two-batches");
    let pid_file = fx.workspace.join("durio-shell.pid");
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while !pid_file.exists() || fx.manager.acked(&run.id).is_none() {
        assert!(tokio::time::Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let drop_from_seq = fx.manager.acked(&run.id).unwrap() + 1;

    let target_run_id = run.id.clone();
    let dropped_call_id: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let dropped_call_id_hook = dropped_call_id.clone();
    let saw_cancelled = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let saw_cancelled_hook = saw_cancelled.clone();
    let max_dropped_seq = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let max_dropped_seq_hook = max_dropped_seq.clone();
    let pong_with_run_count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let pong_with_run_hook = pong_with_run_count.clone();

    *fx.frame_filter.lock().unwrap() = Some(Box::new(move |frame| {
        match &frame {
            GatewayFrame::RunEvent { run_id, seq, event }
                if run_id == &target_run_id && *seq >= drop_from_seq =>
            {
                max_dropped_seq_hook.fetch_max(*seq, std::sync::atomic::Ordering::SeqCst);
                match event {
                    RunEvent::FileOpRequested { call_id, .. }
                    | RunEvent::ToolExecRequested { call_id, .. } => {
                        *dropped_call_id_hook.lock().unwrap() = Some(call_id.clone());
                    }
                    RunEvent::ToolExecCancelled { .. } => {
                        saw_cancelled_hook.store(true, std::sync::atomic::Ordering::SeqCst);
                    }
                    _ => {}
                }
                return None;
            }
            GatewayFrame::Pong {
                run_event_high_water,
                ..
            } if run_event_high_water
                .iter()
                .any(|w| w.run_id == target_run_id) =>
            {
                pong_with_run_hook.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }
            _ => {}
        }
        Some(frame)
    }));

    std::fs::write(fx.workspace.join("durio-go"), b"go").unwrap();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    let call_id = loop {
        if let Some(id) = dropped_call_id.lock().unwrap().clone() {
            break id;
        }
        assert!(tokio::time::Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(20)).await;
    };

    let gw_pid = gateway_pid(&fx);
    let guard = SigContGuard(gw_pid);
    assert_eq!(
        unsafe { libc::kill(gw_pid as libc::pid_t, libc::SIGSTOP) },
        0
    );
    let _ = wait_gateway_status(&fx, |s| {
        matches!(s, GatewayStatus::ObservingDisconnected { .. })
    })
    .await;
    drop(guard);

    let count_gaps = || -> Vec<(u64, u64)> {
        fx.store
            .lock()
            .unwrap()
            .run_events(&run.id)
            .unwrap()
            .gaps
            .into_iter()
            .map(|(from, to, _)| (from, to))
            .collect()
    };

    let deadline = tokio::time::Instant::now() + Duration::from_secs(8);
    loop {
        let saw_cancel = saw_cancelled.load(std::sync::atomic::Ordering::SeqCst);
        let max_seq = max_dropped_seq.load(std::sync::atomic::Ordering::SeqCst);
        let gaps = count_gaps();
        if saw_cancel && gaps.iter().any(|(_, to)| *to >= max_seq) {
            break;
        }
        assert!(tokio::time::Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let initial_gaps = count_gaps();
    let pongs_before = pong_with_run_count.load(std::sync::atomic::Ordering::SeqCst);
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while pong_with_run_count.load(std::sync::atomic::Ordering::SeqCst) < pongs_before + 2 {
        assert!(tokio::time::Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    tokio::time::sleep(Duration::from_millis(350)).await;
    assert!(
        fx.manager
            .execution_gate()
            .snapshot()
            .is_observing_disconnected(),
        "UnresolvedGap must hold ObservingDisconnected across subsequent Pongs before Finished"
    );
    assert_eq!(count_gaps(), initial_gaps);

    // 恢复帧流（让 Gateway 正常中止产出的 RunEvent::Finished 抵达宿主，并观测它确实到达），再解除 askHost 等待。
    let saw_real_finished = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let saw_real_finished_hook = saw_real_finished.clone();
    let finish_run_id = run.id.clone();
    *fx.frame_filter.lock().unwrap() = Some(Box::new(move |frame| {
        if let GatewayFrame::RunEvent {
            run_id,
            event: RunEvent::Finished { .. },
            ..
        } = &frame
            && run_id == &finish_run_id
        {
            saw_real_finished_hook.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        Some(frame)
    }));
    fx.gateway
        .as_ref()
        .unwrap()
        .link()
        .send(HostFrame::ToolExecFinished {
            run_id: run.id.clone(),
            call_id,
            result: ToolExecResult::Failed {
                detail: "aborted after trace gap".into(),
            },
        })
        .expect("send ToolExecFinished to let Gateway emit normal Finished");

    let done1 = fx.finished(&run.id).await;
    assert!(
        saw_real_finished.load(std::sync::atomic::Ordering::SeqCst),
        "gapped Run must leave self.live via real Gateway RunEvent::Finished"
    );
    assert!(
        matches!(
            done1.run.status,
            RunStatus::Aborted { .. }
                | RunStatus::Failed {
                    stage: RunFailureStage::Model | RunFailureStage::Adapter,
                    ..
                }
        ),
        "normal abort Finished should settle gapped Run via Finished (not LostLiveRun): {:?}",
        done1.run.status
    );
    assert!(done1.run.trace_gap.is_some());
    assert_eq!(fx.manager.execution_occupancy().unwrap().active, 0);

    // Run 离开 self.live 后，下一轮真实 Pong 看到空 high_water_problems 并干净恢复 Connected。
    let _ = wait_gateway_status(&fx, |s| matches!(s, GatewayStatus::Connected { .. })).await;
    assert!(fx.manager.execution_gate().can_dispatch());
    *fx.frame_filter.lock().unwrap() = None;

    fx.wait_workspace_idle(&fx.workspace_id).await;
    let run2 = fx.start("durio-fake:shell-ok");
    let done2 = fx.finished(&run2.id).await;
    assert_eq!(done2.run.status, RunStatus::Completed);
    fx.shutdown().await;
}

/// 票 175（#117 B2b）：Gateway 真实 `Pong` 丢失活 Run（`LostLiveRun`）时，必须记录 `TraceGap`、
/// 终止并移出 `self.live`、释放并发槽与 `WriteLease`，后续 `Pong` 恢复 `Connected` 不再永久卡死。
#[tokio::test]
async fn lost_live_run_in_gateway_pong_terminates_run_releases_slot_and_unwedges_gateway() {
    let fx = fx_with_power_options(Duration::from_millis(500), Duration::from_secs(3)).await;
    fx.manager.set_max_concurrent_runs(1).unwrap();

    let run1 = fx.start("durio-fake:text-held");
    wait_upstream_count(&fx, 1).await;
    assert_eq!(fx.manager.execution_occupancy().unwrap().active, 1);

    // 拦截真实 Gateway Pong，从中移除 run1（模拟 Gateway 侧状态丢失该活 Run）。
    let lost_id = run1.id.clone();
    *fx.frame_filter.lock().unwrap() = Some(Box::new(move |mut frame| {
        if let GatewayFrame::Pong {
            ref mut run_event_high_water,
            ..
        } = frame
        {
            run_event_high_water.retain(|w| w.run_id != lost_id);
        }
        Some(frame)
    }));

    // 真实 SIGSTOP 进入 ObservingDisconnected，再 SIGCONT 触发真实 Pong 核对。
    let gw_pid = gateway_pid(&fx);
    let guard = SigContGuard(gw_pid);
    assert_eq!(
        unsafe { libc::kill(gw_pid as libc::pid_t, libc::SIGSTOP) },
        0
    );
    let _ = wait_gateway_status(&fx, |s| {
        matches!(s, GatewayStatus::ObservingDisconnected { .. })
    })
    .await;
    drop(guard);

    // 1. run1 必须被移出 self.live 并落为 Failed(Gateway) + TraceGap，释放并发槽与 WriteLease。
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        let detail = fx.manager.run_detail(&run1.id).unwrap().unwrap();
        if matches!(
            detail.run.status,
            RunStatus::Failed {
                stage: RunFailureStage::Gateway,
                ..
            }
        ) {
            assert!(detail.run.trace_gap.is_some());
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "LostLiveRun must terminate and remove run1 from live: {:?}",
            detail.run.status
        );
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(
        fx.manager.execution_occupancy().unwrap().active,
        0,
        "LostLiveRun must release concurrency slot"
    );

    // 2. 后续真实 Pong 不再遇到 LostLiveRun，Gateway 自动解除 ObservingDisconnected 回到 Connected！
    let _ = wait_gateway_status(&fx, |s| matches!(s, GatewayStatus::Connected { .. })).await;
    assert!(fx.manager.execution_gate().can_dispatch());
    *fx.frame_filter.lock().unwrap() = None;

    // 3. 同一 Workspace 上新 Run 顺利取得已释放的并发槽与 WriteLease 并完成。
    fx.upstream.release().await;
    fx.wait_workspace_idle(&fx.workspace_id).await;
    let run2 = fx.start("durio-fake:pure-text");
    let done2 = fx.finished(&run2.id).await;
    assert_eq!(done2.run.status, RunStatus::Completed);
    fx.shutdown().await;
}

/// 票 175（#117 B6）：唤醒核对中仅某无关执行监督器超时失联而 Gateway 与另一健康 Run 正常时，
/// 绝不得推进 Gateway `disconnect_epoch` 误杀健康 Run 的在途请求，且监督器失败诊断不被 Gateway 后续 `Pong` 擦除。
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn supervisor_only_wake_failure_isolates_gateway_disconnect_epoch_and_preserves_healthy_run()
{
    let fx = fx_with_power_options(Duration::from_millis(500), Duration::from_millis(600)).await;
    let healthy_run = fx.start("durio-fake:text-held");
    wait_upstream_count(&fx, 1).await;

    // 启动一个独立的只读终端监督器并用 SIGSTOP 冻结它，制造“仅监督器唤醒核对失败、Gateway 健康”场景。
    let frozen_term = fx
        .terminals
        .start(&StartTerminal {
            workspace_id: fx.workspace_id.clone(),
            command: "sleep 30".into(),
            mode: TerminalMode::Pipes,
            service_port: None,
            read_only: Some(true),
        })
        .await
        .unwrap();
    let frozen_id = frozen_term.instance.instance_id.clone();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while fx
        .terminals
        .list_active()
        .unwrap()
        .iter()
        .find(|t| t.instance.instance_id == frozen_id)
        .is_none_or(|t| t.instance.state != TerminalState::Running)
    {
        assert!(tokio::time::Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let sup_pid = fx
        .terminals
        .supervisor_pid_for_test(&frozen_id)
        .expect("terminal supervisor pid");
    let sup_guard = SigContGuard(sup_pid);
    assert_eq!(
        unsafe { libc::kill(sup_pid as libc::pid_t, libc::SIGSTOP) },
        0
    );

    let before_snap = fx.manager.execution_gate().snapshot();
    // 在休眠前向健康 Run 的 Relay 发一条请求，它将在 Sleeping/Rechecking 停驻，唤醒后应放行而非 409 误杀！
    let token = fx
        .manager
        .relay_for_test()
        .token_for_test(&healthy_run.id)
        .expect("healthy run relay token");

    fx.manager.handle_power_event(PowerEvent::WillSleep);
    let _ = wait_gateway_status(&fx, |s| matches!(s, GatewayStatus::Sleeping { .. })).await;

    let relay_url = format!(
        "{}/responses",
        fx.manager.relay_for_test().endpoint(&healthy_run.id)
    );
    let parked_relay = tokio::spawn(async move {
        reqwest::Client::new()
            .post(relay_url)
            .bearer_auth(token)
            .header("content-type", "application/json")
            .body(serde_json::json!({ "model": "fake-model", "input": "post-wake-ok" }).to_string())
            .send()
            .await
            .expect("relay response")
            .status()
    });
    tokio::time::sleep(Duration::from_millis(80)).await;

    fx.manager.handle_power_event(PowerEvent::DidWake);
    // 等待唤醒核对结束回到 Awake。
    let mut gate_rx = fx.manager.execution_gate().subscribe();
    tokio::time::timeout(
        Duration::from_secs(5),
        gate_rx.wait_for(|s| s.power_phase == PowerPhase::Awake),
    )
    .await
    .expect("wake reconcile finishes")
    .unwrap();

    let after_snap = fx.manager.execution_gate().snapshot();
    assert!(
        after_snap.gateway_healthy && after_snap.can_dispatch(),
        "supervisor-only wake failure must keep Gateway healthy and dispatchable: {after_snap:?}"
    );
    assert_eq!(
        after_snap.disconnect_epoch, before_snap.disconnect_epoch,
        "supervisor-only wake failure must NOT bump Gateway disconnect_epoch"
    );
    assert!(
        after_snap.supervisor_wake_problem.is_some(),
        "supervisor wake failure diagnostic must be preserved separately: {after_snap:?}"
    );

    // 等多轮 Gateway 心跳 Pong 后，supervisor_wake_problem 绝不被 Gateway Pong 擦除。
    tokio::time::sleep(Duration::from_millis(650)).await;
    let later_snap = fx.manager.execution_gate().snapshot();
    assert!(
        later_snap.supervisor_wake_problem.is_some(),
        "Gateway Pong must not erase supervisor_wake_problem"
    );

    // 健康 Run 停驻的 Relay 请求不得被误判为 409 Conflict，且健康 Run 正常完成！
    fx.upstream.release().await;
    let relay_status = tokio::time::timeout(Duration::from_secs(5), parked_relay)
        .await
        .unwrap()
        .unwrap();
    assert_ne!(
        relay_status,
        reqwest::StatusCode::CONFLICT,
        "healthy Run's parked pre-wake Relay request must not be collaterally rejected with 409"
    );
    let done = fx.finished(&healthy_run.id).await;
    assert_eq!(done.run.status, RunStatus::Completed);

    drop(sup_guard);
    let _ = fx.terminals.stop(&frozen_id);
    fx.shutdown().await;
}

/// 票 175：`handle_power_event` 状态机核心场景：
/// 1. 活跃 Run + `WillSleep` → `DidWake` → `Rechecking` → 核对全通自动恢复并完成；
/// 2. 手动 `Paused` Run 跨休眠唤醒保持 `Paused`（绝不自动继续）；
/// 3. 已受理 `Stopping` Run + 迟到 `RunEvent::Started` 快照保持停止（不被改回 Running）；
/// 4. 已挂起（`SIGSTOP`）后台作业跨休眠唤醒保持 `Suspended`（绝不自动继续）；
/// 5. 墙钟已过期审批与墙钟已过期后台作业在 `DidWake` 时立即失效／停止。
#[tokio::test]
async fn power_state_machine_preserves_intents_and_expires_wall_clock_approvals_and_jobs() {
    let fx = fx_with_power_options(Duration::from_secs(10), Duration::from_secs(3)).await;
    fx.manager.set_max_concurrent_runs(4).unwrap();

    // A. 两个独立目录上的 Run：一个活跃（停在假上游）、一个手动暂停在安全边界。
    let ws2 = fx.workspace.join("ws-paused");
    std::fs::create_dir_all(&ws2).unwrap();
    let ws2_id = fx
        .store
        .lock()
        .unwrap()
        .register_workspace(ws2.to_str().unwrap())
        .unwrap()
        .id;

    // 1. 活跃 Run（停在假上游）
    let live_active = fx.start("durio-fake:text-held");
    wait_upstream_count(&fx, 1).await;

    // 2. 手动暂停的 Run（在越界审批边界暂停，立刻到达 Paused）
    let outside = fx.outside();
    let paused_target = match fx
        .manager
        .start_run(&new_turn(&outside.workspace_id, OUTSIDE_WRITE, &key()))
        .unwrap()
    {
        RunAcceptance::Accepted { run, .. } => run,
        other => panic!("expected accepted outside run: {other:?}"),
    };
    let approval = fx.approval_requested(&paused_target.id, 1).await;
    assert_eq!(
        fx.pause(&paused_target.id).outcome,
        RunControlOutcome::Applied
    );
    let _ = fx.until_paused(&paused_target.id).await;
    // 把该待批审批的墙钟 expires_at 调成过去时刻，验证 DidWake 立即扫成 Expired 且决定接口拒绝批准。
    fx.store
        .lock()
        .unwrap()
        .set_approval_expires_at_for_test(&approval.id, now_millis() - 5_000)
        .unwrap();

    // 3. 已受理停止的 Run（在 ws2 启动并立即 stop_run，随后在唤醒期注入迟到 RunEvent::Started）
    let stopping_run = match fx
        .manager
        .start_run(&new_turn(&ws2_id, "durio-fake:text-held", &key()))
        .unwrap()
    {
        RunAcceptance::Accepted { run, .. } => run,
        other => panic!("expected accepted stopping run: {other:?}"),
    };
    wait_upstream_count(&fx, 3).await;
    assert!(matches!(
        fx.manager.stop_run(&stopping_run.id).unwrap(),
        StopAnswer::Stopping { .. }
    ));

    // 4. 两个独立后台作业：一个已挂起（Suspended，无过期期限），一个带短期 wall-clock 过期期限。
    let suspended_term = fx
        .terminals
        .start(&StartTerminal {
            workspace_id: ws2_id.clone(),
            command: "sleep 30".into(),
            mode: TerminalMode::Pipes,
            service_port: None,
            read_only: Some(true),
        })
        .await
        .unwrap();
    let suspended_id = suspended_term.instance.instance_id.clone();
    // 等组长身份回报后提升为后台作业并挂起。
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        if matches!(
            fx.terminals.suspend(&suspended_id),
            TerminalAnswer::Accepted
        ) {
            break;
        }
        assert!(tokio::time::Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        let list = fx.terminals.list_active().unwrap();
        if list
            .iter()
            .find(|t| t.instance.instance_id == suspended_id)
            .is_some_and(|t| {
                t.instance.state == TerminalState::Running && t.instance.suspended_at.is_some()
            })
        {
            break;
        }
        assert!(tokio::time::Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let _ = fx.terminals.promote_to_job(&suspended_id, None).unwrap();

    let expiring_term = fx
        .terminals
        .start(&StartTerminal {
            workspace_id: ws2_id.clone(),
            command: "sleep 30".into(),
            mode: TerminalMode::Pipes,
            service_port: None,
            read_only: Some(true),
        })
        .await
        .unwrap();
    let expiring_id = expiring_term.instance.instance_id.clone();
    let _ = fx
        .terminals
        .promote_to_job(&expiring_id, Some(now_millis() + 200))
        .unwrap();

    // 触发 WillSleep -> Sleeping -> 等待 260ms 让墙钟过期 -> DidWake -> Rechecking -> Connected。
    fx.manager.handle_power_event(PowerEvent::WillSleep);
    let _ = wait_gateway_status(&fx, |s| matches!(s, GatewayStatus::Sleeping { .. })).await;
    assert_eq!(
        fx.manager.execution_gate().snapshot().power_phase,
        PowerPhase::Sleeping
    );
    assert!(fx.manager.readiness().blocked.is_some());

    tokio::time::sleep(Duration::from_millis(260)).await;
    fx.manager.handle_power_event(PowerEvent::DidWake);
    // 唤醒期经真实 GatewayFrame 通道投递迟到的 Started（走 drive -> on_frame -> ingest -> sequence -> apply_with_seq）：
    // 绝不可把已受理停止的 Run 改回 Running。
    let next_seq = fx.manager.acked(&stopping_run.id).unwrap_or(0) + 1;
    let _ = fx.frames_tx.send(GatewayFrame::RunEvent {
        run_id: stopping_run.id.clone(),
        seq: next_seq,
        event: RunEvent::Started,
    });

    let _ = wait_gateway_status(&fx, |s| matches!(s, GatewayStatus::Connected { .. })).await;
    assert!(fx.manager.execution_gate().can_dispatch());

    // 核对 1：手动暂停的 Run 保持 Paused（绝不自动继续）！
    assert!(
        matches!(
            fx.pause_now(&paused_target.id),
            Some(RunPause::Paused { .. })
        ),
        "manual Paused run must remain Paused after wake: {:?}",
        fx.pause_now(&paused_target.id)
    );
    // 核对 2：墙钟过期的审批已变为 Expired，且再尝试批准被 Refused。
    let late_answer = fx
        .manager
        .answer_approval(
            &approval.id,
            &ApprovalDecision::Approve {
                save_as_rule: false,
            },
        )
        .unwrap();
    assert!(
        matches!(
            late_answer,
            ApprovalAnswer::Refused { ref approval }
                if matches!(approval.state, ApprovalState::Expired { .. })
        ),
        "expired approval must be refused after wake: {late_answer:?}"
    );
    // 核对 3：已挂起的后台作业保持 Suspended（绝不自动继续）！
    let active_terms = fx.terminals.list_active().unwrap();
    let suspended_view = active_terms
        .iter()
        .find(|t| t.instance.instance_id == suspended_id)
        .expect("suspended job must remain alive");
    assert!(
        suspended_view.instance.state == TerminalState::Running
            && suspended_view.instance.suspended_at.is_some(),
        "suspended job must remain Suspended after wake: {:?}",
        suspended_view.instance
    );
    // 核对 4：墙钟到期的后台作业在 DidWake 巡检中被停止收束！
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        let all = fx.terminals.list_for(None, Some(&ws2_id)).unwrap();
        let exp = all
            .iter()
            .find(|t| t.instance.instance_id == expiring_id)
            .unwrap();
        if exp.instance.stop_requested_at.is_some() || exp.instance.ended_at.is_some() {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "expired job must stop on DidWake: {:?}",
            exp.instance
        );
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    // 核对 5：已受理停止的 Run 保持停止/已中止，不受迟到 Started 影响。
    let stop_detail = fx.manager.run_detail(&stopping_run.id).unwrap().unwrap();
    assert!(
        stop_detail.run.stop_request.is_some()
            || matches!(stop_detail.run.status, RunStatus::Aborted { .. }),
        "stopping run must keep stop intent despite late Started: {:?}",
        stop_detail.run
    );
    // 核对 6：活跃 Run 释放上游后顺利完成！
    fx.upstream.release().await;
    let finished_active = fx.finished(&live_active.id).await;
    assert_eq!(finished_active.run.status, RunStatus::Completed);

    // 清理挂起作业与暂停 Run。
    let _ = fx.terminals.stop(&suspended_id);
    let _ = fx.manager.stop_run(&paused_target.id);
    fx.shutdown().await;
}

/// 票 175 边缘竞态矩阵：
/// 1. 漏收 `WillSleep` 直接收到 `DidWake`（健康路径恢复，超时路径转失联观测态）；
/// 2. `Awake` 与缓冲事件到达先后交错（排空后核对无误报 `TraceGap`）；
/// 3. `Rechecking` 期间发生二次 `WillSleep`（立刻取消旧核对任务并拒绝旧代次结果）；
/// 4. `Rechecking` 期间用户触发 `stop_run`、`revoke_approval` 与 `quit` 立即抢占胜出。
#[tokio::test]
async fn power_edge_races_missed_will_sleep_second_sleep_and_preemption_by_stop_revoke_quit() {
    let fx = fx_with_power_options(Duration::from_secs(10), Duration::from_secs(3)).await;

    // 边缘 1a：漏收 WillSleep 直接收到 DidWake（当前 Awake）→ 进入 Rechecking → 核对通过回到 Connected。
    let before = fx.manager.execution_gate().snapshot();
    assert_eq!(before.power_phase, PowerPhase::Awake);
    fx.manager.handle_power_event(PowerEvent::DidWake);
    let after_wake = fx.manager.execution_gate().snapshot();
    assert!(after_wake.power_epoch > before.power_epoch);
    assert!(after_wake.connection_epoch > before.connection_epoch);
    wait_gate_ready(&fx).await;
    assert!(fx.manager.execution_gate().can_dispatch());

    // 边缘 2：真实在途缓冲 RunEvent / ACK 与 DidWake / Pong 交错：
    // 睡眠期间扣留上游，唤醒同拍释放上游使 Gateway 并发产出真实 RunEvent::Output / Finished 与 Pong，
    // 宿主短促排空后核对无误报 TraceGap 且完整落库。
    let run_buffered = fx.start("durio-fake:text-held");
    wait_upstream_count(&fx, 1).await;
    fx.manager.handle_power_event(PowerEvent::WillSleep);
    let _ = wait_gateway_status(&fx, |s| matches!(s, GatewayStatus::Sleeping { .. })).await;
    // 在唤醒瞬间并发释放上游，令 Gateway 在发送 Pong 的同一窗口密集产出 RunEvent 与等待 ACK。
    fx.upstream.release().await;
    fx.manager.handle_power_event(PowerEvent::DidWake);
    wait_gate_ready(&fx).await;
    let finished_buffered = fx.finished(&run_buffered.id).await;
    assert_eq!(finished_buffered.run.status, RunStatus::Completed);
    assert!(
        finished_buffered.run.trace_gap.is_none(),
        "in-flight RunEvent/ACK racing DidWake/Pong must not report false TraceGap"
    );
    fx.wait_workspace_idle(&fx.workspace_id).await;

    // 边缘 3：Rechecking 期间发生二次 WillSleep（先启动新的 held Run，再 SIGSTOP 冻结 Gateway 钉住 Rechecking 窗口）。
    let run = fx.start("durio-fake:text-held");
    wait_upstream_count(&fx, 2).await;
    let gw_pid = gateway_pid(&fx);
    let guard = SigContGuard(gw_pid);
    assert_eq!(
        unsafe { libc::kill(gw_pid as libc::pid_t, libc::SIGSTOP) },
        0
    );
    fx.manager.handle_power_event(PowerEvent::DidWake);
    let _ = wait_gateway_status(&fx, |s| matches!(s, GatewayStatus::Rechecking { .. })).await;
    let first_recheck_snap = fx.manager.execution_gate().snapshot();
    assert_eq!(first_recheck_snap.power_phase, PowerPhase::Rechecking);

    // 二次 WillSleep 立即取消第一轮核对，进入 Sleeping 并推进 power_epoch。
    fx.manager.handle_power_event(PowerEvent::WillSleep);
    let _ = wait_gateway_status(&fx, |s| matches!(s, GatewayStatus::Sleeping { .. })).await;
    let second_sleep_snap = fx.manager.execution_gate().snapshot();
    assert_eq!(second_sleep_snap.power_phase, PowerPhase::Sleeping);
    assert!(second_sleep_snap.power_epoch > first_recheck_snap.power_epoch);

    // 边缘 4a：Rechecking 期间 stop_run 与 revoke_approval 立即抢占，不等 5s 核对窗！
    fx.manager.handle_power_event(PowerEvent::DidWake);
    let _ = wait_gateway_status(&fx, |s| matches!(s, GatewayStatus::Rechecking { .. })).await;
    let stop_started = tokio::time::Instant::now();
    let stop_ans = fx.manager.stop_run(&run.id).unwrap();
    assert!(
        matches!(stop_ans, StopAnswer::Stopping { .. }),
        "stop_run must preempt immediately during Rechecking: {stop_ans:?}"
    );
    assert!(
        stop_started.elapsed() < Duration::from_secs(1),
        "stop_run must not block on Rechecking window"
    );

    // 边缘 1b：漏收 WillSleep 直接 DidWake 且对端无响应，短核对窗超时转 ObservingDisconnected（不 fail 活 Run）。
    drop(guard);
    wait_gate_ready(&fx).await;
    fx.upstream.release().await;
    let _ = fx.finished(&run.id).await;
    fx.wait_workspace_idle(&fx.workspace_id).await;

    // 边缘 4b：Rechecking 期间 revoke_approval 立即生效。
    let outside = fx.outside();
    let apr_run = match fx
        .manager
        .start_run(&new_turn(&outside.workspace_id, OUTSIDE_WRITE, &key()))
        .unwrap()
    {
        RunAcceptance::Accepted { run, .. } => run,
        other => panic!("expected accepted approval run: {other:?}"),
    };
    let apr = fx.approval_requested(&apr_run.id, 1).await;
    let approved = fx
        .manager
        .answer_approval(
            &apr.id,
            &ApprovalDecision::Approve {
                save_as_rule: false,
            },
        )
        .unwrap();
    assert!(matches!(approved, ApprovalAnswer::Applied { .. }));

    let guard2 = SigContGuard(gw_pid);
    assert_eq!(
        unsafe { libc::kill(gw_pid as libc::pid_t, libc::SIGSTOP) },
        0
    );
    fx.manager
        .set_wake_reconcile_window_for_test(Duration::from_millis(250));
    fx.manager.handle_power_event(PowerEvent::DidWake);
    let _ = wait_gateway_status(&fx, |s| matches!(s, GatewayStatus::Rechecking { .. })).await;

    let revoke_ans = fx.manager.revoke_approval(&apr.id).unwrap();
    assert!(
        matches!(
            revoke_ans,
            ApprovalAnswer::Applied { ref approval }
                if matches!(approval.state, ApprovalState::Revoked { .. })
        ),
        "revoke_approval must take effect immediately during Rechecking: {revoke_ans:?}"
    );
    // 短核对窗 250ms 到期后，因 Gateway 仍 SIGSTOP 未应答，转入 ObservingDisconnected。
    let _ = wait_gateway_status(&fx, |s| {
        matches!(s, GatewayStatus::ObservingDisconnected { .. })
    })
    .await;
    assert!(
        fx.manager
            .execution_gate()
            .snapshot()
            .is_observing_disconnected()
    );

    // 边缘 4c：Rechecking 期间经真实 Host::request_quit + Host::confirm_quit 抢占（不绕过宿主退出入口），
    // 立即中止唤醒核对且解冻 Gateway 后绝不重新开闸。
    drop(guard2);
    fx.shutdown().await;

    let data = tempfile::Builder::new()
        .prefix("d175q-")
        .tempdir_in("/tmp")
        .unwrap();
    let exec = tempfile::Builder::new()
        .prefix("d175e-")
        .tempdir_in("/tmp")
        .unwrap();
    let home = exec.path().join("home");
    std::fs::create_dir_all(home.join("Library/Keychains")).unwrap();
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let crate::host::Launched::Ready(host) = crate::host::Host::start_with_home(
        area,
        GatewayLaunch::development,
        SupervisorLaunch {
            program: supervisor_program(),
            exec_area: exec.path().to_path_buf(),
        },
        crate::model_service::ModelSources::unconfigured(),
        Box::new(|_| {}),
        home,
    )
    .await
    .unwrap() else {
        panic!("ready host expected");
    };
    let mut gw_status = host
        .gateway
        .lock()
        .unwrap()
        .as_ref()
        .expect("gateway present")
        .status();
    tokio::time::timeout(
        Duration::from_secs(15),
        gw_status.wait_for(|u| matches!(u.status, GatewayStatus::Connected { .. })),
    )
    .await
    .expect("host gateway connected")
    .unwrap();
    let host_gw_pid = match gw_status.borrow().status {
        GatewayStatus::Connected { pid, .. } => pid,
        ref other => panic!("expected Connected host gateway, got {other:?}"),
    };
    let host_gw_guard = SigContGuard(host_gw_pid);
    assert_eq!(
        unsafe { libc::kill(host_gw_pid as libc::pid_t, libc::SIGSTOP) },
        0
    );
    host.runs
        .set_wake_reconcile_window_for_test(Duration::from_secs(5));
    host.runs.handle_power_event(PowerEvent::DidWake);
    tokio::time::timeout(
        Duration::from_secs(5),
        gw_status.wait_for(|u| matches!(u.status, GatewayStatus::Rechecking { .. })),
    )
    .await
    .expect("host entered Rechecking")
    .unwrap();

    let quit_started = tokio::time::Instant::now();
    let review = host.request_quit().unwrap();
    // 经真实 Host::request_quit + Host::confirm_quit 驱动退出。
    if let Some(quit_id) = review.id.as_deref() {
        let confirm_res = host.confirm_quit(quit_id).await.unwrap();
        assert!(
            matches!(
                confirm_res.phase,
                durio_protocol::lifecycle::QuitPhase::Ready
                    | durio_protocol::lifecycle::QuitPhase::Pending
            ),
            "confirm_quit must drive real shutdown during Rechecking: {confirm_res:?}"
        );
    } else {
        host.shutdown().await;
    }
    assert!(
        quit_started.elapsed() < Duration::from_secs(4),
        "Host quit during Rechecking must preempt wake window instead of waiting full 5s"
    );
    drop(host_gw_guard);
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(
        !host.runs.execution_gate().can_dispatch(),
        "real Host::confirm_quit preemption during Rechecking must never reopen ExecutionGate"
    );
}
