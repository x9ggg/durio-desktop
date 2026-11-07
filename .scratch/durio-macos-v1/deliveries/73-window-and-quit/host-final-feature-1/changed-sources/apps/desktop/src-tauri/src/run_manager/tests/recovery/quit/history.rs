//! Proposed child of recovery::quit. Existing72 synthetic historical sources only; no historical process is started.
use super::*;
use durio_protocol::lifecycle::{QuitResourceKind, QuitResourceState};

pub(super) async fn connected_gateway(host: &Host) -> durio_platform::ProcessIdentity {
    let mut status = host.gateway_status.clone();
    let update = tokio::time::timeout(
        Duration::from_secs(20),
        status.wait_for(|update| matches!(update.status, GatewayStatus::Connected { .. })),
    )
    .await
    .unwrap()
    .unwrap()
    .clone();
    let GatewayStatus::Connected { pid, .. } = update.status else {
        unreachable!()
    };
    identity(pid)
}

pub(super) async fn normal_history_host_shutdown(
    host: &Host,
    gateway: durio_platform::ProcessIdentity,
) -> crate::host::ShutdownReport {
    let report = host.shutdown().await;
    assert!(
        report.gateway.problems().is_empty(),
        "actual current Gateway cleanup: {report:?}"
    );
    assert!(
        report.supervisors.problems().is_empty(),
        "actual current self-check/supervisor cleanup: {report:?}"
    );
    assert!(
        report
            .gateway
            .outcomes
            .iter()
            .any(|outcome| outcome.pid == gateway.pid)
    );
    assert!(
        !durio_platform::current()
            .running_process(gateway.pid)
            .unwrap()
            .is_some_and(|now| now.identity == gateway),
        "the captured current Gateway identity remains after normal shutdown"
    );
    report
}

#[tokio::test]
async fn a_quit_review_keeps_an_unreleased_recovered_unknown_tool_visible_as_unresolved() {
    let data = tempfile::tempdir().unwrap();
    let exec = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    let root = project.path().canonicalize().unwrap();
    left_running(data.path(), &root, None);
    let host = reopen(data.path(), exec.path()).await;
    let gateway = connected_gateway(&host).await;
    let before = host.runs.run_detail("r").unwrap().unwrap();
    let original = before.tool_calls[0].clone();
    let reviewed = host.request_quit().unwrap();
    host.cancel_quit(reviewed.id.as_deref().unwrap()).unwrap();
    let report = normal_history_host_shutdown(&host, gateway).await;
    let after = host.runs.run_detail("r").unwrap().unwrap();

    assert!(
        matches!(original.state, ToolCallState::Unknown { .. })
            && matches!(original.collection, Some(ProcessCollection::Pending { .. })),
        "actual72 reopen source produces unknown persistent outcome, not a running command"
    );
    assert!(
        matches!(
            after.tool_calls[0].collection,
            Some(ProcessCollection::Pending { .. })
        ) && after.tool_calls[0].user_release.is_none(),
        "read-only review cannot invent OS collection or automatically apply72-A"
    );
    assert!(
        report
            .problems
            .iter()
            .any(|problem| problem.contains("仍有执行资源收束未确认"))
            && !std::fs::read(data.path().join("exit.marker"))
                .unwrap()
                .is_empty(),
        "unknown persistent fact remains abnormal independently of current children ending"
    );
    assert!(
        reviewed
            .resources
            .iter()
            .any(|resource| resource.kind == QuitResourceKind::ToolCall
                && resource.id == original.id
                && resource.state == QuitResourceState::Unresolved
                && resource.workspace_root.as_deref() == Some(root.to_str().unwrap())),
        "review must retain the actual recovered unknown tool as unresolved, not omit it or call it live: {reviewed:?}"
    );
}

#[tokio::test]
async fn an_explicitly_released_pending_history_is_not_promoted_back_to_current_live_quit_work() {
    let data = tempfile::tempdir().unwrap();
    let exec = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    let root = project.path().canonicalize().unwrap();
    left_running(data.path(), &root, None);
    let host = reopen(data.path(), exec.path()).await;
    let gateway = connected_gateway(&host).await;
    let mut ready = None;
    for _ in 0..400 {
        ready = host
            .runs
            .process_recoveries("r")
            .unwrap()
            .into_iter()
            .find(|item| item.can_confirm);
        if ready.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let item = ready.expect("actual historical recovery can receive explicit user fact");
    host.runs
        .confirm_process_release(&durio_protocol::recovery::ConfirmProcessRelease {
            recovery_id: item.id,
            run_id: item.run_id,
            target: item.target,
            processes_stopped: true,
            note: "Synthetic history; no historical process was started; explicit72-A test fact"
                .into(),
        })
        .unwrap();
    let reviewed = host.request_quit().unwrap();
    host.cancel_quit(reviewed.id.as_deref().unwrap()).unwrap();
    let report = normal_history_host_shutdown(&host, gateway).await;
    let after = host.runs.run_detail("r").unwrap().unwrap();
    let original = &after.tool_calls[0];

    assert!(
        report.problems.is_empty()
            && std::fs::read(data.path().join("exit.marker"))
                .unwrap()
                .is_empty(),
        "actual applicable user release permits clean exit independently of OS status: {report:?}"
    );
    assert!(
        matches!(original.state, ToolCallState::Unknown { .. })
            && matches!(original.collection, Some(ProcessCollection::Pending { .. }))
            && original
                .user_release
                .as_ref()
                .is_some_and(|release| release.applies),
        "72-A keeps the distinct actual user fact and Pending OS history"
    );
    assert!(
        !reviewed.resources.iter().any(
            |resource| resource.id == original.id && resource.state != QuitResourceState::Ended
        ),
        "applicable released history must not be promoted to current active/stopping/unresolved quit work: {reviewed:?}"
    );
}

mod unresolved;
