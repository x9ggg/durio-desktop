//! 73: real recovered unresolved facts stay distinct from explicit72-A user releases.
use super::*;
use durio_protocol::app::{AttemptState, AttemptUsage, RequestRecord, ResponseRecord};
use durio_protocol::terminal::{TerminalInstanceView, TerminalState};

mod marker;

fn actual_instance(host: &Host) -> TerminalInstanceView {
    host.runs
        .store()
        .unwrap()
        .terminal_instance("i")
        .unwrap()
        .unwrap()
        .view
        .instance
}

#[tokio::test]
async fn a_quit_review_keeps_recovered_instances_visible_as_unresolved_without_calling_them_live() {
    let mut observations = Vec::new();
    for owner in ["user", "run", "job"] {
        let data = tempfile::tempdir().unwrap();
        let exec = tempfile::tempdir().unwrap();
        let project = tempfile::tempdir().unwrap();
        let root = project.path().canonicalize().unwrap();
        // Existing72 typed persistent source; no historical process/command is launched.
        left_instance(data.path(), &root, owner, false);
        let host = reopen(data.path(), exec.path()).await;
        let gateway = connected_gateway(&host).await;
        let before = actual_instance(&host);
        let reviewed = host.request_quit().unwrap();
        host.cancel_quit(reviewed.id.as_deref().unwrap()).unwrap();
        let report = normal_history_host_shutdown(&host, gateway).await;
        let after = actual_instance(&host);
        let marker_kept = !std::fs::read(data.path().join("exit.marker"))
            .unwrap()
            .is_empty();
        observations.push((owner, root, before, after, reviewed, report, marker_kept));
    }
    // All normal current Host/Child cleanup and captured Gateway identity audits run first.
    for (owner, root, before, after, reviewed, report, marker_kept) in observations {
        assert!(
            matches!(before.state, TerminalState::Lost { .. })
                && before.ended_at.is_some()
                && before.leader.is_none()
                && matches!(before.collection, Some(ProcessCollection::Pending { .. })),
            "existing72 source is ended-but-unknown/Pending, never a new live command: owner={owner}, {before:?}"
        );
        assert_eq!(
            after, before,
            "read-only review/cancel does not fabricate stop, OS collection, or72-A release"
        );
        assert!(after.stop_requested_at.is_none() && after.user_release.is_none());
        assert!(
            marker_kept
                && report
                    .problems
                    .iter()
                    .any(|problem| problem.contains("仍有执行资源收束未确认")),
            "historical Pending is independent of actual current Child cleanup: {report:?}"
        );
        let (kind, id) = if owner == "job" {
            (QuitResourceKind::BackgroundJob, "j")
        } else {
            (QuitResourceKind::Terminal, "i")
        };
        assert!(
            reviewed
                .resources
                .iter()
                .any(|resource| resource.kind == kind
                    && resource.id == id
                    && resource.workspace_root.as_deref() == Some(root.to_str().unwrap())
                    && resource.state == QuitResourceState::Unresolved),
            "review cannot omit ended-but-uncollected recovered instance or call it live: owner={owner}, {reviewed:?}"
        );
    }
}

/// Same typed71 source as CoreStore runs regression: persisted request/Sent marker without actual network.
/// `complete` writes a known synthetic response through existing Blob+finish_attempt, not a Provider event.
fn prior_attempt(data: &std::path::Path, root: &std::path::Path, complete: bool) -> String {
    let area = StdArc::new(AppDataArea::acquire(data).unwrap());
    let (mut store, _) = CoreStore::open(area.clone()).unwrap();
    let blobs = crate::blob_store::BlobStore::new(area);
    let workspace = store.register_workspace(root.to_str().unwrap()).unwrap();
    store
        .accept_run(crate::store::NewRun {
            run_id: "r",
            workspace_id: &workspace.id,
            input: "synthetic prior record; not a live provider call",
            binding: &binding(),
        })
        .unwrap();
    let request = RequestRecord {
        method: "POST".into(),
        path: "/responses".into(),
        headers: vec![],
        body: r#"{"model":"synthetic-history-only","input":"not sent by this fixture"}"#.into(),
    };
    let request = blobs
        .put(&serde_json::to_vec(&request).unwrap(), "application/json")
        .unwrap();
    let attempt = store
        .begin_attempt("r", "POST", "/responses", &request, &[])
        .unwrap()
        .attempt_id;
    store
        .mark_attempt_sent(&attempt, "synthetic-version")
        .unwrap();
    if complete {
        let response = ResponseRecord {
            status: Some(200),
            headers: vec![],
            events: vec![],
            body: Some(r#"{"object":"response","status":"completed","output":[]}"#.into()),
            transport_error: None,
        };
        let response = blobs
            .put(&serde_json::to_vec(&response).unwrap(), "application/json")
            .unwrap();
        store
            .finish_attempt(
                &attempt,
                &crate::store::AttemptEnd {
                    state: AttemptState::Completed,
                    http_status: Some(200),
                    usage: &AttemptUsage::default(),
                    error: None,
                    response: Some(&response),
                    proposed_calls: &[],
                },
            )
            .unwrap();
        store
            .finish_run(
                "r",
                &RunStatus::Completed,
                Some("synthetic persisted result"),
            )
            .unwrap();
    }
    attempt
}

#[tokio::test]
async fn a_prior_unrecorded_model_attempt_remains_visible_as_unresolved_without_inventing_a_response()
 {
    let data = tempfile::tempdir().unwrap();
    let exec = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    let root = project.path().canonicalize().unwrap();
    let id = prior_attempt(data.path(), &root, false);
    let host = reopen(data.path(), exec.path()).await;
    let gateway = connected_gateway(&host).await;
    let before = host.runs.run_detail("r").unwrap().unwrap();
    let reviewed = host.request_quit().unwrap();
    host.cancel_quit(reviewed.id.as_deref().unwrap()).unwrap();
    let report = normal_history_host_shutdown(&host, gateway).await;
    let after = host.runs.run_detail("r").unwrap().unwrap();
    let records = host.runs.attempt_records(&id).unwrap();
    // Projection-only source: this is not proof of final/force marker handling for unknown remote work.
    assert!(report.gateway.problems().is_empty() && report.supervisors.problems().is_empty());
    assert!(before.tool_calls.is_empty() && after.tool_calls.is_empty());
    let before = &before.model_requests[0].attempts[0];
    let after = &after.model_requests[0].attempts[0];
    assert_eq!(
        after, before,
        "real reopen/review/cancel/shutdown cannot invent the prior result"
    );
    assert!(
        after.id == id
            && after.state == AttemptState::Unrecorded
            && after.sent_at.is_some()
            && after.ended_at.is_none()
            && !after.has_response_record
            && after.usage == AttemptUsage::default()
    );
    assert!(records.request.is_some() && records.response.is_none());
    assert!(
        reviewed
            .resources
            .iter()
            .any(|resource| resource.kind == QuitResourceKind::ModelAttempt
                && resource.id == id
                && resource.state == QuitResourceState::Unresolved
                && resource.workspace_root.as_deref() == Some(root.to_str().unwrap())),
        "previous unrecorded actual outcome is unresolved, neither current live work nor safely omitted: {reviewed:?}"
    );
}

#[tokio::test]
async fn a_recorded_completed_attempt_is_not_promoted_back_to_current_quit_work() {
    let data = tempfile::tempdir().unwrap();
    let exec = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    let root = project.path().canonicalize().unwrap();
    let id = prior_attempt(data.path(), &root, true);
    let host = reopen(data.path(), exec.path()).await;
    let gateway = connected_gateway(&host).await;
    let reviewed = host.request_quit().unwrap();
    host.cancel_quit(reviewed.id.as_deref().unwrap()).unwrap();
    let report = normal_history_host_shutdown(&host, gateway).await;
    let after = host.runs.run_detail("r").unwrap().unwrap();
    let actual = &after.model_requests[0].attempts[0];
    assert!(
        report.problems.is_empty(),
        "completed persistent history isn't unresolved: {report:?}"
    );
    assert!(
        actual.id == id
            && actual.state == AttemptState::Completed
            && actual.ended_at.is_some()
            && actual.has_response_record
    );
    assert!(host.runs.attempt_records(&id).unwrap().response.is_some());
    assert!(
        reviewed
            .resources
            .iter()
            .all(|resource| resource.id != id && resource.id != "r")
    );
}

#[tokio::test]
async fn an_applicable_user_release_keeps_recovered_run_instances_and_jobs_out_of_current_quit_work()
 {
    let mut observations = Vec::new();
    for owner in ["run", "job"] {
        let data = tempfile::tempdir().unwrap();
        let exec = tempfile::tempdir().unwrap();
        let project = tempfile::tempdir().unwrap();
        let root = project.path().canonicalize().unwrap();
        left_instance(data.path(), &root, owner, false);
        let host = reopen(data.path(), exec.path()).await;
        let gateway = connected_gateway(&host).await;
        let mut item = None;
        for _ in 0..400 {
            item = host
                .runs
                .process_recoveries("r")
                .unwrap()
                .into_iter()
                .find(|item| item.can_confirm);
            if item.is_some() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let item = item.expect("synthetic recovered writer is ready for explicit72-A fact");
        host.runs
            .confirm_process_release(&durio_protocol::recovery::ConfirmProcessRelease {
                recovery_id: item.id,
                run_id: item.run_id,
                target: item.target,
                processes_stopped: true,
                note: "Synthetic history only; no historical process; explicit72-A control".into(),
            })
            .unwrap();
        let before = actual_instance(&host);
        let reviewed = host.request_quit().unwrap();
        host.cancel_quit(reviewed.id.as_deref().unwrap()).unwrap();
        let report = normal_history_host_shutdown(&host, gateway).await;
        let after = actual_instance(&host);
        let marker_clean = std::fs::read(data.path().join("exit.marker"))
            .unwrap()
            .is_empty();
        observations.push((owner, before, after, reviewed, report, marker_clean));
    }
    for (owner, before, after, reviewed, report, marker_clean) in observations {
        assert!(report.problems.is_empty() && marker_clean);
        assert_eq!(after, before);
        assert!(
            matches!(after.state, TerminalState::Lost { .. })
                && matches!(after.collection, Some(ProcessCollection::Pending { .. }))
                && after.stop_requested_at.is_none()
                && after
                    .user_release
                    .as_ref()
                    .is_some_and(|release| release.applies),
            "explicit user fact never rewrites actual OS history: owner={owner}, {after:?}"
        );
        assert!(
            reviewed
                .resources
                .iter()
                .all(|resource| { resource.id != "i" && resource.id != "j" && resource.id != "r" }),
            "applicable72-A history is not new live or unresolved quit work: owner={owner}, {reviewed:?}"
        );
    }
}
