// 由 crates/protocol 生成，勿手改；更新请运行 `pnpm protocol:gen`。

export const PROTOCOL_VERSION = 19;
export const HEARTBEAT_INTERVAL_MS = 5000;
export const HEARTBEAT_MAX_MISSED = 3;
export const WAKE_RECONCILE_WINDOW_MS = 5000;
export const ENV_SOCKET = "DURIO_CONTROL_SOCKET";
export const ENV_TOKEN = "DURIO_CONTROL_TOKEN";
export const ENV_INSTANCE = "DURIO_GATEWAY_INSTANCE";
export const EVENT_GATEWAY_STATUS = "gateway-status";
export const EVENT_RUN_CHANGED = "run-changed";
export const EVENT_QUEUE_CHANGED = "queue-changed";
export const EVENT_RUN_OUTPUT = "run-output";
export const EVENT_FILE_WATCH = "file-watch";
export const EVENT_BUFFER_GATE = "buffer-gate";
export const EVENT_FILES_BUSY = "files-busy";
export const EVENT_QUIT_CHANGED = "quit-changed";
export const PI_SDK_PROVIDER = "pi-sdk";
export const EVENT_TERMINAL_CHANGED = "terminal-changed";
export const EVENT_TERMINAL_OUTPUT = "terminal-output";
export const EVENT_STORE_CORRUPTION = "store-corruption";
export const EVENT_STORAGE_FULL = "storage-full";
export const EVENT_CLONE_PROGRESS = "clone-progress";

export type ToolGitEffects = { "state": "notCollected", detail: string, } | { "state": "unchanged", startedAt: number, endedAt: number, } | { "state": "changed", effects: Array<GitEffect>, attributionUncertain: boolean, startedAt: number, endedAt: number, };

export type GitEffect = { "kind": "newCommit", sha: string, } | { "kind": "branchSwitched", from: GitHead, to: GitHead, } | { "kind": "branchCreated", name: string, sha: string, } | { "kind": "branchDeleted", name: string, sha: string, } | { "kind": "historyRewritten", branch: string, before: string, after: string, } | { "kind": "branchAdvanced", branch: string, before: string, after: string, } | { "kind": "operationStarted", operation: GitOperation, } | { "kind": "operationEnded", operation: GitOperation, };

export type GitOperation = "merge" | "rebase" | "cherryPick" | "revert";

/**
 * Git 面板的「操作记录」：面板操作的两段式记录与 Run 期间观察到的 Git 效果按时间合并，不另建存储。
 * Run 之外由终端或外部程序造成的变化没有记录，因而不在其中。
 */
export type GitOperationLog = { entries: Array<GitLogEntry>, 
/**
 * 提交历史的 durio 标记：由提交 SHA 对照已记录的 Git 效果得出；面板提交的 SHA 不带标记。
 */
marks: Array<GitCommitMark>, };

export type GitLogEntry = { "kind": "panel", record: GitPanelRecord, } | { "kind": "effect", at: number, runId: string, toolCallId: string, tool: string, observation: ToolGitEffects, };

export type GitCommitMark = { sha: string, runId: string, toolCallId: string, attributionUncertain: boolean, };

export type GitTreeStatus = { "state": "notRepository", nested: Array<string>, } | { "state": "ready", repository: GitRepository, entries: Array<GitTreeEntry>, changes: GitChanges, nested: Array<string>, } | { "state": "failed", detail: string, };

export type GitRepository = { root: string, rootAboveWorkspace: boolean, 
/**
 * 面板写操作此刻不能从这个 Workspace 执行的原因（仓库根在上级时引导打开仓库根）；与派发前预检同一处判定。
 */
writesUnavailable: string | null, 
/**
 * CommitBox 此刻不能提交的、由仓库状态决定的原因（index 范围、未解决冲突、没有已暂存改动且不在合并中、
 * 仓库根在上级，按此先后；面板读取的状态最后再加缺作者身份，票 105）；与派发前预检同一处判定。
 * 提交信息是请求自身的输入，不在这里。
 */
commitUnavailable: string | null, linkedWorktree: boolean, head: GitHead, 
/**
 * HEAD 在分支上时该分支指向的提交；未出生分支与游离 HEAD 为空（游离 HEAD 的提交只在 `head` 里）。
 * 不放进 `GitHead`：同一分支上的提交不是一次切换（`GitEffect::BranchSwitched` 按 `GitHead` 比较）。
 */
branchCommit: string | null, upstream: GitUpstream | null, operation: GitOperation | null, 
/**
 * 读取此刻 `index.lock` 是否存在（别的 Git 进程正持有 index）；只是一项状态事实，界面不据此禁用控件或提示。
 */
indexLocked: boolean, };

/**
 * 仅比较本机已有的远端跟踪引用，不执行获取。
 */
export type GitUpstream = { name: string, ahead: number, behind: number, };

export type GitHead = { "kind": "branch", name: string, } | { "kind": "detached", sha: string, };

/**
 * 检查点捕获时的 Git 位置。未出生分支的 head 为空；游离 HEAD 的 branch 为空。
 */
export type GitCapture = { branch: string | null, head: string | null, };

/**
 * 恢复前的 Git 比较只是提示；是否可以恢复仍按文件版本判定。
 */
export type RestoreGitCheck = { "state": "unrecorded" } | { "state": "unchanged" } | { "state": "changed", captured: GitCapture, current: GitCapture | null, 
/**
 * false 表示只有分支不同，不能对用户声称 HEAD 提交改变。
 */
headChanged: boolean, } | { "state": "unavailable", detail: string, };

/**
 * 文件状态的 path 相对所选 Workspace，不是相对 Repository。
 */
export type GitTreeEntry = { path: string, status: GitFileStatus, };

/**
 * 三种版本关系与未合并条目独立保留，不能从文件树字母反推暂存状态。
 */
export type GitChanges = { staged: Array<GitChange>, unstaged: Array<GitChange>, untracked: Array<GitChange>, conflicts: Array<GitConflict>, };

export type GitConflict = { path: string, kind: GitConflictKind, binary: boolean, };

export type GitConflictKind = "bothModified" | "bothAdded" | "deletedByUs" | "deletedByThem" | "bothDeleted" | "addedByUs" | "addedByThem";

export type GitChange = { path: string, status: GitFileStatus, partiallyStaged: boolean, };

export type GitComparison = "worktreeToIndex" | "indexToHead" | "worktreeToHead";

/**
 * baseline/current 始终是比较的旧/新一侧，内容版本不包含编辑器未保存缓冲。
 */
export type GitDiff = { path: string, comparison: GitComparison, baseline: DiffSide, current: DiffSide, };

export type GitFileStatus = "modified" | "added" | "untracked" | "deleted" | "renamed" | "copied" | "conflict";

export type GitPanelAction = { "kind": "init" } | { "kind": "stage", path: string, } | { "kind": "unstage", path: string, } | { "kind": "discard", path: string, confirmation: string, } | { "kind": "createBranch", name: string, } | { "kind": "switchBranch", name: string, } | { "kind": "trackBranch", remote: string, } | { "kind": "commit", message: string, } | { "kind": "markResolved", path: string, } | { "kind": "continue" } | { "kind": "abort" };

/**
 * 进行中的 Git 操作此刻能否继续或中止；按整个 Repository 判断，不按 Workspace 子路径过滤。
 */
export type GitInProgress = { operation: GitOperation | null, 
/**
 * merge 进行中时 git 准备好的合并信息（去掉注释行），供 CommitBox 预填。
 */
mergeMessage: string | null, continueUnavailable: string | null, abortUnavailable: string | null, };

/**
 * 意图先持久化；结果尚未记下时保持 None，不能冒充成功或无变化。
 */
export type GitPanelRecord = { id: string, workspaceId: string, action: GitPanelAction, startedAt: number, before: GitCapture | null, result: GitPanelResult | null, };

export type GitPanelResult = { endedAt: number, execution: GitPanelExecution, output: Array<GitPanelOutput>, after: GitPanelPosition, 
/**
 * 切换被 Git 拒绝时，目标版本会覆盖的未提交文件（相对仓库根，排序）；其余情况为空。
 */
switchBlockers: Array<string>, 
/**
 * 切换被 Git 拒绝、但读不出会被覆盖的文件时，「阻塞文件未读出」及原因；此时 `switch_blockers` 为空不代表没有。
 */
switchBlockersUnread: string | null, 
/**
 * 宿主判定这次操作会换掉工作区文件的版本（切换、继续、中止）；界面据此按磁盘核对打开的缓冲。
 */
movedFiles: boolean, };

export type GitPanelExecution = { "state": "finished", exit: ExecExit | null, collection: ProcessCollection, } | { "state": "notStarted", detail: string, } | { "state": "uncertain", detail: string, collection: ProcessCollection, };

export type GitPanelPosition = { "state": "known", position: GitCapture | null, } | { "state": "unavailable", detail: string, };

/**
 * 监督器原始输出字节，按宿主收到的顺序；UTF-8 解码只在呈现时进行。
 */
export type GitPanelOutput = { stream: OutputStream, data: Array<number>, };

/**
 * 只读预览：确认只适用于这次读到的磁盘与 index 版本。
 */
export type GitDiscardPreview = { path: string, effect: GitDiscardEffect, confirmation: string, };

export type GitDiscardEffect = { "kind": "restoreIndex" } | { "kind": "deleteFile", renamedFrom: string | null, };

export type GitBranchKind = "local" | "remote";

export type GitBranch = { name: string, kind: GitBranchKind, current: boolean, occupiedAt: string | null, 
/**
 * 这一行此刻不能选的原因（已是当前分支、被其他 worktree 占用、同名本地分支已存在）；与派发前预检是同一处判定。
 */
unavailable: string | null, };

export type GitBranches = { head: GitHead, branches: Array<GitBranch>, unavailable: string | null, };

export type GitHistoryCursor = { head: string, offset: number, };

export type GitCommitSummary = { sha: string, title: string, author: string, time: number, merge: boolean, };

export type GitHistoryPage = { commits: Array<GitCommitSummary>, next: GitHistoryCursor | null, };

export type GitCommitDetails = { commit: GitCommitSummary, firstParent: string | null, files: Array<GitTreeEntry>, };

export type GitCommitDiff = { sha: string, firstParent: string | null, path: string, baseline: DiffSide, current: DiffSide, };

export type GitHistoryRequest = { "kind": "page", cursor: GitHistoryCursor | null, } | { "kind": "commit", sha: string, } | { "kind": "diff", sha: string, path: string, };

export type GitHistoryRead = { "kind": "page", page: GitHistoryPage, } | { "kind": "commit", details: GitCommitDetails, } | { "kind": "diff", diff: GitCommitDiff, };

export type GatewayFrame = { "type": "hello", protocolVersion: number, gatewayInstanceId: string, token: string, 
/**
 * Gateway 实际运行的 Node 版本（`process.version`），用于核对是否为钉住的随包 Node。
 */
nodeVersion: string, capabilities: Capabilities, } | { "type": "runEvent", runId: string, seq: number, event: RunEvent, } | { "type": "pong", seq: number, connectionEpoch: number, runEventHighWater: Array<RunEventWater>, } | { "type": "readToolOutput", protocolVersion: number, gatewayInstanceId: string, runId: string, callId: string, blobId: string, 
/**
 * [`HostFrame::StartRun`] 下发的本 Run 读取 token。
 */
readToken: string, };

/**
 * 宿主通知对端的电源状态（票 175）：供 Gateway 冻结／恢复休眠感知单调时钟。
 */
export type HostPowerState = "awake" | "sleeping";

/**
 * 单个活跃 Run 在 Gateway 侧已发出的最高事件序号（票 175）：随 [`GatewayFrame::Pong`] 回报供宿主核对。
 */
export type RunEventWater = { runId: string, highWaterSeq: number, };

/**
 * Run 事件流里的一条事件（[`GatewayFrame::RunEvent`]）。
 */
export type RunEvent = { "type": "started" } | { "type": "output", delta: string, } | { "type": "finished", outcome: RunOutcome, } | { "type": "toolExecRequested", 
/**
 * Provider SDK 的工具调用标识（Pi 的 toolCallId），控制帧以它关联请求与结果。
 */
callId: string, 
/**
 * 模型协议里的工具调用标识（Responses 的 `call_id`），模型请求以它关联工具结果。
 */
modelCallId: string, command: string, 
/**
 * 命令声明需要的、默认范围（Workspace 与登记的工具链）之外的资源（票 57）。只是请求：超出有效授权的
 * 部分由用户批准后才执行，Provider 不能据此获得授权。
 */
access: Array<RequestedAccess>, 
/**
 * 模型给出的用途说明，只作展示，不构成授权。
 */
purpose: string, } | { "type": "fileOpRequested", callId: string, modelCallId: string, tool: FileTool, step: number, last: boolean, op: FileOp, } | { "type": "serviceRequested", callId: string, modelCallId: string, request: ServiceRequest, } | { "type": "toolExecCancelled", callId: string, } | { "type": "toolOutputUnreadable", callId: string, detail: string, } | { "type": "ruleInjectionSettled", callId: string, delivered: boolean, } | { "type": "pausedAtBoundary", pauseId: string, epoch: number, } | { "type": "followUpQueued", followupId: string, turnId: string, } | { "type": "followUpAdopted", followupId: string, turnId: string, } | { "type": "followUpUnconsumed", followupId: string, turnId: string, reason: string, } | { "type": "followUpUnsupported", followupId: string, turnId: string, reason: string, };

/**
 * Provider 的文件工具（票 61）：read／write／edit／ls 是 Pi 自己的工具（文件动作经宿主），grep／find 是宿主工具。
 */
export type FileTool = "read" | "write" | "edit" | "ls" | "grep" | "find";

/**
 * 文件工具的一步（票 61）。结果都是 [`ToolExecResult`]：退出码 0 为成功（`output` 是内容），非 0 为失败
 * （`output` 是原因）。
 */
export type FileOp = { "kind": "read", path: string, } | { "kind": "write", path: string, content: string, } | { "kind": "list", path: string, } | { "kind": "grep", pattern: string, path: string, glob: string | null, ignoreCase: boolean, literal: boolean, context: number, limit: number, } | { "kind": "find", pattern: string, path: string, limit: number, } | { "kind": "abandon", detail: string, };

/**
 * 开发服务器工具（票 65）的一次请求。`stop`／`status` 只作用于本 Run 启动的实例。
 */
export type ServiceRequest = { "action": "start", command: string, port: number, purpose: string, } | { "action": "stop", instanceId: string, } | { "action": "status", instanceId: string, } | { "action": "keep", instanceId: string, };

/**
 * 命令声明需要的一项资源：路径（相对路径按本 Run 的 Workspace 根解析）与动作（票 08、票 57）。
 */
export type RequestedAccess = { path: string, action: AccessAction, };

/**
 * 对一项资源的动作：`read` 为只读＋执行，`write` 为读写（含其下内容）；`listen` 为在 loopback 端口上监听并接受
 * 入站连接（票 65，资源写作 `localhost:<端口>`，只由宿主为开发服务器提出）。
 */
export type AccessAction = "read" | "write" | "listen" | "keep";

/**
 * Gateway 当前实际具备的能力。没有接入的 Agent Provider 不出现在列表里。
 */
export type Capabilities = { agentProviders: Array<AgentProvider>, };

/**
 * Gateway 内实际加载的一个 Agent Provider adapter 及其运行版本。
 */
export type AgentProvider = { 
/**
 * Provider 身份，例如 [`PI_SDK_PROVIDER`]。
 */
id: string, 
/**
 * 实际加载的 SDK 包名与版本（运行时读取，不是声明值）。
 */
sdkPackage: string, sdkVersion: string, 
/**
 * durio adapter（Gateway 包）版本。
 */
adapterVersion: string, };

/**
 * Gateway 报告的执行结果。`partial_text` 是失败或中止前已产生的输出。
 */
export type RunOutcome = { "kind": "completed", text: string, } | { "kind": "failed", stage: ProviderStage, detail: string, partialText: string, } | { "kind": "aborted", partialText: string, };

/**
 * Provider 侧失败发生的阶段。
 */
export type ProviderStage = "adapter" | "model";

export type HostFrame = { "type": "welcome", protocolVersion: number, gatewayInstanceId: string, } | { "type": "rejected", reason: RejectReason, } | { "type": "startRun", runId: string, provider: string, 
/**
 * 本 Run 的 Workspace 根目录（宿主规范化后的绝对路径）。
 */
workspaceRoot: string, 
/**
 * 本 Run 所属 Workspace 的 Provider 私有状态目录（`<app_data_dir>/providers.noindex/<adapter>/<workspace-id>/`；
 * 票 19 Q2、票 145）。由宿主创建并设置 `.noindex` 与 Time Machine 排除，不作为事实来源。
 */
providerStateDir: string, 
/**
 * 本 Turn 交给 Provider 的用户消息：用户输入及其附件快照，由宿主组成并已保存（票 60）。
 */
input: string, 
/**
 * 宿主为本 Run 准备的上下文（票 60）。
 */
context: RunContext, 
/**
 * 装箱只为让各帧大小相近（clippy large_enum_variant）；序列化与 RunModel 相同。
 */
model: RunModel, 
/**
 * 本 Run 读取工具输出的 token（[`GatewayFrame::ReadToolOutput`]）。只在宿主与 Gateway 的内存里；
 * Run 结束、停止、出现记录缺口或 Gateway 断开即失效。
 */
toolOutputToken: string, } | { "type": "abortRun", runId: string, reason: string, } | { "type": "pauseRun", runId: string, pauseId: string, epoch: number, } | { "type": "resumeRun", runId: string, pauseId: string, nextEpoch: number, replanNote?: string, } | { "type": "followUp", runId: string, followupId: string, turnId: string, input: string, attachments: Array<FollowUpAttachment>, rules: Array<PreparedRule>, } | { "type": "toolExecFinished", runId: string, callId: string, result: ToolExecResult, } | { "type": "runEventsAcked", runId: string, seq: number, } | { "type": "ping", seq: number, sentMonotonicMs: number, connectionEpoch: number, } | { "type": "powerState", state: HostPowerState, powerEpoch: number, };

/**
 * 宿主为一个 Run 准备的上下文（票 60、票 22「说明文件」）。全部内容由宿主读取并已记录；Gateway 只把它交给
 * Provider，不自行读取项目文件，也不保存在 Provider 的数据目录里。这些文本只进入模型上下文，不改变任何授权。
 */
export type RunContext = { 
/**
 * Workspace 根说明文件（已按注入上限截断），以及本 Turn 的宿主固定约定。
 */
instructions: Array<InstructionText>, 
/**
 * 宿主从项目清单读出的事实（包管理器、项目脚本），只读取、不执行；没有可用清单时为 None。
 */
projectFacts: string | null, 
/**
 * 同一 Task 此前的 Turn，按受理顺序：当时交给 Provider 的用户消息与该 Run 记录的回复。
 */
history: Array<PriorTurn>, };

/**
 * 一份由宿主准备、交给 Provider 的指示内容；只提供上下文，不授予权限。
 */
export type InstructionText = { 
/**
 * 来源标识：说明文件是相对 Workspace 根的路径，宿主固定约定使用 `durio:` 前缀。
 */
path: string, content: string, };

/**
 * 同一 Task 中较早的一个 Turn。
 */
export type PriorTurn = { 
/**
 * 当时交给 Provider 的用户消息。
 */
prompt: string, 
/**
 * 该 Run 记录的回复（已脱敏）；没有回复时为 None。
 */
reply: string | null, };

/**
 * Provider 访问模型的方式：只经宿主的每 Run 中继端点。真实上游凭证不在这里。
 */
export type RunModel = { 
/**
 * 模型服务中的模型标识。
 */
id: string, 
/**
 * 协议，当前只有 `openai-responses`。
 */
api: string, 
/**
 * 宿主中继为本 Run 开的端点，如 `http://127.0.0.1:<port>/runs/<run-id>/v1`。
 */
baseUrl: string, 
/**
 * 本 Run 的中继 token；只对该端点有效，Run 结束即失效。
 */
relayToken: string, 
/**
 * 交给 Provider 的模型限制（票 70）：由宿主决定并记入 Binding，Gateway 照此描述模型，不另行假定。
 */
limits: ModelLimits, };

/**
 * Provider 描述所选模型时用的上下文、输出上限与推理开关（票 70）。
 */
export type ModelLimits = { contextWindow: number, maxOutputTokens: number, reasoning: boolean, };

/**
 * 单条按路径命中、经宿主脱敏与预算裁切后交付给模型的规则内容（票 156）。
 * 随 [`ToolExecResult::Exited`] 的独立结构化字段传给 Gateway，绝不拼进原始文件字节或工具输出 Blob。
 */
export type InjectedRule = { 
/**
 * 目标 Workspace 内相对路径（如 `.durio/rules/api.md`）。
 */
path: string, 
/**
 * 触发本条规则的目标 Workspace 相对路径（如 `src/api/users.ts`）。
 */
triggerPath: string, 
/**
 * 经脱敏并按独立 32 KiB 规则预算裁切后的规则正文。
 */
content: string, };

/**
 * 一次成功文件操作附带的规则注入批次（票 156）：存在即表示宿主已为本 `call_id` 登记规则预留或预算超限记账，
 * 等待 Gateway 在最终 `AgentToolResult` 交付或失败时回报 [`RunEvent::RuleInjectionSettled`]。
 */
export type RuleInjection = { 
/**
 * 待作为独立 `<durio-rule>` 块附在最终 `AgentToolResult` 之后的规则列表（预算耗尽仅待记 `NotLoaded` 时可为空）。
 */
rules: Array<InjectedRule>, };

/**
 * 随 [`HostFrame::FollowUp`] 下发的单个附件或选区快照（由宿主 `turn_context` 准备并脱敏，票 173）。
 */
export type FollowUpAttachment = { path: string, content: string, sha256: string, workspaceId?: string, workspaceLabel?: string, startLine?: number, endLine?: number, };

/**
 * 随 [`HostFrame::FollowUp`] 下发、由宿主 `RunRuleTracker` 预留的命中规则（票 173）。
 */
export type PreparedRule = { path: string, triggerPath: string, content: string, };

/**
 * 宿主执行一次 shell ToolCall 或文件工具步骤的结果。
 */
export type ToolExecResult = { "kind": "exited", exitCode: number, output: ToolOutputRef, 
/**
 * 本次文件操作新命中的规则注入批次（票 156）；与原始文件字节严格分离，由 Gateway 附在最终 `AgentToolResult` 之后。
 */
ruleInjection?: RuleInjection, } | { "kind": "failed", detail: string, };

/**
 * 已保存的完整工具输出：Blob 标识（内容的 SHA-256 十六进制）与字节数。
 */
export type ToolOutputRef = { blobId: string, byteLen: number, };

/**
 * 宿主对读取短连接首帧的回复（一行）。`ok` 之后紧跟 `byte_len` 个原始字节，然后关闭连接。
 */
export type ToolOutputHeader = { "kind": "ok", blobId: string, byteLen: number, } | { "kind": "refused", detail: string, };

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
pid: number, protocolVersion: number, nodeVersion: string, capabilities: Capabilities, } | { "state": "observingDisconnected", gatewayInstanceId: string, pid: number, protocolVersion: number, nodeVersion: string, capabilities: Capabilities, connectionEpoch: number, missedHeartbeats: number, detail: string, } | { "state": "sleeping", gatewayInstanceId: string, pid: number, protocolVersion: number, nodeVersion: string, capabilities: Capabilities, powerEpoch: number, } | { "state": "rechecking", gatewayInstanceId: string, pid: number, protocolVersion: number, nodeVersion: string, capabilities: Capabilities, powerEpoch: number, connectionEpoch: number, detail: string, } | { "state": "failed", failure: GatewayFailure, } | { "state": "disconnected", detail: string, } | { "state": "restarting", detail: string, attempt: number, delayMs: number, };

export type GatewayFailure = { "kind": "controlChannel", detail: string, } | { "kind": "runtimeMissing", path: string, } | { "kind": "spawnFailed", detail: string, } | { "kind": "exitedBeforeHandshake", exit: string, } | { "kind": "handshakeTimeout", seconds: number, } | { "kind": "rejected", reason: RejectReason, } | { "kind": "restartsExhausted", crashes: number, windowMinutes: number, last: string, };

/**
 * 项目元数据（票 142、票 03、票 22）：会话、记忆与统计的长期归属单位。
 */
export type Project = { id: string, name: string, 
/**
 * UTC 毫秒。
 */
createdAt: number, 
/**
 * 置顶时刻（UTC 毫秒）；未置顶时为 None。
 */
pinnedAt: number | null, 
/**
 * 归档时刻（UTC 毫秒）；活动项目为 None。
 */
archivedAt: number | null, 
/**
 * 最近打开或切换该项目的时刻（UTC 毫秒）。
 */
lastOpenedAt: number, 
/**
 * 项目内最近选中的活动 Workspace ID；无未移除 Workspace 时为 None。
 */
activeWorkspaceId: string | null, };

/**
 * 项目的完整视图：元数据、其下全部未移除的 Workspace 及其此刻的目录核对结果（票 142）。
 */
export type ProjectView = { project: Project, 
/**
 * 项目内全部未移除的 Workspace，按登记顺序（首次登记在前），每项附带此刻的目录核对结果。
 */
workspaces: Array<WorkspaceView>, 
/**
 * 项目当前选中的活动 Workspace（对应 `project.active_workspace_id`）；无活动 Workspace 时为 None。
 */
activeWorkspace: WorkspaceView | null, };

/**
 * 归档项目前仍在活动的执行资源类别（票 142、Q6 裁定）。
 */
export type ProjectActiveResourceKind = "run" | "pausedRun" | "terminal" | "backgroundJob";

/**
 * 归档项目前检测到的一条活跃执行资源（票 142、Q6 裁定）。
 */
export type ProjectActiveResource = { kind: ProjectActiveResourceKind, id: string, workspaceId: string, workspaceRoot: string, 
/**
 * 简短可读描述（例如 Run 输入摘要、终端／后台作业命令）。
 */
label: string, 
/**
 * 当前状态说明（归档不会停止这些执行）。
 */
detail: string, };

/**
 * 归档项目的结果（票 142、Q6 裁定）。归档绝不中断在途执行，不删除任何历史或磁盘文件。
 */
export type ArchiveProjectOutcome = { "outcome": "needsConfirmation", project: Project, activeResources: Array<ProjectActiveResource>, } | { "outcome": "archived", project: Project, activeResources: Array<ProjectActiveResource>, currentProject: ProjectView | null, };

/**
 * 按项目持久化的一条编辑器标签位置（票 142、票 143）：只存路径、所属 Workspace 与标签键，
 * 未保存内容本身仍由 `buffer_draft` 负责。
 */
export type ProjectTab = { 
/**
 * 标签键（文件的真实路径 `target`）。
 */
key: string, 
/**
 * 打开路径（重新打开时交给编辑器）。
 */
path: string, 
/**
 * 所属 Workspace ID；打开 Workspace 外只读文件时为 None。
 */
workspaceId: string | null, };

/**
 * 一个项目持久化保存的编辑器标签布局（票 142）。
 */
export type ProjectTabLayout = { projectId: string, tabs: Array<ProjectTab>, activeKey: string | null, 
/**
 * 最近保存时刻（UTC 毫秒）。
 */
updatedAt: number, };

/**
 * 保存一个项目的编辑器标签布局请求（票 142）。
 */
export type SaveProjectTabs = { projectId: string, tabs: Array<ProjectTab>, activeKey: string | null, };

export type Workspace = { id: string, projectId: string, 
/**
 * 登记时规范化后的绝对路径。
 */
rootPath: string, 
/**
 * UTC 毫秒。
 */
registeredAt: number, };

/**
 * 工作台当前打开的 Workspace，以及宿主这次实际读取其根目录的结果（票 49）。
 */
export type WorkspaceView = { workspace: Workspace, directory: DirectoryState, };

/**
 * 宿主读取 Workspace 根目录的结果。
 */
export type DirectoryState = { "state": "available", empty: boolean, } | { "state": "unavailable", problem: DirectoryProblem, };

/**
 * 目录为什么不能使用。`detail` 是操作系统给出的原始错误，供诊断。
 */
export type DirectoryProblem = { "kind": "missing", detail: string, } | { "kind": "notADirectory" } | { "kind": "moved", nowAt: string, } | { "kind": "replaced" } | { "kind": "unverified" } | { "kind": "osDenied", detail: string, } | { "kind": "permissionDenied", detail: string, } | { "kind": "unreadable", detail: string, };

/**
 * 一次「打开文件夹」的结果（票 49）。除 `Opened` 外，核心库与当前 Workspace 都没有变化。
 */
export type OpenWorkspace = { "outcome": "cancelled" } | { "outcome": "opened", view: WorkspaceView, reused: boolean, project: Project, 
/**
 * 命中已归档项目并自动取消归档（Q2 裁定）。
 */
unarchived: boolean, 
/**
 * 宿主生成的项目切换或归档恢复提示；没有额外提示时为 None。
 */
notice: string | null, } | { "outcome": "notOpened", selected: string | null, resolved: string | null, reason: NotOpenedReason, };

export type NotOpenedReason = { "kind": "rootVolume" } | { "kind": "homeDirectory" } | { "kind": "systemDirectory" } | { "kind": "controlData" } | { "kind": "directory", problem: DirectoryProblem, } | { "kind": "unidentifiableVolume", fileSystem: string, } | { "kind": "invalidPath" } | { "kind": "store", detail: string, } | { "kind": "panelFailed", detail: string, } | { "kind": "busy" };

/**
 * 重新定位后，定位前历史 Change Batch 的恢复连续性（票 145、Q3 裁定）。
 */
export type RelocationBatchContinuity = "preserved" | "readOnlyBeforeBreak";

/**
 * Workspace 重新定位后的目录对象身份连续性状态（票 145、Q3 裁定）。
 */
export type WorkspaceRelocationState = { 
/**
 * 最近一次重新定位的时刻（UTC 毫秒）。
 */
relocatedAt: number, 
/**
 * 最近一次目录对象身份变更（或原记录无身份）的重新定位时刻（UTC 毫秒）；未变更时为 None。
 */
identityChangedAt: number | null, 
/**
 * 定位前历史 Change Batch 的恢复连续性结论。
 */
batchRestoreContinuity: RelocationBatchContinuity, 
/**
 * 当前因目录对象变更而标为只读审阅（禁止自动写回恢复）的历史 Change Batch 数量。
 */
readOnlyBatchCount: number, };

/**
 * 项目内一个未移除 Workspace 的多根管理视图（票 145）。
 */
export type ProjectWorkspaceView = { workspace: Workspace, directory: DirectoryState, 
/**
 * 是否为所属 Project 当前选中的活动 Workspace。
 */
active: boolean, 
/**
 * 是否已按 Workspace 关闭说明文件（`AGENTS.md`/`CLAUDE.md`）加载。
 */
instructionsDisabled: boolean, 
/**
 * 重新定位后的目录对象身份连续性事实；从未重新定位时为 None。
 */
relocation: WorkspaceRelocationState | null, };

/**
 * 向已有项目添加工作目录（`add_workspace`）的结果（票 145、规格 141 §2.1）。
 */
export type AddWorkspace = { "outcome": "cancelled" } | { "outcome": "added", view: WorkspaceView, project: ProjectView, becameActive: boolean, notice: string, } | { "outcome": "alreadyInProject", view: WorkspaceView, project: ProjectView, notice: string, } | { "outcome": "belongsToOtherProject", workspace: Workspace, ownerProject: Project, ownerArchived: boolean, notice: string, } | { "outcome": "notAdded", selected: string | null, resolved: string | null, reason: AddWorkspaceRefusal, };

/**
 * 拒绝向项目添加工作目录的原因（票 145）。
 */
export type AddWorkspaceRefusal = { "kind": "notOpened", reason: NotOpenedReason, } | { "kind": "projectNotFound", projectId: string, } | { "kind": "projectArchived", project: Project, };

/**
 * 重新定位确认令牌（票 145）：确认步骤将预演得到的路径与目录对象指纹交回宿主，
 * 宿主重新核对一致后才提交更新，防止预演与确认之间目录被替换。
 */
export type RelocateConfirmation = { newPath: string, 
/**
 * 预演时观测到的目录对象身份指纹（卷 UUID 与对象编号）。
 */
identityFingerprint: string, };

/**
 * 重新定位的确认预演信息（票 145、规格 141 §2.1、Q3 裁定）。
 */
export type RelocateWorkspacePreview = { workspace: Workspace, 
/**
 * 原目录此刻不可用的具体原因（由 `workspace::directory_state()` 判定）。
 */
problem: DirectoryProblem, oldPath: string, newPath: string, 
/**
 * 新目录的 `(root_volume, root_object)` 是否与原登记完全一致。
 */
sameDirectoryObject: boolean, 
/**
 * 原登记是否保存有目录对象身份（旧版 `Unverified` 记录为 false）。
 */
originalIdentityKnown: boolean, 
/**
 * 该 Workspace 当前已有的历史 Change Batch 数量（用于提示 Q3 恢复连续性影响）。
 */
historicalBatchCount: number, 
/**
 * 确认时原样交回宿主的预演指纹。
 */
confirmation: RelocateConfirmation, };

/**
 * 重新定位不可用工作目录（`relocate_workspace`）的结果（票 145、Q3 裁定）。
 */
export type RelocateWorkspace = { "outcome": "cancelled" } | { "outcome": "needsConfirmation", preview: RelocateWorkspacePreview, } | { "outcome": "relocated", view: WorkspaceView, oldPath: string, sameDirectoryObject: boolean, relocation: WorkspaceRelocationState, notice: string, } | { "outcome": "notRelocated", selected: string | null, resolved: string | null, reason: RelocateWorkspaceRefusal, };

/**
 * 拒绝重新定位工作目录的原因（票 145）。
 */
export type RelocateWorkspaceRefusal = { "kind": "notOpened", reason: NotOpenedReason, } | { "kind": "workspaceNotFound", workspaceId: string, } | { "kind": "workspaceRemoved", workspaceId: string, } | { "kind": "projectArchived", project: Project, } | { "kind": "workspaceStillAvailable", rootPath: string, } | { "kind": "alreadyRegistered", workspace: Workspace, ownerProject: Project, ownerArchived: boolean, } | { "kind": "targetChanged", expectedPath: string, };

/**
 * 阻塞 Workspace 移除或项目彻底清除的活跃执行资源类别（票 149、Q6 裁定）。
 */
export type ExecutionBlockerKind = "run" | "pausedRun" | "queuedRun" | "terminal" | "backgroundJob" | "gitOperation" | "unsettledProcess" | "restoringBatch";

/**
 * 阻塞 Workspace 移除或项目彻底清除的一条活跃执行资源（票 149、Q6 裁定）。
 */
export type ExecutionBlocker = { kind: ExecutionBlockerKind, id: string, workspaceId: string, workspaceRoot: string, 
/**
 * 简短可读描述（不暴露内部 UUID）。
 */
label: string, 
/**
 * 阻塞原因与处理建议。
 */
detail: string, };

/**
 * 拒绝从项目移除工作目录的原因（票 149、Q6 裁定）。
 */
export type RemoveWorkspaceRefusal = { "kind": "workspaceNotFound", workspaceId: string, } | { "kind": "alreadyRemoved", workspaceId: string, } | { "kind": "activeExecutions", blockers: Array<ExecutionBlocker>, };

/**
 * 从项目移除工作目录（`remove_workspace`）的结果（票 149、Q6 裁定）。
 * 软移除保留历史记录（读回带 `workspace_removed: true`），清空草稿并清理应用内派生目录，绝不触碰磁盘文件。
 */
export type RemoveWorkspace = { "outcome": "removed", workspace: Workspace, removedAt: number, 
/**
 * 移除后所属项目的最新视图（活动 Workspace 已切至下一个可用未移除 Workspace，无则 None）。
 */
project: ProjectView, deletedDrafts: number, 
/**
 * 已删除的应用内派生目录路径（`providers.noindex/<provider>/<ws-id>/`、`index.noindex/<ws-id>/`、`copies/<ws-id>/`）。
 */
cleanedDirs: Array<string>, 
/**
 * 提交后清理派生目录时遇到的非致命告警（如有）。
 */
cleanupWarnings: Array<string>, notice: string, } | { "outcome": "refused", reason: RemoveWorkspaceRefusal, };

/**
 * 单个项目在核心库中的记录行数统计（票 149）。
 */
export type ProjectRowCounts = { workspaces: number, runs: number, sessions: number, tasks: number, changeBatches: number, codeCheckpoints: number, terminals: number, gitOperations: number, drafts: number, totalRows: number, };

/**
 * 单个项目的应用内存储占用分解（票 149）。
 */
export type ProjectStorageBreakdown = { projectId: string, projectName: string, coreDbEstimatedBytes: number, rowCounts: ProjectRowCounts, exclusiveBlobBytes: number, exclusiveBlobCount: number, sharedBlobBytes: number, sharedBlobCount: number, providersBytes: number, indexBytes: number, copiesBytes: number, };

/**
 * 全局应用数据区的存储占用分解（票 149）。
 */
export type GlobalStorageBreakdown = { dataArea: string, coreDbBytes: number, blobsBytes: number, providersBytes: number, backupsBytes: number, backupsCount: number, replacedBytes: number, replacedCount: number, totalBytes: number, };

/**
 * `storage_usage(project_id)` 返回的项目与全局应用数据区占用统计（票 149）。
 */
export type StorageUsage = { project: ProjectStorageBreakdown, global: GlobalStorageBreakdown, 
/**
 * 统计期间未能读取的路径或目录告警；全部可读时为空。
 */
warnings: Array<string>, };

/**
 * 项目彻底清除的只读预演结果（`preview_project_erasure`，票 149、Q4／Q6 裁定）。
 */
export type ProjectErasurePreview = { project: Project, 
/**
 * 该项目下全部工作目录路径（含已软移除）。
 */
workspacePaths: Array<string>, activeWorkspaceCount: number, removedWorkspaceCount: number, rowCounts: ProjectRowCounts, coreDbEstimatedBytes: number, exclusiveBlobBytes: number, exclusiveBlobCount: number, sharedBlobBytes: number, sharedBlobCount: number, 
/**
 * 与其他项目共享的附件／检查点文件路径摘要（将被自动保留）。
 */
sharedBlobPaths: Array<string>, 
/**
 * 提交后将删除的应用内派生目录路径。
 */
derivedDirs: Array<string>, derivedBytes: number, 
/**
 * 晚于该项目最早记录的应用内副本（迁移前快照、`.db.partial`、`replaced/`）；默认不勾选。
 */
copies: Array<InAppCopy>, 
/**
 * 无法读取副本目录时的诚实提示。
 */
copiesUnverified: string | null, 
/**
 * 统计派生目录期间未能读取的路径或目录告警；全部可读时为空。
 */
warnings: Array<string>, 
/**
 * 阻塞彻底清除的活跃执行资源（Q6 裁定）；非空时禁止确认清除。
 */
blockers: Array<ExecutionBlocker>, };

/**
 * 拒绝彻底清除项目的原因（票 149、Q6 裁定）。
 */
export type EraseProjectRefusal = { "kind": "projectNotFound", projectId: string, } | { "kind": "activeExecutions", blockers: Array<ExecutionBlocker>, };

/**
 * 彻底清除项目应用内数据（`erase_project`）的结果（票 149、Q4／Q6 裁定）。
 */
export type EraseProjectOutcome = { "outcome": "erased", projectId: string, projectName: string, erasedAt: number, 
/**
 * 清除后工作台的当前项目（若清除的是当前项目，已切至下一个活动项目；无则 None）。
 */
currentProject: ProjectView | null, deletedWorkspaces: number, releasedBlobCount: number, sharedBlobsKeptCount: number, cleanedDirs: Array<string>, copies: Array<InAppCopy>, copiesUnverified: string | null, cleanupWarnings: Array<string>, notice: string, } | { "outcome": "refused", reason: EraseProjectRefusal, };

/**
 * 编辑器打开一个文件的结果（票 50）。打开只读取，不写入。
 */
export type OpenFile = { "outcome": "opened", file: OpenedFile, } | { "outcome": "notOpened", path: string | null, reason: FileRefusal, };

/**
 * 编辑器里的一个文件：位置、打开时读到的磁盘版本与内容。
 */
export type OpenedFile = { 
/**
 * 所属活动 Workspace ID（票 146）；文件不在当前 Project 任何活动 Workspace 内时省略。
 */
workspaceId?: string, 
/**
 * 打开的路径：相对路径按目标 Workspace 根目录拼成的绝对路径，其中的链接不解析。保存时按它重新解析。
 */
path: string, 
/**
 * 解析链接后的真实路径，即读取与保存的对象；与 `path` 不同表示经链接打开。
 */
target: string, 
/**
 * `target` 在所属 Workspace 内时相对根目录的路径；不在任何活动 Workspace 内时为 None（「不在工作目录内」）。
 */
inWorkspace: string | null, 
/**
 * 打开时读到的磁盘版本；编辑缓冲以它为依据。
 */
version: FileVersion, content: FileContent, };

/**
 * 磁盘上一份文件内容：内容的 SHA-256（小写十六进制）与字节数。内容相同即同一版本。
 */
export type FileVersion = { sha256: string, size: number, };

/**
 * 文件内容按工作台规则（票 22「编辑器能力、缓冲与文件类型」）进入编辑器的方式。
 */
export type FileContent = { "kind": "text", text: string, encoding: TextEncoding | null, eol: LineEnding, mixedEol: boolean, readOnly: ReadOnly | null, } | { "kind": "image", mime: string, data: string, } | { "kind": "binary" };

/**
 * 能可靠解码的文本编码；保存时沿用，含原有的 BOM。
 */
export type TextEncoding = "utf8" | "utf8Bom" | "utf16LeBom" | "utf16BeBom";

export type LineEnding = "lf" | "crlf";

/**
 * 文本为什么只读。
 */
export type ReadOnly = { "kind": "outsideWorkspace" } | { "kind": "undecodable" } | { "kind": "large", limit: LargeLimit, } | { "kind": "binary" };

/**
 * 超过的是哪一项上限（票 23 默认值：20 MB、300,000 行、单行 20,000 字符）。
 */
export type LargeLimit = "bytes" | "lines" | "lineLength";

/**
 * 文件为什么没有打开。
 */
export type FileRefusal = { "kind": "noWorkspace" } | { "kind": "workspaceUnavailable", problem: DirectoryProblem, } | { "kind": "invalidPath" } | { "kind": "controlData" } | { "kind": "notAFile" } | { "kind": "tooLarge", size: number, limit: number, } | { "kind": "unreadable", problem: FileProblem, } | { "kind": "notRecorded", detail: string, };

/**
 * 读写文件失败的原因。`detail` 是操作系统给出的原始错误。
 */
export type FileProblem = { "kind": "missing", detail: string, } | { "kind": "osDenied", detail: string, } | { "kind": "permissionDenied", detail: string, } | { "kind": "other", detail: string, };

/**
 * 保存一个编辑缓冲（票 50、票 146）：按 `path` 重新解析，核对它仍指向 `target` 且磁盘内容仍是 `base` 版本后写入。
 */
export type SaveFile = { 
/**
 * 目标 Workspace ID（票 146）；显式提供时经 `begin_publication_for` 绑定该根。
 */
workspaceId?: string, path: string, target: string, 
/**
 * 缓冲所依据的磁盘版本的 SHA-256。
 */
base: string, text: string, 
/**
 * 写入时使用的行尾；`text` 中的各种换行都换成它。编码与 BOM 沿用磁盘上的原文件。
 */
eol: LineEnding, 
/**
 * 要求这次保存的未保存门控决定（票 51）；用户直接保存时为 None。
 */
decision: string | null, };

/**
 * 一次保存的结果。只有 `Saved` 写入了完整内容；其余都保留编辑缓冲，不能当作已保存。
 */
export type SaveOutcome = { "outcome": "saved", version: FileVersion, } | { "outcome": "conflict", conflict: SaveConflict, } | { "outcome": "refused", reason: FileRefusal, } | { "outcome": "readOnly", reason: ReadOnly, } | { "outcome": "writeFailed", problem: FileProblem, disk: FileVersion | null, };

export type SaveConflict = { "kind": "changed", current: FileVersion, } | { "kind": "deleted" } | { "kind": "retargeted", now: string, };

/**
 * 核对一个打开的文件此刻在磁盘上的状态（票 51）：按 `path` 重新解析，与打开时的 `target` 比较。
 */
export type CheckFile = { path: string, target: string, };

/**
 * 文件此刻在磁盘上的状态。只是这次读取看到的事实，不说明是谁、何时改的。
 */
export type DiskState = { "state": "present", version: FileVersion, } | { "state": "deleted" } | { "state": "retargeted", now: string, } | { "state": "unreadable", reason: FileRefusal, };

/**
 * 另存为（票 51、票 146）：把缓冲写成一个新文件。`path` 相对目标 Workspace 根目录或为绝对路径；目标必须在
 * 目标 Workspace 内、尚不存在（不覆盖任何已有文件）。`decision` 是要求这次保存的未保存门控决定（若有）。
 */
export type SaveAs = { 
/**
 * 目标 Workspace ID（票 146）；显式提供时经 `begin_publication_for` 绑定该根。
 */
workspaceId?: string, path: string, text: string, encoding: TextEncoding, eol: LineEnding, decision: string | null, };

/**
 * 另存为的结果。只有 `Saved` 新建并写入了文件。
 */
export type SaveAsOutcome = { "outcome": "saved", file: OpenedFile, } | { "outcome": "exists", path: string, } | { "outcome": "busy", path: string, } | { "outcome": "outsideWorkspace", path: string, } | { "outcome": "refused", reason: FileRefusal, } | { "outcome": "writeFailed", problem: FileProblem, };

/**
 * 文件监听交给 UI 的信号。事件只触发重新核对：不证明文件改了或没改，也不说明写入者（票 09、票 22）。
 */
export type FileWatchEvent = { "kind": "changed", workspaceId: string, paths: Array<string>, } | { "kind": "resync", workspaceId: string, cause: ResyncCause, };

export type ResyncCause = { "kind": "started" } | { "kind": "dropped", detail: string, } | { "kind": "rootChanged" } | { "kind": "failed", detail: string, };

/**
 * 当前 Workspace 的监听状态。
 */
export type WatchState = { "state": "notWatching" } | { "state": "watching", workspaceId: string, } | { "state": "unavailable", workspaceId: string, detail: string, };

/**
 * 单个 Workspace 的监听状态（票 146）。
 */
export type WorkspaceWatchState = { workspaceId: string, state: WatchState, };

/**
 * 当前 Project 内全部未移除 Workspace 的多根文件监听状态（票 146）。
 */
export type ProjectWatchState = { projectId: string | null, workspaces: Array<WorkspaceWatchState>, };

/**
 * 文件树中一项本身的类型；链接不跟随（票 52）。
 */
export type EntryKind = "file" | "directory" | "link" | "other";

/**
 * 文件树中的一项（票 22「文件树」、票 52、票 158）。
 */
export type TreeEntry = { name: string, 
/**
 * 相对 Workspace 根目录的路径，`/` 分隔。
 */
path: string, kind: EntryKind, 
/**
 * 命中忽略规则或 durio 默认排除：淡色显示、默认折叠，仍可展开与操作。
 */
ignored: boolean, 
/**
 * 列出时路径上的对象（卷内编号）。重命名、移动、删除前宿主按它核对路径上仍是同一个对象。
 */
object: string, 
/**
 * 若该目录本身是另一个已登记（未移除）的 Workspace 根目录，标明其 Workspace ID（票 158）。
 */
subWorkspaceId?: string, };

/**
 * 列出 Workspace 中的一个目录（懒加载，每次只列一层）。
 */
export type ListDirectory = { "outcome": "listed", path: string, entries: Array<TreeEntry>, total: number, unnamed: number, } | { "outcome": "notListed", path: string, reason: FileRefusal, };

/**
 * 用户在文件树中的一次文件操作（票 22「用户文件操作」、票 158）。路径都相对当前 Workspace 根目录；
 * `object` 是列出时看到的对象，宿主操作前核对。用户动作，不属于 Agent 改动批次。
 */
export type FileOperation = { "kind": "createFile", parent: string, name: string, } | { "kind": "createDirectory", parent: string, name: string, } | { "kind": "rename", path: string, object: string, name: string, } | { "kind": "move", path: string, object: string, targetDir: string, } | { "kind": "delete", path: string, object: string, };

/**
 * 文件操作的实际结果。只有 `Done` 时磁盘有变化；其余都没有改动任何东西，`Failed` 以系统报告为准。
 */
export type FileOperationOutcome = { "outcome": "done", path: string, absolute: string, previous: string | null, } | { "outcome": "exists", path: string, } | { "outcome": "changed", path: string, } | { "outcome": "outsideWorkspace", path: string, } | { "outcome": "crossWorkspace", sourceWorkspaceId: string, targetWorkspaceId: string, } | { "outcome": "intoSelfOrDescendant", path: string, targetDir: string, } | { "outcome": "sameParent", path: string, targetDir: string, } | { "outcome": "subWorkspaceRoot", path: string, workspaceId: string, } | { "outcome": "targetNotDirectory", targetDir: string, } | { "outcome": "refused", reason: FileRefusal, } | { "outcome": "failed", problem: FileProblem, };

/**
 * 批量文件操作中的单个目标项：显式绑定所属 Workspace、相对路径与列出时的对象身份（票 158）。
 */
export type BatchFileItem = { workspaceId: string, path: string, object: string, };

/**
 * 同一 Workspace 内的批量移动请求（票 158）：显式绑定来源与目标 Workspace；跨工作目录由宿主整批拒绝。
 */
export type BatchMoveRequest = { sourceWorkspaceId: string, targetWorkspaceId: string, 
/**
 * 目标目录相对 `target_workspace_id` 根目录的路径（空串表示根目录）。
 */
targetDir: string, 
/**
 * 列出目标目录时观察到的对象身份（可选；提供时临发布前核对，未变更才执行）。
 */
targetDirObject?: string, items: Array<BatchFileItem>, };

/**
 * 批量移到废纸篓请求（票 158）：每项绑定所属 Workspace，按路径分量在同 Workspace 内折叠冗余子项。
 */
export type BatchDeleteRequest = { items: Array<BatchFileItem>, };

/**
 * 批量移动中单项成功的新旧路径映射（票 158）。
 */
export type BatchMovedItem = { workspaceId: string, fromPath: string, toPath: string, fromAbsolute: string, toAbsolute: string, };

/**
 * 批量移到废纸篓中单项成功的路径记录（票 158）。
 */
export type BatchDeletedItem = { workspaceId: string, path: string, absolute: string, };

/**
 * 批量操作中单项跳过或失败的原因（票 158）。
 */
export type BatchFailedItem = { workspaceId: string, path: string, outcome: FileOperationOutcome, };

/**
 * 批量操作中被同一 Workspace 内已选祖先目录折叠的冗余子项（票 158）。
 * 若所依附的祖先目录失败，`ancestor_succeeded` 为 false，该子项绝不计入成功清单。
 */
export type BatchFoldedItem = { workspaceId: string, path: string, coveredBy: string, ancestorSucceeded: boolean, };

/**
 * 批量移动结果（票 158）：跨工作目录整批拒绝；同工作目录逐项返回成功映射、失败原因与折叠子项。
 */
export type BatchMoveOutcome = { "outcome": "crossWorkspace", sourceWorkspaceId: string, targetWorkspaceId: string, } | { "outcome": "completed", workspaceId: string, targetDir: string, succeeded: Array<BatchMovedItem>, failed: Array<BatchFailedItem>, folded: Array<BatchFoldedItem>, };

/**
 * 批量移到废纸篓结果（票 158）：逐项返回成功移入废纸篓的路径、跳过／失败原因与折叠子项。
 */
export type BatchDeleteOutcome = { succeeded: Array<BatchDeletedItem>, failed: Array<BatchFailedItem>, folded: Array<BatchFoldedItem>, };

/**
 * 快速打开与全局搜索的范围（票 146）：默认当前工作目录，也可切换为整个项目。
 */
export type SearchScope = { "kind": "currentWorkspace", workspaceId: string, } | { "kind": "wholeProject", projectId: string, };

/**
 * 跨根遍历或搜索时因目录不可用而诚实跳过的 Workspace（票 146）。
 */
export type SkippedWorkspace = { workspaceId: string, workspaceLabel: string, rootPath: string, problem: DirectoryProblem, };

/**
 * 快速打开清单中的一项文件，携带来源 Workspace 标注（票 146）。
 */
export type ListedFile = { workspaceId: string, workspaceLabel: string, path: string, };

/**
 * 一个读不到的文件或目录，携带来源 Workspace 标注（票 146）。
 */
export type UnreadablePath = { workspaceId: string, workspaceLabel: string, path: string, problem: FileProblem, };

/**
 * 快速打开的文件清单：此刻遍历当前 Workspace 或整个项目得到（不依赖索引），遵守忽略规则与默认排除。
 */
export type ListFiles = { "outcome": "listed", files: Array<ListedFile>, truncated: boolean, unreadable: Array<UnreadablePath>, skippedWorkspaces: Array<SkippedWorkspace>, } | { "outcome": "notListed", reason: FileRefusal, };

/**
 * 一次全局搜索（票 22「全局搜索」，不含替换；票 146 多根范围）。`include`／`exclude` 是相对各根目录的 glob。
 */
export type SearchQuery = { 
/**
 * 搜索范围；缺省时默认当前选定 Workspace。
 */
scope?: SearchScope, text: string, caseSensitive: boolean, wholeWord: boolean, regex: boolean, include: Array<string>, exclude: Array<string>, 
/**
 * 也搜索忽略规则与默认排除命中的文件（`.git` 仍不搜索）。
 */
includeIgnored: boolean, };

export type SearchOutcome = { "outcome": "searched", files: Array<FileMatches>, stats: SearchStats, } | { "outcome": "invalidPattern", detail: string, } | { "outcome": "invalidGlob", glob: string, detail: string, } | { "outcome": "refused", reason: FileRefusal, };

/**
 * 一个文件中的匹配，携带来源 Workspace 标注；`version` 是搜索时读到的磁盘版本：之后文件变了，位置可能不再准确。
 */
export type FileMatches = { workspaceId: string, workspaceLabel: string, path: string, version: FileVersion, matches: Array<TextMatch>, };

/**
 * 一处匹配：行、列从 1 开始，列与长度按 UTF-16 单元计（与编辑器一致）；`before`／`text`／`after`
 * 是该行中匹配前后的上下文（过长时截短）。
 */
export type TextMatch = { line: number, column: number, length: number, before: string, text: string, after: string, };

/**
 * 搜索的范围与没有搜索的部分。`restricted` 是指向禁区的链接（只计数，不返回内容）；其余链接不跟随，
 * 计入 `links`。
 */
export type SearchStats = { searched: number, matches: number, 
/**
 * 达到哪个上限后停止；结果不完整。
 */
limit: SearchLimit | null, binary: number, tooLarge: number, restricted: number, links: number, unreadable: Array<UnreadablePath>, 
/**
 * 整个项目搜索时因目录不可用而诚实跳过的 Workspace（票 146）。
 */
skippedWorkspaces: Array<SkippedWorkspace>, };

/**
 * 搜索的上限（票 23）：10,000 处匹配、2,000 个文件、30 秒。
 */
export type SearchLimit = "matches" | "files" | "time";

/**
 * 一个未保存缓冲的草稿（票 22「退出与崩溃」、票 51）：保存在应用数据区的核心库，供强制退出后恢复。
 * `base` 是缓冲所依据的磁盘版本。
 */
export type BufferDraft = { workspaceId: string, path: string, target: string, base: FileVersion, encoding: TextEncoding, eol: LineEnding, text: string, };

/**
 * 启动后找到的一份草稿：恢复材料是否完好，以及此刻的磁盘状态。恢复不写磁盘。
 */
export type RecoveredDraft = { path: string, target: string, 
/**
 * 草稿最后一次保存的时间（毫秒）。
 */
savedAt: number, content: DraftContent, disk: DiskState, };

export type DraftContent = { "state": "intact", file: OpenedFile, } | { "state": "damaged", detail: string, };

/**
 * 未保存门控的选择（票 09、票 22「双向同步」）。这只是决定，实际是否落盘见保存结果的记录。
 */
export type GateChoice = "save" | "saveAs" | "diskOnly" | "discard" | "writeFirst" | "cancel" | "withdrawn";

/**
 * 门控涉及的一个缓冲：真实路径与它所依据的磁盘版本。
 */
export type GateFile = { target: string, base: string, };

/**
 * UI 记录发送任务时的门控决定。
 */
export type GateDecision = { workspaceId: string, choice: GateChoice, files: Array<GateFile>, };

export type BufferGateEvent = { "kind": "probe", request: EditorBufferProbe, } | { "kind": "asked", request: BufferGateRequest, } | { "kind": "withdrawn", id: string, };

export type BufferGateRequest = { id: string, workspaceId: string, runId: string | null, files: Array<GateFile>, };

export type EditorBufferProbe = { id: string, workspaceId: string, targets: Array<string>, };

/**
 * 尚未保存的实际模型：本地编辑器实例、模型和修订的身份，只用于重新核对这次写入。
 */
export type LiveGateFile = { target: string, base: string, model: string, };

export type EditorProbeAnswer = { "kind": "checked", files: Array<LiveGateFile>, } | { "kind": "otherOwner", target: string, };

/**
 * 某个 Workspace 里此刻正被受管写入的文件（相对根目录）：从写入步开始（含等待未保存缓冲的选择）到它有结局。
 * 文件树据此显示 busy 点，用户对这些文件的新建／重命名／删除先提示「durio 正在修改此文件」。
 */
export type BusyFiles = { workspaceId: string, paths: Array<string>, };

/**
 * 取得数据区独占权后的五步启动结果（票 21、票 74）。核心库未就绪时，后续三项为空。
 */
export type StartupReport = { 
/**
 * 应用数据区目录。
 */
dataArea: string, previousExit: PreviousExit, store: StoreStartup, 
/**
 * 这个启动页是否提供迁移前快照恢复（票 115／152）；宿主允许恢复用同一判定。
 */
snapshotRestore: boolean, 
/**
 * 这个启动页是否提供从完整备份恢复（票 152）；宿主允许恢复用同一判定。
 */
fullBackupRestore: boolean, 
/**
 * 这个启动页是否提供新建空库（历史不可用）（票 152）；仅核心库损坏或无法读取时为真。
 */
freshStoreReset: boolean, 
/**
 * 快照或完整备份恢复后的第一次启动按撤销与清除账本重放的条数（票 129／151）；不是这样的启动为 None。
 */
ledgerReplay: number | null, isolation: IsolationCheck | null, gateway: GatewayStartup | null, toolchain: ToolchainStartup | null, };

export type StartupPhase = "data" | "isolation" | "gateway" | "toolchain";

export type StartupProgress = { "state": "running", step: StartupPhase, migration: MigrationProgress | null, } | { "state": "finished", report: StartupReport, } | { "state": "failed", detail: string, };

/**
 * 核心库迁移进行到哪里（票 117）：先保存迁移前快照，再逐条执行 schema 迁移。
 */
export type MigrationProgress = { "kind": "snapshot" } | { "kind": "migrating", step: number, of: number, };

export type GatewayStartup = { "state": "connected", attempts: number, protocolVersion: number, nodeVersion: string, } | { "state": "failed", attempts: number, failure: GatewayFailure, };

export type ToolchainStartup = { "state": "checked", view: ToolchainView, } | { "state": "unavailable", detail: string, };

/**
 * 上一个持有应用数据区的实例是否正常退出。
 */
export type PreviousExit = { "kind": "clean" } | { "kind": "abnormal", marker: string, } | { "kind": "corruptHalt", marker: string, };

/**
 * 打开核心库的结果。除 `Ready` 外都表示启动被阻止，各变体只带已经实际完成的步骤。
 */
export type StoreStartup = { "state": "ready", integrity: IntegrityCheck, schema: SchemaChange, } | { "state": "unreadable", detail: string, } | { "state": "versionUnreadable", integrity: IntegrityCheck, detail: string, } | { "state": "damaged", findings: Array<string>, } | { "state": "storageUnavailable", kind: StorageStartupIssue, integrity: IntegrityCheck, detail: string, } | { "state": "newerSchema", integrity: IntegrityCheck, found: number, supported: number, } | { "state": "snapshotFailed", integrity: IntegrityCheck, from: number, to: number, detail: string, } | { "state": "writeOpenFailed", integrity: IntegrityCheck, from: number, to: number, detail: string, snapshot: PreMigrationSnapshot | null, } | { "state": "migrationFailed", integrity: IntegrityCheck, from: number, to: number, 
/**
 * 失败的那条迁移把库升到的版本。
 */
failedVersion: number, detail: string, snapshot: PreMigrationSnapshot | null, };

/**
 * 启动阶段遭遇的非损坏存储阻止类别（票 171）。
 */
export type StorageStartupIssue = "diskFull" | "ioError";

/**
 * 打开前的核心库完整性核对（`PRAGMA quick_check`）；上次未正常退出时执行。
 */
export type IntegrityCheck = "notRun" | "passed";

export type SchemaChange = { "kind": "created", version: number, } | { "kind": "current", version: number, } | { "kind": "upgraded", from: number, to: number, snapshot: PreMigrationSnapshot, };

/**
 * 一次迁移前快照（`VACUUM INTO`）及核对它所需的事实。
 */
export type PreMigrationSnapshot = { path: string, 
/**
 * 快照内的 schema 版本，等于迁移前核心库的版本。
 */
schemaVersion: number, bytes: number, sha256: string, };

/**
 * 快照恢复可选的迁移前快照（票 115）：数据区 `backups/` 里的全部快照与本构建支持的版本。
 */
export type SnapshotRestoreOptions = { dataArea: string, 
/**
 * 本构建的核心库版本；版本更高的快照不可选。
 */
supported: number, 
/**
 * 按保存时间从新到旧。
 */
snapshots: Array<SnapshotChoice>, };

export type SnapshotChoice = { 
/**
 * `backups/` 里的文件名，恢复时用它指定快照。
 */
name: string, path: string, 
/**
 * 保存时间（Unix 毫秒），取自文件名里的 UUIDv7。
 */
savedAt: number, schema: SnapshotSchema, 
/**
 * 本构建不能恢复这份快照的原因；为空时可选。列出与恢复用同一判定（票 115）。
 */
refusal: string | null, };

/**
 * 快照文件头里的 schema 版本；只读字节，不以 SQLite 打开。
 */
export type SnapshotSchema = { "kind": "version", version: number, } | { "kind": "unreadable", detail: string, };

/**
 * 快照恢复已完成：之后重新走启动流程。
 */
export type SnapshotRestored = { snapshot: string, 
/**
 * 被替换的核心库（连同 WAL 与共享内存文件）所在的目录。
 */
replaced: string, };

export type RunChanged = { runId: string, };

/**
 * 运行中的输出（已脱敏的累计文本）。Run 结束后以核心库里的输出为准。
 */
export type RunOutputUpdate = { runId: string, text: string, };

/**
 * 能否提交一次输入，以及不能的原因。由宿主依据实际观测与配置判定。
 */
export type RunReadiness = { 
/**
 * 可派发时为 None；否则为不能派发的原因（模型服务、Gateway、隔离自检或项目工具链）。
 */
blocked: string | null, 
/**
 * 本次启动的隔离自检结果（票 25、票 55）；未通过时不开始新 Run，浏览、编辑与诊断照常。
 */
isolation: IsolationCheck, 
/**
 * 宿主当前的模型服务配置（不含凭证）。
 */
modelService: ModelServiceView | null, };

/**
 * 应用启动时的一次隔离自检：经真实的执行监督器与 Seatbelt profile 做阳性／阴性对照
 * （Workspace canary 可读写；应用数据区 canary、主目录与 loopback 被拒）。每 Run 不复查。
 */
export type IsolationCheck = { "state": "pending" } | { "state": "passed" } | { "state": "failed", detail: string, };

export type ModelServiceView = { 
/**
 * 配置给出的服务名称，例如 `fake-upstream (test)`。
 */
label: string, modelId: string, protocol: string, 
/**
 * 上游地址（不含凭证）。
 */
baseUrl: string, 
/**
 * 凭证来源描述，例如「环境变量 DURIO_FAKE_UPSTREAM_KEY」或「登录钥匙串 opendesign（设置修订 2）」；不含值。
 */
credentialSource: string, };

/**
 * 单路径模型服务（OpenDesign Responses）的非秘密设置（票 15、票 69）。凭证只以命名引用出现。
 */
export type ModelSettings = { 
/**
 * 服务名称，例如 `OpenDesign`。
 */
label: string, 
/**
 * 上游地址：https；http 只用于本机回环地址。
 */
baseUrl: string, 
/**
 * 实际发送的 model ID。
 */
modelId: string, 
/**
 * 命名凭证引用：登录钥匙串中 generic password 的账户名（service 见 [`ModelSettingsView::keychain_service`]）。
 */
credentialName: string, };

/**
 * 核心库里的一个设置修订。每次保存追加一个修订，旧修订不改写。
 */
export type SavedModelSettings = { revision: number, 
/**
 * UTC 毫秒。
 */
savedAt: number, settings: ModelSettings, 
/**
 * 修订所属的模型服务（票 70）：删除之后再保存的是另一个服务，已删除服务的旧 Run 不随新设置恢复发送。
 */
serviceId: number, 
/**
 * 该服务此刻的使用状态。
 */
state: ModelServiceState, };

/**
 * 模型服务的使用状态（票 15、票 70）。停用、撤权与删除对新 Run 和旧 Run 的后续发送（含重试）都在最终发送边界生效；
 * 已经发出的请求照常收尾并如实记录。本地状态不代表服务商已撤销凭证。
 */
export type ModelServiceState = "enabled" | "disabled" | "revoked" | "deleted";

/**
 * 用户对模型服务使用状态的一次变更（票 70）。
 */
export type ModelServiceChange = "disable" | "enable" | "revoke" | "delete";

/**
 * 一次使用状态变更生效后的设置，以及变更时仍在进行、依赖该服务的 Run（撤权时它们已被请求停止）。
 */
export type ModelServiceChanged = { view: ModelSettingsView, affectedRuns: Array<string>, };

/**
 * Run 受理时交给 Provider 的模型参数与限制（票 15、票 70）：实际值、来源与参数调整规则版本。
 */
export type ModelParameters = { limits: ModelLimits, source: ParameterSource, 
/**
 * 参数调整规则的版本；P1 没有调整规则，为空。
 */
rulesVersion: number | null, };

/**
 * 模型参数的来源。
 */
export type ParameterSource = "adapterDefault";

/**
 * 读写钥匙串中命名凭证失败的原因；`code` 是系统给出的原始 OSStatus。
 */
export type CredentialProblem = { "kind": "missing" } | { "kind": "denied", code: number, } | { "kind": "unavailable", code: number, } | { "kind": "failed", code: number, } | { "kind": "notText" };

/**
 * 已保存设置的命名凭证此刻在登录钥匙串中的状态；每次读取时核对，不保存。
 */
export type CredentialState = { "state": "notConfigured" } | { "state": "available" } | { "state": "problem", problem: CredentialProblem, };

/**
 * 模型服务的来源：新 Run 受理时选用的，或 Run 的 Binding 记下的。
 */
export type ModelSource = { "kind": "environment" } | { "kind": "settings", revision: number | null, };

/**
 * 新 Run 此刻会选用的模型服务（票 70）：每次受理按此刻的来源、最新设置修订与服务状态解析；进行中的 Run 不受影响。
 */
export type ActiveModel = { "kind": "notConfigured" } | { "kind": "ready", source: ModelSource, service: ModelServiceView, } | { "kind": "unusable", source: ModelSource, reason: string, };

/**
 * 模型服务设置面板读到的全部事实。
 */
export type ModelSettingsView = { 
/**
 * 最新的设置修订；从未保存为空。
 */
saved: SavedModelSettings | null, 
/**
 * `saved` 的命名凭证此刻的状态。
 */
credential: CredentialState, active: ActiveModel, 
/**
 * 命名凭证在登录钥匙串中的 service 名（由应用 identifier 派生）。
 */
keychainService: string, };

/**
 * 设置中的一项。
 */
export type ModelSettingsField = "label" | "baseUrl" | "modelId" | "credentialName" | "credential";

/**
 * 一次保存的结果。
 */
export type SaveModelSettings = { "outcome": "saved", view: ModelSettingsView, } | { "outcome": "notSaved", reason: NotSavedReason, };

/**
 * 设置没有保存的原因。除 `Store` 外，核心库与钥匙串都没有变化。
 */
export type NotSavedReason = { "kind": "invalid", field: ModelSettingsField, detail: string, } | { "kind": "carriesCredential", field: ModelSettingsField, } | { "kind": "keychain", problem: CredentialProblem, } | { "kind": "store", detail: string, credentialWritten: boolean, };

/**
 * UI 提交的一次输入（票 07、票 60）。界面为每次提交铸造幂等键；没有收到受理结果时以同一键、同一内容重试。
 */
export type TurnSubmission = { workspaceId: string, 
/**
 * 继续的 Task（同一目标的下一 Turn）；None 表示新目标，建立新的 Session／Task。
 */
taskId: string | null, input: string, 
/**
 * 用户加入这一 Turn 的文件或选区，按加入顺序；发送时由宿主读取并保存内容快照。
 */
attachments: Array<AttachmentRequest>, 
/**
 * 发送前未保存门控的决定（票 51，[`GateDecision`] 登记后的身份）；没有未保存缓冲时为 None。
 */
gateDecision: string | null, idempotencyKey: string, };

/**
 * 用户加入下一 Turn 的一项上下文（票 22「添加到上下文」、票 148 跨 Workspace 附件）。路径相对所属 Workspace 根目录。
 */
export type AttachmentRequest = { "kind": "gitConflicts" } | { "kind": "file", path: string, workspaceId?: string, } | { "kind": "selection", path: string, workspaceId?: string, startLine: number, endLine: number, text: string, base: string, };

/**
 * 宿主对一次提交的受理结果（票 07、票 19）。界面为每次提交铸造幂等键，没有收到受理结果时以同一键、同一内容
 * 重试；宿主在核心库提交事务之后才返回受理。
 */
export type RunAcceptance = { "kind": "accepted", run: RunSummary, replayed: boolean, } | { "kind": "queued", queueItem: QueuedRunView, replayed: boolean, } | { "kind": "conflict", runId: string, } | { "kind": "erased", runId: string, };

/**
 * 应用级执行并发设置（票 173）：全局持久化于核心库，随完整备份保留，不受项目清除影响。
 */
export type ExecutionSettings = { 
/**
 * 同时推进的 Run 上限（1–4，默认 2）。
 */
maxConcurrentRuns: number, };

/**
 * 应用全局并发槽位占用快照（票 173）：单源取自宿主协调锁 `active_slot_count_locked` 与 `execution_settings`，
 * 界面直接展示该权威计数，绝不按单项目分页前端重算。
 */
export type ExecutionOccupancy = { 
/**
 * 当前应用全局实际占用的并发槽位数（跨全部项目，含运行中、未释锁暂停、恢复占槽与在途认领）。
 */
active: number, 
/**
 * 当前应用全局并发上限（1–4，默认 2）。
 */
max: number, };

/**
 * 持久化 Run 队列条目的原子认领状态（票 173）。
 */
export type QueueItemState = "queued" | "claiming" | "starting" | "dispatched" | "cancelled" | "reconcileNeeded";

/**
 * 排队项在 FIFO 队列中的手动调序方向（票 173）。
 */
export type QueueReorderDirection = "up" | "down";

/**
 * 从核心库读回的一条 Run 队列记录（票 173）。
 */
export type QueuedRunView = { id: string, projectId: string, workspaceId: string, workspaceRoot: string, workspaceLabel: string, sessionId: string | null, taskId: string | null, turnId: string | null, input: string, position: number, state: QueueItemState, waitReason: string | null, runId: string | null, 
/**
 * 崩溃重启后保留的未交出排队项：不自动启动，等待用户明确确认启动或取消（票 173）。
 */
needsUserConfirm: boolean, createdAt: number, updatedAt: number, cancelledAt: number | null, };

/**
 * 进行中 Run 的追加指示状态（票 173、票 20 三态 meta）。
 */
export type FollowUpState = "queued" | "acceptedWaitingBoundary" | "adopted" | "unconsumed" | "cancelled" | "unsupported";

/**
 * 属于某个 Run 的一条独立追加 Turn 及其生效状态（票 173）。
 */
export type RunFollowUpView = { id: string, runId: string, turnId: string, seqInRun: number, input: string, state: FollowUpState, adoptedAtEventSeq: number | null, reason: string | null, createdAt: number, updatedAt: number, turn: TurnView, };

/**
 * UI 向进行中 Run 提交的一条同目标追加指示（票 173）。
 */
export type FollowUpSubmission = { runId: string, workspaceId: string, input: string, attachments: Array<AttachmentRequest>, gateDecision: string | null, idempotencyKey: string, };

/**
 * 宿主对在途追加提交的答复（票 173）。
 */
export type FollowUpAcceptance = { "kind": "accepted", followup: RunFollowUpView, replayed: boolean, } | { "kind": "requiresChoice", reason: string, runWorkspaceId: string, requestedWorkspaceId: string, } | { "kind": "conflict", followupId: string, } | { "kind": "erased", followupId: string, };

/**
 * 从核心库读回的 Run。
 */
export type RunSummary = { id: string, 
/**
 * 本 Run 推进的 Task 与其 Session；同一目标的后续 Turn 沿用它们（票 03、票 60）。
 */
taskId: string, sessionId: string, 
/**
 * 本 Run 由哪个 Turn 触发，以及它是该 Task 的第几个 Turn（从 1 开始，按受理顺序）。
 */
turnId: string, turnSeq: number, 
/**
 * 本 Run 所属 Project（票 148）；同一 Task 跨同项目 Workspace 续作时保持不变。
 */
projectId: string, workspaceId: string, workspaceRoot: string, 
/**
 * 目标 Workspace 的展示名称（取自本 Run 不可变的历史根路径末级目录名，票 148）。
 */
workspaceLabel: string, 
/**
 * 目标 Workspace 是否已从项目软移除（`workspace.removed_at IS NOT NULL`，票 148）。
 */
workspaceRemoved: boolean, 
/**
 * 本次已接受的用户输入（Turn）。
 */
input: string, status: RunStatus, 
/**
 * Provider 输出（已脱敏）。执行中为至今已记录的流式输出（没有时为 None），结束后为最终输出。
 */
output: string | null, 
/**
 * Trace 无法继续可靠记录时的原因；None 表示未发现记录缺口。
 */
traceGap: string | null, acceptedAt: number, endedAt: number | null, modelRequestCount: number, 
/**
 * 用户的停止请求（票 59）；没有时为 None。与 `status` 分开：请求之后 Run 仍可能在收束，结束原因以实际为准。
 */
stopRequest: RunStopRequest | null, 
/**
 * 进程收束仍未确认的 ToolCall 数（票 59）：大于 0 时 Run 的停止未决，Workspace 写入占用保持。
 */
unsettledProcesses: number, 
/**
 * 尚未结束的暂停（票 58）；没有时为 None。与结束状态、待批审批与控制请求分别表达。
 */
pause: RunPause | null, 
/**
 * 宿主重开后启动时把它结束的时刻（票 72）：上次退出时它仍未结束，原执行已随之结束，不能重连；需要继续时由用户
 * 在该 Task 中发送，宿主创建新 Run。正常结束的 Run 为 None。
 */
reconciledAt: number | null, 
/**
 * 本 Run 最后一次 Attempt 以无法连接上游结束（[`AttemptState::UpstreamUnreachable`]）。界面据此把模型阶段的失败
 * 说成连不上模型服务，不去解析 Provider 转述的错误文本；错误原文仍在各 Attempt 记录里。
 */
lastAttemptUnreachable: boolean, 
/**
 * 做过追踪内容清理的时刻（票 129）：对话、请求、流事件、回复、工具参数与结果、附件都已删除，只留骨架、用量
 * 与费用。界面在原内容处显示「内容已清理」。没有清理过为 None。
 */
contentClearedAt: number | null, 
/**
 * 本 Run 关联的追加 Turn 总数（票 173）。
 */
followupCount: number, 
/**
 * 本 Run 尚未进入模型上下文（排队中／等待安全边界）的追加 Turn 数（票 173）。
 */
pendingFollowupCount: number, };

/**
 * Run 列表的一页（票 132）：新的在前；`next` 是读下一页时交回的位置，没有更早的 Run 时为 None。
 */
export type RunPage = { runs: Array<RunSummary>, next: number | null, };

/**
 * 一次 Trace 导出的结果（票 131）：导出目录，导出的 Run 数，以及 manifest 缺口清单的条数。
 */
export type TraceExport = { directory: string, runs: number, gaps: number, };

/**
 * Run 列表上的选择（票 132），供清除与导出共用：选中的若干 Run，或当前 Workspace 里某时刻之前受理的全部 Run。
 * 后者由宿主按时刻求出 Run 集合，不靠界面翻完全部页。
 */
export type RunSelection = { "kind": "runs", runIds: Array<string>, } | { "kind": "before", before: number, };

/**
 * 追踪内容清理不处理的 Run 的原因（票 129）：先结束它。
 */
export type CleanupRefusal = "running" | "paused" | "pinned" | "pendingReview" | "conflict" | "restoring" | "processesRunning" | "processesUnconfirmed";

export type SkippedRun = { runId: string, reason: CleanupRefusal, };

/**
 * 清理后仍被其他记录引用、因此仍在本机的一份附件（票 129）。
 */
export type SharedAttachment = { runId: string, 
/**
 * 附件相对 Workspace 根目录的路径；没有单一路径时为 None。
 */
path: string | null, };

/**
 * 一次追踪内容清理的结果，或它的预演（确认框据此写明范围，票 129）。
 */
export type ContentCleanup = { 
/**
 * 本次清理（预演时为将要清理）的 Run。
 */
cleared: Array<string>, 
/**
 * 之前已经清理过、这次没有额外效果的 Run。
 */
alreadyCleared: Array<string>, 
/**
 * 不能清理而跳过的 Run 及原因。
 */
skipped: Array<SkippedRun>, sharedAttachments: Array<SharedAttachment>, 
/**
 * 仍可能含被清理原文的应用内副本（评审修复 D-2）：晚于其中最早一个 Run 的迁移前快照、失败材料与被替换库。
 * 执行之后各自带结局；默认保留。
 */
copies: Array<InAppCopy>, 
/**
 * 未能核实副本时的原因（评审修复 D-2，同 [`TraceErasure::copies_unverified`]）。
 */
copiesUnverified: string | null, };

/**
 * 仍含所选 Run 记录的一份应用内副本（票 130）。
 */
export type InAppCopy = { kind: InAppCopyKind, path: string, 
/**
 * 副本建立的时刻（毫秒）。
 */
savedAt: number, 
/**
 * 执行之后这份副本的结局；预演时为 None（评审修复 S-1）。
 */
outcome: CopyOutcome | null, };

export type InAppCopyKind = "snapshot" | "failedSnapshot" | "replaced";

/**
 * 用户在确认框里对应用内副本的选择（评审修复 S-1）：看见了哪些、勾选删除哪些（路径）。不在 `shown` 里的副本
 * 没有经过确认，执行时不删除。
 */
export type CopyChoice = { shown: Array<string>, delete: Array<string>, };

/**
 * 彻底清除提交之后一份应用内副本的结局（评审修复 S-1）。
 */
export type CopyOutcome = { "kind": "deleted" } | { "kind": "kept" } | { "kind": "notConfirmed" } | { "kind": "failed", reason: string, };

/**
 * 一次追踪彻底清除的结果，或它的预演（票 130）。
 */
export type TraceErasure = { 
/**
 * 本次清除（预演时为将要清除）的 Run。
 */
erased: Array<string>, 
/**
 * 不能清除而跳过的 Run 及原因。
 */
skipped: Array<SkippedRun>, 
/**
 * 清除后仍被其他记录引用、因此仍在本机的附件。
 */
sharedAttachments: Array<SharedAttachment>, 
/**
 * 仍含这些记录的应用内副本：晚于其中最早一个 Run 的迁移前快照与失败材料，以及被替换库。
 */
copies: Array<InAppCopy>, 
/**
 * 未能核实哪些副本仍含这些记录（读取副本目录失败）时的原因；列出的副本可能不全（评审修复 S-1）。
 */
copiesUnverified: string | null, };

/**
 * 彻底清除留下的「历史缺口」（票 130）：只含范围与时间，不含金额与内容。
 */
export type HistoryGap = { workspaceId: string, 
/**
 * 被清除的 Run 所属的 Task（其中一些可能已随之删除）。
 */
taskIds: Array<string>, 
/**
 * 被清除的 Run 中最早与最晚的受理时刻。
 */
from: number, to: number, erasedAt: number, };

/**
 * 用户对一个 Run 的停止请求：请求事实与它实际让哪些东西停下分开记录。
 */
export type RunStopRequest = { requestedAt: number, reason: string, };

/**
 * 宿主对一次停止请求的处理结果，附 Run 此刻的状态。
 */
export type StopAnswer = { "kind": "stopping", run: RunSummary, } | { "kind": "repeated", run: RunSummary, } | { "kind": "ended", run: RunSummary, };

/**
 * 任务级停止中单个条目的资源类别（票 174）。
 */
export type TaskStopItemKind = "run" | "queuedRun" | "unsettledProcess" | "backgroundJob";

/**
 * 任务级停止逐项报告中的单条结果（票 174；遵循「结果如实列出被跳过的对象」）。
 */
export type TaskStopItem = { kind: TaskStopItemKind, id: string, label: string, reason: string, };

/**
 * 与该 Task 关联的独立后台作业摘要（票 174：`include_background_jobs == false` 时单列清单）。
 */
export type AssociatedBackgroundJob = { jobId: string, instanceId: string, sessionId: string, command: string, workspaceLabel: string, state: string, readOnlyVerified: boolean, };

/**
 * `stop_task(task_id, include_background_jobs)` 的结构化逐项报告（票 174）。
 */
export type TaskStopReport = { taskId: string, includeBackgroundJobs: boolean, stopped: Array<TaskStopItem>, stopping: Array<TaskStopItem>, cancelledQueued: Array<TaskStopItem>, pendingUnsettled: Array<TaskStopItem>, skipped: Array<TaskStopItem>, failed: Array<TaskStopItem>, associatedBackgroundJobs: Array<AssociatedBackgroundJob>, };

/**
 * Run 的暂停（票 58、票 10「暂停、停止与控制范围」、票 172）。暂停只是不再开启新步骤：到达安全边界并结算批次后释放
 * 裸 `WriteLease`（有未收束进程、活跃服务／作业或结算失败时保留并注明原因），不表示 Run 已结束或资源已停止。
 */
export type RunPause = { "state": "pausing", pauseId: string, requestedAt: number, } | { "state": "paused", pauseId: string, requestedAt: number, pausedAt: number, 
/**
 * 已释放 Workspace 写入归属的时刻；仍保留归属或历史记录未记载时为 None（票 172）。
 */
leaseReleasedAt: number | null, 
/**
 * 仍保留 Workspace 写入归属的原因（如结算失败、未收束进程、活跃服务或可写作业；票 172）。
 */
leaseHoldReason: string | null, 
/**
 * 用户已请求继续、正在排队重新取得 Workspace 写入归属并核对磁盘变化（票 172）。
 */
resuming: boolean, };

/**
 * 用户对 Run 的控制请求（票 58）。
 */
export type RunControlKind = "pause" | "resume";

/**
 * 宿主对一次控制请求的处理结果。
 */
export type RunControlOutcome = { "kind": "applied" } | { "kind": "repeated" } | { "kind": "refused", detail: string, } | { "kind": "needsRebuild", detail: string, };

/**
 * 一次已记录的控制请求与其结果。
 */
export type RunControlView = { kind: RunControlKind, 
/**
 * 作用的暂停；没有可作用的暂停时为 None。
 */
pauseId: string | null, requestedAt: number, outcome: RunControlOutcome, };

/**
 * 宿主对一次控制请求的答复：结果与 Run 此刻的状态。
 */
export type RunControlAnswer = { outcome: RunControlOutcome, run: RunSummary, };

export type RunStatus = { "state": "accepted" } | { "state": "running" } | { "state": "completed" } | { "state": "failed", stage: RunFailureStage, detail: string, } | { "state": "aborted", detail: string, };

export type RunFailureStage = "dispatch" | "gateway" | "adapter" | "model";

/**
 * Run 的详情：Provider Binding、逐次模型调用与 ToolCall，全部从核心库读取。
 */
export type RunDetail = { run: RunSummary, binding: ProviderBinding, modelRequests: Array<ModelRequestView>, toolCalls: Array<ToolCallView>, 
/**
 * 本 Run 建立过的 Change Batch，按建立顺序。
 */
changeBatches: Array<ChangeBatchView>, 
/**
 * 触发本 Run 的 Turn 及其上下文记录。
 */
turn: TurnView, 
/**
 * 本 Run 的越界审批（票 57），按请求顺序。
 */
approvals: Array<ApprovalView>, 
/**
 * 本 Run 收到的暂停／继续请求及其结果（票 58），按请求顺序；重复与迟到的请求也在内。
 */
controls: Array<RunControlView>, 
/**
 * 本 Run 的在途追加 Turn（票 173），按 `seq_in_run` 顺序。
 */
followups: Array<RunFollowUpView>, };

export type RecoveryTarget = { "kind": "toolCall", toolCallId: string, } | { "kind": "instance", sessionId: string, instanceId: string, };

/**
 * 用户的说明与裁定时刻；不是 OS 核对或命令执行结果。`applies` 表示对象仍与确认时相同。
 */
export type UserProcessRelease = { confirmedAt: number, note: string, applies: boolean, };

/**
 * 原宿主遗留对象的持久快照。原 collection 保留，用户裁定单列；可用性由当前宿主重新核对。
 */
export type ProcessRecovery = { id: string, 
/**
 * 来源 Run；无来源 Run 的独立后台作业实例（`source_run_id = NULL`）为 None（票 176）。
 */
runId: string | null, 
/**
 * 关联的后台作业 ID（非后台作业为 None；票 176）。
 */
jobId?: string, target: RecoveryTarget, command: string, workspaceRoot: string, processLeader: number | null, processStarted: number | null, collection: ProcessCollection, recordedAt: number, canConfirm: boolean, release: UserProcessRelease | null, };

/**
 * 必须针对展示过的具体恢复身份、Run（若有）与原实例，并明确确认停止和填写说明。
 */
export type ConfirmProcessRelease = { recoveryId: string, runId: string | null, target: RecoveryTarget, processesStopped: boolean, note: string, };

export type QuitPhase = "idle" | "review" | "stopping" | "pending" | "ready" | "committing" | "exiting";

export type QuitResourceKind = "run" | "queuedRun" | "toolCall" | "modelAttempt" | "terminal" | "backgroundJob" | "gateway" | "supervisor" | "recording";

export type QuitResourceState = "active" | "queued" | "paused" | "stopping" | "ended" | "unresolved";

export type QuitResource = { kind: QuitResourceKind, id: string, label: string, workspaceRoot: string | null, state: QuitResourceState, detail: string, };

/**
 * 用户只在本轮退出确定结束时放弃的缓冲，由其 Workspace 与真实目标共同标识。
 * `revision` 为编辑器最后确认已持久的修订；None 表示它没有这份草稿。
 */
export type QuitDiscard = { workspaceId: string, target: string, revision: number | null, };

/**
 * id 只属于本次退出；所有确认与取消都必须匹配，旧请求不能作用于下一次退出。
 */
export type QuitView = { revision: number, id: string | null, phase: QuitPhase, resources: Array<QuitResource>, problems: Array<string>, };

/**
 * 一个 Turn 的来源与上下文（票 60、票 11「用户输入与准备」）。
 */
export type TurnView = { id: string, 
/**
 * 发送前未保存门控的选择（票 51）；发送时没有未保存缓冲为 None。
 */
gateChoice: GateChoice | null, 
/**
 * Run 开始时加载的说明文件、读取的项目清单与用户加入的附件，按准备顺序。None 表示该 Turn 受理时
 * 没有记录上下文（早于票 60 的 Run：只交出了输入本身）。
 */
context: Array<ContextItem> | null, };

/**
 * 一项上下文记录：从哪里来、依据的文件版本，以及实际交给模型的内容或没有交出的原因。
 */
export type ContextItem = { 
/**
 * 在本 Turn 上下文中的序号，从 1 开始。
 */
ordinal: number, role: ContextRole, 
/**
 * 本项上下文的来源 Workspace ID（票 148）；早于票 148 的旧记录或无单一 Workspace 来源时为 None。
 */
workspaceId?: string, 
/**
 * 本项上下文的来源 Workspace 展示名称（末级目录名，票 148）。
 */
workspaceLabel?: string, 
/**
 * 相对来源 Workspace 根目录的路径；项目事实与全局指令没有工作目录路径，为 None。
 */
path: string | null, 
/**
 * 选区的行范围（含两端）；整个文件为 None。
 */
lines: LineRange | null, 
/**
 * 读取时的磁盘版本；没有读到文件时为 None。
 */
version: FileVersion | null, state: ContextState, 
/**
 * 按路径触发本项上下文的工作目录相对路径（如规则文件按路径命中时的触发路径，票 155 建表预留）；无触发路径或历史记录为 None。
 */
triggerPath?: string, };

export type ContextRole = "globalInstructions" | "instructionFile" | "ruleFile" | "projectManifest" | "projectFacts" | "attachment";

export type LineRange = { start: number, end: number, };

export type ContextState = { "state": "sent", snapshot: string, bytes: number, truncated: boolean, } | { "state": "read" } | { "state": "notLoaded", reason: string, } | { "state": "absent" } | { "state": "missing", reason: string, };

/**
 * Run 接受时固定的 Provider Binding 与模型路径。
 */
export type ProviderBinding = { 
/**
 * Run 冻结的模型服务身份；旧记录只从持久设置修订回填。开发接缝或无依据的旧记录为空。
 */
serviceId: number | null, agentProvider: string, sdkPackage: string, sdkVersion: string, adapterVersion: string, modelService: string, modelId: string, protocol: string, upstreamBaseUrl: string, 
/**
 * Provider 实际使用的中继端点（不含 token）。
 */
relayEndpoint: string, 
/**
 * 受理时实际使用的凭证来源描述（不含值）；早于票 69 的 Run 没有记录，为空（缺失）。
 */
credentialSource: string | null, 
/**
 * 受理时选用的来源（开发接缝或设置修订，票 70）：本 Run 之后的每次发送都按它冻结的地址、模型与凭证引用；
 * 早于票 70 的 Run 没有记录，为空。
 */
modelSource: ModelSource | null, 
/**
 * 受理时交给 Provider 的参数与限制（票 70）；早于票 70 的 Run 没有记录，为空。
 */
parameters: ModelParameters | null, };

export type ModelRequestView = { id: string, 
/**
 * 本 Run 内第几次模型调用，从 1 开始。
 */
seq: number, attempts: Array<AttemptView>, 
/**
 * 本次请求首次把哪些 ToolCall 的结果交给模型（来源 ToolCall）；按请求原文里的工具调用标识关联。
 */
sourceToolCallIds: Array<string>, };

export type AttemptView = { id: string, attemptNo: number, method: string, 
/**
 * 上游请求路径（相对上游 base URL）。
 */
path: string, state: AttemptState, recordedAt: number, sentAt: number | null, 
/**
 * 宿主实际发送时使用的非秘密凭证观察版本。旧尝试或未发送时为空。
 */
credentialVersion: string | null, 
/**
 * 宿主登记发送时已提交的价格簿修订号。旧尝试或未发送时为空。
 */
priceBookRevision: number | null, httpStatus: number | null, endedAt: number | null, 
/**
 * 服务商返回的 usage：最终报告与之前的累计快照分开保留。
 */
usage: AttemptUsage, 
/**
 * 错误摘要（已脱敏）；完整错误体在响应记录里。
 */
error: string | null, 
/**
 * 是否已保存响应记录（请求记录总在 Attempt 登记前保存）。
 */
hasResponseRecord: boolean, };

export type AttemptState = "inFlight" | "completed" | "upstreamFailed" | "httpError" | "streamInterrupted" | "upstreamUnreachable" | "unrecorded";

/**
 * 一次 shell ToolCall（Host Tool Execution），从核心库读取。
 */
export type ToolCallView = { id: string, 
/**
 * 本 Run 内第几次 ToolCall，从 1 开始。
 */
seq: number, 
/**
 * Provider SDK 的工具调用标识。
 */
providerCallId: string, 
/**
 * 模型协议里的工具调用标识（Responses 的 `call_id`）。
 */
modelCallId: string, tool: string, 
/**
 * 实际参数：要执行的命令（已脱敏）。
 */
command: string, workspaceRoot: string, 
/**
 * 实际执行者，目前只有 `executionSupervisor`。
 */
executor: string, 
/**
 * 执行该命令的执行监督器进程；未能启动监督器时为 None。
 */
supervisorPid: number | null, 
/**
 * 宿主为该命令下发的有效授权（Seatbelt profile 的依据）；命令未交给监督器时为 None。
 */
grant: ExecutionGrant | null, 
/**
 * 授权中默认范围之外的部分及其来源（本 Run 的批准或 Workspace 规则，票 57）；没有时为空。
 */
access: Array<GrantedAccess>, 
/**
 * 提出该调用的模型调用（其响应记录里有这个 `model_call_id`）。
 */
proposedBy: string, 
/**
 * 首次把结果交给模型的模型调用；尚未交给模型时为 None。
 */
resultRequestId: string | null, state: ToolCallState, 
/**
 * Provider 是否请求过停止。与 `state` 的实际结局分开：请求停止后命令仍可能自然退出。
 */
stopRequested: boolean, 
/**
 * 宿主为何要求停止它（用户停止 Run、撤销授权、Run 结束或 Gateway 断开，票 59）；没有时为 None。
 * 同样与实际结局分开。
 */
hostStop: string | null, 
/**
 * 命令进程组的组长（其 pid 即组号）；命令没有启动或身份不明时为 None。
 */
processLeader: number | null, 
/**
 * 命令进程组的收束结果；命令没有交给监督器时为 None。
 */
collection: ProcessCollection | null, 
/**
 * 72-A 用户确认释放；与原 OS 收束记录和命令结局分开。旧记录无此项。
 */
userRelease?: UserProcessRelease, 
/**
 * 该 ToolCall 期间观察到的 Git 效果；旧记录、非 Git Workspace 或尚未派发时没有。
 */
gitEffects?: ToolGitEffects, requestedAt: number, endedAt: number | null, 
/**
 * 完整输出的字节数（已保存时）。
 */
outputBytes: number | null, };

export type ToolCallState = { "state": "running" } | { "state": "exited", exitCode: number, signal: number | null, } | { "state": "notStarted", detail: string, } | { "state": "unknown", detail: string, };

/**
 * 宿主为一条命令下发的有效授权（票 25 文件与网络边界）：监督器据此生成 deny-default 的 Seatbelt profile。
 * 只含路径、服务名与端口，不含秘密；也作为该 ToolCall 的授权事实记入核心库。系统路径的只读执行、
 * loopback 与 Unix socket 的拒绝由 profile 固定，不在授权里；`listen` 是其中唯一的本机例外。
 */
export type ExecutionGrant = { 
/**
 * 读写（含其下内容）：Workspace 根、执行侧数据区的替代 home 与本 Run 临时目录、工具链要求的字面路径。
 */
readWrite: Array<string>, 
/**
 * 只读＋执行（含其下内容）：登记的工具链资源。
 */
readOnly: Array<string>, 
/**
 * 用户真实主目录：其下除授予的路径外一概不可见，元数据也不例外。
 */
home: string, 
/**
 * 禁区：即使位于上面的放行范围内也拒绝读写（应用数据区与其中的控制 socket、凭证库）。
 */
denied: Array<string>, 
/**
 * mach-lookup 例外（平台服务名）。
 */
machServices: Array<string>, 
/**
 * 本机监听例外（票 25、票 65）：方向为入站，允许在这些 loopback 端口上 listen 并接受连接。只由宿主为
 * 开发服务器的实例写入，随实例的 profile 固定、随实例结束失效；没有时为空（旧记录读回也为空）。
 */
listen: Array<number>, };

/**
 * 命令进程组的收束结果（票 59）。只有组里已没有运行中的成员才算收束。
 */
export type ProcessCollection = { "state": "collected", forced: boolean, } | { "state": "pending", running: Array<number>, detail: string, };

/**
 * 交互进程输出的来源（票 64、票 10）：没有伪终端时 stdout 与 stderr 分开；有伪终端时只有一条终端字节流，
 * 不能拆回两条。
 */
export type OutputStream = "stdout" | "stderr" | "terminal";

/**
 * 伪终端尺寸（行、列）。
 */
export type TermSize = { rows: number, cols: number, };

export type ExecExit = { "kind": "code", code: number, } | { "kind": "signal", signal: number, };

export type TerminalChanged = { sessionId: string, };

/**
 * 运行方式：在伪终端里（输出是一条终端字节流）或经管道（stdout 与 stderr 分开）。
 */
export type TerminalMode = { "kind": "pty", size: TermSize, } | { "kind": "pipes" };

/**
 * 在指定 Workspace 根目录运行一条命令（`/bin/bash -c`；票 147）。
 */
export type StartTerminal = { 
/**
 * 目标 Workspace ID；宿主核对存在、未移除且目录可用。
 */
workspaceId: string, command: string, mode: TerminalMode, 
/**
 * 开发服务器（票 65）：用户为它指定的 loopback 端口。宿主只给每个实例这一个端口的本机监听例外（入站，至
 * 该实例结束），并核对就绪；端口已被其他进程占用时不启动。普通终端为 None。
 */
servicePort: number | null, 
/**
 * 以只读 Workspace 边界启动（票 174 P0-7）：为 `Some(true)` 时将目标 Workspace 根置于 `grant.read_only`
 * 而非 `grant.read_write`，且不附加可写 Workspace 规则；默认为可写（`None` / `Some(false)`）。
 */
readOnly?: boolean, };

/**
 * 一个 Terminal Session 与它最近的进程实例。
 */
export type TerminalView = { sessionId: string, workspaceId: string, 
/**
 * 所属 Workspace 的可读名称（末级目录名；票 147）。
 */
workspaceLabel: string, 
/**
 * 所属 Workspace 是否已从项目软移除（票 147）；历史与在途记录仍可读可停。
 */
workspaceRemoved: boolean, command: string, 
/**
 * 伪终端时为 true；管道时为 false。
 */
pty: boolean, createdAt: number, instance: TerminalInstanceView, 
/**
 * 开发服务器的端口与最近实例的服务状态；普通终端为 None。
 */
service: ServiceView | null, };

/**
 * 开发服务器（票 65）：本机监听例外的端口、实例实际就绪时的监听地址，以及宿主核对出的服务状态。
 */
export type ServiceView = { port: number, 
/**
 * 这个实例首次核对到就绪时的实际监听地址（如 `127.0.0.1:5173`）；从未就绪时为 None。实例结束后仍保留。
 */
readyAddress: string | null, state: ServiceState, };

/**
 * 服务状态。就绪不凭端口上有人监听：监听要属于这个实例的进程、在 loopback 地址上，且宿主经该地址得到 HTTP
 * 应答。
 */
export type ServiceState = { "state": "starting" } | { "state": "ready", url: string, } | { "state": "unconfirmed", detail: string, } | { "state": "exited" } | { "state": "failed", detail: string, };

/**
 * 一次运行（进程实例）。停止请求与实际结局分开；收束未确认时它仍占着这个会话，不能重启。
 */
export type TerminalInstanceView = { instanceId: string, 
/**
 * 本会话中的第几次运行，从 1 起。
 */
seq: number, state: TerminalState, startedAt: number, 
/**
 * 进程组的组长（命令进程启动后才有）。
 */
leader: number | null, 
/**
 * 进程组处于挂起态时的挂起时刻（毫秒；未挂起或已结束时为 None，票 174）。
 */
suspendedAt: number | null, stopRequestedAt: number | null, 
/**
 * 宿主为何要求停止（用户停止、重启、授权撤销）。
 */
stopReason: string | null, endedAt: number | null, 
/**
 * 进程组的收束结果；还在运行或结局未记下时为 None。
 */
collection: ProcessCollection | null, 
/**
 * 72-A 用户裁定仅解除 Workspace 写入占用，不认定进程退出，也不重新授权实例。
 */
userRelease?: UserProcessRelease, 
/**
 * 启动时有效授权中默认范围之外的部分及来源（保存的 Workspace 规则）。
 */
access: Array<GrantedAccess>, 
/**
 * 仍在运行，而此刻形成的有效授权比它启动时的大：它仍按启动时的边界运行，新授权要重启才生效（票 57）。
 */
restartPending: boolean, 
/**
 * 实例归属（票 65）：用户在工作台启动的，或某个 Run 的 Agent 经宿主工具 `dev_server` 启动的。
 */
owner: InstanceOwner, };

/**
 * 独立后台作业的崩溃脱离存续阶段（票 176）。
 */
export type DetachStage = "none" | "staged" | "armed" | "quitDisarmed";

/**
 * 进程实例归属谁（票 65、票 66）。Run 的实例在该 Run 结束且未被接管时随之收束，不能在工作台重启；监听例外与写入
 * 归属都属于该 Run。接管为 Background Job 的实例不再随来源 Run 收束，按作业自己的授权运行，持有原来的写入归属直到
 * 收束确认。
 */
export type InstanceOwner = { "kind": "user" } | { "kind": "run", runId: string, } | { "kind": "job", jobId: string, 
/**
 * 接管自哪个 Run（Agent 经 `dev_server` 启动）；由用户受管终端转为后台作业时为 None（票 174）。
 */
sourceRunId: string | null, handedOverAt: number, 
/**
 * 作业自己的授权中默认范围之外的部分及来源：来源 Run 的批准改由作业授权（[`AccessSource::Job`]），
 * 重验通过的 Workspace 规则仍依赖该规则。它与启动时的边界相同（Seatbelt profile 随进程固定）。
 *
 * [`AccessSource::Job`]: crate::app::AccessSource::Job
 */
access: Array<GrantedAccess>, 
/**
 * 仅当启动 Seatbelt profile 可证明对目标 Workspace 只读（且与共享 Git 元数据不重叠）时为 true；
 * 历史记录或无法证明者一律为 false（按可写处理；票 174 P0-7）。
 */
readOnlyVerified: boolean, 
/**
 * 独立作业授权到期时刻（毫秒）；无期限时为 None（票 174／176）。
 */
grantExpiresAt: number | null, 
/**
 * 是否为该作业当前的活跃指针实例；按授权重启后的历史旧实例为 false（票 174 1:N）。
 */
currentInstance: boolean, 
/**
 * 崩溃脱离存续阶段（`none | staged | armed | quitDisarmed`；票 176）。
 */
detachStage: DetachStage, 
/**
 * 宿主崩溃重启后经两段式验证重连成功的时刻（毫秒）；非重连实例为 None（票 176）。
 */
reattachedAt: number | null, };

export type TerminalState = { "state": "starting" } | { "state": "running" } | { "state": "exited", exit: ExecExit | null, } | { "state": "startFailed", detail: string, } | { "state": "lost", detail: string, };

/**
 * 一段输出。`index` 在实例内从 0 起逐段递增：重新打开视图时读回的与之后的事件按它接续、去重。
 * `data` 是原始字节的 base64（伪终端的字节流不按文本拆分或改写）。
 */
export type TerminalChunk = { instanceId: string, index: number, stream: OutputStream, data: string, };

/**
 * 宿主保留的一个实例的输出。超过保留上限时丢弃最早的段，`dropped_bytes` 记丢弃了多少字节。
 */
export type TerminalOutput = { instanceId: string, chunks: Array<TerminalChunk>, droppedBytes: number, };

/**
 * 输入、尺寸或停止请求的答复：只对当前仍在运行的那个实例生效，否则拒绝并说明原因。
 */
export type TerminalAnswer = { "kind": "accepted" } | { "kind": "attemptedUnpersisted", detail: string, outcome: ControlOutcomeFacts, } | { "kind": "refused", detail: string, };

/**
 * 检查方法的种类。
 */
export type CheckKind = "requirement" | "test" | "typeCheck" | "build" | "lint" | "script";

/**
 * 计划条目的必需性。排除的条目记下理由，不执行，也不计为通过。
 */
export type Necessity = "required" | "supplementary" | "excluded";

/**
 * 计划条目的一项来源：从哪里发现、在哪一行、读取时的磁盘版本与原文摘录（已脱敏、截断）。
 */
export type PlanSource = { 
/**
 * 如 `package.json scripts.test`、`AGENTS.md`、`Turn 2 输入`。
 */
label: string, 
/**
 * 相对 Workspace 根目录；需求输入为 None。
 */
path: string | null, line: number | null, version: FileVersion | null, excerpt: string, };

/**
 * 用户对一个条目的调整：在哪个计划版本做出、调整后的必需性、改用的命令（None 为沿用发现的命令）与理由。
 * 之后重新发现时沿用。
 */
export type PlanAdjustment = { version: number, necessity: Necessity, command: string | null, reason: string, };

/**
 * 计划中的一项检查。`command` 为 None 时这一项没有可执行的入口（需求条目，或未发现脚本），保持未验证。
 */
export type PlanItem = { 
/**
 * 同一 Task 的各版本中稳定的标识，如 `script:test`、`requirement`。
 */
key: string, kind: CheckKind, command: string | null, necessity: Necessity, 
/**
 * 为何是这个必需性、为何没有命令或为何排除。
 */
reason: string, sources: Array<PlanSource>, adjustment: PlanAdjustment | null, };

/**
 * 计划版本从何而来。
 */
export type PlanOrigin = { "kind": "discovered", turnId: string | null, } | { "kind": "adjusted", itemKey: string, reason: string, };

/**
 * Verification Plan 的一个版本。
 */
export type VerificationPlan = { planId: string, taskId: string, version: number, origin: PlanOrigin, createdAt: number, items: Array<PlanItem>, };

/**
 * 用户调整计划中的一项。`based_on` 是用户看到的版本：计划其后已有新版本时不调整。
 */
export type AdjustPlan = { taskId: string, basedOn: number, itemKey: string, necessity: Necessity, 
/**
 * 改用的命令；None 为沿用当前命令。
 */
command: string | null, reason: string, };

export type AdjustOutcome = { "kind": "adjusted", plan: VerificationPlan, } | { "kind": "refused", reason: string, };

/**
 * 一项条目这次是否选入，及理由（依据最近一个 Run 的改动影响）。
 */
export type ItemSelection = { itemKey: string, selected: boolean, reason: string, };

/**
 * 检查运行时的环境描述（安全处理后）：宿主为命令构造的环境变量（已脱敏）与登记的工具链。执行授权记在 ToolCall 上。
 */
export type CheckEnvironment = { variables: Array<[string, string]>, 
/**
 * 每个登记工具：种类、命令路径与实际文件。
 */
tools: Array<string>, };

/**
 * 检查开始时的被测输入清单：Blob（JSON，路径→磁盘版本）、文件数与读不到的路径。范围与快速打开相同（Workspace
 * 内的忽略规则与 `node_modules` 不在其中）。
 */
export type InputManifest = { blobId: string, files: number, unreadable: Array<string>, };

/**
 * 能解析出的测试报告：格式与用例数。
 */
export type TestCounts = { format: ReportFormat, passed: number, failed: number, skipped: number, total: number, };

export type ReportFormat = "tap" | "nodeTest" | "vitest" | "jest";

/**
 * 按执行事实与输出得出的分类。
 */
export type CheckOutcome = { "kind": "passed", counts: TestCounts | null, } | { "kind": "assertionFailed", detail: string, } | { "kind": "infrastructureFailed", detail: string, } | { "kind": "missingOutput", detail: string, } | { "kind": "zeroTests", detail: string, } | { "kind": "requiredSkip", skipped: number, };

/**
 * 条件结论。
 */
export type Conclusion = "passed" | "failed" | "unverified";

/**
 * 检查结果：分类、结论、报告中的用例数，以及检查期间变化了的输入（新出现的文件另列，不影响结论）。
 */
export type CheckResult = { outcome: CheckOutcome, conclusion: Conclusion, 
/**
 * 检查期间内容改变或消失的被测输入：有它们时实际覆盖的版本不确定，结论不为通过。
 */
changedDuring: Array<string>, 
/**
 * 检查期间新出现的文件（构建产物、生成文件等）。
 */
createdDuring: Array<string>, problems: Array<LocatedProblem>, };

/**
 * 输出中能定位到 Workspace 内文件:行的一条问题。
 */
export type LocatedProblem = { path: string, line: number, column: number | null, message: string, };

/**
 * ToolCall 的执行事实。
 */
export type CheckExecution = { "kind": "exited", exitCode: number, signal: number | null, } | { "kind": "notStarted", detail: string, } | { "kind": "unknown", detail: string, };

/**
 * 一份检查证据：对应计划版本与条目、关联的 ToolCall、实际命令、cwd、环境、被测输入、未保存缓冲与执行事实及结果。
 */
export type CheckEvidence = { toolCallId: string, runId: string, 
/**
 * 本份证据所在 Run 的目标 Workspace ID（票 148 跨 Workspace Task 对齐）。
 */
workspaceId?: string, 
/**
 * 本份证据所在目标 Workspace 的展示名称（末级目录名，票 148）。
 */
workspaceLabel?: string, 
/**
 * 本份证据所在目标 Workspace 是否已软移除（票 148）。
 */
workspaceRemoved?: boolean, planVersion: number, itemKey: string, 
/**
 * 检查时条目的必需性。
 */
necessity: Necessity, command: string, cwd: string, environment: CheckEnvironment, inputs: InputManifest, 
/**
 * 检查时有未保存缓冲的文件（相对 Workspace 根目录）：证据只覆盖磁盘版本。
 */
unsaved: Array<string>, execution: CheckExecution, 
/**
 * ToolCall 的完整输出（Blob）；没有输出时为 None。
 */
outputBlob: string | null, startedAt: number, endedAt: number, result: CheckResult, };

/**
 * 问题条目此刻的状态：被测版本仍是磁盘现在的版本、文件其后已变或已删除、编辑器里有未保存缓冲。
 */
export type ProblemState = "current" | "changed" | "removed" | "unsaved";

/**
 * 问题面板中来自验证输出的一条：来源命令、证据、被测版本与此刻状态。只有 `Current` 计入徽标。
 */
export type VerificationProblem = { problem: LocatedProblem, 
/**
 * 问题所在文件所属的 Workspace ID（票 148 跨 Workspace 导航定位）。
 */
workspaceId?: string, 
/**
 * 问题所在 Workspace 的展示名称（票 148）。
 */
workspaceLabel?: string, 
/**
 * 问题所在 Workspace 是否已软移除（票 148）。
 */
workspaceRemoved?: boolean, itemKey: string, kind: CheckKind, command: string, toolCallId: string, tested: FileVersion | null, state: ProblemState, };

/**
 * 完成判断中的一项：当前计划条目此刻的条件结论、依据，以及最近的证据为何不再适用。
 */
export type ItemJudgment = { itemKey: string, kind: CheckKind, 
/**
 * 当前计划中的必需性。
 */
necessity: Necessity, conclusion: Conclusion, 
/**
 * 结论的依据：复用的证据及理由、尚未检查、证据已失效、待用户验收等。
 */
basis: string, 
/**
 * 采用的证据（检查证据为 ToolCall，用户确认为确认记录）；没有适用的证据时为 None。
 */
evidence: string | null, 
/**
 * 该缺口原先采用的证据（ToolCall）是否已随追踪彻底清除被删去（票 130、票 135）；
 * 由宿主以结构化字段给出，界面不再匹配 `stale` 里的文案。
 */
evidenceErased: boolean, 
/**
 * 最近的证据不再适用于当前对象的原因（相关文件、方法、依赖、配置、环境、需求变化或恢复）；仍适用时为空。
 */
stale: Array<string>, 
/**
 * 此刻重跑这一检查会被拒绝的原因与下一步（相同输入上的已知结果、结局未知、修复已停止）；可以运行时为 None。
 */
held: string | null, };

/**
 * VerifyReport：按当前计划的必需条件逐项重新核对的整体结论，每次读取时重算，不沿用旧的整体结论。与 Run 结束、
 * 改动接受分别表达。
 */
export type VerifyReport = { planVersion: number, 
/**
 * 所有必需条件都有适用证据支持通过时为通过；任一失败为失败；其余未验证。
 */
conclusion: Conclusion, items: Array<ItemJudgment>, 
/**
 * 未通过的必需条件（条目 key）。
 */
gaps: Array<string>, 
/**
 * 此刻有未保存缓冲的文件（相对 Workspace 根目录）：结论只覆盖磁盘版本。
 */
unsaved: Array<string>, judgedAt: number, };

/**
 * 用户带缺口结束 Task：所针对的计划版本、理由、当时的整体结论与未通过的条件。它不是 Verification 通过，
 * 不改写结论，也不豁免 durio 自身的阶段门槛。
 */
export type GapAcceptance = { taskId: string, planVersion: number, reason: string, conclusion: Conclusion, gaps: Array<ItemJudgment>, acceptedAt: number, };

/**
 * 用户明确带缺口结束 Task。`based_on` 是用户看到的计划版本。
 */
export type EndWithGaps = { taskId: string, basedOn: number, reason: string, };

/**
 * 用户确认需求条目已满足（人工验收），针对用户看到的计划版本与此刻的磁盘内容。
 */
export type ConfirmRequirement = { taskId: string, basedOn: number, itemKey: string, note: string, };

/**
 * 用户延长 Task 的修复预算（每次按固定增量）。
 */
export type ExtendRepair = { taskId: string, reason: string, };

/**
 * 用户在 Verification 面板上的决定（带缺口结束、确认需求、延长预算）：已记下，或拒绝及原因。
 */
export type DecisionOutcome = { "kind": "recorded" } | { "kind": "refused", reason: string, };

/**
 * 修复的限额或用量：复验轮数、自修复开始起的分钟数、ModelRequest 次数。
 */
export type RepairBudget = { rounds: number, minutes: number, modelRequests: number, };

/**
 * 用户的一次预算延长。
 */
export type RepairGrant = { reason: string, added: RepairBudget, grantedAt: number, };

export type RepairStopKind = "rounds" | "deadline" | "modelRequests" | "noProgress";

/**
 * 修复为何停止与下一步。
 */
export type RepairStop = { kind: RepairStopKind, reason: string, next: string, };

/**
 * Task 的修复状态：从第一份未通过的证据开始计，跨 Run 与 Turn 累计，只有用户延长才增加限额。
 */
export type RepairState = { 
/**
 * 第一份未通过的证据结束的时刻；还没有时为 None（修复尚未开始）。
 */
startedAt: number | null, 
/**
 * 默认限额加上用户的延长。
 */
limit: RepairBudget, used: RepairBudget, 
/**
 * 最近一次延长之后连续没有进展（失败没有减少）的复验轮数。
 */
stalled: number, stop: RepairStop | null, grants: Array<RepairGrant>, };

/**
 * 一个 Task 的 Verification：当前计划、按改动影响的选择、各条目最近的证据与问题面板条目。
 */
export type VerificationView = { taskId: string, 
/**
 * 最近一个 Run（选择依据它的改动）。
 */
runId: string, 
/**
 * 本 Task 所属 Project ID（票 148）。
 */
projectId?: string, 
/**
 * 最近一个 Run 的目标 Workspace ID（票 148）。
 */
workspaceId?: string, 
/**
 * 最近一个 Run 的目标 Workspace 展示名称（票 148）。
 */
workspaceLabel?: string, 
/**
 * 最近一个 Run 的目标 Workspace 是否已软移除（票 148）。
 */
workspaceRemoved?: boolean, 
/**
 * None：该 Task 还没有计划（早于票 67 的 Task，或计划没能保存）。
 */
plan: VerificationPlan | null, selection: Array<ItemSelection>, 
/**
 * 每个条目最近的一份证据（可能来自较早的计划版本或 Run）。
 */
latest: Array<CheckEvidence>, problems: Array<VerificationProblem>, 
/**
 * 票 68：按当前计划重新核对的完成判断；没有计划时为 None。
 */
report: VerifyReport | null, repair: RepairState, 
/**
 * 用户带缺口结束的记录（按时间）；保留缺口，不改写结论。
 */
acceptances: Array<GapAcceptance>, };

/**
 * 一个 Task 在结果率里的归类：有 Run 仍在受理或执行中为未完成；没有计划为缺 Verification；其余按此刻重算的
 * VerifyReport 结论。Run 完成、HTTP 成功或 Run 的次数都不参与归类。
 */
export type TaskOutcome = "inProgress" | "noPlan" | "passed" | "failed" | "unverified";

/**
 * 结果率中的一个 Task：受理时刻、Run 数、归类及其依据的计划版本，以及用户是否带缺口结束过（不改变归类）。
 */
export type TaskResult = { taskId: string, createdAt: number, runCount: number, outcome: TaskOutcome, 
/**
 * 归类依据的计划版本；没有计划时为 None。
 */
planVersion: number | null, endedWithGaps: boolean, 
/**
 * 该 Task 涉及的各目标 Workspace 展示名称（去重、按 Run 顺序，票 148）。
 */
workspaceLabels?: Array<string>, };

/**
 * 一个 Workspace 或 Project 全部 Task 的结果（按受理时间），在 `judged_at` 重算。
 */
export type TaskResults = { workspaceId: string, 
/**
 * 按项目查询时的 Project ID（票 148）；按单 Workspace 查询时为 None。
 */
projectId?: string, tasks: Array<TaskResult>, judgedAt: number, };

/**
 * 命令授权中默认范围之外的一项资源及其来源（票 08「执行授权」、票 57）。
 */
export type GrantedAccess = { 
/**
 * 实际路径（已解析链接）。
 */
path: string, action: AccessAction, source: AccessSource, };

/**
 * 补充授权的来源：本 Run 内的一次批准（临时，只在该 Run 有效）、该 Workspace 保存的规则（已重验），或一个
 * Background Job 自己的授权（票 66：用户接管服务时确认，不随来源 Run 到期）。
 */
export type AccessSource = { "kind": "approval", approvalId: string, } | { "kind": "rule", ruleId: number, 
/**
 * 使用时该 Workspace 规则集的版本。
 */
ruleVersion: number, } | { "kind": "job", jobId: string, };

/**
 * 一次越界审批（票 08、票 20、票 57）：绑定一个具体 ToolCall 的实际资源、动作、用途、Run、期限与规则版本。
 */
export type ApprovalView = { id: string, runId: string, toolCallId: string, 
/**
 * 待批的命令（已脱敏）。
 */
command: string, 
/**
 * 超出有效授权、需要批准的资源。
 */
resources: Array<ApprovalResource>, 
/**
 * 模型给出的用途说明（已脱敏），只作展示，不构成授权。
 */
purpose: string, 
/**
 * 请求时该 Workspace 规则集的版本。
 */
ruleVersion: number, requestedAt: number, 
/**
 * 期限：到时没有答复即超时，原操作不执行。
 */
expiresAt: number, state: ApprovalState, };

/**
 * 待批的一项资源：命令声明的路径与宿主解析出的实际路径。
 */
export type ApprovalResource = { requested: string, 
/**
 * 实际路径（已解析链接）；批准作用于它，执行前再核对仍是同一对象。
 */
resolved: string, action: AccessAction, };

/**
 * 审批的真实状态。`approved` 只说明用户批准了；原操作是否执行看对应 ToolCall。
 */
export type ApprovalState = { "state": "pending" } | { "state": "approved", decidedAt: number, 
/**
 * 用户同时显式选择了保存为 Workspace 规则。
 */
savedAsRule: boolean, } | { "state": "denied", decidedAt: number, } | { "state": "expired", endedAt: number, } | { "state": "revoked", decidedAt: number, revokedAt: number, } | { "state": "stale", endedAt: number, detail: string, };

/**
 * 用户对一次审批的答复。
 */
export type ApprovalDecision = { "kind": "approve", saveAsRule: boolean, } | { "kind": "deny" };

/**
 * 宿主对一次答复的处理结果，附审批此刻的状态。
 */
export type ApprovalAnswer = { "kind": "applied", approval: ApprovalView, } | { "kind": "repeated", approval: ApprovalView, } | { "kind": "refused", approval: ApprovalView, };

/**
 * 一个 Workspace 保存的权限规则（票 08 Workspace Permission Rule）与规则集版本。
 */
export type WorkspaceRules = { 
/**
 * 规则集版本：每次保存加一；没有规则时为 0。
 */
version: number, rules: Array<WorkspaceRuleView>, };

export type WorkspaceRuleView = { id: number, 
/**
 * 保存时的实际路径。
 */
path: string, action: AccessAction, purpose: string, 
/**
 * 来自哪次批准；来源审批已彻底清除时为 None（票 130）。
 */
approvalId: string | null, savedAt: number, 
/**
 * 此刻按实际资源重验的结果：不通过时为原因（规则不生效）。
 */
problem: string | null, 
/**
 * 停用时为原因：停用的规则不参与审批匹配，由用户逐条重新启用（票 116）。
 */
disabled: RuleDisabled | null, };

/**
 * 规则为何停用。
 */
export type RuleDisabled = "snapshotRestore";

/**
 * 一个 Change Batch（票 09、票 53）：Run 取得 Workspace 写入归属后、首次受管写入前建立，
 * 基线是写入前的代码检查点。从核心库读取。
 */
export type ChangeBatchView = { id: string, 
/**
 * 本 Run 内第几个批次，从 1 开始。
 */
seq: number, workspaceId: string, state: ChangeBatchState, openedAt: number, 
/**
 * 不再持有写入归属的时间：基线不完整而阻止，或写入者已收束。
 */
endedAt: number | null, 
/**
 * 写入前基线；捕获尚未完成（或进程在捕获中退出）时为 None。
 */
baseline: BaselineView | null, 
/**
 * 用户固定了这个批次：它的检查点不参与保留规则（票 127）。
 */
pinned: boolean, 
/**
 * 检查点（基线与结果的文件内容引用）按保留规则清理的时间；None 为完好。
 */
checkpointClearedAt: number | null, };

export type ChangeBatchState = "capturing" | "open" | "blocked" | "released";

/**
 * 写入前基线：一个代码检查点（文件版本集合）及其保护范围。不宣称所有文件是同一物理瞬间的原子快照。
 */
export type BaselineView = { 
/**
 * 基线版本：代码检查点的身份。
 */
checkpointId: string, 
/**
 * 捕获时的 Workspace 根目录（真实路径）。
 */
rootPath: string, capturedAt: number, 
/**
 * 捕获时的分支与 HEAD；非 Git、读取失败或旧记录为空。
 */
gitCapture: GitCapture | null, files: number, directories: number, symlinks: number, 
/**
 * 已保护文件内容的总字节数。
 */
bytes: number, 
/**
 * 按规则排除在保护范围外、恢复时不会还原的路径。
 */
exclusions: Array<ProtectionExclusion>, 
/**
 * 范围内没能准确保护的路径；有任何一项，基线即不完整。
 */
gaps: Array<ProtectionGap>, };

export type ProtectionExclusion = { 
/**
 * 相对 Workspace 根目录的路径（`/` 分隔）。
 */
path: string, rule: ExclusionRule, };

/**
 * 排除规则。只按这两条排除；ignore 规则不使内容被排除。
 */
export type ExclusionRule = "gitMetadata" | "dependencies";

export type ProtectionGap = { 
/**
 * 相对 Workspace 根目录的路径（`/` 分隔；根目录为 `.`）；已知秘密已替换为 `[REDACTED]`。
 */
path: string, reason: GapReason, };

/**
 * 范围内的一项为什么没能准确保护。
 */
export type GapReason = { "kind": "unreadable", detail: string, } | { "kind": "changedDuringCapture" } | { "kind": "tooLarge", bytes: number, limit: number, } | { "kind": "specialFile", fileType: string, } | { "kind": "nonUtf8Name" } | { "kind": "secretContent" };

/**
 * 文件对象在某一时刻的版本（票 09、票 62）。文件按内容摘要与大小，链接按目标原文；权限位与修改时间不在其中。
 * 接受还要核对展示时的对象身份。
 */
export type ObjectVersion = { "kind": "file", sha256: string, size: number, } | { "kind": "directory" } | { "kind": "symlink", target: string, } | { "kind": "absent" };

/**
 * 此刻磁盘上的对象：读到的版本，或读不到（版本未知）。
 */
export type DiskObject = { "state": "read", version: ObjectVersion, } | { "state": "unreadable", detail: string, };

/**
 * 批次的一项改动：写入前基线与批次结果（写入者收束时捕获的磁盘）比较得出，不据文件事件或命令推测。
 */
export type ChangeKind = { "kind": "created" } | { "kind": "modified" } | { "kind": "deleted" } | { "kind": "renamed", from: string, } | { "kind": "unconfirmed", reason: GapReason, };

/**
 * 混合来源的标示。没有标示的改动是批次期间观察到的改动（不据此断言出自 Agent）。
 */
export type ChangeSource = "includesYourEdits" | "attributionUncertain" | "restored" | "outsideAgentReach";

export type AcceptScope = "file" | "batch";

/**
 * 一次改动接受（Change Acceptance）：确认保留某个已落盘版本的审阅决定。不是命令受理、Run 结束、Verification
 * 或写入事实。
 */
export type Acceptance = { version: ObjectVersion, scope: AcceptScope, acceptedAt: number, };

export type ReviewState = { "state": "pending", superseded: Acceptance | null, } | { "state": "accepted", acceptance: Acceptance, };

/**
 * 重命名的原路径及其此刻的磁盘对象。身份与版本来自同次读取。
 */
export type ReviewRenameSource = { path: string, current: DiskObject, objectIdentity: string | null, };

/**
 * 审阅中的一个文件。重命名也展示原路径的当前状态。
 */
export type ReviewFile = { 
/**
 * 相对 Workspace 根目录的路径（`/` 分隔）。
 */
path: string, change: ChangeKind, 
/**
 * 写入前基线中的版本（重命名时是 `from` 的版本）。
 */
baseline: ObjectVersion, 
/**
 * 写入者收束时的版本；没能确认时为 None。
 */
result: ObjectVersion | null, 
/**
 * 此刻磁盘上的版本。对象身份与它一同读取，缺失或读不到时身份为 None。
 */
current: DiskObject, currentObjectIdentity: string | null, renameSource?: ReviewRenameSource, sources: Array<ChangeSource>, review: ReviewState, };

/**
 * 写入者收束后记下的批次结果：一个与基线同一保护范围的代码检查点。
 */
export type BatchResult = { checkpointId: string, capturedAt: number, };

/**
 * 一个可审阅的 Change Batch（基线完整、已开始写入）。
 */
export type BatchReview = { batchId: string, runId: string, 
/**
 * 所属 Workspace ID（票 147）；单个 Change Batch 始终只属于一个 Workspace。
 */
workspaceId: string, 
/**
 * 所属 Workspace 的可读名称（末级目录名；票 147）。
 */
workspaceLabel: string, 
/**
 * 所属 Workspace 是否已从项目软移除（票 147）；已移除时仅可审阅、禁用恢复写入。
 */
workspaceRemoved: boolean, 
/**
 * 是否因重新定位到不同目录对象而转为只读审阅、禁用自动写回恢复（票 145／147、Q3 裁定）。
 */
relocationReadOnly: boolean, 
/**
 * `relocation_read_only` 为 true 时的诚实原因说明；否则为 None。
 */
relocationReadOnlyReason: string | null, seq: number, state: ChangeBatchState, openedAt: number, 
/**
 * 写入前基线（代码检查点）的身份。
 */
baselineId: string, 
/**
 * Workspace 根目录（真实路径；同对象重新定位后为新路径）。
 */
rootPath: string, 
/**
 * None：写入者仍持有写入归属，或结果没能记下；此时没有可审阅的改动。
 */
result: BatchResult | null, files: Array<ReviewFile>, 
/**
 * 对这个批次的恢复，按请求先后（票 63）。
 */
restores: Array<RestoreRecord>, 
/**
 * 检查点按保留规则清理的时间（票 127）：清理后没有可审阅的改动，也不能恢复。
 */
checkpointClearedAt: number | null, };

/**
 * Inline Diff 的一侧。
 */
export type DiffSide = { "kind": "text", version: ObjectVersion, text: string, } | { "kind": "notText", version: ObjectVersion, reason: NotTextReason, } | { "kind": "unreadable", detail: string, };

export type NotTextReason = "notAFile" | "binary" | "tooLarge";

/**
 * 批次中一个文件的 Inline Diff：写入前基线对此刻磁盘上的内容。不涉及 Git 的 HEAD 或 index。
 * 当前对象身份与 Diff 一同读取，缺失或读不到时为 None。重命名也展示原路径的当前状态。
 */
export type FileDiff = { batchId: string, path: string, 
/**
 * 基线一侧（重命名时是原路径的基线内容）。
 */
baseline: DiffSide, current: DiffSide, currentObjectIdentity: string | null, renameSource?: ReviewRenameSource, };

/**
 * 所展示的重命名原路径及其已读到的版本与对象身份。
 */
export type ShownRenameSource = { path: string, version: ObjectVersion, objectIdentity: string | null, };

/**
 * 界面展示、用户据此接受的对象及版本。
 * 宿主给出的对象身份是不透明的。缺失身份时只能核实对象确实不存在。重命名须同时提交所展示的原路径版本。
 */
export type ShownFile = { path: string, version: ObjectVersion, objectIdentity: string | null, renameSource?: ShownRenameSource, };

/**
 * 接受展示中的版本：逐文件（一个文件）或整批（批次的全部改动）。
 */
export type AcceptChanges = { batchId: string, scope: AcceptScope, files: Array<ShownFile>, };

export type AcceptOutcome = { "outcome": "accepted", acceptedAt: number, } | { "outcome": "stale", files: Array<StaleFile>, } | { "outcome": "refused", reason: AcceptRefusal, };

export type StaleFile = { path: string, 
/**
 * 请求中展示的版本；该路径未在接受视图展示时为 None。
 */
shown: ObjectVersion | null, now: DiskObject, };

export type AcceptRefusal = { "kind": "unknownBatch" } | { "kind": "notSettled" } | { "kind": "notInBatch", path: string, } | { "kind": "unconfirmed", path: string, } | { "kind": "invalidRequest" };

/**
 * 拒绝改动（票 63）：把批次中的改动恢复为写入前基线中的版本。拒绝就是恢复请求：先核实写入者已收束，再预检
 * 每一项此刻的对象、版本、权限与恢复材料；只恢复选定的改动，不把 Workspace 整体回滚到某个目录快照。
 */
export type RestoreChanges = { batchId: string, 
/**
 * 逐文件（`paths` 恰好一项）或整批（批次的全部改动，`paths` 为空）。
 */
scope: AcceptScope, paths: Array<string>, onConflict: ConflictChoice, };

/**
 * 预检发现冲突时怎么办。
 */
export type ConflictChoice = "holdBatch" | "cleanOnly";

/**
 * 一项改动不能安全恢复的原因。
 */
export type RestoreConflict = { "kind": "changedSince", now: DiskObject, } | { "kind": "occupied", path: string, now: DiskObject, } | { "kind": "materialMissing", detail: string, } | { "kind": "unconfirmed", reason: GapReason, } | { "kind": "replaced" } | { "kind": "parentMissing", path: string, } | { "kind": "notWritable", path: string, } | { "kind": "directoryNotEmpty" } | { "kind": "mixedSource" };

/**
 * 一项改动的恢复结局（按实际磁盘核对）。
 */
export type RestoreItemOutcome = { "outcome": "restored", replaced: boolean, } | { "outcome": "untouched", detail: string, } | { "outcome": "failed", detail: string, } | { "outcome": "conflict", conflict: RestoreConflict, } | { "outcome": "unknown", detail: string, } | { "outcome": "outsideAgentReach" };

/**
 * 恢复中的一项改动。
 */
export type RestoreItem = { path: string, change: ChangeKind, 
/**
 * 要恢复到的基线版本（重命名时是原路径上的版本，本路径恢复为不存在）。
 */
target: ObjectVersion, 
/**
 * 恢复前依据：预检时此刻磁盘上的对象（内容在批次结果检查点中）。
 */
before: DiskObject, 
/**
 * None：开始恢复后没有记下这一项的结局（例如进程中断），实际效果未知。
 */
outcome: RestoreItemOutcome | null, };

/**
 * 一次恢复的整体状态，按各项结局得出；部分恢复不显示为整批成功。
 */
export type RestoreState = "held" | "restored" | "partial" | "nothingRestored" | "interrupted";

/**
 * 一次恢复的记录。恢复不删除或改写批次、接受、Trace 等历史。
 */
export type RestoreRecord = { id: string, batchId: string, scope: AcceptScope, onConflict: ConflictChoice, 
/**
 * 恢复前依据所在的检查点（批次结果）。
 */
basisCheckpoint: string, requestedAt: number, endedAt: number | null, 
/**
 * 中断的恢复被了结的时刻（评审修复 D-1）：这次执行已停止，或下次启动确认旧宿主已终止。了结只解除「恢复中」，
 * 不补写结局：整体状态仍是中断，未记下结局的项效果未知。
 */
settledAt: number | null, state: RestoreState, items: Array<RestoreItem>, };

export type RestoreOutcome = { "outcome": "done", restore: RestoreRecord, } | { "outcome": "refused", reason: RestoreRefusal, };

export type RestoreRefusal = { "kind": "unknownBatch" } | { "kind": "notSettled" } | { "kind": "writerActive" } | { "kind": "stopPending", runId: string, } | { "kind": "notInBatch", path: string, } | { "kind": "invalidRequest" } | { "kind": "checkpointCleared" } | { "kind": "workspaceRemoved" } | { "kind": "relocationIdentityBroken", reason: string, };

/**
 * 一次 ToolCall 的完整结果与实际交给模型的结果视图，分别读取。
 */
export type ToolCallRecords = { 
/**
 * 完整输出（合并的 stdout／stderr，已脱敏），从 Blob 库读取；没有或缺失时为 None。
 */
output: string | null, 
/**
 * 模型实际收到的结果：取自首次携带该结果的模型请求原文。
 */
modelView: ModelViewRecord | null, };

export type ModelViewRecord = { modelRequestId: string, attemptId: string, 
/**
 * 请求原文里该调用的 `function_call_output.output`（Provider 可能已截断或附加状态）。
 */
output: string, };

/**
 * 项目工具链中的工具种类（票 54）：Node 与包管理器。随包 Node 只供 durio 自身使用，不在其中。
 */
export type ToolKind = "node" | "npm" | "pnpm";

/**
 * 工具的实际文件所在的安装位置：已知的安装根，或只在登录 shell 的 PATH 上找到。
 */
export type ToolSource = "loginPath" | "homebrew" | "nvm" | "fnm" | "volta" | "mise" | "asdf";

/**
 * 宿主读取文件系统得到的一个工具：发现时的候选，或已登记工具登记时的样子。
 */
export type ToolCandidate = { kind: ToolKind, 
/**
 * 命令路径：所在目录解析链接后的真实路径加命令名；命令本身可能是链接。
 */
command: string, 
/**
 * 命令解析链接后的实际文件。
 */
realPath: string, 
/**
 * 实际文件的身份：所在卷、卷内对象编号、大小与修改时间。用于核对是否仍是登记时的文件。
 */
identity: string, source: ToolSource, 
/**
 * 执行时需要只读访问的目录（真实路径）：安装目录，以及不在其中时命令所在的目录。
 */
resources: Array<ToolResource>, };

/**
 * 只读执行所需的一个目录及其身份（所在卷与卷内对象编号）。
 */
export type ToolResource = { path: string, identity: string, };

/**
 * 一次工具链发现（不登记任何东西）。
 */
export type ToolchainDiscovery = { loginPath: LoginPathProbe, 
/**
 * 可以登记的候选，按搜索顺序（登录 shell 的 PATH 在前，已知安装位置在后）。
 */
candidates: Array<ToolCandidate>, 
/**
 * 找到了但不能登记的命令。
 */
unusable: Array<UnusableTool>, 
/**
 * 没有任何可登记候选的种类：需要用户自行安装，durio 不代装。
 */
missing: Array<ToolKind>, };

/**
 * 登录 shell 报告的 PATH。探测失败时仍搜索已知安装位置。
 */
export type LoginPathProbe = { "outcome": "read", shell: string, entries: Array<string>, } | { "outcome": "failed", shell: string, detail: string, };

export type UnusableTool = { kind: ToolKind, command: string, problem: ToolProblem, };

/**
 * 工具为什么不能登记或不能使用。`detail` 是操作系统给出的原始错误。
 */
export type ToolProblem = { "kind": "missing", detail: string, } | { "kind": "notExecutable" } | { "kind": "unreadable", detail: string, } | { "kind": "unidentifiableVolume", fileSystem: string, } | { "kind": "bundledRuntime", root: string, } | { "kind": "broadResource", path: string, } | { "kind": "moved", nowAt: string, } | { "kind": "replaced" } | { "kind": "modified" } | { "kind": "resourceReplaced", path: string, };

/**
 * 已登记的项目工具链与此刻的核对结果。`tools` 为空表示还没有登记。
 */
export type ToolchainView = { tools: Array<RegisteredTool>, commandLineTools: CommandLineTools, 
/**
 * 受限执行的依据：已登记且此刻每个工具都与登记时一致时才有。
 */
execution: ExecutionBasis | null, };

/**
 * 受限执行（票 55）使用的工具链依据，交给项目命令环境与 Seatbelt profile 的构造者；这里不构造 profile。
 * 不含整个用户主目录、整个临时目录或随包 Node。
 */
export type ExecutionBasis = { 
/**
 * PATH，按查找顺序：登记的 Node 与包管理器所在目录、Command Line Tools 的实际二进制、系统路径。
 */
path: Array<string>, 
/**
 * 只读＋执行的目录（真实路径）：登记工具的只读目录与 Command Line Tools。
 */
readOnly: Array<string>, 
/**
 * 执行侧数据区之外按字面路径读写的目录（含其下内容）：登记了 pnpm 时它的锁目录。
 */
writable: Array<string>, 
/**
 * 工具链需要的平台服务（mach-lookup）例外。
 */
machServices: Array<string>, 
/**
 * 追加到项目命令环境的变量。
 */
env: Array<[string, string]>, };

export type RegisteredTool = { 
/**
 * 用户确认登记时的样子。
 */
registered: ToolCandidate, 
/**
 * UTC 毫秒。
 */
registeredAt: number, 
/**
 * 这次读取时按文件系统现状核对的结果；不保存，也不沿用之前的结果。只核对路径与身份，
 * 不运行工具：能否实际运行由首次受限执行确认。
 */
check: ToolCheck, };

export type ToolCheck = { "state": "matches" } | { "state": "problem", problem: ToolProblem, };

/**
 * Command Line Tools（票 25：边界内用其实际二进制，不用 `/usr/bin` 下的 xcrun shim）。
 */
export type CommandLineTools = { "state": "present", root: string, } | { "state": "missing", root: string, };

/**
 * 一次「确认登记」的结果。除 `Registered` 外，核心库中的登记没有变化。
 */
export type RegisterToolchain = { "outcome": "registered", toolchain: ToolchainView, } | { "outcome": "notRegistered", reason: NotRegisteredReason, };

export type NotRegisteredReason = { "kind": "noNode" } | { "kind": "noPackageManager" } | { "kind": "duplicateKind", tool: ToolKind, } | { "kind": "changed", command: string, } | { "kind": "unusable", command: string, problem: ToolProblem, } | { "kind": "store", detail: string, };

/**
 * 一次 Attempt 收到的服务商 usage。两项都为 None 表示服务商没有返回任何 usage（不是 0）。
 *
 * 最终报告与累计快照是同一测量的不同版本，不相加：某字段以最终报告为准，最终报告未携带该字段时
 * 快照里的已知值仍然有效，但不是最终值。
 */
export type AttemptUsage = { 
/**
 * 最终报告：事件流终止事件或完整响应正文里的 usage。None 表示最终用量未知（未返回，或响应未完整结束）。
 */
finalReport: ReportedUsage | null, 
/**
 * 最终报告之外的累计快照（如 `response.in_progress`），按收到顺序逐字段合并：
 * 后到的值覆盖先到的，未携带的字段保留先前的已知值。None 表示没有快照。
 */
snapshot: ReportedUsage | null, 
/**
 * 票 71：首个终止事件之后才到的 usage（含重复的终止事件），未采用：不改写最终报告、不参与汇总。原值是各次报告
 * `[{"source": …, "usage": …}]`，按收到顺序；与最终报告逐字段相同的不计入。计数为其中最后一次报告自身的字段
 * （不与最终报告或彼此合并）。None 表示没有迟到报告。
 */
late: ReportedUsage | null, };

/**
 * 服务商报告的 usage：原值与来源一并保留。单个字段为 None 表示服务商未返回该字段，不是 0。
 */
export type ReportedUsage = { 
/**
 * 服务商原始 usage（已脱敏）：最终报告为 usage JSON 原文；累计快照为参与合并的各次报告
 * `[{"source": …, "usage": …}]`，按收到顺序。
 */
raw: string, 
/**
 * 取值来源：最终报告为 `response.completed` 等终止事件或 `response body`（非流式响应）；
 * 累计快照为最后一次快照的事件名。
 */
source: string, inputTokens: number | null, cachedInputTokens: number | null, outputTokens: number | null, reasoningTokens: number | null, totalTokens: number | null, };

/**
 * 一次 Attempt 的原始记录，从 Blob 库读取。
 */
export type AttemptRecords = { request: RequestRecord | null, response: ResponseRecord | null, };

/**
 * Provider 发给中继的应用协议请求（已脱敏）。中继转发时只替换认证头。
 */
export type RequestRecord = { method: string, path: string, headers: Array<[string, string]>, 
/**
 * 请求正文原文（UTF-8；已知秘密已替换为 `[REDACTED]`）。
 */
body: string, };

/**
 * 上游的应用协议响应（已脱敏）。
 */
export type ResponseRecord = { status: number | null, headers: Array<[string, string]>, 
/**
 * SSE 事件，按收到的顺序。
 */
events: Array<StreamEvent>, 
/**
 * 非 SSE 响应的正文（例如 JSON 错误体）。
 */
body: string | null, 
/**
 * 传输层错误描述（连接失败、流中断）。
 */
transportError: string | null, };

export type StreamEvent = { seq: number, 
/**
 * 中继收到该事件的 UTC 毫秒。
 */
receivedAt: number, event: string | null, data: string, };

/**
 * 一条参考价格规则的一个版本：作用于「服务 + 实际 model ID + 协议」，来源为用户配置。单价为每百万 token 的十进制
 * 字符串，按原样保存。只追加，旧版本不改写。
 */
export type PriceRule = { 
/**
 * 稳定模型服务身份；旧名称规则没有可证明的绑定，为空且不参与计价。
 */
serviceId: number | null, 
/**
 * 保存时的展示名称，不用于匹配作用范围。
 */
modelService: string, modelId: string, protocol: string, 
/**
 * 同一作用范围内的版本，从 1 开始。
 */
version: number, currency: string, inputPerMtok: string, cachedInputPerMtok: string, outputPerMtok: string, effectiveAt: number, 
/**
 * 用户附的依据说明；可为空。
 */
note: string, savedAt: number, 
/**
 * 保存此版本时的价格簿修订号。旧版本为空。
 */
priceBookRevision: number | null, };

/**
 * 一条汇率的一个版本：1 单位原币种 = `rate` 单位目标币种。来源为用户录入，只追加。
 */
export type ExchangeRate = { fromCurrency: string, toCurrency: string, 
/**
 * 同一币种对内的版本，从 1 开始。
 */
version: number, rate: string, effectiveAt: number, note: string, savedAt: number, 
/**
 * 保存此版本时的价格簿修订号。旧版本为空。
 */
priceBookRevision: number | null, };

/**
 * 全部价格规则与汇率版本（按保存顺序）。
 */
export type PriceBook = { rules: Array<PriceRule>, rates: Array<ExchangeRate>, };

/**
 * 用户新增一条价格规则版本。`effective_at` 为 None 时从保存时刻生效。
 */
export type NewPriceRule = { 
/**
 * 明确选择的已保存模型服务；宿主核对身份仍有效并保存当时的展示名称。
 */
serviceId: number, modelId: string, protocol: string, currency: string, inputPerMtok: string, cachedInputPerMtok: string, outputPerMtok: string, effectiveAt: number | null, note: string, };

/**
 * 用户新增一条汇率版本。`effective_at` 为 None 时从保存时刻适用。
 */
export type NewExchangeRate = { fromCurrency: string, toCurrency: string, rate: string, effectiveAt: number | null, note: string, };

/**
 * 保存价格规则或汇率的结果：已记下（交回此后的全部版本），或拒绝及原因。
 */
export type PriceBookAnswer = { "kind": "saved", book: PriceBook, } | { "kind": "refused", reason: string, };

/**
 * 核心库 FTS5 全文检索覆盖的实体类型。
 */
export type HistoryEntityKind = "projectTitle" | "turnInput" | "runOutput" | "verificationCheck" | "verificationConfirmation" | "verificationGap";

/**
 * 历史全文检索实际执行的查询模式（D1 确认默认）。
 */
export type HistorySearchMode = "fts5Trigram" | "shortQueryFallback";

/**
 * 历史全文检索请求。
 */
export type HistorySearchQuery = { 
/**
 * 检索文本；宿主边界做裁剪与安全转义，特殊符号与 FTS 保留词均按字面匹配。
 */
query: string, 
/**
 * 可选：仅检索指定项目；省略或为 None 时跨全部项目检索。
 */
projectId?: string, 
/**
 * 可选：限定实体类型；省略或为空时不限类型。
 */
entityKinds?: Array<HistoryEntityKind>, 
/**
 * 可选：最多返回条数（FTS5 模式默认 50、上限 100；短词回退模式上限 50）。
 */
limit?: number, };

/**
 * 摘录文本中的一段命中高亮区间（按 UTF-16 码元偏移，与 JS `String.prototype.slice` 对齐）。
 */
export type HistorySnippetRange = { start: number, end: number, };

/**
 * 一条历史全文检索命中记录。
 */
export type HistorySearchHit = { entityKind: HistoryEntityKind, entityId: string, projectId: string, projectName: string, projectArchived: boolean, workspaceId: string | null, workspaceLabel: string | null, workspaceRemoved: boolean, taskId: string | null, runId: string | null, turnId: string | null, recordedAt: number, 
/**
 * 带上下文的安全摘录（不含原始 Blob 与未脱敏凭证）。
 */
snippet: string, 
/**
 * `snippet` 中的命中高亮区间（UTF-16 偏移）。
 */
matches: Array<HistorySnippetRange>, };

/**
 * 一次历史全文检索的结果。
 */
export type HistorySearchResult = { 
/**
 * 经宿主首尾裁剪后的实际查询词。
 */
query: string, mode: HistorySearchMode, hits: Array<HistorySearchHit>, 
/**
 * 结果是否因条数上限而被截断。
 */
truncated: boolean, };

/**
 * Workspace 识别归属的生态分类（票 22 Q4：初版只承诺 TS/JS 生态）。
 */
export type ProjectEcosystem = "tsJs" | "other";

/**
 * 单条带来源文件与识别时间的识别事实。
 */
export type IdentifiedFact = { value: string, sourceFile: string, 
/**
 * 识别时刻（UTC 毫秒）。
 */
identifiedAt: number, };

/**
 * `package.json#scripts` 中的一条脚本（仅读取，绝不执行）。
 */
export type IdentifiedScript = { name: string, 
/**
 * 脚本命令原文（即该项的 `value`）。
 */
value: string, sourceFile: string, 
/**
 * 识别时刻（UTC 毫秒）。
 */
identifiedAt: number, };

/**
 * 经 `git2` 只读配置读取到的 Git 远端（不启动 `git` 进程）。
 */
export type IdentifiedGitRemote = { name: string, 
/**
 * 远端 URL（即该项的 `value`）。
 */
value: string, sourceFile: string, 
/**
 * 识别时刻（UTC 毫秒）。
 */
identifiedAt: number, };

/**
 * 包管理器识别结果（与 `turn_context`、`verification/plan` 共用唯一判定来源）。
 */
export type PackageManagerFact = { "state": "identified", 
/**
 * 规范名称：`npm`、`pnpm`、`yarn` 或 `bun`。
 */
value: string, 
/**
 * 来源文件（`package.json` 或锁文件名）。
 */
sourceFile: string, 
/**
 * 来自 `package.json#packageManager` 时保留声明原文（如 `pnpm@12.16.1`）。
 */
declared: string | null, 
/**
 * 来自锁文件判定时的锁文件列表。
 */
lockfiles: Array<string>, 
/**
 * 识别时刻（UTC 毫秒）。
 */
identifiedAt: number, } | { "state": "ambiguous", lockfiles: Array<string>, sourceFile: string, reason: string, 
/**
 * 识别时刻（UTC 毫秒）。
 */
identifiedAt: number, } | { "state": "unidentified", 
/**
 * 识别时刻（UTC 毫秒）。
 */
identifiedAt: number, };

/**
 * 语言占比目录扫描因预算上限而截断的原因（票 23 默认：≤ 20,000 文件、≤ 5 秒）。
 */
export type ScanTruncation = "fileLimit" | "timeLimit";

/**
 * 语言占比中的一项语言统计。
 */
export type LanguageShare = { 
/**
 * 语言名称（即该项的 `value`）。
 */
value: string, 
/**
 * 该语言命中的文件数。
 */
files: number, 
/**
 * 在已归类语言文件中的千分比（0..=1000，例如 625 表示 62.5%）。
 */
permille: number, sourceFile: string, 
/**
 * 识别时刻（UTC 毫秒）。
 */
identifiedAt: number, };

/**
 * 按扩展名统计的语言占比与扫描预算结果。
 */
export type LanguageBreakdown = { 
/**
 * 本次实际扫描的普通文件总数（含未归入已知语言的扩展名）。
 */
scannedFiles: number, 
/**
 * 归入已知语言的文件总数（作为 `permille` 分母）。
 */
recognizedFiles: number, 
/**
 * 按文件数降序、语言名升序排列的语言占比。
 */
languages: Array<LanguageShare>, 
/**
 * 超出扫描预算时标注截断原因；未超限时为 None。
 */
truncated: ScanTruncation | null, 
/**
 * 本次扫描使用的文件数预算上限。
 */
maxFiles: number, 
/**
 * 本次扫描使用的时间预算上限（毫秒）。
 */
maxDurationMs: number, 
/**
 * 遍历过程中因权限等原因无法读取的条目数。
 */
unreadableEntries: number, sourceFile: string, 
/**
 * 识别时刻（UTC 毫秒）。
 */
identifiedAt: number, };

/**
 * 读取或解析某个清单／配置时遇到的明确失败原因（如 `package.json` 非法 JSON）。
 */
export type IdentificationIssue = { sourceFile: string, reason: string, 
/**
 * 识别时刻（UTC 毫秒）。
 */
identifiedAt: number, };

/**
 * 单个活动 Workspace 的识别结果。
 */
export type WorkspaceIdentificationStatus = { "state": "identified", ecosystem: ProjectEcosystem, packageName: IdentifiedFact | null, scripts: Array<IdentifiedScript>, frameworks: Array<IdentifiedFact>, packageManager: PackageManagerFact, jsConfigs: Array<IdentifiedFact>, runtimeConstraints: Array<IdentifiedFact>, gitRemotes: Array<IdentifiedGitRemote>, languages: LanguageBreakdown, issues: Array<IdentificationIssue>, } | { "state": "unavailable", problem: DirectoryProblem, };

/**
 * 项目内一个活动（未移除）Workspace 的只读识别摘要。
 */
export type WorkspaceIdentification = { workspaceId: string, rootPath: string, 
/**
 * 可读目录名（末级目录名，回退原路径）。
 */
label: string, 
/**
 * 识别时刻（UTC 毫秒）。
 */
identifiedAt: number, status: WorkspaceIdentificationStatus, };

/**
 * 项目的只读识别结果（覆盖该项目全部未移除的活动 Workspace）。
 */
export type ProjectIdentification = { projectId: string, projectName: string, 
/**
 * 识别时刻（UTC 毫秒）。
 */
identifiedAt: number, workspaces: Array<WorkspaceIdentification>, };

/**
 * 备份或校验时核心库引用但未完整纳入的 Blob（缺失或磁盘字节损坏；绝不复制坏字节）。
 */
export type BackupBlobGap = { id: string, reason: string, };

/**
 * 备份核心库中模型服务设置引用的命名钥匙串凭证及本机实时核查状态（绝不含秘密明文）。
 */
export type BackupCredentialRef = { credentialName: string, label: string, serviceState: ModelServiceState, 
/**
 * `None` 表示本机登录钥匙串中存在该命名凭证；`Some` 表示缺失或不可读。
 */
problem: CredentialProblem | null, };

/**
 * 一次手动完整备份的结果。
 */
export type FullBackupCreated = { 
/**
 * 生成的完整备份目录绝对路径（`<parent>/durio-backup-<UTC>-<id>`）。
 */
directory: string, createdAt: number, schemaVersion: number, coreDbBytes: number, coreDbSha256: string, blobCount: number, blobBytes: number, totalBytes: number, 
/**
 * 核心库引用但本机缺失或损坏、未写入备份的 Blob 清单（诚实披露）。
 */
missingBlobs: Array<BackupBlobGap>, 
/**
 * 明确排除在备份之外的目录与凭证说明。
 */
excluded: Array<string>, };

/**
 * 完整备份的只读检验结果（不修改任何文件）。
 */
export type FullBackupInspection = { directory: string, 
/**
 * 是否通过全部完整性与版本兼容校验。
 */
valid: boolean, 
/**
 * 校验未通过时的拒绝原因；通过时为 `None`。
 */
refusal: string | null, formatVersion: number | null, appVersion: string | null, schemaVersion: number | null, supportedSchema: number, createdAt: number | null, coreDbBytes: number, blobCount: number, blobBytes: number, projectCount: number, workspaceCount: number, runCount: number, 
/**
 * 备份清单中声明缺失或损坏的 Blob。
 */
missingBlobs: Array<BackupBlobGap>, 
/**
 * 备份中模型服务引用的命名凭证在本机钥匙串的核查结果。
 */
credentials: Array<BackupCredentialRef>, 
/**
 * 明确排除项说明。
 */
excluded: Array<string>, };

/**
 * 从完整备份恢复被拒绝的原因（拒绝时当前核心库零改动）。
 */
export type FullBackupRestoreRefusal = { "kind": "activeExecutions", blockers: Array<ExecutionBlocker>, } | { "kind": "invalidBackup", detail: string, } | { "kind": "busy", detail: string, };

/**
 * 从完整备份恢复的结果。
 */
export type FullBackupRestoreOutcome = { "outcome": "restored", backup: string, 
/**
 * 被替换的核心库（含 `-wal`/`-shm`/`-journal` 及 `providers.noindex/`）移旁保留的目录。
 */
replaced: string, 
/**
 * 从备份补齐或修复的 Blob 份数。
 */
restoredBlobs: number, 
/**
 * 本机已完好、原样保留的 Blob 份数。
 */
keptBlobs: number, 
/**
 * 备份本身声明缺失或损坏的 Blob 清单（诚实披露）。
 */
missingBlobs: Array<BackupBlobGap>, 
/**
 * 恢复后备份中模型服务引用的命名凭证在本机的核查结果。
 */
credentials: Array<BackupCredentialRef>, } | { "outcome": "refused", reason: FullBackupRestoreRefusal, };

/**
 * 触发运行中核心库损坏停写保护的来源（票 152）。
 */
export type StoreCorruptionSource = "manualCheck" | "runtime";

/**
 * 核心库损坏停写状态（票 152、票 19 Q13、D2）：一旦触发，宿主拒绝后续新写入与新 Run、
 * 中止后台维护作业并写入 `corrupt:<pid>` 退出标记，重启后进入启动恢复门禁。
 */
export type CoreStoreCorruption = { source: StoreCorruptionSource, findings: Array<string>, 
/**
 * 首次触发损坏停写的时刻（UTC 毫秒）。
 */
detectedAt: number, };

/**
 * 用户主动核对核心库完整性（`PRAGMA quick_check`）的结果（票 152）。
 */
export type StoreIntegrityReport = { ok: boolean, findings: Array<string>, 
/**
 * 核对完成时刻（UTC 毫秒）。
 */
checkedAt: number, };

/**
 * 启动恢复门禁执行「新建空库（历史不可用）」的结果（票 152、票 19 Q13）：
 * 受损核心库（若存在，含 `-wal`/`-shm`/`-journal`）移旁至 `replaced/core-<ms>-corrupt/`，
 * 不触碰 `blobs/`、`backups/`、`ledger/`，重启后以干净空库进入欢迎态。
 */
export type FreshStoreCreated = { 
/**
 * 被移旁保留的原受损核心库目录路径；若原核心库文件均已不存在则为 `None`。
 */
replaced: string | null, };

/**
 * 触发全局磁盘满门禁的来源（票 171）。
 */
export type StorageFullSource = "preflight" | "sqliteFull" | "enospc";

/**
 * 受影响的存储卷角色（票 171）：区分应用数据区卷、工作目录卷与外部备份目标卷。
 */
export type StorageVolumeRole = "appData" | "workspace" | "externalBackup";

/**
 * 全局磁盘满门禁记录的一条受影响卷事实（票 171）。
 */
export type AffectedStorageVolume = { volumeId: string, mountPoint: string, 
/**
 * 触发检测的实际目标路径。
 */
path: string, role: StorageVolumeRole, availableBytes: number, requiredFreeBytes: number, };

/**
 * 全局磁盘满门禁激活状态（票 171）：记录受影响卷集合、触发来源、单调代次与触发时刻。
 */
export type StorageFullState = { 
/**
 * 单调递增代次，用于前端有序合并事件与快照。
 */
generation: number, source: StorageFullSource, volumes: Array<AffectedStorageVolume>, detail: string, 
/**
 * 最近一次触发时刻（UTC 毫秒）。
 */
triggeredAt: number, };

/**
 * 宿主对外同步的全局磁盘满门禁快照（票 171）：`state` 为 `None` 表示当前未激活或复检已解封，
 * `generation` 在每次激活、增卷或解封时严格单调递增。
 */
export type StorageFullSnapshot = { generation: number, state: StorageFullState | null, };

/**
 * 控制操作（停止／撤权）的三项独立结果事实（票 171、父规格 170 契约 A §1）：
 * 不把「已发信号／已封内存派发」冒充为「意图已耐久落盘」或「进程收束已确认」。
 */
export type ControlOutcomeFacts = { 
/**
 * ① 本次进程已封派发／已尝试收束。
 */
dispatchSealedOrStopAttempted: boolean, 
/**
 * ② 控制意图已耐久落盘。
 */
intentPersisted: boolean, 
/**
 * ③ 相关进程组收束已确认。
 */
collectionConfirmed: boolean, 
/**
 * 持久化未完成时的缺口说明；已落盘时为 None。
 */
persistenceGap?: string, };

/**
 * 应用顶层全局指令的只读视图（票 155）：跨所有项目生效，随完整备份快照导出，
 * 不受项目彻底清除或 Workspace 移除影响。
 */
export type GlobalInstructionsView = { 
/**
 * 全局指令正文（UTF-8）。
 */
content: string, 
/**
 * 是否启用全局指令注入。
 */
enabled: boolean, 
/**
 * 最近一次保存时刻（UTC 毫秒）；尚未保存过时为 None。
 */
updatedAt: number | null, 
/**
 * 正文 UTF-8 字节数。
 */
bytes: number, 
/**
 * 全局指令正文上限（UTF-8 字节数，独立 32 KiB 预算）。
 */
maxBytes: number, 
/**
 * 按单源估算规则由 UTF-8 字节数换算的 `≈` token 估算值。
 */
estimatedTokens: number, 
/**
 * 已保存正文当前是否命中宿主已知秘密（覆盖「先存全局指令、后登记凭证」场景）。
 */
containsKnownSecret: boolean, 
/**
 * 命中已知秘密时的明确处理提示（不含秘密原文）；未命中时为 None。
 */
secretWarning: string | null, };

/**
 * 保存应用顶层全局指令的请求（票 155）。
 */
export type SaveGlobalInstructions = { content: string, enabled: boolean, };

/**
 * 拒绝保存全局指令的原因（票 155）；拒绝时核心库零改动。
 */
export type SaveGlobalInstructionsRefusal = { "kind": "tooLarge", bytes: number, maxBytes: number, } | { "kind": "containsKnownSecret", detail: string, } | { "kind": "store", detail: string, };

/**
 * 保存应用顶层全局指令的结果（票 155）。
 */
export type SaveGlobalInstructionsOutcome = { "outcome": "saved", view: GlobalInstructionsView, } | { "outcome": "refused", reason: SaveGlobalInstructionsRefusal, };

/**
 * 目标 Workspace 根说明文件在当前规则下的生效结论（票 155，单源解析器产出）。
 */
export type RootInstructionEffectiveState = "willLoad" | "notLoaded" | "absent" | "missing";

/**
 * Workspace 根说明文件（`AGENTS.md` 或 `CLAUDE.md`）的只读管理条目（票 155）。
 */
export type RootInstructionFileView = { 
/**
 * 相对 Workspace 根目录的路径（`AGENTS.md` 或 `CLAUDE.md`）。
 */
relPath: string, 
/**
 * 存在优先顺序（1 = `AGENTS.md`，2 = `CLAUDE.md`）。
 */
loadOrder: number, 
/**
 * 磁盘上是否存在该路径（含不可读的损坏或越界条目）。
 */
present: boolean, 
/**
 * 单文件启停开关（来自 `workspace_instruction_override`，默认 true）。
 */
enabled: boolean, 
/**
 * 按统一解析入口得出的当前生效结论。
 */
effectiveState: RootInstructionEffectiveState, 
/**
 * 覆盖关系、停用原因或读取失败原因说明。
 */
reason: string, 
/**
 * 原始文件 UTF-8 字节数（成功读到文本时）。
 */
bytes: number | null, 
/**
 * 预计注入字节数（受独立 32 KiB 上限约束；仅 `WillLoad` 时非空）。
 */
injectedBytes: number | null, 
/**
 * 注入时是否会按 32 KiB 上限截断。
 */
truncated: boolean, 
/**
 * 预计注入的 `≈` token 估算（预览估算；仅 `WillLoad` 时非空）。
 */
estimatedTokens: number | null, };

/**
 * Workspace 内的按需说明文件条目（根 `README.md` 与子目录 `AGENTS.md`/`CLAUDE.md`，票 155）：
 * 不自动注入每轮 Turn，由模型或用户在需要时读取。
 */
export type OnDemandInstructionFile = { 
/**
 * 相对 Workspace 根目录的路径。
 */
relPath: string, 
/**
 * 分类说明（如「项目根 README · 需要时读取」「子目录说明文件 · 需要时读取」）。
 */
note: string, 
/**
 * 文件大小（字节，能观测到时）。
 */
bytes: number | null, };

/**
 * 项目页「说明文件与规则」分节展示的全局指令摘要（票 155）。
 */
export type GlobalInstructionsSummary = { enabled: boolean, hasContent: boolean, bytes: number, estimatedTokens: number, containsKnownSecret: boolean, secretWarning: string | null, 
/**
 * 相对 Workspace 根说明文件的生效说明。
 */
statusNote: string, };

/**
 * 单个 `.durio/rules/*.md` 规则文件在项目页清单中的生效状态（票 156）。
 */
export type RuleFileEffectiveState = "active" | "disabled" | "invalid" | "missing";

/**
 * 项目页「说明文件与规则」中展示的单条顶层 `.durio/rules/*.md` 规则文件视图（票 156）。
 */
export type RuleFileView = { 
/**
 * 相对目标 Workspace 根目录的路径（如 `.durio/rules/api.md`；目录越界时为 `.durio` 或 `.durio/rules`）。
 */
relPath: string, 
/**
 * 解析出的工作目录相对路径 glob 模式列表（解析失败、含秘密或越界时为空）。
 */
patterns: Array<string>, 
/**
 * 单文件覆盖开关当前值（来自 `workspace_instruction_override`，默认 `true`）。
 */
enabled: boolean, 
/**
 * 是否允许切换单文件开关（顶层 `.durio/rules/<name>.md` 为 `true`，目录级越界告警为 `false`）。
 */
toggleable: boolean, 
/**
 * 综合工作目录总开关、单文件开关、安全边界与 frontmatter 解析后的生效状态。
 */
effectiveState: RuleFileEffectiveState, 
/**
 * 状态说明或无效／停用／缺口原因。
 */
reason: string, 
/**
 * 规则正文原始 UTF-8 字节数（已去 frontmatter）；无法解析时为原文件字节数或 None。
 */
bytes: number | null, 
/**
 * 单条按 32 KiB 预算截断后的预计注入字节数（仅 `Active` 时有值）。
 */
injectedBytes: number | null, 
/**
 * 单条规则正文是否超过 32 KiB 上限、命中时将截断注入。
 */
truncated: boolean, 
/**
 * 预计注入的 `≈` token 估算（单源 `ceil(injected_bytes / 4)`，仅 `Active` 时有值）。
 */
estimatedTokens: number | null, };

/**
 * 项目页「说明文件与规则」分节针对单个 Workspace 的只读视图（票 155、票 156）。
 * 根说明文件生效结论与 Turn 准备、Verification Plan 共享同一单源解析入口；规则文件与 Run 启动快照共享同一单源解析入口。
 */
export type WorkspaceInstructionsView = { workspaceId: string, workspaceLabel: string, workspaceRoot: string, directory: DirectoryState, 
/**
 * 工作目录说明文件总开关（`!instructions_disabled`）；关闭时跳过项目根说明文件与规则文件，但全局指令照常生效。
 */
masterEnabled: boolean, 
/**
 * 应用顶层全局指令摘要（附直达顶层面板入口）。
 */
globalInstructions: GlobalInstructionsSummary, 
/**
 * 根说明文件按存在优先顺序排列的清单（`AGENTS.md` 优先于 `CLAUDE.md`）。
 */
rootFiles: Array<RootInstructionFileView>, 
/**
 * 按需说明文件清单（根 `README.md` 与子目录 `AGENTS.md`/`CLAUDE.md`）。
 */
onDemandFiles: Array<OnDemandInstructionFile>, 
/**
 * 按需说明文件扫描是否因目录规模上限而提前截断。
 */
onDemandTruncated: boolean, 
/**
 * 扫描期间未能读取的路径告警。
 */
scanWarnings: Array<string>, 
/**
 * 单份说明文件与全局指令各自的独立注入上限（32 KiB）。
 */
byteLimit: number, 
/**
 * 目标 Workspace 顶层 `.durio/rules/*.md` 规则文件清单（按相对路径字典序，票 156）。
 */
ruleFiles: Array<RuleFileView>, 
/**
 * 单次 Run 规则文件动态注入合计预算上限（独立 32 KiB，不与全局指令和根说明文件共享，票 156）。
 */
ruleBudgetLimit: number, 
/**
 * 顶层 `.durio/rules/` 规则候选文件数上限（64，票 156）。
 */
ruleCandidateLimit: number, 
/**
 * 规则目录是否存在超出候选数上限或目录遍历上限的情况（票 156）。
 */
rulesTruncated: boolean, };

/**
 * 预览替换时由前端随请求传入的已打开未保存脏缓冲快照。
 */
export type DirtyBufferInput = { workspaceId: string, 
/**
 * 相对所属 Workspace 根目录的路径。
 */
path: string, 
/**
 * 真实绝对路径（与编辑器标签键一致）。
 */
target: string, 
/**
 * 编辑器当前内存全文。
 */
text: string, 
/**
 * Monaco 模型修订号（用于应用内存替换前核对缓冲未变化）。
 */
revision: number, 
/**
 * 编辑器标签模型生命周期代次。
 */
generation: number, 
/**
 * 缓冲依据的磁盘版本。
 */
base: FileVersion, };

/**
 * 预览全局替换请求：磁盘文件与已打开脏缓冲共用同一宿主匹配器。
 */
export type ReplacePreviewRequest = { query: SearchQuery, replacement: string, dirtyBuffers: Array<DirtyBufferInput>, };

/**
 * 预览文件条目的内容来源：磁盘文件或编辑器未保存缓冲。
 */
export type ReplacePreviewSource = "disk" | "dirtyBuffer";

/**
 * 单处匹配的替换预览：行、列从 1 开始，列与长度按 UTF-16 单元计（与 Monaco 一致）。
 */
export type ReplaceMatchPreview = { matchIndex: number, line: number, column: number, length: number, before: string, text: string, after: string, 
/**
 * 供界面展示的替换结果片段（过长时截短）。
 */
replacementPreview: string, 
/**
 * 仅脏缓冲携带完整未截断替换文本，供单次 Monaco 编辑事务直接使用；磁盘文件为 None（执行时按原文件全文重算）。
 */
replacementText?: string, };

/**
 * 单个文件的替换预览。
 */
export type ReplaceFilePreview = { workspaceId: string, workspaceLabel: string, path: string, target: string, source: ReplacePreviewSource, version: FileVersion, revision?: number, generation?: number, 
/**
 * 该文件此刻正被活跃 Run 写入。
 */
busy: boolean, 
/**
 * 按编辑器规则判定为只读的原因（如超行数／超长行）。
 */
readOnly?: ReadOnly, 
/**
 * 文件在文件系统上缺少写权限。
 */
readOnlyPermission: boolean, matches: Array<ReplaceMatchPreview>, };

/**
 * 全局替换预览结果。
 */
export type ReplacePreviewOutcome = { "outcome": "previewed", files: Array<ReplaceFilePreview>, stats: SearchStats, 
/**
 * 命中搜索上限或跳过不可用工作目录时为真，界面必须限定并标注「仅替换当前已预览范围」。
 */
scopeLimited: boolean, scopeLimitReasons: Array<string>, } | { "outcome": "invalidPattern", detail: string, } | { "outcome": "invalidGlob", glob: string, detail: string, } | { "outcome": "refused", reason: FileRefusal, };

/**
 * 单个磁盘替换目标：绑定预览时读到的 `expected_version` 与可选的逐处索引集合。
 */
export type ReplaceFileTarget = { workspaceId: string, path: string, expectedVersion: FileVersion, 
/**
 * None 表示替换该文件全部匹配；Some 表示仅替换选中的匹配序号。
 */
matchIndices?: Array<number>, };

/**
 * 用户二次确认强制替换的具体 busy 目标。
 */
export type ReplaceBusyTarget = { workspaceId: string, path: string, };

/**
 * 本次替换中在前端编辑器内存里完成的脏缓冲项（不写盘、不建磁盘检查点，供撤销替换提示 `⌘Z`）。
 */
export type DirtyBufferReplacedItem = { workspaceId: string, path: string, target: string, replacedCount: number, };

/**
 * 执行磁盘全局替换请求。
 */
export type ApplyReplaceRequest = { projectId: string, query: SearchQuery, replacement: string, scopeLimited: boolean, targets: Array<ReplaceFileTarget>, forceBusyTargets: Array<ReplaceBusyTarget>, dirtyBuffers: Array<DirtyBufferReplacedItem>, };

/**
 * 替换操作整体状态。
 */
export type ReplaceOperationStatus = "pending" | "applied" | "partiallyApplied" | "undone" | "partiallyUndone" | "cleared" | "notStarted" | "unknown";

/**
 * 替换检查点逐项状态。
 */
export type ReplaceEntryStatus = "pending" | "applied" | "skipped" | "failed" | "unknown" | "restored" | "held" | "cleared" | "notStarted";

/**
 * 单个磁盘文件被跳过替换的原因。
 */
export type ReplaceSkipReason = { "kind": "busy" } | { "kind": "becameDirty" } | { "kind": "versionChanged", current: FileVersion, } | { "kind": "deleted" } | { "kind": "readOnly", detail: string, } | { "kind": "restricted" } | { "kind": "workspaceUnavailable", detail: string, } | { "kind": "noMatches" } | { "kind": "invalidPath" } | { "kind": "unreadable", detail: string, };

/**
 * 替换成功写盘的一项。
 */
export type ReplaceAppliedItem = { workspaceId: string, path: string, absolute: string, beforeVersion: FileVersion, afterVersion: FileVersion, replacedCount: number, };

/**
 * 替换跳过的一项。
 */
export type ReplaceSkippedItem = { workspaceId: string, path: string, expectedVersion: FileVersion, reason: ReplaceSkipReason, detail: string, };

/**
 * 替换写入失败的一项。
 */
export type ReplaceFailedItem = { workspaceId: string, path: string, detail: string, };

/**
 * 执行磁盘全局替换的结果。
 */
export type ApplyReplaceOutcome = { "outcome": "completed", operationId: string, status: ReplaceOperationStatus, applied: Array<ReplaceAppliedItem>, skipped: Array<ReplaceSkippedItem>, failed: Array<ReplaceFailedItem>, dirtyBuffers: Array<DirtyBufferReplacedItem>, canUndo: boolean, persistenceError?: string, } | { "outcome": "invalidPattern", detail: string, } | { "outcome": "invalidGlob", glob: string, detail: string, } | { "outcome": "refused", detail: string, };

/**
 * 撤销替换冲突处理策略：默认整批暂缓，用户显式确认后可仅恢复干净项。
 */
export type ReplaceUndoMode = "holdAll" | "cleanOnly";

/**
 * 撤销替换请求。
 */
export type UndoReplaceRequest = { operationId: string, mode: ReplaceUndoMode, };

/**
 * 撤销替换预检或临发布复核发现的冲突原因。
 */
export type ReplaceUndoConflictReason = { "kind": "diskModified", expected: FileVersion, current: FileVersion, } | { "kind": "deleted" } | { "kind": "dirtyBuffer" } | { "kind": "workspaceRelocatedDifferentObject" } | { "kind": "workspaceUnavailable", detail: string, } | { "kind": "checkpointCorrupted", detail: string, } | { "kind": "outcomeUnknown", detail: string, } | { "kind": "unreadable", detail: string, };

/**
 * 撤销替换的一项冲突／暂缓明细。
 */
export type ReplaceUndoConflict = { workspaceId: string, path: string, reason: ReplaceUndoConflictReason, detail: string, };

/**
 * 撤销替换成功恢复的一项。
 */
export type ReplaceRestoredItem = { workspaceId: string, path: string, absolute: string, restoredVersion: FileVersion, };

/**
 * 撤销替换的整体结局状态。
 */
export type ReplaceUndoStatus = "undone" | "partiallyUndone" | "held" | "alreadyUndone" | "nothingToUndo" | "unknown";

/**
 * 撤销替换在预检前即被拒绝的原因。
 */
export type ReplaceUndoRefusal = { "kind": "notFound" } | { "kind": "checkpointCleared" } | { "kind": "operationInFlight" } | { "kind": "undoInFlight" } | { "kind": "storeFailed", detail: string, };

/**
 * 撤销替换的结果。
 */
export type UndoReplaceOutcome = { "outcome": "completed", attemptId?: string, operationId: string, status: ReplaceUndoStatus, restored: Array<ReplaceRestoredItem>, alreadyRestored: Array<ReplaceRestoredItem>, conflicts: Array<ReplaceUndoConflict>, 
/**
 * 当前可安全走「仅恢复干净项」的文件数量。
 */
cleanRemaining: number, 
/**
 * 原替换中包含的未保存脏缓冲项，界面须明确提示在编辑器标签使用 `⌘Z` 撤销。
 */
dirtyBufferReminders: Array<DirtyBufferReplacedItem>, persistenceError?: string, } | { "outcome": "refused", reason: ReplaceUndoRefusal, detail: string, };

/**
 * 一次替换操作的简要摘要（用于界面展示最近的「撤销替换」入口与状态）。
 */
export type ReplaceOperationSummary = { id: string, projectId: string, queryText: string, replacement: string, status: ReplaceOperationStatus, createdAt: number, endedAt: number | null, clearedAt: number | null, appliedFiles: number, restoredFiles: number, heldFiles: number, skippedFiles: number, failedFiles: number, unknownFiles: number, dirtyBuffers: Array<DirtyBufferReplacedItem>, canUndo: boolean, };

/**
 * 克隆完成后的落位模式：打开为新项目（默认）或加入当前未归档项目作为工作目录。
 */
export type ClonePlacement = { "mode": "newProject" } | { "mode": "addToProject", projectId: string, };

/**
 * 克隆操作在核心库 `clone_operation` 表中的持久化状态。
 */
export type CloneStatus = "pending" | "cloning" | "published" | "registered" | "cancelled" | "failed" | "unknown";

/**
 * 发起系统 `git clone` 的请求。
 */
export type CloneRequest = { url: string, parentDir: string, folderName: string, placement: ClonePlacement, };

/**
 * 克隆前被宿主边界拒绝的原因（零磁盘副作用、未写意图或未派生子进程）。
 */
export type CloneRefusal = { "kind": "gitUnavailable", detail: string, } | { "kind": "invalidUrl", detail: string, } | { "kind": "embeddedCredentials", detail: string, } | { "kind": "disallowedProtocol", detail: string, } | { "kind": "protectedSourcePath", detail: string, } | { "kind": "invalidFolderName", detail: string, } | { "kind": "invalidParentDir", reason: NotOpenedReason, } | { "kind": "protectedTargetPath", reason: NotOpenedReason, } | { "kind": "targetNotEmpty", path: string, } | { "kind": "targetNotDirectory", path: string, } | { "kind": "targetAlreadyInFlight", path: string, } | { "kind": "projectNotFound", projectId: string, } | { "kind": "projectArchived", projectId: string, projectName: string, } | { "kind": "store", detail: string, } | { "kind": "shuttingDown", detail: string, };

/**
 * 一次持久化的克隆操作视图（来自核心库 `clone_operation`）。
 */
export type CloneOperationView = { id: string, sourceUrl: string, parentDir: string, folderName: string, stagingDir: string, targetPath: string, placement: ClonePlacement, status: CloneStatus, startedAt: number, endedAt: number | null, detail: string | null, 
/**
 * 失败、取消或崩溃恢复后独占暂存目录仍留在磁盘（未盲删）时为 true。
 */
stagingRetained: boolean, 
/**
 * 登记完成后归属的 Project ID（或 `addToProject` 指定的目标项目 ID）。
 */
projectId: string | null, 
/**
 * 登记完成后归属的 Workspace ID。
 */
workspaceId: string | null, };

/**
 * `start_clone` 命令结果。
 */
export type StartCloneOutcome = { "outcome": "started", operation: CloneOperationView, } | { "outcome": "refused", reason: CloneRefusal, };

/**
 * 克隆成功发布至最终目录后的登记结果（打开为新项目或加入已有项目）。
 */
export type CloneRegistration = { "kind": "openedProject", outcome: OpenWorkspace, } | { "kind": "addedWorkspace", outcome: AddWorkspace, } | { "kind": "failed", detail: string, };

/**
 * 克隆流式进度与状态推进事件。
 */
export type CloneProgressEvent = { operationId: string, status: CloneStatus, 
/**
 * 新增的已跨块脱敏 stderr 进度文本片段。
 */
chunk: string | null, 
/**
 * 阶段变化或终态时携带最新持久记录视图。
 */
operation: CloneOperationView | null, 
/**
 * 发布后登记结果（成功登记或登记失败但磁盘仓库已保留）。
 */
registration: CloneRegistration | null, };

/**
 * `cancel_clone` 命令结果。
 */
export type CancelCloneOutcome = { "outcome": "cancelled", operation: CloneOperationView, } | { "outcome": "alreadyFinished", operation: CloneOperationView, } | { "outcome": "notFound" };

/**
 * `retry_clone_registration` 命令结果（仅重试登记，绝不重新克隆或删除已克隆目录）。
 */
export type RetryCloneRegistrationOutcome = { "outcome": "registered", operation: CloneOperationView, registration: CloneRegistration, } | { "outcome": "failed", operation: CloneOperationView, registration: CloneRegistration, detail: string, } | { "outcome": "notEligible", detail: string, } | { "outcome": "notFound" };

/**
 * 克隆前系统 Git 可用性检查结果（仅检查 Command Line Tools `usr/bin/git`，不依赖 Node 工具链）。
 */
export type CloneGitReadiness = { "state": "ready", gitPath: string, } | { "state": "missing", detail: string, };
