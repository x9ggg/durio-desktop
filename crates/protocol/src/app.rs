//! 宿主交给 UI 的视图数据。UI 只展示这些由宿主观测或从核心库读回的值。

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::control::{Capabilities, RejectReason};

/// Tauri 事件名：宿主观测到的 Gateway 状态变化，载荷为 [`GatewayStatusUpdate`]。
pub const EVENT_GATEWAY_STATUS: &str = "gateway-status";

/// 宿主发布的一次状态。`revision` 由唯一写入者单调递增；UI 合并快照与事件时只采用更大的序号。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GatewayStatusUpdate {
    #[ts(type = "number")]
    pub revision: u64,
    pub status: GatewayStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum GatewayStatus {
    /// 已拉起，尚未完成握手。
    Starting,
    /// 握手成功。`capabilities` 是 Gateway 声明的实际能力，不代表任何 Provider 可运行。
    Connected {
        gateway_instance_id: String,
        /// 宿主拉起的 Gateway 进程号。
        pid: u32,
        protocol_version: u32,
        node_version: String,
        capabilities: Capabilities,
    },
    /// 本次拉起未能建立连接。
    Failed { failure: GatewayFailure },
    /// 曾连接，之后控制通道关闭或进程退出。
    Disconnected { detail: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum GatewayFailure {
    /// 控制 socket 无法建立。
    ControlChannel {
        detail: String,
    },
    /// 钉住的 Node 不存在（未运行 sidecar 拉取脚本）。
    RuntimeMissing {
        path: String,
    },
    SpawnFailed {
        detail: String,
    },
    /// 握手前 Gateway 进程已退出。
    ExitedBeforeHandshake {
        exit: String,
    },
    HandshakeTimeout {
        seconds: u32,
    },
    /// 宿主拒绝了 Gateway 的握手。
    Rejected {
        reason: RejectReason,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    pub id: String,
    pub project_id: String,
    /// 登记时规范化后的绝对路径。
    pub root_path: String,
    /// UTC 毫秒。
    #[ts(type = "number")]
    pub registered_at: i64,
}
