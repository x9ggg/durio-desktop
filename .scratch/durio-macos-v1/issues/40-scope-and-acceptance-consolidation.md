# 初版范围与验收收口（对照原始需求）

ID: 40
Type: grilling
Status: resolved
Assignee: none
Blocked by: none
Parent: 01
GitHub: none
GitHub last known: not-created
Sync: pending
Updated: 2026-11-01

地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)。导入依据与状态含义见 [来源说明](../IMPORT.md)；同步动作见 [同步清单](../SYNC.md)。

## Question

用户于 2026-11-01 要求用第一性原理对照原始需求审计全部票与结论：有无偏差、有无扩大、有无其他问题。原始需求＝2026-10-31 建图会话的首条消息（14 个 Core 模块清单、技术架构段「Pi Agent SDK 执行 Coding 任务，LangGraph.js 编排复杂工作流与多 Agent」、「初版暂时先只支持 macOS」）与建图时 Q1–Q4 的回答。

审计结论：功能范围没有越出原始模块；「保证的深度」与「验收装置」由代理推荐、用户批量批准而大幅扩大（约 350 个编号问题里用户单独改动的不到 15 个，而用户每次真正追问一条链都整链砍掉）。两处实质偏差：LangGraph 从「编排多 Agent」降为待原型的平级 Provider；安全从一条「不可信代码隔离执行」长成八张票的 OS 级隔离架构，最终落回与 Codex／Claude Code 同级的 Seatbelt。其他问题：P1 门槛前置过重而核心赌注（Pi SDK 经 Tauri＋Gateway 跑通并抓到完整 Trace）没有专门里程碑；修订层堆叠使文档不适合交接；全部资产未入版本控制；Git 模块（原始第 4 项）没有责任票。

本票决定：无障碍、数值预算、证据层、支持矩阵、发行流水线、Evals 统计门槛各收缩到什么程度；是否增加 P0；隔离机制收口到什么形态；LangGraph 的角色；P1–P4 清单的组成；修订层如何清理；如何交接；研究报告归位；Git 模块补票；基线提交。用户此前的主动收缩（本地模型、Codebase Intelligence、仅 arm64／macOS 27、放弃执行卷与 E′）不在本票重议。

相关上下文：

- 地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)
- 原始需求覆盖清单：[macOS 初版的首个可验证闭环、能力分期与完整 Core 验收如何确定？](02-scope-and-stages.md)
- 受影响的责任票：07、08、11、13、14、15、21、22、23、25、32、33 及各模块票的默认值段

## Answer

2026-11-01，两轮 HITL（Q1–Q12、Q13–Q20），用户对全部推荐项回复「都按推荐进行」「都是按推荐执行」。本票是本次收口的唯一正文；各责任票只改写为现行结论并加一行指向本票，历史见 git 基线 commit `8f35b97`（收口前）。

### 验收装置（Q1–Q6）

| 项 | 收口后 | 删除的内容 |
| --- | --- | --- |
| 无障碍（Q1） | 初版不设任何无障碍验收项；键盘可操作性只作设计稿既有约定，不验收 | WCAG 2.2 AA、axe-core 零违规、VoiceOver 走查、对比度、各阶段无障碍节 |
| 数值预算（Q2） | 5 个观察值，P4 在本机记录一次、不卡阶段：冷启动到可运行 ≤ 6 s、编辑器击键到绘制 ≤ 50 ms、流式期间击键 ≤ 50 ms、空闲内存 ≤ 800 MB、60 分钟长任务内存增长 ≤ 300 MB | 约 40 个 P50／上限数值、声明容量表、负载剖面、回放 Provider、参考机声明、「失败不得放宽」与修订记录流程；模块数值改回各票正文「默认值」段，不再是验收项 |
| 证据与记录（Q3） | 阶段清单保留（索引各票场景，即测试计划）；每行证据只分「自动测试／手动确认」；结果四值 通过／失败／未验证／不适用；结果写在各阶段清单末尾 | L1–L4 证据层、L3 三次尝试规则、P4 重做人工证据、`runs/` 记录格式 |
| 支持矩阵（Q4） | 3 维：平台（arm64／macOS 27）、Provider 与入口（已验证／未验证）、模型服务路径 | 执行卷、语言、编辑器文件类型、文件恢复对象、文件系统、扩展、签名等维度；行为性内容回各自票 |
| 发行流水线（Q5） | 只做 Tier A：稳定自签名证书「Durio Dev」、`.dev` identifier、随包 Node／Codex 用同一身份签名放进 bundle；升级＝重新构建安装 | Developer ID、公证、staple、DMG、updater、路径 C 的公证相关项、Tier B 预检、App Translocation、每日 75 次公证额度；全部移到 Out of scope「对外分发」 |
| Evals 统计（Q6） | 保留对象划分（完整任务／单次调用）、用例与数据集版本、独立副本、试次与评分分开记录；初版 Evals＝对一组用例跑一个配置、逐试次记结果与费用、两个配置并排看原始数字 | 校准集 ≥ 20 条、一致率 ≥ 80%、κ ≥ 0.6、bootstrap、正式结论 ≥ 10 用例 × 3 试次等全部统计门槛与显著性结论 |

### 分期（Q7、Q13–Q14）

- **P0 骨架（新增）。** Tauri 壳 + Gateway + Pi SDK（控制侧）+ 经中继向 OpenDesign Responses 发一次真实调用 + 该调用的完整 payload 落库并在界面可查 + 一条 shell 命令经宿主执行并回传。不带 Seatbelt、签名、审阅 UI、检查点和任何预算。退出条件：你在 durio 里发一句话，Pi 跑了一条命令，你点开能看到那次请求的原文。
- **P1（18 行）。** 跨模块 6 行：空目录到真实运行；批准／拒绝／取消／过时审批；安装失败、工具缺失、模型 4xx／5xx、断网；开发服务器退出与端口占用；保存历史与追踪查询且缺失不是 0；Gateway 崩溃与强杀后重启。责任票 12 行：票 22 工作台 P1、票 20 任务控制、票 09 非 Git 保护与回退、票 10 生命周期 P1（含撤销后进程树终止）、票 11 Trace P1、票 12 Verification P1、票 15 单路径模型服务、票 08 当期暴露操作的授权与审批、票 07 幂等与重放、票 19「Accepted 后强杀不丢、事件去重、凭证无明文」、票 21 Tier A 部署（双击启动、Keychain／TCC 不重弹）、隔离一行「profile 生效：禁区路径与 loopback 被拒、阳性对照通过」。删除：隔离自检与边界组件场景、五步启动与降级模式行、评测记录留存（Evals 整体在 P3）、受控出口 DNS、签名流水线独立行、WebView 事实行、预算表、无障碍、L3 范围。
- **P2、P3。** 删除隔离数值、签名、无障碍、预算与 L3 行，其余保留；P3 新增「LangGraph 编排层：主协调者图可派发、整合并经 checkpoint 中断恢复」。
- **P4。** 只剩三件事：P1–P3 自动部分在 Tier A 构建上重跑、人工项抽查；5 个观察值记录一次；Tier A 安装验证（双击、首启、Keychain）。

### 隔离（Q8–Q10）

- **Seatbelt 单层（Q8）。** 每个 Run 一份 Seatbelt profile：deny-default 文件规则＋一份禁区路径清单；网络只拒 loopback 与控制 socket、其余放行，开发服务器端口按 Run 放行。删除受控出口（HTTP CONNECT／SOCKS5 代理、DNS fail-closed、私网段与 CGNAT 判定、逐跳重定向、ADR 0004）。代价：票 08 原选的「内网默认阻止」初版不兑现（Seatbelt 不支持按网段拒绝）。
- **删除别名检测、禁区分层与每 Run 自检（Q9）。** 全部别名扫描及预算删除；一级／二级禁区合并为一份拒绝路径清单；隔离自检只在应用启动时跑一次阳性／阴性对照。边界外主体植入的 hardlink 别名为已知残余，ADR 0002 一句话记录；不再做 hardlink 绕过类原型。
- **模型中继保留并收缩（Q10）。** 定义为「本机转发代理：注入凭证、记录请求与响应」；所有 Provider（含控制侧 Pi SDK）的模型调用一律经它，作为 Trace 唯一采集点；每 Run 一次性 token 认证。删除对端 designated requirement 核验与 Codex 非模型端点按用途授权。Pi SDK 能否改写 base URL 走中继为待验证项，进 P0。

### LangGraph（Q11、Q15）

恢复原始需求的分工：Pi SDK／Codex 执行 Coding 任务；LangGraph.js 只在 P3 作为多 Agent 编排层，票 14 的主协调者循环（计划、派发、整合）实现为带 SQLite checkpoint 的图，Pi／Codex 的 Run 是图节点，单 Agent 的 Run 不经过它。票 07 Q1 的「平级 Provider」据此修订，支持矩阵删除「LangGraph Provider」行。验证放在 P3 的第一张原型票（最小图：主协调者两节点 + 一个 Pi Run 节点 + SQLite checkpoint，验证派发、整合、中断后恢复）；P0–P2 不碰 LangGraph。代价：若 P3 才发现不合适，票 14 要返工。

### 记录与清理（Q12、Q16–Q20）

- 基线：收口前本地 commit `8f35b97`（2026-11-01，不推送）；收口改动逐轮提交。
- 载体：本票为唯一正文；受影响票各加一行指针；地图 Decisions-so-far 加一条，Out of scope 加对外分发、内网默认阻止、别名检测与按 inode 强制、无障碍验收、LangGraph 作为单 Agent Provider 等条目。
- 清理原则：票 25 与 ADR 0002 各保留一段末尾「历史」；其余票、地图 Notes、支持矩阵、budgets 一律只留现行结论；ADR 0004 置 superseded，ADR 0003 改写去掉 Developer ID 与 updater；GLOSSARY 删除失效术语（受控出口、别名检测、一级／二级禁区、证据层、参考机、负载剖面、发行构建等），「支持矩阵」定义改为三维；「Not yet specified」改写为真实雾区。
- 交接：`docs/handoff/implementation-start.md`（不超过两页）：技术栈与进程拓扑、P0 退出条件、P1 清单位置、每个契约在哪张票、已知待验证项。
- 研究报告：10 份只在 `~/.codex/worktrees/durio-wayfinder-*` 的报告复制进 `docs/research/`，票内 pointer 改指主工作树；工作树留给用户处理。
- Git 模块：新开讨论票 [Git 操作面：状态、Diff、Commit、Branch、冲突检测与辅助解决的产品行为](41-git-operations-surface.md)（P2，不超过 10 问，留在前沿待用户显式启动）。

### 收口后与原始需求的对照

| 原始需求条目 | 收口后状态 |
| --- | --- |
| 第 6 项「不可信代码隔离执行」 | Seatbelt 单层＋执行监督器＋模型中继；与 Codex／Claude Code 同级；内网放行、别名残余已披露 |
| 架构段「LangGraph.js 编排复杂工作流与多 Agent」 | 恢复为 P3 多 Agent 编排层；不是单 Agent 的 Provider |
| 架构段「Pi Agent SDK 执行 Coding 任务」「兼容 Pi RPC、Codex App Server」 | 不变（票 07）；P0 先验证 Pi SDK 经中继 |
| 「evals、trace 能够追踪…每个输入参数、prompt、request 和回复都能查询得到」 | Trace 契约不变（票 11），采集点＝模型中继；Evals 保留对象与记录，去掉统计门槛 |
| 第 4 项 Git | 检查点／回退／记录在票 09，识别与界面在票 22，操作面补票 41 |
| 原文没有的：无障碍、性能预算、对外分发 | 分别删除、缩为 5 个观察值、只做 Tier A |
| 「初版暂时先只支持 macOS」 | 不变；仅 arm64／macOS 27 为用户自选 |

### 受影响的文件

票 02／07／08／11／13／14／15／21／22／25／32／33（改写或加指针）、票 09／10／12／16／18／19（默认值段）、票 29／28／31（指针）、票 04／05／06／10–16／24（研究报告 pointer 改指主工作树）；`map.md`、`README.md`、`SYNC.md`；`docs/acceptance/`（重写）；`docs/adr/0002`／`0003`／`0004`；`GLOSSARY.md`；`docs/handoff/implementation-start.md`；`docs/research/` 新增 10 份报告。

## Comments

- 2026-11-01：由审计会话创建并同场解决（HITL：用户两轮 Q1–Q20 全部按推荐）。基线 commit `8f35b97` 在收口前；收口改动在后续 commit。远端：创建票后发布 Answer 为 resolution comment 并关闭；同步时限速（见 SYNC 收口补充）。
