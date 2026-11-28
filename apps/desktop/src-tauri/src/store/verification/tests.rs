//! 计划版本、调整的版本依据、检查证据与 ToolCall 事实的合读，以及从票 67 之前的库升级。

use durio_protocol::verification::{
    CheckEnvironment, CheckExecution, CheckKind, CheckOutcome, CheckResult, Conclusion,
    InputManifest, LocatedProblem, Necessity, PlanItem, PlanOrigin,
};

use super::*;
use crate::store::runs::tests::{Fx, accept, fx};
use crate::store::tools::{NewToolCall, ToolCallEnd, ToolEnd};

fn items(command: &str) -> Vec<PlanItem> {
    vec![PlanItem {
        key: "script:test".into(),
        kind: CheckKind::Test,
        command: Some(command.into()),
        necessity: Necessity::Required,
        reason: "package.json 的 test 脚本：默认必需".into(),
        sources: vec![],
        adjustment: None,
    }]
}

/// 在 Run 上登记一次已提出、已结束（退出码 1）的 bash ToolCall，返回其身份与输出 Blob。
fn finished_call(fx: &mut Fx, run_id: &str, command: &str) -> (String, BlobRef) {
    let output = fx
        .blobs
        .put(b"not ok 1 - keeps items\n", "text/plain")
        .unwrap();
    let end = ToolEnd::Exited {
        exit_code: 1,
        signal: None,
    };
    (
        ended_call(fx, run_id, "call_v", command, &end, Some(&output)),
        output,
    )
}

/// 在 Run 上登记一次已提出的 bash ToolCall 并按 `end` 结束，返回其身份。
fn ended_call(
    fx: &mut Fx,
    run_id: &str,
    call: &str,
    command: &str,
    end: &ToolEnd,
    output: Option<&BlobRef>,
) -> String {
    fx.store
        .conn
        .execute_batch(&format!(
            "INSERT OR IGNORE INTO model_request VALUES ('{run_id}-q', '{run_id}', 1, 'agent', 1);
             INSERT INTO tool_call_proposal VALUES ('{run_id}', '{call}', '{run_id}-q');"
        ))
        .unwrap();
    let id = fx
        .store
        .register_tool_call(&NewToolCall {
            run_id,
            provider_call_id: &format!("{call}|fc"),
            model_call_id: call,
            tool: "bash",
            command,
            workspace_root: "/ws",
            executor: "executionSupervisor",
            proposed_by: &format!("{run_id}-q"),
        })
        .unwrap();
    fx.store
        .finish_tool_call(
            &id,
            &ToolCallEnd {
                git_effects: None,
                state: end,
                output,
                stop_requested: false,
                host_stop: None,
                process: None,
            },
        )
        .unwrap();
    id
}

#[test]
fn discovered_plans_are_versioned_per_task_and_an_unchanged_discovery_keeps_the_latest() {
    let mut fx = fx();
    let run = accept(&mut fx, "r1");
    let other = accept(&mut fx, "r2");

    let first = fx
        .store
        .save_discovered_plan(&run.task_id, &run.turn_id, &items("npm run test"))
        .unwrap();
    assert_eq!(first.version, 1);
    assert_eq!(first.task_id, run.task_id);
    assert_eq!(
        first.origin,
        PlanOrigin::Discovered {
            turn_id: Some(run.turn_id.clone())
        }
    );
    let same = fx
        .store
        .save_discovered_plan(&run.task_id, &run.turn_id, &items("npm run test"))
        .unwrap();
    assert_eq!(same, first, "an unchanged discovery is not a new version");
    let second = fx
        .store
        .save_discovered_plan(&run.task_id, &run.turn_id, &items("pnpm run test"))
        .unwrap();
    assert_eq!(second.version, 2);
    assert_ne!(second.plan_id, first.plan_id);

    assert_eq!(
        fx.store.latest_plan(&run.task_id).unwrap(),
        Some(second.clone())
    );
    assert_eq!(fx.store.plan_for_run("r1").unwrap(), Some(second));
    assert_eq!(fx.store.latest_plan(&other.task_id).unwrap(), None);
    assert_eq!(fx.store.plan_for_run("r2").unwrap(), None);
    assert_eq!(fx.store.plan_for_run("nope").unwrap(), None);
}

#[test]
fn an_adjustment_is_written_only_on_top_of_the_version_the_user_saw() {
    let mut fx = fx();
    let run = accept(&mut fx, "r1");
    fx.store
        .save_discovered_plan(&run.task_id, &run.turn_id, &items("npm run test"))
        .unwrap();

    let adjusted = fx
        .store
        .save_adjusted_plan(
            &run.task_id,
            1,
            "script:test",
            "use TAP",
            &items("npm run tap"),
        )
        .unwrap()
        .unwrap();
    assert_eq!(adjusted.version, 2);
    assert_eq!(
        adjusted.origin,
        PlanOrigin::Adjusted {
            item_key: "script:test".into(),
            reason: "use TAP".into()
        }
    );
    assert_eq!(adjusted.items, items("npm run tap"));

    let stale = fx
        .store
        .save_adjusted_plan(&run.task_id, 1, "script:test", "again", &items("x"))
        .unwrap();
    assert_eq!(stale, None, "version 1 is no longer the latest");
    assert_eq!(fx.store.latest_plan(&run.task_id).unwrap(), Some(adjusted));
}

fn result() -> CheckResult {
    CheckResult {
        outcome: CheckOutcome::AssertionFailed {
            detail: "1 个用例失败".into(),
        },
        conclusion: Conclusion::Failed,
        changed_during: vec![],
        created_during: vec!["coverage/out.json".into()],
        problems: vec![LocatedProblem {
            path: "src/a.ts".into(),
            line: 3,
            column: Some(7),
            message: "boom".into(),
        }],
    }
}

#[test]
fn a_check_is_read_back_with_the_command_execution_and_output_of_its_tool_call() {
    let mut fx = fx();
    let run = accept(&mut fx, "r1");
    let plan = fx
        .store
        .save_discovered_plan(&run.task_id, &run.turn_id, &items("npm run test"))
        .unwrap();
    let (call, output) = finished_call(&mut fx, "r1", "npm run test");
    let manifest = fx.blobs.put(b"{\"files\":{}}", "application/json").unwrap();
    let environment = CheckEnvironment {
        variables: vec![("PATH".into(), "/tools/bin:/usr/bin".into())],
        tools: vec!["node /tools/bin/node".into()],
    };
    let inputs = InputManifest {
        blob_id: manifest.id().to_owned(),
        files: 3,
        unreadable: vec!["secret.txt".into()],
    };
    let unsaved = vec!["src/a.ts".to_owned()];
    let check = NewCheck {
        tool_call_id: &call,
        plan_id: &plan.plan_id,
        item_key: "script:test",
        necessity: Necessity::Required,
        cwd: "/ws",
        environment: &environment,
        inputs_blob: &manifest,
        inputs: &inputs,
        unsaved: &unsaved,
        started_at: 10,
        ended_at: 20,
        result: &result(),
    };
    fx.store.record_check(&check).unwrap();
    assert!(
        fx.store.record_check(&check).is_err(),
        "one piece of evidence per ToolCall"
    );
    let unknown_plan = NewCheck {
        plan_id: "no-such-plan",
        ..check
    };
    assert!(fx.store.record_check(&unknown_plan).is_err());

    let checks = fx.store.checks(&run.task_id).unwrap();
    assert_eq!(checks.len(), 1);
    let evidence = &checks[0];
    assert_eq!(evidence.tool_call_id, call);
    assert_eq!(evidence.run_id, "r1");
    assert_eq!(evidence.plan_version, 1);
    assert_eq!(evidence.item_key, "script:test");
    assert_eq!(evidence.necessity, Necessity::Required);
    assert_eq!(evidence.command, "npm run test");
    assert_eq!(evidence.cwd, "/ws");
    assert_eq!(evidence.environment, environment);
    assert_eq!(evidence.inputs, inputs);
    assert_eq!(evidence.unsaved, unsaved);
    assert_eq!(
        evidence.execution,
        CheckExecution::Exited {
            exit_code: 1,
            signal: None
        }
    );
    assert_eq!(evidence.output_blob.as_deref(), Some(output.id()));
    assert_eq!((evidence.started_at, evidence.ended_at), (10, 20));
    assert_eq!(evidence.result, result());
    assert!(fx.store.checks("other-task").unwrap().is_empty());
}

/// 交出了却没有启动、或结局未知的命令：证据保留 ToolCall 的这一事实与说明，不补造退出码。
#[test]
fn checks_on_commands_that_never_started_or_ended_unknown_keep_that_fact() {
    let mut fx = fx();
    let run = accept(&mut fx, "r1");
    let plan = fx
        .store
        .save_discovered_plan(&run.task_id, &run.turn_id, &items("npm run test"))
        .unwrap();
    let manifest = fx.blobs.put(b"{}", "application/json").unwrap();
    let environment = CheckEnvironment {
        variables: vec![],
        tools: vec![],
    };
    let inputs = InputManifest {
        blob_id: manifest.id().to_owned(),
        files: 0,
        unreadable: vec![],
    };
    let ends = [
        (
            "call_n",
            ToolEnd::NotStarted {
                detail: "命令未能启动：x".into(),
            },
        ),
        (
            "call_u",
            ToolEnd::Unknown {
                detail: "结局未知：y".into(),
            },
        ),
    ];
    for (at, (call, end)) in ends.iter().enumerate() {
        let id = ended_call(&mut fx, "r1", call, "npm run test", end, None);
        fx.store
            .record_check(&NewCheck {
                tool_call_id: &id,
                plan_id: &plan.plan_id,
                item_key: "script:test",
                necessity: Necessity::Required,
                cwd: "/ws",
                environment: &environment,
                inputs_blob: &manifest,
                inputs: &inputs,
                unsaved: &[],
                started_at: at as i64,
                ended_at: at as i64,
                result: &result(),
            })
            .unwrap();
    }
    let executions: Vec<_> = fx
        .store
        .checks(&run.task_id)
        .unwrap()
        .into_iter()
        .map(|c| (c.execution, c.output_blob))
        .collect();
    assert_eq!(
        executions,
        [
            (
                CheckExecution::NotStarted {
                    detail: "命令未能启动：x".into()
                },
                None
            ),
            (
                CheckExecution::Unknown {
                    detail: "结局未知：y".into()
                },
                None
            ),
        ]
    );
}

#[test]
fn the_latest_run_of_a_workspace_names_its_task_and_root() {
    let mut fx = fx();
    assert_eq!(fx.store.latest_run_in(&fx.workspace_id).unwrap(), None);
    accept(&mut fx, "r1");
    let second = accept(&mut fx, "r2");
    assert_eq!(
        fx.store.latest_run_in(&fx.workspace_id).unwrap(),
        Some((second.task_id, "r2".to_owned(), second.workspace_root))
    );
    assert_eq!(fx.store.latest_run_in("elsewhere").unwrap(), None);
}

/// 上一版本的库由当前库撤掉票 67 的迁移得到（其后票 68 的三张表、票 65 给终端表加的列、票 66 的作业表一并去掉；票 65 重建的 `workspace_rule` 原样保留，重做时再重建）：升级后已有记录不变，计划与证据为空，不补造。
#[test]
fn upgrading_from_before_ticket_67_keeps_the_runs_and_starts_without_plans_or_checks() {
    let previous = crate::store::MIGRATIONS
        .iter()
        .position(|sql| sql.contains("-- 票 67："))
        .unwrap();
    let mut old = fx();
    let run = accept(&mut old, "r1");
    old.store.revert_service_price_identity_for_test();
    old.store.inject_failure_for_test(&format!(
        "DROP TABLE exchange_rate; DROP TABLE price_rule;
         ALTER TABLE tool_call DROP COLUMN process_started; ALTER TABLE tool_call DROP COLUMN handed_over_at;
         ALTER TABLE run DROP COLUMN reconciled_at; ALTER TABLE terminal_instance DROP COLUMN process_started;
         ALTER TABLE attempt DROP COLUMN late_usage; ALTER TABLE attempt DROP COLUMN abandoned_at;
         DROP TABLE model_service_change; DROP TABLE model_service; ALTER TABLE model_settings DROP COLUMN service_id;
         ALTER TABLE run DROP COLUMN model_source; ALTER TABLE run DROP COLUMN model_parameters;
         DROP TABLE repair_grant; DROP TABLE verification_gap_acceptance; DROP TABLE verification_confirmation; DROP TABLE verification_check; DROP TABLE verification_plan; DROP TABLE background_job; ALTER TABLE terminal_instance DROP COLUMN run_id; ALTER TABLE terminal_instance DROP COLUMN service_ready_at; ALTER TABLE terminal_instance DROP COLUMN service_address; ALTER TABLE terminal_session DROP COLUMN service_port; PRAGMA user_version = {previous};"
    ));
    let Fx {
        _data: data,
        _project: project,
        store,
        blobs,
        workspace_id,
    } = old;
    drop((store, blobs));
    let area = std::sync::Arc::new(crate::data_area::AppDataArea::reacquire(data.path()).unwrap());
    let (store, _) = CoreStore::open(area.clone()).unwrap();
    let mut fx = Fx {
        _data: data,
        _project: project,
        store,
        blobs: crate::blob_store::BlobStore::new(area),
        workspace_id,
    };

    assert_eq!(
        fx.store.latest_run_in(&fx.workspace_id).unwrap(),
        Some((
            run.task_id.clone(),
            "r1".to_owned(),
            run.workspace_root.clone()
        ))
    );
    assert_eq!(fx.store.latest_plan(&run.task_id).unwrap(), None);
    assert!(fx.store.checks(&run.task_id).unwrap().is_empty());
    let saved = fx
        .store
        .save_discovered_plan(&run.task_id, &run.turn_id, &items("npm run test"))
        .unwrap();
    assert_eq!(saved.version, 1, "the new tables work after the upgrade");
}

// —— 票 68：完成判断中的用户决定与读取 ——

fn requirement_item() -> PlanItem {
    PlanItem {
        key: "requirement".into(),
        kind: CheckKind::Requirement,
        command: None,
        necessity: Necessity::Required,
        reason: "原始需求符合度".into(),
        sources: vec![],
        adjustment: None,
    }
}

fn acceptance(task_id: &str, at: i64) -> durio_protocol::verification::GapAcceptance {
    durio_protocol::verification::GapAcceptance {
        task_id: task_id.into(),
        plan_version: 1,
        reason: "ship the demo; tests later".into(),
        conclusion: Conclusion::Unverified,
        gaps: vec![durio_protocol::verification::ItemJudgment {
            item_key: "script:test".into(),
            kind: CheckKind::Test,
            necessity: Necessity::Required,
            conclusion: Conclusion::Unverified,
            basis: "尚未检查".into(),
            evidence: None,
            stale: vec![],
            held: None,
        }],
        accepted_at: at,
    }
}

fn grant(at: i64) -> durio_protocol::verification::RepairGrant {
    durio_protocol::verification::RepairGrant {
        reason: "one more try".into(),
        added: durio_protocol::verification::RepairBudget {
            rounds: 3,
            minutes: 30,
            model_requests: 20,
        },
        granted_at: at,
    }
}

#[test]
fn confirmations_gap_acceptances_and_repair_grants_are_appended_and_read_back_per_task() {
    let mut fx = fx();
    let run = accept(&mut fx, "r1");
    let other = accept(&mut fx, "r2");
    let plan = fx
        .store
        .save_discovered_plan(&run.task_id, &run.turn_id, &[requirement_item()])
        .unwrap();
    let manifest = fx.blobs.put(b"{\"files\":{}}", "application/json").unwrap();

    let first = fx
        .store
        .record_confirmation(
            &run.task_id,
            &plan.plan_id,
            &requirement_item(),
            "works",
            &manifest,
        )
        .unwrap();
    let second = fx
        .store
        .record_confirmation(
            &run.task_id,
            &plan.plan_id,
            &requirement_item(),
            "still works",
            &manifest,
        )
        .unwrap();
    assert_ne!(first.id, second.id);
    assert_eq!(
        (
            first.item.clone(),
            first.note.as_str(),
            first.inputs_blob.as_str()
        ),
        (requirement_item(), "works", manifest.id())
    );
    assert_eq!(
        fx.store.confirmations(&run.task_id).unwrap(),
        [first, second]
    );
    assert!(fx.store.confirmations(&other.task_id).unwrap().is_empty());
    assert!(
        fx.store
            .record_confirmation(&run.task_id, "no-plan", &requirement_item(), "x", &manifest)
            .is_err()
    );

    fx.store
        .record_gap_acceptance(&plan.plan_id, &acceptance(&run.task_id, 7))
        .unwrap();
    assert_eq!(
        fx.store.gap_acceptances(&run.task_id).unwrap(),
        [acceptance(&run.task_id, 7)]
    );
    let passed = durio_protocol::verification::GapAcceptance {
        conclusion: Conclusion::Passed,
        ..acceptance(&run.task_id, 8)
    };
    assert!(
        fx.store
            .record_gap_acceptance(&plan.plan_id, &passed)
            .is_err(),
        "ending with gaps is never recorded as a pass"
    );
    assert!(fx.store.gap_acceptances(&other.task_id).unwrap().is_empty());

    fx.store
        .record_repair_grant(&run.task_id, &grant(5))
        .unwrap();
    fx.store
        .record_repair_grant(&run.task_id, &grant(9))
        .unwrap();
    assert_eq!(
        fx.store.repair_grants(&run.task_id).unwrap(),
        [grant(5), grant(9)]
    );
    assert!(fx.store.repair_grants(&other.task_id).unwrap().is_empty());
}

#[test]
fn model_requests_restored_paths_and_the_task_scope_are_read_for_the_judgment() {
    let mut fx = fx();
    let run = accept(&mut fx, "r1");
    let other = accept(&mut fx, "r2");
    fx.store
        .conn
        .execute_batch(
            "INSERT INTO model_request VALUES ('q1', 'r1', 1, 'agent', 10);
             INSERT INTO model_request VALUES ('q2', 'r1', 2, 'agent', 20);
             INSERT INTO model_request VALUES ('q3', 'r1', 3, 'agent', 30);
             INSERT INTO model_request VALUES ('q4', 'r2', 1, 'agent', 40);",
        )
        .unwrap();
    assert_eq!(fx.store.model_requests_since(&run.task_id, 20).unwrap(), 2);
    assert_eq!(fx.store.model_requests_since(&run.task_id, 31).unwrap(), 0);
    assert_eq!(fx.store.model_requests_since(&other.task_id, 0).unwrap(), 1);

    let ws = fx.workspace_id.clone();
    fx.store
        .conn
        .execute_batch(&format!(
            "INSERT INTO code_checkpoint (id, workspace_id, root_path, captured_at) VALUES ('cp', '{ws}', '/ws', 1);
             INSERT INTO change_batch VALUES ('b', 'r1', 1, '{ws}', 'released', 'cp', 1, 2, NULL, NULL);
             INSERT INTO checkpoint_restore VALUES ('x', 'b', 'batch', 'holdBatch', 'cp', 5, 9);
             INSERT INTO restore_item VALUES ('x', 0, 'src/a.js', '{{\"kind\":\"modified\"}}', '{{}}', '{{}}', '{{\"outcome\":\"restored\"}}', 8);
             INSERT INTO restore_item VALUES ('x', 1, 'src/c.js', '{{\"kind\":\"renamed\",\"from\":\"src/old.js\"}}', '{{}}', '{{}}', '{{\"outcome\":\"restored\"}}', 8);
             INSERT INTO restore_item VALUES ('x', 2, 'src/held.js', '{{\"kind\":\"modified\"}}', '{{}}', '{{}}', '{{\"outcome\":\"untouched\",\"detail\":\"held\"}}', 8);
             INSERT INTO restore_item VALUES ('x', 3, 'src/w.js', '{{\"kind\":\"modified\"}}', '{{}}', '{{}}', NULL, NULL);
             INSERT INTO restore_item VALUES ('x', 4, 'src/u.js', '{{\"kind\":\"modified\"}}', '{{}}', '{{}}', '{{\"outcome\":\"unknown\",\"detail\":\"?\"}}', 8);"
        ))
        .unwrap();
    assert_eq!(
        fx.store.restored_paths(&ws).unwrap(),
        [
            ("src/a.js".to_owned(), 8),
            ("src/c.js".to_owned(), 8),
            ("src/old.js".to_owned(), 8),
            ("src/u.js".to_owned(), 8),
            ("src/w.js".to_owned(), 5),
        ],
        "restored, renamed back (both ends) and unknown outcomes; untouched items are not"
    );
    assert!(fx.store.restored_paths("elsewhere").unwrap().is_empty());

    assert_eq!(
        fx.store.task_scope(&run.task_id).unwrap(),
        Some((ws.clone(), run.workspace_root.clone(), true))
    );
    fx.store
        .finish_run(
            "r1",
            &durio_protocol::app::RunStatus::Completed,
            Some("done"),
        )
        .unwrap();
    assert_eq!(
        fx.store.task_scope(&run.task_id).unwrap(),
        Some((ws, run.workspace_root.clone(), false))
    );
    assert_eq!(fx.store.task_scope("no-task").unwrap(), None);
}

/// 上一版本的库由当前库撤掉票 68 的迁移得到（其后票 65 给终端表加的列一并去掉，`workspace_rule` 重做时再重建）：升级后已有计划不变，用户决定为空，不补造；新表随即可用。
#[test]
fn upgrading_from_before_ticket_68_keeps_the_plans_and_starts_without_decisions() {
    let previous = crate::store::MIGRATIONS
        .iter()
        .position(|sql| sql.contains("-- 票 68："))
        .unwrap();
    let mut old = fx();
    let run = accept(&mut old, "r1");
    let plan = old
        .store
        .save_discovered_plan(&run.task_id, &run.turn_id, &[requirement_item()])
        .unwrap();
    old.store.revert_service_price_identity_for_test();
    old.store.inject_failure_for_test(&format!(
        "DROP TABLE exchange_rate; DROP TABLE price_rule;
         ALTER TABLE tool_call DROP COLUMN process_started; ALTER TABLE tool_call DROP COLUMN handed_over_at;
         ALTER TABLE run DROP COLUMN reconciled_at; ALTER TABLE terminal_instance DROP COLUMN process_started;
         ALTER TABLE attempt DROP COLUMN late_usage; ALTER TABLE attempt DROP COLUMN abandoned_at;
         DROP TABLE model_service_change; DROP TABLE model_service; ALTER TABLE model_settings DROP COLUMN service_id;
         ALTER TABLE run DROP COLUMN model_source; ALTER TABLE run DROP COLUMN model_parameters;
         DROP TABLE repair_grant; DROP TABLE verification_gap_acceptance; DROP TABLE verification_confirmation; DROP TABLE background_job; ALTER TABLE terminal_instance DROP COLUMN run_id; ALTER TABLE terminal_instance DROP COLUMN service_ready_at; ALTER TABLE terminal_instance DROP COLUMN service_address; ALTER TABLE terminal_session DROP COLUMN service_port; PRAGMA user_version = {previous};"
    ));
    let Fx {
        _data: data,
        _project: project,
        store,
        blobs,
        workspace_id,
    } = old;
    drop((store, blobs));
    let area = std::sync::Arc::new(crate::data_area::AppDataArea::reacquire(data.path()).unwrap());
    let (store, _) = CoreStore::open(area.clone()).unwrap();
    let mut fx = Fx {
        _data: data,
        _project: project,
        store,
        blobs: crate::blob_store::BlobStore::new(area),
        workspace_id,
    };

    assert_eq!(fx.store.latest_plan(&run.task_id).unwrap(), Some(plan));
    assert!(fx.store.confirmations(&run.task_id).unwrap().is_empty());
    assert!(fx.store.gap_acceptances(&run.task_id).unwrap().is_empty());
    assert!(fx.store.repair_grants(&run.task_id).unwrap().is_empty());
    fx.store
        .record_repair_grant(&run.task_id, &grant(1))
        .unwrap();
    assert_eq!(fx.store.repair_grants(&run.task_id).unwrap(), [grant(1)]);
}

/// 票 130（裁定第 5 条）：共享 Task 里清除一个 Run，带缺口结束保留当时的决定；它采用的证据是这个 Run 的 ToolCall
/// 时，证据改为空，并在该缺口的失效原因里写明证据已彻底清除。
#[test]
fn a_gap_acceptance_keeps_its_decision_when_its_evidence_run_is_erased() {
    use crate::store::{Continuation, Erasing, TurnInput};
    let mut fx = fx();
    let first = accept(&mut fx, "r1");
    let workspace_id = fx.workspace_id.clone();
    fx.store
        .finish_run("r1", &durio_protocol::app::RunStatus::Completed, None)
        .unwrap();
    let second = fx
        .store
        .accept_run_once(
            crate::store::NewRun {
                run_id: "r2",
                workspace_id: &workspace_id,
                input: "say hi again",
                binding: &crate::store::runs::tests::binding("r2"),
            },
            &TurnInput {
                task: Some(Continuation {
                    task_id: &first.task_id,
                    last_turn: &first.turn_id,
                }),
                ..TurnInput::default()
            },
            &crate::store::CommandReceipt {
                scope: "startRun",
                key: "r2",
                content_sha256: "r2",
            },
        )
        .unwrap();
    assert_eq!(second.task_id, first.task_id);
    let plan = fx
        .store
        .save_discovered_plan(&first.task_id, &first.turn_id, &items("npm test"))
        .unwrap();
    let (call, _) = finished_call(&mut fx, "r2", "npm test");
    fx.store
        .finish_run("r2", &durio_protocol::app::RunStatus::Completed, None)
        .unwrap();
    let mut ended = acceptance(&first.task_id, 7);
    ended.gaps[0].evidence = Some(call.clone());
    ended.gaps[0].conclusion = Conclusion::Failed;
    ended.conclusion = Conclusion::Failed;
    fx.store
        .record_gap_acceptance(&plan.plan_id, &ended)
        .unwrap();

    fx.store
        .erase_runs(
            &["r2".to_string()],
            &std::collections::HashMap::new(),
            9,
            Erasing::Erase { whole: true },
            |_| Ok(()),
        )
        .unwrap();
    let mut expected = ended.clone();
    expected.gaps[0].evidence = None;
    expected.gaps[0].stale = vec![crate::store::ERASED_EVIDENCE.to_owned()];
    assert_eq!(
        fx.store.gap_acceptances(&first.task_id).unwrap(),
        [expected]
    );
}
