# 远端 embedding 服务与接口候选能否满足代码外发、费用与 Trace 要求？

ID: 26
Type: research
Status: resolved
Assignee: none
Blocked by: 17
Parent: 01
GitHub: none
GitHub last known: none
Sync: pending
Updated: 2026-10-31

地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)。本票由 [代码库智能的语言覆盖、索引一致性与检索质量如何验收？](17-codebase-intelligence.md#answer) 的语义检索与代码外发决议新建；同步动作见 [同步清单](../SYNC.md)。

前置：[代码库智能的语言覆盖、索引一致性与检索质量如何验收？](17-codebase-intelligence.md)（已解决）。相关：[模型服务配置、路由和能力差异如何对用户保持一致？](15-model-services.md#answer)、[完整请求可查与准确 Token／成本归属的契约是什么？](11-trace-and-usage.md#answer)、[权限、隔离和敏感信息保护的可执行边界如何定义？](08-security-boundaries.md#answer)。

## Question

代码库智能决议已确定：初版不接入本地模型；语义检索须绑定一项具备 embedding 能力的远端模型服务配置，按 Workspace 默认关闭，开启即显式代码外发授权；每批 embedding 调用是独立 ModelRequest，带系统来源、完整 Trace 与用量；只对变更块增量重算；OpenDesign 订阅／OpenAI Responses 是生成主路径，不证明支持 embedding。

请以第一方资料（官方 API 文档、价格页、数据使用／保留政策、模型说明）为准，比较主要候选远端 embedding 服务，给出事实清单与对比表，不替用户选型：

1. 是否提供面向代码的 embedding 模型；推荐模型、维度选项、单条输入 token／字符上限、单请求批量上限、速率限制。
2. 实际接口形态：路径、请求／响应字段、是否返回用量字段（供 Trace／用量采集）、错误与重试语义、是否有离线批处理端点。
3. 价格口径（按 token 还是按请求）、批处理折扣，以及增量重算的费用含义。
4. 数据保留与训练用途政策：默认保留期、零保留／不用于训练的选项及其前提（企业条款、特定端点、区域）；这些决定代码外发是否可接受。
5. OpenDesign 订阅／OpenAI Responses 路径是否提供 embedding 能力（预期不提供，需要证据或明确“未找到”）。
6. 候选的已知事实、对 durio 的建议、待验证差异分别记录；每条标注来源、版本或页面日期、查阅日期与适用限制。

报告放入仓库研究目录（沿用 `docs/research/` 现有约定），本票记录 context pointer 与未提交／未推送状态。不发起付费请求、不读取凭证明文、不选型、不替代 HITL 决策。

## Answer

研究日期：2026-10-31（第一方资料抓取于 UTC 10:50–11:10）。详细事实、对比表、来源与适用限制见 [远端 embedding 服务参考](../../../docs/research/embedding-services-reference.md)。以下为事实层面的核心结论：

1. **代码 embedding 模型：**Voyage 有 `voyage-code-4`（32K 上下文，维度 256–2048）；Mistral 有 `codestral-embed`（8k 上下文，默认 1536 维、最大 3072 维）。OpenAI、Gemini、Cohere 都没有代码专用模型：Gemini 通过 `CODE_RETRIEVAL_QUERY` 或 `task: code retrieval` 前缀支持代码检索，OpenAI 只在示例里用通用模型做代码搜索。Anthropic 官方说明不提供 embedding 模型。
2. **用量字段：**五家都在响应里返回 token 用量。OpenAI 为 `usage.prompt_tokens/total_tokens`；Voyage 只有 `usage.total_tokens`；Gemini 为 `usageMetadata.promptTokenCount`；Cohere 为 `meta.billed_units.input_tokens`，schema 标为 optional；Mistral 的 `usage` 在 schema 中为 required。Gemini 和 Cohere 的字段不是必有，缺失时只能记为未知。
3. **单请求上限：**OpenAI 单条 8192 token、每请求 ≤2048 条且合计 ≤300K token；Voyage 每请求 ≤1000 条，总 token 依模型 120K–1M；Cohere 每请求 ≤96 条；Gemini 的 `batchEmbedContents` 条数上限、Mistral 的单请求上限，第一方文档均未写明。
4. **计价与批处理：**五家都按输入 token 计价。离线批处理折扣：OpenAI、Gemini、Mistral 五折，Voyage 便宜 33%；Cohere Embed Jobs 文档称只兼容 v3 模型，折扣未找到。增量重算的费用约等于变更块 token×单价；换模型、维度或任务前缀须全量重嵌，例如 Gemini 001 与 2 的向量空间不兼容。
5. **零保留选项：**OpenAI 的 ZDR 需审批，`/v1/embeddings` 可用，`/v1/batches` 不在范围内；Voyage 在 opt-out 后为“zero-day retention”，前提是绑定支付方式且由组织 Admin 操作；Cohere 的 ZDR 只对企业客户开放并需申请；Mistral 的 ZDR 需付费计划并申请，覆盖 `/v1/embeddings`，不覆盖批处理文件；Gemini Developer API 没有自助 ZDR，文档建议需要保证零保留时改用 Vertex AI。批处理折扣与零保留常常不能兼得。
6. **训练用途与默认保留：**OpenAI API 默认不训练，滥用监控日志最长保留 30 天。Voyage 未 opt-out 时 ToS 授权用于训练。Gemini 付费服务不训练，但免费额度的数据会用于改进产品并可能被人工审阅。Cohere 的 SaaS 日志 30 天后删除，训练开关可在 dashboard 关闭。Mistral 的 Studio 免费模式可能用于训练，付费 API 的默认值与保留期待核实。
7. **Responses／订阅路径：**OpenAI 模型页将 `text-embedding-3-*` 在 `v1/responses` 下标为 Not supported；Responses 参考中的 embedding 字样只是 file_search 的排序权重。Codex 文档写明通用 API 调用应使用 Platform API key，未找到订阅提供 embedding 的证据。OpenDesign Cloud API 只列出 Chat Completions、Responses、Messages 三种格式及文本模型，未找到 embedding 能力。
8. **重试语义：**各家都把 429（限流类）和 5xx 视为可退避重试；OpenAI 的配额、账单、花费上限类 429 以及 Gemini、Cohere 的 402 需要用户处理，不应重试。

### 研究资产与状态

- 报告：`docs/research/embedding-services-reference.md`。
- Context pointer：工作树 `/Users/nineofour/Durio-desktop`，branch `main`，**未提交／未推送**。下载的原始页面在会话临时目录，不是仓库资产。
- Grok CLI 交叉核对：执行了一次 `grok-4.7` / `xhigh` 调用，输出报告的实际模型为 `grok-4.7-build`，推理强度无法从输出确认；采纳的点均已对照第一方原文复核。
- 待核实：
  - Voyage：`voyage-code-4` 的单请求 token 上限；`voyage-code-3` 免费额度在页面内自相矛盾；未 opt-out 时的保留期。
  - Gemini：`batchEmbedContents` 的条数上限；embedding 模型的 RPM/TPM；付费日志的保留天数。Vertex AI 未调研。
  - Cohere：embed-v4.0 单价；Embed Jobs 对 v4/v5 的兼容性和折扣；训练开关的默认值。
  - Mistral：单请求上限；单批上限，文档中 1M 与 100,000 两说并存；付费 API 训练默认值与保留期。
  - 其他：Bedrock、Azure 等厂商未纳入。所有限额和价格来自滚动文档，接入前需在账户中复核。

本票只完成资料研究，不选型，也不表示产品已实现或通过验收。

## Comments

- 2026-10-31：由代码库智能票决议新建（本地编号 26，`GitHub: none`）；同会话启动后台研究子代理（调用 `research` 技能），票据按启动即认领处理。
- 2026-10-31：后台研究子代理完成资料研究，报告见 docs/research/embedding-services-reference.md（未提交／未推送）；Gemini batchEmbedContents 条数与 embedding 速率、Cohere v4 单价与 Embed Jobs 兼容性、Mistral 单请求上限与付费 API 默认保留／训练、Voyage 未 opt-out 保留期等未能从第一方资料核实，Vertex AI 等其他厂商未调研。
- 2026-11-01：**模块出范围。**用户于 2026-11-01 在票 38 讨论中回顾原始需求后裁定：整个 Codebase Intelligence 模块（原始需求第 8 项）不进入 macOS 初版，初版 Core 由 14 个降为 13 个（见[票 02 范围修订](02-scope-and-stages.md#answer) 与[票 38](38-embedding-service-selection.md#answer)）。本票保持 resolved，决议归档，不再是初版契约或验收依据；研究／原型资产保留为资料。远端：发布结论后追加出范围评论。
