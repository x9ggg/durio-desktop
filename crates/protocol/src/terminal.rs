//! UI 与宿主之间的终端契约（票 64；票 10「终端、Shell 与进程控制」、票 22）。
//!
//! Terminal Session 是用户在工作台运行的一条命令的记录，独立于对话 Session 与 Run；它的每次运行是一个进程实例，
//! 重启产生新实例。输入、尺寸与停止都指名具体实例：不是当前仍在运行的那个实例时拒绝，不转给新进程。
//! 关闭终端视图只是不再显示，不停止进程；重新打开时从宿主读回同一实例的输出。

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::app::GrantedAccess;
use crate::supervisor::{ExecExit, OutputStream, ProcessCollection, TermSize};

/// Tauri 事件名：终端会话或实例的状态变了，载荷为 [`TerminalChanged`]；UI 据此重新读取列表。
pub const EVENT_TERMINAL_CHANGED: &str = "terminal-changed";
/// Tauri 事件名：运行中实例的一段输出，载荷为 [`TerminalChunk`]。
pub const EVENT_TERMINAL_OUTPUT: &str = "terminal-output";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TerminalChanged {
    pub session_id: String,
}

/// 运行方式：在伪终端里（输出是一条终端字节流）或经管道（stdout 与 stderr 分开）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum TerminalMode {
    Pty { size: TermSize },
    Pipes,
}

/// 在指定 Workspace 根目录运行一条命令（`/bin/bash -c`；票 147）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StartTerminal {
    /// 目标 Workspace ID；宿主核对存在、未移除且目录可用。
    pub workspace_id: String,
    pub command: String,
    pub mode: TerminalMode,
    /// 开发服务器（票 65）：用户为它指定的 loopback 端口。宿主只给每个实例这一个端口的本机监听例外（入站，至
    /// 该实例结束），并核对就绪；端口已被其他进程占用时不启动。普通终端为 None。
    pub service_port: Option<std::num::NonZeroU16>,
    /// 以只读 Workspace 边界启动（票 174 P0-7）：为 `Some(true)` 时将目标 Workspace 根置于 `grant.read_only`
    /// 而非 `grant.read_write`，且不附加可写 Workspace 规则；默认为可写（`None` / `Some(false)`）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub read_only: Option<bool>,
}

/// 一个 Terminal Session 与它最近的进程实例。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TerminalView {
    pub session_id: String,
    pub workspace_id: String,
    /// 所属 Workspace 的可读名称（末级目录名；票 147）。
    pub workspace_label: String,
    /// 所属 Workspace 是否已从项目软移除（票 147）；历史与在途记录仍可读可停。
    pub workspace_removed: bool,
    pub command: String,
    /// 伪终端时为 true；管道时为 false。
    pub pty: bool,
    #[ts(type = "number")]
    pub created_at: i64,
    pub instance: TerminalInstanceView,
    /// 开发服务器的端口与最近实例的服务状态；普通终端为 None。
    pub service: Option<ServiceView>,
}

/// 开发服务器（票 65）：本机监听例外的端口、实例实际就绪时的监听地址，以及宿主核对出的服务状态。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ServiceView {
    pub port: u16,
    /// 这个实例首次核对到就绪时的实际监听地址（如 `127.0.0.1:5173`）；从未就绪时为 None。实例结束后仍保留。
    pub ready_address: Option<String>,
    pub state: ServiceState,
}

/// 服务状态。就绪不凭端口上有人监听：监听要属于这个实例的进程、在 loopback 地址上，且宿主经该地址得到 HTTP
/// 应答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ServiceState {
    /// 实例在启动或运行，还在核对期限内、尚未核对到就绪。
    Starting,
    /// 就绪；`url` 是宿主在外部浏览器打开的实际地址。
    Ready { url: String },
    /// 运行中但核对期限已过仍未就绪、就绪后核对不再成立，或控制丢失、实际结局未知。
    Unconfirmed { detail: String },
    /// 就绪之后已退出（实际退出见实例状态）。
    Exited,
    /// 没有启动，或在就绪之前已退出。
    Failed { detail: String },
}

/// 一次运行（进程实例）。停止请求与实际结局分开；收束未确认时它仍占着这个会话，不能重启。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TerminalInstanceView {
    pub instance_id: String,
    /// 本会话中的第几次运行，从 1 起。
    #[ts(type = "number")]
    pub seq: i64,
    pub state: TerminalState,
    #[ts(type = "number")]
    pub started_at: i64,
    /// 进程组的组长（命令进程启动后才有）。
    pub leader: Option<u32>,
    /// 进程组处于挂起态时的挂起时刻（毫秒；未挂起或已结束时为 None，票 174）。
    #[serde(default)]
    #[ts(type = "number | null")]
    pub suspended_at: Option<i64>,
    #[ts(type = "number | null")]
    pub stop_requested_at: Option<i64>,
    /// 宿主为何要求停止（用户停止、重启、授权撤销）。
    pub stop_reason: Option<String>,
    #[ts(type = "number | null")]
    pub ended_at: Option<i64>,
    /// 进程组的收束结果；还在运行或结局未记下时为 None。
    pub collection: Option<ProcessCollection>,
    /// 72-A 用户裁定仅解除 Workspace 写入占用，不认定进程退出，也不重新授权实例。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub user_release: Option<crate::recovery::UserProcessRelease>,
    /// 启动时有效授权中默认范围之外的部分及来源（保存的 Workspace 规则）。
    pub access: Vec<GrantedAccess>,
    /// 仍在运行，而此刻形成的有效授权比它启动时的大：它仍按启动时的边界运行，新授权要重启才生效（票 57）。
    pub restart_pending: bool,
    /// 实例归属（票 65）：用户在工作台启动的，或某个 Run 的 Agent 经宿主工具 `dev_server` 启动的。
    pub owner: InstanceOwner,
}

/// 独立后台作业的崩溃脱离存续阶段（票 176）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum DetachStage {
    #[default]
    None,
    Staged,
    Armed,
    QuitDisarmed,
}

/// 进程实例归属谁（票 65、票 66）。Run 的实例在该 Run 结束且未被接管时随之收束，不能在工作台重启；监听例外与写入
/// 归属都属于该 Run。接管为 Background Job 的实例不再随来源 Run 收束，按作业自己的授权运行，持有原来的写入归属直到
/// 收束确认。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum InstanceOwner {
    User,
    Run {
        run_id: String,
    },
    Job {
        job_id: String,
        /// 接管自哪个 Run（Agent 经 `dev_server` 启动）；由用户受管终端转为后台作业时为 None（票 174）。
        source_run_id: Option<String>,
        #[ts(type = "number")]
        handed_over_at: i64,
        /// 作业自己的授权中默认范围之外的部分及来源：来源 Run 的批准改由作业授权（[`AccessSource::Job`]），
        /// 重验通过的 Workspace 规则仍依赖该规则。它与启动时的边界相同（Seatbelt profile 随进程固定）。
        ///
        /// [`AccessSource::Job`]: crate::app::AccessSource::Job
        access: Vec<GrantedAccess>,
        /// 仅当启动 Seatbelt profile 可证明对目标 Workspace 只读（且与共享 Git 元数据不重叠）时为 true；
        /// 历史记录或无法证明者一律为 false（按可写处理；票 174 P0-7）。
        #[serde(default)]
        read_only_verified: bool,
        /// 独立作业授权到期时刻（毫秒）；无期限时为 None（票 174／176）。
        #[serde(default)]
        #[ts(type = "number | null")]
        grant_expires_at: Option<i64>,
        /// 是否为该作业当前的活跃指针实例；按授权重启后的历史旧实例为 false（票 174 1:N）。
        #[serde(default = "default_true")]
        current_instance: bool,
        /// 崩溃脱离存续阶段（`none | staged | armed | quitDisarmed`；票 176）。
        #[serde(default)]
        detach_stage: DetachStage,
        /// 宿主崩溃重启后经两段式验证重连成功的时刻（毫秒）；非重连实例为 None（票 176）。
        #[serde(default)]
        #[ts(type = "number | null")]
        reattached_at: Option<i64>,
    },
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum TerminalState {
    /// 已交给执行监督器，命令进程尚未回报启动。
    Starting,
    Running,
    /// 已结束：组长的实际退出（收束到期仍未退出时为 None）。
    Exited {
        exit: Option<ExecExit>,
    },
    /// 没有启动（含进不了执行边界）。
    StartFailed {
        detail: String,
    },
    /// 执行监督器在结局到达前不在了（或宿主重启前没有记下结局）：实际结局未知。
    Lost {
        detail: String,
    },
}

/// 一段输出。`index` 在实例内从 0 起逐段递增：重新打开视图时读回的与之后的事件按它接续、去重。
/// `data` 是原始字节的 base64（伪终端的字节流不按文本拆分或改写）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TerminalChunk {
    pub instance_id: String,
    #[ts(type = "number")]
    pub index: u64,
    pub stream: OutputStream,
    pub data: String,
}

/// 宿主保留的一个实例的输出。超过保留上限时丢弃最早的段，`dropped_bytes` 记丢弃了多少字节。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TerminalOutput {
    pub instance_id: String,
    pub chunks: Vec<TerminalChunk>,
    #[ts(type = "number")]
    pub dropped_bytes: u64,
}

/// 输入、尺寸或停止请求的答复：只对当前仍在运行的那个实例生效，否则拒绝并说明原因。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum TerminalAnswer {
    Accepted,
    /// 满盘或写库失败时仍已下发停止信号尝试收束进程，但停止请求未落盘（票 171）。
    AttemptedUnpersisted {
        detail: String,
        outcome: crate::app::ControlOutcomeFacts,
    },
    Refused {
        detail: String,
    },
}
