//! 宿主交给 UI 的视图数据。UI 只展示这些由宿主观测或从核心库读回的值。

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::control::{AccessAction, Capabilities, RejectReason};
use crate::supervisor::{ExecutionGrant, ProcessCollection};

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
    /// 失联观测态（票 175）：连续 3 次心跳未应答或唤醒核对超时，控制连接仍保留、未判定进程崩溃或结束活 Run；
    /// 已递增 `connection_epoch` 并封锁新步骤、排队出队、中继新发送与工具派发，完整保留写入占用与并发名额。
    ObservingDisconnected {
        gateway_instance_id: String,
        pid: u32,
        protocol_version: u32,
        node_version: String,
        capabilities: Capabilities,
        #[ts(type = "number")]
        connection_epoch: u64,
        missed_heartbeats: u32,
        detail: String,
    },
    /// 系统休眠中（票 175）：已收到休眠通知并下发 `PowerState::Sleeping`，暂停派发与心跳计分，保留既有 Run 与意图。
    Sleeping {
        gateway_instance_id: String,
        pid: u32,
        protocol_version: u32,
        node_version: String,
        capabilities: Capabilities,
        #[ts(type = "number")]
        power_epoch: u64,
    },
    /// 唤醒核对中（票 175）：系统唤醒后的 5s 核对窗，拒收旧代次帧，核对心跳、进程身份、事件连续性与墙钟授权期限。
    Rechecking {
        gateway_instance_id: String,
        pid: u32,
        protocol_version: u32,
        node_version: String,
        capabilities: Capabilities,
        #[ts(type = "number")]
        power_epoch: u64,
        #[ts(type = "number")]
        connection_epoch: u64,
        detail: String,
    },
    /// 本次拉起未能建立连接。
    Failed { failure: GatewayFailure },
    /// 曾连接，之后控制通道关闭或进程退出。
    Disconnected { detail: String },
    /// 运行中断开（或重启后没能连上）之后，按退避等待下一次拉起（票 21 启动序列 ④、票 72）。`detail` 是这次
    /// 断开或失败的原因，`attempt` 是窗口内第几次崩溃。重启得到的是新实例，原执行不随之恢复。
    Restarting {
        detail: String,
        attempt: u32,
        #[ts(type = "number")]
        delay_ms: u64,
    },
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
    /// 窗口期内崩溃次数达到上限，不再重启（票 21：5 分钟内第 6 次崩溃停止重启并降级）。`last` 是最后一次的原因。
    RestartsExhausted {
        crashes: u32,
        window_minutes: u32,
        last: String,
    },
}

/// 项目元数据（票 142、票 03、票 22）：会话、记忆与统计的长期归属单位。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    /// UTC 毫秒。
    #[ts(type = "number")]
    pub created_at: i64,
    /// 置顶时刻（UTC 毫秒）；未置顶时为 None。
    #[ts(type = "number | null")]
    pub pinned_at: Option<i64>,
    /// 归档时刻（UTC 毫秒）；活动项目为 None。
    #[ts(type = "number | null")]
    pub archived_at: Option<i64>,
    /// 最近打开或切换该项目的时刻（UTC 毫秒）。
    #[ts(type = "number")]
    pub last_opened_at: i64,
    /// 项目内最近选中的活动 Workspace ID；无未移除 Workspace 时为 None。
    pub active_workspace_id: Option<String>,
}

/// 项目的完整视图：元数据、其下全部未移除的 Workspace 及其此刻的目录核对结果（票 142）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ProjectView {
    pub project: Project,
    /// 项目内全部未移除的 Workspace，按登记顺序（首次登记在前），每项附带此刻的目录核对结果。
    pub workspaces: Vec<WorkspaceView>,
    /// 项目当前选中的活动 Workspace（对应 `project.active_workspace_id`）；无活动 Workspace 时为 None。
    pub active_workspace: Option<WorkspaceView>,
}

/// 归档项目前仍在活动的执行资源类别（票 142、Q6 裁定）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ProjectActiveResourceKind {
    /// 进行中的 Run（`accepted` 或 `running`，未暂停）。
    Run,
    /// 已暂停的 Run（存在未结束的暂停记录）。
    PausedRun,
    /// 运行中或进程收束未确认的终端（含开发服务器）。
    Terminal,
    /// 运行中或进程收束未确认的后台作业（Background Job）。
    BackgroundJob,
}

/// 归档项目前检测到的一条活跃执行资源（票 142、Q6 裁定）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ProjectActiveResource {
    pub kind: ProjectActiveResourceKind,
    pub id: String,
    pub workspace_id: String,
    pub workspace_root: String,
    /// 简短可读描述（例如 Run 输入摘要、终端／后台作业命令）。
    pub label: String,
    /// 当前状态说明（归档不会停止这些执行）。
    pub detail: String,
}

/// 归档项目的结果（票 142、Q6 裁定）。归档绝不中断在途执行，不删除任何历史或磁盘文件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ArchiveProjectOutcome {
    /// 项目下存在活跃执行资源，且调用方尚未确认：不写入 `archived_at`，逐项返回活跃资源清单。
    NeedsConfirmation {
        project: Project,
        active_resources: Vec<ProjectActiveResource>,
    },
    /// 已归档并写入 `archived_at`。
    /// `active_resources` 如实列出归档时刻仍在运行的资源；`current_project` 为归档后的当前项目（若归档的是当前项目，自动切至最近活动项目，无则 None）。
    Archived {
        project: Project,
        active_resources: Vec<ProjectActiveResource>,
        current_project: Option<Box<ProjectView>>,
    },
}

/// 按项目持久化的一条编辑器标签位置（票 142、票 143）：只存路径、所属 Workspace 与标签键，
/// 未保存内容本身仍由 `buffer_draft` 负责。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ProjectTab {
    /// 标签键（文件的真实路径 `target`）。
    pub key: String,
    /// 打开路径（重新打开时交给编辑器）。
    pub path: String,
    /// 所属 Workspace ID；打开 Workspace 外只读文件时为 None。
    pub workspace_id: Option<String>,
}

/// 一个项目持久化保存的编辑器标签布局（票 142）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ProjectTabLayout {
    pub project_id: String,
    pub tabs: Vec<ProjectTab>,
    pub active_key: Option<String>,
    /// 最近保存时刻（UTC 毫秒）。
    #[ts(type = "number")]
    pub updated_at: i64,
}

/// 保存一个项目的编辑器标签布局请求（票 142）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SaveProjectTabs {
    pub project_id: String,
    pub tabs: Vec<ProjectTab>,
    pub active_key: Option<String>,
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

/// 工作台当前打开的 Workspace，以及宿主这次实际读取其根目录的结果（票 49）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceView {
    pub workspace: Workspace,
    pub directory: DirectoryState,
}

/// 宿主读取 Workspace 根目录的结果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum DirectoryState {
    /// 可以读取；`empty` 表示根目录下没有任何条目。
    Available { empty: bool },
    /// 目录不可用：历史仍可查询，宿主拒绝在这里开始新 Run。
    Unavailable { problem: DirectoryProblem },
}

/// 目录为什么不能使用。`detail` 是操作系统给出的原始错误，供诊断。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum DirectoryProblem {
    /// 路径不存在：目录已移动、删除，或所在卷未挂载。
    Missing { detail: String },
    /// 路径上不是目录（例如选中的是文件）。
    NotADirectory,
    /// 登记的路径现在解析到另一个位置（例如被换成指向别处的链接）。
    Moved { now_at: String },
    /// 登记的路径上现在是另一个目录：原目录已移走或删除、同一路径上又有了新目录，或这个挂载路径上
    /// 现在是另一个卷。不沿用原 Workspace 的身份与历史（票 22、票 03）。
    Replaced,
    /// 登记时没有保存可以确认目录的身份（较早版本的记录：没有身份，或只有对象编号与创建时间、
    /// 没有卷），无法确认此路径上仍是原来的目录。
    Unverified,
    /// macOS 拒绝访问（EPERM）。隐私与安全性（TCC）未允许时就是这个结果，但仅凭错误码不能确认。
    OsDenied { detail: String },
    /// 文件权限不允许读取（EACCES）；不是隐私与安全性的拒绝。
    PermissionDenied { detail: String },
    /// 其他读取失败。
    Unreadable { detail: String },
}

/// 一次「打开文件夹」的结果（票 49）。除 `Opened` 外，核心库与当前 Workspace 都没有变化。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum OpenWorkspace {
    /// 用户在系统面板中取消。
    Cancelled,
    /// 已登记（`reused` 表示沿用同一真实路径上同一个目录的既有记录）并成为当前 Project 的活动 Workspace。
    Opened {
        view: WorkspaceView,
        reused: bool,
        project: Project,
        /// 命中已归档项目并自动取消归档（Q2 裁定）。
        unarchived: bool,
        /// 宿主生成的项目切换或归档恢复提示；没有额外提示时为 None。
        notice: Option<String>,
    },
    /// 没有打开。`selected` 是系统面板给出的路径，`resolved` 是解析链接后的真实路径（能解析时）。
    NotOpened {
        selected: Option<String>,
        resolved: Option<String>,
        reason: NotOpenedReason,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum NotOpenedReason {
    /// 根卷。
    RootVolume,
    /// 用户主目录或它的上级目录。
    HomeDirectory,
    /// macOS 系统目录。
    SystemDirectory,
    /// durio 应用数据区或凭证库，或包含它们的目录。
    ControlData,
    /// 目录本身不能使用。
    Directory { problem: DirectoryProblem },
    /// 目录所在卷的格式（`file_system`，如 `exfat`）不保证对象编号持久且不被新目录沿用：之后无法确认
    /// 路径上仍是这个目录，不能作为 Workspace（票 49 review-2；初版只支持 APFS 与 Mac OS 扩展卷）。
    UnidentifiableVolume { file_system: String },
    /// 给出的不是绝对路径，或不是有效的 UTF-8。
    InvalidPath,
    /// 核心库写入失败：没有留下 Project 或 Workspace。
    Store { detail: String },
    /// 系统面板未能打开，或没有交回结果。
    PanelFailed { detail: String },
    /// 上一次「打开文件夹」还没有结束。
    Busy,
}

/// 重新定位后，定位前历史 Change Batch 的恢复连续性（票 145、Q3 裁定）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RelocationBatchContinuity {
    /// 历次重新定位均保持同一目录对象 `(root_volume, root_object)`：定位前批次可按新路径继续核对与恢复。
    Preserved,
    /// 曾重新定位到不同目录对象（或原记录无目录身份）：该时刻之前捕获的历史批次仅保留只读审阅、禁止自动写回恢复。
    ReadOnlyBeforeBreak,
}

/// Workspace 重新定位后的目录对象身份连续性状态（票 145、Q3 裁定）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceRelocationState {
    /// 最近一次重新定位的时刻（UTC 毫秒）。
    #[ts(type = "number")]
    pub relocated_at: i64,
    /// 最近一次目录对象身份变更（或原记录无身份）的重新定位时刻（UTC 毫秒）；未变更时为 None。
    #[ts(type = "number | null")]
    pub identity_changed_at: Option<i64>,
    /// 定位前历史 Change Batch 的恢复连续性结论。
    pub batch_restore_continuity: RelocationBatchContinuity,
    /// 当前因目录对象变更而标为只读审阅（禁止自动写回恢复）的历史 Change Batch 数量。
    #[ts(type = "number")]
    pub read_only_batch_count: u64,
}

/// 项目内一个未移除 Workspace 的多根管理视图（票 145）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ProjectWorkspaceView {
    pub workspace: Workspace,
    pub directory: DirectoryState,
    /// 是否为所属 Project 当前选中的活动 Workspace。
    pub active: bool,
    /// 是否已按 Workspace 关闭说明文件（`AGENTS.md`/`CLAUDE.md`）加载。
    pub instructions_disabled: bool,
    /// 重新定位后的目录对象身份连续性事实；从未重新定位时为 None。
    pub relocation: Option<WorkspaceRelocationState>,
}

/// 向已有项目添加工作目录（`add_workspace`）的结果（票 145、规格 141 §2.1）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AddWorkspace {
    /// 用户在系统目录面板中取消。
    Cancelled,
    /// 已成功作为新 Workspace 加入目标项目；若该项目原无活动 Workspace，已自动设为活动项。
    Added {
        view: WorkspaceView,
        project: ProjectView,
        became_active: bool,
        notice: String,
    },
    /// 所选目录已属于当前项目：直接聚焦该 Workspace 并返回提示，不重复登记。
    AlreadyInProject {
        view: WorkspaceView,
        project: ProjectView,
        notice: String,
    },
    /// 所选目录已登记在其他项目（活动或已归档）：拒绝重复登记并如实返回所属项目信息以供切换或恢复切换。
    BelongsToOtherProject {
        workspace: Workspace,
        owner_project: Project,
        owner_archived: bool,
        notice: String,
    },
    /// 没有添加。
    NotAdded {
        selected: Option<String>,
        resolved: Option<String>,
        reason: AddWorkspaceRefusal,
    },
}

/// 拒绝向项目添加工作目录的原因（票 145）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AddWorkspaceRefusal {
    /// 目录本身未通过 `workspace::check()`、面板失败、核心库失败或并发忙。
    NotOpened { reason: NotOpenedReason },
    /// 目标项目不存在。
    ProjectNotFound { project_id: String },
    /// 目标项目已归档，请先恢复后再添加工作目录。
    ProjectArchived { project: Project },
}

/// 重新定位确认令牌（票 145）：确认步骤将预演得到的路径与目录对象指纹交回宿主，
/// 宿主重新核对一致后才提交更新，防止预演与确认之间目录被替换。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RelocateConfirmation {
    pub new_path: String,
    /// 预演时观测到的目录对象身份指纹（卷 UUID 与对象编号）。
    pub identity_fingerprint: String,
}

/// 重新定位的确认预演信息（票 145、规格 141 §2.1、Q3 裁定）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RelocateWorkspacePreview {
    pub workspace: Workspace,
    /// 原目录此刻不可用的具体原因（由 `workspace::directory_state()` 判定）。
    pub problem: DirectoryProblem,
    pub old_path: String,
    pub new_path: String,
    /// 新目录的 `(root_volume, root_object)` 是否与原登记完全一致。
    pub same_directory_object: bool,
    /// 原登记是否保存有目录对象身份（旧版 `Unverified` 记录为 false）。
    pub original_identity_known: bool,
    /// 该 Workspace 当前已有的历史 Change Batch 数量（用于提示 Q3 恢复连续性影响）。
    #[ts(type = "number")]
    pub historical_batch_count: u64,
    /// 确认时原样交回宿主的预演指纹。
    pub confirmation: RelocateConfirmation,
}

/// 重新定位不可用工作目录（`relocate_workspace`）的结果（票 145、Q3 裁定）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RelocateWorkspace {
    /// 用户在系统目录面板中取消。
    Cancelled,
    /// 预演通过：返回确认信息（原路径 → 新真实路径、目录对象身份是否一致、Q3 恢复连续性影响），等待用户显式确认。
    NeedsConfirmation { preview: RelocateWorkspacePreview },
    /// 已确认并在单事务内完成更新，保留原 `workspace.id` 与全部历史不变。
    Relocated {
        view: WorkspaceView,
        old_path: String,
        same_directory_object: bool,
        relocation: WorkspaceRelocationState,
        notice: String,
    },
    /// 未重新定位。
    NotRelocated {
        selected: Option<String>,
        resolved: Option<String>,
        reason: RelocateWorkspaceRefusal,
    },
}

/// 拒绝重新定位工作目录的原因（票 145）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RelocateWorkspaceRefusal {
    /// 新目录未通过 `workspace::check()`、面板失败、核心库失败或并发忙。
    NotOpened { reason: NotOpenedReason },
    /// 要重新定位的 Workspace 不存在。
    WorkspaceNotFound { workspace_id: String },
    /// 该 Workspace 已从项目移除，不能重新定位。
    WorkspaceRemoved { workspace_id: String },
    /// 所属项目已归档，请先恢复后再重新定位。
    ProjectArchived { project: Project },
    /// 原目录此刻仍处于可用状态；只有目录不可用（`Unavailable`）时才允许重新定位。
    WorkspaceStillAvailable { root_path: String },
    /// 所选新目录已登记在另一个未移除的 Workspace 中（返回所属项目信息）。
    AlreadyRegistered {
        workspace: Workspace,
        owner_project: Project,
        owner_archived: bool,
    },
    /// 预演与确认之间新目录的路径或对象身份已发生变化，请重新选择确认。
    TargetChanged { expected_path: String },
}

/// 阻塞 Workspace 移除或项目彻底清除的活跃执行资源类别（票 149、Q6 裁定）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ExecutionBlockerKind {
    /// 进行中的 Run（`accepted` 或 `running`，未暂停）。
    Run,
    /// 已暂停的 Run（存在未结束的暂停记录）。
    PausedRun,
    /// 处于持久化排队、认领中、启动中或崩溃待核对状态的 Run 队列项（票 173）。
    QueuedRun,
    /// 运行中的终端（含开发服务器）。
    Terminal,
    /// 运行中的后台作业（Background Job）。
    BackgroundJob,
    /// 在途的 Git 面板操作（尚未记录结束且未核对）。
    GitOperation,
    /// 未确认收束的进程（工具调用、终端或后台作业的进程组收束仍未决且未经用户解除）。
    UnsettledProcess,
    /// 正在执行中的检查点恢复（尚未结束且未了结）。
    RestoringBatch,
}

/// 阻塞 Workspace 移除或项目彻底清除的一条活跃执行资源（票 149、Q6 裁定）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionBlocker {
    pub kind: ExecutionBlockerKind,
    pub id: String,
    pub workspace_id: String,
    pub workspace_root: String,
    /// 简短可读描述（不暴露内部 UUID）。
    pub label: String,
    /// 阻塞原因与处理建议。
    pub detail: String,
}

/// 拒绝从项目移除工作目录的原因（票 149、Q6 裁定）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RemoveWorkspaceRefusal {
    /// 目标 Workspace 不存在。
    WorkspaceNotFound { workspace_id: String },
    /// 目标 Workspace 此前已从项目移除。
    AlreadyRemoved { workspace_id: String },
    /// 存在活跃执行资源（Q6 裁定）：逐项列出阻塞资源，未产生任何变更。
    ActiveExecutions { blockers: Vec<ExecutionBlocker> },
}

/// 从项目移除工作目录（`remove_workspace`）的结果（票 149、Q6 裁定）。
/// 软移除保留历史记录（读回带 `workspace_removed: true`），清空草稿并清理应用内派生目录，绝不触碰磁盘文件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RemoveWorkspace {
    Removed {
        workspace: Workspace,
        #[ts(type = "number")]
        removed_at: i64,
        /// 移除后所属项目的最新视图（活动 Workspace 已切至下一个可用未移除 Workspace，无则 None）。
        project: Box<ProjectView>,
        #[ts(type = "number")]
        deleted_drafts: u64,
        /// 已删除的应用内派生目录路径（`providers.noindex/<provider>/<ws-id>/`、`index.noindex/<ws-id>/`、`copies/<ws-id>/`）。
        cleaned_dirs: Vec<String>,
        /// 提交后清理派生目录时遇到的非致命告警（如有）。
        cleanup_warnings: Vec<String>,
        notice: String,
    },
    Refused {
        reason: RemoveWorkspaceRefusal,
    },
}

/// 单个项目在核心库中的记录行数统计（票 149）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRowCounts {
    #[ts(type = "number")]
    pub workspaces: u64,
    #[ts(type = "number")]
    pub runs: u64,
    #[ts(type = "number")]
    pub sessions: u64,
    #[ts(type = "number")]
    pub tasks: u64,
    #[ts(type = "number")]
    pub change_batches: u64,
    #[ts(type = "number")]
    pub code_checkpoints: u64,
    #[ts(type = "number")]
    pub terminals: u64,
    #[ts(type = "number")]
    pub git_operations: u64,
    #[ts(type = "number")]
    pub drafts: u64,
    #[ts(type = "number")]
    pub total_rows: u64,
}

/// 单个项目的应用内存储占用分解（票 149）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ProjectStorageBreakdown {
    pub project_id: String,
    pub project_name: String,
    #[ts(type = "number")]
    pub core_db_estimated_bytes: u64,
    pub row_counts: ProjectRowCounts,
    #[ts(type = "number")]
    pub exclusive_blob_bytes: u64,
    #[ts(type = "number")]
    pub exclusive_blob_count: u64,
    #[ts(type = "number")]
    pub shared_blob_bytes: u64,
    #[ts(type = "number")]
    pub shared_blob_count: u64,
    #[ts(type = "number")]
    pub providers_bytes: u64,
    #[ts(type = "number")]
    pub index_bytes: u64,
    #[ts(type = "number")]
    pub copies_bytes: u64,
}

/// 全局应用数据区的存储占用分解（票 149）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GlobalStorageBreakdown {
    pub data_area: String,
    #[ts(type = "number")]
    pub core_db_bytes: u64,
    #[ts(type = "number")]
    pub blobs_bytes: u64,
    #[ts(type = "number")]
    pub providers_bytes: u64,
    #[ts(type = "number")]
    pub backups_bytes: u64,
    #[ts(type = "number")]
    pub backups_count: u64,
    #[ts(type = "number")]
    pub replaced_bytes: u64,
    #[ts(type = "number")]
    pub replaced_count: u64,
    #[ts(type = "number")]
    pub total_bytes: u64,
}

/// `storage_usage(project_id)` 返回的项目与全局应用数据区占用统计（票 149）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StorageUsage {
    pub project: ProjectStorageBreakdown,
    pub global: GlobalStorageBreakdown,
    /// 统计期间未能读取的路径或目录告警；全部可读时为空。
    pub warnings: Vec<String>,
}

/// 项目彻底清除的只读预演结果（`preview_project_erasure`，票 149、Q4／Q6 裁定）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ProjectErasurePreview {
    pub project: Project,
    /// 该项目下全部工作目录路径（含已软移除）。
    pub workspace_paths: Vec<String>,
    #[ts(type = "number")]
    pub active_workspace_count: u64,
    #[ts(type = "number")]
    pub removed_workspace_count: u64,
    pub row_counts: ProjectRowCounts,
    #[ts(type = "number")]
    pub core_db_estimated_bytes: u64,
    #[ts(type = "number")]
    pub exclusive_blob_bytes: u64,
    #[ts(type = "number")]
    pub exclusive_blob_count: u64,
    #[ts(type = "number")]
    pub shared_blob_bytes: u64,
    #[ts(type = "number")]
    pub shared_blob_count: u64,
    /// 与其他项目共享的附件／检查点文件路径摘要（将被自动保留）。
    pub shared_blob_paths: Vec<String>,
    /// 提交后将删除的应用内派生目录路径。
    pub derived_dirs: Vec<String>,
    #[ts(type = "number")]
    pub derived_bytes: u64,
    /// 晚于该项目最早记录的应用内副本（迁移前快照、`.db.partial`、`replaced/`）；默认不勾选。
    pub copies: Vec<InAppCopy>,
    /// 无法读取副本目录时的诚实提示。
    pub copies_unverified: Option<String>,
    /// 统计派生目录期间未能读取的路径或目录告警；全部可读时为空。
    pub warnings: Vec<String>,
    /// 阻塞彻底清除的活跃执行资源（Q6 裁定）；非空时禁止确认清除。
    pub blockers: Vec<ExecutionBlocker>,
}

/// 拒绝彻底清除项目的原因（票 149、Q6 裁定）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum EraseProjectRefusal {
    /// 目标项目不存在。
    ProjectNotFound { project_id: String },
    /// 项目下存在活跃执行资源（Q6 裁定）：逐项列出阻塞资源，未产生任何部分删除。
    ActiveExecutions { blockers: Vec<ExecutionBlocker> },
}

/// 彻底清除项目应用内数据（`erase_project`）的结果（票 149、Q4／Q6 裁定）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum EraseProjectOutcome {
    Erased {
        project_id: String,
        project_name: String,
        #[ts(type = "number")]
        erased_at: i64,
        /// 清除后工作台的当前项目（若清除的是当前项目，已切至下一个活动项目；无则 None）。
        current_project: Option<Box<ProjectView>>,
        #[ts(type = "number")]
        deleted_workspaces: u64,
        #[ts(type = "number")]
        released_blob_count: u64,
        #[ts(type = "number")]
        shared_blobs_kept_count: u64,
        cleaned_dirs: Vec<String>,
        copies: Vec<InAppCopy>,
        copies_unverified: Option<String>,
        cleanup_warnings: Vec<String>,
        notice: String,
    },
    Refused {
        reason: EraseProjectRefusal,
    },
}

/// 编辑器打开一个文件的结果（票 50）。打开只读取，不写入。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum OpenFile {
    Opened {
        file: OpenedFile,
    },
    /// 没有打开。`path` 是按当前 Workspace 解析出的绝对路径（能解析时）。
    NotOpened {
        path: Option<String>,
        reason: FileRefusal,
    },
}

/// 编辑器里的一个文件：位置、打开时读到的磁盘版本与内容。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OpenedFile {
    /// 所属活动 Workspace ID（票 146）；文件不在当前 Project 任何活动 Workspace 内时省略。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub workspace_id: Option<String>,
    /// 打开的路径：相对路径按目标 Workspace 根目录拼成的绝对路径，其中的链接不解析。保存时按它重新解析。
    pub path: String,
    /// 解析链接后的真实路径，即读取与保存的对象；与 `path` 不同表示经链接打开。
    pub target: String,
    /// `target` 在所属 Workspace 内时相对根目录的路径；不在任何活动 Workspace 内时为 None（「不在工作目录内」）。
    pub in_workspace: Option<String>,
    /// 打开时读到的磁盘版本；编辑缓冲以它为依据。
    pub version: FileVersion,
    pub content: FileContent,
}

/// 磁盘上一份文件内容：内容的 SHA-256（小写十六进制）与字节数。内容相同即同一版本。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FileVersion {
    pub sha256: String,
    #[ts(type = "number")]
    pub size: u64,
}

/// 文件内容按工作台规则（票 22「编辑器能力、缓冲与文件类型」）进入编辑器的方式。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FileContent {
    /// 文本。`read_only` 为 None 时可以编辑并保存；`encoding` 为 None 表示不能可靠解码，`text` 是有损替换后的内容。
    /// `eol` 是保存时使用的行尾（原文件以哪种为主），`mixed_eol` 表示原文件混用多种行尾。
    Text {
        text: String,
        encoding: Option<TextEncoding>,
        eol: LineEnding,
        mixed_eol: bool,
        read_only: Option<ReadOnly>,
    },
    /// 图片：内嵌预览，不进入编辑器。`data` 是文件内容的 base64。
    Image { mime: String, data: String },
    /// 二进制：不进入编辑器，只显示信息卡。
    Binary,
}

/// 能可靠解码的文本编码；保存时沿用，含原有的 BOM。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum TextEncoding {
    Utf8,
    Utf8Bom,
    Utf16LeBom,
    Utf16BeBom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum LineEnding {
    Lf,
    Crlf,
}

/// 文本为什么只读。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ReadOnly {
    /// 真实路径不在当前 Workspace 内（含经链接指向 Workspace 外）。
    OutsideWorkspace,
    /// 不能可靠解码。
    Undecodable,
    /// 超过可编辑的上限：以只读纯文本打开，不高亮、不补全。
    Large { limit: LargeLimit },
    /// 二进制内容按用户要求以文本显示。
    Binary,
}

/// 超过的是哪一项上限（票 23 默认值：20 MB、300,000 行、单行 20,000 字符）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum LargeLimit {
    Bytes,
    Lines,
    LineLength,
}

/// 文件为什么没有打开。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FileRefusal {
    /// 还没有打开文件夹。
    NoWorkspace,
    /// 当前 Workspace 的目录此刻不可用。
    WorkspaceUnavailable { problem: DirectoryProblem },
    /// 路径为空、不是有效的 UTF-8，或保存时给出的不是绝对路径。
    InvalidPath,
    /// durio 应用数据区或系统凭证库中的文件：不读取，只提示（票 22、票 08 禁区）。
    ControlData,
    /// 不是普通文件（例如目录）。
    NotAFile,
    /// 超过可打开的上限（票 23 默认 100 MB）：不读取，请用外部应用打开。
    TooLarge {
        #[ts(type = "number")]
        size: u64,
        #[ts(type = "number")]
        limit: u64,
    },
    /// 读取失败。
    Unreadable { problem: FileProblem },
    /// 写入前没能登记这次写入（票 51：必要记录失败时不写入）。
    NotRecorded { detail: String },
}

/// 读写文件失败的原因。`detail` 是操作系统给出的原始错误。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FileProblem {
    /// 不存在：已移动、删除，或所在卷未挂载。
    Missing {
        detail: String,
    },
    /// macOS 拒绝访问（EPERM）；仅凭错误码不能确认是隐私与安全性的拒绝。
    OsDenied {
        detail: String,
    },
    /// 文件权限不允许（EACCES）。
    PermissionDenied {
        detail: String,
    },
    Other {
        detail: String,
    },
}

/// 读取目录时的访问失败就是目录问题；其他读写失败归为「无法读取」。
impl From<FileProblem> for DirectoryProblem {
    fn from(problem: FileProblem) -> Self {
        match problem {
            FileProblem::Missing { detail } => DirectoryProblem::Missing { detail },
            FileProblem::OsDenied { detail } => DirectoryProblem::OsDenied { detail },
            FileProblem::PermissionDenied { detail } => {
                DirectoryProblem::PermissionDenied { detail }
            }
            FileProblem::Other { detail } => DirectoryProblem::Unreadable { detail },
        }
    }
}

/// 保存一个编辑缓冲（票 50、票 146）：按 `path` 重新解析，核对它仍指向 `target` 且磁盘内容仍是 `base` 版本后写入。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SaveFile {
    /// 目标 Workspace ID（票 146）；显式提供时经 `begin_publication_for` 绑定该根。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub workspace_id: Option<String>,
    pub path: String,
    pub target: String,
    /// 缓冲所依据的磁盘版本的 SHA-256。
    pub base: String,
    pub text: String,
    /// 写入时使用的行尾；`text` 中的各种换行都换成它。编码与 BOM 沿用磁盘上的原文件。
    pub eol: LineEnding,
    /// 要求这次保存的未保存门控决定（票 51）；用户直接保存时为 None。
    pub decision: Option<String>,
}

/// 一次保存的结果。只有 `Saved` 写入了完整内容；其余都保留编辑缓冲，不能当作已保存。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SaveOutcome {
    /// 已写入；`version` 是写入的磁盘版本。
    Saved { version: FileVersion },
    /// 磁盘已不是缓冲所依据的版本或对象：没有写入。
    Conflict { conflict: SaveConflict },
    /// 不能读取或不能写入这里：没有写入。磁盘上找不到文件时是 [`SaveConflict::Deleted`]，不在这里。
    Refused { reason: FileRefusal },
    /// 此刻的磁盘内容或位置只能只读打开：没有写入。
    ReadOnly { reason: ReadOnly },
    /// 写入失败。`disk` 是失败后重新读到的磁盘版本（读不到为 None）；与依据的版本不同表示可能已部分写入。
    WriteFailed {
        problem: FileProblem,
        disk: Option<FileVersion>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SaveConflict {
    /// 磁盘内容已改变；`current` 是此刻的磁盘版本。
    Changed { current: FileVersion },
    /// 文件已在磁盘上删除或移走。
    Deleted,
    /// 路径现在指向另一个文件 `now`。
    Retargeted { now: String },
}

/// 核对一个打开的文件此刻在磁盘上的状态（票 51）：按 `path` 重新解析，与打开时的 `target` 比较。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CheckFile {
    pub path: String,
    pub target: String,
}

/// 文件此刻在磁盘上的状态。只是这次读取看到的事实，不说明是谁、何时改的。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum DiskState {
    /// 仍是打开时的那个文件；`version` 是此刻内容的版本。
    Present { version: FileVersion },
    /// 已在磁盘上删除或移走。
    Deleted,
    /// 路径现在指向另一个文件 `now`。
    Retargeted { now: String },
    /// 此刻读不到（权限、禁区、不是普通文件、超过上限等）。
    Unreadable { reason: FileRefusal },
}

/// 另存为（票 51、票 146）：把缓冲写成一个新文件。`path` 相对目标 Workspace 根目录或为绝对路径；目标必须在
/// 目标 Workspace 内、尚不存在（不覆盖任何已有文件）。`decision` 是要求这次保存的未保存门控决定（若有）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SaveAs {
    /// 目标 Workspace ID（票 146）；显式提供时经 `begin_publication_for` 绑定该根。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub workspace_id: Option<String>,
    pub path: String,
    pub text: String,
    pub encoding: TextEncoding,
    pub eol: LineEnding,
    pub decision: Option<String>,
}

/// 另存为的结果。只有 `Saved` 新建并写入了文件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SaveAsOutcome {
    /// 已新建并写入；`file` 是写入后按打开规则读回的文件。
    Saved { file: OpenedFile },
    /// 目标已存在：没有写入，也没有覆盖。
    Exists { path: String },
    /// 目标正在另一次写入或核对中，这次另存没有写入。
    Busy { path: String },
    /// 目标不在当前 Workspace 内：没有写入。
    OutsideWorkspace { path: String },
    /// 不能写到这里（禁区、上级目录不存在或不可读等）：没有写入。
    Refused { reason: FileRefusal },
    /// 写入失败；文件可能已新建但内容不完整。
    WriteFailed { problem: FileProblem },
}

/// Tauri 事件名：当前 Workspace 的文件监听，载荷为 [`FileWatchEvent`]（票 51）。
pub const EVENT_FILE_WATCH: &str = "file-watch";

/// 文件监听交给 UI 的信号。事件只触发重新核对：不证明文件改了或没改，也不说明写入者（票 09、票 22）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FileWatchEvent {
    /// 这些绝对路径上（或其下）可能有变化。
    Changed {
        workspace_id: String,
        paths: Vec<String>,
    },
    /// 事件可能已丢失或被合并，或监听刚（重新）开始：全部重新核对。
    Resync {
        workspace_id: String,
        cause: ResyncCause,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ResyncCause {
    /// 监听刚开始或重新连接：此前的变化没有观测到。
    Started,
    /// 系统报告丢弃了事件，需要整目录重扫（FSEvents MustScanSubDirs）。
    Dropped { detail: String },
    /// Workspace 根目录本身被移动、改名或删除。
    RootChanged,
    /// 监听报错，或收到了说不出路径的事件。
    Failed { detail: String },
}

/// 当前 Workspace 的监听状态。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum WatchState {
    /// 没有当前 Workspace，或它的目录此刻不可用。
    NotWatching,
    Watching {
        workspace_id: String,
    },
    /// 监听不能建立：外部修改只在保存与重新同步时发现。
    Unavailable {
        workspace_id: String,
        detail: String,
    },
}

/// 单个 Workspace 的监听状态（票 146）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceWatchState {
    pub workspace_id: String,
    pub state: WatchState,
}

/// 当前 Project 内全部未移除 Workspace 的多根文件监听状态（票 146）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ProjectWatchState {
    pub project_id: Option<String>,
    pub workspaces: Vec<WorkspaceWatchState>,
}

/// 文件树中一项本身的类型；链接不跟随（票 52）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum EntryKind {
    File,
    Directory,
    /// 符号链接本身：不展开，打开时按编辑器规则解析。
    Link,
    /// 套接字、管道、设备等。
    Other,
}

/// 文件树中的一项（票 22「文件树」、票 52、票 158）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TreeEntry {
    pub name: String,
    /// 相对 Workspace 根目录的路径，`/` 分隔。
    pub path: String,
    pub kind: EntryKind,
    /// 命中忽略规则或 durio 默认排除：淡色显示、默认折叠，仍可展开与操作。
    pub ignored: bool,
    /// 列出时路径上的对象（卷内编号）。重命名、移动、删除前宿主按它核对路径上仍是同一个对象。
    pub object: String,
    /// 若该目录本身是另一个已登记（未移除）的 Workspace 根目录，标明其 Workspace ID（票 158）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sub_workspace_id: Option<String>,
}

/// 列出 Workspace 中的一个目录（懒加载，每次只列一层）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ListDirectory {
    /// `entries` 目录在前、自然排序，至多 2,000 项（票 23）；`total` 是可列出的全部项数。
    /// `.git` 不列出；名称不是 UTF-8 的项不能准确操作，只计入 `unnamed`。
    Listed {
        path: String,
        entries: Vec<TreeEntry>,
        #[ts(type = "number")]
        total: u64,
        #[ts(type = "number")]
        unnamed: u64,
    },
    NotListed {
        path: String,
        reason: FileRefusal,
    },
}

/// 用户在文件树中的一次文件操作（票 22「用户文件操作」、票 158）。路径都相对当前 Workspace 根目录；
/// `object` 是列出时看到的对象，宿主操作前核对。用户动作，不属于 Agent 改动批次。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FileOperation {
    /// 在 `parent`（空串为根目录）中新建空文件 `name`。
    CreateFile {
        parent: String,
        name: String,
    },
    CreateDirectory {
        parent: String,
        name: String,
    },
    /// 同一目录内改名为 `name`。
    Rename {
        path: String,
        object: String,
        name: String,
    },
    /// 同一 Workspace 内跨目录移动到 `target_dir`（空串为根目录），保留原名称（票 158）。
    Move {
        path: String,
        object: String,
        target_dir: String,
    },
    /// 移到废纸篓（可在访达中恢复），不永久删除。
    Delete {
        path: String,
        object: String,
    },
}

/// 文件操作的实际结果。只有 `Done` 时磁盘有变化；其余都没有改动任何东西，`Failed` 以系统报告为准。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FileOperationOutcome {
    /// 完成。`path`／`absolute` 是新建、改名或移动后的位置（删除时为原位置）；改名与移动时 `previous` 是原来的绝对路径。
    Done {
        path: String,
        absolute: String,
        previous: Option<String>,
    },
    /// 目标已存在：没有覆盖。
    Exists {
        path: String,
    },
    /// 列出之后这个路径上的对象（或目标目录）已不在或换成了别的：没有操作，请刷新后再试。
    Changed {
        path: String,
    },
    /// 目标不在当前 Workspace 内（经链接指向外部）：没有操作。
    OutsideWorkspace {
        path: String,
    },
    /// 跨工作目录移动被拒绝（票 158）：不支持跨工作目录移动。
    CrossWorkspace {
        source_workspace_id: String,
        target_workspace_id: String,
    },
    /// 试图把目录移入自身或其子孙目录（票 158）：循环移动被拒绝。
    IntoSelfOrDescendant {
        path: String,
        target_dir: String,
    },
    /// 目标目录与原父目录相同（票 158）：无需移动，没有操作。
    SameParent {
        path: String,
        target_dir: String,
    },
    /// 源路径是（或包含）已登记的子 Workspace 根目录（票 158）：拒绝移动或删除。
    SubWorkspaceRoot {
        path: String,
        workspace_id: String,
    },
    /// 目标位置不是目录（票 158）：无法移入。
    TargetNotDirectory {
        target_dir: String,
    },
    Refused {
        reason: FileRefusal,
    },
    /// 系统操作失败。
    Failed {
        problem: FileProblem,
    },
}

/// 批量文件操作中的单个目标项：显式绑定所属 Workspace、相对路径与列出时的对象身份（票 158）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BatchFileItem {
    pub workspace_id: String,
    pub path: String,
    pub object: String,
}

/// 同一 Workspace 内的批量移动请求（票 158）：显式绑定来源与目标 Workspace；跨工作目录由宿主整批拒绝。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BatchMoveRequest {
    pub source_workspace_id: String,
    pub target_workspace_id: String,
    /// 目标目录相对 `target_workspace_id` 根目录的路径（空串表示根目录）。
    pub target_dir: String,
    /// 列出目标目录时观察到的对象身份（可选；提供时临发布前核对，未变更才执行）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub target_dir_object: Option<String>,
    pub items: Vec<BatchFileItem>,
}

/// 批量移到废纸篓请求（票 158）：每项绑定所属 Workspace，按路径分量在同 Workspace 内折叠冗余子项。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BatchDeleteRequest {
    pub items: Vec<BatchFileItem>,
}

/// 批量移动中单项成功的新旧路径映射（票 158）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BatchMovedItem {
    pub workspace_id: String,
    pub from_path: String,
    pub to_path: String,
    pub from_absolute: String,
    pub to_absolute: String,
}

/// 批量移到废纸篓中单项成功的路径记录（票 158）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BatchDeletedItem {
    pub workspace_id: String,
    pub path: String,
    pub absolute: String,
}

/// 批量操作中单项跳过或失败的原因（票 158）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BatchFailedItem {
    pub workspace_id: String,
    pub path: String,
    pub outcome: FileOperationOutcome,
}

/// 批量操作中被同一 Workspace 内已选祖先目录折叠的冗余子项（票 158）。
/// 若所依附的祖先目录失败，`ancestor_succeeded` 为 false，该子项绝不计入成功清单。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BatchFoldedItem {
    pub workspace_id: String,
    pub path: String,
    pub covered_by: String,
    pub ancestor_succeeded: bool,
}

/// 批量移动结果（票 158）：跨工作目录整批拒绝；同工作目录逐项返回成功映射、失败原因与折叠子项。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum BatchMoveOutcome {
    CrossWorkspace {
        source_workspace_id: String,
        target_workspace_id: String,
    },
    Completed {
        workspace_id: String,
        target_dir: String,
        succeeded: Vec<BatchMovedItem>,
        failed: Vec<BatchFailedItem>,
        folded: Vec<BatchFoldedItem>,
    },
}

/// 批量移到废纸篓结果（票 158）：逐项返回成功移入废纸篓的路径、跳过／失败原因与折叠子项。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BatchDeleteOutcome {
    pub succeeded: Vec<BatchDeletedItem>,
    pub failed: Vec<BatchFailedItem>,
    pub folded: Vec<BatchFoldedItem>,
}

/// 快速打开与全局搜索的范围（票 146）：默认当前工作目录，也可切换为整个项目。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SearchScope {
    CurrentWorkspace { workspace_id: String },
    WholeProject { project_id: String },
}

/// 跨根遍历或搜索时因目录不可用而诚实跳过的 Workspace（票 146）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SkippedWorkspace {
    pub workspace_id: String,
    pub workspace_label: String,
    pub root_path: String,
    pub problem: DirectoryProblem,
}

/// 快速打开清单中的一项文件，携带来源 Workspace 标注（票 146）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ListedFile {
    pub workspace_id: String,
    pub workspace_label: String,
    pub path: String,
}

/// 一个读不到的文件或目录，携带来源 Workspace 标注（票 146）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct UnreadablePath {
    pub workspace_id: String,
    pub workspace_label: String,
    pub path: String,
    pub problem: FileProblem,
}

/// 快速打开的文件清单：此刻遍历当前 Workspace 或整个项目得到（不依赖索引），遵守忽略规则与默认排除。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ListFiles {
    /// `files` 含来源 Workspace 与相对根目录路径；跨根累计超过上限时 `truncated`。
    /// `unreadable` 是遍历中读不到的项；`skipped_workspaces` 是不可用而诚实跳过的 Workspace。
    Listed {
        files: Vec<ListedFile>,
        truncated: bool,
        unreadable: Vec<UnreadablePath>,
        #[serde(default)]
        skipped_workspaces: Vec<SkippedWorkspace>,
    },
    NotListed {
        reason: FileRefusal,
    },
}

/// 一次全局搜索（票 22「全局搜索」，不含替换；票 146 多根范围）。`include`／`exclude` 是相对各根目录的 glob。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SearchQuery {
    /// 搜索范围；缺省时默认当前选定 Workspace。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub scope: Option<SearchScope>,
    pub text: String,
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub regex: bool,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    /// 也搜索忽略规则与默认排除命中的文件（`.git` 仍不搜索）。
    pub include_ignored: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SearchOutcome {
    Searched {
        files: Vec<FileMatches>,
        stats: SearchStats,
    },
    InvalidPattern {
        detail: String,
    },
    InvalidGlob {
        glob: String,
        detail: String,
    },
    Refused {
        reason: FileRefusal,
    },
}

/// 一个文件中的匹配，携带来源 Workspace 标注；`version` 是搜索时读到的磁盘版本：之后文件变了，位置可能不再准确。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FileMatches {
    pub workspace_id: String,
    pub workspace_label: String,
    pub path: String,
    pub version: FileVersion,
    pub matches: Vec<TextMatch>,
}

/// 一处匹配：行、列从 1 开始，列与长度按 UTF-16 单元计（与编辑器一致）；`before`／`text`／`after`
/// 是该行中匹配前后的上下文（过长时截短）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TextMatch {
    pub line: u32,
    pub column: u32,
    pub length: u32,
    pub before: String,
    pub text: String,
    pub after: String,
}

/// 搜索的范围与没有搜索的部分。`restricted` 是指向禁区的链接（只计数，不返回内容）；其余链接不跟随，
/// 计入 `links`。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SearchStats {
    #[ts(type = "number")]
    pub searched: u64,
    #[ts(type = "number")]
    pub matches: u64,
    /// 达到哪个上限后停止；结果不完整。
    pub limit: Option<SearchLimit>,
    #[ts(type = "number")]
    pub binary: u64,
    #[ts(type = "number")]
    pub too_large: u64,
    #[ts(type = "number")]
    pub restricted: u64,
    #[ts(type = "number")]
    pub links: u64,
    pub unreadable: Vec<UnreadablePath>,
    /// 整个项目搜索时因目录不可用而诚实跳过的 Workspace（票 146）。
    #[serde(default)]
    pub skipped_workspaces: Vec<SkippedWorkspace>,
}

/// 搜索的上限（票 23）：10,000 处匹配、2,000 个文件、30 秒。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum SearchLimit {
    Matches,
    Files,
    Time,
}

/// 一个未保存缓冲的草稿（票 22「退出与崩溃」、票 51）：保存在应用数据区的核心库，供强制退出后恢复。
/// `base` 是缓冲所依据的磁盘版本。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BufferDraft {
    pub workspace_id: String,
    pub path: String,
    pub target: String,
    pub base: FileVersion,
    pub encoding: TextEncoding,
    pub eol: LineEnding,
    pub text: String,
}

/// 启动后找到的一份草稿：恢复材料是否完好，以及此刻的磁盘状态。恢复不写磁盘。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RecoveredDraft {
    pub path: String,
    pub target: String,
    /// 草稿最后一次保存的时间（毫秒）。
    #[ts(type = "number")]
    pub saved_at: i64,
    pub content: DraftContent,
    pub disk: DiskState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum DraftContent {
    /// 材料完好：`file` 是按草稿内容与依据版本重建的编辑缓冲。
    Intact { file: OpenedFile },
    /// 材料损坏（内容与登记的摘要不符、编码或行尾不可识别）：不恢复内容。
    Damaged { detail: String },
}

/// 未保存门控的选择（票 09、票 22「双向同步」）。这只是决定，实际是否落盘见保存结果的记录。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum GateChoice {
    /// 保存（发送任务：全部保存后发送；宿主写入：保存并继续）。
    Save,
    /// 另存为。
    SaveAs,
    /// 发送任务只用磁盘版本，缓冲保留。
    DiskOnly,
    /// 宿主写入：放弃我的修改并继续。
    Discard,
    /// 宿主写入：让 durio 先写，我的缓冲保留待合并。
    WriteFirst,
    /// 取消发送。
    Cancel,
    /// 宿主撤回了写入请求（例如 Run 已停止），用户没有作出选择。
    Withdrawn,
}

/// 门控涉及的一个缓冲：真实路径与它所依据的磁盘版本。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GateFile {
    pub target: String,
    pub base: String,
}

/// UI 记录发送任务时的门控决定。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GateDecision {
    pub workspace_id: String,
    pub choice: GateChoice,
    pub files: Vec<GateFile>,
}

/// Tauri 事件名：宿主写入前的未保存门控，载荷为 [`BufferGateEvent`]（票 51）。
pub const EVENT_BUFFER_GATE: &str = "buffer-gate";

/// Tauri 事件名：durio 正在修改的文件有变化，载荷为 [`BusyFiles`]（票 52、票 61）。
pub const EVENT_FILES_BUSY: &str = "files-busy";

/// 某个 Workspace 里此刻正被受管写入的文件（相对根目录）：从写入步开始（含等待未保存缓冲的选择）到它有结局。
/// 文件树据此显示 busy 点，用户对这些文件的新建／重命名／删除先提示「durio 正在修改此文件」。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BusyFiles {
    pub workspace_id: String,
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum BufferGateEvent {
    /// 写入前读取当前编辑器缓冲；只核对是否脏，不请求用户选择。
    Probe { request: EditorBufferProbe },
    /// 宿主要写入这些有未保存缓冲的文件，等待用户选择；不会超时。
    Asked { request: BufferGateRequest },
    /// 请求已撤回（写入方不再等待）。
    Withdrawn { id: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EditorBufferProbe {
    pub id: String,
    pub workspace_id: String,
    pub targets: Vec<String>,
}

/// 尚未保存的实际模型：本地编辑器实例、模型和修订的身份，只用于重新核对这次写入。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LiveGateFile {
    pub target: String,
    pub base: String,
    pub model: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum EditorProbeAnswer {
    Checked { files: Vec<LiveGateFile> },
    OtherOwner { target: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BufferGateRequest {
    pub id: String,
    pub workspace_id: String,
    pub run_id: Option<String>,
    pub files: Vec<GateFile>,
}

/// 取得数据区独占权后的五步启动结果（票 21、票 74）。核心库未就绪时，后续三项为空。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StartupReport {
    /// 应用数据区目录。
    pub data_area: String,
    pub previous_exit: PreviousExit,
    pub store: StoreStartup,
    /// 这个启动页是否提供迁移前快照恢复（票 115／152）；宿主允许恢复用同一判定。
    pub snapshot_restore: bool,
    /// 这个启动页是否提供从完整备份恢复（票 152）；宿主允许恢复用同一判定。
    #[serde(default)]
    pub full_backup_restore: bool,
    /// 这个启动页是否提供新建空库（历史不可用）（票 152）；仅核心库损坏或无法读取时为真。
    #[serde(default)]
    pub fresh_store_reset: bool,
    /// 快照或完整备份恢复后的第一次启动按撤销与清除账本重放的条数（票 129／151）；不是这样的启动为 None。
    #[ts(type = "number | null")]
    pub ledger_replay: Option<u32>,
    pub isolation: Option<IsolationCheck>,
    pub gateway: Option<GatewayStartup>,
    pub toolchain: Option<ToolchainStartup>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum StartupPhase {
    Data,
    Isolation,
    Gateway,
    Toolchain,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum StartupProgress {
    /// `migration` 只在核对数据目录的阶段、需要迁移时出现（票 117）。
    Running {
        step: StartupPhase,
        migration: Option<MigrationProgress>,
    },
    Finished {
        report: Box<StartupReport>,
    },
    Failed {
        detail: String,
    },
}

/// 核心库迁移进行到哪里（票 117）：先保存迁移前快照，再逐条执行 schema 迁移。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum MigrationProgress {
    Snapshot,
    /// 正在执行第 `step` 条（从 1 起），共 `of` 条；一条是一次 schema 迁移。
    Migrating {
        step: u32,
        of: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum GatewayStartup {
    Connected {
        attempts: u32,
        protocol_version: u32,
        node_version: String,
    },
    Failed {
        attempts: u32,
        failure: GatewayFailure,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ToolchainStartup {
    Checked { view: ToolchainView },
    Unavailable { detail: String },
}

/// 上一个持有应用数据区的实例是否正常退出。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PreviousExit {
    Clean,
    /// 退出标记仍在：进程被强杀、崩溃，或启动未完成就结束。`marker` 是标记原文（通常为进程号）。
    Abnormal {
        marker: String,
    },
    /// 上次运行期间检测到核心库损坏并进入停写保护态，留下的 `corrupt:<pid>` 标记（票 152）。
    CorruptHalt {
        marker: String,
    },
}

/// 打开核心库的结果。除 `Ready` 外都表示启动被阻止，各变体只带已经实际完成的步骤。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum StoreStartup {
    Ready {
        integrity: IntegrityCheck,
        schema: SchemaChange,
    },
    /// 核心库文件无法以 SQLite 打开：没有进行任何核对。
    Unreadable { detail: String },
    /// 已打开核心库，完整性核对已有结果（上次正常退出时为 `NotRun`），但无法读取或解释其 schema
    /// 版本（读取失败，或 `user_version` 不是本构建能表示的版本）：版本未知，拒绝打开，未写入。
    VersionUnreadable {
        integrity: IntegrityCheck,
        detail: String,
    },
    /// 完整性核对发现问题；核心库原样保留，不自动重建。
    Damaged { findings: Vec<String> },
    /// 存储空间耗尽或底层 I/O 不可用导致无法启动（票 171）：绝不误报为损坏，不提供损坏移旁或新建空库，
    /// 提示用户释放空间或排查存储后重试。
    StorageUnavailable {
        kind: StorageStartupIssue,
        integrity: IntegrityCheck,
        detail: String,
    },
    /// 核心库由较新的构建写过：拒绝打开，未写入。
    NewerSchema {
        integrity: IntegrityCheck,
        found: u32,
        supported: u32,
    },
    /// 迁移前快照未能完成：没有开始迁移。
    SnapshotFailed {
        integrity: IntegrityCheck,
        from: u32,
        to: u32,
        detail: String,
    },
    /// 核心库无法以可写方式打开：此前的完整性核对、版本判断与迁移前快照（需要时）都已完成，
    /// 没有开始迁移，核心库仍是 `from` 版本。没有快照时，`from` 为 0 是新数据区，`from == to` 是无需迁移。
    WriteOpenFailed {
        integrity: IntegrityCheck,
        from: u32,
        to: u32,
        detail: String,
        snapshot: Option<PreMigrationSnapshot>,
    },
    /// 迁移失败：整个升级已回滚，核心库仍是 `from` 版本。新数据区没有快照。
    MigrationFailed {
        integrity: IntegrityCheck,
        from: u32,
        to: u32,
        /// 失败的那条迁移把库升到的版本。
        failed_version: u32,
        detail: String,
        snapshot: Option<PreMigrationSnapshot>,
    },
}

/// 打开前的核心库完整性核对（`PRAGMA quick_check`）；上次未正常退出时执行。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum IntegrityCheck {
    NotRun,
    Passed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SchemaChange {
    /// 新数据区：建立了空的核心库。
    Created { version: u32 },
    /// 已是本构建的版本，无需迁移。
    Current { version: u32 },
    /// 先保存迁移前快照，再前向迁移。
    Upgraded {
        from: u32,
        to: u32,
        snapshot: PreMigrationSnapshot,
    },
}

/// 一次迁移前快照（`VACUUM INTO`）及核对它所需的事实。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PreMigrationSnapshot {
    pub path: String,
    /// 快照内的 schema 版本，等于迁移前核心库的版本。
    pub schema_version: u32,
    #[ts(type = "number")]
    pub bytes: u64,
    pub sha256: String,
}

/// 快照恢复可选的迁移前快照（票 115）：数据区 `backups/` 里的全部快照与本构建支持的版本。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotRestoreOptions {
    pub data_area: String,
    /// 本构建的核心库版本；版本更高的快照不可选。
    pub supported: u32,
    /// 按保存时间从新到旧。
    pub snapshots: Vec<SnapshotChoice>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotChoice {
    /// `backups/` 里的文件名，恢复时用它指定快照。
    pub name: String,
    pub path: String,
    /// 保存时间（Unix 毫秒），取自文件名里的 UUIDv7。
    #[ts(type = "number")]
    pub saved_at: u64,
    pub schema: SnapshotSchema,
    /// 本构建不能恢复这份快照的原因；为空时可选。列出与恢复用同一判定（票 115）。
    pub refusal: Option<String>,
}

/// 快照文件头里的 schema 版本；只读字节，不以 SQLite 打开。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SnapshotSchema {
    Version { version: u32 },
    Unreadable { detail: String },
}

/// 快照恢复已完成：之后重新走启动流程。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotRestored {
    pub snapshot: String,
    /// 被替换的核心库（连同 WAL 与共享内存文件）所在的目录。
    pub replaced: String,
}

/// Tauri 事件名：某个 Run 的持久记录有变化，载荷为 [`RunChanged`]；UI 收到后经宿主查询重新读取。
pub const EVENT_RUN_CHANGED: &str = "run-changed";
/// Tauri 事件名：Run 排队队列或并发上限配置有变化（票 173）；UI 收到后重新读取队列与执行配置。
pub const EVENT_QUEUE_CHANGED: &str = "queue-changed";
/// Tauri 事件名：运行中的 Provider 输出，载荷为 [`RunOutputUpdate`]。
pub const EVENT_RUN_OUTPUT: &str = "run-output";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RunChanged {
    pub run_id: String,
}

/// 运行中的输出（已脱敏的累计文本）。Run 结束后以核心库里的输出为准。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RunOutputUpdate {
    pub run_id: String,
    pub text: String,
}

/// 能否提交一次输入，以及不能的原因。由宿主依据实际观测与配置判定。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RunReadiness {
    /// 可派发时为 None；否则为不能派发的原因（模型服务、Gateway、隔离自检或项目工具链）。
    pub blocked: Option<String>,
    /// 本次启动的隔离自检结果（票 25、票 55）；未通过时不开始新 Run，浏览、编辑与诊断照常。
    pub isolation: IsolationCheck,
    /// 宿主当前的模型服务配置（不含凭证）。
    pub model_service: Option<ModelServiceView>,
}

/// 应用启动时的一次隔离自检：经真实的执行监督器与 Seatbelt profile 做阳性／阴性对照
/// （Workspace canary 可读写；应用数据区 canary、主目录与 loopback 被拒）。每 Run 不复查。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum IsolationCheck {
    /// 尚未完成。
    Pending,
    Passed,
    /// 某项对照不符或边界不可用；`detail` 是第一处不符及其实际结果。
    Failed {
        detail: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ModelServiceView {
    /// 配置给出的服务名称，例如 `fake-upstream (test)`。
    pub label: String,
    pub model_id: String,
    pub protocol: String,
    /// 上游地址（不含凭证）。
    pub base_url: String,
    /// 凭证来源描述，例如「环境变量 DURIO_FAKE_UPSTREAM_KEY」或「登录钥匙串 opendesign（设置修订 2）」；不含值。
    pub credential_source: String,
}

/// 单路径模型服务（OpenDesign Responses）的非秘密设置（票 15、票 69）。凭证只以命名引用出现。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ModelSettings {
    /// 服务名称，例如 `OpenDesign`。
    pub label: String,
    /// 上游地址：https；http 只用于本机回环地址。
    pub base_url: String,
    /// 实际发送的 model ID。
    pub model_id: String,
    /// 命名凭证引用：登录钥匙串中 generic password 的账户名（service 见 [`ModelSettingsView::keychain_service`]）。
    pub credential_name: String,
}

/// 核心库里的一个设置修订。每次保存追加一个修订，旧修订不改写。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SavedModelSettings {
    #[ts(type = "number")]
    pub revision: i64,
    /// UTC 毫秒。
    #[ts(type = "number")]
    pub saved_at: i64,
    pub settings: ModelSettings,
    /// 修订所属的模型服务（票 70）：删除之后再保存的是另一个服务，已删除服务的旧 Run 不随新设置恢复发送。
    #[ts(type = "number")]
    pub service_id: i64,
    /// 该服务此刻的使用状态。
    pub state: ModelServiceState,
}

/// 模型服务的使用状态（票 15、票 70）。停用、撤权与删除对新 Run 和旧 Run 的后续发送（含重试）都在最终发送边界生效；
/// 已经发出的请求照常收尾并如实记录。本地状态不代表服务商已撤销凭证。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ModelServiceState {
    Enabled,
    /// 停用：阻止新发送，进行中的 Run 不被停止（之后的模型调用被拒绝）。
    Disabled,
    /// 撤销使用授权：阻止新发送，并停止依赖该服务的进行中 Run。
    Revoked,
    /// 删除：阻止新发送、不再作为新 Run 的选择；修订、Trace 与旧 Run 的历史保留，钥匙串中的凭证不随之删除。
    Deleted,
}

/// 用户对模型服务使用状态的一次变更（票 70）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ModelServiceChange {
    Disable,
    /// 重新启用已停用或已撤权的服务；已删除的服务不能启用。
    Enable,
    Revoke,
    Delete,
}

/// 一次使用状态变更生效后的设置，以及变更时仍在进行、依赖该服务的 Run（撤权时它们已被请求停止）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ModelServiceChanged {
    pub view: ModelSettingsView,
    pub affected_runs: Vec<String>,
}

/// Run 受理时交给 Provider 的模型参数与限制（票 15、票 70）：实际值、来源与参数调整规则版本。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ModelParameters {
    pub limits: crate::control::ModelLimits,
    pub source: ParameterSource,
    /// 参数调整规则的版本；P1 没有调整规则，为空。
    #[ts(type = "number | null")]
    pub rules_version: Option<i64>,
}

/// 模型参数的来源。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ParameterSource {
    /// 宿主为 Pi adapter 固定的默认值，没有针对所选模型验证过上下文、输出上限或推理能力。
    AdapterDefault,
}

/// 读写钥匙串中命名凭证失败的原因；`code` 是系统给出的原始 OSStatus。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CredentialProblem {
    /// 钥匙串中没有这一项。
    Missing,
    /// 访问被拒绝（取消授权对话框，或该项不允许 durio 访问）。
    Denied { code: i32 },
    /// 登录钥匙串不可用（不存在、只读、已锁定且不能解锁或系统服务不可用）。
    Unavailable { code: i32 },
    /// 其他失败。
    Failed { code: i32 },
    /// 存着的内容不是文本。
    NotText,
}

/// 已保存设置的命名凭证此刻在登录钥匙串中的状态；每次读取时核对，不保存。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CredentialState {
    /// 没有已保存的设置，也就没有命名凭证。
    NotConfigured,
    /// 能读出凭证（值不交给界面）。
    Available,
    Problem {
        problem: CredentialProblem,
    },
}

/// 模型服务的来源：新 Run 受理时选用的，或 Run 的 Binding 记下的。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ModelSource {
    /// P0 的开发接缝：`DURIO_MODEL_*` 环境变量。设置了任何一项即选用它，不再看已保存的设置。
    Environment,
    /// 已保存的设置；读不到设置时 `revision` 为空。
    Settings {
        #[ts(type = "number | null")]
        revision: Option<i64>,
    },
}

/// 新 Run 此刻会选用的模型服务（票 70）：每次受理按此刻的来源、最新设置修订与服务状态解析；进行中的 Run 不受影响。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ActiveModel {
    /// 没有开发接缝，也没有保存过设置。
    NotConfigured,
    Ready {
        source: ModelSource,
        service: ModelServiceView,
    },
    /// 选中的来源不能使用；不改用其他来源、凭证或服务。
    Unusable { source: ModelSource, reason: String },
}

/// 模型服务设置面板读到的全部事实。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ModelSettingsView {
    /// 最新的设置修订；从未保存为空。
    pub saved: Option<SavedModelSettings>,
    /// `saved` 的命名凭证此刻的状态。
    pub credential: CredentialState,
    pub active: ActiveModel,
    /// 命名凭证在登录钥匙串中的 service 名（由应用 identifier 派生）。
    pub keychain_service: String,
}

/// 设置中的一项。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ModelSettingsField {
    Label,
    BaseUrl,
    ModelId,
    CredentialName,
    /// 随设置一起提交、要写入钥匙串的凭证。
    Credential,
}

/// 一次保存的结果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SaveModelSettings {
    Saved { view: Box<ModelSettingsView> },
    NotSaved { reason: NotSavedReason },
}

/// 设置没有保存的原因。除 `Store` 外，核心库与钥匙串都没有变化。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum NotSavedReason {
    /// `field` 不合格。
    Invalid {
        field: ModelSettingsField,
        detail: String,
    },
    /// 非秘密设置里出现了凭证值（新提交的或钥匙串里已有的）：敏感配置不入核心库。
    CarriesCredential { field: ModelSettingsField },
    /// 写入钥匙串失败。
    Keychain { problem: CredentialProblem },
    /// 核心库写入失败：设置保持原样。`credential_written` 为真时钥匙串中的凭证已经写入。
    Store {
        detail: String,
        credential_written: bool,
    },
}

/// UI 提交的一次输入（票 07、票 60）。界面为每次提交铸造幂等键；没有收到受理结果时以同一键、同一内容重试。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TurnSubmission {
    pub workspace_id: String,
    /// 继续的 Task（同一目标的下一 Turn）；None 表示新目标，建立新的 Session／Task。
    pub task_id: Option<String>,
    pub input: String,
    /// 用户加入这一 Turn 的文件或选区，按加入顺序；发送时由宿主读取并保存内容快照。
    pub attachments: Vec<AttachmentRequest>,
    /// 发送前未保存门控的决定（票 51，[`GateDecision`] 登记后的身份）；没有未保存缓冲时为 None。
    pub gate_decision: Option<String>,
    pub idempotency_key: String,
}

/// 用户加入下一 Turn 的一项上下文（票 22「添加到上下文」、票 148 跨 Workspace 附件）。路径相对所属 Workspace 根目录。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AttachmentRequest {
    /// 发送时由宿主读取的合并冲突清单与进行中的 Git 操作；用于普通 Run 的辅助解决。
    GitConflicts,
    /// 整个文件：发送时读取的磁盘版本。`workspace_id` 省略时默认使用本次 Run 的目标 Workspace；
    /// 显式提供时允许引用同 Project 内其他可用的 Workspace（跨 Project／已移除／不可用均拒绝）。
    File {
        path: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        workspace_id: Option<String>,
    },
    /// 已保存文件中的一段选区（行号从 1 开始，含两端）。`text` 是用户选中的文本，`base` 是选区所在缓冲依据的
    /// 磁盘版本（SHA-256）；发送时磁盘仍是该版本且包含这段文本，才作为附件。`workspace_id` 省略时默认目标 Workspace。
    Selection {
        path: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        workspace_id: Option<String>,
        start_line: u32,
        end_line: u32,
        text: String,
        base: String,
    },
}

/// 宿主对一次提交的受理结果（票 07、票 19）。界面为每次提交铸造幂等键，没有收到受理结果时以同一键、同一内容
/// 重试；宿主在核心库提交事务之后才返回受理。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RunAcceptance {
    /// 已受理。`replayed` 为真表示同一幂等键、同一内容此前已受理：返回原 Run 及其已知状态，不再创建或派发。
    Accepted { run: RunSummary, replayed: bool },
    /// 已进入持久化排队等待并发名额或目录写入归属，尚未启动 Provider（票 173）。
    Queued {
        queue_item: QueuedRunView,
        replayed: bool,
    },
    /// 同一幂等键此前受理的是另一内容：不受理，指出原 Run。
    Conflict { run_id: String },
    /// 同一幂等键此前受理的 Run 已彻底清除（票 130）：不再创建或派发。
    Erased { run_id: String },
}

/// 应用级执行并发设置（票 173）：全局持久化于核心库，随完整备份保留，不受项目清除影响。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionSettings {
    /// 同时推进的 Run 上限（1–4，默认 2）。
    pub max_concurrent_runs: u8,
}

/// 应用全局并发槽位占用快照（票 173）：单源取自宿主协调锁 `active_slot_count_locked` 与 `execution_settings`，
/// 界面直接展示该权威计数，绝不按单项目分页前端重算。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionOccupancy {
    /// 当前应用全局实际占用的并发槽位数（跨全部项目，含运行中、未释锁暂停、恢复占槽与在途认领）。
    pub active: u32,
    /// 当前应用全局并发上限（1–4，默认 2）。
    pub max: u8,
}

/// 持久化 Run 队列条目的原子认领状态（票 173）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum QueueItemState {
    Queued,
    Claiming,
    Starting,
    Dispatched,
    Cancelled,
    ReconcileNeeded,
}

/// 排队项在 FIFO 队列中的手动调序方向（票 173）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum QueueReorderDirection {
    Up,
    Down,
}

/// 从核心库读回的一条 Run 队列记录（票 173）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct QueuedRunView {
    pub id: String,
    pub project_id: String,
    pub workspace_id: String,
    pub workspace_root: String,
    pub workspace_label: String,
    pub session_id: Option<String>,
    pub task_id: Option<String>,
    pub turn_id: Option<String>,
    pub input: String,
    #[ts(type = "number")]
    pub position: i64,
    pub state: QueueItemState,
    pub wait_reason: Option<String>,
    pub run_id: Option<String>,
    /// 崩溃重启后保留的未交出排队项：不自动启动，等待用户明确确认启动或取消（票 173）。
    pub needs_user_confirm: bool,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number")]
    pub updated_at: i64,
    #[ts(type = "number | null")]
    pub cancelled_at: Option<i64>,
}

/// 进行中 Run 的追加指示状态（票 173、票 20 三态 meta）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum FollowUpState {
    /// 已持久登记，等待交付 Gateway（界面 meta：「排队中」）。
    Queued,
    /// Gateway 已受理并排入串行队列，等待安全边界进入上下文（界面 meta：「已接受 · 等安全边界再生效」）。
    AcceptedWaitingBoundary,
    /// 已确认进入模型上下文（界面 meta：「已加入执行」）。
    Adopted,
    /// Run 结束／中止／失败前未能消费，保留供用户选择排作新 Run。
    Unconsumed,
    /// 已取消。
    Cancelled,
    /// 当前 Provider 或绑定不支持在途追加。
    Unsupported,
}

/// 属于某个 Run 的一条独立追加 Turn 及其生效状态（票 173）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RunFollowUpView {
    pub id: String,
    pub run_id: String,
    pub turn_id: String,
    #[ts(type = "number")]
    pub seq_in_run: i64,
    pub input: String,
    pub state: FollowUpState,
    #[ts(type = "number | null")]
    pub adopted_at_event_seq: Option<i64>,
    pub reason: Option<String>,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number")]
    pub updated_at: i64,
    pub turn: TurnView,
}

/// UI 向进行中 Run 提交的一条同目标追加指示（票 173）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FollowUpSubmission {
    pub run_id: String,
    pub workspace_id: String,
    pub input: String,
    pub attachments: Vec<AttachmentRequest>,
    pub gate_decision: Option<String>,
    pub idempotency_key: String,
}

/// 宿主对在途追加提交的答复（票 173）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FollowUpAcceptance {
    /// 已持久登记为独立 Turn 并进入本 Run 追加流。
    Accepted {
        followup: RunFollowUpView,
        replayed: bool,
    },
    /// 目标 Workspace 变更或 Provider 不支持在途追加：明确要求用户二选一（排作下一条 Run，或先停再启新 Run），绝不改写在途绑定。
    RequiresChoice {
        reason: String,
        run_workspace_id: String,
        requested_workspace_id: String,
    },
    /// 同一幂等键此前用于另一内容。
    Conflict { followup_id: String },
    /// 原追加所属 Run 已彻底清除。
    Erased { followup_id: String },
}

/// 从核心库读回的 Run。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RunSummary {
    pub id: String,
    /// 本 Run 推进的 Task 与其 Session；同一目标的后续 Turn 沿用它们（票 03、票 60）。
    pub task_id: String,
    pub session_id: String,
    /// 本 Run 由哪个 Turn 触发，以及它是该 Task 的第几个 Turn（从 1 开始，按受理顺序）。
    pub turn_id: String,
    #[ts(type = "number")]
    pub turn_seq: i64,
    /// 本 Run 所属 Project（票 148）；同一 Task 跨同项目 Workspace 续作时保持不变。
    #[serde(default)]
    pub project_id: String,
    pub workspace_id: String,
    pub workspace_root: String,
    /// 目标 Workspace 的展示名称（取自本 Run 不可变的历史根路径末级目录名，票 148）。
    #[serde(default)]
    pub workspace_label: String,
    /// 目标 Workspace 是否已从项目软移除（`workspace.removed_at IS NOT NULL`，票 148）。
    #[serde(default)]
    pub workspace_removed: bool,
    /// 本次已接受的用户输入（Turn）。
    pub input: String,
    pub status: RunStatus,
    /// Provider 输出（已脱敏）。执行中为至今已记录的流式输出（没有时为 None），结束后为最终输出。
    pub output: Option<String>,
    /// Trace 无法继续可靠记录时的原因；None 表示未发现记录缺口。
    pub trace_gap: Option<String>,
    #[ts(type = "number")]
    pub accepted_at: i64,
    #[ts(type = "number | null")]
    pub ended_at: Option<i64>,
    #[ts(type = "number")]
    pub model_request_count: i64,
    /// 用户的停止请求（票 59）；没有时为 None。与 `status` 分开：请求之后 Run 仍可能在收束，结束原因以实际为准。
    pub stop_request: Option<RunStopRequest>,
    /// 进程收束仍未确认的 ToolCall 数（票 59）：大于 0 时 Run 的停止未决，Workspace 写入占用保持。
    #[ts(type = "number")]
    pub unsettled_processes: i64,
    /// 尚未结束的暂停（票 58）；没有时为 None。与结束状态、待批审批与控制请求分别表达。
    pub pause: Option<Box<RunPause>>,
    /// 宿主重开后启动时把它结束的时刻（票 72）：上次退出时它仍未结束，原执行已随之结束，不能重连；需要继续时由用户
    /// 在该 Task 中发送，宿主创建新 Run。正常结束的 Run 为 None。
    #[ts(type = "number | null")]
    pub reconciled_at: Option<i64>,
    /// 本 Run 最后一次 Attempt 以无法连接上游结束（[`AttemptState::UpstreamUnreachable`]）。界面据此把模型阶段的失败
    /// 说成连不上模型服务，不去解析 Provider 转述的错误文本；错误原文仍在各 Attempt 记录里。
    pub last_attempt_unreachable: bool,
    /// 做过追踪内容清理的时刻（票 129）：对话、请求、流事件、回复、工具参数与结果、附件都已删除，只留骨架、用量
    /// 与费用。界面在原内容处显示「内容已清理」。没有清理过为 None。
    #[ts(type = "number | null")]
    pub content_cleared_at: Option<i64>,
    /// 本 Run 关联的追加 Turn 总数（票 173）。
    #[serde(default)]
    #[ts(type = "number")]
    pub followup_count: i64,
    /// 本 Run 尚未进入模型上下文（排队中／等待安全边界）的追加 Turn 数（票 173）。
    #[serde(default)]
    #[ts(type = "number")]
    pub pending_followup_count: i64,
}

/// Run 列表的一页（票 132）：新的在前；`next` 是读下一页时交回的位置，没有更早的 Run 时为 None。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RunPage {
    pub runs: Vec<RunSummary>,
    #[ts(type = "number | null")]
    pub next: Option<i64>,
}

/// 一次 Trace 导出的结果（票 131）：导出目录，导出的 Run 数，以及 manifest 缺口清单的条数。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TraceExport {
    pub directory: String,
    pub runs: usize,
    pub gaps: usize,
}

/// Run 列表上的选择（票 132），供清除与导出共用：选中的若干 Run，或当前 Workspace 里某时刻之前受理的全部 Run。
/// 后者由宿主按时刻求出 Run 集合，不靠界面翻完全部页。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RunSelection {
    Runs {
        run_ids: Vec<String>,
    },
    /// `before` 是毫秒时刻：受理时间早于它的 Run。
    Before {
        #[ts(type = "number")]
        before: i64,
    },
}

/// 追踪内容清理不处理的 Run 的原因（票 129）：先结束它。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum CleanupRefusal {
    /// 尚未结束。
    Running,
    /// 暂停中。
    Paused,
    /// 以下只挡彻底清除（票 130）：有已固定的批次。
    Pinned,
    /// 有待审阅的批次。
    PendingReview,
    /// 有冲突处理中的批次。
    Conflict,
    /// 有恢复中的批次。
    Restoring,
    /// 它启动的命令、开发服务器或后台作业仍在运行。
    ProcessesRunning,
    /// 已有结束时间，但进程组是否已收束尚未确认，也没有适用的用户解除。
    ProcessesUnconfirmed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SkippedRun {
    pub run_id: String,
    pub reason: CleanupRefusal,
}

/// 清理后仍被其他记录引用、因此仍在本机的一份附件（票 129）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SharedAttachment {
    pub run_id: String,
    /// 附件相对 Workspace 根目录的路径；没有单一路径时为 None。
    pub path: Option<String>,
}

/// 一次追踪内容清理的结果，或它的预演（确认框据此写明范围，票 129）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ContentCleanup {
    /// 本次清理（预演时为将要清理）的 Run。
    pub cleared: Vec<String>,
    /// 之前已经清理过、这次没有额外效果的 Run。
    pub already_cleared: Vec<String>,
    /// 不能清理而跳过的 Run 及原因。
    pub skipped: Vec<SkippedRun>,
    pub shared_attachments: Vec<SharedAttachment>,
    /// 仍可能含被清理原文的应用内副本（评审修复 D-2）：晚于其中最早一个 Run 的迁移前快照、失败材料与被替换库。
    /// 执行之后各自带结局；默认保留。
    pub copies: Vec<InAppCopy>,
    /// 未能核实副本时的原因（评审修复 D-2，同 [`TraceErasure::copies_unverified`]）。
    pub copies_unverified: Option<String>,
}

/// 仍含所选 Run 记录的一份应用内副本（票 130）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct InAppCopy {
    pub kind: InAppCopyKind,
    pub path: String,
    /// 副本建立的时刻（毫秒）。
    #[ts(type = "number")]
    pub saved_at: i64,
    /// 执行之后这份副本的结局；预演时为 None（评审修复 S-1）。
    pub outcome: Option<CopyOutcome>,
}

/// 用户在确认框里对应用内副本的选择（评审修复 S-1）：看见了哪些、勾选删除哪些（路径）。不在 `shown` 里的副本
/// 没有经过确认，执行时不删除。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CopyChoice {
    pub shown: Vec<String>,
    pub delete: Vec<String>,
}

/// 彻底清除提交之后一份应用内副本的结局（评审修复 S-1）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CopyOutcome {
    /// 用户勾选，已删除。
    Deleted,
    /// 用户没有勾选，保留。
    Kept,
    /// 确认框里没有它（之后才出现），没有经过用户确认，保留。
    NotConfirmed,
    /// 用户勾选，但没能删除；其余副本照常处理。
    Failed { reason: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum InAppCopyKind {
    /// `backups/` 下的迁移前快照。
    Snapshot,
    /// `backups/` 下保存快照失败留下的整库材料（`.db.partial`）。
    FailedSnapshot,
    /// `replaced/` 下快照恢复保留的被替换库。
    Replaced,
}

/// 一次追踪彻底清除的结果，或它的预演（票 130）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TraceErasure {
    /// 本次清除（预演时为将要清除）的 Run。
    pub erased: Vec<String>,
    /// 不能清除而跳过的 Run 及原因。
    pub skipped: Vec<SkippedRun>,
    /// 清除后仍被其他记录引用、因此仍在本机的附件。
    pub shared_attachments: Vec<SharedAttachment>,
    /// 仍含这些记录的应用内副本：晚于其中最早一个 Run 的迁移前快照与失败材料，以及被替换库。
    pub copies: Vec<InAppCopy>,
    /// 未能核实哪些副本仍含这些记录（读取副本目录失败）时的原因；列出的副本可能不全（评审修复 S-1）。
    pub copies_unverified: Option<String>,
}

/// 彻底清除留下的「历史缺口」（票 130）：只含范围与时间，不含金额与内容。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HistoryGap {
    pub workspace_id: String,
    /// 被清除的 Run 所属的 Task（其中一些可能已随之删除）。
    pub task_ids: Vec<String>,
    /// 被清除的 Run 中最早与最晚的受理时刻。
    #[ts(type = "number")]
    pub from: i64,
    #[ts(type = "number")]
    pub to: i64,
    #[ts(type = "number")]
    pub erased_at: i64,
}

/// 用户对一个 Run 的停止请求：请求事实与它实际让哪些东西停下分开记录。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RunStopRequest {
    #[ts(type = "number")]
    pub requested_at: i64,
    pub reason: String,
}

/// 宿主对一次停止请求的处理结果，附 Run 此刻的状态。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum StopAnswer {
    /// 停止已生效：不再派发新动作，正在收束在途的工作。
    Stopping { run: RunSummary },
    /// 此前已请求过停止；本次不再生效。
    Repeated { run: RunSummary },
    /// Run 已结束，没有可停止的执行。
    Ended { run: RunSummary },
}

/// 任务级停止中单个条目的资源类别（票 174）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum TaskStopItemKind {
    Run,
    QueuedRun,
    UnsettledProcess,
    BackgroundJob,
}

/// 任务级停止逐项报告中的单条结果（票 174；遵循「结果如实列出被跳过的对象」）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TaskStopItem {
    pub kind: TaskStopItemKind,
    pub id: String,
    pub label: String,
    pub reason: String,
}

/// 与该 Task 关联的独立后台作业摘要（票 174：`include_background_jobs == false` 时单列清单）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AssociatedBackgroundJob {
    pub job_id: String,
    pub instance_id: String,
    pub session_id: String,
    pub command: String,
    pub workspace_label: String,
    pub state: String,
    pub read_only_verified: bool,
}

/// `stop_task(task_id, include_background_jobs)` 的结构化逐项报告（票 174）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TaskStopReport {
    pub task_id: String,
    pub include_background_jobs: bool,
    pub stopped: Vec<TaskStopItem>,
    pub stopping: Vec<TaskStopItem>,
    pub cancelled_queued: Vec<TaskStopItem>,
    pub pending_unsettled: Vec<TaskStopItem>,
    pub skipped: Vec<TaskStopItem>,
    pub failed: Vec<TaskStopItem>,
    pub associated_background_jobs: Vec<AssociatedBackgroundJob>,
}

/// Run 的暂停（票 58、票 10「暂停、停止与控制范围」、票 172）。暂停只是不再开启新步骤：到达安全边界并结算批次后释放
/// 裸 `WriteLease`（有未收束进程、活跃服务／作业或结算失败时保留并注明原因），不表示 Run 已结束或资源已停止。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RunPause {
    /// 暂停已受理：宿主不再开启新步骤；在途的模型调用或命令尚未到达可继续边界。
    Pausing {
        pause_id: String,
        #[ts(type = "number")]
        requested_at: i64,
    },
    /// 已到达可继续边界：没有在途的模型调用或命令。待批的审批与已记录的结果都等用户明确继续。
    Paused {
        pause_id: String,
        #[ts(type = "number")]
        requested_at: i64,
        #[ts(type = "number")]
        paused_at: i64,
        /// 已释放 Workspace 写入归属的时刻；仍保留归属或历史记录未记载时为 None（票 172）。
        #[ts(type = "number | null")]
        #[serde(default)]
        lease_released_at: Option<i64>,
        /// 仍保留 Workspace 写入归属的原因（如结算失败、未收束进程、活跃服务或可写作业；票 172）。
        #[serde(default)]
        lease_hold_reason: Option<String>,
        /// 用户已请求继续、正在排队重新取得 Workspace 写入归属并核对磁盘变化（票 172）。
        #[serde(default)]
        resuming: bool,
    },
}

/// 用户对 Run 的控制请求（票 58）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RunControlKind {
    Pause,
    Resume,
}

/// 宿主对一次控制请求的处理结果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RunControlOutcome {
    /// 已生效：暂停已受理并阻止新步骤；或继续前的核对通过，原 Run 继续推进。
    Applied,
    /// 同一请求此前已生效（同一幂等键的暂停、已有未结束的暂停、已继续过的暂停）：本次不再生效。
    Repeated,
    /// 未生效：Run 不在可暂停的执行中，或继续前的核对未通过（暂停保持）。
    Refused { detail: String },
    /// 原执行不能继续（Run 已结束、记录缺口、Gateway 或 Provider 版本已变）：须以新 Run 重建；宿主不会自动创建
    /// 新 Run 或重放动作。
    NeedsRebuild { detail: String },
}

/// 一次已记录的控制请求与其结果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RunControlView {
    pub kind: RunControlKind,
    /// 作用的暂停；没有可作用的暂停时为 None。
    pub pause_id: Option<String>,
    #[ts(type = "number")]
    pub requested_at: i64,
    pub outcome: RunControlOutcome,
}

/// 宿主对一次控制请求的答复：结果与 Run 此刻的状态。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RunControlAnswer {
    pub outcome: RunControlOutcome,
    pub run: RunSummary,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RunStatus {
    /// 已在核心库登记，尚未收到 Provider 开始执行。
    Accepted,
    Running,
    Completed,
    Failed {
        stage: RunFailureStage,
        detail: String,
    },
    Aborted {
        detail: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RunFailureStage {
    /// 无法把 Run 交给 Gateway。
    Dispatch,
    /// Gateway 在 Run 结束前断开。
    Gateway,
    /// Provider adapter 失败。
    Adapter,
    /// Provider 报告模型调用失败。
    Model,
}

/// Run 的详情：Provider Binding、逐次模型调用与 ToolCall，全部从核心库读取。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RunDetail {
    pub run: RunSummary,
    pub binding: ProviderBinding,
    pub model_requests: Vec<ModelRequestView>,
    pub tool_calls: Vec<ToolCallView>,
    /// 本 Run 建立过的 Change Batch，按建立顺序。
    pub change_batches: Vec<ChangeBatchView>,
    /// 触发本 Run 的 Turn 及其上下文记录。
    pub turn: TurnView,
    /// 本 Run 的越界审批（票 57），按请求顺序。
    pub approvals: Vec<ApprovalView>,
    /// 本 Run 收到的暂停／继续请求及其结果（票 58），按请求顺序；重复与迟到的请求也在内。
    pub controls: Vec<RunControlView>,
    /// 本 Run 的在途追加 Turn（票 173），按 `seq_in_run` 顺序。
    #[serde(default)]
    pub followups: Vec<RunFollowUpView>,
}

/// 一个 Turn 的来源与上下文（票 60、票 11「用户输入与准备」）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TurnView {
    pub id: String,
    /// 发送前未保存门控的选择（票 51）；发送时没有未保存缓冲为 None。
    pub gate_choice: Option<GateChoice>,
    /// Run 开始时加载的说明文件、读取的项目清单与用户加入的附件，按准备顺序。None 表示该 Turn 受理时
    /// 没有记录上下文（早于票 60 的 Run：只交出了输入本身）。
    pub context: Option<Vec<ContextItem>>,
}

/// 一项上下文记录：从哪里来、依据的文件版本，以及实际交给模型的内容或没有交出的原因。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ContextItem {
    /// 在本 Turn 上下文中的序号，从 1 开始。
    #[ts(type = "number")]
    pub ordinal: i64,
    pub role: ContextRole,
    /// 本项上下文的来源 Workspace ID（票 148）；早于票 148 的旧记录或无单一 Workspace 来源时为 None。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub workspace_id: Option<String>,
    /// 本项上下文的来源 Workspace 展示名称（末级目录名，票 148）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub workspace_label: Option<String>,
    /// 相对来源 Workspace 根目录的路径；项目事实与全局指令没有工作目录路径，为 None。
    pub path: Option<String>,
    /// 选区的行范围（含两端）；整个文件为 None。
    pub lines: Option<LineRange>,
    /// 读取时的磁盘版本；没有读到文件时为 None。
    pub version: Option<FileVersion>,
    pub state: ContextState,
    /// 按路径触发本项上下文的工作目录相对路径（如规则文件按路径命中时的触发路径，票 155 建表预留）；无触发路径或历史记录为 None。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub trigger_path: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ContextRole {
    /// 应用顶层全局指令（跨所有项目生效，严格先于目标 Workspace 根说明文件注入，票 155）。
    GlobalInstructions,
    /// Workspace 根说明文件（`AGENTS.md`，没有时为 `CLAUDE.md`）。
    InstructionFile,
    /// Workspace 规则文件（`.durio/rules/*.md`，结构由票 155 预留、解析与注入由票 156 承接）。
    RuleFile,
    /// 为命令发现与包管理器选择读取的项目清单（`package.json`、锁文件），只读取、不执行。
    ProjectManifest,
    /// 宿主从项目清单得出、交给模型的项目事实。
    ProjectFacts,
    /// 用户加入这一 Turn 的文件或选区。
    Attachment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LineRange {
    pub start: u32,
    pub end: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ContextState {
    /// 交给了模型：`snapshot` 是实际交出内容的 Blob（之后文件怎么变都不改写它），`truncated` 表示按注入上限截断。
    Sent {
        snapshot: String,
        #[ts(type = "number")]
        bytes: i64,
        truncated: bool,
    },
    /// 读取了（用于得出项目事实），内容本身没有交给模型。
    Read,
    /// 存在但按规则没有加载，例如已有 `AGENTS.md` 时的 `CLAUDE.md`。
    NotLoaded { reason: String },
    /// Workspace 根目录没有这个文件。
    Absent,
    /// 应当读取但没能读到：明确的上下文缺口。
    Missing { reason: String },
}

/// Run 接受时固定的 Provider Binding 与模型路径。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ProviderBinding {
    /// Run 冻结的模型服务身份；旧记录只从持久设置修订回填。开发接缝或无依据的旧记录为空。
    #[serde(default)]
    #[ts(type = "number | null")]
    pub service_id: Option<i64>,
    pub agent_provider: String,
    pub sdk_package: String,
    pub sdk_version: String,
    pub adapter_version: String,
    pub model_service: String,
    pub model_id: String,
    pub protocol: String,
    pub upstream_base_url: String,
    /// Provider 实际使用的中继端点（不含 token）。
    pub relay_endpoint: String,
    /// 受理时实际使用的凭证来源描述（不含值）；早于票 69 的 Run 没有记录，为空（缺失）。
    pub credential_source: Option<String>,
    /// 受理时选用的来源（开发接缝或设置修订，票 70）：本 Run 之后的每次发送都按它冻结的地址、模型与凭证引用；
    /// 早于票 70 的 Run 没有记录，为空。
    pub model_source: Option<ModelSource>,
    /// 受理时交给 Provider 的参数与限制（票 70）；早于票 70 的 Run 没有记录，为空。
    pub parameters: Option<ModelParameters>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ModelRequestView {
    pub id: String,
    /// 本 Run 内第几次模型调用，从 1 开始。
    #[ts(type = "number")]
    pub seq: i64,
    pub attempts: Vec<AttemptView>,
    /// 本次请求首次把哪些 ToolCall 的结果交给模型（来源 ToolCall）；按请求原文里的工具调用标识关联。
    pub source_tool_call_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AttemptView {
    pub id: String,
    #[ts(type = "number")]
    pub attempt_no: i64,
    pub method: String,
    /// 上游请求路径（相对上游 base URL）。
    pub path: String,
    pub state: AttemptState,
    #[ts(type = "number")]
    pub recorded_at: i64,
    #[ts(type = "number | null")]
    pub sent_at: Option<i64>,
    /// 宿主实际发送时使用的非秘密凭证观察版本。旧尝试或未发送时为空。
    pub credential_version: Option<String>,
    /// 宿主登记发送时已提交的价格簿修订号。旧尝试或未发送时为空。
    #[ts(type = "number | null")]
    pub price_book_revision: Option<i64>,
    pub http_status: Option<u16>,
    #[ts(type = "number | null")]
    pub ended_at: Option<i64>,
    /// 服务商返回的 usage：最终报告与之前的累计快照分开保留。
    pub usage: AttemptUsage,
    /// 错误摘要（已脱敏）；完整错误体在响应记录里。
    pub error: Option<String>,
    /// 是否已保存响应记录（请求记录总在 Attempt 登记前保存）。
    pub has_response_record: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum AttemptState {
    /// 请求记录已保存，尚未得到结果。
    InFlight,
    /// HTTP 2xx，且事件流以 `response.completed` 结束，或非流式正文是 `status` 为 `completed` 的完整 Responses 结果。
    Completed,
    /// 上游以 `response.failed`／`response.incomplete` 结束：协议上已终止，但不是成功完成。
    UpstreamFailed,
    /// 上游返回非 2xx 的 HTTP 状态（含重定向）。
    HttpError,
    /// 响应在终止事件（事件流）或完整结果正文（非流式）之前结束，不论连接是否正常关闭。
    StreamInterrupted,
    /// 无法连接上游。
    UpstreamUnreachable,
    /// 票 71：宿主退出时仍在进行（中继随宿主进程结束），结束事实、响应与 usage 均未记录。不推定上游是否收到请求
    /// 或是否计费；重开后启动时由上次进程留下的进行中 Attempt 记成。
    Unrecorded,
}

/// 一次 Attempt 收到的服务商 usage。两项都为 None 表示服务商没有返回任何 usage（不是 0）。
///
/// 最终报告与累计快照是同一测量的不同版本，不相加：某字段以最终报告为准，最终报告未携带该字段时
/// 快照里的已知值仍然有效，但不是最终值。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AttemptUsage {
    /// 最终报告：事件流终止事件或完整响应正文里的 usage。None 表示最终用量未知（未返回，或响应未完整结束）。
    pub final_report: Option<ReportedUsage>,
    /// 最终报告之外的累计快照（如 `response.in_progress`），按收到顺序逐字段合并：
    /// 后到的值覆盖先到的，未携带的字段保留先前的已知值。None 表示没有快照。
    pub snapshot: Option<ReportedUsage>,
    /// 票 71：首个终止事件之后才到的 usage（含重复的终止事件），未采用：不改写最终报告、不参与汇总。原值是各次报告
    /// `[{"source": …, "usage": …}]`，按收到顺序；与最终报告逐字段相同的不计入。计数为其中最后一次报告自身的字段
    /// （不与最终报告或彼此合并）。None 表示没有迟到报告。
    pub late: Option<ReportedUsage>,
}

/// 服务商报告的 usage：原值与来源一并保留。单个字段为 None 表示服务商未返回该字段，不是 0。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReportedUsage {
    /// 服务商原始 usage（已脱敏）：最终报告为 usage JSON 原文；累计快照为参与合并的各次报告
    /// `[{"source": …, "usage": …}]`，按收到顺序。
    pub raw: String,
    /// 取值来源：最终报告为 `response.completed` 等终止事件或 `response body`（非流式响应）；
    /// 累计快照为最后一次快照的事件名。
    pub source: String,
    #[ts(type = "number | null")]
    pub input_tokens: Option<i64>,
    #[ts(type = "number | null")]
    pub cached_input_tokens: Option<i64>,
    #[ts(type = "number | null")]
    pub output_tokens: Option<i64>,
    #[ts(type = "number | null")]
    pub reasoning_tokens: Option<i64>,
    #[ts(type = "number | null")]
    pub total_tokens: Option<i64>,
}

/// 一次 Attempt 的原始记录，从 Blob 库读取。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AttemptRecords {
    pub request: Option<RequestRecord>,
    pub response: Option<ResponseRecord>,
}

/// Provider 发给中继的应用协议请求（已脱敏）。中继转发时只替换认证头。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RequestRecord {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    /// 请求正文原文（UTF-8；已知秘密已替换为 `[REDACTED]`）。
    pub body: String,
}

/// 上游的应用协议响应（已脱敏）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ResponseRecord {
    pub status: Option<u16>,
    pub headers: Vec<(String, String)>,
    /// SSE 事件，按收到的顺序。
    pub events: Vec<StreamEvent>,
    /// 非 SSE 响应的正文（例如 JSON 错误体）。
    pub body: Option<String>,
    /// 传输层错误描述（连接失败、流中断）。
    pub transport_error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StreamEvent {
    #[ts(type = "number")]
    pub seq: u64,
    /// 中继收到该事件的 UTC 毫秒。
    #[ts(type = "number")]
    pub received_at: i64,
    pub event: Option<String>,
    pub data: String,
}

/// 命令授权中默认范围之外的一项资源及其来源（票 08「执行授权」、票 57）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GrantedAccess {
    /// 实际路径（已解析链接）。
    pub path: String,
    pub action: AccessAction,
    pub source: AccessSource,
}

/// 补充授权的来源：本 Run 内的一次批准（临时，只在该 Run 有效）、该 Workspace 保存的规则（已重验），或一个
/// Background Job 自己的授权（票 66：用户接管服务时确认，不随来源 Run 到期）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AccessSource {
    Approval {
        approval_id: String,
    },
    Rule {
        #[ts(type = "number")]
        rule_id: i64,
        /// 使用时该 Workspace 规则集的版本。
        #[ts(type = "number")]
        rule_version: i64,
    },
    Job {
        job_id: String,
    },
}

/// 一次越界审批（票 08、票 20、票 57）：绑定一个具体 ToolCall 的实际资源、动作、用途、Run、期限与规则版本。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalView {
    pub id: String,
    pub run_id: String,
    pub tool_call_id: String,
    /// 待批的命令（已脱敏）。
    pub command: String,
    /// 超出有效授权、需要批准的资源。
    pub resources: Vec<ApprovalResource>,
    /// 模型给出的用途说明（已脱敏），只作展示，不构成授权。
    pub purpose: String,
    /// 请求时该 Workspace 规则集的版本。
    #[ts(type = "number")]
    pub rule_version: i64,
    #[ts(type = "number")]
    pub requested_at: i64,
    /// 期限：到时没有答复即超时，原操作不执行。
    #[ts(type = "number")]
    pub expires_at: i64,
    pub state: ApprovalState,
}

/// 待批的一项资源：命令声明的路径与宿主解析出的实际路径。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalResource {
    pub requested: String,
    /// 实际路径（已解析链接）；批准作用于它，执行前再核对仍是同一对象。
    pub resolved: String,
    pub action: AccessAction,
}

/// 审批的真实状态。`approved` 只说明用户批准了；原操作是否执行看对应 ToolCall。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ApprovalState {
    /// 等待用户答复。
    Pending,
    Approved {
        #[ts(type = "number")]
        decided_at: i64,
        /// 用户同时显式选择了保存为 Workspace 规则。
        saved_as_rule: bool,
    },
    Denied {
        #[ts(type = "number")]
        decided_at: i64,
    },
    /// 期限内没有答复。
    Expired {
        #[ts(type = "number")]
        ended_at: i64,
    },
    /// 用户撤销了此前的批准（票 59）：之后的命令不再获得这些资源，依赖它的在途命令被停止。
    Revoked {
        #[ts(type = "number")]
        decided_at: i64,
        #[ts(type = "number")]
        revoked_at: i64,
    },
    /// 原操作已不在等待（Provider 取消、Run 结束或停止、宿主重启）：之后的答复不再生效。
    Stale {
        #[ts(type = "number")]
        ended_at: i64,
        detail: String,
    },
}

/// 用户对一次审批的答复。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ApprovalDecision {
    /// 批准：只在本 Run 有效；`save_as_rule` 时同时保存为 Workspace 规则，之后的 Run 按实际资源重验后复用。
    Approve {
        save_as_rule: bool,
    },
    Deny,
}

/// 宿主对一次答复的处理结果，附审批此刻的状态。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ApprovalAnswer {
    /// 本次答复已记录并生效。
    Applied { approval: ApprovalView },
    /// 同一答复此前已生效；本次不再生效（不重复执行）。
    Repeated { approval: ApprovalView },
    /// 审批已有其他结局（另一答复、超时或过时），本次答复不生效。
    Refused { approval: ApprovalView },
}

/// 一个 Workspace 保存的权限规则（票 08 Workspace Permission Rule）与规则集版本。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceRules {
    /// 规则集版本：每次保存加一；没有规则时为 0。
    #[ts(type = "number")]
    pub version: i64,
    pub rules: Vec<WorkspaceRuleView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceRuleView {
    #[ts(type = "number")]
    pub id: i64,
    /// 保存时的实际路径。
    pub path: String,
    pub action: AccessAction,
    pub purpose: String,
    /// 来自哪次批准；来源审批已彻底清除时为 None（票 130）。
    pub approval_id: Option<String>,
    #[ts(type = "number")]
    pub saved_at: i64,
    /// 此刻按实际资源重验的结果：不通过时为原因（规则不生效）。
    pub problem: Option<String>,
    /// 停用时为原因：停用的规则不参与审批匹配，由用户逐条重新启用（票 116）。
    pub disabled: Option<RuleDisabled>,
}

/// 规则为何停用。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RuleDisabled {
    /// 快照恢复后一律停用：快照之后撤销过的权限不随恢复悄悄生效（票 19「撤销不随恢复回退」）。
    SnapshotRestore,
}

/// 一次 shell ToolCall（Host Tool Execution），从核心库读取。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ToolCallView {
    pub id: String,
    /// 本 Run 内第几次 ToolCall，从 1 开始。
    #[ts(type = "number")]
    pub seq: i64,
    /// Provider SDK 的工具调用标识。
    pub provider_call_id: String,
    /// 模型协议里的工具调用标识（Responses 的 `call_id`）。
    pub model_call_id: String,
    pub tool: String,
    /// 实际参数：要执行的命令（已脱敏）。
    pub command: String,
    pub workspace_root: String,
    /// 实际执行者，目前只有 `executionSupervisor`。
    pub executor: String,
    /// 执行该命令的执行监督器进程；未能启动监督器时为 None。
    pub supervisor_pid: Option<u32>,
    /// 宿主为该命令下发的有效授权（Seatbelt profile 的依据）；命令未交给监督器时为 None。
    pub grant: Option<ExecutionGrant>,
    /// 授权中默认范围之外的部分及其来源（本 Run 的批准或 Workspace 规则，票 57）；没有时为空。
    pub access: Vec<GrantedAccess>,
    /// 提出该调用的模型调用（其响应记录里有这个 `model_call_id`）。
    pub proposed_by: String,
    /// 首次把结果交给模型的模型调用；尚未交给模型时为 None。
    pub result_request_id: Option<String>,
    pub state: ToolCallState,
    /// Provider 是否请求过停止。与 `state` 的实际结局分开：请求停止后命令仍可能自然退出。
    pub stop_requested: bool,
    /// 宿主为何要求停止它（用户停止 Run、撤销授权、Run 结束或 Gateway 断开，票 59）；没有时为 None。
    /// 同样与实际结局分开。
    pub host_stop: Option<String>,
    /// 命令进程组的组长（其 pid 即组号）；命令没有启动或身份不明时为 None。
    pub process_leader: Option<u32>,
    /// 命令进程组的收束结果；命令没有交给监督器时为 None。
    pub collection: Option<ProcessCollection>,
    /// 72-A 用户确认释放；与原 OS 收束记录和命令结局分开。旧记录无此项。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub user_release: Option<crate::recovery::UserProcessRelease>,
    /// 该 ToolCall 期间观察到的 Git 效果；旧记录、非 Git Workspace 或尚未派发时没有。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub git_effects: Option<crate::git_effects::ToolGitEffects>,
    #[ts(type = "number")]
    pub requested_at: i64,
    #[ts(type = "number | null")]
    pub ended_at: Option<i64>,
    /// 完整输出的字节数（已保存时）。
    #[ts(type = "number | null")]
    pub output_bytes: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ToolCallState {
    /// 已登记，命令执行中或等待执行监督器。
    Running,
    /// 命令已结束；非 0 是命令失败，不因 Provider 之后的回复改记为成功。被信号终止时 `signal`
    /// 为信号值，`exit_code` 按 shell 惯例为 128＋信号值（交给 Provider 的也是这个值）。
    Exited { exit_code: i32, signal: Option<i32> },
    /// 命令未执行（例如执行监督器不可用、派发前已被取消或 Run 已停止）。
    NotStarted { detail: String },
    /// 命令已交给执行监督器，但结果未知（例如监督器断开，或迁移前未保存退出事实的记录）；不会自动重新执行。
    Unknown { detail: String },
}

/// 一次 ToolCall 的完整结果与实际交给模型的结果视图，分别读取。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ToolCallRecords {
    /// 完整输出（合并的 stdout／stderr，已脱敏），从 Blob 库读取；没有或缺失时为 None。
    pub output: Option<String>,
    /// 模型实际收到的结果：取自首次携带该结果的模型请求原文。
    pub model_view: Option<ModelViewRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ModelViewRecord {
    pub model_request_id: String,
    pub attempt_id: String,
    /// 请求原文里该调用的 `function_call_output.output`（Provider 可能已截断或附加状态）。
    pub output: String,
}

/// 一个 Change Batch（票 09、票 53）：Run 取得 Workspace 写入归属后、首次受管写入前建立，
/// 基线是写入前的代码检查点。从核心库读取。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ChangeBatchView {
    pub id: String,
    /// 本 Run 内第几个批次，从 1 开始。
    #[ts(type = "number")]
    pub seq: i64,
    pub workspace_id: String,
    pub state: ChangeBatchState,
    #[ts(type = "number")]
    pub opened_at: i64,
    /// 不再持有写入归属的时间：基线不完整而阻止，或写入者已收束。
    #[ts(type = "number | null")]
    pub ended_at: Option<i64>,
    /// 写入前基线；捕获尚未完成（或进程在捕获中退出）时为 None。
    pub baseline: Option<BaselineView>,
    /// 用户固定了这个批次：它的检查点不参与保留规则（票 127）。
    pub pinned: bool,
    /// 检查点（基线与结果的文件内容引用）按保留规则清理的时间；None 为完好。
    #[ts(type = "number | null")]
    pub checkpoint_cleared_at: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ChangeBatchState {
    /// 已登记、持有写入归属，正在捕获基线；尚未写入。
    Capturing,
    /// 基线完整，持有写入归属：本批次的写入可以进行。
    Open,
    /// 基线不完整（见缺口）：没有开始写入，写入归属已释放。
    Blocked,
    /// 写入者已收束（Run 结束），写入归属已释放。
    Released,
}

/// 写入前基线：一个代码检查点（文件版本集合）及其保护范围。不宣称所有文件是同一物理瞬间的原子快照。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BaselineView {
    /// 基线版本：代码检查点的身份。
    pub checkpoint_id: String,
    /// 捕获时的 Workspace 根目录（真实路径）。
    pub root_path: String,
    #[ts(type = "number")]
    pub captured_at: i64,
    /// 捕获时的分支与 HEAD；非 Git、读取失败或旧记录为空。
    pub git_capture: Option<crate::git::GitCapture>,
    #[ts(type = "number")]
    pub files: i64,
    #[ts(type = "number")]
    pub directories: i64,
    #[ts(type = "number")]
    pub symlinks: i64,
    /// 已保护文件内容的总字节数。
    #[ts(type = "number")]
    pub bytes: i64,
    /// 按规则排除在保护范围外、恢复时不会还原的路径。
    pub exclusions: Vec<ProtectionExclusion>,
    /// 范围内没能准确保护的路径；有任何一项，基线即不完整。
    pub gaps: Vec<ProtectionGap>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ProtectionExclusion {
    /// 相对 Workspace 根目录的路径（`/` 分隔）。
    pub path: String,
    pub rule: ExclusionRule,
}

/// 排除规则。只按这两条排除；ignore 规则不使内容被排除。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ExclusionRule {
    /// `.git`：Git 元数据不进代码检查点，由 Git 操作另行处理；代码回退不改动它。
    GitMetadata,
    /// `node_modules`：依赖安装目录，可由包管理器重新生成；不保护，恢复时不会还原其中内容。
    Dependencies,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ProtectionGap {
    /// 相对 Workspace 根目录的路径（`/` 分隔；根目录为 `.`）；已知秘密已替换为 `[REDACTED]`。
    pub path: String,
    pub reason: GapReason,
}

/// 范围内的一项为什么没能准确保护。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum GapReason {
    /// 读取失败；`detail` 是操作系统给出的原始错误。
    Unreadable { detail: String },
    /// 捕获期间被改动、替换、新增或删除：读到的内容不能确认是同一个版本。
    ChangedDuringCapture,
    /// 超过单文件上限，没有保存内容。
    TooLarge {
        #[ts(type = "number")]
        bytes: u64,
        #[ts(type = "number")]
        limit: u64,
    },
    /// 不支持的特殊文件（socket、fifo、设备）。
    SpecialFile { file_type: String },
    /// 名称不是 UTF-8，无法准确记录路径。
    NonUtf8Name,
    /// 内容、路径或链接目标含宿主已知的秘密：原样保存会把秘密写入 Blob 库，脱敏后保存又不是原版本，
    /// 两者不能同时满足，所以不保存。
    SecretContent,
}

/// 文件对象在某一时刻的版本（票 09、票 62）。文件按内容摘要与大小，链接按目标原文；权限位与修改时间不在其中。
/// 接受还要核对展示时的对象身份。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ObjectVersion {
    File {
        sha256: String,
        #[ts(type = "number")]
        size: u64,
    },
    Directory,
    Symlink {
        target: String,
    },
    /// 该路径上没有对象。
    Absent,
}

/// 此刻磁盘上的对象：读到的版本，或读不到（版本未知）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum DiskObject {
    Read { version: ObjectVersion },
    Unreadable { detail: String },
}

/// 批次的一项改动：写入前基线与批次结果（写入者收束时捕获的磁盘）比较得出，不据文件事件或命令推测。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ChangeKind {
    Created,
    Modified,
    Deleted,
    /// 基线中的 `from` 已不在，内容完全相同的文件出现在本路径；只在一一对应时这样判断，否则分别记为删除与创建。
    Renamed {
        from: String,
    },
    /// 收束时没能确认这一项的结果版本（见原因），不能接受。
    Unconfirmed {
        reason: GapReason,
    },
}

/// 混合来源的标示。没有标示的改动是批次期间观察到的改动（不据此断言出自 Agent）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ChangeSource {
    /// 批次期间或之后，用户在 durio 中保存过这个文件（宿主的保存记录）。
    IncludesYourEdits,
    /// 批次结果之后内容又变了，没有记录说明是谁改的。
    AttributionUncertain,
    /// 现在的内容是用户在 durio 中拒绝改动、恢复写入的（票 63）。
    Restored,
    /// 不在这个批次 Agent 实际交出的写入范围内（例如精确的文件写入之外、批次期间的另存或其他程序的改动）：
    /// 只是批次期间观察到的改动，整批恢复不动它。
    OutsideAgentReach,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum AcceptScope {
    /// 逐文件接受。
    File,
    /// 整批接受。
    Batch,
}

/// 一次改动接受（Change Acceptance）：确认保留某个已落盘版本的审阅决定。不是命令受理、Run 结束、Verification
/// 或写入事实。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Acceptance {
    pub version: ObjectVersion,
    pub scope: AcceptScope,
    #[ts(type = "number")]
    pub accepted_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ReviewState {
    /// 待审阅。`superseded` 是无法用于当前磁盘对象及版本的最近一次接受。
    Pending { superseded: Option<Acceptance> },
    /// 此刻磁盘上的对象及版本已被接受。
    Accepted { acceptance: Acceptance },
}

/// 重命名的原路径及其此刻的磁盘对象。身份与版本来自同次读取。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReviewRenameSource {
    pub path: String,
    pub current: DiskObject,
    pub object_identity: Option<String>,
}

/// 审阅中的一个文件。重命名也展示原路径的当前状态。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReviewFile {
    /// 相对 Workspace 根目录的路径（`/` 分隔）。
    pub path: String,
    pub change: ChangeKind,
    /// 写入前基线中的版本（重命名时是 `from` 的版本）。
    pub baseline: ObjectVersion,
    /// 写入者收束时的版本；没能确认时为 None。
    pub result: Option<ObjectVersion>,
    /// 此刻磁盘上的版本。对象身份与它一同读取，缺失或读不到时身份为 None。
    pub current: DiskObject,
    pub current_object_identity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rename_source: Option<ReviewRenameSource>,
    pub sources: Vec<ChangeSource>,
    pub review: ReviewState,
}

/// 写入者收束后记下的批次结果：一个与基线同一保护范围的代码检查点。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BatchResult {
    pub checkpoint_id: String,
    #[ts(type = "number")]
    pub captured_at: i64,
}

/// 一个可审阅的 Change Batch（基线完整、已开始写入）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BatchReview {
    pub batch_id: String,
    pub run_id: String,
    /// 所属 Workspace ID（票 147）；单个 Change Batch 始终只属于一个 Workspace。
    pub workspace_id: String,
    /// 所属 Workspace 的可读名称（末级目录名；票 147）。
    pub workspace_label: String,
    /// 所属 Workspace 是否已从项目软移除（票 147）；已移除时仅可审阅、禁用恢复写入。
    pub workspace_removed: bool,
    /// 是否因重新定位到不同目录对象而转为只读审阅、禁用自动写回恢复（票 145／147、Q3 裁定）。
    pub relocation_read_only: bool,
    /// `relocation_read_only` 为 true 时的诚实原因说明；否则为 None。
    pub relocation_read_only_reason: Option<String>,
    #[ts(type = "number")]
    pub seq: i64,
    pub state: ChangeBatchState,
    #[ts(type = "number")]
    pub opened_at: i64,
    /// 写入前基线（代码检查点）的身份。
    pub baseline_id: String,
    /// Workspace 根目录（真实路径；同对象重新定位后为新路径）。
    pub root_path: String,
    /// None：写入者仍持有写入归属，或结果没能记下；此时没有可审阅的改动。
    pub result: Option<BatchResult>,
    pub files: Vec<ReviewFile>,
    /// 对这个批次的恢复，按请求先后（票 63）。
    pub restores: Vec<RestoreRecord>,
    /// 检查点按保留规则清理的时间（票 127）：清理后没有可审阅的改动，也不能恢复。
    #[ts(type = "number | null")]
    pub checkpoint_cleared_at: Option<i64>,
}

/// Inline Diff 的一侧。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum DiffSide {
    /// 文本内容及其版本；不存在的对象是空文本、版本为 `absent`。
    Text {
        version: ObjectVersion,
        text: String,
    },
    /// 不按文本比较，只比较版本。
    NotText {
        version: ObjectVersion,
        reason: NotTextReason,
    },
    Unreadable {
        detail: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum NotTextReason {
    /// 目录或链接。
    NotAFile,
    /// 不是 UTF-8 文本（按完整文件审阅）。
    Binary,
    /// 超过 Inline Diff 的大小上限。
    TooLarge,
}

/// 批次中一个文件的 Inline Diff：写入前基线对此刻磁盘上的内容。不涉及 Git 的 HEAD 或 index。
/// 当前对象身份与 Diff 一同读取，缺失或读不到时为 None。重命名也展示原路径的当前状态。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FileDiff {
    pub batch_id: String,
    pub path: String,
    /// 基线一侧（重命名时是原路径的基线内容）。
    pub baseline: DiffSide,
    pub current: DiffSide,
    pub current_object_identity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rename_source: Option<ReviewRenameSource>,
}

/// 所展示的重命名原路径及其已读到的版本与对象身份。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ShownRenameSource {
    pub path: String,
    pub version: ObjectVersion,
    pub object_identity: Option<String>,
}

/// 界面展示、用户据此接受的对象及版本。
/// 宿主给出的对象身份是不透明的。缺失身份时只能核实对象确实不存在。重命名须同时提交所展示的原路径版本。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ShownFile {
    pub path: String,
    pub version: ObjectVersion,
    #[serde(default)]
    pub object_identity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rename_source: Option<ShownRenameSource>,
}

/// 接受展示中的版本：逐文件（一个文件）或整批（批次的全部改动）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AcceptChanges {
    pub batch_id: String,
    pub scope: AcceptScope,
    pub files: Vec<ShownFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AcceptOutcome {
    /// 已记录：每个文件绑定其展示的对象及版本。
    Accepted {
        #[ts(type = "number")]
        accepted_at: i64,
    },
    /// 展示的视图已过时（对象或版本已变，或整批接受时漏了改动）：什么都没有记录，应刷新后重新审阅。
    Stale {
        files: Vec<StaleFile>,
    },
    Refused {
        reason: AcceptRefusal,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StaleFile {
    pub path: String,
    /// 请求中展示的版本；该路径未在接受视图展示时为 None。
    pub shown: Option<ObjectVersion>,
    pub now: DiskObject,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AcceptRefusal {
    UnknownBatch,
    /// 写入者尚未收束（或结果没能记下）：还没有可审阅的已落盘版本。
    NotSettled,
    NotInBatch {
        path: String,
    },
    /// 结果版本没能确认的改动不能接受。
    Unconfirmed {
        path: String,
    },
    /// 请求里没有文件，或逐文件接受不止一个文件。
    InvalidRequest,
}

/// 拒绝改动（票 63）：把批次中的改动恢复为写入前基线中的版本。拒绝就是恢复请求：先核实写入者已收束，再预检
/// 每一项此刻的对象、版本、权限与恢复材料；只恢复选定的改动，不把 Workspace 整体回滚到某个目录快照。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RestoreChanges {
    pub batch_id: String,
    /// 逐文件（`paths` 恰好一项）或整批（批次的全部改动，`paths` 为空）。
    pub scope: AcceptScope,
    pub paths: Vec<String>,
    pub on_conflict: ConflictChoice,
}

/// 预检发现冲突时怎么办。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ConflictChoice {
    /// 默认：任一项冲突即整批暂缓，什么都不写。
    HoldBatch,
    /// 用户明确选择：只恢复无冲突项，冲突项保持原样。
    CleanOnly,
}

/// 一项改动不能安全恢复的原因。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RestoreConflict {
    /// 批次结果之后这里又有了改动（或读不到）：恢复会覆盖它。
    ChangedSince { now: DiskObject },
    /// 要恢复到的路径（重命名的原路径）已被后来的对象占用。
    Occupied { path: String, now: DiskObject },
    /// 恢复材料（基线内容）缺失或与登记的内容标识不符。
    MaterialMissing { detail: String },
    /// 批次结果没能确认这一项，不知道恢复会覆盖什么。
    Unconfirmed { reason: GapReason },
    /// 内容仍是批次结果，但路径上的对象在批次之后被替换过，且恢复要删除、移走它或它不是普通文件：处置的不是批次
    /// 写出的那个对象。
    Replaced,
    /// 上级目录不存在（也不在本次恢复中）。
    ParentMissing { path: String },
    /// 上级目录不可写。
    NotWritable { path: String },
    /// 要删除的新建目录里还有不在本次恢复中的内容。
    DirectoryNotEmpty,
    /// 这一项在 Agent 的写入范围内，批次期间也有用户的保存或文件操作（或其结果没能记下）：来源混合，恢复会丢掉
    /// 用户写入的内容。
    MixedSource,
}

/// 一项改动的恢复结局（按实际磁盘核对）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RestoreItemOutcome {
    /// 已恢复为基线版本。`replaced`：该路径上的对象在批次之后被替换过（内容仍是批次结果，例如切换分支再切回），
    /// 恢复照常执行；旧记录没有此字段，读作 false。
    Restored {
        #[serde(default)]
        replaced: bool,
    },
    /// 没有写入：整批暂缓。
    Untouched { detail: String },
    /// 写入失败（例如磁盘已满），磁盘仍是恢复前的版本（票 120，2026-11-26 用户裁定）。
    Failed { detail: String },
    /// 冲突，没有写入。
    Conflict { conflict: RestoreConflict },
    /// 写入中失败，磁盘既不是恢复前也不是基线版本，或没能核对：需要重新审阅。
    Unknown { detail: String },
    /// 保留：不在 Agent 写入范围内，只是批次期间观察到的改动。整批恢复不写它，它不算已恢复，也不阻塞整批。
    OutsideAgentReach,
}

/// 恢复中的一项改动。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RestoreItem {
    pub path: String,
    pub change: ChangeKind,
    /// 要恢复到的基线版本（重命名时是原路径上的版本，本路径恢复为不存在）。
    pub target: ObjectVersion,
    /// 恢复前依据：预检时此刻磁盘上的对象（内容在批次结果检查点中）。
    pub before: DiskObject,
    /// None：开始恢复后没有记下这一项的结局（例如进程中断），实际效果未知。
    pub outcome: Option<RestoreItemOutcome>,
}

/// 一次恢复的整体状态，按各项结局得出；部分恢复不显示为整批成功。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RestoreState {
    /// 有冲突，按默认整批暂缓：什么都没有写。
    Held,
    /// 每一项都已恢复。
    Restored,
    /// 只有部分项恢复（其余冲突、未动或未知）。
    Partial,
    /// 没有任何一项恢复。
    NothingRestored,
    /// 开始后没有记下结束：进程中断，没有结局的项效果未知。
    Interrupted,
}

/// 一次恢复的记录。恢复不删除或改写批次、接受、Trace 等历史。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RestoreRecord {
    pub id: String,
    pub batch_id: String,
    pub scope: AcceptScope,
    pub on_conflict: ConflictChoice,
    /// 恢复前依据所在的检查点（批次结果）。
    pub basis_checkpoint: String,
    #[ts(type = "number")]
    pub requested_at: i64,
    #[ts(type = "number | null")]
    pub ended_at: Option<i64>,
    /// 中断的恢复被了结的时刻（评审修复 D-1）：这次执行已停止，或下次启动确认旧宿主已终止。了结只解除「恢复中」，
    /// 不补写结局：整体状态仍是中断，未记下结局的项效果未知。
    #[ts(type = "number | null")]
    pub settled_at: Option<i64>,
    pub state: RestoreState,
    pub items: Vec<RestoreItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RestoreOutcome {
    /// 已预检（并按选择执行）：逐项结局见记录。
    Done { restore: RestoreRecord },
    /// 没有开始：什么都没有写，也没有记录。
    Refused { reason: RestoreRefusal },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RestoreRefusal {
    UnknownBatch,
    /// 批次的写入者尚未收束（或结果没能记下）。
    NotSettled,
    /// 另一个受管写入者正持有这个 Workspace 的写入归属。
    WriterActive,
    /// 有命令的进程收束尚未确认，它仍持有写入归属（停止未决）。
    StopPending {
        run_id: String,
    },
    NotInBatch {
        path: String,
    },
    /// 逐文件恢复不是一项，或整批恢复带了路径。
    InvalidRequest,
    /// 批次的检查点已按保留规则清理（票 127）：没有恢复依据。
    CheckpointCleared,
    /// 所属 Workspace 已从项目移除（票 147）：历史批次仅保留只读审阅，禁止恢复写入。
    WorkspaceRemoved,
    /// 所属 Workspace 在此批次之后重新定位到了不同目录对象（票 145／147、Q3 裁定）：仅保留只读审阅，禁止写回恢复。
    RelocationIdentityBroken {
        reason: String,
    },
}

/// 项目工具链中的工具种类（票 54）：Node 与包管理器。随包 Node 只供 durio 自身使用，不在其中。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ToolKind {
    Node,
    Npm,
    Pnpm,
}

/// 工具的实际文件所在的安装位置：已知的安装根，或只在登录 shell 的 PATH 上找到。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ToolSource {
    LoginPath,
    Homebrew,
    Nvm,
    Fnm,
    Volta,
    Mise,
    Asdf,
}

/// 宿主读取文件系统得到的一个工具：发现时的候选，或已登记工具登记时的样子。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ToolCandidate {
    pub kind: ToolKind,
    /// 命令路径：所在目录解析链接后的真实路径加命令名；命令本身可能是链接。
    pub command: String,
    /// 命令解析链接后的实际文件。
    pub real_path: String,
    /// 实际文件的身份：所在卷、卷内对象编号、大小与修改时间。用于核对是否仍是登记时的文件。
    pub identity: String,
    pub source: ToolSource,
    /// 执行时需要只读访问的目录（真实路径）：安装目录，以及不在其中时命令所在的目录。
    pub resources: Vec<ToolResource>,
}

/// 只读执行所需的一个目录及其身份（所在卷与卷内对象编号）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ToolResource {
    pub path: String,
    pub identity: String,
}

/// 一次工具链发现（不登记任何东西）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ToolchainDiscovery {
    pub login_path: LoginPathProbe,
    /// 可以登记的候选，按搜索顺序（登录 shell 的 PATH 在前，已知安装位置在后）。
    pub candidates: Vec<ToolCandidate>,
    /// 找到了但不能登记的命令。
    pub unusable: Vec<UnusableTool>,
    /// 没有任何可登记候选的种类：需要用户自行安装，durio 不代装。
    pub missing: Vec<ToolKind>,
}

/// 登录 shell 报告的 PATH。探测失败时仍搜索已知安装位置。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum LoginPathProbe {
    Read { shell: String, entries: Vec<String> },
    Failed { shell: String, detail: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct UnusableTool {
    pub kind: ToolKind,
    pub command: String,
    pub problem: ToolProblem,
}

/// 工具为什么不能登记或不能使用。`detail` 是操作系统给出的原始错误。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ToolProblem {
    /// 命令或它指向的文件不存在。
    Missing { detail: String },
    /// 不是可执行的普通文件。
    NotExecutable,
    /// 读取失败。
    Unreadable { detail: String },
    /// 所在卷给不出可靠的对象身份，之后无法确认仍是同一个文件。
    UnidentifiableVolume { file_system: String },
    /// 这是 durio 随包的 Node（`root` 为其安装目录）：只供 durio 自身使用，不作为项目工具链。
    BundledRuntime { root: String },
    /// 只读访问需要的目录 `path` 过宽：是根目录、用户主目录或其上级、临时目录或其上级，
    /// 或与 durio 的应用数据区、系统凭证库互相包含。
    BroadResource { path: String },
    /// 登记的命令现在指向另一个文件 `now_at`（例如升级后链接改指新版本）。
    Moved { now_at: String },
    /// 登记的实际文件路径上现在是另一个文件。
    Replaced,
    /// 还是登记时的文件，但大小或修改时间已变。
    Modified,
    /// 登记的只读目录路径上现在是另一个目录。
    ResourceReplaced { path: String },
}

/// 已登记的项目工具链与此刻的核对结果。`tools` 为空表示还没有登记。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ToolchainView {
    pub tools: Vec<RegisteredTool>,
    pub command_line_tools: CommandLineTools,
    /// 受限执行的依据：已登记且此刻每个工具都与登记时一致时才有。
    pub execution: Option<ExecutionBasis>,
}

/// 受限执行（票 55）使用的工具链依据，交给项目命令环境与 Seatbelt profile 的构造者；这里不构造 profile。
/// 不含整个用户主目录、整个临时目录或随包 Node。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionBasis {
    /// PATH，按查找顺序：登记的 Node 与包管理器所在目录、Command Line Tools 的实际二进制、系统路径。
    pub path: Vec<String>,
    /// 只读＋执行的目录（真实路径）：登记工具的只读目录与 Command Line Tools。
    pub read_only: Vec<String>,
    /// 执行侧数据区之外按字面路径读写的目录（含其下内容）：登记了 pnpm 时它的锁目录。
    pub writable: Vec<String>,
    /// 工具链需要的平台服务（mach-lookup）例外。
    pub mach_services: Vec<String>,
    /// 追加到项目命令环境的变量。
    pub env: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RegisteredTool {
    /// 用户确认登记时的样子。
    pub registered: ToolCandidate,
    /// UTC 毫秒。
    #[ts(type = "number")]
    pub registered_at: i64,
    /// 这次读取时按文件系统现状核对的结果；不保存，也不沿用之前的结果。只核对路径与身份，
    /// 不运行工具：能否实际运行由首次受限执行确认。
    pub check: ToolCheck,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ToolCheck {
    /// 命令、实际文件与只读目录都与登记时一致。
    Matches,
    Problem {
        problem: ToolProblem,
    },
}

/// Command Line Tools（票 25：边界内用其实际二进制，不用 `/usr/bin` 下的 xcrun shim）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CommandLineTools {
    Present { root: String },
    Missing { root: String },
}

/// 一次「确认登记」的结果。除 `Registered` 外，核心库中的登记没有变化。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RegisterToolchain {
    Registered { toolchain: ToolchainView },
    NotRegistered { reason: NotRegisteredReason },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum NotRegisteredReason {
    /// 所选不含 Node。
    NoNode,
    /// 所选不含包管理器（npm 或 pnpm）。
    NoPackageManager,
    /// 同一种工具（`tool`）选了不止一个。
    DuplicateKind { tool: ToolKind },
    /// 发现之后 `command` 已变化，与确认时看到的不同：需要重新发现并确认。
    Changed { command: String },
    /// `command` 现在不能登记。
    Unusable {
        command: String,
        problem: ToolProblem,
    },
    /// 核心库写入失败：登记保持原样。
    Store { detail: String },
}

// —— 票 75：参考价格规则与汇率（HITL Q1–Q3 采用 A）——

/// 一条参考价格规则的一个版本：作用于「服务 + 实际 model ID + 协议」，来源为用户配置。单价为每百万 token 的十进制
/// 字符串，按原样保存。只追加，旧版本不改写。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PriceRule {
    /// 稳定模型服务身份；旧名称规则没有可证明的绑定，为空且不参与计价。
    #[ts(type = "number | null")]
    pub service_id: Option<i64>,
    /// 保存时的展示名称，不用于匹配作用范围。
    pub model_service: String,
    pub model_id: String,
    pub protocol: String,
    /// 同一作用范围内的版本，从 1 开始。
    pub version: u32,
    pub currency: String,
    pub input_per_mtok: String,
    pub cached_input_per_mtok: String,
    pub output_per_mtok: String,
    #[ts(type = "number")]
    pub effective_at: i64,
    /// 用户附的依据说明；可为空。
    pub note: String,
    #[ts(type = "number")]
    pub saved_at: i64,
    /// 保存此版本时的价格簿修订号。旧版本为空。
    #[ts(type = "number | null")]
    pub price_book_revision: Option<i64>,
}

/// 一条汇率的一个版本：1 单位原币种 = `rate` 单位目标币种。来源为用户录入，只追加。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ExchangeRate {
    pub from_currency: String,
    pub to_currency: String,
    /// 同一币种对内的版本，从 1 开始。
    pub version: u32,
    pub rate: String,
    #[ts(type = "number")]
    pub effective_at: i64,
    pub note: String,
    #[ts(type = "number")]
    pub saved_at: i64,
    /// 保存此版本时的价格簿修订号。旧版本为空。
    #[ts(type = "number | null")]
    pub price_book_revision: Option<i64>,
}

/// 全部价格规则与汇率版本（按保存顺序）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PriceBook {
    pub rules: Vec<PriceRule>,
    pub rates: Vec<ExchangeRate>,
}

/// 用户新增一条价格规则版本。`effective_at` 为 None 时从保存时刻生效。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NewPriceRule {
    /// 明确选择的已保存模型服务；宿主核对身份仍有效并保存当时的展示名称。
    #[ts(type = "number")]
    pub service_id: i64,
    pub model_id: String,
    pub protocol: String,
    pub currency: String,
    pub input_per_mtok: String,
    pub cached_input_per_mtok: String,
    pub output_per_mtok: String,
    #[ts(type = "number | null")]
    pub effective_at: Option<i64>,
    pub note: String,
}

/// 用户新增一条汇率版本。`effective_at` 为 None 时从保存时刻适用。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NewExchangeRate {
    pub from_currency: String,
    pub to_currency: String,
    pub rate: String,
    #[ts(type = "number | null")]
    pub effective_at: Option<i64>,
    pub note: String,
}

/// 保存价格规则或汇率的结果：已记下（交回此后的全部版本），或拒绝及原因。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PriceBookAnswer {
    Saved { book: PriceBook },
    Refused { reason: String },
}

// —— 票 151：完整备份与从完整备份恢复（票 19 Q12／Q22）——

/// 备份或校验时核心库引用但未完整纳入的 Blob（缺失或磁盘字节损坏；绝不复制坏字节）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BackupBlobGap {
    pub id: String,
    pub reason: String,
}

/// 备份核心库中模型服务设置引用的命名钥匙串凭证及本机实时核查状态（绝不含秘密明文）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BackupCredentialRef {
    pub credential_name: String,
    pub label: String,
    pub service_state: ModelServiceState,
    /// `None` 表示本机登录钥匙串中存在该命名凭证；`Some` 表示缺失或不可读。
    pub problem: Option<CredentialProblem>,
}

/// 一次手动完整备份的结果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FullBackupCreated {
    /// 生成的完整备份目录绝对路径（`<parent>/durio-backup-<UTC>-<id>`）。
    pub directory: String,
    #[ts(type = "number")]
    pub created_at: i64,
    pub schema_version: u32,
    #[ts(type = "number")]
    pub core_db_bytes: u64,
    pub core_db_sha256: String,
    #[ts(type = "number")]
    pub blob_count: u64,
    #[ts(type = "number")]
    pub blob_bytes: u64,
    #[ts(type = "number")]
    pub total_bytes: u64,
    /// 核心库引用但本机缺失或损坏、未写入备份的 Blob 清单（诚实披露）。
    pub missing_blobs: Vec<BackupBlobGap>,
    /// 明确排除在备份之外的目录与凭证说明。
    pub excluded: Vec<String>,
}

/// 完整备份的只读检验结果（不修改任何文件）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FullBackupInspection {
    pub directory: String,
    /// 是否通过全部完整性与版本兼容校验。
    pub valid: bool,
    /// 校验未通过时的拒绝原因；通过时为 `None`。
    pub refusal: Option<String>,
    pub format_version: Option<u32>,
    pub app_version: Option<String>,
    pub schema_version: Option<u32>,
    pub supported_schema: u32,
    #[ts(type = "number | null")]
    pub created_at: Option<i64>,
    #[ts(type = "number")]
    pub core_db_bytes: u64,
    #[ts(type = "number")]
    pub blob_count: u64,
    #[ts(type = "number")]
    pub blob_bytes: u64,
    #[ts(type = "number")]
    pub project_count: u64,
    #[ts(type = "number")]
    pub workspace_count: u64,
    #[ts(type = "number")]
    pub run_count: u64,
    /// 备份清单中声明缺失或损坏的 Blob。
    pub missing_blobs: Vec<BackupBlobGap>,
    /// 备份中模型服务引用的命名凭证在本机钥匙串的核查结果。
    pub credentials: Vec<BackupCredentialRef>,
    /// 明确排除项说明。
    pub excluded: Vec<String>,
}

/// 从完整备份恢复被拒绝的原因（拒绝时当前核心库零改动）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FullBackupRestoreRefusal {
    /// 存在活跃执行资源（全局 Q6 拦截），逐项列出阻塞资源。
    ActiveExecutions { blockers: Vec<ExecutionBlocker> },
    /// 备份检验未通过（缺文件、篡改、路径越界、高版本 schema 等）。
    InvalidBackup { detail: String },
    /// 宿主正在退出或已有恢复正在进行。
    Busy { detail: String },
}

/// 从完整备份恢复的结果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FullBackupRestoreOutcome {
    Restored {
        backup: String,
        /// 被替换的核心库（含 `-wal`/`-shm`/`-journal` 及 `providers.noindex/`）移旁保留的目录。
        replaced: String,
        /// 从备份补齐或修复的 Blob 份数。
        #[ts(type = "number")]
        restored_blobs: u64,
        /// 本机已完好、原样保留的 Blob 份数。
        #[ts(type = "number")]
        kept_blobs: u64,
        /// 备份本身声明缺失或损坏的 Blob 清单（诚实披露）。
        missing_blobs: Vec<BackupBlobGap>,
        /// 恢复后备份中模型服务引用的命名凭证在本机的核查结果。
        credentials: Vec<BackupCredentialRef>,
    },
    Refused {
        reason: FullBackupRestoreRefusal,
    },
}

// —— 票 153：核心库 FTS5 历史全文检索（票 19 Q19／Q22、D1 确认默认）——

/// 核心库 FTS5 全文检索覆盖的实体类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum HistoryEntityKind {
    ProjectTitle,
    TurnInput,
    RunOutput,
    VerificationCheck,
    VerificationConfirmation,
    VerificationGap,
}

/// 历史全文检索实际执行的查询模式（D1 确认默认）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum HistorySearchMode {
    /// ≥ 3 个 Unicode 字符（或空查询）：经核心库 FTS5 `trigram` 虚表检索。
    Fts5Trigram,
    /// 1–2 个 Unicode 字符：经 `fts_document.body LIKE` 受限子串扫描（上限 50 条）。
    ShortQueryFallback,
}

/// 历史全文检索请求。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HistorySearchQuery {
    /// 检索文本；宿主边界做裁剪与安全转义，特殊符号与 FTS 保留词均按字面匹配。
    pub query: String,
    /// 可选：仅检索指定项目；省略或为 None 时跨全部项目检索。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub project_id: Option<String>,
    /// 可选：限定实体类型；省略或为空时不限类型。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub entity_kinds: Option<Vec<HistoryEntityKind>>,
    /// 可选：最多返回条数（FTS5 模式默认 50、上限 100；短词回退模式上限 50）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub limit: Option<u32>,
}

/// 摘录文本中的一段命中高亮区间（按 UTF-16 码元偏移，与 JS `String.prototype.slice` 对齐）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HistorySnippetRange {
    pub start: u32,
    pub end: u32,
}

/// 一条历史全文检索命中记录。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HistorySearchHit {
    pub entity_kind: HistoryEntityKind,
    pub entity_id: String,
    pub project_id: String,
    pub project_name: String,
    pub project_archived: bool,
    pub workspace_id: Option<String>,
    pub workspace_label: Option<String>,
    pub workspace_removed: bool,
    pub task_id: Option<String>,
    pub run_id: Option<String>,
    pub turn_id: Option<String>,
    #[ts(type = "number")]
    pub recorded_at: i64,
    /// 带上下文的安全摘录（不含原始 Blob 与未脱敏凭证）。
    pub snippet: String,
    /// `snippet` 中的命中高亮区间（UTF-16 偏移）。
    pub matches: Vec<HistorySnippetRange>,
}

/// 一次历史全文检索的结果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HistorySearchResult {
    /// 经宿主首尾裁剪后的实际查询词。
    pub query: String,
    pub mode: HistorySearchMode,
    pub hits: Vec<HistorySearchHit>,
    /// 结果是否因条数上限而被截断。
    pub truncated: bool,
}

// —— 票 152：核心库损坏检测、停写保护与新建空库（票 19 Q13／Q22、D2）——

/// Tauri 事件名：运行中或手动完整性核对命中核心库损坏，宿主已进入停写保护态，载荷为 [`CoreStoreCorruption`]。
pub const EVENT_STORE_CORRUPTION: &str = "store-corruption";

/// 触发运行中核心库损坏停写保护的来源（票 152）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum StoreCorruptionSource {
    /// 用户在「数据管理」面板主动发起的完整性核对（`check_store_integrity`）。
    ManualCheck,
    /// 运行中核心库操作命中 `SQLITE_CORRUPT` 或 `SQLITE_NOTADB`。
    Runtime,
}

/// 核心库损坏停写状态（票 152、票 19 Q13、D2）：一旦触发，宿主拒绝后续新写入与新 Run、
/// 中止后台维护作业并写入 `corrupt:<pid>` 退出标记，重启后进入启动恢复门禁。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CoreStoreCorruption {
    pub source: StoreCorruptionSource,
    pub findings: Vec<String>,
    /// 首次触发损坏停写的时刻（UTC 毫秒）。
    #[ts(type = "number")]
    pub detected_at: i64,
}

/// 用户主动核对核心库完整性（`PRAGMA quick_check`）的结果（票 152）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StoreIntegrityReport {
    pub ok: bool,
    pub findings: Vec<String>,
    /// 核对完成时刻（UTC 毫秒）。
    #[ts(type = "number")]
    pub checked_at: i64,
}

/// 启动恢复门禁执行「新建空库（历史不可用）」的结果（票 152、票 19 Q13）：
/// 受损核心库（若存在，含 `-wal`/`-shm`/`-journal`）移旁至 `replaced/core-<ms>-corrupt/`，
/// 不触碰 `blobs/`、`backups/`、`ledger/`，重启后以干净空库进入欢迎态。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FreshStoreCreated {
    /// 被移旁保留的原受损核心库目录路径；若原核心库文件均已不存在则为 `None`。
    pub replaced: Option<String>,
}

// —— 票 155：全局指令、按文件说明开关与说明文件管理页 ——

/// 应用顶层全局指令的只读视图（票 155）：跨所有项目生效，随完整备份快照导出，
/// 不受项目彻底清除或 Workspace 移除影响。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GlobalInstructionsView {
    /// 全局指令正文（UTF-8）。
    pub content: String,
    /// 是否启用全局指令注入。
    pub enabled: bool,
    /// 最近一次保存时刻（UTC 毫秒）；尚未保存过时为 None。
    #[ts(type = "number | null")]
    pub updated_at: Option<i64>,
    /// 正文 UTF-8 字节数。
    #[ts(type = "number")]
    pub bytes: u64,
    /// 全局指令正文上限（UTF-8 字节数，独立 32 KiB 预算）。
    #[ts(type = "number")]
    pub max_bytes: u64,
    /// 按单源估算规则由 UTF-8 字节数换算的 `≈` token 估算值。
    #[ts(type = "number")]
    pub estimated_tokens: u64,
    /// 已保存正文当前是否命中宿主已知秘密（覆盖「先存全局指令、后登记凭证」场景）。
    pub contains_known_secret: bool,
    /// 命中已知秘密时的明确处理提示（不含秘密原文）；未命中时为 None。
    pub secret_warning: Option<String>,
}

/// 保存应用顶层全局指令的请求（票 155）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SaveGlobalInstructions {
    pub content: String,
    pub enabled: bool,
}

/// 拒绝保存全局指令的原因（票 155）；拒绝时核心库零改动。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SaveGlobalInstructionsRefusal {
    /// 正文超过 32 KiB（UTF-8）上限。
    TooLarge {
        #[ts(type = "number")]
        bytes: u64,
        #[ts(type = "number")]
        max_bytes: u64,
    },
    /// 正文命中宿主当前已知秘密（含待确认与已确认集合），拒绝保存以防凭证落入核心库、提示词或完整备份。
    ContainsKnownSecret { detail: String },
    /// 核心库写入失败或处于损坏停写保护态。
    Store { detail: String },
}

/// 保存应用顶层全局指令的结果（票 155）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SaveGlobalInstructionsOutcome {
    Saved {
        view: GlobalInstructionsView,
    },
    Refused {
        reason: SaveGlobalInstructionsRefusal,
    },
}

/// 目标 Workspace 根说明文件在当前规则下的生效结论（票 155，单源解析器产出）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RootInstructionEffectiveState {
    /// 下次 Turn 将注入模型上下文（同时供 Verification Plan 读取）。
    WillLoad,
    /// 文件存在，但按规则不加载（工作目录总开关关闭、单文件停用、或已被更高优先级根说明文件覆盖）。
    NotLoaded,
    /// 工作目录根下不存在该文件。
    Absent,
    /// 文件存在但无法读取（超限、非 UTF-8、越界或命中已知秘密），Turn 准备将记为 Missing。
    Missing,
}

/// Workspace 根说明文件（`AGENTS.md` 或 `CLAUDE.md`）的只读管理条目（票 155）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RootInstructionFileView {
    /// 相对 Workspace 根目录的路径（`AGENTS.md` 或 `CLAUDE.md`）。
    pub rel_path: String,
    /// 存在优先顺序（1 = `AGENTS.md`，2 = `CLAUDE.md`）。
    pub load_order: u32,
    /// 磁盘上是否存在该路径（含不可读的损坏或越界条目）。
    pub present: bool,
    /// 单文件启停开关（来自 `workspace_instruction_override`，默认 true）。
    pub enabled: bool,
    /// 按统一解析入口得出的当前生效结论。
    pub effective_state: RootInstructionEffectiveState,
    /// 覆盖关系、停用原因或读取失败原因说明。
    pub reason: String,
    /// 原始文件 UTF-8 字节数（成功读到文本时）。
    #[ts(type = "number | null")]
    pub bytes: Option<u64>,
    /// 预计注入字节数（受独立 32 KiB 上限约束；仅 `WillLoad` 时非空）。
    #[ts(type = "number | null")]
    pub injected_bytes: Option<u64>,
    /// 注入时是否会按 32 KiB 上限截断。
    pub truncated: bool,
    /// 预计注入的 `≈` token 估算（预览估算；仅 `WillLoad` 时非空）。
    #[ts(type = "number | null")]
    pub estimated_tokens: Option<u64>,
}

/// Workspace 内的按需说明文件条目（根 `README.md` 与子目录 `AGENTS.md`/`CLAUDE.md`，票 155）：
/// 不自动注入每轮 Turn，由模型或用户在需要时读取。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OnDemandInstructionFile {
    /// 相对 Workspace 根目录的路径。
    pub rel_path: String,
    /// 分类说明（如「项目根 README · 需要时读取」「子目录说明文件 · 需要时读取」）。
    pub note: String,
    /// 文件大小（字节，能观测到时）。
    #[ts(type = "number | null")]
    pub bytes: Option<u64>,
}

/// 项目页「说明文件与规则」分节展示的全局指令摘要（票 155）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GlobalInstructionsSummary {
    pub enabled: bool,
    pub has_content: bool,
    #[ts(type = "number")]
    pub bytes: u64,
    #[ts(type = "number")]
    pub estimated_tokens: u64,
    pub contains_known_secret: bool,
    pub secret_warning: Option<String>,
    /// 相对 Workspace 根说明文件的生效说明。
    pub status_note: String,
}

/// 单个 `.durio/rules/*.md` 规则文件在项目页清单中的生效状态（票 156）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RuleFileEffectiveState {
    /// 有效且已启用：Run 启动时纳入快照，命中 `paths`（或 `globs`）时按需单次注入。
    Active,
    /// 有效但已停用（按工作目录说明文件总开关或单文件覆盖开关停用）。
    Disabled,
    /// 解析无效或超限（缺少 frontmatter、空 `paths`、YAML 语法错误、非法 glob、空正文、超单文件解析上限或超候选数上限）。
    Invalid,
    /// 安全或读取缺口（越界 symlink、符号链接损坏、非 UTF-8、命中已知秘密或 I/O 失败）。
    Missing,
}

/// 项目页「说明文件与规则」中展示的单条顶层 `.durio/rules/*.md` 规则文件视图（票 156）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RuleFileView {
    /// 相对目标 Workspace 根目录的路径（如 `.durio/rules/api.md`；目录越界时为 `.durio` 或 `.durio/rules`）。
    pub rel_path: String,
    /// 解析出的工作目录相对路径 glob 模式列表（解析失败、含秘密或越界时为空）。
    pub patterns: Vec<String>,
    /// 单文件覆盖开关当前值（来自 `workspace_instruction_override`，默认 `true`）。
    pub enabled: bool,
    /// 是否允许切换单文件开关（顶层 `.durio/rules/<name>.md` 为 `true`，目录级越界告警为 `false`）。
    pub toggleable: bool,
    /// 综合工作目录总开关、单文件开关、安全边界与 frontmatter 解析后的生效状态。
    pub effective_state: RuleFileEffectiveState,
    /// 状态说明或无效／停用／缺口原因。
    pub reason: String,
    /// 规则正文原始 UTF-8 字节数（已去 frontmatter）；无法解析时为原文件字节数或 None。
    #[ts(type = "number | null")]
    pub bytes: Option<u64>,
    /// 单条按 32 KiB 预算截断后的预计注入字节数（仅 `Active` 时有值）。
    #[ts(type = "number | null")]
    pub injected_bytes: Option<u64>,
    /// 单条规则正文是否超过 32 KiB 上限、命中时将截断注入。
    pub truncated: bool,
    /// 预计注入的 `≈` token 估算（单源 `ceil(injected_bytes / 4)`，仅 `Active` 时有值）。
    #[ts(type = "number | null")]
    pub estimated_tokens: Option<u64>,
}

/// 项目页「说明文件与规则」分节针对单个 Workspace 的只读视图（票 155、票 156）。
/// 根说明文件生效结论与 Turn 准备、Verification Plan 共享同一单源解析入口；规则文件与 Run 启动快照共享同一单源解析入口。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceInstructionsView {
    pub workspace_id: String,
    pub workspace_label: String,
    pub workspace_root: String,
    pub directory: DirectoryState,
    /// 工作目录说明文件总开关（`!instructions_disabled`）；关闭时跳过项目根说明文件与规则文件，但全局指令照常生效。
    pub master_enabled: bool,
    /// 应用顶层全局指令摘要（附直达顶层面板入口）。
    pub global_instructions: GlobalInstructionsSummary,
    /// 根说明文件按存在优先顺序排列的清单（`AGENTS.md` 优先于 `CLAUDE.md`）。
    pub root_files: Vec<RootInstructionFileView>,
    /// 按需说明文件清单（根 `README.md` 与子目录 `AGENTS.md`/`CLAUDE.md`）。
    pub on_demand_files: Vec<OnDemandInstructionFile>,
    /// 按需说明文件扫描是否因目录规模上限而提前截断。
    pub on_demand_truncated: bool,
    /// 扫描期间未能读取的路径告警。
    pub scan_warnings: Vec<String>,
    /// 单份说明文件与全局指令各自的独立注入上限（32 KiB）。
    #[ts(type = "number")]
    pub byte_limit: u64,
    /// 目标 Workspace 顶层 `.durio/rules/*.md` 规则文件清单（按相对路径字典序，票 156）。
    pub rule_files: Vec<RuleFileView>,
    /// 单次 Run 规则文件动态注入合计预算上限（独立 32 KiB，不与全局指令和根说明文件共享，票 156）。
    #[ts(type = "number")]
    pub rule_budget_limit: u64,
    /// 顶层 `.durio/rules/` 规则候选文件数上限（64，票 156）。
    pub rule_candidate_limit: u32,
    /// 规则目录是否存在超出候选数上限或目录遍历上限的情况（票 156）。
    pub rules_truncated: bool,
}

// —— 票 171：磁盘满（ENOSPC／SQLITE_FULL）门禁、多卷预检与停止／撤权保活 ——

/// Tauri 事件名：全局磁盘空间不足门禁状态变化，载荷为 [`StorageFullSnapshot`]。
pub const EVENT_STORAGE_FULL: &str = "storage-full";

/// 启动阶段遭遇的非损坏存储阻止类别（票 171）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum StorageStartupIssue {
    /// 磁盘空间不足（`SQLITE_FULL`、带 `ENOSPC` 根因的 `SQLITE_IOERR_WRITE` 或文件系统空间耗尽）。
    DiskFull,
    /// 非损坏的一般底层 I/O 或临时不可读失败。
    IoError,
}

/// 触发全局磁盘满门禁的来源（票 171）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum StorageFullSource {
    /// 多卷 `statfs` 轻量预检发现可用空间低于安全阈值。
    Preflight,
    /// SQLite 核心库返回 `SQLITE_FULL`。
    SqliteFull,
    /// 底层写入（Blob／账本／备份／带 `ENOSPC` 根因的 `SQLITE_IOERR_WRITE`）命中 `ENOSPC`。
    Enospc,
}

/// 受影响的存储卷角色（票 171）：区分应用数据区卷、工作目录卷与外部备份目标卷。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum StorageVolumeRole {
    AppData,
    Workspace,
    ExternalBackup,
}

/// 全局磁盘满门禁记录的一条受影响卷事实（票 171）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AffectedStorageVolume {
    pub volume_id: String,
    pub mount_point: String,
    /// 触发检测的实际目标路径。
    pub path: String,
    pub role: StorageVolumeRole,
    #[ts(type = "number")]
    pub available_bytes: u64,
    #[ts(type = "number")]
    pub required_free_bytes: u64,
}

/// 全局磁盘满门禁激活状态（票 171）：记录受影响卷集合、触发来源、单调代次与触发时刻。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StorageFullState {
    /// 单调递增代次，用于前端有序合并事件与快照。
    #[ts(type = "number")]
    pub generation: u64,
    pub source: StorageFullSource,
    pub volumes: Vec<AffectedStorageVolume>,
    pub detail: String,
    /// 最近一次触发时刻（UTC 毫秒）。
    #[ts(type = "number")]
    pub triggered_at: i64,
}

/// 宿主对外同步的全局磁盘满门禁快照（票 171）：`state` 为 `None` 表示当前未激活或复检已解封，
/// `generation` 在每次激活、增卷或解封时严格单调递增。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StorageFullSnapshot {
    #[ts(type = "number")]
    pub generation: u64,
    pub state: Option<StorageFullState>,
}

/// 控制操作（停止／撤权）的三项独立结果事实（票 171、父规格 170 契约 A §1）：
/// 不把「已发信号／已封内存派发」冒充为「意图已耐久落盘」或「进程收束已确认」。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ControlOutcomeFacts {
    /// ① 本次进程已封派发／已尝试收束。
    pub dispatch_sealed_or_stop_attempted: bool,
    /// ② 控制意图已耐久落盘。
    pub intent_persisted: bool,
    /// ③ 相关进程组收束已确认。
    pub collection_confirmed: bool,
    /// 持久化未完成时的缺口说明；已落盘时为 None。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub persistence_gap: Option<String>,
}
