//! 票 173 存储层测试：
//! - 非空 v59 → v60 迁移保真与 `PRAGMA foreign_key_check`；
//! - `max_concurrent_runs` 1–4 边界拒收 `0` / `5`（边界与数据库 CHECK 双重守卫）；
//! - 独立追加 `Turn` 在历史 (`task_turns`)、内容清理 (`clean_run_content`)、FTS5、彻底清除 (`erase_runs`)
//!   与活跃 `run_queue` 引用保护中的一致性。

use std::collections::HashMap;
use std::sync::Arc;

use durio_protocol::app::{
    ContextRole, FollowUpState, HistoryEntityKind, HistorySearchQuery, ProviderBinding,
    QueueItemState, RunStatus,
};

use super::*;
use crate::blob_store::BlobStore;
use crate::data_area::AppDataArea;
use crate::store::{
    Cleaning, CommandReceipt, ContextOutcome, ContextRecord, CoreStore, Erasing, NewQueuedRun,
    NewRun, SCHEMA_VERSION, TurnInput,
};

struct Fx {
    _data: tempfile::TempDir,
    _ws: tempfile::TempDir,
    area: Arc<AppDataArea>,
    store: CoreStore,
    blobs: BlobStore,
    workspace_id: String,
}

fn fx() -> Fx {
    let data = tempfile::tempdir().unwrap();
    let ws = tempfile::tempdir().unwrap();
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let mut store = CoreStore::open(area.clone()).unwrap().0;
    let workspace = store
        .register_workspace(ws.path().to_str().unwrap())
        .unwrap();
    Fx {
        _data: data,
        _ws: ws,
        area: area.clone(),
        store,
        blobs: BlobStore::new(area),
        workspace_id: workspace.id,
    }
}

fn binding(run_id: &str) -> ProviderBinding {
    ProviderBinding {
        agent_provider: "pi-sdk".into(),
        sdk_package: "@earendil-works/pi-coding-agent".into(),
        sdk_version: "1.4.0".into(),
        adapter_version: "0.1.0".into(),
        service_id: None,
        model_service: "synthetic".into(),
        model_id: "fake-model".into(),
        protocol: "openai-responses".into(),
        upstream_base_url: "http://127.0.0.1:1/v1".into(),
        relay_endpoint: format!("http://127.0.0.1:2/runs/{run_id}/v1"),
        credential_source: None,
        model_source: None,
        parameters: None,
    }
}

fn fk_violations(path: &std::path::Path) -> usize {
    let conn = rusqlite::Connection::open(path).unwrap();
    let mut stmt = conn.prepare("PRAGMA foreign_key_check").unwrap();
    stmt.query_map([], |_| Ok(())).unwrap().count()
}

/// 票 173：非空 v59 核心库前向迁移至 v60 保真、`PRAGMA foreign_key_check` 零异常，
/// 且 `max_concurrent_runs` 默认 2、边界与数据库 CHECK 双重拒收 `0` 和 `5`。
#[test]
fn nonempty_v59_migrates_to_v60_cleanly_and_enforces_concurrency_cap_bounds() {
    let mut fx = fx();
    let run = fx
        .store
        .accept_run(NewRun {
            run_id: "r-v59",
            workspace_id: &fx.workspace_id,
            input: "existing v59 run",
            binding: &binding("r-v59"),
        })
        .unwrap();
    fx.store
        .finish_run(&run.id, &RunStatus::Completed, Some("done"))
        .unwrap();

    // 模拟真实非空 v59 库：拆掉 v60 三张表并将 user_version 降回 59。
    fx.store.revert_queue_and_followup_for_test();
    fx.store
        .inject_failure_for_test("PRAGMA user_version = 59;");
    drop(fx.store);

    let (mut reopened, report) = CoreStore::open(fx.area.clone()).unwrap();
    let durio_protocol::app::StoreStartup::Ready {
        schema: durio_protocol::app::SchemaChange::Upgraded { from, to, .. },
        ..
    } = report
    else {
        panic!("expected Ready Upgraded startup report: {report:?}");
    };
    assert_eq!(from, 59);
    assert_eq!(to, SCHEMA_VERSION);
    assert_eq!(SCHEMA_VERSION, 60);
    assert_eq!(fk_violations(&fx.area.core_db()), 0);

    // 旧 Run 数据 100% 保真。
    let detail = reopened.run_detail("r-v59").unwrap().unwrap();
    assert_eq!(detail.run.input, "existing v59 run");
    assert!(detail.followups.is_empty());

    // 并发上限默认 2，允许 1–4，拒收 0 与 5（同时验证数据库 CHECK 约束）。
    assert_eq!(
        reopened.execution_settings().unwrap().max_concurrent_runs,
        2
    );
    for invalid in [0u8, 5u8] {
        assert!(reopened.set_max_concurrent_runs(invalid).is_err());
    }
    for valid in 1u8..=4u8 {
        assert_eq!(
            reopened
                .set_max_concurrent_runs(valid)
                .unwrap()
                .max_concurrent_runs,
            valid
        );
        assert_eq!(
            reopened.execution_settings().unwrap().max_concurrent_runs,
            valid
        );
    }
    let conn = rusqlite::Connection::open(fx.area.core_db()).unwrap();
    assert!(
        conn.execute(
            "UPDATE execution_settings SET max_concurrent_runs = 0 WHERE id = 1",
            []
        )
        .is_err()
    );
    assert!(
        conn.execute(
            "UPDATE execution_settings SET max_concurrent_runs = 5 WHERE id = 1",
            []
        )
        .is_err()
    );
}

/// 票 173 RED→GREEN：独立追加 Turn 必须同步覆盖历史 (`task_turns`)、内容清理（正文、附件 Blob、FTS5）
/// 与彻底清除（叶到根删除 `run_followup` 与独立追加 Turn，且绝不误删仍被活跃 `run_queue` 引用的 Turn）。
#[test]
fn followup_turns_are_cleaned_indexed_and_erased_consistently_without_deleting_active_queued_turns()
{
    let mut fx = fx();
    let init_prompt = fx.blobs.put(b"initial prompt", "text/plain").unwrap();
    let run = fx
        .store
        .accept_run_once(
            NewRun {
                run_id: "run-fu-1",
                workspace_id: &fx.workspace_id,
                input: "ALPHA_PRIMARY_TOKEN",
                binding: &binding("run-fu-1"),
            },
            &TurnInput {
                task: None,
                prompt: Some(&init_prompt),
                context: &[],
                gate_decision: None,
            },
            &CommandReceipt {
                scope: "startRun",
                key: "k-start-1",
                content_sha256: "h1",
            },
        )
        .unwrap();

    let fu_att = fx
        .blobs
        .put(b"FOLLOWUP_SECRET_ATTACHMENT", "text/plain")
        .unwrap();
    let fu_prompt = fx
        .blobs
        .put(b"followup composed prompt", "text/plain")
        .unwrap();
    let fu = fx
        .store
        .record_followup_once(
            NewFollowUp {
                followup_id: "fu-1",
                run_id: &run.id,
                input: "BETA_FOLLOWUP_TOKEN",
            },
            &TurnInput {
                task: None,
                prompt: Some(&fu_prompt),
                context: &[ContextRecord {
                    role: ContextRole::Attachment,
                    workspace_id: Some(fx.workspace_id.clone()),
                    path: Some("notes.md".into()),
                    lines: None,
                    version: None,
                    outcome: ContextOutcome::Sent {
                        snapshot: fu_att.clone(),
                        truncated: false,
                    },
                    trigger_path: None,
                }],
                gate_decision: None,
            },
            &CommandReceipt {
                scope: "followUp",
                key: "k-fu-1",
                content_sha256: "hf1",
            },
        )
        .unwrap();
    assert_eq!(fu.state, FollowUpState::Queued);
    assert!(fx.store.mark_followup_waiting_boundary(&fu.id).unwrap());
    assert!(fx.store.mark_followup_adopted(&fu.id, 7).unwrap());

    // 1. task_turns 必须包含主 Turn 与已采用追加 Turn（按序）。
    let turns = fx.store.task_turns(&run.task_id).unwrap();
    assert_eq!(
        turns.iter().map(|t| t.turn_id.as_str()).collect::<Vec<_>>(),
        vec![run.turn_id.as_str(), fu.turn_id.as_str()],
        "task_turns must include adopted follow-up turns in order"
    );

    // 2. 结束 Run 后执行内容清理：追加 Turn 正文、prompt_blob、附件快照与 FTS5 均须同事务清理。
    fx.store
        .finish_run(&run.id, &RunStatus::Completed, Some("reply"))
        .unwrap();
    let hit_before = fx
        .store
        .search_history(&HistorySearchQuery {
            query: "BETA_FOLLOWUP_TOKEN".into(),
            project_id: None,
            entity_kinds: Some(vec![HistoryEntityKind::TurnInput]),
            limit: Some(10),
        })
        .unwrap();
    assert_eq!(hit_before.hits.len(), 1);

    let empty = fx.blobs.put(b"", "application/octet-stream").unwrap();
    let cleaned = fx
        .store
        .clean_run_content(
            std::slice::from_ref(&run.id),
            &empty,
            1_700_000_000_000,
            Cleaning::Clean { whole: true },
            |_| Ok(()),
        )
        .unwrap();
    assert_eq!(cleaned.cleared, vec![run.id.clone()]);

    let detail_after_clean = fx.store.run_detail(&run.id).unwrap().unwrap();
    assert_eq!(
        detail_after_clean.followups[0].input, "",
        "follow-up turn input must be cleared by clean_run_content"
    );
    let hit_after = fx
        .store
        .search_history(&HistorySearchQuery {
            query: "BETA_FOLLOWUP_TOKEN".into(),
            project_id: None,
            entity_kinds: Some(vec![HistoryEntityKind::TurnInput]),
            limit: Some(10),
        })
        .unwrap();
    assert!(
        hit_after.hits.is_empty(),
        "follow-up turnInput must be removed from FTS5 on content cleanup"
    );
    fx.store.verify_fts_integrity_for_test().unwrap();

    // 3. 在同一 Task 上挂一条活跃排队项（引用新 Turn），然后彻底清除 run-fu-1：
    //    必须叶到根删掉 run_followup 与 run-fu-1 的两个 Turn，但保留 Task 与活跃 run_queue 及其 Turn！
    let q_prompt = fx.blobs.put(b"queued prompt", "text/plain").unwrap();
    let queued = fx
        .store
        .enqueue_run_once(
            NewQueuedRun {
                queue_id: "q-keep-turn",
                workspace_id: &fx.workspace_id,
                input: "QUEUED_FOLLOWON_INPUT",
                wait_reason: "并发上限",
            },
            &TurnInput {
                task: Some(crate::store::Continuation {
                    task_id: &run.task_id,
                    last_turn: &fu.turn_id,
                }),
                prompt: Some(&q_prompt),
                context: &[],
                gate_decision: None,
            },
            &CommandReceipt {
                scope: "startRun",
                key: "k-q-1",
                content_sha256: "hq1",
            },
        )
        .unwrap();
    assert_eq!(queued.state, QueueItemState::Queued);

    let erased = fx
        .store
        .erase_runs(
            std::slice::from_ref(&run.id),
            &HashMap::new(),
            1_700_000_001_000,
            Erasing::Erase { whole: true },
            |_| Ok(()),
        )
        .unwrap();
    assert_eq!(erased.done.erased, vec![run.id.clone()]);
    assert_eq!(fk_violations(&fx.area.core_db()), 0);
    assert!(fx.store.run_detail(&run.id).unwrap().is_none());
    assert!(fx.store.followup_view(&fu.id).unwrap().is_none());
    // 活跃排队项及其引用的 Turn 必须完好保留！
    let surviving_q = fx.store.queue_item(&queued.id).unwrap().unwrap();
    assert_eq!(surviving_q.state, QueueItemState::Queued);
    assert_eq!(surviving_q.input, "QUEUED_FOLLOWON_INPUT");
}

/// 项目彻底清除：
/// - 存在活跃 `run_queue` 项时以 Q6 `QueuedRun` 阻止清除；
/// - 取消队列后可成功清除（叶到根删除 `run_followup` 与 `run_queue` 且零外键违规）；
/// - `execution_settings`（如 `max_concurrent_runs = 4`）为应用级全局设置，绝不受项目清除影响；
/// - 账本重放（`ledger::replay`）对含多条追问的 Run 快照同样彻底清零追问正文与 FTS5。
#[test]
fn project_erasure_blocks_on_active_queue_preserves_execution_settings_and_ledger_replays_followups()
 {
    use crate::ledger::{Entry, Ledger, replay};
    use crate::store::{EraseProjectStored, ProjectErasing};
    use durio_protocol::app::ExecutionBlockerKind;

    let mut fx = fx();
    fx.store.set_max_concurrent_runs(4).unwrap();
    let project_id = fx.store.current_project().unwrap().unwrap().project.id;

    let run = fx
        .store
        .accept_run(NewRun {
            run_id: "run-replay-1",
            workspace_id: &fx.workspace_id,
            input: "REPLAY_INIT_TOKEN",
            binding: &binding("run-replay-1"),
        })
        .unwrap();
    let fu_prompt = fx
        .blobs
        .put(b"followup replay prompt", "text/plain")
        .unwrap();
    let fu = fx
        .store
        .record_followup_once(
            NewFollowUp {
                followup_id: "fu-replay-1",
                run_id: &run.id,
                input: "REPLAY_FOLLOWUP_UNIQUE_TOKEN",
            },
            &TurnInput {
                task: None,
                prompt: Some(&fu_prompt),
                context: &[],
                gate_decision: None,
            },
            &CommandReceipt {
                scope: "followUp",
                key: "k-replay-fu",
                content_sha256: "h-replay-fu",
            },
        )
        .unwrap();
    assert!(fx.store.mark_followup_adopted(&fu.id, 3).unwrap());
    fx.store
        .finish_run(&run.id, &RunStatus::Completed, Some("done"))
        .unwrap();

    // 挂一条活跃排队项 -> 项目清除必须命中 Q6 QueuedRun 阻断。
    let q_prompt = fx.blobs.put(b"q", "text/plain").unwrap();
    let queued = fx
        .store
        .enqueue_run_once(
            NewQueuedRun {
                queue_id: "q-block-erase",
                workspace_id: &fx.workspace_id,
                input: "BLOCKER_QUEUED_RUN",
                wait_reason: "并发上限",
            },
            &TurnInput {
                task: None,
                prompt: Some(&q_prompt),
                context: &[],
                gate_decision: None,
            },
            &CommandReceipt {
                scope: "startRun",
                key: "k-block-q",
                content_sha256: "h-block-q",
            },
        )
        .unwrap();
    let blocked = fx
        .store
        .erase_project(
            &project_id,
            1_700_000_002_000,
            ProjectErasing::Erase,
            || Ok(()),
        )
        .unwrap();
    let EraseProjectStored::ActiveExecutions(blockers) = blocked else {
        panic!("active run_queue item must block project erasure: {blocked:?}");
    };
    assert!(
        blockers
            .iter()
            .any(|b| b.kind == ExecutionBlockerKind::QueuedRun && b.id == queued.id),
        "expected QueuedRun blocker: {blockers:?}"
    );

    // 取消队列前先保存一份核心库快照，用于验证 ledger::replay 对含追问 Run 的重放效果。
    fx.store
        .cancel_queued_run(&queued.id, "user cancel")
        .unwrap();
    let snap_dir = tempfile::tempdir().unwrap();
    let snap_area = Arc::new(AppDataArea::acquire(snap_dir.path()).unwrap());
    let snap_blobs = BlobStore::new(snap_area.clone());
    // 复制核心库文件并 checkpoint，模拟清理前快照。
    fx.store
        .conn
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
        .unwrap();
    std::fs::copy(fx.area.core_db(), snap_area.core_db()).unwrap();

    // 正式清理 + 项目彻底清除。
    let ledger = Ledger::new(&snap_area);
    ledger
        .append(&Entry::ContentCleanup {
            at: 1_700_000_003_000,
            run_ids: vec![run.id.clone()],
        })
        .unwrap();
    let erased = fx
        .store
        .erase_project(
            &project_id,
            1_700_000_004_000,
            ProjectErasing::Erase,
            || Ok(()),
        )
        .unwrap();
    assert!(matches!(erased, EraseProjectStored::Erased { .. }));
    assert_eq!(fk_violations(&fx.area.core_db()), 0);
    // 应用级执行设置（max_concurrent_runs = 4）必须原样保留，不受项目清除影响！
    assert_eq!(
        fx.store.execution_settings().unwrap().max_concurrent_runs,
        4,
        "execution_settings must survive project erasure"
    );

    // 在快照副本上执行 ledger::replay：追问正文与 FTS5 命中必须彻底消失且外键完整。
    let (mut restored, _) = CoreStore::open(snap_area.clone()).unwrap();
    let replayed = replay(&ledger, &mut restored, &snap_blobs).unwrap();
    assert_eq!(replayed, 1);
    let detail = restored.run_detail(&run.id).unwrap().unwrap();
    assert_eq!(detail.followups[0].input, "");
    let hits = restored
        .search_history(&HistorySearchQuery {
            query: "REPLAY_FOLLOWUP_UNIQUE_TOKEN".into(),
            project_id: None,
            entity_kinds: None,
            limit: Some(10),
        })
        .unwrap();
    assert!(hits.hits.is_empty());
    restored.verify_fts_integrity_for_test().unwrap();
    assert_eq!(fk_violations(&snap_area.core_db()), 0);
}

/// 票 173（B12）：当 `run_queue` 存在可空 `turn_id IS NULL` 的活跃行时，
/// 追踪内容清理与追踪彻底清除绝不因 SQL `NOT IN` 三值逻辑静默跳过所有 Turn 清理／清除。
#[test]
fn nullable_run_queue_turn_id_never_blocks_cleanup_or_erasure() {
    let mut fx = fx();
    let project_id = fx.store.current_project().unwrap().unwrap().project.id;
    let ws_root = fx
        .store
        .workspace_root(&fx.workspace_id)
        .unwrap()
        .unwrap()
        .0;

    let r1 = fx
        .store
        .accept_run(NewRun {
            run_id: "run-null-q-clean",
            workspace_id: &fx.workspace_id,
            input: "NULL_QUEUE_CLEAN_INPUT",
            binding: &binding("run-null-q-clean"),
        })
        .unwrap();
    fx.store
        .finish_run(&r1.id, &RunStatus::Completed, Some("reply-1"))
        .unwrap();

    let r2 = fx
        .store
        .accept_run(NewRun {
            run_id: "run-null-q-erase",
            workspace_id: &fx.workspace_id,
            input: "NULL_QUEUE_ERASE_INPUT",
            binding: &binding("run-null-q-erase"),
        })
        .unwrap();
    fx.store
        .finish_run(&r2.id, &RunStatus::Completed, Some("reply-2"))
        .unwrap();

    // 插入一条 `turn_id IS NULL` 的活跃 `run_queue` 行（v60 DDL 允许 turn_id 为 NULL）。
    fx.store
        .conn
        .execute(
            "INSERT INTO run_queue (id, idempotency_key, project_id, workspace_id, workspace_root, turn_id, position, state, created_at, updated_at)
             VALUES ('q-null-turn', 'k-null-turn', ?1, ?2, ?3, NULL, 1, 'queued', 1, 1)",
            rusqlite::params![project_id, fx.workspace_id, ws_root],
        )
        .unwrap();

    let empty = fx.blobs.put(b"", "text/plain").unwrap();
    let cleaned = fx
        .store
        .clean_run_content(
            std::slice::from_ref(&r1.id),
            &empty,
            1_700_000_010_000,
            crate::store::Cleaning::Clean { whole: true },
            |_| Ok(()),
        )
        .unwrap();
    assert_eq!(cleaned.cleared, vec![r1.id.clone()]);
    assert_eq!(
        fx.store.run_detail(&r1.id).unwrap().unwrap().run.input,
        "",
        "NOT EXISTS must clean turn.input even when run_queue has a NULL turn_id row"
    );

    let erased = fx
        .store
        .erase_runs(
            std::slice::from_ref(&r2.id),
            &std::collections::HashMap::new(),
            1_700_000_011_000,
            crate::store::Erasing::Erase { whole: true },
            |_| Ok(()),
        )
        .unwrap();
    assert_eq!(erased.done.erased, vec![r2.id.clone()]);
    assert!(
        fx.store.run_detail(&r2.id).unwrap().is_none(),
        "erasure must succeed cleanly when run_queue has a NULL turn_id row"
    );
    assert_eq!(fk_violations(&fx.area.core_db()), 0);
}
