#[tokio::test]
async fn a_canceled_shutdown_wait_keeps_the_owned_gateway_result_and_its_actual_log_failure() {
    let data = tempfile::tempdir().unwrap();
    let exec = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(data.path().join("logs/gateway.log")).unwrap();
    let host: StdArc<Host> = StdArc::from(reopen(data.path(), exec.path()).await);
    let mut status = host.gateway_status.clone();
    let update = tokio::time::timeout(
        Duration::from_secs(20),
        status.wait_for(|update| matches!(update.status, GatewayStatus::Connected { .. })),
    )
    .await
    .unwrap()
    .unwrap()
    .clone();
    let GatewayStatus::Connected { pid, .. } = update.status else {
        unreachable!()
    };
    let gateway = identity(pid);
    let (entered, release) = host.hold_shutdown_after_take_for_test();
    let waiting = {
        let host = host.clone();
        tokio::spawn(async move { host.shutdown().await })
    };
    tokio::time::timeout(Duration::from_secs(2), entered)
        .await
        .unwrap()
        .unwrap();
    let taken_while_waiting = host.gateway.lock().unwrap().is_none();
    waiting.abort();
    let caller_canceled = waiting.await.is_err_and(|error| error.is_cancelled());
    let receiver_still_owned = release.send(()).is_ok();
    // Only observe this captured identity; the actual Gateway task/OwnedChild performs all shutdown.
    let mut gateway_gone = false;
    for _ in 0..600 {
        gateway_gone = !durio_platform::current()
            .running_process(gateway.pid)
            .unwrap()
            .is_some_and(|now| now.identity == gateway);
        if gateway_gone {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let repeated = host.shutdown().await;
    let again = host.shutdown().await;
    let marker_kept = !std::fs::read(data.path().join("exit.marker"))
        .unwrap()
        .is_empty();

    assert!(
        taken_while_waiting && caller_canceled,
        "fixture canceled the actual caller after Gateway extraction"
    );
    assert!(
        gateway_gone,
        "captured actual Gateway identity remains after normal owned shutdown"
    );
    assert!(
        repeated.supervisors.problems().is_empty(),
        "current actual self-check/supervisor cleanup: {repeated:?}"
    );
    assert_eq!(
        again.problems, repeated.problems,
        "a repeated shutdown retains the same actual result"
    );
    let outcomes = |report: &crate::host::ShutdownReport| {
        report
            .gateway
            .outcomes
            .iter()
            .map(|outcome| (outcome.pid, outcome.collection, outcome.log.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        outcomes(&again),
        outcomes(&repeated),
        "repeated shutdown preserves the same actual Gateway outcomes and log failures"
    );
    eprintln!("shutdown_wait_seam: release_receiver_available={receiver_still_owned}");
    assert!(
        repeated
            .gateway
            .outcomes
            .iter()
            .any(|outcome| outcome.pid == gateway.pid && outcome.log.is_err())
            && repeated
                .problems
                .iter()
                .any(|problem| problem.contains("gateway.log"))
            && marker_kept,
        "canceling a shutdown waiter must retain the owned actual Gateway/log failure instead of reporting empty clean shutdown: receiver_owned={receiver_still_owned}, marker_kept={marker_kept}, {repeated:?}"
    );
}
