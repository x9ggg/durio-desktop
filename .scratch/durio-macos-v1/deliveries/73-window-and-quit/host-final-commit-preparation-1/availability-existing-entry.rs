//! Static existing-entry RED for the already approved late-final Gateway availability gap.
//! No proposed finish/force API is required by this source.
use futures_util::FutureExt;

use super::*;
use durio_protocol::app::{BufferDraft, DraftContent, FileContent, OpenFile};
use durio_protocol::lifecycle::QuitPhase;

#[tokio::test]
async fn returning_after_a_real_late_shutdown_failure_keeps_files_available_and_rejects_new_execution()
 {
    let mut fx = ResourcesFx::new().await;
    let observed = std::panic::AssertUnwindSafe(async {
        let original = std::fs::read(fx._data.path().join("exit.marker")).unwrap();
        let id = fx.host.request_quit().unwrap().id.unwrap();
        assert_eq!(
            fx.host.confirm_quit(&id).await.unwrap().phase,
            QuitPhase::Ready
        );
        std::fs::create_dir(fx._data.path().join("exit.marker.partial")).unwrap();
        // Existing production entry, actual Gateway/Hub/logs before real marker replacement failure.
        let report = fx.host.shutdown().await;
        let returned = fx.host.cancel_quit(&id).unwrap();
        let status = fx.host.gateway_status.borrow().clone();
        let readiness = fx.host.runs.readiness();
        let before = fx.host.runs.runs().unwrap();
        let accepted = fx.host.runs.start_run(&new_turn(
            &fx.workspace_id,
            "reply-only after shutdown",
            &key(),
        ));
        let after = fx.host.runs.runs().unwrap();
        let opened = fx.host.editor.open("durio-marker.txt", false).unwrap();
        let OpenFile::Opened { file } = opened else {
            panic!("file must still open after returning from shutdown");
        };
        let FileContent::Text {
            encoding: Some(encoding),
            eol,
            read_only: None,
            ..
        } = file.content
        else {
            panic!("fixture marker remains editable text");
        };
        let draft = BufferDraft {
            workspace_id: fx.workspace_id.clone(),
            path: file.path,
            target: file.target,
            base: file.version,
            encoding,
            eol,
            text: "UNSAVED_AFTER_LATE_FAILURE\n".into(),
        };
        fx.host.buffers.put_draft(&draft).unwrap();
        let recovered = fx
            .host
            .buffers
            .recover(&fx.workspace_id, &fx.host.editor)
            .unwrap();
        let repeated = fx.host.shutdown().await;
        let marker = std::fs::read(fx._data.path().join("exit.marker")).unwrap();
        (
            original, report, returned, status, readiness, before, accepted, after, draft,
            recovered, repeated, marker,
        )
    })
    .catch_unwind()
    .await;
    // Expected marker failure is part of the observed report, so ResourcesFx::shutdown's
    // clean-report oracle is deliberately not reused for this failure-path fixture.
    let fallback = fx.host.shutdown().await;
    let upstream = fx.upstream.shutdown().await;
    let remaining: Vec<_> = fx
        .owned
        .iter()
        .filter(|owned| {
            durio_platform::current()
                .running_process(owned.pid)
                .unwrap()
                .is_some_and(|now| now.identity == **owned)
        })
        .collect();
    assert!(
        upstream.is_ok(),
        "fixture INVALID: owned upstream reap: {upstream:?}"
    );
    assert!(
        fallback.gateway.problems().is_empty() && fallback.supervisors.problems().is_empty(),
        "fixture INVALID: actual resource collection/logs: {fallback:?}"
    );
    assert!(
        remaining.is_empty(),
        "fixture INVALID: actual owned identity remains: {remaining:?}"
    );
    let (
        original,
        report,
        returned,
        status,
        readiness,
        before,
        accepted,
        after,
        draft,
        recovered,
        repeated,
        marker,
    ) = observed.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    assert!(
        !report.problems.is_empty()
            && report
                .problems
                .iter()
                .all(|problem| problem.contains("退出标记") || problem.contains("exit.marker")),
        "actual late marker replacement failure: {report:?}"
    );
    assert_eq!(marker, original);
    assert_eq!(repeated.problems, report.problems);
    assert_eq!(returned.phase, QuitPhase::Idle);
    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("durio-marker.txt")).unwrap(),
        "DURIO_WORKSPACE_MARKER\n"
    );
    assert!(
        recovered.iter().any(|item| item.target == draft.target
            && matches!(&item.content, DraftContent::Intact { file }
            if matches!(&file.content, FileContent::Text { text, .. } if text == &draft.text))),
        "file and durable draft operations remain available"
    );
    assert!(
        !matches!(status.status, GatewayStatus::Connected { .. })
            && readiness
                .blocked
                .as_deref()
                .is_some_and(|reason| reason.contains("Gateway"))
            && accepted
                .as_ref()
                .is_err_and(|reason| reason.contains("Gateway"))
            && after.len() == before.len(),
        "real stopped Gateway must reject a new Run before registration: status={status:?}, readiness={readiness:?}, accepted={accepted:?}, runs_before={}, runs_after={}",
        before.len(),
        after.len()
    );
}
