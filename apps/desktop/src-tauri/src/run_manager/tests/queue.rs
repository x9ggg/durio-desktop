//! 票 173：统一并发调度器（默认并发 2，上限 1–4）、同目录写入互斥、目录 A 阻塞跳过调度无关目录 B、
//! 取消/启动竞态、暂停释锁槽位回收与恢复优先、崩溃重启不自动启动、满盘直接拒绝，以及 QuitPanel 冻结队列。

use durio_protocol::app::{QueueItemState, RunAcceptance, RunStatus};

use super::*;

async fn add_extra_workspace(fx: &Fx) -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("durio-marker.txt"), "MARKER\n").unwrap();
    let project_id = fx
        .store
        .lock()
        .unwrap()
        .current_project()
        .unwrap()
        .unwrap()
        .project
        .id;
    let home = fx.data.join("synthetic-account-home");
    let workbench = crate::workspace::Workbench::new(
        fx.store.clone(),
        crate::workspace::ProtectedDirs::new(&home, fx.area.root()),
    );
    let durio_protocol::app::AddWorkspace::Added { view, .. } = workbench
        .add_workspace(&project_id, async { Ok(Some(dir.path().to_path_buf())) })
        .await
    else {
        panic!("expected extra workspace added");
    };
    (dir, view.workspace.id)
}

async fn wait_upstream_count(fx: &Fx, expected: usize) {
    for _ in 0..400 {
        if fx.upstream.captured().await.len() >= expected {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!(
        "upstream only received {} requests, expected at least {expected}",
        fx.upstream.captured().await.len()
    );
}

async fn wait_queue_dispatched(fx: &Fx, queue_id: &str) -> String {
    for _ in 0..400 {
        if let Some(item) = fx.store.lock().unwrap().queue_item(queue_id).unwrap()
            && item.state == QueueItemState::Dispatched
            && let Some(run_id) = item.run_id
        {
            return run_id;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!(
        "queue item {queue_id} never dispatched: {:?}",
        fx.store.lock().unwrap().queue_item(queue_id)
    );
}

/// RED/GREEN 核心场景：
/// 1. 默认并发上限 2：3 个无关目录依次提交，前 2 条直接 Accepted 并进入上游，第 3 条返回 Queued（带等待原因、零上游请求）；
/// 2. 释放前 2 条后第 3 条自动从队列派发并完成；
/// 3. 目录 A 持有写入租约（`WriteLease`）时，目录 A 的新提交入队等待，而无关目录 B 跳过阻塞项直接运行。
#[tokio::test]
async fn concurrency_cap_enforces_limit_two_skips_blocked_dir_and_dispatches_on_slot_release() {
    let fx = fx().await;
    let (_dir_b, ws_b) = add_extra_workspace(&fx).await;
    let (_dir_c, ws_c) = add_extra_workspace(&fx).await;

    let run1 = fx.start("durio-fake:text-held");
    wait_upstream_count(&fx, 1).await;
    let run2 = match fx
        .manager
        .start_run(&new_turn(&ws_b, "durio-fake:text-held", &key()))
        .unwrap()
    {
        RunAcceptance::Accepted {
            run,
            replayed: false,
        } => run,
        other => panic!("run2 should be accepted within default cap=2: {other:?}"),
    };
    wait_upstream_count(&fx, 2).await;

    // 第 3 个无关目录提交必须命中并发上限 2 并进入持久化队列，绝不直接启动 Provider。
    let third = fx
        .manager
        .start_run(&new_turn(&ws_c, "durio-fake:reply-only", &key()))
        .unwrap();
    let RunAcceptance::Queued {
        queue_item: queued_c,
        replayed: false,
    } = third
    else {
        fx.upstream.release().await;
        fx.finished(&run1.id).await;
        fx.finished(&run2.id).await;
        fx.shutdown().await;
        panic!(
            "3rd concurrent run must be Queued under default max_concurrent_runs=2, got: {third:?}"
        );
    };
    assert_eq!(queued_c.state, QueueItemState::Queued);
    assert!(
        queued_c
            .wait_reason
            .as_deref()
            .is_some_and(|r| !r.is_empty()),
        "queued item must carry explicit wait reason: {queued_c:?}"
    );
    tokio::time::sleep(Duration::from_millis(120)).await;
    assert_eq!(
        fx.upstream.captured().await.len(),
        2,
        "queued 3rd run must NOT contact upstream while 2 slots are occupied"
    );

    // 放行前两条：槽位释放后第 3 条自动认领派发并成功完成。
    fx.upstream.release().await;
    fx.finished(&run1.id).await;
    fx.finished(&run2.id).await;
    let run3_id = wait_queue_dispatched(&fx, &queued_c.id).await;
    let run3_detail = fx.finished(&run3_id).await;
    assert_eq!(run3_detail.run.status, RunStatus::Completed);

    // 目录 A 持有 WriteLease 时（`two-file-writes` 已打开批次并持锁），目录 A 再提交必须入队，
    // 且同幂等键重试返回原排队项（replayed = true）、同键异内容返回 Conflict；
    // 同时无关目录 B 跳过目录 A 阻塞项直接运行。
    fx.wait_workspace_idle(&fx.workspace_id).await;
    let reqs_before_writer_a = fx.upstream.captured().await.len();
    let writer_a = fx.start("durio-fake:two-file-writes");
    fx.batch_open(&writer_a.id).await;
    // 等第 2 次模型请求（held-gated-write）真实到达假上游停住后再继续，避免后续 release() 抢在请求到达前放空。
    let hold_deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while fx.upstream.captured().await.len() < reqs_before_writer_a + 2 {
        assert!(
            tokio::time::Instant::now() < hold_deadline,
            "writer_a second held model request did not reach fake upstream"
        );
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let blocked_a_key = key();
    let blocked_a = fx
        .manager
        .start_run(&new_turn(
            &fx.workspace_id,
            "durio-fake:reply-only",
            &blocked_a_key,
        ))
        .unwrap();
    let RunAcceptance::Queued {
        queue_item: queued_a,
        replayed: false,
    } = blocked_a
    else {
        fx.upstream.release().await;
        fx.finished(&writer_a.id).await;
        fx.shutdown().await;
        panic!("same-directory submission while WriteLease held must queue: {blocked_a:?}");
    };
    let replayed_a = fx
        .manager
        .start_run(&new_turn(
            &fx.workspace_id,
            "durio-fake:reply-only",
            &blocked_a_key,
        ))
        .unwrap();
    assert!(
        matches!(replayed_a, RunAcceptance::Queued { ref queue_item, replayed: true } if queue_item.id == queued_a.id),
        "idempotent retry of queued submission must replay original queue item: {replayed_a:?}"
    );
    let conflict_a = fx
        .manager
        .start_run(&new_turn(
            &fx.workspace_id,
            "different content same key",
            &blocked_a_key,
        ))
        .unwrap();
    assert!(
        matches!(conflict_a, RunAcceptance::Conflict { .. }),
        "conflicting content for queued idempotency key must return Conflict: {conflict_a:?}"
    );
    let fast_b = fx
        .manager
        .start_run(&new_turn(&ws_b, "durio-fake:reply-only", &key()))
        .unwrap();
    let RunAcceptance::Accepted {
        run: run_b,
        replayed: false,
    } = fast_b
    else {
        fx.upstream.release().await;
        fx.finished(&writer_a.id).await;
        fx.shutdown().await;
        panic!(
            "unrelated directory B must skip blocked directory A and run immediately: {fast_b:?}"
        );
    };
    let run_b_detail = fx.finished(&run_b.id).await;
    assert_eq!(run_b_detail.run.status, RunStatus::Completed);
    // 此时目录 A 仍在持锁，queued_a 仍处于排队中。
    assert_eq!(
        fx.store
            .lock()
            .unwrap()
            .queue_item(&queued_a.id)
            .unwrap()
            .unwrap()
            .state,
        QueueItemState::Queued
    );

    fx.upstream.release().await;
    fx.finished(&writer_a.id).await;
    let run_a2_id = wait_queue_dispatched(&fx, &queued_a.id).await;
    assert_eq!(
        fx.finished(&run_a2_id).await.run.status,
        RunStatus::Completed
    );

    fx.shutdown().await;
}

/// 调低并发上限绝不杀死在途 Run；调高上限立即唤醒队列派发；队列重排（上移/下移）生效。
#[tokio::test]
async fn lowering_cap_does_not_kill_inflight_raising_dispatches_queued_and_reorder_applies() {
    use durio_protocol::app::QueueReorderDirection;

    let fx = fx().await;
    let (_dir_b, ws_b) = add_extra_workspace(&fx).await;
    let (_dir_c, ws_c) = add_extra_workspace(&fx).await;
    let (_dir_d, ws_d) = add_extra_workspace(&fx).await;

    let run1 = fx.start("durio-fake:text-held");
    wait_upstream_count(&fx, 1).await;
    let run2 = match fx
        .manager
        .start_run(&new_turn(&ws_b, "durio-fake:text-held", &key()))
        .unwrap()
    {
        RunAcceptance::Accepted { run, .. } => run,
        other => panic!("run2: {other:?}"),
    };
    wait_upstream_count(&fx, 2).await;

    // 在途 2 条运行中时，把上限调低到 1：绝不杀死在途 Run。
    assert_eq!(
        fx.manager
            .set_max_concurrent_runs(1)
            .unwrap()
            .max_concurrent_runs,
        1
    );
    tokio::time::sleep(Duration::from_millis(80)).await;
    assert_eq!(
        fx.manager.run_detail(&run1.id).unwrap().unwrap().run.status,
        RunStatus::Running
    );
    assert_eq!(
        fx.manager.run_detail(&run2.id).unwrap().unwrap().run.status,
        RunStatus::Running
    );

    // 继续提交 C 与 D：均进入队列，并把 D 上移到 C 前面。
    let RunAcceptance::Queued {
        queue_item: q_c, ..
    } = fx
        .manager
        .start_run(&new_turn(&ws_c, "durio-fake:reply-only", &key()))
        .unwrap()
    else {
        panic!("expected C queued");
    };
    let RunAcceptance::Queued {
        queue_item: q_d, ..
    } = fx
        .manager
        .start_run(&new_turn(&ws_d, "durio-fake:reply-only", &key()))
        .unwrap()
    else {
        panic!("expected D queued");
    };
    fx.manager
        .reorder_queued_run(&q_d.id, QueueReorderDirection::Up)
        .unwrap();
    let ordered: Vec<String> = fx
        .manager
        .list_queued_runs(None)
        .unwrap()
        .into_iter()
        .map(|i| i.id)
        .collect();
    assert_eq!(ordered, vec![q_d.id.clone(), q_c.id.clone()]);

    // 调高上限到 3：空出 1 个槽位，排在首位的 D 先被派发而 C 仍排队。
    fx.manager.set_max_concurrent_runs(3).unwrap();
    let run_d_id = wait_queue_dispatched(&fx, &q_d.id).await;
    assert_eq!(
        fx.finished(&run_d_id).await.run.status,
        RunStatus::Completed
    );
    // D 完成后空出槽位，C 随即自动派发。
    let run_c_id = wait_queue_dispatched(&fx, &q_c.id).await;
    assert_eq!(
        fx.finished(&run_c_id).await.run.status,
        RunStatus::Completed
    );

    fx.upstream.release().await;
    assert_eq!(fx.finished(&run1.id).await.run.status, RunStatus::Completed);
    assert_eq!(fx.finished(&run2.id).await.run.status, RunStatus::Completed);
    fx.shutdown().await;
}

/// 取消与认领竞态单胜者确定性验证：
/// 1. 取消落在 `claiming` 阶段（`starting` 之前）→ 取消胜出，零 Run 行、零上游请求；
/// 2. 取消落在 `starting` 阶段 → 启动胜出，平滑转入 `stop_run`。
#[tokio::test]
async fn cancel_vs_claim_race_cancel_wins_before_starting_and_start_wins_transitions_to_stop() {
    use std::sync::atomic::{AtomicBool, Ordering};

    // (1) Cancel wins during `claiming`:
    {
        let fx = fx().await;
        let (_dir_b, ws_b) = add_extra_workspace(&fx).await;
        fx.manager.set_max_concurrent_runs(1).unwrap();
        let run1 = fx.start("durio-fake:text-held");
        wait_upstream_count(&fx, 1).await;

        let RunAcceptance::Queued { queue_item: q, .. } = fx
            .manager
            .start_run(&new_turn(&ws_b, "durio-fake:reply-only", &key()))
            .unwrap()
        else {
            panic!("expected queued");
        };

        let fired = Arc::new(AtomicBool::new(false));
        let fired_clone = fired.clone();
        let manager_clone = fx.manager.clone();
        let q_target = q.id.clone();
        let _ = fx.manager.queue_claim_seam.set(Box::new(move |id| {
            if id == q_target && !fired_clone.swap(true, Ordering::SeqCst) {
                let cancelled = manager_clone.cancel_queued_run(id).unwrap();
                assert_eq!(cancelled.state, QueueItemState::Cancelled);
            }
        }));

        fx.upstream.release().await;
        fx.finished(&run1.id).await;
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(fired.load(Ordering::SeqCst), "claim seam must have fired");
        let after = fx.store.lock().unwrap().queue_item(&q.id).unwrap().unwrap();
        assert_eq!(after.state, QueueItemState::Cancelled);
        assert!(
            after.run_id.is_none(),
            "cancel winner must create zero Run row"
        );
        assert_eq!(
            fx.upstream.captured().await.len(),
            1,
            "cancel winner must send zero upstream requests"
        );
        fx.shutdown().await;
    }

    // (2) Start wins during `starting` -> seamless transition to Run stop:
    {
        let fx = fx().await;
        let (_dir_b, ws_b) = add_extra_workspace(&fx).await;
        fx.manager.set_max_concurrent_runs(1).unwrap();
        let run1 = fx.start("durio-fake:text-held");
        wait_upstream_count(&fx, 1).await;

        let RunAcceptance::Queued { queue_item: q, .. } = fx
            .manager
            .start_run(&new_turn(&ws_b, "durio-fake:text-held", &key()))
            .unwrap()
        else {
            panic!("expected queued");
        };

        let fired = Arc::new(AtomicBool::new(false));
        let fired_clone = fired.clone();
        let manager_clone = fx.manager.clone();
        let q_target = q.id.clone();
        let _ = fx.manager.queue_starting_seam.set(Box::new(move |id| {
            if id == q_target && !fired_clone.swap(true, Ordering::SeqCst) {
                let item = manager_clone.cancel_queued_run(id).unwrap();
                assert_eq!(item.state, QueueItemState::Starting);
            }
        }));

        fx.upstream.release().await;
        fx.finished(&run1.id).await;
        let dispatched_run_id = wait_queue_dispatched(&fx, &q.id).await;
        assert!(
            fired.load(Ordering::SeqCst),
            "starting seam must have fired"
        );
        let detail = fx.finished(&dispatched_run_id).await;
        assert!(
            matches!(detail.run.status, RunStatus::Aborted { .. })
                || detail.run.stop_request.is_some(),
            "start winner must seamlessly transition to Run stop: {:?}",
            detail.run
        );
        fx.shutdown().await;
    }
}

/// 暂停释锁回收并发槽位，恢复时重新竞争槽位且优先于同目录更晚提交的新排队项（避免饥饿）。
#[tokio::test]
async fn paused_run_recycles_slot_and_resume_beats_same_dir_queued_item() {
    let fx = fx().await;
    let (_dir_b, ws_b) = add_extra_workspace(&fx).await;
    fx.manager.set_max_concurrent_runs(1).unwrap();

    // 目录 A 启动 two-file-writes，写入 first-effect.txt 打开批次后等第 2 次模型请求（held-gated-write）停住，再发起暂停。
    let run_a = fx.start("durio-fake:two-file-writes");
    fx.batch_open(&run_a.id).await;
    wait_upstream_count(&fx, 2).await;
    let pause_id = super::pause::pausing(fx.pause(&run_a.id));
    fx.upstream.release().await;
    let paused = fx.until_paused(&run_a.id).await;
    let durio_protocol::app::RunPause::Paused {
        lease_released_at: Some(_),
        ..
    } = paused
    else {
        panic!("expected paused with released lease: {paused:?}");
    };

    // 暂停并释锁后，并发槽位 1 已回收：目录 B 可立刻占用该槽位并启动（绝不被暂停的目录 A 占死）。
    let run_b = match fx
        .manager
        .start_run(&new_turn(&ws_b, "durio-fake:text-held", &key()))
        .unwrap()
    {
        RunAcceptance::Accepted { run, .. } => run,
        other => panic!("paused run must recycle slot so dir B can start: {other:?}"),
    };
    wait_upstream_count(&fx, 3).await;

    // 此刻槽位 1 被目录 B 占用：
    // 1. 先向目录 A 提交一条更晚的新 Run（入队）；
    // 2. 再点击恢复已暂停的 run_a（优先恢复）。
    let RunAcceptance::Queued {
        queue_item: queued_a_new,
        ..
    } = fx
        .manager
        .start_run(&new_turn(&fx.workspace_id, "durio-fake:reply-only", &key()))
        .unwrap()
    else {
        panic!("dir A new submission must queue while slot 1 is occupied by dir B");
    };
    let resume_ans = fx.resume(&run_a.id, &pause_id);
    assert_eq!(
        resume_ans.outcome,
        durio_protocol::app::RunControlOutcome::Applied
    );

    // 放行目录 B：槽位空出后，run_a 必须优先恢复并完成（写下 durio-marker.txt），
    // 其后 queued_a_new 才派发，绝不抢跑或饿死暂停恢复！
    fx.upstream.release().await;
    fx.finished(&run_b.id).await;
    let run_a_done = fx.finished(&run_a.id).await;
    assert_eq!(run_a_done.run.status, RunStatus::Completed);
    let queued_a_run_id = wait_queue_dispatched(&fx, &queued_a_new.id).await;
    let queued_a_done = fx.finished(&queued_a_run_id).await;
    assert_eq!(queued_a_done.run.status, RunStatus::Completed);
    assert!(
        run_a_done.run.ended_at.unwrap() <= queued_a_done.run.accepted_at + 50,
        "resumed run A must finish before newer same-dir queued item runs"
    );

    fx.shutdown().await;
}

/// 崩溃重启后：
/// - 确认未曾交出的 `queued` 项绝不自动启动（`needs_user_confirm = true`，等待用户确认启动或取消）；
/// - 交出状态未知的 `claiming`/`starting` 项转 `reconcile_needed`；
/// - 磁盘空间不足时直接拒绝受理，绝不静默入队或恢复后自动重放。
#[tokio::test]
async fn crash_recovery_holds_queued_for_confirmation_marks_claiming_reconcile_and_low_space_rejects()
 {
    use std::sync::atomic::{AtomicU64, Ordering};

    let fx = fx().await;
    let (_dir_b, ws_b) = add_extra_workspace(&fx).await;

    // (A) 满盘／低空间直接拒绝，绝不静默入队。
    let gate = fx.store.lock().unwrap().storage_full();
    let app_free = Arc::new(AtomicU64::new(8 * 1024 * 1024));
    let app_free_probe = app_free.clone();
    gate.set_probe_for_test(Arc::new(move |_: &std::path::Path| {
        Ok(durio_platform::VolumeSpace {
            volume_id: "fs:low".into(),
            mount_point: "/".into(),
            available_bytes: app_free_probe.load(Ordering::SeqCst),
            total_bytes: 100 * 1024 * 1024 * 1024,
        })
    }));
    let err = fx
        .manager
        .start_run(&new_turn(&fx.workspace_id, "low space reject", &key()))
        .expect_err("low space must reject directly without queuing");
    assert!(err.contains("磁盘空间不足"), "{err}");
    assert!(
        fx.manager.list_queued_runs(None).unwrap().is_empty(),
        "low space refusal must NEVER silently enqueue"
    );
    app_free.store(10 * 1024 * 1024 * 1024, Ordering::SeqCst);
    let _ = gate.recheck();

    // (B) 崩溃重启核对：准备一条 `queued` 项与一条处于 `claiming` 态的项，然后执行 `reconcile_last_run`。
    fx.manager.set_max_concurrent_runs(1).unwrap();
    let holder = fx.start("durio-fake:text-held");
    wait_upstream_count(&fx, 1).await;

    let RunAcceptance::Queued {
        queue_item: q_unsubmitted,
        ..
    } = fx
        .manager
        .start_run(&new_turn(&ws_b, "durio-fake:reply-only", &key()))
        .unwrap()
    else {
        panic!("expected queued");
    };
    let RunAcceptance::Queued {
        queue_item: q_claiming,
        ..
    } = fx
        .manager
        .start_run(&new_turn(&fx.workspace_id, "durio-fake:reply-only", &key()))
        .unwrap()
    else {
        panic!("expected 2nd queued");
    };
    // 模拟崩溃前：先冻结调度器（防止 holder 结束时自动派发 q_unsubmitted），再将第 2 项推进到 claiming 态，
    // 让 holder 收束后执行启动恢复事务，验证两条记录的状态与绝不自动启动。
    fx.manager.freeze_queue_for_quit();
    fx.store
        .lock()
        .unwrap()
        .cas_claim_queued_run(&q_claiming.id)
        .unwrap()
        .expect("claimed");
    fx.upstream.release().await;
    fx.finished(&holder.id).await;

    fx.store
        .lock()
        .unwrap()
        .reconcile_last_run("simulated restart")
        .unwrap();
    let after_unsub = fx
        .store
        .lock()
        .unwrap()
        .queue_item(&q_unsubmitted.id)
        .unwrap()
        .unwrap();
    let after_claim = fx
        .store
        .lock()
        .unwrap()
        .queue_item(&q_claiming.id)
        .unwrap()
        .unwrap();
    assert_eq!(after_unsub.state, QueueItemState::Queued);
    assert!(
        after_unsub.needs_user_confirm,
        "crash-recovered queued item must require explicit user confirmation"
    );
    assert_eq!(after_claim.state, QueueItemState::ReconcileNeeded);

    // 解冻调度器：因为 needs_user_confirm=true，绝不自动启动！
    fx.manager.unfreeze_queue_after_quit();
    tokio::time::sleep(Duration::from_millis(180)).await;
    assert_eq!(
        fx.store
            .lock()
            .unwrap()
            .queue_item(&q_unsubmitted.id)
            .unwrap()
            .unwrap()
            .state,
        QueueItemState::Queued,
        "crash-recovered queued item must NOT auto-start before user confirms"
    );

    // 用户明确确认启动后才派发，reconcile_needed 项允许取消。
    fx.manager.confirm_queued_run(&q_unsubmitted.id).unwrap();
    let run_id = wait_queue_dispatched(&fx, &q_unsubmitted.id).await;
    assert_eq!(fx.finished(&run_id).await.run.status, RunStatus::Completed);
    let cancelled = fx.manager.cancel_queued_run(&q_claiming.id).unwrap();
    assert_eq!(cancelled.state, QueueItemState::Cancelled);

    fx.shutdown().await;
}

/// QuitPanel 退出协调：进入退出即冻结队列调度，单独列出排队项；
/// 确认退出时先取消未交出排队项再停在途 Run，确保释放槽位时绝不启动任何排队项。
#[tokio::test]
async fn quit_panel_freezes_queue_lists_queued_separately_and_cancels_on_confirm() {
    use durio_protocol::lifecycle::{QuitPhase, QuitResourceKind, QuitResourceState};

    let data = tempfile::tempdir().unwrap();
    let exec = tempfile::tempdir().unwrap();
    let ws1_dir = tempfile::tempdir().unwrap();
    let ws2_dir = tempfile::tempdir().unwrap();
    std::fs::write(ws1_dir.path().join("durio-marker.txt"), "M1\n").unwrap();
    std::fs::write(ws2_dir.path().join("durio-marker.txt"), "M2\n").unwrap();

    let upstream = FakeUpstream::start().await;
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let base_url = upstream.base_url();
    let environment: crate::model_service::Environment = Box::new(move |name| {
        let value = match name {
            "DURIO_MODEL_SERVICE" => "fake-upstream (test)".to_owned(),
            "DURIO_MODEL_BASE_URL" => base_url.clone(),
            "DURIO_MODEL_ID" => "fake-model".to_owned(),
            "DURIO_MODEL_CREDENTIAL_ENV" => "DURIO_FAKE_UPSTREAM_KEY".to_owned(),
            "DURIO_FAKE_UPSTREAM_KEY" => SYNTHETIC_UPSTREAM_KEY.to_owned(),
            _ => return None,
        };
        Some(value)
    });
    let credentials = Arc::new(crate::test_support::FakeCredentials::default());
    let model = ModelSources::new(environment, credentials, "durio-test".into());
    let crate::host::Launched::Ready(host) = crate::host::Host::start(
        area.clone(),
        GatewayLaunch::development,
        SupervisorLaunch {
            program: supervisor_program(),
            exec_area: exec.path().to_path_buf(),
        },
        model,
        Box::new(|_| {}),
    )
    .await
    .unwrap() else {
        panic!("expected Ready host");
    };
    let tools = tempfile::tempdir().unwrap();
    let tc_fx = crate::test_support::registered_toolchain(
        tools.path(),
        &area,
        exec.path(),
        host.workbench.store(),
    )
    .await;
    let known = tc_fx.discover().await;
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

    let mut gw = host.gateway_status.clone();
    tokio::time::timeout(
        Duration::from_secs(20),
        gw.wait_for(|u| matches!(u.status, GatewayStatus::Connected { .. })),
    )
    .await
    .unwrap()
    .unwrap();
    for _ in 0..200 {
        if host.runs.readiness().blocked.is_none() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }

    host.workbench
        .open(async { Ok(Some(ws1_dir.path().to_path_buf())) })
        .await;
    let current = host.workbench.current().unwrap().unwrap();
    let ws1 = current.workspace.id;
    let project_id = current.workspace.project_id;
    let durio_protocol::app::AddWorkspace::Added { view: ws2_view, .. } = host
        .workbench
        .add_workspace(&project_id, async {
            Ok(Some(ws2_dir.path().to_path_buf()))
        })
        .await
    else {
        panic!("ws2 added");
    };
    let ws2 = ws2_view.workspace.id;

    host.runs.set_max_concurrent_runs(1).unwrap();
    let RunAcceptance::Accepted {
        run: active_run, ..
    } = host
        .runs
        .start_run(&new_turn(&ws1, "durio-fake:text-held", &key()))
        .unwrap()
    else {
        panic!("expected active run");
    };
    for _ in 0..400 {
        if !upstream.captured().await.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let RunAcceptance::Queued {
        queue_item: queued, ..
    } = host
        .runs
        .start_run(&new_turn(&ws2, "durio-fake:reply-only", &key()))
        .unwrap()
    else {
        panic!("expected queued run under cap=1");
    };

    // 1. 打开退出面板（Review）：同时列出活跃 Run 与独立分类的 QueuedRun。
    let review = host.request_quit().unwrap();
    assert_eq!(review.phase, QuitPhase::Review);
    let quit_id = review.id.clone().unwrap();
    assert!(
        review
            .resources
            .iter()
            .any(|r| { r.kind == QuitResourceKind::Run && r.id == active_run.id })
    );
    assert!(review.resources.iter().any(|r| {
        r.kind == QuitResourceKind::QueuedRun
            && r.id == queued.id
            && r.state == QuitResourceState::Queued
    }));

    // 2. 确认退出：先冻结队列并取消排队项，再停活跃 Run；放行上游后排队项绝不启动！
    let confirm_handle = tokio::spawn({
        let upstream_url = upstream.base_url();
        async move {
            tokio::time::sleep(Duration::from_millis(120)).await;
            let release_url = upstream_url.replace("/v1", "/__fake/release");
            let _ = reqwest::Client::new().post(release_url).send().await;
        }
    });
    let after_confirm = host.confirm_quit(&quit_id).await.unwrap();
    let _ = confirm_handle.await;
    assert_eq!(after_confirm.phase, QuitPhase::Ready, "{after_confirm:?}");
    let queued_after = host
        .workbench
        .store()
        .lock()
        .unwrap()
        .queue_item(&queued.id)
        .unwrap()
        .unwrap();
    assert_eq!(queued_after.state, QueueItemState::Cancelled);
    assert!(
        queued_after.run_id.is_none(),
        "queued item must NEVER start when active Run stops during quit"
    );
    assert_eq!(
        upstream.captured().await.len(),
        1,
        "upstream must see ZERO requests from cancelled queued item during quit"
    );

    host.shutdown().await;
    drop(upstream);
}

/// 票 173（B1 + B2 + B9）：
/// 1. B1-a：`prepare_claimed_dispatch` 失败（例如目录 A 已移除）绝不无限自旋 `drive()`，本轮跳过并调度无关目录 B 完成；
/// 2. B1-b：`advance_claim_to_starting` 后 `dispatch_starting_queue_item` 失败绝不将排队项永久卡死在 `'starting'`；
/// 3. B2：`cancel_queued_for_quit` 在 `'starting'` 窗口（含盘满写库失败）仍记录 `stop_after_dispatch`，立即停止新派发 Run；
/// 4. B9：`execution_occupancy()` 跨全部项目权威返回全局并发占用（含 `WriteState::None` 暂停释槽回收）。
#[tokio::test]
async fn prepare_failure_skips_without_spinning_starting_failure_reverts_quit_stops_starting_and_occupancy_is_global()
 {
    use std::sync::atomic::{AtomicBool, Ordering};

    // ── (1) B1-a + B9：目录 A prepare 失败不自旋、跳过到目录 B，且 execution_occupancy 权威跨项目计槽 ──
    {
        let fx = fx().await;
        let (_dir_b, ws_b) = add_extra_workspace(&fx).await;
        // 再注册第二个独立项目的 Workspace，验证 execution_occupancy 跨全部项目统计。
        let proj2_dir = tempfile::tempdir().unwrap();
        std::fs::write(proj2_dir.path().join("durio-marker.txt"), "P2\n").unwrap();
        let ws_proj2 = fx
            .store
            .lock()
            .unwrap()
            .register_workspace(proj2_dir.path().canonicalize().unwrap().to_str().unwrap())
            .unwrap()
            .id;

        fx.manager.set_max_concurrent_runs(1).unwrap();
        let active = fx.start("durio-fake:text-held");
        wait_upstream_count(&fx, 1).await;
        let occ_running = fx.manager.execution_occupancy().unwrap();
        assert_eq!(occ_running.active, 1);
        assert_eq!(occ_running.max, 1);

        // 排队项 A（即将移除其目录使 prepare_claimed_dispatch 失败）与排队项 B（跨项目健康目录）。
        let RunAcceptance::Queued {
            queue_item: q_a, ..
        } = fx
            .manager
            .start_run(&new_turn(&ws_b, "durio-fake:reply-only", &key()))
            .unwrap()
        else {
            panic!("expected q_a queued");
        };
        let RunAcceptance::Queued {
            queue_item: q_b, ..
        } = fx
            .manager
            .start_run(&new_turn(&ws_proj2, "durio-fake:reply-only", &key()))
            .unwrap()
        else {
            panic!("expected q_b queued");
        };

        // 移除 ws_b 目录使 q_a 的 prepare_claimed_dispatch 必然失败，再放行 active。
        fx.store.lock().unwrap().inject_failure_for_test(&format!(
            "UPDATE workspace SET removed_at = 1 WHERE id = '{ws_b}';"
        ));
        fx.upstream.release().await;
        fx.finished(&active.id).await;

        // 目录 B 必须在有限时间内被调度完成（证明 drive() 未在 q_a 上无限自旋）。
        let run_b_id = wait_queue_dispatched(&fx, &q_b.id).await;
        assert_eq!(
            fx.finished(&run_b_id).await.run.status,
            RunStatus::Completed
        );
        // q_a 退回 queued 且携带更新后的原因（绝不残留 claiming/starting）。
        let q_a_after = fx
            .store
            .lock()
            .unwrap()
            .queue_item(&q_a.id)
            .unwrap()
            .unwrap();
        assert_eq!(q_a_after.state, QueueItemState::Queued);
        assert!(
            q_a_after
                .wait_reason
                .as_deref()
                .is_some_and(|r| !r.is_empty()),
            "reverted queue item must preserve diagnostic wait_reason: {q_a_after:?}"
        );
        fx.manager.cancel_queued_run(&q_a.id).unwrap();

        // 验证 B9 跨项目全局占用 + WriteState::None 暂停释槽回收。
        fx.manager.set_max_concurrent_runs(2).unwrap();
        let reqs_before_b9 = fx.upstream.captured().await.len();
        let r_p1 = fx.start("durio-fake:model-held");
        let RunAcceptance::Accepted { run: r_p2, .. } = fx
            .manager
            .start_run(&new_turn(&ws_proj2, "durio-fake:shell-slow", &key()))
            .unwrap()
        else {
            panic!("expected cross-project run accepted within cap=2");
        };
        wait_upstream_count(&fx, reqs_before_b9 + 2).await;
        let occ_two = fx.manager.execution_occupancy().unwrap();
        assert_eq!(occ_two.active, 2, "must count both projects globally");
        assert_eq!(occ_two.max, 2);

        // r_p1（从未拿过 WriteLease，WriteState::None）暂停到达边界后，全局占用立即回落到 1/2（r_p2 仍在执行）。
        let p1 = super::pause::pausing(fx.pause(&r_p1.id));
        while fx.upstream.release().await == 0 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        fx.until_paused(&r_p1.id).await;
        let occ_after_pause = fx.manager.execution_occupancy().unwrap();
        assert_eq!(
            occ_after_pause.active, 1,
            "WriteState::None paused Run must recycle its global concurrency slot"
        );
        fx.manager.stop_run(&r_p1.id).unwrap();
        let _ = p1;
        fx.manager.stop_run(&r_p2.id).unwrap();
        fx.finished(&r_p1.id).await;
        fx.finished(&r_p2.id).await;
        fx.shutdown().await;
    }

    // ── (2) B1-b：advance_claim_to_starting 之后 dispatch_starting_queue_item 写库失败不卡死在 'starting' ──
    {
        let fx = fx().await;
        let (_dir_b, ws_b) = add_extra_workspace(&fx).await;
        fx.manager.set_max_concurrent_runs(1).unwrap();
        let active = fx.start("durio-fake:text-held");
        wait_upstream_count(&fx, 1).await;

        let RunAcceptance::Queued { queue_item: q, .. } = fx
            .manager
            .start_run(&new_turn(&ws_b, "durio-fake:reply-only", &key()))
            .unwrap()
        else {
            panic!("expected queued");
        };

        // 注入仅拦截 `INSERT INTO run` 的触发器，使 advance_claim_to_starting 成功后 dispatch_starting_queue_item 失败。
        fx.store.lock().unwrap().inject_failure_for_test(
            "CREATE TRIGGER fail_dispatch_run_insert BEFORE INSERT ON run
             BEGIN SELECT RAISE(ABORT, 'injected starting dispatch failure'); END;",
        );
        fx.upstream.release().await;
        fx.finished(&active.id).await;

        // 等调度器尝试认领并因失败安全回退回 queued（绝不残留 'starting'）。
        tokio::time::sleep(Duration::from_millis(250)).await;
        let after_fail = fx.store.lock().unwrap().queue_item(&q.id).unwrap().unwrap();
        assert_eq!(
            after_fail.state,
            QueueItemState::Queued,
            "failed dispatch_starting_queue_item must revert 'starting' -> 'queued' instead of stranding: {after_fail:?}"
        );
        assert!(after_fail.run_id.is_none());

        // 撤掉触发器并唤醒调度器：该排队项立即重新认领、派发并完成。
        fx.store
            .lock()
            .unwrap()
            .inject_failure_for_test("DROP TRIGGER fail_dispatch_run_insert;");
        fx.manager.wake_queue_scheduler();
        let dispatched_run = wait_queue_dispatched(&fx, &q.id).await;
        assert_eq!(
            fx.finished(&dispatched_run).await.run.status,
            RunStatus::Completed
        );
        fx.shutdown().await;
    }

    // ── (3) B2：quit 在 'starting' 窗口且 DB 取消写失败（模拟盘满）时，必须记录 stop_after_dispatch 并立即停新 Run ──
    {
        let fx = fx().await;
        let (_dir_b, ws_b) = add_extra_workspace(&fx).await;
        fx.manager.set_max_concurrent_runs(1).unwrap();
        let active = fx.start("durio-fake:text-held");
        wait_upstream_count(&fx, 1).await;

        let RunAcceptance::Queued { queue_item: q, .. } = fx
            .manager
            .start_run(&new_turn(&ws_b, "durio-fake:shell-slow", &key()))
            .unwrap()
        else {
            panic!("expected queued");
        };

        let fired = Arc::new(AtomicBool::new(false));
        let fired_clone = fired.clone();
        let manager_clone = fx.manager.clone();
        let store_clone = fx.store.clone();
        let q_target = q.id.clone();
        let _ = fx.manager.queue_starting_seam.set(Box::new(move |id| {
            if id == q_target && !fired_clone.swap(true, Ordering::SeqCst) {
                // 模拟退出瞬间磁盘已满导致 run_queue 取消写库失败：仍必须记录 stop_after_dispatch！
                store_clone.lock().unwrap().inject_failure_for_test(
                    "CREATE TRIGGER fail_quit_cancel_queue BEFORE UPDATE OF state ON run_queue
                     WHEN NEW.state = 'cancelled'
                     BEGIN SELECT RAISE(ABORT, 'simulated disk full on quit cancel'); END;",
                );
                let _ = manager_clone.cancel_queued_for_quit("应用正在退出");
                store_clone
                    .lock()
                    .unwrap()
                    .inject_failure_for_test("DROP TRIGGER fail_quit_cancel_queue;");
            }
        }));

        fx.upstream.release().await;
        fx.finished(&active.id).await;

        let run_id = wait_queue_dispatched(&fx, &q.id).await;
        assert!(
            fired.load(Ordering::SeqCst),
            "starting seam must have fired"
        );
        let detail = fx.finished(&run_id).await;
        assert_ne!(
            detail.run.status,
            RunStatus::Completed,
            "Run dispatched during quit's starting window MUST be immediately stopped even if queue cancel DB write failed: {:?}",
            detail.run
        );
        fx.shutdown().await;
    }
}
