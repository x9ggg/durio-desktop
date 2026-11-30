//! 追踪内容清理的前提与跳过（票 129）：进行中与暂停的 Run 不清理；逐个选中时整次不做，按日期选时跳过并写明原因。

use durio_protocol::app::{CleanupRefusal, RunStatus, SkippedRun};

use super::{Fx, accept, fx};
use crate::store::{Cleaning, CommandReceipt};

/// 三个 Run：已结束、进行中、暂停中。
fn three_runs(fx: &mut Fx) {
    for run in ["done", "running", "paused"] {
        accept(fx, run);
    }
    fx.store.mark_run_running("running").unwrap();
    fx.store.mark_run_running("paused").unwrap();
    fx.store
        .finish_run("done", &RunStatus::Completed, Some("SYNTHETIC_REPLY"))
        .unwrap();
    let pause = fx
        .store
        .begin_pause(
            "paused",
            &CommandReceipt {
                scope: "pause",
                key: "k1",
                content_sha256: "x",
            },
        )
        .unwrap();
    fx.store.mark_paused(&pause).unwrap();
}

fn clean(fx: &mut Fx, cleaning: Cleaning) -> Result<durio_protocol::app::ContentCleanup, String> {
    let empty = fx.blobs.put(b"", "application/octet-stream").unwrap();
    let ids = ["done", "running", "paused", "never-existed"].map(String::from);
    fx.store
        .clean_run_content(&ids, &empty, 7, cleaning, |_| Ok(()))
}

fn input_of(fx: &Fx, run: &str) -> String {
    fx.store.run_detail(run).unwrap().unwrap().run.input
}

#[test]
fn a_running_or_paused_run_is_never_cleaned_and_each_skip_says_why() {
    let mut fx = fx();
    three_runs(&mut fx);
    let skipped = vec![
        SkippedRun {
            run_id: "running".into(),
            reason: CleanupRefusal::Running,
        },
        SkippedRun {
            run_id: "paused".into(),
            reason: CleanupRefusal::Paused,
        },
    ];

    let preview = clean(&mut fx, Cleaning::Preview).unwrap();
    assert_eq!(
        (preview.cleared, &preview.skipped),
        (vec!["done".to_string()], &skipped)
    );
    assert_eq!(input_of(&fx, "done"), "say hi", "a preview changes nothing");

    let picked = clean(&mut fx, Cleaning::Clean { whole: true }).unwrap_err();
    assert!(picked.contains("请先结束"), "{picked}");
    assert_eq!(
        input_of(&fx, "done"),
        "say hi",
        "a refused pick cleans none of them"
    );

    let by_date = clean(&mut fx, Cleaning::Clean { whole: false }).unwrap();
    assert_eq!(
        (by_date.cleared, by_date.skipped),
        (vec!["done".to_string()], skipped)
    );
    assert_eq!(input_of(&fx, "done"), "");
    for run in ["running", "paused"] {
        let detail = fx.store.run_detail(run).unwrap().unwrap();
        assert_eq!(
            (detail.run.input.as_str(), detail.run.content_cleared_at),
            ("say hi", None),
            "{run} keeps its content"
        );
    }
}

#[test]
fn upgrading_leaves_every_existing_run_uncleaned_with_its_content() {
    let before = crate::store::MIGRATIONS
        .iter()
        .position(|sql| sql.contains("ADD COLUMN content_cleared_at"))
        .unwrap();
    let mut fx = super::fx_with_schema(&crate::store::MIGRATIONS[..before]);
    fx.store
        .conn
        .execute_batch(
            "INSERT INTO session VALUES ('s', (SELECT id FROM project), 1);
             INSERT INTO task VALUES ('t', (SELECT id FROM project), (SELECT id FROM workspace), 's', 1);
             INSERT INTO turn (id, session_id, input, accepted_at) VALUES ('u', 's', 'SYNTHETIC_OLD_INPUT', 1);
             INSERT INTO agent_instance VALUES ('a', 't', 'pi-sdk', 1);
             INSERT INTO run (id, task_id, turn_id, agent_instance_id, project_id, workspace_id, workspace_root,
                 agent_provider, sdk_package, sdk_version, adapter_version, model_service, model_id, protocol,
                 upstream_base_url, relay_endpoint, status, output, accepted_at, ended_at)
                 VALUES ('old', 't', 'u', 'a', (SELECT id FROM project), (SELECT id FROM workspace), '/ws',
                 'pi-sdk', 'p', '1', '1', 's', 'm', 'openai-responses', 'http://x', 'http://y', 'completed',
                 'SYNTHETIC_OLD_REPLY', 1, 2);",
        )
        .unwrap();
    let area = fx.store._area.clone();
    drop(fx.store);
    let (store, _) = crate::store::CoreStore::open(area).unwrap();
    let run = store.run_detail("old").unwrap().unwrap().run;
    assert_eq!(
        (
            run.input.as_str(),
            run.output.as_deref(),
            run.content_cleared_at
        ),
        ("SYNTHETIC_OLD_INPUT", Some("SYNTHETIC_OLD_REPLY"), None)
    );
    fx.store = store;
}

// —— 评审修复 P-3：已结束但命令还没有收束的 Run 不清理；清理之后迟到的内容不写回 ——

/// 在已受理的 Run 上登记一个已提出、尚未交出的 ToolCall（状态 running）。
fn registered_call(fx: &mut Fx, run_id: &str) -> String {
    fx.store.inject_failure_for_test(&format!(
        "INSERT INTO model_request VALUES ('q-{run_id}', '{run_id}', 1, 'agent', 1);
         INSERT INTO tool_call_proposal VALUES ('{run_id}', 'c', 'q-{run_id}');"
    ));
    fx.store
        .register_tool_call(&crate::store::NewToolCall {
            run_id,
            provider_call_id: "c|fc",
            model_call_id: "c",
            tool: "bash",
            command: "SYNTHETIC_SLOW_COMMAND",
            workspace_root: "/ws",
            executor: "executionSupervisor",
            proposed_by: &format!("q-{run_id}"),
        })
        .unwrap()
}

fn clean_one(
    fx: &mut Fx,
    run: &str,
    cleaning: Cleaning,
) -> Result<durio_protocol::app::ContentCleanup, String> {
    let empty = fx.blobs.put(b"", "application/octet-stream").unwrap();
    fx.store
        .clean_run_content(&[run.to_owned()], &empty, 7, cleaning, |_| Ok(()))
}

#[test]
fn an_ended_run_whose_command_is_still_running_or_unconfirmed_is_not_cleaned_and_says_what_to_handle()
 {
    // 停止先记下 Run 的终态，在途命令随后才有结局：登记了、还没交出的也算仍在运行。
    let mut fx = fx();
    accept(&mut fx, "stopped");
    registered_call(&mut fx, "stopped");
    fx.store
        .finish_run(
            "stopped",
            &RunStatus::Aborted {
                detail: "用户请求停止".into(),
            },
            None,
        )
        .unwrap();
    let running = vec![SkippedRun {
        run_id: "stopped".into(),
        reason: CleanupRefusal::ProcessesRunning,
    }];
    let preview = clean_one(&mut fx, "stopped", Cleaning::Preview).unwrap();
    assert_eq!((preview.cleared.len(), &preview.skipped), (0, &running));
    let picked = clean_one(&mut fx, "stopped", Cleaning::Clean { whole: true }).unwrap_err();
    assert!(
        picked.contains("请先停止该 Run 启动的命令、开发服务器或后台作业"),
        "{picked}"
    );
    let by_date = clean_one(&mut fx, "stopped", Cleaning::Clean { whole: false }).unwrap();
    assert_eq!(by_date.skipped, running);
    assert_eq!(input_of(&fx, "stopped"), "say hi");

    // 交出后宿主重启：结局未知、进程收束待核对。
    let mut fx = super::fx();
    accept(&mut fx, "left");
    let call = registered_call(&mut fx, "left");
    fx.store.mark_tool_handed_over(&call, true).unwrap();
    fx.store.reconcile_last_run("synthetic lost").unwrap();
    let preview = clean_one(&mut fx, "left", Cleaning::Preview).unwrap();
    assert_eq!(
        preview.skipped,
        [SkippedRun {
            run_id: "left".into(),
            reason: CleanupRefusal::ProcessesUnconfirmed,
        }]
    );
    let picked = clean_one(&mut fx, "left", Cleaning::Clean { whole: true }).unwrap_err();
    assert!(
        picked.contains("进程是否已停止尚未确认，请先处理进程恢复"),
        "{picked}"
    );
    // 快照恢复后的重放不看此刻状态。
    let replayed = clean_one(&mut fx, "left", Cleaning::Replay).unwrap();
    assert_eq!(replayed.cleared, ["left"]);
}

#[test]
fn an_attempt_that_ends_after_its_run_was_cleaned_keeps_its_outcome_and_usage_but_not_the_response()
{
    use crate::store::AttemptEnd;
    use durio_protocol::app::{AttemptState, AttemptUsage};
    let mut fx = fx();
    accept(&mut fx, "r");
    let request = fx
        .blobs
        .put(b"SYNTHETIC_REQUEST", "application/json")
        .unwrap();
    let ids = fx
        .store
        .begin_attempt("r", "POST", "/responses", &request, &[])
        .unwrap();
    fx.store
        .finish_run(
            "r",
            &RunStatus::Aborted {
                detail: "用户请求停止".into(),
            },
            None,
        )
        .unwrap();
    clean_one(&mut fx, "r", Cleaning::Clean { whole: true }).unwrap();

    let response = fx
        .blobs
        .put(b"SYNTHETIC_LATE_RESPONSE", "application/json")
        .unwrap();
    let usage = AttemptUsage {
        final_report: Some(durio_protocol::app::ReportedUsage {
            raw: r#"{"output_tokens":3}"#.into(),
            source: "response.completed".into(),
            input_tokens: Some(5),
            cached_input_tokens: None,
            output_tokens: Some(3),
            reasoning_tokens: None,
            total_tokens: Some(8),
        }),
        snapshot: None,
        late: None,
    };
    fx.store
        .finish_attempt(
            &ids.attempt_id,
            &AttemptEnd {
                state: AttemptState::Completed,
                http_status: Some(200),
                usage: &usage,
                error: Some("SYNTHETIC_LATE_ERROR"),
                response: Some(&response),
                proposed_calls: &[],
            },
        )
        .unwrap();
    let detail = fx.store.run_detail("r").unwrap().unwrap();
    let attempt = &detail.model_requests[0].attempts[0];
    assert_eq!(
        (attempt.state, &attempt.usage),
        (AttemptState::Completed, &usage)
    );
    let (request_blob, response_blob) = fx.store.attempt_blobs(&ids.attempt_id).unwrap().unwrap();
    assert_ne!(
        request_blob,
        request.id(),
        "cleaned before the attempt ended"
    );
    assert_eq!(
        response_blob.as_deref(),
        Some(request_blob.as_str()),
        "the response is recorded as present but empty, like the rest of the cleaned run"
    );
    let error: Option<String> = fx
        .store
        .conn
        .query_row(
            "SELECT error FROM attempt WHERE id = ?1",
            [&ids.attempt_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        error.as_deref(),
        Some(crate::store::CLEARED_INPUT),
        "已定 T1"
    );
}

/// 已定 T1（票 129）：清理同样清掉导出视为内容的自由文本（Run 的状态说明、Attempt 的错误、ToolCall 与步骤的说明与
/// 目标、Git 效果里的分支名与未采集说明、审批的资源与说明、上下文记录的说明），保留哈希、大小与可读的状态骨架。
#[test]
fn cleaning_also_clears_the_free_text_and_keeps_hashes_sizes_and_states() {
    use crate::store::AttemptEnd;
    use durio_protocol::app::{AttemptState, AttemptUsage};
    let mut fx = fx();
    accept(&mut fx, "r");
    let call = registered_call(&mut fx, "r");
    let request = fx.blobs.put(b"req", "application/json").unwrap();
    let ids = fx
        .store
        .begin_attempt("r", "POST", "/responses", &request, &[])
        .unwrap();
    fx.store
        .finish_attempt(
            &ids.attempt_id,
            &AttemptEnd {
                state: AttemptState::UpstreamFailed,
                http_status: Some(500),
                usage: &AttemptUsage::default(),
                error: Some("SYNTHETIC_UPSTREAM_ERROR"),
                response: None,
                proposed_calls: &[],
            },
        )
        .unwrap();
    fx.store.inject_failure_for_test(&format!(
        r#"UPDATE tool_call SET state = 'unknown', detail = 'SYNTHETIC_TOOL_DETAIL', ended_at = 5,
             git_effects = '{{"state":"changed","effects":[{{"kind":"branchCreated","name":"SYNTHETIC_BRANCH","sha":"abc123"}},{{"kind":"newCommit","sha":"def456"}},{{"kind":"branchSwitched","from":{{"kind":"branch","name":"SYNTHETIC_FROM"}},"to":{{"kind":"detached","sha":"fff999"}}}},{{"kind":"branchDeleted","name":"SYNTHETIC_GONE","sha":"aaa111"}},{{"kind":"historyRewritten","branch":"SYNTHETIC_REWRITTEN","before":"bbb222","after":"ccc333"}},{{"kind":"branchAdvanced","branch":"SYNTHETIC_ADVANCED","before":"ddd444","after":"eee555"}},{{"kind":"operationStarted","operation":"rebase"}}],"attributionUncertain":false,"startedAt":1,"endedAt":2}}'
           WHERE id = '{call}';
         INSERT INTO tool_step (tool_call_id, step, op, target, state, detail, requested_at, ended_at)
           VALUES ('{call}', 0, 'read', 'SYNTHETIC_TARGET', 'unknown', 'SYNTHETIC_STEP_DETAIL', 1, 2);
         INSERT INTO approval (id, run_id, tool_call_id, resources, purpose, rule_version, requested_at, expires_at,
             state, detail, ended_at)
           VALUES ('ap', 'r', '{call}', '[{{"requested":"SYNTHETIC_RESOURCE","resolved":"/SYNTHETIC_RESOURCE","action":"read","identity":"v:1"}}]', 'SYNTHETIC_PURPOSE', 0, 1, 2, 'stale',
             'SYNTHETIC_STALE', 3);
         INSERT INTO turn_context (turn_id, ordinal, role, path, sha256, size, state, detail)
           VALUES ((SELECT turn_id FROM run WHERE id = 'r'), 1, 'instructionFile', 'AGENTS.md', 'aa11', 3, 'missing',
             'SYNTHETIC_CONTEXT_DETAIL');"#
    ));
    fx.store
        .finish_run(
            "r",
            &RunStatus::Aborted {
                detail: "SYNTHETIC_STATUS_DETAIL".into(),
            },
            None,
        )
        .unwrap();

    clean_one(&mut fx, "r", Cleaning::Clean { whole: true }).unwrap();
    let kept: String = fx
        .store
        .conn
        .query_row(
            "SELECT (SELECT coalesce(status_detail, '') || status FROM run WHERE id = 'r')
                 || (SELECT coalesce(error, '') || state FROM attempt)
                 || (SELECT state || coalesce(detail, '') || coalesce(git_effects, '') FROM tool_call)
                 || (SELECT coalesce(target, '') || state || coalesce(detail, '') FROM tool_step)
                 || (SELECT resources || purpose || coalesce(detail, '') || state FROM approval)
                 || (SELECT sha256 || size || state || coalesce(detail, '') FROM turn_context)",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(!kept.contains("SYNTHETIC_"), "{kept}");
    for skeleton in [
        "aborted",
        "upstreamFailed",
        "unknown",
        "abc123",
        "def456",
        "aa113",
        "stale",
        "missing",
    ] {
        assert!(kept.contains(skeleton), "{skeleton} in {kept}");
    }
}

/// 已定 T3：账本已落盘、核心库提交却失败时，提示当前清理未完成、意图已记账、恢复后会补做；账本没写成时不这样说。
#[test]
fn a_commit_that_fails_after_the_ledger_is_written_says_the_intent_is_recorded() {
    let mut fx = fx();
    accept(&mut fx, "r");
    fx.store
        .finish_run("r", &RunStatus::Completed, None)
        .unwrap();
    // 提交时才检查的外键：清理改写 Run 时插入一行指向不存在的 Run，让提交失败。
    fx.store.inject_failure_for_test(
        "CREATE TABLE synthetic_late_fk (run_id TEXT REFERENCES run(id) DEFERRABLE INITIALLY DEFERRED);
         CREATE TRIGGER synthetic_commit_fails AFTER UPDATE OF content_cleared_at ON run
         BEGIN INSERT INTO synthetic_late_fk VALUES ('no-such-run'); END;",
    );
    let empty = fx.blobs.put(b"", "application/octet-stream").unwrap();
    let ids = ["r".to_owned()];

    let recorded = fx
        .store
        .clean_run_content(&ids, &empty, 7, Cleaning::Clean { whole: true }, |_| Ok(()))
        .unwrap_err();
    assert!(
        recorded.contains("当前清理未完成，意图已记账，恢复后会补做"),
        "{recorded}"
    );
    let unrecorded = fx
        .store
        .clean_run_content(&ids, &empty, 7, Cleaning::Clean { whole: true }, |_| {
            Err("无法写入撤销与清除账本".into())
        })
        .unwrap_err();
    assert!(!unrecorded.contains("意图已记账"), "{unrecorded}");
    // 裁定 T3b：其余执行失败保留「内容清理未完成」与具体原因。
    assert_eq!(unrecorded, "内容清理未完成：无法写入撤销与清除账本");
    assert!(!recorded.starts_with("内容清理未完成"), "{recorded}");
    assert_eq!(input_of(&fx, "r"), "say hi");
}

/// 裁定 T3b：逐个选中整次被拒、写账本前核心库出错，都写明「内容清理未完成」与原因；预演不这样说。
#[test]
fn an_ordinary_cleanup_failure_says_the_cleanup_did_not_happen_and_why() {
    let mut fx = fx();
    three_runs(&mut fx);
    let picked = clean(&mut fx, Cleaning::Clean { whole: true }).unwrap_err();
    assert!(
        picked.starts_with("内容清理未完成：有 2 个 Run 不能清理"),
        "{picked}"
    );
    fx.store
        .inject_failure_for_test("ALTER TABLE run_pause RENAME TO run_pause_gone;");
    let broken = clean(&mut fx, Cleaning::Clean { whole: false }).unwrap_err();
    assert!(
        broken.starts_with("内容清理未完成：") && broken.contains("run_pause"),
        "{broken}"
    );
    let preview = clean(&mut fx, Cleaning::Preview).unwrap_err();
    assert!(!preview.contains("内容清理未完成"), "{preview}");
}

/// 裁定 T1b：审批资源只清掉路径（requested、resolved），保留 action：已批准的保留作业授权在清理后仍读作保留
/// （approval_target 的 keeps），已清理的资源不再参与授权匹配。
#[test]
fn cleaning_keeps_each_approval_resource_action_but_not_its_paths_and_it_no_longer_matches() {
    let mut fx = fx();
    accept(&mut fx, "r");
    let call = registered_call(&mut fx, "r");
    fx.store.inject_failure_for_test(&format!(
        r#"UPDATE tool_call SET state = 'unknown', detail = 'x', ended_at = 5 WHERE id = '{call}';
         INSERT INTO approval (id, run_id, tool_call_id, resources, purpose, rule_version, requested_at, expires_at,
             state, ended_at)
           VALUES ('ap', 'r', '{call}',
             '[{{"requested":"SYNTHETIC_REQ","resolved":"/SYNTHETIC_RESOLVED","action":"keep","identity":"vol:1"}}]',
             'p', 0, 1, 2, 'approved', 3);"#
    ));
    fx.store
        .finish_run("r", &RunStatus::Completed, None)
        .unwrap();
    assert_eq!(fx.store.approved_resources("r").unwrap().len(), 1);

    clean_one(&mut fx, "r", Cleaning::Clean { whole: true }).unwrap();
    assert!(
        fx.store.approval_target("ap").unwrap().unwrap().keeps,
        "still a kept job's approval"
    );
    let view = fx.store.approval("ap").unwrap().unwrap();
    assert_eq!(
        view.resources,
        [durio_protocol::app::ApprovalResource {
            requested: String::new(),
            resolved: String::new(),
            action: durio_protocol::control::AccessAction::Keep,
        }]
    );
    assert!(
        fx.store.approved_resources("r").unwrap().is_empty(),
        "cleared resources match nothing"
    );
    let stored: String = fx
        .store
        .conn
        .query_row("SELECT resources FROM approval WHERE id = 'ap'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert!(!stored.contains("SYNTHETIC_"), "{stored}");
}

/// M4：0 字节附件的哈希与清理占位 `empty` 相同；清理本 Run（或已有已清理 Run 的占位）不应误报为
/// `SharedAttachment`，只有其他未清理记录确实引用该 0 字节 Blob 时才报告。
#[test]
fn cleaning_a_zero_byte_attachment_is_not_reported_as_shared_unless_another_record_holds_it() {
    let mut fx = fx();
    let empty = fx.blobs.put(b"", "application/octet-stream").unwrap();
    for run in ["r1", "r2"] {
        accept(&mut fx, run);
        let req = fx.blobs.put(b"req", "application/json").unwrap();
        fx.store
            .begin_attempt(run, "POST", "/responses", &req, &[])
            .unwrap();
        fx.store
            .finish_run(run, &RunStatus::Completed, None)
            .unwrap();
        let turn_id: String = fx
            .store
            .conn
            .query_row("SELECT turn_id FROM run WHERE id = ?1", [run], |r| r.get(0))
            .unwrap();
        fx.store
            .conn
            .execute(
                "INSERT OR IGNORE INTO blob (id, byte_len, media_type, created_at) VALUES (?1, 0, 'text/plain', 1)",
                [empty.id()],
            )
            .unwrap();
        fx.store
            .conn
            .execute(
                "INSERT INTO turn_context (turn_id, ordinal, role, path, sha256, size, state, snapshot_blob, truncated)
                 VALUES (?1, 1, 'attachment', 'empty.txt', ?2, 0, 'sent', ?2, 0)",
                (&turn_id, empty.id()),
            )
            .unwrap();
    }

    // r2 未清理且也附带了 0 字节文件：只清理 r1 时应报告共享，预演与执行一致。
    let preview_one = clean_one(&mut fx, "r1", Cleaning::Preview).unwrap();
    assert_eq!(
        preview_one.shared_attachments,
        vec![durio_protocol::app::SharedAttachment {
            run_id: "r1".into(),
            path: Some("empty.txt".into()),
        }]
    );
    // 两者一起清理：没有任何其他未清理记录引用该 0 字节附件，不得因清理占位误报共享。
    let both = ["r1".to_owned(), "r2".to_owned()];
    let preview_both = fx
        .store
        .clean_run_content(&both, &empty, 7, Cleaning::Preview, |_| Ok(()))
        .unwrap();
    assert_eq!(preview_both.shared_attachments, vec![]);

    let cleaned_one = clean_one(&mut fx, "r1", Cleaning::Clean { whole: true }).unwrap();
    assert_eq!(
        cleaned_one.shared_attachments,
        preview_one.shared_attachments
    );

    // 接着清理 r2：此时 r1 已清理（只剩占位引用），r2 的 0 字节附件不得再被误报为 SharedAttachment。
    let preview_r2 = clean_one(&mut fx, "r2", Cleaning::Preview).unwrap();
    assert_eq!(preview_r2.shared_attachments, vec![]);
    let cleaned_r2 = clean_one(&mut fx, "r2", Cleaning::Clean { whole: true }).unwrap();
    assert_eq!(cleaned_r2.shared_attachments, vec![]);
}

/// 票 133：内容清理预演走只读查询，不产生任何数据库写入，也不使 WAL 增长。
#[test]
fn content_cleanup_preview_performs_zero_writes_and_does_not_grow_wal() {
    let mut fx = fx();
    for i in 0..50 {
        let run = format!("r-{i}");
        accept(&mut fx, &run);
        fx.store
            .finish_run(&run, &RunStatus::Completed, Some("reply"))
            .unwrap();
    }
    fx.store
        .conn
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
        .unwrap();
    let wal_path = fx._data.path().join("core.db-wal");
    let wal_before = std::fs::metadata(&wal_path).map(|m| m.len()).unwrap_or(0);
    let changes_before = fx.store.conn.total_changes();
    let empty = fx.blobs.put(b"", "application/octet-stream").unwrap();
    let ids: Vec<String> = (0..50).map(|i| format!("r-{i}")).collect();

    let preview = fx
        .store
        .clean_run_content(&ids, &empty, 7, Cleaning::Preview, |_| {
            panic!("preview must not call before_commit")
        })
        .unwrap();
    assert_eq!(preview.cleared.len(), 50);
    assert_eq!(
        fx.store.conn.total_changes(),
        changes_before,
        "preview must not execute INSERT/UPDATE/DELETE"
    );
    let wal_after = std::fs::metadata(&wal_path).map(|m| m.len()).unwrap_or(0);
    assert_eq!(wal_after, wal_before, "preview must not grow WAL");
}
