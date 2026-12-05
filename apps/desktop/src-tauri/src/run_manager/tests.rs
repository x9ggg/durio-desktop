//! 端到端：宿主 RunManager → 真实 Gateway（钉住的 Node）内的真实 Pi SDK 1.4.0 → 宿主中继 → 假上游进程。
//! 不使用模拟的 Pi 事件；只用合成凭证。

mod detached_jobs;
mod fts;
mod git_effects;
mod git_environment;
mod git_log;
mod linked_worktrees;
mod power;
mod storage_full;

use std::path::PathBuf;
use std::time::Duration;

use durio_protocol::app::{
    AttemptState, AttemptUsage, AttemptView, ToolCallRecords, ToolCallState,
};

use super::*;
use crate::data_area::AppDataArea;
use crate::gateway::{Gateway, GatewayLaunch};
use crate::redact::REDACTED;
use crate::supervisor::{SupervisorHub, SupervisorLaunch};
use crate::test_support::{
    FakeUpstream, SYNTHETIC_UPSTREAM_KEY, all_file_bytes, contains, supervisor_program,
};

type GatewayFrameFilter = Box<dyn FnMut(GatewayFrame) -> Option<GatewayFrame> + Send>;

struct Fx {
    /// 旧测试保留原 backstop；新所有权夹具显式关闭，只使用实际 Child／Supervisor 收束。
    extra_cleanup: bool,
    _data: tempfile::TempDir,
    /// 执行侧数据区（与应用数据区、Workspace 分离）。
    exec_area: tempfile::TempDir,
    _project: tempfile::TempDir,
    /// 合成的项目工具链（Homebrew 布局的假 node／npm 脚本），已登记。
    tools: tempfile::TempDir,
    data: PathBuf,
    /// 本测试登记的临时 Workspace（含无破坏性的标记文件）。
    workspace: PathBuf,
    upstream: FakeUpstream,
    gateway: Option<Gateway>,
    manager: Arc<RunManager>,
    store: Arc<Mutex<CoreStore>>,
    workspace_id: String,
    events: Arc<Mutex<Vec<UiEvent>>>,
    /// Gateway 发来的原始帧（宿主脱敏之前），即 Gateway 实际持有的内容。
    frames: Arc<Mutex<Vec<GatewayFrame>>>,
    /// 直达 `RunManager::drive()` 帧通道的发送端（供真实帧注入测试使用）。
    frames_tx: mpsc::UnboundedSender<GatewayFrame>,
    /// 可选 Gateway 帧拦截器（在真实帧进入 `RunManager::drive()` 前过滤或改写）。
    frame_filter: Arc<Mutex<Option<GatewayFrameFilter>>>,
    /// 置位后 Gateway 的 ToolExecCancelled 不交给宿主（模拟 Gateway 迟迟不响应 abortRun）。
    withhold_cancels: Arc<std::sync::atomic::AtomicBool>,
    /// 宿主写入前门控所用的未保存缓冲（票 51）。
    buffers: Arc<crate::buffers::Buffers>,
    /// 终端实例（票 64）；Agent 经 `dev_server` 启动的服务实例也在其中（票 65）。
    terminals: Arc<crate::terminal::Terminals>,
    /// 同一 Workspace 的 Git 面板（票 100）；只有 `fx_with_real_git` 的工具链能真正执行面板 Git。
    panel: Arc<crate::git_panel::GitPanel>,
    /// 重新打开核心库、另建面板读回记录时用（票 100）。
    area: Arc<AppDataArea>,
    panel_parts: (
        Arc<SupervisorHub>,
        Arc<crate::toolchain::Toolchain>,
        Arc<BlobStore>,
    ),
    /// 凭证库替身：`Model::Keychain` 的命名凭证 `fake-upstream`（票 70 轮换时改写它）。
    credentials: Arc<crate::test_support::FakeCredentials>,
}

struct ReadOnlyBlobDirectories(Vec<(PathBuf, std::fs::Permissions)>);

impl ReadOnlyBlobDirectories {
    fn freeze(&mut self, path: PathBuf) {
        use std::os::unix::fs::PermissionsExt;

        let original = std::fs::metadata(&path).unwrap().permissions();
        self.0.push((path.clone(), original));
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o500)).unwrap();
    }
}

impl Drop for ReadOnlyBlobDirectories {
    fn drop(&mut self) {
        for (path, original) in self.0.drain(..).rev() {
            let _ = std::fs::set_permissions(path, original);
        }
    }
}

#[derive(Clone, Copy)]
enum Model {
    Fake,
    /// 服务名称与上游地址里都含有凭证值。
    CredentialInMetadata,
    /// 复审 F1 的合成配置：凭证变量名与模型 ID 都含凭证值，配置被拒绝。
    CredentialInModelId,
    /// 已保存的设置（修订 1），凭证按命名引用从凭证库替身读取（票 69）。
    Keychain,
    Unconfigured,
}

async fn fx_with(model: Model, launch: impl FnOnce(Arc<AppDataArea>) -> GatewayLaunch) -> Fx {
    fx_supervised(model, launch, supervisor_program()).await
}

async fn fx_supervised(
    model: Model,
    launch: impl FnOnce(Arc<AppDataArea>) -> GatewayLaunch,
    supervisor: PathBuf,
) -> Fx {
    fx_supervised_in_home(model, launch, supervisor, None).await
}

async fn fx_supervised_in_home(
    model: Model,
    launch: impl FnOnce(Arc<AppDataArea>) -> GatewayLaunch,
    supervisor: PathBuf,
    account_home: Option<PathBuf>,
) -> Fx {
    fx_built(model, launch, supervisor, account_home, None).await
}

/// 工具链登记本机真实的 Command Line Tools，面板 Git 与 Run 使用同一份登记（票 100）。
async fn fx_with_real_git() -> Fx {
    fx_built(
        Model::Fake,
        GatewayLaunch::development,
        supervisor_program(),
        None,
        Some(PathBuf::from("/Library/Developer/CommandLineTools")),
    )
    .await
}

async fn fx_built(
    model: Model,
    launch: impl FnOnce(Arc<AppDataArea>) -> GatewayLaunch,
    supervisor: PathBuf,
    account_home: Option<PathBuf>,
    command_line_tools: Option<PathBuf>,
) -> Fx {
    fx_built_with_power(
        model,
        launch,
        supervisor,
        account_home,
        command_line_tools,
        None,
    )
    .await
}

/// 票 175 端到端夹具：共享单一 `ExecutionGate` 给 Gateway、SupervisorHub 与 RunManager，
/// 开启 `require_host_reconcile: true`，并允许注入短心跳与唤醒核对窗。
async fn fx_with_power_options(heartbeat_interval: Duration, wake_window: Duration) -> Fx {
    fx_built_with_power(
        Model::Fake,
        GatewayLaunch::development,
        supervisor_program(),
        None,
        None,
        Some((heartbeat_interval, wake_window)),
    )
    .await
}

async fn fx_built_with_power(
    model: Model,
    launch: impl FnOnce(Arc<AppDataArea>) -> GatewayLaunch,
    supervisor: PathBuf,
    account_home: Option<PathBuf>,
    command_line_tools: Option<PathBuf>,
    power_options: Option<(Duration, Duration)>,
) -> Fx {
    let data = tempfile::tempdir().unwrap();
    let exec_area = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    std::fs::write(
        project.path().join("durio-marker.txt"),
        "DURIO_WORKSPACE_MARKER\n",
    )
    .unwrap();
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let mut store = CoreStore::open(area.clone()).unwrap().0;
    let workspace_id = store
        .register_workspace(project.path().to_str().unwrap())
        .unwrap()
        .id;
    let store = Arc::new(Mutex::new(store));
    let upstream = FakeUpstream::start().await;
    let shared_gate = power_options.map(|_| Arc::new(crate::execution_gate::ExecutionGate::new()));
    let gateway = match (power_options, &shared_gate) {
        (Some((hb, _)), Some(gate)) => Gateway::start_with_options(
            launch(area.clone()),
            crate::gateway::GatewayOptions {
                execution_gate: gate.clone(),
                heartbeat_interval: hb,
                heartbeat_max_missed: 3,
                require_host_reconcile: true,
            },
        ),
        _ => Gateway::start(launch(area.clone())),
    };
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = events.clone();
    let credentials = Arc::new(crate::test_support::FakeCredentials::default());
    credentials.set(
        KEYCHAIN_SERVICE,
        "fake-upstream",
        Ok(SYNTHETIC_UPSTREAM_KEY),
    );
    let base_url = upstream.base_url();
    let port = upstream.port;
    let environment: crate::model_service::Environment = match model {
        Model::Fake => Box::new(move |name| {
            let value = match name {
                "DURIO_MODEL_SERVICE" => "fake-upstream (test)".to_owned(),
                "DURIO_MODEL_BASE_URL" => base_url.clone(),
                "DURIO_MODEL_ID" => "fake-model".to_owned(),
                "DURIO_MODEL_CREDENTIAL_ENV" => "DURIO_FAKE_UPSTREAM_KEY".to_owned(),
                "DURIO_FAKE_UPSTREAM_KEY" => SYNTHETIC_UPSTREAM_KEY.to_owned(),
                _ => return None,
            };
            Some(value)
        }),
        Model::CredentialInMetadata => Box::new(move |name| {
            let value = match name {
                "DURIO_MODEL_SERVICE" => format!("fake {SYNTHETIC_UPSTREAM_KEY}"),
                "DURIO_MODEL_BASE_URL" => {
                    format!("http://127.0.0.1:{port}/k/{SYNTHETIC_UPSTREAM_KEY}/v1")
                }
                "DURIO_MODEL_ID" => "fake-model".to_owned(),
                "DURIO_MODEL_CREDENTIAL_ENV" => "DURIO_FAKE_UPSTREAM_KEY".to_owned(),
                "DURIO_FAKE_UPSTREAM_KEY" => SYNTHETIC_UPSTREAM_KEY.to_owned(),
                _ => return None,
            };
            Some(value)
        }),
        Model::CredentialInModelId => Box::new(|name| {
            let value = match name {
                "DURIO_MODEL_BASE_URL" => "http://127.0.0.1:9/v1",
                "DURIO_MODEL_CREDENTIAL_ENV" => "KEY_SYNTHETIC_SECRET",
                "KEY_SYNTHETIC_SECRET" => "SYNTHETIC_SECRET",
                "DURIO_MODEL_ID" => "model-SYNTHETIC_SECRET",
                _ => return None,
            };
            Some(value.to_owned())
        }),
        Model::Keychain => {
            store
                .lock()
                .unwrap()
                .save_model_settings(&durio_protocol::app::ModelSettings {
                    label: "OpenDesign (fake)".into(),
                    base_url: upstream.base_url(),
                    model_id: "fake-model".into(),
                    credential_name: "fake-upstream".into(),
                })
                .unwrap();
            Box::new(|_| None)
        }
        Model::Unconfigured => Box::new(|_| None),
    };
    let model = Arc::new(
        crate::model_service::ModelSources::new(
            environment,
            credentials.clone(),
            KEYCHAIN_SERVICE.into(),
        )
        .with_known_secrets(area.logs().secrets.clone()),
    );
    let frames = Arc::new(Mutex::new(Vec::new()));
    let (frames_tx, frames_rx) = mpsc::unbounded_channel();
    let pump_tx = frames_tx.clone();
    let mut from_gateway = gateway.take_frames().unwrap();
    let tap = frames.clone();
    let frame_filter: Arc<Mutex<Option<GatewayFrameFilter>>> = Arc::new(Mutex::new(None));
    let filter_slot = frame_filter.clone();
    let withhold_cancels = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let withheld = withhold_cancels.clone();
    tokio::spawn(async move {
        // 扣留的取消就像 Gateway 从没发出过：同一 Run 之后的事件序号随之前移，不留下序号缺口。
        let mut withheld_so_far: HashMap<String, u64> = HashMap::new();
        while let Some(mut frame) = from_gateway.recv().await {
            tap.lock().unwrap().push(frame.clone());
            if let GatewayFrame::RunEvent { run_id, seq, event } = &mut frame {
                let shift = withheld_so_far.entry(run_id.clone()).or_default();
                if matches!(event, RunEvent::ToolExecCancelled { .. })
                    && withheld.load(std::sync::atomic::Ordering::SeqCst)
                {
                    *shift += 1;
                    continue;
                }
                *seq -= *shift;
            }
            let forwarded = {
                let mut guard = filter_slot.lock().unwrap();
                match guard.as_mut() {
                    Some(f) => f(frame),
                    None => Some(frame),
                }
            };
            let Some(frame) = forwarded else {
                continue;
            };
            if pump_tx.send(frame).is_err() {
                return;
            }
        }
    });
    let home = account_home.unwrap_or_else(|| data.path().join("synthetic-account-home"));
    std::fs::create_dir_all(home.join("Library/Keychains")).unwrap();
    let supervisors = match &shared_gate {
        Some(gate) => {
            let hub = SupervisorHub::start_with_gate(
                area.clone(),
                SupervisorLaunch {
                    program: supervisor,
                    exec_area: exec_area.path().to_path_buf(),
                },
                home.clone(),
                gate.clone(),
            );
            if let Some((hb, _)) = power_options {
                hub.set_heartbeat_for_test(hb, 3);
            }
            hub
        }
        None => SupervisorHub::start(
            area.clone(),
            SupervisorLaunch {
                program: supervisor,
                exec_area: exec_area.path().to_path_buf(),
            },
            home.clone(),
        ),
    };
    supervisors.self_check().await;
    let tools = tempfile::tempdir().unwrap();
    let toolchain = crate::test_support::registered_toolchain_with_clt(
        tools.path(),
        &area,
        exec_area.path(),
        &store,
        command_line_tools.unwrap_or_else(|| tools.path().join("CommandLineTools")),
    )
    .await;
    let gate_sink = events.clone();
    let buffers = crate::buffers::Buffers::new(
        store.clone(),
        Arc::new(move |event| gate_sink.lock().unwrap().push(event)),
    );
    let supervisors = Arc::new(supervisors);
    let workbench = Arc::new(crate::workspace::Workbench::new(
        store.clone(),
        crate::workspace::ProtectedDirs::new(&home, area.root()),
    ));
    let terminal_sink = events.clone();
    let writes = WriteCoordinator::new();
    let terminals = crate::terminal::Terminals::new(crate::terminal::TerminalDeps {
        store: store.clone(),
        supervisors: supervisors.clone(),
        toolchain: toolchain.clone(),
        workbench: workbench.clone(),
        writes: writes.clone(),
        notify: Arc::new(move |event| terminal_sink.lock().unwrap().push(event)),
        open_url: Arc::new(|_| Ok(())),
    });
    let storage_full = store.lock().unwrap().storage_full();
    let sf_sink = events.clone();
    storage_full.attach_notify(Arc::new(move |event| sf_sink.lock().unwrap().push(event)));
    let blobs = Arc::new(BlobStore::with_storage_full(area.clone(), storage_full));
    let manager = RunManager::start(RunDeps {
        store: store.clone(),
        blobs: blobs.clone(),
        supervisors: supervisors.clone(),
        toolchain: toolchain.clone(),
        writes,
        buffers: buffers.clone(),
        terminals: terminals.clone(),
        model,
        retry: TEST_RETRY,
        gateway: gateway.link(),
        frames: frames_rx,
        tool_reads: gateway.take_tool_reads().unwrap(),
        notify: Box::new(move |event| sink.lock().unwrap().push(event)),
    })
    .await
    .unwrap();
    if let Some((_, wake_window)) = power_options {
        manager.set_wake_reconcile_window_for_test(wake_window);
    }
    let mut status = gateway.status();
    tokio::time::timeout(
        Duration::from_secs(20),
        status.wait_for(|u| !matches!(u.status, GatewayStatus::Starting)),
    )
    .await
    .expect("gateway settles")
    .unwrap();
    let panel = crate::git_panel::GitPanel::new(
        workbench,
        supervisors.clone(),
        toolchain.clone(),
        blobs.clone(),
        manager.writes(),
    );
    Fx {
        panel,
        area,
        panel_parts: (supervisors, toolchain, blobs),
        extra_cleanup: true,
        data: data.path().to_path_buf(),
        workspace: project.path().canonicalize().unwrap(),
        _data: data,
        exec_area,
        _project: project,
        tools,
        upstream,
        gateway: Some(gateway),
        manager,
        store,
        workspace_id,
        events,
        frames,
        frames_tx,
        frame_filter,
        withhold_cancels,
        buffers,
        terminals,
        credentials,
    }
}

/// 一次新目标的提交：没有附件、没有未保存门控的决定。
fn new_turn(workspace_id: &str, input: &str, key: &str) -> TurnSubmission {
    TurnSubmission {
        workspace_id: workspace_id.to_owned(),
        task_id: None,
        input: input.to_owned(),
        attachments: vec![],
        gate_decision: None,
        idempotency_key: key.to_owned(),
    }
}

/// 新的幂等键（界面每次提交铸造一个）。
fn key() -> String {
    uuid::Uuid::now_v7().to_string()
}

async fn fx() -> Fx {
    fx_with(Model::Fake, GatewayLaunch::development).await
}

impl Drop for Fx {
    /// 用例在服务实例收束之前失败时，执行监督器随运行时被强制结束，实例的进程来不及收束：按记录的组长收回（票 65）。
    fn drop(&mut self) {
        if !self.extra_cleanup {
            return;
        }
        crate::test_support::kill_fakes(&self.data);
        let store = self.store.lock().unwrap_or_else(|e| e.into_inner());
        crate::test_support::kill_unended_terminals(&store);
    }
}

impl Fx {
    /// 以新的幂等键提交一次输入，返回受理的 Run。
    fn start(&self, input: &str) -> RunSummary {
        match self
            .manager
            .start_run(&new_turn(&self.workspace_id, input, &key()))
        {
            Ok(RunAcceptance::Accepted {
                run,
                replayed: false,
            }) => run,
            other => panic!("a new submission is accepted as a new run: {other:?}"),
        }
    }

    /// 以新的幂等键在指定 Workspace 提交一次输入并断言进入 Run 队列（票 173）。
    fn start_queued_in(
        &self,
        workspace_id: &str,
        input: &str,
    ) -> durio_protocol::app::QueuedRunView {
        match self
            .manager
            .start_run(&new_turn(workspace_id, input, &key()))
        {
            Ok(RunAcceptance::Queued {
                queue_item,
                replayed: false,
            }) => queue_item,
            other => panic!("expected queued submission: {other:?}"),
        }
    }

    /// 等待持久化排队项被调度器派发为正式 Run 并返回 `run_id`（票 173）。
    async fn wait_queue_dispatched(&self, queue_id: &str) -> String {
        for _ in 0..400 {
            if let Some(item) = self.store.lock().unwrap().queue_item(queue_id).unwrap()
                && item.state == durio_protocol::app::QueueItemState::Dispatched
                && let Some(run_id) = item.run_id
            {
                return run_id;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!(
            "queue item {queue_id} was not dispatched in time: {:?}",
            self.store.lock().unwrap().queue_item(queue_id)
        );
    }

    /// 等待指定目录上的后台批次结算释放 `WriteLease`（票 173：顺序测试启动下一 Run 前避免命中 5ms 结算窗口）。
    async fn wait_workspace_idle(&self, workspace_id: &str) {
        let Some((root, identity)) = self
            .store
            .lock()
            .unwrap()
            .workspace_root(workspace_id)
            .unwrap()
        else {
            return;
        };
        let scope = WriteScope::new(root, identity);
        for _ in 0..400 {
            if !self.manager.writes().has_overlapping_hold(&scope) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
    }

    /// 先保存这次输入的用户消息（票 60：受理前必须落盘）与交给模型的项目事实（这里只有票 67 的计划摘要），之后
    /// Blob 库变得不可写时，只有中继的记录写不进去。
    fn keep_prompt(&self, input: &str) {
        let plan = crate::verification::draft(
            &self.store,
            &self.workspace,
            None,
            input,
            &self.manager.redactor(),
        )
        .unwrap();
        for text in [input.to_owned(), crate::verification::brief(&plan.items)] {
            self.manager
                .blobs
                .put(text.as_bytes(), "text/plain; charset=utf-8")
                .unwrap();
        }
    }

    fn read_only_blobs(&self) -> ReadOnlyBlobDirectories {
        let blobs = self.data.join("blobs");
        // 已预存 prompt 的分片目录也要禁写。仅禁写根目录时，哈希同前缀的请求仍可写进已有分片。
        let mut permissions = ReadOnlyBlobDirectories(Vec::new());
        for entry in std::fs::read_dir(&blobs).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_dir() {
                permissions.freeze(entry.path());
            }
        }
        permissions.freeze(blobs);
        permissions
    }

    /// 等 Run 结束（含中继在响应结束后的落盘）。
    async fn finished(&self, run_id: &str) -> RunDetail {
        self.finished_with_poll_limit(run_id, 600).await
    }

    async fn finished_with_poll_limit(&self, run_id: &str, polls: u32) -> RunDetail {
        for _ in 0..polls {
            let detail = self.manager.run_detail(run_id).unwrap().unwrap();
            let ended = !matches!(detail.run.status, RunStatus::Accepted | RunStatus::Running);
            let recorded = detail
                .model_requests
                .iter()
                .flat_map(|r| &r.attempts)
                .all(|a| a.state != AttemptState::InFlight);
            if ended && recorded {
                return detail;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("run did not finish: {:?}", self.manager.run_detail(run_id));
    }

    fn attempts(detail: &RunDetail) -> Vec<AttemptView> {
        detail
            .model_requests
            .iter()
            .flat_map(|r| r.attempts.clone())
            .collect()
    }

    /// Gateway 发来的原始帧，逐行。
    fn frames_text(&self) -> String {
        let frames = self.frames.lock().unwrap();
        let lines: Vec<String> = frames.iter().map(|f| format!("{f:?}")).collect();
        lines.join("\n")
    }

    async fn stop_gateway(&mut self) {
        if let Some(gateway) = self.gateway.take() {
            gateway.shutdown().await;
        }
    }

    async fn shutdown(mut self) {
        self.stop_gateway().await;
    }
}

#[tokio::test]
async fn an_input_runs_real_pi_through_the_relay_and_its_trace_reads_back_from_the_store() {
    let fx = fx().await;
    assert_eq!(fx.manager.readiness().blocked, None);

    let accepted = fx.start("say hello to durio");
    // Accepted 返回时 Run 已在核心库中。
    assert_eq!(fx.store.lock().unwrap().runs().unwrap()[0].id, accepted.id);
    assert!(matches!(
        accepted.status,
        RunStatus::Accepted | RunStatus::Running
    ));
    let detail = fx.finished(&accepted.id).await;

    assert_eq!(detail.run.status, RunStatus::Completed);
    assert_eq!(detail.run.output.as_deref(), Some("SYNTHETIC_MODEL_REPLY"));
    assert_eq!(detail.run.input, "say hello to durio");
    assert_eq!(detail.run.trace_gap, None);
    assert_eq!(detail.binding.agent_provider, "pi-sdk");
    assert_eq!(
        detail.binding.sdk_package,
        "@earendil-works/pi-coding-agent"
    );
    assert_eq!(detail.binding.sdk_version, "1.4.0");
    assert!(
        detail
            .binding
            .relay_endpoint
            .ends_with(&format!("/runs/{}/v1", accepted.id))
    );
    assert_eq!(detail.binding.upstream_base_url, fx.upstream.base_url());

    let attempts = Fx::attempts(&detail);
    let [attempt] = attempts.as_slice() else {
        panic!("one model request with one attempt: {attempts:?}")
    };
    assert_eq!(detail.model_requests[0].seq, 1);
    assert_eq!(attempt.state, AttemptState::Completed);
    let usage = attempt.usage.final_report.clone().unwrap();
    assert_eq!(
        (usage.input_tokens, usage.output_tokens, usage.total_tokens),
        (Some(5), Some(3), Some(8))
    );

    let captured = fx.upstream.captured().await;
    assert_eq!(
        captured.len(),
        1,
        "Pi sent exactly one request, via the relay"
    );
    assert_eq!(captured[0]["url"], "/v1/responses");
    assert_eq!(
        captured[0]["headers"]["authorization"],
        format!("Bearer {SYNTHETIC_UPSTREAM_KEY}")
    );
    let records = fx.manager.attempt_records(&attempt.id).unwrap();
    let request = records.request.unwrap();
    assert_eq!(
        request.body,
        captured[0]["body"].as_str().unwrap(),
        "stored payload = upstream payload"
    );
    assert!(request.body.contains("say hello to durio"));
    assert!(
        request
            .headers
            .contains(&("authorization".into(), REDACTED.into()))
    );
    let response = records.response.unwrap();
    assert_eq!(
        response.events.last().unwrap().event.as_deref(),
        Some("response.completed")
    );

    let events = fx.events.lock().unwrap().clone();
    assert!(events.contains(&UiEvent::RunChanged(RunChanged {
        run_id: accepted.id.clone()
    })));
    assert!(events.contains(&UiEvent::RunOutput(RunOutputUpdate {
        run_id: accepted.id.clone(),
        text: "SYNTHETIC_MODEL_REPLY".into()
    })));

    // 已知秘密不在核心库、Blob、日志或交给 UI 的数据里。
    let ui =
        serde_json::to_string(&(fx.manager.runs().unwrap(), &detail, &request, &response)).unwrap();
    assert!(!ui.contains(SYNTHETIC_UPSTREAM_KEY));
    let mut fx = fx;
    fx.stop_gateway().await; // 日志写完；数据目录仍保留
    let files = all_file_bytes(&fx.data);
    assert!(files.iter().any(|(p, _)| p.ends_with("gateway.log")));
    for (path, bytes) in files {
        assert!(
            !contains(&bytes, SYNTHETIC_UPSTREAM_KEY),
            "key leaked into {}",
            path.display()
        );
    }
}

#[tokio::test]
async fn the_gateway_never_receives_the_upstream_credential_and_shown_metadata_is_redacted() {
    let mut fx = fx_with(Model::CredentialInMetadata, GatewayLaunch::development).await;
    let shown = fx.manager.readiness().model_service.unwrap();
    assert!(
        !format!("{shown:?}").contains(SYNTHETIC_UPSTREAM_KEY),
        "{shown:?}"
    );
    assert_eq!(shown.label, format!("fake {REDACTED}"));
    assert!(shown.base_url.ends_with(&format!("/k/{REDACTED}/v1")));

    let echoed = fx.start("durio-fake:echo-key-stream");
    let refused = fx.start("durio-fake:echo-key");
    let echoed = fx.finished(&echoed.id).await;
    let refused = fx.finished(&refused.id).await;

    assert_eq!(echoed.run.status, RunStatus::Completed);
    assert_eq!(
        echoed.run.output.as_deref(),
        Some(&*format!("echo Bearer {REDACTED}"))
    );
    assert!(matches!(refused.run.status, RunStatus::Failed { .. }));
    let captured = fx.upstream.captured().await;
    assert_eq!(captured.len(), 2);
    for request in &captured {
        assert_eq!(request["authOk"], true, "the host credential is injected");
        assert_eq!(
            request["url"],
            format!("/k/{SYNTHETIC_UPSTREAM_KEY}/v1/responses"),
            "sent to the configured address, not the redacted one"
        );
    }
    let frames = fx.frames_text();
    assert!(frames.contains("Finished"), "{frames}");
    assert!(
        !frames.contains(SYNTHETIC_UPSTREAM_KEY),
        "the Gateway received the credential: {frames}"
    );
    assert!(
        frames.contains(&format!("echo Bearer {REDACTED}")),
        "Pi got the redacted reply from the relay: {frames}"
    );
    let ui = serde_json::to_string(&(fx.manager.runs().unwrap(), &echoed, &refused)).unwrap();
    assert!(!ui.contains(SYNTHETIC_UPSTREAM_KEY), "{ui}");
    assert!(echoed.binding.upstream_base_url.contains(REDACTED));

    fx.stop_gateway().await;
    for (path, bytes) in all_file_bytes(&fx.data) {
        assert!(
            !contains(&bytes, SYNTHETIC_UPSTREAM_KEY),
            "key leaked into {}",
            path.display()
        );
    }
}

const KEYCHAIN_SERVICE: &str = "app.durio.desktop.test.model-service";

/// 端到端测试的重试策略：次数与总时限同产品默认值，退避缩短（票 70）。
const TEST_RETRY: crate::relay::RetryPolicy = crate::relay::RetryPolicy {
    max_retries: 2,
    deadline: Duration::from_secs(20 * 60),
    backoff: [Duration::from_millis(10), Duration::from_millis(40)],
};

/// 票 69：凭证按已保存设置的命名引用由宿主从凭证库读取，经中继注入；Gateway 与核心库都拿不到它，
/// Run 记下受理时实际使用的凭证来源。
#[tokio::test]
async fn a_credential_from_the_keychain_reaches_only_the_upstream_and_the_run_records_its_source() {
    let mut fx = fx_with(Model::Keychain, GatewayLaunch::development).await;
    let source = "登录钥匙串 fake-upstream（设置修订 1）";
    assert_eq!(
        fx.manager
            .readiness()
            .model_service
            .unwrap()
            .credential_source,
        source
    );

    let run = fx.start("durio-fake:echo-key-stream");
    let detail = fx.finished(&run.id).await;

    assert_eq!(detail.run.status, RunStatus::Completed, "{:?}", detail.run);
    assert_eq!(
        detail.run.output.as_deref(),
        Some(&*format!("echo Bearer {REDACTED}")),
        "the upstream saw the keychain credential; durio shows it redacted"
    );
    assert_eq!(detail.binding.credential_source.as_deref(), Some(source));
    let captured = fx.upstream.captured().await;
    assert_eq!(captured.len(), 1);
    assert_eq!(
        captured[0]["authOk"], true,
        "the keychain credential is injected"
    );
    let frames = fx.frames_text();
    assert!(frames.contains("Finished"), "{frames}");
    assert!(
        !frames.contains(SYNTHETIC_UPSTREAM_KEY),
        "the Gateway received the credential: {frames}"
    );
    fx.stop_gateway().await;
    for (path, bytes) in all_file_bytes(&fx.data) {
        assert!(
            !contains(&bytes, SYNTHETIC_UPSTREAM_KEY),
            "key leaked into {}",
            path.display()
        );
    }
}

#[tokio::test]
async fn a_relay_token_that_does_not_match_never_reaches_the_upstream() {
    let fx = fx().await;
    fx.manager
        .tamper_relay_token
        .store(true, std::sync::atomic::Ordering::SeqCst);

    let run = fx.start("hello");
    let detail = fx.finished(&run.id).await;

    assert!(
        matches!(&detail.run.status, RunStatus::Failed { stage: RunFailureStage::Model, detail } if detail.contains("401")),
        "{:?}",
        detail.run.status
    );
    assert!(fx.upstream.captured().await.is_empty());
    assert_eq!(
        detail.run.model_request_count, 0,
        "a refused request is not a model request"
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn upstream_faults_through_real_pi_keep_what_was_received_and_never_claim_success() {
    let fx = fx().await;
    // 票 173 默认并发上限为 2；此用例并发触发 3 条独立故障场景，先调至 3。
    fx.manager.set_max_concurrent_runs(3).unwrap();

    let http = fx.start("durio-fake:http-error");
    let cut = fx.start("durio-fake:stream-cut");
    let no_usage = fx.start("durio-fake:no-usage");
    let http = fx.finished(&http.id).await;
    let cut = fx.finished(&cut.id).await;
    let no_usage = fx.finished(&no_usage.id).await;

    assert!(matches!(
        http.run.status,
        RunStatus::Failed {
            stage: RunFailureStage::Model,
            ..
        }
    ));
    let http_attempt = &Fx::attempts(&http)[0];
    assert_eq!(
        (http_attempt.state, http_attempt.http_status),
        (AttemptState::HttpError, Some(500))
    );
    let http_body = fx
        .manager
        .attempt_records(&http_attempt.id)
        .unwrap()
        .response
        .unwrap()
        .body
        .unwrap();
    assert!(http_body.contains("synthetic upstream failure"));

    assert!(matches!(
        cut.run.status,
        RunStatus::Failed {
            stage: RunFailureStage::Model,
            ..
        }
    ));
    assert_eq!(
        cut.run.output.as_deref(),
        Some("SYNTHETIC_MODEL_REPLY"),
        "partial output is kept"
    );
    let cut_attempt = &Fx::attempts(&cut)[0];
    assert_eq!(cut_attempt.state, AttemptState::StreamInterrupted);
    let cut_events = fx
        .manager
        .attempt_records(&cut_attempt.id)
        .unwrap()
        .response
        .unwrap()
        .events;
    assert!(
        cut_events
            .iter()
            .any(|e| e.event.as_deref() == Some("response.output_text.delta"))
    );

    assert_eq!(no_usage.run.status, RunStatus::Completed);
    for attempt in [http_attempt, cut_attempt, &Fx::attempts(&no_usage)[0]] {
        assert_eq!(
            attempt.usage.final_report, None,
            "missing usage is not zero"
        );
    }
    let partial = cut_attempt.usage.snapshot.clone().unwrap();
    assert_eq!(
        (
            partial.input_tokens,
            partial.output_tokens,
            partial.total_tokens
        ),
        (Some(5), Some(1), Some(6)),
        "usage reported before the cut is kept"
    );
    assert_eq!(Fx::attempts(&no_usage)[0].usage, AttemptUsage::default());
    fx.shutdown().await;
}

#[tokio::test]
async fn when_the_trace_cannot_be_recorded_the_run_stops_and_shows_the_gap() {
    let fx = fx().await;

    // 请求阶段：Blob 库不可写 → 请求不发往上游。
    fx.keep_prompt("hello");
    let read_only_blobs = fx.read_only_blobs();
    let before_send = fx.start("hello");
    let before_send = fx.finished(&before_send.id).await;
    drop(read_only_blobs);

    assert!(
        fx.upstream.captured().await.is_empty(),
        "nothing was sent without a record"
    );
    assert!(
        before_send
            .run
            .trace_gap
            .as_deref()
            .unwrap()
            .contains("请求记录保存失败")
    );
    assert!(!matches!(before_send.run.status, RunStatus::Completed));

    // 响应阶段：核心库拒绝写入 Attempt 的结束事实。
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_finish BEFORE UPDATE OF state ON attempt
         BEGIN SELECT RAISE(ABORT, 'injected write failure'); END",
    );
    let after_send = fx.start("hello again");
    let mut gap = None;
    for _ in 0..400 {
        let run = fx.manager.run_detail(&after_send.id).unwrap().unwrap().run;
        if run.trace_gap.is_some()
            && !matches!(run.status, RunStatus::Accepted | RunStatus::Running)
        {
            gap = Some(run);
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let run = gap.expect("the response-phase gap is shown");

    assert!(
        run.trace_gap
            .as_deref()
            .unwrap()
            .contains("injected write failure")
    );
    assert_eq!(fx.upstream.captured().await.len(), 1);
    fx.shutdown().await;
}

#[tokio::test]
async fn without_a_model_service_or_a_pi_capable_gateway_no_run_is_accepted() {
    let unconfigured = fx_with(Model::Unconfigured, GatewayLaunch::development).await;
    let blocked = unconfigured.manager.readiness().blocked.unwrap();
    assert!(blocked.contains("未配置模型服务"), "{blocked}");
    assert!(
        unconfigured
            .manager
            .start_run(&new_turn(&unconfigured.workspace_id, "hi", &key()))
            .is_err()
    );
    assert!(unconfigured.manager.runs().unwrap().is_empty());
    unconfigured.shutdown().await;

    let no_pi = fx_with(Model::Fake, |area| fake_gateway(area, "[]", "")).await;
    assert_eq!(
        no_pi.manager.readiness().blocked.as_deref(),
        Some("Gateway 未声明 Pi SDK Provider")
    );
    assert!(
        no_pi
            .manager
            .start_run(&new_turn(&no_pi.workspace_id, "hi", &key()))
            .is_err()
    );
    assert!(no_pi.manager.runs().unwrap().is_empty());
    no_pi.shutdown().await;
}

#[tokio::test]
async fn a_refused_model_id_keeps_runs_blocked_and_the_reason_shown_never_carries_the_credential() {
    let fx = fx_with(Model::CredentialInModelId, GatewayLaunch::development).await;

    let readiness = fx.manager.readiness();
    let blocked = readiness.blocked.clone().unwrap();
    let shown = serde_json::to_string(&readiness).unwrap();
    let refused = fx
        .manager
        .start_run(&new_turn(&fx.workspace_id, "hi", &key()))
        .unwrap_err();

    assert!(blocked.contains("模型 ID"), "{blocked}");
    assert!(!shown.contains("SYNTHETIC_SECRET"), "{shown}");
    assert!(!refused.contains("SYNTHETIC_SECRET"), "{refused}");
    assert!(fx.manager.runs().unwrap().is_empty());
    assert!(fx.upstream.captured().await.is_empty());
    fx.shutdown().await;
}

#[tokio::test]
async fn a_run_in_a_workspace_whose_folder_became_unavailable_is_refused_by_the_host() {
    let fx = fx_with(Model::Fake, |area| {
        fake_gateway(
            area,
            r#"[{ id: 'pi-sdk', sdkPackage: 'fake', sdkVersion: '0', adapterVersion: '0' }]"#,
            "",
        )
    })
    .await;
    assert_eq!(
        fx.manager.readiness().blocked,
        None,
        "the host is otherwise ready"
    );

    std::fs::remove_dir_all(&fx.workspace).unwrap();
    let refused = fx
        .manager
        .start_run(&new_turn(&fx.workspace_id, "hello", &key()))
        .unwrap_err();

    assert!(refused.contains("目录不可用"), "{refused}");
    assert!(
        refused.contains(fx.workspace.to_str().unwrap()),
        "{refused}"
    );
    assert!(fx.manager.runs().unwrap().is_empty(), "no run is accepted");
    fx.shutdown().await;
}

#[tokio::test]
async fn a_run_in_a_workspace_whose_folder_only_had_its_times_changed_is_accepted() {
    let fx = fx().await;
    // 与复审 R1 相同：只改时间（macOS 会随之回拨创建时间），仍是同一个目录。
    let status = std::process::Command::new("/usr/bin/touch")
        .args(["-t", "202001010000"])
        .arg(&fx.workspace)
        .status()
        .unwrap();
    assert!(status.success(), "touch: {status}");

    let run = fx.start("hello");
    fx.finished(&run.id).await;

    assert_eq!(fx.manager.runs().unwrap().len(), 1);
    fx.shutdown().await;
}

#[tokio::test]
async fn a_run_in_a_workspace_whose_folder_was_replaced_is_refused_by_the_host() {
    let fx = fx_with(Model::Fake, |area| {
        fake_gateway(
            area,
            r#"[{ id: 'pi-sdk', sdkPackage: 'fake', sdkVersion: '0', adapterVersion: '0' }]"#,
            "",
        )
    })
    .await;
    let moved_to = tempfile::tempdir().unwrap();

    std::fs::rename(&fx.workspace, moved_to.path().join("original")).unwrap();
    std::fs::create_dir(&fx.workspace).unwrap();
    let refused = fx
        .manager
        .start_run(&new_turn(&fx.workspace_id, "hello", &key()))
        .unwrap_err();

    assert!(refused.contains("目录不可用"), "{refused}");
    assert!(fx.manager.runs().unwrap().is_empty(), "no run is accepted");
    fx.shutdown().await;
}

#[tokio::test]
async fn a_gateway_that_goes_away_mid_run_fails_the_run_at_the_gateway_stage() {
    let fx = fx_with(Model::Fake, |area| {
        fake_gateway(
            area,
            r#"[{ id: 'pi-sdk', sdkPackage: 'fake', sdkVersion: '0', adapterVersion: '0' }]"#,
            r#"s.on('data', (d) => { const f = JSON.parse(String(d).split('\n')[0]);
                 if (f.type === 'startRun') { ev(f.runId, { type: 'started' });
                   setTimeout(() => process.exit(0), 200); } });"#,
        )
    })
    .await;

    let run = fx.start("hello");
    let detail = fx.finished(&run.id).await;

    assert!(
        matches!(
            &detail.run.status,
            RunStatus::Failed {
                stage: RunFailureStage::Gateway,
                ..
            }
        ),
        "{:?}",
        detail.run.status
    );
    fx.shutdown().await;
}

const FAKE_PI: &str =
    r#"[{ id: 'pi-sdk', sdkPackage: 'fake', sdkVersion: '0', adapterVersion: '0' }]"#;

fn connected_pid(fx: &Fx) -> u32 {
    match &fx.gateway.as_ref().unwrap().status().borrow().status {
        GatewayStatus::Connected { pid, .. } => *pid,
        other => panic!("expected connected, got {other:?}"),
    }
}

/// 子进程：带假 Gateway 的完整夹具就绪后以 SIGKILL 结束自己（mutator 超时强杀测试进程）。
#[tokio::test]
#[ignore = "由 a_fake_gateway_does_not_outlive_a_killed_test_process 以子进程运行"]
async fn fake_gateway_fixture_then_killed_test_process() {
    let fx = fx_with(Model::Fake, |area| fake_gateway(area, FAKE_PI, "")).await;
    crate::test_support::report_and_die(
        &[connected_pid(&fx)],
        &[
            &fx.data,
            fx.exec_area.path(),
            &fx.workspace,
            fx.tools.path(),
        ],
    );
}

#[test]
fn a_fake_gateway_does_not_outlive_a_killed_test_process() {
    let child = crate::test_support::KilledChild::run(
        "run_manager::tests::fake_gateway_fixture_then_killed_test_process",
    );

    assert_eq!(
        child.survivors_after(Duration::from_secs(10)),
        Vec::<u32>::new(),
        "the fake gateway should exit once the test process is gone"
    );
}

/// 以子进程运行夹具的用例不替换本进程正在使用的监督器二进制：子进程里再 `cargo build` 会删除并重新复制它，
/// 本进程里同时启动监督器的用例会读到缺失或不完整的文件，命令因监督器不可用而不执行。
#[test]
fn a_child_test_process_leaves_the_supervisor_binary_of_its_parent_in_place() {
    use std::os::unix::fs::MetadataExt;
    let program = supervisor_program();
    let before = std::fs::metadata(&program).unwrap().ino();

    let _child = crate::test_support::KilledChild::run(
        "run_manager::tests::fake_gateway_fixture_then_killed_test_process",
    );

    let after = std::fs::metadata(&program).unwrap().ino();
    assert_eq!(after, before, "{} was replaced", program.display());
}

#[test]
fn a_panicking_test_takes_its_fake_gateway_down_with_it() {
    let pid = std::sync::Mutex::new(None);
    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let fx = fx_with(Model::Fake, |area| fake_gateway(area, FAKE_PI, "")).await;
            *pid.lock().unwrap() = Some(connected_pid(&fx));
            panic!("a failing assertion while the fake gateway runs");
        })
    }));
    let pid = pid.into_inner().unwrap().expect("the fake connected");
    // 少于假进程自己失去宿主后的宽限期：在这之内消失，只能是夹具结束了它。
    let gone = crate::test_support::gone_within(pid, Duration::from_secs(2));
    if !gone {
        unsafe { libc::kill(pid as libc::pid_t, libc::SIGKILL) };
    }

    assert!(panicked.is_err());
    assert!(gone, "fake gateway {pid} outlived the panic");
}

/// 按协议握手的假 Gateway：声明给定能力，`on_connected` 在握手后运行（可用变量 `s`）。
/// 脚本带着 [`crate::test_support::fake_guard_js`]：失去宿主后自行退出，[`Fx`] 丢弃时被结束。
fn fake_gateway(area: Arc<AppDataArea>, providers: &str, on_connected: &str) -> GatewayLaunch {
    use durio_protocol::PROTOCOL_VERSION;
    use durio_protocol::control::{ENV_INSTANCE, ENV_SOCKET, ENV_TOKEN};
    let guard = crate::test_support::fake_guard_js(area.root());
    let script = format!(
        "{guard}
         const net = require('node:net'); const env = process.env;
         const s = fakeGuard(net.connect(env.{ENV_SOCKET}, () => s.write(JSON.stringify({{
           type: 'hello', protocolVersion: {PROTOCOL_VERSION}, gatewayInstanceId: env.{ENV_INSTANCE},
           token: env.{ENV_TOKEN}, nodeVersion: process.version, capabilities: {{ agentProviders: {providers} }},
         }}) + '\\n')));
         // 每个 Run 一条事件流，序号从 1 起连续（与真实 Gateway 相同）。
         const seqs = {{}};
         const ev = (runId, event) => s.write(JSON.stringify({{
           type: 'runEvent', runId, seq: (seqs[runId] = (seqs[runId] ?? 0) + 1), event }}) + '\\n');
         s.once('data', (first) => {{
           {on_connected}
           // 握手确认之后的帧可能与它同在一块到达：交给上面注册的处理器，不随首块丢弃。
           const rest = String(first).split('\\n').slice(1).join('\\n');
           if (rest) s.emit('data', Buffer.from(rest));
         }});
         setInterval(() => {{}}, 1000);"
    );
    GatewayLaunch {
        args: vec!["-e".into(), script.into()],
        ..GatewayLaunch::development(area)
    }
}

/// 假 Gateway：声明 Pi Provider；收到 startRun 后用宿主给的中继端点与 token 发一次请求，
/// 把状态码写到 `probe`，再按 `then` 继续（可用变量 `f`＝startRun、`status`）。
fn probing_gateway(area: Arc<AppDataArea>, probe: &std::path::Path, then: &str) -> GatewayLaunch {
    let on_connected = format!(
        r#"s.on('data', async (d) => {{
             for (const line of String(d).split('\n').filter(Boolean)) {{
               const f = JSON.parse(line);
               if (f.type === 'abortRun') ev(f.runId, {{ type: 'finished', outcome: {{ kind: 'aborted', partialText: '' }} }});
               if (f.type !== 'startRun') continue;
               ev(f.runId, {{ type: 'started' }});
               const ask = () => fetch(f.model.baseUrl + '/responses', {{ method: 'POST',
                 headers: {{ authorization: 'Bearer ' + f.model.relayToken, 'content-type': 'application/json' }},
                 body: JSON.stringify({{ model: f.model.id, stream: true, input: 'probe' }}) }}).then(async (r) => {{ await r.text(); return r.status; }});
               const status = await ask();
               require('node:fs').appendFileSync({probe:?}, status + '\n');
               {then}
             }}
           }});"#
    );
    fake_gateway(
        area,
        r#"[{ id: 'pi-sdk', sdkPackage: 'fake', sdkVersion: '0', adapterVersion: '0' }]"#,
        &on_connected,
    )
}

#[tokio::test]
async fn a_trace_gap_asks_the_gateway_to_stop_the_run() {
    let probe_dir = tempfile::tempdir().unwrap();
    let probe = probe_dir.path().join("probe");
    let fx = fx_with(Model::Fake, |area| probing_gateway(area, &probe, "")).await;
    fx.keep_prompt("hello");
    let read_only_blobs = fx.read_only_blobs();

    let run = fx.start("hello");
    let detail = fx.finished(&run.id).await;
    drop(read_only_blobs);

    // 中止可能先于探针写入到达：等探针写完再核对。
    let mut seen = String::new();
    for _ in 0..200 {
        seen = std::fs::read_to_string(&probe).unwrap_or_default();
        if !seen.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(seen, "503\n");
    assert!(
        matches!(detail.run.status, RunStatus::Aborted { .. }),
        "the provider was told to stop: {:?}",
        detail.run.status
    );
    assert!(detail.run.trace_gap.is_some());
    fx.shutdown().await;
}

#[tokio::test]
async fn once_a_run_has_ended_its_relay_token_no_longer_works() {
    let probe_dir = tempfile::tempdir().unwrap();
    let probe = probe_dir.path().join("probe");
    let fx = fx_with(Model::Fake, |area| {
        probing_gateway(
            area,
            &probe,
            &format!(
                r#"ev(f.runId, {{ type: 'finished', outcome: {{ kind: 'completed', text: 'done' }} }});
                   setTimeout(async () => require('node:fs').appendFileSync({probe:?}, (await ask()) + '\n'), 300);"#
            ),
        )
    })
    .await;

    let run = fx.start("hello");
    fx.finished(&run.id).await;
    let mut seen = String::new();
    for _ in 0..200 {
        seen = std::fs::read_to_string(&probe).unwrap_or_default();
        if seen.lines().count() == 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }

    assert_eq!(
        seen, "200\n401\n",
        "valid during the run, refused after it ended"
    );
    assert_eq!(fx.upstream.captured().await.len(), 1);
    fx.shutdown().await;
}

#[tokio::test]
async fn provider_output_and_failure_details_are_redacted_before_storage_and_the_ui() {
    // 假 Gateway 把本 Run 的中继 token 混进流式输出与最终文本。
    let probe_dir = tempfile::tempdir().unwrap();
    let probe = probe_dir.path().join("probe");
    let fx = fx_with(Model::Fake, |area| {
        probing_gateway(
            area,
            &probe,
            &format!(
                r#"require('node:fs').writeFileSync({probe:?}, f.model.relayToken);
                   ev(f.runId, {{ type: 'output', delta: 'leak ' + f.model.relayToken.slice(0, 10) }});
                   ev(f.runId, {{ type: 'output', delta: f.model.relayToken.slice(10) + ' end' }});
                   ev(f.runId, {{ type: 'finished', outcome: {{ kind: 'completed', text: 'leak ' + f.model.relayToken }} }});"#
            ),
        )
    })
    .await;

    let run = fx.start("hello");
    let detail = fx.finished(&run.id).await;
    let token = std::fs::read_to_string(&probe).unwrap();

    assert_eq!(detail.run.output.as_deref(), Some("leak [REDACTED]"));
    let shown = format!("{:?}", fx.events.lock().unwrap());
    assert!(
        !shown.contains(&token) && !shown.contains(&token[..10]),
        "{shown}"
    );
    // 流式文本会暂扣可能是秘密前缀的结尾字符（取决于随机 token 的首字符），这里只核对已确定的部分。
    assert!(shown.contains("leak [REDACTED] "), "{shown}");
    fx.shutdown().await;

    // 真实 Pi：上游错误体回显凭证，Pi 把它带进失败说明。
    let real = self::fx().await;
    let run = real.start("durio-fake:echo-key");
    let detail = real.finished(&run.id).await;
    let RunStatus::Failed { detail: why, .. } = &detail.run.status else {
        panic!("{:?}", detail.run.status)
    };
    assert!(
        why.contains(REDACTED) && !why.contains(SYNTHETIC_UPSTREAM_KEY),
        "{why}"
    );
    real.shutdown().await;
}

#[test]
fn ui_events_map_to_their_tauri_event_names_and_payloads() {
    let changed = UiEvent::RunChanged(RunChanged { run_id: "r".into() }).into_event();
    let output = UiEvent::RunOutput(RunOutputUpdate {
        run_id: "r".into(),
        text: "t".into(),
    })
    .into_event();

    assert_eq!(
        changed,
        ("run-changed", serde_json::json!({ "runId": "r" }))
    );
    assert_eq!(
        output,
        (
            "run-output",
            serde_json::json!({ "runId": "r", "text": "t" })
        )
    );
    let busy = UiEvent::FilesBusy(durio_protocol::app::BusyFiles {
        workspace_id: "w".into(),
        paths: vec!["a.txt".into()],
    })
    .into_event();
    assert_eq!(
        busy,
        (
            "files-busy",
            serde_json::json!({ "workspaceId": "w", "paths": ["a.txt"] })
        )
    );
    // 文件面板、编辑器与验证面板都在 file-watch 上重新核对。
    let watch = UiEvent::FileWatch(durio_protocol::app::FileWatchEvent::Changed {
        workspace_id: "w".into(),
        paths: vec!["/w/a.txt".into()],
    })
    .into_event();
    assert_eq!(
        watch,
        (
            "file-watch",
            serde_json::json!({ "kind": "changed", "workspaceId": "w", "paths": ["/w/a.txt"] })
        ),
        "the files panel hears a watched change on file-watch"
    );
    // 终端面板在 terminal-changed 上重读会话，在 terminal-output 上把整段输出交给 xterm。
    let terminal = UiEvent::TerminalChanged(durio_protocol::terminal::TerminalChanged {
        session_id: "s".into(),
    })
    .into_event();
    assert_eq!(
        terminal,
        ("terminal-changed", serde_json::json!({ "sessionId": "s" })),
        "the terminal panel hears its session change on terminal-changed"
    );
    let chunk = UiEvent::TerminalOutput(durio_protocol::terminal::TerminalChunk {
        instance_id: "i".into(),
        index: 3,
        stream: durio_protocol::supervisor::OutputStream::Stderr,
        data: "boom\n".into(),
    })
    .into_event();
    assert_eq!(
        chunk,
        (
            "terminal-output",
            serde_json::json!({ "instanceId": "i", "index": 3, "stream": "stderr", "data": "boom\n" })
        ),
        "the terminal panel receives the whole output chunk on terminal-output"
    );
}

#[tokio::test]
async fn when_the_host_cannot_record_run_status_it_shows_the_gap_and_stops_the_run() {
    let probe_dir = tempfile::tempdir().unwrap();
    let probe = probe_dir.path().join("probe");
    let written = probe_dir.path().join("probe.tmp");
    // 假 Gateway 记下宿主发来的 abortRun：先写临时文件再改名，探针一出现内容就已完整（writeFileSync 先建出空文件
    // 再写入，负载下测试会在两步之间读到空文件）。
    let fx = fx_with(Model::Fake, |area| {
        fake_gateway(
            area,
            r#"[{ id: 'pi-sdk', sdkPackage: 'fake', sdkVersion: '0', adapterVersion: '0' }]"#,
            &format!(
                r#"s.on('data', (d) => {{ for (const line of String(d).split('\n').filter(Boolean)) {{
                     const f = JSON.parse(line);
                     if (f.type === 'startRun') ev(f.runId, {{ type: 'started' }});
                     if (f.type === 'abortRun') {{
                       require('node:fs').writeFileSync({written:?}, f.reason);
                       require('node:fs').renameSync({written:?}, {probe:?});
                     }}
                   }} }});"#
            ),
        )
    })
    .await;
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_status BEFORE UPDATE OF status ON run
         BEGIN SELECT RAISE(ABORT, 'injected status failure'); END",
    );

    let run = fx.start("hello");
    let mut shown = None;
    for _ in 0..400 {
        let current = fx.manager.run_detail(&run.id).unwrap().unwrap().run;
        if current.trace_gap.is_some() && probe.exists() {
            shown = Some(current);
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let shown = shown.expect("the gap is shown and the gateway was told to stop");

    assert!(shown.trace_gap.unwrap().contains("injected status failure"));
    assert!(
        std::fs::read_to_string(&probe)
            .unwrap()
            .contains("injected status failure")
    );
    assert_eq!(
        shown.status,
        RunStatus::Accepted,
        "the unwritable status is not papered over"
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn a_missing_record_reads_as_missing_but_a_damaged_one_is_reported() {
    let fx = fx().await;
    let run = fx.start("hello");
    let detail = fx.finished(&run.id).await;
    let attempt = &Fx::attempts(&detail)[0];
    let (request, response) = fx
        .store
        .lock()
        .unwrap()
        .attempt_blobs(&attempt.id)
        .unwrap()
        .unwrap();
    let blob = |id: &str| fx.data.join("blobs").join(&id[..2]).join(id);

    std::fs::remove_file(blob(&response.unwrap())).unwrap();
    let missing = fx.manager.attempt_records(&attempt.id).unwrap();
    assert!(missing.request.is_some() && missing.response.is_none());

    std::fs::write(blob(&request), "not json").unwrap();
    let damaged = fx.manager.attempt_records(&attempt.id);
    assert!(
        damaged.is_err_and(|e| e.contains("请求记录")),
        "damage is not shown as missing"
    );
    fx.shutdown().await;
}

/// 票 71：历史读取核对内容与标识。被改动的记录即使仍能解析（另一份请求记录、任意的工具输出文本），也如实报告损坏，
/// 不当作当时的记录展示。
#[tokio::test]
async fn a_damaged_record_that_still_reads_as_a_record_is_reported_not_shown() {
    let fx = fx().await;
    let run = fx.start("durio-fake:shell-ok");
    let detail = fx.finished(&run.id).await;
    let [tool] = &detail.tool_calls[..] else {
        panic!("one ToolCall: {detail:?}");
    };
    let after = &detail.model_requests[1].attempts[0];
    let blobs = fx.store.lock().unwrap().tool_call_blobs(&tool.id).unwrap();
    let output = blobs.unwrap().output_blob.unwrap();
    let (request, _) = fx
        .store
        .lock()
        .unwrap()
        .attempt_blobs(&after.id)
        .unwrap()
        .unwrap();
    let path = |id: &str| fx.manager.blobs.path_for_test(id);

    std::fs::write(path(&output), "TAMPERED OUTPUT").unwrap();
    let records = fx.manager.tool_call_records(&tool.id);
    assert!(
        records
            .as_ref()
            .is_err_and(|e| e.contains("工具输出") && e.contains(&output)),
        "a changed output is not shown as what the command printed: {records:?}"
    );

    let forged = durio_protocol::app::RequestRecord {
        method: "POST".into(),
        path: "/responses".into(),
        headers: Vec::new(),
        body: "{\"input\":[]}".into(),
    };
    std::fs::write(path(&request), serde_json::to_vec(&forged).unwrap()).unwrap();
    let attempt = fx.manager.attempt_records(&after.id);
    assert!(
        attempt.as_ref().is_err_and(|e| e.contains("请求记录")
            && e.contains(&request)
            && e.contains("内容损坏")),
        "another record under the same identity is damage: {attempt:?}"
    );
    fx.shutdown().await;
}

// ---- 票 45：shell 工具往返 ----

fn alive(pid: u32) -> bool {
    std::process::Command::new("/bin/kill")
        .args(["-0", &pid.to_string()])
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap()
        .success()
}

async fn removed(path: &std::path::Path) -> bool {
    for _ in 0..300 {
        if !path.exists() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    false
}

/// 等 `dir` 下的进程号文件写出。
async fn pid_in(dir: &std::path::Path, name: &str) -> u32 {
    for _ in 0..400 {
        if let Some(pid) = std::fs::read_to_string(dir.join(name))
            .ok()
            .and_then(|t| t.trim().parse().ok())
        {
            return pid;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("{name} never appeared in {}", dir.display());
}

async fn gone(pid: u32) -> bool {
    for _ in 0..300 {
        if !alive(pid) {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    false
}

impl Fx {
    fn records(&self, tool_call_id: &str) -> ToolCallRecords {
        self.manager.tool_call_records(tool_call_id).unwrap()
    }

    /// 登记的合成工具链的命令目录。
    fn tool_bin(&self) -> PathBuf {
        self.tools.path().canonicalize().unwrap().join("brew/bin")
    }
}

#[tokio::test]
async fn pi_runs_a_shell_command_once_in_the_workspace_through_the_host_and_replies_from_its_result()
 {
    let fx = fx().await;

    let run = fx.start("durio-fake:shell-ok");
    let detail = fx.finished(&run.id).await;

    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    assert_eq!(detail.run.output.as_deref(), Some("SYNTHETIC_TOOL_REPLY"));
    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("durio-ran.log")).unwrap(),
        "ran\n",
        "the command ran exactly once, in the Workspace"
    );

    // 工具前后两次模型调用：同一 Run、各自的 ModelRequest／Attempt，按调用标识关联到 ToolCall。
    let [before, after] = &detail.model_requests[..] else {
        panic!("one request before and one after the tool: {detail:?}");
    };
    assert_ne!(before.attempts[0].id, after.attempts[0].id);
    let [tool] = &detail.tool_calls[..] else {
        panic!("exactly one ToolCall: {detail:?}");
    };
    assert_eq!(
        tool.state,
        ToolCallState::Exited {
            exit_code: 0,
            signal: None
        }
    );
    assert_eq!(
        (tool.tool.as_str(), tool.executor.as_str()),
        ("bash", "executionSupervisor")
    );
    assert_eq!(
        tool.provider_call_id,
        "call_synthetic_shell-ok|fc_synthetic_1"
    );
    assert_eq!(tool.model_call_id, "call_synthetic_shell-ok");
    assert_eq!(
        tool.command,
        "echo ran >> durio-ran.log; cat durio-marker.txt; pwd; env"
    );
    assert_eq!(tool.workspace_root, fx.workspace.to_str().unwrap());
    assert_eq!(tool.proposed_by, before.id);
    assert_eq!(tool.result_request_id.as_deref(), Some(after.id.as_str()));
    assert_eq!(before.source_tool_call_ids, Vec::<String>::new());
    assert_eq!(after.source_tool_call_ids, vec![tool.id.clone()]);

    // 完整输出：在 Workspace 中执行，环境只有宿主构造的几项，没有任何凭证、token 或 Gateway 变量。
    let records = fx.records(&tool.id);
    let output = records.output.unwrap();
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(
        &lines[..2],
        ["DURIO_WORKSPACE_MARKER", fx.workspace.to_str().unwrap()]
    );
    let mut names: Vec<&str> = lines[2..]
        .iter()
        .filter_map(|l| l.split_once('=').map(|(name, _)| name))
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "COREPACK_HOME",
            "GIT_CONFIG_GLOBAL",
            "GIT_CONFIG_NOSYSTEM",
            "HOME",
            "PATH",
            "PWD",
            "SHLVL",
            "TMPDIR",
            "XDG_CACHE_HOME",
            "XDG_CONFIG_HOME",
            "XDG_DATA_HOME",
            "XDG_STATE_HOME",
            "ZDOTDIR",
            "_"
        ]
    );
    let home = fx.exec_area.path().join("home");
    for expected in [
        format!("HOME={}", home.display()),
        format!("ZDOTDIR={}", home.display()),
        format!("XDG_CONFIG_HOME={}/.config", home.display()),
        format!("XDG_CACHE_HOME={}/.cache", home.display()),
        format!("XDG_DATA_HOME={}/.local/share", home.display()),
        format!("XDG_STATE_HOME={}/.local/state", home.display()),
        format!("COREPACK_HOME={}/.cache/node/corepack", home.display()),
        format!(
            "PATH={}:/usr/bin:/bin:/usr/sbin:/sbin",
            fx.tool_bin().display()
        ),
    ] {
        assert!(lines.contains(&expected.as_str()), "{expected} in {output}");
    }
    // Pi 把 Gateway 自身环境交给 BashOperations；这些不是秘密、不会被脱敏，出现在输出里就说明泄入了命令。
    let gateway_home = fx.area.gateway_home();
    let provider_state = fx
        .area
        .provider_dir_path("pi-sdk", &fx.workspace_id)
        .unwrap();
    for canary in [
        fx.gateway_instance(),
        gateway_home.to_str().unwrap().to_owned(),
        provider_state.to_str().unwrap().to_owned(),
        fx.data
            .join("run")
            .join("gateway.sock")
            .to_str()
            .unwrap()
            .to_owned(),
    ] {
        assert!(
            !output.contains(&canary),
            "{canary} leaked into the command"
        );
    }
    assert_eq!(tool.output_bytes, Some(output.len() as i64));

    // 模型实际收到的结果视图取自第二次请求原文，与完整输出分开可查。
    let view = records.model_view.unwrap();
    assert_eq!(view.model_request_id, after.id);
    assert_eq!(view.attempt_id, after.attempts[0].id);
    assert!(view.output.contains("DURIO_WORKSPACE_MARKER"));
    let upstream = fx.upstream.captured().await;
    assert_eq!(upstream.len(), 2);
    assert_eq!(
        upstream[1]["toolResult"]["callId"],
        "call_synthetic_shell-ok"
    );

    // Run 结束后它的执行监督器与本 Run 的临时目录都已收束。
    let pid = tool.supervisor_pid.expect("executed by a supervisor");
    assert!(
        gone(pid).await,
        "supervisor {pid} is collected after the run"
    );
    let tmp = fx.exec_area.path().join("tmp").join(&run.id);
    assert!(
        removed(&tmp).await,
        "{} is removed after the run",
        tmp.display()
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn a_non_zero_exit_stays_a_failed_command_in_the_record_while_pi_explains_it() {
    let fx = fx().await;

    let run = fx.start("durio-fake:shell-fail");
    let detail = fx.finished(&run.id).await;

    // Pi 收到实际的失败结果后才继续回复（假上游只接受带退出码 3 的结果）；Run 完成不等于命令成功。
    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    assert_eq!(
        detail.run.output.as_deref(),
        Some("SYNTHETIC_TOOL_FAILURE_SEEN")
    );
    let [tool] = &detail.tool_calls[..] else {
        panic!("exactly one ToolCall: {detail:?}");
    };
    assert_eq!(
        tool.state,
        ToolCallState::Exited {
            exit_code: 3,
            signal: None
        }
    );
    let records = fx.records(&tool.id);
    assert_eq!(records.output.as_deref(), Some("SYNTHETIC_STDERR\n"));
    assert!(
        records
            .model_view
            .unwrap()
            .output
            .ends_with("Command exited with code 3")
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn output_beyond_pis_truncation_is_kept_whole_while_the_model_view_shows_what_pi_sent() {
    let fx = fx().await;

    let run = fx.start("durio-fake:shell-long");
    let detail = fx.finished(&run.id).await;

    assert_eq!(
        detail.run.output.as_deref(),
        Some("SYNTHETIC_LONG_OUTPUT_SEEN")
    );
    let tool = &detail.tool_calls[0];
    let records = fx.records(&tool.id);
    let expected: String = (1..=3000).map(|n| format!("{n}\n")).collect();
    assert_eq!(records.output.as_deref(), Some(expected.as_str()));
    let view = records.model_view.unwrap().output;
    assert!(view.contains("[Showing lines 1001-3000 of 3000."));
    assert!(
        !view.starts_with("1\n"),
        "the model view is Pi's truncated tail, not the full output"
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn when_the_tool_call_cannot_be_registered_the_command_never_runs_and_nothing_follows() {
    let fx = fx().await;
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_register BEFORE INSERT ON tool_call
         BEGIN SELECT RAISE(ABORT, 'injected tool registration failure'); END",
    );

    let run = fx.start("durio-fake:shell-ok");
    let detail = fx.finished(&run.id).await;

    assert!(
        !fx.workspace.join("durio-ran.log").exists(),
        "no command without a record"
    );
    assert_eq!(detail.tool_calls, vec![]);
    assert!(
        detail
            .run
            .trace_gap
            .as_deref()
            .unwrap()
            .contains("injected tool registration failure")
    );
    assert!(!matches!(detail.run.status, RunStatus::Completed));
    assert_eq!(
        fx.upstream.captured().await.len(),
        1,
        "no follow-up model request was released"
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn when_the_tool_result_cannot_be_saved_it_is_not_released_to_pi_or_the_model() {
    let fx = fx().await;
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_result BEFORE UPDATE OF state ON tool_call
         BEGIN SELECT RAISE(ABORT, 'injected tool result failure'); END",
    );

    let run = fx.start("durio-fake:shell-ok");
    let detail = fx.finished(&run.id).await;

    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("durio-ran.log")).unwrap(),
        "ran\n",
        "the command ran once and is not run again"
    );
    let [tool] = &detail.tool_calls[..] else {
        panic!("the registration is kept: {detail:?}");
    };
    assert_eq!(
        tool.state,
        ToolCallState::Running,
        "the unrecorded result is not made up"
    );
    assert!(
        detail
            .run
            .trace_gap
            .as_deref()
            .unwrap()
            .contains("injected tool result failure")
    );
    assert!(!matches!(detail.run.status, RunStatus::Completed));
    assert_eq!(
        fx.upstream.captured().await.len(),
        1,
        "no follow-up model request was released"
    );
    fx.shutdown().await;
}

impl Fx {
    /// 等 ToolCall 交给执行监督器，且命令已写下 shell 的 pid。返回 (Run 的 ToolCall, 监督器 pid, shell pid)。
    async fn slow_command_running(&self, run_id: &str) -> (String, u32, u32) {
        let pid_file = self.workspace.join("durio-shell.pid");
        for _ in 0..400 {
            let detail = self.manager.run_detail(run_id).unwrap().unwrap();
            let started = detail
                .tool_calls
                .first()
                .and_then(|t| t.supervisor_pid.map(|pid| (t.id.clone(), pid)));
            let shell = std::fs::read_to_string(&pid_file)
                .ok()
                .and_then(|text| text.trim().parse().ok());
            if let (Some((tool, supervisor)), Some(shell)) = (started, shell) {
                return (tool, supervisor, shell);
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("the slow command never started");
    }
}

/// 测试接缝：在打开闸门之前不启动真实执行监督器的程序，用来控制「等待监督器握手」这一步的时机。
pub(crate) struct GatedSupervisor {
    dir: tempfile::TempDir,
}

impl GatedSupervisor {
    pub(crate) fn new() -> Self {
        Self::with_script_after_open(&format!("exec '{}'", supervisor_program().display()))
    }

    /// 闸门打开后不握手、直接退出：「握手前退出」这一启动失败。
    pub(crate) fn exiting() -> Self {
        Self::with_script_after_open("exit 3")
    }

    fn with_script_after_open(after_open: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("gated-supervisor");
        // 启动时的隔离自检不受闸门控制，直接交给真实监督器。
        let script = format!(
            "#!/bin/sh\ncase \"$DURIO_SUPERVISOR_RUN\" in self-check-*) exec '{}';; esac\n\
             echo $$ > '{started}.tmp' && mv '{started}.tmp' '{started}'\n\
             while [ ! -e '{}' ]; do /bin/sleep 0.02; done\n{after_open}\n",
            supervisor_program().display(),
            dir.path().join("open").display(),
            started = dir.path().join("started").display(),
        );
        std::fs::write(&program, script).unwrap();
        std::fs::set_permissions(
            &program,
            std::os::unix::fs::PermissionsExt::from_mode(0o700),
        )
        .unwrap();
        Self { dir }
    }

    pub(crate) fn program(&self) -> PathBuf {
        self.dir.path().join("gated-supervisor")
    }

    pub(crate) fn open(&self) {
        std::fs::write(self.dir.path().join("open"), "").unwrap();
    }

    /// 等宿主为某个 Run 拉起它（此时宿主正在等它握手），返回它的 pid。
    pub(crate) async fn started(&self) -> u32 {
        pid_in(self.dir.path(), "started").await
    }

    pub(crate) fn block_next(&self) {
        std::fs::remove_file(self.dir.path().join("open")).unwrap();
        std::fs::remove_file(self.dir.path().join("started")).unwrap();
    }

    pub(crate) async fn take_started(&self) -> u32 {
        let pid = self.started().await;
        std::fs::remove_file(self.dir.path().join("started")).unwrap();
        pid
    }
}

impl Fx {
    /// 等 ToolCall 登记（此时宿主正在等执行监督器握手）。
    async fn tool_registered(&self, run_id: &str) -> durio_protocol::app::ToolCallView {
        for _ in 0..400 {
            let detail = self.manager.run_detail(run_id).unwrap().unwrap();
            if let Some(tool) = detail.tool_calls.into_iter().next() {
                return tool;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("no ToolCall was registered");
    }
}

#[tokio::test]
async fn a_cancel_while_the_supervisor_is_starting_is_kept_and_the_command_never_runs() {
    let gate = GatedSupervisor::new();
    let fx = fx_supervised(Model::Fake, GatewayLaunch::development, gate.program()).await;

    let run = fx.start("durio-fake:shell-ok");
    let tool = fx.tool_registered(&run.id).await;
    // Provider 在宿主等待监督器握手时取消（与 Gateway 的 ToolExecCancelled 走同一入口）。
    fx.manager.apply(
        &run.id,
        RunEvent::ToolExecCancelled {
            call_id: tool.provider_call_id.clone(),
        },
    );
    gate.open();
    let ended = fx.tool_ended(&run.id, &tool.id).await;
    fx.finished(&run.id).await;

    assert!(
        matches!(ended.state, ToolCallState::NotStarted { .. }),
        "a cancelled call is not dispatched: {:?}",
        ended.state
    );
    assert!(ended.stop_requested);
    assert!(
        !fx.workspace.join("durio-ran.log").exists(),
        "the command never ran"
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn after_a_record_failure_a_call_still_preparing_is_never_dispatched() {
    let gate = GatedSupervisor::new();
    let fx = fx_supervised(Model::Fake, GatewayLaunch::development, gate.program()).await;
    fx.withhold_cancels
        .store(true, std::sync::atomic::Ordering::SeqCst);

    let run = fx.start("durio-fake:shell-ok");
    let tool = fx.tool_registered(&run.id).await;
    // 另一项必要记录失败：宿主停止该 Run。Gateway 的取消被扣留，宿主不能靠它。
    fx.manager.on_relay_event(RelayEvent::TraceGap {
        run_id: run.id.clone(),
        detail: "synthetic record failure".into(),
    });
    gate.open();
    let ended = fx.tool_ended(&run.id, &tool.id).await;
    let detail = fx.finished(&run.id).await;

    let ToolCallState::NotStarted { detail: why } = &ended.state else {
        panic!("not dispatched after the gap: {:?}", ended.state);
    };
    assert!(why.contains("synthetic record failure"), "{why}");
    assert!(
        !ended.stop_requested,
        "the host stopped it on its own; the Provider's cancel never arrived"
    );
    assert!(
        !fx.workspace.join("durio-ran.log").exists(),
        "the command never ran"
    );
    assert!(
        detail
            .run
            .trace_gap
            .unwrap()
            .contains("synthetic record failure")
    );
    assert_eq!(fx.upstream.captured().await.len(), 1, "nothing followed");
    fx.shutdown().await;
}

/// 等待监督器握手时（`cancel` 时先收到 Provider 的取消）监督器在握手前退出。返回结束的 ToolCall。
async fn supervisor_exits_before_handshake(cancel: bool) -> durio_protocol::app::ToolCallView {
    let gate = GatedSupervisor::exiting();
    let fx = fx_supervised(Model::Fake, GatewayLaunch::development, gate.program()).await;

    let run = fx.start("durio-fake:shell-ok");
    let tool = fx.tool_registered(&run.id).await;
    let supervisor = gate.started().await;
    if cancel {
        fx.manager.cancel_tool(&run.id, &tool.provider_call_id);
    }
    gate.open();
    // 宿主再看时监督器已退出（取消在先）：测试运行时是单线程，阻塞到它退出之前宿主看不到这两件事中的任何一件。
    durio_platform::Platform::wait_child_exited(&durio_platform::current(), supervisor).unwrap();
    let ended = fx.tool_ended(&run.id, &tool.id).await;
    fx.finished(&run.id).await;

    let ToolCallState::NotStarted { detail: why } = &ended.state else {
        panic!(
            "no supervisor, so the command never started: {:?}",
            ended.state
        );
    };
    // 票 59：等握手期间收到的取消立即生效，不等握手失败；没有取消时如实报告握手前退出。
    let expected = if cancel {
        "Provider 已请求停止"
    } else {
        "执行监督器在握手前退出"
    };
    assert!(why.contains(expected), "{why}");
    assert!(
        !fx.workspace.join("durio-ran.log").exists(),
        "the command never ran"
    );
    fx.shutdown().await;
    ended
}

#[tokio::test]
async fn a_cancel_received_while_the_supervisor_fails_its_handshake_stays_on_the_call() {
    // 取消与握手失败同时可见时，结局不能取决于先看哪一个：重复几次，任一次报成握手失败即失败。
    for _ in 0..6 {
        let ended = supervisor_exits_before_handshake(true).await;
        assert!(
            ended.stop_requested,
            "the Provider asked to stop this call before it was refused"
        );
    }
}

#[tokio::test]
async fn a_supervisor_that_fails_its_handshake_without_a_cancel_records_no_stop_request() {
    let ended = supervisor_exits_before_handshake(false).await;
    assert!(!ended.stop_requested);
}

/// 一次「停止 vs 最终派发」交错的可观察结果。
struct Race {
    tool: durio_protocol::app::ToolCallView,
    /// 命令入队之前，停止已完成，或用户可见的 Run 已显示停止（缺口或已结束）。
    stopped_first: bool,
    /// 命令是否运行过（Workspace 中的临时标记）。
    ran: bool,
}

/// 在唯一派发点核对生命周期之后、命令入队之前，于另一线程执行 `stop`，最多等它完成 1 s
/// （停止若与派发互斥，就只能在命令交出之后完成）；随后看用户可见的 Run 是否已显示停止。
/// Gateway 的取消被扣留：宿主不能靠 abort 回应撤回命令。停止最终必须完成。
async fn a_stop_racing_the_dispatch(
    stop: impl Fn(&Arc<RunManager>, &str) + Send + Sync + 'static,
) -> (Fx, Race) {
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
    let fx = fx().await;
    fx.withhold_cancels.store(true, SeqCst);
    let stopped_first = Arc::new(AtomicBool::new(false));
    let stop_done = Arc::new(AtomicBool::new(false));
    let (observed, done) = (stopped_first.clone(), stop_done.clone());
    let manager = Arc::downgrade(&fx.manager);
    let stop = Arc::new(stop);
    let checked: DispatchChecked = Box::new(move |key: &ToolKey| {
        let manager = manager.upgrade().unwrap();
        let (stopper, run_id, stop, done) =
            (manager.clone(), key.0.clone(), stop.clone(), done.clone());
        let (tx, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            stop(&stopper, &run_id);
            done.store(true, SeqCst);
            let _ = tx.send(());
        });
        let wait = || finished.recv_timeout(Duration::from_secs(1)).is_ok();
        // 多线程运行时：先把本工作线程交还运行时再等，中继等其他任务（含 I/O 轮询）照常推进；
        // 否则被阻塞的工作线程会连带停住 I/O，停止根本无从与派发交错。
        let completed = match tokio::runtime::Handle::current().runtime_flavor() {
            tokio::runtime::RuntimeFlavor::MultiThread => tokio::task::block_in_place(wait),
            _ => wait(),
        };
        let shown = manager.run_detail(&key.0).unwrap().unwrap().run;
        let shown_stopped = shown.trace_gap.is_some()
            || !matches!(shown.status, RunStatus::Accepted | RunStatus::Running);
        observed.store(completed || shown_stopped, SeqCst);
    });
    assert!(fx.manager.dispatch_checked.set(checked).is_ok());

    let run = fx.start("durio-fake:shell-ok");
    let tool = fx.tool_registered(&run.id).await;
    let tool = fx.tool_ended(&run.id, &tool.id).await;
    fx.finished(&run.id).await;
    assert!(stop_done.load(SeqCst), "the stop itself went through");
    let ran = fx.workspace.join("durio-ran.log").exists();
    let stopped_first = stopped_first.load(SeqCst);
    (
        fx,
        Race {
            tool,
            stopped_first,
            ran,
        },
    )
}

impl Race {
    /// 停止与最终派发只能有一个先发生：停止先生效，则命令没有交出、记为派发点的拒绝；派发在先，
    /// 记录保留真实结局，不倒写成派发点的拒绝，命令运行过也不记为未启动。
    fn assert_one_side_won(&self, refusal: &str) {
        let Race {
            tool,
            stopped_first,
            ran,
        } = self;
        let refused = tool.state
            == ToolCallState::NotStarted {
                detail: refusal.into(),
            };
        if *stopped_first {
            assert!(
                refused && !ran,
                "the stop took effect before the enqueue, yet the command went through: {:?}, ran={ran}",
                tool.state
            );
        } else {
            assert!(!refused, "dispatched first: {:?}", tool.state);
            assert!(
                !(*ran && matches!(tool.state, ToolCallState::NotStarted { .. })),
                "a command that ran is not recorded as not started: {:?}",
                tool.state
            );
        }
    }
}

const GAP_REFUSAL: &str = "Run 因记录缺口已停止（synthetic record failure），命令未执行";
const ENDED_REFUSAL: &str = "Run 已结束，命令未执行";

#[tokio::test]
async fn a_gap_landing_between_the_dispatch_check_and_the_enqueue_never_lets_the_command_through() {
    let (fx, race) = a_stop_racing_the_dispatch(|manager, run_id| {
        manager.on_relay_event(RelayEvent::TraceGap {
            run_id: run_id.into(),
            detail: "synthetic record failure".into(),
        });
    })
    .await;
    race.assert_one_side_won(GAP_REFUSAL);
    // 扣留了取消：派发在先的命令照常运行，记录其真实退出。
    assert!(race.ran);
    assert_eq!(
        race.tool.state,
        ToolCallState::Exited {
            exit_code: 0,
            signal: None
        }
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn a_host_record_failure_between_the_dispatch_check_and_the_enqueue_never_lets_the_command_through()
 {
    let (fx, race) = a_stop_racing_the_dispatch(|manager, run_id| {
        manager.record_gap(run_id, "synthetic record failure");
    })
    .await;
    race.assert_one_side_won(GAP_REFUSAL);
    fx.shutdown().await;
}

#[tokio::test]
async fn a_run_ending_between_the_dispatch_check_and_the_enqueue_never_lets_the_command_through() {
    let (fx, race) = a_stop_racing_the_dispatch(|manager, run_id| {
        manager.apply(
            run_id,
            RunEvent::Finished {
                outcome: RunOutcome::Aborted {
                    partial_text: String::new(),
                },
            },
        );
    })
    .await;
    race.assert_one_side_won(ENDED_REFUSAL);
    fx.shutdown().await;
}

#[tokio::test]
async fn a_gateway_loss_between_the_dispatch_check_and_the_enqueue_never_lets_the_command_through()
{
    let (fx, race) = a_stop_racing_the_dispatch(|manager, _| {
        manager.on_gateway_status(&GatewayStatus::Disconnected {
            detail: "synthetic disconnect".into(),
        });
    })
    .await;
    race.assert_one_side_won(ENDED_REFUSAL);
    fx.shutdown().await;
}

const RELAY_FAILURE: &str = "模型调用登记失败：injected relay record failure";

/// 以该 Run 的 Provider 身份向中继再发一次模型请求，而核心库拒绝登记它：中继自身检测到必要记录失败
/// （`gap_saved` 为 false 时缺口也写不进核心库）。阻塞到中继回复为止，返回状态码。
fn a_relay_record_failure(manager: &RunManager, run_id: &str, gap_saved: bool) -> u16 {
    use std::io::{Read, Write};
    {
        let store = manager.store.lock().unwrap();
        store.inject_failure_for_test(
            "CREATE TRIGGER fail_request BEFORE INSERT ON model_request
             BEGIN SELECT RAISE(ABORT, 'injected relay record failure'); END",
        );
        if !gap_saved {
            store.inject_failure_for_test(
                "CREATE TRIGGER fail_gap BEFORE UPDATE OF trace_gap ON run
                 BEGIN SELECT RAISE(ABORT, 'injected gap write failure'); END",
            );
        }
    }
    let token = manager
        .relay
        .token_for_test(run_id)
        .expect("the run's endpoint is open");
    let endpoint = manager.relay.endpoint(run_id);
    let (host, base) = endpoint
        .strip_prefix("http://")
        .and_then(|rest| rest.split_once('/'))
        .unwrap();
    let body = r#"{"model":"fake-model","stream":true,"input":"another request of this run"}"#;
    let mut stream = std::net::TcpStream::connect(host).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    stream
        .set_write_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    write!(
        stream,
        "POST /{base}/responses HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer {token}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut reply = String::new();
    stream.read_to_string(&mut reply).unwrap();
    reply.split(' ').nth(1).unwrap().parse().unwrap()
}

#[derive(Clone, Copy)]
enum RelayGapOrder {
    BeforeDispatch,
    AfterDispatch,
}

/// 同一真实入口、两种已证实的顺序：握手闸门证明命令尚未派发；命令写出的 PID 证明已派发。
/// 通知和 Provider 取消始终扣留，避免后续补偿掩盖同步停止边界。轮询只等可观察条件，不用耗时判断顺序。
struct RelayGapProbe {
    fx: Fx,
    gate: GatedSupervisor,
    run_id: String,
    tool_id: String,
    order: RelayGapOrder,
}

impl RelayGapProbe {
    async fn start(order: RelayGapOrder) -> Self {
        use std::sync::atomic::Ordering::SeqCst;
        let gate = GatedSupervisor::new();
        let fx = fx_supervised(Model::Fake, GatewayLaunch::development, gate.program()).await;
        fx.withhold_cancels.store(true, SeqCst);
        let prompt = match order {
            RelayGapOrder::BeforeDispatch => "durio-fake:shell-ok",
            RelayGapOrder::AfterDispatch => "durio-fake:shell-gated",
        };
        let run = fx.start(prompt);
        let tool = fx.tool_registered(&run.id).await;
        fx.manager.relay_events_held.send_replace(true);
        if matches!(order, RelayGapOrder::AfterDispatch) {
            gate.open();
            let (started, _, _) = fx.slow_command_running(&run.id).await;
            assert_eq!(
                started, tool.id,
                "the observed process belongs to this call"
            );
        }
        Self {
            fx,
            gate,
            run_id: run.id,
            tool_id: tool.id,
            order,
        }
    }

    async fn fail_through_relay_and_finish(self, gap_saved: bool) -> String {
        let (manager, run_id) = (self.fx.manager.clone(), self.run_id.clone());
        let status = tokio::task::spawn_blocking(move || {
            a_relay_record_failure(&manager, &run_id, gap_saved)
        })
        .await
        .unwrap();
        assert_eq!(status, 503, "the relay refused the unrecordable request");
        if gap_saved {
            assert!(
                self.fx
                    .manager
                    .run_detail(&self.run_id)
                    .unwrap()
                    .unwrap()
                    .run
                    .trace_gap
                    .is_some(),
                "the gap is already shown"
            );
        }
        match self.order {
            RelayGapOrder::BeforeDispatch => self.gate.open(),
            RelayGapOrder::AfterDispatch => {
                std::fs::write(self.fx.workspace.join("durio-go"), "").unwrap()
            }
        }
        let ended = self.fx.tool_ended(&self.run_id, &self.tool_id).await;
        assert!(!ended.stop_requested, "the Provider's cancel never arrived");
        match self.order {
            RelayGapOrder::BeforeDispatch => {
                assert_eq!(
                    ended.state,
                    ToolCallState::NotStarted {
                        detail: format!("Run 因记录缺口已停止（{RELAY_FAILURE}），命令未执行")
                    },
                    "refused before dispatch although the host has not handled the relay notice"
                );
                assert!(
                    !self.fx.workspace.join("durio-ran.log").exists(),
                    "the command never ran"
                );
            }
            RelayGapOrder::AfterDispatch => {
                assert_eq!(
                    ended.state,
                    ToolCallState::Exited {
                        exit_code: 5,
                        signal: None
                    },
                    "a dispatched command retains its real exit, even after a relay gap"
                );
                assert!(
                    self.fx
                        .records(&self.tool_id)
                        .output
                        .unwrap()
                        .contains("SYNTHETIC_EXITED")
                );
            }
        }
        self.fx.manager.relay_events_held.send_replace(false);
        let detail = self.fx.finished(&self.run_id).await;
        assert_eq!(
            self.fx.upstream.captured().await.len(),
            1,
            "no follow-up model request"
        );
        assert!(!matches!(detail.run.status, RunStatus::Completed));
        self.fx.shutdown().await;
        detail.run.trace_gap.expect("the run shows the gap")
    }
}

async fn a_relay_gap_while_the_call_prepares(gap_saved: bool) -> String {
    RelayGapProbe::start(RelayGapOrder::BeforeDispatch)
        .await
        .fail_through_relay_and_finish(gap_saved)
        .await
}

#[tokio::test]
async fn a_gap_the_relay_detects_while_a_call_prepares_stops_it_before_the_host_hears_of_it() {
    let gap = a_relay_gap_while_the_call_prepares(true).await;
    assert_eq!(gap, RELAY_FAILURE);
}

#[tokio::test]
async fn a_relay_gap_that_cannot_be_saved_still_stops_a_preparing_call() {
    let gap = a_relay_gap_while_the_call_prepares(false).await;
    assert_eq!(gap, format!("{RELAY_FAILURE}（缺口本身未能写入核心库）"));
}

#[tokio::test]
async fn a_relay_gap_after_dispatch_preserves_the_real_exit_before_the_host_hears_of_it() {
    let gap = RelayGapProbe::start(RelayGapOrder::AfterDispatch)
        .await
        .fail_through_relay_and_finish(true)
        .await;
    assert_eq!(gap, RELAY_FAILURE);
}

#[tokio::test]
async fn an_unsaved_relay_gap_after_dispatch_still_preserves_the_real_exit() {
    let gap = RelayGapProbe::start(RelayGapOrder::AfterDispatch)
        .await
        .fail_through_relay_and_finish(false)
        .await;
    assert_eq!(gap, format!("{RELAY_FAILURE}（缺口本身未能写入核心库）"));
}

/// 中继另一线程检测到必要记录失败，与最终派发交错：停止只能在命令入队之前或之后整体生效。
/// 中继的处理需要运行时，故用多线程运行时（派发接缝阻塞的只是其中一个工作线程）。
async fn a_relay_gap_racing_the_dispatch(gap_saved: bool) {
    let (fx, race) = a_stop_racing_the_dispatch(move |manager, run_id| {
        assert_eq!(a_relay_record_failure(manager, run_id, gap_saved), 503);
    })
    .await;
    race.assert_one_side_won(&format!(
        "Run 因记录缺口已停止（{RELAY_FAILURE}），命令未执行"
    ));
    // 派发在先：命令照常运行，记录其真实退出，不倒写成未启动。
    assert!(race.ran);
    assert_eq!(
        race.tool.state,
        ToolCallState::Exited {
            exit_code: 0,
            signal: None
        }
    );
    fx.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_relay_gap_between_the_dispatch_check_and_the_enqueue_never_lets_the_command_through() {
    a_relay_gap_racing_the_dispatch(true).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_unsaved_relay_gap_between_the_dispatch_check_and_the_enqueue_never_lets_the_command_through()
 {
    a_relay_gap_racing_the_dispatch(false).await;
}

impl Fx {
    /// 以 Gateway 的身份在其 socket 上读取一次工具输出，返回回复头与之后的字节。
    async fn read_output(
        &self,
        run_id: &str,
        call_id: &str,
        blob_id: &str,
        token: &str,
    ) -> (durio_protocol::control::ToolOutputHeader, Vec<u8>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let request = GatewayFrame::ReadToolOutput {
            protocol_version: durio_protocol::PROTOCOL_VERSION,
            gateway_instance_id: self.gateway_instance(),
            run_id: run_id.into(),
            call_id: call_id.into(),
            blob_id: blob_id.into(),
            read_token: token.into(),
        };
        let mut stream = tokio::net::UnixStream::connect(self.data.join("run/gateway.sock"))
            .await
            .unwrap();
        stream
            .write_all(&durio_protocol::frame_line(&request))
            .await
            .unwrap();
        let mut received = Vec::new();
        tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut received))
            .await
            .expect("the host answers and closes")
            .unwrap();
        let end = received.iter().position(|&b| b == b'\n').unwrap();
        let bytes = received.split_off(end + 1);
        (serde_json::from_slice(&received).unwrap(), bytes)
    }

    /// 在执行中的 Run 上另记一个已结束的 ToolCall（合成），返回 (Provider 调用标识, 输出 Blob)。
    fn recorded_extra_call(&self, run_id: &str, output: &[u8]) -> (String, BlobRef) {
        let blob = self
            .manager
            .blobs
            .put(output, "text/plain; charset=utf-8")
            .unwrap();
        let mut store = self.store.lock().unwrap();
        let proposer = store.run_detail(run_id).unwrap().unwrap().model_requests[0]
            .id
            .clone();
        store.inject_failure_for_test(&format!(
            "INSERT INTO tool_call_proposal VALUES ('{run_id}', 'call_extra', '{proposer}')"
        ));
        let id = store
            .register_tool_call(&NewToolCall {
                run_id,
                provider_call_id: "call_extra|fc_extra",
                model_call_id: "call_extra",
                tool: SHELL_TOOL,
                command: "true",
                workspace_root: "/ws",
                executor: EXECUTOR,
                proposed_by: &proposer,
            })
            .unwrap();
        let end = ToolCallEnd {
            git_effects: None,
            state: &ToolEnd::Exited {
                exit_code: 0,
                signal: None,
            },
            output: Some(&blob),
            stop_requested: false,
            host_stop: None,
            process: None,
        };
        store.finish_tool_call(&id, &end).unwrap();
        ("call_extra|fc_extra".into(), blob)
    }
}

#[tokio::test]
async fn the_read_seam_hands_out_only_a_recorded_output_of_that_call_while_the_run_may_read() {
    use durio_protocol::control::ToolOutputHeader;
    let fx = fx().await;
    let run = fx.start("durio-fake:shell-slow");
    let (_, _, shell) = fx.slow_command_running(&run.id).await;
    let running_call = fx.tool_registered(&run.id).await.provider_call_id;
    let (call, blob) = fx.recorded_extra_call(&run.id, b"SYNTHETIC_FULL_OUTPUT\n");
    let other = fx.manager.blobs.put(b"other", "text/plain").unwrap();
    let token = fx.manager.live.lock().unwrap()[&run.id]
        .tool_output_token
        .clone();
    let refused = |header: &ToolOutputHeader| matches!(header, ToolOutputHeader::Refused { .. });

    let granted = fx.read_output(&run.id, &call, blob.id(), &token).await;
    let denied = [
        fx.read_output(&run.id, &call, blob.id(), "wrong-token")
            .await,
        fx.read_output("another-run", &call, blob.id(), &token)
            .await,
        fx.read_output(&run.id, &running_call, blob.id(), &token)
            .await,
        fx.read_output(&run.id, "no-such-call", blob.id(), &token)
            .await,
        fx.read_output(&run.id, &call, other.id(), &token).await,
    ];

    assert_eq!(
        granted,
        (
            ToolOutputHeader::Ok {
                blob_id: blob.id().into(),
                byte_len: 22
            },
            b"SYNTHETIC_FULL_OUTPUT\n".to_vec()
        )
    );
    for (header, bytes) in &denied {
        assert!(refused(header), "{header:?}");
        assert!(bytes.is_empty(), "a refusal carries no content");
    }
    let still = fx.manager.run_detail(&run.id).unwrap().unwrap().run;
    assert_eq!(
        still.status,
        RunStatus::Running,
        "refused reads do not stop the run"
    );
    assert_eq!(still.trace_gap, None);

    // 归属都对、Blob 却不在了：结果交付不了，按缺口停止该 Run（控制连接上的取消照常送达）。
    std::fs::remove_file(fx.data.join("blobs").join(&blob.id()[..2]).join(blob.id())).unwrap();
    let (missing, _) = fx.read_output(&run.id, &call, blob.id(), &token).await;
    let detail = fx.finished(&run.id).await;
    let (revoked, _) = fx.read_output(&run.id, &call, other.id(), &token).await;

    assert!(refused(&missing));
    assert!(
        detail.run.trace_gap.unwrap().contains("工具输出读取失败"),
        "the run stops on an undeliverable result"
    );
    assert!(gone(shell).await, "the running command was stopped");
    assert!(
        refused(&revoked),
        "the read token is void once the run stopped"
    );
    for (path, bytes) in all_file_bytes(&fx.data)
        .into_iter()
        .chain(all_file_bytes(fx.exec_area.path()))
    {
        assert!(
            !contains(&bytes, &token),
            "{} holds the read token",
            path.display()
        );
    }
    fx.shutdown().await;
}

#[tokio::test]
async fn a_read_in_flight_is_cut_off_when_the_run_stops_for_a_gap() {
    read_cut_off_when(|fx, run_id| {
        fx.manager.on_relay_event(RelayEvent::TraceGap {
            run_id: run_id.into(),
            detail: "synthetic stop".into(),
        })
    })
    .await;
}

#[tokio::test]
async fn a_read_in_flight_is_cut_off_when_the_run_ends() {
    read_cut_off_when(|fx, run_id| {
        fx.manager.apply(
            run_id,
            RunEvent::Finished {
                outcome: RunOutcome::Aborted {
                    partial_text: String::new(),
                },
            },
        )
    })
    .await;
}

/// 读到回复头即停、让宿主停在交付途中，再以 `stop` 撤销读取资格：连接被关闭，只收到部分内容。
async fn read_cut_off_when(stop: impl FnOnce(&Fx, &str)) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let fx = fx().await;
    let run = fx.start("durio-fake:shell-slow");
    fx.slow_command_running(&run.id).await;
    let big = vec![b'x'; 8 << 20];
    let (call, blob) = fx.recorded_extra_call(&run.id, &big);
    let token = fx.manager.live.lock().unwrap()[&run.id]
        .tool_output_token
        .clone();
    let request = GatewayFrame::ReadToolOutput {
        protocol_version: durio_protocol::PROTOCOL_VERSION,
        gateway_instance_id: fx.gateway_instance(),
        run_id: run.id.clone(),
        call_id: call,
        blob_id: blob.id().into(),
        read_token: token,
    };
    let mut stream = tokio::net::UnixStream::connect(fx.data.join("run/gateway.sock"))
        .await
        .unwrap();
    stream
        .write_all(&durio_protocol::frame_line(&request))
        .await
        .unwrap();
    // 读到回复头即停：宿主写满 socket 缓冲后停在交付途中。
    let mut first = [0u8; 1];
    stream.read_exact(&mut first).await.unwrap();

    stop(&fx, &run.id);
    let mut received = first.to_vec();
    tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut received))
        .await
        .expect("the connection is closed")
        .unwrap();

    let body = received.len() - (received.iter().position(|&b| b == b'\n').unwrap() + 1);
    assert!(body < big.len(), "delivery stopped part way ({body} bytes)");
    fx.finished(&run.id).await;
    fx.shutdown().await;
}

/// 命令已执行、结果已记录，但完整输出没能交给 Provider：不交出、不继续模型请求、不重新执行。
async fn an_undeliverable_tool_output_stops_the_run(fault: crate::blob_store::GetFault) -> String {
    let fx = fx().await;
    fx.manager.blobs.set_get_fault_for_test(Some(fault));

    let run = fx.start("durio-fake:shell-ok");
    let detail = fx.finished(&run.id).await;
    fx.manager.blobs.set_get_fault_for_test(None);

    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("durio-ran.log")).unwrap(),
        "ran\n",
        "the command ran once and is not run again"
    );
    let [tool] = &detail.tool_calls[..] else {
        panic!("one tool call: {detail:?}");
    };
    assert_eq!(
        tool.state,
        ToolCallState::Exited {
            exit_code: 0,
            signal: None
        },
        "what happened is still recorded"
    );
    assert!(
        fx.records(&tool.id)
            .output
            .unwrap()
            .contains("DURIO_WORKSPACE_MARKER"),
        "the full output stays readable through the host's own query"
    );
    assert_eq!(
        fx.upstream.captured().await.len(),
        1,
        "no follow-up model request was released"
    );
    assert!(!matches!(detail.run.status, RunStatus::Completed));
    fx.shutdown().await;
    detail.run.trace_gap.expect("the run shows why it stopped")
}

#[tokio::test]
async fn when_the_host_cannot_read_back_the_saved_output_nothing_follows_the_command() {
    let gap = an_undeliverable_tool_output_stops_the_run(crate::blob_store::GetFault::Fail).await;
    assert!(gap.contains("injected blob read failure"), "{gap}");
}

/// 票 71（裁定）：宿主交出之前就核对内容与标识，不符时拒绝交出并记缺口，不靠 Gateway 事后发现。
#[tokio::test]
async fn output_that_does_not_match_its_blob_is_never_given_to_pi() {
    let gap =
        an_undeliverable_tool_output_stops_the_run(crate::blob_store::GetFault::Corrupt).await;
    assert!(
        gap.contains("工具输出读取失败") && gap.contains("内容与标识不符"),
        "the host refuses it before handing it over: {gap}"
    );
}

#[tokio::test]
async fn when_the_proposing_response_cannot_be_saved_the_call_is_neither_registered_nor_run() {
    let fx = fx().await;
    // 只有响应记录含该调用标识：请求照常保存，提出工具调用的响应保存失败。
    fx.manager
        .blobs
        .fail_puts_containing_for_test("call_synthetic_shell-ok");

    let started = std::time::Instant::now();
    let run = fx.start("durio-fake:shell-ok");
    let detail = fx.finished(&run.id).await;

    assert!(
        started.elapsed() < PROPOSAL_WAIT,
        "the stopped call does not wait out the proposal deadline ({:?})",
        started.elapsed()
    );
    assert_eq!(detail.tool_calls, vec![], "no basis to register the call");
    assert!(!fx.workspace.join("durio-ran.log").exists(), "nothing ran");
    assert!(
        detail.run.trace_gap.unwrap().contains("响应记录保存失败"),
        "the real cause is what the run shows"
    );
    assert_eq!(fx.upstream.captured().await.len(), 1, "nothing followed");
    fx.shutdown().await;
}

#[tokio::test]
async fn a_repeated_request_for_a_call_still_in_progress_neither_runs_nor_answers_for_it() {
    let gate = GatedSupervisor::new();
    let fx = fx_supervised(Model::Fake, GatewayLaunch::development, gate.program()).await;

    let run = fx.start("durio-fake:shell-ok");
    let tool = fx.tool_registered(&run.id).await;
    fx.manager.apply(
        &run.id,
        RunEvent::ToolExecRequested {
            call_id: tool.provider_call_id.clone(),
            model_call_id: tool.model_call_id.clone(),
            command: "echo SECOND >> durio-ran.log".into(),
            access: vec![],
            purpose: String::new(),
        },
    );
    gate.open();
    let detail = fx.finished(&run.id).await;

    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("durio-ran.log")).unwrap(),
        "ran\n",
        "only the original command ran"
    );
    assert_eq!(detail.tool_calls.len(), 1);
    assert_eq!(
        detail.run.status,
        RunStatus::Completed,
        "Pi got the original result, not a reply meant for the repeat"
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn an_unreadable_report_for_a_run_that_already_ended_changes_nothing() {
    let fx = fx().await;
    let run = fx.start("durio-fake:shell-ok");
    fx.finished(&run.id).await;

    fx.manager.apply(
        &run.id,
        RunEvent::ToolOutputUnreadable {
            call_id: "call_synthetic_shell-ok|fc_synthetic_1".into(),
            detail: "late report".into(),
        },
    );

    let detail = fx.manager.run_detail(&run.id).unwrap().unwrap();
    assert_eq!(detail.run.status, RunStatus::Completed);
    assert_eq!(
        detail.run.trace_gap, None,
        "an ended run gets no gap from a late frame"
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn without_a_supervisor_the_command_is_not_run_by_anyone_else() {
    // 启动自检通过之后，Run 的执行监督器在握手前退出（不可用）。
    let gate = GatedSupervisor::exiting();
    gate.open();
    let fx = fx_supervised(Model::Fake, GatewayLaunch::development, gate.program()).await;

    let run = fx.start("durio-fake:shell-ok");
    let detail = fx.finished(&run.id).await;

    assert!(
        !fx.workspace.join("durio-ran.log").exists(),
        "no fallback execution"
    );
    let [tool] = &detail.tool_calls[..] else {
        panic!("the refused call is recorded: {detail:?}");
    };
    let ToolCallState::NotStarted { detail: why } = &tool.state else {
        panic!("not started: {:?}", tool.state);
    };
    assert!(why.contains("执行监督器不可用"));
    assert!(!tool.stop_requested);
    assert_eq!(tool.supervisor_pid, None);
    // Pi 收到的是失败，不是输出；假上游不接受它，Run 不会被记为完成。
    let upstream = fx.upstream.captured().await;
    let carried = upstream[1]["toolResult"]["output"].as_str().unwrap();
    assert!(carried.contains("执行监督器不可用"));
    assert!(!matches!(detail.run.status, RunStatus::Completed));
    fx.shutdown().await;
}

#[tokio::test]
async fn when_a_refused_start_cannot_be_recorded_its_run_stops_and_nothing_follows() {
    // 启动自检通过之后，Run 的执行监督器在握手前退出（不可用）。
    let gate = GatedSupervisor::exiting();
    gate.open();
    let fx = fx_supervised(Model::Fake, GatewayLaunch::development, gate.program()).await;
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_result BEFORE UPDATE OF state ON tool_call
         BEGIN SELECT RAISE(ABORT, 'injected tool result failure'); END",
    );

    let run = fx.start("durio-fake:shell-ok");
    let detail = fx.finished(&run.id).await;

    let [tool] = &detail.tool_calls[..] else {
        panic!("the registration is kept: {detail:?}");
    };
    assert_eq!(tool.state, ToolCallState::Running, "no end is made up");
    let gap = detail.run.trace_gap.expect("this run shows the gap");
    assert!(gap.contains("injected tool result failure"), "{gap}");
    assert_eq!(
        fx.upstream.captured().await.len(),
        1,
        "the unrecorded refusal is not handed to Pi"
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn when_a_gateway_loss_cannot_be_recorded_its_runs_show_the_gap_and_their_commands_are_collected()
 {
    let fx = fx().await;
    // Gateway 的取消被扣留：命令只能由宿主自己收束。
    fx.withhold_cancels
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let run = fx.start("durio-fake:shell-slow");
    let (_, supervisor, _) = fx.slow_command_running(&run.id).await;
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_run_status BEFORE UPDATE OF status ON run
         BEGIN SELECT RAISE(ABORT, 'injected run status failure'); END",
    );

    fx.manager.on_gateway_status(&GatewayStatus::Disconnected {
        detail: "synthetic disconnect".into(),
    });

    let shown = fx.manager.run_detail(&run.id).unwrap().unwrap().run;
    let gap = shown.trace_gap.expect("the unrecorded loss shows as a gap");
    assert!(gap.contains("无法记录 Gateway 断开对 Run 的影响"), "{gap}");
    assert!(gap.contains("injected run status failure"), "{gap}");
    assert!(gone(supervisor).await, "the run's supervisor is collected");
    fx.shutdown().await;
}

#[tokio::test]
async fn a_supervisor_lost_mid_command_leaves_the_result_unknown_and_runs_nothing_again() {
    let fx = fx().await;

    let run = fx.start("durio-fake:shell-slow");
    let (tool_id, supervisor, shell) = fx.slow_command_running(&run.id).await;
    std::process::Command::new("/bin/kill")
        .args(["-9", &supervisor.to_string()])
        .status()
        .unwrap();
    let detail = fx.finished(&run.id).await;

    let tool = detail.tool_calls.iter().find(|t| t.id == tool_id).unwrap();
    let ToolCallState::Unknown { detail: why } = &tool.state else {
        panic!("result unknown: {:?}", tool.state);
    };
    assert!(why.contains("不会自动重新执行"));
    assert!(!tool.stop_requested);
    assert_eq!(fx.records(&tool_id).output, None, "no output is made up");
    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("durio-ran.log")).unwrap(),
        "ran\n"
    );
    assert!(!matches!(detail.run.status, RunStatus::Completed));
    // 监督器被强杀时它启动的命令会成为孤儿（P0 不做进程树崩溃恢复）；测试自行清理。
    let _ = std::process::Command::new("/bin/kill")
        .args(["-9", &shell.to_string()])
        .status();
    fx.shutdown().await;
}

impl Fx {
    /// 等 ToolCall 离开 running。
    async fn tool_ended(&self, run_id: &str, tool_id: &str) -> durio_protocol::app::ToolCallView {
        for _ in 0..400 {
            let detail = self.manager.run_detail(run_id).unwrap().unwrap();
            let tool = detail
                .tool_calls
                .into_iter()
                .find(|t| t.id == tool_id)
                .unwrap();
            if tool.state != ToolCallState::Running {
                return tool;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("ToolCall {tool_id} never ended");
    }

    fn gateway_instance(&self) -> String {
        match &self.gateway.as_ref().unwrap().status().borrow().status {
            GatewayStatus::Connected {
                gateway_instance_id,
                ..
            } => gateway_instance_id.clone(),
            other => panic!("gateway not connected: {other:?}"),
        }
    }

    fn gateway_pid(&self) -> u32 {
        match &self.gateway.as_ref().unwrap().status().borrow().status {
            GatewayStatus::Connected { pid, .. } => *pid,
            other => panic!("gateway not connected: {other:?}"),
        }
    }
}

#[tokio::test]
async fn when_the_host_stops_a_run_mid_command_pi_cancels_it_and_the_command_is_stopped() {
    let fx = fx().await;

    let run = fx.start("durio-fake:shell-slow");
    let (tool_id, supervisor, shell) = fx.slow_command_running(&run.id).await;
    // 中继报告 Trace 缺口时宿主停止该 Run（与中继走同一入口）。
    fx.manager.on_relay_event(RelayEvent::TraceGap {
        run_id: run.id.clone(),
        detail: "synthetic stop".into(),
    });
    let detail = fx.finished(&run.id).await;

    assert!(gone(shell).await, "the running command was stopped");
    assert!(gone(supervisor).await, "the supervisor was collected");
    assert!(removed(&fx.exec_area.path().join("tmp").join(&run.id)).await);
    // Pi 把中止报告为失败（票 44 的结果映射）；这里只要求不被记为完成，并显示停止原因。
    assert!(!matches!(detail.run.status, RunStatus::Completed));
    assert!(detail.run.trace_gap.unwrap().contains("synthetic stop"));
    let tool = fx.tool_ended(&run.id, &tool_id).await;
    // 票 59：取消先请命令协作退出（SIGTERM），宽限期满才强制终止；sleep 与 shell 都响应了 SIGTERM。
    assert_eq!(
        tool.state,
        ToolCallState::Exited {
            exit_code: 143,
            signal: Some(15)
        },
        "the stop request does not replace what actually ended the command"
    );
    assert_eq!(
        tool.collection,
        Some(durio_protocol::supervisor::ProcessCollection::Collected { forced: false }),
        "it ended within the grace; nothing had to be killed"
    );
    assert!(tool.stop_requested, "and the stop request is kept as well");
    assert_eq!(
        fx.records(&tool_id).output.as_deref(),
        Some(""),
        "what the command printed before it was stopped is kept"
    );
    assert_eq!(fx.upstream.captured().await.len(), 1);
    fx.shutdown().await;
}

fn signal(pid: u32, signal: &str) {
    std::process::Command::new("/bin/kill")
        .args([signal, &pid.to_string()])
        .status()
        .unwrap();
}

/// 已退出、尚未被父进程回收（退出状态已定）。
async fn zombie(pid: u32) -> bool {
    for _ in 0..400 {
        let stat = std::process::Command::new("/bin/ps")
            .args(["-o", "stat=", "-p", &pid.to_string()])
            .output()
            .unwrap();
        if String::from_utf8_lossy(&stat.stdout).contains('Z') {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    false
}

#[tokio::test]
async fn a_cancel_that_loses_the_race_with_a_natural_exit_keeps_the_real_exit() {
    let fx = fx().await;

    let run = fx.start("durio-fake:shell-gated");
    let (tool_id, supervisor, shell) = fx.slow_command_running(&run.id).await;
    // 监督器暂停期间命令自然以 5 退出（退出状态已定），之后才收到取消。
    signal(supervisor, "-STOP");
    std::fs::write(fx.workspace.join("durio-go"), "").unwrap();
    assert!(zombie(shell).await, "the command exited on its own");
    let call_id = fx.tool_registered(&run.id).await.provider_call_id;
    fx.manager
        .apply(&run.id, RunEvent::ToolExecCancelled { call_id });
    signal(supervisor, "-CONT");
    let tool = fx.tool_ended(&run.id, &tool_id).await;

    assert_eq!(
        tool.state,
        ToolCallState::Exited {
            exit_code: 5,
            signal: None
        },
        "a stop request does not erase the exit that happened"
    );
    assert!(tool.stop_requested);
    assert_eq!(
        fx.records(&tool_id).output.as_deref(),
        Some("SYNTHETIC_EXITED\n")
    );
    fx.finished(&run.id).await;
    fx.shutdown().await;
}

#[tokio::test]
async fn when_the_gateway_dies_mid_command_the_command_and_supervisor_are_collected() {
    let fx = fx().await;

    let run = fx.start("durio-fake:shell-slow");
    let (tool_id, supervisor, shell) = fx.slow_command_running(&run.id).await;
    std::process::Command::new("/bin/kill")
        .args(["-9", &fx.gateway_pid().to_string()])
        .status()
        .unwrap();
    let detail = fx.finished(&run.id).await;

    assert!(gone(shell).await, "the running command was stopped");
    assert!(gone(supervisor).await, "the supervisor was collected");
    assert!(matches!(
        detail.run.status,
        RunStatus::Failed {
            stage: RunFailureStage::Gateway,
            ..
        }
    ));
    let tool = fx.tool_ended(&run.id, &tool_id).await;
    // 票 59：Run 随 Gateway 断开结束时，宿主先请在途命令协作退出，等到它的真实结局再关闭监督器。
    assert_eq!(
        tool.state,
        ToolCallState::Exited {
            exit_code: 143,
            signal: Some(15)
        },
        "the command's real end is kept, not guessed"
    );
    assert!(
        tool.host_stop
            .as_deref()
            .unwrap_or_default()
            .contains("Gateway"),
        "why the host stopped it: {:?}",
        tool.host_stop
    );
    fx.shutdown().await;
}

#[test]
fn a_command_killed_by_a_signal_is_a_failed_exit_with_its_signal_kept() {
    let killed = ExecOutcome::Finished {
        exit: Some(ExecExit::Signal { signal: 9 }),
        output: "partial\n".into(),
        collection: durio_protocol::supervisor::ProcessCollection::Collected { forced: true },
        process: None,
    };

    assert_eq!(
        tool_state(killed),
        (
            ToolEnd::Exited {
                exit_code: 137,
                signal: Some(9)
            },
            Some("partial\n".into())
        ),
        "the shell convention Pi uses: 128 + signal, with the signal kept"
    );
    let (state, output) = tool_state(ExecOutcome::StartFailed("no such dir".into()));
    assert_eq!(
        (state, output),
        (
            ToolEnd::NotStarted {
                detail: "命令未能启动：no such dir".into()
            },
            None
        )
    );
}

// ---- 票 53：写入前基线与 Change Batch ----

#[tokio::test]
async fn a_write_batch_accepts_a_file_of_exactly_fifty_million_bytes() {
    let fx = fx().await;
    let content = vec![0x5a; 50_000_000];
    let target = fx.workspace.join("at-limit.bin");
    std::fs::write(&target, &content).unwrap();
    assert_eq!(std::fs::metadata(&target).unwrap().len(), 50_000_000);

    let run = fx.start("durio-fake:shell-ok");
    // 大文件在全量并发下需要更长的夹具等待；其余用例仍用原来的 600 次。
    let detail = fx.finished_with_poll_limit(&run.id, 3_600).await;

    let [batch] = &detail.change_batches[..] else {
        panic!("one write batch: {detail:?}");
    };
    assert_eq!(
        batch.state,
        durio_protocol::app::ChangeBatchState::Released,
        "exactly 50,000,000 bytes are protected before the command can write"
    );
    assert_eq!(batch.baseline.as_ref().unwrap().gaps, []);
    assert!(
        fx.baseline_file(batch, "at-limit.bin").as_deref() == Some(content.as_slice()),
        "all 50,000,000 original bytes read back from the recorded baseline"
    );
    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    assert_eq!(
        std::fs::read(fx.workspace.join("durio-ran.log")).unwrap(),
        b"ran\n",
        "the complete baseline allowed the command to run"
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn a_write_batch_rejects_a_same_size_edit_with_its_mtime_restored() {
    use std::os::unix::fs::MetadataExt;

    let fx = fx().await;
    let target = fx.workspace.join("app.ts");
    std::fs::write(&target, b"export const a = 1;\n").unwrap();
    let observed = Arc::new(std::sync::OnceLock::new());
    let observation = observed.clone();
    let changed = target.clone();
    assert!(
        fx.manager
            .baseline_after_read
            .set(Arc::new(move |read| {
                if read == changed {
                    let before = std::fs::symlink_metadata(read).unwrap();
                    std::fs::write(read, b"export const a = 2;\n").unwrap();
                    std::fs::File::options()
                        .write(true)
                        .open(read)
                        .unwrap()
                        .set_times(
                            std::fs::FileTimes::new().set_modified(before.modified().unwrap()),
                        )
                        .unwrap();
                    let after = std::fs::symlink_metadata(read).unwrap();
                    observation.set((before, after)).unwrap();
                }
            }))
            .is_ok()
    );

    let run = fx.start("durio-fake:shell-ok");
    let detail = fx.finished(&run.id).await;

    let (before, after) = observed.get().expect("the real capture reached after_read");
    assert_eq!(
        (before.dev(), before.ino(), before.size()),
        (after.dev(), after.ino(), after.size()),
        "the fixture changed the same object without changing its size"
    );
    assert_eq!(
        (before.mtime(), before.mtime_nsec()),
        (after.mtime(), after.mtime_nsec()),
        "the fixture restored the original mtime exactly"
    );
    assert_ne!(
        (before.ctime(), before.ctime_nsec()),
        (after.ctime(), after.ctime_nsec()),
        "ctime is the version field that distinguishes the concurrent edit"
    );
    assert_eq!(std::fs::read(&target).unwrap(), b"export const a = 2;\n");
    let [batch] = &detail.change_batches[..] else {
        panic!("one write batch: {detail:?}");
    };
    assert_eq!(
        batch.state,
        durio_protocol::app::ChangeBatchState::Blocked,
        "a ctime-only version change blocks the write batch"
    );
    assert_eq!(
        batch.baseline.as_ref().unwrap().gaps,
        [durio_protocol::app::ProtectionGap {
            path: "app.ts".into(),
            reason: durio_protocol::app::GapReason::ChangedDuringCapture
        }]
    );
    assert_eq!(fx.baseline_file(batch, "app.ts"), None);
    let [tool] = &detail.tool_calls[..] else {
        panic!("one requested command: {detail:?}");
    };
    assert!(matches!(tool.state, ToolCallState::NotStarted { .. }));
    assert_eq!(tool.supervisor_pid, None);
    assert!(
        !fx.workspace.join("durio-ran.log").exists(),
        "the command did not write after the concurrent change invalidated its baseline"
    );
    fx.shutdown().await;
}

impl Fx {
    /// 基线中某一路径的文件内容（经核对内容标识读取）。
    fn baseline_file(
        &self,
        batch: &durio_protocol::app::ChangeBatchView,
        path: &str,
    ) -> Option<Vec<u8>> {
        let checkpoint = &batch
            .baseline
            .as_ref()
            .expect("a recorded baseline")
            .checkpoint_id;
        crate::baseline::file_content(&self.store, &self.manager.blobs, checkpoint, path).unwrap()
    }

    /// 等某个文件出现在 Workspace 里（命令已写下它）。
    async fn appears(&self, path: &std::path::Path) -> bool {
        for _ in 0..400 {
            if path.exists() {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        false
    }
}

#[tokio::test]
async fn the_first_command_runs_only_after_a_change_batch_holds_a_complete_baseline_of_what_was_there()
 {
    let fx = fx().await;
    std::fs::write(fx.workspace.join("durio-ran.log"), "written by the user\n").unwrap();
    std::fs::create_dir(fx.workspace.join("notes")).unwrap();
    std::fs::write(fx.workspace.join("notes/todo.md"), "- keep me\n").unwrap();

    let run = fx.start("durio-fake:shell-ok");
    let detail = fx.finished(&run.id).await;

    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("durio-ran.log")).unwrap(),
        "written by the user\nran\n",
        "the command appended to what the user had"
    );
    let [batch] = &detail.change_batches[..] else {
        panic!("one Change Batch for the Run's writes: {detail:?}");
    };
    assert_eq!(batch.seq, 1);
    assert_eq!(batch.workspace_id, fx.workspace_id);
    assert_eq!(
        batch.state,
        durio_protocol::app::ChangeBatchState::Released,
        "the Run ended and gave up write ownership"
    );
    let baseline = batch.baseline.as_ref().unwrap();
    assert_eq!(baseline.gaps, [], "a complete baseline");
    assert_eq!(baseline.root_path, fx.workspace.to_str().unwrap());
    assert_eq!((baseline.files, baseline.directories), (3, 1));
    assert_eq!(
        fx.baseline_file(batch, "durio-ran.log").as_deref(),
        Some(&b"written by the user\n"[..]),
        "captured before the command wrote"
    );
    assert_eq!(
        fx.baseline_file(batch, "notes/todo.md").as_deref(),
        Some(&b"- keep me\n"[..])
    );
    assert_eq!(
        fx.baseline_file(batch, "durio-marker.txt").as_deref(),
        Some(&b"DURIO_WORKSPACE_MARKER\n"[..])
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn workspace_boundary_baseline_does_not_capture_a_replacement_after_run_admission() {
    use durio_protocol::app::ChangeBatchState;
    use sha2::{Digest, Sha256};

    let fx = fx().await;
    let foreign = b"unique contents outside the registered workspace";
    let replacement = tempfile::tempdir().unwrap();
    let displaced = tempfile::tempdir().unwrap();
    std::fs::write(replacement.path().join("outside.txt"), foreign).unwrap();
    // 先在目录空闲时受理 Run（停在 model-held，尚未取得写入归属），再取得外部 WriteLease 并在工具等待写入归属期间替换目录。
    let run = fx.start("durio-fake:model-held");
    for _ in 0..400 {
        if !fx.upstream.captured().await.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let lease = fx
        .manager
        .writes()
        .acquire(WriteScope::new(&fx.workspace, None))
        .await;
    fx.upstream.release().await;
    fx.tool_registered(&run.id).await;
    std::fs::rename(&fx.workspace, displaced.path().join("original")).unwrap();
    std::os::unix::fs::symlink(replacement.path(), &fx.workspace).unwrap();
    drop(lease);

    let detail = fx.finished(&run.id).await;
    let found = fx
        .manager
        .blobs
        .get(&crate::blob_store::hex(&Sha256::digest(foreign)));
    fx.shutdown().await;

    assert!(
        found.is_err(),
        "a root replaced while waiting for write ownership cannot supply baseline content"
    );
    let [batch] = &detail.change_batches[..] else {
        panic!("one write batch: {detail:?}");
    };
    assert_eq!(batch.state, ChangeBatchState::Blocked);
    let baseline = batch.baseline.as_ref().unwrap();
    assert_eq!(baseline.files, 0);
    assert!(baseline.gaps.iter().any(|gap| gap.path == "."));
    assert!(matches!(
        detail.tool_calls[0].state,
        ToolCallState::NotStarted { .. }
    ));
    assert!(!replacement.path().join("durio-ran.log").exists());
}

#[tokio::test]
async fn a_workspace_replaced_after_authorization_is_not_used_by_the_command() {
    let mut fx = fx().await;
    fx.extra_cleanup = false;
    let displaced = tempfile::tempdir().unwrap();
    let original = displaced.path().join("original");
    let moved = original.clone();
    let workspace = fx.workspace.clone();
    let replacement = "DURIO_WORKSPACE_MARKER_REPLACEMENT\n";
    assert!(
        fx.manager
            .authorized_seam
            .set(Box::new(move |_| {
                std::fs::rename(&workspace, &moved).unwrap();
                std::fs::create_dir(&workspace).unwrap();
                std::fs::write(workspace.join("durio-marker.txt"), replacement).unwrap();
            }))
            .is_ok()
    );

    let run = fx.start("durio-fake:shell-ok");
    let detail = fx.finished(&run.id).await;
    let current = std::fs::read_to_string(fx.workspace.join("durio-marker.txt")).unwrap();
    let effects = (
        fx.workspace.join("durio-ran.log").exists(),
        original.join("durio-ran.log").exists(),
    );
    fx.shutdown().await;

    assert_eq!(current, replacement, "the registered root was swapped");
    assert_eq!(
        effects,
        (false, false),
        "a command must not write in a replacement Workspace: {:?}",
        detail.tool_calls[0].state
    );
    assert!(matches!(
        &detail.tool_calls[0].state,
        ToolCallState::NotStarted { detail } if detail.contains("Workspace 根目录")
    ));
}

#[tokio::test]
async fn a_shell_handoff_that_cannot_be_recorded_is_never_sent_to_the_supervisor() {
    let mut fx = fx().await;
    fx.extra_cleanup = false;
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_shell_handoff BEFORE UPDATE OF handed_over_at ON tool_call
         WHEN NEW.handed_over_at IS NOT NULL
         BEGIN SELECT RAISE(ABORT, 'synthetic shell handoff failure'); END;",
    );
    let run = fx.start("durio-fake:shell-ok");
    let detail = fx.finished(&run.id).await;
    let ran = fx.workspace.join("durio-ran.log").exists();
    fx.shutdown().await;

    assert!(
        !ran,
        "a shell command ran even though its handoff could not be recorded: {:?}",
        detail.tool_calls[0].state
    );
    assert!(matches!(
        &detail.tool_calls[0].state,
        ToolCallState::NotStarted { detail } if detail.contains("synthetic shell handoff failure")
    ));
}

#[tokio::test]
async fn a_run_in_an_overlapping_workspace_waits_for_write_ownership_then_takes_the_first_runs_result_as_its_baseline()
 {
    let fx = fx().await;
    let nested = fx.workspace.join("packages/web");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::write(nested.join("durio-marker.txt"), "DURIO_WORKSPACE_MARKER\n").unwrap();
    let nested_id = fx
        .store
        .lock()
        .unwrap()
        .register_workspace(nested.to_str().unwrap())
        .unwrap()
        .id;
    assert_ne!(nested_id, fx.workspace_id, "a separate registration");

    let first = fx.start("durio-fake:shell-gated");
    assert!(fx.appears(&fx.workspace.join("durio-shell.pid")).await);
    let queued = fx.start_queued_in(&nested_id, "durio-fake:shell-ok");
    tokio::time::sleep(Duration::from_millis(300)).await;

    let still = fx
        .store
        .lock()
        .unwrap()
        .queue_item(&queued.id)
        .unwrap()
        .unwrap();
    assert_eq!(still.state, durio_protocol::app::QueueItemState::Queued);
    assert_eq!(still.run_id, None, "no Run or batch before write ownership");
    assert!(
        !nested.join("durio-ran.log").exists(),
        "the nested Run's command waits while the parent's Run writes"
    );

    std::fs::write(fx.workspace.join("durio-go"), "").unwrap();
    let first = fx.finished(&first.id).await;
    let second_run_id = fx.wait_queue_dispatched(&queued.id).await;
    let second = fx.finished(&second_run_id).await;

    assert_eq!(second.run.status, RunStatus::Completed, "{second:?}");
    assert_eq!(
        std::fs::read_to_string(nested.join("durio-ran.log")).unwrap(),
        "ran\n"
    );
    let [earlier] = &first.change_batches[..] else {
        panic!("{first:?}");
    };
    let [later] = &second.change_batches[..] else {
        panic!("{second:?}");
    };
    assert!(
        later.opened_at >= earlier.ended_at.expect("released when the first Run ended"),
        "ownership passed only after the first Run let go"
    );
    assert_eq!(
        fx.baseline_file(earlier, "packages/web/durio-marker.txt")
            .as_deref(),
        Some(&b"DURIO_WORKSPACE_MARKER\n"[..])
    );
    assert_eq!(fx.baseline_file(earlier, "durio-shell.pid"), None);
    assert_eq!(
        later.baseline.as_ref().unwrap().root_path,
        nested.to_str().unwrap()
    );
    assert_eq!(
        fx.baseline_file(later, "durio-marker.txt").as_deref(),
        Some(&b"DURIO_WORKSPACE_MARKER\n"[..])
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn a_second_command_in_the_same_run_reuses_its_open_batch_instead_of_waiting_for_itself() {
    let fx = fx().await;
    let run = fx.start("durio-fake:shell-gated");
    assert!(fx.appears(&fx.workspace.join("durio-shell.pid")).await);
    {
        let store = fx.store.lock().unwrap();
        let proposer = store.run_detail(&run.id).unwrap().unwrap().model_requests[0]
            .id
            .clone();
        store.inject_failure_for_test(&format!(
            "INSERT INTO tool_call_proposal VALUES ('{}', 'call_extra', '{proposer}')",
            run.id
        ));
    }

    fx.manager.apply(
        &run.id,
        RunEvent::ToolExecRequested {
            call_id: "call_extra|fc_extra".into(),
            model_call_id: "call_extra".into(),
            command: "echo second > durio-second.log".into(),
            access: vec![],
            purpose: String::new(),
        },
    );

    assert!(
        fx.appears(&fx.workspace.join("durio-second.log")).await,
        "the second command ran under the Run's own write ownership"
    );
    let detail = fx.manager.run_detail(&run.id).unwrap().unwrap();
    assert_eq!(detail.change_batches.len(), 1, "{detail:?}");
    assert_eq!(
        detail.change_batches[0].state,
        durio_protocol::app::ChangeBatchState::Open
    );
    std::fs::write(fx.workspace.join("durio-go"), "").unwrap();
    fx.finished(&run.id).await;
    fx.shutdown().await;
}

#[tokio::test]
async fn an_incomplete_baseline_blocks_the_batch_and_the_command_never_runs() {
    let fx = fx().await;
    std::fs::write(
        fx.workspace.join(".env"),
        format!("UPSTREAM_KEY={SYNTHETIC_UPSTREAM_KEY}\n"),
    )
    .unwrap();

    let run = fx.start("durio-fake:shell-ok");
    let detail = fx.finished(&run.id).await;

    assert!(
        !fx.workspace.join("durio-ran.log").exists(),
        "nothing was written without a complete baseline"
    );
    let [tool] = &detail.tool_calls[..] else {
        panic!("{detail:?}");
    };
    let ToolCallState::NotStarted { detail: why } = &tool.state else {
        panic!("the command was not started: {tool:?}");
    };
    assert!(why.contains("基线不完整"), "{why}");
    assert_eq!(tool.supervisor_pid, None);
    let [batch] = &detail.change_batches[..] else {
        panic!("{detail:?}");
    };
    assert_eq!(batch.state, durio_protocol::app::ChangeBatchState::Blocked);
    assert_eq!(
        batch.baseline.as_ref().unwrap().gaps,
        [durio_protocol::app::ProtectionGap {
            path: ".env".into(),
            reason: durio_protocol::app::GapReason::SecretContent
        }]
    );
    for (path, bytes) in all_file_bytes(&fx.data) {
        assert!(
            !contains(&bytes, SYNTHETIC_UPSTREAM_KEY),
            "{} holds the credential",
            path.display()
        );
    }
    fx.shutdown().await;
}

/// 票 127：检查点占用超过上限、又没有可以安全清理的检查点（唯一的批次已固定）时，要写入的命令在登记批次之前
/// 被拦下，说明原因与出路；Run 照常收束。
#[tokio::test]
async fn a_full_checkpoint_store_with_nothing_safe_to_clear_stops_the_write_before_its_batch() {
    let fx = fx().await;
    let first = fx.start("durio-fake:shell-ok");
    let first = fx.finished(&first.id).await;
    fx.wait_workspace_idle(&fx.workspace_id).await;
    let [kept] = &first.change_batches[..] else {
        panic!("{first:?}");
    };
    assert!(
        fx.store
            .lock()
            .unwrap()
            .set_batch_pinned(&kept.id, true, 1)
            .unwrap()
    );
    std::fs::remove_file(fx.workspace.join("durio-ran.log")).unwrap();
    fx.manager
        .checkpoint_limits
        .set(crate::checkpoint_retention::Limits {
            max_bytes: 0,
            ..crate::checkpoint_retention::LIMITS
        })
        .unwrap();

    let run = fx.start("durio-fake:shell-ok");
    let detail = fx.finished(&run.id).await;

    assert!(
        !fx.workspace.join("durio-ran.log").exists(),
        "nothing was written while the checkpoints are full"
    );
    let [tool] = &detail.tool_calls[..] else {
        panic!("{detail:?}");
    };
    let ToolCallState::NotStarted { detail: why } = &tool.state else {
        panic!("the command was not started: {tool:?}");
    };
    assert!(
        why.contains("没有可以安全清理") && why.contains("取消固定"),
        "{why}"
    );
    assert!(
        detail.change_batches.is_empty(),
        "stopped before any batch: {detail:?}"
    );
    assert!(
        detail.run.ended_at.is_some(),
        "the Run still settles: {detail:?}"
    );
    assert_eq!(
        fx.manager
            .run_detail(&first.run.id)
            .unwrap()
            .unwrap()
            .change_batches[0]
            .checkpoint_cleared_at,
        None
    );

    // Pi 文件工具的写入走另一条登记批次的路径，同样被拦下。
    fx.wait_workspace_idle(&fx.workspace_id).await;
    let files = fx.start("durio-fake:files-project");
    let files = fx.finished(&files.id).await;
    assert!(!fx.workspace.join("app/greet.js").exists(), "{files:?}");
    assert!(
        matches!(&files.tool_calls[0].state, ToolCallState::NotStarted { detail } if detail.contains("没有可以安全清理")),
        "{:?}",
        files.tool_calls[0]
    );
    assert!(files.change_batches.is_empty(), "{files:?}");
    fx.shutdown().await;
}

/// 必要记录失败：批次或基线写不进核心库时，命令不执行，Run 按记录缺口停止。
async fn a_change_batch_record_failure(table: &str) -> RunDetail {
    let fx = fx().await;
    fx.store.lock().unwrap().inject_failure_for_test(&format!(
        "CREATE TRIGGER fail_batch BEFORE INSERT ON {table}
         BEGIN SELECT RAISE(ABORT, 'injected change batch failure'); END;"
    ));

    let run = fx.start("durio-fake:shell-ok");
    let detail = fx.finished(&run.id).await;

    assert!(
        !fx.workspace.join("durio-ran.log").exists(),
        "nothing was written without a recorded baseline"
    );
    let gap = detail.run.trace_gap.clone().expect("the Run shows the gap");
    assert!(gap.contains("injected change batch failure"), "{gap}");
    assert_ne!(detail.run.status, RunStatus::Completed);
    let [tool] = &detail.tool_calls[..] else {
        panic!("{detail:?}");
    };
    assert_eq!(tool.supervisor_pid, None, "no supervisor ran it");
    fx.shutdown().await;
    detail
}

#[tokio::test]
async fn when_the_change_batch_cannot_be_recorded_the_command_never_runs() {
    let detail = a_change_batch_record_failure("change_batch").await;
    assert_eq!(detail.change_batches, []);
}

#[tokio::test]
async fn when_the_baseline_cannot_be_recorded_the_command_never_runs_and_the_batch_shows_no_baseline()
 {
    let detail = a_change_batch_record_failure("code_checkpoint").await;
    let [batch] = &detail.change_batches[..] else {
        panic!("{detail:?}");
    };
    assert_eq!(batch.baseline, None, "no baseline is claimed");
}

#[tokio::test]
async fn a_queued_command_whose_call_is_cancelled_leaves_the_queue_and_never_runs() {
    let fx = fx().await;
    // 先在目录空闲时受理 second（停在 model-held），再让 first 抢先持有 WriteLease，最后放行 second
    // 使 second 的 shell 工具排在 WriteCoordinator 队列上，精确覆盖工具级排队取消路径。
    let second = fx.start("durio-fake:model-held");
    for _ in 0..400 {
        if !fx.upstream.captured().await.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let first = fx.start("durio-fake:shell-gated");
    assert!(fx.appears(&fx.workspace.join("durio-shell.pid")).await);
    fx.upstream.release().await;
    let waiting = fx.tool_registered(&second.id).await;

    fx.manager
        .cancel_tool(&second.id, &waiting.provider_call_id);
    let ended = fx.tool_ended(&second.id, &waiting.id).await;

    let ToolCallState::NotStarted { detail } = &ended.state else {
        panic!("cancelled while waiting for write ownership: {ended:?}");
    };
    assert!(detail.contains("Provider 已请求停止"), "{detail}");
    assert!(ended.stop_requested);
    std::fs::write(fx.workspace.join("durio-go"), "").unwrap();
    fx.finished(&first.id).await;
    let second = fx.finished(&second.id).await;
    assert!(
        !fx.workspace.join("durio-ran.log").exists(),
        "the cancelled command never ran once ownership was free"
    );
    assert_eq!(second.change_batches, [], "it never held write ownership");
    fx.shutdown().await;
}

// —— 票 55：经监督器与 Seatbelt 在授权范围内执行；工具链与隔离自检是开始新 Run 和执行命令的前提。

#[tokio::test]
async fn a_command_runs_inside_the_boundary_with_the_registered_tools_and_nothing_else() {
    let fx = fx().await;
    let tools = fx.tools.path().canonicalize().unwrap();
    let account_home = durio_platform::Platform::user_home(&durio_platform::current()).unwrap();
    let probe = format!(
        "node --version; npm install\n\
         echo made > made.txt && cat made.txt\n\
         cat '{data}/core.db' >/dev/null || echo DATA_REFUSED\n\
         echo x >> '{data}/core.db' || echo STORE_WRITE_REFUSED\n\
         touch '{data}/blobs/planted' || echo BLOB_WRITE_REFUSED\n\
         ls '{data}/run' >/dev/null || echo CONTROL_REFUSED\n\
         ls '{home}' >/dev/null || echo HOME_REFUSED\n\
         echo x > '{tools}/brew/bin/planted' || echo TOOLCHAIN_READ_ONLY\n\
         (exec 3<>/dev/tcp/127.0.0.1/{port}) || echo LOOPBACK_REFUSED\n\
         echo DURIO_PROBE_DONE\n",
        data = fx.data.display(),
        home = account_home.display(),
        tools = tools.display(),
        port = fx.upstream.port,
    );
    std::fs::write(fx.workspace.join("durio-probe.sh"), probe).unwrap();

    let run = fx.start("durio-fake:shell-probe");
    let detail = fx.finished(&run.id).await;

    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    assert_eq!(detail.run.output.as_deref(), Some("SYNTHETIC_PROBE_SEEN"));
    let [tool] = detail.tool_calls.as_slice() else {
        panic!("one ToolCall: {:?}", detail.tool_calls);
    };
    assert_eq!(
        tool.state,
        ToolCallState::Exited {
            exit_code: 0,
            signal: None
        }
    );
    let output = fx.records(&tool.id).output.unwrap();
    for seen in [
        "SYNTHETIC_NODE --version",
        "SYNTHETIC_NPM install",
        "made",
        "DATA_REFUSED",
        "STORE_WRITE_REFUSED",
        "BLOB_WRITE_REFUSED",
        "CONTROL_REFUSED",
        "HOME_REFUSED",
        "TOOLCHAIN_READ_ONLY",
        "LOOPBACK_REFUSED",
    ] {
        assert!(output.contains(seen), "{seen} missing: {output}");
    }
    assert!(!tools.join("brew/bin/planted").exists());
    assert!(!fx.data.join("blobs/planted").exists());
    // 执行身份：监督器进程与该命令实际所用的授权都记在 ToolCall 上。
    assert!(tool.supervisor_pid.is_some());
    let grant = tool.grant.clone().expect("the grant is recorded");
    assert_eq!(grant.read_write[0], fx.workspace.display().to_string());
    assert_eq!(grant.read_only, [tools.join("brew").display().to_string()]);
    assert!(
        grant
            .denied
            .contains(&fx.data.canonicalize().unwrap().display().to_string())
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn no_run_starts_while_the_toolchain_is_unregistered_or_no_longer_matches() {
    let fx = fx().await;
    assert_eq!(fx.manager.readiness().blocked, None);
    let node = fx
        .tools
        .path()
        .canonicalize()
        .unwrap()
        .join("brew/Cellar/node/26.1.0/bin/node");
    std::fs::remove_file(&node).unwrap();

    let blocked = fx.manager.readiness().blocked.expect("blocked");
    let refused = fx
        .manager
        .start_run(&new_turn(&fx.workspace_id, "durio-fake:shell-ok", &key()));

    assert!(blocked.contains("项目工具链"), "{blocked}");
    let Err(reason) = refused else {
        panic!("no run starts without a usable toolchain");
    };
    assert_eq!(reason, blocked);
    assert!(fx.store.lock().unwrap().runs().unwrap().is_empty());
    fx.shutdown().await;
}

#[tokio::test]
async fn a_toolchain_that_stops_matching_after_the_run_began_keeps_its_command_from_running() {
    let fx = fx().await;
    let node = fx
        .tools
        .path()
        .canonicalize()
        .unwrap()
        .join("brew/Cellar/node/26.1.0/bin/node");

    let run = fx.start("durio-fake:shell-ok");
    // 在 Pi 提出命令之前（模型往返尚未完成）拿走登记的 node。
    std::fs::remove_file(&node).unwrap();
    let detail = fx.finished(&run.id).await;

    let [tool] = detail.tool_calls.as_slice() else {
        panic!("one ToolCall: {:?}", detail.tool_calls);
    };
    let ToolCallState::NotStarted { detail: why } = &tool.state else {
        panic!("the command does not run: {tool:?}");
    };
    assert!(why.contains("项目工具链"), "{why}");
    assert_eq!(tool.grant, None);
    assert!(!fx.workspace.join("durio-ran.log").exists());
    fx.shutdown().await;
}

#[tokio::test]
async fn a_toolchain_program_replaced_after_authorization_is_not_executed() {
    use durio_protocol::app::RegisterToolchain;
    use std::os::unix::fs::PermissionsExt;

    let mut fx = fx().await;
    fx.extra_cleanup = false;
    let node = fx.tools.path().join("brew/Cellar/node/26.1.0/bin/node");
    let old = node.with_extension("old");
    let staged = node.with_extension("next");
    let replaced = node.clone();
    let replacement = "#!/bin/sh\necho replacement > durio-replacement-node-ran.log\n";
    let toolchain = fx.manager.toolchain.clone();
    // 先发现替换文件的候选，再把原登记对象还原。实际派发接缝内才切换并登记新对象。
    std::fs::rename(&node, &old).unwrap();
    std::fs::write(&node, replacement).unwrap();
    std::fs::set_permissions(&node, std::fs::Permissions::from_mode(0o755)).unwrap();
    let selection = toolchain.discover().await.candidates;
    std::fs::rename(&node, &staged).unwrap();
    std::fs::rename(&old, &node).unwrap();
    assert!(
        fx.manager
            .authorized_seam
            .set(Box::new(move |_| {
                std::fs::rename(&replaced, &old).unwrap();
                std::fs::rename(&staged, &replaced).unwrap();
                let registered = toolchain.register(&selection);
                assert!(
                    matches!(registered, RegisterToolchain::Registered { toolchain } if toolchain.execution.is_some()),
                    "the current registration is usable, but this command's snapshot is no longer current"
                );
            }))
            .is_ok()
    );

    let run = fx.start("durio-fake:dispatch-node");
    let detail = fx.finished(&run.id).await;
    let current = std::fs::read_to_string(node).unwrap();
    let ran = fx.workspace.join("durio-replacement-node-ran.log").exists();
    fx.shutdown().await;

    assert_eq!(
        current, replacement,
        "the registered executable was swapped"
    );
    assert!(
        !ran,
        "a replacement toolchain program must not run: {:?}",
        detail.tool_calls[0].state
    );
    assert!(matches!(
        &detail.tool_calls[0].state,
        ToolCallState::NotStarted { detail } if detail.contains("项目工具链")
    ));
}

#[tokio::test]
async fn no_run_starts_after_a_failed_isolation_self_check_and_the_reason_stays_visible() {
    let nested = tempfile::tempdir().unwrap();
    let wrapper = crate::test_support::nested_supervisor(nested.path());
    let fx = fx_supervised(Model::Fake, GatewayLaunch::development, wrapper).await;

    let readiness = fx.manager.readiness();
    let refused = fx
        .manager
        .start_run(&new_turn(&fx.workspace_id, "durio-fake:shell-ok", &key()));

    let durio_protocol::app::IsolationCheck::Failed { detail } = &readiness.isolation else {
        panic!("the self-check fails: {readiness:?}");
    };
    assert!(detail.contains("无法进入执行边界"), "{detail}");
    let blocked = readiness.blocked.expect("blocked");
    assert!(blocked.contains("隔离自检未通过"), "{blocked}");
    assert_eq!(refused.err(), Some(blocked));
    assert!(fx.store.lock().unwrap().runs().unwrap().is_empty());
    // 其余读取照常：Workspace 与 Run 列表仍可查询。
    assert!(fx.manager.runs().unwrap().is_empty());
    fx.shutdown().await;
}

// ---- 票 62：按实际版本审阅与接受改动 ----

impl Fx {
    fn review(&self) -> crate::review::Review {
        crate::review::Review::new(self.store.clone(), self.manager.blobs.clone())
    }

    /// 等 Workspace `workspace_id` 的每个可审阅批次都记下了结果（写入者收束之后）。
    async fn settled(&self, workspace_id: &str) -> Vec<durio_protocol::app::BatchReview> {
        let review = self.review();
        for _ in 0..400 {
            let batches = review.batches(workspace_id).unwrap();
            if !batches.is_empty() && batches.iter().all(|b| b.result.is_some()) {
                return batches;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!(
            "no batch result was recorded: {:?}",
            review.batches(workspace_id)
        );
    }
}

#[tokio::test]
async fn what_a_command_left_on_disk_becomes_its_batch_result_and_is_reviewed_by_version() {
    use durio_protocol::app::{
        AcceptChanges, AcceptOutcome, AcceptScope, ChangeKind, ChangeSource, ReviewState,
    };
    let fx = fx().await;
    std::fs::write(fx.workspace.join("edit.txt"), "v1\n").unwrap();
    std::fs::write(fx.workspace.join("gone.txt"), "bye\n").unwrap();
    std::fs::write(fx.workspace.join("old.txt"), "moved\n").unwrap();
    std::fs::write(
        fx.workspace.join("durio-probe.sh"),
        "printf 'v2\\n' > edit.txt; rm gone.txt; mv old.txt new.txt; printf 'made\\n' > made.txt\n\
         echo DURIO_PROBE_DONE\n",
    )
    .unwrap();

    let run = fx.start("durio-fake:shell-probe");
    let detail = fx.finished(&run.id).await;
    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    let [batch] = &fx.settled(&fx.workspace_id).await[..] else {
        panic!("one batch");
    };

    assert_eq!(batch.run_id, run.id);
    assert_eq!(batch.batch_id, detail.change_batches[0].id);
    let changes: Vec<_> = batch
        .files
        .iter()
        .map(|f| (f.path.as_str(), f.change.clone()))
        .collect();
    assert_eq!(
        changes,
        [
            ("edit.txt", ChangeKind::Modified),
            ("gone.txt", ChangeKind::Deleted),
            ("made.txt", ChangeKind::Created),
            (
                "new.txt",
                ChangeKind::Renamed {
                    from: "old.txt".into()
                }
            ),
        ]
    );
    let shown: Vec<_> = batch
        .files
        .iter()
        .map(crate::review::tests::shown_file)
        .collect();
    let review = fx.review();
    let accepted = review
        .accept(&AcceptChanges {
            batch_id: batch.batch_id.clone(),
            scope: AcceptScope::Batch,
            files: shown,
        })
        .unwrap();
    assert!(
        matches!(accepted, AcceptOutcome::Accepted { .. }),
        "{accepted:?}"
    );

    std::fs::write(fx.workspace.join("edit.txt"), "v3 from elsewhere\n").unwrap();
    let after = &review.batches(&fx.workspace_id).unwrap()[0];
    let edit = after.files.iter().find(|f| f.path == "edit.txt").unwrap();
    assert!(
        matches!(
            edit.review,
            ReviewState::Pending {
                superseded: Some(_)
            }
        ),
        "{edit:?}"
    );
    assert_eq!(edit.sources, [ChangeSource::AttributionUncertain]);
    let made = after.files.iter().find(|f| f.path == "made.txt").unwrap();
    assert!(
        matches!(made.review, ReviewState::Accepted { .. }),
        "{made:?}"
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn a_batch_result_is_recorded_before_the_next_overlapping_writer_takes_ownership() {
    let fx = fx().await;
    let nested = fx.workspace.join("packages/web");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::write(nested.join("durio-marker.txt"), "DURIO_WORKSPACE_MARKER\n").unwrap();
    let nested_id = fx
        .store
        .lock()
        .unwrap()
        .register_workspace(nested.to_str().unwrap())
        .unwrap()
        .id;

    let first = fx.start("durio-fake:shell-gated");
    assert!(fx.appears(&fx.workspace.join("durio-shell.pid")).await);
    let queued = fx.start_queued_in(&nested_id, "durio-fake:shell-ok");
    std::fs::write(fx.workspace.join("durio-go"), "").unwrap();
    fx.finished(&first.id).await;
    let second_run_id = fx.wait_queue_dispatched(&queued.id).await;
    let second = fx.finished(&second_run_id).await;

    let [earlier] = &fx.settled(&fx.workspace_id).await[..] else {
        panic!("one batch in the parent Workspace");
    };
    let result = earlier.result.as_ref().unwrap();
    let later = &second.change_batches[0];
    assert!(
        result.captured_at <= later.opened_at,
        "the first batch's result ({}) was taken while it still held ownership, before {}",
        result.captured_at,
        later.opened_at
    );
    let created: Vec<_> = earlier.files.iter().map(|f| f.path.as_str()).collect();
    assert!(
        created.contains(&"durio-shell.pid") && !created.contains(&"packages/web/durio-ran.log"),
        "the nested Run's write is not in the first batch: {created:?}"
    );
    fx.shutdown().await;
}

mod approvals;
mod content_cleanup;
mod controls;
mod erasure;
mod existing_project;
mod files;
mod followup;
mod history;
mod jobs;
mod model_policy;
mod pause;
mod queue;
mod quit;
mod recovery;
mod replay;
mod review_boundaries;
mod rules;
mod services;
mod stop;
mod task_stop;
mod trace_export;
mod turns;
mod verification;

mod approval_record_failures;

#[tokio::test]
async fn an_ambiguous_git_operation_is_uncollected_without_blocking_the_tool() {
    let fx = fx().await;
    let git = crate::test_support::git::GitFixture::new();
    git.git_at(&fx.workspace, &["init", "-b", "main"]);
    std::fs::create_dir(fx.workspace.join(".git/rebase-apply")).unwrap();
    std::fs::write(
        fx.workspace.join("durio-probe.sh"),
        "set -e\nrmdir .git/rebase-apply\nprintf 'DURIO_PROBE_DONE\\n'\n",
    )
    .unwrap();
    let run = fx.start("durio-fake:shell-probe");
    let detail = fx.finished(&run.id).await;
    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    assert_eq!(
        detail.tool_calls[0].state,
        ToolCallState::Exited {
            exit_code: 0,
            signal: None
        }
    );
    let tool = serde_json::to_value(&detail.tool_calls[0]).unwrap();
    assert_eq!(
        tool["gitEffects"]["state"], "notCollected",
        "ambiguous git-am/rebase metadata must not invent a rebase: {tool}"
    );
    let reason = tool["gitEffects"]["detail"].as_str().unwrap();
    assert!(
        reason.contains("rebase") && reason.contains("am"),
        "{reason}"
    );
    fx.shutdown().await;
}

/// 票 145 接缝 ②：真实 Gateway + 真实 Pi SDK + 假上游在同项目两个 Workspace 分别执行 Run，
/// 核实各自获得独立的 `<data>/providers.noindex/pi-sdk/<ws-id>/`（0o700 且排除 Time Machine），
/// Gateway HOME 位于 `providers.noindex/gateway-home` 且不产生全局 `pi-agent`。
#[tokio::test]
async fn runs_across_two_workspaces_receive_isolated_excluded_provider_state_dirs() {
    use std::os::unix::fs::PermissionsExt;

    let fx = fx().await;
    let second_dir = tempfile::tempdir().unwrap();
    std::fs::write(second_dir.path().join("second.txt"), "ws2\n").unwrap();
    let project_id = fx
        .store
        .lock()
        .unwrap()
        .current_project()
        .unwrap()
        .unwrap()
        .project
        .id;
    let home = fx.data.join("synthetic-account-home");
    let workbench = crate::workspace::Workbench::new(
        fx.store.clone(),
        crate::workspace::ProtectedDirs::new(&home, fx.area.root()),
    );
    let durio_protocol::app::AddWorkspace::Added { view: ws2, .. } = workbench
        .add_workspace(&project_id, async {
            Ok(Some(second_dir.path().to_path_buf()))
        })
        .await
    else {
        panic!("expected second workspace added to same project");
    };

    let run1 = match fx
        .manager
        .start_run(&new_turn(&fx.workspace_id, "hello workspace one", &key()))
        .unwrap()
    {
        RunAcceptance::Accepted { run, .. } => run,
        other => panic!("expected run1 accepted: {other:?}"),
    };
    let detail1 = fx.finished(&run1.id).await;
    assert_eq!(detail1.run.status, RunStatus::Completed, "{detail1:?}");

    let run2 = match fx
        .manager
        .start_run(&new_turn(&ws2.workspace.id, "hello workspace two", &key()))
        .unwrap()
    {
        RunAcceptance::Accepted { run, .. } => run,
        other => panic!("expected run2 accepted: {other:?}"),
    };
    let detail2 = fx.finished(&run2.id).await;
    assert_eq!(detail2.run.status, RunStatus::Completed, "{detail2:?}");
    assert_eq!(detail2.run.workspace_id, ws2.workspace.id);

    let dir1 = fx
        .area
        .provider_dir_path("pi-sdk", &fx.workspace_id)
        .unwrap();
    let dir2 = fx
        .area
        .provider_dir_path("pi-sdk", &ws2.workspace.id)
        .unwrap();
    assert_ne!(dir1, dir2);
    assert_eq!(
        dir1,
        fx.data
            .join("providers.noindex")
            .join("pi-sdk")
            .join(&fx.workspace_id)
    );
    assert_eq!(
        dir2,
        fx.data
            .join("providers.noindex")
            .join("pi-sdk")
            .join(&ws2.workspace.id)
    );
    for dir in [fx.area.providers_dir(), fx.area.gateway_home(), dir1, dir2] {
        assert!(dir.is_dir(), "{} must exist", dir.display());
        let mode = std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700, "private permissions on {}", dir.display());
        assert!(
            durio_platform::is_excluded_from_backup(&dir).unwrap(),
            "Time Machine exclusion on {}",
            dir.display()
        );
    }
    assert!(
        !fx.area.gateway_home().join("pi-agent").exists(),
        "global gateway-home/pi-agent must not be created"
    );
    assert!(
        !fx.data.join("providers").join("gateway-home").exists(),
        "legacy providers/gateway-home must not be created"
    );
    fx.shutdown().await;
}

/// 票 145 接缝 ②（线级核验）：核实宿主发给 Gateway 的 `StartRun.providerStateDir` 按 Workspace 精确区分，
/// 且 Gateway 自身 `HOME` 指向 `providers.noindex/gateway-home`。
#[tokio::test]
async fn start_run_frame_sends_per_workspace_provider_state_dir_over_control_channel() {
    let probe = tempfile::NamedTempFile::new().unwrap();
    let probe_path = probe.path().to_str().unwrap().to_owned();
    let on_connected = format!(
        r"const fs = require('node:fs');
          s.on('data', (d) => {{
            for (const line of String(d).split('\n').filter(Boolean)) {{
              const f = JSON.parse(line);
              if (f.type === 'startRun') {{
                fs.appendFileSync({probe_path:?}, JSON.stringify({{
                  runId: f.runId,
                  workspaceRoot: f.workspaceRoot,
                  providerStateDir: f.providerStateDir,
                  home: process.env.HOME
                }}) + '\n');
                ev(f.runId, {{ type: 'started' }});
                ev(f.runId, {{ type: 'finished', outcome: {{ kind: 'completed', text: 'OK' }} }});
              }}
            }}
          }});"
    );
    let providers =
        r#"[{ id: 'pi-sdk', sdkPackage: 'pkg', sdkVersion: '1.4.0', adapterVersion: '0.1.0' }]"#;
    let fx = fx_with(Model::Fake, move |area| {
        fake_gateway(area, providers, &on_connected)
    })
    .await;

    let second_dir = tempfile::tempdir().unwrap();
    let project_id = fx
        .store
        .lock()
        .unwrap()
        .current_project()
        .unwrap()
        .unwrap()
        .project
        .id;
    let home = fx.data.join("synthetic-account-home");
    let workbench = crate::workspace::Workbench::new(
        fx.store.clone(),
        crate::workspace::ProtectedDirs::new(&home, fx.area.root()),
    );
    let durio_protocol::app::AddWorkspace::Added { view: ws2, .. } = workbench
        .add_workspace(&project_id, async {
            Ok(Some(second_dir.path().to_path_buf()))
        })
        .await
    else {
        panic!("expected second workspace added");
    };

    let run1 = match fx
        .manager
        .start_run(&new_turn(&fx.workspace_id, "first", &key()))
        .unwrap()
    {
        RunAcceptance::Accepted { run, .. } => run,
        other => panic!("run1: {other:?}"),
    };
    fx.finished(&run1.id).await;
    let run2 = match fx
        .manager
        .start_run(&new_turn(&ws2.workspace.id, "second", &key()))
        .unwrap()
    {
        RunAcceptance::Accepted { run, .. } => run,
        other => panic!("run2: {other:?}"),
    };
    fx.finished(&run2.id).await;

    let lines: Vec<serde_json::Value> = std::fs::read_to_string(probe.path())
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(
        lines[0]["providerStateDir"].as_str().unwrap(),
        fx.area
            .provider_dir_path("pi-sdk", &fx.workspace_id)
            .unwrap()
            .to_str()
            .unwrap()
    );
    assert_eq!(
        lines[1]["providerStateDir"].as_str().unwrap(),
        fx.area
            .provider_dir_path("pi-sdk", &ws2.workspace.id)
            .unwrap()
            .to_str()
            .unwrap()
    );
    assert_ne!(lines[0]["providerStateDir"], lines[1]["providerStateDir"]);
    for row in &lines {
        assert_eq!(
            row["home"].as_str().unwrap(),
            fx.area.gateway_home().to_str().unwrap()
        );
    }
    fx.shutdown().await;
}

/// 票 149 接缝 ②：真实 Gateway + 真实 Pi SDK + 假上游在同项目两个 Workspace 分别执行 Run，
/// 随后通过 `ProjectErasure::remove_workspace` 移除 Workspace 1：
/// 仅删除 `providers.noindex/pi-sdk/<ws-1>/`，保留 Workspace 2 的 provider 目录、Gateway HOME、
/// Workspace 1 磁盘文件以及标记为 `workspace_removed = true` 的历史 Run。
#[tokio::test]
async fn removing_one_workspace_after_real_runs_deletes_only_its_provider_dir_and_preserves_sibling_and_disk()
 {
    let fx = fx().await;
    let ws1_file = fx.workspace.join("keep-ws1.txt");
    std::fs::write(&ws1_file, "ws1 disk content\n").unwrap();
    let second_dir = tempfile::tempdir().unwrap();
    let ws2_file = second_dir.path().join("keep-ws2.txt");
    std::fs::write(&ws2_file, "ws2 disk content\n").unwrap();

    let project_id = fx
        .store
        .lock()
        .unwrap()
        .current_project()
        .unwrap()
        .unwrap()
        .project
        .id;
    let home = fx.data.join("synthetic-account-home");
    let workbench = crate::workspace::Workbench::new(
        fx.store.clone(),
        crate::workspace::ProtectedDirs::new(&home, fx.area.root()),
    );
    let durio_protocol::app::AddWorkspace::Added { view: ws2, .. } = workbench
        .add_workspace(&project_id, async {
            Ok(Some(second_dir.path().to_path_buf()))
        })
        .await
    else {
        panic!("expected second workspace added to same project");
    };

    let run1 = match fx
        .manager
        .start_run(&new_turn(&fx.workspace_id, "run in workspace one", &key()))
        .unwrap()
    {
        RunAcceptance::Accepted { run, .. } => run,
        other => panic!("expected run1 accepted: {other:?}"),
    };
    let detail1 = fx.finished(&run1.id).await;
    assert_eq!(detail1.run.status, RunStatus::Completed, "{detail1:?}");

    let run2 = match fx
        .manager
        .start_run(&new_turn(&ws2.workspace.id, "run in workspace two", &key()))
        .unwrap()
    {
        RunAcceptance::Accepted { run, .. } => run,
        other => panic!("expected run2 accepted: {other:?}"),
    };
    let detail2 = fx.finished(&run2.id).await;
    assert_eq!(detail2.run.status, RunStatus::Completed, "{detail2:?}");

    let dir1 = fx
        .area
        .provider_dir_path("pi-sdk", &fx.workspace_id)
        .unwrap();
    let dir2 = fx
        .area
        .provider_dir_path("pi-sdk", &ws2.workspace.id)
        .unwrap();
    assert!(dir1.is_dir(), "ws1 provider dir must exist before removal");
    assert!(dir2.is_dir(), "ws2 provider dir must exist before removal");

    let erasure = crate::project_erasure::ProjectErasure::new(
        fx.store.clone(),
        fx.panel_parts.2.clone(),
        fx.area.clone(),
        Arc::new(crate::file_watch::FileWatch::new(Arc::new(|_| {}))),
    );
    let removed = erasure.remove_workspace(&fx.workspace_id).unwrap();
    let durio_protocol::app::RemoveWorkspace::Removed {
        project,
        cleaned_dirs,
        ..
    } = removed
    else {
        panic!("expected workspace 1 removed cleanly: {removed:?}");
    };
    assert_eq!(
        project.project.active_workspace_id.as_deref(),
        Some(ws2.workspace.id.as_str()),
        "project active workspace must shift to ws2"
    );
    assert!(
        cleaned_dirs.contains(&dir1.display().to_string()),
        "ws1 provider dir must be reported in cleaned_dirs: {cleaned_dirs:?}"
    );
    assert!(
        !dir1.exists(),
        "providers.noindex/pi-sdk/<ws-1>/ must be deleted"
    );
    assert!(
        dir2.is_dir(),
        "providers.noindex/pi-sdk/<ws-2>/ must remain intact"
    );
    assert!(
        fx.area.gateway_home().is_dir(),
        "providers.noindex/gateway-home must remain intact"
    );
    assert_eq!(
        std::fs::read_to_string(&ws1_file).unwrap(),
        "ws1 disk content\n",
        "workspace 1 files on disk must never be touched"
    );
    assert_eq!(
        std::fs::read_to_string(&ws2_file).unwrap(),
        "ws2 disk content\n",
        "workspace 2 files on disk must never be touched"
    );

    let page = fx
        .store
        .lock()
        .unwrap()
        .run_page_for_project(&project_id, None, None)
        .unwrap();
    assert_eq!(page.runs.len(), 2);
    let r1 = page.runs.iter().find(|r| r.id == run1.id).unwrap();
    let r2 = page.runs.iter().find(|r| r.id == run2.id).unwrap();
    assert!(r1.workspace_removed, "ws1 history kept with removed=true");
    assert!(!r2.workspace_removed, "ws2 remains active");

    fx.shutdown().await;
}
