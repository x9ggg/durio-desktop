# 远端 embedding 服务参考：接口、用量、费用与数据政策的第一方事实

调查日期：2026-10-31（UTC 10:50–11:10 抓取；Asia/Shanghai 当日）。供 [远端 embedding 服务与接口候选能否满足代码外发、费用与 Trace 要求？](../../.scratch/durio-macos-v1/issues/26-embedding-service-research.md) 使用。本文只整理资料，**不选型**，不构成 durio 的产品决议、支持矩阵或准入结论；没有发起任何付费或需要凭证的请求，也没有读取凭证。

存放说明：本文写在主工作树 `/Users/nineofour/Durio-desktop` 的 `docs/research/`（branch `main`），**未提交、未推送**。下载的原始页面放在会话临时目录 `/private/tmp/claude-501/-Users-nineofour-Durio-desktop/bed9dc3b-489d-4469-969e-8e3955c6144d/scratchpad/dl/`（各子目录有 MANIFEST.txt，记录 URL 和抓取时间）。它们不是仓库资产，会随会话清理。

## 基线与证据等级

| 对象 | 本次基线（页面自带版本／日期） | 获取方式与限制 |
| --- | --- | --- |
| OpenAI API | `developers.openai.com/api/docs/*.md` 和 `/api/reference/resources/embeddings.md`，滚动文档，无页面日期 | 已下载：embeddings 指南、API 参考、模型页 text-embedding-3-small/large、pricing、batch、your-data、rate-limits、error-codes、Responses 参考；`platform.openai.com/docs/api-reference` 与 `openai.com/api/pricing` 返回 403，以 developers 站 Markdown 版本为准 |
| Codex / ChatGPT 订阅 | `learn.chatgpt.com/docs/auth.md`，`developers.openai.com/codex/llms.txt`，滚动 | 只读了认证页和索引 |
| OpenDesign | `open-design.ai/help/cloud-api/`（英文）与 `/zh/help/cloud-api/`、`/zh/help/billing/`，滚动 | HTML 提取正文；没有登录账户 |
| Voyage AI | `docs.voyageai.com/*.md`：Text Embeddings（updatedAt 2026-08-10）、API 参考（2025-12-10）、Pricing（2026-09-29）、Rate Limits（2026-08-26）、Batch（2026-08-03）、Error Codes（2025-09-12）、FAQ（2026-10-30）；`voyageai.com/tos`（Last Updated October 29, 2026） | Markdown 原文 |
| Google Gemini API（Developer API，非 Vertex） | `ai.google.dev/*.md.txt`：embeddings 指南（模型表显示 gemini-embedding-2 “Latest update April 2026”）、API 参考 embeddings、pricing、rate-limits、batch-api、zdr、logs-policy、troubleshooting；Gemini API Additional Terms（Last updated 2026-04-28 UTC） | Markdown 原文；Vertex AI 页面本次未读 |
| Cohere | `docs.cohere.com/*.md`（v2）：Embed API、Embed 模型页、rate-limits、embed-jobs、errors、FAQ、pricing 说明；`cohere.com/enterprise-data-commitments`（由 `/data-usage-policy` 重定向）；`cohere.com/blog/embed-5`（Sep 30, 2026） | `cohere.com/pricing` 的静态 HTML 没有按 token 的 Embed 价格（推测由 JS 渲染），价格取自官方博客 |
| Mistral | `docs.mistral.ai/*.md`：code embeddings、模型卡 codestral-embed / mistral-embed、API pricing、batch-processing、zero-data-retention、error-glossary、usage-limits、known-limitations；`docs.mistral.ai/openapi.yaml`（info.version 1.0.0）；`legal.mistral.ai` Commercial Terms（Effective September 25, 2026）、Additional Terms（同日）、DPA（Effective July 27, 2026）；Help Center 两篇训练相关文章（其中一篇标 September 3, 2026） | Markdown／OpenAPI 原文；条款页为 HTML 提取 |
| Anthropic | `platform.claude.com/docs/en/build-with-claude/embeddings.md`，滚动 | Markdown 原文 |

证据标记：**事实**＝本次读到的第一方原文；**推论**＝根据事实为 durio 做的推断；**待核实**＝没有读到第一方原文，或者 Grok 有说法但本次没能对照原文确认，讨论中只能作为假设。

**Grok CLI 使用记录：**执行了一次单轮调用：`grok -p … --model grok-4.7 --reasoning-effort xhigh --output-format json`（grok 1.0.70）。JSON 输出的 `modelUsage` 报告实际模型为 **`grok-4.7-build`**，共 2 次模型调用，CLI 自报费用 1.207 美元（由 Grok 账户计费，不是本研究对任何 embedding 服务发出的请求）。**输出里没有回显推理强度，`xhigh` 是否生效无法确认。**Grok 的回答只当作线索：凡是被采纳的点都已回到第一方页面核对（Cohere Embed 5 价格、Gemini 批处理 enqueued token、OpenAI 批价无单列、Voyage 默认保留期未写明）。Grok 称 Mistral 条款写有“30 rolling days”的滥用监控保留期，但本次抓取的 Commercial Terms、Additional Terms 和 DPA 都没有这句话，所以列为**待核实**。

## 一、总对比表（事实，细节和来源见各节）

| 项目 | OpenAI | Voyage AI | Google Gemini API | Cohere | Mistral |
| --- | --- | --- | --- | --- | --- |
| 面向代码的模型 | 无代码专用模型；指南用 `text-embedding-3-small` 演示代码搜索 | **有**：`voyage-code-4`（现行表）、`voyage-code-3`（旧表） | 无代码专用模型；`gemini-embedding-001` 有 `CODE_RETRIEVAL_QUERY` 任务类型，`gemini-embedding-2` 用 `task: code retrieval` 提示前缀 | **未找到**代码专用模型（Embed 5 / v4 为通用多模态） | **有**：`codestral-embed`（`codestral-embed-2505`） |
| 维度 | 3-small 默认 1536，3-large 默认 3072；`dimensions` 可缩短 | 1024 默认，可选 256/512/2048 | 128–3072，推荐 768/1536/3072 | Embed 5：256–2048（默认 2048）；v4：256/512/1024/1536（默认 1536） | codestral-embed 默认 1536，最大 3072 |
| 单条输入上限 | 8192 token | 32,000 token | gemini-embedding-2：8,192；001：2,048 | Embed 5 / v4：128k | 模型卡写 8k |
| 单请求批量上限 | ≤2048 条，合计 ≤300,000 token | ≤1,000 条；总 token 视模型而定，120K–1M | `batchEmbedContents` 条数上限**未找到** | ≤96 条 | **未找到**（OpenAPI 中无限制） |
| 速率限制 | 按 tier，例如 Build 级 5,000 RPM / 1M TPM | 基础 2000 RPM；code-4 8M TPM；按支付额升 tier | 按项目和 tier，具体数值只在 AI Studio 显示 | Embed 2,000 inputs/min（试用＝生产） | 只在 Admin 控制台显示 |
| 用量字段 | `usage.prompt_tokens`、`total_tokens` | `usage.total_tokens` | `usageMetadata.promptTokenCount`（及按模态的明细） | `meta.billed_units.input_tokens`、`meta.tokens.input_tokens`（schema 标为 optional） | `usage.prompt_tokens/total_tokens`（schema 标为 required） |
| 离线批处理 | Batch API，24h 窗口，五折 | Batch API，12h 窗口，便宜 33% | Batch API（`asyncBatchEmbedContent` / `batches.create_embeddings`），五折 | Embed Jobs（文档写**只兼容 v3.0 模型**），折扣未找到 | Batch API，五折，默认 24h |
| 标准价（USD/1M token） | 3-small 0.02；3-large 0.13 | code-4 0.12；4-lite 0.02；部分模型首 200M token 免费 | gemini-embedding-2 文本 0.20；001 为 0.15 | Embed 5 Pro 0.12、Fast 0.08（来自博客） | codestral-embed 0.15；mistral-embed 0.10 |
| 默认训练用途 | API 数据默认不训练 | **默认可用于训练**（ToS §3(iii)），可 opt-out | 付费服务不训练；**免费额度会用于改进产品，并可能经人工审阅** | 有训练 opt-out 开关；默认状态未明写 | 付费 API 由条款约束；Studio 免费模式“may use your data”，有 opt-out |
| 默认保留 | 滥用监控日志最长 30 天 | 未写明（opt-out 后“处理后立即删除”） | 付费：滥用监控“limited period” | 日志 30 天后自动删除 | **待核实** |
| 零保留 | ZDR／MAM 需申请审批；`/v1/embeddings` 可 ZDR，`/v1/batches` 不可 | opt-out 即“zero-day retention”（需绑定支付方式、组织 Admin） | 文档建议需要保证 ZDR 时改用 Vertex AI | ZDR 只面向企业客户，需申请 | ZDR 需付费并申请，`/v1/embeddings` 在范围内；批处理文件不在范围内 |

## 二、各候选的事实清单

### OpenAI（API 平台）

1. **模型和上限。**`EmbeddingModel` 枚举为 `text-embedding-ada-002`、`text-embedding-3-small`、`text-embedding-3-large`。单个输入不得超过 8192 token，数组最多 2048 项，单请求所有输入合计不超过 300,000 token；`dimensions` 只在 text-embedding-3 及更新模型上可用（minimum 1）；`encoding_format` 为 `float`／`base64`；可选 `user`。[oa-ref]
   默认维度：3-small 为 1536，3-large 为 3072。指南把 code search 作为用例之一，示例用 `text-embedding-3-small` 索引 Python 函数；**没有代码专用模型**。[oa-guide]
2. **接口形态。**`POST https://api.openai.com/v1/embeddings`；响应 `{data[{embedding,index,object}], model, object:"list", usage{prompt_tokens,total_tokens}}`。[oa-ref]
3. **速率限制（text-embedding-3-small 模型页）。**Free：100 RPM / 2,000 RPD / 40,000 TPM；Build：5,000 RPM / 1,000,000 TPM / 批处理队列 20,000,000；Launch：10,000 RPM / 5,000,000 TPM；Grow：10,000 RPM / 10,000,000 TPM。限额随 usage tier 自动提高。[oa-te3s]
   响应头包括 `x-ratelimit-limit/remaining/reset-requests|tokens` 和项目级 token 头；`Retry-After` 可能出现在临时限流引起的 429 和模型过载引起的 503 上，原文说它“does not mean that quota, billing, or other errors that require user action can be resolved by retrying”。[oa-rl]
4. **错误语义。**429 分为多种：`credit_balance_exhausted`、`organization_spend_limit_exceeded`、`project_spend_limit_exceeded`、`organization_usage_limit_exceeded`（这些需要用户处理），以及“Rate limit reached for requests”和 `slow_down`（这两种可按 Retry-After 退避）；500 在短暂等待后重试；503 `server_is_overloaded` 按 Retry-After 重试。[oa-err]
5. **离线批处理。**Batch API 支持 `/v1/embeddings`，相对同步 API 便宜 50%，`completion_window` 目前只能是 `24h`；单批最多 50,000 个请求、输入文件 200 MB，**embeddings 批次在所有请求合计还限 50,000 个 embedding 输入**；过期后未完成的请求取消，已完成部分照常计费，错误码为 `batch_expired`。[oa-batch]
6. **价格。**按输入 token 计费：3-small 0.02、3-large 0.13、ada-002 0.10 美元／1M token（Specialized models · Standard 表）。pricing 页的 Batch 表**没有单独的 embedding 行**，折扣只能依据 Batch 指南里的通用“50% cost discount”。区域处理（data residency）端点对 2026-03-05 及以后发布、符合资格的模型加价 10%。[oa-pricing]、[oa-batch]
7. **数据政策。**自 2023-03-01 起，API 数据默认不用于训练，除非用户主动选择加入。滥用监控日志默认对所有 API 功能生成，最长保留 30 天（法律要求或防止伤害时可更长）。Zero Data Retention 和 Modified Abuse Monitoring 都需要 OpenAI 事先批准并接受附加要求，可以按组织或项目设置。端点表中，`/v1/embeddings`：训练 No、滥用监控 30 天、应用状态 None、**ZDR eligible: Yes**；`/v1/batches` 与 `/v1/files`：应用状态 Until deleted、**ZDR eligible: No**。`/v1/embeddings` 在 US、EU、UAE 等区域支持数据驻留。[oa-data]

### Voyage AI（MongoDB）

1. **模型。**现行表中有 `voyage-code-4`：“Optimized for **code** retrieval and coding agent use cases”，32,000 token 上下文，维度 1024（默认）/256/512/2048。旧表有 `voyage-code-3`。4 系列（4-large / 4 / 4-lite）的 embedding 互相兼容。[vo-emb]
2. **接口形态。**`POST https://api.voyageai.com/v1/embeddings`，必填 `input` 和 `model`；可选 `input_type`（null/query/document，设置后会自动加提示词）、`truncation`（默认 true，设为 false 时超长报错）、`output_dimension`、`output_dtype`（float/int8/uint8/binary/ubinary）、`encoding_format`（null/base64）。响应带 `usage.total_tokens`，4XX 错误体为 `{detail}`。[vo-ref]
3. **单请求上限。**列表最多 1,000 条；总 token 上限：4-lite / 3.5-lite 为 1M，4 / 3.5 / 2 为 320K，4-large / 3-large / code-3 等为 120K。[vo-ref]、[vo-emb]
   **待核实：**API 参考（2025-12-10）和指南的总 token 列表都**没有列出 `voyage-code-4`**。
4. **速率限制。**Tier 1（绑定支付方式）：`voyage-4`/`voyage-code-4`/`voyage-3.5` 为 8M TPM、2000 RPM；`voyage-code-3` 为 3M TPM、2000 RPM。Tier 2（已付 ≥100 美元）为 Tier 1 的 2 倍，Tier 3（≥1000 美元）为 3 倍。组织 Admin 可以设置项目级限额。超限返回 429，文档建议指数退避。[vo-rl]
5. **错误语义。**400（JSON 无效、参数错误、批量过大、批内 token 超限、单条超出上下文）、401、403（IP 被禁）、429、500（短暂等待后重试）、502/503/504（流量高，短暂等待后重试）。[vo-err]
6. **离线批处理。**支持 `/v1/embeddings`、`/v1/contextualizedembeddings`、`/v1/rerank`；完成窗口 12 小时；每批最多 100K 个输入；组织在途批次不超过 100 个、合计 1B token；超时未完成的部分不计费；输出行带 `usage.total_tokens`。Files API 中的文件保留 30 天后自动删除，存储费 0.05 美元／GB／月。[vo-batch]、[vo-pricing]
7. **价格。**按 token 计费。现行价（USD/1M）：voyage-4-large 0.12、voyage-4 0.06、voyage-4-lite 0.02、voyage-context-4 0.12、voyage-code-4 0.12，以上模型每个账户免费 200M token。Batch 便宜 33%，**免费额度不适用于 Batch**。旧模型表里 `voyage-code-3` 为 0.18 且不送免费 token，但同页正文又把 `voyage-code-3` 列为可用 200M 免费额度的模型，**页面内部矛盾，待核实**。[vo-pricing]
8. **数据政策。**ToS（Last Updated October 29, 2026）§3：除非 opt out，客户授予 Voyage 使用 Customer Content 的许可，其中 (iii) 包括“to train, improve, and otherwise further develop the Service”。opt out 只对之后提交的内容生效，原文为“will be immediately deleted by Voyage AI after it is processed for you”；opt out 之前提交的数据仍受 §3(iii) 约束；opt out 后免费额度“may be automatically void”。opt out 需要绑定支付方式；FAQ 写明还需组织 Admin 身份，在 dashboard 的 Terms of Service 页切换，且“won’t be able to opt-in again in the dashboard”。FAQ 称 opt out 后为“zero-day retention”。[vo-tos]、[vo-faq]
   **待核实：**未 opt out 时的保留期没有写明。

### Google Gemini API（Developer API）

1. **模型。**`gemini-embedding-2`（多模态：文本、图像、音频、视频、PDF；输入上限 8,192 token；维度 128–3072，推荐 768/1536/3072；截断后的维度会自动归一化；April 2026）。`gemini-embedding-001`（纯文本；输入上限 2,048 token；June 2025）。两者 embedding 空间**不兼容**，换模型必须全部重新嵌入。[gm-emb]
   代码检索方面，001 的 `task_type` 有 `CODE_RETRIEVAL_QUERY`（查询端），被检索的代码块用 `RETRIEVAL_DOCUMENT`；embedding-2 不支持 `task_type`，改用 `task: code retrieval | query: …` 前缀。**没有代码专用模型。**[gm-emb]
2. **接口形态。**`POST https://generativelanguage.googleapis.com/v1beta/{model=models/*}:embedContent`、`…:batchEmbedContents`（`requests[]` 里的 model 必须与外层一致）、`…:asyncBatchEmbedContent`（异步批处理）；认证头示例为 `x-goog-api-key`。`EmbedContentResponse` 和 `BatchEmbedContentsResponse` 都带 `usageMetadata{promptTokenCount, promptTokenDetails[]}`；`EmbedContentConfig.autoTruncate` 控制是否静默截断。[gm-api]
   embedding-2 在一个请求里放多个输入时，会**聚合成一个 embedding**；要得到多个独立向量，须把每个输入包成独立的 Content，或使用 Batch API。[gm-emb]
   **待核实：**`batchEmbedContents` 单次的条数上限，参考页没有写。
3. **速率限制。**限制按项目而非按 API key 计；RPD 在太平洋时间午夜重置。tier：Free／Tier 1（绑定计费账户）／Tier 2（已付 100 美元且首付后满 3 天）／Tier 3（已付 1,000 美元且满 30 天）；另有按 10 分钟计的花费上限。各模型的 RPM/TPM **只在 AI Studio 中显示**，原文“Specified rate limits are not guaranteed”。批处理：并发批次 100、输入文件 2GB、存储 20GB；“Gemini Embedding”的 Batch enqueued tokens 为 Tier 1 500,000、Tier 2 5,000,000、Tier 3 10,000,000。[gm-rl]
4. **错误和重试。**对 429 `RESOURCE_EXHAUSTED`、503 `UNAVAILABLE`、408 和 5xx 用指数退避加抖动，并设最大重试次数；400/402/403 不重试（402 对应预付额度耗尽）。官方 SDK 默认自带重试。[gm-trouble]
5. **价格。**gemini-embedding-2 文本 0.20 美元／1M token（Batch 0.10）；001 为 0.15（Batch 0.075）；免费层“Free of charge”，**免费层不能用 Batch**。Batch 为标准价的 50%，目标周转时间 24 小时。[gm-pricing]、[gm-batch]
6. **数据政策。**Additional Terms（2026-04-28）：**Unpaid Services**（包括 Gemini API 的免费额度）中，内容会用于“provide, improve, and develop Google products … and machine learning technologies”，并可能由人工审阅，条款写明“Do not submit sensitive, confidential, or personal information”。**Paid Services** 指通过关联了有效计费账户的 Cloud 项目调用 Gemini API：不用于改进产品，但“logs prompts and responses for a limited period of time, solely for detecting and preventing violations of the Prohibited Use Policy”，数据可能在 Google 设施所在的任何国家暂存或缓存。EEA、瑞士、英国适用付费服务的数据条款。[gm-terms]
   ZDR 页：需要保证零保留或企业数据处理协议时，“use Vertex AI”；File API 中的文件在用户删除或过期前一直存储（这影响批处理输入文件）；隐式内存缓存 24 小时 TTL，仅在 RAM 中，“does not violate zero data retention”。[gm-zdr]
   Logs 页描述的是开发者自己可见的日志（Interactions 和 2026-10-26 后新建项目的 Generate Content 默认开启，默认最长 55 天），没有提到 embedding 调用。[gm-logs]

### Cohere

1. **模型。**`embed-v5.0-pro`、`embed-v5.0-fast`（同一个 embedding 空间，128k 上下文，维度 256/512/768/1024/1536/2048，默认 2048，类型 float/int8/binary）、`embed-v4.0`（256/512/1024/1536，默认 1536，128k）、v3 系列（512 token）。模型页**没有代码专用模型**。[co-models]
2. **接口形态。**`POST https://api.cohere.com/v2/embed`；`input_type` 必填（v3 及以上，可选值 search_document / search_query / classification / clustering / image）；`texts` 或 `inputs` 每次最多 96 条；另有 `max_tokens`、`output_dimension`（v4 及以上）、`embedding_types`、`truncate`（NONE/START/END，默认 END）。响应 `meta` 中有 `billed_units.input_tokens` 和 `tokens.input_tokens`（schema 都标为 optional）。[co-ref]
3. **速率限制。**Embed 接口试用和生产都是 2,000 inputs/min；EmbedJob 试用 5 req/min、生产 50 req/min；试用 key 每月限 1,000 次调用。[co-rl]
   错误页列有 400、401、402、404、429、499（请求已取消）、500。[co-err]
   **待核实：**各状态码的重试建议，本次没有细读。
4. **离线批处理。**Embed Jobs：先上传 `embed-input` 类型的 dataset（csv/jsonl，必须有 `text` 字段），再异步创建 job。原文：“The Embed Jobs API is only compatible with our embed v3.0 models”。[co-jobs]
   **待核实：**是否有折扣，未找到。
5. **价格。**文档说 embedding“priced based on the number of tokens embedded”。[co-pricing-work]
   官方博客（Sep 30, 2026）：Embed 5 Pro 0.12、Fast 0.08 美元／1M 文本 token，图像 0.40。[co-embed5]
   **待核实：**`cohere.com/pricing` 静态内容中没有按 token 的价格；embed-v4.0 的单价未找到。
6. **数据政策。**Enterprise Data Commitments：可以在 dashboard 的 Data Controls 关闭训练用途；SaaS 平台上记录的 prompt 和生成内容 30 天后自动删除（法律或合同要求、或被标记为可能违规时除外）；允许用于训练的数据可能另行保留。“ZDR … we only allow ZDR for enterprise customers who can make additional commitments”，需要邮件申请；ZDR 不影响 usage data。私有部署和第三方云部署时 Cohere 不接触 prompt。[co-edc]
   **待核实：**训练开关的默认状态（opt-in 还是 opt-out）没有明写；该页对 opt-out 开关的表述是“Enterprise customers can access opt out toggle”。

### Mistral

1. **模型。**`codestral-embed`（`codestral-embed-2505`，GA，2025-05-28 发布，上下文 8k，支持批处理，0.15 美元／1M token）；`mistral-embed`（8k，0.10）。[mi-cemb]、[mi-memb]、[mi-pricing]
   codestral-embed 的 `output_dimension` 默认 1536、最大 3072，按相关性排序，可截取前 n 维；`output_dtype` 可选 float/int8/uint8/binary/ubinary。[mi-code]
2. **接口形态。**`POST https://api.mistral.ai/v1/embeddings`；`EmbeddingRequest` 字段为 `model`、`input`（字符串或字符串数组）、`output_dimension`、`output_dtype`、`encoding_format`、`metadata`。`EmbeddingResponse` 的 `usage` 为 **required**（UsageInfo 含 prompt_tokens、completion_tokens、total_tokens）。[mi-openapi]、[mi-code]
   **待核实：**单请求的条数和 token 上限，OpenAPI 与 code embeddings 页都没有写。
3. **速率限制。**限额在 Admin Panel → API → Limits 中查看，RPS 和 TPM 分别执行；批处理不计入实时限额。[mi-usage]、[mi-known]
   **待核实：**具体数值。
4. **错误和重试。**429、500、502、503、504 被视为暂时性错误，建议指数退避；官方 SDK 内置重试。[mi-err]
5. **离线批处理。**`/v1/embeddings` 可以批处理，五折；`timeout_hours` 默认 24、须小于 7 天。“batch API affect rate limits?”的答案为 No。[mi-batch]
   **单批上限有冲突：**Batch 页写“up to 1 million requests in a single batch”，以及每个工作区最多 1M 个待处理请求；Known limitations 写“Maximum requests per batch: 100,000”、文件 512 MB、结果在完成后 24 小时内可下载。[mi-batch]、[mi-known]
6. **数据政策。**ZDR 需付费计划并逐案申请，Mistral 可以批准或拒绝；覆盖 `/v1/embeddings` 等无状态端点（Labs 模型除外），**不覆盖** Batch processing files 和 `/v1/files`。ZDR 与训练 opt-out 是两个独立控制。[mi-zdr]
   Commercial Terms §4.2：Mistral 不用 Customer Data/Outputs 训练，但有例外：“opted-in to training on a Mistral AI Product set to opt-out by default”或“have not opted-out of training on a Mistral AI Product set to opt-in by default”；Labs/Preview 模型的数据可用于训练，ZDR 偏好对其无效。[mi-cterms]
   Help Center：Studio Free mode“we may use your data (input and output) to train”；API 训练 opt-out 在 Admin → Privacy → Anonymous improvement data；Pay-as-you-go 的说明只写“right to opt out at any time”。[mi-train]、[mi-optout]
   **待核实：**① 付费 API 默认是 opt-in 还是 opt-out；② 未开 ZDR 时的默认保留期。Grok 称 `mistral.ai/terms` 写有“thirty (30) rolling days to monitor abuse”，本次抓取的条款里没有这句。

### Anthropic

- 原文：“Anthropic does not offer its own embedding model”。文档以 Voyage AI 为例，同时说“you should assess a variety of embeddings vendors”。[an-emb]
- 推论：Anthropic 不构成独立的 embedding 候选。

### 其他主流厂商

本次没有纳入 AWS Bedrock（Titan / Cohere on Bedrock）、Azure OpenAI、Vertex AI、Jina 等，**待核实**。Gemini ZDR 页明确把 Vertex AI 作为需要保证零保留时的路径，后续如果考虑企业条款，应单独调研 Vertex AI。

## 三、Responses / 订阅路径是否提供 embedding（问题 5）

1. **OpenAI Responses API：不提供。**text-embedding-3-small 模型页的 Endpoints 表中，`v1/responses` 为“Not supported”，只有 `v1/embeddings` 和 `v1/batch` 为“Supported”。[oa-te3s]
   Responses 参考中出现的“embedding”全部在 file_search 的 `hybrid_search.embedding_weight`，是托管检索的排序权重，**不返回向量**。[oa-responses]
2. **ChatGPT / Codex 订阅：未找到 embedding 能力。**Codex 认证页说明：Sign in with ChatGPT 用于订阅访问；API key 用于按量访问，按 Platform 标准价计费。Codex 访问令牌“For general OpenAI API calls, continue to use Platform API keys”。Codex 文档索引中没有任何 “embedding” 条目。[cx-auth]、[cx-llms]
   推论：订阅凭证不能作为 `/v1/embeddings` 的凭证来源。
3. **OpenDesign Cloud API：未找到 embedding 能力。**官方帮助页列出的 API 格式只有 Chat Completions、Responses、Messages，模型列表为“text models”，适用 Go/Plus/Pro/Max 计划；API 调用与应用共享额度；请求体上限 50 MiB。英文版和中文版正文都没有 embedding、嵌入或向量相关字样。[od-cloud]

## 四、费用口径与增量重算的含义

- **事实：**五家的 embedding 都按输入 token 计费，没有按请求计费；输出向量不计费。批处理折扣：OpenAI、Gemini、Mistral 五折，Voyage 便宜 33%；Cohere 未找到。来源见第二节。
- **推论（对 durio 的费用模型）：**
  1. 增量重算的费用≈变更块的 token 数×单价。块切分越稳定，重算越少；查询端每次检索也要嵌入一次查询文本，同样计费。
  2. **以下变化会触发全量重嵌，费用应和首次全量索引一样估算并再次确认：**换模型、换维度、换 `input_type` 或任务前缀。Gemini 明说 001 和 2 不兼容；Voyage 只承诺 4 系列内部兼容；Cohere Embed 5 Pro 和 Fast 共享空间。
  3. 用量字段可以作为每批 ModelRequest 的实际 token 来源。但 Cohere 的 `meta` 和 Gemini 的 `usageMetadata` 在 schema 上不是 required，缺失时应记为“未知”，不应记为 0（与 [11-trace-and-usage] 决议一致）。Voyage 只返回 `total_tokens`。
  4. 免费额度的影响：Voyage 免费 token 不适用于 Batch，opt-out 后可能作废；Gemini 免费层不能用 Batch，**且免费层数据会用于改进产品**。所以“免费”和“代码外发可接受”在 Gemini 上互相冲突。
  5. 离线批处理换来的是延迟（12h 或 24h 窗口）。另外，批处理通常要先通过 Files API 存放输入：OpenAI `/v1/batches` 和 `/v1/files` 不在 ZDR 范围；Mistral 批处理文件不在 ZDR 范围；Gemini File API 需要手动删除；Voyage 文件保留 30 天。**批处理折扣与零保留常常不能兼得。**

## 五、对 durio 的建议（推论，不是选型）

1. **服务配置的能力声明应以“端点＋模型”为单位**，例如 `POST /v1/embeddings` + `codestral-embed`，不应以厂商或订阅为单位。这样 OpenDesign / Responses / Codex 订阅自然不会被误标为有 embedding 能力（证据见第三节）。
2. **开启前展示的“外发范围与费用估算”至少应包括：**
   - 所选模型的单价和 token 口径
   - 单条上限，以及超长时的截断策略（Voyage 和 Cohere 默认截断，Gemini 有 `autoTruncate`，OpenAI 超长报错）
   - 是否走批处理，以及批处理是否脱离零保留
   - 该账户当前的训练／保留状态。这一项 durio 无法从 API 获得，只能由用户声明，或标为“未确认”
3. **截断要显式控制。**静默截断会让“已索引”的块实际只覆盖一部分内容。适配层应关闭自动截断（Voyage `truncation=false`、Cohere `truncate=NONE`），或者把截断记入 Trace，并在覆盖说明中标出。
4. **重试分类应按厂商映射：**限流（429 中可重试的子类）和过载（503/5xx）可以有界重试并遵循 `Retry-After`；配额、账单、花费上限（OpenAI 429 的若干 code、Gemini 402、Cohere 402）不应重试，而应作为需要用户处理的状态显示。
5. **数据政策项只记录“厂商文档声明”，不推断账户实际状态。**ZDR 都需要审批，Voyage 和 Cohere 的训练开关在 dashboard 中，Gemini 取决于项目是否绑定计费。durio 只能记录用户的声明及其来源。
6. 选型、是否允许免费层、是否接受批处理与非零保留的组合，都属于 HITL 决策，本文不预设。

## 六、待验证差异（汇总）

1. Voyage：`voyage-code-4` 的单请求总 token 上限；`voyage-code-3` 免费额度的页面内矛盾；未 opt-out 时的保留期。
2. Gemini：`batchEmbedContents` 单次条数上限；各 tier 下 embedding 模型的 RPM/TPM；付费服务滥用监控日志的具体天数；Vertex AI 上 embedding 的接口、价格与 ZDR 条件（未调研）。
3. Cohere：embed-v4.0 单价；Embed Jobs 对 v4/v5 的兼容性（Jobs 指南写只支持 v3，而模型总表据 Grok 称把 Embed Jobs 也列给了 v4，本次未核对表格单元）；批处理折扣；训练开关默认值；单请求总 token 上限；各状态码的重试建议。
4. Mistral：`/v1/embeddings` 单请求条数和 token 上限（Grok 引用的 cookbook 说 16384 token，那是第三方集成示例，不算规格）；单批 1M 与 100,000 的冲突；付费 API 训练默认值；默认保留期；具体速率限额。
5. OpenAI：embedding 在 Batch 下的单价没有单列（只有通用 50% 折扣）；ZDR 和 MAM 的审批条件，原文只写“prior approval … additional requirements”。
6. 其他厂商（Bedrock、Azure OpenAI、Jina 等）没有纳入。
7. 上述所有限额和价格都来自滚动文档，实际接入前需要在用户账户中核对，或做受控实验。本研究没有调用任何 embedding 接口。

## 来源

OpenAI（滚动文档，抓取 2026-10-31）：

[oa-guide]: https://developers.openai.com/api/docs/guides/embeddings.md
[oa-ref]: https://developers.openai.com/api/reference/resources/embeddings.md
[oa-te3s]: https://developers.openai.com/api/docs/models/text-embedding-3-small.md
[oa-pricing]: https://developers.openai.com/api/docs/pricing.md
[oa-batch]: https://developers.openai.com/api/docs/guides/batch.md
[oa-data]: https://developers.openai.com/api/docs/guides/your-data.md
[oa-rl]: https://developers.openai.com/api/docs/guides/rate-limits.md
[oa-err]: https://developers.openai.com/api/docs/guides/error-codes.md
[oa-responses]: https://developers.openai.com/api/reference/resources/responses.md
[cx-auth]: https://learn.chatgpt.com/docs/auth.md
[cx-llms]: https://developers.openai.com/codex/llms.txt

OpenDesign（滚动，抓取 2026-10-31）：

[od-cloud]: https://open-design.ai/help/cloud-api/

Voyage AI（页面 updatedAt 见基线表）：

[vo-emb]: https://docs.voyageai.com/docs/embeddings.md
[vo-ref]: https://docs.voyageai.com/reference/embeddings-api.md
[vo-pricing]: https://docs.voyageai.com/docs/pricing.md
[vo-rl]: https://docs.voyageai.com/docs/rate-limits.md
[vo-batch]: https://docs.voyageai.com/docs/batch-inference.md
[vo-err]: https://docs.voyageai.com/docs/error-codes.md
[vo-faq]: https://docs.voyageai.com/docs/faq.md
[vo-tos]: https://www.voyageai.com/tos

Google Gemini API（滚动；Terms Last updated 2026-04-28）：

[gm-emb]: https://ai.google.dev/gemini-api/docs/embeddings.md.txt
[gm-api]: https://ai.google.dev/api/embeddings.md.txt
[gm-pricing]: https://ai.google.dev/gemini-api/docs/pricing.md.txt
[gm-rl]: https://ai.google.dev/gemini-api/docs/rate-limits.md.txt
[gm-batch]: https://ai.google.dev/gemini-api/docs/batch-api.md.txt
[gm-trouble]: https://ai.google.dev/gemini-api/docs/troubleshooting.md.txt
[gm-zdr]: https://ai.google.dev/gemini-api/docs/zdr.md.txt
[gm-logs]: https://ai.google.dev/gemini-api/docs/logs-policy.md.txt
[gm-terms]: https://ai.google.dev/gemini-api/terms

Cohere（滚动 v2 文档；博客 Sep 30, 2026）：

[co-ref]: https://docs.cohere.com/reference/embed.md
[co-models]: https://docs.cohere.com/docs/cohere-embed.md
[co-rl]: https://docs.cohere.com/docs/rate-limits.md
[co-jobs]: https://docs.cohere.com/docs/embed-jobs-api.md
[co-err]: https://docs.cohere.com/reference/errors.md
[co-pricing-work]: https://docs.cohere.com/docs/how-does-cohere-pricing-work.md
[co-edc]: https://cohere.com/enterprise-data-commitments
[co-embed5]: https://cohere.com/blog/embed-5

Mistral（滚动文档；条款生效日见基线表）：

[mi-code]: https://docs.mistral.ai/studio/knowledge-rag/embeddings/code_embeddings.md
[mi-cemb]: https://docs.mistral.ai/models/codestral-embed-25-05.md
[mi-memb]: https://docs.mistral.ai/models/mistral-embed-23-12.md
[mi-pricing]: https://docs.mistral.ai/inference/pricing.md
[mi-openapi]: https://docs.mistral.ai/openapi.yaml
[mi-batch]: https://docs.mistral.ai/studio/batch-processing.md
[mi-known]: https://docs.mistral.ai/resources/known-limitations.md
[mi-usage]: https://docs.mistral.ai/admin/billing-usage/usage-limits.md
[mi-err]: https://docs.mistral.ai/resources/error-glossary.md
[mi-zdr]: https://docs.mistral.ai/admin/monitor-comply/zero-data-retention.md
[mi-cterms]: https://legal.mistral.ai/terms/commercial-terms-of-service
[mi-train]: https://help.mistral.ai/en/articles/347617-do-you-use-my-user-data-to-train-your-artificial-intelligence-models
[mi-optout]: https://help.mistral.ai/en/articles/455207-can-i-opt-out-of-my-input-or-output-data-being-used-for-training

Anthropic（滚动）：

[an-emb]: https://platform.claude.com/docs/en/build-with-claude/embeddings.md

本仓库相关决议：

[11-trace-and-usage]: ../../.scratch/durio-macos-v1/issues/11-trace-and-usage.md

## Context pointer

- Repository：`nineofoursyrup/durio-desktop`
- 位置：主工作树 `/Users/nineofour/Durio-desktop`，branch `main`，文件 `docs/research/embedding-services-reference.md`，本地**未提交、未推送**
- 引用此文件需要本地工作树。

## 本次检查记录

只做了只读的文档抓取与整理，执行一次 Grok CLI 交叉核对（见上文）。没有调用任何 embedding 或模型服务接口，没有登录或读取任何账户、凭证、余额，没有安装依赖，也没有修改本报告和票 26 以外的仓库文件。
