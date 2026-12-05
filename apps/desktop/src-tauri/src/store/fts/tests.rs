//! 票 153 接缝 ① 测试：
//! - Schema v54 → v55 原子迁移回填（6 类实体全覆盖、严格排除已做内容清理的 Run、绝不回填原始 Blob、
//!   `PRAGMA integrity_check` 与 FTS5 `integrity-check` 双通过）；
//! - 实时写入同事务同步（`open_workspace`、`rename_project`、`accept_run`、`finish_run`、`fail_unfinished_runs`、
//!   `record_check`、`record_confirmation`、`record_gap_acceptance`），修改项目名零幽灵词项；
//! - 中英文 ≥ 3 字 FTS5 `trigram` 检索、特殊字符与 FTS 操作符安全转义绝不报错、1–2 字短词受控 `LIKE` 回退
//!   （通配符转义与 50 条上限）、UTF-16 高亮偏移（含中文与 Emoji 代理对）、只读 WAL 独立连接无锁查询；
//! - 64 KiB UTF-8 字符边界安全截断；
//! - 内容清理、追踪彻底清除、项目彻底清除与 `snapshot_restore` + `ledger::replay()` 后 FTS5 与短词回退均为 0 命中，
//!   且 `rows_holding_for_test` 零残余；
//! - 原始请求／响应／工具输出／附件快照 Blob 绝不进入 `fts_document`/`fts_index`。

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use durio_protocol::app::{
    AttemptState, CopyChoice, HistoryEntityKind, HistorySearchMode, HistorySearchQuery,
    ProviderBinding, RunStatus, RunSummary,
};
use durio_protocol::verification::{
    CheckEnvironment, CheckKind, CheckOutcome, CheckResult, Conclusion, GapAcceptance,
    InputManifest, LocatedProblem, Necessity, PlanItem,
};
use rusqlite::{Connection, OpenFlags};

use super::*;
use crate::blob_store::BlobStore;
use crate::data_area::AppDataArea;
use crate::file_watch::FileWatch;
use crate::ledger::{Entry, Ledger, replay};
use crate::project_erasure::ProjectErasure;
use crate::store::{
    AttemptEnd, Cleaning, CoreStore, Erasing, MIGRATIONS, NewCheck, NewRun, NewToolCall,
    SCHEMA_VERSION, ToolCallEnd, ToolEnd, TurnInput,
};
use crate::workspace::ProtectedDirs;

fn binding(run_id: &str) -> ProviderBinding {
    ProviderBinding {
        agent_provider: "pi-sdk".into(),
        sdk_package: "@earendil-works/pi-coding-agent".into(),
        sdk_version: "1.4.0".into(),
        adapter_version: "0.1.0".into(),
        service_id: None,
        model_service: "synthetic-service".into(),
        model_id: "synthetic-model".into(),
        protocol: "openai-responses".into(),
        upstream_base_url: "http://127.0.0.1:1/v1".into(),
        relay_endpoint: format!("http://127.0.0.1:2/runs/{run_id}/v1"),
        credential_source: None,
        model_source: None,
        parameters: None,
    }
}

fn check_plan_item(key: &str) -> PlanItem {
    PlanItem {
        key: key.to_owned(),
        kind: CheckKind::Test,
        command: Some("pnpm test".into()),
        necessity: Necessity::Required,
        reason: "required check".into(),
        sources: vec![],
        adjustment: None,
    }
}

fn query_text(text: &str) -> HistorySearchQuery {
    HistorySearchQuery {
        query: text.to_owned(),
        project_id: None,
        entity_kinds: None,
        limit: None,
    }
}

fn assert_integrity(store: &CoreStore) {
    let check: Vec<String> = store
        .conn
        .prepare("PRAGMA integrity_check")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(check, vec!["ok".to_owned()], "SQLite integrity_check");
    store
        .verify_fts_integrity_for_test()
        .expect("FTS5 integrity-check must pass with zero ghost entries");
}

fn slice_utf16(text: &str, start: u32, end: u32) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    String::from_utf16(&units[start as usize..end as usize]).unwrap()
}

fn seed_tool_call_and_check(
    store: &mut CoreStore,
    blobs: &BlobStore,
    run: &RunSummary,
    call_key: &str,
    result: &CheckResult,
) -> String {
    let req_blob = blobs.put(b"{\"req\":true}", "application/json").unwrap();
    let resp_blob = blobs.put(b"{\"resp\":true}", "application/json").unwrap();
    let out_blob = blobs.put(b"raw tool stdout", "text/plain").unwrap();
    let inputs_blob = blobs.put(b"{}", "application/json").unwrap();
    let attempt = store
        .begin_attempt(&run.id, "POST", "/responses", &req_blob, &[])
        .unwrap();
    store
        .finish_attempt(
            &attempt.attempt_id,
            &AttemptEnd {
                state: AttemptState::Completed,
                http_status: Some(200),
                usage: &Default::default(),
                error: None,
                response: Some(&resp_blob),
                proposed_calls: &[call_key.to_owned()],
            },
        )
        .unwrap();
    let call_id = store
        .register_tool_call(&NewToolCall {
            run_id: &run.id,
            provider_call_id: &format!("prov-{call_key}"),
            model_call_id: call_key,
            tool: "bash",
            command: "pnpm test",
            workspace_root: &run.workspace_root,
            executor: "executionSupervisor",
            proposed_by: &attempt.model_request_id,
        })
        .unwrap();
    store
        .finish_tool_call(
            &call_id,
            &ToolCallEnd {
                git_effects: None,
                state: &ToolEnd::Exited {
                    exit_code: 1,
                    signal: None,
                },
                output: Some(&out_blob),
                stop_requested: false,
                host_stop: None,
                process: None,
            },
        )
        .unwrap();
    let plan = store
        .save_discovered_plan(
            &run.task_id,
            &run.turn_id,
            &[check_plan_item("script:test")],
        )
        .unwrap();
    store
        .record_check(&NewCheck {
            tool_call_id: &call_id,
            plan_id: &plan.plan_id,
            item_key: "script:test",
            necessity: Necessity::Required,
            cwd: &run.workspace_root,
            environment: &CheckEnvironment {
                variables: vec![],
                tools: vec![],
            },
            inputs_blob: &inputs_blob,
            inputs: &InputManifest {
                blob_id: inputs_blob.id().to_owned(),
                files: 1,
                unreadable: vec![],
            },
            unsaved: &[],
            started_at: 100,
            ended_at: 200,
            result,
        })
        .unwrap();
    plan.plan_id
}

#[test]
fn fts5_trigram_syncs_all_six_entities_updates_without_ghosts_and_reads_via_wal() {
    let data = tempfile::tempdir().unwrap();
    let dir_a1 = tempfile::tempdir().unwrap();
    let dir_a2 = tempfile::tempdir().unwrap();
    let dir_b = tempfile::tempdir().unwrap();
    let root_a1 = dir_a1.path().canonicalize().unwrap();
    let root_a2 = dir_a2.path().canonicalize().unwrap();
    let root_b = dir_b.path().canonicalize().unwrap();

    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let mut store = CoreStore::open(area.clone()).unwrap().0;
    let blobs = BlobStore::new(area.clone());

    let ws_a1 = store.register_workspace(root_a1.to_str().unwrap()).unwrap();
    let project_a = ws_a1.project_id.clone();
    let home = data.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let protected = ProtectedDirs::new(&home, area.root());
    let ws_a2_root = crate::workspace::check(&root_a2, &protected).unwrap();
    let ws_a2 = match store
        .add_workspace_to_project(&project_a, &ws_a2_root)
        .unwrap()
    {
        crate::store::AddWorkspaceStored::Added { workspace, .. } => workspace,
        other => panic!("expected added workspace: {other:?}"),
    };
    let ws_b = store.register_workspace(root_b.to_str().unwrap()).unwrap();
    let project_b = ws_b.project_id.clone();

    // 项目重命名触发 ON CONFLICT DO UPDATE：旧标题零命中，新标题命中且无幽灵索引。
    store.rename_project(&project_a, "旧标题Alpha").unwrap();
    assert_eq!(
        store
            .search_history(&query_text("旧标题Alpha"))
            .unwrap()
            .hits
            .len(),
        1
    );
    store
        .rename_project(&project_a, "核心存储工作台 🚀 Phoenix")
        .unwrap();
    assert!(
        store
            .search_history(&query_text("旧标题Alpha"))
            .unwrap()
            .hits
            .is_empty(),
        "renamed project title must leave zero ghost FTS hits"
    );
    let title_res = store.search_history(&query_text("Phoenix")).unwrap();
    assert_eq!(title_res.mode, HistorySearchMode::Fts5Trigram);
    assert_eq!(title_res.hits.len(), 1);
    assert_eq!(
        title_res.hits[0].entity_kind,
        HistoryEntityKind::ProjectTitle
    );
    assert_eq!(title_res.hits[0].project_id, project_a);
    assert_eq!(title_res.hits[0].matches.len(), 1);
    // 验证含 4 字节 Emoji 代理对的 UTF-16 高亮偏移精确对齐 JS String.prototype.slice。
    let m = title_res.hits[0].matches[0];
    assert_eq!(
        slice_utf16(&title_res.hits[0].snippet, m.start, m.end),
        "Phoenix"
    );

    // 写入 Turn 输入、Run 输出、Verification 检查／人工确认／带缺口结束。
    let run_a = store
        .accept_run(NewRun {
            run_id: "run-a",
            workspace_id: &ws_a2.id,
            input: "实现核心库全文检索触发器同步",
            binding: &binding("run-a"),
        })
        .unwrap();
    store
        .finish_run(
            "run-a",
            &RunStatus::Completed,
            Some("已完成 FTS5 trigram 引擎与事务清理联动"),
        )
        .unwrap();

    // 验证 fail_unfinished_runs 也能把已有非空 output 的未结束 Run 同步入 FTS。
    store
        .accept_run(NewRun {
            run_id: "run-partial",
            workspace_id: &ws_a1.id,
            input: "半途中断任务输入",
            binding: &binding("run-partial"),
        })
        .unwrap();
    store
        .conn
        .execute(
            "UPDATE run SET output = '网关断开前保留的PartialOutputText' WHERE id = 'run-partial'",
            [],
        )
        .unwrap();
    store
        .fail_unfinished_runs(durio_protocol::app::RunFailureStage::Gateway, "lost")
        .unwrap();
    assert_eq!(
        store
            .search_history(&query_text("PartialOutputText"))
            .unwrap()
            .hits
            .len(),
        1
    );

    let plan_id = seed_tool_call_and_check(
        &mut store,
        &blobs,
        &run_a,
        "call-fts-1",
        &CheckResult {
            outcome: CheckOutcome::AssertionFailed {
                detail: "断言失败：ExpectedZeroGhostEntries".into(),
            },
            conclusion: Conclusion::Failed,
            changed_during: vec![],
            created_during: vec![],
            problems: vec![LocatedProblem {
                path: "src/search.ts".into(),
                line: 42,
                column: Some(5),
                message: "UnhandledTokenMismatch".into(),
            }],
        },
    );
    let confirm_blob = blobs.put(b"{}", "application/json").unwrap();
    store
        .record_confirmation(
            &run_a.task_id,
            &plan_id,
            &check_plan_item("requirement"),
            "人工核验通过：中文子串匹配符合预期",
            &confirm_blob,
        )
        .unwrap();
    store
        .record_gap_acceptance(
            &plan_id,
            &GapAcceptance {
                task_id: run_a.task_id.clone(),
                plan_version: 1,
                reason: "仅缺边缘压测，先行验收交付 GapReasonSentinel".into(),
                conclusion: Conclusion::Unverified,
                gaps: vec![],
                accepted_at: 300,
            },
        )
        .unwrap();

    // Project B 写入并归档，测试跨项目过滤与归档标志。
    store.rename_project(&project_b, "归档对照组项目").unwrap();
    store
        .accept_run(NewRun {
            run_id: "run-b",
            workspace_id: &ws_b.id,
            input: "对照组实现核心库全文检索",
            binding: &binding("run-b"),
        })
        .unwrap();
    store
        .finish_run("run-b", &RunStatus::Completed, Some("对照组完成回复"))
        .unwrap();
    store.archive_project(&project_b, true).unwrap();

    // 软移除 ws_a2：历史命中仍可查且准确标注 workspace_removed = true。
    store.remove_workspace(&ws_a2.id, |_| None).unwrap();

    // 6 类实体逐一命中核验。
    let cases = [
        ("核心存储工作台", HistoryEntityKind::ProjectTitle),
        ("全文检索触发器", HistoryEntityKind::TurnInput),
        ("trigram 引擎", HistoryEntityKind::RunOutput),
        (
            "ExpectedZeroGhostEntries",
            HistoryEntityKind::VerificationCheck,
        ),
        (
            "UnhandledTokenMismatch",
            HistoryEntityKind::VerificationCheck,
        ),
        ("中文子串匹配", HistoryEntityKind::VerificationConfirmation),
        ("GapReasonSentinel", HistoryEntityKind::VerificationGap),
    ];
    for (needle, expected_kind) in cases {
        let res = store.search_history(&query_text(needle)).unwrap();
        assert_eq!(res.mode, HistorySearchMode::Fts5Trigram, "needle={needle}");
        assert!(
            res.hits.iter().any(|h| h.entity_kind == expected_kind),
            "needle={needle} expected {expected_kind:?}, got {:?}",
            res.hits
        );
    }

    // 核验 workspace_removed 与 project_archived 来源元数据，以及 project_id + entity_kinds 过滤。
    let removed_hit = store
        .search_history(&HistorySearchQuery {
            query: "trigram 引擎".into(),
            project_id: Some(project_a.clone()),
            entity_kinds: Some(vec![HistoryEntityKind::RunOutput]),
            limit: None,
        })
        .unwrap();
    assert_eq!(removed_hit.hits.len(), 1);
    assert!(removed_hit.hits[0].workspace_removed);
    assert_eq!(removed_hit.hits[0].run_id.as_deref(), Some("run-a"));

    // 跨项目搜索可见归档项目并标明 project_archived = true；限定 project_a 时排除 project_b。
    let all_turn = store.search_history(&query_text("核心库全文检索")).unwrap();
    assert_eq!(all_turn.hits.len(), 2);
    let archived_hit = all_turn
        .hits
        .iter()
        .find(|h| h.project_id == project_b)
        .expect("archived project hit");
    assert!(archived_hit.project_archived);

    let scoped = store
        .search_history(&HistorySearchQuery {
            query: "核心库全文检索".into(),
            project_id: Some(project_a.clone()),
            entity_kinds: None,
            limit: None,
        })
        .unwrap();
    assert_eq!(scoped.hits.len(), 1);
    assert_eq!(scoped.hits[0].project_id, project_a);

    // 经独立只读 WAL 连接执行 `search_history_at`，结果与主连接一致且绝不写 WAL。
    let ro_result = search_history_at(&area.core_db(), &query_text("trigram 引擎")).unwrap();
    assert_eq!(ro_result, removed_hit);
    assert_integrity(&store);
}

#[test]
fn special_characters_fts_operators_and_short_query_fallback_never_fail_and_honor_limits() {
    let data = tempfile::tempdir().unwrap();
    let project_dir = tempfile::tempdir().unwrap();
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let mut store = CoreStore::open(area).unwrap().0;
    let ws = store
        .register_workspace(project_dir.path().to_str().unwrap())
        .unwrap();

    store
        .accept_run(NewRun {
            run_id: "special-run",
            workspace_id: &ws.id,
            input: r#"say "hello" OR die * : - NEAR/5 100%_raw\path 配置数据库索引"#,
            binding: &binding("special-run"),
        })
        .unwrap();
    store
        .finish_run(
            "special-run",
            &RunStatus::Completed,
            Some("普通文本不含百分号"),
        )
        .unwrap();

    // 空查询／纯空白返回空命中且不报错。
    for blank in ["", "   ", "\t\n  "] {
        let res = store.search_history(&query_text(blank)).unwrap();
        assert!(res.hits.is_empty());
        assert_eq!(res.mode, HistorySearchMode::Fts5Trigram);
        assert!(!res.truncated);
    }

    // 各类 FTS5 操作符、引号、标点、SQL 注入字面量、NUL 字符均绝不报错。
    let tricky_queries = [
        (r#""hello""#, true),
        ("OR die", true),
        ("NEAR/5", true),
        ("100%_raw", true),
        (r#"""""#, false),
        ("foo OR bar AND NOT baz*", false),
        ("NOT * ^ : - + ( )", false),
        ("body:match", false),
        ("-- comment; DROP TABLE fts_document;", false),
        ("a\0bc", false),
    ];
    for (needle, should_hit) in tricky_queries {
        let res = store.search_history(&query_text(needle)).unwrap();
        assert_eq!(res.mode, HistorySearchMode::Fts5Trigram, "needle={needle}");
        assert_eq!(
            !res.hits.is_empty(),
            should_hit,
            "needle={needle}, hits={:?}",
            res.hits
        );
    }

    // 1–2 字短词回退（D1）：中文 2 字命中，且 LIKE 通配符 `%`、`_`、`\` 按字面转义。
    let zh_two = store.search_history(&query_text("配置")).unwrap();
    assert_eq!(zh_two.mode, HistorySearchMode::ShortQueryFallback);
    assert_eq!(zh_two.hits.len(), 1);
    assert_eq!(zh_two.hits[0].entity_kind, HistoryEntityKind::TurnInput);

    let pct = store.search_history(&query_text("%")).unwrap();
    assert_eq!(pct.mode, HistorySearchMode::ShortQueryFallback);
    assert_eq!(
        pct.hits.len(),
        1,
        "literal % must NOT act as LIKE wildcard matching every document"
    );
    let underscore = store.search_history(&query_text("_")).unwrap();
    assert_eq!(underscore.mode, HistorySearchMode::ShortQueryFallback);
    assert_eq!(
        underscore.hits.len(),
        1,
        "literal _ must NOT act as LIKE wildcard matching every document"
    );
    let backslash = store.search_history(&query_text(r"\p")).unwrap();
    assert_eq!(backslash.mode, HistorySearchMode::ShortQueryFallback);
    assert_eq!(backslash.hits.len(), 1);

    // 1–2 字短词回退硬上限 ≤ 50 条（即使调用方传 limit: 100）。
    for idx in 0..55 {
        let id = format!("bulk-{idx}");
        store
            .accept_run(NewRun {
                run_id: &id,
                workspace_id: &ws.id,
                input: &format!("短词上限测试 #{idx}"),
                binding: &binding(&id),
            })
            .unwrap();
    }
    let capped = store
        .search_history(&HistorySearchQuery {
            query: "短词".into(),
            project_id: None,
            entity_kinds: None,
            limit: Some(100),
        })
        .unwrap();
    assert_eq!(capped.mode, HistorySearchMode::ShortQueryFallback);
    assert_eq!(capped.hits.len(), 50);
    assert!(capped.truncated);
    assert_integrity(&store);
}

#[test]
fn bodies_over_64_kib_truncate_safely_on_utf8_boundaries() {
    // 3 字节中文字符：25_000 * 3 = 75_000 bytes > 64 KiB。
    let zh_long = "汉".repeat(25_000);
    let zh_cut = truncate_fts_body(&zh_long);
    assert!(zh_cut.len() <= MAX_FTS_BODY_BYTES);
    assert_eq!(zh_cut.len(), (MAX_FTS_BODY_BYTES / 3) * 3);

    // 4 字节 Emoji 字符：20_000 * 4 = 80_000 bytes > 64 KiB。
    let emoji_long = "🚀".repeat(20_000);
    let emoji_cut = truncate_fts_body(&emoji_long);
    assert_eq!(emoji_cut.len(), MAX_FTS_BODY_BYTES);

    let data = tempfile::tempdir().unwrap();
    let project_dir = tempfile::tempdir().unwrap();
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let mut store = CoreStore::open(area).unwrap().0;
    let ws = store
        .register_workspace(project_dir.path().to_str().unwrap())
        .unwrap();

    let long_input = format!(
        "PREFIX_MARKER_{}_TAIL_MARKER_NEVER_INDEXED",
        "中".repeat(25_000)
    );
    store
        .accept_run(NewRun {
            run_id: "long-run",
            workspace_id: &ws.id,
            input: &long_input,
            binding: &binding("long-run"),
        })
        .unwrap();
    let stored_len: usize = store
        .conn
        .query_row(
            "SELECT length(CAST(body AS BLOB)) FROM fts_document WHERE entity_kind = 'turnInput'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(
        stored_len <= MAX_FTS_BODY_BYTES,
        "stored bytes={stored_len}"
    );
    assert_eq!(
        store
            .search_history(&query_text("PREFIX_MARKER"))
            .unwrap()
            .hits
            .len(),
        1
    );
    assert!(
        store
            .search_history(&query_text("TAIL_MARKER_NEVER_INDEXED"))
            .unwrap()
            .hits
            .is_empty(),
        "content beyond 64 KiB must be truncated out of FTS"
    );
    assert_integrity(&store);
}

#[test]
fn migration_v54_to_v55_backfills_uncleaned_entities_and_excludes_precleaned_runs_and_blobs() {
    let data = tempfile::tempdir().unwrap();
    const {
        assert!(SCHEMA_VERSION >= 55, "ticket #153 owns schema v55");
    }
    {
        let mut conn = Connection::open(data.path().join("core.db")).unwrap();
        let tx = conn.transaction().unwrap();
        for sql in &MIGRATIONS[..54] {
            tx.execute_batch(sql).unwrap();
        }
        tx.pragma_update(None, "user_version", 54).unwrap();
        tx.execute_batch(
            "INSERT INTO project (id, created_at, name, last_opened_at) VALUES ('p1', 10, '历史项目MigratedName', 10);
             INSERT INTO workspace (id, project_id, root_path, registered_at) VALUES ('w1', 'p1', '/tmp/migrated-ws', 10);
             UPDATE project SET active_workspace_id = 'w1' WHERE id = 'p1';
             INSERT INTO session VALUES ('s1', 'p1', 10);
             INSERT INTO task VALUES ('t1', 'p1', 'w1', 's1', 10);
             INSERT INTO agent_instance VALUES ('a1', 't1', 'pi-sdk', 10);
             INSERT INTO blob VALUES ('blob-raw-1', 64, 'application/json', 10);
             INSERT INTO turn (id, session_id, input, accepted_at, prompt_blob) VALUES
                 ('u-keep', 's1', '未清理用户输入 KeepTurnInput', 20, 'blob-raw-1'),
                 ('u-clean', 's1', '已清理残留不应回填 CleanedTurnLeak', 21, 'blob-raw-1');
             INSERT INTO run (id, task_id, turn_id, agent_instance_id, project_id, workspace_id, workspace_root,
                 agent_provider, sdk_package, sdk_version, adapter_version, model_service, model_id, protocol,
                 upstream_base_url, relay_endpoint, status, output, accepted_at, ended_at, content_cleared_at)
             VALUES
                 ('r-keep', 't1', 'u-keep', 'a1', 'p1', 'w1', '/tmp/migrated-ws', 'pi-sdk', 'pkg', '1.4.0',
                  '0.1.0', 'svc', 'm', 'openai-responses', 'http://x', 'http://y/1', 'completed',
                  '未清理模型回复 KeepRunOutput', 20, 30, NULL),
                 ('r-clean', 't1', 'u-clean', 'a1', 'p1', 'w1', '/tmp/migrated-ws', 'pi-sdk', 'pkg', '1.4.0',
                  '0.1.0', 'svc', 'm', 'openai-responses', 'http://x', 'http://y/2', 'completed',
                  '已清理回复不应回填 CleanedRunLeak', 21, 31, 999);
             INSERT INTO model_request VALUES ('mr-keep', 'r-keep', 1, 'agent', 20), ('mr-clean', 'r-clean', 1, 'agent', 21);
             INSERT INTO tool_call_proposal VALUES ('r-keep', 'ck-1', 'mr-keep'), ('r-clean', 'ck-2', 'mr-clean');
             INSERT INTO tool_call (id, run_id, seq, provider_call_id, model_call_id, tool, command, workspace_root,
                 executor, proposed_by, state, exit_code, output_blob, requested_at, ended_at)
             VALUES
                 ('tc-keep', 'r-keep', 1, 'p-1', 'ck-1', 'bash', 'pnpm test', '/tmp/migrated-ws',
                  'executionSupervisor', 'mr-keep', 'exited', 1, 'blob-raw-1', 22, 25),
                 ('tc-clean', 'r-clean', 1, 'p-2', 'ck-2', 'bash', 'pnpm test', '/tmp/migrated-ws',
                  'executionSupervisor', 'mr-clean', 'exited', 1, 'blob-raw-1', 23, 26);
             INSERT INTO verification_plan (id, task_id, version, origin, turn_id, items, created_at)
             VALUES ('vp1', 't1', 1, 'discovered', 'u-keep', '[]', 20);
             INSERT INTO verification_check VALUES
                 ('tc-keep', 'vp1', 'script:test', 'required', '/tmp/migrated-ws', '{}', 'blob-raw-1', '{}', '[]', 22, 25,
                  '{\"outcome\":{\"kind\":\"assertionFailed\",\"detail\":\"KeepCheckDetail\"},\"conclusion\":\"failed\",\"changedDuring\":[],\"createdDuring\":[],\"problems\":[{\"path\":\"a.ts\",\"line\":1,\"column\":null,\"message\":\"KeepProblemMsg\"}]}'),
                 ('tc-clean', 'vp1', 'script:test', 'required', '/tmp/migrated-ws', '{}', 'blob-raw-1', '{}', '[]', 23, 26,
                  '{\"outcome\":{\"kind\":\"assertionFailed\",\"detail\":\"CleanedCheckLeak\"},\"conclusion\":\"failed\",\"changedDuring\":[],\"createdDuring\":[],\"problems\":[{\"path\":\"b.ts\",\"line\":2,\"column\":null,\"message\":\"CleanedProblemLeak\"}]}');
             INSERT INTO verification_confirmation VALUES
                 ('vc1', 't1', 'vp1', '{}', '人工确认历史记录 KeepConfirmNote', 'blob-raw-1', 40);
             INSERT INTO verification_gap_acceptance VALUES
                 ('vg1', 't1', 'vp1', '历史带缺口原因 KeepGapReason', 'unverified', '[]', 50);",
        )
        .unwrap();
        tx.commit().unwrap();
    }

    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let (store, startup) = CoreStore::open(area).unwrap();
    assert!(
        matches!(
            startup,
            durio_protocol::app::StoreStartup::Ready {
                schema: durio_protocol::app::SchemaChange::Upgraded {
                    from: 54,
                    to: SCHEMA_VERSION,
                    ..
                },
                ..
            }
        ),
        "expected v54->v55 upgrade: {startup:?}"
    );

    // 全部 6 类未清理历史实体均可检出。
    for needle in [
        "MigratedName",
        "KeepTurnInput",
        "KeepRunOutput",
        "KeepCheckDetail",
        "KeepProblemMsg",
        "KeepConfirmNote",
        "KeepGapReason",
    ] {
        let hits = store.search_history(&query_text(needle)).unwrap().hits;
        assert_eq!(
            hits.len(),
            1,
            "expected backfill hit for {needle}: {hits:?}"
        );
    }

    // 已做内容清理的 Run（即便残留非空文本）绝不被回填。
    for forbidden in [
        "CleanedTurnLeak",
        "CleanedRunLeak",
        "CleanedCheckLeak",
        "CleanedProblemLeak",
        "blob-raw-1",
    ] {
        let fts_hits = store.search_history(&query_text(forbidden)).unwrap().hits;
        assert!(
            fts_hits.is_empty(),
            "pre-cleaned/blob must not backfill: {forbidden}"
        );
        let short_hits = store
            .search_history(&query_text(&forbidden[..2]))
            .unwrap()
            .hits;
        assert!(
            !short_hits.iter().any(|h| h.snippet.contains(forbidden)),
            "short fallback must not see pre-cleaned: {forbidden}"
        );
    }

    assert_integrity(&store);
}

#[test]
fn cleanup_erasure_project_erasure_and_ledger_replay_leave_zero_fts_hits_and_zero_residuals() {
    let data = tempfile::tempdir().unwrap();
    let dir_a = tempfile::tempdir().unwrap();
    let dir_b = tempfile::tempdir().unwrap();
    let root_a = dir_a.path().canonicalize().unwrap();
    let root_b = dir_b.path().canonicalize().unwrap();

    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let store = Arc::new(Mutex::new(CoreStore::open(area.clone()).unwrap().0));
    let blobs = Arc::new(BlobStore::new(area.clone()));
    let files = Arc::new(FileWatch::new(Arc::new(|_| {})));
    let erasure_svc = ProjectErasure::new(store.clone(), blobs.clone(), area.clone(), files);
    let ledger = Ledger::new(&area);

    let (project_a, ws_a, project_b, ws_b, r1_task, r1_turn, r1_plan) = {
        let mut s = store.lock().unwrap();
        let ws_a = s.register_workspace(root_a.to_str().unwrap()).unwrap();
        let ws_b = s.register_workspace(root_b.to_str().unwrap()).unwrap();
        s.rename_project(&ws_a.project_id, "待清除Alpha项目")
            .unwrap();
        s.rename_project(&ws_b.project_id, "保留Control项目")
            .unwrap();

        // R1: 将被追踪内容清理（含独特 2 字短词「甲清」与长词）。
        let r1 = s
            .accept_run(NewRun {
                run_id: "r-clean",
                workspace_id: &ws_a.id,
                input: "甲清 AlphaCleanInput",
                binding: &binding("r-clean"),
            })
            .unwrap();
        s.finish_run(
            "r-clean",
            &RunStatus::Completed,
            Some("甲清 AlphaCleanReply"),
        )
        .unwrap();
        let r1_plan = seed_tool_call_and_check(
            &mut s,
            &blobs,
            &r1,
            "call-clean",
            &CheckResult {
                outcome: CheckOutcome::AssertionFailed {
                    detail: "甲清 AlphaCleanCheck".into(),
                },
                conclusion: Conclusion::Failed,
                changed_during: vec![],
                created_during: vec![],
                problems: vec![],
            },
        );

        // R2: 将被追踪彻底清除（含 Verification 确认与带缺口结束，独特短词「乙删」）。
        let r2 = s
            .accept_run(NewRun {
                run_id: "r-erase",
                workspace_id: &ws_a.id,
                input: "乙删 BetaEraseInput",
                binding: &binding("r-erase"),
            })
            .unwrap();
        s.finish_run(
            "r-erase",
            &RunStatus::Completed,
            Some("乙删 BetaEraseReply"),
        )
        .unwrap();
        let r2_plan = seed_tool_call_and_check(
            &mut s,
            &blobs,
            &r2,
            "call-erase",
            &CheckResult {
                outcome: CheckOutcome::Passed { counts: None },
                conclusion: Conclusion::Passed,
                changed_during: vec![],
                created_during: vec![],
                problems: vec![],
            },
        );
        let c_blob = blobs.put(b"{}", "application/json").unwrap();
        s.record_confirmation(
            &r2.task_id,
            &r2_plan,
            &check_plan_item("requirement"),
            "乙删 BetaEraseConfirm",
            &c_blob,
        )
        .unwrap();
        s.record_gap_acceptance(
            &r2_plan,
            &GapAcceptance {
                task_id: r2.task_id.clone(),
                plan_version: 1,
                reason: "乙删 BetaEraseGap".into(),
                conclusion: Conclusion::Failed,
                gaps: vec![],
                accepted_at: 400,
            },
        )
        .unwrap();

        // R3: 留在 Project A 中，待项目彻底清除（独特短词「丙灭」）。
        s.accept_run(NewRun {
            run_id: "r-proj-a",
            workspace_id: &ws_a.id,
            input: "丙灭 GammaProjectAInput",
            binding: &binding("r-proj-a"),
        })
        .unwrap();
        s.finish_run(
            "r-proj-a",
            &RunStatus::Completed,
            Some("丙灭 GammaProjectAReply"),
        )
        .unwrap();

        // Project B 对照组（独特短词「丁留」）。
        s.accept_run(NewRun {
            run_id: "r-proj-b",
            workspace_id: &ws_b.id,
            input: "丁留 DeltaControlInput",
            binding: &binding("r-proj-b"),
        })
        .unwrap();
        s.finish_run(
            "r-proj-b",
            &RunStatus::Completed,
            Some("丁留 DeltaControlReply"),
        )
        .unwrap();

        (
            ws_a.project_id.clone(),
            ws_a.id.clone(),
            ws_b.project_id.clone(),
            ws_b.id.clone(),
            r1.task_id,
            r1.turn_id,
            r1_plan,
        )
    };

    // 先保存一份清除前的核心库快照，供步骤 4 验证快照恢复 + 账本重放。
    let snap_name = format!("core-v{SCHEMA_VERSION}-{}.db", uuid::Uuid::now_v7());
    let snap_path = area.backups_dir().join(&snap_name);
    std::fs::create_dir_all(area.backups_dir()).unwrap();
    {
        let ro =
            Connection::open_with_flags(area.core_db(), OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        ro.execute("VACUUM INTO ?1", [snap_path.to_str().unwrap()])
            .unwrap();
    }

    // 1. 追踪内容清理 R1（同时记入账本）。
    {
        let empty = blobs.put(b"", "application/octet-stream").unwrap();
        let mut s = store.lock().unwrap();
        let cleaned = s
            .clean_run_content(
                &["r-clean".to_owned()],
                &empty,
                1000,
                Cleaning::Clean { whole: true },
                |done| {
                    ledger.append(&Entry::ContentCleanup {
                        at: 1000,
                        run_ids: done.cleared.clone(),
                    })
                },
            )
            .unwrap();
        assert_eq!(cleaned.cleared, vec!["r-clean"]);

        // 迟到的 record_check 在已清理 Run 上绝不写入 FTS。
        let late_req = blobs.put(b"{}", "application/json").unwrap();
        let late_resp = blobs.put(b"{}", "application/json").unwrap();
        let late_out = blobs.put(b"", "text/plain").unwrap();
        let late_inputs = blobs.put(b"{}", "application/json").unwrap();
        let attempt = s
            .begin_attempt("r-clean", "POST", "/responses", &late_req, &[])
            .unwrap();
        s.finish_attempt(
            &attempt.attempt_id,
            &AttemptEnd {
                state: AttemptState::Completed,
                http_status: Some(200),
                usage: &Default::default(),
                error: None,
                response: Some(&late_resp),
                proposed_calls: &["late-call".into()],
            },
        )
        .unwrap();
        let late_tc = s
            .register_tool_call(&NewToolCall {
                run_id: "r-clean",
                provider_call_id: "prov-late",
                model_call_id: "late-call",
                tool: "bash",
                command: "pnpm test",
                workspace_root: root_a.to_str().unwrap(),
                executor: "executionSupervisor",
                proposed_by: &attempt.model_request_id,
            })
            .unwrap();
        s.finish_tool_call(
            &late_tc,
            &ToolCallEnd {
                git_effects: None,
                state: &ToolEnd::Exited {
                    exit_code: 1,
                    signal: None,
                },
                output: Some(&late_out),
                stop_requested: false,
                host_stop: None,
                process: None,
            },
        )
        .unwrap();
        let _ = (&r1_task, &r1_turn);
        s.record_check(&NewCheck {
            tool_call_id: &late_tc,
            plan_id: &r1_plan,
            item_key: "script:test",
            necessity: Necessity::Required,
            cwd: root_a.to_str().unwrap(),
            environment: &CheckEnvironment {
                variables: vec![],
                tools: vec![],
            },
            inputs_blob: &late_inputs,
            inputs: &InputManifest {
                blob_id: late_inputs.id().to_owned(),
                files: 1,
                unreadable: vec![],
            },
            unsaved: &[],
            started_at: 1001,
            ended_at: 1002,
            result: &CheckResult {
                outcome: CheckOutcome::AssertionFailed {
                    detail: "LateCheckMustNeverIndex".into(),
                },
                conclusion: Conclusion::Failed,
                changed_during: vec![],
                created_during: vec![],
                problems: vec![],
            },
        })
        .unwrap();

        for needle in [
            "AlphaCleanInput",
            "AlphaCleanReply",
            "AlphaCleanCheck",
            "LateCheckMustNeverIndex",
            "甲清",
        ] {
            assert!(
                s.search_history(&query_text(needle))
                    .unwrap()
                    .hits
                    .is_empty(),
                "cleaned run must return 0 FTS/fallback hits for {needle}"
            );
        }
        assert_integrity(&s);
    }

    // 2. 追踪彻底清除 R2（同时记入账本）。
    {
        let mut s = store.lock().unwrap();
        let erased = s
            .erase_runs(
                &["r-erase".to_owned()],
                &HashMap::new(),
                2000,
                Erasing::Erase { whole: true },
                |done| {
                    ledger.append(&Entry::Erasure {
                        at: 2000,
                        run_ids: done.erased.clone(),
                    })
                },
            )
            .unwrap();
        assert_eq!(erased.done.erased, vec!["r-erase"]);
        for needle in [
            "BetaEraseInput",
            "BetaEraseReply",
            "BetaEraseConfirm",
            "BetaEraseGap",
            "乙删",
        ] {
            assert!(
                s.search_history(&query_text(needle))
                    .unwrap()
                    .hits
                    .is_empty(),
                "erased run/task must return 0 FTS/fallback hits for {needle}"
            );
        }
        assert_eq!(s.rows_holding_for_test("r-erase"), vec![]);
        assert_integrity(&s);
    }

    // 3. 项目彻底清除 Project A（自动写 ProjectErasure 账本）。
    let outcome = erasure_svc
        .erase_project(&project_a, &CopyChoice::default())
        .unwrap();
    assert!(
        matches!(
            outcome,
            durio_protocol::app::EraseProjectOutcome::Erased { .. }
        ),
        "{outcome:?}"
    );
    {
        let s = store.lock().unwrap();
        for needle in [
            "待清除Alpha项目",
            "GammaProjectAInput",
            "GammaProjectAReply",
            "丙灭",
        ] {
            assert!(
                s.search_history(&query_text(needle))
                    .unwrap()
                    .hits
                    .is_empty(),
                "erased project must return 0 FTS/fallback hits for {needle}"
            );
        }
        assert_eq!(s.rows_holding_for_test(&project_a), vec![]);
        assert_eq!(s.rows_holding_for_test(&ws_a), vec![]);
        assert!(!s.rows_holding_for_test(&project_b).is_empty());
        assert!(!s.rows_holding_for_test(&ws_b).is_empty());
        // 对照组 Project B 完全不受影响。
        for kept in [
            "保留Control项目",
            "DeltaControlInput",
            "DeltaControlReply",
            "丁留",
        ] {
            assert!(
                !s.search_history(&query_text(kept)).unwrap().hits.is_empty(),
                "other project must stay searchable: {kept}"
            );
        }
        assert_integrity(&s);
    }

    // 4. 快照恢复至清除前快照 + `ledger::replay()`：已清理／已清除内容与已清除项目绝不复活。
    drop(erasure_svc);
    drop(store);
    crate::snapshot_restore::restore(&area, &snap_name, SCHEMA_VERSION).unwrap();
    let (mut restored, _) = CoreStore::open(area.clone()).unwrap();
    // 重放前快照中尚有旧数据。
    assert!(
        !restored
            .search_history(&query_text("AlphaCleanInput"))
            .unwrap()
            .hits
            .is_empty()
    );
    let replayed = replay(&ledger, &mut restored, &blobs).unwrap();
    assert!(replayed >= 1, "ledger replay must apply entries");

    for gone in [
        "待清除Alpha项目",
        "AlphaCleanInput",
        "AlphaCleanReply",
        "AlphaCleanCheck",
        "BetaEraseInput",
        "BetaEraseReply",
        "BetaEraseConfirm",
        "BetaEraseGap",
        "GammaProjectAInput",
        "GammaProjectAReply",
        "甲清",
        "乙删",
        "丙灭",
    ] {
        assert!(
            restored
                .search_history(&query_text(gone))
                .unwrap()
                .hits
                .is_empty(),
            "ledger::replay must leave 0 FTS/fallback hits for {gone}"
        );
    }
    assert_eq!(restored.rows_holding_for_test(&project_a), vec![]);
    assert_eq!(restored.rows_holding_for_test(&ws_a), vec![]);
    for kept in [
        "保留Control项目",
        "DeltaControlInput",
        "DeltaControlReply",
        "丁留",
    ] {
        assert!(
            !restored
                .search_history(&query_text(kept))
                .unwrap()
                .hits
                .is_empty(),
            "control project survives replay: {kept}"
        );
    }
    assert_integrity(&restored);
}

#[test]
fn raw_request_response_tool_output_and_attachment_blobs_are_never_indexed() {
    let data = tempfile::tempdir().unwrap();
    let project_dir = tempfile::tempdir().unwrap();
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let mut store = CoreStore::open(area.clone()).unwrap().0;
    let blobs = BlobStore::new(area);
    let ws = store
        .register_workspace(project_dir.path().to_str().unwrap())
        .unwrap();

    let prompt_blob = blobs
        .put(b"PROMPT_BLOB_PAYLOAD_NEVER_FTS", "text/plain")
        .unwrap();
    let attach_blob = blobs
        .put(b"ATTACHMENT_BLOB_SNAPSHOT_NEVER_FTS", "text/plain")
        .unwrap();
    let req_blob = blobs
        .put(
            b"{\"raw\":\"REQUEST_BLOB_BODY_NEVER_FTS\"}",
            "application/json",
        )
        .unwrap();
    let resp_blob = blobs
        .put(
            b"{\"raw\":\"RESPONSE_STREAM_BLOB_NEVER_FTS\"}",
            "application/json",
        )
        .unwrap();
    let tool_blob = blobs
        .put(b"FULL_TOOL_OUTPUT_BLOB_NEVER_FTS", "text/plain")
        .unwrap();

    let receipt = crate::store::CommandReceipt {
        scope: "startRun",
        key: "blob-check-1",
        content_sha256: "abc",
    };
    let context = [crate::store::ContextRecord {
        role: durio_protocol::app::ContextRole::Attachment,
        workspace_id: Some(ws.id.clone()),
        path: Some("secret-attachment.txt".into()),
        lines: None,
        version: None,
        outcome: crate::store::ContextOutcome::Sent {
            snapshot: attach_blob.clone(),
            truncated: false,
        },
        trigger_path: None,
    }];
    store
        .accept_run_once(
            NewRun {
                run_id: "blob-run",
                workspace_id: &ws.id,
                input: "正常可见的用户输入 VisibleTurnMarker",
                binding: &binding("blob-run"),
            },
            &TurnInput {
                task: None,
                prompt: Some(&prompt_blob),
                context: &context,
                gate_decision: None,
            },
            &receipt,
        )
        .unwrap();

    let attempt = store
        .begin_attempt("blob-run", "POST", "/responses", &req_blob, &[])
        .unwrap();
    store
        .finish_attempt(
            &attempt.attempt_id,
            &AttemptEnd {
                state: AttemptState::Completed,
                http_status: Some(200),
                usage: &Default::default(),
                error: None,
                response: Some(&resp_blob),
                proposed_calls: &["call-blob".into()],
            },
        )
        .unwrap();
    let tc_id = store
        .register_tool_call(&NewToolCall {
            run_id: "blob-run",
            provider_call_id: "prov-blob",
            model_call_id: "call-blob",
            tool: "bash",
            command: "cat big.log",
            workspace_root: &ws.root_path,
            executor: "executionSupervisor",
            proposed_by: &attempt.model_request_id,
        })
        .unwrap();
    store
        .finish_tool_call(
            &tc_id,
            &ToolCallEnd {
                git_effects: None,
                state: &ToolEnd::Exited {
                    exit_code: 0,
                    signal: None,
                },
                output: Some(&tool_blob),
                stop_requested: false,
                host_stop: None,
                process: None,
            },
        )
        .unwrap();
    store
        .finish_run(
            "blob-run",
            &RunStatus::Completed,
            Some("VisibleReplyMarker"),
        )
        .unwrap();

    // 可见文本命中。
    assert_eq!(
        store
            .search_history(&query_text("VisibleTurnMarker"))
            .unwrap()
            .hits
            .len(),
        1
    );
    assert_eq!(
        store
            .search_history(&query_text("VisibleReplyMarker"))
            .unwrap()
            .hits
            .len(),
        1
    );

    // 全部 5 类大对象 Blob 原文及其哈希 ID 绝不进入 FTS。
    for forbidden in [
        "PROMPT_BLOB_PAYLOAD_NEVER_FTS",
        "ATTACHMENT_BLOB_SNAPSHOT_NEVER_FTS",
        "REQUEST_BLOB_BODY_NEVER_FTS",
        "RESPONSE_STREAM_BLOB_NEVER_FTS",
        "FULL_TOOL_OUTPUT_BLOB_NEVER_FTS",
        prompt_blob.id(),
        attach_blob.id(),
        req_blob.id(),
        resp_blob.id(),
        tool_blob.id(),
    ] {
        assert!(
            store
                .search_history(&query_text(forbidden))
                .unwrap()
                .hits
                .is_empty(),
            "blob content/id must never be indexed: {forbidden}"
        );
    }
    assert_integrity(&store);
}

#[test]
fn search_history_at_errors_cleanly_on_missing_database() {
    let missing = Path::new("/tmp/durio-fts-definitely-missing-core.db");
    assert!(search_history_at(missing, &query_text("anything")).is_err());
}

#[test]
fn reconcile_last_run_indexes_pre_crash_streamed_run_output() {
    let data = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    let root = repo.path().canonicalize().unwrap();
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let mut store = CoreStore::open(area).unwrap().0;
    let ws = store.register_workspace(root.to_str().unwrap()).unwrap();

    store
        .accept_run(NewRun {
            run_id: "run-reconcile",
            workspace_id: &ws.id,
            input: "崩溃前流式回复恢复索引测试",
            binding: &binding("run-reconcile"),
        })
        .unwrap();
    store
        .record_streamed_output("run-reconcile", "崩溃前已落盘的ReconciledStreamMarker输出")
        .unwrap();

    // 流式输出在 Run 结束前未进 FTS，宿主重启核对结束该 Run 时须同事务补入 FTS。
    assert!(
        store
            .search_history(&query_text("ReconciledStreamMarker"))
            .unwrap()
            .hits
            .is_empty()
    );

    let leftovers = store.reconcile_last_run("宿主重启").unwrap();
    assert_eq!(leftovers.runs, vec!["run-reconcile".to_owned()]);

    let hits = store
        .search_history(&query_text("ReconciledStreamMarker"))
        .unwrap()
        .hits;
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].entity_kind, HistoryEntityKind::RunOutput);
    assert_eq!(hits[0].entity_id, "run-reconcile");
    assert_integrity(&store);
}

#[test]
fn clean_run_content_on_shared_turn_preserves_uncleaned_sibling_run_fts() {
    let data = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    let root = repo.path().canonicalize().unwrap();
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let blobs = BlobStore::new(area.clone());
    let mut store = CoreStore::open(area).unwrap().0;
    let ws = store.register_workspace(root.to_str().unwrap()).unwrap();

    let run_a = store
        .accept_run(NewRun {
            run_id: "run-shared-a",
            workspace_id: &ws.id,
            input: "SharedTurnPromptMarker 共享输入",
            binding: &binding("run-shared-a"),
        })
        .unwrap();
    store
        .finish_run(
            &run_a.id,
            &RunStatus::Completed,
            Some("RunASpecificOutputMarker"),
        )
        .unwrap();
    let check_a = CheckResult {
        outcome: CheckOutcome::AssertionFailed {
            detail: "RunASpecificCheckDetail".into(),
        },
        conclusion: Conclusion::Failed,
        changed_during: vec![],
        created_during: vec![],
        problems: vec![LocatedProblem {
            path: "src/a.rs".into(),
            line: 1,
            column: None,
            message: "RunASpecificCheckMarker".into(),
        }],
    };
    seed_tool_call_and_check(&mut store, &blobs, &run_a, "call-shared-a", &check_a);

    // 构造共享同一 turn_id 的兄弟 Run（历史迁移／压测夹具场景），再正常结束并记录独立验证检查。
    store
        .conn
        .execute(
            "INSERT INTO run (id, task_id, turn_id, agent_instance_id, project_id, workspace_id, workspace_root,
                              agent_provider, sdk_package, sdk_version, adapter_version, model_service, model_id,
                              protocol, upstream_base_url, relay_endpoint, status, accepted_at, turn_seq)
             SELECT 'run-shared-b', task_id, turn_id, agent_instance_id, project_id, workspace_id, workspace_root,
                    agent_provider, sdk_package, sdk_version, adapter_version, model_service, model_id,
                    protocol, upstream_base_url, relay_endpoint, 'running', accepted_at + 10, 2
             FROM run WHERE id = ?1",
            [&run_a.id],
        )
        .unwrap();
    store
        .finish_run(
            "run-shared-b",
            &RunStatus::Completed,
            Some("RunBSiblingOutputMarker"),
        )
        .unwrap();
    let mut run_b = run_a.clone();
    run_b.id = "run-shared-b".into();
    let check_b = CheckResult {
        outcome: CheckOutcome::AssertionFailed {
            detail: "RunBSiblingCheckDetail".into(),
        },
        conclusion: Conclusion::Failed,
        changed_during: vec![],
        created_during: vec![],
        problems: vec![LocatedProblem {
            path: "src/b.rs".into(),
            line: 1,
            column: None,
            message: "RunBSiblingCheckMarker".into(),
        }],
    };
    seed_tool_call_and_check(&mut store, &blobs, &run_b, "call-shared-b", &check_b);

    // 仅清理 run-shared-a：其自身输出与检查必须清零，但仍被未清理兄弟 Run B 共享的 turnInput
    // 以及 Run B 的 runOutput 与 verificationCheck 都必须保留可检索（B11 守卫）。
    let empty_blob = blobs.put(b"", "text/plain").unwrap();
    let cleanup = store
        .clean_run_content(
            std::slice::from_ref(&run_a.id),
            &empty_blob,
            1_730_000_999_000,
            Cleaning::Clean { whole: true },
            |_| Ok(()),
        )
        .unwrap();
    assert_eq!(cleanup.cleared, vec![run_a.id.clone()]);

    for removed in ["RunASpecificOutputMarker", "RunASpecificCheckMarker"] {
        assert!(
            store
                .search_history(&query_text(removed))
                .unwrap()
                .hits
                .is_empty(),
            "cleaned run text must be removed: {removed}"
        );
    }
    let shared_turn_hits = store
        .search_history(&query_text("SharedTurnPromptMarker"))
        .unwrap()
        .hits;
    assert_eq!(
        shared_turn_hits.len(),
        1,
        "turnInput shared with uncleaned sibling Run B must remain searchable"
    );

    let b_output_hits = store
        .search_history(&query_text("RunBSiblingOutputMarker"))
        .unwrap()
        .hits;
    assert_eq!(b_output_hits.len(), 1);
    assert_eq!(b_output_hits[0].entity_kind, HistoryEntityKind::RunOutput);
    assert_eq!(b_output_hits[0].entity_id, "run-shared-b");

    let b_check_hits = store
        .search_history(&query_text("RunBSiblingCheckMarker"))
        .unwrap()
        .hits;
    assert_eq!(b_check_hits.len(), 1);
    assert_eq!(
        b_check_hits[0].entity_kind,
        HistoryEntityKind::VerificationCheck
    );

    // 清理最后一个持有该共享 Turn 的兄弟 Run B 后，共享 turnInput 随即一并清空。
    let cleanup_b = store
        .clean_run_content(
            &["run-shared-b".to_owned()],
            &empty_blob,
            1_730_001_000_000,
            Cleaning::Clean { whole: true },
            |_| Ok(()),
        )
        .unwrap();
    assert_eq!(cleanup_b.cleared, vec!["run-shared-b"]);
    assert!(
        store
            .search_history(&query_text("SharedTurnPromptMarker"))
            .unwrap()
            .hits
            .is_empty(),
        "once all sibling runs sharing the turn are cleaned, turnInput must be removed"
    );
    assert_integrity(&store);
}

/// 票 173（B11）：追问 TurnInput 的 FTS5 命中必须经 `run_followup` 回填所属 `run_id`，
/// 且 `delete_for_cleaned_run` 绝不误删仍被活跃 `run_queue` 引用的 `turnInput`。
#[test]
fn followup_turn_input_fts_resolves_owning_run_id_and_active_queue_guard_preserves_turn_input() {
    use crate::store::{CommandReceipt, NewFollowUp, TurnInput};

    let data = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    let root = repo.path().canonicalize().unwrap();
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let blobs = BlobStore::new(area.clone());
    let mut store = CoreStore::open(area).unwrap().0;
    let ws = store.register_workspace(root.to_str().unwrap()).unwrap();

    let run = store
        .accept_run(NewRun {
            run_id: "run-fu-owner",
            workspace_id: &ws.id,
            input: "InitialRunPromptMarker",
            binding: &binding("run-fu-owner"),
        })
        .unwrap();
    let fu_blob = blobs.put(b"followup", "text/plain").unwrap();
    let fu = store
        .record_followup_once(
            NewFollowUp {
                followup_id: "fu-fts-1",
                run_id: &run.id,
                input: "FollowUpUniqueSearchToken 追问正文",
            },
            &TurnInput {
                task: None,
                prompt: Some(&fu_blob),
                context: &[],
                gate_decision: None,
            },
            &CommandReceipt {
                scope: "followUp",
                key: "k-fts-fu-1",
                content_sha256: "h-fts-fu-1",
            },
        )
        .unwrap();
    store
        .finish_run(&run.id, &RunStatus::Completed, Some("done"))
        .unwrap();

    let hits = store
        .search_history(&query_text("FollowUpUniqueSearchToken"))
        .unwrap()
        .hits;
    assert_eq!(hits.len(), 1, "expected 1 FTS hit for follow-up turnInput");
    assert_eq!(hits[0].entity_kind, HistoryEntityKind::TurnInput);
    assert_eq!(hits[0].entity_id, fu.turn_id);
    assert_eq!(
        hits[0].run_id.as_deref(),
        Some("run-fu-owner"),
        "follow-up TurnInput hit MUST resolve its owning run_id via run_followup: {:?}",
        hits[0]
    );

    // 模拟活跃 `run_queue` 引用同一 turn_id：清理 run-fu-owner 时必须保留该 turnInput 的 FTS 文档与正文。
    store
        .conn
        .execute(
            "INSERT INTO run_queue (id, idempotency_key, project_id, workspace_id, workspace_root, turn_id, position, state, created_at, updated_at)
             VALUES ('q-hold-turn', 'k-hold-turn', ?1, ?2, ?3, ?4, 1, 'queued', 1, 1)",
            rusqlite::params![ws.project_id, ws.id, ws.root_path, fu.turn_id],
        )
        .unwrap();
    let empty_blob = blobs.put(b"", "text/plain").unwrap();
    store
        .clean_run_content(
            std::slice::from_ref(&run.id),
            &empty_blob,
            1_730_002_000_000,
            Cleaning::Clean { whole: true },
            |_| Ok(()),
        )
        .unwrap();
    let kept_hits = store
        .search_history(&query_text("FollowUpUniqueSearchToken"))
        .unwrap()
        .hits;
    assert_eq!(
        kept_hits.len(),
        1,
        "turnInput referenced by active run_queue must be preserved by delete_for_cleaned_run"
    );
    assert!(
        store
            .search_history(&query_text("InitialRunPromptMarker"))
            .unwrap()
            .hits
            .is_empty(),
        "unreferenced initial turnInput of cleaned run must still be deleted"
    );
    assert_integrity(&store);
}
