//! 宿主的 Run 编排：受理输入、派发给 Gateway、摄取执行事件与中继记录事件（票 07 Accepted 语义、票 11）。
//!
//! - 一次输入只有在核心库事务提交后才算 Accepted；之后才开中继端点、把 Run 交给 Gateway。提交带幂等键（票 56）：
//!   回执与 Run 同一事务提交，同键同内容返回原 Run、不再派发，同键异内容是冲突。
//! - Gateway 的执行事件按 (Run, 序号) 先记入核心库再按序生效，提交后确认累计序号（[`RunManager::ingest`]）：
//!   重复与重放不再生效，乱序等缺失的序号补齐，等不到的记为显式缺口；记不下来按缺口停止 Run、允许收束。
//! - 中继检测到 Trace 缺口时先同步撤销该 Run 的派发资格（[`DispatchGate`]），再关端点、记缺口、通知宿主；
//!   宿主收到通知后向 Gateway 发 `abortRun`：不继续无记录运行。准备中的 ToolCall 不再派发，
//!   不依赖宿主何时处理通知，也不依赖 Gateway 响应 abort。
//! - Gateway 断开时，尚未结束的 Run 一并记为失败。
//! - shell ToolCall 由宿主执行（票 45，[`RunManager::execute_tool`]）：提出它的响应已记录、ToolCall 已登记后，
//!   才交给本 Run 的执行监督器；结果先写入核心库再交还 Provider。Run 结束时收束它的执行监督器。
//! - 首次受管写入前（票 53，[`RunManager::write_batch`]）：Run 取得 Workspace 写入归属（实际重叠的范围串行，
//!   [`WriteCoordinator`]），登记 Change Batch 并捕获写入前基线；基线完整才执行命令。本 Run 之后的命令沿用该批次；
//!   Run 结束时批次收束、写入归属释放。shell 命令可能写入 Workspace 的任何文件，所以每个 shell 命令都按受管写入处理。
//! - 写入者收束（票 62，[`HeldBatch`]）：最后一个在途命令有结局之后，先捕获并记下批次结果，再释放写入归属。
//! - 越界访问（票 57，[`RunManager::approve_access`]）：命令声明的资源超出本 Run 的有效授权（默认范围、本 Run 的批准、
//!   重验通过的 Workspace 规则）时，登记审批并等用户答复；只有批准了仍在等待的那个操作才继续。拒绝、超时、Provider
//!   取消、Run 停止或结束都不交出它。最终派发时在同一把锁内重验生命周期、登记的 Workspace 和工具链，以及这次声明
//!   或随授权带入的临时批准对象。
//! - 暂停与明确继续（票 58，[`pause`]）：暂停受理后不再开启新步骤（不交出命令、不交还结果），在途的模型调用或命令到达
//!   可继续边界才显示已暂停；暂停期间的批准只更新审批，继续须用户明确操作并重新核对。
//! - 交还 Provider 的只有完整输出的 Blob 引用；Gateway 凭本 Run 的读取 token 经读取短连接取回字节
//!   （[`RunManager::on_tool_read`]）。Run 结束、停止或出现缺口即撤销读取资格并收束在途读取。
//! - 停止与撤销（票 59，[`RunManager::stop_run`]、[`RunManager::revoke_approval`]、
//!   [`RunManager::remove_workspace_rule`]）：在派发锁内生效，与缺口、取消共用唯一判定 [`RunManager::halted`]；
//!   用户停止同时关闭该 Run 的中继端点（模型发送的最终判定在中继，见 [`crate::relay`]）。生效之后不再交出新命令或
//!   模型请求；已交出的命令先协作、宽限期满再强制终止，记下真实退出与进程组的收束结果，停止请求另记。收束未确认时
//!   依赖它的写入归属保持，直到核对到组里已没有运行中的成员。
//! - 文件工具（票 61，[`files`]）：Pi 的 read／write／edit／ls 经 Operations、替换的 grep／find 把文件动作一步一步交给
//!   宿主；每一步与 shell 命令走同一条路径（登记、授权、暂停、写入保护、派发点、记录），交出的是宿主生成的固定程序
//!   命令。写入步先经未保存缓冲的门控（票 51），期间该文件显示为 durio 正在修改（票 52），再取得写入归属与基线。
//! - 开发服务器（票 65 方案 A，[`services`]）：宿主内置工具 `dev_server` 的启动与 shell 命令走同一条路径（登记、
//!   监听例外的审批、暂停、写入归属、派发点核对、记录），交出的是归属本 Run 的长期服务实例（[`crate::terminal`]），
//!   在就绪、失败或核对期限到达时回复，服务继续运行；Run 结束时（与在途命令同一处）收束它，收束确认之前它持有本 Run
//!   的写入归属。停止与查看只作用于本 Run 的实例。
//! - UI 读到的 Run、请求与响应全部来自核心库与 Blob 库。

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use durio_protocol::app::{
    AccessSource, ApprovalAnswer, ApprovalDecision, ApprovalState, AttemptRecords, DirectoryState,
    EVENT_RUN_CHANGED, EVENT_RUN_OUTPUT, ExecutionBasis, GatewayStatus, GatewayStatusUpdate,
    GrantedAccess, IsolationCheck, ModelParameters, ModelServiceChange, ModelViewRecord,
    ParameterSource, ProviderBinding, RunAcceptance, RunChanged, RunDetail, RunFailureStage,
    RunOutputUpdate, RunPage, RunReadiness, RunSelection, RunStatus, RunSummary, StopAnswer,
    ToolCallRecords, ToolCandidate, TurnSubmission, WorkspaceRuleView, WorkspaceRules,
};
use durio_protocol::control::{
    AccessAction, AgentProvider, GatewayFrame, HostFrame, PI_SDK_PROVIDER, PriorTurn,
    ProviderStage, RequestedAccess, RunContext, RunEvent, RunEventWater, RunModel, RunOutcome,
    ServiceRequest, ToolExecResult, ToolOutputRef,
};
use durio_protocol::supervisor::{ExecExit, ProcessCollection};
use durio_protocol::terminal::TerminalView;
use durio_protocol::verification::{CheckEnvironment, CheckExecution};
use tokio::net::UnixStream;
use tokio::sync::{OnceCell, mpsc, watch};

use crate::approvals::{self, Resource};
use crate::baseline;
use crate::blob_store::{BlobRef, BlobStore};
use crate::execution_gate::{ExecutionGate, PowerPhase};
use crate::gateway::{GatewayLink, ToolOutputRead, answer_tool_read, mint_token};
use crate::model_service::{
    ADAPTER_LIMITS, ENV_BASE_URL, ENV_CREDENTIAL_VAR, ENV_MODEL_ID, ModelService, ModelSources,
};
use crate::redact::Redactor;
use crate::relay::{Relay, RelayDeps, RelayEvent, tool_results};
use crate::restore;
use crate::review;
use crate::shared::{constant_time_eq, unpoisoned};
use crate::store::ServiceUnchanged;
use crate::store::{
    AcceptError, ApprovalEnd, CommandReceipt, Continuation, CoreStore, Decided, EventRecord,
    NewApproval, NewRun, NewToolCall, PriorTurnRecord, Receipted, RegisterError, ResultRequest,
    RunTargetLookup, ToolCallBlobs, ToolCallEnd, ToolEnd, TurnInput, workspace_label,
};
use crate::supervisor::{
    Authorized, ExecOutcome, KILL_WAIT, STOP_GRACE, Supervisor, SupervisorHub,
};
use crate::toolchain::Toolchain;
use crate::turn_context;
use crate::verification;
use crate::workspace_files::RegisteredRoot;
use crate::write_lease::{
    DiskPhaseLease, ReservationHandle, WriteCoordinator, WriteLease, WriteScope,
};

/// 等待中继记下提出该工具调用的响应的上限。
const PROPOSAL_WAIT: std::time::Duration = std::time::Duration::from_secs(10);
/// 本票唯一的工具：经宿主执行的 shell。
const SHELL_TOOL: &str = "bash";
const EXECUTOR: &str = "executionSupervisor";

const UNKNOWN_TASK: &str = "要继续的任务不存在";
/// 越界审批的期限：到时没有答复即超时，原操作不执行（实现默认值）。
#[cfg(not(test))]
const APPROVAL_TTL: std::time::Duration = std::time::Duration::from_secs(10 * 60);
/// 宿主启动时仍待批的审批为何过时。
const RESTARTED: &str = "宿主已重新启动，原操作不再等待";
/// 宿主为何要求停止（票 59）：用户停止 Run、撤销授权、Run 结束、Gateway 断开。
const USER_STOP: &str = "用户请求停止";
const REVOKED: &str = "授权已撤销";
/// 撤销模型服务的使用授权时，依赖它的进行中 Run 的停止原因（票 70）。
const SERVICE_REVOKED: &str = "模型服务的使用授权已撤销";
const RUN_ENDED: &str = "Run 已结束";
const GATEWAY_LOST: &str = "Gateway 已断开";
/// 用户停止后等 Provider 确认的宽限；到期仍未结束，宿主自己结束该 Run（实现默认值）。
#[cfg(not(test))]
const PROVIDER_STOP_GRACE: std::time::Duration = std::time::Duration::from_secs(10);
#[cfg(test)]
const PROVIDER_STOP_GRACE: std::time::Duration = std::time::Duration::from_secs(1);
/// Run 结束时在途命令收束的余量：宽限与强制终止之后仍未关闭的执行监督器到此强制关闭。
const SELF_EXIT_MARGIN: std::time::Duration = std::time::Duration::from_secs(1);
/// 收束未确认的进程组的核对间隔。
#[cfg(not(test))]
const SETTLE_PROBE: std::time::Duration = std::time::Duration::from_secs(1);
#[cfg(test)]
const SETTLE_PROBE: std::time::Duration = std::time::Duration::from_millis(50);

/// 提交一次输入的命令在回执里的作用范围（票 07：幂等键按作用范围唯一）。
const START_RUN: &str = "startRun";
/// 幂等键的长度上限（界面铸造的是 UUID）。
const MAX_IDEMPOTENCY_KEY: usize = 128;
/// 先到的后续事件等待缺失序号的时长（票 23 的确认滞后上限）；到期仍缺即记为缺口。
#[cfg(not(test))]
const REORDER_WAIT: std::time::Duration = std::time::Duration::from_secs(5);
#[cfg(test)]
const REORDER_WAIT: std::time::Duration = std::time::Duration::from_millis(500);

/// 提交内容的摘要：Workspace、继续的 Task、输入与附件（脱敏后）。同键同摘要即同一次提交。门控决定不在其中：
/// 重试时门控可能不再出现或换了决定，仍是同一次提交；决定只在第一次受理时绑定到它放行的 Turn。
fn start_content(submission: &TurnSubmission, input: &str, redactor: &Redactor) -> String {
    let TurnSubmission {
        workspace_id,
        task_id,
        attachments,
        ..
    } = submission;
    let content = serde_json::to_string(&(workspace_id, task_id, input, attachments))
        .expect("提交内容可序列化");
    sha256_hex(&redactor.redact(&content))
}

/// 事件内容的摘要：脱敏后的线上形式的 SHA-256。核心库只存它，不存内容（流式输出的片段可能含秘密的一部分）。
fn event_digest(event: &RunEvent, redactor: &Redactor) -> String {
    let wire = serde_json::to_string(event).expect("协议事件可序列化");
    sha256_hex(&redactor.redact(&wire))
}

/// 一段序号（含两端）的写法。
fn seq_range(from: u64, to: u64) -> String {
    if from == to {
        from.to_string()
    } else {
        format!("{from}–{to}")
    }
}

pub(crate) fn sha256_hex(text: &str) -> String {
    use sha2::{Digest, Sha256};
    crate::blob_store::hex(&Sha256::digest(text))
}

/// 交给 UI 的通知；UI 收到 `RunChanged` 后经宿主查询重新读取持久记录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiEvent {
    RunChanged(RunChanged),
    RunOutput(RunOutputUpdate),
    /// 文件监听的信号（票 51）。
    FileWatch(durio_protocol::app::FileWatchEvent),
    /// 宿主写入前的未保存门控（票 51）。
    BufferGate(durio_protocol::app::BufferGateEvent),
    /// durio 正在修改的文件（票 52、票 61）。
    FilesBusy(durio_protocol::app::BusyFiles),
    /// 终端会话或实例的状态变化与运行中的输出（票 64）。
    TerminalChanged(durio_protocol::terminal::TerminalChanged),
    TerminalOutput(durio_protocol::terminal::TerminalChunk),
    /// 运行中或手动核对命中核心库损坏，宿主进入停写保护态（票 152）。
    StoreCorruption(durio_protocol::app::CoreStoreCorruption),
    /// 全局磁盘满门禁状态变化（激活、增卷或复检解封；票 171）。
    StorageFull(durio_protocol::app::StorageFullSnapshot),
    /// 系统 `git clone` 流式脱敏进度与状态推进事件（票 159）。
    CloneProgress(Box<durio_protocol::clone::CloneProgressEvent>),
    /// 持久化 Run 队列或并发上限配置发生变化（票 173）。
    QueueChanged,
}

impl UiEvent {
    /// Tauri 事件名与载荷。
    pub fn into_event(self) -> (&'static str, serde_json::Value) {
        let (name, payload) = match self {
            UiEvent::RunChanged(p) => (EVENT_RUN_CHANGED, serde_json::to_value(p)),
            UiEvent::RunOutput(p) => (EVENT_RUN_OUTPUT, serde_json::to_value(p)),
            UiEvent::FileWatch(p) => (
                durio_protocol::app::EVENT_FILE_WATCH,
                serde_json::to_value(p),
            ),
            UiEvent::BufferGate(p) => (
                durio_protocol::app::EVENT_BUFFER_GATE,
                serde_json::to_value(p),
            ),
            UiEvent::FilesBusy(p) => (
                durio_protocol::app::EVENT_FILES_BUSY,
                serde_json::to_value(p),
            ),
            UiEvent::TerminalChanged(p) => (
                durio_protocol::terminal::EVENT_TERMINAL_CHANGED,
                serde_json::to_value(p),
            ),
            UiEvent::TerminalOutput(p) => (
                durio_protocol::terminal::EVENT_TERMINAL_OUTPUT,
                serde_json::to_value(p),
            ),
            UiEvent::StoreCorruption(p) => (
                durio_protocol::app::EVENT_STORE_CORRUPTION,
                serde_json::to_value(p),
            ),
            UiEvent::StorageFull(p) => (
                durio_protocol::app::EVENT_STORAGE_FULL,
                serde_json::to_value(p),
            ),
            UiEvent::CloneProgress(p) => (
                durio_protocol::clone::EVENT_CLONE_PROGRESS,
                serde_json::to_value(p),
            ),
            UiEvent::QueueChanged => (
                durio_protocol::app::EVENT_QUEUE_CHANGED,
                Ok(serde_json::Value::Null),
            ),
        };
        (name, payload.expect("协议载荷可序列化"))
    }
}

pub struct RunDeps {
    pub store: Arc<Mutex<CoreStore>>,
    pub blobs: Arc<BlobStore>,
    /// 模型服务的来源（票 70）：每次受理新 Run 时按此刻的来源与设置选用。
    pub model: Arc<ModelSources>,
    /// 中继的单路径重试策略（票 70）。
    pub retry: crate::relay::RetryPolicy,
    pub gateway: GatewayLink,
    pub frames: mpsc::UnboundedReceiver<GatewayFrame>,
    /// Gateway 打开的工具输出读取（[`crate::gateway::Gateway::take_tool_reads`]）。
    pub tool_reads: mpsc::UnboundedReceiver<ToolOutputRead>,
    pub supervisors: Arc<SupervisorHub>,
    /// 项目工具链（票 54）：每条命令执行前核对，给出构造环境与授权的依据。
    pub toolchain: Arc<Toolchain>,
    /// 受管写入归属协调者（票 09、票 174）：与 `Terminals` 共享同一实例，保障可写后台作业与 Run／Restore 原子互斥。
    pub writes: Arc<WriteCoordinator>,
    /// 未保存缓冲（票 51）：受管写入覆盖文件前的门控。
    pub buffers: Arc<crate::buffers::Buffers>,
    /// 终端实例（票 64）：Agent 经 `dev_server` 启动的服务实例也是其中之一，归属该 Run（票 65）。
    pub terminals: Arc<crate::terminal::Terminals>,
    pub notify: Box<dyn Fn(UiEvent) + Send + Sync>,
}

pub struct RunManager {
    completion: Arc<completion::Completion>,
    area: Arc<crate::data_area::AppDataArea>,
    store: Arc<Mutex<CoreStore>>,
    storage_full: Arc<crate::storage_gate::StorageFullGate>,
    quarantine: Arc<crate::storage_gate::RevocationQuarantine>,
    blobs: Arc<BlobStore>,
    /// 模型服务的来源（票 70）：每次受理按此刻的来源与最新设置修订选用，不在启动时固定。
    sources: Arc<ModelSources>,
    /// 宿主中继：每个 Run 一个端点，按受理时冻结的上游发送。
    relay: Relay,
    drive: Mutex<Option<tokio::task::JoinHandle<()>>>,
    gateway: GatewayLink,
    live: Mutex<HashMap<String, LiveRun>>,
    /// 派发资格（与中继共用）。
    gate: Arc<DispatchGate>,
    /// 连接观测与电源代次门禁（与 Gateway／Supervisor／Relay 共用单一真相源，票 175）。
    execution_gate: Arc<ExecutionGate>,
    /// 最新收到的 Gateway `Pong`（供唤醒核对等待本轮 `connection_epoch` 的事件上界；票 175）。
    reconcile_pong_tx: watch::Sender<Option<(u64, Vec<RunEventWater>)>>,
    /// 当前进行中的唤醒核对任务取消句柄（二次休眠或退出时立刻中止旧核对任务；票 175）。
    wake_reconcile_abort: Mutex<Option<tokio::task::AbortHandle>>,
    /// 统一并发调度器与持久化 Run 队列协调锁（票 173；锁序位于 `lifecycle` 之下、`gate`/`live`/`store` 之上）。
    queue: Mutex<queue::QueueSchedulerState>,
    /// 队列调度器唤醒信号（由 `drive` 单事件循环消费，零孤儿后台任务）。
    queue_wakeup: watch::Sender<u64>,
    supervisors: Arc<SupervisorHub>,
    toolchain: Arc<Toolchain>,
    /// Workspace 写入归属（票 53）。
    writes: Arc<WriteCoordinator>,
    /// 未保存缓冲的门控（票 51）。
    buffers: Arc<crate::buffers::Buffers>,
    /// durio 正在修改的文件，按 Workspace（票 52、票 61）。
    busy: files::BusyMap,
    /// 终端实例；本 Run 的开发服务器实例在其中（票 65）。
    terminals: Arc<crate::terminal::Terminals>,
    /// 中继每记下一次模型调用记录、或有 Run／ToolCall 被停止时加一；准备中的 ToolCall 等它后重新核对。
    progress: watch::Sender<u64>,
    notify: Notify,
    /// 宿主所在的运行时：停止与收束的后续工作从 Tauri 的同步命令线程发起时也能在这里运行。
    runtime: tokio::runtime::Handle,
    /// 收束未确认、又没有可核对进程组（身份不明）的命令持有的写入归属：一直保持（票 59）；按 Run 归类供暂停释锁核实（票 172）。
    unsettled: Arc<Mutex<Vec<(String, WriteSlot)>>>,
    /// 正在异步核对进程组收束的未决命令计数，按 Run（票 172）。
    settling_processes: Arc<Mutex<HashMap<String, usize>>>,
    /// 满盘或任意结算失败导致批次结算／未封存释放未能落盘时保留的写入归属，避免静默释放破坏未决批次隔离（票 171、票 172）。
    unsettled_leases: Arc<Mutex<Vec<WriteLease>>>,
    /// 原宿主遗留且身份不足／验证失败或收束写库失败的 writer，按具体对象保留占用；只有可靠的用户裁定或收束提交后才能逐项移除（票 171、票 176）。
    recovered_holds: Arc<Mutex<HashMap<crate::store::Holder, recovery::RecoveryHold>>>,
    /// 测试接缝：排队恢复已取得裸 WriteLease、尚未进入 `commit_resume` 前的同拍停住窗口（票 172）。
    #[cfg(test)]
    pub(super) resume_lease_acquired: Mutex<
        Option<(
            tokio::sync::oneshot::Sender<()>,
            tokio::sync::oneshot::Receiver<()>,
        )>,
    >,
    /// 测试接缝：暂停边界正在执行 `settle_open_batch_for_pause` 时的停住窗口（验证与并发 `resume_run` 互斥；票 172）。
    #[cfg(test)]
    pub(super) pause_settle_in_flight: Mutex<
        Option<(
            tokio::sync::oneshot::Sender<()>,
            tokio::sync::oneshot::Receiver<()>,
        )>,
    >,
    /// 确定性交错：用户裁定事务已提交、内存 lease 尚未释放。仅供崩溃/并发验证。
    #[cfg(test)]
    release_committed: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>>,
    #[cfg(test)]
    tamper_relay_token: std::sync::atomic::AtomicBool,
    /// 测试接缝：唯一派发点核对生命周期之后、命令入队之前调用（此时持有派发锁）。
    #[cfg(test)]
    dispatch_checked: std::sync::OnceLock<DispatchChecked>,
    /// 测试接缝：命令的有效授权形成并记下之后、交给唯一派发点之前调用（不持有任何锁）。
    #[cfg(test)]
    authorized_seam: std::sync::OnceLock<DispatchChecked>,
    /// 测试接缝：置位期间事件循环在下一个中继事件处停住（模拟宿主迟迟没有处理中继的通知）。
    #[cfg(test)]
    relay_events_held: watch::Sender<bool>,
    /// 测试接缝：审批的期限。
    #[cfg(test)]
    approval_ttl: Mutex<std::time::Duration>,
    /// 测试接缝：写前基线读取文件后、复核版本前调用，复用 capture 的 after_read 窗口。
    #[cfg(test)]
    baseline_after_read: std::sync::OnceLock<BaselineAfterRead>,
    /// 测试接缝：文件写入已采集基线，尚未核对和封存。
    #[cfg(test)]
    file_baseline_captured: std::sync::OnceLock<FileBaselineCaptured>,
    /// 测试接缝：检查点保留的期限与容量（票 127），不真的写 5 GB。
    #[cfg(test)]
    checkpoint_limits: std::sync::OnceLock<crate::checkpoint_retention::Limits>,
    #[cfg(test)]
    drive_exit: Arc<crate::test_support::ExitTaskState>,
    #[cfg(test)]
    answer_exit: Mutex<Option<Arc<crate::test_support::ExitTaskState>>>,
    /// 测试接缝：排队项刚通过 `claiming` CAS、尚未进入 `starting` 前触发（取消/启动竞态确定性验证；票 173）。
    #[cfg(test)]
    pub(super) queue_claim_seam: QueueSeam,
    /// 测试接缝：排队项刚进入 `starting` CAS、尚未 `dispatch_starting_queue_item` 前触发（票 173）。
    #[cfg(test)]
    pub(super) queue_starting_seam: QueueSeam,
    /// 测试接缝：唤醒核对窗上限（生产单源常量 `WAKE_RECONCILE_WINDOW = 5s`，票 175）。
    #[cfg(test)]
    pub(super) wake_reconcile_window: Mutex<std::time::Duration>,
}

#[cfg(test)]
type QueueSeam = std::sync::OnceLock<Box<dyn Fn(&str) + Send + Sync>>;

#[cfg(test)]
type DispatchChecked = Box<dyn Fn(&ToolKey) + Send + Sync>;

#[cfg(test)]
type BaselineAfterRead = Arc<dyn Fn(&std::path::Path) + Send + Sync>;

#[cfg(test)]
type FileBaselineCaptured = Box<dyn Fn(&baseline::Capture) + Send + Sync>;

/// 一次 Run 受理核对通过后的目标 Workspace 上下文（票 148）。
struct UsableWorkspace {
    id: String,
    root: String,
    identity: Option<durio_platform::DirectoryIdentity>,
    instructions_disabled: bool,
    siblings: Vec<turn_context::SiblingWorkspace>,
}

/// 继续的 Task：它的身份与准备历史时读到的最后一个 Turn（票 60）。
struct Continued {
    task_id: String,
    last_turn: String,
}

/// 一次派发所需的全部前提：模型服务与 Gateway 声明的 Pi Provider。
struct Route<'a> {
    service: &'a ModelService,
    provider: &'a AgentProvider,
}

/// 暂停恢复检测到磁盘漂移后，所有在恢复前（`model_request.seq <= through_model_seq`）提出的待执行工具调用均失效（票 172）。
#[derive(Debug, Clone)]
pub(super) struct DriftInvalidation {
    pub(super) through_model_seq: i64,
    pub(super) note: String,
}

/// 执行中的 Run：累计输出、含本 Run token 的脱敏器、Workspace 及其写入范围、本 Run 打开的 Change Batch
/// 持有的写入归属、按需拉起的执行监督器、工具输出读取 token 与在途的读取。
struct LiveRun {
    output: String,
    redactor: Redactor,
    workspace_id: String,
    workspace_root: String,
    write_scope: WriteScope,
    write: WriteSlot,
    supervisor: SupervisorSlot,
    tool_output_token: String,
    reads: Vec<tokio::task::AbortHandle>,
    /// Gateway 事件流在宿主侧的位置。
    events: EventStream,
    /// 受理时选用的设置修订所属的模型服务（票 70）；开发接缝为 None。撤权时据此停止依赖它的 Run。
    service_id: Option<i64>,
    /// 本 Run 启动时冻结的 `.durio/rules/*.md` 规则快照、独立 32 KiB 预算与并发去重状态机（票 156）。
    rules: Arc<crate::instructions::RunRuleTracker>,
    /// 本 Run 的单调派发代次（票 172）：暂停边界冻结旧代次，恢复推进至 `epoch + 1`。
    dispatch_epoch: u64,
    /// 暂停后排队重新取得裸 `WriteLease` 的可撤销预约句柄（票 172）。
    resume_reservation: Option<ReservationHandle>,
    /// 暂停到达边界时捕获的 Workspace 与已批准资源磁盘指纹（票 172），供恢复后重验磁盘变化。
    pause_snapshot: Option<pause::PauseDiskSnapshot>,
    /// 恢复期检测到磁盘漂移后的重规划边界：所有由 `seq <= through_model_seq` 提出的工具调用登记后立即以未执行拒绝（票 172）。
    drift_invalidation: Option<DriftInvalidation>,
    /// 恢复流程已认领并发槽位但 `commit_resume` 尚未移除暂停记录期间为真，防止超发并发槽位（票 173）。
    resuming_slot_claimed: bool,
}

/// 一个执行中 Run 的 Gateway 事件流在宿主侧的位置（票 07、票 19 Q9）：下一个应生效的序号、先到的后续事件，
/// 以及是否仍可确认（确认只代表已提交且连续；记录失败、冲突或缺口之后不再确认）。
struct EventStream {
    next: u64,
    held: std::collections::BTreeMap<u64, RunEvent>,
    acks_stopped: bool,
    /// 对端在当前或先前 `Pong` 中回报过的最高已发序号（单调不减，防乱序／回退 Pong 误清缺口；票 175）。
    peer_high_water: u64,
    /// 已通过上界核对记录过缺口的最大序号，避免停 ACK 后后续 `Pong` 反复刷写重复缺口（票 175）。
    reported_gap_through: u64,
}

type SequencedEvent = (u64, RunEvent);
type SkippedEvents = (u64, Vec<SequencedEvent>, Option<u64>);

impl EventStream {
    fn new() -> Self {
        Self {
            next: 1,
            held: Default::default(),
            acks_stopped: false,
            peer_high_water: 0,
            reported_gap_through: 0,
        }
    }

    fn observe_peer_high_water(&mut self, seq: u64) {
        if seq > self.peer_high_water {
            self.peer_high_water = seq;
        }
    }

    /// 收到序号 `seq` 的事件（已记入核心库）：返回此刻按序可以生效的事件，以及仍要等待的缺失序号
    /// （每个先到的事件都为它计时一次；先到期的那次生效，其余到期时已不在等它）。
    /// 早于下一个应生效序号的事件（落在已记为缺口的范围内）迟到，不生效。
    fn receive(&mut self, seq: u64, event: RunEvent) -> (Vec<SequencedEvent>, Option<u64>) {
        if seq < self.next {
            return (Vec::new(), None);
        }
        self.held.insert(seq, event);
        let ready = self.release();
        (ready, self.waiting_for())
    }

    /// 放弃等待 `missing`：跳到已到的下一个事件。返回跳过的最后一个序号、随之可以生效的事件与接着要等的序号；
    /// 已补齐或已不在等它时为 None。
    fn skip_missing(&mut self, missing: u64) -> Option<SkippedEvents> {
        if self.next != missing {
            return None;
        }
        let first = *self.held.keys().next()?;
        self.next = first;
        self.acks_stopped = true;
        let ready = self.release();
        Some((first - 1, ready, self.waiting_for()))
    }

    fn release(&mut self) -> Vec<SequencedEvent> {
        let mut ready = Vec::new();
        while let Some(event) = self.held.remove(&self.next) {
            ready.push((self.next, event));
            self.next += 1;
        }
        ready
    }

    /// 还有先到的事件时，缺的是下一个应生效的序号。
    fn waiting_for(&self) -> Option<u64> {
        (!self.held.is_empty()).then_some(self.next)
    }

    /// 仍缺的序号段（到最后一个已到的事件为止）。
    fn missing(&self) -> Vec<(u64, u64)> {
        let mut from = self.next;
        let mut ranges = Vec::new();
        for &seq in self.held.keys() {
            if seq > from {
                ranges.push((from, seq - 1));
            }
            from = seq + 1;
        }
        ranges
    }

    fn stop_acks(&mut self) {
        self.acks_stopped = true;
    }

    fn acked(&self) -> Option<u64> {
        (!self.acks_stopped && self.next > 1).then(|| self.next - 1)
    }

    /// 已连续入库的事件最大序号（即使因缺口停发 ACK，仍保留已落盘前缀，防止上界核对退化为从 1 起重报缺口）。
    fn ingested_prefix(&self) -> u64 {
        self.next.saturating_sub(1)
    }

    fn reported_gap_through(&self) -> u64 {
        self.reported_gap_through
    }

    fn mark_gap_reported(&mut self, through: u64) {
        if through > self.reported_gap_through {
            self.reported_gap_through = through;
        }
    }
}

impl LiveRun {
    /// 撤销读取资格时收束在途读取（连接随之关闭，Gateway 读不到完整内容）。
    fn end_reads(&mut self) {
        self.reads.drain(..).for_each(|read| read.abort());
    }
}

type SupervisorSlot = Arc<OnceCell<Result<Arc<Supervisor>, String>>>;

/// 结算失败持锁未决的写入归属包装（票 172）：若 Run 在重结成功前结束或停止，析构时把 `WriteLease` 转入
/// `unsettled_leases`，绝不静默释放给排队者。
pub(super) struct SettleFailedLease {
    lease: Option<WriteLease>,
    unsettled_leases: Arc<Mutex<Vec<WriteLease>>>,
}

impl SettleFailedLease {
    pub(super) fn new(lease: WriteLease, unsettled_leases: Arc<Mutex<Vec<WriteLease>>>) -> Self {
        Self {
            lease: Some(lease),
            unsettled_leases,
        }
    }

    pub(super) fn take(&mut self) -> Option<WriteLease> {
        self.lease.take()
    }
}

impl Drop for SettleFailedLease {
    fn drop(&mut self) {
        if let Some(lease) = self.lease.take() {
            unpoisoned(&self.unsettled_leases).push(lease);
        }
    }
}

/// 本 Run 的写入归属状态（票 172）：严格区分无归属、裸 `WriteLease`（暂停恢复后、下次实际写入前）、
/// 开放 `ChangeBatch` 以及批次结算失败持锁未决态。
#[derive(Default)]
pub(super) enum WriteState {
    #[default]
    None,
    Bare(WriteLease),
    Open(HeldBatch),
    SettleFailed {
        lease: SettleFailedLease,
        batch_id: String,
        detail: String,
    },
}

/// 本 Run 的写入归属槽。ToolCall 执行期间也持有它的克隆；Run 结束或暂停结算时由原子状态机收束。
type WriteSlot = Arc<tokio::sync::Mutex<WriteState>>;

type Notify = Arc<dyn Fn(UiEvent) + Send + Sync>;

/// 本 Run 打开的、基线完整的批次持有的写入归属。最后一个持有者丢弃它（写入者收束：Run 已结束、在途命令都有了
/// 结局）时，先捕获并记下批次结果并标记该批次 `released`（[`review::record_result_and_release_typed`]），
/// 成功后再释放写入归属；任何结算失败（含写库、盘满、捕获失败）均保留写入归属占用，绝不释放给排队者（票 171、票 172）。
pub(super) struct HeldBatch(Option<Settle>);

struct Settle {
    completion: Arc<completion::Completion>,
    lease: WriteLease,
    unsettled_leases: Arc<Mutex<Vec<WriteLease>>>,
    store: Arc<Mutex<CoreStore>>,
    blobs: Arc<BlobStore>,
    batch_id: String,
    run_id: String,
    secrets: Redactor,
    notify: Notify,
}

impl Settle {
    fn record(self) {
        let recorded = review::record_result_and_release_typed(
            &self.store,
            &self.blobs,
            &self.batch_id,
            &self.secrets,
        );
        match recorded {
            Ok(()) => drop(self.lease),
            Err(err) => {
                let problem = format!(
                    "Change Batch {} 的结果没有记下，已保留写入归属：{}",
                    self.batch_id, err.detail
                );
                eprintln!("[durio] {problem}");
                self.completion.record_problem(problem);
                // 任何结算失败（写库／盘满／捕获失败）均保留写入归属占用，绝不释放给排队者（票 171、票 172）。
                unpoisoned(&self.unsettled_leases).push(self.lease);
            }
        }
        (self.notify)(UiEvent::RunChanged(RunChanged {
            run_id: self.run_id,
        }));
    }
}

impl Drop for HeldBatch {
    /// 捕获要读整个 Workspace：在运行时内放到阻塞线程池；运行时之外（应用退出时）就地完成。
    fn drop(&mut self) {
        let Some(settle) = self.0.take() else {
            return;
        };
        match tokio::runtime::Handle::try_current() {
            Ok(runtime) => {
                let completion = settle.completion.clone();
                completion.keep(
                    "Change Batch 结果记录",
                    runtime.spawn_blocking(move || settle.record()),
                    false,
                );
            }
            Err(_) => settle.record(),
        }
    }
}

type ToolKey = (String, String);

/// 派发资格的共享事实，宿主与中继共用：ToolCall 生命周期与 Run 的缺口。`tools` 的锁即派发锁。
#[derive(Default)]
struct DispatchGate {
    /// 宿主收到、尚未回复的 ToolCall，按 (Run, Provider 调用标识)：从收到请求起就记得取消。
    tools: Mutex<HashMap<ToolKey, ToolLife>>,
    /// 已因缺口停止的 Run（缺口可能未能写入核心库）。
    gaps: Mutex<HashMap<String, String>>,
    /// 用户已请求停止的 Run 与原因（票 59；停止请求可能未能写入核心库）。
    stops: Mutex<HashMap<String, String>>,
    /// 已撤销的补充授权来源（[`source_key`]，票 59）：依赖其中任何一个的 ToolCall 不再交出。
    revoked: Mutex<HashSet<String>>,
    /// 有未结束暂停的 Run 与其派发屏障状态（票 58、票 172）；只在派发锁内改变。
    pauses: Mutex<HashMap<String, pause::PauseGate>>,
}

impl DispatchGate {
    /// 让 Run 停止派发的转换（记下缺口、移出执行中的 Run）只在此锁内生效：持派发锁（`tools`）完成，
    /// 与 [`RunManager::dispatch`] 的「核对＋入队」互斥。转换返回之后不会再有命令入队；在它之前入队的命令
    /// 按真实结局记录。转换先于缺口或结束状态写入核心库，用户看到 Run 已停止时不会再有命令入队。
    /// 锁序：`tools` → `live`／`gaps`（`live` → `gaps`／核心库另见读取路径）；持有 `live`、`gaps`、
    /// 核心库或中继端点表时不取 `tools`，锁内不 await、不读写 Blob。
    fn locked<T>(&self, transition: impl FnOnce() -> T) -> T {
        let _dispatching = unpoisoned(&self.tools);
        transition()
    }

    /// 记下缺口即撤销该 Run 的派发资格；宿主与中继检测到的缺口都经这里生效。
    fn revoke_for_gap(&self, run_id: &str, detail: &str) {
        self.locked(|| unpoisoned(&self.gaps).insert(run_id.to_owned(), detail.to_owned()));
    }
}

/// 一次 ToolCall 从收到请求到回复 Provider 的生命周期。
#[derive(Default)]
struct ToolLife {
    git: Option<git_effects::Observation>,
    /// Provider 已请求停止（任何阶段收到都记下）。
    cancelled: bool,
    /// 已交给执行监督器的命令。
    exec: Option<(Arc<Supervisor>, u64)>,
    /// 宿主为何要求停止它（票 59）：记下第一个原因；与 Provider 的停止请求、实际结局都分开。
    host_stop: Option<String>,
    /// 交出前形成的有效授权中默认范围之外部分的来源（[`source_key`]）。
    sources: Vec<String>,
    /// 停在可继续边界上（票 58，[`pause::Parked`]）：等审批、等继续，或结果已记下等交还。
    parked: bool,
    /// 文件工具 ToolCall 的步骤进度（票 61）；shell 命令没有。
    file: Option<files::FileCall>,
    /// 该 ToolCall 收到时的派发代次（票 172）。
    dispatch_epoch: u64,
    /// 该 ToolCall 收到时的断联观测代次（票 175：经历失联观测态后拒绝旧代次缓冲调用）。
    disconnect_epoch: u64,
    /// 当前步结果是否已写入核心库、仅停在交还前门禁（票 172）。
    result_recorded: bool,
    /// 暂停期间磁盘版本变化导致该暂停前旧调用失效的说明（票 172）。
    invalidated_by_drift: Option<String>,
    /// 提出该 ToolCall 的 ModelRequest 单调序号（票 172 恢复重验核对用）。
    proposed_model_seq: Option<i64>,
}

impl ToolLife {
    /// 宿主要求停止它：记下原因；已交出的命令先协作、宽限期满再强制终止（监督器只接受第一次停止）。
    fn stop(&mut self, why: &str) {
        self.host_stop.get_or_insert_with(|| why.to_owned());
        if let Some((supervisor, exec_id)) = &self.exec {
            supervisor.stop(*exec_id, STOP_GRACE);
        }
    }
}

/// 补充授权来源的键：撤销按它生效（规则按规则身份，与之后的版本无关）。
fn source_key(source: &AccessSource) -> String {
    match source {
        AccessSource::Approval { approval_id } => format!("批准 {approval_id}"),
        AccessSource::Rule { rule_id, .. } => format!("规则 {rule_id}"),
        AccessSource::Job { job_id } => format!("作业 {job_id}"),
    }
}

/// Provider 请宿主执行的一次 shell ToolCall，或文件工具 ToolCall 的一步（票 61）。
struct ToolRequest {
    run_id: String,
    call_id: String,
    model_call_id: String,
    /// 记入 ToolCall 的工具。
    tool: &'static str,
    /// 记入 ToolCall 的命令：shell 为命令原文，文件工具为宿主给出的说明。
    command: String,
    /// 命令声明需要的、默认范围之外的资源（票 57）。
    access: Vec<RequestedAccess>,
    /// 模型给出的用途说明（只作展示）。
    purpose: String,
    /// 文件工具的这一步；shell 命令为 None。
    file: Option<files::FileStep>,
    /// 开发服务器工具 `dev_server` 的请求（票 65）；其他工具为 None。
    service: Option<ServiceRequest>,
}

/// 要记下的 ToolCall 结束事实：实际结局、完整输出、Provider 是否请求过停止、宿主为何要求停止，以及命令进程组的
/// 组长与收束结果。
struct ToolFact<'a> {
    git_effects: Option<durio_protocol::git_effects::ToolGitEffects>,
    /// 文件工具的哪一步（序号、是否最后一步）；shell 命令为 None。
    step: Option<(u32, bool)>,
    end: &'a ToolEnd,
    output: Option<&'a str>,
    stop_requested: bool,
    host_stop: Option<String>,
    process: Option<&'a (Option<u32>, ProcessCollection)>,
}

/// 拒绝一次工具输出读取的原因。
enum ReadRefusal {
    /// 不具备资格或请求的不是该 ToolCall 的输出：只拒绝。
    Denied(String),
    /// 无法核对已记录的结果（核心库读取失败）：按缺口停止 Run。
    Undeliverable(String),
}

/// 等待提出 ToolCall 的响应记录为何结束。
enum Waited {
    /// ToolCall 已被取消或 Run 已停止：不执行，也不是记录缺口。
    Halted(String),
    /// 提出它的响应没有可靠记录：按缺口停止 Run。
    Unrecorded(String),
}

/// 已登记、已批准，等待交出的 ToolCall。文件写入最后才封存新基线。
struct PreparedTool {
    tool_call_id: String,
    scope: RunScope,
    redactor: Redactor,
    supervisor: SupervisorSlot,
    /// 拉起执行监督器时用的身份：本 Run；开发服务器的启动是新实例的身份（它有自己的执行监督器，票 65）。
    spawn_as: String,
    /// 命令声明的资源（票 57），交出前再核对。
    declared: Vec<Resource>,
    /// 本次 ToolCall 请求并获准的审批；授权已经覆盖声明资源时没有。
    approval_id: Option<String>,
    write: WriteSlot,
    /// 交给执行监督器的命令：shell 为命令原文，文件动作由宿主生成。
    exec: String,
    file_write: Option<files::FileWrite>,
}

/// 派发点没有交出命令的原因。
enum Undispatched {
    /// ToolCall 不能再继续（[`RunManager::halted`]）。
    Halted(String),
    /// Run 已暂停（票 58）：等用户继续后重新核对再交出。
    Paused,
    /// 系统休眠或唤醒核对中（票 175）：在派发边界停驻等待核对完成，不伪造暂停或失败。
    PowerGated,
}

/// 已登记、可以执行的 ToolCall。
struct ReadyTool {
    tool_call_id: String,
    workspace_root: RegisteredRoot,
    redactor: Redactor,
    supervisor: Arc<Supervisor>,
    /// 宿主为该命令构造的环境与有效授权。
    authorized: Authorized,
    /// 与实际授权、Verification 证据来自同一次工具链核对。
    toolchain: CheckedToolchain,
    /// 声明的对象及随这份授权带入的临时批准对象，含未重新声明的资源。
    resources: Vec<Resource>,
    /// 其中默认范围之外的部分及来源。
    access: Vec<GrantedAccess>,
    /// 命令执行期间持有本 Run 的写入归属；收束未确认时一直持有到核对为止。
    write: WriteSlot,
}

/// 记下结局所需的 ToolCall 身份与脱敏器。
struct Done<'a> {
    tool_call_id: &'a str,
    redactor: &'a Redactor,
}

impl ReadyTool {
    fn as_done(&self) -> Done<'_> {
        Done {
            tool_call_id: &self.tool_call_id,
            redactor: &self.redactor,
        }
    }

    fn check_resources(&self) -> Result<(), String> {
        drop(self.workspace_root.open().map_err(|why| why.to_string())?);
        let root = std::path::Path::new(&self.workspace_root.path);
        if let Some(changed) = self
            .resources
            .iter()
            .find(|r| !approvals::still_same(r, root))
        {
            return Err(format!(
                "资源 {} 已变化",
                self.redactor.redact(&changed.requested)
            ));
        }
        Ok(())
    }
}

/// 收束未确认的一条命令：所属 Run、ToolCall、可核对的进程组（身份不明时为 None），以及是否已强制终止过。
struct Unsettled {
    run_id: String,
    tool_call_id: String,
    group: Option<u32>,
    forced: bool,
}

/// 准备中的 ToolCall 所属 Run 的范围：形成授权与核对资源所需。
struct RunScope {
    workspace_id: String,
    workspace_root: RegisteredRoot,
}

#[derive(PartialEq, Eq)]
struct CheckedToolchain {
    basis: ExecutionBasis,
    tools: Vec<ToolCandidate>,
}

/// 此刻的有效授权：命令的环境与授权，以及其中默认范围之外的部分及来源。
struct Effective {
    authorized: Authorized,
    access: Vec<GrantedAccess>,
    approved: Vec<Resource>,
}

impl RunManager {
    pub async fn start(deps: RunDeps) -> std::io::Result<Arc<Self>> {
        // 必要恢复记录没有可靠提交时，不开放一个没有恢复写入占用的执行管理器。
        let left = recovery::last_records(&deps.store)?;
        let (area, storage_full, quarantine) = {
            let locked = CoreStore::lock(&deps.store).map_err(std::io::Error::other)?;
            (
                locked.area().clone(),
                locked.storage_full(),
                locked.quarantine(),
            )
        };
        let (relay_tx, relay_events) = mpsc::unbounded_channel();
        let gate = Arc::new(DispatchGate::default());
        let execution_gate = deps.gateway.execution_gate().clone();
        let relay = Relay::start(RelayDeps {
            lifecycle: deps.supervisors.lifecycle.clone(),
            execution_gate: execution_gate.clone(),
            store: deps.store.clone(),
            blobs: deps.blobs.clone(),
            sources: deps.model.clone(),
            events: relay_tx,
            halt: {
                let gate = gate.clone();
                Box::new(move |run_id, detail| gate.revoke_for_gap(run_id, detail))
            },
            retry: deps.retry,
        })
        .await?;
        let status = deps.gateway.status();
        let manager = Arc::new(Self {
            completion: Arc::default(),
            area,
            store: deps.store,
            storage_full,
            quarantine,
            blobs: deps.blobs,
            sources: deps.model,
            relay,
            drive: Mutex::new(None),
            gateway: deps.gateway,
            live: Mutex::new(HashMap::new()),
            gate,
            execution_gate,
            reconcile_pong_tx: watch::channel(None).0,
            wake_reconcile_abort: Mutex::new(None),
            queue: Mutex::default(),
            queue_wakeup: watch::channel(0).0,
            supervisors: deps.supervisors,
            toolchain: deps.toolchain,
            writes: deps.writes,
            buffers: deps.buffers,
            busy: Default::default(),
            terminals: deps.terminals,
            progress: watch::channel(0).0,
            notify: Arc::from(deps.notify),
            runtime: tokio::runtime::Handle::current(),
            unsettled: Arc::default(),
            settling_processes: Arc::default(),
            unsettled_leases: Arc::default(),
            recovered_holds: Arc::default(),
            #[cfg(test)]
            resume_lease_acquired: Mutex::new(None),
            #[cfg(test)]
            pause_settle_in_flight: Mutex::new(None),
            #[cfg(test)]
            release_committed: Default::default(),
            #[cfg(test)]
            tamper_relay_token: Default::default(),
            #[cfg(test)]
            dispatch_checked: Default::default(),
            #[cfg(test)]
            authorized_seam: Default::default(),
            #[cfg(test)]
            relay_events_held: watch::channel(false).0,
            #[cfg(test)]
            approval_ttl: Mutex::new(std::time::Duration::from_secs(30)),
            #[cfg(test)]
            baseline_after_read: Default::default(),
            #[cfg(test)]
            file_baseline_captured: Default::default(),
            #[cfg(test)]
            checkpoint_limits: Default::default(),
            #[cfg(test)]
            drive_exit: Arc::default(),
            #[cfg(test)]
            answer_exit: Mutex::new(None),
            #[cfg(test)]
            queue_claim_seam: Default::default(),
            #[cfg(test)]
            queue_starting_seam: Default::default(),
            #[cfg(test)]
            wake_reconcile_window: Mutex::new(crate::execution_gate::WAKE_RECONCILE_WINDOW),
        });
        manager.recover(left).await?;
        let drive = tokio::spawn(manager.clone().drive(
            deps.frames,
            deps.tool_reads,
            relay_events,
            status,
        ));
        #[cfg(test)]
        manager.drive_exit.register(&drive);
        *unpoisoned(&manager.drive) = Some(drive);
        Ok(manager)
    }

    /// 应用退出：不再拉起执行监督器，移除其控制 socket。
    pub fn close_supervisors(&self) {
        self.supervisors.close();
    }

    pub(crate) async fn supervisor_completion(&self) -> crate::supervisor::SupervisorReport {
        self.supervisors.wait_completion().await
    }

    pub(crate) async fn relay_completion(&self, force: bool) -> Vec<String> {
        self.relay.close(force).await
    }

    pub(crate) async fn wait_drive(&self, force: bool) -> Vec<String> {
        let task = unpoisoned(&self.drive).take();
        let Some(task) = task else {
            return Vec::new();
        };
        if force && !task.is_finished() {
            task.abort();
            *unpoisoned(&self.drive) = Some(task);
            return vec!["Gateway 事件处理退出前结果未确认，已请求取消".into()];
        }
        #[cfg(test)]
        let result = self.drive_exit.wait_actual(task).await;
        #[cfg(not(test))]
        let result = task.await.map_err(|error| error.to_string());
        result
            .err()
            .map(|error| format!("Gateway 事件处理任务没有完成：{error}"))
            .into_iter()
            .collect()
    }

    pub(crate) async fn finish_background(&self, force: bool) -> Vec<String> {
        if force {
            return self.completion.abandon_pending();
        }
        self.completion.close().await
    }

    pub(crate) fn abandon_relay(&self) -> Vec<String> {
        self.relay.abandon_pending()
    }

    pub(crate) fn own_gateway_status_forwarder(&self, task: tokio::task::JoinHandle<()>) {
        self.keep_work("Gateway 状态转发", task, false);
    }

    fn keep_work(
        &self,
        label: &'static str,
        task: tokio::task::JoinHandle<()>,
        observation: bool,
    ) -> tokio::task::AbortHandle {
        self.completion.keep(label, task, observation)
    }

    fn blocking_work<T: Send + 'static>(
        &self,
        label: &'static str,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> tokio::sync::oneshot::Receiver<T> {
        let (answer, result) = tokio::sync::oneshot::channel();
        let task = self.runtime.spawn_blocking(move || {
            let _ = answer.send(work());
        });
        self.keep_work(label, task, false);
        result
    }

    #[cfg(test)]
    pub(crate) fn hold_drive_on_status_close_for_test(&self) -> crate::test_support::ExitTaskProbe {
        self.drive_exit.arm()
    }

    #[cfg(test)]
    pub(crate) fn hold_next_tool_result_for_test(&self) -> crate::test_support::ExitTaskProbe {
        crate::test_support::ExitTaskState::arm_next(&self.answer_exit)
    }

    pub(crate) fn exit_record_problems(&self) -> Vec<String> {
        let store = match self.store() {
            Ok(store) => store,
            Err(error) => return vec![error],
        };
        [
            (store.has_unsettled_processes(), "仍有执行资源收束未确认"),
            (
                store.has_unknown_model_attempts(),
                "仍有模型尝试的实际结果未确认",
            ),
        ]
        .into_iter()
        .filter_map(|(result, pending)| match result {
            Ok(false) => None,
            Ok(true) => Some(pending.to_owned()),
            Err(error) => Some(format!("无法核对退出资源：{error}")),
        })
        .collect()
    }

    /// 单源磁盘空间不足门禁（供队列入队/启动入口 `#173` 及宿主复用；票 171）。
    #[allow(dead_code)]
    pub(crate) fn storage_full(&self) -> &Arc<crate::storage_gate::StorageFullGate> {
        &self.storage_full
    }

    pub(crate) fn preflight_run_volumes(
        &self,
        workspace_root: &std::path::Path,
    ) -> Result<(), String> {
        self.storage_full.preflight(&[
            (
                self.area.root(),
                durio_protocol::app::StorageVolumeRole::AppData,
            ),
            (
                workspace_root,
                durio_protocol::app::StorageVolumeRole::Workspace,
            ),
        ])
    }

    pub fn readiness(&self) -> RunReadiness {
        let status = self.gateway.status().borrow().status.clone();
        let model = self.model_now();
        let corrupt_halt = self
            .store()
            .is_ok_and(|s| s.is_corrupt_halted())
            .then(|| crate::store::STORE_CORRUPT_WRITE_HALT_MSG.to_owned());
        let blocked = corrupt_halt
            .or_else(|| self.storage_full.blocking_message_if_active())
            .or_else(|| self.execution_gate.blocking_reason())
            .or_else(|| route(&model, &status).err())
            .or_else(|| self.execution_basis().err());
        RunReadiness {
            blocked,
            isolation: self.supervisors.isolation(),
            model_service: model.ok().flatten().map(|m| m.view),
        }
    }

    /// 新 Run 此刻会选用的模型服务（票 70）：按此刻的来源、最新设置修订与服务的使用状态，读取一次凭证。
    fn model_now(&self) -> Result<Option<ModelService>, String> {
        let saved = self
            .store()
            .and_then(|s| s.model_settings().map_err(|e| e.to_string()));
        crate::model_service::select(&self.sources, saved).service
    }

    /// 用户变更模型服务的使用状态（票 70、票 171）。正常情况下状态先记入核心库与账本；
    /// 撤权／删除若因满盘无法耐久写入，仍立即写入本地不可绕过撤权隔离（封住内存读取与中继发送边界）、
    /// 停止依赖该服务的进行中 Run，并诚实报告耐久写入失败。
    pub fn change_model_service(
        self: &Arc<Self>,
        change: ModelServiceChange,
    ) -> Result<Vec<String>, String> {
        if change == ModelServiceChange::Enable {
            self.storage_full.preflight_app_data()?;
        }
        let current = self
            .store()?
            .model_settings()
            .map_err(|e| format!("读取模型服务设置失败：{e}"))?;
        let ledger = crate::ledger::Ledger::new(&self.area);
        let outcome = self
            .store()?
            .change_model_service_with(change, |service_id, change, at| {
                let action = model_service_ledger_action(change);
                match action {
                    Some(action) => self.append_ledger_observing(
                        &ledger,
                        &crate::ledger::Entry::ModelServiceRevocation {
                            at,
                            service_id,
                            action,
                        },
                    ),
                    None => Ok(()),
                }
            });
        let changed = match outcome {
            Ok(Ok(saved)) => saved,
            Ok(Err(unchanged)) => {
                return Err(match unchanged {
                    ServiceUnchanged::NotConfigured => "还没有保存模型服务设置".to_owned(),
                    ServiceUnchanged::Deleted => {
                        "模型服务已删除，不能再变更；保存新的设置会建立另一个服务".to_owned()
                    }
                });
            }
            Err(write_err) => {
                if let (Some(action), Some(saved)) = (model_service_ledger_action(change), current)
                    && saved.state != durio_protocol::app::ModelServiceState::Deleted
                {
                    return Err(self.seal_unpersisted_model_revocation(
                        saved.service_id,
                        action,
                        &write_err,
                    ));
                }
                return Err(format!("使用状态没能记下，未生效：{write_err}"));
            }
        };
        match change {
            ModelServiceChange::Enable => {
                if let Err(q_err) = self
                    .quarantine
                    .try_clear_model_service_durable(changed.service_id)
                {
                    self.storage_full.observe_io_error(
                        &q_err,
                        self.area.root(),
                        durio_protocol::app::StorageVolumeRole::AppData,
                        "清除本地撤权隔离标记失败",
                    );
                    return Err(format!(
                        "模型服务处于本地撤权隔离态，未能耐久清除隔离标记，已拒绝重新启用：{q_err}"
                    ));
                }
                self.wake_queue_scheduler();
            }
            ModelServiceChange::Revoke | ModelServiceChange::Delete => {
                if let Err(q_err) = self
                    .quarantine
                    .clear_model_service(changed.service_id, true)
                {
                    self.storage_full.observe_io_error(
                        &q_err,
                        self.area.root(),
                        durio_protocol::app::StorageVolumeRole::AppData,
                        "更新本地撤权隔离标记失败",
                    );
                }
            }
            ModelServiceChange::Disable => {}
        }
        let affected = self.live_runs_for_service(changed.service_id);
        if change == ModelServiceChange::Revoke {
            self.stop_runs_for_service_revocation(&affected);
        }
        self.relay.wake_parked();
        Ok(affected)
    }

    fn append_ledger_observing(
        &self,
        ledger: &crate::ledger::Ledger,
        entry: &crate::ledger::Entry,
    ) -> Result<(), String> {
        ledger.append_typed(entry).map_err(|(kind, detail)| {
            if kind == crate::storage_gate::StorageErrorKind::DiskFull {
                self.storage_full.record_disk_full(
                    durio_protocol::app::StorageFullSource::Enospc,
                    self.area.root(),
                    durio_protocol::app::StorageVolumeRole::AppData,
                    &detail,
                );
            }
            detail
        })
    }

    fn live_runs_for_service(&self, service_id: i64) -> Vec<String> {
        unpoisoned(&self.live)
            .iter()
            .filter(|(_, run)| run.service_id == Some(service_id))
            .map(|(id, _)| id.clone())
            .collect()
    }

    fn stop_runs_for_service_revocation(self: &Arc<Self>, run_ids: &[String]) {
        for run_id in run_ids {
            if let Err(e) = self.stop_for(run_id, SERVICE_REVOKED) {
                let problem = format!("撤权停止 Run {run_id}：{e}");
                eprintln!("[durio] {problem}");
                self.completion.record_problem(problem);
            }
        }
    }

    fn seal_unpersisted_model_revocation(
        self: &Arc<Self>,
        service_id: i64,
        action: crate::ledger::ModelServiceLedgerAction,
        write_err: &str,
    ) -> String {
        let quarantine_note = match self.quarantine.record_model_service(
            service_id,
            action,
            crate::shared::now_millis(),
        ) {
            Ok(()) => "（已落盘本地撤权隔离标记供重启复核）".to_owned(),
            Err(q_err) => {
                self.storage_full.observe_io_error(
                    &q_err,
                    self.area.root(),
                    durio_protocol::app::StorageVolumeRole::AppData,
                    "本地撤权隔离标记写入失败",
                );
                format!(
                    "（本地撤权隔离标记也未能落盘，重启前保持内存封禁且退出保留异常标记：{q_err}）"
                )
            }
        };
        let affected = self.live_runs_for_service(service_id);
        self.stop_runs_for_service_revocation(&affected);
        let msg = format!(
            "模型服务撤权已在内存与发送边界生效并已尝试停止关联 Run{quarantine_note}，但未能耐久写入核心库或账本：{write_err}"
        );
        self.completion.record_problem(msg.clone());
        msg
    }
}

fn model_service_ledger_action(
    change: ModelServiceChange,
) -> Option<crate::ledger::ModelServiceLedgerAction> {
    match change {
        ModelServiceChange::Revoke => Some(crate::ledger::ModelServiceLedgerAction::Revoke),
        ModelServiceChange::Delete => Some(crate::ledger::ModelServiceLedgerAction::Delete),
        ModelServiceChange::Disable | ModelServiceChange::Enable => None,
    }
}

impl RunManager {
    /// 受理一次输入。返回时 Run 已在核心库登记（Accepted）；派发失败也如实记在该 Run 上。
    /// 同一幂等键、同一内容（Workspace、Task、输入、附件与门控决定）此前已受理时返回原 Run 及其已知状态，
    /// 不再创建、准备或派发；同一幂等键用于另一内容是冲突（票 07）。受理前准备 Turn 的上下文（票 60）：
    /// 准备不成（附件不能按原样发送、历史或快照读写失败）时不受理，什么都不发送。
    pub fn start_run(&self, submission: &TurnSubmission) -> Result<RunAcceptance, String> {
        if self.store()?.is_corrupt_halted() {
            return Err(crate::store::STORE_CORRUPT_WRITE_HALT_MSG.to_owned());
        }
        let input = submission.input.trim();
        if input.is_empty() {
            return Err("输入为空".into());
        }
        let key = &submission.idempotency_key;
        if key.is_empty() || key.len() > MAX_IDEMPOTENCY_KEY {
            return Err("提交缺少有效的幂等键".into());
        }
        let content = start_content(submission, input, &self.redactor());
        let receipt = CommandReceipt {
            scope: START_RUN,
            key,
            content_sha256: &content,
        };
        match self.receipted(&receipt)? {
            Some(earlier) => Ok(earlier),
            None => self.accept_new(submission, input, &receipt),
        }
    }

    /// 此前以该回执受理的提交：同内容为原 Run（`replayed`），异内容为冲突；没有时为 None。
    fn receipted(&self, receipt: &CommandReceipt<'_>) -> Result<Option<RunAcceptance>, String> {
        let found = self
            .store()?
            .receipted(receipt)
            .map_err(|e| format!("读取提交记录失败：{e}"))?;
        Ok(match found {
            None => None,
            // 原 Run 或排队项（含已彻底清除场景，票 130／票 173）：告知，不重新派发。
            Some(Receipted::Same(op_id)) => Some(self.receipted_or_queued(op_id)?),
            Some(Receipted::Conflict(run_id)) => Some(RunAcceptance::Conflict { run_id }),
        })
    }

    fn accept_new(
        &self,
        submission: &TurnSubmission,
        input: &str,
        receipt: &CommandReceipt<'_>,
    ) -> Result<RunAcceptance, String> {
        self.storage_full.preflight_app_data()?;
        let admission = self.supervisors.lifecycle.enter()?;
        let workspace_id = submission.workspace_id.as_str();
        let status = self.gateway.status().borrow().status.clone();
        let selected = self.model_now();
        let (
            Route {
                service: model,
                provider,
            },
            target,
        ) = self.admit(&selected, workspace_id, &status)?;
        self.preflight_run_volumes(std::path::Path::new(&target.root))?;
        let identity = target.identity;
        let relay = &self.relay;
        let (continuation, history) = self.history(submission.task_id.as_deref())?;
        let (prepared, plan) = self.prepare_turn(&target, submission, input)?;
        // 按 Workspace 隔离 Provider 私有状态目录（票 19 Q2、票 145），受理前就绪并排除 Time Machine。
        let provider_state_dir = self
            .area
            .provider_dir(&provider.id, workspace_id)
            .map_err(|e| format!("无法准备 Provider 私有状态目录：{e}"))?;
        let provider_state_dir = provider_state_dir
            .to_str()
            .ok_or_else(|| "Provider 私有状态目录路径不是有效的 UTF-8".to_owned())?
            .to_owned();
        let run_id = uuid::Uuid::now_v7().to_string();
        let endpoint = relay.endpoint(&run_id);
        let binding = ProviderBinding {
            service_id: model.upstream().service_id,
            agent_provider: provider.id.clone(),
            sdk_package: provider.sdk_package.clone(),
            sdk_version: provider.sdk_version.clone(),
            adapter_version: provider.adapter_version.clone(),
            model_service: model.view.label.clone(),
            model_id: model.view.model_id.clone(),
            protocol: model.view.protocol.clone(),
            upstream_base_url: model.view.base_url.clone(),
            relay_endpoint: endpoint.clone(),
            credential_source: Some(model.view.credential_source.clone()),
            model_source: Some(model.source.clone()),
            parameters: Some(ModelParameters {
                limits: ADAPTER_LIMITS,
                source: ParameterSource::AdapterDefault,
                rules_version: None,
            }),
        };
        let redacted_input = self.redactor().redact(input);
        let new = NewRun {
            run_id: &run_id,
            workspace_id,
            input: &redacted_input,
            binding: &binding,
        };
        let turn = TurnInput {
            task: continuation.as_ref().map(|c| Continuation {
                task_id: &c.task_id,
                last_turn: &c.last_turn,
            }),
            prompt: Some(&prepared.prompt),
            context: &prepared.records,
            gate_decision: submission.gate_decision.as_deref(),
        };
        let scope = WriteScope::new(&target.root, identity);
        admission.commit(|| {
            // 动作点复检：真正登记新 Run 或入队前再次核验应用数据区与目标 Workspace 所在卷（票 171、票 173）。
            self.preflight_run_volumes(std::path::Path::new(&target.root))?;
            let qs = unpoisoned(&self.queue);
            match self.decide_start_schedule(&qs, &scope)? {
                queue::StartSchedule::Queue { wait_reason } => {
                    let queue_id = uuid::Uuid::now_v7().to_string();
                    let new_queued = crate::store::NewQueuedRun {
                        queue_id: &queue_id,
                        workspace_id,
                        input: &redacted_input,
                        wait_reason: &wait_reason,
                    };
                    let Some(queued) = self.enqueue_once(new_queued, &turn, receipt)? else {
                        return self
                            .receipted(receipt)?
                            .ok_or_else(|| "幂等键已被占用，但读不到原提交".to_owned());
                    };
                    if let (Some(task_id), Some(turn_id)) =
                        (queued.task_id.as_deref(), queued.turn_id.as_deref())
                    {
                        verification::save(&self.store, task_id, turn_id, &plan);
                    }
                    drop(qs);
                    self.emit_queue_changed();
                    return Ok(RunAcceptance::Queued {
                        queue_item: queued,
                        replayed: false,
                    });
                }
                queue::StartSchedule::DispatchNow => {}
            }
            let Some(accepted) = self.accept_once(new, &turn, receipt)? else {
                // 同一键的另一次提交刚刚先受理：按它的回执答复。
                return self
                    .receipted(receipt)?
                    .ok_or_else(|| "幂等键已被占用，但读不到原提交".to_owned());
            };
            verification::save(&self.store, &accepted.task_id, &accepted.turn_id, &plan);
            let token = relay.open_run(&run_id, model.upstream().clone());
            let tool_output_token = mint_token();
            unpoisoned(&self.live).insert(
                run_id.clone(),
                LiveRun {
                    output: String::new(),
                    redactor: self.redactor().with(&token).with(&tool_output_token),
                    workspace_id: workspace_id.to_owned(),
                    workspace_root: accepted.workspace_root.clone(),
                    write_scope: scope,
                    write: WriteSlot::default(),
                    supervisor: SupervisorSlot::default(),
                    tool_output_token: tool_output_token.clone(),
                    reads: Vec::new(),
                    events: EventStream::new(),
                    service_id: model.upstream().service_id,
                    rules: prepared.rules,
                    dispatch_epoch: 1,
                    resume_reservation: None,
                    pause_snapshot: None,
                    drift_invalidation: None,
                    resuming_slot_claimed: false,
                },
            );
            drop(qs);
            let frame = HostFrame::StartRun {
                run_id: run_id.clone(),
                provider: PI_SDK_PROVIDER.into(),
                workspace_root: accepted.workspace_root.clone(),
                provider_state_dir,
                input: prepared.prompt_text,
                context: RunContext {
                    instructions: prepared.instructions,
                    project_facts: prepared.project_facts,
                    history,
                },
                model: Box::new(RunModel {
                    id: model.model_id().to_owned(),
                    api: model.view.protocol.clone(),
                    base_url: endpoint,
                    relay_token: self.token_for_gateway(token),
                    limits: ADAPTER_LIMITS,
                }),
                tool_output_token,
            };
            if let Err(reason) = self.gateway.send(frame) {
                let failed = RunStatus::Failed {
                    stage: RunFailureStage::Dispatch,
                    detail: reason,
                };
                self.end_run(&run_id, &failed, None);
            }
            self.changed(&run_id);
            Ok(RunAcceptance::Accepted {
                run: self.summary(&run_id)?,
                replayed: false,
            })
        })
    }

    /// 这个 Turn 交给 Provider 的上下文（票 60、票 148）与受理前发现的 Verification Plan（票 67，摘要随项目事实交给模型）。
    fn prepare_turn(
        &self,
        target: &UsableWorkspace,
        submission: &TurnSubmission,
        input: &str,
    ) -> Result<(turn_context::Prepared, verification::Draft), String> {
        let root = std::path::Path::new(&target.root);
        let task = submission.task_id.as_deref();
        // 上一个 Turn 之后有改动被拒绝（恢复）时，先告诉 Provider 哪些路径已过时（票 63）；记录的输入不变。
        let notice = restore::provider_notice(&self.store, task)?;
        let sent = notice.map_or_else(|| input.to_owned(), |notice| format!("{notice}\n\n{input}"));
        let redactor = self.redactor();
        let (global_instructions, file_overrides) = {
            let store = self.store()?;
            let global = store
                .global_instructions()
                .map_err(|e| format!("读取全局指令失败：{e}"))?;
            let overrides = store
                .workspace_instruction_overrides(&target.id)
                .map_err(|e| format!("读取说明文件开关失败：{e}"))?;
            (global, overrides)
        };
        let plan = verification::draft_with_options(
            &self.store,
            root,
            task,
            input,
            &redactor,
            !target.instructions_disabled,
            &file_overrides,
        )?;
        let prepared = turn_context::prepare_in_project(
            turn_context::TargetContext {
                workspace_id: Some(&target.id),
                root,
                instructions_disabled: target.instructions_disabled,
                global_instructions: Some(&global_instructions),
                file_overrides: Some(&file_overrides),
                siblings: &target.siblings,
                known_secrets: Some(self.sources.known_secrets()),
            },
            &sent,
            &submission.attachments,
            &redactor,
            &self.blobs,
            Some(&verification::brief(&plan.items)),
        )?;
        Ok((prepared, plan))
    }

    /// 提交受理事务（Run 与回执）。幂等键已被同键的另一次提交占用时为 None。
    fn accept_once(
        &self,
        new: NewRun<'_>,
        turn: &TurnInput<'_>,
        receipt: &CommandReceipt<'_>,
    ) -> Result<Option<RunSummary>, String> {
        match self.store()?.accept_run_once(new, turn, receipt) {
            Ok(accepted) => Ok(Some(accepted)),
            Err(AcceptError::KeyTaken) => Ok(None),
            Err(refused) => Err(refusal(refused)),
        }
    }

    /// 继续 `task` 时它的身份与最后一个 Turn，以及此前各 Turn 交给 Provider 的用户消息与回复（票 60）。
    /// 用户消息的记录缺失或损坏时不重建历史，不受理（不以输入或别的内容冒充当时发送的消息）。
    fn history(&self, task: Option<&str>) -> Result<(Option<Continued>, Vec<PriorTurn>), String> {
        let Some(task) = task else {
            return Ok((None, Vec::new()));
        };
        let turns = self
            .store()?
            .task_turns(task)
            .map_err(|e| format!("读取任务的历史失败：{e}"))?;
        let last = turns.last().ok_or(UNKNOWN_TASK)?.turn_id.clone();
        let history = turns
            .into_iter()
            .map(|turn| self.prior_turn(turn))
            .collect::<Result<_, _>>()?;
        let continued = Continued {
            task_id: task.to_owned(),
            last_turn: last,
        };
        Ok((Some(continued), history))
    }

    fn prior_turn(&self, turn: PriorTurnRecord) -> Result<PriorTurn, String> {
        let prompt = match &turn.prompt_blob {
            // 早于票 60 的 Turn 交出的就是输入本身。
            None => turn.input,
            Some(id) => self
                .blobs
                .get_verified(id)
                .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                .map_err(|e| {
                    format!(
                        "无法重建此前的对话：Turn {} 交给模型的用户消息记录缺失或损坏（{e}），未开始新 Run",
                        turn.turn_id
                    )
                })?,
        };
        Ok(PriorTurn {
            prompt,
            reply: turn.reply.filter(|reply| !reply.is_empty()),
        })
    }

    /// 开始新 Run 的前提：派发路径、执行条件（隔离自检与项目工具链）与 Workspace 目录，缺一不受理。
    fn admit<'a>(
        &self,
        model: &'a Result<Option<ModelService>, String>,
        workspace_id: &str,
        status: &'a GatewayStatus,
    ) -> Result<(Route<'a>, UsableWorkspace), String> {
        if let Some(reason) = self.execution_gate.blocking_reason() {
            return Err(reason);
        }
        let route = route(model, status)?;
        self.execution_basis()?;
        Ok((route, self.workspace_usable(workspace_id)?))
    }

    /// 目录不可用（票 22／49）或已软移除（票 148）的 Workspace 不开始新 Run：受理前由宿主核对，不依赖界面禁用。
    /// 返回目标根目录、目录身份、说明文件开关及同项目未移除兄弟 Workspace 列表（供跨根附件与未加载记录使用）。
    fn workspace_usable(&self, workspace_id: &str) -> Result<UsableWorkspace, String> {
        let target = match self
            .store()?
            .run_target_workspace(workspace_id)
            .map_err(|e| format!("读取 Workspace 失败：{e}"))?
        {
            RunTargetLookup::NotFound => return Err("Workspace 不存在".into()),
            RunTargetLookup::Removed => {
                return Err("目标工作目录已从项目移除，未开始新 Run".into());
            }
            RunTargetLookup::Ready(target) => target,
        };
        match crate::workspace::directory_state(&target.workspace.root_path, target.identity) {
            DirectoryState::Available { .. } => {
                let siblings = target
                    .siblings
                    .into_iter()
                    .map(|(ws, identity)| {
                        let available = matches!(
                            crate::workspace::directory_state(&ws.root_path, identity),
                            DirectoryState::Available { .. }
                        );
                        turn_context::SiblingWorkspace {
                            id: ws.id,
                            label: workspace_label(&ws.root_path),
                            root: std::path::PathBuf::from(ws.root_path),
                            available,
                        }
                    })
                    .collect();
                Ok(UsableWorkspace {
                    id: target.workspace.id,
                    root: target.workspace.root_path,
                    identity: target.identity,
                    instructions_disabled: target.instructions_disabled,
                    siblings,
                })
            }
            DirectoryState::Unavailable { problem } => Err(format!(
                "目录不可用，未开始新 Run：{}（{problem:?}）",
                target.workspace.root_path
            )),
        }
    }

    /// 用户对一次越界审批的答复（票 57）。答复与停止都在派发锁内生效：原操作已停止（Provider 取消、Run 停止或
    /// 结束）时仍待批的审批先记为过时，答复不再生效；同一答复重复到达不再生效。答复写不进核心库时不生效。
    pub fn answer_approval(
        &self,
        approval_id: &str,
        decision: &ApprovalDecision,
    ) -> Result<ApprovalAnswer, String> {
        let target = self
            .store()?
            .approval_target(approval_id)
            .map_err(|e| format!("读取审批失败：{e}"))?
            .ok_or("审批不存在")?;
        if matches!(decision, ApprovalDecision::Approve { save_as_rule: true }) && target.keeps {
            return Err("保留为后台作业只对这一个实例生效，不能保存为 Workspace 规则".into());
        }
        let key = (target.run_id, target.provider_call_id);
        let decided = self
            .decide_if_waiting(&key, approval_id, decision)
            .map_err(|e| format!("审批答复没能记下，未生效：{e}"))?
            .ok_or("审批不存在")?;
        self.wake_tools();
        self.changed(&key.0);
        Ok(answer_of(decided))
    }

    /// 在派发锁内：原操作已停止时仍待批的审批先记为过时，再记下答复。
    fn decide_if_waiting(
        &self,
        key: &ToolKey,
        approval_id: &str,
        decision: &ApprovalDecision,
    ) -> Result<Option<(Decided, durio_protocol::app::ApprovalView)>, String> {
        let tools = unpoisoned(&self.gate.tools);
        let halted = self.halted(&tools, key);
        let mut store = self.store()?;
        if let Some(why) = &halted {
            store
                .end_approval(approval_id, ApprovalEnd::Stale(why))
                .map_err(|e| e.to_string())?;
        }
        store
            .decide_approval(approval_id, decision)
            .map_err(|e| e.to_string())
    }

    /// 用户停止一个 Run（票 59）。停止在派发锁内生效：之后不再交出新命令，同一把锁内结束暂停、关闭中继端点（之后的
    /// 模型请求不再发往上游）并记下停止请求；在途命令先协作、宽限期满再强制终止，准备中的命令与待批的审批不再交出。
    /// 再请 Provider 停止，宽限期内它没有结束该 Run 时宿主自己结束。停止请求写不进去时停止照样有效，按缺口显示并
    /// 报错，不返回已受理。重复的请求不再生效；已结束的 Run 没有可停止的执行。
    pub fn stop_run(self: &Arc<Self>, run_id: &str) -> Result<StopAnswer, String> {
        self.stop_for(run_id, USER_STOP)
    }

    /// 以 `reason` 停止 Run（用户停止与撤权共用，票 70），语义同 [`Self::stop_run`]。
    fn stop_for(self: &Arc<Self>, run_id: &str, reason: &str) -> Result<StopAnswer, String> {
        let stopped = {
            let mut tools = unpoisoned(&self.gate.tools);
            if !self.is_live(run_id) {
                None
            } else if unpoisoned(&self.gate.stops)
                .insert(run_id.to_owned(), reason.to_owned())
                .is_some()
            {
                Some(None)
            } else {
                Some(Some(self.begin_stop(&mut tools, run_id, reason)))
            }
        };
        match stopped {
            None => Ok(StopAnswer::Ended {
                run: self.summary(run_id)?,
            }),
            Some(None) => Ok(StopAnswer::Repeated {
                run: self.summary(run_id)?,
            }),
            Some(Some(recorded)) => {
                self.clear_resume_queue_state(run_id);
                let answer = self.after_stop(run_id, reason, recorded);
                self.wake_queue_scheduler();
                answer
            }
        }
    }

    /// 在派发锁内生效一次停止：停止在途命令、结束暂停（票 58）、关闭中继端点，并把停止请求与它结束的暂停记入核心库
    /// （同一事务）。暂停、继续与停止都在这把锁内生效，所以不会有继续落在停止与它的记录之间。返回记录结果。
    fn begin_stop(
        &self,
        tools: &mut HashMap<ToolKey, ToolLife>,
        run_id: &str,
        reason: &str,
    ) -> Result<(), String> {
        tools
            .iter_mut()
            .filter(|(key, _)| key.0 == run_id)
            .for_each(|(_, tool)| tool.stop(reason));
        unpoisoned(&self.gate.pauses).remove(run_id);
        self.cancel_resume_reservation(run_id);
        self.close_endpoint(run_id);
        let mut store = self.store()?;
        store
            .request_run_stop(run_id, reason)
            .map(drop)
            .map_err(|e| e.to_string())
    }

    /// 取消该 Run 仍在排队的恢复 `WriteLease` 预约并递增撤权代次（票 172）；无论在获权前还是获权同拍到达均令预约立即失效。
    fn cancel_resume_reservation(&self, run_id: &str) {
        if let Some(gate) = unpoisoned(&self.gate.pauses).get_mut(run_id) {
            gate.revocation_gen = gate.revocation_gen.saturating_add(1);
        }
        if let Some(run) = unpoisoned(&self.live).get_mut(run_id)
            && let Some(handle) = run.resume_reservation.take()
        {
            handle.cancel();
        }
    }

    /// 取消同一 Workspace 下全部 Run 的排队恢复预约并递增撤权代次（删除 Workspace 规则时，票 172）。
    ///
    /// 锁序不变量：必须先锁 `self.gate.pauses` 再锁 `self.live`，与全局锁序
    /// `self.gate.tools` → `self.gate.pauses` → `self.live` 以及
    /// `self.queue` → `self.gate.pauses` → `self.live`（如 `active_slot_count_locked`）保持一致，
    /// 防止与并发 `execution_occupancy`／调度路径发生 AB-BA 死锁。
    fn cancel_workspace_resume_reservations(&self, workspace_id: &str) {
        let mut pauses = unpoisoned(&self.gate.pauses);
        let mut live = unpoisoned(&self.live);
        for (run_id, run) in live.iter_mut() {
            if run.workspace_id == workspace_id {
                if let Some(gate) = pauses.get_mut(run_id) {
                    gate.revocation_gen = gate.revocation_gen.saturating_add(1);
                }
                if let Some(handle) = run.resume_reservation.take() {
                    handle.cancel();
                }
            }
        }
    }

    /// 停止生效之后：收束在途读取、唤醒准备中的命令、请 Provider 停止并为它的确认计时；停止请求没能记下时按缺口显示。
    fn after_stop(
        self: &Arc<Self>,
        run_id: &str,
        reason: &str,
        recorded: Result<(), String>,
    ) -> Result<StopAnswer, String> {
        if let Some(run) = unpoisoned(&self.live).get_mut(run_id) {
            run.end_reads();
        }
        self.wake_tools();
        let abort = HostFrame::AbortRun {
            run_id: run_id.to_owned(),
            reason: reason.to_owned(),
        };
        if let Err(e) = self.gateway.send(abort) {
            eprintln!("[durio] 无法请 Gateway 停止 Run {run_id}：{e}");
        }
        let (manager, id) = (self.clone(), run_id.to_owned());
        let timer = self.runtime.spawn(async move {
            tokio::time::sleep(PROVIDER_STOP_GRACE).await;
            manager.end_unconfirmed_stop(&id);
        });
        self.keep_work("Provider 停止确认计时", timer, true);
        self.changed(run_id);
        if let Err(e) = recorded {
            let detail = format!("停止请求没能写入核心库：{e}");
            self.record_gap(run_id, &detail);
            return Err(format!("停止已生效（不再派发新动作），但{detail}"));
        }
        Ok(StopAnswer::Stopping {
            run: self.summary(run_id)?,
        })
    }

    /// 停止请求之后 Provider 在宽限期内没有结束该 Run：宿主结束它（之后迟到的事件不再生效）。
    fn end_unconfirmed_stop(&self, run_id: &str) {
        if !self.is_live(run_id) {
            return;
        }
        let secs = PROVIDER_STOP_GRACE.as_secs();
        let status = RunStatus::Aborted {
            detail: format!("Provider 未在 {secs} 秒内确认停止，宿主已结束该 Run"),
        };
        self.end_run(run_id, &status, None);
        self.changed(run_id);
    }

    /// 用户撤销一次批准（票 59、票 171）：在派发锁内记下撤销并使它不再授权，依赖它的在途命令随即停止；
    /// 即使满盘导致核心库或账本写入失败，也立即封住内存授权与派发边界、写入本地不可绕过撤权隔离并停止依赖执行，
    /// 同时诚实报告耐久写入失败。
    pub fn revoke_approval(&self, approval_id: &str) -> Result<ApprovalAnswer, String> {
        let target = self
            .store()?
            .approval_target(approval_id)
            .map_err(|e| format!("读取审批失败：{e}"))?
            .ok_or("审批不存在")?;
        let mut revoked_effect = false;
        let outcome = {
            let mut tools = unpoisoned(&self.gate.tools);
            let ledger = crate::ledger::Ledger::new(&self.area);
            let (was_approved, res) = {
                let mut store = self.store()?;
                let was_approved = matches!(
                    store
                        .approval(approval_id)
                        .map_err(|e| format!("读取审批状态失败：{e}"))?,
                    Some(v)
                        if matches!(v.state, durio_protocol::app::ApprovalState::Approved { .. })
                );
                let res = store.revoke_approval_with(approval_id, |at| {
                    self.append_ledger_observing(
                        &ledger,
                        &crate::ledger::Entry::ApprovalRevocation {
                            at,
                            approval_id: approval_id.to_owned(),
                        },
                    )
                });
                (was_approved, res)
            };
            match res {
                Ok(Some(decided)) => {
                    if decided.0 == Decided::Applied {
                        self.quarantine.clear_approval(approval_id);
                        self.seal_approval_revocation(&mut tools, approval_id, &target);
                        revoked_effect = true;
                    }
                    Ok(decided)
                }
                Ok(None) => Err("审批不存在".to_owned()),
                Err(write_err) if was_approved => {
                    let note = match self
                        .quarantine
                        .record_approval(approval_id, crate::shared::now_millis())
                    {
                        Ok(()) => "（已落盘本地撤权隔离标记供重启复核）".to_owned(),
                        Err(q_err) => {
                            self.storage_full.observe_io_error(
                                &q_err,
                                self.area.root(),
                                durio_protocol::app::StorageVolumeRole::AppData,
                                "本地撤权隔离标记写入失败",
                            );
                            format!("（本地撤权隔离标记也未能落盘，退出将保留异常标记：{q_err}）")
                        }
                    };
                    self.seal_approval_revocation(&mut tools, approval_id, &target);
                    revoked_effect = true;
                    let msg = format!(
                        "审批撤销已在内存与派发边界生效并已尝试停止依赖执行{note}，但未能耐久写入核心库或账本：{write_err}"
                    );
                    self.completion.record_problem(msg.clone());
                    Err(msg)
                }
                Err(write_err) => Err(format!("撤销没能记下，未生效：{write_err}")),
            }
        };
        if revoked_effect {
            self.clear_resume_queue_state(&target.run_id);
            self.wake_queue_scheduler();
        }
        self.wake_tools();
        self.changed(&target.run_id);
        outcome.map(answer_of)
    }

    fn seal_approval_revocation(
        &self,
        tools: &mut HashMap<ToolKey, ToolLife>,
        approval_id: &str,
        target: &crate::store::ApprovalTarget,
    ) {
        let source = source_key(&AccessSource::Approval {
            approval_id: approval_id.to_owned(),
        });
        // 它所批准的那个操作依赖它：即使还没形成授权（例如暂停时停在批准之后），也不再交出（票 58）。
        let asked = (target.run_id.clone(), target.provider_call_id.clone());
        if let Some(tool) = tools.get_mut(&asked) {
            tool.sources.push(source.clone());
        }
        self.revoke_source(tools, source);
        self.cancel_resume_reservation(&target.run_id);
        self.terminals.revoke_approval(approval_id);
    }

    /// 用户删除一条 Workspace 规则（票 59、票 171）：在派发锁内记下删除并使它不再授权，依赖它的在途命令与终端随即停止；
    /// 即使满盘导致核心库或账本写入失败，也立即写入本地不可绕过撤权隔离、封住内存授权与派发边界并停止依赖执行。
    pub fn remove_workspace_rule(&self, rule_id: i64) -> Result<WorkspaceRules, String> {
        let mut revoked_workspace: Option<String> = None;
        let result = {
            let mut tools = unpoisoned(&self.gate.tools);
            self.terminals.revoke_rule(rule_id, || {
                let ledger = crate::ledger::Ledger::new(&self.area);
                let (active_ws, res) = {
                    let mut store = self.store()?;
                    let active_ws = store
                        .active_workspace_rule_workspace(rule_id)
                        .map_err(|e| format!("读取 Workspace 规则失败：{e}"))?;
                    let res = store.remove_workspace_rule_with(rule_id, |workspace_id, at| {
                        self.append_ledger_observing(
                            &ledger,
                            &crate::ledger::Entry::WorkspaceRuleRemoval {
                                at,
                                rule_id,
                                workspace_id: workspace_id.to_owned(),
                            },
                        )
                    });
                    (active_ws, res)
                };
                let rule_source = source_key(&AccessSource::Rule {
                    rule_id,
                    rule_version: 0,
                });
                match res {
                    Ok(Some(workspace_id)) => {
                        self.quarantine.clear_rule(rule_id);
                        self.revoke_source(&mut tools, rule_source);
                        self.cancel_workspace_resume_reservations(&workspace_id);
                        revoked_workspace = Some(workspace_id.clone());
                        Ok(workspace_id)
                    }
                    Ok(None) => Err("规则不存在或已删除".to_owned()),
                    Err(write_err) if active_ws.is_some() => {
                        let workspace_id = active_ws.expect("刚核对过存在");
                        let note = match self.quarantine.record_rule(
                            rule_id,
                            &workspace_id,
                            crate::shared::now_millis(),
                        ) {
                            Ok(()) => "（已落盘本地撤权隔离标记供重启复核）".to_owned(),
                            Err(q_err) => {
                                self.storage_full.observe_io_error(
                                    &q_err,
                                    self.area.root(),
                                    durio_protocol::app::StorageVolumeRole::AppData,
                                    "本地撤权隔离标记写入失败",
                                );
                                format!("（本地撤权隔离标记也未能落盘，退出将保留异常标记：{q_err}）")
                            }
                        };
                        self.revoke_source(&mut tools, rule_source);
                        self.cancel_workspace_resume_reservations(&workspace_id);
                        revoked_workspace = Some(workspace_id);
                        let msg = format!(
                            "规则删除已在内存与派发边界生效并已尝试停止依赖执行{note}，但未能耐久写入核心库或账本：{write_err}"
                        );
                        self.completion.record_problem(msg.clone());
                        Err(msg)
                    }
                    Err(write_err) => Err(format!("删除规则没能记下，未生效：{write_err}")),
                }
            })
        };
        if let Some(ws_id) = revoked_workspace {
            let cancelled = self.clear_workspace_resume_queue_state(&ws_id);
            for rid in cancelled {
                self.changed(&rid);
            }
            self.wake_queue_scheduler();
        }
        self.wake_tools();
        let workspace_id = result?;
        self.workspace_rules(&workspace_id)
    }

    /// 在派发锁内：该来源不再授权任何 ToolCall，依赖它的在途命令停止。
    fn revoke_source(&self, tools: &mut HashMap<ToolKey, ToolLife>, key: String) {
        tools
            .values_mut()
            .filter(|tool| tool.sources.contains(&key))
            .for_each(|tool| tool.stop(REVOKED));
        unpoisoned(&self.gate.revoked).insert(key);
    }

    /// 用户把 Run 的开发服务器保留为 Background Job（票 66）：在派发锁内核对来源 Run 仍在执行、没有停止请求或缺口
    /// （它的临时授权尚未到期）再接管。Run 结束先在同一把锁内移出执行中的 Run，两者互斥：接管在前则 Run 结束不再收束
    /// 它，结束在前则不再接管、服务按原 Run 收束。
    pub fn keep_service(&self, instance_id: &str) -> Result<TerminalView, String> {
        self.supervisors.lifecycle.decide(|| {
            self.gate.locked(|| {
                self.terminals
                    .hand_over(instance_id, |run_id| self.still_running(run_id), None)
            })
        })?
    }

    /// 该 Run 仍在执行，没有停止请求、缺口或活跃暂停（票 66、票 172）。
    fn still_running(&self, run_id: &str) -> Result<(), String> {
        if unpoisoned(&self.gate.pauses).contains_key(run_id) {
            return Err(format!(
                "Run {run_id} 正在暂停或已暂停，派发代次已冻结，暂不能接管服务"
            ));
        }
        let running = unpoisoned(&self.live).contains_key(run_id)
            && !unpoisoned(&self.gate.stops).contains_key(run_id)
            && !unpoisoned(&self.gate.gaps).contains_key(run_id);
        match running {
            true => Ok(()),
            false => Err(format!(
                "Run {run_id} 已结束或正在停止：它的临时授权已到期，服务按原 Run 收束，不能再接管"
            )),
        }
    }

    /// 该 Workspace 保存的权限规则与此刻按实际资源重验的结果（票 57）。
    pub fn workspace_rules(&self, workspace_id: &str) -> Result<WorkspaceRules, String> {
        let (version, rules) = self
            .store()?
            .listed_workspace_rules(workspace_id)
            .map_err(|e| format!("读取 Workspace 规则失败：{e}"))?;
        let denied = self.supervisors.denied();
        Ok(WorkspaceRules {
            version,
            rules: rules
                .into_iter()
                .map(|rule| WorkspaceRuleView {
                    problem: approvals::rule_problem(&rule.path, &denied),
                    id: rule.id,
                    path: rule.path,
                    action: rule.action,
                    purpose: rule.purpose,
                    approval_id: rule.approval_id,
                    saved_at: rule.saved_at,
                    disabled: rule.disabled,
                })
                .collect(),
        })
    }

    /// 用户重新启用一条快照恢复后停用的规则（票 116）：规则集版本加一，之后的匹配按它放行。返回之后的规则。
    pub fn enable_workspace_rule(&self, rule_id: i64) -> Result<WorkspaceRules, String> {
        let workspace_id = self
            .store()?
            .enable_workspace_rule(rule_id)
            .map_err(|e| format!("重新启用规则没能记下，未生效：{e}"))?
            .ok_or("规则不存在、已删除或并未停用")?;
        self.workspace_rules(&workspace_id)
    }

    /// 全部 Run（测试用：界面按页读取，见 [`Self::run_page`]）。
    #[cfg(test)]
    pub fn runs(&self) -> Result<Vec<RunSummary>, String> {
        let runs = self
            .store()?
            .runs()
            .map_err(|e| format!("读取 Run 失败：{e}"))?;
        Ok(runs.into_iter().map(|run| self.with_gap(run)).collect())
    }

    /// 按 Project（可选叠加 Workspace 过滤）或单 Workspace 分页读取 Run 列表（票 148）。
    pub fn run_page_for(
        &self,
        project_id: Option<&str>,
        workspace_id: Option<&str>,
        after: Option<i64>,
    ) -> Result<RunPage, String> {
        let page = match (project_id, workspace_id) {
            (Some(project_id), workspace_id) => self
                .store()?
                .run_page_for_project(project_id, workspace_id, after)
                .map_err(|e| format!("读取 Run 失败：{e}"))?,
            (None, Some(workspace_id)) => self
                .store()?
                .run_page(workspace_id, after)
                .map_err(|e| format!("读取 Run 失败：{e}"))?,
            (None, None) => return Err("读取 Run 失败：缺少 projectId 或 workspaceId".into()),
        };
        Ok(RunPage {
            runs: page
                .runs
                .into_iter()
                .map(|run| self.with_gap(run))
                .collect(),
            next: page.next,
        })
    }

    /// 选择对应的 Run 个数（票 132、票 134）：由数据库直接 `SELECT count(*)`，不读出身份集合。
    pub fn count_selected_runs_in(
        &self,
        scope: crate::store::RunScope<'_>,
        selection: &RunSelection,
    ) -> Result<usize, String> {
        self.store()?
            .count_selected_runs_in(scope, selection)
            .map_err(|e| format!("读取所选 Run 失败：{e}"))
    }

    /// 导出扫描用的脱敏器与覆盖范围的说明（评审修复 D-4）。
    /// 内存里的已知凭证只是本进程读过的；这里另按此刻的来源选用一次（启用且获准读取的才读凭证，停用、撤权的不读，
    /// 不另存旧凭证），读到的值随之纳入。适用的来源读不出凭证时无法核对，不导出。
    pub(crate) fn export_scan(&self) -> Result<(Redactor, String), String> {
        let saved = self
            .store()
            .and_then(|s| s.model_settings().map_err(|e| e.to_string()));
        let withheld = matches!(&saved, Ok(Some(s)) if crate::model_service::unusable_state(s.state).is_some());
        let selected = crate::model_service::select(&self.sources, saved);
        let coverage = match (&selected.active, &selected.service) {
            (_, Ok(Some(_))) => "本进程已知的凭证，以及当前启用的模型服务的凭证（导出时读取）",
            (_, Ok(None)) => "本进程已知的凭证（没有已配置的模型服务）",
            (
                durio_protocol::app::ActiveModel::Unusable {
                    source: durio_protocol::app::ModelSource::Settings { .. },
                    ..
                },
                Err(_),
            ) if withheld => "本进程已知的凭证（当前模型服务已停用或撤权，不读取它的凭证）",
            (_, Err(reason)) => {
                return Err(format!("无法核对当前模型服务的凭证（{reason}），没有导出"));
            }
        };
        Ok((self.redactor(), coverage.to_owned()))
    }

    /// 把所选 Run 导出到用户这次选择的目录（票 131）。快照在核心库锁内开始，之后的读取与写盘都不占用核心库连接。
    /// 票 129 接上「已清理」状态前，没有内容已清理的 Run。
    #[cfg(test)]
    pub fn export_runs(
        &self,
        area: &crate::data_area::AppDataArea,
        workspace_id: &str,
        selection: &RunSelection,
        destination: &std::path::Path,
        application: &crate::trace_export::Application,
    ) -> Result<durio_protocol::app::TraceExport, String> {
        self.export_runs_in(
            area,
            crate::store::RunScope::Workspace(workspace_id),
            selection,
            destination,
            application,
        )
    }

    /// 按显式作用域（单 Workspace 或整个 Project 跨工作目录）导出所选 Run（票 131／148）。
    pub fn export_runs_in(
        &self,
        area: &crate::data_area::AppDataArea,
        scope: crate::store::RunScope<'_>,
        selection: &RunSelection,
        destination: &std::path::Path,
        application: &crate::trace_export::Application,
    ) -> Result<durio_protocol::app::TraceExport, String> {
        // 快照之前取得：导出读完附件之前，回收不删除快照里还引用的 Blob（评审修复 P-11）。
        let (redactor, scanned) = self.export_scan()?;
        let _hold = self.blobs.export_hold();
        let snapshot = self
            .store()?
            .trace_snapshot()
            .map_err(|e| format!("读取核心库失败：{e}"))?;
        crate::trace_export::export(
            &snapshot,
            &self.blobs,
            &redactor,
            crate::trace_export::ExportRequest {
                area,
                scanned: &scanned,
                scope,
                selection,
                destination,
                application,
            },
        )
    }

    /// 一个 Task 的全部 Run，新的在前（票 132）。
    pub fn task_runs(&self, task_id: &str) -> Result<Vec<RunSummary>, String> {
        let runs = self
            .store()?
            .task_runs(task_id)
            .map_err(|e| format!("读取 Run 失败：{e}"))?;
        Ok(runs.into_iter().map(|run| self.with_gap(run)).collect())
    }

    /// 一个 Task 涉及的历史缺口（票 130）：有的话它的用量合计不完整。
    pub fn task_history_gaps(
        &self,
        task_id: &str,
    ) -> Result<Vec<durio_protocol::app::HistoryGap>, String> {
        self.store()?
            .task_history_gaps(task_id)
            .map_err(|e| format!("读取历史缺口失败：{e}"))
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

    /// Run 的 Turn 上下文中第 `ordinal` 项实际交给模型的内容（票 60）；快照缺失时为 None。
    /// 只交出与记录的内容标识一致的字节：损坏如实报告，不当作缺失，也不以其他字节冒充。
    #[cfg(test)]
    pub fn context_content(&self, run_id: &str, ordinal: i64) -> Result<Option<String>, String> {
        self.context_content_for_turn(run_id, None, ordinal)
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
        let Some(bytes) = self.read_blob(blob_id, what)? else {
            return Ok(None);
        };
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| format!("{what}无法解析（Blob {blob_id}）：{e}"))
    }

    /// ToolCall 的完整输出与模型实际收到的结果视图，分别从 Blob 库读取。
    pub fn tool_call_records(&self, tool_call_id: &str) -> Result<ToolCallRecords, String> {
        let ToolCallBlobs {
            model_call_id,
            output_blob,
            result_request,
        } = self
            .store()?
            .tool_call_blobs(tool_call_id)
            .map_err(|e| format!("读取 ToolCall 失败：{e}"))?
            .ok_or("ToolCall 不存在")?;
        let output = output_blob
            .map(|id| self.read_blob(&id, "工具输出"))
            .transpose()?
            .flatten()
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
        let model_view = result_request
            .map(|request| self.model_view(&model_call_id, request))
            .transpose()?
            .flatten();
        Ok(ToolCallRecords { output, model_view })
    }

    /// 模型实际收到的工具结果：首个携带它的请求原文里，该调用的 `function_call_output`。
    fn model_view(
        &self,
        model_call_id: &str,
        request: ResultRequest,
    ) -> Result<Option<ModelViewRecord>, String> {
        let ResultRequest {
            model_request_id,
            attempt_id,
            request_blob,
        } = request;
        let request =
            self.read_record::<durio_protocol::app::RequestRecord>(&request_blob, "请求记录")?;
        let carried = request.and_then(|request| {
            tool_results(&request.body)
                .into_iter()
                .find(|(call_id, _)| call_id == model_call_id)
        });
        Ok(carried.map(|(_, output)| ModelViewRecord {
            model_request_id,
            attempt_id,
            output,
        }))
    }

    /// 历史记录只交出与标识一致的字节（票 71）：内容被改动即使仍能解析也报告损坏，不当作当时的记录。
    fn read_blob(&self, blob_id: &str, what: &str) -> Result<Option<Vec<u8>>, String> {
        match self.blobs.get_verified(blob_id) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("{what}读取失败（Blob {blob_id}）：{e}")),
        }
    }

    async fn drive(
        self: Arc<Self>,
        mut frames: mpsc::UnboundedReceiver<GatewayFrame>,
        mut tool_reads: mpsc::UnboundedReceiver<ToolOutputRead>,
        mut relay_events: mpsc::UnboundedReceiver<RelayEvent>,
        mut status: watch::Receiver<GatewayStatusUpdate>,
    ) {
        let mut writes_changed = self.writes.subscribe_changes();
        let mut queue_wakeup = self.queue_wakeup.subscribe();
        let mut gate_changed = self.execution_gate.subscribe();
        loop {
            tokio::select! {
                Some(frame) = frames.recv() => self.on_frame(frame),
                Some(read) = tool_reads.recv() => self.on_tool_read(read),
                Some(event) = relay_events.recv() => {
                    #[cfg(test)]
                    let _ = self.relay_events_held.subscribe().wait_for(|held| !held).await;
                    self.on_relay_event(event);
                }
                Ok(()) = writes_changed.changed() => {
                    self.schedule_queued_runs();
                }
                Ok(()) = queue_wakeup.changed() => {
                    self.schedule_queued_runs();
                }
                Ok(()) = gate_changed.changed() => {
                    let snap = gate_changed.borrow_and_update().clone();
                    self.wake_tools();
                    if snap.can_dispatch() {
                        self.schedule_queued_runs();
                    }
                }
                changed = status.changed() => {
                    if changed.is_err() {
                        #[cfg(test)]
                        self.drive_exit.before_return().await;
                        return;
                    }
                    let current = status.borrow_and_update().status.clone();
                    // 同一连接上断开之前已收到的帧先生效（票 56 交接）：事件循环可能先看到断开；
                    // 失联观测／休眠／唤醒核对仍保持活 socket，不在此处按崩溃排空（票 175）。
                    if !crate::gateway::is_live_socket(&current) {
                        while let Ok(frame) = frames.try_recv() {
                            self.on_frame(frame);
                        }
                    }
                    self.on_gateway_status(&current);
                    if matches!(current, GatewayStatus::Connected { .. })
                        && self.execution_gate.can_dispatch()
                    {
                        self.schedule_queued_runs();
                    }
                }
            }
        }
    }

    fn on_frame(self: &Arc<Self>, frame: GatewayFrame) {
        match frame {
            GatewayFrame::RunEvent { run_id, seq, event } => self.ingest(run_id, seq, event),
            GatewayFrame::Pong {
                seq,
                connection_epoch,
                run_event_high_water,
            } => self.on_gateway_pong(seq, connection_epoch, run_event_high_water),
            // 帧内容可能含输出文本，只记录忽略这一事实。
            _ => eprintln!("[durio] 忽略与执行中 Run 无关的 Gateway 帧"),
        }
    }

    /// 收到 Run 事件流里的一条事件（票 07、票 19 Q9）：先按 (Run, 序号) 记入核心库，再按序生效，提交后确认。
    /// 重复（含重连后的重放）不再生效，只再确认一次；同一序号内容不同是冲突，不生效。没能记下的事件按缺口
    /// 停止 Run（之后不再交出新命令或模型请求），但仍按序生效，让已有活动收束；该流此后不再确认。
    fn ingest(self: &Arc<Self>, run_id: String, seq: u64, event: RunEvent) {
        let digest = event_digest(&event, &self.redactor_for(&run_id));
        let recorded = self.store().and_then(|mut store| {
            store
                .record_run_event(&run_id, seq, event.kind(), &digest)
                .map_err(|e| e.to_string())
        });
        match recorded {
            Ok(EventRecord::New) => {}
            Ok(EventRecord::Repeated) => return self.ack(&run_id),
            Ok(EventRecord::Conflicting) => {
                let detail = format!("Gateway 事件序号 {seq} 与已记录的内容不同，未生效");
                return self.event_fault(&run_id, &detail);
            }
            Err(e) => {
                eprintln!("[durio] Run {run_id} 的 Gateway 事件没能写入核心库");
                let detail = format!("Gateway 事件序号 {seq} 没能写入核心库：{e}");
                self.event_fault(&run_id, &detail);
            }
        }
        self.sequence(&run_id, seq, event);
    }

    /// 按序号生效：补齐的连续事件依次生效；先到的后续事件等缺失的序号，等不到即记为缺口
    /// （[`Self::give_up_waiting`]）。Run 已结束或序号已记为缺口时迟到的事件只记录、不生效。
    fn sequence(self: &Arc<Self>, run_id: &str, seq: u64, event: RunEvent) {
        let (ready, waiting, candidate_acked) = {
            let mut live = unpoisoned(&self.live);
            let Some(run) = live.get_mut(run_id) else {
                return;
            };
            let (ready, waiting) = run.events.receive(seq, event);
            let acked = run.events.acked();
            (ready, waiting, acked)
        };
        if let Some(missing) = waiting {
            self.wait_for_missing(run_id, missing);
        }
        // 票 173：先完成全部就绪事件的 apply（含 FollowUpAdopted 核心库落盘），若期间触发
        // event_fault -> stop_acks 则禁止发送 ACK；若正常 Finished 使 run 离开 self.live，
        // 仍在 end_run 之前读取是否允许 ACK，确保最终事件序号按约定确认。
        let mut acked = candidate_acked;
        for (event_seq, event) in ready {
            let is_finished = matches!(event, RunEvent::Finished { .. });
            if is_finished {
                acked = self.acked(run_id);
            }
            self.apply_with_seq(run_id, event_seq, event);
            if !is_finished {
                acked = self.acked(run_id);
            }
        }
        self.send_ack(run_id, acked);
    }

    /// 缺失的序号在 [`REORDER_WAIT`]（休眠／唤醒核对期间冻结计时，票 175）内没有到达就放弃等待。
    fn wait_for_missing(self: &Arc<Self>, run_id: &str, missing: u64) {
        let (manager, run_id) = (self.clone(), run_id.to_owned());
        let timer = tokio::spawn(async move {
            let mut gate_rx = manager.execution_gate.subscribe();
            let mut remaining = REORDER_WAIT;
            while !remaining.is_zero() {
                if manager.execution_gate.snapshot().power_phase != PowerPhase::Awake {
                    if gate_rx.changed().await.is_err() {
                        return;
                    }
                    continue;
                }
                let started = tokio::time::Instant::now();
                tokio::select! {
                    () = tokio::time::sleep(remaining) => break,
                    changed = gate_rx.changed() => {
                        if changed.is_err() {
                            return;
                        }
                        remaining = remaining.saturating_sub(started.elapsed());
                    }
                }
            }
            manager.give_up_waiting(&run_id, missing);
        });
        self.keep_work("Gateway 事件次序核对", timer, true);
    }

    /// 仍缺 `missing` 起的序号：把缺的一段写成显式缺口（不按快照补造），按缺口停止 Run，再让其后已到的事件
    /// 按序生效（Run 的结束等仍要收束）。之后还缺时继续等。
    fn give_up_waiting(self: &Arc<Self>, run_id: &str, missing: u64) {
        let (to, ready, waiting) = {
            let mut live = unpoisoned(&self.live);
            let Some(run) = live.get_mut(run_id) else {
                return;
            };
            let Some(skipped) = run.events.skip_missing(missing) else {
                return;
            };
            skipped
        };
        let detail = format!("等不到 Gateway 事件序号 {}", seq_range(missing, to));
        let saved = self.store().and_then(|mut store| {
            store
                .record_event_gap(run_id, missing, to, &detail)
                .map_err(|e| e.to_string())
        });
        let detail = match saved {
            Ok(()) => detail,
            Err(e) => format!("{detail}（缺口本身没能写入核心库：{e}）"),
        };
        self.record_gap(run_id, &detail);
        if let Some(next) = waiting {
            self.wait_for_missing(run_id, next);
        }
        for (event_seq, event) in ready {
            self.apply_with_seq(run_id, event_seq, event);
        }
    }

    /// 事件流出了问题（记录失败、同序号异内容）：该流不再确认，按缺口停止 Run。已结束的 Run 不受影响。
    fn event_fault(&self, run_id: &str, detail: &str) {
        let live = match unpoisoned(&self.live).get_mut(run_id) {
            Some(run) => {
                run.events.stop_acks();
                true
            }
            None => false,
        };
        if live {
            self.record_gap(run_id, detail);
        }
    }

    /// 执行中的 Run 此刻可以确认的累计序号。
    fn acked(&self, run_id: &str) -> Option<u64> {
        unpoisoned(&self.live)
            .get(run_id)
            .and_then(|run| run.events.acked())
    }

    fn ack(&self, run_id: &str) {
        self.send_ack(run_id, self.acked(run_id));
    }

    fn send_ack(&self, run_id: &str, acked: Option<u64>) {
        let Some(seq) = acked else {
            return;
        };
        let ack = HostFrame::RunEventsAcked {
            run_id: run_id.to_owned(),
            seq,
        };
        if let Err(e) = self.gateway.send(ack) {
            eprintln!("[durio] 无法向 Gateway 确认 Run {run_id} 的事件：{e}");
        }
    }

    /// 脱敏事件内容所用的脱敏器：执行中的 Run 用含其 token 的那个。
    fn redactor_for(&self, run_id: &str) -> Redactor {
        unpoisoned(&self.live).get(run_id).map_or_else(
            || self.redactor(),
            |run| run.redactor.with_all(&self.redactor()),
        )
    }

    #[cfg(test)]
    fn apply(self: &Arc<Self>, run_id: &str, event: RunEvent) {
        self.apply_with_seq(run_id, 0, event);
    }

    /// 按序生效的一条事件。
    fn apply_with_seq(self: &Arc<Self>, run_id: &str, event_seq: u64, event: RunEvent) {
        match event {
            RunEvent::Started if self.is_live(run_id) && self.not_running(run_id).is_none() => {
                self.write(run_id, |store| store.mark_run_running(run_id));
                self.changed(run_id);
            }
            RunEvent::Output { delta } => self.on_output(run_id, &delta),
            requested @ (RunEvent::ToolExecRequested { .. }
            | RunEvent::FileOpRequested { .. }
            | RunEvent::ServiceRequested { .. }) => {
                self.receive_tool(self.tool_request(run_id, requested));
            }
            RunEvent::ToolExecCancelled { call_id } => self.cancel_tool(run_id, &call_id),
            RunEvent::ToolOutputUnreadable { call_id, detail } => {
                self.on_unreadable_output(run_id, &call_id, &detail);
            }
            RunEvent::RuleInjectionSettled { call_id, delivered } => {
                self.on_rule_injection_settled(run_id, &call_id, delivered);
            }
            RunEvent::PausedAtBoundary { pause_id, epoch } => {
                self.on_paused_at_boundary(run_id, &pause_id, epoch);
            }
            RunEvent::FollowUpQueued { followup_id, .. } => {
                self.on_followup_queued(run_id, &followup_id);
            }
            RunEvent::FollowUpAdopted {
                followup_id,
                turn_id,
            } => {
                self.on_followup_adopted(run_id, &followup_id, &turn_id, event_seq);
            }
            RunEvent::FollowUpUnconsumed {
                followup_id,
                reason,
                ..
            } => {
                self.on_followup_unconsumed(run_id, &followup_id, &reason);
            }
            RunEvent::FollowUpUnsupported {
                followup_id,
                reason,
                ..
            } => {
                self.on_followup_unsupported(run_id, &followup_id, &reason);
            }
            RunEvent::Finished { outcome } if self.is_live(run_id) => {
                let (status, output) = status_of(outcome, self.relay.take_reply(run_id));
                self.end_run(run_id, &status, output.as_deref());
                self.changed(run_id);
            }
            _ => eprintln!("[durio] 忽略与执行中 Run 无关的 Gateway 事件"),
        }
    }

    /// Provider 的工具请求成为宿主的请求：shell 命令、文件工具的一步（票 61）或开发服务器请求（票 65）。
    fn tool_request(&self, run_id: &str, event: RunEvent) -> ToolRequest {
        match event {
            RunEvent::FileOpRequested {
                call_id,
                model_call_id,
                tool,
                step,
                last,
                op,
            } => {
                let step = files::FileStep {
                    tool,
                    step,
                    last,
                    op,
                };
                self.file_request(run_id, call_id, model_call_id, step)
            }
            RunEvent::ServiceRequested {
                call_id,
                model_call_id,
                request,
            } => self.service_request(run_id, call_id, model_call_id, request),
            RunEvent::ToolExecRequested {
                call_id,
                model_call_id,
                command,
                access,
                purpose,
            } => ToolRequest {
                run_id: run_id.to_owned(),
                call_id,
                model_call_id,
                tool: SHELL_TOOL,
                command,
                access,
                purpose,
                file: None,
                service: None,
            },
            other => unreachable!("不是工具请求：{}", other.kind()),
        }
    }

    /// 收到 ToolCall 请求即登记其生命周期（同步）：紧随其后的取消在准备阶段也能生效。
    /// 同一调用仍在处理时重复的请求不执行也不回复：Provider 按调用标识等待，回复只能有原来那一个。
    /// 文件工具的后续步骤（票 61）只在前一步已交还、序号正是下一步时接受；该 ToolCall 已不在时回复它没有执行。
    fn receive_tool(self: &Arc<Self>, request: ToolRequest) {
        let key = (request.run_id.clone(), request.call_id.clone());
        let mut tools = unpoisoned(&self.gate.tools);
        if self.pause_epoch_frozen(&request.run_id) {
            drop(tools);
            self.reply_tool(
                request,
                failed("Run 已在安全边界暂停，派发代次已冻结，未执行迟到的工具调用"),
                false,
            );
            return;
        }
        let snap = self.execution_gate.snapshot();
        if snap.is_observing_disconnected() {
            drop(tools);
            let reason = snap
                .blocking_reason()
                .unwrap_or_else(|| "Gateway 处于失联观测态，未执行工具调用".into());
            self.reply_tool(request, failed(&reason), false);
            return;
        }
        let epoch = unpoisoned(&self.live)
            .get(&request.run_id)
            .map_or(1, |run| run.dispatch_epoch);
        let accepted = match request.file.as_ref().filter(|f| f.step > 0) {
            None => match tools.entry(key) {
                std::collections::hash_map::Entry::Vacant(slot) => {
                    slot.insert(ToolLife {
                        dispatch_epoch: epoch,
                        disconnect_epoch: snap.disconnect_epoch,
                        ..Default::default()
                    });
                    Some(true)
                }
                std::collections::hash_map::Entry::Occupied(_) => Some(false),
            },
            Some(step) => tools.get_mut(&key).map(|tool| {
                let ok = tool.take_step(step);
                if ok {
                    tool.dispatch_epoch = epoch;
                    tool.disconnect_epoch = snap.disconnect_epoch;
                    tool.result_recorded = false;
                    tool.invalidated_by_drift = None;
                }
                ok
            }),
        };
        drop(tools);
        match accepted {
            Some(true) => self.spawn_tool_answer(request),
            Some(false) => eprintln!("[durio] 忽略仍在处理中的同一 ToolCall 的重复请求"),
            None => self.reply_tool(request, failed("该 ToolCall 已结束，这一步没有执行"), false),
        }
    }

    fn spawn_tool_answer(self: &Arc<Self>, request: ToolRequest) {
        #[cfg(test)]
        let probe = unpoisoned(&self.answer_exit).take();
        let task = tokio::spawn(self.clone().answer_tool(
            request,
            #[cfg(test)]
            probe.clone(),
        ));
        #[cfg(test)]
        self.completion
            .keep_probed("ToolCall 结果处理", task, probe);
        #[cfg(not(test))]
        self.keep_work("ToolCall 结果处理", task, false);
    }

    /// Provider 没能取得完整结果：它已中止，宿主按缺口停止该 Run，不继续依赖它的动作。
    /// Run 已结束或已因缺口停止时，这只是其后果，不另记。
    fn on_unreadable_output(&self, run_id: &str, call_id: &str, detail: &str) {
        if self.is_live(run_id) && !unpoisoned(&self.gate.gaps).contains_key(run_id) {
            let detail = format!("工具结果没能完整交给 Provider（{call_id}）：{detail}");
            self.record_gap(run_id, &detail);
        }
    }

    fn on_output(&self, run_id: &str, delta: &str) {
        let text = {
            let mut live = unpoisoned(&self.live);
            let Some(run) = live.get_mut(run_id) else {
                return;
            };
            run.output.push_str(delta);
            run.redactor
                .with_all(&self.redactor())
                .redact_streaming(&run.output, false)
        };
        // 界面重新打开后据此恢复至今的输出；写不进核心库按缺口停止。
        self.write(run_id, |store| store.record_streamed_output(run_id, &text));
        (self.notify)(UiEvent::RunOutput(RunOutputUpdate {
            run_id: run_id.to_owned(),
            text,
        }));
    }

    fn on_relay_event(&self, event: RelayEvent) {
        match event {
            RelayEvent::Recorded { run_id } => {
                self.wake_tools();
                self.changed(&run_id);
            }
            // 中继检测到时已撤销派发资格、关闭端点并尽量记下了缺口；这里完成其余停止。
            RelayEvent::TraceGap { run_id, detail } => self.stop_for_gap(&run_id, &detail),
        }
    }

    fn on_gateway_status(&self, status: &GatewayStatus) {
        let detail = match status {
            GatewayStatus::Disconnected { detail } | GatewayStatus::Restarting { detail, .. } => {
                format!("Gateway 已断开：{detail}")
            }
            GatewayStatus::Failed { .. } => "Gateway 不可用".to_owned(),
            GatewayStatus::Starting
            | GatewayStatus::Connected { .. }
            | GatewayStatus::ObservingDisconnected { .. }
            | GatewayStatus::Sleeping { .. }
            | GatewayStatus::Rechecking { .. } => return,
        };
        // Run 结束先生效（之后不会再有命令入队），再记入核心库，最后收束。
        let ended: Vec<(String, LiveRun)> = self
            .gate
            .locked(|| unpoisoned(&self.live).drain().collect());
        // 事件流随断开结束：仍缺的序号先记为缺口，Run 读作已结束时缺口已在。
        for (run_id, run) in &ended {
            self.record_unfilled(run_id, &run.events);
        }
        let failed = self.store().and_then(|mut store| {
            store
                .fail_unfinished_runs(RunFailureStage::Gateway, &detail)
                .map_err(|e| e.to_string())
        });
        let failed = failed.unwrap_or_else(|e| {
            // 写不进核心库：执行中的 Run 以缺口显示，不冒充仍在运行。
            let detail = format!("无法记录 Gateway 断开对 Run 的影响：{e}");
            ended
                .iter()
                .for_each(|(run_id, _)| self.stop_for_gap(run_id, &detail));
            ended.iter().map(|(run_id, _)| run_id.clone()).collect()
        });
        for (run_id, run) in ended {
            self.clear_resume_queue_state(&run_id);
            self.finalize_pending_followups(
                &run_id,
                &RunStatus::Failed {
                    stage: RunFailureStage::Gateway,
                    detail: detail.clone(),
                },
            );
            self.release(&run_id, Some(run), GATEWAY_LOST);
        }
        for run_id in failed {
            self.changed(&run_id);
        }
        self.wake_queue_scheduler();
    }

    /// 事件流随 Gateway 断开而结束时仍缺的序号写成显式缺口（尽量写入，不按快照补造）。
    fn record_unfilled(&self, run_id: &str, events: &EventStream) {
        let Ok(mut store) = self.store() else {
            return;
        };
        for (from, to) in events.missing() {
            let detail = format!("Gateway 断开时仍等不到事件序号 {}", seq_range(from, to));
            let _ = store.record_event_gap(run_id, from, to, &detail);
            let _ = store.record_trace_gap(run_id, &detail);
        }
    }

    /// Trace 或 Run 状态无法可靠记录：记下缺口、关闭中继端点、请 Provider 停止该 Run，不继续无记录运行。
    fn stop_for_gap(&self, run_id: &str, detail: &str) {
        self.gate.locked(|| {
            unpoisoned(&self.gate.gaps).insert(run_id.to_owned(), detail.to_owned());
            self.cancel_resume_reservation(run_id);
            if let Some(run) = unpoisoned(&self.live).get_mut(run_id) {
                run.end_reads();
            }
        });
        self.wake_tools();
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

    /// Gateway 心跳核对确认该活 Run 已在 Gateway 侧丢失（`AbortRun` 为空操作）：
    /// 将其从 `self.live` 移出并终止收束，释放并发槽与 `WriteLease`（批次结算失败时由 `SettleFailedLease` 保持未决占用），
    /// 避免后续 `Pong` 永久卡在 `ObservingDisconnected`（票 175）。
    pub(super) fn terminate_lost_live_run(&self, run_id: &str, detail: &str) {
        let Some(run) = self.gate.locked(|| unpoisoned(&self.live).remove(run_id)) else {
            return;
        };
        self.record_unfilled(run_id, &run.events);
        self.terminals.end_run(run_id, GATEWAY_LOST);
        let redactor = run.redactor.with_all(&self.redactor());
        let status = redact_status(
            &RunStatus::Failed {
                stage: RunFailureStage::Gateway,
                detail: detail.to_owned(),
            },
            &redactor,
        );
        self.finalize_pending_followups(run_id, &status);
        self.clear_resume_queue_state(run_id);
        self.release(run_id, Some(run), GATEWAY_LOST);
        self.write(run_id, |store| store.finish_run(run_id, &status, None));
        self.wake_queue_scheduler();
        self.changed(run_id);
    }

    /// 结束 Run：先移出执行中的 Run（之后不会再有命令入队），收束未消费追问、资源、开放批次与写入归属，
    /// 最后落盘终态，保证观测到 Run 终态的调用方不会再撞上残留的同目录 `WriteLease` 或未收束追问。
    fn end_run(&self, run_id: &str, status: &RunStatus, output: Option<&str>) {
        let run = self.gate.locked(|| unpoisoned(&self.live).remove(run_id));
        // 本 Run 的开发服务器在 Run 记为终态之前开始收束（票 65）；收束确认之前它们持有本 Run 的写入归属。
        self.terminals.end_run(run_id, RUN_ENDED);
        let redactor = run.as_ref().map_or_else(
            || self.redactor(),
            |run| run.redactor.with_all(&self.redactor()),
        );
        let status = redact_status(status, &redactor);
        let output = output.map(|text| redactor.redact(text));
        self.finalize_pending_followups(run_id, &status);
        self.clear_resume_queue_state(run_id);
        self.release(run_id, run, RUN_ENDED);
        self.write(run_id, |store| {
            store.finish_run(run_id, &status, output.as_deref())
        });
        self.wake_queue_scheduler();
    }

    /// 已移出的 Run：关闭中继端点，收束在途读取；在途命令按 `why` 先协作、宽限期满再强制终止，执行监督器在它们
    /// 有了结局之后（随最后一个持有者）关闭，到期仍未关闭则强制关闭；没有在途命令时立即关闭。记下它的 Change Batch
    /// 已收束；写入归属随 Run 释放（在途命令持有时，等它有结局）。
    fn release(&self, run_id: &str, mut run: Option<LiveRun>, why: &str) {
        self.close_endpoint(run_id);
        if let Some(run) = &mut run {
            run.end_reads();
            run.rules.release_all();
            if let Some(handle) = run.resume_reservation.take() {
                handle.cancel();
            }
        }
        let in_flight = {
            let mut tools = unpoisoned(&self.gate.tools);
            let running = tools
                .iter_mut()
                .filter(|(key, tool)| key.0 == run_id && tool.exec.is_some());
            running.map(|(_, tool)| tool.stop(why)).count()
        };
        self.end_waiting_file_calls(run_id, why);
        // 本 Run 的开发服务器实例：没有被接管（票 66），按原 Run 收束（票 65）。
        self.terminals.end_run(run_id, why);
        self.wake_tools();
        if let Some(Ok(supervisor)) = run.as_ref().and_then(|r| r.supervisor.get()) {
            if in_flight == 0 {
                supervisor.close();
            } else {
                let held = Arc::downgrade(supervisor);
                let timer = self.runtime.spawn(async move {
                    tokio::time::sleep(STOP_GRACE + KILL_WAIT + SELF_EXIT_MARGIN).await;
                    if let Some(supervisor) = held.upgrade() {
                        supervisor.close();
                    }
                });
                self.keep_work("监督器退出宽限核对", timer, true);
            }
        }
        // 暂停随 Run 结束（票 58）：之后的继续答复需要重建。
        unpoisoned(&self.gate.pauses).remove(run_id);
        self.write(run_id, |store| {
            store.release_change_batches(run_id)?;
            store.end_open_pause(run_id)
        });
    }

    /// 准备中的 ToolCall 重新核对生命周期与提议。
    fn wake_tools(&self) {
        self.progress.send_modify(|n| *n += 1);
    }

    /// 执行一次 ToolCall 并以唯一一帧回复 Gateway。
    async fn answer_tool(
        self: Arc<Self>,
        request: ToolRequest,
        #[cfg(test)] probe: Option<Arc<crate::test_support::ExitTaskState>>,
    ) {
        let result = self.execute_tool(&request).await;
        #[cfg(test)]
        if let Some(probe) = probe {
            probe.before_return().await;
        }
        // 暂停期间结果已记下但不交还（交还即开启下一次模型调用，票 58）；交还前撤掉该 ToolCall。
        let key = (request.run_id.clone(), request.call_id.clone());
        let cancelled = self.until_result_may_go(&key).await;
        let (result, has_rule_reservation) = if cancelled {
            (result, false)
        } else {
            self.attach_matched_rules(&request, result).await
        };
        self.changed(&request.run_id);
        self.reply_tool(request, result, has_rule_reservation);
    }

    fn reply_tool(&self, request: ToolRequest, result: ToolExecResult, has_rule_reservation: bool) {
        let run_id = request.run_id;
        let call_id = request.call_id;
        let reply = HostFrame::ToolExecFinished {
            run_id: run_id.clone(),
            call_id: call_id.clone(),
            result,
        };
        if let Err(e) = self.gateway.send(reply) {
            eprintln!("[durio] 无法把工具结果交还 Gateway：{e}");
            if has_rule_reservation {
                self.release_rule_reservation(&run_id, &call_id);
            }
        }
    }

    /// 票 156：成功完成的文件工具最后一步（`read`/`write`/`edit`）在交还 Gateway 前按启动快照匹配并预留新规则；
    /// 绝不改动原始文件字节或工具输出 Blob，仅通过结构化 `rule_injection` 字段下发，待 Gateway 回报
    /// [`RunEvent::RuleInjectionSettled`] 后才提交 `turn_context(sent)` 或释放预留。
    async fn attach_matched_rules(
        &self,
        request: &ToolRequest,
        mut result: ToolExecResult,
    ) -> (ToolExecResult, bool) {
        let ToolExecResult::Exited {
            exit_code: 0,
            rule_injection,
            ..
        } = &mut result
        else {
            return (result, false);
        };
        let Some(path) = rule_trigger_path(request) else {
            return (result, false);
        };
        let Some((rules, redactor)) = unpoisoned(&self.live)
            .get(&request.run_id)
            .map(|run| (run.rules.clone(), run.redactor.with_all(&self.redactor())))
        else {
            return (result, false);
        };
        if rules.is_empty() {
            return (result, false);
        }
        let notify = rules.settled_notify();
        loop {
            if self.not_running(&request.run_id).is_some() {
                return (result, false);
            }
            let notified = notify.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            match rules.try_reserve_for_file_op(
                &request.call_id,
                path,
                self.sources.known_secrets(),
                &redactor,
            ) {
                crate::instructions::ReserveAttempt::NoMatch => return (result, false),
                crate::instructions::ReserveAttempt::Reserved(injection) => {
                    *rule_injection = Some(injection);
                    return (result, true);
                }
                crate::instructions::ReserveAttempt::Wait => {
                    let mut progress = self.progress.subscribe();
                    tokio::select! {
                        biased;
                        _ = async {
                            while self.not_running(&request.run_id).is_none() {
                                let _ = progress.changed().await;
                            }
                        } => return (result, false),
                        _ = notified => {}
                    }
                }
            }
        }
    }

    fn release_rule_reservation(&self, run_id: &str, call_id: &str) {
        let rules = unpoisoned(&self.live)
            .get(run_id)
            .map(|run| run.rules.clone());
        if let Some(rules) = rules {
            let _ = rules.settle(call_id, false);
        }
    }

    /// Gateway 回报本次文件调用的规则交付结果：
    /// - `delivered == true`：先落盘规则正文快照 Blob，再在单事务内分配 `ordinal`、核验去重并写入 `turn_context`；
    /// - `delivered == false`：释放该调用的规则与预算预留，不写 `sent`，使后续成功读写仍可触发。
    fn on_rule_injection_settled(&self, run_id: &str, call_id: &str, delivered: bool) {
        let rules = unpoisoned(&self.live)
            .get(run_id)
            .map(|run| run.rules.clone());
        let Some(rules) = rules else {
            return;
        };
        let settled = rules.settle(call_id, delivered);
        if !delivered || settled.is_empty() {
            return;
        }
        let records = match settled.save_blobs(&self.blobs) {
            Ok(records) => records,
            Err(detail) => {
                self.record_gap(run_id, &detail);
                return;
            }
        };
        let written = self.store().and_then(|mut store| {
            store
                .append_run_rule_context(run_id, &records)
                .map_err(|e| format!("规则上下文写入核心库失败：{e}"))
        });
        match written {
            Ok(n) if n > 0 => self.changed(run_id),
            Ok(_) => {}
            Err(detail) => self.record_gap(run_id, &detail),
        }
    }

    /// 宿主执行一次 shell ToolCall：确认提出它的响应已记录、登记 ToolCall、交给本 Run 的执行监督器，
    /// 结果先写入核心库再交还 Provider。必要记录失败按 Trace 缺口停止该 Run：不执行命令或不交出结果。
    async fn execute_tool(&self, request: &ToolRequest) -> ToolExecResult {
        match self.prepare_tool(request).await {
            Ok(prepared) if request.service.is_some() => {
                self.run_service_tool(request, prepared).await
            }
            Ok(prepared) => self.run_tool(request, prepared).await,
            Err(refused) => refused,
        }
    }

    async fn prepare_tool(&self, request: &ToolRequest) -> Result<PreparedTool, ToolExecResult> {
        let (scope, redactor, slot) = self.run_scope(&request.run_id)?;
        let key = (request.run_id.clone(), request.call_id.clone());
        let (tool_call_id, proposed_seq) = self.call_of(request, &key, &scope, &redactor).await?;
        self.begin_step(request, &tool_call_id, &redactor)?;
        let refuse = |why| self.not_started(&key, &tool_call_id, &redactor, why);
        self.reject_if_pre_replan_or_halted(&key, proposed_seq)
            .map_err(refuse)?;
        let (declared, approval_id) = self
            .approve_access(request, &tool_call_id, &redactor, &scope)
            .await?;
        // 暂停（票 58）：批准之后、取得写入归属之前等用户继续；等审批的操作不因暂停过时。
        self.until_resumed(&key).await.map_err(refuse)?;
        let exec = self
            .exec_command(&key, request)
            .map_err(|why| refuse(redactor.redact(&why)))?;
        let (write, file_write) = self
            .write_slot(request, &tool_call_id, &redactor, &scope)
            .await?;
        let (supervisor, spawn_as) = services::supervisor_for(request, slot);
        Ok(PreparedTool {
            tool_call_id,
            scope,
            redactor,
            supervisor,
            spawn_as,
            declared,
            approval_id,
            write,
            exec,
            file_write,
        })
    }

    /// 工具步刚登记、尚未进入审批／写入槽／监督器前：若已停止或属于暂停恢复前因磁盘漂移失效的旧提议，立即以未执行拒绝（票 172）。
    fn reject_if_pre_replan_or_halted(
        &self,
        key: &ToolKey,
        proposed_seq: i64,
    ) -> Result<(), String> {
        if let Some(why) = self.halted(&unpoisoned(&self.gate.tools), key) {
            return Err(why);
        }
        if let Some(note) = self.drift_invalidation_for(&key.0, proposed_seq) {
            return Err(note);
        }
        Ok(())
    }

    /// 若该 ToolCall 由暂停恢复前的模型请求（`seq <= through_model_seq`）提出且期间发生磁盘漂移，返回重规划说明（票 172）。
    fn drift_invalidation_for(&self, run_id: &str, proposed_seq: i64) -> Option<String> {
        unpoisoned(&self.live)
            .get(run_id)
            .and_then(|run| run.drift_invalidation.as_ref())
            .filter(|inv| proposed_seq <= inv.through_model_seq)
            .map(|inv| inv.note.clone())
    }

    /// 执行中的 Run 的范围、脱敏器与执行监督器；Run 不在执行中时命令不执行。
    fn run_scope(
        &self,
        run_id: &str,
    ) -> Result<(RunScope, Redactor, SupervisorSlot), ToolExecResult> {
        let live = unpoisoned(&self.live);
        let run = live
            .get(run_id)
            .ok_or_else(|| failed("Run 不在执行中，命令未执行"))?;
        let scope = RunScope {
            workspace_id: run.workspace_id.clone(),
            workspace_root: run.write_scope.registered_root(),
        };
        Ok((
            scope,
            run.redactor.with_all(&self.redactor()),
            run.supervisor.clone(),
        ))
    }

    /// 命令执行期间持有的写入归属：shell 命令都按受管写入处理（[`Self::write_batch`]）；文件工具按这一步
    /// （[`Self::prepare_file_write`]）。
    async fn write_slot(
        &self,
        request: &ToolRequest,
        tool_call_id: &str,
        redactor: &Redactor,
        scope: &RunScope,
    ) -> Result<(WriteSlot, Option<files::FileWrite>), ToolExecResult> {
        match &request.file {
            None if services::writes(request) => Ok((
                self.write_batch(request, tool_call_id, redactor).await?,
                None,
            )),
            None => Ok((self.run_write_slot(&request.run_id)?, None)),
            Some(step) => {
                self.prepare_file_write(request, step, tool_call_id, redactor, scope)
                    .await
            }
        }
    }

    /// 本 Run 的写入归属，不另取（不写入的步骤沿用它）；暂停代次已冻结时拒绝克隆写入槽（票 172）。
    fn run_write_slot(&self, run_id: &str) -> Result<WriteSlot, ToolExecResult> {
        if self.pause_epoch_frozen(run_id) {
            return Err(failed("Run 已在安全边界暂停，派发代次已冻结，命令未执行"));
        }
        unpoisoned(&self.live)
            .get(run_id)
            .map(|run| run.write.clone())
            .ok_or_else(|| failed("Run 不在执行中，命令未执行"))
    }

    /// 这次请求所属的 ToolCall 及其提议模型请求序号：文件工具的后续步骤沿用已登记的那一个，否则登记（[`Self::registered`]）。
    async fn call_of(
        &self,
        request: &ToolRequest,
        key: &ToolKey,
        scope: &RunScope,
        redactor: &Redactor,
    ) -> Result<(String, i64), ToolExecResult> {
        match self.continued_call(key) {
            Some(continued) => Ok(continued),
            None => self.registered(request, scope, redactor).await,
        }
    }

    /// 首次收到的请求：等中继记下提出它的响应，再登记 ToolCall。
    async fn registered(
        &self,
        request: &ToolRequest,
        scope: &RunScope,
        redactor: &Redactor,
    ) -> Result<(String, i64), ToolExecResult> {
        let (proposed_by, proposed_seq) =
            self.wait_for_proposal(request)
                .await
                .map_err(|wait| match wait {
                    Waited::Halted(why) => failed(&why),
                    Waited::Unrecorded(detail) => self.refuse_for_gap(&request.run_id, &detail),
                })?;
        let id = self.register_tool(
            request,
            &scope.workspace_root.path,
            redactor,
            &proposed_by,
            proposed_seq,
        )?;
        Ok((id, proposed_seq))
    }

    /// 交出前按此刻的有效授权核对（[`Self::authorize_tool`]），得到可以交出的 ToolCall。
    async fn ready_tool(
        &self,
        key: &ToolKey,
        prepared: &PreparedTool,
    ) -> Result<ReadyTool, ToolExecResult> {
        let ready = self.authorize_tool(key, prepared).await?;
        #[cfg(test)]
        if let Some(seam) = self.authorized_seam.get() {
            seam(key);
        }
        Ok(ready)
    }

    /// 交出命令之前（票 55）：按现状确认隔离与工具链仍可用，取得本 Run 的执行监督器，以此刻的
    /// 有效授权（[`Self::effective`]）形成该命令的环境与授权，并与监督器、补充授权的来源一同记为该 ToolCall 的
    /// 执行身份。命令声明的资源（票 57）须仍是解析时的同一对象并在最终授权内，否则资源已变化、命令不执行。
    /// 不可用时命令不执行；执行身份记不下来是必要记录失败，按缺口停止 Run。监听只放行该命令声明并核对过的端口
    /// （票 65：只有开发服务器的启动声明它）。
    async fn authorize_tool(
        &self,
        key: &ToolKey,
        prepared: &PreparedTool,
    ) -> Result<ReadyTool, ToolExecResult> {
        let PreparedTool {
            tool_call_id,
            scope,
            redactor,
            declared,
            ..
        } = prepared;
        let slot = prepared.supervisor.clone();
        let run_id = &key.0;
        let toolchain = self.execution_toolchain().map_err(|why| {
            self.not_started(key, tool_call_id, redactor, format!("{why}，命令未执行"))
        })?;
        // 等监督器握手期间停止、取消或缺口也立即生效：不等握手完成或超时。两者同时可见时以停止为准（先核对它）：
        // 它已经生效，握手结局不能因为先被看到而盖过它。
        let spawned = tokio::select! {
            biased;
            why = self.until_halted(key) => {
                return Err(self.not_started(key, tool_call_id, redactor, why));
            }
            spawned = slot.get_or_init(|| async {
                if prepared.spawn_as != *run_id {
                    self.supervisors
                        .spawn_detachable(&prepared.spawn_as)
                        .await
                        .map(Arc::new)
                } else {
                    self.supervisors.spawn(&prepared.spawn_as).await.map(Arc::new)
                }
            }) => {
                spawned.clone()
            }
        };
        let supervisor = spawned.map_err(|e| {
            let detail = format!("执行监督器不可用，命令未执行：{e}");
            self.not_started(key, tool_call_id, redactor, detail)
        })?;
        let Effective {
            mut authorized,
            access,
            approved,
        } = self
            .effective(run_id, &prepared.spawn_as, scope, &toolchain.basis)
            .map_err(|e| self.refuse_for_gap(run_id, &e))?;
        // 记下这份授权依赖的来源：此后的撤销在派发锁内据此拦下它（[`Self::halted`]）。
        if let Some(tool) = unpoisoned(&self.gate.tools).get_mut(key) {
            tool.sources = access.iter().map(|a| source_key(&a.source)).collect();
        }
        let root = std::path::Path::new(&scope.workspace_root.path);
        if let Some(changed) = declared.iter().find(|resource| {
            !approvals::still_same(resource, root)
                || !approvals::covered(&authorized.grant, resource)
        }) {
            let detail = format!(
                "声明的资源 {} 已变化或不在有效授权内，命令未执行",
                changed.requested
            );
            return Err(self.not_started(key, tool_call_id, redactor, detail));
        }
        authorized.grant.listen = declared
            .iter()
            .filter(|resource| resource.action == AccessAction::Listen)
            .filter_map(|resource| approvals::listen_port(&resource.resolved))
            .collect();
        self.store()
            .and_then(|mut s| {
                s.set_tool_call_executor(tool_call_id, supervisor.pid(), &authorized.grant, &access)
                    .map_err(|e| e.to_string())
            })
            .map_err(|e| self.refuse_for_gap(run_id, &format!("ToolCall 执行者写入失败：{e}")))?;
        Ok(ReadyTool {
            tool_call_id: tool_call_id.clone(),
            workspace_root: scope.workspace_root.clone(),
            redactor: redactor.clone(),
            supervisor,
            authorized,
            toolchain,
            resources: declared.iter().cloned().chain(approved).collect(),
            access,
            write: prepared.write.clone(),
        })
    }

    /// 本 Run 此刻的有效授权（票 08、票 57、票 174）：默认范围（Workspace、执行侧数据区、登记的工具链）＋本 Run
    /// 批准过且仍是同一对象的资源（临时，只在本 Run）＋该 Workspace 重验通过的规则。`tmp_identity` 为监督器身份
    /// （Run 工具为 `run_id`，独立单实例 `dev_server` 为新实例 `instance_id`，确保来源 Run 临时目录清理不伤及已接管作业）。
    fn effective(
        &self,
        run_id: &str,
        tmp_identity: &str,
        scope: &RunScope,
        basis: &ExecutionBasis,
    ) -> Result<Effective, String> {
        let mut authorized =
            self.supervisors
                .authorize(tmp_identity, &scope.workspace_root.path, basis)?;
        let (approved, (rule_version, rules)) = {
            let store = self.store()?;
            let read = || -> rusqlite::Result<_> {
                Ok((
                    store.approved_resources(run_id)?,
                    store.workspace_rules(&scope.workspace_id)?,
                ))
            };
            read().map_err(|e| format!("读取有效授权失败：{e}"))?
        };
        let root = std::path::Path::new(&scope.workspace_root.path);
        let (approved, mut access) = approved_access(approved, root);
        let denied = authorized.grant.denied.clone();
        for rule in rules
            .into_iter()
            .filter(|rule| approvals::rule_problem(&rule.path, &denied).is_none())
        {
            let source = AccessSource::Rule {
                rule_id: rule.id,
                rule_version,
            };
            access.push(granted(rule.path, rule.action, source));
        }
        for extra in &access {
            approvals::extend(&mut authorized.grant, &extra.path, extra.action);
        }
        Ok(Effective {
            authorized,
            access,
            approved,
        })
    }

    /// 命令声明了默认范围之外的资源（票 57）：解析为实际资源（与禁区重叠或无法核对的不执行），超出此刻有效授权的
    /// 部分登记审批，等用户答复（[`Self::await_decision`]）。返回解析出的全部声明资源和本次获准的审批身份。
    async fn approve_access(
        &self,
        request: &ToolRequest,
        tool_call_id: &str,
        redactor: &Redactor,
        scope: &RunScope,
    ) -> Result<(Vec<Resource>, Option<String>), ToolExecResult> {
        if request.access.is_empty() {
            return Ok((Vec::new(), None));
        }
        let key = (request.run_id.clone(), request.call_id.clone());
        let refuse = |why: String| self.not_started(&key, tool_call_id, redactor, why);
        let basis = self
            .execution_basis()
            .map_err(|why| refuse(format!("{why}，命令未执行")))?;
        let Effective { authorized, .. } = self
            .effective(&request.run_id, &request.run_id, scope, &basis)
            .map_err(|e| self.not_started_for_gap(&key, tool_call_id, redactor, &e))?;
        let root = std::path::Path::new(&scope.workspace_root.path);
        let declared = self
            .declared(request, root, &authorized.grant.denied)
            .map_err(|why| refuse(files::unopenable(request, why)))?;
        let needed: Vec<Resource> = declared
            .iter()
            .filter(|resource| !approvals::covered(&authorized.grant, resource))
            .cloned()
            .collect();
        let approval_id = if needed.is_empty() {
            None
        } else {
            Some(
                self.ask_user(request, tool_call_id, redactor, &needed)
                    .await?,
            )
        };
        Ok((declared, approval_id))
    }

    /// 超出有效授权的资源登记审批，等用户答复（[`Self::await_decision`]）。批准后返回该审批身份；登记失败按缺口停止 Run。
    async fn ask_user(
        &self,
        request: &ToolRequest,
        tool_call_id: &str,
        redactor: &Redactor,
        needed: &[Resource],
    ) -> Result<String, ToolExecResult> {
        let key = (request.run_id.clone(), request.call_id.clone());
        let expires_at = crate::shared::now_millis() + self.approval_ttl().as_millis() as i64;
        let new = NewApproval {
            run_id: &request.run_id,
            tool_call_id,
            resources: needed,
            purpose: &redactor.redact(&request.purpose),
            expires_at,
        };
        let approval_id = self
            .store()
            .and_then(|mut s| s.request_approval(&new).map_err(|e| e.to_string()))
            .map_err(|e| {
                self.not_started_for_gap(
                    &key,
                    tool_call_id,
                    redactor,
                    &format!("审批登记失败：{e}"),
                )
            })?;
        self.changed(&request.run_id);
        self.await_decision(&key, tool_call_id, redactor, &approval_id, expires_at)
            .await?;
        Ok(approval_id)
    }

    /// 等用户答复：批准才继续；拒绝、超时、Provider 取消、Run 停止或结束都不交出原操作。
    /// 按绝对墙钟时刻 `expires_at` 判定超时（休眠不冻结审批期限，票 175）；核心库读写失败按缺口停止 Run。
    async fn await_decision(
        &self,
        key: &ToolKey,
        tool_call_id: &str,
        redactor: &Redactor,
        approval_id: &str,
        expires_at: i64,
    ) -> Result<(), ToolExecResult> {
        let mut progress = self.progress.subscribe();
        // 等审批即停在可继续边界上（票 58）：暂停期间到达已暂停，批准只更新审批。
        let _parked = Parked::new(self, key);
        loop {
            let settled = self.decision(key, approval_id).map_err(|e| {
                self.not_started_for_gap(
                    key,
                    tool_call_id,
                    redactor,
                    &format!("审批记录读写失败：{e}"),
                )
            })?;
            match settled {
                Some(Ok(())) => return Ok(()),
                Some(Err(why)) => return Err(self.not_started(key, tool_call_id, redactor, why)),
                None => {}
            }
            let remaining_ms = expires_at.saturating_sub(crate::shared::now_millis());
            if remaining_ms <= 0 {
                self.store()
                    .and_then(|mut s| {
                        s.end_approval(approval_id, ApprovalEnd::Expired)
                            .map_err(|e| e.to_string())
                    })
                    .map_err(|e| {
                        self.not_started_for_gap(
                            key,
                            tool_call_id,
                            redactor,
                            &format!("审批超时没能记下：{e}"),
                        )
                    })?;
                self.changed(&key.0);
                continue;
            }
            let slice = std::time::Duration::from_millis((remaining_ms as u64).min(1_000));
            let _ = tokio::time::timeout(slice, progress.changed()).await;
        }
    }

    /// 一次核对：原操作已停止时仍待批即记为过时；返回批准（继续）、其他结局（原因），仍待批为 None。
    fn decision(
        &self,
        key: &ToolKey,
        approval_id: &str,
    ) -> Result<Option<Result<(), String>>, String> {
        let (state, halted) = self.approval_now(key, approval_id)?;
        if halted.is_some() {
            self.changed(&key.0);
        }
        Ok(settled(state, halted))
    }

    /// 在派发锁内读取审批此刻的状态；原操作已停止时（返回其原因）仍待批的审批先记为过时。
    fn approval_now(
        &self,
        key: &ToolKey,
        approval_id: &str,
    ) -> Result<(ApprovalState, Option<String>), String> {
        let tools = unpoisoned(&self.gate.tools);
        let halted = self.halted(&tools, key);
        let mut store = self.store()?;
        let state = match &halted {
            Some(why) => store.end_approval(approval_id, ApprovalEnd::Stale(why)),
            None => store
                .approval(approval_id)
                .map(|view| view.map_or(ApprovalState::Pending, |v| v.state)),
        };
        Ok((state.map_err(|e| e.to_string())?, halted))
    }

    #[cfg(not(test))]
    fn approval_ttl(&self) -> std::time::Duration {
        APPROVAL_TTL
    }

    #[cfg(test)]
    fn approval_ttl(&self) -> std::time::Duration {
        *unpoisoned(&self.approval_ttl)
    }

    /// 能否执行项目命令（票 55）：本次启动的隔离自检已通过，且登记的项目工具链此刻与登记一致。
    /// 返回构造环境与授权的依据；否则为不开始新 Run／不交出命令的原因。读文件系统与核心库。
    fn execution_basis(&self) -> Result<ExecutionBasis, String> {
        self.execution_toolchain().map(|checked| checked.basis)
    }

    fn execution_toolchain(&self) -> Result<CheckedToolchain, String> {
        match self.supervisors.isolation() {
            IsolationCheck::Passed => {}
            IsolationCheck::Pending => return Err("隔离自检尚未完成".into()),
            IsolationCheck::Failed { detail } => {
                return Err(format!("隔离自检未通过（{detail}）"));
            }
        }
        let (basis, tools) = self.toolchain.checked_execution()?;
        Ok(CheckedToolchain { basis, tools })
    }

    /// 受管写入者共用的写入归属协调者（票 63 的恢复与 Run 的写入串行）。
    #[cfg(test)]
    pub fn writes(&self) -> Arc<WriteCoordinator> {
        self.writes.clone()
    }

    /// 首次受管写入前（票 53、票 172）：取得 Workspace 写入归属（若暂停恢复后已持裸 `WriteLease` 则原地升级，
    /// 不二次排队自锁），登记 Change Batch 并捕获写入前基线；基线完整才允许写入。
    async fn write_batch(
        &self,
        request: &ToolRequest,
        tool_call_id: &str,
        redactor: &Redactor,
    ) -> Result<WriteSlot, ToolExecResult> {
        let key = (request.run_id.clone(), request.call_id.clone());
        let slot = self.run_write_slot(&request.run_id)?;
        self.ensure_write_batch(&key, tool_call_id, redactor, &slot)
            .await?;
        Ok(slot)
    }

    /// 确保 `slot` 已持有开放 `ChangeBatch`：若当前为暂停恢复后的裸 `WriteLease` 则原地升级打开新批次，
    /// 若此前批次结算失败持锁未决则明确拒绝写入。
    pub(super) async fn ensure_write_batch(
        &self,
        key: &ToolKey,
        tool_call_id: &str,
        redactor: &Redactor,
        slot: &WriteSlot,
    ) -> Result<(), ToolExecResult> {
        let scope = {
            if self.pause_epoch_frozen(&key.0) {
                return Err(self.not_started(
                    key,
                    tool_call_id,
                    redactor,
                    "Run 已在安全边界暂停，派发代次已冻结，命令未执行".into(),
                ));
            }
            let live = unpoisoned(&self.live);
            let run = live
                .get(&key.0)
                .ok_or_else(|| failed("Run 不在执行中，命令未执行"))?;
            run.write_scope.clone()
        };
        let mut held = tokio::select! {
            biased;
            why = self.until_halted(key) => {
                return Err(self.not_started(key, tool_call_id, redactor, why));
            }
            held = slot.lock() => held,
        };
        match &mut *held {
            WriteState::Open(_) => Ok(()),
            WriteState::SettleFailed {
                batch_id, detail, ..
            } => {
                let why = format!(
                    "上一改动批次 {batch_id} 结算失败，写入归属保持锁定，命令未执行：{detail}"
                );
                Err(self.not_started(key, tool_call_id, redactor, why))
            }
            WriteState::Bare(_) => {
                let WriteState::Bare(lease) = std::mem::replace(&mut *held, WriteState::None)
                else {
                    unreachable!();
                };
                if let Err(why) =
                    self.preflight_run_volumes(std::path::Path::new(&scope.registered_root().path))
                {
                    *held = WriteState::Bare(lease);
                    return Err(self.not_started(key, tool_call_id, redactor, why));
                }
                if let Err(why) = self.checkpoint_room().await {
                    *held = WriteState::Bare(lease);
                    return Err(self.not_started(key, tool_call_id, redactor, why));
                }
                match self
                    .open_batch(key, tool_call_id, redactor, &scope, lease, true)
                    .await
                {
                    Ok(batch) => {
                        *held = WriteState::Open(batch);
                        Ok(())
                    }
                    Err((refused, returned)) => {
                        if let Some(lease) = returned {
                            *held = WriteState::Bare(lease);
                        }
                        Err(refused)
                    }
                }
            }
            WriteState::None => {
                self.preflight_run_volumes(std::path::Path::new(&scope.registered_root().path))
                    .map_err(|why| self.not_started(key, tool_call_id, redactor, why))?;
                self.checkpoint_room()
                    .await
                    .map_err(|why| self.not_started(key, tool_call_id, redactor, why))?;
                let lease = tokio::select! {
                    biased;
                    why = self.until_halted(key) => {
                        return Err(self.not_started(key, tool_call_id, redactor, why));
                    }
                    lease = self.writes.acquire(scope.clone()) => lease,
                };
                match self
                    .open_batch(key, tool_call_id, redactor, &scope, lease, false)
                    .await
                {
                    Ok(batch) => {
                        *held = WriteState::Open(batch);
                        Ok(())
                    }
                    Err((refused, _)) => Err(refused),
                }
            }
        }
    }

    /// 持有写入归属后：两段式登记批次与基线（[`baseline::capture_workspace`]）。基线不完整时拒绝本次命令
    /// （原本持裸 `WriteLease` 时归还裸租约，否则释放归属）；批次或基线记不下来是必要记录失败，按缺口停止 Run。
    async fn open_batch(
        &self,
        key: &ToolKey,
        tool_call_id: &str,
        redactor: &Redactor,
        scope: &WriteScope,
        lease: WriteLease,
        keep_bare_on_refusal: bool,
    ) -> Result<HeldBatch, (ToolExecResult, Option<WriteLease>)> {
        let run_id = &key.0;
        let unrecorded = |detail: String| {
            let _ = self.not_started(key, tool_call_id, redactor, format!("{detail}，命令未执行"));
            (self.refuse_for_gap(run_id, &detail), None)
        };
        let scan = match self.wait_for_baseline_scan(key, scope).await {
            Ok(scan) => scan,
            Err(why) => {
                return Err((
                    self.not_started(key, tool_call_id, redactor, why),
                    keep_bare_on_refusal.then_some(lease),
                ));
            }
        };
        // 动作点复检：新建 Change Batch 登记前再核验空间（票 171）。
        if let Err(why) =
            self.preflight_run_volumes(std::path::Path::new(&scope.registered_root().path))
        {
            return Err((
                self.not_started(key, tool_call_id, redactor, why),
                keep_bare_on_refusal.then_some(lease),
            ));
        }
        let batch = match self
            .store()
            .and_then(|mut s| s.begin_change_batch(run_id).map_err(|e| e.to_string()))
        {
            Ok(batch) => batch,
            Err(e) => return Err(unrecorded(format!("Change Batch 登记失败：{e}"))),
        };
        self.changed(run_id);
        let captured = match self.capture_baseline(scope, redactor, scan).await {
            Ok(captured) => captured,
            Err(e) => {
                self.storage_full.observe_io_error(
                    &e,
                    self.area.root(),
                    durio_protocol::app::StorageVolumeRole::AppData,
                    "写入前基线内容保存失败",
                );
                return Err(unrecorded(format!("写入前基线内容保存失败：{e}")));
            }
        };
        if let Err(e) = self.store().and_then(|mut s| {
            s.record_baseline(&batch, &scope.registered_root().path, &captured)
                .map_err(|e| e.to_string())
        }) {
            return Err(unrecorded(format!("写入前基线写入失败：{e}")));
        }
        self.changed(run_id);
        if captured.complete() {
            return Ok(HeldBatch(Some(
                self.batch_owner(run_id, batch, redactor, lease),
            )));
        }
        let gaps = captured.gaps.len();
        let detail = format!("写入前基线不完整（{gaps} 项未能保护），未开始写入，命令未执行");
        Err((
            self.not_started(key, tool_call_id, redactor, detail),
            keep_bare_on_refusal.then_some(lease),
        ))
    }

    /// 新的写入批次登记之前（票 127）：检查点占用超过上限时先清理可以安全清理的，仍超过就不开始写入。
    async fn checkpoint_room(&self) -> Result<(), String> {
        let limits = crate::checkpoint_retention::LIMITS;
        #[cfg(test)]
        let limits = self.checkpoint_limits.get().copied().unwrap_or(limits);
        let retention = crate::checkpoint_retention::Retention::with_limits(
            self.store.clone(),
            self.blobs.clone(),
            limits,
        );
        self.blocking_work("检查点容量核对", move || retention.make_room())
            .await
            .unwrap_or_else(|_| Err("检查点容量核对没有完成，命令未执行".into()))
    }

    async fn wait_for_baseline_scan(
        &self,
        key: &ToolKey,
        scope: &WriteScope,
    ) -> Result<DiskPhaseLease, String> {
        let _parked = Parked::new(self, key);
        tokio::select! {
            biased;
            why = self.until_halted(key) => Err(why),
            scan = self.writes.protect_baseline(scope) => Ok(scan),
        }
    }

    async fn capture_baseline(
        &self,
        scope: &WriteScope,
        redactor: &Redactor,
        scan: DiskPhaseLease,
    ) -> std::io::Result<baseline::Capture> {
        let (root, secrets, blobs) = (
            scope.registered_root(),
            redactor.clone(),
            self.blobs.clone(),
        );
        #[cfg(test)]
        let after_read = self.baseline_after_read.get().cloned();
        self.blocking_work("写入前基线捕获", move || {
            // 即使异步等待者退出，磁盘扫描仍由阻塞任务持有此阶段，直到最后一次核对结束。
            let _scan = scan;
            baseline::capture_workspace(&root, &secrets, &blobs, &|_path| {
                #[cfg(test)]
                if let Some(after_read) = &after_read {
                    after_read(_path);
                }
            })
        })
        .await
        .unwrap_or_else(|_| {
            Err(std::io::Error::new(
                std::io::ErrorKind::Interrupted,
                "写入前基线捕获未完成",
            ))
        })
    }

    fn batch_owner(
        &self,
        run_id: &str,
        batch_id: String,
        redactor: &Redactor,
        lease: WriteLease,
    ) -> Settle {
        Settle {
            completion: self.completion.clone(),
            lease,
            unsettled_leases: self.unsettled_leases.clone(),
            store: self.store.clone(),
            blobs: self.blobs.clone(),
            batch_id,
            run_id: run_id.to_owned(),
            secrets: redactor.clone(),
            notify: self.notify.clone(),
        }
    }

    /// 等到该 ToolCall 不能再继续（Provider 取消、Run 缺口或结束），返回原因。
    async fn until_halted(&self, key: &ToolKey) -> String {
        let mut progress = self.progress.subscribe();
        loop {
            if let Some(why) = self.halted(&unpoisoned(&self.gate.tools), key) {
                return why;
            }
            // 发送端属于 self，不会关闭。
            let _ = progress.changed().await;
        }
    }

    /// 已知尚未派发时必要记录失败：先阻止该 Run 的后续派发，再尽量记下当前操作未执行。
    /// 必要记录的原错误仍为 gap；ToolCall 结束事实自身也写不下时，沿既有不可靠记录路径拒绝。
    fn not_started_for_gap(
        &self,
        key: &ToolKey,
        tool_call_id: &str,
        redactor: &Redactor,
        detail: &str,
    ) -> ToolExecResult {
        let detail = format!("{detail}；本次命令未执行");
        self.record_gap(&key.0, &detail);
        self.not_started(
            key,
            tool_call_id,
            redactor,
            format!("{detail}；记录不可靠，Run 已停止"),
        )
    }

    /// 命令不执行：记下未执行及原因，回复 Provider。
    fn not_started(
        &self,
        key: &ToolKey,
        tool_call_id: &str,
        redactor: &Redactor,
        detail: String,
    ) -> ToolExecResult {
        let end = ToolEnd::NotStarted { detail };
        let fact = ToolFact {
            git_effects: self.finish_git(key),
            step: self.step_of(key),
            end: &end,
            output: None,
            stop_requested: self.stop_requested(key),
            host_stop: self.host_stop(key),
            process: None,
        };
        match self.record_tool_end(&key.0, tool_call_id, fact, redactor) {
            Ok(_) => tool_reply(end, None),
            Err(gap) => gap,
        }
    }

    /// 等中继记下提出该调用的响应（Provider 可能先于中继落盘拿到响应）。返回提出它的 ModelRequest 与单调序号。
    /// 等待期间该 ToolCall 被取消或 Run 停止时不再等。
    async fn wait_for_proposal(&self, request: &ToolRequest) -> Result<(String, i64), Waited> {
        let mut progress = self.progress.subscribe();
        let deadline = tokio::time::Instant::now() + PROPOSAL_WAIT;
        loop {
            if let Some(settled) = self.proposal_or_halt(request) {
                return settled;
            }
            if tokio::time::timeout_at(deadline, progress.changed())
                .await
                .is_err()
            {
                let model_call_id = &request.model_call_id;
                let detail = format!("提出工具调用 {model_call_id} 的模型响应没有记录");
                return Err(Waited::Unrecorded(detail));
            }
        }
    }

    /// 等待的一次核对：已停止、已找到提出它的模型调用，或读取失败时有结论；否则还要等。
    fn proposal_or_halt(&self, request: &ToolRequest) -> Option<Result<(String, i64), Waited>> {
        let key = (request.run_id.clone(), request.call_id.clone());
        if let Some(why) = self.halted(&unpoisoned(&self.gate.tools), &key) {
            return Some(Err(Waited::Halted(why)));
        }
        let found = self.store().and_then(|s| {
            s.proposal_with_seq(&request.run_id, &request.model_call_id)
                .map_err(|e| e.to_string())
        });
        match found {
            Ok(None) => None,
            Ok(Some(proposal)) => Some(Ok(proposal)),
            Err(e) => {
                let detail = format!("无法读取提出该工具调用的模型调用记录：{e}");
                Some(Err(Waited::Unrecorded(detail)))
            }
        }
    }

    /// 准备中的 ToolCall 能否继续的唯一判定：Provider 没有取消、Run 没有记录缺口、用户没有停止它（票 59）、它依赖的
    /// 补充授权没有被撤销（票 59），且 Run 仍在执行。每个等待之后与派发时都以它核对；`tools` 是持有中的锁，取消、
    /// 缺口、停止、撤销与 Run 结束都在这把锁内生效（[`Self::cancel_tool`]、[`DispatchGate::locked`]、
    /// [`Self::stop_run`]、[`Self::revoke_source`]），派发因此不会与它们互相错过。
    fn halted(&self, tools: &HashMap<ToolKey, ToolLife>, key: &ToolKey) -> Option<String> {
        let Some(tool) = tools.get(key).filter(|tool| !tool.cancelled) else {
            return Some("Provider 已请求停止，命令未执行".into());
        };
        self.not_running(&key.0)
            .map(|why| format!("{why}，命令未执行"))
            .or_else(|| {
                let revoked = unpoisoned(&self.gate.revoked);
                let source = tool.sources.iter().find(|s| revoked.contains(*s))?;
                Some(format!("{REVOKED}（{source}），命令未执行"))
            })
    }

    /// 普通命令也只在通过最终核对后记录交出意图；记不下或拒绝时命令未交出。
    fn dispatch(
        &self,
        key: &ToolKey,
        ready: &ReadyTool,
        command: &str,
    ) -> Result<impl Future<Output = ExecOutcome> + use<>, Undispatched> {
        // 票 72：重开时据此区分「确定未执行」与「已交出、结局未知」。
        self.dispatch_after_record(key, ready, command, &mut || {
            self.store()
                .and_then(|mut s| {
                    s.mark_tool_handed_over(&ready.tool_call_id, true)
                        .map_err(|e| e.to_string())
                })
                .map_err(|e| format!("交出记录没能写入核心库，命令未执行：{e}"))
        })?
        .map_err(Undispatched::Halted)
    }

    /// 只在真正交出时执行必要的短提交；错误交回锁外记录，不在持锁期间等待。
    fn dispatch_after_record(
        &self,
        key: &ToolKey,
        ready: &ReadyTool,
        command: &str,
        record: &mut dyn FnMut() -> Result<(), String>,
    ) -> Result<Result<impl Future<Output = ExecOutcome> + use<>, String>, Undispatched> {
        let supervisor = &ready.supervisor;
        let (started, process) = tokio::sync::oneshot::channel();
        let dispatched = self.dispatch_ready_with(key, ready, |tool| {
            record()?;
            let exec_id = supervisor.next_exec_id();
            let outcome = supervisor.exec_observed(
                exec_id,
                command,
                &ready.workspace_root.path,
                &ready.authorized,
                Some(started),
            );
            tool.exec = Some((supervisor.clone(), exec_id));
            Ok(outcome)
        })?;
        if dispatched.is_ok() {
            self.record_process(&key.0, &ready.tool_call_id, process);
        }
        Ok(dispatched)
    }

    /// 只有启动进程的派发携带 profile。生命周期通过后，在同一锁内重验实际对象，再同步记录和入队。
    fn dispatch_ready_with<T>(
        &self,
        key: &ToolKey,
        ready: &ReadyTool,
        act: impl FnOnce(&mut ToolLife) -> T,
    ) -> Result<T, Undispatched> {
        self.dispatch_with(key, |tool| {
            self.check_handoff(ready)
                .map_err(|why| Undispatched::Halted(format!("{why}，命令未执行")))?;
            tool.observe_git(&ready.workspace_root.path);
            Ok(act(tool))
        })?
    }

    fn check_handoff(&self, ready: &ReadyTool) -> Result<(), String> {
        if self.execution_toolchain()? != ready.toolchain {
            return Err("项目工具链在形成授权后已变化".into());
        }
        ready.check_resources()
    }

    /// 票 72／票 171：监督器回报命令进程启动时记下它的身份（组长与启动时刻），重开后据此核对遗留的进程组。
    /// 写入失败时保留结构化分类（命中满盘即触发全局门禁），记入收束诊断与 Run 缺口，绝不静默吞错。
    fn record_process(
        &self,
        run_id: &str,
        tool_call_id: &str,
        process: tokio::sync::oneshot::Receiver<crate::supervisor::ExecProcess>,
    ) {
        let store = self.store.clone();
        let completion = self.completion.clone();
        let notify = self.notify.clone();
        let run_id = run_id.to_owned();
        let tool_call_id = tool_call_id.to_owned();
        let record = self.runtime.spawn(async move {
            let Ok(process) = process.await else {
                return;
            };
            let recorded = CoreStore::lock(&store).and_then(|mut s| {
                s.set_tool_call_process(&tool_call_id, process.leader, process.started_micros)
                    .map_err(|e| {
                        s.observe_sqlite_error(&e, "ToolCall 进程身份写入失败");
                        e.to_string()
                    })
            });
            if let Err(e) = recorded {
                let problem = format!("ToolCall {tool_call_id} 的进程身份没能记下：{e}");
                eprintln!("[durio] {problem}");
                completion.record_problem(problem.clone());
                if let Ok(mut s) = CoreStore::lock(&store) {
                    let _ = s.record_trace_gap(&run_id, &problem);
                }
                notify(UiEvent::RunChanged(RunChanged { run_id }));
            }
        });
        self.keep_work("工具进程身份记录", record, false);
    }

    /// 派发点的核对：在派发锁内确认该 ToolCall 仍可继续、Run 没有暂停，再执行 `act`（同在锁内）。
    fn dispatch_with<T>(
        &self,
        key: &ToolKey,
        act: impl FnOnce(&mut ToolLife) -> T,
    ) -> Result<T, Undispatched> {
        self.supervisors
            .lifecycle
            .decide(|| {
                let mut tools = unpoisoned(&self.gate.tools);
                if let Some(why) = self.halted(&tools, key) {
                    return Err(Undispatched::Halted(why));
                }
                if self.pause_holds(&key.0) {
                    return Err(Undispatched::Paused);
                }
                let snap = self.execution_gate.snapshot();
                if snap.is_observing_disconnected() {
                    return Err(Undispatched::Halted(
                        snap.blocking_reason()
                            .unwrap_or_else(|| "Gateway 处于失联观测态，命令未执行".into()),
                    ));
                }
                if tools
                    .get(key)
                    .is_some_and(|tool| tool.disconnect_epoch != snap.disconnect_epoch)
                {
                    return Err(Undispatched::Halted(
                        "连接曾进入失联观测态，旧代次工具调用已拒绝，命令未执行".into(),
                    ));
                }
                if snap.is_power_gated() {
                    return Err(Undispatched::PowerGated);
                }
                if let Some(drift) = tools
                    .get(key)
                    .and_then(|tool| tool.invalidated_by_drift.clone())
                {
                    return Err(Undispatched::Halted(drift));
                }
                #[cfg(test)]
                if let Some(checked) = self.dispatch_checked.get() {
                    checked(key);
                }
                Ok(act(tools
                    .get_mut(key)
                    .expect("halted 已核对该 ToolCall 仍在")))
            })
            .map_err(Undispatched::Halted)?
    }

    fn register_tool(
        &self,
        request: &ToolRequest,
        workspace_root: &str,
        redactor: &Redactor,
        proposed_by: &str,
        proposed_seq: i64,
    ) -> Result<String, ToolExecResult> {
        let command = redactor.redact(&request.command);
        let new = NewToolCall {
            run_id: &request.run_id,
            provider_call_id: &request.call_id,
            model_call_id: &request.model_call_id,
            tool: request.tool,
            command: &command,
            workspace_root,
            executor: EXECUTOR,
            proposed_by,
        };
        let registered = self
            .store()
            .map_err(|e| self.refuse_for_gap(&request.run_id, &format!("ToolCall 登记失败：{e}")))?
            .register_tool_call(&new);
        let refused = match registered {
            Ok(id) => {
                let key = (request.run_id.clone(), request.call_id.clone());
                if let Some(tool) = unpoisoned(&self.gate.tools).get_mut(&key) {
                    tool.proposed_model_seq = Some(proposed_seq);
                }
                self.track_file_call(request, &id);
                self.changed(&request.run_id);
                return Ok(id);
            }
            Err(RegisterError::Duplicate) => failed("同一 ToolCall 已登记过，不再执行"),
            Err(RegisterError::Store(e)) => {
                self.refuse_for_gap(&request.run_id, &format!("ToolCall 登记失败：{e}"))
            }
        };
        Err(refused)
    }

    /// 交出并等命令的结局。暂停在最后一次等待之后才生效时派发点不交出，等用户继续后重新核对授权再交出（票 58）。
    async fn run_tool(&self, request: &ToolRequest, mut prepared: PreparedTool) -> ToolExecResult {
        let key = (request.run_id.clone(), request.call_id.clone());
        if let Some(file) = prepared.file_write.take() {
            return self.run_file_write(&key, &prepared, file).await;
        }
        loop {
            let ready = match self.ready_tool(&key, &prepared).await {
                Ok(ready) => ready,
                Err(refused) => return refused,
            };
            let why = match self.dispatch_check(request, &prepared, &key, &ready) {
                Ok((check, outcome)) => {
                    return self.finish_dispatched(&key, &ready, check, outcome).await;
                }
                Err(Undispatched::Halted(why)) => why,
                Err(Undispatched::Paused) => {
                    let Err(why) = self.until_resumed(&key).await else {
                        if services::writes(request)
                            && let Err(refused) = self
                                .ensure_write_batch(
                                    &key,
                                    &prepared.tool_call_id,
                                    &prepared.redactor,
                                    &prepared.write,
                                )
                                .await
                        {
                            return refused;
                        }
                        continue;
                    };
                    why
                }
                Err(Undispatched::PowerGated) => {
                    let Err(why) = self.until_power_awake(&key).await else {
                        continue;
                    };
                    why
                }
            };
            let end = ToolEnd::NotStarted { detail: why };
            return self.finish_tool(&key, &ready.as_done(), end, None, &None);
        }
    }

    async fn finish_dispatched(
        &self,
        key: &ToolKey,
        ready: &ReadyTool,
        check: Option<verification::Started>,
        outcome: impl Future<Output = ExecOutcome>,
    ) -> ToolExecResult {
        let outcome = outcome.await;
        if let Some(tool) = unpoisoned(&self.gate.tools).get_mut(key) {
            tool.exec = None;
        }
        let process = process_of(&outcome);
        let (end, output) = tool_state(outcome);
        let checked = check.map(|check| (check, execution_of(&end)));
        let result = self.finish_tool(key, &ready.as_done(), end, output.as_deref(), &process);
        self.check_finished(checked, ready, output.as_deref());
        self.hold_if_unsettled(key, ready, process);
        result
    }

    /// 票 67／68：记下检查开端（这次复验此刻不应运行时不交出，原因同派发点之前的停止），再交出命令。
    fn dispatch_check(
        &self,
        request: &ToolRequest,
        prepared: &PreparedTool,
        key: &ToolKey,
        ready: &ReadyTool,
    ) -> Result<
        (
            Option<verification::Started>,
            impl Future<Output = ExecOutcome> + use<>,
        ),
        Undispatched,
    > {
        let check = self
            .check_started(request, prepared, ready)
            .map_err(Undispatched::Halted)?;
        Ok((check, self.dispatch(key, ready, &prepared.exec)?))
    }

    /// 票 67：shell 命令是 Run 所属 Task 当前计划中某个条目的命令时，交出前记下检查开端（被测输入、未保存缓冲与
    /// 宿主为它构造的环境）；文件工具与计划之外的命令为 None。票 68：这次复验此刻不应运行（修复已停止、相同输入上
    /// 已有结果、上次结局未知）时为 Err（原因与下一步），命令不交出。
    fn check_started(
        &self,
        request: &ToolRequest,
        prepared: &PreparedTool,
        ready: &ReadyTool,
    ) -> Result<Option<verification::Started>, String> {
        if request.file.is_some() {
            return Ok(None);
        }
        let redactor = &ready.redactor;
        let environment = CheckEnvironment {
            variables: ready
                .authorized
                .env
                .iter()
                .map(|(name, value)| (name.clone(), redactor.redact(value)))
                .collect(),
            tools: verification::tool_lines(&ready.toolchain.tools),
        };
        verification::start(
            &self.store,
            &self.blobs,
            &request.run_id,
            &prepared.scope.workspace_id,
            &ready.workspace_root.path,
            &request.command,
            environment,
        )
    }

    /// 票 67：命令的结局记下之后，把检查开端连同执行事实与（已脱敏的）输出记为检查证据。
    fn check_finished(
        &self,
        checked: Option<(verification::Started, CheckExecution)>,
        ready: &ReadyTool,
        output: Option<&str>,
    ) {
        let Some((check, execution)) = checked else {
            return;
        };
        let output = output.map(|o| ready.redactor.redact(o));
        verification::finish(
            &self.store,
            check,
            &ready.tool_call_id,
            execution,
            output.as_deref(),
        );
    }

    /// 记下命令的结局（含宿主为何要求停止、进程组的组长与收束结果）并得到交还 Provider 的结果（记不下来是缺口回复）。
    fn finish_tool(
        &self,
        key: &ToolKey,
        ready: &Done<'_>,
        end: ToolEnd,
        output: Option<&str>,
        process: &Option<(Option<u32>, ProcessCollection)>,
    ) -> ToolExecResult {
        let fact = ToolFact {
            git_effects: self.finish_git(key),
            step: self.step_of(key),
            end: &end,
            output,
            stop_requested: self.stop_requested(key),
            host_stop: self.host_stop(key),
            process: process.as_ref(),
        };
        match self.record_tool_end(&key.0, ready.tool_call_id, fact, ready.redactor) {
            Ok(saved) => {
                self.remember_read(key, &end, saved.as_ref());
                tool_reply(end, saved.as_ref())
            }
            Err(gap) => gap,
        }
    }

    /// 收束未确认时保持写入归属直到核对为止（[`Self::hold_until_settled`]）。
    fn hold_if_unsettled(
        &self,
        key: &ToolKey,
        ready: &ReadyTool,
        process: Option<(Option<u32>, ProcessCollection)>,
    ) {
        if let Some((group, ProcessCollection::Pending { running, .. })) = process {
            let pending = Unsettled {
                run_id: key.0.clone(),
                tool_call_id: ready.tool_call_id.clone(),
                group,
                forced: !running.is_empty(),
            };
            self.hold_until_settled(pending, ready.write.clone());
        }
    }

    /// 收束未确认（票 59）：保持命令持有的写入归属，按间隔核对它的进程组，直到组里已没有运行中的成员才记下已收束并
    /// 释放。没有可核对的进程组（身份不明）时一直保持。只观察、不发信号：组号可能已被复用。
    fn hold_until_settled(&self, pending: Unsettled, write: WriteSlot) {
        let Some(group) = pending.group else {
            return unpoisoned(&self.unsettled).push((pending.run_id, write));
        };
        *unpoisoned(&self.settling_processes)
            .entry(pending.run_id.clone())
            .or_default() += 1;
        let (store, notify) = (self.store.clone(), self.notify.clone());
        let settling = self.settling_processes.clone();
        let unsettled = self.unsettled.clone();
        let completion = self.completion.clone();
        let observe = self.runtime.spawn(async move {
            let platform = durio_platform::current();
            while !durio_platform::running_members(&platform, group).is_ok_and(|r| r.is_empty()) {
                tokio::time::sleep(SETTLE_PROBE).await;
            }
            let settled = ProcessCollection::Collected {
                forced: pending.forced,
            };
            let recorded = CoreStore::lock(&store).and_then(|mut s| {
                s.settle_tool_collection(&pending.tool_call_id, &settled)
                    .map_err(|e| {
                        s.observe_sqlite_error(&e, "ToolCall 收束结果写入失败");
                        e.to_string()
                    })
            });
            if let Err(e) = recorded {
                let problem = format!(
                    "ToolCall {} 的收束结果没能记下，写入归属继续保留：{e}",
                    pending.tool_call_id
                );
                eprintln!("[durio] {problem}");
                completion.record_problem(problem);
                unpoisoned(&unsettled).push((pending.run_id.clone(), write));
            } else {
                drop(write);
            }
            {
                let mut counts = unpoisoned(&settling);
                if let Some(count) = counts.get_mut(&pending.run_id) {
                    *count = count.saturating_sub(1);
                    if *count == 0 {
                        counts.remove(&pending.run_id);
                    }
                }
            }
            notify(UiEvent::RunChanged(RunChanged {
                run_id: pending.run_id,
            }));
        });
        self.keep_work("工具进程组收束核对", observe, true);
    }

    /// 记下 ToolCall 的结束事实：完整输出先存 Blob，再写核心库；返回已保存的输出。失败按 Trace 缺口
    /// 停止该 Run，返回给 Provider 的缺口回复（结果不交出）。
    fn record_tool_end(
        &self,
        run_id: &str,
        tool_call_id: &str,
        fact: ToolFact<'_>,
        redactor: &Redactor,
    ) -> Result<Option<BlobRef>, ToolExecResult> {
        let saved = fact
            .output
            .map(|o| {
                self.blobs
                    .put(redactor.redact(o).as_bytes(), "text/plain; charset=utf-8")
                    .map_err(|e| format!("工具输出保存失败：{e}"))
            })
            .transpose();
        let written = saved.and_then(|blob| {
            let end = ToolCallEnd {
                git_effects: fact.git_effects.as_ref(),
                state: fact.end,
                output: blob.as_ref(),
                stop_requested: fact.stop_requested,
                host_stop: fact.host_stop.as_deref(),
                process: fact
                    .process
                    .map(|(leader, collection)| (*leader, collection)),
            };
            let mut store = self.store()?;
            match fact.step {
                None => store.finish_tool_call(tool_call_id, &end),
                Some((step, last)) => store.finish_tool_step(tool_call_id, step, &end, last),
            }
            .map_err(|e| format!("ToolCall 结果写入失败：{e}"))?;
            Ok(blob)
        });
        self.changed(run_id);
        written.map_err(|detail| {
            // 未执行的原原因也是事实：结束记录与 gap 均失败时，后续错误不能遮住它。
            let detail = match fact.end {
                ToolEnd::NotStarted { detail: why } => format!("{why}；{detail}"),
                _ => detail,
            };
            self.refuse_for_gap(run_id, &detail)
        })
    }

    /// 该 ToolCall 是否收到过 Provider 的停止请求（取自其生命周期，与它的实际结局无关）。
    fn stop_requested(&self, key: &ToolKey) -> bool {
        unpoisoned(&self.gate.tools)
            .get(key)
            .is_some_and(|tool| tool.cancelled)
    }

    /// 宿主为何要求停止该 ToolCall（取自其生命周期，与它的实际结局无关）。
    fn host_stop(&self, key: &ToolKey) -> Option<String> {
        unpoisoned(&self.gate.tools)
            .get(key)
            .and_then(|tool| tool.host_stop.clone())
    }

    /// Provider 取消 ToolCall：任何阶段都记下；已交给执行监督器的命令随即停止（先协作、宽限期满再强制终止）。
    fn cancel_tool(&self, run_id: &str, call_id: &str) {
        let mut tools = unpoisoned(&self.gate.tools);
        let Some(tool) = tools.get_mut(&(run_id.to_owned(), call_id.to_owned())) else {
            return;
        };
        tool.cancelled = true;
        if let Some((supervisor, exec_id)) = &tool.exec {
            supervisor.stop(*exec_id, STOP_GRACE);
        }
        drop(tools);
        self.wake_tools();
    }

    /// 必要记录失败：记下缺口、停止该 Run，回复 Provider 命令结果不会交出。
    fn refuse_for_gap(&self, run_id: &str, detail: &str) -> ToolExecResult {
        self.record_gap(run_id, detail);
        failed(&format!("{detail}；记录不可靠，Run 已停止"))
    }

    /// 停止该 Run（先生效，之后不会再有命令入队），再尽量把缺口写入核心库。
    fn record_gap(&self, run_id: &str, detail: &str) {
        self.stop_for_gap(run_id, detail);
        if let Ok(mut store) = self.store() {
            let _ = store.record_trace_gap(run_id, detail);
        }
        self.changed(run_id);
    }

    /// Gateway 读取一次 ToolCall 的完整输出。读取 token 属于仍有效的该 Run、ToolCall 属于该 Run 且结果已记录、
    /// 请求的 Blob 正是它登记的输出，才交出字节；不提供其他内容。核对与登记在途交付在同一把锁内完成，
    /// 撤销（Run 结束、停止、缺口）之后不会再开始交付。Blob 的读出与写出都在交付任务里，不占用事件循环。
    fn on_tool_read(self: &Arc<Self>, read: ToolOutputRead) {
        let ToolOutputRead {
            run_id,
            call_id,
            blob_id,
            read_token,
            stream,
        } = read;
        let mut live = unpoisoned(&self.live);
        let checked = self
            .read_allowed(&live, &run_id, &read_token)
            .map_err(ReadRefusal::Denied)
            .and_then(|()| self.owns_output(&run_id, &call_id, &blob_id));
        let refusal = match checked {
            Ok(()) => {
                let delivery = self.clone().deliver_output(run_id.clone(), blob_id, stream);
                let reply = tokio::spawn(delivery);
                let run = live
                    .get_mut(&run_id)
                    .expect("读取资格已核对该 Run 仍在执行");
                return run.reads.push(self.keep_work("工具输出交付", reply, true));
            }
            Err(ReadRefusal::Denied(detail)) => detail,
            Err(ReadRefusal::Undeliverable(detail)) => {
                drop(live);
                self.record_gap(&run_id, &detail);
                detail
            }
        };
        let answer = tokio::spawn(answer_tool_read(stream, Err(refusal)));
        self.keep_work("工具输出拒绝答复", answer, true);
    }

    /// 交付已核对的输出：在阻塞线程上读出 Blob 并核对内容与标识（票 71），再写给 Gateway。读不出来或内容不符时结果
    /// 无法交付：先回复拒绝原因，再按缺口停止该 Run（停止会收束本任务，所以先回复）。
    async fn deliver_output(self: Arc<Self>, run_id: String, blob_id: String, stream: UnixStream) {
        let (blobs, id) = (self.blobs.clone(), blob_id.clone());
        let read = self
            .blocking_work("工具输出 Blob 读取", move || blobs.get_verified(&id))
            .await
            .unwrap_or_else(|_| {
                Err(std::io::Error::new(
                    std::io::ErrorKind::Interrupted,
                    "工具输出读取未完成",
                ))
            });
        match read {
            Ok(bytes) => answer_tool_read(stream, Ok((blob_id, bytes))).await,
            Err(e) => {
                let detail = format!("工具输出读取失败（Blob {blob_id}）：{e}");
                answer_tool_read(stream, Err(detail.clone())).await;
                self.record_gap(&run_id, &detail);
            }
        }
    }

    /// 读取资格：该 Run 仍在执行、没有记录缺口，且 token 是它的读取 token。
    fn read_allowed(
        &self,
        live: &HashMap<String, LiveRun>,
        run_id: &str,
        token: &str,
    ) -> Result<(), String> {
        let valid = live.get(run_id).is_some_and(|run| {
            constant_time_eq(run.tool_output_token.as_bytes(), token.as_bytes())
        });
        if !valid || unpoisoned(&self.gate.gaps).contains_key(run_id) {
            return Err("读取资格无效或已撤销".into());
        }
        Ok(())
    }

    /// 请求的 Blob 正是该 Run 的该 ToolCall 已记录的完整输出。
    fn owns_output(&self, run_id: &str, call_id: &str, blob_id: &str) -> Result<(), ReadRefusal> {
        let recorded = self
            .store()
            .and_then(|s| {
                s.recorded_tool_output(run_id, call_id)
                    .map_err(|e| e.to_string())
            })
            .map_err(|e| ReadRefusal::Undeliverable(format!("无法读取 ToolCall 记录：{e}")))?;
        let denied = |detail: &str| Err(ReadRefusal::Denied(detail.into()));
        match recorded {
            None => denied("该 Run 没有这个 ToolCall"),
            Some(outputs) if outputs.is_empty() => denied("该 ToolCall 的结果尚未记录"),
            Some(outputs) if !outputs.iter().any(|o| o == blob_id) => {
                denied("请求的 Blob 不是该 ToolCall 的输出")
            }
            Some(_) => Ok(()),
        }
    }

    fn close_endpoint(&self, run_id: &str) {
        self.relay.close_run(run_id);
    }

    /// 宿主此刻已知全部上游凭证的脱敏器。
    pub(crate) fn redactor(&self) -> Redactor {
        self.sources.known_secrets().redactor()
    }

    fn write(&self, run_id: &str, op: impl FnOnce(&mut CoreStore) -> rusqlite::Result<()>) {
        let result = self
            .store()
            .and_then(|mut store| op(&mut store).map_err(|e| e.to_string()));
        if let Err(e) = result {
            let detail = format!("Run 状态写入核心库失败：{e}");
            eprintln!("[durio] Run {run_id} {detail}");
            self.record_gap(run_id, &detail);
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
            && let Some(gap) = unpoisoned(&self.gate.gaps).get(&run.id)
        {
            run.trace_gap = Some(format!("{gap}（缺口本身未能写入核心库）"));
        }
        if let Some(durio_protocol::app::RunPause::Paused {
            lease_hold_reason,
            resuming,
            ..
        }) = run.pause.as_deref_mut()
        {
            let in_pending_resumes = unpoisoned(&self.queue)
                .pending_resumes
                .iter()
                .any(|r| r.run_id == run.id);
            let has_reservation = unpoisoned(&self.live).get(&run.id).is_some_and(|live| {
                live.resume_reservation
                    .as_ref()
                    .is_some_and(|h| !h.is_cancelled())
            });
            *resuming = in_pending_resumes || has_reservation;
            if lease_hold_reason.is_none()
                && let Some(reason) = unpoisoned(&self.gate.pauses)
                    .get(&run.id)
                    .and_then(|gate| gate.lease_hold_reason.clone())
            {
                *lease_hold_reason = Some(reason);
            }
        }
        run
    }

    fn changed(&self, run_id: &str) {
        (self.notify)(UiEvent::RunChanged(RunChanged {
            run_id: run_id.to_owned(),
        }));
    }

    fn store(&self) -> Result<crate::store::CoreStoreGuard<'_>, String> {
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

/// 等待审批的一次核对的结论（纯函数）：原操作已停止时为其原因；批准为继续；拒绝、超时、过时为原因；仍待批为 None。
fn settled(state: ApprovalState, halted: Option<String>) -> Option<Result<(), String>> {
    if let Some(why) = halted {
        return Some(Err(why));
    }
    match state {
        ApprovalState::Pending => None,
        ApprovalState::Approved { .. } => Some(Ok(())),
        ApprovalState::Denied { .. } => Some(Err("用户拒绝了越界访问，命令未执行".into())),
        ApprovalState::Expired { .. } => Some(Err("审批超时，命令未执行".into())),
        ApprovalState::Stale { detail, .. } => Some(Err(detail)),
        ApprovalState::Revoked { .. } => Some(Err("批准已撤销，命令未执行".into())),
    }
}

/// 答复的结论 → 交给界面的结果（纯函数）。
fn answer_of((decided, approval): (Decided, durio_protocol::app::ApprovalView)) -> ApprovalAnswer {
    match decided {
        Decided::Applied => ApprovalAnswer::Applied { approval },
        Decided::Repeated => ApprovalAnswer::Repeated { approval },
        Decided::Refused => ApprovalAnswer::Refused { approval },
    }
}

/// 本 Run 批准过、仍是同一对象的资源及其授权来源。将实际加入 profile 的对象保留到最终派发时重验。
/// 保留为作业的批准（票 66 裁定 Q1）只是那个作业的授权，不进入本 Run 之后命令的授权。
fn approved_access(
    approved: Vec<(String, Vec<approvals::Resource>)>,
    root: &std::path::Path,
) -> (Vec<Resource>, Vec<GrantedAccess>) {
    approved
        .into_iter()
        .flat_map(|(approval_id, resources)| {
            resources
                .into_iter()
                .filter(|r| r.action != AccessAction::Keep && approvals::still_same(r, root))
                .map(move |r| {
                    let source = AccessSource::Approval {
                        approval_id: approval_id.clone(),
                    };
                    let access = granted(r.resolved.clone(), r.action, source);
                    (r, access)
                })
        })
        .unzip()
}

fn granted(
    path: String,
    action: durio_protocol::control::AccessAction,
    source: AccessSource,
) -> GrantedAccess {
    GrantedAccess {
        path,
        action,
        source,
    }
}

/// 派发前提的唯一判定：缺任何一项都返回不能派发的原因。
fn route<'a>(
    model: &'a Result<Option<ModelService>, String>,
    status: &'a GatewayStatus,
) -> Result<Route<'a>, String> {
    let service = match model {
        Err(e) => return Err(format!("模型服务不可用：{e}")),
        Ok(None) => {
            return Err(format!(
                "未配置模型服务：在「模型服务」中保存设置（开发时也可设置 {ENV_BASE_URL}、\
                 {ENV_MODEL_ID}、{ENV_CREDENTIAL_VAR}）"
            ));
        }
        Ok(Some(service)) => service,
    };
    let capabilities = match status {
        GatewayStatus::Connected { capabilities, .. } => capabilities,
        GatewayStatus::ObservingDisconnected { detail, .. } => {
            return Err(format!("Gateway 处于失联观测态，暂停新派发：{detail}"));
        }
        GatewayStatus::Sleeping { .. } => return Err("系统休眠中，暂停新派发".into()),
        GatewayStatus::Rechecking { detail, .. } => {
            return Err(format!("唤醒核对中，暂未恢复派发：{detail}"));
        }
        _ => return Err("Gateway 未连接".into()),
    };
    let provider = capabilities
        .agent_providers
        .iter()
        .find(|p| p.id == PI_SDK_PROVIDER)
        .ok_or("Gateway 未声明 Pi SDK Provider")?;
    Ok(Route { service, provider })
}

/// 不受理一次输入的原因（给用户看）。
fn refusal(refused: AcceptError) -> String {
    match refused {
        AcceptError::UnknownWorkspace => "Workspace 不存在".to_owned(),
        AcceptError::WorkspaceRemoved => "目标工作目录已从项目移除，未开始新 Run".to_owned(),
        AcceptError::KeyTaken => "幂等键已被占用".to_owned(),
        AcceptError::UnknownTask => UNKNOWN_TASK.to_owned(),
        AcceptError::TaskElsewhere => "要继续的任务属于另一个项目".to_owned(),
        AcceptError::TaskBusy(run) => format!("这个任务的 Run {run} 尚未结束，结束后再继续"),
        AcceptError::TaskMoved => "这个任务在准备期间有了新的输入，请重新发送".to_owned(),
        AcceptError::GateDecision => "未保存门控的决定无效或已用于另一次发送，没有发送".to_owned(),
        AcceptError::Store(detail) => format!("登记 Run 失败：{detail}"),
    }
}

fn failed(detail: &str) -> ToolExecResult {
    ToolExecResult::Failed {
        detail: detail.to_owned(),
    }
}

/// 监督器给出的结局 → ToolCall 的结束状态与完整输出（纯函数）。被信号终止时保留信号值，
/// 退出码按 128＋信号值记录。是否请求过停止不影响实际结局。
fn tool_state(outcome: ExecOutcome) -> (ToolEnd, Option<String>) {
    match outcome {
        ExecOutcome::Finished {
            exit: Some(exit),
            output,
            ..
        } => {
            let (exit_code, signal) = match exit {
                ExecExit::Code { code } => (code, None),
                ExecExit::Signal { signal } => (128 + signal, Some(signal)),
            };
            (ToolEnd::Exited { exit_code, signal }, Some(output))
        }
        ExecOutcome::Finished { exit: None, .. } => (
            ToolEnd::Unknown {
                detail: "命令进程在收束期限内没有退出；不会自动重新执行".into(),
            },
            None,
        ),
        ExecOutcome::StartFailed(detail) => (
            ToolEnd::NotStarted {
                detail: format!("命令未能启动：{detail}"),
            },
            None,
        ),
        ExecOutcome::Lost { detail, .. } => (
            ToolEnd::Unknown {
                detail: format!("{detail}；不会自动重新执行"),
            },
            None,
        ),
    }
}

/// 已记录的 ToolCall 结束状态 → 检查证据的执行事实（纯函数）。
fn execution_of(end: &ToolEnd) -> CheckExecution {
    match end {
        ToolEnd::Exited { exit_code, signal } => CheckExecution::Exited {
            exit_code: *exit_code,
            signal: *signal,
        },
        ToolEnd::NotStarted { detail } => CheckExecution::NotStarted {
            detail: detail.clone(),
        },
        ToolEnd::Unknown { detail } => CheckExecution::Unknown {
            detail: detail.clone(),
        },
    }
}

/// 监督器给出的结局 → 命令进程组的组长与收束结果（纯函数）；命令没有启动时为 None。
fn process_of(outcome: &ExecOutcome) -> Option<(Option<u32>, ProcessCollection)> {
    match outcome {
        ExecOutcome::Finished {
            collection,
            process,
            ..
        }
        | ExecOutcome::Lost {
            collection,
            process,
            ..
        } => Some((process.map(|p| p.leader), collection.clone())),
        ExecOutcome::StartFailed(_) => None,
    }
}

/// 仅 `read`/`write`/`edit` 的最终成功文件动作触发按路径规则匹配（`edit` 首步读、`abandon`、`ls`/`grep`/`find`/`bash` 绝不触发）。
fn rule_trigger_path(request: &ToolRequest) -> Option<&str> {
    let step = request.file.as_ref()?;
    if !step.last {
        return None;
    }
    match (step.tool, &step.op) {
        (
            durio_protocol::control::FileTool::Read,
            durio_protocol::control::FileOp::Read { path },
        )
        | (
            durio_protocol::control::FileTool::Write | durio_protocol::control::FileTool::Edit,
            durio_protocol::control::FileOp::Write { path, .. },
        ) => Some(path.as_str()),
        _ => None,
    }
}

/// 已记录的 ToolCall 结束状态与已保存的完整输出 → 交还 Provider 的结果（纯函数）。只交出 Blob 引用。
fn tool_reply(end: ToolEnd, output: Option<&BlobRef>) -> ToolExecResult {
    match end {
        ToolEnd::Exited { exit_code, .. } => {
            let output = output.expect("已结束的命令必有已保存的完整输出");
            ToolExecResult::Exited {
                exit_code,
                output: ToolOutputRef {
                    blob_id: output.id().to_owned(),
                    byte_len: output.byte_len() as u64,
                },
                rule_injection: None,
            }
        }
        ToolEnd::NotStarted { detail } | ToolEnd::Unknown { detail } => {
            ToolExecResult::Failed { detail }
        }
    }
}

/// Provider 报告的结果 → Run 状态与输出（纯函数）。`relay_reply`：最近一次模型调用由中继自己答复时的原因，
/// 模型阶段失败的 Run 记它而不记 Provider 转述的答复原文；Adapter 阶段失败与那次答复无关，记 Provider 的原因。
fn status_of(outcome: RunOutcome, relay_reply: Option<String>) -> (RunStatus, Option<String>) {
    let partial = |text: String| (!text.is_empty()).then_some(text);
    match outcome {
        RunOutcome::Completed { text } => (RunStatus::Completed, Some(text)),
        RunOutcome::Failed {
            stage,
            detail,
            partial_text,
        } => {
            let (stage, detail) = match stage {
                ProviderStage::Adapter => (RunFailureStage::Adapter, detail),
                ProviderStage::Model => (RunFailureStage::Model, relay_reply.unwrap_or(detail)),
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

mod completion;
mod files;
mod followup;
mod git_effects;
mod pause;
mod power;
mod queue;
mod recovery;
mod services;
mod task_stop;
use pause::Parked;

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::GatedSupervisor;
