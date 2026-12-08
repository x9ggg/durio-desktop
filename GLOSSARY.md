# durio 桌面 Coding 工作台

这里定义 durio 的产品术语。关系约束与验收决议记录在对应决策票中。

## Language

**项目（Project）**：
项目相关会话、记忆和统计的长期归属单位；一个 Project 可以显式组织多个 Workspace，包括来自不同 Repository 的工作目录。
_Avoid_：目录路径、Workspace、Git Repository

**工作目录（Workspace）**：
项目登记的一处实际工作根目录，可以是非 Git 目录、Git 主工作目录或独立 Git Worktree。
_Avoid_：多项目集合、Project、Session

**Git 仓库（Repository）**：
本地 Git 版本历史的归属实体，独立于 Project 的组织范围及 Workspace 的目录范围。
_Avoid_：Project、Workspace、远端仓库 URL

**Git 工作树（Git Worktree）**：
某个 Repository 的工作树及其检出状态，可作为 Workspace 的工作目录。
_Avoid_：所有类型的 Workspace、独立 Project

**会话（Session）**：
一段有序对话及其历史，可承载多个 Task。会话可以暂未关联项目，关联后属于一个 Project。
_Avoid_：Task、Workspace

**任务（Task）**：
以一个持续目标为边界的工作单位，可经过多轮对话，并在同一 Project 的多个 Session 中继续推进。跨 Project 的目标使用新的 Task 并保留来源关联。
_Avoid_：Session、单条用户输入

**会话分支（Session Fork）**：
从原会话的某个历史点派生、具有独立 Task 的新 Session；分支点之前的内容是对原始历史的引用。
_Avoid_：继续原任务、任务交接

**任务交接（Task Handoff）**：
由新的 Session 继续推进原有 Task，保留同一目标身份的延续关系。
_Avoid_：会话分支、新建独立目标

**输入轮次（Turn）**：
会话中一次已接受的用户输入，包括任务输入和追加指示；其身份与后续执行及模型调用相互独立。
_Avoid_：模型回复、ModelRequest、供应商的同名 turn

**执行（Run）**：
一个 AgentInstance 推进某个 Task 的一次逻辑执行，可包含多次模型调用和工具调用。
_Avoid_：Task、Turn、单次模型请求、物理进程、评测批次

**模型调用（ModelRequest）**：
一次逻辑模型调用及其来源关联，可以对应多次实际发送尝试。
_Avoid_：用户输入、Run、ToolCall、单次网络发送

**发送尝试（Attempt）**：
某次 ModelRequest 中可观测的一次实际发送尝试，包括可观测的重试。
_Avoid_：Run、逻辑模型调用、推测出的隐藏请求

**工具调用（ToolCall）**：
Agent 执行中的一次工具调用，具有独立于模型调用的身份和来源。
_Avoid_：ModelRequest、整个 Run、工具定义

**调用追踪（Trace）**：
模型调用及其来源、实际请求、响应过程、结果和用量的关联记录；内容遵循安全处理要求，并区分脱敏与采集缺口。
_Avoid_：对话展示副本、安全操作审计、Verification 结论、服务端未公开的内部状态

**模型用量（Usage）**：
具有明确调用范围与来源的模型消耗测量，可为服务商报告或估算；测量缺失与真实零值含义不同。
_Avoid_：账单金额、可见文本长度、每个流事件都新增的消耗

**参考费用（Cost Estimate）**：
依据明确用量与价格条件计算的费用估算，保留其币种和计算依据。
_Avoid_：服务商最终账单、现金支出、订阅剩余额度

**追踪内容清理（Trace Content Cleanup）**：
移除选定 Trace 的内容，同时保留来源、用量和费用骨架的清理操作。
_Avoid_：彻底清除、删除展示入口、项目归档

**追踪彻底清除（Trace Erasure）**：
移除选定原始 Trace 记录及其统计贡献的数据清除操作，留下明确的历史缺口。
_Avoid_：仅清理内容、仍保留影子费用、撤回服务商已经接收的数据

**项目验证（Verification）**：
针对明确交付对象与完成条件核对证据，作出通过、失败或未验证判断的过程。
_Avoid_：Agent Evals、Run 结束、改动接受、Agent 自述已完成

**验证计划（Verification Plan）**：
为某个 Task 明确完成条件、验证方法、适用对象及必需性的计划，保留与用户需求的关系。
_Avoid_：固定的全量测试命令、执行授权、通过结果

**验证证据（Verification Evidence）**：
具有来源与适用范围的实际检查或观察记录，用于支持特定对象的验证判断。
_Avoid_：无依据的完成总结、对所有版本永久有效的通过证明

**带缺口交付接受（Acceptance with Gaps）**：
用户知悉仍有失败或未验证条件后，明确接受当前交付并结束任务的决定。
_Avoid_：Verification 通过、原目标全部满足、改动接受

**智能体评测（Evals）**：
依据明确用例与评分规则评估 Coding Agent 或独立模型／Prompt 调用的表现，并保留评价对象、有效性与来源的工作。
_Avoid_：项目 Verification、Trace 完整、任务已结束

**评测实验（Evaluation Experiment）**：
在明确资产、被测配置和评分规则版本下，组织试次或既有产物评分的一组评测工作。
_Avoid_：Agent Run、单次模型请求、必然包含新 Agent 执行的操作

**评测用例（Evaluation Case）**：
描述被测任务或输入、起始条件及评价依据的可修订评测单位。
_Avoid_：某次实际执行、不可变的唯一标准答案、模型请求 Attempt

**评测数据集版本（Evaluation Dataset Version）**：
一组确定的评测用例修订及其组织信息，供实验选择和追溯。
_Avoid_：可变的数据集名称、当前编辑内容、某次实验结果

**评测试次（Evaluation Trial）**：
一个评测用例在明确被测配置与起点下的一次执行样本，其执行事实与后续评分分别记录。
_Avoid_：整个评测实验、Agent Run、ModelRequest Attempt、对同一产物再次评分

**评测评分记录（Evaluation Assessment）**：
评分者依据确定的规则，对明确试次或产物及其证据范围作出的评价记录。
_Avoid_：新的被测执行、原始进程事实、永久适用的标准答案

**智能体执行提供方（Agent Provider）**：
通过 durio 统一契约提供 Agent 执行能力、可独立选择和替换的实现。
_Avoid_：模型服务商、职责角色、单次 Run

**智能体适配器（Agent Adapter）**：
将某个 Agent 实现或接入方式映射到 durio 统一契约的适配边界；不同 adapter 可以对应同一 Provider 家族。
_Avoid_：独立模型服务商、另一个必然独立的 Agent 引擎

**模型服务提供方（Model Provider）**：
提供模型推理能力的服务或本地接入，是 ModelRequest 的推理服务来源。
_Avoid_：Agent Provider、具体模型名称、AgentInstance

**模型服务配置（Model Service Configuration）**：
一项可选择的模型服务接入配置，明确所连接的服务及其协议、认证来源和使用约束。
_Avoid_：Agent Provider、单个模型名称、通用兼容保证

**上游端点（Upstream Endpoint）**：
模型服务配置所连接的模型服务地址，按解析后的真实地址识别；认证用途与模型中继的实际请求目标都由它得出，写法等价的地址是同一端点，同一主机下路径不同则是不同端点。带查询串（`?`）或片段（`#`）的地址不构成上游端点，保存时拒绝。
_Avoid_：地址原文、同源即同一服务、模型中继的本机地址、Model Provider

**模型选择策略（Model Selection Policy）**：
固定使用某个模型，或从明确候选范围按规则选择模型的配置。
_Avoid_：Agent Provider 选择链、所有模型均获授权、隐式故障降级

**模型服务停用（Model Service Disablement）**：
阻止指定模型服务的新发送、同时保留历史和适用在途状态的操作。
_Avoid_：删除配置、撤销使用授权、服务端 API Key 已撤销

**凭证轮换（Credential Rotation）**：
在相应认证身份与用途约束下，更新所用凭证材料的操作。
_Avoid_：更换账号或端点、撤销授权、回写过去请求的认证来源

**智能体网关（Agent Gateway）**：
durio 访问各 Agent Provider 执行能力的统一入口与契约边界。
_Avoid_：某个 Provider 的原生协议、强制依赖某个执行引擎

**执行器绑定（Provider Binding）**：
某次 Run 实际使用的 Agent Provider、adapter、版本、执行模式及有效配置的确定组合。
_Avoid_：尚未解析的偏好、界面当前选择、Model Provider

**执行提供方切换（Provider Switch）**：
在原 Run 结束后，以新 Run 和新的 Provider 本地上下文使用另一 Agent Provider 继续目标，同时保留 Task／Session 的可见历史。
_Avoid_：在途替换引擎、原生 checkpoint 迁移

**命令受理（Accepted）**：
宿主已可靠登记一项可查询、可恢复操作记录的确认；不表示执行完成或任务通过验收。
_Avoid_：仅收包确认、Provider 原生成功响应、Run 完成、Task 通过

**改动接受（Change Acceptance）**：
用户确认保留所审阅具体文件版本的审阅决定；后续修改具有独立的待审阅状态。
_Avoid_：命令受理 Accepted、Git Commit、验证通过

**代码检查点（Code Checkpoint）**：
为指定保护范围内的本地文件记录可用于恢复的历史状态。
_Avoid_：Agent 运行状态 Checkpoint、会话历史、Git Commit、完整系统备份

**改动批次（Change Batch）**：
与明确执行阶段关联、具有基线的改动审阅与恢复请求单位，可关联一个或多个输入来源。
_Avoid_：单条用户输入 Turn、整个 Run、Git Commit、对任意外部改动的确定归属

**Agent 写入范围（Agent Write Reach）**：
按真实交出记录得出的、改动批次期间 Agent 能写到的位置：Pi 文件工具写入步的真实目标（连同随写入建出的上级目录）；shell、Agent 启动的进程，或说明不了实际写到哪里的记录，按整个根目录。
_Avoid_：批次快照中观察到的全部改动、Agent 自述的修改清单、按字面或脱敏后的路径推断的位置

**范围外改动（Outside Agent Reach）**：
批次中观察到、但不在 Agent 写入范围内的改动；审阅照常列出并标明，整批恢复不写入它，只记为保留项。
_Avoid_：已恢复、可忽略的改动、确定由用户所做的改动

**混合来源（Mixed Source）**：
在 Agent 写入范围内、批次期间又有用户写入的改动；恢复时按冲突处理，默认整批暂缓。用户写入的结果已记下时，界面显示「含你的修改」；只有结果未知的用户写入（结果没能记下的保存与文件树操作，或写入失败后磁盘不能证明未变的保存）时，界面显示「归属不确定」。
_Avoid_：Agent 独占改动；把「归属不确定」当作混合来源的同义词（它也标示没有任何记录说明来源的改动，例如外部程序的写入）

**暂缓（Held）**：
恢复改动前的检查发现冲突或无法核实，某项或整批改动不写入、等待用户处理的状态。
_Avoid_：恢复失败、已拒绝、已跳过

**用户磁盘发布（User Disk Publication）**：
用户在 durio 内的保存、另存为或文件树操作把结果写到 Workspace 磁盘的一次操作；与重叠的基线扫描阶段互不交叠，是批次来源判定中的用户写入。
_Avoid_：发版或阶段预览版发布、未保存缓冲、Agent 写入、外部修改

**基线扫描阶段（Baseline Capture）**：
为改动批次读取 Workspace 磁盘内容并核对版本、得出基线的阶段；开始前已在进行的重叠用户磁盘发布先完成，期间新的重叠发布等它结束，外部程序与 Terminal 的写入不受它约束。
_Avoid_：代码检查点、批次基线本身、文件索引或快速打开扫描

**执行暂停（Execution Pause）**：
执行已停止开启新步骤，并到达可继续边界的状态。
_Avoid_：暂停请求已受理、冻结全部 OS 进程、执行已终止

**执行重连（Execution Reconnect）**：
对经核实仍活跃的同一执行恢复控制与观测连接，保留原 Run。
_Avoid_：重建执行、重新发送工具操作、仅加载会话历史

**执行重建（Execution Rebuild）**：
原 Agent 执行不可继续时，以新 Run 建立执行并保留与原目标及历史的延续关系。
_Avoid_：原 Run 原地复活、原进程的计算状态自动恢复

**进程挂起（Process Suspension）**：
暂停已声明且可核实范围内的进程运行的控制状态，保留其资源占用。
_Avoid_：Agent 调度暂停、全部后代必然冻结、进程已终止

**终端会话（Terminal Session）**：
宿主组织终端交互、输出历史及所关联进程的独立记录。
_Avoid_：对话 Session、Agent Run、当前 OS 进程编号

**后台作业（Background Job）**：
由宿主登记独立监督与授权归属、生命周期可跨越来源 Run 的受管后台执行资源。
_Avoid_：孤儿进程、沿用已到期的 Run 临时授权、必然具有独立智能体上下文的子 Agent

**宿主工具执行（Host Tool Execution）**：
由 durio 宿主工具服务作为实际执行者的 ToolCall 模式。
_Avoid_：对原生工具结果的观察、重复执行同一操作

**提供方原生工具执行（Provider-native Tool Execution）**：
由 Agent Provider 自有执行器作为实际执行者的 ToolCall 模式，仍须满足 durio 选定的权限与准入契约。
_Avoid_：免审批或免审计模式、未满足必需能力的兼容通道

**受控自动开发（Controlled Development）**：
Agent 在明确授权且可强制执行的边界内自动读取、编辑和执行开发任务的默认工作模式；范围内无需逐步确认，超出范围需另行授权。
_Avoid_：完整主机访问、无条件批准每条命令

**受控执行环境（Controlled Execution Environment）**：
按明确资源范围提供工作目录与工具链、保留约定 macOS 项目行为的执行环境，不默认继承用户全部宿主配置、服务和数据。
_Avoid_：宿主环境的完整复制、未说明差异的 Linux 运行结果

**执行授权（Execution Grant）**：
允许指定执行主体在明确资源、动作、用途和有效范围内开展操作的授权决定，可包含委派限制。
_Avoid_：工具执行结果、隔离有效性的证明、无限制主机访问

**工作目录权限规则（Workspace Permission Rule）**：
用户显式保存、供该 Workspace 后续执行重新校验和复用的权限规则。
_Avoid_：跨项目通用授权、永久有效的单次审批

**智能体实例（AgentInstance）**：
参与任务执行的具体智能体及其独立上下文，不等同于职责角色、执行 Provider 或物理进程。
_Avoid_：角色模板、模型服务商、OS 进程

**智能体角色（Agent Role）**：
可配置、可复用的职责模板，描述智能体承担的工作及相应偏好。
_Avoid_：执行授权、固定流水线阶段、具体 AgentInstance

**主协调者（Lead Coordinator）**：
对某个父 Task 的计划、依赖安排和子结果整合承担协调责任的 Agent。
_Avoid_：宿主事实权威、全部资源的授权主体、固定 OS 进程

**子智能体（Subagent）**：
从上级执行派生的 AgentInstance，拥有独立子 Task、上下文、子 Session 和 Run。
_Avoid_：共享父 Task 的执行分身、独立顶层用户会话

**委派上下文（Delegation Context）**：
实际交付给子 Agent 的目标、要求及必要背景材料，具有明确来源和交付范围。
_Avoid_：持续共享全部父上下文、Task Handoff、读取所有历史的权限

**子任务（Subtask）**：
通过委派关系关联上级 Task 的独立 Task；每个新派生的子 Agent 都必须对应自己的子 Task。
_Avoid_：父 Task 的别名、会话分支

**结果整合（Result Integration）**：
核对交付来源、版本与适用性后，将子结果纳入父目标或目标工作目录的过程。
_Avoid_：子 Agent 最终回复、Git Commit、Change Acceptance、最终验证自动通过

**项目归档（Project Archive）**：
项目从活动入口移除但仍保留历史、请求与用量、审计及项目记忆的组织状态。
_Avoid_：从列表里移除、工作目录移除、删除磁盘文件、彻底清除应用内数据

**阶段预览版（Stage Preview）**：
已通过当前阶段必需验收、可供用户日常试用的 durio 版本；其余 Core 能力仍属于待完成范围。
_Avoid_：完整初版、Core 已完成

**macOS 初版（macOS V1）**：
面向 macOS 本机单用户、全部 Core 模块（2026-11-01 起为 13 个）及产品整体必需验收均已通过的首个完整版本。
_Avoid_：阶段预览版、仅完成首个场景的版本

**扩展（Extension）**：
由用户或项目引入、经工具目录向 Agent 提供能力的可配置单元，分为技能、MCP 服务和命令工具三类。
_Avoid_：Agent Provider、模型服务配置、宿主内置工具

**技能（Skill）**：
以 SKILL.md 为入口、由指令与资源文件组成、按需载入模型上下文的扩展；自身不执行，其脚本仅经正常工具调用运行。
_Avoid_：执行授权、Agent Role、宿主命令

**MCP 服务（MCP Server）**：
通过 Model Context Protocol 向 durio 提供工具、提示或资源的外部进程或远端服务，以一个准入身份被登记和连接。
_Avoid_：Model Provider、Agent Provider、单个工具

**命令工具（Command Tool）**：
以输入 schema 与命令模板声明、由宿主工具执行在调用 Run 的执行授权下运行的扩展工具。
_Avoid_：任意 shell 字符串、进程内代码扩展、MCP 工具

**工具定义（Tool Definition）**：
工具目录中一条模型可调用工具的描述，含来源与作用域、版本、schema、唯一执行责任方和控制语义声明。
_Avoid_：ToolCall、工具的实际执行结果、供应商原始工具对象

**工具目录（Tool Catalog）**：
宿主维护的全部工具定义及其准入与启用状态的唯一来源，决定某个 Run 中模型可见与可调用的工具集合。
_Avoid_：某个 Provider 的原生工具列表、界面展示列表、MCP 的原始列表响应

**扩展准入（Extension Admission）**：
用户对某个 MCP 服务或命令工具的特定身份（名称、命令或地址、作用域）作出的允许接入决定；身份变更后失效。
_Avoid_：单次调用审批、Execution Grant、技能发现

**扩展作用域（Extension Scope）**：
扩展的归属范围：项目级随 Workspace 配置发现，全局由用户在 durio 中配置或安装。
_Avoid_：权限范围、Provider 选择范围、Project 归属

**项目记忆（Project Memory）**：
durio 跨会话保留的、可编辑可丢弃的派生陈述，分为项目事实、项目决策、偏好与任务经验；每条按范围归属某个 Project，或归属用户本人与本机（全局范围）。
_Avoid_：Task／Session／Trace 记录、指令文件、Code Index、对话上下文

**项目事实（Project Fact）**：
无法从 Workspace 文件推导、关于项目外部环境或约定的记忆条目。
_Avoid_：代码结构、依赖版本、“已完成”状态

**项目决策（Project Decision）**：
用户做出并说明理由的取舍所形成的记忆条目。
_Avoid_：模型单方面建议、未经用户同意的方案

**偏好（Preference）**：
用户希望工作怎样进行的持久意愿，例如风格、沟通与工具习惯，可为项目或全局范围。
_Avoid_：一次性指令、界面当前选择、Agent Role 模板中的配置

**任务经验（Task Lesson）**：
从某个到达终态的 Task 中提取、带来源与终态的做法得失陈述。
_Avoid_：Task History、任务状态、“目标已完成”、Verification 结论

**全局记忆（Global Memory）**：
描述用户本人与本机环境、在所有项目中注入的记忆范围。
_Avoid_：用户级指令文件、应用设置、Agent Role

**生效记忆（Active Memory）**：
可被注入 Run 的记忆状态，包括用户添加、用户确认与自动生效的条目。
_Avoid_：已确认、已注入

**待确认记忆（Pending Memory）**：
自动提取后尚未经用户确认、不注入任何 Run 的记忆状态。
_Avoid_：草稿、建议、已拒绝

**可能过期（Stale Memory）**：
生效记忆在约定天数内未被注入而暂停注入、等待用户复核的状态。
_Avoid_：不成立、已删除、索引过期

**记忆冲突（Memory Conflict）**：
提取时判定新条目与既有生效记忆矛盾，两条成对暂停注入直至用户裁定的状态。
_Avoid_：项目与全局的优先级差异、合并

**已被替换（Superseded Memory）**：
被冲突裁定或合并取代、保留并可恢复但不注入的记忆状态。
_Avoid_：已删除、可能过期

**记忆注入（Memory Injection）**：
把生效记忆作为上下文加入某个 Run 的行为，每个 Run 计一次使用。
_Avoid_：系统指令、RAG、Trace 读取

**记忆来源标注（Memory Provenance）**：
记忆条目的来源类别，取值为用户添加、用户确认或自动生效，并附来源 Task 与记下时间。
_Avoid_：置信度分数、检索证据等级

**记忆提取（Memory Extraction）**：
以系统来源发起的辅助模型调用，从有用户参与的 Session 的 Turn 与 Task 终态记录中提议记忆条目。
_Avoid_：摘要／压缩、Agent 工具调用、Trace 查询

**核心库（Core Store）**：
由宿主独占写入、保存全部应用事实记录（身份与关系、审批与授权、审计、Trace 元数据与用量、验证与评测记录、记忆等）的持久存储；命令受理以其提交为准。
_Avoid_：索引库、Blob 库、Provider 私有状态、界面缓存

**Blob 库（Blob Store）**：
按内容标识保存附件快照、原始请求与响应记录、完整工具结果、检查点文件内容等大对象的存储；同一内容只保存一份，引用关系由核心库记录。
_Avoid_：Workspace 文件本身、核心库表内字段、导出副本

**Provider 私有状态（Provider Private State）**：
Agent Provider 为自身恢复而自行写入、由 durio 分配位置但不作为事实来源的状态。
_Avoid_：核心库记录、宿主审批事实、可迁移的会话历史

**应用数据区（App Data Area）**：
durio 在本机为核心库、Blob 库、索引库、Provider 私有状态、备份与账本分配的固定目录范围，与任何 Workspace 目录分离。
_Avoid_：Workspace 目录、项目级 `.durio/` 配置、系统凭证库

**两段式记录（Intent–Result Record）**：
每个由 durio 发起或委派的副作用先登记意图记录、再登记结果记录，两者共享同一操作身份；恢复按缺失的段分类。
_Avoid_：仅内存收包、单段日志、Provider checkpoint

**撤销与清除账本（Revocation and Erasure Ledger）**：
记录撤销授权与清除数据操作、不随备份恢复而回退的追加式记录。
_Avoid_：操作审计、Trace、备份本身

**完整备份（Full Backup）**：
用户主动生成、可用于恢复核心库与 Blob 库的一致副本；不含凭证、索引与 Provider 私有状态。
_Avoid_：JSON 导出、迁移前快照、Time Machine

**迁移前快照（Pre-migration Snapshot）**：
升级核心库结构前自动保存的核心库副本。
_Avoid_：完整备份、用户导出

**快照恢复（Snapshot Restore）**：
用一份迁移前快照替换当前核心库的操作；被替换的核心库保留、不删除。
_Avoid_：改动恢复、从完整备份恢复、执行重建

**工作台（Workbench）**：
用户在一个 Project 内打开、切换、浏览与编辑文件并与 Agent 协作的主界面范围。
_Avoid_：某个具体面板、Workspace、编辑器组件、调用追踪视图

**项目识别（Project Identification）**：
从 Workspace 的清单与配置文件推导出的语言、框架、依赖、包管理器与 Git 远程等事实陈述，逐项带来源文件与识别时间；未能识别的项显示为未识别。
_Avoid_：项目记忆、Verification Plan、用户确认的决策

**说明文件（Instruction File）**：
Workspace 中由用户维护、向 Agent 提供工作约定的文件，按声明的加载方式进入 Run 上下文或按需读取；不授予任何权限。
_Avoid_：项目记忆、系统指令、Skill、全局指令

**规则文件（Rule File）**：
带路径匹配条件、仅在相关文件被读写时进入上下文的说明文件。
_Avoid_：全局指令、技能、Workspace Permission Rule

**全局指令（Global Instructions）**：
用户在 durio 中维护、在所有项目的 Run 中先于项目说明文件注入的指令文本。
_Avoid_：全局记忆、Agent Role、项目说明文件

**编辑器本地（Editor-local）**：
编辑器对当前打开缓冲独立得出的补全、诊断与跳转结果，不代表项目级索引或类型检查结论。
_Avoid_：已解析引用、语法符号、验证结果

**未保存缓冲（Unsaved Buffer）**：
编辑器中已修改但尚未写入磁盘的文件内容。
_Avoid_：磁盘文件版本、检查点保存版本、Agent 改动

**缓冲草稿（Buffer Draft）**：
为防止非正常退出丢失而在应用数据区保留的未保存缓冲副本，恢复前须与磁盘版本核对。
_Avoid_：自动保存、代码检查点、完整备份

**外部修改（External Modification）**：
由 durio 之外的程序，或用户在其他应用中，对 Workspace 文件造成的变化；文件事件只触发核对，不证明写入者。
_Avoid_：Agent 改动、用户在 durio 编辑器内的编辑、索引过期

**待审阅改动（Pending Review Change）**：
已写入磁盘、尚未被用户接受或拒绝的改动批次中的文件版本。
_Avoid_：待写入提案、未保存缓冲、Git 未暂存

**目录不可用（Unavailable Workspace）**：
已登记 Workspace 的目录缺失、未挂载或无法访问的状态；历史可查，新执行被阻止。
_Avoid_：已移除、项目归档、权限禁区

**工作目录重新定位（Workspace Relocation）**：
用户确认将不可用的 Workspace 关联到新目录、延续原身份与历史的操作。
_Avoid_：新建 Workspace、项目移动、按路径自动匹配

**嵌套仓库（Nested Repository）**：
位于 Workspace 目录内、独立于主 Repository 的另一 Git 仓库，含 submodule。
_Avoid_：Git Worktree、多 Workspace

**合并冲突（Merge Conflict）**：
Repository 在合并类操作中留下、尚待决定如何取舍的未合并文件状态。
_Avoid_：恢复时的冲突、保存冲突、记忆冲突、不带限定的「冲突」

**进行中的 Git 操作（In-progress Git Operation）**：
已开始但尚未完成或中止的 merge、rebase、cherry-pick 或 revert，其间 Repository 处于中间状态。
_Avoid_：后台作业、Run、合并冲突本身

**Git 效果（Git Effect）**：
比对某段执行前后的 Repository 状态所观察到的变化，包括新提交、分支变动、历史改写及合并类操作的开始与结束；只说明发生的时段，不证明由谁造成。
_Avoid_：Agent 自述的 Git 操作、Trace、对提交作者的认定、把未采集当作无变化

**快速打开（Quick Open）**：
按名称查找文件、命令与项目的统一入口。
_Avoid_：全文搜索、代码索引本身

**问题条目（Problem）**：
问题面板中可定位到文件位置的诊断，带来源（编辑器本地或某次验证命令）、所依据的文件版本与过期状态。
_Avoid_：Verification 结论、Agent 自述的错误

**添加到上下文（Add to Context）**：
用户主动将文件或选区作为下一条 Turn 附件提供给 Agent 的操作，发送时形成内容快照。
_Avoid_：记忆注入、自动检索注入、说明文件

**受管临时副本（Managed Temporary Copy）**：
durio 为子 Agent 创建并管理的 Git Worktree 或目录副本，带来源 Workspace 与整合状态；不是用户登记的 Workspace。
_Avoid_：Workspace、用户自己的 Worktree、Session Fork

**执行边界（Execution Boundary）**：
按某次执行的有效授权生成、由操作系统对该执行启动的全部项目进程强制的文件与网络访问范围（deny-default 文件规则加禁区清单，网络只拒本机）。
_Avoid_：审批规则本身、界面提示、Provider 自带的沙箱设置、Execution Grant

**执行监督器（Execution Supervisor）**：
宿主为每个 Run 启动、不持有任何凭证的 helper 进程，负责在执行边界内启动项目进程、跟踪进程树并执行停止与撤销。
_Avoid_：Agent Provider、执行边界本身、Background Job、宿主

**模型中继（Model Relay）**：
代表所有 Agent Provider 向模型服务转发请求、注入凭证并记录请求与响应的本机转发代理；是 Trace 的唯一采集点。
_Avoid_：Model Provider、Agent Gateway、网络代理策略

**执行侧数据区（Execution-side Data Area）**：
durio 为项目进程提供的替代主目录、临时目录与缓存目录范围，可被项目进程读写，与应用数据区和 Workspace 分离。
_Avoid_：应用数据区、Workspace、用户真实主目录

**工具链资源（Toolchain Resource）**：
经登记以只读方式纳入执行边界的工具安装目录或系统路径。
_Avoid_：整个用户主目录、PATH 字符串、项目依赖目录

**控制侧 Provider（Control-side Provider）**：
进程位于可信控制侧、可持有凭证、全部项目执行经 Host Tool Execution 委派的 Agent Provider 布局。
_Avoid_：免准入模式、Provider 直接执行项目命令

**边界内 Provider（In-boundary Provider）**：
整棵进程树在该 Run 的执行边界内运行、凭证经模型中继注入、原生工具执行由边界约束的 Agent Provider 布局（Codex App Server、Pi RPC）。
_Avoid_：持有真实凭证的 Provider 进程、控制侧 Provider

**隔离自检（Isolation Self-check）**：
应用启动时以阳性与阴性对照验证执行边界在当前系统上真实生效的检查；失败时拒绝启动执行工具。
_Avoid_：原型验收、产品整体验收、Console 日志佐证

**控制通道（Control Channel）**：
durio 宿主与 Gateway、执行监督器之间以一次性 token 校验对端的 Unix socket 通道，承载命令、事件与转发的字节流。
_Avoid_：loopback 代理端口、项目进程可达的接口

**诊断包（Diagnostics Bundle）**：
用户主动导出、经脱敏的一份本机运行状况汇总，含版本、自检结果、工具链登记与近期日志。
_Avoid_：远程遥测、崩溃上报、Trace 导出、完整备份

**开发构建（Development Build）**：
以开发者本机的 Apple Development 身份（带 Team ID）签名、使用 `.dev` identifier 构建、初版唯一的安装形态。
_Avoid_：`tauri dev` 的未签名运行、ad-hoc 签名的包、自签名「Durio Dev」包、Developer ID 发行构建

**支持矩阵（Support Matrix）**：
durio 声明的平台、Provider 与入口、模型服务路径三个维度的取值（已验证、未验证、不支持），只列实测或已裁定的结果。
_Avoid_：开发机配置、文档中的理论兼容范围、单次原型通过

**质量预算（Quality Budget）**：
在本机记录一次、不卡任何阶段的五个观察上限值。
_Avoid_：参考产品默认值、实现中的常量、验收门槛

**门槛项（Gate Item）**：
某阶段验收清单中任一非「通过」即使该阶段不通过的条目。
_Avoid_：观察项、待完成能力

**观察项（Observation Item）**：
只记录结果、不卡当期阶段、并声明转为门槛项阶段的条目。
_Avoid_：可选能力、永久豁免
