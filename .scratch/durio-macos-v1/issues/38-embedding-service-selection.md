# 远端 embedding 服务选哪家、以何种准入条件进入 P3 语义检索？

ID: 38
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

前置：无。输入：[远端 embedding 服务与接口候选能否满足代码外发、费用与 Trace 要求？](26-embedding-service-research.md)（OpenAI／Voyage／Gemini／Cohere／Mistral 的代码专用模型、用量字段、单请求上限、批处理折扣、零保留与训练默认及重试语义；Responses／订阅与 OpenDesign 未见 embedding 能力）。本票可等到 P3 准备期再处理。

## Question

代码智能票把语义检索定为 P3 的 Core 能力、按 Workspace 默认关闭、开启即显式代码外发授权；模型服务票确定初版只用 OpenDesign 订阅／Responses 且本地模型不在范围，而研究票 26 确认该路径没有 embedding 能力。因此 P3 语义检索需要一家独立的远端 embedding 服务配置，至今未选型。

本票决定：选哪家服务与模型作为初版唯一准入的语义检索来源（或先准入两家供用户选择）；准入条件（零保留／不用于训练的账户设置如何核实、费用与批处理口径、单请求与速率限额如何落到质量票的容量与并发之内、重试语义如何接入模型服务票的有界重试、Trace 记录 embedding 调用的最小内容）；代码外发授权对话必须披露的事实（服务商、数据保留声明、发送范围）；以及多项研究中「待在账户复核」的限额由谁在何时核实。本票不执行真实 embedding 调用，不读取凭证。

相关上下文：

- [代码库智能的语言覆盖、索引一致性与检索质量如何验收？](17-codebase-intelligence.md)
- [模型服务配置、路由和能力差异如何对用户保持一致？](15-model-services.md)
- [完整请求可查与准确 Token／成本归属的契约是什么？](11-trace-and-usage.md)
- 研究报告：`docs/research/embedding-services-reference.md`（主工作树，未提交／未推送）

## Answer

2026-11-01，本票关闭出范围，不选型、不设准入条件。用户于 2026-11-01 在票 38 讨论中回顾原始需求后裁定：整个 Codebase Intelligence 模块（原始需求第 8 项）不进入 macOS 初版，初版 Core 由 14 个降为 13 个。语义检索随模块一并移出，初版不再需要任何远端 embedding 服务配置。本会话第一轮待裁定清单 Q1–Q12（见 Comments）未经用户裁定，仅作历史记录。

连带修订（同日完成，均为本地、待同步）：票 [02](02-scope-and-stages.md#answer) 追加范围修订；票 17／26／27／37 追加归档评论，决议不再是初版依据；ADR 0005 置为 superseded；`docs/acceptance/` 删除代码智能条目（支持矩阵 ⑥、P2／P3 阶段清单、预算行）并记修订记录；GLOSSARY 移除代码智能术语；票 12／19／22／23 追加澄清评论。研究报告 `docs/research/embedding-services-reference.md`、`docs/research/code-intelligence-engines-reference.md` 与原型 37 资产保留为资料。

Agent 的读文件、grep 等按需工具属于 Agent Runtime，不受影响。将来若重新引入代码智能或语义检索，以新的规划工作处理，不恢复本票。

## Comments

- 2026-11-01：由质量票 23 结案时创建，承接研究票 26「未选型」的后续决策；`GitHub: none`，远端创建待同步。
- 2026-11-01：本会话认领，HITL 第一轮待用户裁定清单（依据：票 26 答案与 `docs/research/embedding-services-reference.md`；票 15／11／17／19／23 既定契约不重开）：
  - Q1 选型：初版唯一准入 Voyage `POST /v1/embeddings` + `voyage-code-4`；Mistral `codestral-embed`、OpenAI `text-embedding-3-*` 不准入，记为后续候选。
  - Q2 固定参数：`output_dimension` 1024、`input_type` document／query、`truncation=false`、`output_dtype` float；超长块标「未索引」入覆盖说明；换任一参数或模型即全量重嵌并重新授权。
  - Q3 只用同步接口，Voyage Batch 与 Files 不进初版。
  - Q4 账户数据政策：准入条件为用户在服务配置上勾选「已由组织 Admin 完成 opt-out（zero-day retention）」声明，记录时间与 ToS 版本；未声明不得开启语义检索；免费额度不作准入前提。
  - Q5 费用口径：首次估算＝本地近似 token × 0.12 USD/1M（价格来源与抓取日期入 Trace），实际以响应 `usage.total_tokens` 为 reported，两者分列；查询端同样计费。
  - Q6 容量：索引作业并发 ≤ 2 个 ModelRequest（计入全局 8）；单请求 ≤ 1000 条且 ≤ 120K token（code-4 上限待核实前取最保守值）；不做本地 TPM 记账。
  - Q7 重试：embedding 调用声明为无副作用幂等；429／500／502／503／504／连接失败按票 23 数值有界重试；400 批量过大不重试而由分块器收缩后另起 ModelRequest；401／403 置配置为「失效」并暂停作业；作业本身可暂停／取消，无整体 deadline。
  - Q8 Trace 最小内容：用途（索引／查询）、服务配置与端点＋模型＋参数、块引用（路径、版本标识、范围、哈希）、请求正文以内容寻址 Blob 附件保存、回复只存 usage／维度／条数／状态不存向量；索引批次归属 Project，查询 embedding 归属触发它的 Run 工具调用。
  - Q9 外发授权对话披露：服务商＋模型＋端点、厂商文档的数据政策声明与用户声明状态、发送范围（纳入／排除／秘密规则／受限文件数）、费用估算或「无法估算」、后续增量与查询自动外发、关闭后的后果。
  - Q10 待核实项：结案时新开 task 票（HITL）在 P3 准备期于用户 Voyage 账户核实 code-4 单请求 token 上限、免费额度矛盾、opt-out 后保留表述；受控最小调用须另行授权；支持矩阵先记「待验证」。
  - Q11 不准入 OpenAI 兼容 embedding 协议与自定义 Base URL；adapter 只对该端点＋模型组合准入。
  - Q12 以 ADR 0006 记录选型；GLOSSARY 新增「数据政策声明」。
- 2026-11-01：用户询问为何需要 embedding，回顾票 17／15／26 链条后表示代码库智能可以不做；经确认原始需求第 8 项含该模块，用户在「只砍语义检索／砍 P3 高级代码智能／整个模块不做」三档中选 3。本票关闭出范围，上述 Q1–Q12 未裁定。连带修订见 Answer。远端：待创建票后直接关闭并发布出范围说明。
