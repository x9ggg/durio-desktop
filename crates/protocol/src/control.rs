//! 控制通道帧。每帧是一行 JSON；连接后 Gateway 先发 [`GatewayFrame::Hello`]，宿主回一帧 [`HostFrame`]。
//! 握手成功后，宿主发 [`HostFrame::StartRun`]／[`HostFrame::AbortRun`]，Gateway 回报该 Run 的执行事件。
//! Provider 的 shell ToolCall 由宿主执行（Host Tool Execution）：Gateway 发 [`GatewayFrame::ToolExecRequested`]，
//! 宿主以 [`HostFrame::ToolExecFinished`] 回复同一 `call_id`。

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// 宿主拉起 Gateway 时经环境变量传入的控制 socket 路径。
pub const ENV_SOCKET: &str = "DURIO_CONTROL_SOCKET";
/// 宿主为本次拉起铸造的一次性 token；只用于握手，不写日志。
pub const ENV_TOKEN: &str = "DURIO_CONTROL_TOKEN";
/// 宿主铸造的 Gateway 实例身份；之后每条消息都携带它。
pub const ENV_INSTANCE: &str = "DURIO_GATEWAY_INSTANCE";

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
    /// Provider 已为该 Run 建立执行并开始推进。
    RunStarted { run_id: String },
    /// Provider 产生的输出文本增量（Pi 的 assistant 文本），按产生顺序发送。
    RunOutput { run_id: String, delta: String },
    /// Provider 报告该 Run 的执行已结束；不代表 Trace 完整或 Task 验证通过。
    RunFinished { run_id: String, outcome: RunOutcome },
    /// Provider 请宿主执行一次 shell ToolCall。宿主是唯一执行者，在本 Run 的 Workspace 内以宿主构造的环境
    /// 执行；Gateway 不传工作目录与环境。同一 Run 的同一 `call_id` 只执行一次。
    ToolExecRequested {
        run_id: String,
        /// Provider SDK 的工具调用标识（Pi 的 toolCallId），控制帧以它关联请求与结果。
        call_id: String,
        /// 模型协议里的工具调用标识（Responses 的 `call_id`），模型请求以它关联工具结果。
        model_call_id: String,
        command: String,
    },
    /// Provider 不再等待该 ToolCall（中止或超时）；宿主停止对应命令，仍以 ToolExecFinished 回复。
    ToolExecCancelled { run_id: String, call_id: String },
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
        input: String,
        model: RunModel,
    },
    /// 请 Provider 停止该 Run（例如 Trace 无法继续可靠记录）。
    AbortRun {
        run_id: String,
        reason: String,
    },
    /// 宿主对 [`GatewayFrame::ToolExecRequested`] 的唯一回复；结果已先写入核心库。
    ToolExecFinished {
        run_id: String,
        call_id: String,
        result: ToolExecResult,
    },
}

/// 宿主执行一次 shell ToolCall 的结果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ToolExecResult {
    /// 命令已结束。`exit_code` 非 0 是命令失败；被信号终止时为 128＋信号值。`output` 是合并的 stdout／stderr。
    Exited { exit_code: i32, output: String },
    /// 应 Provider 的请求停止了命令。
    Cancelled { output: String },
    /// 命令未执行，或已开始但结果未知（例如执行监督器断开）；`detail` 说明是哪一种。不会自动重试。
    Failed { detail: String },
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
