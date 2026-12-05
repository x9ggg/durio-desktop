//! 票 173 端到端测试：
//! 1. Wire Protocol v16 与 Pi SDK 1.4.0 串行 `followUp()` 身份协议（同文本两条追问、附件与 `.durio/rules/*.md`
//!    规则两阶段预留、幂等重试、工作目录变更 `RequiresChoice`、内容清理 + FTS5 + 彻底清除 + Trace 导出全覆盖）；
//! 2. `FollowUpAdopted` 核心库写入失败阻塞 `RunEventsAcked` 与下一轮 Relay 模型请求；
//! 3. 票 09 G5 双场景端到端证明：
//!    (a) 多条追问 Turn 按真实采纳顺序在写入边界生效并复用同一开放 `ChangeBatch`（收到消息不伪造检查点）；
//!    (b) 单次输入跨越两个真实打开的 `ChangeBatch`（均独立可审阅、可恢复）。

use durio_protocol::app::{
    AttachmentRequest, ChangeBatchState, FollowUpAcceptance, FollowUpState, FollowUpSubmission,
    HistorySearchQuery, RunSelection, RunStatus,
};

use super::*;

async fn add_sibling_workspace(fx: &Fx) -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("other.txt"), "OTHER_WS\n").unwrap();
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
        panic!("expected sibling workspace added");
    };
    (dir, view.workspace.id)
}

async fn wait_upstream(fx: &Fx, count: usize) {
    for _ in 0..400 {
        if fx.upstream.captured().await.len() >= count {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!(
        "upstream received {} requests, expected {count}",
        fx.upstream.captured().await.len()
    );
}

async fn wait_followup_waiting_boundary(fx: &Fx, run_id: &str, followup_id: &str) {
    for _ in 0..400 {
        let detail = fx.manager.run_detail(run_id).unwrap().unwrap();
        if detail
            .followups
            .iter()
            .any(|f| f.id == followup_id && f.state == FollowUpState::AcceptedWaitingBoundary)
        {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!(
        "followup {followup_id} never reached AcceptedWaitingBoundary: {:?}",
        fx.manager.run_detail(run_id).unwrap().map(|d| d.followups)
    );
}

/// 真实 Host → Gateway → Pi SDK 1.4.0 → Relay → FakeUpstream：
/// - 两条相同文本的运行中追问按 FIFO 串行采纳，互不混并，且携带附件与 `.durio/rules/*.md` 规则进入真实模型请求；
/// - 幂等键重试返回原追问不重复注入；
/// - 目标 Workspace 切换返回 `RequiresChoice`，绝不篡改在途 Run 绑定；
/// - 结束后验证 `run_followup` 状态、`adopted_at_event_seq`、Trace 导出、FTS5 检索、内容清理与彻底清除。
#[tokio::test]
async fn serial_followups_with_attachments_rules_choice_and_full_lifecycle_cleanup() {
    let fx = fx().await;
    let (_sib_dir, sib_ws_id) = add_sibling_workspace(&fx).await;

    // 在目标 Workspace 下放置附件与 `.durio/rules/ts.md` 规则文件。
    std::fs::create_dir_all(fx.workspace.join("src")).unwrap();
    std::fs::write(
        fx.workspace.join("src/app.ts"),
        "export const answer = 42;\n",
    )
    .unwrap();
    std::fs::create_dir_all(fx.workspace.join(".durio/rules")).unwrap();
    std::fs::write(
        fx.workspace.join(".durio/rules/ts.md"),
        "---\npaths:\n  - \"src/**/*.ts\"\n---\nFOLLOWUP_RULE_SENTINEL_STRICT_TS\n",
    )
    .unwrap();

    let run = fx.start("durio-fake:text-held");
    wait_upstream(&fx, 1).await;

    // 1. 跨工作目录提交追问：显式返回 RequiresChoice，绝不篡改在途 Run 的 workspace 绑定。
    let cross_ws = fx
        .manager
        .submit_followup(&FollowUpSubmission {
            run_id: run.id.clone(),
            workspace_id: sib_ws_id.clone(),
            input: "should ask user choice".into(),
            attachments: vec![],
            gate_decision: None,
            idempotency_key: key(),
        })
        .unwrap();
    assert!(
        matches!(
            cross_ws,
            FollowUpAcceptance::RequiresChoice {
                ref run_workspace_id,
                ref requested_workspace_id,
                ..
            } if run_workspace_id == &fx.workspace_id && requested_workspace_id == &sib_ws_id
        ),
        "workspace switch during live run must return RequiresChoice: {cross_ws:?}"
    );

    // 2. 两条相同文本追问（第一条带附件并触发 `.durio/rules/ts.md`）+ 幂等重试。
    let fu1_key = key();
    let fu1_sub = FollowUpSubmission {
        run_id: run.id.clone(),
        workspace_id: fx.workspace_id.clone(),
        input: "IDENTICAL_E2E_FOLLOWUP_TOKEN".into(),
        attachments: vec![AttachmentRequest::File {
            path: "src/app.ts".into(),
            workspace_id: Some(fx.workspace_id.clone()),
        }],
        gate_decision: None,
        idempotency_key: fu1_key.clone(),
    };
    let FollowUpAcceptance::Accepted {
        followup: fu1,
        replayed: false,
    } = fx.manager.submit_followup(&fu1_sub).unwrap()
    else {
        panic!("expected fu1 accepted");
    };
    let FollowUpAcceptance::Accepted {
        followup: fu1_retry,
        replayed: true,
    } = fx.manager.submit_followup(&fu1_sub).unwrap()
    else {
        panic!("expected fu1 idempotent replay");
    };
    assert_eq!(fu1_retry.id, fu1.id);

    let FollowUpAcceptance::Accepted {
        followup: fu2,
        replayed: false,
    } = fx
        .manager
        .submit_followup(&FollowUpSubmission {
            run_id: run.id.clone(),
            workspace_id: fx.workspace_id.clone(),
            input: "IDENTICAL_E2E_FOLLOWUP_TOKEN".into(),
            attachments: vec![],
            gate_decision: None,
            idempotency_key: key(),
        })
        .unwrap()
    else {
        panic!("expected fu2 accepted");
    };
    assert_eq!(fu1.seq_in_run, 1);
    assert_eq!(fu2.seq_in_run, 2);

    // 等待 Gateway 确认两条追问都已入队等待边界，再放行首轮模型响应。
    wait_followup_waiting_boundary(&fx, &run.id, &fu1.id).await;
    wait_followup_waiting_boundary(&fx, &run.id, &fu2.id).await;

    // 放行首轮模型响应，驱动 fu1 与 fu2 串行采纳并完成。
    fx.upstream.release().await;
    let detail = fx.finished(&run.id).await;
    assert_eq!(detail.run.status, RunStatus::Completed);
    assert_eq!(detail.run.workspace_id, fx.workspace_id);
    assert_eq!(detail.followups.len(), 2);
    assert_eq!(detail.followups[0].id, fu1.id);
    assert_eq!(detail.followups[0].state, FollowUpState::Adopted);
    assert!(detail.followups[0].adopted_at_event_seq.is_some());
    assert_eq!(detail.followups[1].id, fu2.id);
    assert_eq!(detail.followups[1].state, FollowUpState::Adopted);
    assert!(
        detail.followups[1].adopted_at_event_seq.unwrap()
            > detail.followups[0].adopted_at_event_seq.unwrap(),
        "fu2 must adopt strictly after fu1"
    );

    // 核实附件内容与编译规则确实进入真实模型请求，且落盘在 fu1 的 turn_context。
    let reqs = fx.upstream.captured().await;
    assert_eq!(
        reqs.len(),
        3,
        "initial turn + 2 serial follow-ups = 3 model requests"
    );
    let req2_text = serde_json::to_string(&reqs[1]).unwrap();
    assert!(
        req2_text.contains("export const answer = 42;")
            && req2_text.contains("FOLLOWUP_RULE_SENTINEL_STRICT_TS"),
        "follow-up attachment & rule must reach 2nd model request: {req2_text}"
    );
    let fu1_ctx = detail.followups[0].turn.context.as_ref().unwrap();
    let fu1_att_item = fu1_ctx
        .iter()
        .find(|c| c.path.as_deref() == Some("src/app.ts"))
        .expect("fu1 attachment must be recorded in fu1 turn_context");
    let att_content = fx
        .manager
        .context_content_for_turn(&run.id, Some(&fu1.turn_id), fu1_att_item.ordinal)
        .unwrap()
        .expect("follow-up attachment blob readable");
    assert!(
        att_content.contains("export const answer = 42;"),
        "context_content_for_turn must read follow-up turn attachment snapshot: {att_content:?}"
    );
    assert!(
        fu1_ctx
            .iter()
            .any(|c| c.path.as_deref() == Some(".durio/rules/ts.md")),
        "fu1 rule must settle onto fu1 turn_context: {fu1_ctx:?}"
    );

    // FTS5 检索可命中追问输入，内容清理后追问文本与 FTS5 同步清空、Trace 导出覆盖追问 Turn。
    let hits_before = fx
        .store
        .lock()
        .unwrap()
        .search_history(&HistorySearchQuery {
            query: "IDENTICAL_E2E_FOLLOWUP_TOKEN".into(),
            project_id: None,
            entity_kinds: None,
            limit: Some(10),
        })
        .unwrap();
    assert_eq!(hits_before.hits.len(), 2);

    let export_dir = tempfile::tempdir().unwrap();
    let exported = {
        let snap = fx.store.lock().unwrap().trace_snapshot().unwrap();
        let app = crate::trace_export::Application {
            identifier: "test".into(),
            version: "0.1.0".into(),
        };
        crate::trace_export::export(
            &snap,
            &fx.manager.blobs,
            &crate::redact::Redactor::default(),
            crate::trace_export::ExportRequest {
                area: &fx.area,
                scanned: "test",
                scope: crate::store::RunScope::Workspace(&fx.workspace_id),
                selection: &RunSelection::Runs {
                    run_ids: vec![run.id.clone()],
                },
                destination: export_dir.path(),
                application: &app,
            },
        )
        .unwrap()
    };
    assert_eq!(exported.runs, 1);

    let empty = fx
        .manager
        .blobs
        .put(b"", "text/plain; charset=utf-8")
        .unwrap();
    let cleaned = fx
        .store
        .lock()
        .unwrap()
        .clean_run_content(
            std::slice::from_ref(&run.id),
            &empty,
            crate::shared::now_millis(),
            crate::store::Cleaning::Clean { whole: true },
            |_| Ok(()),
        )
        .unwrap();
    assert_eq!(cleaned.cleared, vec![run.id.clone()]);
    let hits_after = fx
        .store
        .lock()
        .unwrap()
        .search_history(&HistorySearchQuery {
            query: "IDENTICAL_E2E_FOLLOWUP_TOKEN".into(),
            project_id: None,
            entity_kinds: None,
            limit: Some(10),
        })
        .unwrap();
    assert!(
        hits_after.hits.is_empty(),
        "FTS5 must drop cleaned follow-up inputs"
    );
    fx.store
        .lock()
        .unwrap()
        .verify_fts_integrity_for_test()
        .unwrap();

    // 彻底清除后连同追问 Turn、run_followup 一并叶到根清空且零外键违规。
    let erased = fx
        .store
        .lock()
        .unwrap()
        .erase_runs(
            std::slice::from_ref(&run.id),
            &std::collections::HashMap::new(),
            crate::shared::now_millis(),
            crate::store::Erasing::Erase { whole: true },
            |_| Ok(()),
        )
        .unwrap();
    assert_eq!(erased.done.erased, vec![run.id.clone()]);
    assert_eq!(
        fx.store.lock().unwrap().row_count_for_test("run_followup"),
        0
    );
    assert_eq!(fx.store.lock().unwrap().row_count_for_test("turn"), 0);

    fx.shutdown().await;
}

/// 票 173 铁律：`FollowUpAdopted` 核心库落盘失败时，宿主必须停止发送 `RunEventsAcked` 并记为缺口，
/// 从而阻塞 Gateway `prepareRequest`，绝不发出下一轮模型请求（避免错误步骤归因）。
#[tokio::test]
async fn followup_adopted_db_failure_stops_acks_and_blocks_next_model_request() {
    let fx = fx().await;
    let run = fx.start("durio-fake:text-held");
    wait_upstream(&fx, 1).await;

    let FollowUpAcceptance::Accepted { followup, .. } = fx
        .manager
        .submit_followup(&FollowUpSubmission {
            run_id: run.id.clone(),
            workspace_id: fx.workspace_id.clone(),
            input: "MUST_NOT_REACH_MODEL_ON_DB_FAIL".into(),
            attachments: vec![],
            gate_decision: None,
            idempotency_key: key(),
        })
        .unwrap()
    else {
        panic!("expected followup accepted");
    };

    // 等待 Gateway 确认追问已入队（AcceptedWaitingBoundary），再注入 adopted 落盘故障并放行首轮响应。
    wait_followup_waiting_boundary(&fx, &run.id, &followup.id).await;

    // 注入触发器：只阻止 `run_followup` 更新为 `adopted`（精确模拟 FollowUpAdopted 持久化失败）。
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TEMP TRIGGER fail_followup_adopted
         BEFORE UPDATE ON run_followup
         WHEN NEW.state = 'adopted'
         BEGIN
             SELECT RAISE(ABORT, 'simulated followup adoption write fault');
         END;",
    );

    fx.upstream.release().await;
    let detail = fx.finished(&run.id).await;
    assert!(
        detail.run.trace_gap.is_some(),
        "failed FollowUpAdopted persist must record trace gap: {:?}",
        detail.run
    );
    assert_eq!(
        fx.upstream.captured().await.len(),
        1,
        "2nd model request MUST NOT be sent when FollowUpAdopted persist fails and ACK is withheld"
    );
    fx.shutdown().await;
}

/// 票 09 G5 双场景端到端闭环：
/// - 场景 (1)：同一 Run 接收多条追问 Turn，按真实采纳顺序在写入边界生效（STEP_1 → STEP_2 → STEP_3），
///   复用同一开放 `ChangeBatch`（收到追问消息时不伪造检查点或拆分批次）；
/// - 场景 (2)：单次输入（`two-file-writes`）经真实暂停释锁、期间外部/同级修改与恢复，
///   在单个 Turn/Run 内真实打开两个 `ChangeBatch`（批 1 含 `first-effect.txt`，批 2 含 `durio-marker.txt`），
///   两个批次各自独立可审阅与可恢复。
#[tokio::test]
async fn ticket_09_g5_dual_scenarios_ordered_followups_and_single_input_spanning_two_open_batches()
{
    let fx = fx().await;

    // ── G5 场景 (1)：多条追问按真实采纳顺序在写入边界生效并复用开放 ChangeBatch ──
    let run_g5_a = fx.start("durio-fake:g5-held-write-1");
    wait_upstream(&fx, 1).await;

    let FollowUpAcceptance::Accepted { followup: f2, .. } = fx
        .manager
        .submit_followup(&FollowUpSubmission {
            run_id: run_g5_a.id.clone(),
            workspace_id: fx.workspace_id.clone(),
            input: "durio-fake:g5-followup-edit-2".into(),
            attachments: vec![],
            gate_decision: None,
            idempotency_key: key(),
        })
        .unwrap()
    else {
        panic!("expected g5 followup 2 accepted");
    };
    let FollowUpAcceptance::Accepted { followup: f3, .. } = fx
        .manager
        .submit_followup(&FollowUpSubmission {
            run_id: run_g5_a.id.clone(),
            workspace_id: fx.workspace_id.clone(),
            input: "durio-fake:g5-followup-edit-3".into(),
            attachments: vec![],
            gate_decision: None,
            idempotency_key: key(),
        })
        .unwrap()
    else {
        panic!("expected g5 followup 3 accepted");
    };

    wait_followup_waiting_boundary(&fx, &run_g5_a.id, &f2.id).await;
    wait_followup_waiting_boundary(&fx, &run_g5_a.id, &f3.id).await;

    fx.upstream.release().await;
    let detail_a = fx.finished(&run_g5_a.id).await;
    assert_eq!(detail_a.run.status, RunStatus::Completed);
    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("g5-trace.txt")).unwrap(),
        "STEP_1\nSTEP_2\nSTEP_3\n",
        "multi-followup edits must execute in exact adoption order STEP_1 -> STEP_2 -> STEP_3"
    );
    assert_eq!(detail_a.followups.len(), 2);
    assert_eq!(detail_a.followups[0].id, f2.id);
    assert_eq!(detail_a.followups[0].state, FollowUpState::Adopted);
    assert_eq!(detail_a.followups[1].id, f3.id);
    assert_eq!(detail_a.followups[1].state, FollowUpState::Adopted);
    // 同一 Run 连续受管写入期间未曾释放 WriteLease，复用同一 ChangeBatch（绝不在收到追问消息时伪造检查点）。
    assert_eq!(
        detail_a.change_batches.len(),
        1,
        "continuous in-run follow-ups reuse the open ChangeBatch without fabricating checkpoints on receipt: {:?}",
        detail_a.change_batches
    );
    assert_eq!(detail_a.change_batches[0].state, ChangeBatchState::Released);

    // ── G5 场景 (2)：单次输入跨越两个真实打开的 ChangeBatch（均独立可审阅与可恢复）──
    fx.wait_workspace_idle(&fx.workspace_id).await;
    let reqs_before_b = fx.upstream.captured().await.len();
    let run_g5_b = fx.start("durio-fake:two-file-writes");
    fx.batch_open(&run_g5_b.id).await;
    // 等待第 2 次模型请求（held-gated-write）到达上游并停住：此时第 1 步 write 已真实落盘。
    wait_upstream(&fx, reqs_before_b + 2).await;
    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("first-effect.txt")).unwrap(),
        "FIRST_AGENT_EFFECT\n"
    );

    // 在第二次受管写入（durio-marker.txt）之前到达暂停边界并释放 Batch 1 + WriteLease。
    let pause_id = super::pause::pausing(fx.pause(&run_g5_b.id));
    fx.upstream.release().await;
    let paused = fx.until_paused(&run_g5_b.id).await;
    assert!(matches!(
        paused,
        durio_protocol::app::RunPause::Paused {
            lease_released_at: Some(_),
            ..
        }
    ));

    // 恢复单次输入：不追加新 Turn，同一输入继续执行第二次写入并真实打开第 2 个 ChangeBatch。
    let resumed = fx.resume(&run_g5_b.id, &pause_id);
    assert_eq!(
        resumed.outcome,
        durio_protocol::app::RunControlOutcome::Applied
    );
    let detail_b = fx.finished(&run_g5_b.id).await;
    // 等异步 `Settle::record` 写完 Batch 2 审阅结果并释放 WriteLease 再读 review（防并发负载下早读空结果）。
    fx.wait_workspace_idle(&fx.workspace_id).await;
    assert_eq!(detail_b.run.status, RunStatus::Completed);
    assert!(
        detail_b.followups.is_empty(),
        "single-input two-batch scenario has zero follow-up turns"
    );
    assert_eq!(
        detail_b.change_batches.len(),
        2,
        "single input paused & resumed across write boundary must span 2 genuinely opened ChangeBatches: {:?}",
        detail_b.change_batches
    );
    assert_eq!(detail_b.change_batches[0].seq, 1);
    assert_eq!(detail_b.change_batches[1].seq, 2);
    assert!(detail_b.change_batches[0].baseline.is_some());
    assert!(detail_b.change_batches[1].baseline.is_some());

    // 核实两个批次均可独立读取审阅与 diff，且均为可恢复批次。
    let review = crate::review::Review::new(fx.store.clone(), fx.manager.blobs.clone());
    let batch1 = review
        .batch_review(&detail_b.change_batches[0].id)
        .unwrap()
        .expect("batch 1 reviewable");
    let batch2 = review
        .batch_review(&detail_b.change_batches[1].id)
        .unwrap()
        .expect("batch 2 reviewable");
    assert!(
        batch1.files.iter().any(|f| f.path == "first-effect.txt"),
        "batch 1 must contain first-effect.txt: {batch1:?}"
    );
    assert!(
        batch2.files.iter().any(|f| f.path == "durio-marker.txt"),
        "batch 2 must contain durio-marker.txt: {batch2:?}"
    );
    // 也核实两批次的真实文件 diff 可读。
    let _ = review
        .diff(&detail_b.change_batches[0].id, "first-effect.txt")
        .unwrap();
    let _ = review
        .diff(&detail_b.change_batches[1].id, "durio-marker.txt")
        .unwrap();

    fx.shutdown().await;
}

/// 票 173（B14 E2E + B15 `pause` vs `followUp` & `stop_run` → `FollowUpUnconsumed`）：
/// 1. 跨 Workspace 选区附件追问端到端保留 `workspace` / `workspaceId` / `lines` 到真实模型请求；
/// 2. 追问在途同时收到 `pause_run` 时暂停先于追问采纳生效，恢复后再采纳完成；
/// 3. 追问在途收到 `stop_run` 时，未采纳追问落为 `FollowUpState::Unconsumed`。
#[tokio::test]
async fn followup_preserves_cross_workspace_selection_metadata_and_handles_pause_and_stop_unconsumed()
 {
    let fx = fx().await;

    // 注册同项目兄弟 Workspace，供跨 Workspace 选区追问测试。
    let sibling_dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(sibling_dir.path().join("src")).unwrap();
    let sibling_src = "first\nexport const SIB = 7;\nthird\n";
    std::fs::write(sibling_dir.path().join("src/sib.ts"), sibling_src).unwrap();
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
    let durio_protocol::app::AddWorkspace::Added { view: sib_view, .. } = workbench
        .add_workspace(&project_id, async {
            Ok(Some(sibling_dir.path().to_path_buf()))
        })
        .await
    else {
        panic!("expected sibling workspace added");
    };

    // 1. 跨 Workspace 选区追问 + 暂停优先于采纳 → 恢复后采纳完成并把完整附件元数据送达上游。
    let run1 = fx.start("durio-fake:text-held");
    wait_upstream(&fx, 1).await;

    let FollowUpAcceptance::Accepted { followup: fu1, .. } = fx
        .manager
        .submit_followup(&FollowUpSubmission {
            run_id: run1.id.clone(),
            workspace_id: fx.workspace_id.clone(),
            input: "CROSS_WS_FOLLOWUP_META".into(),
            attachments: vec![AttachmentRequest::Selection {
                path: "src/sib.ts".into(),
                workspace_id: Some(sib_view.workspace.id.clone()),
                start_line: 2,
                end_line: 2,
                text: "export const SIB = 7;".into(),
                base: crate::editor::version(sibling_src.as_bytes()).sha256,
            }],
            gate_decision: None,
            idempotency_key: key(),
        })
        .unwrap()
    else {
        panic!("expected cross-workspace follow-up accepted");
    };
    wait_followup_waiting_boundary(&fx, &run1.id, &fu1.id).await;

    let pause_id = super::pause::pausing(fx.pause(&run1.id));
    fx.upstream.release().await;
    fx.until_paused(&run1.id).await;
    // 暂停到达边界时，追问绝不可已采纳且绝无第 2 次上游请求。
    let paused_detail = fx.manager.run_detail(&run1.id).unwrap().unwrap();
    assert_eq!(
        paused_detail.followups[0].state,
        FollowUpState::AcceptedWaitingBoundary
    );
    assert_eq!(fx.upstream.captured().await.len(), 1);

    assert_eq!(
        fx.resume(&run1.id, &pause_id).outcome,
        durio_protocol::app::RunControlOutcome::Applied
    );
    let detail1 = fx.finished(&run1.id).await;
    assert_eq!(detail1.run.status, RunStatus::Completed);
    assert_eq!(detail1.followups[0].state, FollowUpState::Adopted);
    let captured = fx.upstream.captured().await;
    assert_eq!(captured.len(), 2);
    let second_body = captured[1]["body"].as_str().unwrap();
    assert!(
        second_body.contains(&format!("workspaceId=\\\"{}\\\"", sib_view.workspace.id)),
        "wire request must include cross-workspace workspaceId: {second_body}"
    );
    assert!(
        second_body.contains(r#"lines=\"2-2\""#),
        "wire request must include selection lines range: {second_body}"
    );

    // 2. 追问在途时 stop_run → 追问明确转为 FollowUpState::Unconsumed。
    let run2 = fx.start("durio-fake:text-held");
    wait_upstream(&fx, 3).await;
    let FollowUpAcceptance::Accepted { followup: fu2, .. } = fx
        .manager
        .submit_followup(&FollowUpSubmission {
            run_id: run2.id.clone(),
            workspace_id: fx.workspace_id.clone(),
            input: "STOPPED_BEFORE_ADOPTION".into(),
            attachments: vec![],
            gate_decision: None,
            idempotency_key: key(),
        })
        .unwrap()
    else {
        panic!("expected fu2 accepted");
    };
    wait_followup_waiting_boundary(&fx, &run2.id, &fu2.id).await;
    fx.manager.stop_run(&run2.id).unwrap();
    fx.upstream.release().await;
    let detail2 = fx.finished(&run2.id).await;
    assert_eq!(
        detail2.followups[0].state,
        FollowUpState::Unconsumed,
        "stopping a Run with pending follow-up must record FollowUpState::Unconsumed: {:?}",
        detail2.followups
    );

    fx.shutdown().await;
}
