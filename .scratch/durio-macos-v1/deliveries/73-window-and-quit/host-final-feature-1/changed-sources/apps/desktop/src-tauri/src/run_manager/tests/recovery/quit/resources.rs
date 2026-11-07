//! 真实 Host 的退出资源和最终协调。
use super::*;
use durio_protocol::lifecycle::{QuitResourceKind, QuitResourceState};

mod final_commit;
mod force_held;
mod full_stop;
mod pump_join;
mod task_joins;

struct ResourcesFx {
    host: Box<Host>,
    upstream: FakeUpstream,
    workspace: PathBuf,
    workspace_id: String,
    _data: tempfile::TempDir,
    _exec: tempfile::TempDir,
    _tools: tempfile::TempDir,
    _project: tempfile::TempDir,
    owned: Vec<durio_platform::ProcessIdentity>,
}

impl ResourcesFx {
    async fn new() -> Self {
        Self::with_upstream(FakeUpstream::start().await).await
    }

    async fn with_upstream(upstream: FakeUpstream) -> Self {
        let data = tempfile::tempdir().unwrap();
        let exec = tempfile::tempdir().unwrap();
        let tools = tempfile::tempdir().unwrap();
        let project = tempfile::tempdir().unwrap();
        std::fs::write(
            project.path().join("durio-marker.txt"),
            "DURIO_WORKSPACE_MARKER\n",
        )
        .unwrap();
        let mut owned = vec![identity(upstream.pid())];
        let base_url = upstream.base_url();
        let sources = ModelSources {
            environment: Box::new(move |name| {
                Some(match name {
                    "DURIO_MODEL_SERVICE" => "synthetic-73-host".into(),
                    "DURIO_MODEL_BASE_URL" => base_url.clone(),
                    "DURIO_MODEL_ID" => "fake-model".into(),
                    "DURIO_MODEL_CREDENTIAL_ENV" => "DURIO_FAKE_UPSTREAM_KEY".into(),
                    "DURIO_FAKE_UPSTREAM_KEY" => SYNTHETIC_UPSTREAM_KEY.into(),
                    _ => return None,
                })
            }),
            credentials: Arc::new(crate::test_support::FakeCredentials::default()),
            keychain_service: "app.durio.test.synthetic73".into(),
        };
        let home = exec.path().join("account-home");
        std::fs::create_dir_all(home.join("Library/Keychains")).unwrap();
        let area = StdArc::new(AppDataArea::reacquire(data.path()).unwrap());
        let Launched::Ready(host) = Host::start_with_home(
            area.clone(),
            GatewayLaunch::development,
            SupervisorLaunch {
                program: supervisor_program(),
                exec_area: exec.path().to_path_buf(),
            },
            sources,
            Box::new(|_| {}),
            home,
        )
        .await
        .unwrap() else {
            panic!("isolated synthetic-model Host starts");
        };
        register_host_tools(&host, &area, tools.path(), exec.path()).await;
        let mut status = host.gateway_status.clone();
        let connected = tokio::time::timeout(
            Duration::from_secs(20),
            status.wait_for(|update| matches!(update.status, GatewayStatus::Connected { .. })),
        )
        .await
        .unwrap()
        .unwrap()
        .clone();
        let GatewayStatus::Connected { pid, .. } = connected.status else {
            unreachable!()
        };
        owned.push(identity(pid));
        host.workbench
            .open(async { Ok(Some(project.path().to_path_buf())) })
            .await;
        let workspace = project.path().canonicalize().unwrap();
        let workspace_id = host.workbench.current().unwrap().unwrap().workspace.id;
        assert!(
            host.runs.readiness().blocked.is_none(),
            "actual Host toolchain/Gateway/synthetic model ready before exercise"
        );
        Self {
            host,
            upstream,
            workspace,
            workspace_id,
            _data: data,
            _exec: exec,
            _tools: tools,
            _project: project,
            owned,
        }
    }

    fn start(&self, input: &str) -> RunSummary {
        match self
            .host
            .runs
            .start_run(&new_turn(&self.workspace_id, input, &key()))
            .unwrap()
        {
            RunAcceptance::Accepted { run, .. } => run,
            other => panic!("actual Host accepts synthetic request: {other:?}"),
        }
    }

    async fn detail_when(&self, run_id: &str, done: impl Fn(&RunDetail) -> bool) -> RunDetail {
        for _ in 0..600 {
            let detail = self.host.runs.run_detail(run_id).unwrap().unwrap();
            if done(&detail) {
                return detail;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!(
            "real fixture did not reach the required bounded observation: {:?}",
            self.host.runs.run_detail(run_id)
        );
    }

    async fn finished(&self, run_id: &str) -> RunDetail {
        self.detail_when(run_id, |detail| {
            !matches!(detail.run.status, RunStatus::Accepted | RunStatus::Running)
                && detail
                    .model_requests
                    .iter()
                    .flat_map(|request| &request.attempts)
                    .all(|attempt| attempt.state != AttemptState::InFlight)
        })
        .await
    }

    async fn cleanup(mut self) -> crate::host::ShutdownReport {
        let gateway_pid = self.owned[1].pid;
        let report = self.host.shutdown().await;
        let upstream = self.upstream.shutdown().await;
        let remaining: Vec<_> = self
            .owned
            .into_iter()
            .filter(|before| {
                durio_platform::current()
                    .running_process(before.pid)
                    .unwrap()
                    .is_some_and(|now| now.identity == *before)
            })
            .collect();
        assert!(
            upstream.is_ok(),
            "owned synthetic upstream normal kill/wait: {upstream:?}"
        );
        assert!(
            report.gateway.problems().is_empty() && report.supervisors.problems().is_empty(),
            "actual physical Host resource cleanup failed: {report:?}"
        );
        assert!(
            report
                .gateway
                .outcomes
                .iter()
                .any(|outcome| outcome.pid == gateway_pid),
            "result belongs to actual captured Gateway"
        );
        assert!(
            remaining.is_empty(),
            "actual pid+started identities remain after normal cleanup: {remaining:?}"
        );
        report
    }

    async fn shutdown(self) {
        let report = self.cleanup().await;
        assert!(
            report.problems.is_empty(),
            "normal Host resource cleanup failed: {report:?}"
        );
    }
}

#[tokio::test]
async fn a_quit_review_lists_the_run_and_dispatched_tool_in_an_unselected_workspace_without_stopping_them()
 {
    let mut fx = ResourcesFx::new().await;
    // shell-probe is an existing actual fake-upstream scenario. The command is finite even on a broken test path.
    std::fs::write(
        fx.workspace.join("durio-probe.sh"),
        r#"echo $$ > durio-shell.pid
end=$((SECONDS+12))
while [ ! -e durio-go ] && [ "$SECONDS" -lt "$end" ]; do sleep 0.02; done
[ -e durio-go ] || exit 91
echo DURIO_PROBE_DONE
"#,
    )
    .unwrap();
    let run = fx.start("durio-fake:shell-probe");
    let running = fx
        .detail_when(&run.id, |detail| {
            detail.tool_calls.iter().any(|tool| {
                matches!(tool.state, ToolCallState::Running)
                    && tool.process_leader.is_some()
                    && tool.supervisor_pid.is_some()
            })
        })
        .await;
    let tool = running
        .tool_calls
        .iter()
        .find(|tool| tool.process_leader.is_some())
        .unwrap()
        .clone();
    fx.owned.push(identity(tool.supervisor_pid.unwrap()));
    fx.owned.push(identity(tool.process_leader.unwrap()));
    let second = tempfile::tempdir().unwrap();
    fx.host
        .workbench
        .open(async { Ok(Some(second.path().to_path_buf())) })
        .await;
    let selected_before = fx.host.workbench.current().unwrap().unwrap().workspace.id;
    let reviewed = fx.host.request_quit().unwrap();
    let repeated = fx.host.request_quit().unwrap();
    let observed = fx.host.runs.run_detail(&run.id).unwrap().unwrap();
    let selected_after = fx.host.workbench.current().unwrap().unwrap().workspace.id;
    fx.host
        .cancel_quit(reviewed.id.as_deref().unwrap())
        .unwrap();
    std::fs::write(fx.workspace.join("durio-go"), "go").unwrap();
    let ended = fx.finished(&run.id).await;
    let actual = ended
        .tool_calls
        .iter()
        .find(|call| call.id == tool.id)
        .unwrap();
    let completed_by_go = matches!(
        actual.state,
        ToolCallState::Exited {
            exit_code: 0,
            signal: None
        }
    ) && matches!(
        actual.collection,
        Some(ProcessCollection::Collected { forced: false })
    );
    let final_not_stopped = ended.run.stop_request.is_none()
        && ended
            .tool_calls
            .iter()
            .all(|call| call.host_stop.is_none() && !call.stop_requested);
    let original_root = fx.workspace.display().to_string();
    fx.shutdown().await;

    assert!(
        completed_by_go,
        "explicit go must produce actual Exited(0) and non-forced collection after cancel: {ended:?}"
    );
    assert!(
        final_not_stopped,
        "cancel must leave no final Run stop or ToolCall stop fact: {ended:?}"
    );
    assert_eq!(
        reviewed.id, repeated.id,
        "a repeated quit request keeps the same review"
    );
    assert_eq!(
        selected_before, selected_after,
        "review does not switch the selected Workspace"
    );
    assert!(
        observed.run.stop_request.is_none()
            && observed
                .tool_calls
                .iter()
                .all(|call| call.host_stop.is_none()),
        "review/cancel does not stop work"
    );
    for (kind, id) in [
        (QuitResourceKind::Run, &run.id),
        (QuitResourceKind::ToolCall, &tool.id),
    ] {
        assert!(
            reviewed
                .resources
                .iter()
                .any(|resource| resource.kind == kind
                    && resource.id == *id
                    && resource.workspace_root.as_deref() == Some(original_root.as_str())
                    && resource.state == QuitResourceState::Active),
            "quit review must include actual unselected-Workspace Run/ToolCall before any stop: {reviewed:?}"
        );
    }
}

#[tokio::test]
async fn a_quit_review_lists_the_actual_inflight_model_attempt_without_relabeling_it_as_finished() {
    let fx = ResourcesFx::new().await;
    let run = fx.start("durio-fake:model-held");
    let inflight = fx
        .detail_when(&run.id, |detail| {
            detail
                .model_requests
                .iter()
                .flat_map(|request| &request.attempts)
                .any(|attempt| attempt.state == AttemptState::InFlight && attempt.sent_at.is_some())
        })
        .await;
    let attempt = inflight
        .model_requests
        .iter()
        .flat_map(|request| &request.attempts)
        .find(|attempt| attempt.state == AttemptState::InFlight)
        .unwrap()
        .clone();
    let mut sent = 0;
    for _ in 0..400 {
        sent = fx.upstream.captured().await.len();
        if sent > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let reviewed = fx.host.request_quit().unwrap();
    let during = fx.host.runs.run_detail(&run.id).unwrap().unwrap();
    fx.host
        .cancel_quit(reviewed.id.as_deref().unwrap())
        .unwrap();
    let mut released = 0;
    for _ in 0..400 {
        released += fx.upstream.release().await;
        if released > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let ended = fx.finished(&run.id).await;
    let actual_attempt = ended
        .model_requests
        .iter()
        .flat_map(|request| &request.attempts)
        .find(|entry| entry.id == attempt.id)
        .unwrap()
        .clone();
    fx.shutdown().await;

    assert!(
        actual_attempt.state == AttemptState::Completed
            && actual_attempt.http_status == Some(200)
            && actual_attempt.ended_at.is_some()
            && actual_attempt.has_response_record
            && actual_attempt.error.is_none(),
        "explicit release must yield this actual Attempt's normal completed response: {actual_attempt:?}"
    );
    assert_eq!(
        ended.run.status,
        RunStatus::Completed,
        "cancel preserves the existing real Run"
    );
    assert_eq!(
        ended.run.output.as_deref(),
        Some("SYNTHETIC_HELD_MODEL_REPLY"),
        "the existing real fake scenario returns its expected response after release"
    );
    assert!(
        ended.run.stop_request.is_none()
            && ended
                .tool_calls
                .iter()
                .all(|call| call.host_stop.is_none() && !call.stop_requested),
        "cancel cannot silently stop the held model Run: {ended:?}"
    );
    assert!(
        released > 0 && sent == 1,
        "actual synthetic upstream request was held and explicitly released"
    );
    assert!(
        ended
            .model_requests
            .iter()
            .flat_map(|request| &request.attempts)
            .all(|entry| entry.state != AttemptState::InFlight),
        "all actual attempts finish before cleanup"
    );
    assert!(
        during.run.stop_request.is_none()
            && during
                .model_requests
                .iter()
                .flat_map(|request| &request.attempts)
                .any(|entry| entry.id == attempt.id
                    && entry.state == AttemptState::InFlight
                    && entry.ended_at.is_none()),
        "review does not invent a completed/canceled model result"
    );
    assert!(
        reviewed
            .resources
            .iter()
            .any(|resource| resource.id == attempt.id
                && serde_json::to_value(resource.kind).unwrap()
                    == serde_json::json!("modelAttempt")
                && resource.state == QuitResourceState::Active),
        "quit review must include the actually sent in-flight model Attempt with its real identity: {reviewed:?}"
    );
}

#[tokio::test]
async fn a_quit_review_lists_the_actual_retained_job_after_its_source_run_ends_and_cancel_preserves_the_service()
 {
    use durio_protocol::app::ApprovalAnswer;
    use durio_protocol::terminal::TerminalState;
    let mut fx = ResourcesFx::new().await;
    let KeptService {
        port,
        instance,
        job_id,
        allowed,
        released,
        source_ended,
    } = fx.kept_service().await;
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
                && resource.id == source_ended.run.id
                && resource.state != QuitResourceState::Ended),
        "an ended source Run cannot be presented as current live work: {reviewed:?}"
    );
}

struct KeptService {
    port: u16,
    instance: String,
    job_id: String,
    allowed: durio_protocol::app::ApprovalAnswer,
    released: u64,
    source_ended: RunDetail,
}

impl ResourcesFx {
    /// Same real grant/keep/held response source for review/cancel and confirmed Job shutdown.
    async fn kept_service(&mut self) -> KeptService {
        use durio_protocol::app::{ApprovalDecision, ApprovalState};
        use durio_protocol::terminal::{InstanceOwner, ServiceState};
        // The actual existing serve.pl protocol; bound its lifetime without changing fake events.
        std::fs::write(
            self.workspace.join("serve.pl"),
            format!(
                "$SIG{{ALRM}} = sub {{ exit 91 }}; alarm 20;\n{}",
                crate::test_support::SERVE_PL
            ),
        )
        .unwrap();
        let port = crate::test_support::free_port();
        let run = self.start(&format!("durio-fake:kept-dev-server durio-port={port}"));
        let waiting = self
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
        let allowed = self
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
            let records = CoreStore::lock(self.host.workbench.store())
                .unwrap()
                .terminals(&self.workspace_id)
                .unwrap();
            let found = records.iter().find(|record| {
                record.view.instance.owner
                    == (InstanceOwner::Run {
                        run_id: run.id.clone(),
                    })
            });
            if let Some(record) = found {
                if let Ok(view) = self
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
        self.owned.push(identity(
            self.host
                .terminals
                .supervisor_pid_for_test(&instance)
                .unwrap(),
        ));
        self.owned
            .push(terminal_identity(&self.host, &instance).await);
        let retained = self.host.runs.keep_service(&instance).unwrap();
        let InstanceOwner::Job { job_id, .. } = retained.instance.owner else {
            panic!("actual user keep produces a Job owner");
        };
        let mut released = 0;
        for _ in 0..400 {
            released += self.upstream.release().await;
            if released > 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let source_ended = self.finished(&run.id).await;
        KeptService {
            port,
            instance,
            job_id,
            allowed,
            released,
            source_ended,
        }
    }
}

#[tokio::test]
async fn confirming_quit_stops_the_actual_retained_job_by_its_captured_instance_before_ready() {
    use durio_protocol::app::ApprovalAnswer;
    use durio_protocol::lifecycle::QuitPhase;
    use durio_protocol::terminal::{InstanceOwner, TerminalState};
    let mut fx = ResourcesFx::new().await;
    let KeptService {
        port,
        instance,
        job_id,
        allowed,
        released,
        source_ended,
    } = fx.kept_service().await;
    let before = recorded_instance(&fx.host, &instance);
    let gateway = fx.owned[1];
    let review = fx.host.request_quit().unwrap();
    let confirmed = fx.host.confirm_quit(review.id.as_deref().unwrap()).await;
    let at_reply = recorded_instance(&fx.host, &instance);
    let source_after = fx
        .host
        .runs
        .run_detail(&source_ended.run.id)
        .unwrap()
        .unwrap();
    let control_alive = fx.host.gateway.lock().unwrap().is_some()
        && durio_platform::current()
            .running_process(gateway.pid)
            .unwrap()
            .is_some_and(|now| now.identity == gateway);
    let marker_kept = !std::fs::read(fx._data.path().join("exit.marker"))
        .unwrap()
        .is_empty();
    // If confirmation was broken, still let this finite owned fixture exit normally before assertions.
    std::fs::write(fx.workspace.join("stop-serving"), "normal cleanup fallback").unwrap();
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(2))
        .build()
        .unwrap();
    let _ = client.get(format!("http://127.0.0.1:{port}/")).send().await;
    let ended = terminal_ended(&fx.host, &instance).await;
    fx.shutdown().await;

    assert!(
        matches!(allowed, ApprovalAnswer::Applied { .. }) && released > 0,
        "actual user grant/keep/source response completed"
    );
    assert!(
        !matches!(
            ended.state,
            TerminalState::Exited {
                exit: Some(durio_protocol::supervisor::ExecExit::Code { code: 91 })
            }
        ),
        "the finite fixture expiry91 is INVALID, not a successful requested Job stop: {ended:?}"
    );
    assert!(
        matches!(before.owner, InstanceOwner::Job { job_id: ref actual, .. } if *actual == job_id)
            && before.ended_at.is_none()
            && before.stop_requested_at.is_none(),
        "real retained Job is live before confirmation: {before:?}"
    );
    assert!(
        confirmed
            .as_ref()
            .is_ok_and(|view| view.phase == QuitPhase::Ready
                && view
                    .resources
                    .iter()
                    .any(|resource| resource.kind == QuitResourceKind::BackgroundJob
                        && resource.id == job_id
                        && resource.state == QuitResourceState::Ended)),
        "confirmation must stop and wait for the captured Job instance before Ready: {confirmed:?}, {at_reply:?}"
    );
    assert!(
        at_reply.instance_id == instance
            && at_reply.stop_requested_at.is_some()
            && at_reply.ended_at.is_some()
            && matches!(at_reply.state, TerminalState::Exited { exit: Some(_) })
            && matches!(
                at_reply.collection,
                Some(ProcessCollection::Collected { .. })
            ),
        "Job UI identity cannot be filtered away or used as an instance ID; actual intent/exit/collection required: {at_reply:?}"
    );
    assert_eq!(source_after.run.status, RunStatus::Completed);
    assert!(
        source_after.run.stop_request.is_none(),
        "stopping the retained Job does not revive or stop its ended source Run"
    );
    assert!(
        control_alive && marker_kept,
        "first confirmation keeps the same Gateway and abnormal marker until final commit"
    );
}

mod availability;
mod consumer_joins;
mod handshake_join;
mod record_failure;
mod relay_parent;
