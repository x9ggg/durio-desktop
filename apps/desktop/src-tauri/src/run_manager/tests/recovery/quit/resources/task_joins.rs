//! Actual terminal Follow and RunManager Drive Join boundaries under real Host shutdown.
use futures_util::FutureExt;

use super::*;
use crate::test_support::ExitTaskProbe;
use durio_protocol::lifecycle::QuitPhase;
use durio_protocol::supervisor::ExecExit;
use durio_protocol::terminal::{StartTerminal, TerminalAnswer, TerminalMode, TerminalState};
use tokio::task::Id;

#[derive(Debug)]
enum First {
    Shutdown(crate::host::ShutdownReport),
    Pending(Id),
}

pub(super) struct Boundary {
    pub(super) task: Id,
    pub(super) pending: Option<Id>,
    pub(super) marker_before_release: Vec<u8>,
    pub(super) report: crate::host::ShutdownReport,
}

pub(super) async fn shutdown_at_boundary(fx: &ResourcesFx, probe: &ExitTaskProbe) -> Boundary {
    let selected = probe
        .selected_task_id()
        .expect("fixture INVALID: retained actual handle");
    let mut shutdown = Box::pin(fx.host.shutdown());
    // Drive reaches its boundary only when the actual Gateway status producer closes.
    // Old Host can reply first. Still observe the same retained task before fixture release.
    let (task, (first, marker_before_release)) = tokio::join!(probe.reached(), async {
        let first = tokio::select! {
            biased;
            report = &mut shutdown => First::Shutdown(report),
            pending = probe.first_actual_join_pending() => First::Pending(pending),
        };
        let marker = std::fs::read(fx._data.path().join("exit.marker")).unwrap();
        (first, marker)
    });
    assert_eq!(
        task, selected,
        "fixture INVALID: held task differs from its actual handle"
    );
    probe.release();
    let (pending, report) = match first {
        First::Shutdown(report) => (None, report),
        First::Pending(id) => (Some(id), shutdown.await),
    };
    Boundary {
        task,
        pending,
        marker_before_release,
        report,
    }
}

pub(super) async fn finish_observation<T>(
    fx: ResourcesFx,
    probe: &ExitTaskProbe,
    captured: std::thread::Result<(Boundary, T)>,
) -> (Boundary, T) {
    // The test caller's sender also opens the hold on Drop. Fallback release and join
    // happen only after the business observation or a capture panic.
    probe.release();
    let joined = probe.join_for_cleanup_after_release().await;
    let final_marker = std::fs::read(fx._data.path().join("exit.marker"));
    let cleanup = std::panic::AssertUnwindSafe(fx.shutdown())
        .catch_unwind()
        .await;
    let (at, fact) = match captured {
        Ok(observed) => observed,
        Err(panic) => {
            if cleanup.is_err() {
                eprintln!("fixture INVALID: normal resource cleanup failed after capture panic");
            }
            std::panic::resume_unwind(panic)
        }
    };
    if let Err(panic) = cleanup {
        std::panic::resume_unwind(panic);
    }
    assert_eq!(
        joined,
        Some((at.task, Ok(()))),
        "fixture INVALID: selected task Join"
    );
    assert!(
        at.report.problems.is_empty(),
        "fixture INVALID: {:?}",
        at.report
    );
    assert!(
        final_marker.unwrap().is_empty(),
        "normal completion clears the marker"
    );
    (at, fact)
}

#[tokio::test]
async fn a_recorded_terminal_exit_does_not_allow_host_shutdown_to_skip_its_actual_follow_join() {
    let mut fx = ResourcesFx::new().await;
    let probe = fx
        .host
        .terminals
        .hold_next_follow_for_test(crate::terminal::FollowBoundary::AfterEnd);
    let captured = std::panic::AssertUnwindSafe(async {
        let started = fx.host.terminals.start(&StartTerminal {
            workspace_id: fx.workspace_id.clone(),
            command: r#"printf 'READY\n'; if read -r -t 10 line && [ "$line" = go ]; then printf 'FROM_INPUT\n'; exit 7; else printf 'EXPIRED\n'; exit 91; fi"#.into(),
            mode: TerminalMode::Pipes,
            service_port: None,
            read_only: None,
        }).await.unwrap();
        let id = &started.instance.instance_id;
        fx.owned.push(identity(fx.host.terminals.supervisor_pid_for_test(id).unwrap()));
        fx.owned.push(terminal_identity(&fx.host, id).await);
        assert!(matches!(fx.host.terminals.input(id, "go\n", false), TerminalAnswer::Accepted));
        let _ = tokio::time::timeout(Duration::from_secs(6), probe.reached()).await
            .expect("fixture INVALID: actual Follow did not reach its final notification");
        let ended = recorded_instance(&fx.host, id);
        let output = fx.host.terminals.output(id);
        let quit_id = fx.host.request_quit().unwrap().id.unwrap();
        let ready = fx.host.confirm_quit(&quit_id).await.unwrap();
        (shutdown_at_boundary(&fx, &probe).await, (ended, output, ready))
    }).catch_unwind().await;
    let (at, (ended, output, ready)) = finish_observation(fx, &probe, captured).await;
    let bytes: Vec<u8> = output
        .chunks
        .iter()
        .flat_map(|chunk| {
            use base64::Engine as _;
            base64::engine::general_purpose::STANDARD
                .decode(&chunk.data)
                .unwrap()
        })
        .collect();
    assert!(matches!(
        ended.state,
        TerminalState::Exited {
            exit: Some(ExecExit::Code { code: 7 })
        }
    ));
    assert!(matches!(
        ended.collection,
        Some(ProcessCollection::Collected { forced: false })
    ));
    assert!(ended.stop_requested_at.is_none() && ended.ended_at.is_some());
    assert!(String::from_utf8_lossy(&bytes).contains("FROM_INPUT"));
    assert_eq!(ready.phase, QuitPhase::Ready);
    assert!(
        at.pending == Some(at.task) && !at.marker_before_release.is_empty(),
        "Host must wait for the same Follow after the terminal end record: task={:?}, pending={:?}, marker={:?}",
        at.task,
        at.pending,
        at.marker_before_release
    );
}

#[tokio::test]
async fn a_completed_run_does_not_allow_host_shutdown_to_skip_its_actual_drive_join() {
    let fx = ResourcesFx::new().await;
    let probe = fx.host.runs.hold_drive_on_status_close_for_test();
    let captured = std::panic::AssertUnwindSafe(async {
        let run = fx.start("say hello to durio");
        let ended = fx.finished(&run.id).await;
        let attempts = fx.upstream.captured().await.len();
        let id = fx.host.request_quit().unwrap().id.unwrap();
        let ready = fx.host.confirm_quit(&id).await.unwrap();
        (
            shutdown_at_boundary(&fx, &probe).await,
            (ended, attempts, ready),
        )
    })
    .catch_unwind()
    .await;
    let (at, (ended, attempts, ready)) = finish_observation(fx, &probe, captured).await;
    assert_eq!(ended.run.status, RunStatus::Completed);
    assert_eq!(ended.run.output.as_deref(), Some("SYNTHETIC_MODEL_REPLY"));
    assert!(ended.run.stop_request.is_none() && ended.tool_calls.is_empty());
    assert_eq!(attempts, 1);
    assert_eq!(ready.phase, QuitPhase::Ready);
    assert!(
        at.pending == Some(at.task) && !at.marker_before_release.is_empty(),
        "Host must wait for the actual Drive after its status producer closes: task={:?}, pending={:?}, marker={:?}",
        at.task,
        at.pending,
        at.marker_before_release
    );
}
