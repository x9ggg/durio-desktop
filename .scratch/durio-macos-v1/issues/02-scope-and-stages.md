# macOS 初版的首个可验证闭环、能力分期与完整 Core 验收如何确定？

ID: 02
Type: grilling
Status: resolved
Assignee: none
Blocked by: none
Parent: 01
GitHub: https://github.com/nineofoursyrup/durio-desktop/issues/2
GitHub last known: closed
Sync: pending
Updated: 2026-10-31

地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)。导入依据与状态含义见 [来源说明](../IMPORT.md)；同步动作见 [同步清单](../SYNC.md)。

## Question

在全部 Core 能力保留的前提下，首先完成什么用户任务闭环，各阶段需要哪些可验证能力，达到什么条件才可称为 macOS 初版完成？分期只安排顺序，不把未实现的 Core 默认为 Optional。

本票确定首个端到端场景、阶段准入／退出条件和验收覆盖的追踪规则；模块内部的精确契约由对应决策票裁定。本票关闭不代表下游细节已定案，也不代表产品已通过验收。

以下是用户原始需求的覆盖清单，不是已经裁定的实现方案。先为每项标明阶段、验收场景方向和承接决策；通过／失败／未验证的精确证据、边界与依赖随相应决策补全，保留完整追踪关系：

1. Workspace：本地文件夹选择与打开、Git 识别、目录树、文件读／建／改／删／重命名、批量编辑、结构／语言／框架／依赖识别、README／AGENTS.md／配置解析、外部文件监听、多项目、最近项目和 Workspace 管理。
2. Agent Runtime：Tool Calling、Agent Loop、多步骤任务、任务拆解与规划、动态上下文及按需加载、错误分析与恢复、暂停／继续／终止、流式输出、多模型与推理等级、压缩／总结、长任务状态和执行日志。
3. Terminal：按 OS 适配 Shell（初版 macOS；未来 PowerShell／CMD／Bash／Zsh）、包管理器、Build／Test／Lint、开发服务器、stdout／stderr、多终端、后台与长进程、暂停／终止／重启、超时及结果回传。
4. Git：状态、Diff、Commit、Branch 创建／切换、Rollback、自动 Checkpoint、历史、冲突检测／辅助解决、Agent 修改记录和前后版本对比。
5. Verification：识别项目验证命令、Unit／Integration Test、Build／Lint／Type Check、终端错误、Diff、需求符合度、结果记录、失败分析，明确通过／失败／未验证。
6. Permission & Security：Read／Edit／Execute／Network／External／Destructive、确认、命令白黑名单、API Key／环境变量／敏感信息保护、Prompt Injection 防护、不可信代码隔离、操作审计和权限配置。
7. Code Editor：Monaco、语法高亮／补全、多标签、文件搜索、全局搜索替换、Inline Diff、Agent 修改预览、错误定位与跳转、编辑器与 Agent 同步、修改状态提示。
8. Codebase Intelligence：AST、Symbol Index（函数／类／变量）、引用、依赖图、语义搜索、调用图、影响分析、增量索引／自动更新、文本／符号／AST／语义混合检索、按需上下文。
9. Skills / MCP / Tools：Skills 加载／管理／安装／卸载／按需触发／自定义及项目／全局作用域；MCP Client、Server 管理、发现／调用／权限／连接状态；自定义 Tool 注册／Schema／执行结果／权限／日志。
10. Multi-Model：OpenAI／Anthropic／Gemini／本地／OpenAI Compatible、自定义 Base URL、密钥管理、参数、切换、按任务指定、路由、Token／成本／响应时间／任务成功率统计。
11. Session & Task：多会话、多任务并行、队列、暂停／恢复、历史、分支、跨会话上下文恢复、进度／Token／成本、崩溃恢复、后台任务和长任务恢复。
12. Multi-Agent：Orchestrator／Planner／Explorer／Coder／Reviewer／Tester／Debugger／Documenter；独立上下文、任务分配、并行、消息、共享任务状态、结果整合、不同模型、Git Worktree 隔离、修改冲突和主 Agent 最终验收。
13. Project Memory：Facts／Decisions／Preferences／Task History，自动提取、跨会话读取、更新、过期清理、冲突检测、用户查看编辑、项目与全局隔离；用户指定 SQLite。
14. Observability & Evals：项目／会话／请求级输入输出 Tokens，输入参数、Prompt、request 与回复可查，以及评测。模块命名按建图时确认的范围沿用；计量、采集、隐私、评测细节在各自决策票中确定。

明确“基本 IDE”与完整 IDE 的边界，确定性能／资源／可访问性和支持环境的验收要求；不以界面占位或单元测试替代实际用户场景。最终规格必须能区分离线检查、集成验证、真实 Provider 验证和 macOS 人工验收。

相关上下文：

- 地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)

## Answer

原决议：[GitHub 评论](https://github.com/nineofoursyrup/durio-desktop/issues/2#issuecomment-6532152786)。此前已发布并读回；当前远端未重新核验。

2026-10-31，经两轮 HITL 讨论，用户已明确确认以下首个场景、分期、编辑器边界与验收原则。本票解决产品阶段与验收框架；模块内部契约及产品质量数值由责任票继续裁定。

**当前范围（2026-11-01 收口后）：** 初版 Core 为 13 个（Codebase Intelligence 整体移出，[票 38](38-embedding-service-selection.md#answer)）；模型服务初版只用 OpenDesign 订阅／OpenAI Responses，本地模型不纳入（[票 15](15-model-services.md#answer)）；P1 前新增 P0 骨架，初版不设无障碍验收、数值预算只有 5 个观察值、只做 Tier A 开发构建、Evals 不设统计门槛、LangGraph 为 P3 多 Agent 编排层（[票 40](40-scope-and-acceptance-consolidation.md#answer)）。覆盖清单第 8 项与第 10 项的本地模型条目保留为历史来源。Agent 的读文件、grep 等按需工具属于 Agent Runtime，不受影响。

### 首个端到端场景

从**非 Git 空目录**创建并运行一个 **React＋TypeScript 纯前端待办应用**，作为固定验收样本。其核心行为是添加、完成、删除条目，并在刷新后保留数据。Node 是首批项目工具链的一部分；这个固定样本不增加后端服务范围。

闭环包含：选择空目录并给出任务；Agent 生成项目、安装依赖、运行测试与构建、启动开发服务器；用户能在外部浏览器实际操作核心功能，并能在 durio 审阅／接受改动、回退及查询关联请求与用量。命令退出 0、端口监听或单张静态界面不能单独证明“项目已创建并运行”。Browser 自动化继续作为可选模块。

首批验收采用 TypeScript／React／Node，结合固定样本与真实项目。P1 验证新建项目；P2 纳入存量真实项目的持续开发。具体真实项目、样本冻结和其他语言／框架支持矩阵由对应责任票确定，不因桌面应用自身使用 Rust 就推定已验收 Rust 代码智能。

P1 的非 Git 文件保护与回退不构成 Git 能力验收；Git 功能在 P2 的对应场景验证。目录何时初始化为 Git、如何取得授权及保护既有内容，仍由文件／Git 决策票裁定。

### 四阶段与退出条件

各阶段进入验收前，适用能力、行为契约、样本／配置／被测版本、必需检查和预算必须明确；后续阶段继承此前通过的证据，并在受影响路径上做回归。分期用于后续实施和验收，地图的终点仍是实施前关键决策全部明确。

| 阶段 | 范围 | 退出条件 |
| --- | --- | --- |
| **P0：骨架**（2026-11-01 新增，票 40 Q7） | Tauri 壳 + Gateway + Pi SDK 控制侧 + 经中继向 OpenDesign Responses 发一次真实调用 + 该调用完整 payload 落库可查 + 一条 shell 命令经宿主执行并回传；不带 Seatbelt、签名、审阅 UI、检查点和预算 | 你在 durio 里发一句话，Pi 跑了一条命令，你点开能看到那次请求的原文 |
| **P1：创建并运行** | 单个 Agent Provider 的空目录创建闭环；Workspace、Runtime、Terminal、非 Git 文件改动保护与回退、Monaco 基础审阅、Verification、权限、会话保存、Trace／审计 | 固定样本的功能、测试、构建和实际运行有分层证据；用户可审阅、停止、回退并查到关联请求。非 Git 修改保护、依赖安装与网络授权、失败／取消／开发服务器退出按已裁定契约处理。缺失用量不伪装成 0 |
| **P2：日常开发** | 真实项目、多项目、完整基本编辑器、常规 Git 与冲突、多个终端、多会话／队列／分支／恢复、多模型、Skills／MCP／Tools、项目记忆 | 在真实项目中可持续开发及切换工作；新能力的成功、失败和恢复路径有证据；权限、改动保护、请求追踪及 P1 场景持续成立 |
| **P3：协作与评测** | 多 Agent（LangGraph 编排层）、Worktree 隔离与结果整合、其余 Agent Provider 适配（Pi RPC）、完整 Evals；补齐全部 Core 功能覆盖 | 并行任务、整合结果、Provider 差异、评测运行／比较按各自契约验收；每项原始 Core 子能力均有明确证据归属，不能只因一个综合样例通过就判整模块完成 |
| **P4：完整初版验收** | 全部 Core 的跨模块整合复验；5 个观察值记录；Tier A 安装验证 | P1–P3 自动部分在 Tier A 构建上重跑、人工项抽查全部通过；不存在未归属的原始 Core 子能力，也不存在被默认为通过的失败／未验证门槛行，才可宣布 macOS 初版完成 |

**P1 起即可日常启动**：预览版可双击启动 macOS 桌面应用，由应用管理 Agent 进程；允许首次配置模型与项目工具链，日常使用无需手动维持后台 Agent 终端。打包与签名按部署票的 Tier A 开发构建；初版不做公证与自动更新（票 40 Q5）。

安全、改动保护、审计、Trace 与验证从 P1 起覆盖当期实际暴露的操作，随阶段扩展；P4 是整合复验，不是首次补齐这些保证的阶段。P1 的请求可查范围必须满足后续 Trace 契约，不能用聊天消息替代实际请求记录。

### 全部 Core 的承接关系

此表指定阶段与主要责任票，不替代原始需求中每个子能力的覆盖记录。P1/P2 的局部通过不会将整个模块或尚未进入阶段的能力标为完成。

| Core | 分期方向 | 验收场景方向 | 主要责任票 |
| --- | --- | --- | --- |
| Workspace | P1 空目录与基础文件操作；P2 日常管理补齐 | 新建／打开／切换、目录树、识别／指令、外部变动、多项目与最近项目 | [项目打开、切换与基础编辑工作台应提供怎样的完整体验？](22-project-workbench.md) |
| Agent Runtime | P1 单 Agent 闭环；P2 长任务；P3 Provider／复杂协作补齐 | 工具循环、规划、流式、上下文、错误与控制 | [可切换 Agent Provider、统一 Gateway 与事件协议如何划界？](07-agent-gateway.md) |
| Terminal | P1 安装／验证／devserver；P2 多终端与后台补齐 | I/O、超时、失败、取消、后台与进程生命周期 | [会话、任务与终端进程的暂停、终止和崩溃恢复意味着什么？](10-execution-lifecycle.md) |
| Git | P2 验收 Git 功能；P1 的非 Git 改动保护为共用基础 | 仓库识别／初始化语义、dirty 文件、Diff、Commit／Branch、冲突与历史 | [文件编辑、Inline Diff、代码检查点与回滚如何保护用户改动？](09-file-git-recovery.md)、[Git 操作面：状态、Diff、Commit、Branch、冲突检测与辅助解决的产品行为](41-git-operations-surface.md)（待讨论） |
| Verification | P1 起，逐期扩展 | 命令发现、验证对象版本、需求符合度、失败分析与证据有效性 | [项目 Verification 的执行对象、有效证据和完成判定是什么？](12-verification.md) |
| Permission & Security | P1 起覆盖当期操作，逐期扩展 | 各权限维度、拒绝／拦截、秘密保护、隔离、审计 | [权限、隔离和敏感信息保护的可执行边界如何定义？](08-security-boundaries.md) |
| Code Editor | P1 基础审阅／编辑；P2 完整基本 IDE | 高亮／补全、标签、搜索替换、导航、Diff、同步和修改状态 | [项目打开、切换与基础编辑工作台应提供怎样的完整体验？](22-project-workbench.md) |
| Codebase Intelligence | 已移出初版（票 38） | — | [代码库智能的语言覆盖、索引一致性与检索质量如何验收？](17-codebase-intelligence.md)（归档） |
| Skills / MCP / Tools | P2 | 项目／全局扩展的发现、安装／管理、调用、权限与失败 | [Skills、MCP 与自定义工具的扩展契约和信任边界是什么？](16-extensions.md) |
| Multi-Model | P1 一条可用模型接入；P2 多模型补齐 | 服务商／自定义端点、参数、切换／路由与统计 | [模型服务配置、路由和能力差异如何对用户保持一致？](15-model-services.md) |
| Session & Task | P1 历史保存；P2 日常管理与恢复补齐 | 多会话／并行／队列／分支、暂停恢复、崩溃和后台 | [会话、任务与终端进程的暂停、终止和崩溃恢复意味着什么？](10-execution-lifecycle.md) |
| Multi-Agent | P3（LangGraph 编排层，票 40 Q11） | 角色、委派、独立上下文／模型、消息、Worktree、冲突与最终验收 | [多 Agent 的委派、隔离、结果整合与最终验收怎样成立？](14-multi-agent.md) |
| Project Memory | P2 | 四类记忆的来源、确认、更新／冲突／失效、查看编辑与范围隔离 | [项目长期记忆的来源、确认、冲突与失效规则是什么？](18-project-memory.md) |
| Observability & Evals | P1 Trace；P3 完整 Evals | 请求输入／参数／Prompt／request／回复／usage 可查，评测版本、运行、评分与比较 | [完整请求可查与准确 Token／成本归属的契约是什么？](11-trace-and-usage.md)、[Evals 评估什么、怎样重现，并如何裁定有效结果？](13-evals.md) |

跨模块责任另由 [Project、Workspace、Session、Task、Turn、Run 与 Request 的身份和归属是什么？](03-domain-identities.md)、[本地持久化的写入责任、恢复一致性与保留边界是什么？](19-storage.md)、[durio 设计稿中的任务控制、改动接受与追踪查询能否形成一致交互？](20-workbench-prototype.md)、[macOS 初版的进程部署、安装更新与平台适配契约如何确定？](21-macos-deployment.md)及 [各阶段的产品质量预算、支持矩阵与整体验收如何确定？](23-quality-and-acceptance.md) 承接。安装／更新的机制与前提属于部署票，产品整体质量票负责将其放入验收矩阵。

### 统一验收与覆盖规则

1. 每个原始子能力记录：**能力 → 阶段 → 责任决策票 → 场景／不变量 → 证据层 → 被测版本与配置 → 通过／失败／未验证**。已有用例可同时覆盖相关能力，不按功能数量机械新增测试；要求能捕捉相应的独立失效方式。
2. 离线检查、集成验证、真实 Provider 和 macOS 人工操作各自说明证明范围。关键 Coding 路径需真实 Provider 记录及 native 操作证据；纯本地能力使用相应自动检查。真实调用的预算与授权在执行准备时落实，本次规划不发起调用。
3. 当期必需项有失败或未验证，该阶段不通过。尚未到期能力持续保留为待完成，不能因预览版可用而降为 Optional。P4 对完整初版范围应用同一规则。
4. 初版不设无障碍验收项；性能只记录 5 个观察值（票 40 Q1–Q2，[票 23](23-quality-and-acceptance.md#answer)），不卡任何阶段。
5. 原始 Code Editor 能力全部保留。断点调试、IDE 插件市场及完整专业重构工具链交给外部 IDE，不纳入此地图的内置基本 IDE 范围。

### 术语与交接

**阶段预览版**：通过当期必需验收、可供日常试用的 durio 版本，其余 Core 仍待完成。**macOS 初版**：全部 13 个 Core 及产品整体必需验收通过的完整版本。术语定义已写入本地 `GLOSSARY.md`（当前未提交）；本票是分期与验收决议的唯一正文来源。

本次新增 [项目打开、切换与基础编辑工作台应提供怎样的完整体验？](22-project-workbench.md) 与 [各阶段的产品质量预算、支持矩阵与整体验收如何确定？](23-quality-and-acceptance.md)，分别补齐基础工作台行为及产品质量的责任缺口；更新既有交互原型票，使其覆盖新建／打开项目和基础编辑路径。本票关闭只表示上述范围与框架已决，不表示这些后续票或产品实现已经完成。

## Comments

- 2026-10-31：按用户要求迁移至本地 Markdown 跟踪。原始问题、已发布决议与未同步变更分别保留；本次迁移没有新增产品决策。

- 2026-10-31：模型服务讨论中用户明确排除初版本地模型，采用 OpenDesign 订阅／Responses；已在 Answer 增加当前范围修订引用，保留原分期与历史决议，不重开已解决状态，待同步澄清。
- 2026-11-01：讨论票 38 中用户裁定 Codebase Intelligence 模块整体移出初版；已在 Answer 增加第二条范围修订，保留原分期与历史决议，不重开已解决状态，待同步澄清。
- 2026-11-01：收口修订（[票 40](40-scope-and-acceptance-consolidation.md#answer)）：新增 P0 骨架、P4 收缩为三件事、规则 4 改为不设无障碍验收与 5 个观察值、Core 计数 13、Git 模块补票 41；两条「后续范围修订」段合并为「当前范围」。历史见 git 基线 `8f35b97`。远端：追加澄清评论，保持 CLOSED。
