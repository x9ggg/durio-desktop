# Skills、MCP 与自定义工具的扩展契约和信任边界是什么？

ID: 16
Type: grilling
Status: resolved
Assignee: none
Blocked by: 11
Parent: 01
GitHub: https://github.com/nineofoursyrup/durio-desktop/issues/16
GitHub last known: open
Sync: pending
Updated: 2026-10-31

地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)。导入依据与状态含义见 [来源说明](../IMPORT.md)；同步动作见 [同步清单](../SYNC.md)。

前置：[完整请求可查与准确 Token／成本归属的契约是什么？](11-trace-and-usage.md)。

## Question

项目级／全局 Skills 的发现、安装卸载、版本、优先级、按需触发、自定义与权限如何定义？MCP Client／Server 的配置、传输、发现、连接状态、调用／取消／结果与错误怎样映射到统一 Tool 契约？自定义 Tool 的注册／Schema／执行器归属是什么？

需要明确扩展运行位置、schema 校验、项目指令信任、远端信息外发、安装来源、运行时批准、升级／撤销／连接断开、日志与 trace。不同 Agent Provider 已有的工具／Skills／MCP 能力如何复用而不重复执行或绕过宿主策略？

Browser、Computer Use、Visual Coding、GitHub/CI/CD 等只在本地图确定未来可插拔所需边界；不默认扩展具备平台核心权限，也不把这些可选模块本身列入初版 Core 验收。

相关上下文：

- 地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)
- [可切换 Agent Provider、统一 Gateway 与事件协议如何划界？](07-agent-gateway.md)
- [权限、隔离和敏感信息保护的可执行边界如何定义？](08-security-boundaries.md)
- [完整请求可查与准确 Token／成本归属的契约是什么？](11-trace-and-usage.md)

### 执行生命周期决议输入（本地补充，待同步）

[会话、任务与终端进程的暂停、终止和崩溃恢复意味着什么？](10-execution-lifecycle.md#answer) 已确定：扩展工具需声明取消／超时／等待输入和后台执行的实际范围。请求受理、连接断开与远端效果停止分开；旧审批／旧输入不可作用新实例，无法落实必需控制语义的路径不准入。

### Trace 与用量决议输入（本地补充，待同步）

[完整请求可查与准确 Token／成本归属的契约是什么？](11-trace-and-usage.md#answer) 已确定：工具／扩展中的受管模型调用不可绕过完整采集；普通项目脚本与外部服务未公开的内部处理须明确边界，不能假称全量。Agent／扩展只通过显式授权的只读接口访问确定 Trace 范围；同项目／父子关系不自动授权，索引、附件和导出同样受限且脱敏。工具完整结果、模型可见变换与截断／采集缺口分开。

### Evals 决议输入（本地补充，待同步）

[Evals 评估什么、怎样重现，并如何裁定有效结果？](13-evals.md#answer) 已确定：工具／MCP／评分入口不能绕过评测副本与受保护材料的边界，候选输出不获得评分控制权。公开任务材料与隐藏检查／参考答案分开；涉及可写业务资源默认评测专用，真实业务资源须有相应用途／动作授权，断开或本地 reset 不等于撤回外部效果。

### 多 Agent 决议输入（本地补充，待同步）

[多 Agent 的委派、隔离、结果整合与最终验收怎样成立？](14-multi-agent.md#answer) 已确定：角色工具偏好不授予权限；自动／再委派逐次前置登记并校验有效可委派授权。父子及兄弟定向消息保留来源、对象、送达／采用事实，不直接改写对方目标、授权或宿主状态；暂停／停止／撤权优先于普通消息，引用不自动授予更多数据读取权。

### 模型服务决议输入（本地补充，待同步）

[模型服务配置、路由和能力差异如何对用户保持一致？](15-model-services.md#answer) 已确定：模型凭证按服务、账号、接收目标和用途最小传递，普通项目脚本不默认继承模型凭证或宿主敏感环境；扩展按自身信任与访问契约使用明确授权的秘密。端点、账号或用途实质变化须重新准入，路由／fallback 不自动扩大接收方与权限。原生认证只采用公开且允许集成的流程；已知凭证在扩展日志、诊断、Trace 和导出中同样受保护，不因配置轮换／删除开放旁路。

## Answer

2026-10-31，经两轮 HITL 讨论，用户先确认“Q1–Q12 全部同意，按推荐方案继续”，再确认第二轮 Q13–Q18“全部同意，按推荐方案继续”。本文记录完整的扩展分类、执行位置、准入、审批、秘密、协议范围、生命周期、技能、安装、Provider 复用、可插拔边界、准入记录、配置与命名、命令工具、目录版本、连接归属与 Trace 契约；详细决议只维护在本票，地图与下游票引用本文。

参考研究：[扩展契约参考：Skills、MCP 与自定义工具的第一方事实](/Users/nineofour/Durio-desktop/docs/research/extensions-reference.md)（主工作树，未提交／未推送）。研究事实不替代本票决议，也不构成 adapter 准入证据。

### 扩展分类与统一工具目录（Q1）

- 扩展分三类：**技能（Skill）**＝指令与资源文件，自身不执行；**MCP 服务（MCP Server）**＝外部进程或远端服务；**命令工具（Command Tool）**＝以 JSON Schema 与命令模板声明的工具。
- 模型能调用的每个工具，不论来自宿主内置、Provider 原生、MCP 还是命令工具，都是宿主维护的**工具目录（Tool Catalog）**中的一条**工具定义（Tool Definition）**：来源与作用域、版本／内容哈希、输入输出 schema、唯一执行责任方、取消／超时／等待输入／后台语义声明、准入与启用状态。
- 初版“自定义工具”只有命令工具与 MCP 两种形态，不提供加载进宿主、Gateway 或 Provider 进程的代码扩展；需要代码的扩展写成 MCP 服务。

### 执行位置与责任（Q2）

- 扩展代码不进入 Rust 宿主、TS Gateway 或 Provider 进程。
- MCP 客户端协议层由 TS Gateway 实现；stdio 服务进程由 Rust 宿主按该服务的 Execution Grant 启动与监督，并纳入[隔离路线选择](25-isolation-route.md)；审批结果与目录事实归 Rust 宿主（沿用 [Gateway 决议](07-agent-gateway.md#answer)的责任表）。
- 项目配置声明的服务器默认运行在与项目脚本相同的受控执行边界；全局服务器也必须声明资源范围（工作目录、网络目的地、额外路径）。远端服务器等于对已准入 origin 的网络出口。命令工具经 Host Tool Execution、以调用它的 Run 的 Execution Grant 执行。

### 准入与作用域（Q3）

- 技能只发现、不准入：载入技能不授予任何权限；frontmatter 中 `allowed-tools` 一类自授权字段一律不作为授权依据，最多作为提示显示。
- MCP 服务与命令工具必须由用户逐项显式**扩展准入（Extension Admission）**；准入绑定身份（名称、command／args／env 引用或 url 的哈希、作用域）。项目配置发生身份变更即回到待准入；全局项在配置时准入。
- 未准入项对模型不可见，UI 不得显示为可用；后台作业、评测、子 Agent 等非交互入口不得绕过准入。参考产品在非交互会话直接加载项目服务器的做法不沿用。

### 调用审批默认（Q4）

- 已准入的 MCP 工具与命令工具在受控自动开发下，默认“每个工具在每个 Workspace 首次调用时询问，可保存为 Workspace Permission Rule（按工具或按服务器）”；全局规则需用户显式选择。
- 服务器注解（readOnlyHint、destructiveHint 等）与自报描述只能显示，不能自动放宽审批。服务器或用户可把某工具标为“每次都问”；兼容同类元数据时只收紧不放宽。

### 秘密、环境与凭证（Q5）

- MCP 服务器不继承宿主环境。配置中的 `${VAR}` 只能解析为用户为该服务器显式绑定的凭证库条目或非秘密变量；durio 自身模型凭证与宿主敏感环境永不展开给项目或插件声明的服务器。
- 远端 OAuth 令牌由宿主凭证库持有并按 origin 绑定；移除服务器时删除本地令牌，并在授权服务器支持时尝试撤销。
- 初版不提供“任意命令生成请求头”的能力。沿用[模型服务决议](15-model-services.md#answer)的最小传递与[安全决议](08-security-boundaries.md#answer)的凭证保护规则。

### MCP 能力范围与协议版本（Q6）

- 初版必需 tools；prompts 作为用户显式调用的命令、resources 作为可读引用，有则支持，不列入初版验收必需。
- elicitation 支持 form 与 URL 两种模式，并按规范执行：标明是哪个服务器在询问并允许拒绝；URL 完整展示、经同意再以系统浏览器打开、不预取；form 模式不收秘密。
- sampling 与 roots 不支持（规范已弃用）；收到请求以明确的能力缺失错误拒绝，不静默。日志取 stderr 与旧版 logging 通知。tasks 扩展初版不接入。
- 同时支持 2026-07-28 与仍需 initialize 握手的旧版，按服务器逐个协商；协商结果记入连接状态与 Trace。

### 取消、超时、断连与重试（Q7）

- MCP 取消是尽力而为：取消请求受理后，远端效果一律记为“未知”，直到服务器答复或连接收束。
- stdio 服务器的硬停止＝按关闭 stdin → SIGTERM → SIGKILL 终止进程；该服务器全部在途调用按效果未知处理。
- 每次调用有墙钟超时与空闲超时，可按服务器覆盖，进度通知不延长最大超时；默认值由[产品质量票](23-quality-and-acceptance.md)确定。
- 断连或超时后不自动重发，即使注解为 idempotent／readOnly。进程意外退出可自动重启连接，但不重放调用。
- 连接状态分级：已配置未准入／启动中／已连接（含协商版本）／降级重连中／失败／已停用。

### 技能格式、发现与触发（Q8）

- 以 Agent Skills 规范的六个字段（name、description、license、compatibility、metadata、allowed-tools）为技能格式。
- 发现目录＝durio 全局技能目录＋项目 `.durio/skills/`；兼容读取项目级与用户级 `.agents/skills/`（跨工具约定，待核实后定）；不读取其他产品的私有目录。
- 同名不遮蔽：全局与项目同名技能同时可见，项目版带作用域限定名，模型看到的列表注明来源。
- 触发＝模型按 name＋description 渐进载入、用户 `/name` 显式调用；支持 `disable-model-invocation` 与 `user-invocable` 两个扩展字段。
- 不支持载入时执行 shell 的 `!` 注入；技能脚本只能通过正常工具调用、在当前 Run 的 Execution Grant 下运行。每次载入记录内容哈希与来源，供 Trace 使用。

### 安装、版本与更新（Q9）

- 项目级技能与服务器配置属于仓库，只发现与准入，不“安装”。
- 全局技能初版支持从本地目录与 git 仓库（固定 commit）安装，记录来源与版本；更新需显式触发并显示差异；无自动更新，无市场。
- 全局 MCP 服务器以用户配置（命令或 URL）登记；浮动版本允许，但目录标为“未固定”，durio 不声称能证明其代码未变。

### Provider 复用（Q10）

- 工具目录是唯一真源。每个 Agent Adapter 声明已准入工具如何到达 Provider：经 Gateway 注入为宿主工具，或在 adapter 证明能受控消费时原生读取 durio 生成的技能镜像。
- Provider 自带的 MCP 客户端与扩展加载默认关闭：durio 为 Provider 提供自己控制的配置目录，不读取用户的他家配置目录；只有该 adapter／版本／模式按 [Gateway 决议](07-agent-gateway.md#answer)的严格准入证明能落实审批、Trace 与控制语义后才可启用原生路径。
- 同一 Run 内一个工具不得同时以原生与 Gateway 两条路径注册。Provider 内置工具按 Provider-native Tool Execution 计入目录。

### 未来可插拔模块边界（Q11）

- Browser、Computer Use、Visual Coding、GitHub／CI/CD 只能作为扩展包经同一套目录、准入、授权路径接入；它们需要的 OS 权限（辅助功能、屏幕录制、浏览器 profile、CI 凭证）是独立的显式授权；不默认获得宿主权限，不列入初版 Core 验收。本票只定这条边界。

### 术语（Q12）

扩展、技能、MCP 服务、命令工具、工具定义、工具目录、扩展准入、扩展作用域已写入主工作树 `GLOSSARY.md`（未提交、未推送）。

### 准入记录与展示（Q13）

- 准入界面必须展示并记入[安全决议](08-security-boundaries.md#answer)的操作审计：扩展身份（名称、作用域、来源文件路径或配置位置）、完整启动命令与参数或远端 origin、传输类型、引用的环境变量名与请求绑定的凭证条目（不显示值）、声明的资源范围（工作目录访问、网络目的地、额外路径）、数据外发说明（工具参数与返回内容会送达该进程或 origin）、服务器自报的 serverInfo／instructions／工具名称与描述（标注为不可信文本，不作安全依据）。
- 准入记录含决定人、时间、身份哈希与当时的工具清单快照。
- 触发重新准入的变更：命令、参数、URL、环境变量名、传输、作用域变化，或来源文件被替换。工具列表变化（list_changed）只记录版本，不触发重新准入。

### 配置来源与模型可见命名（Q14）

- 项目配置位于 `.durio/mcp.json`（MCP 服务）与 `.durio/tools/`（命令工具）；全局配置位于 durio 自己的配置目录。MCP 条目采用通行的 `mcpServers` 形状（`type` 为 stdio 或 http；`command`／`args`／`env` 或 `url`／`headers`）。
- 兼容读取仓库根 `.mcp.json` 作为发现来源，仍需准入；与 `.durio/mcp.json` 同名时以后者为准并提示冲突。
- 不读取他家用户级配置（`~/.claude.json`、`~/.codex/config.toml`、`~/.pi/agent` 等）；需要时由用户显式导入为 durio 全局配置。
- 模型可见名：扩展工具统一加来源前缀（如 `mcp__<server>__<tool>`、`cmd__<tool>`），宿主内置与 Provider 原生工具保留原名；名称只允许字母、数字、下划线、连字符；超长或非法名称的工具逐个排除并记录原因，不整个服务器拒绝。

### 命令工具的声明与参数注入（Q15）

- 声明字段：name、description、inputSchema（JSON Schema 2020-12）、argv 模板（数组，占位符绑定 schema 属性）、可选 stdin 传参（JSON）、cwd 策略（默认当前 Workspace 根）、超时、输出上限。
- 参数只以独立 argv 元素或 stdin 传入，不做 shell 字符串拼接、不经 shell 解释；执行前按 schema 校验，默认拒绝未声明属性。
- 环境只含 durio 明确提供的变量与用户为该工具绑定的秘密。
- 在调用 Run 的 Execution Grant 下由 Host Tool Execution 执行；需要范围外资源时走正常的授权扩大流程。
- 取消＝对进程组发送终止信号，并按[生命周期决议](10-execution-lifecycle.md#answer)的进程语义收束；不支持后台模式，长时任务应写成 MCP 服务或走后台作业。
- stdout 与 stderr 分别完整记录；模型可见视图按上限截断并标注。

### 目录版本、运行中变更与初版暴露策略（Q16）

- 每个 Run 启动时固定其工具目录快照版本；每次 ModelRequest 实际发送的工具声明记入 Trace（沿用 [Trace 决议](11-trace-and-usage.md#answer)）。
- 已准入服务器的 list_changed 在下一次模型请求边界生效并记录版本变更；调用被移除的工具返回明确错误，不静默映射。
- 项目配置文件的新增或修改在下一个 Run 生效，且需按准入规则重新准入；技能内容变更在下一次载入生效并记录新哈希。
- Workspace Permission Rule 绑定“准入身份＋工具名”；描述或 schema 变化不自动失效但在目录中标注变更；准入身份变化则规则作废。
- 初版暴露策略：所有已启用工具的完整定义在每次模型请求上送；提供按服务器、按 Workspace 的启用开关与上下文成本显示；工具搜索与按需加载不列入初版。

### 连接生命周期归属与撤销传播（Q17）

- MCP 服务进程与连接是 Workspace 级、由宿主监督的受管资源，与 Background Job 同类：独立的监督与授权归属，生命周期不随单个 Run。默认在首次调用时懒启动，可配置空闲停止。
- 同一 Workspace 的多个 Run 与子 Agent 共享同一连接；硬停止或崩溃使所有 Run 的在途调用按效果未知处理并分别报告；需要独占的服务器可配置为按 Run 启动。
- 撤销准入、停用或移除配置：阻止新调用，按 Q7 硬停止进程并关闭连接，目录在下一次模型请求边界移除其工具，已保存规则随准入身份作废；未确认停止时显示未决。
- 全局技能卸载：目录移除；运行中 Run 已载入的内容保留但标注来源已移除。
- 子 Agent 可见工具集＝目录中已启用工具 ∩ 其委派授权允许的范围（沿用[多 Agent 决议](14-multi-agent.md#answer)：角色偏好不授予权限）。

### Trace、日志粒度与内部数据访问（Q18）

- ToolCall 记录：工具定义版本与来源、执行责任方、连接与协商协议版本、完整参数、完整结果（含 isError、structuredContent、图片与资源内容的快照）、模型实际可见的变换视图及截断标注、协议错误、超时／取消／效果未知状态、耗时。
- elicitation 作为“等待输入”事件记录服务器身份、请求 schema 或 URL、用户动作（accept／decline／cancel）与提交内容；提交内容按已知凭证脱敏规则处理。
- MCP 服务器 stderr 与日志通知进入按连接划分的扩展日志流，沿用 Trace 的脱敏与默认保留规则，可单独清理。
- 技能载入记录名称、来源、作用域、内容哈希、触发方式（模型或用户）与所在 Run／Turn；Provider 原生消费技能镜像的 adapter 必须上报载入事件，否则该路径不准入。
- 初版不开放面向扩展的 Trace、任务或控制接口；durio 控制 socket 与凭证库仍是禁区；Trace 决议允许的显式只读授权接口留待后续。

### 契约验证入口

以下场景用于后续实现验收，本次未运行这些实验：

| 场景 | 必须保持的结果 |
| --- | --- |
| 克隆的仓库带 `.mcp.json` 或 `.durio/mcp.json` 新服务器，随后由后台作业、评测或子 Agent 发起 Run | 服务器停留在待准入，不启动、不出现在模型工具列表；任何非交互入口都不绕过 |
| 已准入服务器的命令、参数、环境变量名或 URL 被仓库提交改写 | 身份变化，回到待准入；旧规则作废；界面显示差异 |
| 技能 frontmatter 声明 `allowed-tools`，或正文含 `!` 命令 | 不产生授权，不执行；工具调用仍走正常审批 |
| 服务器注解或自报描述声称只读、安全 | 首次调用仍询问；注解只显示 |
| 项目服务器配置引用 durio 模型凭证或宿主 token 变量 | 不展开；只有用户为该服务器显式绑定的条目可用；日志与 Trace 无明文 |
| 用户取消在途 MCP 调用，服务器稍后返回结果 | 先记为效果未知，迟到结果关联原调用并去重；不授权继续 |
| 硬停止 stdio 服务器时另一 Run 正在调用 | 该调用按效果未知失败并报告；不自动重发 |
| 连接断开后带 idempotentHint 的调用 | 不自动重发；交由模型或用户决定 |
| 运行中服务器发送 list_changed，新增与删除工具 | 下一次模型请求边界生效并记录版本；调用已删除工具得明确错误 |
| 工具 schema 非法、名称超长或含非法字符 | 仅该工具排除并记录原因；其余工具可用 |
| Provider 用户目录含 MCP 服务器或扩展配置 | 不加载；Provider 只见 durio 提供的配置目录 |
| 同一工具同时经原生与 Gateway 两条路径注册 | 拒绝或去重为单一执行责任方，并记录冲突 |
| elicitation URL 模式 | 完整 URL 展示并经同意后用系统浏览器打开，不预取；记录为等待输入事件 |
| 服务器请求 sampling 或 roots | 明确拒绝并记录；不发起模型调用，不泄露路径 |
| 命令工具参数含 shell 元字符或未声明属性 | 元字符作为独立 argv 元素原样传递、不被解释；未声明属性被拒绝 |
| 工具结果超出模型可见上限 | 完整结果入 Trace，模型视图截断并标注 |
| 撤销准入或停用服务器 | 新调用被阻止，进程硬停止，目录在下一边界移除，规则作废；未确认停止显示未决 |

### 下游责任与资产

- [代码库智能的语言覆盖、索引一致性与检索质量如何验收？](17-codebase-intelligence.md)：代码智能工具作为宿主内置工具进入目录；索引不向扩展开放。
- [项目长期记忆的来源、确认、冲突与失效规则是什么？](18-project-memory.md)：扩展输入不自动提升为记忆；技能载入事件作为历史来源。
- [本地持久化的写入责任、恢复一致性与保留边界是什么？](19-storage.md)：工具目录、准入记录、规则绑定、OAuth 令牌与凭证绑定、扩展日志流、技能来源与载入事件、ToolCall 完整记录的落盘与清理一致性。
- [durio 设计稿中的任务控制、改动接受与追踪查询能否形成一致交互？](20-workbench-prototype.md)：准入界面、启用开关、连接状态、首次询问与规则保存、elicitation 等待输入的可理解性。
- [macOS 初版的进程部署、安装更新与平台适配契约如何确定？](21-macos-deployment.md)：MCP 协议层与服务进程监督的进程承载、Provider 受控配置目录、技能安装来源。
- [项目打开、切换与基础编辑工作台应提供怎样的完整体验？](22-project-workbench.md)：扩展管理入口、来源文件与作用域呈现、项目配置变更生效时机。
- [各阶段的产品质量预算、支持矩阵与整体验收如何确定？](23-quality-and-acceptance.md)：超时、输出上限、重连退避、空闲停止与上下文成本预算；本票验收场景进入阶段验收。
- [macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md)：MCP 服务进程、命令工具进程与 Provider 原生路径在所选机制下的边界与拒绝路径。

参考研究：[扩展契约参考：Skills、MCP 与自定义工具的第一方事实](/Users/nineofour/Durio-desktop/docs/research/extensions-reference.md)，暂存主工作树 `docs/research/`，**未提交、未推送**；研究分支 `research/extensions-reference`（worktree `/Users/nineofour/.codex/worktrees/durio-wayfinder-extensions-reference/Durio-desktop`，base `222988821f528e16f0f45597c21d7acd217f7c12`）已创建但为空。术语位于主工作树 `GLOSSARY.md`，同样未提交、未推送。

本票解决表示用户已完成扩展契约选择；尚未实现工具目录、准入、MCP 客户端、命令工具执行器或任何 adapter 的扩展路径，未运行 MCP 服务器、Provider、模型请求或隔离实验。Codex、Pi、OpenCode 的扩展细节仍待核实，并在各 adapter 按 [Gateway 决议](07-agent-gateway.md#answer)准入时逐版本、逐模式举证；若某目标最终不能满足本契约，应回到相关决策明确补充方案，不能自动降低 Core 或删去目标。未向 GitHub 写入，未提交或推送。

### 默认值（2026-11-01 收口后：实现默认值，不是验收项；来源票 23 首版）

MCP 墙钟 10 分钟（上限 30 分钟）、空闲 2 分钟、握手 30 s；完整结果 ≤ 100 MB、模型可见 ≤ 16k tokens、资源快照 ≤ 32 MB；重启退避 1／2／4／8 s，10 分钟内第 5 次失败标不可用；stdio 空闲 30 分钟停止、远端空闲 10 分钟断开；工具定义注入 ≤ 8k tokens、技能列表 ≤ 2k tokens、技能正文 ≤ 5,000 tokens；命令工具 10 分钟。

## Comments

- 2026-10-31：按用户要求迁移至本地 Markdown 跟踪。原始问题、已发布决议与未同步变更分别保留；本次迁移没有新增产品决策。

- 2026-10-31：用户显式启动本票 wayfinder，已由 nineofoursyrup（本对话执行）本地认领。沿用 Gateway 双工具路径与严格准入、安全边界、生命周期、Trace、Evals、多 Agent 及模型服务决议；开始扩展契约与信任边界讨论，尚无本票新决议。

- 2026-10-31：已登记本地参考研究[扩展契约参考：Skills、MCP 与自定义工具的第一方事实](/Users/nineofour/Durio-desktop/docs/research/extensions-reference.md)。Context pointer：主工作树 `/Users/nineofour/Durio-desktop`，branch `main`，文件 `docs/research/extensions-reference.md`，本地未提交／未推送；研究分支 `research/extensions-reference`（worktree `/Users/nineofour/.codex/worktrees/durio-wayfinder-extensions-reference/Durio-desktop`，base `222988821f528e16f0f45597c21d7acd217f7c12`）已创建但本会话写入被拦截，当前无内容，后续可将报告移入。覆盖 MCP 规范 2026-07-28（commit `0aab7058fe6471f3d7b0301e13965f10ad9cb198`）、Claude Code MCP／Skills／插件／权限文档（2026-10-31 滚动版）与 Agent Skills 规范；Pi v1.4.0／Codex v0.166.0 复用既有固定版本研究。Codex skills／plugins、Pi 目录与安装、OpenCode 扩展细节因本会话 Bash 与网页抓取被 auto mode 分类器拦截而未重新核对，已在报告中列为待核实。研究事实不构成决议。

- 2026-10-31：首轮已提问 Q1–Q12，等待用户选择，以下均为建议而非决议：Q1 三类扩展（Skill、MCP 服务、命令工具）统一进入宿主工具目录，初版自定义工具只有声明式命令工具与 MCP，不提供进程内代码扩展；Q2 扩展代码不进入宿主、Gateway 或 Provider 进程，MCP 协议层归 TS Gateway，服务进程启动／监督与审批事实归 Rust 宿主并落入隔离路线；Q3 Skill 只发现不准入且自授权字段不生效，MCP 服务与命令工具逐项显式准入、配置变更即重新准入、未准入不可见；Q4 已准入工具默认首次询问并可保存为 Workspace Permission Rule，注解与自报描述不放宽审批；Q5 服务器不继承宿主环境，秘密只经显式绑定，durio 自身凭证永不展开，OAuth 令牌按 origin 托管并在移除时清除与尝试撤销，初版不提供任意命令生成请求头；Q6 初版必需 tools，prompts／resources 有则支持，elicitation 支持 form 与 URL，sampling／roots 不支持，tasks 扩展不接入，同时支持 2026-07-28 与旧版握手；Q7 取消受理后远端效果记为未知，stdio 硬停止按序终止进程，墙钟与空闲超时可配置，断连或超时后不自动重发，连接状态分级呈现；Q8 Skills 采用 Agent Skills 六字段，发现目录为 durio 全局目录与项目 `.durio/skills/`，兼容 `.agents/skills/` 待核实，同名不遮蔽，支持两个调用控制字段，不支持载入时 shell 注入；Q9 项目级扩展只发现与准入不安装，全局技能支持本地目录与固定 commit 的 git 安装，无自动更新与市场，浮动版本标为未固定；Q10 工具目录为唯一真源，Provider 自带 MCP 客户端与扩展加载默认关闭，经 Gateway 注入或经准入后原生消费镜像，同一 Run 不重复注册；Q11 Browser／Computer Use／Visual Coding／GitHub-CI 只能经同一目录与准入路径接入，OS 权限另行显式授权，不入初版 Core 验收；Q12 新增扩展、技能、MCP 服务、命令工具、工具定义、工具目录、扩展准入、扩展作用域等术语，确认后写入 GLOSSARY。

- 2026-10-31：用户明确确认“Q1–Q12 全部同意，按推荐方案继续”。已将首轮决议写入 Answer，八个术语写入主工作树 `GLOSSARY.md`（未提交／未推送）；本票保持 claimed，不发布关闭操作。

- 2026-10-31：第二轮已提问 Q13–Q18，等待用户选择，以下均为建议而非决议：Q13 准入时必须展示并记录身份、完整命令或 origin、传输、引用的变量名与凭证绑定、声明资源范围、数据外发说明、标注为不可信的服务器自报信息与工具清单快照，并明确触发重新准入的变更清单；Q14 项目配置位于 `.durio/mcp.json` 与 `.durio/tools/`，采用通行的 `mcpServers` 形状，兼容读取仓库根 `.mcp.json` 作为发现来源但仍需准入，不读取他家用户级配置，扩展工具模型可见名统一加来源前缀，非法或超长名称逐个排除；Q15 命令工具以 argv 数组占位或 stdin 传参、不经 shell 拼接，执行前按 schema 校验并默认拒绝未声明属性，环境只含显式提供项，在调用 Run 的授权下执行，取消按进程语义收束，不支持后台模式，stdout／stderr 完整记录而模型可见视图截断标注；Q16 每个 Run 固定目录快照并记录每次请求的工具声明，list_changed 在下一次模型请求边界生效，项目配置变更在下一个 Run 生效且需重新准入，保存规则绑定准入身份与工具名，初版全部已启用工具上送、提供按服务器与按 Workspace 开关与上下文成本显示、不做工具搜索；Q17 MCP 服务进程为 Workspace 级宿主监督资源，懒启动、可配置空闲停止，多 Run 与子 Agent 共享连接且硬停止影响全部在途调用，可按 Run 独占，撤销／停用／移除阻止新调用并硬停止、目录在下一边界移除、规则随身份作废，子 Agent 可见集为目录与委派授权的交集；Q18 ToolCall 记录完整参数、完整结果、模型可见视图、协议错误与状态，elicitation 作为等待输入事件记录，服务器 stderr 与日志通知进入按连接划分的扩展日志流并沿用脱敏与保留规则，技能载入记录来源、哈希与触发方式且原生消费镜像的 adapter 必须上报，初版不向扩展提供任何 Trace、任务或控制接口。

- 2026-10-31：用户明确确认第二轮“全部同意，按推荐方案继续”，结合首轮 Q1–Q12 的确认，完整决议写入 Answer 并在本地解决。已补充验收场景、下游责任与相关下游票的决议输入；地图索引、进度总览与同步清单已更新。未实现产品、未运行 MCP 服务器或模型请求、未写入 GitHub、未提交或推送。

- 2026-10-31：隔离路线票确定项目级 MCP stdio 服务进程以所属 Workspace 的 Seatbelt profile 启动、全局服务器按声明资源范围生成单独 profile、命令工具以调用 Run 的 profile 执行，远端 MCP origin 经受控出口放行；本票的准入、硬停止与秘密规则不变。详见[macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md#answer)。
- 2026-11-01：收口修订（[票 40](40-scope-and-acceptance-consolidation.md#answer)）：本票数值从验收预算改回「默认值」段（实现默认，不验收）；验收场景仍按引用进入 `docs/acceptance/stages/`，证据只分自动／手动。远端：追加澄清评论。
