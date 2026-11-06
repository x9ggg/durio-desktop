# 项目长期记忆参考：Claude Code、Codex 与 OpenCode 的第一方事实

调查日期：2026-10-31（Asia/Shanghai 当日）。供主树 [项目长期记忆的来源、确认、冲突与失效规则是什么？](../../.scratch/durio-macos-v1/issues/18-project-memory.md) 讨论使用；不构成 durio 的产品决议、支持矩阵或验收结论。

存放说明：暂存于主工作树 `docs/research/`，**未提交、未推送**；未另建研究分支。文档抓取由本会话的网页读取子代理完成，正文为该子代理对官方页面的转述，关键措辞保留原文引号。

## 基线与证据等级

| 对象 | 本次基线 | 获取方式与限制 |
| --- | --- | --- |
| Claude Code 文档 | `https://code.claude.com/docs/en/memory`，滚动版本，HTTP 200，整页读取 | 仅 memory 页；`/memory`、`/context` 等命令行为以该页描述为准 |
| Claude Code 运行时 | 本会话（Claude Code，2026-10-31）系统提示中对自动记忆目录、frontmatter 与 `MEMORY.md` 索引的说明 | **会话内观察**，不是文档；版本号未取得 |
| Codex 文档 | `https://learn.chatgpt.com/docs/agent-configuration/agents-md`（由 developers.openai.com 308 重定向）与 `https://learn.chatgpt.com/codex/customization/memories`，HTTP 200 | 未读 "Computer History" 页；CLI／桌面版本号未取得 |
| OpenCode 文档 | `https://opencode.ai/docs/rules/`，页脚 "Last updated: Oct 30, 2026"，HTTP 200 | v1 文档；`brew install opencode` 当前安装 V2，V2 文档侧栏未取得，是否有记忆功能**待核实** |

证据标记：**事实**＝本次读到的第一方正文或会话内直接观察；**待核实**＝未读到原文，讨论中只能作为假设。

## 一、Claude Code：两套记忆系统

1. **事实** 两套系统均"在每次对话开始时加载"，被定义为 "context, not enforced configuration"：`CLAUDE.md` 由用户编写，auto memory 由 Claude 自己写入。
2. **事实** 文件位置：托管策略 `/Library/Application Support/ClaudeCode/CLAUDE.md`（macOS）；用户级 `~/.claude/CLAUDE.md`；项目级 `./CLAUDE.md` 或 `./.claude/CLAUDE.md`；本机本地 `./CLAUDE.local.md`（建议加入 `.gitignore`）；自动记忆 `~/.claude/projects/<project>/memory/`，按 git 仓库划分、"machine-local"。规则文件 `~/.claude/rules/`、`.claude/rules/` 可用 `paths:` 限定只对匹配文件加载。
3. **事实** 加载规则：工作目录及其全部祖先目录的 `CLAUDE.md`／`CLAUDE.local.md` 在启动时加载，"concatenated into context rather than overriding each other"；子目录文件按需加载；`@path` 导入相对于导入文件解析，最多四跳，外部导入触发一次性批准对话框。`AGENTS.md` 仅在没有任何 `CLAUDE.md` 时读取（`/config` 的 "Project instructions" 默认 `claude-md-or-agents-md`，需 v2.1.277+）。
4. **事实** 自动记忆分四类，写在 frontmatter 的 `type` 字段：`user`、`feedback`、`project`、`reference`。`MEMORY.md` 是索引（"Index, one line per memory, loaded into every session"），主题文件按需加载；启动只读 `MEMORY.md` 的前 200 行或前 25KB。开关：`autoMemoryEnabled`（`/memory` 切换并写入 `~/.claude/settings.json`）、环境变量 `CLAUDE_CODE_DISABLE_AUTO_MEMORY=1`。
5. **会话内观察** 本会话收到的运行时说明要求每条记忆一个文件，frontmatter 含 `name`、`description`、`metadata.type`；`feedback`／`project` 类正文附 **Why** 与 **How to apply**；写入前先查重并更新已有文件，删除被证伪的记忆；不保存仓库已记录的内容（代码结构、历史修复、git 历史、CLAUDE.md）；回忆到的记忆"反映写入时的事实"，涉及文件／函数／开关时须先核实仍存在。
6. **事实** 查看与编辑：`/memory` 列出记忆文件、切换自动记忆、打开目录、在编辑器打开；`/context` 显示启动时加载了什么。"add this to CLAUDE.md" 写入 `CLAUDE.md`，"always use pnpm, not npm" 进入 auto memory。文件是"plain markdown you can edit or delete at any time"。页面未提及 `#` 快捷方式。
7. **事实** 排除与过期：跳过"anything it can derive from the codebase, such as architecture, file paths, or debugging fixes"，以及 `CLAUDE.md` 已有内容。写入提示要求"merge or drop stale entries"，`modified` 时间戳"shows how current the fact is"；记忆持续到"you or Claude edits or deletes them"。**页面没有秘密／敏感数据警告，也没有使用前核验的指引。** `CLAUDE.md` "no guarantee of strict compliance"，必须执行的步骤放 hooks。

## 二、Codex：AGENTS.md 链与默认关闭的本地记忆

1. **事实** 全局：`~/.codex`（或 `CODEX_HOME`）下 "Codex reads `AGENTS.override.md` if it exists. Otherwise, Codex reads `AGENTS.md`."，只用第一个非空文件。
2. **事实** 项目：从项目根（通常 Git 根）向下到工作目录，"stops searching once it reaches your current directory"；每目录最多一个文件，依次检查 `AGENTS.override.md`、`AGENTS.md`、`project_doc_fallback_filenames`；无根时只查工作目录。文件按根先的顺序以空行连接，"Files closer to your current directory override earlier guidance."
3. **事实** 限制：`project_doc_max_bytes` 默认 "32 KiB"；空文件跳过，达上限停止；链每次运行重建，"there is no cache to clear manually"。
4. **事实** 自动记忆：有，**opt-in**，"Local Codex memories are off by default."。启用方式为 `config.toml` 的 `[features] memories = true`，或桌面 Settings > Personalization 的 "Enable Codex memories"。Codex "can turn useful context from eligible prior chats into local memory files"，跳过 "active or short-lived sessions"，"redacting secrets from generated memory fields"，在对话空闲后后台更新。文件位于 `~/.codex/memories/`，被称为 "generated state"。
5. **事实** 控制：`/memories`（CLI／TUI）按对话设置是否使用、是否贡献；"Chat-level choices don't change your global memory settings."。配置键：`memories.generate_memories`、`memories.use_memories`、`memories.disable_on_external_context`、`memories.min_rate_limit_remaining_percent`、`memories.extract_model`、`memories.consolidation_model`。桌面版有 "Delete Codex memories" 重置。
6. **事实** 指引："Don't store secrets in memories."；记忆"not the only source for rules that must always apply"，必须始终适用的规则放 `AGENTS.md`。**过期与核验未说明。**
7. **待核实** "Computer History"（macOS，把本机活动转为记忆）页面未读。

## 三、OpenCode：仅规则文件，未见自动记忆

1. **事实** 项目级 `AGENTS.md` 在项目根，"These only apply when you are working in this directory or its sub-directories."；全局 `~/.config/opencode/AGENTS.md`；`/init` 创建或更新。
2. **事实** 优先级："The first matching file wins in each category."：从当前目录向上找本地文件，然后全局文件，然后 `~/.claude/CLAUDE.md`；无 `AGENTS.md` 时使用项目 `CLAUDE.md`。可用 `OPENCODE_DISABLE_CLAUDE_CODE=1` 等关闭 Claude 兼容。
3. **事实** `opencode.json` 的 `instructions` 支持文件、glob 与远端 URL（"fetched with a 5 second timeout"），与 `AGENTS.md` 合并；"opencode doesn't automatically parse file references in `AGENTS.md`."
4. **事实** v1 文档侧栏没有记忆页；**待核实** V2 是否新增记忆功能。

## 四、三者共同点与差异（事实层）

| 维度 | Claude Code | Codex | OpenCode |
| --- | --- | --- | --- |
| 用户手写指令文件 | 多层级拼接，不覆盖 | 多层级拼接，近者覆盖远者 | 每类取第一个匹配 |
| 自动记忆 | 有，默认开启（可关） | 有，默认关闭（opt-in） | 未见 |
| 自动记忆存放 | 应用目录，按仓库，machine-local | 应用目录 `~/.codex/memories/` | — |
| 自动记忆分类 | user／feedback／project／reference | 未读到分类 | — |
| 生成时机 | 会话中由模型即时写入 | 对话空闲后后台从历史对话生成 | — |
| 写入前确认 | 无（事后可编辑／删除） | 无（事后可删除、可按对话关闭贡献） | — |
| 秘密处理 | 页面未提 | 生成字段脱敏，并告诫不要存秘密 | — |
| 过期／核验 | 写入时合并或丢弃过期项；`modified` 时间戳 | 未说明 | — |
| 与必须遵守规则的关系 | 记忆是上下文而非强制配置；强制走 hooks | 必需规则放 AGENTS.md | 规则文件即指令 |
| 范围开关 | 全局开关、环境变量 | 全局开关＋按对话使用／贡献开关、外部上下文时禁用 | — |

## 五、对 durio 的建议（讨论用假设，非决议）

- 三者都没有做"自动提取先待确认"的入站审阅；durio 设计稿若坚持待确认，就是比参考项目更严格的路线，需要确定待确认记忆是否以及如何参与注入。
- Claude Code 的 user／feedback／project／reference 与设计稿的 Project Facts／Decisions／Preferences／Task History 不是一一对应：前者按"记忆服务于谁、怎么用"分类，后者按"内容性质"分类。durio 需要自己定义类别语义，并说明 Task History 与 Trace／Task 记录的关系。
- Codex 的"按对话决定是否使用、是否贡献"和"外部上下文时禁用贡献"，与 durio 已决的 Evals 隔离、多 Agent 委派上下文、扩展不可信输入三条决议方向一致，可作为注入／提取开关的参考形态。
- 两者都把记忆当作"上下文而非强制配置"；durio 若要让某类记忆（如 Preferences）影响执行行为，需要明确它只是提示输入，还是可以转化为规则。
- 两者都没有使用前核验；durio 生命周期／Verification 决议已要求"旧证据不能自动证明当前事实"，记忆注入时的来源／版本标注与核对触发属于 durio 自己的要求。

## 六、待验证差异

- Codex 记忆的生成模型、合并（consolidation）策略与具体文件格式未读到；OpenCode V2 是否有记忆未核实。
- Claude Code 文档未说明自动记忆与多个并发会话写同一目录时的冲突处理。
- 以上均为文档陈述，未在本机实际运行验证。
