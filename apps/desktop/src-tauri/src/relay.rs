//! 宿主内模型中继（票 15、票 25、票 40 Q10：Trace 唯一采集点）。
//!
//! 每个 Run 一个本机端点 `http://127.0.0.1:<port>/runs/<run-id>/v1` 与一次性 token。中继校验 token 后：
//! 1. 把 Provider 发来的请求（脱敏后）先存入 Blob 库，再在核心库登记 ModelRequest／Attempt；
//! 2. 以宿主持有的上游凭证替换认证头，把原始请求转发给上游；
//! 3. 把上游响应流给 Provider：响应头与正文里的上游凭证在进入 Gateway 前替换（跨传输块也覆盖），并截住重定向的
//!    Location；按实际收到的头、状态和响应顺序记录上游事实；
//! 4. 响应结束后先存响应记录 Blob，再写 Attempt 的结束事实与 usage。
//!
//! 票 45：保存响应时登记它提出的工具调用（Responses `function_call` 的 call_id）；登记请求时，请求携带的
//! 每个工具结果（`function_call_output`）都必须对应本 Run 已记录结束的 ToolCall，否则请求不发往上游。
//!
//! 任何一步记录失败：先同步停止宿主依赖该 Run 记录的新动作（[`RelayDeps::halt`]），再关闭端点（之后的请求
//! 不再发往上游）、尽量把缺口写入核心库，最后发出 [`RelayEvent::TraceGap`]。
//!
//! 最终发送判定（票 59）：请求正文读完、请求记录落盘之后，在端点表的锁内再核对一次端点仍开放，并在同一把锁内
//! 登记 ModelRequest／Attempt 为发送中；宿主停止 Run 时在这把锁内关闭端点。所以停止之前判定发出的请求照常发往
//! 上游并记录真实结果，停止之后的请求不登记、不发出（入口的 token 核对之后、正文读完之前停止的也一样）。
//! 发送边界（票 70）：每个 Run 按受理时冻结的上游（地址、凭证引用、服务身份）发送；每次实际发送前按引用重读凭证
//! 并在最终判定内确认它仍适用于冻结地址，登记所用的非秘密观察版本。同用途凭证写入在判定前完成时，采用新读取；
//! 派发在前的 Attempt 照常收尾。最终判定同时核对服务状态（停用、撤权、删除之后不再发出）。上游 HTTP 不跟随跳转；
//! 重试只在连接从未建立时进行，是同一 ModelRequest 的新 Attempt，次数与总时限共用（[`RetryPolicy`]）。
//!
//! 上游凭证只在这里使用，不交给 UI 或 Gateway。记录（路径与查询串、头、事件名与数据、正文）另按
//! 上游凭证与本 Run token 脱敏。

use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::{Arc, Mutex};

use bytes::Bytes;
use durio_protocol::app::{
    AttemptState, AttemptUsage, ReportedUsage, RequestRecord, ResponseRecord, StreamEvent,
};
use futures_util::{FutureExt, StreamExt};
use http_body_util::combinators::BoxBody;
use http_body_util::{BodyExt, Full, Limited, StreamBody};
use hyper::body::{Frame, Incoming};
use hyper::header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue, LOCATION};
use hyper::{Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio::task::{JoinError, JoinHandle};

use crate::blob_store::{BlobRef, BlobStore};
use crate::model_service::{
    CREDENTIAL_PURPOSE_CHANGED, CredentialRef, ModelSources, ObservedCredential,
    PreparedCredential, Upstream,
};
use crate::redact::{REDACTED, Redactor};
use crate::shared::{constant_time_eq, now_millis, unpoisoned};
use crate::store::{AttemptEnd, AttemptIds, BeginError, CoreStore};

#[cfg(test)]
mod pump_probe;
#[cfg(test)]
pub(crate) use pump_probe::{PumpJoinObservation, PumpProbe};

/// 单个请求正文上限（票 11 默认值：单 Turn ≤ 100 MB 附件；这里只有文本请求）。
const MAX_REQUEST_BYTES: usize = 32 * 1024 * 1024;
/// 错误摘要的长度上限；完整错误体在响应记录里。
const ERROR_EXCERPT_CHARS: usize = 500;
/// 认证材料或连接控制头：记录时只保留名字，转发时不透传。
const CREDENTIAL_HEADERS: [&str; 5] = [
    "authorization",
    "proxy-authorization",
    "cookie",
    "x-api-key",
    "api-key",
];
const HOP_HEADERS: [&str; 10] = [
    "host",
    "connection",
    "keep-alive",
    "transfer-encoding",
    "te",
    "trailer",
    "upgrade",
    "content-length",
    "accept-encoding",
    "content-encoding",
];

pub struct RelayDeps {
    pub(crate) lifecycle: Arc<crate::lifecycle::Lifecycle>,
    pub(crate) execution_gate: Arc<crate::execution_gate::ExecutionGate>,
    pub store: Arc<Mutex<CoreStore>>,
    pub blobs: Arc<BlobStore>,
    /// 凭证按 Run 冻结的引用从这里读取（票 70）。
    pub sources: Arc<ModelSources>,
    pub events: mpsc::UnboundedSender<RelayEvent>,
    pub halt: Halt,
    /// 单路径重试策略（票 70）。
    pub retry: RetryPolicy,
}

/// 单路径重试策略（票 15 默认值、票 70）：只在连接从未建立、请求没有离开本机时重试；同一 ModelRequest 的全部
/// Attempt 共用次数与总时限（自第一次登记算起）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryPolicy {
    pub max_retries: u32,
    pub deadline: std::time::Duration,
    /// 第 1、2 次重试前的退避；更多次沿用最后一项。实际等待在 ±25% 内随机。
    pub backoff: [std::time::Duration; 2],
}

impl RetryPolicy {
    /// 已重试 `retries` 次、自第一次登记已过 `elapsed` 时，下一次重试前的等待；次数用完或等完已超出总时限时为 None。
    fn next_wait(&self, retries: u32, elapsed: std::time::Duration) -> Option<std::time::Duration> {
        if retries >= self.max_retries {
            return None;
        }
        let base = self.backoff[(retries as usize).min(self.backoff.len() - 1)];
        // ±25%：UUID v7 末字节是随机位，给出 [0.75, 1.25] 之间的系数。
        let factor = 0.75 + f64::from(uuid::Uuid::now_v7().as_bytes()[15]) / 510.0;
        let wait = base.mul_f64(factor);
        (elapsed + wait <= self.deadline).then_some(wait)
    }

    pub const DEFAULT: Self = Self {
        max_retries: 2,
        deadline: std::time::Duration::from_secs(20 * 60),
        backoff: [
            std::time::Duration::from_secs(1),
            std::time::Duration::from_secs(4),
        ],
    };
}

/// 检测到缺口时同步调用（Run, 缺口）：撤销宿主依赖该 Run 记录的新动作。先于缺口写入核心库与通知，
/// 调用时不持有端点表或核心库的锁。
pub type Halt = Box<dyn Fn(&str, &str) + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelayEvent {
    /// 该 Run 的模型调用记录有变化。
    Recorded { run_id: String },
    /// 该 Run 的 Trace 无法继续可靠记录；中继已关闭它的端点。
    TraceGap { run_id: String, detail: String },
}

pub struct Relay {
    port: u16,
    pub(crate) shared: Arc<Shared>,
    accept: Mutex<Option<JoinHandle<Vec<String>>>>,
    closing: tokio::sync::watch::Sender<bool>,
}

#[derive(Default)]
struct Tasks {
    forcing: bool,
    waiting: Vec<RelayTask>,
    problems: Vec<String>,
}

impl Tasks {
    fn reap(&mut self) {
        let problems = &mut self.problems;
        self.waiting.retain_mut(|task| {
            let Some(result) = task.completed() else {
                return true;
            };
            problems.extend(result.err().map(|error| task.problem(error)));
            false
        });
    }
}

struct RelayTask {
    label: &'static str,
    handle: JoinHandle<()>,
    #[cfg(test)]
    probe: Option<TaskProbe>,
}

#[cfg(test)]
enum TaskProbe {
    Pump(Arc<pump_probe::ProbeState>),
    Exchange(Arc<crate::test_support::ExitTaskState>),
}

impl RelayTask {
    fn completed(&mut self) -> Option<Result<(), String>> {
        if !self.handle.is_finished() {
            return None;
        }
        #[cfg(test)]
        if let Some(TaskProbe::Exchange(probe)) = &self.probe {
            return probe.wait_borrowed(&mut self.handle).now_or_never();
        }
        #[cfg(test)]
        let id = self.handle.id();
        let result = (&mut self.handle).now_or_never()?;
        #[cfg(test)]
        if let Some(TaskProbe::Pump(probe)) = &self.probe {
            probe.record_completion(probe.identity(id), &result);
        }
        Some(result.map_err(|error| error.to_string()))
    }

    async fn join(self) -> Result<(), String> {
        #[cfg(test)]
        if let Some(probe) = self.probe {
            return match probe {
                TaskProbe::Pump(probe) => probe
                    .wait_actual(self.handle)
                    .await
                    .map_err(|error| error.to_string()),
                TaskProbe::Exchange(probe) => probe.wait_actual(self.handle).await,
            };
        }
        self.handle.await.map_err(|error| error.to_string())
    }

    fn problem(&self, error: String) -> String {
        format!("{}任务没有完成：{error}", self.label)
    }
}

impl Tasks {
    async fn wait(self) -> Vec<String> {
        let Self {
            waiting,
            mut problems,
            ..
        } = self;
        for task in waiting {
            let label = task.label;
            problems.extend(
                task.join()
                    .await
                    .err()
                    .map(|error| format!("{label}任务没有完成：{error}")),
            );
        }
        problems
    }

    /// 强退只核对已结束的任务，未结束者仍由中继拥有，取消并保留未决。
    fn abandon(&mut self) -> Vec<String> {
        self.forcing = true;
        self.reap();
        let mut problems = self.problems.clone();
        for task in &self.waiting {
            task.handle.abort();
            problems.push(format!("{}任务退出前结果未确认，已请求取消", task.label));
        }
        problems
    }
}

/// 测试接缝的位置：最终发送判定之前（请求正文已读完）或之后（已决定发出、尚未交给上游）。
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendSeam {
    BeforeDecision,
    /// 第一次实际读取凭证之后，最终发送判定之前。
    AfterCredentialRead,
    AfterDecision,
    /// 一次重试的退避之后、它重读凭证与最终发送判定之前。
    BeforeRetry,
    /// 重试的实际凭证读取之后，最终发送判定之前。
    AfterRetryCredentialRead,
}

#[cfg(test)]
type SendHook = Box<dyn Fn(&str) + Send + Sync>;

pub(crate) struct Shared {
    /// 测试接缝：在 [`SendSeam`] 处以 Run 身份调用一次（不持有任何锁）。
    #[cfg(test)]
    send_seam: Mutex<Option<(SendSeam, SendHook)>>,
    /// 单个真实响应任务的记录后扣点与 Join 观察。
    #[cfg(test)]
    pump_probe: Mutex<Option<Arc<pump_probe::ProbeState>>>,
    #[cfg(test)]
    exchange_exit: Mutex<Option<Arc<crate::test_support::ExitTaskState>>>,
    deps: RelayDeps,
    /// 全局磁盘空间不足门禁（票 171），与 `CoreStore` 共用单源状态。
    storage_full: Arc<crate::storage_gate::StorageFullGate>,
    /// 仍开放的 Run：token 与它冻结的上游。
    grants: Mutex<HashMap<String, Grant>>,
    /// 端点或暂停冻结变化信号：唤醒因休眠／唤醒核对停驻的请求（票 175）。
    grants_changed: tokio::sync::watch::Sender<u64>,
    /// 中继代替上游答复 Provider 的最近一次原因（票 81）：Provider 报告模型阶段失败时 Run 状态用它，不拆答复原文。
    /// 留存上界（票 84，已接受的取舍）：没有走到 `Finished` 就结束、且最后一次模型调用由中继自己答复的 Run，
    /// 每个留一条短原因，不另行清理，进程退出时释放。
    replies: Mutex<HashMap<String, String>>,
    client: reqwest::Client,
    pumps: Mutex<Tasks>,
    exchanges: Mutex<Tasks>,
}

/// 一个开放的 Run：token、受理时冻结的上游（票 70）与派发代次屏障状态（票 172）。
pub(crate) struct Grant {
    token: String,
    upstream: Upstream,
    dispatch_epoch: u64,
    /// 已受理暂停正在收束当前代次：立刻禁止重试发送，但允许竞态在途的当前代次首发请求自然完成，避免 HTTP 误杀原 Run。
    pausing_epoch: Option<u64>,
    /// 已确认到达安全边界的冻结代次：拒绝该代次或旧代次的任何新发送与重试。
    frozen_epoch: Option<u64>,
}

type Body = BoxBody<Bytes, std::io::Error>;

/// 请求为何没有发往上游。
#[derive(Debug)]
enum Unsent {
    /// 最终发送判定时端点已关闭（Run 已停止或已结束）：不是记录缺口。
    Closed,
    /// 最终发送判定时派发代次已冻结或过期（暂停边界后或旧代次重试，票 172）：不是记录缺口。
    EpochFrozen(&'static str),
    /// 最终发送判定时处于休眠或唤醒核对窗（内部可取消等待，绝不向 Provider 返回 403/503 误杀在途 Run；票 175）。
    PowerGated,
    /// 最终发送判定时服务已停用、撤权或删除（票 70）：不是记录缺口。
    Refused(&'static str),
    /// 冻结的凭证引用读不到当前有效材料。
    Credential(String),
    /// 磁盘空间不足（预检拦截或写盘 `ENOSPC`/`SQLITE_FULL`）：触发全局门禁并按 Trace 缺口处理（票 171）。
    DiskFull(String),
    /// 必要记录失败：按 Trace 缺口处理。
    Unrecorded(String),
}

impl Relay {
    pub async fn start(deps: RelayDeps) -> std::io::Result<Self> {
        let storage_full = CoreStore::lock(&deps.store)
            .map_err(std::io::Error::other)?
            .storage_full();
        let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
        let port = listener.local_addr()?.port();
        let shared = Arc::new(Shared {
            #[cfg(test)]
            send_seam: Mutex::new(None),
            #[cfg(test)]
            pump_probe: Mutex::new(None),
            #[cfg(test)]
            exchange_exit: Mutex::new(None),
            deps,
            storage_full,
            grants: Mutex::new(HashMap::new()),
            grants_changed: tokio::sync::watch::channel(0).0,
            replies: Mutex::default(),
            client: upstream_client(),
            pumps: Mutex::default(),
            exchanges: Mutex::default(),
        });
        let (closing, closed) = tokio::sync::watch::channel(false);
        let accept = tokio::spawn(accept_loop(listener, Arc::downgrade(&shared), closed));
        Ok(Self {
            port,
            shared,
            accept: Mutex::new(Some(accept)),
            closing,
        })
    }

    /// Provider 使用的 base URL；不含 token。
    pub fn endpoint(&self, run_id: &str) -> String {
        format!("http://127.0.0.1:{}/runs/{run_id}/v1", self.port)
    }

    /// 为 Run 开放端点并返回其 token；之后这个 Run 的请求都发往 `upstream`。
    pub fn open_run(&self, run_id: &str, upstream: Upstream) -> String {
        let token = crate::gateway::mint_token();
        self.shared.grants().insert(
            run_id.to_owned(),
            Grant {
                token: token.clone(),
                upstream,
                dispatch_epoch: 1,
                pausing_epoch: None,
                frozen_epoch: None,
            },
        );
        token
    }

    /// 暂停受理时冻结当前 `dispatch_epoch` 的重试发送（不以 HTTP 错误打断竞态在途的当前代次首发请求；票 172）。
    pub fn freeze_pause_retries(&self, run_id: &str, epoch: u64) {
        if let Some(grant) = self.shared.grants().get_mut(run_id)
            && grant.dispatch_epoch == epoch
        {
            grant.pausing_epoch = Some(epoch);
        }
        self.wake_parked();
    }

    /// 暂停已到达安全边界后彻底冻结 `epoch`：任何该代次或旧代次的新模型发送与重试均被拦截（票 172）。
    pub fn freeze_at_boundary(&self, run_id: &str, epoch: u64) {
        if let Some(grant) = self.shared.grants().get_mut(run_id)
            && grant.dispatch_epoch == epoch
        {
            grant.pausing_epoch = Some(epoch);
            grant.frozen_epoch = Some(epoch);
        }
        self.wake_parked();
    }

    /// 恢复生效后推进 `dispatch_epoch` 并解冻新代次的发送资格（票 172）。
    pub fn advance_epoch(&self, run_id: &str, next_epoch: u64) {
        if let Some(grant) = self.shared.grants().get_mut(run_id)
            && next_epoch > grant.dispatch_epoch
        {
            grant.dispatch_epoch = next_epoch;
            grant.pausing_epoch = None;
            grant.frozen_epoch = None;
        }
        self.wake_parked();
    }

    /// 关闭 Run 的端点；之后的请求一律拒绝，不发往上游。
    pub fn close_run(&self, run_id: &str) {
        self.shared.grants().remove(run_id);
        self.wake_parked();
    }

    /// 唤醒正在休眠／核对窗内等待的在途模型请求重新核验端点与授权（票 175）。
    pub fn wake_parked(&self) {
        self.shared
            .grants_changed
            .send_modify(|n| *n = n.wrapping_add(1));
    }

    /// 该 Run 最近一次模型调用若由中继自己答复（没有转发上游的答复），取出它的原因与状态码。
    pub(crate) fn take_reply(&self, run_id: &str) -> Option<String> {
        unpoisoned(&self.shared.replies).remove(run_id)
    }

    /// 将已登记的响应任务移交给宿主的收束任务，释放登记锁后再等实际结果。
    pub(crate) async fn wait_pumps(&self) -> Vec<String> {
        let tasks = std::mem::take(&mut *unpoisoned(&self.shared.pumps));
        tasks.wait().await
    }

    /// 先关闭所有派生者，实际连接任务已结束后才移交交换任务；交换结束后不再派生响应任务。
    pub(crate) async fn close(&self, force: bool) -> Vec<String> {
        self.shared.grants().clear();
        self.wake_parked();
        self.closing.send_replace(true);
        let accept = unpoisoned(&self.accept).take();
        let mut problems = Vec::new();
        if let Some(accept) = accept {
            problems.extend(
                accept
                    .await
                    .unwrap_or_else(|error| vec![format!("中继连接受理任务没有完成：{error}")]),
            );
        }
        if force {
            problems.extend(self.abandon_pending());
        } else {
            let exchanges = std::mem::take(&mut *unpoisoned(&self.shared.exchanges));
            problems.extend(exchanges.wait().await);
            problems.extend(self.wait_pumps().await);
        }
        problems
    }

    pub(crate) fn abandon_pending(&self) -> Vec<String> {
        let mut problems = unpoisoned(&self.shared.exchanges).abandon();
        problems.extend(unpoisoned(&self.shared.pumps).abandon());
        problems
    }

    #[cfg(test)]
    pub(crate) fn hold_next_exchange_after_response_for_test(
        &self,
    ) -> crate::test_support::ExitTaskProbe {
        let state = Arc::new(crate::test_support::ExitTaskState::default());
        let probe = state.arm();
        *unpoisoned(&self.shared.exchange_exit) = Some(state);
        probe
    }

    /// 测试接缝：在 `seam` 处调用一次 `hook`（之后清除）。
    #[cfg(test)]
    pub fn set_send_seam(&self, seam: SendSeam, hook: SendHook) {
        *unpoisoned(&self.shared.send_seam) = Some((seam, hook));
    }

    /// 测试接缝：Run 仍开放时的 token，让测试以该 Run 的 Provider 身份发请求。
    #[cfg(test)]
    pub fn token_for_test(&self, run_id: &str) -> Option<String> {
        self.shared.grants().get(run_id).map(|g| g.token.clone())
    }
}

/// 转发上游用的客户端：按系统信任库校验上游证书。测试构建另外信任测试 CA（假上游的 https 监听）。
/// 客户端自己不重试（票 70：重试只由中继按 [`RetryPolicy`] 做，每次都是记下的 Attempt）；连接阶段至多等 10 秒
/// （票 15 默认值），超时仍属连接从未建立。
fn upstream_client() -> reqwest::Client {
    let builder = reqwest::Client::builder()
        .retry(reqwest::retry::never())
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(std::time::Duration::from_secs(10));
    #[cfg(test)]
    let builder = builder.tls_certs_merge([reqwest::Certificate::from_pem(
        crate::test_support::test_tls().ca_pem.as_bytes(),
    )
    .expect("测试 CA 是合法 PEM")]);
    builder.build().expect("上游客户端配置固定，可构建")
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.closing.send_replace(true);
        if let Some(accept) = unpoisoned(&self.accept).take() {
            accept.abort();
        }
    }
}

/// 接受连接。只持有弱引用：中继随宿主释放时，核心库等依赖随之释放，不等这个任务被取消。
async fn accept_loop(
    listener: TcpListener,
    shared: std::sync::Weak<Shared>,
    mut closing: tokio::sync::watch::Receiver<bool>,
) -> Vec<String> {
    let mut connections = tokio::task::JoinSet::new();
    let mut problems = Vec::new();
    loop {
        let accepted = tokio::select! {
            biased;
            _ = closing.wait_for(|closed| *closed) => break,
            accepted = listener.accept() => accepted,
            Some(result) = connections.join_next() => {
                collect_connection(result, &mut problems);
                continue;
            }
        };
        let Ok((stream, _)) = accepted else {
            problems.push("中继监听连接失败，已停止受理".into());
            break;
        };
        let Some(shared) = shared.upgrade() else {
            break;
        };
        connections.spawn(async move {
            let service = hyper::service::service_fn(move |req| {
                let shared = shared.clone();
                async move { Ok::<_, Infallible>(shared.handle(req).await) }
            });
            let _ = hyper::server::conn::http1::Builder::new()
                .serve_connection(TokioIo::new(stream), service)
                .await;
        });
    }
    drop(listener);
    connections.abort_all();
    while let Some(result) = connections.join_next().await {
        collect_connection(result, &mut problems);
    }
    problems
}

fn collect_connection(result: Result<(), JoinError>, problems: &mut Vec<String>) {
    if let Err(error) = result
        && !error.is_cancelled()
    {
        problems.push(format!("中继连接任务没有完成：{error}"));
    }
}

fn unrecorded_begin(store: &CoreStore, error: BeginError) -> Unsent {
    match error {
        BeginError::UnrecordedToolResult(call_id) => Unsent::Unrecorded(format!(
            "请求携带的工具结果 {call_id} 没有已记录的 ToolCall 结果"
        )),
        BeginError::Store(error) => {
            let kind = store.observe_sqlite_error(&error, "模型调用登记失败");
            let msg = format!("模型调用登记失败：{error}");
            if kind == crate::storage_gate::StorageErrorKind::DiskFull {
                Unsent::DiskFull(msg)
            } else {
                Unsent::Unrecorded(msg)
            }
        }
    }
}

struct AdmittedRequest {
    token: String,
    upstream: Upstream,
    admission: crate::lifecycle::Admission,
    disconnect_epoch: u64,
}

enum RetryStop {
    PowerGated,
    Stop,
}

impl Shared {
    pub(crate) fn grants(&self) -> std::sync::MutexGuard<'_, HashMap<String, Grant>> {
        unpoisoned(&self.grants)
    }

    /// 只含宿主已知上游凭证的脱敏器：用于流向 Gateway 的内容（Gateway 本就持有本 Run token）。
    fn redactor(&self) -> Redactor {
        self.deps.sources.known_secrets().redactor()
    }

    async fn handle(self: Arc<Self>, req: Request<Incoming>) -> Response<Body> {
        let Some((run_id, path)) = route(req.uri()) else {
            return error_response(StatusCode::NOT_FOUND, "durio relay: 未知端点");
        };
        let (token, upstream) = match self.authorize(&run_id, req.headers()) {
            Ok(granted) => granted,
            Err(reason) => {
                let run_id = self.redactor().redact(&run_id);
                eprintln!("[durio] relay 拒绝 Run {run_id} 的请求：{reason}");
                return error_response(StatusCode::UNAUTHORIZED, "durio relay: Run token 无效");
            }
        };
        let url = match upstream.endpoint.target(&path) {
            Ok(url) => url,
            Err(reason) => {
                return self.reply(
                    &run_id,
                    StatusCode::BAD_REQUEST,
                    &format!("durio relay: 请求路径无效：{reason}"),
                );
            }
        };
        // 原请求在第一次异步读取前取得身份与当前断联代次；失联代次变更后旧代次缓冲请求一律拒发（票 175）。
        let admission = match self.deps.lifecycle.enter() {
            Ok(admission) => admission,
            Err(_) => return self.unsent(&run_id, Unsent::Refused("应用正在退出")),
        };
        let disconnect_epoch = self.deps.execution_gate.snapshot().disconnect_epoch;
        let (parts, body) = req.into_parts();
        let body = match Limited::new(body, MAX_REQUEST_BYTES).collect().await {
            Ok(collected) => collected.to_bytes(),
            Err(e) => {
                return self.reply(
                    &run_id,
                    StatusCode::BAD_REQUEST,
                    &format!("durio relay: 读取请求失败：{e}"),
                );
            }
        };
        let permit = AdmittedRequest {
            token,
            upstream,
            admission,
            disconnect_epoch,
        };
        let outgoing = Outgoing {
            method: parts.method,
            headers: parts.headers,
            path,
            url,
            body,
        };
        self.dispatch(run_id, permit, outgoing).await
    }

    async fn dispatch(
        self: Arc<Self>,
        run_id: String,
        permit: AdmittedRequest,
        outgoing: Outgoing,
    ) -> Response<Body> {
        #[cfg(test)]
        self.seam(SendSeam::BeforeDecision, &run_id);
        let (model_request_id, epoch, attempt) = loop {
            if self.deps.execution_gate.snapshot().is_power_gated()
                && let Err(unsent) = self
                    .wait_for_power_gate(&run_id, &permit.admission, permit.disconnect_epoch)
                    .await
            {
                return self.unsent(&run_id, unsent);
            }
            match self.first_attempt(&run_id, &permit, &outgoing) {
                Ok(admitted) => break admitted,
                Err(Unsent::PowerGated) => {
                    if let Err(unsent) = self
                        .wait_for_power_gate(&run_id, &permit.admission, permit.disconnect_epoch)
                        .await
                    {
                        return self.unsent(&run_id, unsent);
                    }
                }
                Err(unsent) => return self.unsent(&run_id, unsent),
            }
        };
        #[cfg(test)]
        self.seam(SendSeam::AfterDecision, &run_id);
        let call = Call {
            admission: permit.admission,
            run_id,
            token: permit.token,
            model_request_id,
            epoch,
            disconnect_epoch: permit.disconnect_epoch,
            upstream: permit.upstream,
            started: std::time::Instant::now(),
            #[cfg(test)]
            exit_probe: unpoisoned(&self.exchange_exit).take(),
        };
        self.start_exchange(call, attempt, outgoing).await
    }

    /// 休眠或唤醒核对期间可取消地停驻请求，绝不返回 403/503 误杀在途健康 Run；
    /// 等待期间若 Run 被停止／关闭／冻结、进入失联观测态或应用退出则立刻返回对应 `Unsent`。
    async fn wait_for_power_gate(
        &self,
        run_id: &str,
        admission: &crate::lifecycle::Admission,
        entry_disconnect_epoch: u64,
    ) -> Result<(), Unsent> {
        let mut gate_rx = self.deps.execution_gate.subscribe();
        let mut grants_rx = self.grants_changed.subscribe();
        loop {
            if admission.decide(|| ()).is_err() {
                return Err(Unsent::Refused("应用正在退出"));
            }
            {
                let open = self.grants();
                let Some(grant) = open.get(run_id) else {
                    return Err(Unsent::Closed);
                };
                if grant.frozen_epoch.is_some() {
                    return Err(Unsent::EpochFrozen(
                        "Run 已在安全边界暂停，冻结代次拒绝新模型请求",
                    ));
                }
            }
            let snap = gate_rx.borrow_and_update().clone();
            if entry_disconnect_epoch != snap.disconnect_epoch || snap.is_observing_disconnected() {
                return Err(Unsent::EpochFrozen(
                    "连接处于或经历失联观测态，旧代次模型请求被拒绝",
                ));
            }
            if !snap.is_power_gated() {
                return Ok(());
            }
            let _ = grants_rx.borrow_and_update();
            tokio::select! {
                _ = admission.invalidated() => return Err(Unsent::Refused("应用正在退出")),
                changed = gate_rx.changed() => {
                    if changed.is_err() {
                        return Err(Unsent::Closed);
                    }
                }
                changed = grants_rx.changed() => {
                    if changed.is_err() {
                        return Err(Unsent::Closed);
                    }
                }
            }
        }
    }

    fn first_attempt(
        &self,
        run_id: &str,
        permit: &AdmittedRequest,
        outgoing: &Outgoing,
    ) -> Result<(String, u64, Attempt), Unsent> {
        let prepared = self.credential(&permit.upstream)?;
        #[cfg(test)]
        self.seam(SendSeam::AfterCredentialRead, run_id);
        prepared
            .with_current(|credential| {
                let (redactor, provider) = self.redactors(&permit.token);
                let record = outgoing.record(&redactor);
                let (ids, epoch) = self.begin(permit, run_id, &record, &credential)?;
                let attempt = Attempt {
                    run_id: run_id.to_owned(),
                    id: ids.attempt_id,
                    redactor,
                    outgoing: provider,
                    credential,
                };
                Ok((ids.model_request_id, epoch, attempt))
            })
            .map_err(Unsent::Credential)?
    }

    async fn start_exchange(
        self: Arc<Self>,
        call: Call,
        attempt: Attempt,
        outgoing: Outgoing,
    ) -> Response<Body> {
        // 已判定发出：与上游的交换和记录放在独立任务里。Provider 中途断开（例如停止后中止）时这里的 future 随连接
        // 被丢弃，已发出的请求仍记下它的真实结果（票 59）。
        #[cfg(test)]
        let probe = call.exit_probe.clone();
        let (answer, waiting) = tokio::sync::oneshot::channel();
        let run_id = call.run_id.clone();
        let shared = self.clone();
        {
            let mut exchanges = unpoisoned(&self.exchanges);
            exchanges.reap();
            let exchange = tokio::spawn(async move {
                let response = shared.exchange(call, attempt, outgoing).await;
                let _ = answer.send(response);
            });
            #[cfg(test)]
            if let Some(probe) = &probe {
                probe.register(&exchange);
            }
            exchanges.waiting.push(RelayTask {
                label: "中继上游交换",
                handle: exchange,
                #[cfg(test)]
                probe: probe.map(TaskProbe::Exchange),
            });
        }
        waiting.await.unwrap_or_else(|_| {
            self.reply(
                &run_id,
                StatusCode::BAD_GATEWAY,
                "durio relay: 转发任务异常结束",
            )
        })
    }

    /// 按 Run 冻结的引用读取此刻的凭证；读不到或用途不匹配时拒发。
    fn credential<'a>(&'a self, upstream: &'a Upstream) -> Result<PreparedCredential<'a>, Unsent> {
        self.deps
            .sources
            .prepare_credential(upstream)
            .map_err(Unsent::Credential)
    }

    fn redactors(&self, token: &str) -> (Redactor, Redactor) {
        let outgoing = self.redactor();
        (outgoing.with(token), outgoing)
    }

    /// 没有发出的请求给 Provider 的答复；记录失败按 Trace 缺口处理。
    fn unsent(&self, run_id: &str, unsent: Unsent) -> Response<Body> {
        match unsent {
            Unsent::Closed => self.reply(
                run_id,
                StatusCode::CONFLICT,
                "durio relay: Run 已停止或已结束，请求未发送",
            ),
            Unsent::EpochFrozen(reason) => self.reply(
                run_id,
                StatusCode::CONFLICT,
                &format!("durio relay: {reason}，请求未发送"),
            ),
            Unsent::PowerGated => self.reply(
                run_id,
                StatusCode::CONFLICT,
                "durio relay: 系统休眠或唤醒核对中，请求未发送",
            ),
            Unsent::Refused(reason) => self.reply(
                run_id,
                StatusCode::FORBIDDEN,
                &format!("durio relay: {reason}，请求未发送"),
            ),
            Unsent::Credential(reason) => self.reply(
                run_id,
                StatusCode::SERVICE_UNAVAILABLE,
                &format!("durio relay: 凭证不可用，请求未发送：{reason}"),
            ),
            Unsent::DiskFull(detail) => {
                self.trace_gap(run_id, detail);
                self.reply(
                    run_id,
                    StatusCode::SERVICE_UNAVAILABLE,
                    "durio relay: 磁盘空间不足，请求未发送",
                )
            }
            Unsent::Unrecorded(detail) => {
                self.trace_gap(run_id, detail);
                self.reply(
                    run_id,
                    StatusCode::SERVICE_UNAVAILABLE,
                    "durio relay: Trace 记录失败，请求未发送",
                )
            }
        }
    }

    /// 一次逻辑调用与上游的全部交换（票 70）：连接从未建立时按策略退避后重试，每次重试都重读凭证、经同一最终发送
    /// 判定登记为同一 ModelRequest 的下一个 Attempt；次数与总时限共用，不因重试重置。重试没能发出时，Provider 得到
    /// 最后一次实际发送的结果。
    async fn exchange(
        self: Arc<Self>,
        call: Call,
        mut attempt: Attempt,
        outgoing: Outgoing,
    ) -> Response<Body> {
        let mut retries = 0;
        let response = 'attempts: loop {
            let (response, connected) = self.clone().forward(attempt, &outgoing).await;
            let Some(wait) = (!connected)
                .then(|| self.deps.retry.next_wait(retries, call.started.elapsed()))
                .flatten()
            else {
                break 'attempts response;
            };
            tokio::time::sleep(wait).await;
            #[cfg(test)]
            self.seam(SendSeam::BeforeRetry, &call.run_id);
            loop {
                if self.deps.execution_gate.snapshot().is_power_gated()
                    && self
                        .wait_for_power_gate(&call.run_id, &call.admission, call.disconnect_epoch)
                        .await
                        .is_err()
                {
                    break 'attempts response;
                }
                match self.retry(&call, &outgoing) {
                    Ok(next) => {
                        attempt = next;
                        break;
                    }
                    Err(RetryStop::PowerGated) => {
                        if self
                            .wait_for_power_gate(
                                &call.run_id,
                                &call.admission,
                                call.disconnect_epoch,
                            )
                            .await
                            .is_err()
                        {
                            break 'attempts response;
                        }
                    }
                    Err(RetryStop::Stop) => break 'attempts response,
                }
            }
            retries += 1;
        };
        #[cfg(test)]
        if let Some(probe) = call.exit_probe {
            probe.before_return().await;
        }
        response
    }

    /// 同一 ModelRequest 的下一个 Attempt：重读凭证，再经最终发送判定登记。不能发出时返回中止或休眠门控。
    fn retry(&self, call: &Call, request: &Outgoing) -> Result<Attempt, RetryStop> {
        let run_id = &call.run_id;
        let prepared = self
            .credential(&call.upstream)
            .map_err(|_| RetryStop::Stop)?;
        #[cfg(test)]
        self.seam(SendSeam::AfterRetryCredentialRead, run_id);
        let decided = prepared
            .with_current(|credential| {
                self.storage_full
                    .preflight_app_data()
                    .map_err(Unsent::DiskFull)?;
                let (redactor, outgoing) = self.redactors(&call.token);
                let record = request.record(&redactor);
                let blob = self.record_request(&record)?;
                let (ids, _) = self.decide(
                    &call.admission,
                    run_id,
                    &call.upstream,
                    &credential,
                    Some(call.epoch),
                    call.disconnect_epoch,
                    |store| store.retry_attempt(&call.model_request_id, &record.path, &blob),
                )?;
                Ok(Attempt {
                    run_id: run_id.clone(),
                    id: ids.attempt_id,
                    redactor,
                    outgoing,
                    credential,
                })
            })
            .map_err(|_| RetryStop::Stop)?;
        match decided {
            Ok(attempt) => Ok(attempt),
            Err(Unsent::PowerGated) => Err(RetryStop::PowerGated),
            Err(unsent) => {
                let _ = self.unsent(run_id, unsent);
                Err(RetryStop::Stop)
            }
        }
    }

    #[cfg(test)]
    fn seam(&self, at: SendSeam, run_id: &str) {
        let mut seam = unpoisoned(&self.send_seam);
        if seam.as_ref().is_some_and(|(s, _)| *s == at) {
            let (_, hook) = seam.take().expect("刚核对过");
            drop(seam);
            hook(run_id);
        }
    }

    fn authorize(
        &self,
        run_id: &str,
        headers: &HeaderMap,
    ) -> Result<(String, Upstream), &'static str> {
        let grants = self.grants();
        let grant = grants.get(run_id).ok_or("未知或已结束的 Run")?;
        let token = &grant.token;
        let presented = headers
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .ok_or("缺少 Bearer token")?;
        if constant_time_eq(presented.as_bytes(), token.as_bytes()) {
            Ok((token.clone(), grant.upstream.clone()))
        } else {
            Err("token 与该 Run 不符")
        }
    }

    /// 先存请求记录，再经最终发送判定登记 ModelRequest 与它的第一个 Attempt。失败、端点已关闭或服务不再启用时
    /// 不得发往上游。
    fn begin(
        &self,
        permit: &AdmittedRequest,
        run_id: &str,
        record: &RequestRecord,
        credential: &ObservedCredential,
    ) -> Result<(AttemptIds, u64), Unsent> {
        self.storage_full
            .preflight_app_data()
            .map_err(Unsent::DiskFull)?;
        let blob = self.record_request(record)?;
        let carried: Vec<String> = tool_results(&record.body)
            .into_iter()
            .map(|(call_id, _)| call_id)
            .collect();
        self.decide(
            &permit.admission,
            run_id,
            &permit.upstream,
            credential,
            None,
            permit.disconnect_epoch,
            |store| store.begin_attempt(run_id, &record.method, &record.path, &blob, &carried),
        )
    }

    fn record_request(&self, record: &RequestRecord) -> Result<BlobRef, Unsent> {
        let json = serde_json::to_vec(record).expect("请求记录可序列化");
        self.deps.blobs.put(&json, "application/json").map_err(|e| {
            let kind = self.storage_full.observe_io_error(
                &e,
                self.storage_full.app_data_root(),
                durio_protocol::app::StorageVolumeRole::AppData,
                "请求记录保存失败",
            );
            let msg = format!("请求记录保存失败：{e}");
            if kind == crate::storage_gate::StorageErrorKind::DiskFull {
                Unsent::DiskFull(msg)
            } else {
                Unsent::Unrecorded(msg)
            }
        })
    }

    fn check_grant_and_gate(
        &self,
        grant: &Grant,
        retry_epoch: Option<u64>,
        entry_disconnect_epoch: u64,
    ) -> Result<u64, Unsent> {
        if let Some(expected_epoch) = retry_epoch {
            if grant.dispatch_epoch != expected_epoch
                || grant.pausing_epoch.is_some()
                || grant.frozen_epoch.is_some()
            {
                return Err(Unsent::EpochFrozen("Run 派发代次已冻结或变更，禁止重试"));
            }
        } else if grant.frozen_epoch.is_some() {
            return Err(Unsent::EpochFrozen(
                "Run 已在安全边界暂停，冻结代次拒绝新模型请求",
            ));
        }
        let snap = self.deps.execution_gate.snapshot();
        if entry_disconnect_epoch != snap.disconnect_epoch || snap.is_observing_disconnected() {
            return Err(Unsent::EpochFrozen(
                "连接处于或经历失联观测态，旧代次模型请求被拒绝",
            ));
        }
        if snap.is_power_gated() {
            return Err(Unsent::PowerGated);
        }
        Ok(grant.dispatch_epoch)
    }

    /// 最终发送判定：在端点表的锁内核对端点仍开放，在同一把核心库锁内核对服务的使用状态、登记 Attempt 并标记为发送
    /// 中。停止（关端点）与停用、撤权或删除（记入核心库）先生效的，这次不发送；之后才生效的，这次已判定发出，照常
    /// 收尾并如实记录（票 59、票 70）。首次发送与重试共用这一判定。
    #[allow(clippy::too_many_arguments)]
    fn decide(
        &self,
        admission: &crate::lifecycle::Admission,
        run_id: &str,
        upstream: &Upstream,
        credential: &ObservedCredential,
        retry_epoch: Option<u64>,
        entry_disconnect_epoch: u64,
        register: impl FnOnce(&mut CoreStore) -> Result<AttemptIds, BeginError>,
    ) -> Result<(AttemptIds, u64), Unsent> {
        admission
            .decide(|| {
                let open = self.grants();
                let Some(grant) = open.get(run_id) else {
                    return Err(Unsent::Closed);
                };
                let epoch =
                    self.check_grant_and_gate(grant, retry_epoch, entry_disconnect_epoch)?;
                self.storage_full
                    .preflight_app_data()
                    .map_err(Unsent::DiskFull)?;
                let mut store = self.store().map_err(Unsent::Unrecorded)?;
                usable(&store, upstream, credential)?;
                let ids = register(&mut store).map_err(|err| unrecorded_begin(&store, err))?;
                store
                    .mark_attempt_sent(&ids.attempt_id, &credential.version)
                    .map_err(|e| {
                        let kind = store.observe_sqlite_error(&e, "模型调用发送状态写入失败");
                        let msg = format!("模型调用发送状态写入失败：{e}");
                        if kind == crate::storage_gate::StorageErrorKind::DiskFull {
                            Unsent::DiskFull(msg)
                        } else {
                            Unsent::Unrecorded(msg)
                        }
                    })?;
                drop((store, open));
                self.notify(RelayEvent::Recorded {
                    run_id: run_id.to_owned(),
                });
                Ok((ids, epoch))
            })
            .map_err(|_| Unsent::Refused("应用正在退出"))?
    }

    /// 一次实际发送。返回给 Provider 的答复，以及连接是否建立过（没有建立时请求没有离开本机，可以重试）。
    async fn forward(
        self: Arc<Self>,
        attempt: Attempt,
        outgoing: &Outgoing,
    ) -> (Response<Body>, bool) {
        let mut request = self
            .client
            .post(outgoing.url.clone())
            .bearer_auth(attempt.credential.secret());
        for (name, value) in &outgoing.headers {
            if !is_credential(name.as_str()) && !HOP_HEADERS.contains(&name.as_str()) {
                request = request.header(name, value);
            }
        }
        match request.body(outgoing.body.clone()).send().await {
            Ok(upstream) => (self.stream_back(attempt, upstream), true),
            Err(e) => {
                let record = ResponseRecord {
                    status: None,
                    headers: Vec::new(),
                    events: Vec::new(),
                    body: None,
                    transport_error: Some(attempt.redactor.redact(&with_causes(&e))),
                };
                self.finish(&attempt, record, false);
                let response = self.reply(
                    &attempt.run_id,
                    StatusCode::BAD_GATEWAY,
                    "durio relay: 无法连接上游",
                );
                (response, !e.is_connect())
            }
        }
    }

    /// 把上游响应流给 Provider，同时在后台记录；记录在流结束后落盘。
    fn stream_back(
        self: Arc<Self>,
        attempt: Attempt,
        upstream: reqwest::Response,
    ) -> Response<Body> {
        let status = upstream.status();
        let mut builder = Response::builder().status(status.as_u16());
        for (name, value) in upstream.headers() {
            if status.is_redirection() && name == LOCATION {
                continue;
            }
            // 头名不能放替换标记（方括号不是合法 token）：名字含上游凭证的头不转发。
            let name_carries_secret = attempt.outgoing.redact(name.as_str()) != name.as_str();
            if !HOP_HEADERS.contains(&name.as_str()) && !name_carries_secret {
                let value =
                    HeaderValue::from_bytes(&attempt.outgoing.redact_bytes(value.as_bytes()))
                        .expect("替换标记是可见 ASCII，头值仍合法");
                builder = builder.header(name, value);
            }
        }
        let (tx, rx) = mpsc::channel::<Result<Frame<Bytes>, std::io::Error>>(64);
        let mut pumps = unpoisoned(&self.pumps);
        if pumps.forcing {
            return self.reply(
                &attempt.run_id,
                StatusCode::SERVICE_UNAVAILABLE,
                "宿主正在强退，响应尚未确认",
            );
        }
        pumps.reap();
        unpoisoned(&self.replies).remove(&attempt.run_id);
        #[cfg(test)]
        let probe = self.next_pump_probe(&attempt);
        pumps.waiting.push(RelayTask {
            label: "中继响应",
            handle: tokio::spawn(self.clone().pump(attempt, upstream, tx)),
            #[cfg(test)]
            probe: probe.map(TaskProbe::Pump),
        });
        drop(pumps);
        let frames = futures_util::stream::unfold(rx, |mut rx| async move {
            rx.recv().await.map(|item| (item, rx))
        });
        builder
            .body(BoxBody::new(StreamBody::new(frames)))
            .expect("响应头来自上游，合法")
    }

    async fn pump(
        self: Arc<Self>,
        attempt: Attempt,
        upstream: reqwest::Response,
        tx: mpsc::Sender<Result<Frame<Bytes>, std::io::Error>>,
    ) {
        let headers = recorded_headers(upstream.headers(), &attempt.redactor);
        let status = upstream.status().as_u16();
        let sse = upstream
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            // 媒体类型大小写不敏感（RFC 9110），可带参数。
            .and_then(|v| v.split(';').next())
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("text/event-stream"));
        let mut recorder = Recorder::new(sse, attempt.redactor.clone());
        let mut outgoing = attempt.outgoing.stream();
        // Provider 收到的字节＝记录收到的字节：上游凭证已替换。Provider 已断开时继续读完上游，记录不因此缺失。
        let relay = async |bytes: Vec<u8>, recorder: &mut Recorder| {
            if !bytes.is_empty() {
                recorder.push(&bytes, now_millis());
                let _ = tx.send(Ok(Frame::data(Bytes::from(bytes)))).await;
            }
        };
        let mut chunks = upstream.bytes_stream();
        let mut transport_error = None;
        while let Some(chunk) = chunks.next().await {
            match chunk {
                Ok(bytes) => relay(outgoing.push(&bytes), &mut recorder).await,
                Err(e) => {
                    transport_error = Some(attempt.redactor.redact(&with_causes(&e)));
                    break;
                }
            }
        }
        relay(outgoing.finish(), &mut recorder).await;
        if let Some(detail) = &transport_error {
            let _ = tx.send(Err(std::io::Error::other(detail.clone()))).await;
        }
        drop(tx);
        let record = recorder.finish(status, headers, transport_error);
        self.finish(&attempt, record, sse);
        #[cfg(test)]
        self.after_pump_record_for_test(&attempt).await;
    }

    /// 先存响应记录，再写 Attempt 的结束事实。任一步失败（包括两步同时失败）都结构化分类、触发满盘门禁并记为 Trace 缺口。
    fn finish(&self, attempt: &Attempt, record: ResponseRecord, sse: bool) {
        let (state, usage, error) = classify(&record, sse, &attempt.redactor);
        let json = serde_json::to_vec(&record).expect("响应记录可序列化");
        let saved = self.deps.blobs.put(&json, "application/json");
        if let Err(ref err) = saved {
            self.storage_full.observe_io_error(
                err,
                self.storage_full.app_data_root(),
                durio_protocol::app::StorageVolumeRole::AppData,
                "中继响应记录保存失败",
            );
        }
        let proposed = proposed_calls(&record);
        let end = AttemptEnd {
            state,
            http_status: record.status,
            usage: &usage,
            error: error.as_deref(),
            response: saved.as_ref().ok(),
            proposed_calls: &proposed,
        };
        let written = match self.store() {
            Ok(mut store) => store.finish_attempt(&attempt.id, &end).map_err(|e| {
                store.observe_sqlite_error(&e, "模型调用结束记录写入失败");
                format!("模型调用结束记录写入失败：{e}")
            }),
            Err(lock_err) => Err(lock_err),
        };
        self.notify(RelayEvent::Recorded {
            run_id: attempt.run_id.clone(),
        });
        let failure = match (saved, written) {
            (Err(blob_err), Err(db_err)) => {
                Some(format!("响应记录保存失败：{blob_err}；同时{db_err}"))
            }
            (Err(e), Ok(())) => Some(format!("响应记录保存失败：{e}")),
            (Ok(_), Err(detail)) => Some(detail),
            (Ok(_), Ok(())) => None,
        };
        if let Some(detail) = failure {
            self.trace_gap(&attempt.run_id, detail);
        }
    }

    /// 先停止宿主依赖该 Run 记录的新动作，再关闭端点、尽量记下缺口，最后通知宿主完成其余停止。
    fn trace_gap(&self, run_id: &str, detail: String) {
        (self.deps.halt)(run_id, &detail);
        self.grants().remove(run_id);
        self.grants_changed.send_modify(|n| *n = n.wrapping_add(1));
        eprintln!("[durio] Run {run_id} Trace 缺口：{detail}");
        match self.store() {
            Ok(mut store) => {
                if let Err(e) = store.record_trace_gap(run_id, &detail) {
                    store.observe_sqlite_error(&e, "Trace 缺口写入核心库失败");
                    let problem = format!("Run {run_id} 的 Trace 缺口无法写入核心库：{e}");
                    eprintln!("[durio] {problem}");
                    unpoisoned(&self.pumps).problems.push(problem);
                }
            }
            Err(lock_err) => {
                let problem = format!("Run {run_id} 的 Trace 缺口无法锁定核心库写入：{lock_err}");
                eprintln!("[durio] {problem}");
                unpoisoned(&self.pumps).problems.push(problem);
            }
        }
        self.notify(RelayEvent::TraceGap {
            run_id: run_id.to_owned(),
            detail,
        });
    }

    /// 中继自己答复 Provider（请求没有得到上游的答复）：先记下原因，Run 失败时宿主据此写状态，不拆答复原文。
    fn reply(&self, run_id: &str, status: StatusCode, message: &str) -> Response<Body> {
        let reason = format!("{message}（HTTP {}）", status.as_u16());
        unpoisoned(&self.replies).insert(run_id.to_owned(), reason);
        error_response(status, message)
    }

    fn store(&self) -> Result<crate::store::CoreStoreGuard<'_>, String> {
        CoreStore::lock(&self.deps.store)
    }

    fn notify(&self, event: RelayEvent) {
        let _ = self.deps.events.send(event);
    }
}

/// 已保存的服务须仍启用；旧格式命名凭证还须匹配该引用最近保存的地址。
fn usable(
    store: &CoreStore,
    upstream: &Upstream,
    credential: &ObservedCredential,
) -> Result<(), Unsent> {
    let Some(service_id) = upstream.service_id else {
        return Ok(());
    };
    let state = store
        .model_service_state(service_id)
        .map_err(|e| Unsent::Unrecorded(format!("模型服务状态读取失败：{e}")))?;
    if let Some(reason) = crate::model_service::unusable_state(state) {
        return Err(Unsent::Refused(reason));
    }
    if credential.purpose().is_none()
        && let CredentialRef::Keychain(name) = &upstream.credential
    {
        let address = store
            .named_credential_address(name)
            .map_err(|error| Unsent::Unrecorded(format!("命名凭证地址读取失败：{error}")))?;
        if !address.is_some_and(|address| upstream.endpoint.same_purpose_as(&address)) {
            return Err(Unsent::Credential(CREDENTIAL_PURPOSE_CHANGED.to_owned()));
        }
    }
    Ok(())
}

/// 进行中的一次 Attempt。
struct Attempt {
    run_id: String,
    id: String,
    /// 含本 Run token 与上游凭证的脱敏器（记录用）。
    redactor: Redactor,
    /// 只含上游凭证的脱敏器：流向 Provider 的响应头与正文。
    outgoing: Redactor,
    credential: Arc<ObservedCredential>,
}

/// 一次逻辑调用（ModelRequest）：所属 Run、用于脱敏的 Run token、冻结的上游与第一次登记的时刻
/// （总时限由此算起）。
struct Call {
    admission: crate::lifecycle::Admission,
    run_id: String,
    token: String,
    model_request_id: String,
    epoch: u64,
    disconnect_epoch: u64,
    upstream: Upstream,
    started: std::time::Instant,
    #[cfg(test)]
    exit_probe: Option<Arc<crate::test_support::ExitTaskState>>,
}

/// 发往上游的请求：Provider 发来的头、路径、已校验的目标地址与正文（每次 Attempt 相同）。
struct Outgoing {
    method: hyper::Method,
    headers: HeaderMap,
    path: String,
    url: reqwest::Url,
    body: Bytes,
}

impl Outgoing {
    fn record(&self, redactor: &Redactor) -> RequestRecord {
        RequestRecord {
            method: self.method.to_string(),
            path: redactor.redact(&self.path),
            headers: recorded_headers(&self.headers, redactor),
            body: redactor.redact(&String::from_utf8_lossy(&self.body)),
        }
    }
}

/// `/runs/<run-id>/v1<rest>` → (run-id, rest＋查询串)。
/// 拒绝路径穿越、反斜杠、编码分隔符或非法路径段。
fn route(uri: &hyper::Uri) -> Option<(String, String)> {
    let rest = uri.path().strip_prefix("/runs/")?;
    let (run_id, rest) = rest.split_once('/')?;
    let rest = rest.strip_prefix("v1")?;
    if run_id.is_empty() || !(rest.is_empty() || rest.starts_with('/')) {
        return None;
    }
    let query = uri.query().map(|q| format!("?{q}")).unwrap_or_default();
    let relative = format!("{rest}{query}");
    crate::model_service::validate_relative_path(&relative).ok()?;
    Some((run_id.to_owned(), relative))
}

/// 传输错误连同其原因链（连接被拒、DNS、TLS 证书等）；reqwest 的顶层描述只说请求失败。
fn with_causes(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(e) = cause {
        text.push('：');
        text.push_str(&e.to_string());
        cause = e.source();
    }
    text
}

fn is_credential(name: &str) -> bool {
    CREDENTIAL_HEADERS.contains(&name)
}

/// 记录用的头：认证类只留名字，其余值按已知秘密脱敏。
fn recorded_headers(headers: &HeaderMap, redactor: &Redactor) -> Vec<(String, String)> {
    headers
        .iter()
        .map(|(name, value)| {
            let value = if is_credential(name.as_str()) {
                REDACTED.to_owned()
            } else {
                redactor.redact(&String::from_utf8_lossy(value.as_bytes()))
            };
            (redactor.redact(name.as_str()), value)
        })
        .collect()
}

fn error_response(status: StatusCode, message: &str) -> Response<Body> {
    let body = serde_json::json!({ "error": { "type": "durio_relay", "message": message } });
    Response::builder()
        .status(status)
        .header(CONTENT_TYPE, "application/json")
        .body(BoxBody::new(
            Full::new(Bytes::from(body.to_string())).map_err(|never| match never {}),
        ))
        .expect("固定的响应头合法")
}

/// 按收到顺序记录响应：SSE 逐事件（带接收时间），其他内容按原文。
struct Recorder {
    sse: bool,
    pending: Vec<u8>,
    events: Vec<StreamEvent>,
    body: Vec<u8>,
    redactor: Redactor,
}

impl Recorder {
    fn new(sse: bool, redactor: Redactor) -> Self {
        Self {
            sse,
            pending: Vec::new(),
            events: Vec::new(),
            body: Vec::new(),
            redactor,
        }
    }

    fn push(&mut self, bytes: &[u8], received_at: i64) {
        if !self.sse {
            return self.body.extend_from_slice(bytes);
        }
        // SSE 的行尾可以是 CRLF；事件内容不含有意义的 CR。
        self.pending.extend(bytes.iter().filter(|&&b| b != b'\r'));
        while let Some(end) = self.pending.windows(2).position(|w| w == b"\n\n") {
            let block: Vec<u8> = self.pending.drain(..end + 2).collect();
            // 整块脱敏：事件名、数据及其他字段一并覆盖。
            let block = self.redactor.redact(&String::from_utf8_lossy(&block));
            if let Some((event, data)) = parse_sse_block(&block) {
                self.events.push(StreamEvent {
                    seq: self.events.len() as u64 + 1,
                    received_at,
                    event,
                    data,
                });
            }
        }
    }

    /// 未能成帧的剩余字节（流中断时）按原文放进 `body`。
    fn finish(
        mut self,
        status: u16,
        headers: Vec<(String, String)>,
        transport_error: Option<String>,
    ) -> ResponseRecord {
        self.body.append(&mut self.pending);
        let body = (!self.body.is_empty())
            .then(|| self.redactor.redact(&String::from_utf8_lossy(&self.body)));
        ResponseRecord {
            status: Some(status),
            headers,
            events: self.events,
            body,
            transport_error,
        }
    }
}

/// 一个 SSE 事件块 → (event 名, data)；没有 data 的块（注释、空块）忽略。
fn parse_sse_block(block: &str) -> Option<(Option<String>, String)> {
    let mut event = None;
    let mut data: Vec<&str> = Vec::new();
    for line in block.lines() {
        if let Some(value) = line.strip_prefix("event:") {
            event = Some(value.trim_start().to_owned());
        } else if let Some(value) = line.strip_prefix("data:") {
            data.push(value.strip_prefix(' ').unwrap_or(value));
        }
    }
    (!data.is_empty()).then(|| (event, data.join("\n")))
}

/// 由响应记录与实际响应类型（`sse`：`text/event-stream`）判定 Attempt 的结束状态、usage 与错误摘要（纯函数）。
fn classify(
    record: &ResponseRecord,
    sse: bool,
    redactor: &Redactor,
) -> (AttemptState, AttemptUsage, Option<String>) {
    let Some(status) = record.status else {
        let error = record.transport_error.clone();
        return (
            AttemptState::UpstreamUnreachable,
            AttemptUsage::default(),
            error,
        );
    };
    // 只有 2xx 才可能是完成；重定向等其他状态与 4xx／5xx 一样按 HTTP 错误记录。
    if !(200..300).contains(&status) {
        let excerpt: String = record
            .body
            .as_deref()
            .unwrap_or("")
            .chars()
            .take(ERROR_EXCERPT_CHARS)
            .collect();
        let error = Some(format!("HTTP {status}：{excerpt}"));
        return (AttemptState::HttpError, AttemptUsage::default(), error);
    }
    if sse {
        classify_stream(record, redactor)
    } else {
        classify_whole(record, redactor)
    }
}

/// 非流式响应：正文须是 Responses 结果对象（`object` 为 `response`、带 `output` 数组），以其 `status` 为准；
/// 只写着 status 的对象、其他协议对象、HTTP 200 或没有传输错误本身都不算完成。
fn classify_whole(
    record: &ResponseRecord,
    redactor: &Redactor,
) -> (AttemptState, AttemptUsage, Option<String>) {
    if let Some(e) = &record.transport_error {
        return (
            AttemptState::StreamInterrupted,
            AttemptUsage::default(),
            Some(format!("响应正文中断：{e}")),
        );
    }
    let value: Option<serde_json::Value> = record
        .body
        .as_deref()
        .and_then(|b| serde_json::from_str(b).ok())
        .filter(|v: &serde_json::Value| v["object"] == "response" && v["output"].is_array());
    let status = value.as_ref().and_then(|v| v["status"].as_str());
    let usage = || AttemptUsage {
        final_report: usage_from(
            value.as_ref().and_then(|v| v.get("usage")),
            "response body",
            redactor,
        ),
        snapshot: None,
        late: None,
    };
    match status.and_then(|s| Some((s, ending(s)?))) {
        Some((_, AttemptState::Completed)) => (AttemptState::Completed, usage(), None),
        Some((s, state)) => (state, usage(), Some(format!("上游响应 status 为 {s}"))),
        None => (
            AttemptState::StreamInterrupted,
            AttemptUsage::default(),
            Some("响应正文不是完整的 Responses 结果".to_owned()),
        ),
    }
}

/// 一次 Responses 响应的结束状态 → Attempt 状态；不是结束状态为 None。非流式正文的 `status`
/// 与事件流终止事件 `response.<status>` 共用这一判定。
fn ending(status: &str) -> Option<AttemptState> {
    match status {
        "completed" => Some(AttemptState::Completed),
        "failed" | "incomplete" => Some(AttemptState::UpstreamFailed),
        _ => None,
    }
}

/// SSE 响应：以首个终止事件为准（票 71 Q1）；没有终止事件即为中断。它的 usage 是最终报告，之前事件里的 usage
/// 是累计快照，之后到的 usage（含重复的终止事件）是迟到报告；中断时快照仍保留为部分值，不使 Attempt 变成成功。
fn classify_stream(
    record: &ResponseRecord,
    redactor: &Redactor,
) -> (AttemptState, AttemptUsage, Option<String>) {
    let events = parsed(&record.events);
    let terminal = events.iter().find_map(|e| {
        let state = ending(e.kind.strip_prefix("response.")?)?;
        Some((e, state))
    });
    let ends_at = terminal.map_or(u64::MAX, |(t, _)| t.seq);
    let last = terminal.and_then(|(t, _)| t.data["response"].get("usage"));
    let usage = AttemptUsage {
        final_report: terminal.and_then(|(t, _)| usage_from(last, &t.kind, redactor)),
        snapshot: snapshot(events.iter().filter(|e| e.seq < ends_at), redactor),
        late: late(events.iter().filter(|e| e.seq > ends_at), last, redactor),
    };
    let Some((terminal, state)) = terminal else {
        let error = match &record.transport_error {
            Some(e) => format!("响应流中断：{e}"),
            None => "响应流在终止事件之前结束".to_owned(),
        };
        return (AttemptState::StreamInterrupted, usage, Some(error));
    };
    if state == AttemptState::Completed {
        return (state, usage, None);
    }
    let error = Some(format!("上游以 {} 结束", terminal.kind));
    (state, usage, error)
}

/// 请求正文（Responses）携带的工具结果：`function_call_output` 的 (call_id, output)，按出现顺序。
/// 正文不是 JSON 或没有工具结果时为空。
pub(crate) fn tool_results(body: &str) -> Vec<(String, String)> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(body) else {
        return Vec::new();
    };
    value["input"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|item| item["type"] == "function_call_output")
        .filter_map(|item| {
            let call_id = item["call_id"].as_str()?.to_owned();
            let output = match &item["output"] {
                serde_json::Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            Some((call_id, output))
        })
        .collect()
}

/// 响应提出的工具调用：Responses `function_call` 项的 call_id。事件流取 `response.output_item.done`
/// 的项，非流式取正文的 `output`。
fn proposed_calls(record: &ResponseRecord) -> Vec<String> {
    let streamed = parsed(&record.events)
        .into_iter()
        .filter(|e| e.kind == "response.output_item.done")
        .map(|e| e.data["item"].clone());
    let whole = record
        .body
        .as_deref()
        .and_then(|b| serde_json::from_str::<serde_json::Value>(b).ok())
        .and_then(|v| v["output"].as_array().cloned())
        .into_iter()
        .flatten();
    streamed
        .chain(whole)
        .filter(|item| item["type"] == "function_call")
        .filter_map(|item| item["call_id"].as_str().map(str::to_owned))
        .collect()
}

/// 数据可解析为 JSON 的事件：序号、类型（事件名，缺省时取 `data.type`）与数据。
struct ParsedEvent {
    seq: u64,
    kind: String,
    data: serde_json::Value,
}

fn parsed(events: &[StreamEvent]) -> Vec<ParsedEvent> {
    events
        .iter()
        .filter_map(|e| {
            let data: serde_json::Value = serde_json::from_str(&e.data).ok()?;
            let kind = e
                .event
                .clone()
                .or_else(|| data["type"].as_str().map(str::to_owned))?;
            Some(ParsedEvent {
                seq: e.seq,
                kind,
                data,
            })
        })
        .collect()
}

/// usage 的各计数字段在服务商 JSON 中的位置，顺序与 [`reported`] 一致。
const USAGE_FIELDS: [&[&str]; 5] = [
    &["input_tokens"],
    &["input_tokens_details", "cached_tokens"],
    &["output_tokens"],
    &["output_tokens_details", "reasoning_tokens"],
    &["total_tokens"],
];

type Counts = [Option<i64>; 5];

fn counts(usage: &serde_json::Value) -> Counts {
    USAGE_FIELDS.map(|path| {
        path.iter()
            .try_fold(usage, |value, key| value.get(key))
            .and_then(serde_json::Value::as_i64)
    })
}

fn reported(
    raw: String,
    source: &str,
    [input, cached, output, reasoning, total]: Counts,
) -> ReportedUsage {
    ReportedUsage {
        raw,
        source: source.to_owned(),
        input_tokens: input,
        cached_input_tokens: cached,
        output_tokens: output,
        reasoning_tokens: reasoning,
        total_tokens: total,
    }
}

/// 一份最终报告的原值与各字段；未返回时为 None。
fn usage_from(
    usage: Option<&serde_json::Value>,
    source: &str,
    redactor: &Redactor,
) -> Option<ReportedUsage> {
    let usage = usage.filter(|u| u.is_object())?;
    Some(reported(
        redactor.redact(&usage.to_string()),
        source,
        counts(usage),
    ))
}

/// 多份报告的原值（已脱敏）：`[{"source": …, "usage": …}]`，按收到顺序。
fn raw_reports(reports: &[(&str, &serde_json::Value)], redactor: &Redactor) -> String {
    let raw: Vec<_> = reports
        .iter()
        .map(|(source, usage)| serde_json::json!({ "source": source, "usage": usage }))
        .collect();
    redactor.redact(&serde_json::Value::Array(raw).to_string())
}

/// 迟到报告（票 71 Q1）：首个终止事件之后各事件的 `response.usage`，按收到顺序保留原值与来源；与最终报告的 usage
/// 逐字段相同的重复不计入。计数取最后一次报告自身的字段，不与最终报告或彼此合并。没有时为 None。
fn late<'a>(
    events: impl Iterator<Item = &'a ParsedEvent>,
    last: Option<&serde_json::Value>,
    redactor: &Redactor,
) -> Option<ReportedUsage> {
    let reports: Vec<(&str, &serde_json::Value)> = events
        .filter_map(|e| {
            let usage = e.data["response"].get("usage").filter(|u| u.is_object())?;
            (Some(usage) != last).then_some((e.kind.as_str(), usage))
        })
        .collect();
    let (source, usage) = reports.last()?;
    Some(reported(
        raw_reports(&reports, redactor),
        source,
        counts(usage),
    ))
}

/// 累计快照：各事件的 `response.usage` 按收到顺序逐字段合并——后到的值覆盖先到的，
/// 未携带的字段保留先前值（快照是同一测量的更新版本，不相加）。没有任何快照时为 None。
fn snapshot<'a>(
    events: impl Iterator<Item = &'a ParsedEvent>,
    redactor: &Redactor,
) -> Option<ReportedUsage> {
    let reports: Vec<(&str, &serde_json::Value)> = events
        .filter_map(|e| {
            let usage = e.data["response"].get("usage").filter(|u| u.is_object())?;
            Some((e.kind.as_str(), usage))
        })
        .collect();
    let (source, _) = reports.last()?;
    let merged = reports.iter().fold([None; 5], |known: Counts, (_, usage)| {
        let mut next = counts(usage);
        for (field, earlier) in next.iter_mut().zip(known) {
            *field = field.or(earlier);
        }
        next
    });
    Some(reported(raw_reports(&reports, redactor), source, merged))
}

#[cfg(test)]
mod tests;
