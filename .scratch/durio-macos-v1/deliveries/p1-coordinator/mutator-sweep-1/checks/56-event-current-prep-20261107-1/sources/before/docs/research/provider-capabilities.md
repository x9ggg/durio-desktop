# Pi SDK、Pi RPC 与 Codex App Server：执行和观测能力

调查日期：2026-10-31（Asia/Shanghai）。对应 [Pi SDK、Pi RPC 与 Codex App Server 实际暴露哪些执行和观测能力？](https://github.com/nineofoursyrup/durio-desktop/issues/4)，服务于 [durio macOS 初版：产品与架构规格决策地图](https://github.com/nineofoursyrup/durio-desktop/issues/1)。本文只记录事实、边界与待验证问题，不选择架构、不裁定需求降级。

## 调查基线与证据等级

| 对象 | 本次固定基线 | 说明 |
|---|---|---|
| Pi | [v1.4.0](https://github.com/earendil-works/pi/releases/tag/v1.4.0)，commit `4a080252f06caf63a525d7873c5d94d3c23887e0` | 2026-10-21 发布；以 `earendil-works/pi` 和 `@earendil-works/*` 为准。已从当前 [Quickstart](https://pi.dev/docs/latest/quickstart) 确认 Pi 1.0+ 与 Durable 的入口，不沿用旧 pi-mono 经验。 |
| Codex | [rust-v0.166.0](https://github.com/openai/codex/releases/tag/rust-v0.166.0)，commit `6ff1e1ca3b30fc8b914720681fcf5fe62e95f856` | 2026-10-29 发布；附注：annotated tag object 是 `593389380740f7b4762771573c447ccfdc59742f`，不是 commit。 |
| Codex 在线说明 | [官方 App Server 文档](https://learn.chatgpt.com/docs/app-server) | 原 `developers.openai.com/codex/app-server` 当前跳转至此；在线文档为滚动版本，以下源码结论固定于上述 commit。 |
| 本机可用材料 | `/opt/homebrew/lib/node_modules/@openai/codex/package.json` 标记 `0.165.0` | 先检查了本地安装与项目文件；本地为分发包，不能充当 0.166.0 源码证明。没有运行 CLI、读取用户配置／凭证／会话。 |

证据标记：**官**＝官方文档或公开类型明确提供的契约，保证范围仍受该版本和模型能力限制；**源**＝固定 commit 的实现观察，可能变化；**推**＝由列明证据推出的限制；**待**＝未做运行时验证，不能当作已支持。内部 API 和实验 API 即使出现在官方源码，也不升级为稳定公开保证。

本次仅获取官方文档和源码；没有安装依赖、执行模型请求、运行 provider、访问凭证、实现 adapter、提交或推送代码。原始源码在临时目录只供阅读，仓库产物只有本文件。

## 结论

1. **三者都不能仅凭默认会话事件承诺“完整观察每个实际模型调用”。** Pi SDK 有深入的请求 hooks；Pi RPC 默认只转发 session events；Codex 公开 App Server 主要暴露 thread/turn/item。调用内重试、压缩、辅助调用、传输转换需要分别核对。[P3], [P5], [P6], [P8], [C1], [C5]
2. **Pi 的可观测性强于只看消息流，但 payload hook 仍不是 wire capture。** `context_with_system`、`before_provider_request`、`provider_stream_event` 分别观察 transcript、provider payload 对象和已解析 provider 事件；HTTP 字节、SSE 帧、WebSocket 帧是不同层级。[P3], [P4]
3. **Codex 并非只有聚合 tokens。** 固定版本源码存在内部单 response usage 通知，也提供可选的本地 rollout trace；二者都有明确限制，不能作为默认、稳定、无丢失的公开 RPC 保证。[C5], [C6], [C7]
4. **取消、恢复历史与暂停后续跑必须分开。** Pi 的 `abort()`／RPC `abort` 和 Codex `turn/interrupt` 可停止当前工作；打开历史后继续是另一项能力。本次没有发现两套公开普通会话 API 对任意执行点进行无损暂停／恢复的契约。Pi Durable 是另一个实验 harness，另见下文。[P1], [P2], [C1], [C2], [D1]
5. **模型服务商不是 Agent Provider。** Pi SDK 与 Pi RPC 是同一 coding-agent 引擎的两种接入方式；Pi 内部 `provider/model` 和 Codex `modelProvider/model` 指模型接入。更换它们不等于更换 agent 引擎，也不证明不同引擎间的状态、工具或历史可无损迁移。[P1], [P2], [P13], [C2], [C11]

## 观测层级

以下是本文的分析用语，不是对项目领域模型作决定。

| 层级 | 内容 | 不能据此推出 |
|---|---|---|
| A：客户端输入 | 用户原始文本、附件引用、调用 adapter 的参数 | 引擎实际提交给模型的完整 Prompt |
| B：模型上下文 | 系统指令、开发者指令、工具声明、历史、压缩后的 transcript | provider 最终 JSON、headers 或网络重试次数 |
| C：provider 结构 | 序列化前／传输前请求对象、解析后的 provider 事件 | 与实际 HTTP／WebSocket 字节完全一致 |
| D：传输尝试 | 每次 HTTP 请求／WebSocket message、重试、实际 headers/body、返回流 | 服务端再次路由、隐式预处理或隐藏推理的完整内部状态 |
| E：服务端内部 | 服务端实际执行、未返回的内部数据 | 客户端不能由 B/C/D 记录反推未暴露内容 |

一次用户提交可以触发多个 agent turn；一次 turn 可以触发多个模型请求；一次模型请求还可能有多个传输尝试。Pi 自己定义的 turn 是一次 assistant response 加其工具调用；Codex turn 是一次用户工作单元，其内部可多轮采样。因此不能直接跨 provider 对齐 `turn` 的数量。[P5], [C1], [C7]

## 执行能力矩阵

这里的 Pi SDK 特指 `@earendil-works/pi-coding-agent` 的 `createAgentSession()`，Pi RPC 指 `pi --mode rpc`；Pi Durable 单列。

| 能力 | Pi SDK | Pi RPC | Codex App Server |
|---|---|---|---|
| 会话／恢复／分支 | **官** `SessionManager` 保存 entry tree；active leaf 决定当前上下文。可创建、打开、继续、fork；runtime 可替换活动 session，替换后需重新订阅。[P1], [P10] | **官** `new_session`、`switch_session`、`fork`、`clone`、`get_tree`、`get_entries`；`get_entries(since)` 可读压缩前历史及弃用分支。[P2] | **官** `thread/start/resume/fork/read`；fork 可指定 `lastTurnId`；`sessionId`、`forkedFromId`、`parentThreadId` 含义不同。历史读取／分页与重新启动执行分开。[C1], [C2], [C3], [C14] |
| 流式回复／工具执行 | **官** `subscribe()` 获取 message/tool/queue/compaction/retry 生命周期；`message_end` 是完整消息，`agent_settled` 表示没有后续自动工作。[P1], [P5] | **官** 同类事件 JSONL；`message_update` 是 delta-only，去掉 SDK 累计快照；成功 `prompt` response 只代表接受／排队／被扩展处理。[P2], [P5] | **官** `turn/*`、`item/*` 与文本／推理／命令输出 delta；`item/completed` 为最终 item；`turn/completed` 可 completed/interrupted/failed。推理只包含模型实际暴露的部分。[C1], [C4] |
| 工具定义／替换／拦截 | **官** `tools/noTools/excludeTools/customTools`；扩展 `tool_call` 可改输入或 block，`tool_result` 可变换结果，工具可调用子工具。[P1], [P3] | **官／推** 可加载相同扩展；基础 RPC 命令没有通用“把每个内置工具发回宿主执行”的接口；要做此事须由扩展实现桥接。[P2], [P3], [P9] | **官** MCP；实验 `dynamicTools` 通过 `item/tool/call` 交给客户端执行。**源** `PreToolUse` hook 可 block／改输入，但这不等于任意替换全部内置工具；不能从审批事件推出全工具代理能力。[C1], [C2], [C9] |
| 权限／交互握手 | **官** tool hook 加 `ctx.ui.confirm/select/input` 可构造询问；Pi 默认不会每次工具调用前询问。权限政策与 sandbox 须按宿主选择单独确定。[P3], [P9], [P14] | **官** `extension_ui_request/response` 支持阻塞式 dialog 与取消／timeout；`custom()` 等 TUI 能力不支持。它是扩展 UI 子协议，不自动构成完整权限系统。[P9] | **官** command/fileChange/permissions approval、MCP elicitation，携带 request/thread/turn/item 标识；客户端答复后有 resolved 通知。哪些调用需要审批受配置约束。[C1], [C10] |
| 取消／steer／恢复 | **官** `abort()` 等到 idle；`steer()`、`followUp()` 分别在当前 assistant/tool 边界或当前 run 后处理；历史可恢复。**待** 任意执行点 freeze/resume 不在已核查普通 SDK 契约中。[P1] | **官** `abort`、`abort_retry`、`abort_bash`、`clear_queue`、steer/follow_up；不是暂停并保留正在执行的网络流／进程快照。[P2] | **官** `turn/steer`、`turn/interrupt`、`thread/resume`；**推** interrupt 后加载历史再开启 turn，不能声称恢复了原网络流或外部副作用的执行点。[C1], [C2], [C14] |
| 压缩／分支摘要 | **官** 自动阈值／overflow recovery、手动 compact；可在扩展里取消或自定义压缩，原始 entry 保留。[P16], [P10] | **官** `compact`、`set_auto_compaction`，压缩结果及 retry events；`estimatedTokensAfter` 是估计，摘要 usage 可合并多个调用。[P2], [P5] | **官** `thread/compact/start` 与 `contextCompaction` item。**推**这个 item 不提供完整压缩模型请求／返回；诊断 trace 另有 compaction 记录。[C1], [C4], [C7] |
| 模型／推理参数 | **官** model runtime、model、thinkingLevel、scopedModels；底层 stream options 有温度／maxTokens／samplingParams 等，生效受 API adapter 限制。[P1], [P4] | **官** `set_model/get_available_models/set_thinking_level/get_available_thinking_levels`；不能把底层全部 StreamOptions 当作 RPC 的逐 prompt 参数。[P2] | **官** `model/list` 返回模型及支持的 effort；thread/turn 支持 model、effort、summary、serviceTier 等。**源**该版本 `WireApi` 只接受 Responses；自定义 `modelProvider` 不等于任意 Chat Completions 或 Anthropic endpoint。[C1], [C2], [C11] |
| 错误／重试 | **官** assistant error/abort、auto_retry 与 summarization retry events；SDK prompt 等待自动重试完成。**源** provider SDK／transport 还可内部重试。[P1], [P4], [P5], [P8] | **官** 命令失败与 prompt 接受后的 provider 失败分开；还要处理子进程退出、stderr、I/O backpressure；`agent_end` 不是最终 idle。[P2], [P5] | **源／官** error 有 `willRetry`、thread/turn 标识；模型接入配置有 request/stream retry；失败 turn 状态与瞬态错误不同。[C8], [C11] |
| 父子 Agent | **官** coding-agent 默认不内置 sub-agents；示例扩展以独立 Pi 进程实现。`parentSession` 也可由 fork/clone 建立，不能单独证明任务委派关系。[P10], [P11], [P17] | **推**必须同时采集扩展创建的子进程／session；父进程单独的 RPC 日志不是子调用全量日志。[P2], [P11] | **官／源** `parentThreadId` 指 subagent，`forkedFromId` 指 fork；collab items 提供 sender/receiver/new-thread 信息；rollout trace 能关联 multi-agent v2 子线程。[C3], [C4], [C7] |

## 每次模型调用的可见内容

| 数据 | Pi SDK | Pi RPC 默认协议 | Codex 公开 App Server |
|---|---|---|---|
| 原始用户 Prompt、宿主请求参数 | **官**宿主可保留调用值；模板／扩展仍可能变换输入。[P1] | **官**可保留发送的 command；不是引擎最终 Prompt。[P2] | **官**可保留 `thread/start`／`turn/start` 值；不包含 Codex 后续生成的完整请求。[C2], [C14] |
| 完整模型 transcript／系统指令／工具声明 | **官** `systemPrompt/messages` 可读，`context_with_system` 在普通 agent 调用前观察完整 transcript。**推**需在所有变换之后观察，不能用运行结束后的 state 重建每个过去请求。[P1], [P3] | **官** `get_messages/get_entries` 可查历史与持久 system entries。**推**没有默认的每请求 `context_with_system` 事件，request-local 变换不保证持久保存。[P2], [P3], [P10] | **待／推**没有核实到公开“获取每次最终模型 Prompt”的 RPC 契约；公共 items 是投影，不能由它重建全部 instructions/tools/input。源码诊断路径见下文。[C2], [C4], [C7] |
| provider payload 对象 | **官** `before_provider_request` 可观察／替换；低层 `onPayload`。**源**压缩和分支摘要存在绕过普通 hooks 的路径。[P3], [P4], [P6], [P7] | **推**hook 是 extension event，不在默认 JSON session event 枚举中；需扩展另行采集／传递，不能冒充默认 RPC 输出。[P3], [P5] | **待**公开 RPC 不返回全部每请求 payload；可选本地 rollout trace 有 request payload，受下述限制。[C1], [C7] |
| 最终 HTTP／WebSocket wire request | **官／推**`fetch` 可注入受支持的 HTTP adapter，但明确不覆盖 WebSocket；`onPayload` 位于 serialization／SDK retry 之前，不是 wire 保证。[P4], [P8] | **待**基础 RPC 未提供；扩展、transport instrumentation 能否覆盖所选组合须验证。[P2], [P4], [P8] | **待**公开 RPC 未提供；trace 可能记录逻辑全量输入而非 WS 增量帧，不能声称字节一致。[C7], [C12] |
| response／回复／流 | **官**最终 `AssistantMessage` 有文本、thinking、tool calls、stopReason、可选 responseId/responseModel；`provider_stream_event` 在归一化前但解析后，支持取决于 adapter；`after_provider_response` 只有 status/headers。[P3], [P4] | **官**收到归一化消息与 delta；不默认收到 raw provider stream events／HTTP body。[P5] | **官**item／delta 是公开结果；**源**内部 raw items 也经过处理，可去掉 warehouse metadata／media。trace 保存完成的 output items，不逐条保存所有流 delta。[C4], [C5], [C7], [C15] |
| 单调用 token usage | **官**每条 assistant message 有 Usage；provider 未流式提供时中间可为零。**源**摘要可合并多次调用、嵌套工具上报 usage，并非每个网络 attempt 必有完整 usage。[P4], [P5], [P7] | **官**message usage 可用；`get_session_stats` 是更大范围汇总，包含工具／摘要等，不可当一次模型调用。[P2], [P5] | **官／源**`thread/tokenUsage/updated` 含 total/last；没有独立 responseId，不能据此做完整逐请求 ledger。内部 `rawResponse/completed` 和 trace 提供更细信息，但不是该公开保证。[C5], [C7] |
| 费用 | **源**`calculateCost()` 以 model rates × usage 计算；不是账单证明，零值也不能自动解释为免费。定价变化、未返回 usage 与工具是否上报都影响完整性。[P12], [P3] | **官／推**session totals 的 cost 与 per-message cost 继承上述限制。[P2], [P12] | **源／待**公开 TokenUsageBreakdown 是 token 字段；内部 response usage metadata 可有 amount，但可缺省且 internal-only。账户额度／token totals 不能冒充每请求实际结算费用。[C5] |
| 服务端内部状态／隐藏推理 | **推**所有客户端观测限于 provider 返回值；opaque signatures／thinking 字段不是服务端完整内部状态。[P4] | **推**同左，且默认协议还作归一化。[P5] | **官／推**reasoning delta 只在模型支持且返回时出现；客户端日志不能补出服务端未暴露的推理或路由细节。[C1], [C4] |

## Pi：为何普通 hooks 仍不足以证明全量

**源：普通 assistant 请求的路径。** `sdk.ts` 给 `Agent` 配置 `onPayload/onResponse/onProviderStreamEvent`，普通 agent loop 将其传给 `streamFunction`。`before_provider_request` 的 payload 变换按 handler 链执行；如果采集 handler 后面还有变换，采集值还不是链最终值。`provider_stream_event` 不是持久记录，宿主必须自行保存。[P6], [P3]

**源：压缩／分支摘要是独立调用路径。** `AgentSession._runDefaultCompaction()` 与 `generateBranchSummary()` 直接使用 `agent.streamFunction`；摘要构建的 `requestOptions` 不带普通 Agent 的上述三个回调，SDK 的 `buildRequestOptions()` 也没有为这条路径补入它们。它会补 headers transformation 等设置。由此可知，在此版本中仅安装普通 payload/response/stream extension hooks，不能证明捕获了摘要调用；摘要 usage 还可能把多个请求合成一个值。这是源码路径观察，未运行验证。[P6], [P7]

**源：内部重试可发生在一次 payload hook 之后。** 以 Pi 的 `openai-codex-responses` adapter 为例：调用 `onPayload` 后才构造 JSON、选择 WebSocket/SSE；SSE 压缩 body 后进入 HTTP retry loop，WebSocket 失败还可能回落 SSE。一次 payload hook 不等于一次网络请求。[P8]

**源：辅助工作也可能产生额外请求。** 当前版本的 cache warmer 可重发上下文并把 `maxTokens` 限为 1，成功后写 `cache_warm` usage entry；它不是普通 assistant 回复事件。自定义工具也能自行调用其他模型，文档要求工具主动上报这些 usage。只追踪主会话消息会漏掉这些工作或它们的细节。[P15], [P3]

**推：可行接缝不等于完成覆盖。** SDK 允许控制 model runtime／stream function／工具／扩展；因此可以研究统一采集接缝。若需求是每次实际发送与接收的内容，还需核对具体 HTTP SDK、WebSocket、摘要、路由、嵌套工具和重试；`fetch` 的公开说明已排除“天然覆盖所有 transport”。本票没有实现或验证这些接缝。[P1], [P4], [P6], [P8]

## Codex：公开事件、内部事件与本地诊断必须分开

**官／源：公开结果投影。** `ThreadItem` 适合构建会话 UI，token update 有 `total` 和 `last`；它们没有返回每次完整 upstream input 的契约。`PreModelRequest/PostModelRequest` hooks 的源码输入是 session/turn/model/cwd/transcript path，以及 post 状态／usage；并没有完整 payload 字段。这两个 hooks 是 observation-only，返回 stdout 不被解释为控制指令。[C4], [C5], [C13]

**源：内部 raw events 确实存在。** `thread/start.experimentalRawEvents` 标明 internal use；`rawResponseItem/completed` 与 `rawResponse/completed` 明确标为 internal-only。后者有 `responseId`、可选 usage、usage metadata；公开 JSON schema 生成器排除了这两个通知。前者会清理 executed-tool metadata，配置还可移除媒体。这些能力值得记录，但不能误称稳定公开的原始 wire API。[C2], [C5], [C6]

**源：可选 rollout trace 提供更深的证据。** `CODEX_ROLLOUT_TRACE_ROOT` 可启用本地 trace bundle，含 `trace.jsonl`、`payloads/*.json`，并可离线归约成 `state.json`。它记录 inference attempts、请求、完成 output items、usage、工具、compaction 和 multi-agent v2 关联；无需把它误说成不存在。[C7]

其限制同样明确：[C7], [C12], [C15]

- 默认关闭；启动和写入是 best-effort，诊断写入失败不得导致会话失败，因此不是无丢失 ledger。
- `InferenceTraceAttempt` 用来区分某些 auth recovery／WebSocket fallback 尝试；更低层 SDK／HTTP transport 的重试覆盖仍需验证，不能只由类名断言每个网络 attempt 均被记录。
- 请求通常是 provider request，但遇到未记录的 WebSocket warmup 复用，会保存逻辑全量 request，实际发出的可能是带 `previous_response_id` 的增量输入；warmup `generate=false` 不记为 inference。
- response 记录完成的 output items、response/request id、usage，不保存所有原始 stream delta，更不是逐字节 response body。
- 这是一条源码提供的本地诊断通路，不等于公开 App Server 提供的事件，也不保证服务端未返回数据可见。

**推：后续讨论有三个不同事实选项。** 仅使用公开 RPC、使用固定版本诊断文件、修改／包裹传输层，能承诺的观测范围不同。本研究不在三者中做选择，也不把“先只展示 items”定为产品降级方案。

## Pi Durable：当前官方另一个 harness，不能与普通 SDK／RPC 混用结论

固定 Pi v1.4.0 已包含 `@earendil-works/pi-durable`，README 明确为 **Experimental，API 可在 release 间无预告变化**。它建立在 pi-ai 与 Chord 上，不是 `createAgentSession()`／`pi --mode rpc` 的别名。[D1]

| 事实 | 范围与限制 |
|---|---|
| 持久运行与恢复 | **官**模型 turn、工具、任务状态先 commit 再展示；重开 storage 后 `harness.resume()` 推进未完成任务。任务 phase 可能从头重跑；不能把任务 checkpoint 等同于任意外部副作用 exactly-once。[D1] |
| 会话／子任务 | **官**conversation、fork、owned task graph、abort 与 subagent 概念；父子任务归属是该 harness 的模型，不自动出现在普通 Pi RPC。[D1] |
| 存储 | **官**SQLite、JSONL、Memory 等 backend。SQLite 使用 WAL／`synchronous=NORMAL`，进程崩溃与断电保证不同；这不决定 durio 的 memory 模型，也不意味着普通 coding-agent session 已改成 SQLite。[D1] |
| 事件／hooks／usage | **官**实验 `watchEvents()` 从 commits 派生事件，落后超过 100 batches 会给新 snapshot；generation `beforeRequest/afterResponse`，tool `beforeTool/afterTool`；`pi.usage` 按模型／工具汇总。它们仍不构成全量 wire capture 的保证。[D1] |

## 对后续规格讨论的事实约束与待实测项

这些是能力缺口／验收问题，不是实现任务或默认产品决策。

1. **采集契约要先指定层级与计数单位。** “完整 Prompt”是用户输入、effective transcript、provider JSON，还是实际 wire body；“每次调用”是否含重试、摘要、cache warm、子 agent、自定义工具调用。未定义前不能声称需求已满足。[P4], [P7], [P8], [C7]
2. **请求关联和丢失检测需要宿主补足或验证。** Pi RPC session events 通常无 command id；Codex thread/turn id 不是所有 upstream attempt id。默认事件流不保证自带应用级 durable cursor、全量回放与逐调用 ledger。[P2], [P5], [C5], [C7]
3. **至少验证这些边界再作承诺：** 模板／扩展改 Prompt；摘要与 overflow；HTTP 内部重试；WebSocket 增量和 fallback；中途 cancel；子 agent 和嵌套工具自行调用模型；provider 不返回 usage；进程断连／崩溃后的记录完整性。可先采用本地 fake provider／transport 验证协议行为；真实 provider 运行另需授权。
4. **tool approval 与安全暂停不能只看 UI。** 需要确认拒绝后执行确实未发生、timeout／断连如何处理、取消是否传播；本票只核查可用 handshake，没有验证跨进程故障或外部副作用。[P9], [C9], [C10]
5. **跨 Agent Provider 的会话迁移与 memory 持有方仍是决策问题。** 官方接口没有承诺 Pi 的 entry tree、Codex 的 thread history、LangGraph state 相互无损转换。本票未调查 LangGraph，也不裁定宿主 memory SQLite 与 provider 自有状态的关系。

## 来源索引

以下 Pi 链接固定于 `4a080252f06caf63a525d7873c5d94d3c23887e0`，Codex 源码链接固定于 `6ff1e1ca3b30fc8b914720681fcf5fe62e95f856`；正文每项引用均指向官方材料。

[P1]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/docs/sdk.md
[P2]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/docs/rpc-commands.md
[P3]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/docs/extensions.md
[P4]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/ai/src/types.ts
[P5]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/docs/json.md
[P6]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/src/core/sdk.ts#L336-L426
[P7]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/src/core/compaction/compaction.ts#L619-L752
[P8]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/ai/src/api/openai-codex-responses.ts#L279-L435
[P9]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/docs/rpc-extension-ui.md
[P10]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/docs/session-format.md
[P11]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/examples/extensions/subagent/README.md
[P12]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/ai/src/models.ts#L1236-L1255
[P13]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/docs/models.md
[P14]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/docs/security.md
[P16]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/docs/compaction.md
[P17]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/README.md
[P15]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/src/core/cache-warmer.ts#L297-L352
[C1]: https://learn.chatgpt.com/docs/app-server
[C2]: https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/app-server-protocol/src/protocol/v2/thread.rs
[C3]: https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/app-server-protocol/src/protocol/v2/thread_data.rs#L204-L224
[C4]: https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/app-server-protocol/src/protocol/v2/item.rs
[C5]: https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/app-server-protocol/src/protocol/v2/thread.rs#L1961-L2044
[C6]: https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/app-server-protocol/src/export.rs#L74-L78
[C7]: https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/rollout-trace/README.md
[C8]: https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/app-server-protocol/src/protocol/v2/notification.rs#L59-L69
[C9]: https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/hooks/src/events/pre_tool_use.rs
[C10]: https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/app-server-protocol/src/protocol/common.rs#L1844-L1885
[C11]: https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/model-provider-info/src/lib.rs
[C12]: https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/core/src/client.rs#L2266-L2342
[C14]: https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/app-server-protocol/src/protocol/v2/turn.rs
[C15]: https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/rollout-trace/src/inference.rs
[C13]: https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/hooks/src/events/model_request.rs#L1-L81
[D1]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/durable/README.md

补充可直接定位的实现：[Pi Agent hooks 进入 loop](https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/agent/src/agent.ts#L476-L485)、[Pi 默认压缩调用](https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/src/core/agent-session.ts#L2780-L2805)、[Pi 分支摘要请求](https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/src/core/compaction/branch-summarization.ts#L344-L351)、[Codex thread/start 与 internal raw opt-in](https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/app-server-protocol/src/protocol/v2/thread.rs#L62-L166)、[Codex raw notification 清理](https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/app-server/src/bespoke_event_handling.rs#L1203-L1229)、[Codex inference trace 非 delta response 与 best-effort](https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/rollout-trace/src/inference.rs#L82-L205)。

## Context pointer

- Repository：`nineofoursyrup/durio-desktop`
- Branch：`research/provider-capabilities`
- Base：`222988821f528e16f0f45597c21d7acd217f7c12`
- Worktree：`/Users/nineofour/.codex/worktrees/durio-wayfinder-provider-capabilities/Durio-desktop`
- File：`docs/research/provider-capabilities.md`
- State：local **uncommitted** research artifact；未 commit／push。引用该文件需要此 worktree，不能把分支名当作已上传的远端文件。
