// 由 crates/protocol 生成，勿手改；更新请运行 `pnpm protocol:gen`。

export const PROTOCOL_VERSION = 1;
export const ENV_SOCKET = "DURIO_CONTROL_SOCKET";
export const ENV_TOKEN = "DURIO_CONTROL_TOKEN";
export const ENV_INSTANCE = "DURIO_GATEWAY_INSTANCE";
export const EVENT_GATEWAY_STATUS = "gateway-status";

export type GatewayFrame = { "type": "hello", protocolVersion: number, gatewayInstanceId: string, token: string, 
/**
 * Gateway 实际运行的 Node 版本（`process.version`），用于核对是否为钉住的随包 Node。
 */
nodeVersion: string, capabilities: Capabilities, };

/**
 * Gateway 当前实际具备的能力。没有接入的 Agent Provider 不出现在列表里。
 */
export type Capabilities = { agentProviders: Array<string>, };

export type HostFrame = { "type": "welcome", protocolVersion: number, gatewayInstanceId: string, } | { "type": "rejected", reason: RejectReason, };

/**
 * 宿主拒绝 Gateway 握手的原因。
 */
export type RejectReason = { "kind": "authFailed" } | { "kind": "protocolIncompatible", hostProtocolVersion: number, gatewayProtocolVersion: number | null, } | { "kind": "malformedHello", detail: string, };

/**
 * 宿主发布的一次状态。`revision` 由唯一写入者单调递增；UI 合并快照与事件时只采用更大的序号。
 */
export type GatewayStatusUpdate = { revision: number, status: GatewayStatus, };

export type GatewayStatus = { "state": "starting" } | { "state": "connected", gatewayInstanceId: string, 
/**
 * 宿主拉起的 Gateway 进程号。
 */
pid: number, protocolVersion: number, nodeVersion: string, capabilities: Capabilities, } | { "state": "failed", failure: GatewayFailure, } | { "state": "disconnected", detail: string, };

export type GatewayFailure = { "kind": "controlChannel", detail: string, } | { "kind": "runtimeMissing", path: string, } | { "kind": "spawnFailed", detail: string, } | { "kind": "exitedBeforeHandshake", exit: string, } | { "kind": "handshakeTimeout", seconds: number, } | { "kind": "rejected", reason: RejectReason, };

export type Workspace = { id: string, projectId: string, 
/**
 * 登记时规范化后的绝对路径。
 */
rootPath: string, 
/**
 * UTC 毫秒。
 */
registeredAt: number, };
