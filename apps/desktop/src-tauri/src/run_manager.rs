//! 宿主的 Run 编排：受理输入、派发给 Gateway、摄取执行事件与中继记录事件（票 07 Accepted 语义、票 11）。
//!
//! - 一次输入只有在核心库事务提交后才算 Accepted；之后才开中继端点、把 Run 交给 Gateway。
//! - 中继报告 Trace 缺口时向 Gateway 发 `abortRun`，中继已关闭该 Run 的端点：不继续无记录运行。
//! - Gateway 断开时，尚未结束的 Run 一并记为失败。
//! - UI 读到的 Run、请求与响应全部来自核心库与 Blob 库。

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use durio_protocol::app::{
    AttemptRecords, EVENT_RUN_CHANGED, EVENT_RUN_OUTPUT, GatewayStatus, GatewayStatusUpdate,
    ProviderBinding, RunChanged, RunDetail, RunFailureStage, RunOutputUpdate, RunReadiness,
    RunStatus, RunSummary,
};
use durio_protocol::control::{
    GatewayFrame, HostFrame, PI_SDK_PROVIDER, ProviderStage, RunModel, RunOutcome,
};
use tokio::sync::{mpsc, watch};

use crate::blob_store::BlobStore;
use crate::gateway::GatewayLink;
use crate::model_service::{ENV_BASE_URL, ENV_CREDENTIAL_VAR, ENV_MODEL_ID, ModelService};
use crate::redact::Redactor;
use crate::relay::{Relay, RelayDeps, RelayEvent};
use crate::store::{AcceptError, CoreStore, NewRun};

/// 交给 UI 的通知；UI 收到 `RunChanged` 后经宿主查询重新读取持久记录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiEvent {
    RunChanged(RunChanged),
    RunOutput(RunOutputUpdate),
}

impl UiEvent {
    /// Tauri 事件名与载荷。
    pub fn into_event(self) -> (&'static str, serde_json::Value) {
        let (name, payload) = match self {
            UiEvent::RunChanged(p) => (EVENT_RUN_CHANGED, serde_json::to_value(p)),
            UiEvent::RunOutput(p) => (EVENT_RUN_OUTPUT, serde_json::to_value(p)),
        };
        (name, payload.expect("协议载荷可序列化"))
    }
}

pub struct RunDeps {
    pub store: Arc<Mutex<CoreStore>>,
    pub blobs: Arc<BlobStore>,
    pub model: Result<Option<ModelService>, String>,
    pub gateway: GatewayLink,
    pub frames: mpsc::UnboundedReceiver<GatewayFrame>,
    pub notify: Box<dyn Fn(UiEvent) + Send + Sync>,
}

pub struct RunManager {
    store: Arc<Mutex<CoreStore>>,
    blobs: Arc<BlobStore>,
    model: Result<Option<ModelService>, String>,
    relay: Option<Relay>,
    gateway: GatewayLink,
    /// 上游凭证等宿主已知秘密。
    redactor: Redactor,
    live: Mutex<HashMap<String, LiveRun>>,
    /// 中继报告、但可能未能写入核心库的 Trace 缺口。
    gaps: Mutex<HashMap<String, String>>,
    notify: Box<dyn Fn(UiEvent) + Send + Sync>,
    #[cfg(test)]
    tamper_relay_token: std::sync::atomic::AtomicBool,
}

/// 执行中的 Run：累计输出与含本 Run token 的脱敏器。
struct LiveRun {
    output: String,
    redactor: Redactor,
}

impl RunManager {
    pub async fn start(deps: RunDeps) -> std::io::Result<Arc<Self>> {
        let (relay_tx, relay_events) = mpsc::unbounded_channel();
        let configured = deps.model.as_ref().ok().and_then(Option::as_ref);
        let relay = match configured {
            Some(model) => Some(
                Relay::start(RelayDeps {
                    store: deps.store.clone(),
                    blobs: deps.blobs.clone(),
                    upstream_base_url: model.view.base_url.clone(),
                    upstream_credential: model.credential().to_owned(),
                    events: relay_tx,
                })
                .await?,
            ),
            None => None,
        };
        let redactor = Redactor::new(configured.map(|m| m.credential().to_owned()));
        let status = deps.gateway.status();
        let manager = Arc::new(Self {
            store: deps.store,
            blobs: deps.blobs,
            model: deps.model,
            relay,
            gateway: deps.gateway,
            redactor,
            live: Mutex::new(HashMap::new()),
            gaps: Mutex::new(HashMap::new()),
            notify: deps.notify,
            #[cfg(test)]
            tamper_relay_token: Default::default(),
        });
        tokio::spawn(manager.clone().drive(deps.frames, relay_events, status));
        Ok(manager)
    }

    pub fn readiness(&self) -> RunReadiness {
        let status = self.gateway.status().borrow().status.clone();
        RunReadiness {
            blocked: blocked_reason(&self.model, &status),
            model_service: self
                .model
                .as_ref()
                .ok()
                .and_then(Option::as_ref)
                .map(|m| m.view.clone()),
        }
    }

    /// 受理一次输入。返回时 Run 已在核心库登记（Accepted）；派发失败也如实记在该 Run 上。
    pub fn start_run(&self, workspace_id: &str, input: &str) -> Result<RunSummary, String> {
        let input = input.trim();
        if input.is_empty() {
            return Err("输入为空".into());
        }
        let status = self.gateway.status().borrow().status.clone();
        if let Some(reason) = blocked_reason(&self.model, &status) {
            return Err(reason);
        }
        let (Some(relay), Ok(Some(model)), Some(provider)) =
            (&self.relay, &self.model, pi_provider(&status))
        else {
            unreachable!("blocked_reason 已确认模型服务、中继与 Pi Provider 都在");
        };
        let run_id = uuid::Uuid::now_v7().to_string();
        let endpoint = relay.endpoint(&run_id);
        let binding = ProviderBinding {
            agent_provider: provider.id.clone(),
            sdk_package: provider.sdk_package.clone(),
            sdk_version: provider.sdk_version.clone(),
            adapter_version: provider.adapter_version.clone(),
            model_service: model.view.label.clone(),
            model_id: model.view.model_id.clone(),
            protocol: model.view.protocol.clone(),
            upstream_base_url: model.view.base_url.clone(),
            relay_endpoint: endpoint.clone(),
        };
        let accepted = self
            .store()?
            .accept_run(NewRun {
                run_id: &run_id,
                workspace_id,
                input: &self.redactor.redact(input),
                binding: &binding,
            })
            .map_err(|e| match e {
                AcceptError::UnknownWorkspace => "Workspace 不存在".to_owned(),
                AcceptError::Store(detail) => format!("登记 Run 失败：{detail}"),
            })?;
        let token = relay.open_run(&run_id);
        self.lock(&self.live).insert(
            run_id.clone(),
            LiveRun {
                output: String::new(),
                redactor: self.redactor.with(&token),
            },
        );
        let frame = HostFrame::StartRun {
            run_id: run_id.clone(),
            provider: PI_SDK_PROVIDER.into(),
            workspace_root: accepted.workspace_root.clone(),
            input: input.to_owned(),
            model: RunModel {
                id: model.view.model_id.clone(),
                api: model.view.protocol.clone(),
                base_url: endpoint,
                relay_token: self.token_for_gateway(token),
            },
        };
        if let Err(reason) = self.gateway.send(frame) {
            let failed = RunStatus::Failed {
                stage: RunFailureStage::Dispatch,
                detail: reason,
            };
            self.end_run(&run_id, &failed, None);
        }
        self.changed(&run_id);
        self.summary(&run_id)
    }

    pub fn runs(&self) -> Result<Vec<RunSummary>, String> {
        let runs = self
            .store()?
            .runs()
            .map_err(|e| format!("读取 Run 失败：{e}"))?;
        Ok(runs.into_iter().map(|run| self.with_gap(run)).collect())
    }

    pub fn run_detail(&self, run_id: &str) -> Result<Option<RunDetail>, String> {
        let detail = self
            .store()?
            .run_detail(run_id)
            .map_err(|e| format!("读取 Run 详情失败：{e}"))?;
        Ok(detail.map(|mut d| {
            d.run = self.with_gap(d.run);
            d
        }))
    }

    /// Attempt 的请求与响应原始记录，从 Blob 库读取；Blob 缺失时对应项为 None（内容缺失）。
    pub fn attempt_records(&self, attempt_id: &str) -> Result<AttemptRecords, String> {
        let (request, response) = self
            .store()?
            .attempt_blobs(attempt_id)
            .map_err(|e| format!("读取模型调用失败：{e}"))?
            .ok_or("模型调用不存在")?;
        Ok(AttemptRecords {
            request: self.read_record(&request),
            response: response.as_deref().and_then(|id| self.read_record(id)),
        })
    }

    fn read_record<T: serde::de::DeserializeOwned>(&self, blob_id: &str) -> Option<T> {
        let bytes = self.blobs.get(blob_id).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    async fn drive(
        self: Arc<Self>,
        mut frames: mpsc::UnboundedReceiver<GatewayFrame>,
        mut relay_events: mpsc::UnboundedReceiver<RelayEvent>,
        mut status: watch::Receiver<GatewayStatusUpdate>,
    ) {
        loop {
            tokio::select! {
                Some(frame) = frames.recv() => self.on_frame(frame),
                Some(event) = relay_events.recv() => self.on_relay_event(event),
                changed = status.changed() => {
                    if changed.is_err() {
                        return;
                    }
                    let current = status.borrow_and_update().status.clone();
                    self.on_gateway_status(&current);
                }
            }
        }
    }

    fn on_frame(&self, frame: GatewayFrame) {
        match frame {
            GatewayFrame::RunStarted { run_id } if self.is_live(&run_id) => {
                self.write(&run_id, |store| store.mark_run_running(&run_id));
                self.changed(&run_id);
            }
            GatewayFrame::RunOutput { run_id, delta } => self.on_output(&run_id, &delta),
            GatewayFrame::RunFinished { run_id, outcome } if self.is_live(&run_id) => {
                let (status, output) = status_of(outcome);
                self.end_run(&run_id, &status, output.as_deref());
                self.changed(&run_id);
            }
            // 帧内容可能含输出文本，只记录忽略这一事实。
            _ => eprintln!("[durio] 忽略与执行中 Run 无关的 Gateway 帧"),
        }
    }

    fn on_output(&self, run_id: &str, delta: &str) {
        let text = {
            let mut live = self.lock(&self.live);
            let Some(run) = live.get_mut(run_id) else {
                return;
            };
            run.output.push_str(delta);
            run.redactor.redact_streaming(&run.output, false)
        };
        (self.notify)(UiEvent::RunOutput(RunOutputUpdate {
            run_id: run_id.to_owned(),
            text,
        }));
    }

    fn on_relay_event(&self, event: RelayEvent) {
        match event {
            RelayEvent::Recorded { run_id } => self.changed(&run_id),
            RelayEvent::TraceGap { run_id, detail } => {
                self.lock(&self.gaps).insert(run_id.clone(), detail.clone());
                // 中继已关闭端点；再请 Provider 停止，不继续无记录运行。
                let abort = HostFrame::AbortRun {
                    run_id: run_id.clone(),
                    reason: format!("Trace 无法继续可靠记录：{detail}"),
                };
                if let Err(e) = self.gateway.send(abort) {
                    eprintln!("[durio] 无法请 Gateway 停止 Run {run_id}：{e}");
                }
                self.changed(&run_id);
            }
        }
    }

    fn on_gateway_status(&self, status: &GatewayStatus) {
        let detail = match status {
            GatewayStatus::Disconnected { detail } => format!("Gateway 已断开：{detail}"),
            GatewayStatus::Failed { .. } => "Gateway 不可用".to_owned(),
            GatewayStatus::Starting | GatewayStatus::Connected { .. } => return,
        };
        let failed = self.store().and_then(|mut store| {
            store
                .fail_unfinished_runs(RunFailureStage::Gateway, &detail)
                .map_err(|e| e.to_string())
        });
        for run_id in failed.unwrap_or_else(|e| {
            eprintln!("[durio] 无法记录 Gateway 断开对 Run 的影响：{e}");
            Vec::new()
        }) {
            self.forget(&run_id);
            self.changed(&run_id);
        }
    }

    /// 记录 Run 的结束状态（输出脱敏），关闭其中继端点。
    fn end_run(&self, run_id: &str, status: &RunStatus, output: Option<&str>) {
        let redactor = self
            .lock(&self.live)
            .get(run_id)
            .map(|run| run.redactor.clone())
            .unwrap_or_else(|| self.redactor.clone());
        let status = redact_status(status, &redactor);
        let output = output.map(|text| redactor.redact(text));
        self.write(run_id, |store| {
            store.finish_run(run_id, &status, output.as_deref())
        });
        self.forget(run_id);
    }

    fn forget(&self, run_id: &str) {
        if let Some(relay) = &self.relay {
            relay.close_run(run_id);
        }
        self.lock(&self.live).remove(run_id);
    }

    fn write(&self, run_id: &str, op: impl FnOnce(&mut CoreStore) -> rusqlite::Result<()>) {
        let result = self
            .store()
            .and_then(|mut store| op(&mut store).map_err(|e| e.to_string()));
        if let Err(e) = result {
            eprintln!("[durio] Run {run_id} 的状态写入核心库失败：{e}");
        }
    }

    fn is_live(&self, run_id: &str) -> bool {
        self.lock(&self.live).contains_key(run_id)
    }

    fn summary(&self, run_id: &str) -> Result<RunSummary, String> {
        self.run_detail(run_id)?
            .map(|detail| detail.run)
            .ok_or_else(|| "Run 不存在".to_owned())
    }

    fn with_gap(&self, mut run: RunSummary) -> RunSummary {
        if run.trace_gap.is_none()
            && let Some(gap) = self.lock(&self.gaps).get(&run.id)
        {
            run.trace_gap = Some(format!("{gap}（缺口本身未能写入核心库）"));
        }
        run
    }

    fn changed(&self, run_id: &str) {
        (self.notify)(UiEvent::RunChanged(RunChanged {
            run_id: run_id.to_owned(),
        }));
    }

    fn store(&self) -> Result<MutexGuard<'_, CoreStore>, String> {
        self.store
            .lock()
            .map_err(|_| "核心库连接不可用（锁已损坏）".to_owned())
    }

    fn lock<'a, T>(&self, mutex: &'a Mutex<T>) -> MutexGuard<'a, T> {
        mutex.lock().unwrap_or_else(|poison| poison.into_inner())
    }

    #[cfg(not(test))]
    fn token_for_gateway(&self, token: String) -> String {
        token
    }

    /// 测试接缝：交给 Gateway 一个错误的中继 token，验证真实 Pi 请求被中继拒绝。
    #[cfg(test)]
    fn token_for_gateway(&self, token: String) -> String {
        if self
            .tamper_relay_token
            .load(std::sync::atomic::Ordering::SeqCst)
        {
            format!("wrong-{token}")
        } else {
            token
        }
    }
}

/// 不能派发 Run 的原因（纯函数）；None 表示可以派发。
fn blocked_reason(
    model: &Result<Option<ModelService>, String>,
    status: &GatewayStatus,
) -> Option<String> {
    match model {
        Err(e) => return Some(format!("模型服务配置无效：{e}")),
        Ok(None) => {
            return Some(format!(
                "未配置模型服务（设置 {ENV_BASE_URL}、{ENV_MODEL_ID}、{ENV_CREDENTIAL_VAR}）"
            ));
        }
        Ok(Some(_)) => {}
    }
    if !matches!(status, GatewayStatus::Connected { .. }) {
        return Some("Gateway 未连接".into());
    }
    pi_provider(status)
        .is_none()
        .then(|| "Gateway 未声明 Pi SDK Provider".into())
}

fn pi_provider(status: &GatewayStatus) -> Option<&durio_protocol::control::AgentProvider> {
    match status {
        GatewayStatus::Connected { capabilities, .. } => capabilities
            .agent_providers
            .iter()
            .find(|p| p.id == PI_SDK_PROVIDER),
        _ => None,
    }
}

/// Provider 报告的结果 → Run 状态与输出（纯函数）。
fn status_of(outcome: RunOutcome) -> (RunStatus, Option<String>) {
    let partial = |text: String| (!text.is_empty()).then_some(text);
    match outcome {
        RunOutcome::Completed { text } => (RunStatus::Completed, Some(text)),
        RunOutcome::Failed {
            stage,
            detail,
            partial_text,
        } => {
            let stage = match stage {
                ProviderStage::Adapter => RunFailureStage::Adapter,
                ProviderStage::Model => RunFailureStage::Model,
            };
            (RunStatus::Failed { stage, detail }, partial(partial_text))
        }
        RunOutcome::Aborted { partial_text } => (
            RunStatus::Aborted {
                detail: "Provider 已中止执行".into(),
            },
            partial(partial_text),
        ),
    }
}

fn redact_status(status: &RunStatus, redactor: &Redactor) -> RunStatus {
    match status {
        RunStatus::Failed { stage, detail } => RunStatus::Failed {
            stage: *stage,
            detail: redactor.redact(detail),
        },
        RunStatus::Aborted { detail } => RunStatus::Aborted {
            detail: redactor.redact(detail),
        },
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests;
