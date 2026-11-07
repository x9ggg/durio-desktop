use futures_util::FutureExt;

use super::task_joins::{finish_observation, shutdown_at_boundary};
use super::*;
use durio_protocol::lifecycle::QuitPhase;

#[tokio::test]
async fn an_actual_tool_end_record_does_not_detach_its_pending_result_consumer_at_quit() {
    let mut fx = ResourcesFx::new().await;
    let probe = fx.host.runs.hold_next_tool_result_for_test();
    let captured = std::panic::AssertUnwindSafe(async {
        let run = fx.start("durio-fake:shell-fail");
        let _ = tokio::time::timeout(Duration::from_secs(8), probe.reached())
            .await
            .expect("fixture INVALID: actual tool result did not reach the recorded end");
        let recorded = fx.host.runs.run_detail(&run.id).unwrap().unwrap();
        let tool = recorded.tool_calls.first().unwrap();
        let output = fx
            .host
            .runs
            .tool_call_records(&tool.id)
            .unwrap()
            .output
            .unwrap();
        let processes = fx.host.runs.supervisors.test_processes();
        fx.owned
            .extend(crate::shared::unpoisoned(&processes).iter().map(|process| {
                process
                    .as_ref()
                    .expect("fixture INVALID: spawned supervisor identity")
                    .identity
            }));
        let id = fx.host.request_quit().unwrap().id.unwrap();
        let ready = fx.host.confirm_quit(&id).await.unwrap();
        let ended = fx.host.runs.run_detail(&run.id).unwrap().unwrap();
        (
            shutdown_at_boundary(&fx, &probe).await,
            (recorded, output, ready, ended),
        )
    })
    .catch_unwind()
    .await;
    let (at, (recorded, output, ready, ended)) = finish_observation(fx, &probe, captured).await;
    let tool = recorded.tool_calls.first().unwrap();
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
            && tool.host_stop.is_none()
            && !tool.stop_requested
    );
    assert!(output.contains("SYNTHETIC_STDERR"));
    assert!(ended.run.stop_request.is_some() && ended.run.ended_at.is_some());
    assert_eq!(ready.phase, QuitPhase::Ready);
    assert!(
        at.pending == Some(at.task) && !at.marker_before_release.is_empty(),
        "Host must join the actual recorded ToolCall consumer: task={:?}, pending={:?}, marker={:?}",
        at.task,
        at.pending,
        at.marker_before_release
    );
}

#[tokio::test]
async fn an_actual_job_exit_does_not_detach_its_pending_service_watch_at_quit() {
    let mut fx = ResourcesFx::new().await;
    let probe = fx.host.terminals.hold_next_service_watch_end_for_test();
    let captured = std::panic::AssertUnwindSafe(async {
        let job = fx.kept_service().await;
        let id = fx.host.request_quit().unwrap().id.unwrap();
        let ready = fx.host.confirm_quit(&id).await.unwrap();
        let _ = tokio::time::timeout(Duration::from_secs(6), probe.reached())
            .await
            .expect("fixture INVALID: actual service Watch did not observe its end");
        let ended = recorded_instance(&fx.host, &job.instance);
        let at = shutdown_at_boundary(&fx, &probe).await;
        (at, (job, ready, ended))
    })
    .catch_unwind()
    .await;
    let (at, (job, ready, ended)) = finish_observation(fx, &probe, captured).await;
    assert!(
        matches!(
            job.allowed,
            durio_protocol::app::ApprovalAnswer::Applied { .. }
        ) && job.released > 0
    );
    assert_eq!(job.source_ended.run.status, RunStatus::Completed);
    assert!(job.source_ended.run.stop_request.is_none());
    assert!(
        ended.stop_requested_at.is_some()
            && ended.ended_at.is_some()
            && matches!(ended.collection, Some(ProcessCollection::Collected { .. }))
            && !matches!(
                ended.state,
                durio_protocol::terminal::TerminalState::Exited {
                    exit: Some(durio_protocol::supervisor::ExecExit::Code { code: 91 })
                }
            )
    );
    assert_eq!(ready.phase, QuitPhase::Ready);
    assert!(
        at.pending == Some(at.task) && !at.marker_before_release.is_empty(),
        "Host must join the actual ended Job Watch: task={:?}, pending={:?}, marker={:?}",
        at.task,
        at.pending,
        at.marker_before_release
    );
}
