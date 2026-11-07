use futures_util::FutureExt;
use tokio::io::AsyncWriteExt;

use super::*;

#[tokio::test]
async fn final_host_shutdown_joins_an_actual_open_supervisor_handshake_before_clearing_its_marker()
{
    let fx = ResourcesFx::new().await;
    let hub = &fx.host.runs.supervisors;
    let probe = hub.hold_next_handshake_return_for_test();
    let mut peer = tokio::net::UnixStream::connect(hub.control_socket_for_test())
        .await
        .unwrap();
    peer.write_all(b"{").await.unwrap();
    let captured = std::panic::AssertUnwindSafe(async {
        let selected = tokio::time::timeout(Duration::from_secs(6), async {
            loop {
                if let Some(id) = probe.selected_task_id() {
                    break id;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("fixture INVALID: actual accepted handshake was not registered");
        let id = fx.host.request_quit().unwrap().id.unwrap();
        let ready = fx.host.confirm_quit(&id).await.unwrap();
        let mut shutdown = Box::pin(fx.host.shutdown());
        let mut pending = None;
        let early = tokio::select! {
            biased;
            report = &mut shutdown => Some(report),
            actual = probe.first_actual_join_pending() => {
                pending = Some(actual);
                None
            }
        };
        let marker = std::fs::read(fx._data.path().join("exit.marker")).unwrap();
        probe.release();
        let _ = peer.shutdown().await;
        let report = match early {
            Some(report) => report,
            None => shutdown.await,
        };
        (selected, ready, pending, marker, report)
    })
    .catch_unwind()
    .await;
    probe.release();
    let _ = peer.shutdown().await;
    let joined = probe.join_for_cleanup_after_release().await;
    let cleanup = std::panic::AssertUnwindSafe(fx.shutdown())
        .catch_unwind()
        .await;
    let (selected, ready, pending, marker, report) =
        captured.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    if let Err(panic) = cleanup {
        std::panic::resume_unwind(panic)
    }
    assert_eq!(
        joined,
        Some((selected, Ok(()))),
        "fixture INVALID: actual same handshake Join"
    );
    assert!(
        report.problems.is_empty(),
        "fixture INVALID: normal Host cleanup: {report:?}"
    );
    assert_eq!(ready.phase, durio_protocol::lifecycle::QuitPhase::Ready);
    assert!(
        pending == Some(selected) && !marker.is_empty(),
        "Host must join its actual open supervisor handshake: task={selected:?}, pending={pending:?}, marker={marker:?}"
    );
}
