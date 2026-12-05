//! 控制通道帧。每帧是一行 JSON；连接后 Gateway 先发 [`GatewayFrame::Hello`]，宿主回一帧 [`HostFrame`]。
//! 握手成功后，宿主发 [`HostFrame::StartRun`]／[`HostFrame::AbortRun`]，Gateway 以 [`GatewayFrame::RunEvent`]
//! 回报该 Run 的执行事件。每个 Run 一条事件流、按序号编号：宿主按 (Run, 序号) 持久去重，提交后以
//! [`HostFrame::RunEventsAcked`] 确认该流已持久化的累计序号（票 07、票 19 Q9）。
//! Provider 的 shell ToolCall 由宿主执行（Host Tool Execution）：Gateway 发 [`RunEvent::ToolExecRequested`]，
//! 宿主以 [`HostFrame::ToolExecFinished`] 回复同一 `call_id`。文件工具（票 61）的每一步同样由宿主执行：
//! Gateway 发 [`RunEvent::FileOpRequested`]，宿主以同一帧回复；同一 ToolCall 的各步依次进行。开发服务器工具（票 65）
//! 同样：Gateway 发 [`RunEvent::ServiceRequested`]，宿主以同一帧回复。
//!
//! 完整工具输出只以 Blob 引用出现在帧里（票 21：大对象不在帧内传内容）。Gateway 在同一 socket 地址上另开
//! 短连接读取：首帧为 [`GatewayFrame::ReadToolOutput`]，宿主回一行 [`ToolOutputHeader`]，成功时随后是该 Blob
//! 的原始字节，然后关闭连接。读取连接不占用控制连接，也不使用一次性握手 token。

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// 宿主拉起 Gateway 时经环境变量传入的控制 socket 路径。
pub const ENV_SOCKET: &str = "DURIO_CONTROL_SOCKET";
/// 宿主为本次拉起铸造的一次性 token；只用于握手，不写日志。
pub const ENV_TOKEN: &str = "DURIO_CONTROL_TOKEN";
/// 宿主铸造的 Gateway 实例身份；之后每条消息都携带它。
pub const ENV_INSTANCE: &str = "DURIO_GATEWAY_INSTANCE";

/// 统一单向心跳周期（毫秒；票 175 单处真相源）。
pub const HEARTBEAT_INTERVAL_MS: u64 = 5_000;
/// 连续未应答心跳达到该次数后进入失联观测态（票 175 单处真相源）。
pub const HEARTBEAT_MAX_MISSED: u32 = 3;
/// 系统唤醒后核对窗时长（毫秒；票 175 单处真相源）。
pub const WAKE_RECONCILE_WINDOW_MS: u64 = 5_000;

/// 宿主通知对端的电源状态（票 175）：供 Gateway 冻结／恢复休眠感知单调时钟。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum HostPowerState {
    Awake,
    Sleeping,
}

/// 单个活跃 Run 在 Gateway 侧已发出的最高事件序号（票 175）：随 [`GatewayFrame::Pong`] 回报供宿主核对。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RunEventWater {
    pub run_id: String,
    #[ts(type = "number")]
    pub high_water_seq: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum GatewayFrame {
    Hello {
        protocol_version: u32,
        gateway_instance_id: String,
        token: String,
        /// Gateway 实际运行的 Node 版本（`process.version`），用于核对是否为钉住的随包 Node。
        node_version: String,
        capabilities: Capabilities,
    },
    /// 一个 Run 的一条执行事件。`seq` 是该 Run 事件流里的序号：从 1 开始，按发送顺序连续递增。
    /// 宿主按 (Run, `seq`) 持久去重：重复（包括重连后的重放）不再生效，同一序号内容不同是冲突；
    /// 先到的后续事件等缺失的序号补齐后按序生效，等不到的序号记为缺口，不按快照补造。
    RunEvent {
        run_id: String,
        #[ts(type = "number")]
        seq: u64,
        event: RunEvent,
    },
    /// 对宿主 [`HostFrame::Ping`] 的同步心跳应答（票 175）：附各活 Run 的最高已发事件序号，供宿主核对缺口后才解除失联／唤醒核对态。
    Pong {
        #[ts(type = "number")]
        seq: u64,
        #[ts(type = "number")]
        connection_epoch: u64,
        run_event_high_water: Vec<RunEventWater>,
    },
    /// 读取短连接的首帧（不在控制连接上发送）：读取 ToolCall 已记录的完整输出。宿主核对读取 token 属于
    /// 仍有效的该 Run、ToolCall 属于该 Run 且结果已记录、`blob_id` 正是它登记的输出，才交出字节。
    ReadToolOutput {
        protocol_version: u32,
        gateway_instance_id: String,
        run_id: String,
        call_id: String,
        blob_id: String,
        /// [`HostFrame::StartRun`] 下发的本 Run 读取 token。
        read_token: String,
    },
}

/// Run 事件流里的一条事件（[`GatewayFrame::RunEvent`]）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RunEvent {
    /// Provider 已为该 Run 建立执行并开始推进。
    Started,
    /// Provider 产生的输出文本增量（Pi 的 assistant 文本），按产生顺序发送。
    Output { delta: String },
    /// Provider 报告该 Run 的执行已结束；不代表 Trace 完整或 Task 验证通过。
    Finished { outcome: RunOutcome },
    /// Provider 请宿主执行一次 shell ToolCall。宿主是唯一执行者，在本 Run 的 Workspace 内以宿主构造的环境
    /// 执行；Gateway 不传工作目录与环境。同一 Run 的同一 `call_id` 只执行一次。
    ToolExecRequested {
        /// Provider SDK 的工具调用标识（Pi 的 toolCallId），控制帧以它关联请求与结果。
        call_id: String,
        /// 模型协议里的工具调用标识（Responses 的 `call_id`），模型请求以它关联工具结果。
        model_call_id: String,
        command: String,
        /// 命令声明需要的、默认范围（Workspace 与登记的工具链）之外的资源（票 57）。只是请求：超出有效授权的
        /// 部分由用户批准后才执行，Provider 不能据此获得授权。
        #[serde(default)]
        access: Vec<RequestedAccess>,
        /// 模型给出的用途说明，只作展示，不构成授权。
        #[serde(default)]
        purpose: String,
    },
    /// Provider 请宿主执行文件工具 ToolCall 的一步（票 61）：Pi 的 read／write／edit／ls 经 Operations 把文件动作
    /// 交给宿主，grep／find 是宿主工具。宿主与 shell 命令一样登记、授权、保护写入并经执行监督器在边界内执行，结果
    /// 以 [`HostFrame::ToolExecFinished`] 回复同一 `call_id`。同一 ToolCall 的步骤从 0 起依次编号，前一步有回复后才
    /// 发下一步；`last` 的那一步有结局时 ToolCall 结束。路径是 Provider 按 Workspace 根解析出的绝对路径。
    FileOpRequested {
        call_id: String,
        model_call_id: String,
        tool: FileTool,
        step: u32,
        last: bool,
        op: FileOp,
    },
    /// Provider 请宿主操作本 Run 的开发服务器（票 65，宿主内置工具 `dev_server`）：启动一个长期服务实例、停止或查看
    /// 本 Run 启动的实例。宿主登记 ToolCall、按需审批监听例外，结果以 [`HostFrame::ToolExecFinished`] 回复同一
    /// `call_id`：启动在就绪、失败或核对期限到达时回复，服务继续运行，归属本 Run，Run 结束且未被接管时收束。
    ServiceRequested {
        call_id: String,
        model_call_id: String,
        request: ServiceRequest,
    },
    /// Provider 不再等待该 ToolCall（中止或超时）；宿主停止对应命令，仍以 ToolExecFinished 回复。
    ToolExecCancelled { call_id: String },
    /// Gateway 没能完整读取宿主交回的工具输出（被拒、提前结束、长度或哈希不符），没有交给 Provider，
    /// 并已中止该 Run 的 Provider 会话。宿主按记录缺口停止该 Run。
    ToolOutputUnreadable { call_id: String, detail: String },
    /// Gateway 回报本次文件工具调用附带的规则是否已确定交付到最终 `AgentToolResult`（票 156）：
    /// `delivered == true` 时宿主在同一事务内落盘 `turn_context(role = ruleFile, state = sent, ...)`；
    /// `delivered == false`（如 `read` offset 越界报错、输出读取失败、取消或工具报错）时宿主释放规则预留与预算占用，不记 `sent`。
    RuleInjectionSettled { call_id: String, delivered: bool },
    /// Gateway 已响应 [`HostFrame::PauseRun`] 并在自然安全边界（下一轮模型请求或下一步工具派发前）停住，
    /// 不再开启新步骤；匹配当前 `(pause_id, epoch)` 时宿主据此确认已暂停（票 172）。
    PausedAtBoundary {
        pause_id: String,
        #[ts(type = "number")]
        epoch: u64,
    },
    /// Gateway 已受理本 Run 的一条追加指示并排入本 Run 串行队列，等待安全边界进入上下文（票 173）。
    FollowUpQueued {
        followup_id: String,
        turn_id: String,
    },
    /// Gateway 已确认唯一在途追加指示在安全边界进入模型上下文（实际模型调用仍由中继独立记账，票 173）。
    FollowUpAdopted {
        followup_id: String,
        turn_id: String,
    },
    /// Run 结束、中止或失败前该追加指示未能进入模型上下文，由宿主保留供用户选择排作新 Run（票 173）。
    FollowUpUnconsumed {
        followup_id: String,
        turn_id: String,
        reason: String,
    },
    /// 当前 Provider 或绑定不支持在途追加（票 173）：由宿主呈现二选一（排作下一条 Run 或先停再启新 Run）。
    FollowUpUnsupported {
        followup_id: String,
        turn_id: String,
        reason: String,
    },
}

impl RunEvent {
    /// 事件类型名（与线上的 `type` 相同），用于持久记录。
    pub fn kind(&self) -> &'static str {
        match self {
            RunEvent::Started => "started",
            RunEvent::Output { .. } => "output",
            RunEvent::Finished { .. } => "finished",
            RunEvent::ToolExecRequested { .. } => "toolExecRequested",
            RunEvent::FileOpRequested { .. } => "fileOpRequested",
            RunEvent::ServiceRequested { .. } => "serviceRequested",
            RunEvent::ToolExecCancelled { .. } => "toolExecCancelled",
            RunEvent::ToolOutputUnreadable { .. } => "toolOutputUnreadable",
            RunEvent::RuleInjectionSettled { .. } => "ruleInjectionSettled",
            RunEvent::PausedAtBoundary { .. } => "pausedAtBoundary",
            RunEvent::FollowUpQueued { .. } => "followUpQueued",
            RunEvent::FollowUpAdopted { .. } => "followUpAdopted",
            RunEvent::FollowUpUnconsumed { .. } => "followUpUnconsumed",
            RunEvent::FollowUpUnsupported { .. } => "followUpUnsupported",
        }
    }
}

/// 开发服务器工具（票 65）的一次请求。`stop`／`status` 只作用于本 Run 启动的实例。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "action",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ServiceRequest {
    /// 在 Workspace 根目录以 `/bin/bash -c` 启动 `command`，它要在 loopback 端口 `port` 上监听；该端口的监听例外
    /// 超出有效授权时先请用户批准。`purpose` 只作展示。
    Start {
        command: String,
        port: std::num::NonZeroU16,
        #[serde(default)]
        purpose: String,
    },
    Stop {
        instance_id: String,
    },
    Status {
        instance_id: String,
    },
    /// 请用户把本 Run 启动的服务实例保留为 Background Job（票 66 裁定 Q1）：宿主登记审批，用户批准后接管，
    /// 拒绝、超时、Run 停止或结束时不接管、服务按原 Run 收束。
    Keep {
        instance_id: String,
    },
}

/// Provider 的文件工具（票 61）：read／write／edit／ls 是 Pi 自己的工具（文件动作经宿主），grep／find 是宿主工具。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum FileTool {
    Read,
    Write,
    Edit,
    Ls,
    Grep,
    Find,
}

impl FileTool {
    /// 工具名（与线上相同），也是 ToolCall 记录的工具。
    pub fn name(self) -> &'static str {
        match self {
            FileTool::Read => "read",
            FileTool::Write => "write",
            FileTool::Edit => "edit",
            FileTool::Ls => "ls",
            FileTool::Grep => "grep",
            FileTool::Find => "find",
        }
    }
}

/// 文件工具的一步（票 61）。结果都是 [`ToolExecResult`]：退出码 0 为成功（`output` 是内容），非 0 为失败
/// （`output` 是原因）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FileOp {
    /// 读出文件的全部内容。
    Read { path: String },
    /// 以 `content` 覆盖写入，父目录不存在时创建。edit 的写入由宿主核对文件仍是本 ToolCall 先前读到的内容，
    /// 否则不写。
    Write { path: String, content: String },
    /// 列出目录的一层：每行一个名称，目录以 `/` 结尾。
    List { path: String },
    /// 在 `path`（目录或文件）中搜索内容：每行 `路径:行号:内容`，没有匹配时退出码 1。
    Grep {
        pattern: String,
        path: String,
        glob: Option<String>,
        ignore_case: bool,
        literal: bool,
        context: u32,
        limit: u32,
    },
    /// 在目录 `path` 中按 glob 查找文件：每行一个相对 `path` 的路径。
    Find {
        pattern: String,
        path: String,
        limit: u32,
    },
    /// Provider 在写入之前放弃（如 edit 找不到要替换的文本）：结束该 ToolCall，没有文件动作。
    Abandon { detail: String },
}

/// 命令声明需要的一项资源：路径（相对路径按本 Run 的 Workspace 根解析）与动作（票 08、票 57）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RequestedAccess {
    pub path: String,
    pub action: AccessAction,
}

/// 对一项资源的动作：`read` 为只读＋执行，`write` 为读写（含其下内容）；`listen` 为在 loopback 端口上监听并接受
/// 入站连接（票 65，资源写作 `localhost:<端口>`，只由宿主为开发服务器提出）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum AccessAction {
    Read,
    Write,
    Listen,
    /// 把本 Run 的一个服务实例保留为 Background Job（票 66 裁定 Q1，资源写作实例身份，只由宿主为 `dev_server keep`
    /// 提出）。不被任何授权或规则覆盖：每次都要用户批准，不能保存为 Workspace 规则。
    Keep,
}

/// Gateway 当前实际具备的能力。没有接入的 Agent Provider 不出现在列表里。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    pub agent_providers: Vec<AgentProvider>,
}

/// Gateway 内实际加载的一个 Agent Provider adapter 及其运行版本。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AgentProvider {
    /// Provider 身份，例如 [`PI_SDK_PROVIDER`]。
    pub id: String,
    /// 实际加载的 SDK 包名与版本（运行时读取，不是声明值）。
    pub sdk_package: String,
    pub sdk_version: String,
    /// durio adapter（Gateway 包）版本。
    pub adapter_version: String,
}

/// Pi SDK adapter 的 Provider 身份。
pub const PI_SDK_PROVIDER: &str = "pi-sdk";

/// Gateway 报告的执行结果。`partial_text` 是失败或中止前已产生的输出。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RunOutcome {
    Completed {
        text: String,
    },
    Failed {
        stage: ProviderStage,
        detail: String,
        partial_text: String,
    },
    Aborted {
        partial_text: String,
    },
}

/// Provider 侧失败发生的阶段。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ProviderStage {
    /// adapter 建立或驱动 Provider 会话时失败（模型请求之前或之外）。
    Adapter,
    /// Provider 报告模型调用失败（包括中继拒绝、上游错误、流中断）。
    Model,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum HostFrame {
    Welcome {
        protocol_version: u32,
        gateway_instance_id: String,
    },
    Rejected {
        reason: RejectReason,
    },
    /// 宿主已在核心库登记该 Run（Accepted），请 Provider 开始执行。
    StartRun {
        run_id: String,
        provider: String,
        /// 本 Run 的 Workspace 根目录（宿主规范化后的绝对路径）。
        workspace_root: String,
        /// 本 Run 所属 Workspace 的 Provider 私有状态目录（`<app_data_dir>/providers.noindex/<adapter>/<workspace-id>/`；
        /// 票 19 Q2、票 145）。由宿主创建并设置 `.noindex` 与 Time Machine 排除，不作为事实来源。
        provider_state_dir: String,
        /// 本 Turn 交给 Provider 的用户消息：用户输入及其附件快照，由宿主组成并已保存（票 60）。
        input: String,
        /// 宿主为本 Run 准备的上下文（票 60）。
        context: RunContext,
        /// 装箱只为让各帧大小相近（clippy large_enum_variant）；序列化与 RunModel 相同。
        model: Box<RunModel>,
        /// 本 Run 读取工具输出的 token（[`GatewayFrame::ReadToolOutput`]）。只在宿主与 Gateway 的内存里；
        /// Run 结束、停止、出现记录缺口或 Gateway 断开即失效。
        tool_output_token: String,
    },
    /// 请 Provider 停止该 Run（例如 Trace 无法继续可靠记录）。
    AbortRun {
        run_id: String,
        reason: String,
    },
    /// 宿主已受理暂停并冻结 `epoch`：请 Gateway 在不中断在途模型响应的前提下，于自然安全边界停住并回发
    /// [`RunEvent::PausedAtBoundary`]（若该响应直接结束 Run 则正常回发 [`RunEvent::Finished`]；票 172）。
    PauseRun {
        run_id: String,
        pause_id: String,
        #[ts(type = "number")]
        epoch: u64,
    },
    /// 宿主已重新取得写入归属并重验通过，请 Gateway 解除 `pause_id` 的步边界停顿并以 `next_epoch` 继续；
    /// 暂停期间磁盘发生变更时携带 `replan_note` 作为显式重新规划上下文（票 172）。
    ResumeRun {
        run_id: String,
        pause_id: String,
        #[ts(type = "number")]
        next_epoch: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        replan_note: Option<String>,
    },
    /// 向进行中的 Run 投递同目标追加指示（票 173）：经宿主 `turn_context` 快照附件并编译命中规则后下发；
    /// Gateway 对每个 Run 严格按 `followup_id` one-at-a-time 串行交付 Pi SDK `session.followUp(...)`。
    FollowUp {
        run_id: String,
        followup_id: String,
        turn_id: String,
        input: String,
        #[serde(default)]
        attachments: Vec<FollowUpAttachment>,
        #[serde(default)]
        rules: Vec<PreparedRule>,
    },
    /// 宿主对 [`RunEvent::ToolExecRequested`] 的回复；结束事实与完整输出已先写入核心库与 Blob 库。
    /// 重复收到同一请求（例如重连后的重放）时宿主按已记录的结局再回一次，不再执行。
    ToolExecFinished {
        run_id: String,
        call_id: String,
        result: ToolExecResult,
    },
    /// 该 Run 的事件流已在核心库提交到 `seq`（累计、连续）：此前的事件 Gateway 不必再保留。
    /// 记录失败或出现缺口后宿主不再确认该流。
    RunEventsAcked {
        run_id: String,
        #[ts(type = "number")]
        seq: u64,
    },
    /// 宿主高优单向心跳探针（票 175）：Gateway 须立即同步回发匹配 `seq` 与 `connection_epoch` 的 [`GatewayFrame::Pong`]。
    Ping {
        #[ts(type = "number")]
        seq: u64,
        #[ts(type = "number")]
        sent_monotonic_ms: u64,
        #[ts(type = "number")]
        connection_epoch: u64,
    },
    /// 宿主电源状态通知（票 175）：高优发送，Gateway 按单调递增 `power_epoch` 忽略旧代次帧，在 `Sleeping` 期冻结 5s ACK 时间计分。
    PowerState {
        state: HostPowerState,
        #[ts(type = "number")]
        power_epoch: u64,
    },
}

/// 宿主为一个 Run 准备的上下文（票 60、票 22「说明文件」）。全部内容由宿主读取并已记录；Gateway 只把它交给
/// Provider，不自行读取项目文件，也不保存在 Provider 的数据目录里。这些文本只进入模型上下文，不改变任何授权。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RunContext {
    /// Workspace 根说明文件（已按注入上限截断），以及本 Turn 的宿主固定约定。
    pub instructions: Vec<InstructionText>,
    /// 宿主从项目清单读出的事实（包管理器、项目脚本），只读取、不执行；没有可用清单时为 None。
    pub project_facts: Option<String>,
    /// 同一 Task 此前的 Turn，按受理顺序：当时交给 Provider 的用户消息与该 Run 记录的回复。
    pub history: Vec<PriorTurn>,
}

/// 一份由宿主准备、交给 Provider 的指示内容；只提供上下文，不授予权限。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct InstructionText {
    /// 来源标识：说明文件是相对 Workspace 根的路径，宿主固定约定使用 `durio:` 前缀。
    pub path: String,
    pub content: String,
}

/// 同一 Task 中较早的一个 Turn。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PriorTurn {
    /// 当时交给 Provider 的用户消息。
    pub prompt: String,
    /// 该 Run 记录的回复（已脱敏）；没有回复时为 None。
    pub reply: Option<String>,
}

/// 单条按路径命中、经宿主脱敏与预算裁切后交付给模型的规则内容（票 156）。
/// 随 [`ToolExecResult::Exited`] 的独立结构化字段传给 Gateway，绝不拼进原始文件字节或工具输出 Blob。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct InjectedRule {
    /// 目标 Workspace 内相对路径（如 `.durio/rules/api.md`）。
    pub path: String,
    /// 触发本条规则的目标 Workspace 相对路径（如 `src/api/users.ts`）。
    pub trigger_path: String,
    /// 经脱敏并按独立 32 KiB 规则预算裁切后的规则正文。
    pub content: String,
}

/// 一次成功文件操作附带的规则注入批次（票 156）：存在即表示宿主已为本 `call_id` 登记规则预留或预算超限记账，
/// 等待 Gateway 在最终 `AgentToolResult` 交付或失败时回报 [`RunEvent::RuleInjectionSettled`]。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RuleInjection {
    /// 待作为独立 `<durio-rule>` 块附在最终 `AgentToolResult` 之后的规则列表（预算耗尽仅待记 `NotLoaded` 时可为空）。
    pub rules: Vec<InjectedRule>,
}

/// 随 [`HostFrame::FollowUp`] 下发的单个附件或选区快照（由宿主 `turn_context` 准备并脱敏，票 173）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FollowUpAttachment {
    pub path: String,
    pub content: String,
    pub sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub workspace_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub workspace_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub start_line: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub end_line: Option<u32>,
}

/// 随 [`HostFrame::FollowUp`] 下发、由宿主 `RunRuleTracker` 预留的命中规则（票 173）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PreparedRule {
    pub path: String,
    pub trigger_path: String,
    pub content: String,
}

/// 宿主执行一次 shell ToolCall 或文件工具步骤的结果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ToolExecResult {
    /// 命令已结束（包括 Provider 请求停止之后）。`exit_code` 非 0 是命令失败；被信号终止时为 128＋信号值。
    /// `output` 引用已保存的完整输出（合并的 stdout／stderr，已脱敏）。
    Exited {
        exit_code: i32,
        output: ToolOutputRef,
        /// 本次文件操作新命中的规则注入批次（票 156）；与原始文件字节严格分离，由 Gateway 附在最终 `AgentToolResult` 之后。
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        rule_injection: Option<RuleInjection>,
    },
    /// 命令未执行，或已开始但结果未知（例如执行监督器断开）；`detail` 说明是哪一种。不会自动重试。
    Failed { detail: String },
}

/// 已保存的完整工具输出：Blob 标识（内容的 SHA-256 十六进制）与字节数。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ToolOutputRef {
    pub blob_id: String,
    #[ts(type = "number")]
    pub byte_len: u64,
}

/// 宿主对读取短连接首帧的回复（一行）。`ok` 之后紧跟 `byte_len` 个原始字节，然后关闭连接。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ToolOutputHeader {
    Ok {
        blob_id: String,
        #[ts(type = "number")]
        byte_len: u64,
    },
    Refused {
        detail: String,
    },
}

/// Provider 访问模型的方式：只经宿主的每 Run 中继端点。真实上游凭证不在这里。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RunModel {
    /// 模型服务中的模型标识。
    pub id: String,
    /// 协议，当前只有 `openai-responses`。
    pub api: String,
    /// 宿主中继为本 Run 开的端点，如 `http://127.0.0.1:<port>/runs/<run-id>/v1`。
    pub base_url: String,
    /// 本 Run 的中继 token；只对该端点有效，Run 结束即失效。
    pub relay_token: String,
    /// 交给 Provider 的模型限制（票 70）：由宿主决定并记入 Binding，Gateway 照此描述模型，不另行假定。
    pub limits: ModelLimits,
}

/// Provider 描述所选模型时用的上下文、输出上限与推理开关（票 70）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ModelLimits {
    pub context_window: u32,
    pub max_output_tokens: u32,
    pub reasoning: bool,
}

/// 宿主拒绝 Gateway 握手的原因。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RejectReason {
    /// token 或实例身份与本次拉起不符，或 token 已被使用。
    AuthFailed,
    ProtocolIncompatible {
        host_protocol_version: u32,
        gateway_protocol_version: Option<u32>,
    },
    /// 首帧不是可解析的 Hello。
    MalformedHello { detail: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 记入 ToolCall 的工具名与线上的值一致（票 61）。
    #[test]
    fn each_file_tool_name_is_its_wire_value() {
        use FileTool::*;
        for tool in [Read, Write, Edit, Ls, Grep, Find] {
            assert_eq!(serde_json::to_value(tool).unwrap(), tool.name(), "{tool:?}");
        }
    }

    /// 持久记录用的类型名与线上的 `type` 一致。
    #[test]
    fn each_run_event_kind_is_its_wire_type() {
        let outcome = RunOutcome::Aborted {
            partial_text: String::new(),
        };
        let call_id = || "c".to_owned();
        for event in [
            RunEvent::Started,
            RunEvent::Output { delta: "d".into() },
            RunEvent::Finished { outcome },
            RunEvent::ToolExecRequested {
                call_id: call_id(),
                model_call_id: "m".into(),
                command: "true".into(),
                access: vec![],
                purpose: String::new(),
            },
            RunEvent::FileOpRequested {
                call_id: call_id(),
                model_call_id: "m".into(),
                tool: FileTool::Read,
                step: 0,
                last: true,
                op: FileOp::Read {
                    path: "/w/a".into(),
                },
            },
            RunEvent::ServiceRequested {
                call_id: call_id(),
                model_call_id: "m".into(),
                request: ServiceRequest::Status {
                    instance_id: "i".into(),
                },
            },
            RunEvent::ToolExecCancelled { call_id: call_id() },
            RunEvent::ToolOutputUnreadable {
                call_id: call_id(),
                detail: "x".into(),
            },
            RunEvent::RuleInjectionSettled {
                call_id: call_id(),
                delivered: true,
            },
            RunEvent::PausedAtBoundary {
                pause_id: "p".into(),
                epoch: 1,
            },
            RunEvent::FollowUpQueued {
                followup_id: "f".into(),
                turn_id: "t".into(),
            },
            RunEvent::FollowUpAdopted {
                followup_id: "f".into(),
                turn_id: "t".into(),
            },
            RunEvent::FollowUpUnconsumed {
                followup_id: "f".into(),
                turn_id: "t".into(),
                reason: "ended".into(),
            },
            RunEvent::FollowUpUnsupported {
                followup_id: "f".into(),
                turn_id: "t".into(),
                reason: "unsupported".into(),
            },
        ] {
            let wire = serde_json::to_value(&event).unwrap();
            assert_eq!(wire["type"], event.kind(), "{event:?}");
        }
    }
}
