use futures_util::FutureExt;

use super::*;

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
