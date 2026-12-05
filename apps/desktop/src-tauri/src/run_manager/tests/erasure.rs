//! 票 130：追踪彻底清除。经真实 Gateway 内的真实 Pi SDK、宿主中继与执行监督器对假上游运行带审批、工具调用与改动
//! 批次的 Run，再彻底清除：原始记录、统计贡献、批次与检查点删除，只属于它们的 Turn／Session／Task 删除，仍被别的
//! Run 引用的保留；写一条只含范围与时间的历史缺口；保存的规则、工具链、模型服务、价格与项目文件不变。

use std::collections::BTreeMap;
use std::path::Path;

use durio_protocol::app::RunSelection;

use super::approvals::Outside;
use super::*;
use crate::trace_cleanup::TraceCleanup;

/// 彻底清除不能改动的表：Workspace 与项目、工具链登记、模型服务配置、价格版本。
const KEPT_TABLES: [&str; 11] = [
    "project",
    "workspace",
    "workspace_rule_set",
    "toolchain_tool",
    "toolchain_resource",
    "model_settings",
    "model_service",
    "model_service_change",
    "price_rule",
    "exchange_rate",
    "price_book_clock",
];

/// 清除最后一个 Run 之后应当一行不剩的表。
const RUN_TABLES: [&str; 20] = [
    "run",
    "turn",
    "turn_context",
    "session",
    "task",
    "agent_instance",
    "model_request",
    "attempt",
    "tool_call_proposal",
    "tool_call",
    "tool_step",
    "approval",
    "run_event",
    "run_event_gap",
    "change_batch",
    "change_batch_result",
    "change_acceptance",
    "code_checkpoint",
    "checkpoint_entry",
    "verification_plan",
];

impl Fx {
    fn erasure(&self) -> TraceCleanup {
        TraceCleanup::new(
            self.store.clone(),
            self.panel_parts.2.clone(),
            self.area.clone(),
        )
    }

    /// 在 `outside` 的 Workspace 里继续 `task_id`。
    async fn continue_in(&self, outside: &Outside, task_id: &str, input: &str) -> RunDetail {
        let submission = TurnSubmission {
            task_id: Some(task_id.to_owned()),
            ..new_turn(&outside.workspace_id, input, &key())
        };
        let Ok(RunAcceptance::Accepted { run, .. }) = self.manager.start_run(&submission) else {
            panic!("accepted");
        };
        self.finished(&run.id).await
    }

    /// 接受这个 Run 每个批次的全部改动：不再待审阅。批次结果在 Run 结束之后才记下，先等它。
    async fn accept_all(&self, detail: &RunDetail) {
        self.wait_workspace_idle(&detail.run.workspace_id).await;
        let review = crate::review::Review::new(self.store.clone(), self.panel_parts.2.clone());
        for batch in &detail.change_batches {
            let mut files = vec![];
            for _ in 0..400 {
                let read = review.batch_review(&batch.id).unwrap().unwrap();
                if read.result.is_some() {
                    files = read.files;
                    break;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
            assert!(!files.is_empty(), "batch {} has its result", batch.id);
            let outcome = review
                .accept(&durio_protocol::app::AcceptChanges {
                    batch_id: batch.id.clone(),
                    scope: durio_protocol::app::AcceptScope::Batch,
                    files: files.iter().map(crate::review::tests::shown_file).collect(),
                })
                .unwrap();
            assert!(
                matches!(outcome, durio_protocol::app::AcceptOutcome::Accepted { .. }),
                "{outcome:?}"
            );
        }
    }

    fn dump(&self, table: &str) -> String {
        self.store.lock().unwrap().table_dump_for_test(table)
    }

    fn holding(&self, id: &str) -> Vec<(String, String)> {
        self.store.lock().unwrap().rows_holding_for_test(id)
    }
}

/// 一个 Run 的记录带着的身份：Run、Turn、模型请求、Attempt、ToolCall、审批、批次与基线检查点。
fn identities(detail: &RunDetail) -> Vec<String> {
    let mut ids = vec![detail.run.id.clone(), detail.run.turn_id.clone()];
    for request in &detail.model_requests {
        ids.push(request.id.clone());
        ids.extend(request.attempts.iter().map(|a| a.id.clone()));
    }
    ids.extend(detail.tool_calls.iter().map(|t| t.id.clone()));
    ids.extend(detail.approvals.iter().map(|a| a.id.clone()));
    for batch in &detail.change_batches {
        ids.push(batch.id.clone());
        ids.extend(batch.baseline.iter().map(|b| b.checkpoint_id.clone()));
    }
    ids
}

/// Workspace 下的全部文件与内容。
fn files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else {
                found.insert(path.clone(), std::fs::read(&path).unwrap());
            }
        }
    }
    found
}

#[tokio::test]
async fn erasing_runs_deletes_their_records_and_batches_keeps_what_others_share_and_leaves_a_gap() {
    let fx = fx().await;
    let outside = fx.outside();
    // A：越界写入经批准并保存为规则；B 继续同一 Task 并改动 Workspace；C 是另一个目标。
    // 每个 Run 结束后接受它的改动（接受的是它自己写下的版本），批次不再待审阅。
    let (a, _) = fx
        .approved_in(&outside, "durio-fake:outside-write", true)
        .await;
    let a = fx.finished(&a.id).await;
    fx.accept_all(&a).await;
    let b = fx
        .continue_in(&outside, &a.run.task_id, "durio-fake:shell-ok")
        .await;
    fx.accept_all(&b).await;
    let c = fx.start_in(&outside, "durio-fake:shell-ok");
    let c = fx.finished(&c.id).await;
    fx.accept_all(&c).await;
    assert!(!a.approvals.is_empty() && !a.tool_calls.is_empty(), "{a:?}");
    assert!(!b.change_batches.is_empty(), "{b:?}");
    assert!(!c.change_batches.is_empty(), "{c:?}");
    let [a, b, c] = [&a, &b, &c].map(|r| fx.manager.run_detail(&r.run.id).unwrap().unwrap());
    let rules = fx.manager.workspace_rules(&outside.workspace_id).unwrap();
    let kept: Vec<_> = KEPT_TABLES.iter().map(|t| fx.dump(t)).collect();
    let project = files(&outside.workspace);

    let erased = fx
        .erasure()
        .erase(
            &outside.workspace_id,
            &RunSelection::Runs {
                run_ids: vec![a.run.id.clone(), c.run.id.clone()],
            },
            &Default::default(),
        )
        .unwrap();
    let mut gone = erased.erased.clone();
    gone.sort();
    let mut picked = vec![a.run.id.clone(), c.run.id.clone()];
    picked.sort();
    assert_eq!(gone, picked);
    assert!(erased.skipped.is_empty(), "{erased:?}");

    // 原始记录、统计贡献、批次与检查点都删除；只有提交回执仍按幂等键去重（裁定第 7 条）。
    for run in [&a, &c] {
        assert_eq!(fx.manager.run_detail(&run.run.id).unwrap(), None);
        for id in identities(run) {
            let left: Vec<_> = fx
                .holding(&id)
                .into_iter()
                .filter(|(table, _)| table != "command_receipt")
                .collect();
            assert_eq!(left, vec![], "nothing holds {id} any more");
        }
    }
    // C 的 Task 与 Session 只属于它；A 的仍被 B 引用。
    for id in [&c.run.task_id, &c.run.session_id] {
        assert_eq!(fx.holding(id), vec![], "{id} went with C");
    }
    assert!(!fx.holding(&a.run.task_id).is_empty(), "B keeps the task");
    assert_eq!(
        serde_json::to_value(fx.manager.run_detail(&b.run.id).unwrap().unwrap()).unwrap(),
        serde_json::to_value(&b).unwrap(),
        "the run sharing the task is untouched"
    );
    let listed = fx
        .store
        .lock()
        .unwrap()
        .run_page(&outside.workspace_id, None)
        .unwrap();
    assert_eq!(
        listed
            .runs
            .iter()
            .map(|r| r.id.as_str())
            .collect::<Vec<_>>(),
        [b.run.id.as_str()],
        "the erased runs leave the list"
    );

    // 一条历史缺口：只含范围与时间。
    let gaps = fx
        .store
        .lock()
        .unwrap()
        .workspace_history_gaps(&outside.workspace_id)
        .unwrap();
    let [gap] = &gaps[..] else {
        panic!("one gap: {gaps:?}");
    };
    let mut tasks = vec![a.run.task_id.clone(), c.run.task_id.clone()];
    tasks.sort();
    assert_eq!(gap.task_ids, tasks);
    assert_eq!((gap.from, gap.to), (a.run.accepted_at, c.run.accepted_at));
    let shown = serde_json::to_value(gap).unwrap();
    assert_eq!(
        shown.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["erasedAt", "from", "taskIds", "to", "workspaceId"],
        "no amounts or content: {shown}"
    );
    assert_eq!(
        fx.store
            .lock()
            .unwrap()
            .task_history_gaps(&b.run.task_id)
            .unwrap(),
        gaps,
        "the surviving task's totals are incomplete"
    );

    // 保存的规则、工具链、模型服务、价格与项目文件不变；规则只是不再指向被删的审批，仍然生效。
    assert_eq!(
        KEPT_TABLES.iter().map(|t| fx.dump(t)).collect::<Vec<_>>(),
        kept
    );
    assert_eq!(files(&outside.workspace), project);
    let after = fx.manager.workspace_rules(&outside.workspace_id).unwrap();
    let without_source = |r: &durio_protocol::app::WorkspaceRules| {
        let mut r = r.clone();
        r.rules.iter_mut().for_each(|rule| rule.approval_id = None);
        r
    };
    assert_eq!(after, without_source(&rules));
    assert_eq!(after.rules.len(), 1);
    let d = fx.start_in(&outside, "durio-fake:outside-write");
    let d = fx.finished(&d.id).await;
    assert_eq!(d.approvals, [], "the saved rule still applies");
    assert_eq!(outside.written().as_deref(), Some("wrote\nwrote\n"));
    fx.accept_all(&d).await;
    let project = files(&outside.workspace);

    // 清除其余的 Run：Task、Session、批次与检查点一行不剩。
    fx.erasure()
        .erase(
            &outside.workspace_id,
            &RunSelection::Runs {
                run_ids: vec![b.run.id.clone(), d.run.id.clone()],
            },
            &Default::default(),
        )
        .unwrap();
    for table in RUN_TABLES {
        assert_eq!(
            fx.store.lock().unwrap().row_count_for_test(table),
            0,
            "{table} is empty once every run is erased"
        );
    }
    assert_eq!(files(&outside.workspace), project);
    fx.shutdown().await;
}

/// 裁定第 3、5、7 条：共享 Task 里清除后一个 Run，Task 的计划版本保留，来源 Turn 为空、仍读作自动发现；
/// 各版本需求来源里它的输入换成占位，前一个 Turn 的输入不动；同一幂等键再提交时告知原操作已彻底清除，不再派发。
#[tokio::test]
async fn erasing_a_turn_of_a_shared_task_keeps_its_plans_without_that_input_and_a_retried_start_is_told()
 {
    use durio_protocol::verification::PlanOrigin;
    let fx = fx().await;
    let first = fx.start("SYNTHETIC_FIRST_ASK durio-fake:reply-only");
    let first = fx.finished(&first.id).await;
    let second = TurnSubmission {
        task_id: Some(first.run.task_id.clone()),
        ..new_turn(
            &fx.workspace_id,
            "SYNTHETIC_SECOND_ASK durio-fake:reply-only",
            &key(),
        )
    };
    let Ok(RunAcceptance::Accepted { run, .. }) = fx.manager.start_run(&second) else {
        panic!("accepted");
    };
    let run = fx.finished(&run.id).await.run;
    let task = run.task_id.clone();
    let plan = |fx: &Fx| {
        fx.store
            .lock()
            .unwrap()
            .latest_plan(&task)
            .unwrap()
            .unwrap()
    };
    let before = plan(&fx);
    assert_eq!(
        before.origin,
        PlanOrigin::Discovered {
            turn_id: Some(run.turn_id.clone())
        }
    );
    let requirement = |p: &durio_protocol::verification::VerificationPlan| -> Vec<String> {
        p.items
            .iter()
            .find(|i| i.key == "requirement")
            .unwrap()
            .sources
            .iter()
            .map(|s| s.excerpt.clone())
            .collect()
    };
    assert_eq!(
        requirement(&before),
        [
            "SYNTHETIC_FIRST_ASK durio-fake:reply-only",
            "SYNTHETIC_SECOND_ASK durio-fake:reply-only"
        ]
    );

    fx.erasure()
        .erase(
            &fx.workspace_id,
            &RunSelection::Runs {
                run_ids: vec![run.id.clone()],
            },
            &Default::default(),
        )
        .unwrap();
    let after = plan(&fx);
    assert_eq!(
        (after.plan_id.as_str(), after.version, &after.origin),
        (
            before.plan_id.as_str(),
            before.version,
            &PlanOrigin::Discovered { turn_id: None }
        ),
        "the version stays, discovered by a turn that is gone"
    );
    assert_eq!(
        requirement(&after),
        [
            "SYNTHETIC_FIRST_ASK durio-fake:reply-only",
            crate::store::ERASED_INPUT
        ]
    );
    let all = fx.dump("verification_plan");
    assert!(
        !all.contains("SYNTHETIC_SECOND_ASK"),
        "no version keeps it: {all}"
    );
    assert!(fx.manager.run_detail(&first.run.id).unwrap().is_some());

    let retried = fx.manager.start_run(&second).unwrap();
    assert_eq!(
        retried,
        RunAcceptance::Erased {
            run_id: run.id.clone()
        }
    );
    assert_eq!(
        fx.store.lock().unwrap().task_runs(&task).unwrap().len(),
        1,
        "nothing is dispatched again"
    );
    fx.shutdown().await;
}
