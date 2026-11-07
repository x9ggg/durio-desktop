//! Static proposed child resources::pump_join. Not applied/compiled/run.
//! Proposed PumpProbe APIs are defined by SEAMS.md, not existing production methods.
use super::*;

#[tokio::test]
async fn a_recorded_response_does_not_let_clean_host_shutdown_skip_its_actual_relay_pump_join() {
    let fx = ResourcesFx::new().await;
    let probe = fx.host.runs.relay.hold_next_pump_after_record_for_test();
    let run = fx.start("say hello to durio");
    // Guard failure is fixture INVALID; never an expected RED. Gate release also occurs on Drop.
    let recorded = tokio::time::timeout(Duration::from_secs(6), probe.after_record())
        .await
        .expect("fixture INVALID: real pump did not reach after-record boundary")
        .expect("fixture INVALID: selected real task did not publish its identity");
    let ended = fx.finished(&run.id).await;
    let attempt = ended
        .model_requests
        .iter()
        .flat_map(|request| &request.attempts)
        .find(|attempt| attempt.id == recorded.attempt_id)
        .cloned();
    let records = fx.host.runs.attempt_records(&recorded.attempt_id).unwrap();
    let sent = fx.upstream.captured().await.len();
    let retained = probe.actual_retained_join_identity().await;
    let id = fx.host.request_quit().unwrap().id.unwrap();
    let ready = fx.host.confirm_quit(&id).await;
    enum First {
        Returned(crate::host::ShutdownReport),
        ActualJoinPending(crate::relay::PumpJoinObservation),
    }
    let mut shutdown = Box::pin(fx.host.shutdown());
    let first = tokio::select! {
        // Old implementation returns naturally; do not wait for a nonexistent observer event.
        biased;
        report = &mut shutdown => First::Returned(report),
        actual = probe.first_actual_join_pending() => {
            First::ActualJoinPending(actual.expect("fixture INVALID: observer closed without real poll"))
        }
    };
    let marker_kept_at_decision = !std::fs::read(fx._data.path().join("exit.marker"))
        .unwrap()
        .is_empty();
    let waited_by_host = matches!(&first, First::ActualJoinPending(_));
    let pending_identity = match &first {
        First::ActualJoinPending(observation) => Some(observation.clone()),
        First::Returned(_) => None,
    };
    // No assertion so far uses send success/Receiver ownership as business truth.
    let release_accepted = probe.release();
    let report = match first {
        First::Returned(report) => report,
        First::ActualJoinPending(_) => shutdown.as_mut().await,
    };
    drop(shutdown);
    // RED: only now take/await retained actual Join. GREEN: read its actual Ready result,
    // already collected by the Host-owned task; never await the same completed Join twice.
    let joined = probe.join_for_cleanup_after_release().await;
    let after = fx.host.runs.run_detail(&run.id).unwrap().unwrap();
    let marker_clean_after_join = std::fs::read(fx._data.path().join("exit.marker"))
        .unwrap()
        .is_empty();
    fx.shutdown().await; // actual Gateway/Hub/upstream results + captured PID/start audit first

    assert!(
        joined.result.is_ok() && joined.identity == retained,
        "fixture INVALID: the same real pump must finish its actual Join normally: {joined:?}"
    );
    assert!(report.problems.is_empty(), "fixture INVALID: normal Host cleanup: {report:?}");
    let attempt = attempt.expect("fixture INVALID: selected actual Attempt must exist");
    assert!(
        recorded.run_id == run.id
            && retained.run_id == run.id
            && retained.attempt_id == attempt.id
            && ended.run.status == RunStatus::Completed
            && ended.run.output.as_deref() == Some("SYNTHETIC_MODEL_REPLY")
            && ended.run.stop_request.is_none()
            && ended.tool_calls.is_empty()
            && attempt.state == AttemptState::Completed
            && attempt.http_status == Some(200)
            && attempt.ended_at.is_some()
            && attempt.has_response_record
            && attempt.error.is_none()
            && sent == 1,
        "fixture INVALID: real successful one-response source and durable facts: {ended:?}"
    );
    let response = records.response.expect("fixture INVALID: actual saved response Blob");
    assert!(
        records.request.is_some()
            && response.status == Some(200)
            && response.transport_error.is_none()
            && response.events.iter().any(|event| {
                event.event.as_deref() == Some("response.completed")
                    && event.data.contains("SYNTHETIC_MODEL_REPLY")
            })
            && after.run.output == ended.run.output
            && after.run.stop_request.is_none(),
        "fixture INVALID: genuine response remains intact after releasing/joining pump"
    );
    assert!(ready.is_ok_and(|view| view.phase == QuitPhase::Ready));
    eprintln!("pump_release_diagnostic_only: accepted={release_accepted}");
    assert!(
        waited_by_host
            && marker_kept_at_decision
            && pending_identity.as_ref() == Some(&retained)
            && marker_clean_after_join,
        "recorded Run/Attempt results cannot let clean Host shutdown skip the still-held actual pump Join; waited_by_host={waited_by_host}, marker_kept={marker_kept_at_decision}, pending={pending_identity:?}, real_join={joined:?}, report={report:?}"
    );
}
