use futures_util::FutureExt;

use super::*;

#[tokio::test]
async fn a_real_quit_capture_read_failure_stays_pending_and_can_return_to_the_live_host() {
    use durio_protocol::lifecycle::QuitPhase;
    let fx = ResourcesFx::new().await;
    let run = fx.start("say hello to durio");
    let ended = fx.finished(&run.id).await;
    let id = fx.host.request_quit().unwrap().id.unwrap();
    let conn = rusqlite::Connection::open(fx._data.path().join("core.db")).unwrap();
    // Fail the actual CoreStore query between review and its independent confirmation capture.
    conn.execute_batch("ALTER TABLE attempt RENAME TO fixture_unreadable_attempt")
        .unwrap();
    let captured = std::panic::AssertUnwindSafe(async {
        let response = fx.host.confirm_quit(&id).await;
        let actual = fx.host.lifecycle.view();
        (response, actual)
    })
    .catch_unwind()
    .await;
    conn.execute_batch("ALTER TABLE fixture_unreadable_attempt RENAME TO attempt")
        .unwrap();
    drop(conn);
    let canceled = fx.host.cancel_quit(&id);
    let actual = fx.host.runs.run_detail(&run.id).unwrap().unwrap();
    let ready_after_return = fx.host.runs.readiness().blocked.is_none()
        && fx.host.lifecycle.enter().is_ok()
        && durio_platform::current()
            .running_process(fx.owned[1].pid)
            .unwrap()
            .is_some_and(|now| now.identity == fx.owned[1]);
    fx.shutdown().await;
    let (response, view) = captured.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    assert_eq!(
        actual, ended,
        "capture failure did not invent a stop or change the prior result"
    );
    assert!(canceled.is_ok_and(|view| view.phase == QuitPhase::Idle) && ready_after_return);
    assert!(
        view.phase == QuitPhase::Pending
            && view.id.as_deref() == Some(id.as_str())
            && view
                .problems
                .iter()
                .any(|problem| problem.contains("attempt"))
            && response.as_ref().is_ok_and(|returned| *returned == view),
        "an actual failed quit capture must expose Pending and its reason: response={response:?}, state={view:?}"
    );
}

#[tokio::test]
async fn a_real_batch_result_record_failure_is_returned_and_keeps_the_exit_marker() {
    let fx = ResourcesFx::new().await;
    let probe = fx.host.runs.hold_next_tool_result_for_test();
    let captured = std::panic::AssertUnwindSafe(async {
        let run = fx.start("durio-fake:shell-fail");
        let _ = tokio::time::timeout(Duration::from_secs(8), probe.reached())
            .await
            .expect("fixture INVALID: actual tool result not recorded");
        let conn = rusqlite::Connection::open(fx._data.path().join("core.db")).unwrap();
        let batch: String = conn
            .query_row(
                "SELECT id FROM change_batch WHERE run_id=?1",
                [&run.id],
                |row| row.get(0),
            )
            .unwrap();
        conn.execute_batch(
            "CREATE TRIGGER quit_fail_batch_result BEFORE INSERT ON change_batch_result
            BEGIN SELECT RAISE(FAIL, 'quit_result_record_failed'); END;",
        )
        .unwrap();
        let original = std::fs::read(fx._data.path().join("exit.marker")).unwrap();
        let id = fx.host.request_quit().unwrap().id.unwrap();
        let ready = fx.host.confirm_quit(&id).await.unwrap();
        probe.release();
        let report = fx.host.shutdown().await;
        let marker = std::fs::read(fx._data.path().join("exit.marker")).unwrap();
        let final_run = fx.host.runs.run_detail(&run.id).unwrap().unwrap();
        let batch = fx
            .host
            .runs
            .store()
            .unwrap()
            .review_batch(&batch)
            .unwrap()
            .unwrap();
        (ready, original, report, marker, final_run, batch)
    })
    .catch_unwind()
    .await;
    probe.release();
    let cleanup = std::panic::AssertUnwindSafe(fx.cleanup())
        .catch_unwind()
        .await;
    let (ready, original, report, marker, final_run, batch) =
        captured.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    if let Err(panic) = cleanup {
        std::panic::resume_unwind(panic)
    }
    assert_eq!(ready.phase, durio_protocol::lifecycle::QuitPhase::Ready);
    assert!(
        batch.result.is_none(),
        "actual failed result transaction stays unrecorded"
    );
    let tool = &final_run.tool_calls[0];
    assert!(
        matches!(
            tool.state,
            ToolCallState::Exited {
                exit_code: 3,
                signal: None
            }
        ) && matches!(
            tool.collection,
            Some(ProcessCollection::Collected { forced: false })
        ) && tool.ended_at.is_some()
    );
    assert!(
        report
            .problems
            .iter()
            .any(|error| error.contains("quit_result_record_failed"))
            && marker == original
            && !marker.is_empty(),
        "actual batch result failure must reach the owned shutdown result and preserve abnormal exit: report={report:?}, marker={marker:?}"
    );
}
