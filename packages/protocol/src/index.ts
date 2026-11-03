// 由 crates/protocol 生成，勿手改；更新请运行 `pnpm protocol:gen`。

export const PROTOCOL_VERSION = 4;
export const ENV_SOCKET = "DURIO_CONTROL_SOCKET";
export const ENV_TOKEN = "DURIO_CONTROL_TOKEN";
export const ENV_INSTANCE = "DURIO_GATEWAY_INSTANCE";
export const EVENT_GATEWAY_STATUS = "gateway-status";
export const EVENT_RUN_CHANGED = "run-changed";
export const EVENT_RUN_OUTPUT = "run-output";
export const PI_SDK_PROVIDER = "pi-sdk";

export type GatewayFrame = { "type": "hello", protocolVersion: number, gatewayInstanceId: string, token: string, 
/**
 * Gateway 实际运行的 Node 版本（`process.version`），用于核对是否为钉住的随包 Node。
 */
nodeVersion: string, capabilities: Capabilities, } | { "type": "runStarted", runId: string, } | { "type": "runOutput", runId: string, delta: string, } | { "type": "runFinished", runId: string, outcome: RunOutcome, } | { "type": "toolExecRequested", runId: string, 
/**
 * Provider SDK 的工具调用标识（Pi 的 toolCallId），控制帧以它关联请求与结果。
 */
callId: string, 
/**
 * 模型协议里的工具调用标识（Responses 的 `call_id`），模型请求以它关联工具结果。
 */
modelCallId: string, command: string, } | { "type": "toolExecCancelled", runId: string, callId: string, } | { "type": "readToolOutput", protocolVersion: number, gatewayInstanceId: string, runId: string, callId: string, blobId: string, 
/**
 * [`HostFrame::StartRun`] 下发的本 Run 读取 token。
 */
readToken: string, } | { "type": "toolOutputUnreadable", runId: string, callId: string, detail: string, };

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
workspaceRoot: string, input: string, model: RunModel, 
/**
 * 本 Run 读取工具输出的 token（[`GatewayFrame::ReadToolOutput`]）。只在宿主与 Gateway 的内存里；
 * Run 结束、停止、出现记录缺口或 Gateway 断开即失效。
 */
toolOutputToken: string, } | { "type": "abortRun", runId: string, reason: string, } | { "type": "toolExecFinished", runId: string, callId: string, result: ToolExecResult, };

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
relayToken: string, };

/**
 * 宿主执行一次 shell ToolCall 的结果。
 */
export type ToolExecResult = { "kind": "exited", exitCode: number, output: ToolOutputRef, } | { "kind": "failed", detail: string, };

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
export type OpenWorkspace = { "outcome": "cancelled" } | { "outcome": "opened", view: WorkspaceView, reused: boolean, } | { "outcome": "notOpened", selected: string | null, resolved: string | null, reason: NotOpenedReason, };

export type NotOpenedReason = { "kind": "rootVolume" } | { "kind": "homeDirectory" } | { "kind": "systemDirectory" } | { "kind": "controlData" } | { "kind": "directory", problem: DirectoryProblem, } | { "kind": "unidentifiableVolume", fileSystem: string, } | { "kind": "invalidPath" } | { "kind": "store", detail: string, } | { "kind": "panelFailed", detail: string, } | { "kind": "busy" };

/**
 * 编辑器打开一个文件的结果（票 50）。打开只读取，不写入。
 */
export type OpenFile = { "outcome": "opened", file: OpenedFile, } | { "outcome": "notOpened", path: string | null, reason: FileRefusal, };

/**
 * 编辑器里的一个文件：位置、打开时读到的磁盘版本与内容。
 */
export type OpenedFile = { 
/**
 * 打开的路径：相对路径按当前 Workspace 根目录拼成的绝对路径，其中的链接不解析。保存时按它重新解析。
 */
path: string, 
/**
 * 解析链接后的真实路径，即读取与保存的对象；与 `path` 不同表示经链接打开。
 */
target: string, 
/**
 * `target` 在当前 Workspace 内时相对根目录的路径；不在其中时为 None（「不在工作目录内」）。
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
export type FileRefusal = { "kind": "noWorkspace" } | { "kind": "workspaceUnavailable", problem: DirectoryProblem, } | { "kind": "invalidPath" } | { "kind": "controlData" } | { "kind": "notAFile" } | { "kind": "tooLarge", size: number, limit: number, } | { "kind": "unreadable", problem: FileProblem, };

/**
 * 读写文件失败的原因。`detail` 是操作系统给出的原始错误。
 */
export type FileProblem = { "kind": "missing", detail: string, } | { "kind": "osDenied", detail: string, } | { "kind": "permissionDenied", detail: string, } | { "kind": "other", detail: string, };

/**
 * 保存一个编辑缓冲（票 50）：按 `path` 重新解析，核对它仍指向 `target` 且磁盘内容仍是 `base` 版本后写入。
 */
export type SaveFile = { path: string, target: string, 
/**
 * 缓冲所依据的磁盘版本的 SHA-256。
 */
base: string, text: string, 
/**
 * 写入时使用的行尾；`text` 中的各种换行都换成它。编码与 BOM 沿用磁盘上的原文件。
 */
eol: LineEnding, };

/**
 * 一次保存的结果。只有 `Saved` 写入了完整内容；其余都保留编辑缓冲，不能当作已保存。
 */
export type SaveOutcome = { "outcome": "saved", version: FileVersion, } | { "outcome": "conflict", conflict: SaveConflict, } | { "outcome": "refused", reason: FileRefusal, } | { "outcome": "readOnly", reason: ReadOnly, } | { "outcome": "writeFailed", problem: FileProblem, disk: FileVersion | null, };

export type SaveConflict = { "kind": "changed", current: FileVersion, } | { "kind": "deleted" } | { "kind": "retargeted", now: string, };

/**
 * 本次启动时宿主对应用数据区与核心库实际做了什么（票 21 启动步骤 ①②、票 19 Q11／Q13）。
 * 核心库未就绪时宿主不拉起 Gateway，UI 只显示这份诊断。
 */
export type StartupReport = { 
/**
 * 应用数据区目录。
 */
dataArea: string, previousExit: PreviousExit, store: StoreStartup, };

/**
 * 上一个持有应用数据区的实例是否正常退出。
 */
export type PreviousExit = { "kind": "clean" } | { "kind": "abnormal", marker: string, };

/**
 * 打开核心库的结果。除 `Ready` 外都表示启动被阻止，各变体只带已经实际完成的步骤。
 */
export type StoreStartup = { "state": "ready", integrity: IntegrityCheck, schema: SchemaChange, } | { "state": "unreadable", detail: string, } | { "state": "versionUnreadable", integrity: IntegrityCheck, detail: string, } | { "state": "damaged", findings: Array<string>, } | { "state": "newerSchema", integrity: IntegrityCheck, found: number, supported: number, } | { "state": "snapshotFailed", integrity: IntegrityCheck, from: number, to: number, detail: string, } | { "state": "writeOpenFailed", integrity: IntegrityCheck, from: number, to: number, detail: string, snapshot: PreMigrationSnapshot | null, } | { "state": "migrationFailed", integrity: IntegrityCheck, from: number, to: number, 
/**
 * 失败的那条迁移把库升到的版本。
 */
failedVersion: number, detail: string, snapshot: PreMigrationSnapshot | null, };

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
 * 可派发时为 None；否则为不能派发的原因。
 */
blocked: string | null, 
/**
 * 宿主当前的模型服务配置（不含凭证）。
 */
modelService: ModelServiceView | null, };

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
 * 凭证来源描述，例如「环境变量 DURIO_FAKE_UPSTREAM_KEY」；不含值。
 */
credentialSource: string, };

/**
 * 从核心库读回的 Run。
 */
export type RunSummary = { id: string, workspaceId: string, workspaceRoot: string, 
/**
 * 本次已接受的用户输入（Turn）。
 */
input: string, status: RunStatus, 
/**
 * Provider 输出（已脱敏）；执行中为 None。
 */
output: string | null, 
/**
 * Trace 无法继续可靠记录时的原因；None 表示未发现记录缺口。
 */
traceGap: string | null, acceptedAt: number, endedAt: number | null, modelRequestCount: number, };

export type RunStatus = { "state": "accepted" } | { "state": "running" } | { "state": "completed" } | { "state": "failed", stage: RunFailureStage, detail: string, } | { "state": "aborted", detail: string, };

export type RunFailureStage = "dispatch" | "gateway" | "adapter" | "model";

/**
 * Run 的详情：Provider Binding、逐次模型调用与 ToolCall，全部从核心库读取。
 */
export type RunDetail = { run: RunSummary, binding: ProviderBinding, modelRequests: Array<ModelRequestView>, toolCalls: Array<ToolCallView>, };

/**
 * Run 接受时固定的 Provider Binding 与模型路径。
 */
export type ProviderBinding = { agentProvider: string, sdkPackage: string, sdkVersion: string, adapterVersion: string, modelService: string, modelId: string, protocol: string, upstreamBaseUrl: string, 
/**
 * Provider 实际使用的中继端点（不含 token）。
 */
relayEndpoint: string, };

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
path: string, state: AttemptState, recordedAt: number, sentAt: number | null, httpStatus: number | null, endedAt: number | null, 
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

export type AttemptState = "inFlight" | "completed" | "upstreamFailed" | "httpError" | "streamInterrupted" | "upstreamUnreachable";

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
stopRequested: boolean, requestedAt: number, endedAt: number | null, 
/**
 * 完整输出的字节数（已保存时）。
 */
outputBytes: number | null, };

export type ToolCallState = { "state": "running" } | { "state": "exited", exitCode: number, signal: number | null, } | { "state": "notStarted", detail: string, } | { "state": "unknown", detail: string, };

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
snapshot: ReportedUsage | null, };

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
