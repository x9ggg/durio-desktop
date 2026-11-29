# P0 骨架：Tauri＋Pi SDK＋模型中继、宿主命令与可查 Trace

ID: 42
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: none
Parent: 01
Stage: P0
GitHub: none
GitHub last known: not-created
Sync: pending
Updated: 2026-11-01

地图：[产品与架构规格决策地图](../map.md)。本票是实现规格，使用实现票分诊状态；不采用 Wayfinder 决策票的 open／claimed／resolved 状态。同步动作见 [SYNC](../SYNC.md)。

## Question

依据实现交接与 P0 阶段清单，把「在 durio 发一句话，Pi 跑一条命令，点开看到该次请求原文」落实为可执行的骨架实现规格；复用原型 33 的假上游作为测试接缝。

## Answer

以下规格综合已确认决议与本次要求，不新增产品选型。`ready-for-agent` 表示可以开始实施，不表示代码已实现、Pi SDK 中继路径已验证或 P0 已通过。

## Problem Statement

仓库目前有产品决议、验收清单和独立原型，尚无贯通桌面主窗口、Rust 宿主、TypeScript Gateway 与 Pi SDK 的产品运行链。用户无法在 durio 内完成一次真实的 Agent 命令执行，也无法点开核对该执行实际发出的模型请求、响应流和用量。继续实现完整工作台前，需要先验证这条核心链能够运行且可观测。

## Solution

交付可在本机以 `tauri dev` 或开发构建启动的 P0 骨架：主窗口接收一句输入，宿主建立 Run，Gateway 内的 Pi SDK 经本机模型中继向 OpenDesign Responses 发起真实请求；Pi 请求的一条 shell 命令由宿主执行链执行，结果回传给 Pi 并显示；用户能从此次运行打开已落库的脱敏请求原文、响应事件和 usage。

保留原阶段清单的五个门槛。测试假上游用于确定性开发和故障验证；真实 OpenDesign 调用及桌面操作仍按阶段清单手动确认。

## User Stories

1. 作为 durio 使用者，我希望启动桌面应用后提交一句任务输入并看到 Pi 的回复，以便确认桌面与 Agent 执行链已接通。
2. 作为 durio 使用者，我希望 Pi 发起的 shell 命令在明确的 Workspace 中由宿主执行，输出回传给 Pi 并显示，以便确认 Agent 能根据实际执行结果继续回复。
3. 作为 durio 使用者，我希望点开本次运行的每次模型调用，查看脱敏请求原文、响应流与真实返回的 usage，以便核对模型实际收到和返回了什么。

## Implementation Decisions

- **阶段边界。** 按票 40 的 P0 收口实施，仅覆盖桌面壳、Pi SDK 控制侧、模型中继、Trace 与一条 shell 工具通路。P0 明确不带 Seatbelt 和签名，不能将此阶段运行结果宣称为受控执行环境已验收；P1 的安全与部署契约保持原归属。
- **工程与模块。** 沿用 Tauri 2、Rust/Tokio、React/TypeScript、Tailwind 与 shadcn/ui。采用票 21 已定的 Rust workspace／pnpm workspace 和模块职责：桌面 UI、Rust 宿主、TS Gateway、执行监督器、平台接口及协议类型；Rust 协议类型生成 TS 类型。核心库与中继先作为宿主内部模块，无第二个消费者不另抽库。仅落地 P0 使用的平台接缝，不为后续能力建立空实现；Monaco 编辑工作台与完整终端 UI 不作为本票前置。代码实现遵守交接指定的 `ub-mode`。
- **启动与控制通道。** 每应用实例由宿主拉起一个长驻 Gateway，并完成版本与当前能力握手。复用票 21 的 Unix socket、一次性 token 和 NDJSON 控制协议；子进程 stdio 用于日志，不另建一套控制协议。开发模式沿用宿主启动路径、Vite UI 与源码 Gateway，使用已钉住的 Node；本票不建设签名流水线。握手未成功时不显示可运行或派发 Run，并显示实际失败原因。
- **最小领域链。** 宿主是身份、执行记录和应用数据的唯一事实权威；建立本次运行所需的 Project／Workspace／Session／Task／Turn／Run／AgentInstance 关联和固定的 Pi SDK Provider Binding。一个已接受的输入启动一个 Run；Run、ModelRequest、Attempt、ToolCall 分别记录身份。工具结果引起下一次模型调用时新建 ModelRequest，不把整次 Run 合并成一条请求。只实现 P0 所需启动、输出、工具请求／结果和 Trace 查询语义，不扩展为完整任务管理 UI。若返回 Accepted，仍以宿主核心库事务提交为边界，不降格为收包确认。
- **Pi SDK adapter。** Pi 的 Agent Loop 在 Gateway 内运行；复用已验证的 BashOperations 委派接缝，让宿主执行链成为 shell ToolCall 的唯一执行者。P0 只暴露闭环所需的 shell 工具，不启用未接入宿主执行的默认文件工具或扩展；使用 durio 控制的 Provider 配置，避免隐式加载用户既有 Pi 扩展。固定 SDK／adapter 版本并记录实际运行版本，不把原型版本证据自动延伸到其他版本。
- **宿主工具执行。** Pi 请求经 Gateway 交给宿主，再由每 Run 的执行监督器执行并回传。保留指定 Workspace、ToolCall 来源、命令、输出、退出结果及交给模型的工具结果关联；Gateway 不自行执行同一条命令，工具观察事件不触发二次执行。复用原型确认的 sessionManager 上下文与 `exposeSessionEnvironment: false` 接线；执行进程的环境由宿主执行链构造，不能让 Pi 传入的 Gateway 环境覆盖它或带入真实凭证／中继 token。P0 不添加 Seatbelt profile、权限审批、PTY 终端或后台作业功能。
- **单一模型路径。** 实际模型服务为 OpenDesign，协议为 OpenAI Responses；模型服务与 Agent Provider 分开记录。宿主内 Tokio 中继提供每 Run 的本机端点与 token，Pi SDK 将 base URL 指向它；宿主解析用户指定的凭证引用并在转发时注入真实凭证。真实凭证不交给 UI、Gateway 或工具进程，不落入普通配置、日志或 Trace。P0 可沿用票 15 的指定环境变量引用，不把完整模型设置界面或 Keychain 稳定授权验收前置。只实现本闭环的显式服务／模型配置，不附带模型发现、路由或 fallback；缺少配置／凭证时明确报告，不暗换模型服务。
- **中继可行性与已定备选。** 首先用真实 Pi SDK 与假上游验证 base URL 改写，再完成真实服务路径。原型 33 的通用中继实验不能代替这项证据。若所用 Pi SDK 确实不能改写 base URL，按交接已定备选采用 provider stream hooks 采集，并在票 11 补充版本、调用入口、采集层级及请求／响应／usage 覆盖清单；保留失败依据，不仅凭 hook 存在就声称采集完整。备选仍须满足真实凭证只由宿主处理与本票 Trace 要求；阶段清单模型中继行的实际结果与差异如实登记，不能自动把未跑通的 base URL 路径记为通过。
- **持久化与 Trace。** 沿用宿主独占的 rusqlite 核心库（WAL＋FULL）与内容寻址 Blob 库。核心库保存最小来源关系、执行与请求元数据、usage、结果及 Blob 引用；原始请求、响应过程和完整工具结果按既定类型进入 Blob 库，先保存 Blob 再写引用。UI／Gateway 通过宿主 API 读写，不能直连数据库。脱敏在持久化和日志之前进行；保留实际发送的应用协议 payload、响应事件顺序与时间、错误和结束状态，不能用会话气泡或重建 Prompt 冒充原文。服务商 usage 原值与来源保留，缺失显示未返回，不能填成 0；累计／最终 usage 不因多个事件重复计数。
- **最小可查界面与失败表达。** 主窗口具备输入、运行状态、Pi 输出、命令结果与本 Run 的请求入口；请求详情从宿主持久记录读取，展示脱敏请求、原始应用协议响应事件、usage 和完整性状态。开发模式有明确标识。Gateway 不可用、模型错误、工具非零退出、响应中断或 Trace 保存失败，须显示真实阶段与结果；保留已采集内容，不能补造成功 final。无法继续可靠记录 Trace 时停止新的依赖动作。Run 结束不自动等于 Task Verification 通过。

## Testing Decisions

**复用范围与覆盖缺口。** 当前没有产品级 workspace 或端到端测试套件；已有的是独立原型。复用原型 33 的 `startFakeModel({ upstreamKey })` 及其端口、请求观察、关闭接口：它已有 Responses JSON／SSE、合成凭证校验和固定 usage；目前只回复文本，没有模型工具调用往返，也不保存可供完整比较的请求正文。将其作为测试夹具的起点，补充脚本化工具调用／工具结果校验、请求捕获与故障注入，保留原型历史证据。原型 Pi BashOperations 接线可复用，执行卷、Seatbelt、受控出口及 Codex 实验不随夹具迁入 P0。

新增验证围绕独立失效方式组织，可在同一行为测试中覆盖多个条件：

| 验证接缝                                | 可观察行为与必要证据                                                                                                                                                                                                                         |
| --------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 真实 Pi SDK＋Gateway＋Rust 宿主＋假上游 | 一次输入建立一个 Run；首个响应提出 shell ToolCall；宿主执行链只执行一次；后续请求包含正确关联的工具结果，Pi 据此产生最终回复。同时核对模型请求确实经过中继、上游收到合成凭证、工具环境没有凭证或中继 token。不能用模拟 Pi 的事件替代这条链。 |
| 中继认证与请求／响应记录                | 错误 Run token 被拒且不发送到上游；正常请求在预定认证注入／脱敏之外保留实际 payload。保存的响应事件可按原顺序回读，最终 usage 与夹具值一致且不重复累计；已知合成秘密不出现在日志、数据库、Blob 或 UI 返回数据中。                            |
| 错误与不完整响应                        | 通过假上游分别触发模型 HTTP 错误、流中断和未返回 usage；错误体与已收到事件仍可查，状态不冒充成功，缺失不归零。shell 非零退出保留实际输出与退出结果，并作为工具结果回传，不能当作命令成功。                                                   |
| 启动和记录失败                          | Gateway 无法握手时不派发执行；对宿主持久化接口注入写失败时，界面显示记录失败／缺口，并停止后续依赖动作。这里只验证当前失败的处理，不引入强杀恢复、断电或磁盘损坏实验。                                                                       |
| 持久化查询与 UI                         | 运行结束后通过宿主查询并打开所保存的请求详情，核对与测试上游的对应关系；不是只从 UI 内存展示副本。请求／响应大对象按 Blob 引用读取。                                                                                                         |

**阶段验收仍按 P0 清单的五行手动确认：**

| P0 门槛       | 本票交付时的确认方式                                                                                                                                            |
| ------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Tauri 壳      | 启动 `tauri dev` 或开发构建，主窗口显示，确认 Gateway 由宿主拉起且完成握手。                                                                                    |
| Pi SDK 控制侧 | 在窗口发送一句明确要求执行无破坏性 shell 命令的输入，确认 Pi SDK 在 Gateway 进程内驱动一个 Run。                                                                |
| 模型中继      | 使用用户配置的实际服务／模型与有效凭证，真实调用 OpenDesign Responses，核对 Pi SDK 到本机中继再到上游的路径。假上游不替代本行；备选采集路径按前述规则记录差异。 |
| Trace         | 从本次 Run 点开实际请求，看到已落库的脱敏请求体、响应流与服务商 usage；工具往返产生多次模型调用时逐次关联并可查。                                               |
| 宿主工具执行  | 看见宿主执行的命令及实际输出，确认结果回传给 Pi 并在界面显示。                                                                                                  |

退出条件沿用原文：「你在 durio 里发一句话，Pi 跑了一条命令，你点开能看到那次请求的原文。」“真实调用一次”是完成一次真实运行验证，不限制含工具往返的 Run 只能发送一次 HTTP 请求，也不要求多轮真实模型重复验证。五行结果记录在阶段清单末尾，附构建、实际 SDK／模型配置、Run／请求关联与可核查证据；任何门槛未通过都不能标记 P0 通过。

工程验证执行骨架落地后的格式、TypeScript 类型、Rust 编译检查、相关行为测试及 Tauri 开发启动检查；具体入口随 workspace 脚本交付，当前仓库没有可沿用的产品检查命令。不重跑无关原型，不新增性能门槛、测试数量配额或验收证据层级。真实模型未配置或未实际运行时，将该项记为未验证并交代所需条件；本次规格整理不发起真实调用。

## Out of Scope

- P1 的权限审批、文件保护、Seatbelt 隔离与自检、代码检查点、改动审阅 UI、持久化耐久与崩溃恢复、签名／Keychain 稳定授权验收。
- 完整编辑器、文件树、Git 操作面、终端会话、后台作业、暂停／恢复／重连／重建，以及完整 Gateway 幂等重放场景。P0 沿用领域与协议边界，不交付全部后续界面或验收套件。
- Codex adapter、Pi RPC、LangGraph、多 Agent、Skills／MCP／命令工具扩展、项目记忆、Verification 产品流程与 Evals。
- 多协议／多模型路由、模型目录、费用统计产品、Trace 导出／清理／彻底清除；不以本票替代这些责任票。
- 签名流水线、发布／更新、Windows／Linux、任何数值预算，以及已移出初版的 Codebase Intelligence、本地模型、执行卷、受控出口、别名检测与 E′。

## Further Notes

规格依据与实现入口：

- [实现起点](../../../docs/handoff/implementation-start.md)、[P0 五行清单](../../../docs/acceptance/stages/p0.md)、[验收记录规则](../../../docs/acceptance/README.md)、[票 40：范围收口](40-scope-and-acceptance-consolidation.md#answer)。
- [票 03：身份与归属](03-domain-identities.md#answer)、[票 07：Gateway 契约](07-agent-gateway.md#answer)、[票 11：Trace 与用量](11-trace-and-usage.md#answer)、[票 15：模型服务与凭证来源](15-model-services.md#answer)。
- [票 19：存储](19-storage.md#answer)、[票 21：仓库、进程与开发拓扑](21-macos-deployment.md#answer)、[票 25：中继与 Pi 接缝事实](25-isolation-route.md#answer)。
- [ADR 0001：宿主核心库与 Blob 库](../../../docs/adr/0001-single-core-store-and-blob-store.md)、[ADR 0002：初版执行边界](../../../docs/adr/0002-native-seatbelt-boundary-over-vm.md)、[ADR 0003：平台与开发构建](../../../docs/adr/0003-apple-silicon-only-bundled-runtime-developer-id.md)。P0 对隔离和签名的阶段例外以票 40 及 P0 清单为准。
- 用户指定测试起点：[原型 33 假上游](../prototypes/33-execution-volume-boundary/lib/fake-model.mjs)；可复用接线：[原型 33 Provider 实验](../prototypes/33-execution-volume-boundary/provider-gate.mjs)。这些资产证明各自受控实验的行为，不证明产品闭环已成立。

本票无未解决决策前置，票 41 的 P2 Git 讨论不阻塞 P0。实现期先用假上游验证 Pi SDK 中继接缝，再接通工具往返与持久化查询，最后按五行清单完成桌面真实路径确认。源文档的详细契约继续由原责任票维护，本票仅落实 P0 子集。

## Comments

- 2026-11-01：用户调用 `to-spec` 整理 P0 骨架，指定实现交接、P0 清单与原型 33 假上游。已发布本地规格，标记 `ready-for-agent`；未实现产品、未运行产品测试或真实模型，未提交／推送／写入 GitHub。
