# 模型服务接入：协议、能力与认证边界

观察日期：2026-10-31（Asia/Shanghai）。供主树 [模型服务配置、路由和能力差异如何对用户保持一致？](/Users/nineofour/Durio-desktop/.scratch/durio-macos-v1/issues/15-model-services.md) 讨论使用；不构成支持名单、协议选型或准入通过结论。

本次先查本地官方 OpenAI SDK `openai 7.19.0` 的公开源码，再核对官方滚动文档。Anthropic API 参考页当前选择 `2026-10-21`；Gemini 兼容页标注更新于 `2026-10-28 UTC`、兼容层仍为 beta。其他网页仅记录观察日期，不冒充固定版本实验。未读取凭证／认证文件正文，未登录、配置服务或发送模型请求。

**事实**是本次读到的第一方契约；**推论**是对 durio 的设计输入；**未知**是尚待裁定或验证的边界。

## 八条研究输入

### 1. OpenAI Responses 与 Chat Completions 是两个协议契约

**事实：**官方迁移文档区分 Chat Completions 的 `messages`／`choices` 与 Responses 的类型化 `input`／`output` Items。函数调用和 Structured Outputs 参数结构不同；Responses 不提供 Chat Completions 的 `n`。Responses 可以手动重放 Items，也可使用 `previous_response_id` 或 Conversations 服务端状态；不能把它等同于必须托管会话。[OpenAI 迁移文档](https://developers.openai.com/api/docs/guides/migrate-to-responses)

本地官方 SDK 分别实现 `/chat/completions` 与 Responses 资源，支持 `baseURL`；这些只是客户端路由／类型证据，不证明目标端点实现了全部语义。[本地 SDK 7.19.0](/Users/nineofour/Durio/node_modules/openai/package.json:3)、[Chat Completions](/Users/nineofour/Durio/node_modules/openai/src/resources/chat/completions/completions.ts:81)、[Responses](/Users/nineofour/Durio/node_modules/openai/src/resources/responses/responses.ts:75)、[baseURL](/Users/nineofour/Durio/node_modules/openai/src/client.ts:338)

**推论：**配置和 Trace 至少能辨认实际协议及状态模式；切换协议不应仅改 URL 后把历史 JSON 原样发送。**未知：**durio 初版是否两个协议都提供，仍由本票裁定。

### 2. Anthropic Messages 的内容块和工具回传需按其原生结构处理

**事实：**`POST /v1/messages` 支持顶层 `system`、内容块、`thinking` 配置和 SSE。客户端工具使用 `tool_use`／`tool_result` 块及关联 ID，与 OpenAI 函数调用结构不同；服务端工具另有各自契约。当前参考页版本为 `2026-10-21`。[Messages 创建接口](https://platform.claude.com/docs/en/api/messages/create)

**推论：**“工具支持”应区分客户端函数、服务端内置工具、流式工具参数和历史重放；不能把工具名称能出现在响应中当成完整 ToolCall 生命周期支持。**未知：**某个兼容网关是否保留 thinking、工具关联、版本头与错误语义，本次未实验。

### 3. Gemini 原生 API 与其 OpenAI 兼容端点应分别识别

**事实：**原生 GenerateContent 使用 `contents[].parts`、`tools` 等字段，流式方法为 `models:streamGenerateContent`；响应具有其原生结构与 UsageMetadata。[Gemini GenerateContent API](https://ai.google.dev/api/generate-content)

兼容接口以 Gemini key 和 `https://generativelanguage.googleapis.com/v1beta/openai/` 接入 OpenAI 客户端。Google 推荐没有既有 OpenAI 库依赖的应用直接用 Gemini API；兼容页仍标 beta。`reasoning_effort` 映射到不同模型的 thinking level／budget，部分 Gemini 功能通过 `extra_body` 表达。[Gemini OpenAI compatibility](https://ai.google.dev/gemini-api/docs/openai)

**推论：**同一 Gemini 模型经不同协议访问不是已验证等价的配置；统一推理等级可以是 UI 概念，但必须保留实际参数映射。**未知：**初版选原生、兼容或两者均支持；其他 Gemini 原生 API（如 Interactions／Live）的支持范围也尚未决定。

### 4. 本地 OpenAI Compatible 并不意味着 OpenAI 功能全集

**事实：**Ollama 明确只支持 OpenAI API 的子集。本地示例使用 `http://localhost:11434/v1/`，SDK 要求的 API key 值会被本地 Ollama 忽略。其 Responses 自 `v0.13.3` 加入，但仅支持无状态请求，不支持 `previous_response_id`／`conversation`；tools、streaming、reasoning 也受端点及模型约束。推理等级可依模型 metadata 解析，不支持的名字可能回到模型默认值。[Ollama OpenAI compatibility](https://docs.ollama.com/api/openai-compatibility)

**推论：**本地服务可以无认证，客户端占位 key 不能被展示成已验证凭证。不能因服务叫 Ollama 就假定请求只在本机运行；文档也存在云接入模式，实际目标须由有效配置确定。**未知：**用户所装版本、模型能力和部署路径均未检查。

### 5. 模型目录可发现性、协议兼容与能力通过验证是三件事

**事实：**Gemini 兼容页分别列出 models list／retrieve 和功能支持；Ollama 的 `/v1/models` 目录字段也不承载对全部生成行为的保证。Codex 当前配置还把 Responses WebSocket、remote compaction 等能力分开声明。[Gemini 目录](https://ai.google.dev/gemini-api/docs/openai#list-models)、[Ollama 端点](https://docs.ollama.com/api/openai-compatibility#endpoints)、[Codex 配置参考](https://learn.chatgpt.com/docs/config-file/config-reference)

**推论：**候选模型可展示，但 tools、stream、reasoning、图像／其他模态、上下文／输出限制、usage 字段、取消／错误和状态重放应按实际端点与模型独立登记。必需能力未知或未验证时，沿用 Gateway 决议的严格准入，不以一次普通文本成功补齐其他能力。

**未知：**能力来源是供应商声明、用户配置、静态模型资料还是受控验证，以及哪些允许用户覆盖，需本票决定。目录请求也不能被暗中升级为有费用的模型探测。

### 6. 自定义 Base URL、线协议和认证来源需要分别表达

**事实：**Codex 官方配置把 `base_url`、`env_key`、环境变量 header、命令提供的 bearer token、`requires_openai_auth` 分开；其当前 `wire_api` 只接受 `responses`。所以“能配置自定义 provider”不等于能接任意 Chat Completions 服务。[Codex 配置参考](https://learn.chatgpt.com/docs/config-file/config-reference)

当前 Anthropic API 文档支持 `Authorization: Bearer`（API key 或 Workload Identity Federation 短期 token）；`x-api-key` 为仍支持的 legacy fallback，并要求 API 版本头。云平台入口另按其 IAM 契约认证。[Anthropic API overview](https://platform.claude.com/docs/en/api/overview)

**推论：**服务配置宜分别保存端点、协议版本／adapter、凭证来源引用及必要 header 规则。更改地址不应自动携带其他服务的秘密；认证方式也不能只从厂商名推断。**未知：**环境变量、Keychain、用户输入、命令 helper、无认证等哪些进入初版，以及轮换／删除／在途绑定行为，仍待决议。本研究不要求云托管或中心凭证代理。

### 7. 官方客户端原生登录，与 durio 自己提供 OAuth 登录是不同接入责任

**事实：**Codex 官方文档提供 ChatGPT 订阅登录和 API key 按量访问；本地客户端支持两者，认证模式关联不同账户／管理策略。该文档描述 Codex 的原生流程，不能据此推导任意第三方可复用其登录 token。[Codex authentication](https://learn.chatgpt.com/docs/auth)

Claude Code 官方文档也有订阅 OAuth、API key、Console profile 等来源。但其凭证使用政策明确：第三方产品不可向用户提供 Claude.ai 登录或代表用户中转相应订阅凭证；Claude.ai 凭证／session token 不可由开发者收集、存储或中间处理。产品开发应使用 API key 或受支持云提供方。[Claude Code authentication](https://code.claude.com/docs/en/authentication)、[Authentication and credential use](https://code.claude.com/docs/en/legal-and-compliance#authentication-and-credential-use)

**推论：**应分别讨论“用户在官方客户端完成原生登录、durio 调用该 Agent Provider”与“durio 直接作为 Model Provider 客户端”。不能预设必须自建 OAuth，也不能把原生登录可用推导为全量 Trace／权限准入已满足。**未知：**具体集成路径、允许的凭证委派与使用范围仍要按所选官方契约和 adapter 验证；本次没有读取任何登录缓存。

### 8. Usage 与费用沿用 Trace 决议；协议兼容不能抹掉计量差异

**复用事实：**已有 [Trace、用量和费用研究](/Users/nineofour/.codex/worktrees/durio-wayfinder-trace-usage/Durio-desktop/docs/research/trace-usage-reference.md) 第 5–7 节核查了各 API 的缓存／reasoning 包含关系、流式累计语义、缺失值以及参考费用与服务商金额边界。本次复用，不重复采集价表或宣称重新核验全部计价规则。

**推论：**模型服务需保存实际模型、协议、参数、认证模式的非秘密描述及价格依据版本；fallback／重试造成的服务、模型或参数变化不可隐藏，仍关联 ModelRequest／Attempt。模型目录返回和兼容 SDK 类型均不证明 usage 完整或费用已知。

**未知：**单个端点的取消、失败、中断流、缓存与推理 usage 覆盖要在接入验收时验证；未知值不记为零。第三方路由、服务端内部重试和最终账单没有公开证据时保留未知。

## 可直接带入模型服务讨论的待决项

1. 初版具体开放哪些协议及认证模式；原生 Agent Provider 登录由谁拥有和维护。
2. 模型能力声明、受控验证、用户覆盖与严格准入如何组合；无 models list 的服务是否允许手工目录。
3. 服务编辑、凭证轮换／删除、模型切换何时生效，怎样保留 Run／ModelRequest 的实际绑定。
4. 超时、重试和 fallback 需要哪些显式规则，怎样保持权限、预算、Trace 与 Evals 可比条件。

本文仅为文档与源码研究；没有连接测试、真实模型调用、账号资格核验或 durio 实现验收证据。

## OpenDesign 补充

补充日期：2026-10-31。**用户选定范围：**初版不用本地模型，使用 OpenDesign 订阅，协议选择 OpenAI Responses。此范围确认保留在本节，不改写上方八项历史研究；它不是官方能力验收结论。

**事实：**OpenDesign 提供供外部工具使用的 API Key。手工配置时，在账户 API keys 的 Connection setup 选择 Responses，复制该格式对应的 Base URL。删除 CC Switch 配置不会撤销服务端 Key，停用须到网页 API keys 撤销。[OpenDesign Cloud API 接入](https://open-design.ai/zh/help/cloud-api/)

**事实：**客户端与 API 共用订阅额度及使用窗口，换工具或 Key 不重置；客户端专属优惠不自动适用于 API。套餐模型、余额和限制以对应账户／工作区当前信息为准。[OpenDesign 订阅、充值与额度](https://open-design.ai/zh/help/billing/)

**推论：**durio 应区分本地服务配置删除与服务端 Key 撤销；协议、地址及实际模型仍须逐项验证。**未知：**本次未确认用户实际模型、套餐、Base URL 或余额，也未验证 tools、stream、reasoning、usage 与完整 Trace 覆盖。仅公开网页核对，未登录、读取凭证、请求 API 或安装 CC Switch。
