//! Actual commit/cancel ordering and autonomous Host shutdown ownership.
use futures_util::FutureExt;

use super::*;
use durio_protocol::lifecycle::QuitPhase;

async fn ready(fx: &ResourcesFx) -> String {
    let id = fx.host.request_quit().unwrap().id.unwrap();
    let result = fx.host.confirm_quit(&id).await.unwrap();
    assert_eq!(result.id.as_deref(), Some(id.as_str()));
    assert_eq!(
        result.phase,
        QuitPhase::Ready,
        "fixture: actual first stop is Ready"
    );
    id
}

fn captured_gateway_live(fx: &ResourcesFx) -> bool {
    let before = fx.owned[1];
    durio_platform::current()
        .running_process(before.pid)
        .unwrap()
        .is_some_and(|now| now.identity == before)
}

fn marker_kept(fx: &ResourcesFx) -> bool {
    !std::fs::read(fx._data.path().join("exit.marker"))
        .unwrap()
        .is_empty()
}

#[tokio::test]
async fn a_late_final_record_failure_stays_pending_until_an_explicit_force_of_the_same_attempt() {
    let fx = ResourcesFx::new().await;
    let captured = std::panic::AssertUnwindSafe(async {
        let id = ready(&fx).await;
        let original = std::fs::read(fx._data.path().join("exit.marker")).unwrap();
        std::fs::create_dir(fx._data.path().join("exit.marker.partial")).unwrap();
        let pending = fx.host.finish_quit(&id).await.unwrap();
        let repeated = fx.host.finish_quit(&id).await.unwrap();
        let stopped_gateway = !captured_gateway_live(&fx)
            && fx
                .host
                .runs
                .readiness()
                .blocked
                .as_deref()
                .is_some_and(|reason| reason.contains("Gateway"));
        let at_pending = std::fs::read(fx._data.path().join("exit.marker")).unwrap();
        let forced = fx.host.force_quit(&id).await.unwrap();
        let at_force = std::fs::read(fx._data.path().join("exit.marker")).unwrap();
        let repeat_force = fx.host.force_quit(&id).await.unwrap();
        (
            id,
            original,
            pending,
            repeated,
            stopped_gateway,
            at_pending,
            forced,
            at_force,
            repeat_force,
        )
    })
    .catch_unwind()
    .await;
    let report = fx.cleanup().await;
    let (
        id,
        original,
        pending,
        repeated,
        stopped_gateway,
        at_pending,
        forced,
        at_force,
        repeat_force,
    ) = captured.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    assert!(
        pending.phase == QuitPhase::Pending
            && pending.id.as_deref() == Some(id.as_str())
            && pending
                .problems
                .iter()
                .any(|problem| problem.contains("退出标记") || problem.contains("exit.marker"))
            && repeated == pending
            && stopped_gateway,
        "the real late write failure leaves the app pending with the already stopped Gateway: {pending:?}"
    );
    assert!(
        forced.phase == QuitPhase::Exiting && forced.id == pending.id && forced == repeat_force,
        "only the second explicit choice exits the same pending attempt: {forced:?}"
    );
    assert!(
        report
            .problems
            .iter()
            .any(|problem| pending.problems.contains(problem))
    );
    assert!(!original.is_empty() && at_pending == original && at_force == original);
}

#[tokio::test]
async fn cancel_before_the_commit_gate_does_not_shutdown_the_current_host() {
    let fx = ResourcesFx::new().await;
    let capture = async {
        let id = ready(&fx).await;
        // Actual request entered; no Life/memo lock is held at this cfg seam.
        let (reached, release) = fx.host.hold_before_final_commit_for_test();
        let mut finishing = Box::pin(fx.host.finish_quit(&id));
        tokio::select! {
            entered = reached => entered.expect("fixture INVALID: pre-gate observer closed"),
            early = &mut finishing => panic!("fixture INVALID: final entry missed actual pre-gate seam: {early:?}"),
        }
        let before = fx.host.lifecycle.view();
        let canceled = fx.host.cancel_quit(&id);
        let release_accepted = release.send(()).is_ok();
        let stale = finishing.await;
        let after = fx.host.lifecycle.view();
        let same_control = fx.host.gateway.lock().unwrap().is_some()
            && captured_gateway_live(&fx)
            && fx.host.runs.readiness().blocked.is_none();
        let new_admission = fx.host.lifecycle.enter().is_ok();
        (
            id,
            before,
            canceled,
            stale,
            after,
            same_control,
            marker_kept(&fx),
            new_admission,
            release_accepted,
        )
    };
    let observed = std::panic::AssertUnwindSafe(capture).catch_unwind().await;
    fx.shutdown().await; // fixture cleanup only; all decision facts above are pre-fallback
    let (id, before, canceled, stale, after, same_control, kept, admission, release_accepted) =
        observed.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    assert!(before.id.as_deref() == Some(id.as_str()) && before.phase == QuitPhase::Ready);
    eprintln!("final_before_gate_release_diagnostic_only: {release_accepted}");
    assert!(
        canceled
            .as_ref()
            .is_ok_and(|view| view.phase == QuitPhase::Idle && view.id.is_none())
            && (stale.is_err()
                || stale
                    .as_ref()
                    .is_ok_and(|view| view.phase == QuitPhase::Idle && view.id.is_none()))
            && after.phase == QuitPhase::Idle
            && after.id.is_none()
            && same_control
            && kept
            && admission,
        "a canceled final request cannot take the same live Gateway or clear its marker: canceled={canceled:?}, stale={stale:?}, after={after:?}, same_control={same_control}, marker_kept={kept}, admission={admission}"
    );
}

#[tokio::test]
async fn a_registered_final_commit_refuses_cancel_and_finishes_without_the_original_waiter() {
    let fx = ResourcesFx::new().await;
    let gateway_pid = fx.owned[1].pid;
    let capture = async {
        let id = ready(&fx).await;
        // Inside the real memo-owned task, after registration and before actual Gateway.take.
        let (reached, release) = fx.host.hold_final_before_gateway_take_for_test();
        let mut finishing = Box::pin(fx.host.finish_quit(&id));
        tokio::select! {
            entered = reached => entered.expect("fixture INVALID: owned task observer closed"),
            early = &mut finishing => panic!("fixture INVALID: actual registered work did not reach before-take seam: {early:?}"),
        }
        let committing = fx.host.lifecycle.view();
        let before_take = fx.host.gateway.lock().unwrap().is_some() && captured_gateway_live(&fx);
        let kept = marker_kept(&fx);
        let canceled = fx.host.cancel_quit(&id);
        let after_cancel = fx.host.lifecycle.view();
        let admission_closed = fx.host.lifecycle.enter().is_err();
        drop(finishing); // cancel only the actual original caller future; no child/task abort
        let release_accepted = release.send(()).is_ok();
        // Read/await only the memo already registered by that actual call. Never start new cleanup here.
        let actual = fx.host.wait_registered_shutdown_for_test().await;
        // A repeat finish must not be what publishes the first Exiting state.
        let autonomous = fx.host.lifecycle.view();
        let clean_after_join = !marker_kept(&fx);
        let gateway_gone_after_join = !captured_gateway_live(&fx);
        let repeated = if actual.is_some() {
            Some(fx.host.finish_quit(&id).await)
        } else {
            None
        };
        (
            id,
            committing,
            before_take,
            kept,
            canceled,
            after_cancel,
            admission_closed,
            actual,
            autonomous,
            clean_after_join,
            gateway_gone_after_join,
            repeated,
            release_accepted,
        )
    };
    let observed = std::panic::AssertUnwindSafe(capture).catch_unwind().await;
    fx.shutdown().await;
    let (
        id,
        committing,
        before_take,
        kept,
        canceled,
        after_cancel,
        admission_closed,
        actual,
        autonomous,
        clean_after_join,
        gateway_gone_after_join,
        repeated,
        release_accepted,
    ) = observed.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    assert!(
        before_take,
        "fixture INVALID: the captured live Gateway was still in its real slot"
    );
    eprintln!("final_owned_release_diagnostic_only: {release_accepted}");
    assert!(
        committing.id.as_deref() == Some(id.as_str())
            && committing.phase == QuitPhase::Committing
            && canceled.is_err()
            && after_cancel == committing
            && admission_closed
            && kept,
        "registered commit wins at the actual Host gate before teardown: committing={committing:?}, cancel={canceled:?}, after_cancel={after_cancel:?}, marker_kept={kept}"
    );
    assert!(
        actual
            .as_ref()
            .is_some_and(|report| report.problems.is_empty()
                && report
                    .gateway
                    .outcomes
                    .iter()
                    .any(|outcome| outcome.pid == gateway_pid))
            && autonomous.phase == QuitPhase::Exiting
            && autonomous.id.as_deref() == Some(id.as_str())
            && gateway_gone_after_join
            && clean_after_join
            && repeated
                .as_ref()
                .is_some_and(|result| result.as_ref().is_ok_and(|view| view == &autonomous)),
        "the actual owned result advances phase/marker without the caller or a second finish: actual={actual:?}, autonomous={autonomous:?}, repeated={repeated:?}, gateway_gone={gateway_gone_after_join}, marker_clean={clean_after_join}"
    );
}
