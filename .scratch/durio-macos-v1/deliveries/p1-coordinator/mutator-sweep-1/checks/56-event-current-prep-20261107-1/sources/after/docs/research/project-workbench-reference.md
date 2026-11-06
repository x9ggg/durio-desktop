# 项目工作台参考：项目打开、切换与基础编辑的第一方事实

调查日期：2026-10-31。供 [项目打开、切换与基础编辑工作台应提供怎样的完整体验？](../../.scratch/durio-macos-v1/issues/22-project-workbench.md) 讨论使用。本文只整理事实和建议，不构成 durio 的产品决议、支持矩阵或验收结论。

存放说明：写在主工作树 `docs/research/`，**未提交、未推送**。

## 基线与证据等级

| 对象 | 本次固定基线 | 获取方式与限制 |
| --- | --- | --- |
| Claude Code 文档 | `code.claude.com/docs/en/<page>.md`，滚动版本，2026-10-31 抓取 | 已读：desktop、sessions、permissions、memory、settings、security、cli-reference、checkpointing、claude-directory（`iam` 页 TLS 失败，未取得） |
| Codex 文档 | `developers.openai.com/codex/*.md` 已 308 跳转到 `learn.chatgpt.com/docs/*.md`，2026-10-31 抓取 | 已读：config-basic、config-advanced、config-reference（片段）、agents-md、projects、environments/git-worktrees、code-review、developer-commands、agent-approvals-security、sandboxing |
| OpenCode | 文档 `opencode.ai/v2/docs/*`（V2）；源码 `anomalyco/opencode` tag **v2.2.5**（`9bbb8ce18c80f099e0e448775f59d965ead40a21`，2026-10-30） | 已读：v2 config、instructions、permissions、snapshots、cli/web；源码 `packages/core/src/project.ts`、`filesystem/watcher.ts`、`packages/desktop/README.md` |
| VS Code | 源码 tag **1.144.0**（`2c33b50b16c472efe58357d1d2a8a5414bc23fbf`）；文档 `microsoft/vscode-docs` main `5a54a294d553935c53374f43c668e37d08f0118e` | 源码只读取了设置注册和编辑器错误处理相关文件；`docs/reference/default-settings.md` 只是占位页 |
| Monaco Editor | npm `monaco-editor@0.57.0`（2026-09-24 发布）；仓库 tag `v0.57.0`（`d61824269f1377111d34306e4a47172327777083`） | 已读：README、CHANGELOG、docs/integrate-esm.md，以及 `monaco-lsp-client/`、`src/languages/` 的目录结构 |
| Tauri 2 | `tauri` crate **2.12.5**（tag `tauri-v2.12.5`，`993038c49185307dfc895ab7657d77ca0d5ed7c7`）；plugins-workspace v2 `74a44c1d5694324b7fb9ba5ee9271a3096da9387`（`tauri-plugin-fs` 2.7.1）；tauri-docs v2 `ec113a503f1c195e3ccfda705f3f5cfe608093bd` | 已读：plugin/file-system、plugin/dialog、security/scope 文档；`plugins/fs/src/watcher.rs`、`plugins/fs/Cargo.toml`、`plugins/dialog/src/commands.rs`；`packages/api/src/webview.ts`、`crates/tauri/src/app.rs` |
| Apple | `developer.apple.com/tutorials/data/documentation/*.json`（滚动）；FSEvents Programming Guide（archive） | 已读：五个 `NS*UsageDescription` 键、`noteNewRecentDocumentURL(_:)`、File System Events 概览，以及 archive 指南的部分章节 |
| GitHub Linguist | tag `v9.7.0`，`docs/how-linguist-works.md` | 只读了这一页 |

证据标记：**事实**指本次读到的第一方正文或源码；**推论**是由事实推出的结论；**待核实**指来自记忆或二手资料、本次未读到原文的内容。

工具说明：`gh` 账号返回 “account suspended”，GitHub REST API 未认证请求被限流，所以源码一律通过 `git ls-remote`／blobless clone／`raw.githubusercontent.com` 按 tag 读取。Grok CLI 未调用。本会话的 `grok-go` MCP 连接失败（ECONNREFUSED），本文所有结论都直接来自第一方资料。下载件放在会话临时目录 `/private/tmp/claude-501/-Users-nineofour-Durio-desktop/c5eee61d-7fe1-41ba-abfa-17ecfb4584b9/scratchpad/dl/`，不是仓库资产。

---

## 第一部分：参考项目的已知事实

### A1. 项目根与多目录

**Claude Code**
- 启动目录就是会话的 primary working directory，可以用 `/cd` 移动。另外有三种方式扩展可访问目录：`--add-dir`（启动时）、`/add-dir`（会话中）、settings 的 `additionalDirectories`（持久）。附加目录**只授予文件访问权，不作为配置根**。只有 `--add-dir`／`/add-dir` 加入的目录会例外加载少数几类配置，settings 中 `additionalDirectories` 列出的目录不加载任何配置。[cc-permissions §Working directories、§Additional directories grant file access, not configuration]
- `--add-dir` 会校验路径存在且是目录。大多数网络路径（例如 UNC）不能作为工作目录，因为查找它可能联系目标主机。[cc-cli-reference `--add-dir`；cc-permissions]
- `/cd` 保留对话，并加载新目录的 CLAUDE.md、`.mcp.json` 等。新目录未受信任时，信任提示会列出该目录 settings 将激活的 allow 规则、附加目录、hooks 和 helper；用户拒绝就留在原目录。[cc-permissions §Move the session to another directory]
- Desktop：新会话在提示框下方选择 Environment、**Project folder**、权限模式和模型；会话运行中可以“Add folder”，加入的目录不使用 worktree。[cc-desktop §Start a session、§Add folders to a session]

**Codex**
- 项目根检测：从工作目录向上查找，遇到含 `.git` 的目录即为根；可用 `project_root_markers` 自定义（如 `[".git", ".hg", ".sl"]`）；设为 `[]` 时不向上查找，当前目录即根。[codex-config-advanced §Project root detection]
- CLI 把启动目录当作本次对话的项目，`--cd`／`-C` 可显式指定；需要写更多目录时，文档建议用 `--add-dir`，不要用 `danger-full-access`。[codex-projects（cli 分节）；codex-developer-commands]
- 桌面 app 的 **Projects** 视图同时容纳 ChatGPT 项目和本地项目。一个本地项目可以挂多个文件夹，其中一个是 **primary**（“Make primary”）。新对话从 primary 启动，Git 操作和 `AGENTS.md`／skills／`config.toml` 的自动发现也以 primary 为准；secondary 文件夹可以搜索、读取、编辑，但不自动发现项目文件。远程项目目前只支持一个文件夹。[codex-projects §Use local projects for folders and codebases]
- IDE 扩展把 IDE 中打开的文件夹或工作区当作项目；多根工作区需要为对话选一个根。[codex-projects（ide 分节）]

**OpenCode v2.2.5（源码）**
- `Project.root` 只走文件系统：从输入路径逐级向上查找 `.git`／`.hg`，不执行 VCS 命令（注释写明权限检查会用到它）。[oc-src `packages/core/src/project.ts` L49-63]
- 项目 ID：Git 依次取 **规范化 remote URL 的哈希**（`git-remote:<host>/<path>`）、缓存在 git common dir 下 `opencode` 文件中的 ID、**根提交哈希**；Mercurial 取缓存 ID 或 `roots(all())` 中排序最小的 changeset；非 VCS 目录取 `Hash.fast("directory:<abs path>")`。[oc-src project.ts L290-436]
- 同一 remote 的多个 clone 共享项目 ID。只有在旧的 canonical 目录已不存在时，才把 canonical 替换成新 clone（注释：“Clones share a project ID; only replace a canonical directory that is gone”）。[oc-src project.ts L144-157]
- 后台 `sweep` 每小时检查一次：项目闲置超过 1 小时且 canonical 目录不存在时，如果还有存活的主 checkout 就切换过去，否则把项目标记为 **archived**。读取失败的路径按“存在”处理，避免误归档。[oc-src project.ts L443-485]
- `references` 配置可把本地目录或 Git 仓库作为命名的辅助上下文挂入。[oc-docs config §References]

### A2. 首次打开的信任与配置发现

**Claude Code**
- 交互会话在未受信任的文件夹启动时显示 workspace trust 对话框，`-p`／SDK 不显示。在 home 目录启动时，信任只在当次会话有效、不写盘，也没有设置能让它持久。[cc-security §Additional safeguards]
- 信任的键：在仓库内以 **git 仓库根**为键（覆盖整个仓库，嵌套仓库或 submodule 除外；worktree 用主 checkout 的根）；仓库外以启动目录为键，覆盖其子目录。信任记录保存在 `~/.claude.json` 的 per-project state 中。[cc-permissions §Project allow rules and workspace trust；cc-settings]
- 受信任前，`permissions.allow`、`additionalDirectories` 等授予能力的键不生效，`deny`／`ask` 立即生效。官方有一张表，列出“只信任了父目录”和“`-p`／SDK”两种情况下仓库内容的执行情况。表中明确写着：settings 中的 hooks、`env`、`apiKeyHelper` 等 helper 在这两种情况下**都会被使用**。[cc-permissions §What runs before you trust a folder；cc-settings]
- 指令文件：从工作目录向上加载每一级的 `CLAUDE.md`／`CLAUDE.local.md`，子目录的在访问时按需加载。默认模式 `claude-md-or-agents-md`：工作目录及其上级都没有 `CLAUDE.md`／`.claude/CLAUDE.md`／`CLAUDE.local.md` 时，才读取各级 `AGENTS.md`（需 v2.1.277+）；不读 `AGENTS.override.md`、`AGENTS.local.md` 和 `.agents/` 下的内容。[cc-memory §How CLAUDE.md files load、§AGENTS.md]
- `.claude/settings.json` 从 primary working directory 读取。[cc-settings]

**Codex**
- 只有项目受信任时才加载项目 `.codex/` 层（`config.toml`、本地 hooks、rules）；不受信任时跳过，user／system 层照常加载。[codex-config-basic；codex-config-advanced §Project config files]
- 优先级（高到低）：CLI flags／`-c` → 项目 `.codex/config.toml`（从项目根到 cwd，越近越优先，仅限受信任项目）→ profile → `~/.codex/config.toml` → 云托管默认 → `/etc/codex/config.toml` → 内建默认。[codex-config-basic]
- 信任以用户配置中的 `[projects."<path>"] trust_level` 按**路径**记录。启动时检测目录是否在版本控制下：是则推荐 `Auto`（workspace-write + on-request），否则推荐 `read-only`；“取决于设置”，在用户显式信任前可能以 `read-only` 启动。[codex-agent-approvals-security §Defaults and recommendations、§Migrate from the retired untrusted approval policy]
- `AGENTS.md`：先读全局（`~/.codex` 下 `AGENTS.override.md` 优先于 `AGENTS.md`），再从项目根逐级走到 cwd，每级依次找 `AGENTS.override.md` → `AGENTS.md` → `project_doc_fallback_filenames`，每目录最多取一个文件，按根到叶的顺序拼接，总量上限 `project_doc_max_bytes`（默认 32 KiB）。[codex-agents-md]

**OpenCode v2**
- 配置：从 cwd 一直查到文件系统根，先按“远到近”合并各级的 `opencode.json(c)`，再按同样顺序合并 `.opencode/` 中的配置，因此任何 `.opencode` 配置都覆盖任何直接配置。全局配置是 `~/.config/opencode/opencode.json(c)`，system 配置 `/etc/opencode/opencode.json` 优先于所有项目配置，macOS managed preferences（`ai.opencode.managed`）优先级最高。[oc-docs config §Locations]
- 指令：只认 `AGENTS.md`，V2 **不再把 CLAUDE.md 当作 fallback**。先加载全局文件，再加载从 workspace 向 home 方向的各级 `AGENTS.md`；workspace 在 home 之外时止于项目根。会话运行中修改上级 `AGENTS.md`，下一次模型请求前会注入 “instruction update”；嵌套目录的 `AGENTS.md` 加载后再修改，不会被自动检测。[oc-docs instructions]
- 本次所读 v2 文档中**没有 Claude Code／Codex 式的“信任此目录”对话框**。外部路径由 `external_directory` 权限动作控制，默认 allow，需要询问时要自己加 `ask` 规则。[oc-docs permissions]

### A3. 会话恢复与目录移动

**Claude Code**
- 会话记录存放在 `~/.claude/projects/<project>/<session-id>.jsonl`。`<project>` 是工作目录路径把非字母数字字符替换成 `-` 的结果，超过 200 字符时截断并追加完整路径的哈希。可见项目标识**基于路径**。[cc-sessions §Where transcripts are stored]
- auto memory 目录由 git 仓库推导：同一仓库的所有 worktree 和子目录共享一个目录，非 git 目录用项目根。[cc-memory]
- `--continue` 打开当前目录最近的会话；`--resume` 接受 ID、名称或 `.jsonl` 绝对路径，查找顺序是当前项目及其 worktree，再到本机其他项目（只有恰好一个项目匹配时才恢复）。[cc-cli-reference；cc-sessions]
- 原 worktree 已不存在时，在当前目录恢复。选中无关项目的会话时，把 `cd … && resume` 命令复制到剪贴板；如果那个项目目录已不存在，就在当前目录恢复。`/cd` 会把会话迁移到新目录的项目存储。[cc-sessions §Sessions in other worktrees and projects]
- 会话记录默认保留 `cleanupPeriodDays` = 30 天，Desktop／Cowork 的会话记录另有规则。[cc-claude-directory]

**Codex**
- `codex resume` 的 `--last` 默认限于当前工作目录，加 `--all` 放宽到全部。cwd 与会话保存的目录不同时会询问用哪个，可用 `tui.resume_cwd = "current" | "session"` 固定，显式 `--cd` 优先。对话“保留其 transcript 与记录的工作目录，而从当前工作树读文件”。[codex-developer-commands §codex resume；codex-projects（cli）]

**OpenCode**：见 A1，按 remote／根提交识别身份，canonical 目录消失后自动换到存活的 checkout 或归档。v2 文档写明“Moving a session retains its instruction state”。[oc-src；oc-docs instructions]

### A4. 桌面端：项目列表、切换、worktree 与审阅

**Claude Code Desktop**
- 侧栏是会话列表，支持 Group／Sort 和归档页；`Cmd+N` 新会话，`Ctrl+Tab` 切换，可分屏或开新窗口。[cc-desktop §Work in parallel、§Organize and find sessions]
- **Worktree** 开关默认关闭。开启后会话在 `<project-root>/.claude/worktrees/` 下的 git worktree 中运行，位置和分支前缀可配；`.worktreeinclude` 用于复制被 gitignore 的文件。会话隔离要求 Git。[cc-desktop §Run a session in its own worktree]
- 归档有未提交改动的 worktree 会话时：若 Desktop 询问，可选 “Archive anyway”（丢弃）；如果只有 untracked 文件，PR 合并后 Desktop 可能不经询问就删除它们；其他情况保留 worktree，约 30 天后删除。[cc-desktop §Keep uncommitted changes when a session is archived]
- Diff 视图按文件审阅，点击行号旁的 `+` 添加行评论，`Cmd+Enter` 一次性提交给 Claude 修改。[cc-desktop §Review changes with diff view]
- **文件面板**：本地会话可以编辑工作目录内的文件，但 `.mcp.json`、`.claude/settings.json` 等只读；云端／SSH／WSL 会话只读。**默认自动保存**，可关闭 “Auto save” 改为手动 Save／Cancel。面板提示“文件在磁盘上已变更”时，提供 **Override**（覆盖磁盘）和 **Discard**（丢弃编辑）两个操作。右键可 “Open in” 外部编辑器或 Show in Finder。[cc-desktop §Open and edit files、§Save edits in the file pane]
- Checkpoint 只跟踪本会话用编辑工具修改过的文件；只被 Bash 改过的文件、用户手动改的文件和其他会话的修改通常不被捕获。[cc-checkpointing §Bash command changes not tracked、§External changes not tracked]

**Codex 桌面 app（ChatGPT 桌面 app 中的 Codex）**
- 可以固定项目和对话、重命名、搜索、归档（项目菜单中有 “Archive chats”）。[codex-projects §Organize projects and chats]
- Worktree 只能用于 Git 项目，创建在 `$CODEX_HOME/worktrees`，默认处于 detached HEAD；选择带本地改动的分支时会把未提交改动一并带过去。**Handoff** 在 Local 与 Worktree 之间移动对话和代码（被 gitignore 的文件只按 `.worktreeinclude` 复制）。默认保留最近 15 个 Codex 管理的 worktree；固定或仍在进行中的对话不会被自动清理；删除 worktree 前保存快照，之后打开对话可以恢复。[codex-git-worktrees]
- 审阅面板**反映 Git 仓库的整体状态**，包括 Codex 的改动、用户自己的改动和其他未提交改动。默认显示 Unstaged，另有 Staged、Commit、Branch、Last turn 范围；多仓库项目可以用仓库选择器切换，Last turn 显示 “All repos”。面板要求 Git，非 Git 项目会提示创建仓库。[codex-code-review §What changes it shows、§Review multiple repositories]

**OpenCode Desktop**：v2.2.5 的 `packages/desktop` 是 **Electron** 应用（README：“built with Electron”）；Web UI 由同一个 server 提供，默认只监听 localhost 并需要密码。`packages/app/src/workspaces/files/` 下有 `tree-store.ts`、`watcher.ts` 等，说明有文件树和文件监听。本次没有读到其 UI 行为文档。[oc-src；oc-docs cli/web]

### A5. 框架／依赖识别（可选项 E）

- Claude Code：`/init` 让 Claude **分析代码库**并生成 CLAUDE.md（构建命令、测试说明、约定），本次所读文档没有描述独立的确定性框架识别器。[cc-memory]
- Codex：`/init` 在当前目录生成 `AGENTS.md` 骨架。[codex-developer-commands §/init]
- 本次未找到这三家确定性识别框架的第一方说明。“不做”只是没有找到证据，不等于已证明不存在。
- GitHub Linguist v9.7.0：先排除二进制、vendored、generated、documentation 以及 `data`／`prose` 类语言，再依次用 modeline → 常见文件名 → shebang → 扩展名 → XML header → man 节 → heuristics → 朴素贝叶斯识别，统计按字节计算；`.gitattributes` 可以覆盖结果。[linguist how-linguist-works]

---

### B. VS Code 基础编辑行为基线（1.144.0 源码 + 当期文档）

**外部修改／删除**
- 磁盘文件变化时，模型管理器会重新加载**非脏**模型，脏模型一律不重载（源码注释 “never reload dirty models”）。[vsc-src `textFileEditorModelManager.ts` L136-177]
- 保存冲突：`files.saveConflictResolution` 默认 `askUser`，保存被拒并提示 “Failed to save '{0}': The content of the file is newer. Please compare your version with the file contents or overwrite the content of the file with your changes.”，操作有 **Compare**（打开 “{0} (in file) ↔ {1} (in …) - Resolve save conflict” diff）、**Overwrite**、**Revert**、Retry、Configure；另一个可选值是 `overwriteFileOnDisk`。[vsc-src `files.contribution.ts` L354-367；`textFileSaveErrorHandler.ts`]
- 被外部删除的文件：模型进入 **orphaned** 状态，文件恢复后自动解除；`workbench.editor.closeOnFileDelete` 默认 `false`，即编辑器保持打开。该设置说明写明：在应用内删除总会关闭编辑器，**有未保存修改的编辑器永远不会被自动关闭**。[vsc-src `textFileEditorModel.ts` L118-205；`workbench.contribution.ts` L346-349]
- 打开时文件已不存在：提示 “The editor could not be opened because the file was not found.”，并提供 Create File 操作。[vsc-src `textFileEditor.ts`]

**保存、脏标记、Hot Exit**
- 默认需要显式保存，`files.autoSave` 桌面版默认 `off`、Web 版默认 `afterDelay`（延迟 1000 ms）。脏标签显示圆点，Explorer 显示未保存数量徽标；未保存修改会自动备份，以便崩溃后恢复。[vsc-docs codebasics §Save / Auto Save；vsc-src files.contribution L261-273]
- `files.hotExit` 桌面版默认 `onExit`（可选 `off`／`onExitAndWindowClose`），Web 版默认 `onExitAndWindowClose`。`files.restoreUndoStack` 默认 `true`。[vsc-src files.contribution L123-144、L349-352；vsc-docs codebasics §Hot Exit]

**多根工作区**
- 多个根文件夹放在 `.code-workspace` 中，保存前叫 “UNTITLED WORKSPACE”。Explorer 每个根单独显示，可以跨根移动文件；全局搜索覆盖所有根并**按文件夹分组**，`./project1/**` 语法可限定到单个根。[vsc-docs multi-root-workspaces]
- 设置作用域：User < Workspace（存放在 `.code-workspace`）< Folder（各根的 `.vscode`）。为避免冲突，多根时 folder 层只应用 resource 级设置，不支持的设置会灰显。[vsc-docs multi-root-workspaces §Settings]
- Workspace Trust：打开陌生文件夹时进入 **Restricted Mode**，禁用或限制 AI agents、终端、tasks、调试、workspace settings 和扩展，界面顶部有横幅、状态栏有徽标。[vsc-docs workspace-trust]

**搜索替换与忽略规则**
- 全局搜索由 ripgrep 驱动。替换时显示待改动的 diff，可以全部替换、在单个文件内替换或逐条替换。“Use Exclude Settings and Ignore Files” 开关控制是否应用 `.gitignore`、`files.exclude`、`search.exclude`；`search.useIgnoreFiles` 默认 `true`；没有打开文件夹时只搜索已打开的文件。[vsc-docs codebasics §Search across files、§Search and replace、FAQ]
- `files.exclude` 默认值：`**/.git`、`**/.svn`、`**/.hg`、`**/.jj`、`**/.DS_Store`、`**/Thumbs.db`。[vsc-src files.contribution L153-157] `search.exclude` 默认包含 `node_modules` 等目录（文档原话）；精确默认值本次没有在源码中定位到，见待核实项。
- `explorer.excludeGitIgnore` 默认 `false`。[vsc-src files.contribution L612-615]

**大文件、二进制与文件监听**
- 文件超过 **20 MB** 或 **300K 行**时进入大文件模式，超过 256M 字符时视为“过大，不能做堆操作”。[vsc-src `editor/common/model/textModel.ts` L189-191、L340-344] 打开过大文件前需要用户确认：“The file is not displayed in the text editor because it is very large ({size}).” [vsc-src textFileEditor.ts]
- `editor.largeFileOptimizations` 默认开启；`editor.maxTokenizationLineLength` 默认 **20_000**，超过这个长度的行不做 tokenization。[vsc-src `editorConfigurationSchema.ts` L61-63、L94-96]
- 二进制文件或编码不受支持时：“The file is not displayed in the text editor because it is either binary or uses an unsupported text encoding.”，并提供 **Open Anyway**。[vsc-src `binaryEditor.ts` L64-67]
- `files.watcherExclude` 默认值：`.git/objects/**`、`.git/subtree-cache/**`、`.hg/store/**`，以及这三项加 `*/` 前缀的版本。源码注释特意避免使用 `**` 前缀，以免在大型工作区生成复杂正则。默认递归监听所有工作区文件夹，但**不跟随符号链接目录**，需要时用 `files.watcherInclude` 显式加入。[vsc-src files.contribution L294-318]

**资源管理器操作与撤销**
- `files.enableTrash` 默认 `true`（删除时移到废纸篓）；`explorer.confirmDelete`、`explorer.confirmDragAndDrop` 默认 `true`；`explorer.enableUndo` 默认 `true`；`explorer.confirmUndo` 默认 `default`，含义是“在破坏性撤销前询问”。[vsc-src files.contribution L232-235、L484-513]
- 支持多选后批量删除、拖放或在侧边打开；选中两个文件时可以 Compare Selected。误删的文件可以通过 Timeline 中的 “Local History: Find Entry to Restore” 恢复。[vsc-docs userinterface §Multi-selection、§Timeline]
- 文件参与者（create／rename／delete participants）超时 `files.participants.timeout` 默认 60000 ms。[vsc-src files.contribution L380-383]

---

### C. Monaco Editor 0.57.0

- **核心概念**：Model 代表一个已打开的文件，以 URI 唯一标识（同一 URI 不能有两个 model），未指定 URI 时为 `inmemory://model/N`；Editor 是 model 的视图；Providers 提供补全、悬停等智能功能，依赖 model URI（例如 TS 解析 import、JSON 匹配 schema）；对象需要 `dispose()` 释放。[monaco README §Concepts]
- **内建语言特性**：`src/languages/features/` 只有 **css、html、json、typescript** 四组（0.56.0 起可以按需注册）；worker 标签对应 json、css/scss/less、html/handlebars/razor、typescript/javascript。其余语言在 `src/languages/definitions/` 中，共 82 个目录（含 `test`），只提供 Monarch 词法高亮。[monaco repo 目录；integrate-esm §Vite；CHANGELOG 0.56.0]
- **与预设的偏差：Monaco 已自带 LSP 客户端（alpha）。** 0.55.0：“Adds native LSP support (see new `lsp` namespace)”；0.56.0：“Exposes typed native LSP client and transport APIs”，并把语言服务器返回的 Markdown 当作不可信内容。仓库中有 `monaco-lsp-client/`（`@vscode/monaco-lsp-client` 0.1.0，README 写着“alpha stage and might contain many bugs”），实现了 completion、definition、diagnostics、references、rename、formatting 等 Feature，传输层用 `@hediet/json-rpc`（含 websocket）。Monaco 本身不启动语言服务器进程。[monaco CHANGELOG；repo `monaco-lsp-client/`]
- **Diff Editor**：新版 diff widget 是默认实现；宽度不足时默认切换成 inline 视图（`useInlineViewWhenSpaceIsLimited`）；支持 `renderSideBySide`（待核实具体键名）、`renderMarginRevertIcon`、`renderGutterMenu`、`maxFileSize`、`accessibleDiffViewerNext/Prev`；0.56.0 新增 `advanced-external`／`advanced-wasm` 算法；0.57.0 导出 `editor.DiffEditorViewMode`。[monaco CHANGELOG]
- **Worker**：打包方需要通过 `self.MonacoEnvironment.getWorker`／`getWorkerUrl` 告诉编辑器 worker 的位置（Vite 用 `?worker` 加 `type: 'module'`）。`file://` 页面不能创建 Web Worker（FAQ：“Could not create web worker”）。AMD 构建已弃用，自定义 AMD worker 不再开箱可用。[monaco README FAQ；integrate-esm；CHANGELOG]
- **不具备的能力**（推论，依据 README 的定位：“the fully featured code editor from VS Code”，即只是编辑器组件）：没有文件树、跨文件搜索、文件系统和文件监听；VS Code 扩展不能运行（FAQ 原话 “No”）；不支持移动端。大文件阈值和 `maxTokenizationLineLength` 来自同一个 VS Code 编辑器核心（0.57.0 对应 VS Code commit `6a598d4a…`），推测默认值与 B 节相同，未逐项核实。

---

### D. Tauri 2 与 macOS 文件系统

- **目录选择**：`@tauri-apps/plugin-dialog` 的 `open({ directory: true, multiple })` 在 macOS 上返回文件系统路径。用户选中路径后，dialog 命令会在运行时把它加入 fs 插件 scope 和 asset scope（`allow_directory(path, recursive)`）。[tauri-docs plugin/dialog；plugins-workspace `dialog/src/commands.rs` L155-180] 这类授权是否跨重启保留取决于是否使用 persisted-scope 插件，本次未读其文档。
- **fs 作用域**：危险命令和 scope 默认全部封禁，**只有权限没有 scope 时，任何路径都不可访问**；`deny` 优先于 `allow`；支持 `$HOME`、`$APPDATA` 等变量；禁止 `..` 路径穿越；`stat` 跟随符号链接，链接目标超出 scope 时报错。[tauri-docs plugin/file-system §Permissions、§Scopes]
- **监听**：需要启用 `watch` feature，依赖 `notify` 8 和 `notify-debouncer-full` 0.6。`watch` 带 `delayMs` 去抖，`watchImmediate` 不去抖；目录监听**默认非递归**，要设 `recursive: true`；后端是 `notify::RecommendedWatcher`，macOS 上即 FSEvents。[tauri-docs；`plugins/fs/src/watcher.rs` L5-91；`Cargo.toml` L47-59]
- **拖放**：`getCurrentWebview().onDragDropEvent`，事件类型为 `enter`／`over`／`drop`／`leave`，`enter`／`drop` 携带 `paths: string[]`。[tauri `packages/api/src/webview.ts` L68-80、L746-750]
- **系统级打开**：`RunEvent::Opened { urls }` 只存在于 macOS／iOS／Android，用于响应 Finder 等“用此 app 打开”。[tauri `crates/tauri/src/app.rs` L257-266]
- **最近项目**：tauri v2.12.5 的 `crates/` 中没有 `NSDocumentController`／recent document 相关代码（`git grep` 无匹配）。功能请求 tauri#9778 “[feat] Recent documents” 仍为 Open；plugins-workspace#3131 “feat: recent-doc plugin” 是一个**未合并**的 PR。[tauri-apps/tauri#9778，2026-10-31 观察] Apple 侧：非 NSDocument 应用可调用 `noteNewRecentDocumentURL(_:)` 添加 “Open Recent” 菜单项，但必须在 app delegate 中实现打开文件的回调。[apple noteNewRecentDocumentURL]
- **TCC（非 App Sandbox 的 app）**：Desktop、Documents、Downloads、可移动卷、网络卷各有一个 `NS*UsageDescription` 键，Apple 文档的写法一致：用户在 Open／Save 面板中选择、**拖到 app 上**或在 Finder 中打开某个文件，即**隐式授权**，app 当时和以后都能访问**该文件**；app 自己在这些位置新建的文件也无需授权；首次在没有隐式授权时访问，系统弹窗请求访问整个文件夹或卷，选择会被记住，可用 `tccutil` 重置。启用 App Sandbox 时以更严格的沙箱规则为准。[apple NSDesktop/Documents/Downloads/RemovableVolumes/NetworkVolumesUsageDescription]
- **FSEvents**：通知粒度是**目录级**，短时间内同一目录的多条通知会被合并；事件被丢弃时设置 `kFSEventStreamEventFlagMustScanSubDirs`，要求客户端重新扫描子目录；被监听的根目录（或其父目录）被删除、移动或重命名后，路径可能失效，需要通过文件描述符加 `F_GETPATH` 找到新位置。[apple FSEvents Programming Guide: Technology Overview、Using the File System Events API]

---

## 第二部分：对 durio 的建议（不是决议）

术语沿用 `GLOSSARY.md`：Project、Workspace、Repository、Git Worktree、Session、Task、Change Batch、Change Acceptance、Code Checkpoint、Code Index、Project Archive。

1. **Workspace 根的判定和展示分开处理。** 用户选中的目录就是 Workspace 根，不像 Codex 那样自动上溯到 Git 根并替换掉用户的选择。另外检测并展示“所在 Repository 根”和“是否为 Git Worktree”（可参考 OpenCode 只走文件系统的 `.git`／`.hg` 上溯，不执行 VCS 命令）。选中的目录是仓库子目录时，明确提示，让用户决定登记子目录还是仓库根。
2. **身份不能只靠路径。** Claude Code 用路径编码，目录移动后会话“散落”；OpenCode 用 remote 或根提交，代价是多个 clone 共享身份。durio 已决定“目录移动后经确认重新关联”（03／18 号票），建议工作台在 Workspace 路径消失时显示“不可用”，并提供“定位新位置”和“从项目移除”两个入口，不自动归档、不自动合并。Repository 指纹（根提交、remote）只作为“可能是同一个仓库”的提示。
3. **首次打开时的信任确认要列出实际会生效的项。** 参考 Claude Code 的列表式信任提示：列出将生效的 `.durio/mcp.json`、`.durio/tools/`、`.durio/skills/`、兼容读取的 `.mcp.json`／`.agents/skills/`，以及 AGENTS.md 与项目配置，与 16 号票的扩展准入衔接。注意 Claude Code 文档承认部分 hooks／env 在只信任父目录时仍会执行，durio 应保证“未信任 = 不执行任何仓库提供的内容”，并作为验收场景。在 home 目录或根卷打开时，参考 Claude Code 只做会话级信任，或直接拒绝作为 Workspace。
4. **指令文件呈现**：按层级展示实际加载的 AGENTS.md（以及兼容的 CLAUDE.md，是否兼容待决定）、加载顺序、截断情况和来源路径。三家的规则各不相同（Codex 每目录取一个、上限 32 KiB；OpenCode 只认 AGENTS.md；Claude Code 二选一），界面需要说明 durio 自己的规则，不能暗示与某一家一致。
5. **脏缓冲与外部修改沿用 VS Code 基线**：未脏的缓冲自动重载；脏缓冲不自动重载，保存时出现冲突提示，提供 Compare／Overwrite／Revert（Claude Code Desktop 只有 Override／Discard，缺少 Compare，是更弱的基线）。外部删除时标签保留并标注“已删除”，缓冲有未保存内容时绝不自动关闭。这些与 09 号票的版本校验和冲突规则对应；Agent 写入（受控写入）与外部写入在标签上分别标注来源。
6. **默认不自动保存**，与 09 号票一致。Claude Code Desktop 的文件面板默认自动保存，durio 不应照搬。Hot Exit 的等价物是：退出或崩溃后恢复未保存缓冲，并明确告诉用户“恢复的是缓冲，不是磁盘”。
7. **多 Workspace 的 Project 视图**：文件树按 Workspace 分根显示，全局搜索按 Workspace 分组（VS Code 多根工作区和 Codex 多仓库审阅面板都是这样做的）；Agent 的默认工作根和配置发现根需要显式标注（类似 Codex 的 primary folder），避免用户误以为 secondary Workspace 的 AGENTS.md 也会生效。
8. **审阅范围要说清“本次 Change Batch”和“仓库全部未提交改动”的区别。** Codex 审阅面板展示整个 Git 状态，Claude Code Desktop 的 diff 以会话为单位。durio 已有 Change Batch 概念，建议两种视图都提供并命名区分，非 Git Workspace 也能审阅 Change Batch（Codex 在非 Git 项目上没有审阅面板）。
9. **能力范围显式标注**：Monaco 只有 TS／JS／CSS／SCSS／LESS／HTML／JSON 有编辑器本地的补全和诊断，其余约 80 种语言只有高亮。按 17 号票，语言状态栏或 Tab 上标注“编辑器本地／仅高亮”；`@vscode/monaco-lsp-client` 尚在 alpha，是否在 P2 接入 LSP 交由代码智能票决定，本票只要求 UI 能显示“无 LSP”状态。
10. **大文件和二进制文件**：参考 VS Code 的阈值（20 MB／300K 行进入受限模式，单行超过 20 000 字符不做 tokenization），打开前确认；二进制文件显示占位页并提供“仍以文本打开”和“在 Finder 中显示”。阈值是否沿用需要在 Tauri WebView 中实测。
11. **资源管理器删除**：默认移到废纸篓（与 VS Code `files.enableTrash` 一致），需要确认，可以撤销；批量重命名和移动走受控写入和代码检查点（09 号票）。
12. **文件监听**：Tauri fs `watch` 默认非递归，必须显式设置 `recursive`；FSEvents 是目录级的，丢事件时会给出 MustScanSubDirs 标志，因此监听层需要“丢事件就重新扫描”的路径，并在 UI 上显示“正在重新同步”。默认排除 `.git/objects` 等目录（可参考 VS Code 的 `files.watcherExclude`），与 17 号票的索引排除规则分开配置但联动显示。
13. **macOS 权限路径**：用 Open 面板或拖放选择目录可以获得隐式授权，所以“打开项目”入口应优先走系统面板或拖放。从“最近项目”直接重新打开受保护目录可能触发 TCC 弹窗；用户拒绝后，Workspace 显示“权限不足”，并提供“重新选择该目录”和“打开系统设置”两个入口。
14. **最近项目**：Tauri 目前没有一等的 Recent Documents API，建议 durio 在应用内维护最近 Project／Workspace 列表（数据归 19 号票的持久化）。是否接入 macOS Dock／“打开最近使用”需要自写原生桥（调用 `noteNewRecentDocumentURL`），列为可选项。

---

## 第三部分：待验证差异与未核实项

1. VS Code `search.exclude` 的精确默认值（记忆中是 `**/node_modules`、`**/bower_components`、`**/*.code-search`），本次只读到文档中的“例如 node_modules”，没有在 1.144.0 源码中定位到注册位置。
2. 非 App Sandbox 应用在 TCC 拒绝后的具体表现（记忆中是 `EPERM`／“Operation not permitted”，且不再弹窗），本次没有读到 Apple 第一方原文。
3. FSEvents 在网络卷和部分外接卷（如 SMB、exFAT／FAT）上不可用或不可靠，本次没有找到 Apple 第一方表述，需要查证或实测。
4. Tauri `plugin-persisted-scope` 能否跨重启保留 dialog 授予的 scope；Tauri WebView（WKWebView）中加载 Monaco module worker 的注意事项（自定义协议 `tauri://` 下 `type: 'module'` worker 是否可用）未查到第一方文档，需要做原型。
5. Monaco Diff Editor 的 side-by-side 配置键（记忆中是 `renderSideBySide`）没有逐条对照 `monaco.d.ts`；Monaco 的大文件阈值是否与 VS Code 相同，推测相同但未核实。
6. Codex 在什么条件下以 `read-only` 启动并显示信任提示，文档只写了“Depending on your setup”；Codex 桌面 app 是否提供可编辑的文件面板和外部修改冲突提示，未读到。
7. OpenCode Desktop（Electron）的项目列表、切换、文件树和编辑 UI 的实际行为没有文档，只看到源码目录结构；OpenCode v2 确实没有目录信任对话框，这一点仅基于所读文档没有提到，未在源码中确认。
8. Claude Code Desktop 侧栏是否按项目分组展示“最近项目”，文档只写了 Group／Sort，没有细节；Desktop 文件面板的“磁盘已变更”是实时提示还是保存时提示，原文未说明。
9. 三家是否有确定性的框架或依赖识别器，只是没有找到证据，没有证明不存在。
10. Zed、Cursor 的第一方文档未查。
11. tauri#9778 的状态和 plugins-workspace#3131 是否已合并，以 2026-10-31 页面为准，后续可能变化。

## 来源

- [cc-desktop] https://code.claude.com/docs/en/desktop.md
- [cc-sessions] https://code.claude.com/docs/en/sessions.md
- [cc-permissions] https://code.claude.com/docs/en/permissions.md
- [cc-memory] https://code.claude.com/docs/en/memory.md
- [cc-settings] https://code.claude.com/docs/en/settings.md
- [cc-security] https://code.claude.com/docs/en/security.md
- [cc-cli-reference] https://code.claude.com/docs/en/cli-reference.md
- [cc-checkpointing] https://code.claude.com/docs/en/checkpointing.md
- [cc-claude-directory] https://code.claude.com/docs/en/claude-directory.md
- [codex-config-basic] https://learn.chatgpt.com/docs/config-file/config-basic.md
- [codex-config-advanced] https://learn.chatgpt.com/docs/config-file/config-advanced.md
- [codex-agents-md] https://learn.chatgpt.com/docs/agent-configuration/agents-md.md
- [codex-projects] https://learn.chatgpt.com/docs/projects.md
- [codex-git-worktrees] https://learn.chatgpt.com/docs/environments/git-worktrees.md
- [codex-code-review] https://learn.chatgpt.com/docs/code-review.md
- [codex-developer-commands] https://learn.chatgpt.com/docs/developer-commands.md
- [codex-agent-approvals-security] https://learn.chatgpt.com/docs/agent-approvals-security.md
- [oc-docs] https://opencode.ai/v2/docs/config/ 、/instructions/ 、/permissions/ 、/snapshots/ 、/cli/web/
- [oc-src] https://github.com/anomalyco/opencode/blob/v2.2.5/packages/core/src/project.ts 、packages/core/src/filesystem/watcher.ts 、packages/desktop/README.md
- [vsc-src] https://github.com/microsoft/vscode/tree/1.144.0/src/vs —— workbench/contrib/files/browser/files.contribution.ts、editors/textFileSaveErrorHandler.ts、editors/textFileEditor.ts；workbench/services/textfile/common/textFileEditorModel.ts、textFileEditorModelManager.ts；workbench/browser/workbench.contribution.ts、parts/editor/binaryEditor.ts；editor/common/model/textModel.ts、editor/common/config/editorConfigurationSchema.ts
- [vsc-docs] https://github.com/microsoft/vscode-docs/blob/5a54a294d553935c53374f43c668e37d08f0118e/docs/editing/codebasics.md 、docs/editing/getting-started/userinterface.md 、docs/editing/workspaces/multi-root-workspaces.md 、docs/editing/workspaces/workspace-trust.md
- [monaco] https://github.com/microsoft/monaco-editor/tree/v0.57.0 —— README.md、CHANGELOG.md、docs/integrate-esm.md、monaco-lsp-client/README.md
- [tauri-docs] https://github.com/tauri-apps/tauri-docs/blob/ec113a503f1c195e3ccfda705f3f5cfe608093bd/src/content/docs/plugin/file-system.mdx 、plugin/dialog.mdx 、security/scope.mdx
- [plugins-workspace] https://github.com/tauri-apps/plugins-workspace/tree/74a44c1d5694324b7fb9ba5ee9271a3096da9387/plugins —— fs/src/watcher.rs、fs/Cargo.toml、dialog/src/commands.rs
- [tauri] https://github.com/tauri-apps/tauri/tree/tauri-v2.12.5 —— packages/api/src/webview.ts、crates/tauri/src/app.rs；https://github.com/tauri-apps/tauri/issues/9778
- [apple] https://developer.apple.com/documentation/bundleresources/information-property-list/nsdesktopfolderusagedescription （以及 nsdocumentsfolder／nsdownloadsfolder／nsremovablevolumes／nsnetworkvolumes 同类页）；https://developer.apple.com/documentation/appkit/nsdocumentcontroller/notenewrecentdocumenturl(_:) ；https://developer.apple.com/library/archive/documentation/Darwin/Conceptual/FSEvents_ProgGuide/
- [linguist] https://github.com/github-linguist/linguist/blob/v9.7.0/docs/how-linguist-works.md
