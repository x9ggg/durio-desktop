//! 下一真实入口RED候选；尚未应用到产品测试模块、未编译或执行。
use super::*;
use durio_protocol::lifecycle::{QuitResourceKind, QuitResourceState};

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
        let data = tempfile::tempdir().unwrap();
        let exec = tempfile::tempdir().unwrap();
        let tools = tempfile::tempdir().unwrap();
        let project = tempfile::tempdir().unwrap();
        std::fs::write(
            project.path().join("durio-marker.txt"),
            "DURIO_WORKSPACE_MARKER\n",
        )
        .unwrap();
        let upstream = FakeUpstream::start().await;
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

    async fn shutdown(mut self) {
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
            report.problems.is_empty(),
            "normal Host resource cleanup failed: {report:?}"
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
