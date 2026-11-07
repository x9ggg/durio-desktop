//! Actual response-recorded exchange still pending after its Provider has stopped.
use futures_util::FutureExt;

use super::task_joins::{finish_observation, shutdown_at_boundary};
use super::*;
use durio_protocol::lifecycle::QuitPhase;

#[tokio::test]
async fn a_recorded_response_and_stopped_provider_do_not_detach_the_actual_exchange_from_host_shutdown()
 {
    let fx = ResourcesFx::new().await;
    let probe = fx
        .host
        .runs
        .relay
        .hold_next_exchange_after_response_for_test();
    let captured = std::panic::AssertUnwindSafe(async {
        let run = fx.start("say hello to durio");
        let _ = tokio::time::timeout(Duration::from_secs(6), probe.reached())
            .await
            .expect("fixture INVALID: actual exchange did not reach its response return");
        let recorded = fx
            .detail_when(&run.id, |detail| {
                detail
                    .model_requests
                    .iter()
                    .flat_map(|request| &request.attempts)
                    .any(|attempt| {
                        attempt.state == AttemptState::Completed && attempt.has_response_record
                    })
            })
            .await;
        let actual = recorded
            .model_requests
            .iter()
            .flat_map(|request| &request.attempts)
            .next()
            .unwrap();
        let records = fx.host.runs.attempt_records(&actual.id).unwrap();
        let sent = fx.upstream.captured().await.len();
        let endpoint = fx.host.runs.relay.endpoint(&run.id);
        let port = endpoint
            .split(':')
            .nth(2)
            .unwrap()
            .split('/')
            .next()
            .unwrap()
            .parse::<u16>()
            .unwrap();
        // A real idle connection is also owned by the accepting Relay at final shutdown.
        let peer = tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .unwrap();
        let id = fx.host.request_quit().unwrap().id.unwrap();
        let ready = fx.host.confirm_quit(&id).await.unwrap();
        let ended = fx.host.runs.run_detail(&run.id).unwrap().unwrap();
        let at = shutdown_at_boundary(&fx, &probe).await;
        let port_closed = tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .is_err();
        drop(peer);
        (at, (recorded, records, sent, ready, ended, port_closed))
    })
    .catch_unwind()
    .await;
    let (at, (recorded, records, sent, ready, ended, port_closed)) =
        finish_observation(fx, &probe, captured).await;
    let actual = recorded
        .model_requests
        .iter()
        .flat_map(|request| &request.attempts)
        .next()
        .unwrap();
    assert!(
        actual.state == AttemptState::Completed
            && actual.http_status == Some(200)
            && actual.ended_at.is_some()
            && actual.error.is_none()
            && actual.has_response_record
    );
    assert!(records.response.as_ref().is_some_and(|response| {
        response.events.iter().any(|event| {
            event.event.as_deref() == Some("response.completed")
                && event.data.contains("SYNTHETIC_MODEL_REPLY")
        })
    }));
    assert_eq!(sent, 1);
    assert!(
        ended.run.stop_request.is_some()
            && ended.run.ended_at.is_some()
            && !matches!(ended.run.status, RunStatus::Accepted | RunStatus::Running)
    );
    assert_eq!(ready.phase, QuitPhase::Ready);
    assert!(
        at.pending == Some(at.task) && !at.marker_before_release.is_empty() && port_closed,
        "Host must close Relay producers and await the same actual exchange before clean exit: task={:?}, pending={:?}, marker={:?}, relay_port_closed={port_closed}",
        at.task,
        at.pending,
        at.marker_before_release
    );
}
