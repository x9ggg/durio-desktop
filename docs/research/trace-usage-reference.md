# Trace、用量和费用：公开能力与采集边界

调查日期：2026-10-31（Asia/Shanghai）。服务于主树本地决策票 `.scratch/durio-macos-v1/issues/11-trace-and-usage.md`；本文记录研究事实与验收问题，不替该票决定产品策略，也不构成 adapter 准入证明。

## 基线与证据

| 对象                       | 本次依据                                                                                                                    | 限制                                                                       |
| -------------------------- | --------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------- |
| Codex                      | `rust-v0.166.0`，commit `6ff1e1ca3b30fc8b914720681fcf5fe62e95f856` 的协议、client 和 rollout-trace 源码；当日官方 OTel 文档 | 本机分发包为 `0.165.0`；未运行任一版本                                     |
| Pi SDK／RPC                | 复用前轮 `v1.4.0`、commit `4a080252f06caf63a525d7873c5d94d3c23887e0` 研究                                                   | 本次未重新执行或逐路径复测                                                 |
| 基于 LangGraph 的 Provider | 复用前轮 `@langchain/langgraph 1.5.3` 研究及其官方 streaming 依据                                                           | 图事件与底层模型传输的覆盖分别负责                                         |
| Claude Code                | 当日官方 Monitoring、Costs 文档                                                                                             | 引擎未获得可审阅源码；正文保留功能最低版本，不能把滚动文档冒充固定版本实验 |
| OpenCode                   | V2 commit `e8238bae9b807b72ecfc75afd3a9fe2e6b07b944`，`@opencode/core` 标记 `2.2.5`；当日 V2 官方插件与 Console 文档        | 固定源码事实与滚动文档分别标记，不套用 V1 接口                             |
| 模型服务商                 | 当日 OpenAI、Anthropic、Gemini 官方 API 文档                                                                                | 字段依 API、模型、端点、SDK 版本及请求选项变化；不是用户账户或账单核验     |

**事实**表示官方契约或已阅读的固定源码；**推论**表示由事实推出的 durio 设计约束；**未知**表示尚无覆盖证明。复用了上一份 Provider 能力报告的定位，并重新读取本文引用的 Codex 固定源码；未据旧报告声称当前产品已通过验收。

## 八个关键结论

### 1. 应用组装的 Prompt、Agent 会话事件和实际发送 payload 不是同一证据

**事实：**OpenCode V2 的 `context` 等 hooks 位于模型分发前，但 `options` 尚未包含解析后的默认配置，后续还有协议转换和 raw HTTP body overlays；压缩摘要提示词还会在 `compaction` hook 后追加。Codex App Server 的 thread／turn／item 及 token update 是对执行结果的投影。[O1] [C1]

| 采集位置               | 能直接证明                                           | 仍不能推出                                   |
| ---------------------- | ---------------------------------------------------- | -------------------------------------------- |
| 宿主输入、组装 Prompt  | 接受的输入及某次组装结果                             | 后续变换后的最终 provider payload            |
| Agent 上下文／会话事件 | 引擎暴露的消息、工具与状态                           | 所有辅助调用、重试、协议字段或发送内容       |
| 最终应用协议请求／响应 | 在该接缝观察到的 HTTP body、WS frame、流事件与元数据 | 请求必已到达服务端、服务端隐藏路由或内部推理 |
| 归一化 final 与 usage  | adapter 解析后的最终值                               | 原始 delta 全部存在、每个 Attempt 都已被记录 |

**推论：**若要求实际 payload，应把采集点放在最终协议变换之后，保留其来源、版本和采集层级；“已组装”“发送开始”“观察到响应”不能互相替代。应用协议级完整性无需等同 TCP／TLS 抓包，但不能用最终文本逆向补造原始流。

**未知：**现成接口是否覆盖 durio 所需的全部主调用、压缩、摘要、标题、子 Agent、自定义工具内模型调用、embedding、探测及重试，必须按所选 Provider Binding 列清并验证。

**前轮固定基线事实：**Pi SDK 的普通 payload hook 不能充当实际发送证据：已核查的 Codex Responses adapter 在 hook 后才 serialization、选择 transport 并内部重试；默认压缩／分支摘要存在绕过普通 hooks 的调用路径。Pi RPC 默认转发 session events，不默认输出完整请求。需分别补足 SDK 与 RPC adapter 的采集，不能互相冒用能力。[P1] [P2] [P3] [P4]

**前轮研究推论：**LangGraph 的 graph／node、messages、custom 与 protocol events 是执行图观测输入，不会自动记录下层模型 transport、SDK 隐藏重试或工具内模型调用。基于 LangGraph 的 Provider 仍须为其实际模型接入负责；checkpoint 或有序图事件不证明模型 Trace 全量。此处复用前轮研究，不是本次实测。[L1] [L2]

### 2. Codex 有细粒度观测，但公开事件、OTel 和本地诊断的保证不同

**事实：**公开 `thread/tokenUsage/updated` 带 thread／turn 与 `total`、`last`；没有逐 response ID。固定源码另有 internal-only `RawResponseCompletedNotification`，包含 response ID、可选 usage 和可选 amount metadata，不能当稳定公开契约。[C1]

OTel 可记录 API attempt、SSE／WS 活动、完成事件 token 数及工具结果片段；它只导出 OTel 模块产生的事件。此类诊断不等于每个请求／响应 body 的完整镜像。[C2]

`CODEX_ROLLOUT_TRACE_ROOT` 提供本地请求、最终 output items、usage、compaction 和父子线程关联；源码明确写入是 **best-effort**，失败不能使 Codex 执行失败。它不保存每个 stream delta；未记录 warmup 的 WS 复用场景会保存逻辑全量 request，实际发送的却可能是增量 input／`previous_response_id`。[C3] [C4] [C5]

**推论：**这些接缝可供集成研究，不能直接满足“全量、不可静默丢失、实际发送 payload”的承诺；公开会话事件、内部 raw 通知和诊断文件应分别登记覆盖范围。

### 3. Claude Code 已提供每 Attempt 的 body 事件，但仍有显式缺口

**事实：**当前文档的 `OTEL_LOG_RAW_API_BODIES` 默认关闭；启用后 `api_request_body` 每个 Attempt 一条，参数调整后的重试各有记录。inline 默认上限为 61440 UTF-16 code units；`file:<dir>` 可写不截断的 JSON。`request_body_id` 与成功 response 的配对、文件索引要求 v2.1.274+。[A1]

`api_response_body` 只保证成功响应，记录组装后的 Messages JSON；前次和当前 extended-thinking 内容会脱敏。普通 `api_error` 在内部重试耗尽后才发一条，不能将其条数当 Attempt 数；beta trace 可另报 attempt span event。[A1]

**推论：**body 机制比会话 transcript 更深，但不等于逐 SSE 原始事件、所有失败响应或全 HTTP 字节记录。直接启用原生文件落盘还必须满足 durio 已决的“已知凭证在任何持久记录前处理”，不能先保存敏感原文再只遮盖 UI。

**未知：**第三方端点、fallback、取消中途、辅助调用、写入失败和异常退出的完整覆盖未做实验；文档未给出满足 durio 全量持久性要求的证明。

### 4. OpenCode V2 有 HTTP／WS 接缝，费用归一化也暴露了不可照搬的假设

**事实：**当前 V2 文档的 `http.request`／`http.response` 覆盖会话的 primary、compaction、title、generate；HTTP body 是一次性流。HTTP hooks 看不到 WS，实验 `ws.send`／`ws.receive` 分别位于出帧写入前、入帧交给 driver 前；fallback HTTP 仍走 HTTP hooks。retry hook 不暴露内部下一次尝试如何执行。[O1]

固定 `2.2.5` 源码 `SessionUsage.record()` 优先采用端点 `usage.cost`，缺失时按 catalog 算价；`tokens()` 将 undefined token 归 0，缺价时 `calculateCost()` 返回 0。[O2]

**推论：**可研究 HTTP＋WS 双接缝，并验证 hook 顺序、后续改写和读取流的影响。不能只接 HTTP 或 context hook 就宣布全覆盖；也不能沿用其缺失归零行为来满足 durio 的“缺失不计作 0”。

### 5. reported usage 必须保留原口径；缓存、reasoning 和多模态不能盲目求和

| API                    | 官方字段关系                                                                                                                                                                                    | 容易重复计算的位置                                               |
| ---------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------- |
| OpenAI Responses       | cache read、cache write 均属于 `input_tokens`；reasoning 属于 `output_tokens`。支持 `prompt_cache_options` 时，普通输入为 input 减 cached 减 cache_write；write 又可按 30m／12h 拆分。[U1] [U2] | input 再加 cache；output 再加 reasoning；write 总数再加 TTL 明细 |
| Anthropic Messages     | `input_tokens` 不含 cache read／creation；总输入须合并这三个互斥项。`output_tokens_details.thinking_tokens` 是 output 子集，流式时在最终 `message_delta` 给出。[U3] [U4]                        | 把其 input 解释成 OpenAI 的总输入；output 再加 thinking          |
| Gemini GenerateContent | `totalTokenCount` 包含 prompt、tool-use prompt、thoughts、candidates；`cachedContentTokenCount` 已包含在 prompt。modality details 是分解。[U5]                                                  | 总数再加 thoughts／cache／模态明细；遗漏 tool-use prompt         |

**推论：**保留服务商原字段及 API／模型版本、字段可用性、归一化规则版本；汇总使用已证明互斥的桶。缺失、未支持、估算和 reported 是不同证据状态，不能都压成数值 0。

### 6. 流式块、最终结果与 SDK 合计是同一消耗的不同视图

**事实：**OpenAI Chat Completions 的 `include_usage` 在最后 usage chunk 报总量，流被中断时可能收不到；Claude `message_delta.usage` 是累计值。Gemini long-decode 的自动续接 SDK 可合并多 hop usage，而 REST／关闭自动续接保留逐 hop 结果。[U6] [U7] [U8]

OpenAI Agents API 还明确其 usage 为 best-effort、可能 null 或迟到变化，不是最终账单；这是该 API 的明示边界，不能扩大成其他接口一概相同的保证。[U2]

**推论：**usage 更新是对同一来源记录的修订，不能每个 delta 累加；SDK 合计不能再加其组成调用。取消／失败没有 usage 不证明没有计费；迟到 reported usage 应关联原 Attempt，保留修订过程。事件重发、历史重放和 Session Fork 引用不产生新消耗。

**未知：**外部账单能否提供逐 Attempt 对账标识、迟到修订期限、聚合账单如何匹配到本地调用，需要所选服务商和接入模式的独立契约。

### 7. 本地估价、服务商 reported charge、订阅额度和最终账单必须分开

**事实：**Claude Code `/usage` 和 OTel 的费用按标价或 `modelPricing` 本地计算；自定义合同价仍是 estimate，订阅用户的 session cost 也不是账单。[A2]

OpenCode Console 明确区分 `cost`、`list_cost`、`estimated`、`billing_source` 和 Go `allowance`；BYOK 的费用可能只是估价，模型无价格时可缺失。余额／额度在途中耗尽时，最终扣款可能低于响应报告。因此不能把所有 cost 都称为估价，也不能一律称为已结算账单。[O3]

模型价目依模型、端点、实际 service tier、缓存 TTL、生效时间与币种变化；部分缓存另有存储时间费。当前 OpenAI 还允许符合资格的 ChatGPT 用户领取 API credits，不能沿用“订阅绝不涉及 API credits”的旧前提；本次未查询用户资格。[U9] [U10] [U11] [U12]

**推论：**Token 是消耗量，标价估算、折扣／抵扣、订阅额度和现金支出是不同量。自定义价须附来源／版本／币种；本地模型“没有 API 单次收费”也不自动代表计算成本为零，未定义资源计价时应保持未知。

### 8. “完整”可以承诺安全处理后的结构与业务内容，不能承诺服务端未返回的内容

**已决输入：**主树 #08 已规定已知凭证在日志、索引、展示、导出及 Provider 原生持久状态前处理；保留处理后结构、业务内容、脱敏位置／类型及采集缺口，不另存明文密钥。未知内嵌秘密扫描不承诺零漏检。[D1]

**推论：**可将“完整”限定为某一声明范围内、经既定安全处理后的可观测应用协议记录，并分别标明脱敏、截断、附件仅有引用、流丢失、未返回与不支持。安全脱敏和采集失败不是同一种缺口；也不能由 reasoning token 数反推出隐藏推理。

**未知：**附件实体保留还是只保留引用、允许哪些导出内容、删除后哪些索引或聚合继续存在、存储故障时如何停止／核对在途请求，仍须由相关决策确定；参考项目的默认保留或导出策略不能自动成为 durio 决议。

## 最小验收问题

以下用于把契约变成可验证结果；本次尚未执行。

1. 每种 Provider Binding 是否能列出所有模型调用入口与 HTTP／WS／SDK 接缝，并对辅助调用、embedding、探测和子 Agent 明确覆盖或缺口？
2. 同一 ModelRequest 的参数变化重试、WS fallback 和连接中断，是否形成真实 Attempt，且不把“发送开始”误报为服务端已接受？
3. 能否逐一核对原始流事件的顺序／时间、final 及其关系，并在取消、错误、异常退出时显示缺口，而非补造 final？
4. 混合 cache／reasoning／多模态及多 hop fixture 是否避免双计；缺失 usage、重复事件、迟到 usage、历史重放、父子汇总是否各自保持正确身份和金额？
5. 相同 Token 在标价、合同价、订阅／credits、本地模型及 reported cost 下，是否显示可追溯的不同计量状态与价格时间点？
6. 已知测试凭证是否在原生日志、错误体、文件 payload、索引和导出均未落明文；脱敏、截断、附件引用与采集失败能否分别识别？

## 来源

[C1]: https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/app-server-protocol/src/protocol/v2/thread.rs#L1961-L2044
[C2]: https://learn.chatgpt.com/docs/agent-approvals-security#monitoring-and-telemetry
[C3]: https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/rollout-trace/README.md
[C4]: https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/rollout-trace/src/inference.rs#L81-L86
[C5]: https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/core/src/client.rs#L2266-L2342
[A1]: https://code.claude.com/docs/en/monitoring-usage#api-request-body-event
[A2]: https://code.claude.com/docs/en/costs#track-your-costs
[O1]: https://opencode.ai/v2/docs/build/plugins/server#model-requests
[O2]: https://github.com/anomalyco/opencode/blob/e8238bae9b807b72ecfc75afd3a9fe2e6b07b944/packages/core/src/session/usage.ts
[O3]: https://opencode.ai/v2/docs/console/api/inference#cost
[P1]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/ai/src/api/openai-codex-responses.ts#L279-L435
[P2]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/src/core/compaction/compaction.ts#L619-L752
[P3]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/docs/json.md
[P4]: provider-capabilities.md
[L1]: langgraph-runtime.md
[L2]: https://docs.langchain.com/oss/javascript/langgraph/streaming
[U1]: https://developers.openai.com/api/docs/guides/prompt-caching
[U2]: https://developers.openai.com/api/docs/guides/agents-api/observability
[U3]: https://platform.claude.com/docs/en/build-with-claude/prompt-caching
[U4]: https://platform.claude.com/docs/en/build-with-claude/thinking-steering-and-cost
[U5]: https://ai.google.dev/api/generate-content#UsageMetadata
[U6]: https://developers.openai.com/api/reference/resources/chat/subresources/completions/streaming-events
[U7]: https://platform.claude.com/docs/en/build-with-claude/streaming
[U8]: https://ai.google.dev/gemini-api/docs/generate-content/long-decode
[U9]: https://developers.openai.com/api/docs/pricing
[U10]: https://platform.claude.com/docs/en/about-claude/pricing
[U11]: https://ai.google.dev/gemini-api/docs/pricing
[U12]: https://developers.openai.com/api/docs/guides/chatgpt-api-credits
[D1]: ../../.scratch/durio-macos-v1/issues/08-security-boundaries.md#凭证内容和审计

## 产物与未做的验证

本文件位于独立工作树 `/Users/nineofour/.codex/worktrees/durio-wayfinder-trace-usage/Durio-desktop`，分支 `research/trace-usage-reference`，base `222988821f528e16f0f45597c21d7acd217f7c12`；状态为本地未提交研究。公开原文片段在 `/Users/nineofour/.codex/task-evidence/durio-desktop-trace-usage-20261031/agent-sources/`；服务商计量来源还经独立研究交叉核对，部分仅在线读取、未保存本地副本。

本次没有实现 adapter、运行真实 SDK／模型请求、访问凭证或账单、测试故障／取消／持久性、提交／推送／写 GitHub。没有重试上轮受阻的 Grok 网页研究。源码和文档证明的是接缝与已声明边界，不是 durio 的全 Trace 准入或运行验收。
