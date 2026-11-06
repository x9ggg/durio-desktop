# LangGraph.js 的编排、持久化与恢复能保证什么？

调研日期：2026-10-31。对应 [LangGraph.js 的编排、持久化与恢复能保证什么？](https://github.com/nineofoursyrup/durio-desktop/issues/5)，属于 [macOS 初版规格决策地图](https://github.com/nineofoursyrup/durio-desktop/issues/1)。本文提供事实与验证边界，不决定 Pi、Codex、LangGraph 的组合方式。

**结论：LangGraph.js 可以在本机编排函数、流式输出、保存图状态并恢复执行；它不因此获得文件系统、Git 或外部工具的事务恢复能力。** 已保存的 task 结果可以避免部分重复执行，但尚未可靠记录完成结果的副作用仍可能重跑。`interrupt`、取消、进程崩溃、历史 replay 是不同操作，不能共用一个含糊的“恢复”承诺。[Functional API][functional] [Interrupts][interrupts] [Time travel][time-travel]

## 证据口径与版本

- **官方保证**：当前官方 JavaScript/TypeScript 文档明确描述的接口或语义，仍受其列出的条件约束；不是本产品已经通过的验收。
- **源码观察**：指定发行 tag、已发布包或 main commit 中的实现行为；不把未发布 main 当成发行保证。
- **推论**：由这些事实推得的产品边界，明确与官方承诺区分。
- **待实测**：只读研究不能证明的部署、崩溃、性能或完整性问题。

本次查询 npm registry 的 `latest`：`@langchain/langgraph` **1.5.3**、`@langchain/langgraph-checkpoint` **1.2.1**、`@langchain/langgraph-checkpoint-sqlite` **1.1.0**。这些是查询当时的版本，不是版本选择决定。[core registry][npm-core] [checkpoint registry][npm-checkpoint] [SQLite registry][npm-sqlite]

| 对象 | 锁定证据 |
| --- | --- |
| 核心发行版 1.5.3 | 官方 tag `@langchain/langgraph@1.5.3` → commit `b09eb0662358457955131fe0bfec1d7c11e7d7c5`，2026-10-26；实际包名在 `libs/langgraph-core/package.json`，不是仓库中的兼容包 `libs/langgraph`。[发行包定义][core-package] |
| 核心已发布产物 | 直接只读下载 registry tarball，检查 `package/dist/pregel/loop.js`，未安装、未执行；用于交叉验证下面的 `sync` 差异。[npm tarball][npm-tarball] |
| SQLite 发行版 1.1.0 | 官方 tag → commit `4510774dd362264f44efd34b29b4f5648eeb4c4c`，2026-10-12。[SQLite 包定义][sqlite-package] |
| 官方 main 对照 | `b2186a9e502931cc1606561c290d0c0f43acb853`，2026-10-31（+09:00）；只用于发现漂移，核心恢复结论以下优先引用发行 commit。[main commit][main] |
| 在线文档 | 阅读 `/oss/javascript/` 页面；旧 `durable-execution` 当前重定向到 `persistence`，具体耐久性移到 `checkpointers`。在线文档会变，且已经发现一项与发行源码不一致的描述，详见下文。 |

## 状态、执行与恢复的事实

| 主题 | 分层结论与边界 |
| --- | --- |
| State | **官方保证**：图由 State、节点函数和边组成；节点提交更新，reducer 决定如何合并。并行节点属于同一 superstep。消息只是可选的 State 数据，`MessagesValue` 提供消息 reducer；`UntrackedValue` 明确不进入 checkpoint。[Graph API][graph] |
| Thread | **官方保证**：checkpointer 以 `configurable.thread_id` 定位跨多次调用累积的图状态。**推论**：它不是 OS 线程、用户身份、Git branch 或独立进程；宿主必须定义这些标识之间的映射，不能仅凭同名推定等价。[Checkpointers][checkpointers] |
| Checkpoint | **官方保证**：完整快照位于 superstep 边界，含状态、下一步、任务/中断等；节点完成还可保存 pending writes，使同一步中成功兄弟节点在失败恢复时不必重做。必须同时考虑实际 durability 模式和 saver 是否已完成写入。[Checkpointers][checkpointers] |
| 数据内容 | **源码观察**：SQLite saver 的两张核心表保存序列化 checkpoint/metadata 与 task writes，主键包含 thread、namespace、checkpoint（writes 还含 task/index）。这不是项目目录或 Git objects 的快照。[SQLite 实现][sqlite-source] |
| 查询与分叉 | **官方保证**：`getState`、`getStateHistory` 读取状态；`updateState` 产生新 checkpoint，并按 reducer 应用更新。历史 replay 会重新运行所选 checkpoint 之后的模型/API/interrupt；这不是播放已录制 trace。[Checkpointers][checkpointers] [Time travel][time-travel] |
| Interrupt / resume | **官方保证**：需 checkpointer、稳定 thread ID、可序列化 payload；通过 `new Command({ resume: ... })` 提供答案。恢复从中断节点函数开头重跑；函数式调用子图时，父包装节点也会重跑。多个 interrupt 的答案按顺序匹配，不可任意重排或吞掉其控制流异常。[Interrupts][interrupts] |
| Task 结果复用 | **官方保证**：Functional API 的 entrypoint 从头执行，但复用已经保存的 task/子图结果；非确定性值与副作用应放进 task。未完成的 task 仍可能重新执行，因此需要幂等键或结果核对。task 不是外部系统的 exactly-once 事务。[Functional API][functional] |
| 重试 | **官方保证**：`retryPolicy` 是 opt-in；配置后可设尝试次数、退避、jitter、错误判定。无 policy 时不会自动重试。interrupt/控制流异常与已触发的 abort 不走普通重试。**源码观察**：每次尝试清空图的 buffered writes，再调用节点；这不撤销文件或网络副作用。[Fault tolerance][fault] [retry.ts][retry-source] |
| 超时与错误处理 | **官方保证**：JS 自 1.4.0 提供节点 timeout、errorHandler、RunControl drain。timeout 可分 run/idle；重试耗尽后可进入 errorHandler。JS `task`/`entrypoint` 没有该 errorHandler 选项，不能套用 Python API。[Fault tolerance][fault] |
| 图代码变更 | **官方保证**：恢复使用当前编译的图；暂停中的节点不能随意删改名字，状态键重命名会丢失原映射，不兼容类型变化可能失败。**推论**：checkpoint 不会自动固定旧工具实现、prompt、依赖或工作目录版本。[Graph migrations][migrations] |

### `sync` 的在线文档与发行实现存在差异

**官方文档描述**：阅读时的 JS [Checkpointers / Durability modes][durability-doc] 写明 `exit` 只在结束/错误/interrupt 保存，`async` 可在后续步骤运行时后台写；该页把 `sync` 描述成“中间步骤仍可先行，仅结束时等待”，并声称首个用户节点也可能早于任何 checkpoint 提交。

**已发布源码观察**：1.5.3 的 [loop.ts][loop-sync] 在完整 superstep 的 `_putCheckpoint` 后，若 `durability === "sync"`，会等待 `_awaitCheckpointerPromises()`，然后才输出 values 并准备下一步；等待集合的实现见 [persistence barrier][loop-barrier]。npm 1.5.3 tarball 的 `dist/pregel/loop.js` 也包含这一调用。该路径在本次 main 对照中相同。因此**不能用当前页面的那段文字代表 1.5.3 的实际 scheduler 行为**。

**源码观察**：默认 durability 为 `async`，而非 `sync`；正常收尾的 finally 会等待已跟踪的 checkpointer promises。`exit` 跳过中间增量持久化。对应 [默认值与执行收尾][pregel-source]、[checkpoint 调度][loop-checkpoint]、[task writes][loop-writes]。`sync` 的屏障等待 saver Promise 完成，并没有把外部工具操作加入数据库事务。

**推论 / 待实测**：对 1.5.3，应以已发布实现为锁版本的行为假设，同时实测慢 saver、写失败、首个用户节点之前的 admission 边界。任何模式在第一个可靠提交前被硬杀，都可能缺少可恢复记录；仅凭 checkpoint 缺失不能断言请求从未执行。`sync` 也不能推导为 macOS 断电零损失或“外部效果与 checkpoint 原子提交”。这不是本次已运行的崩溃测试。

## 崩溃、取消与副作用不能混为一种恢复

| 情况 | 已有机制 | 仍需宿主/后续验证的边界 |
| --- | --- | --- |
| 一步中的节点失败 | **官方保证**：持久化的成功 task writes 可在恢复时复用。[Checkpointers][checkpointers] | **推论**：尚未保存成功结果的 task 可能重做；不能把全部“已开始”工具标为未执行。 |
| interrupt 等待用户 | **官方保证**：保存中断状态，resume 重进节点；中断之前的代码再运行。[Interrupts][interrupts] | **推论**：批准对象、参数、文件版本若在重跑时改变，旧批准是否仍有效要由产品定义。把副作用移到批准后仍需处理“生效后、保存前”失败。 |
| 主动 drain | **官方保证**：`RunControl.requestDrain()` 在当前 superstep 完成后停止并保留可恢复点；不抢占在途节点或重试循环。[Graceful shutdown][drain] | **推论**：挂住的工具不一定及时让出；它不等于立即取消，UI 状态应区分。 |
| AbortSignal / timeout | **源码观察**：runner 组合取消信号并与在途 Promise 竞争；timeout 关闭 attempt 的图写入通道、清空 buffered writes、发 abort。[runner.ts][runner-source] [timeout.ts][timeout-source] | **推论**：不观察信号的外部子进程、SDK 或阻塞代码可能继续完成。JS timer 也不能抢占阻塞事件循环的同步工作；外部效果不会被图写入清理回滚。 |
| 进程被强杀或机器掉电 | **源码观察**：可恢复内容取决于 saver 已保存的 checkpoint/writes；没有 JS 调用栈或外部进程快照。[SQLite 实现][sqlite-source] | **待实测**：SQLite/WAL 的落盘、数据库损坏/磁盘满、子进程存活、效果已生效但回执丢失。必须保留“结果未知”的可能性。 |
| 用户选旧 checkpoint replay/fork | **官方保证**：后续节点重新执行，原历史保留。[Time travel][time-travel] | **推论**：不会把工作区文件、Git HEAD、远程 API 状态恢复到旧点；重放也可能产生新效果。 |

**工作流 Checkpoint 与代码 Checkpoint**：前者回答“图看到什么状态、下一步做什么”；代码/Git checkpoint 回答“工作区内容、索引、提交指针是什么”。图里记录 commit SHA、文件摘要或命令回执只会保存这些数据，不会执行 checkout、撤销文件修改或恢复 shell 进程。工具结果复用也只表示返回既存结果，不证明外部世界仍与结果一致。此处是依据 [checkpoint 存储结构][sqlite-source]、[task replay 规则][functional] 与 [历史 replay][time-travel] 的**推论**。

## 本地、SQLite 与 memory

- **官方保证**：LangGraph 是可独立使用的低层编排库；官方 hello-world 用普通函数即可执行，不要求模型或 LangSmith。LangSmith tracing 是额外配置，需启用 tracing 并提供服务配置；Agent Server 的自动持久化是另一部署层的能力。[Overview][overview] [Tracing][tracing]
- **源码观察**：SQLite 1.1.0 用 `better-sqlite3 ^12.10.0`，`SqliteSaver.fromConnString()` 接受本地路径或 `:memory:`，初始化 WAL，并用事务写入一批 task writes。`put` 与 `putWrites` 是分开的方法；没有把宿主任意文件/命令/业务表写入同一事务的接口承诺。[SQLite 包定义][sqlite-package] [SQLite 实现][sqlite-source]
- **官方保证**：checkpointer 是 thread 内的执行状态；Store 是跨 thread 的应用 key-value memory。`MemorySaver` 和 `InMemoryStore` 进程重启后不能保留内容。**源码观察**：所核查的 SQLite 包导出 `SqliteSaver`，没有提供跨 thread `SQLiteStore`；不能把“支持 SQLite checkpoint”写成“产品 memory 已完整解决”。[Persistence][persistence] [Stores][stores] [SQLite 实现][sqlite-source]
- **推论**：本机函数图 + 文件型 SQLite 不依赖 LangSmith 云；若节点访问远程模型/工具，整个应用仍不是离线。对 Tauri 2/Rust/React/TS，JS runtime、原生 SQLite driver 的承载位置、IPC、macOS 打包/签名、数据库生命周期仍需单独决定和验证。core 有 browser export，并不意味着这个 SQLite driver 可直接放进 WebView。[core package][core-package] [SQLite package][sqlite-package]

## 并行子图、多 Agent 与消息

- **官方保证**：子图可共享 state keys，或由包装节点映射独立输入/输出，因此每个 Agent 可以有独立消息历史。默认 per-invocation 子图继承父 checkpointer，并以不同 namespace 隔离调用；`checkpointer: true` 保留同一 thread 的子图历史，`false` 关闭 checkpoint。JS 示例使用小写布尔值，页面表格中的 Python `None/True/False` 不是 TS 语法。[Subgraphs][subgraphs]
- **官方限制**：同一个 per-thread 子图的并行工具调用会竞争相同 checkpoint namespace，文档要求禁止或协调这类并发。不同子图要有稳定身份；通过函数调用子图时，调用顺序变化可能改变状态归属。[Subgraph persistence][subgraph-persistence]
- **官方保证**：`Send` 提供动态分发，`Command` 可同时更新状态和路由，`Command.PARENT` 支持返回父图，shared state 更新要匹配 reducer。[Send / Command][send-command] 多 Agent 文档描述 subagents、handoffs、router 与 custom workflow 等模式。[Multi-agent][multi-agent]
- **推论**：这里的“消息传递”首先是图状态/控制流或模型消息。它本身不承诺持久任意邮箱、跨进程消息队列、文件编辑互斥或进程级隔离。用其封装 Pi/Codex 时，外部 session ID、取消语义、工具所有权和并发修改工作区的冲突仍要有明确边界；本研究不据此选定谁编排谁。

## 流式事件与完整 trace

- **官方保证**：`stream` 支持 state values/updates、模型消息、custom、tools、tasks/checkpoints/debug 等输出。非 LangChain 模型可用 custom writer。当前建议的 in-process `streamEvents(..., { version: "v3" })` 提供消息、状态、子图、最终输出等并行 projection。[Streaming][streaming] [Event streaming][event-streaming]
- **官方保证**：v3 raw protocol event 含运行内递增 `seq`、namespace、timestamp、可选 node 与 payload；timestamp 不应用来代替顺序号。该接口与 Agent Server 的网络 streaming API 分开。[Protocol events][protocol-events]
- **推论**：这些是构建 UI 和执行 trace 的输入，不是“每请求完整、持久、可重连、无丢失”的成品保证。状态 checkpoint 不一定包含每个 token、每次 retry、原始 HTTP 请求/响应、stderr、文件变更或工具中的隐藏操作；未接入 callback/custom 事件的外部 Provider 也不会凭空被完整观测。LangSmith 可辅助 tracing，但服务是否使用与本地 trace 是否完整是两项决定。[Streaming][streaming] [Tracing][tracing]
- **待实测**：产品需要先定义“一次请求”是用户 run、模型 attempt 还是工具 attempt，以及在途/取消/错误的终态；再验证原始与归一化输入、有效模型参数、工具参数/结果、token/usage（服务端提供时）、父子关联、重试、时间、文件/命令证据是否完整落入本地 trace。还要覆盖流中断、UI 重连、慢消费者、磁盘满和隐私处理；当前研究没有验证这些。

## 后续决策需要保留的问题

1. **Provider 能力声明**：对 Pi、Codex、LangGraph，分别声明可用的 stream、pause/resume、cancel、恢复粒度和 session/thread 标识，避免一个统一布尔值掩盖不同语义。是外部进程恢复、图状态 replay，还是仅会话续聊，必须分开。
2. **副作用确认协议**：谁记录工具 operation ID、意图、开始、回执和文件版本？外部命令完成但 checkpoint/trace 未保存时，是安全重试、核对效果还是交由用户处理？需要显式未知状态；本研究不预选具体事务/outbox 实现。
3. **持久化边界**：产品 memory、LangGraph checkpoint、完整 trace 与 Git/workspace checkpoint 是否分开存、如何关联、迁移与保留，不能因都使用 SQLite 就视为一个事务。
4. **本机运行责任**：选择 JS/原生驱动的宿主与 macOS 生命周期策略后，再验证 SIGTERM drain、强杀、休眠唤醒、SQLite 锁/损坏、外部子进程取消。
5. **锁版本的最小验证**：固定 core/saver/runtime 版本，以无模型的计数或文件副作用夹具验证 `sync` 屏障、首写前强杀、工具生效后回执前强杀、同一步部分失败、interrupt 前后副作用、abort 不合作工具、并行子图 namespace、历史 replay 与工作区不回滚。只读结论不替代这些实测。

以上是后续规格需要回答的问题与验收候选，并非本票作出的架构决定。

## 本次完成与 context pointer

已读取票「LangGraph.js 的编排、持久化与恢复能保证什么？」及项目约定，核查官方 JS 文档、官方仓库发行 tag/main 和 npm 发行产物。未安装依赖、未运行模型或源码测试、未读取凭证、未实现产品代码、未修改 GitHub、未提交或推送。研究期间下载的临时源码在交付前移除，仅保留本文件。

- Branch：`research/langgraph-runtime`
- Base：`222988821f528e16f0f45597c21d7acd217f7c12`
- File：`docs/research/langgraph-runtime.md`
- 状态：**uncommitted，本地研究产物**；GitHub branch URL 不能读取该未提交文件。

[npm-core]: https://registry.npmjs.org/@langchain/langgraph/1.5.3
[npm-checkpoint]: https://registry.npmjs.org/@langchain/langgraph-checkpoint/1.2.1
[npm-sqlite]: https://registry.npmjs.org/@langchain/langgraph-checkpoint-sqlite/1.1.0
[npm-tarball]: https://registry.npmjs.org/@langchain/langgraph/-/langgraph-1.5.3.tgz
[core-package]: https://github.com/langchain-ai/langgraphjs/blob/b09eb0662358457955131fe0bfec1d7c11e7d7c5/libs/langgraph-core/package.json
[sqlite-package]: https://github.com/langchain-ai/langgraphjs/blob/4510774dd362264f44efd34b29b4f5648eeb4c4c/libs/checkpoint-sqlite/package.json
[main]: https://github.com/langchain-ai/langgraphjs/commit/b2186a9e502931cc1606561c290d0c0f43acb853
[graph]: https://docs.langchain.com/oss/javascript/langgraph/graph-api
[checkpointers]: https://docs.langchain.com/oss/javascript/langgraph/checkpointers
[interrupts]: https://docs.langchain.com/oss/javascript/langgraph/interrupts
[functional]: https://docs.langchain.com/oss/javascript/langgraph/functional-api
[time-travel]: https://docs.langchain.com/oss/javascript/langgraph/use-time-travel
[fault]: https://docs.langchain.com/oss/javascript/langgraph/fault-tolerance
[migrations]: https://docs.langchain.com/oss/javascript/langgraph/graph-api#graph-migrations
[durability-doc]: https://docs.langchain.com/oss/javascript/langgraph/checkpointers#durability-modes
[loop-sync]: https://github.com/langchain-ai/langgraphjs/blob/b09eb0662358457955131fe0bfec1d7c11e7d7c5/libs/langgraph-core/src/pregel/loop.ts#L1283-L1289
[loop-barrier]: https://github.com/langchain-ai/langgraphjs/blob/b09eb0662358457955131fe0bfec1d7c11e7d7c5/libs/langgraph-core/src/pregel/loop.ts#L552-L605
[loop-checkpoint]: https://github.com/langchain-ai/langgraphjs/blob/b09eb0662358457955131fe0bfec1d7c11e7d7c5/libs/langgraph-core/src/pregel/loop.ts#L2064
[loop-writes]: https://github.com/langchain-ai/langgraphjs/blob/b09eb0662358457955131fe0bfec1d7c11e7d7c5/libs/langgraph-core/src/pregel/loop.ts#L978
[pregel-source]: https://github.com/langchain-ai/langgraphjs/blob/b09eb0662358457955131fe0bfec1d7c11e7d7c5/libs/langgraph-core/src/pregel/index.ts
[retry-source]: https://github.com/langchain-ai/langgraphjs/blob/b09eb0662358457955131fe0bfec1d7c11e7d7c5/libs/langgraph-core/src/pregel/retry.ts
[runner-source]: https://github.com/langchain-ai/langgraphjs/blob/b09eb0662358457955131fe0bfec1d7c11e7d7c5/libs/langgraph-core/src/pregel/runner.ts#L310
[timeout-source]: https://github.com/langchain-ai/langgraphjs/blob/b09eb0662358457955131fe0bfec1d7c11e7d7c5/libs/langgraph-core/src/pregel/timeout.ts
[sqlite-source]: https://github.com/langchain-ai/langgraphjs/blob/4510774dd362264f44efd34b29b4f5648eeb4c4c/libs/checkpoint-sqlite/src/index.ts
[drain]: https://docs.langchain.com/oss/javascript/langgraph/fault-tolerance#graceful-shutdown
[persistence]: https://docs.langchain.com/oss/javascript/langgraph/persistence
[stores]: https://docs.langchain.com/oss/javascript/langgraph/stores
[overview]: https://docs.langchain.com/oss/javascript/langgraph/overview
[tracing]: https://docs.langchain.com/langsmith/trace-with-langgraph
[subgraphs]: https://docs.langchain.com/oss/javascript/langgraph/use-subgraphs
[subgraph-persistence]: https://docs.langchain.com/oss/javascript/langgraph/use-subgraphs#subgraph-persistence
[send-command]: https://docs.langchain.com/oss/javascript/langgraph/graph-api#send
[multi-agent]: https://docs.langchain.com/oss/javascript/langchain/multi-agent
[streaming]: https://docs.langchain.com/oss/javascript/langgraph/streaming
[event-streaming]: https://docs.langchain.com/oss/javascript/langgraph/event-streaming
[protocol-events]: https://docs.langchain.com/oss/javascript/langgraph/event-streaming#stream-all-protocol-events
