//! One genuine response and actual pump Join; no production wait is supplied by the cfg probe.
use futures_util::FutureExt;

use super::*;
use durio_protocol::lifecycle::{QuitPhase, QuitView};

struct Window {
    ended: RunDetail,
    recorded: crate::relay::PumpJoinObservation,
    retained: Option<(crate::relay::PumpJoinObservation, bool)>,
    records: durio_protocol::app::AttemptRecords,
    sent: usize,
    ready: Result<QuitView, String>,
    pending: Option<crate::relay::PumpJoinObservation>,
    marker_kept: bool,
    report: crate::host::ShutdownReport,
    release_accepted: bool,
}

async fn capture(fx: &ResourcesFx, probe: &crate::relay::PumpProbe) -> Window {
    let run = fx.start("say hello to durio");
    let recorded = tokio::time::timeout(Duration::from_secs(6), probe.after_record())
        .await
        .expect("fixture INVALID: actual pump did not reach after-record boundary")
        .expect("fixture INVALID: actual pump identity was not recorded");
    let ended = fx.finished(&run.id).await;
    let records = fx.host.runs.attempt_records(&recorded.attempt_id).unwrap();
    let sent = fx.upstream.captured().await.len();
    let retained = probe.retained_join_snapshot();
    let id = fx.host.request_quit().unwrap().id.unwrap();
    let ready = fx.host.confirm_quit(&id).await;
    let mut shutdown = Box::pin(fx.host.shutdown());
    let mut pending = None;
    let early = tokio::select! {
        // Old Host returns naturally. The missing wait must not make the test wait forever.
        biased;
        report = &mut shutdown => Some(report),
        actual = probe.first_actual_join_pending() => {
            pending = Some(actual.expect("fixture INVALID: observer closed before actual poll"));
            None
        }
    };
    let marker_kept = !std::fs::read(fx._data.path().join("exit.marker"))
        .unwrap()
        .is_empty();
    let release_accepted = probe.release();
    let report = match early {
        Some(report) => report,
        None => shutdown.as_mut().await,
    };
    Window {
        ended,
        recorded,
        retained,
        records,
        sent,
        ready,
        pending,
        marker_kept,
        report,
        release_accepted,
    }
}

#[tokio::test]
async fn a_recorded_response_does_not_let_clean_host_shutdown_skip_its_actual_relay_pump_join() {
    let fx = ResourcesFx::new().await;
    let probe = fx.host.runs.relay.hold_next_pump_after_record_for_test();
    let captured = std::panic::AssertUnwindSafe(capture(&fx, &probe))
        .catch_unwind()
        .await;
    // Always open the actual pump, including setup panic paths. Send success is diagnostic only.
    let fallback_release = probe.release();
    let joined = probe.join_for_cleanup_after_release().await;
    let after = captured
        .as_ref()
        .ok()
        .map(|window| fx.host.runs.run_detail(&window.ended.run.id));
    let marker_after_join = std::fs::read(fx._data.path().join("exit.marker"));
    let cleanup = std::panic::AssertUnwindSafe(fx.shutdown())
        .catch_unwind()
        .await;
    let window = match captured {
        Ok(window) => window,
        Err(panic) => {
            if cleanup.is_err() {
                eprintln!("fixture INVALID: normal cleanup also failed after capture panic");
            }
            std::panic::resume_unwind(panic);
        }
    };
    if let Err(panic) = cleanup {
        std::panic::resume_unwind(panic);
    }
    let joined = joined.expect("fixture INVALID: selected actual Join was not retained");
    let (retained, was_finished) = window
        .retained
        .expect("fixture INVALID: actual pump was not registered before observation");
    assert!(
        joined.result.is_ok()
            && joined.identity == retained
            && window.recorded == retained
            && !was_finished,
        "fixture INVALID: same actual held pump must join normally: {joined:?}, recorded={:?}",
        window.recorded
    );
    assert!(
        window.report.problems.is_empty(),
        "fixture INVALID: actual Host resource cleanup: {:?}",
        window.report
    );
    let attempt = window
        .ended
        .model_requests
        .iter()
        .flat_map(|request| &request.attempts)
        .find(|attempt| attempt.id == retained.attempt_id)
        .expect("fixture INVALID: selected actual Attempt exists");
    assert!(
        retained.run_id == window.ended.run.id
            && window.ended.run.status == RunStatus::Completed
            && window.ended.run.output.as_deref() == Some("SYNTHETIC_MODEL_REPLY")
            && window.ended.run.stop_request.is_none()
            && window.ended.tool_calls.is_empty()
            && attempt.state == AttemptState::Completed
            && attempt.http_status == Some(200)
            && attempt.ended_at.is_some()
            && attempt.has_response_record
            && attempt.error.is_none()
            && window.sent == 1,
        "fixture INVALID: genuine successful one-response source: {:?}",
        window.ended
    );
    let response = window
        .records
        .response
        .expect("fixture INVALID: actual saved response Blob");
    let after = after
        .expect("fixture INVALID: actual post-Join capture")
        .expect("fixture INVALID: actual post-Join Run read")
        .expect("fixture INVALID: actual post-Join Run record");
    assert!(
        window.records.request.is_some()
            && response.status == Some(200)
            && response.transport_error.is_none()
            && response.events.iter().any(|event| {
                event.event.as_deref() == Some("response.completed")
                    && event.data.contains("SYNTHETIC_MODEL_REPLY")
            })
            && after.run.output == window.ended.run.output
            && after.run.stop_request.is_none(),
        "fixture INVALID: actual response remains intact after releasing/joining pump"
    );
    assert!(
        window
            .ready
            .as_ref()
            .is_ok_and(|view| view.phase == QuitPhase::Ready),
        "fixture INVALID: recorded-only review is Ready: {:?}",
        window.ready
    );
    eprintln!(
        "pump_release_diagnostic_only: accepted={} fallback={fallback_release}",
        window.release_accepted
    );
    assert!(
        window.pending.as_ref() == Some(&retained)
            && window.marker_kept
            && marker_after_join.unwrap().is_empty(),
        "recorded Run/Attempt results cannot let clean Host shutdown skip the still-held actual pump Join; marker_kept={}, pending={:?}, real_join={joined:?}, report={:?}",
        window.marker_kept,
        window.pending,
        window.report
    );
}
