//! Explicit force against the current actual held response, then same-data reopen.
use futures_util::FutureExt;

use super::super::history::{connected_gateway, normal_history_host_shutdown};
use super::*;
use crate::host::ShutdownReport;
use crate::relay::{PumpJoinObservation, PumpProbe};
use durio_protocol::app::{AttemptRecords, AttemptView, PreviousExit};
use durio_protocol::lifecycle::{QuitPhase, QuitView};

#[derive(Debug)]
struct ModelFact {
    attempt: AttemptView,
    records: AttemptRecords,
}

fn fact(host: &Host, run_id: &str, attempt_id: &str) -> ModelFact {
    let detail = host.runs.run_detail(run_id).unwrap().unwrap();
    let attempt = detail
        .model_requests
        .into_iter()
        .flat_map(|request| request.attempts)
        .find(|attempt| attempt.id == attempt_id)
        .unwrap();
    ModelFact {
        attempt,
        records: host.runs.attempt_records(attempt_id).unwrap(),
    }
}

#[derive(Debug)]
enum ForceFirst {
    Reply(Result<QuitView, String>),
    WaitingOnHeldPump(PumpJoinObservation),
}

struct Boundary {
    run_id: String,
    quit_id: String,
    pending: QuitView,
    open_after_first_choice: bool,
    selected: PumpJoinObservation,
    before: ModelFact,
    at_force: ModelFact,
    marker: Vec<u8>,
    first: ForceFirst,
    report: Option<ShutdownReport>,
    gateway_gone_at_force: bool,
}

fn live(before: durio_platform::ProcessIdentity) -> bool {
    durio_platform::current()
        .running_process(before.pid)
        .unwrap()
        .is_some_and(|now| now.identity == before)
}

fn physically_closed(report: &ShutdownReport, gateway_pid: u32) -> bool {
    report.gateway.problems().is_empty()
        && report.supervisors.problems().is_empty()
        && report
            .gateway
            .outcomes
            .iter()
            .any(|exit| exit.pid == gateway_pid)
}

async fn observe(fx: &ResourcesFx, probe: &PumpProbe) -> Boundary {
    let run = fx.start("durio-fake:model-held");
    // The existing SSE source writes response.created before holding. Wait for the real registry.
    let selected = tokio::time::timeout(Duration::from_secs(6), async {
        loop {
            if let Some((identity, false)) = probe.retained_join_snapshot() {
                break identity;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("fixture INVALID: real held response did not reach a registered pump");
    assert_eq!(selected.run_id, run.id);
    assert_eq!(fx.upstream.captured().await.len(), 1);
    let id = fx.host.request_quit().unwrap().id.unwrap();
    let pending = fx.host.confirm_quit(&id).await.unwrap();
    let marker_path = fx._data.path().join("exit.marker");
    let gateway = fx.owned[1];
    let open_after_first_choice = fx.host.gateway.lock().unwrap().is_some()
        && live(gateway)
        && !std::fs::read(&marker_path).unwrap().is_empty();
    let before = fact(&fx.host, &run.id, &selected.attempt_id);
    let mut force = Box::pin(fx.host.final_quit(&id, true, &[]));
    let first = tokio::select! {
        biased;
        reply = &mut force => ForceFirst::Reply(reply),
        actual = probe.first_actual_join_pending() => ForceFirst::WaitingOnHeldPump(actual.unwrap()),
    };
    drop(force);
    // All business facts are read before the fixture releases or terminates its upstream.
    let at_force = fact(&fx.host, &run.id, &selected.attempt_id);
    let marker = std::fs::read(marker_path).unwrap();
    let gateway_gone_at_force = !live(gateway);
    // Read only the real registered memo. An absent or pending result stays absent at this boundary.
    let report = fx
        .host
        .wait_registered_shutdown_for_test()
        .now_or_never()
        .flatten();
    Boundary {
        run_id: run.id,
        quit_id: id,
        pending,
        open_after_first_choice,
        selected,
        before,
        at_force,
        marker,
        first,
        report,
        gateway_gone_at_force,
    }
}

#[test]
fn explicit_force_exits_while_a_sent_model_response_is_held_and_reopen_keeps_the_unknown_result() {
    let runtime = || {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
    };
    // The fixture owns the child on this runtime, independently of the actual Host runtime.
    let fixture = runtime();
    let upstream = fixture.block_on(FakeUpstream::start());
    let first_host = runtime();
    let (observed, exit_before_release, report, mut upstream, owned, data, exec, _tools, _project) =
        first_host.block_on(async move {
            let fx = ResourcesFx::with_upstream(upstream).await;
            let probe = fx.host.runs.relay.hold_next_pump_after_record_for_test();
            let observed = std::panic::AssertUnwindSafe(observe(&fx, &probe)).catch_unwind().await;
            let gateway_pid = fx.owned[1].pid;
            let actual = observed.as_ref().ok().and_then(|at| {
                if matches!(&at.first, ForceFirst::Reply(Ok(view)) if view.phase == QuitPhase::Exiting)
                    && at.gateway_gone_at_force
                {
                    at.report.as_ref().filter(|report| physically_closed(report, gateway_pid))
                } else {
                    None
                }
            });
            let exit_before_release = actual.is_some();
            let report = match actual {
                Some(report) => report.clone(),
                None => {
                    // Fallback happens after sealing the business observation, even on capture panic.
                    let _ = probe.release();
                    let _ = std::panic::AssertUnwindSafe(fx.upstream.release()).catch_unwind().await;
                    fx.host.shutdown().await
                }
            };
            let ResourcesFx { host, upstream, owned, _data, _exec, _tools, _project, .. } = fx;
            drop(host);
            (observed, exit_before_release, report, upstream, owned, _data, _exec, _tools, _project)
        });
    // Preserve the real held stream until the old Host runtime has ended. Then reap the fixture child.
    drop(first_host);
    fixture.block_on(upstream.shutdown()).unwrap();
    assert!(
        physically_closed(&report, owned[1].pid),
        "fixture INVALID: {report:?}"
    );
    assert!(
        owned.iter().all(|before| !live(*before)),
        "fixture INVALID: actual owned child remains"
    );
    let at = observed.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    assert!(
        at.pending.phase == QuitPhase::Pending
            && at.pending.id.as_deref() == Some(at.quit_id.as_str())
            && at.pending.resources.iter().any(|work| {
                work.kind == QuitResourceKind::ModelAttempt
                    && work.id == at.selected.attempt_id
                    && work.state == QuitResourceState::Unresolved
            })
            && at.open_after_first_choice
            && at.before.attempt.state == AttemptState::InFlight
            && at.before.attempt.sent_at.is_some(),
        "first choice must keep the actual still-sent Attempt pending in the open app"
    );
    if let ForceFirst::WaitingOnHeldPump(identity) = &at.first {
        assert_eq!(identity, &at.selected);
    }
    assert!(
        exit_before_release
            && matches!(&at.first, ForceFirst::Reply(Ok(view))
            if view.id.as_deref() == Some(at.quit_id.as_str()) && view.phase == QuitPhase::Exiting),
        "explicit force must exit before the held response is released: {:?}",
        at.first
    );
    let reopened = runtime().block_on(async {
        let host = reopen(data.path(), exec.path()).await;
        let gateway = connected_gateway(&host).await;
        let previous_exit = host.startup.previous_exit.clone();
        let restored = fact(&host, &at.run_id, &at.selected.attempt_id);
        let runs = host.runs.runs().unwrap();
        let tools = host
            .runs
            .run_detail(&at.run_id)
            .unwrap()
            .unwrap()
            .tool_calls;
        normal_history_host_shutdown(&host, gateway).await;
        (previous_exit, restored, runs, tools)
    });
    assert!(matches!(
        &at.at_force.attempt.state,
        AttemptState::InFlight | AttemptState::Unrecorded
    ));
    assert_eq!(at.at_force.attempt.sent_at, at.before.attempt.sent_at);
    assert!(at.at_force.attempt.ended_at.is_none() && at.at_force.records.response.is_none());
    assert!(at.before.records.request.is_some());
    assert_eq!(at.at_force.records.request, at.before.records.request);
    assert!(!at.marker.is_empty());
    assert_eq!(
        reopened.0,
        PreviousExit::Abnormal {
            marker: String::from_utf8(at.marker).unwrap()
        }
    );
    assert_eq!(reopened.1.attempt.state, AttemptState::Unrecorded);
    assert_eq!(reopened.1.attempt.sent_at, at.before.attempt.sent_at);
    assert!(reopened.1.attempt.ended_at.is_none() && reopened.1.records.response.is_none());
    assert_eq!(reopened.1.records.request, at.before.records.request);
    assert_eq!(reopened.2.len(), 1);
    assert_eq!(reopened.2[0].id, at.run_id);
    assert!(
        reopened.3.is_empty(),
        "the held response did not replay a ToolCall"
    );
}
