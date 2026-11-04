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
            turn_id: run.turn_id.clone()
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

/// 上一版本的库由当前库撤掉票 67 的迁移得到：升级后已有记录不变，计划与证据为空，不补造。
#[test]
fn upgrading_from_before_ticket_67_keeps_the_runs_and_starts_without_plans_or_checks() {
    let previous = crate::store::MIGRATIONS
        .iter()
        .position(|sql| sql.contains("-- 票 67："))
        .unwrap();
    let mut old = fx();
    let run = accept(&mut old, "r1");
    old.store.inject_failure_for_test(&format!(
        "DROP TABLE verification_check; DROP TABLE verification_plan; PRAGMA user_version = {previous};"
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
