#[tokio::test]
async fn a_quit_review_lists_the_actual_retained_job_after_its_source_run_ends_and_cancel_preserves_the_service()
 {
    use durio_protocol::app::{ApprovalAnswer, ApprovalDecision, ApprovalState};
    use durio_protocol::terminal::{InstanceOwner, ServiceState, TerminalState};
    let mut fx = ResourcesFx::new().await;
    // The actual existing serve.pl protocol; bound its lifetime without changing fake events.
    std::fs::write(
        fx.workspace.join("serve.pl"),
        format!(
            "$SIG{{ALRM}} = sub {{ exit 91 }}; alarm 20;\n{}",
            crate::test_support::SERVE_PL
        ),
    )
    .unwrap();
    let port = crate::test_support::free_port();
    let run = fx.start(&format!("durio-fake:kept-dev-server durio-port={port}"));
    let waiting = fx
        .detail_when(&run.id, |detail| {
            detail
                .approvals
                .iter()
                .any(|approval| matches!(approval.state, ApprovalState::Pending))
        })
        .await;
    let approval = waiting
        .approvals
        .iter()
        .find(|approval| matches!(approval.state, ApprovalState::Pending))
        .unwrap();
    let allowed = fx
        .host
        .runs
        .answer_approval(
            &approval.id,
            &ApprovalDecision::Approve {
                save_as_rule: false,
            },
        )
        .unwrap();
    let mut ready = None;
    for _ in 0..600 {
        let records = CoreStore::lock(fx.host.workbench.store())
            .unwrap()
            .terminals(&fx.workspace_id)
            .unwrap();
        let found = records.iter().find(|record| {
            record.view.instance.owner
                == (InstanceOwner::Run {
                    run_id: run.id.clone(),
                })
        });
        if let Some(record) = found {
            if let Ok(view) = fx
                .host
                .terminals
                .run_instance(&record.view.instance.instance_id, &run.id)
            {
                if matches!(
                    view.service.as_ref().map(|service| &service.state),
                    Some(ServiceState::Ready { .. })
                ) {
                    ready = Some(view);
                    break;
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let service =
        ready.expect("actual bounded synthetic service becomes ready after real approval");
    let instance = service.instance.instance_id.clone();
    fx.owned.push(identity(
        fx.host
            .terminals
            .supervisor_pid_for_test(&instance)
            .unwrap(),
    ));
    fx.owned.push(terminal_identity(&fx.host, &instance).await);
    let retained = fx.host.runs.keep_service(&instance).unwrap();
    let InstanceOwner::Job { job_id, .. } = retained.instance.owner else {
        panic!("actual user keep produces a Job owner");
    };
    let mut released = 0;
    for _ in 0..400 {
        released += fx.upstream.release().await;
        if released > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let source_ended = fx.finished(&run.id).await;
    let second = tempfile::tempdir().unwrap();
    fx.host
        .workbench
        .open(async { Ok(Some(second.path().to_path_buf())) })
        .await;
    let reviewed = fx.host.request_quit().unwrap();
    fx.host
        .cancel_quit(reviewed.id.as_deref().unwrap())
        .unwrap();
    // Prove the same service actually answers after cancel, then request its own normal exit.
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(2))
        .build()
        .unwrap();
    let health = client.get(format!("http://127.0.0.1:{port}/")).send().await;
    let healthy = match health {
        Ok(response) => {
            response.status() == reqwest::StatusCode::OK
                && response.text().await.ok().as_deref() == Some("ok")
        }
        Err(_) => false,
    };
    std::fs::write(
        fx.workspace.join("stop-serving"),
        "normal finite fixture exit",
    )
    .unwrap();
    let _ = client.get(format!("http://127.0.0.1:{port}/")).send().await;
    let mut final_instance = None;
    for _ in 0..600 {
        let current = recorded_instance(&fx.host, &instance);
        if current.ended_at.is_some()
            && matches!(
                current.collection,
                Some(ProcessCollection::Collected { .. })
            )
        {
            final_instance = Some(current);
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let original_root = fx.workspace.display().to_string();
    fx.shutdown().await;
    let final_instance = final_instance.expect("finite service actual end+collection before business assertions; a resource timeout is fixture-invalid");

    assert!(
        matches!(allowed, ApprovalAnswer::Applied { .. }) && released > 0,
        "actual grant and held source response were released"
    );
    assert_eq!(source_ended.run.status, RunStatus::Completed);
    assert!(
        source_ended.run.stop_request.is_none()
            && source_ended
                .tool_calls
                .iter()
                .all(|call| call.host_stop.is_none() && !call.stop_requested),
        "review/cancel cannot alter a completed source Run's stop facts"
    );
    assert_eq!(
        source_ended.run.output.as_deref(),
        Some("SYNTHETIC_DEV_SERVER_KEPT")
    );
    assert!(
        healthy,
        "cancel preserves the same actual retained service response"
    );
    assert!(
        matches!(
            final_instance.state,
            TerminalState::Exited {
                exit: Some(durio_protocol::supervisor::ExecExit::Code { code: 0 })
            }
        ) && matches!(
            final_instance.collection,
            Some(ProcessCollection::Collected { forced: false })
        ) && final_instance.stop_requested_at.is_none(),
        "normal stop-serving exit0 after cancel, no hidden stop or expiry91: {final_instance:?}"
    );
    assert!(
        reviewed
            .resources
            .iter()
            .any(|resource| resource.kind == QuitResourceKind::BackgroundJob
                && resource.id == job_id
                && resource.state == QuitResourceState::Active
                && resource.workspace_root.as_deref() == Some(original_root.as_str())),
        "review must list the actual retained Job independently of its completed source Run: {reviewed:?}"
    );
    assert!(
        !reviewed
            .resources
            .iter()
            .any(|resource| resource.kind == QuitResourceKind::Run
                && resource.id == run.id
                && resource.state != QuitResourceState::Ended),
        "an ended source Run cannot be presented as current live work: {reviewed:?}"
    );
}
