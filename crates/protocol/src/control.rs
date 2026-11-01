//! 控制通道帧。每帧是一行 JSON；连接后 Gateway 先发 [`GatewayFrame::Hello`]，宿主回一帧 [`HostFrame`]。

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
}

/// Gateway 当前实际具备的能力。没有接入的 Agent Provider 不出现在列表里。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    pub agent_providers: Vec<String>,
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
