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
    /// 已登记（`reused` 表示沿用同一真实路径上同一个目录的既有记录）并成为当前 Workspace。
    Opened { view: WorkspaceView, reused: bool },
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
    /// 打开的路径：相对路径按当前 Workspace 根目录拼成的绝对路径，其中的链接不解析。保存时按它重新解析。
    pub path: String,
    /// 解析链接后的真实路径，即读取与保存的对象；与 `path` 不同表示经链接打开。
    pub target: String,
    /// `target` 在当前 Workspace 内时相对根目录的路径；不在其中时为 None（「不在工作目录内」）。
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

/// 保存一个编辑缓冲（票 50）：按 `path` 重新解析，核对它仍指向 `target` 且磁盘内容仍是 `base` 版本后写入。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SaveFile {
    pub path: String,
    pub target: String,
    /// 缓冲所依据的磁盘版本的 SHA-256。
    pub base: String,
    pub text: String,
    /// 写入时使用的行尾；`text` 中的各种换行都换成它。编码与 BOM 沿用磁盘上的原文件。
    pub eol: LineEnding,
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

/// 本次启动时宿主对应用数据区与核心库实际做了什么（票 21 启动步骤 ①②、票 19 Q11／Q13）。
/// 核心库未就绪时宿主不拉起 Gateway，UI 只显示这份诊断。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StartupReport {
    /// 应用数据区目录。
    pub data_area: String,
    pub previous_exit: PreviousExit,
    pub store: StoreStartup,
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

/// Tauri 事件名：某个 Run 的持久记录有变化，载荷为 [`RunChanged`]；UI 收到后经宿主查询重新读取。
pub const EVENT_RUN_CHANGED: &str = "run-changed";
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
    /// 可派发时为 None；否则为不能派发的原因。
    pub blocked: Option<String>,
    /// 宿主当前的模型服务配置（不含凭证）。
    pub model_service: Option<ModelServiceView>,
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
    /// 凭证来源描述，例如「环境变量 DURIO_FAKE_UPSTREAM_KEY」；不含值。
    pub credential_source: String,
}

/// 从核心库读回的 Run。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RunSummary {
    pub id: String,
    pub workspace_id: String,
    pub workspace_root: String,
    /// 本次已接受的用户输入（Turn）。
    pub input: String,
    pub status: RunStatus,
    /// Provider 输出（已脱敏）；执行中为 None。
    pub output: Option<String>,
    /// Trace 无法继续可靠记录时的原因；None 表示未发现记录缺口。
    pub trace_gap: Option<String>,
    #[ts(type = "number")]
    pub accepted_at: i64,
    #[ts(type = "number | null")]
    pub ended_at: Option<i64>,
    #[ts(type = "number")]
    pub model_request_count: i64,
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
}

/// Run 接受时固定的 Provider Binding 与模型路径。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ProviderBinding {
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
    /// 提出该调用的模型调用（其响应记录里有这个 `model_call_id`）。
    pub proposed_by: String,
    /// 首次把结果交给模型的模型调用；尚未交给模型时为 None。
    pub result_request_id: Option<String>,
    pub state: ToolCallState,
    /// Provider 是否请求过停止。与 `state` 的实际结局分开：请求停止后命令仍可能自然退出。
    pub stop_requested: bool,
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
