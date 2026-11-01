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
    AgentProvider, GatewayFrame, HostFrame, PI_SDK_PROVIDER, ProviderStage, RunModel, RunOutcome,
};
use tokio::sync::{mpsc, watch};

use crate::blob_store::BlobStore;
use crate::gateway::GatewayLink;
use crate::model_service::{ENV_BASE_URL, ENV_CREDENTIAL_VAR, ENV_MODEL_ID, ModelService};
use crate::redact::Redactor;
use crate::relay::{Relay, RelayDeps, RelayEvent};
use crate::shared::unpoisoned;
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
    /// 模型服务配置：配置了服务才有为它开的中继，二者同生同灭。
    model: Result<Option<ModelPath>, String>,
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

/// 已配置的模型服务与宿主为它开的中继。
struct ModelPath {
    service: ModelService,
    relay: Relay,
}

/// 一次派发所需的全部前提：中继、模型服务与 Gateway 声明的 Pi Provider。
struct Route<'a> {
    relay: &'a Relay,
    service: &'a ModelService,
    provider: &'a AgentProvider,
}

/// 执行中的 Run：累计输出与含本 Run token 的脱敏器。
struct LiveRun {
    output: String,
    redactor: Redactor,
}

impl RunManager {
    pub async fn start(deps: RunDeps) -> std::io::Result<Arc<Self>> {
        let (relay_tx, relay_events) = mpsc::unbounded_channel();
        let redactor = Redactor::new(
            deps.model
                .as_ref()
                .ok()
                .and_then(Option::as_ref)
                .map(|m| m.credential().to_owned()),
        );
        let model = match deps.model {
            Ok(Some(service)) => {
                let relay = Relay::start(RelayDeps {
                    store: deps.store.clone(),
                    blobs: deps.blobs.clone(),
                    upstream_base_url: service.view.base_url.clone(),
                    upstream_credential: service.credential().to_owned(),
                    events: relay_tx,
                })
                .await?;
                Ok(Some(ModelPath { service, relay }))
            }
            Ok(None) => Ok(None),
            Err(e) => Err(e),
        };
        let status = deps.gateway.status();
        let manager = Arc::new(Self {
            store: deps.store,
            blobs: deps.blobs,
            model,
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
            blocked: route(&self.model, &status).err(),
            model_service: self
                .model
                .as_ref()
                .ok()
                .and_then(Option::as_ref)
                .map(|m| m.service.view.clone()),
        }
    }

    /// 受理一次输入。返回时 Run 已在核心库登记（Accepted）；派发失败也如实记在该 Run 上。
    pub fn start_run(&self, workspace_id: &str, input: &str) -> Result<RunSummary, String> {
        let input = input.trim();
        if input.is_empty() {
            return Err("输入为空".into());
        }
        let status = self.gateway.status().borrow().status.clone();
        let Route {
            relay,
            service: model,
            provider,
        } = route(&self.model, &status)?;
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
        unpoisoned(&self.live).insert(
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
            request: self.read_record(&request, "请求记录")?,
            response: match response {
                Some(id) => self.read_record(&id, "响应记录")?,
                None => None,
            },
        })
    }

    /// 读取一条已保存的记录。Blob 不存在为 None（内容缺失）；读取或解析失败如实报告，不当作缺失。
    fn read_record<T: serde::de::DeserializeOwned>(
        &self,
        blob_id: &str,
        what: &str,
    ) -> Result<Option<T>, String> {
        let bytes = match self.blobs.get(blob_id) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("{what}读取失败：{e}")),
        };
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| format!("{what}无法解析（Blob {blob_id}）：{e}"))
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
            let mut live = unpoisoned(&self.live);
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
            // 中继已关闭端点并尽量记下了缺口。
            RelayEvent::TraceGap { run_id, detail } => self.stop_for_gap(&run_id, &detail),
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
        let failed = failed.unwrap_or_else(|e| {
            // 写不进核心库：执行中的 Run 以缺口显示，不冒充仍在运行。
            let live: Vec<String> = unpoisoned(&self.live).keys().cloned().collect();
            let detail = format!("无法记录 Gateway 断开对 Run 的影响：{e}");
            live.iter()
                .for_each(|run_id| self.stop_for_gap(run_id, &detail));
            live
        });
        for run_id in failed {
            self.forget(&run_id);
            self.changed(&run_id);
        }
    }

    /// Trace 或 Run 状态无法可靠记录：记下缺口、关闭中继端点、请 Provider 停止该 Run，不继续无记录运行。
    fn stop_for_gap(&self, run_id: &str, detail: &str) {
        unpoisoned(&self.gaps).insert(run_id.to_owned(), detail.to_owned());
        self.close_endpoint(run_id);
        let abort = HostFrame::AbortRun {
            run_id: run_id.to_owned(),
            reason: format!("Trace 无法继续可靠记录：{detail}"),
        };
        if let Err(e) = self.gateway.send(abort) {
            eprintln!("[durio] 无法请 Gateway 停止 Run {run_id}：{e}");
        }
        self.changed(run_id);
    }

    /// 记录 Run 的结束状态（输出脱敏），关闭其中继端点。
    fn end_run(&self, run_id: &str, status: &RunStatus, output: Option<&str>) {
        let redactor = unpoisoned(&self.live)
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
        self.close_endpoint(run_id);
        unpoisoned(&self.live).remove(run_id);
    }

    fn close_endpoint(&self, run_id: &str) {
        if let Ok(Some(path)) = &self.model {
            path.relay.close_run(run_id);
        }
    }

    fn write(&self, run_id: &str, op: impl FnOnce(&mut CoreStore) -> rusqlite::Result<()>) {
        let result = self
            .store()
            .and_then(|mut store| op(&mut store).map_err(|e| e.to_string()));
        if let Err(e) = result {
            let detail = format!("Run 状态写入核心库失败：{e}");
            eprintln!("[durio] Run {run_id} {detail}");
            if let Ok(mut store) = self.store() {
                let _ = store.record_trace_gap(run_id, &detail);
            }
            self.stop_for_gap(run_id, &detail);
        }
    }

    fn is_live(&self, run_id: &str) -> bool {
        unpoisoned(&self.live).contains_key(run_id)
    }

    fn summary(&self, run_id: &str) -> Result<RunSummary, String> {
        self.run_detail(run_id)?
            .map(|detail| detail.run)
            .ok_or_else(|| "Run 不存在".to_owned())
    }

    fn with_gap(&self, mut run: RunSummary) -> RunSummary {
        if run.trace_gap.is_none()
            && let Some(gap) = unpoisoned(&self.gaps).get(&run.id)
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
        CoreStore::lock(&self.store)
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

/// 派发前提的唯一判定：缺任何一项都返回不能派发的原因。
fn route<'a>(
    model: &'a Result<Option<ModelPath>, String>,
    status: &'a GatewayStatus,
) -> Result<Route<'a>, String> {
    let path = match model {
        Err(e) => return Err(format!("模型服务配置无效：{e}")),
        Ok(None) => {
            return Err(format!(
                "未配置模型服务（设置 {ENV_BASE_URL}、{ENV_MODEL_ID}、{ENV_CREDENTIAL_VAR}）"
            ));
        }
        Ok(Some(path)) => path,
    };
    let GatewayStatus::Connected { capabilities, .. } = status else {
        return Err("Gateway 未连接".into());
    };
    let provider = capabilities
        .agent_providers
        .iter()
        .find(|p| p.id == PI_SDK_PROVIDER)
        .ok_or("Gateway 未声明 Pi SDK Provider")?;
    Ok(Route {
        relay: &path.relay,
        service: &path.service,
        provider,
    })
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
