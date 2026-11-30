//! 票 71：重开后查询历史。经真实 Gateway 内的真实 Pi SDK 与宿主中继对假上游运行一次带附件、说明文件与工具调用的
//! Run，再以同一份数据在新的宿主里重开：Gateway 起不来、没有模型服务（离线）、Run 的中继 token 已失效，历史仍按
//! 核心库与 Blob 库读回，不随工作区里后来的改动而变。

use durio_protocol::app::{AttachmentRequest, ContextState};

use super::*;
use crate::host::{Host, Launched};

/// 把数据区复制到 `to`（只复制普通文件；控制 socket 之类随原进程失效的不复制），作为下一次启动看到的数据。
fn copy_area(from: &std::path::Path, to: &std::path::Path) {
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let (kind, target) = (entry.file_type().unwrap(), to.join(entry.file_name()));
        if kind.is_dir() {
            std::fs::create_dir_all(&target).unwrap();
            copy_area(&entry.path(), &target);
        } else if kind.is_file() {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// 离线：Gateway 的运行时不存在，启动即失败。
fn offline(area: Arc<AppDataArea>) -> GatewayLaunch {
    let program = area.root().join("no-such/node");
    GatewayLaunch {
        program,
        ..GatewayLaunch::development(area)
    }
}

#[tokio::test]
async fn history_reads_back_after_a_restart_while_offline_and_later_edits_change_none_of_it() {
    let fx = fx().await;
    std::fs::write(fx.workspace.join("AGENTS.md"), "SYNTHETIC_RULE_V1\n").unwrap();
    std::fs::write(fx.workspace.join("notes.md"), "SYNTHETIC_NOTES_V1").unwrap();
    let submission = TurnSubmission {
        attachments: vec![AttachmentRequest::File {
            path: "notes.md".into(),
            workspace_id: None,
        }],
        ..new_turn(&fx.workspace_id, "durio-fake:shell-ok", &key())
    };
    let Ok(RunAcceptance::Accepted { run, .. }) = fx.manager.start_run(&submission) else {
        panic!("accepted");
    };
    let detail = fx.finished(&run.id).await;
    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    let attempts = Fx::attempts(&detail);
    assert_eq!(attempts.len(), 2, "one request before the tool, one after");
    let [tool] = &detail.tool_calls[..] else {
        panic!("one ToolCall: {detail:?}");
    };
    let sent: Vec<i64> = detail
        .turn
        .context
        .clone()
        .unwrap()
        .into_iter()
        .filter(|item| matches!(item.state, ContextState::Sent { .. }))
        .map(|item| item.ordinal)
        .collect();
    let read = |manager: &RunManager| {
        let records: Vec<_> = attempts
            .iter()
            .map(|a| manager.attempt_records(&a.id).unwrap())
            .collect();
        let context: Vec<_> = sent
            .iter()
            .map(|ordinal| manager.context_content(&run.id, *ordinal).unwrap())
            .collect();
        (
            records,
            manager.tool_call_records(&tool.id).unwrap(),
            context,
        )
    };
    let before = read(&fx.manager);
    assert!(
        before
            .0
            .iter()
            .all(|r| r.request.is_some() && r.response.is_some()),
        "{:?}",
        before.0
    );
    assert!(before.1.output.is_some() && before.1.model_view.is_some());
    for sent in ["SYNTHETIC_RULE_V1\n", "SYNTHETIC_NOTES_V1"] {
        assert!(before.2.contains(&Some(sent.into())), "{:?}", before.2);
    }
    assert_eq!(
        fx.manager.relay.token_for_test(&run.id),
        None,
        "the run's relay token ended with the run"
    );
    let runs = fx.manager.runs().unwrap();

    // 之后工作区里的说明与附件都变了；数据原样交给下一次启动，本次宿主随即退出。
    std::fs::write(fx.workspace.join("AGENTS.md"), "SYNTHETIC_RULE_V2\n").unwrap();
    std::fs::write(fx.workspace.join("notes.md"), "SYNTHETIC_NOTES_V2").unwrap();
    let next = tempfile::tempdir().unwrap();
    copy_area(&fx.data, next.path());
    fx.shutdown().await;

    let Launched::Ready(host) = Host::start(
        Arc::new(AppDataArea::acquire(next.path()).unwrap()),
        offline,
        SupervisorLaunch::development(next.path().join("cache/exec")),
        crate::model_service::ModelSources::unconfigured(),
        Box::new(|_| {}),
    )
    .await
    .unwrap() else {
        panic!("a ready store starts the host");
    };
    let mut status = host.runs.gateway.status();
    let failed = tokio::time::timeout(
        Duration::from_secs(20),
        status.wait_for(|u| matches!(u.status, GatewayStatus::Failed { .. })),
    )
    .await;
    assert!(failed.is_ok(), "the reopened host has no Gateway");

    assert_eq!(host.runs.runs().unwrap(), runs, "Session／Task／Turn／Run");
    assert_eq!(
        host.runs.run_detail(&run.id).unwrap().unwrap(),
        detail,
        "binding, model requests and attempts, tool calls and the turn context"
    );
    assert_eq!(
        read(&host.runs),
        before,
        "requests, responses, the full tool output, what the model was given and the sent context"
    );
    host.shutdown().await;
}

/// 票 71（Q1 裁定 A）：经真实 Pi 与中继，上游在首个 `response.completed` 之后又重复、修正了它并再报一次 usage：
/// Run 照常完成，终值与状态取首个终止事件，迟到的两份另存为迟到报告（与终值相同的重复不计）。
#[tokio::test]
async fn usage_arriving_after_the_first_completion_is_kept_as_late_reports_through_pi() {
    let fx = fx().await;
    let run = fx.start("durio-fake:late-usage");
    let detail = fx.finished(&run.id).await;

    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    let [attempt] = &Fx::attempts(&detail)[..] else {
        panic!("one attempt: {detail:?}");
    };
    assert_eq!(attempt.state, AttemptState::Completed);
    let last = attempt.usage.final_report.clone().unwrap();
    assert_eq!(
        (last.output_tokens, last.total_tokens),
        (Some(3), Some(8)),
        "the first completion is the final report"
    );
    let late = attempt.usage.late.clone().expect("late reports are kept");
    let raw: serde_json::Value = serde_json::from_str(&late.raw).unwrap();
    assert_eq!(
        raw,
        serde_json::json!([
            { "source": "response.completed", "usage": { "output_tokens": 4, "total_tokens": 9 } },
            { "source": "response.in_progress", "usage": { "output_tokens": 6 } }
        ])
    );
    fx.shutdown().await;
}
