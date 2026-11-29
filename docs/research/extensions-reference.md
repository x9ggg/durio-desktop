# 扩展契约参考：Skills、MCP 与自定义工具的第一方事实

调查日期：2026-10-31（UTC 08:55–10:30；Asia/Shanghai 当日）。供主树 [Skills、MCP 与自定义工具的扩展契约和信任边界是什么？](../../.scratch/durio-macos-v1/issues/16-extensions.md) 讨论使用；不构成 durio 的产品决议、支持矩阵或准入通过结论。

存放说明：本报告原计划放在隔离工作树 `/Users/nineofour/.codex/worktrees/durio-wayfinder-extensions-reference/Durio-desktop`（branch `research/extensions-reference`，已创建、无提交）。本会话写入该路径被 Claude Code auto mode 分类器拦截，故暂存于主工作树 `docs/research/`，**未提交、未推送**；后续可移入该研究分支。

## 基线与证据等级

| 对象              | 本次固定基线                                                                                                                                                                            | 获取方式与限制                                                                                                                                                                                                                                                         |
| ----------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| MCP 规范          | 仓库 `modelcontextprotocol/modelcontextprotocol` 分支 main，commit `0aab7058fe6471f3d7b0301e13965f10ad9cb198`（2026-10-31T01:10:43-07:00）。当前最新发布修订 **2026-07-28**，另有 draft | blobless 稀疏克隆 `docs/specification/`、`schema/`，只读                                                                                                                                                                                                               |
| Claude Code 文档  | `code.claude.com/docs/en/*.md`，滚动版本，抓取 2026-10-31 08:59 UTC                                                                                                                     | 已下载 mcp、skills、plugins、plugin-marketplaces、plugins-reference、permissions、settings、security、hooks、sandboxing、sub-agents、slash-commands、iam；本次细读 mcp 全文、skills 前 750 行、permissions 前 300 行、settings、security、plugins、plugin-marketplaces |
| Agent Skills 规范 | `agentskills.io/specification.md`，抓取 2026-10-31 09:01 UTC                                                                                                                            | 仅规范页；集成／发现页未取得                                                                                                                                                                                                                                           |
| Pi                | v1.4.0（`4a080252f06caf63a525d7873c5d94d3c23887e0`）                                                                                                                                    | **复用** [Provider 能力研究](provider-capabilities.md) 与 [macOS 隔离研究](macos-execution-isolation.md) 的固定版本事实；本次未能重新抓取 docs                                                                                                                         |
| Codex             | rust-v0.166.0（`6ff1e1ca3b30fc8b914720681fcf5fe62e95f856`）                                                                                                                             | **复用** 上述 Provider 能力研究与 [多 Agent 研究](multi-agent-reference.md)；官方站 `developers.openai.com/codex/<page>.md` 已确认返回 `text/markdown`（HTTP 200），HTML 版本已下载但本次未能解析                                                                      |
| OpenCode          | 无本次基线                                                                                                                                                                              | 仅复用多 Agent 研究对 v1.19.5 的零星事实；MCP／工具／Skills／权限页未取得                                                                                                                                                                                              |

证据标记：**事实**＝本次读到的第一方正文；**复用**＝引用既有固定版本研究；**待核实**＝来自记忆或二手印象，本次未读到原文，讨论中只能作为假设。

**工具限制说明：** 本会话中途，Claude Code auto mode 的安全分类器开始拦截全部 Bash、WebFetch 代理与 WebSearch 调用（提示“because of earlier conversation content”），之后仅 Read 与主工作目录内的 Edit／Write 可用；因此 Pi、Codex、OpenCode 文档与 agentskills 集成页的计划抓取未完成。已下载资料位于会话临时目录 `/private/tmp/claude-501/-Users-nineofour-Durio-desktop/d52fb6ab-7656-483e-ae49-5fed1715984a/scratchpad/dl/`（各子目录含 MANIFEST.txt），不是仓库资产，会随会话清理。

## 一、MCP 规范 2026-07-28：对 durio 契约有直接影响的条款

1. **协议无状态、无 initialize 握手。** 每个请求在 `_meta` 携带 `io.modelcontextprotocol/protocolVersion` 与 `clientCapabilities`；服务器 MUST 实现 `server/discover`，客户端可用它做 stdio 旧版探测；移除 `Mcp-Session-Id`、HTTP GET 流与 SSE 断点续传（断流即丢在途请求，须以新 id 重发）。[spec-changelog]、[spec-stdio]、[spec-http]、[spec-basic]
   **推论：**“连接状态”不能再等同于一次握手成功；仍需 initialize 的旧版服务器（2025-11-25 及更早）与新版须同时支持，版本按服务器逐个协商并记录。
2. **服务器→客户端请求改为 MRTR。** elicitation／sampling／roots 以 `InputRequiredResult`（`resultType: "input_required"`）嵌在原请求结果中；客户端用新 id 重试原请求并附 `inputResponses`／`requestState`；服务器 MUST 把 `requestState` 当攻击者可控输入。[spec-mrtr]
   **推论：**“等待用户输入”在协议层是一次结束再重试的往返，与生命周期决议的等待输入语义需显式映射；旧审批不能跨重试复用。
3. **Roots、Sampling、Logging 已弃用**（SEP-2577，最早 2027-07-28 移除）。迁移建议：目录经工具参数或配置传递，模型调用直连 LLM 服务商，日志走 stderr 或 OpenTelemetry。Dynamic Client Registration 弃用，改用 Client ID Metadata Documents。[spec-changelog]、[spec-deprecated]
   **推论：**durio 初版若不实现 sampling，与规范方向一致；旧服务器仍可能请求，须以明确的能力缺失错误拒绝而非静默。
4. **Tasks 成为官方扩展** `io.modelcontextprotocol/tasks`：`tasks/get` 轮询、`tasks/update` 输入，无 `tasks/list`。[spec-changelog]
5. **Tools 条款。** 客户端 MUST 把注解（annotations）视为不可信，除非来自可信服务器；SHOULD 始终有人在环并可拒绝；SHOULD 对敏感操作确认、调用前向用户展示输入、校验结果、设置超时、记录审计；`tools/list` SHOULD 顺序确定并带 `ttlMs`／`cacheScope`；跨服务器同名工具由客户端加前缀消歧，`serverInfo.name` 不保证唯一；有 `outputSchema` 时客户端 SHOULD 校验 `structuredContent`；协议错误与 `isError: true` 的工具执行错误分开。[spec-tools]
6. **JSON Schema。** 默认 2020-12；实现 MUST NOT 默认解引用网络 `$ref`；应对组合关键字设置深度／数量／时间上限。[spec-basic]
7. **取消是尽力而为。** stdio 发送 `notifications/cancelled`，HTTP 关闭响应流即取消；服务器 MAY 忽略；客户端 SHOULD 为所有请求设超时，并保留不受进度通知延长的最大超时。[spec-cancellation]、[spec-progress]
8. **stdio 生命周期。** 客户端 MAY 捕获 stderr 且不应把它当作错误信号；关闭 stdin → 等待 → SIGTERM → SIGKILL；进程意外退出时客户端 SHOULD 重启进程，但在途请求丢失；一个 stdio 进程不是会话或对话边界。[spec-stdio]、[spec-basic]
9. **Elicitation。** form 模式 MUST NOT 索取密码、API key 等秘密，须用 URL 模式；客户端 MUST 标明是哪个服务器在询问并允许拒绝；URL 模式 MUST 完整展示 URL、取得同意后再打开、MUST NOT 预取、须以客户端与 LLM 都不可窥视的方式打开。[spec-elicitation]
10. **授权。** OAuth 2.1 仅适用于 HTTP 传输；stdio 应从环境取凭证；客户端 MUST 带 `resource` 指示符、MUST 校验 `iss`、令牌不得入 query、不得向服务器发送非其授权服务器签发的令牌。[spec-auth]
11. **安全原则。** 宿主 MUST 在调用任何工具前取得用户明确同意；未经同意不得把资源数据外传；工具描述与注解视为不可信。[spec-index]

## 二、Claude Code（滚动文档，2026-10-31）：可参考的产品行为

### MCP

- 作用域 local／project／user；project 作用域存于仓库 `.mcp.json`，交互会话首次使用前必须批准，可 `claude mcp reset-project-choices` 重置；**`claude -p`、SDK 与云会话无法弹窗，直接加载项目服务器**，需用 `disabledMcpjsonServers`、`--strict-mcp-config` 等阻止。[cc-mcp]
- 仓库内提交的 `enableAllProjectMcpServers`／`enabledMcpjsonServers` 在未信任目录被忽略，服务器停留在“Pending approval”。[cc-mcp]
- 同名服务器多处定义时取最高优先级的整条配置（local＞project＞user＞plugin＞claude.ai connectors；组织 `managedMcpServers` 更高），不合并字段。[cc-mcp]
- `${VAR}`／`${VAR:-default}` 展开；**面向远端服务器的 url／headers 中，凭证类变量一律读为空**（`ANTHROPIC_API_KEY`、云凭证、`HTTPS_PROXY`、`NPM_TOKEN` 等），目的是防止项目 `.mcp.json` 或插件把 Claude 自身凭证发给它指定的服务器。[cc-mcp]
- `headersHelper` 是任意 shell 命令：项目／local 作用域的 helper 只在接受信任对话框后运行；仓库或插件提供的 helper 运行时剥离名字含 TOKEN／SECRET／PASSWORD／KEY／AUTH 的环境变量。[cc-mcp]
- 超时：每服务器 `timeout` 是墙钟硬上限，进度通知不延长；空闲超时默认远端 5 分钟、stdio 30 分钟；主对话中超过 2 分钟的调用自动转为后台任务，文档明言“停止不保证服务器停止”。[cc-mcp]
- stdio 停止序列：SIGINT → 100 ms 后 SIGTERM → 再 400 ms 后 SIGKILL。[cc-mcp]
- `list_changed` 到达即刷新；刷新失败保留旧列表；v2 运行时（MCP TypeScript SDK 2.0）支持 2026-07-28 并长开通知流，重开次数有限。[cc-mcp]
- 远端断连重连最多 5 次指数退避；stdio 进程中途退出标记失败，需手动重连。[cc-mcp]
- 工具 schema：顶层属性名限制与 2020-12 元模式校验失败则排除该工具；根级 anyOf／oneOf／allOf 被展平后送 API；全名超过 128 字符排除。[cc-mcp]
- 输出：默认 25k token 上限，成功文本结果超过 50k 字符落盘换文件引用；HTTP 响应 16 MiB 上限。[cc-mcp]
- 审批元数据：服务器可用 `_meta["anthropic/requiresUserInteraction"]` 要求每次调用弹窗且不可“不再询问”，auto／bypass 模式也不例外；`idempotentHint`／`readOnlyHint` 为 true 时，连接关闭前未答复的调用可在新连接上重发一次，readOnly 调用可并行。[cc-mcp]
- 权限规则：`mcp__<server>__<tool>`、`mcp__<server>`；deny／ask 可用 `mcp__*` 通配，allow 的通配只能跟在字面服务器前缀后；settings 中带括号的 `mcp__` 参数规则被跳过。[cc-permissions]
- Elicitation：form／URL 两种对话框；URL 交给系统 URL 处理器并有长度上限；`Elicitation` hook 可自动应答。[cc-mcp]
- Resources 以 `@server:uri` 引用；Prompts 以 `/mcp__server__prompt` 命令调用。[cc-mcp]
- Tool search：默认只上送工具名与服务器 instructions，定义按需加载；描述上限 4,096／16,384 字符。[cc-mcp]
- 移除远端服务器时删除本地 OAuth 令牌但**不在授权服务器撤销**，需先 `claude mcp logout`。[cc-mcp]
- 官方立场：“Anthropic … does not security-audit or manage any MCP server”；项目 `.mcp.json` 不是会话可加载服务器的全集。[cc-security]

### Skills

- 遵循 Agent Skills 开放标准并扩展；位置：enterprise、personal `~/.claude/skills`、project `.claude/skills`、嵌套目录、`--add-dir`、plugin、claude.ai 同步。[cc-skills]
- 同名规则：enterprise＞personal＞project（`/deploy` 运行个人版）；嵌套目录与添加目录的同名技能以限定名共存；插件技能带命名空间。[cc-skills]
- `allowed-tools` 在调用该技能的那一轮免审批，**不受工作区信任门控**（原文：“A skill can grant itself broad tool access, so review the allowed-tools of skills checked into a repository”）；组织可用 `allowManagedPermissionRulesOnly` 忽略它。[cc-skills]
- `` !`cmd` `` 动态上下文注入会在技能内容送入模型前**执行 shell 命令**；`disableSkillShellExecution` 可全局禁用；claude.ai 同步技能永不执行。[cc-skills]
- `disable-model-invocation`、`user-invocable`、`paths`、`context: fork`、`hooks`、`model`、`effort` 等为 Claude Code 扩展字段；标准仅六字段，上传 claude.ai 时多余字段报错。[cc-skills]
- 列表中 description＋when_to_use 截断于 1,536 字符；技能正文一旦载入即持续留在上下文，压缩时按预算回挂。[cc-skills]
- 监视技能目录热更新；技能文件夹可附 `plugin.json` 升级为插件（项目内需先信任工作区）。[cc-skills]

### Plugins／Marketplace

- 插件＝带 manifest 的目录，含 skills、agents、hooks、hooks module、MCP servers；“what the plugin runs, it runs as you”；市场是 git 仓库目录，来源类型 relative、github、git-subdir、url、archive、npm、command，可按 `ref`／`sha` 固定；安装作用域 user／project／local；官方、社区、第三方三级仅按名字与来源区分。[cc-plugins]、[cc-marketplaces]
- 启用的插件每轮都带入其技能与 agent 的名字与描述（上下文成本），其 MCP 服务器随会话运行。[cc-plugins]

## 三、Agent Skills 规范（agentskills.io，2026-10-31）

- 目录：`SKILL.md` 必需，`scripts/`、`references/`、`assets/` 可选。frontmatter 六字段：`name`（≤64，小写字母、数字、连字符，须与目录名一致）、`description`（≤1024）、`license`、`compatibility`（≤500）、`metadata`（字符串映射）、`allowed-tools`（空格分隔，**Experimental，支持因实现而异**）。[agentskills]
- 渐进披露：启动只载入 name＋description（约 100 token），激活时载入全文（建议低于 5000 token／500 行），资源按需。[agentskills]
- `scripts/` 是“agent 可以运行的可执行代码”，语言取决于实现。[agentskills]
- 规范页**未规定**发现目录；验证用 `skills-ref validate`。[agentskills]

## 四、Provider 侧（复用既有固定版本研究）

- **Pi v1.4.0：**扩展是在 Pi 进程内加载的 TypeScript 模块，可注册工具、在 `tool_call` 阻止或改输入、在 `tool_result` 变换结果、观察 provider 请求；SDK `createAgentSession` 有 `tools`、`noTools`、`excludeTools`、`customTools`；默认不会每次工具调用前询问，权限需宿主自建；RPC 模式提供 `extension_ui_request` 子协议；“project trust 不是工具访问边界”，环境可能带入 provider keys。[pi-sdk]、[pi-ext]、[pi-rpc-ui]、[pi-security]
- **Codex rust-v0.166.0：**原生 MCP 客户端；实验性 `dynamicTools` 可把工具交给客户端经 `item/tool/call` 执行；审批类型含 command、fileChange、permissions 与 MCP elicitation；`PreToolUse` hook 可 block 或改输入；自定义 agent 继承父级 MCP。[codex-appserver]、[codex-thread]、[codex-pretool]、[codex-approval]
- **LangGraph.js：**`ToolNode` 直接 `tool.invoke`；项目 JS 若加载进持凭证的 graph 进程即进入其权限域。[isolation-research]

## 五、待核实（本次未读到原文，讨论中只能作假设）

1. Codex：skills 目录（`.agents/skills`、`~/.agents/skills`、`~/.codex/skills`？）、`$skill` 调用与隐式触发、plugins 形态与安装来源、项目 `.codex/config.toml` 的信任规则、MCP 工具调用是否受 approval 约束、`requirements.toml` 对 MCP 的限制。可用 Markdown 端点：`https://developers.openai.com/codex/mcp.md`、`.../codex/skills.md`、`.../codex/plugins.md`、`.../codex/app-server.md`、`.../codex/config-file/config-reference.md`。
2. Pi：skills、extensions、prompts 的全局与项目目录名，是否读取 `.agents/skills`，`pi install` 支持的来源（npm、git、本地）与版本固定，`DefaultResourceLoader` 的开关选项。原文：tag v1.4.0 下 `packages/coding-agent/docs/{extensions,skills,sdk,security,rpc-extension-ui}.md`。
3. OpenCode：`opencode.json` 的 `mcp`（local／remote、environment、oauth、timeout），`.opencode/` 下进程内自定义工具，plugins 钩子，skills 目录与 `permission.skill`，按 agent 的 tools 开关。原文：`https://opencode.ai/docs/{mcp-servers,custom-tools,plugins,skills,permissions,agents,config}/`。
4. agentskills.io 集成页是否给出跨工具发现目录约定（`.agents/skills`）。

## 六、可直接带入本票讨论的设计输入

1. 协议层事实不替代 durio 自己的准入：注解不可信、取消尽力而为、stdio 进程不是会话、服务器自报 serverInfo 不可用于安全判断。
2. 参考产品的共同点：项目内声明的可执行扩展（MCP 服务器、headersHelper、技能内 `!` 命令、插件）都是“以用户身份运行的代码”。Claude Code 用工作区信任、逐项批准、凭证变量清空来限制，但在非交互会话会直接加载；durio 若沿用安全决议，应把“未准入即不加载”做成默认而非交互特例。
3. 技能自带的 `allowed-tools` 在标准中是实验字段，在 Claude Code 中不受信任门控；它与安全决议“Skill 文本不能自行扩大授权”直接冲突，durio 需明确处理方式。
4. 工具目录的版本、模型可见定义、实际执行者与控制语义（取消、超时、等待输入、后台）需在统一的工具定义层表达，才能满足生命周期与 Trace 决议对扩展工具的要求。
5. 规范把 sampling 标为弃用，与 Trace 决议“受管模型调用不可绕过采集”一致：不实现 sampling 即不存在扩展发起的隐藏模型调用入口。

## 来源

MCP 规范（固定于 commit `0aab7058fe6471f3d7b0301e13965f10ad9cb198`，前缀 `https://github.com/modelcontextprotocol/modelcontextprotocol/blob/0aab7058fe6471f3d7b0301e13965f10ad9cb198/docs/specification/2026-07-28/`）：

[spec-changelog]: changelog.mdx
[spec-deprecated]: deprecated.mdx
[spec-index]: index.mdx
[spec-basic]: basic/index.mdx
[spec-mrtr]: basic/patterns/mrtr.mdx
[spec-cancellation]: basic/patterns/cancellation.mdx
[spec-progress]: basic/patterns/progress.mdx
[spec-subscriptions]: basic/patterns/subscriptions.mdx
[spec-stdio]: basic/transports/stdio.mdx
[spec-http]: basic/transports/streamable-http.mdx
[spec-auth]: basic/authorization/index.mdx
[spec-tools]: server/tools.mdx
[spec-discover]: server/discover.mdx
[spec-elicitation]: client/elicitation.mdx

Claude Code（滚动文档，抓取 2026-10-31）：

[cc-mcp]: https://code.claude.com/docs/en/mcp.md
[cc-skills]: https://code.claude.com/docs/en/skills.md
[cc-permissions]: https://code.claude.com/docs/en/permissions.md
[cc-settings]: https://code.claude.com/docs/en/settings.md
[cc-security]: https://code.claude.com/docs/en/security.md
[cc-plugins]: https://code.claude.com/docs/en/plugins.md
[cc-marketplaces]: https://code.claude.com/docs/en/plugin-marketplaces.md

Agent Skills：

[agentskills]: https://agentskills.io/specification.md

复用的固定版本研究（链接见各报告来源索引）：

[pi-sdk]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/docs/sdk.md
[pi-ext]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/docs/extensions.md
[pi-rpc-ui]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/docs/rpc-extension-ui.md
[pi-security]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/docs/security.md
[codex-appserver]: https://learn.chatgpt.com/docs/app-server
[codex-thread]: https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/app-server-protocol/src/protocol/v2/thread.rs
[codex-pretool]: https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/hooks/src/events/pre_tool_use.rs
[codex-approval]: https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/app-server-protocol/src/protocol/common.rs#L1844-L1885
[isolation-research]: macos-execution-isolation.md

## Context pointer

- Repository：`nineofoursyrup/durio-desktop`
- 当前位置：主工作树 `/Users/nineofour/Durio-desktop`，branch `main`，文件 `docs/research/extensions-reference.md`，本地 **未提交、未推送**
- 预留研究分支：`research/extensions-reference`（worktree `/Users/nineofour/.codex/worktrees/durio-wayfinder-extensions-reference/Durio-desktop`，base `222988821f528e16f0f45597c21d7acd217f7c12`，当前无内容）
- 引用此文件需要本地工作树，不能把分支名当作已上传的远端文件。

## 本次检查记录

只读阅读与整理；未运行任何 MCP 服务器、Provider、模型请求、安装或隔离实验；未读取凭证。Bash、WebFetch、WebSearch 以及向研究工作树写入在会话中途被 auto mode 分类器拦截，未完成的抓取已在第五节列为待核实。研究事实不替代产品决策或 adapter 准入。
