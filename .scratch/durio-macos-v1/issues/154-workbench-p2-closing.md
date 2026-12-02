# 工作台 P2 收尾：全局指令与规则文件、全局替换与文件操作、工作台命令与克隆仓库

ID: 154
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-12-02 用户接受）
Assignee: none
Blocked by: none
Parent: 01
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-02 用户接受、本地 closed／completed 并快进合入 main，同步登记 P2 工作台通过与 Q7 移交 P3；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: 4e0fe0e10
Updated: 2026-12-02（用户接受并快进合入 main）

地图：[durio macOS 初版](../map.md)。本票是 [P2 阶段清单](../../../docs/acceptance/stages/p2.md)中「工作台 P2 能力（票 22）」余下全部 3 条轨道（Track C 说明文件管理／全局指令／规则文件、Track D 全局替换与撤销／文件树拖放与多选批量／QuickOpen `>` 工作台命令、Track E 系统 `git clone` 克隆仓库）的收尾实施规格，承接[规格 141 多项目与多 Workspace 底座](141-multi-project-and-multi-workspace.md)（Track A＋B），使用实现票分诊角色。范围与依据来自[票 22 Answer](22-project-workbench.md#answer)、[票 09 Answer](09-file-git-recovery.md#answer)、[票 19 Answer](19-storage.md#answer)、[票 25 Answer](25-isolation-route.md#answer)、[ADR 0001](../../../docs/adr/0001-single-core-store-and-blob-store.md)、[GLOSSARY.md](../../../GLOSSARY.md)、[CODING_STANDARDS.md](../../../CODING_STANDARDS.md)，以及 2026-12-01 用户确认的 Q1–Q7 决议与 Codex（`gpt-6.2-astra` high）只读架构评审后的最终收口裁定（见 Comments）。前置决策票均已解决，[141](141-multi-project-and-multi-workspace.md) 与 [150](150-persistence-p2-closing.md) 已合入 `main`（`4e0fe0e10`，`SCHEMA_VERSION = 55`），本票无阻塞。

## Question

在 `main`（`4e0fe0e10`，`SCHEMA_VERSION = 55`）的多项目／多 Workspace 底座与持久化收尾之上，闭环 [P2 阶段清单](../../../docs/acceptance/stages/p2.md)「工作台 P2 能力（票 22）」尚未交付的全部剩余能力，使整行具备完整自动证据并可登记通过：

1. **Track C — 全局指令、单文件说明开关与 `.durio/rules/*.md` 规则文件**：交付用户级全局指令存储／界面／先于项目说明文件注入与完整备份秘密保护；在现有按 Workspace 总开关之外补全按文件开关及统一说明文件解析入口（项目页、Turn 上下文与 Verification Plan 共用）和项目页「说明文件与规则」分节；实现目标 Workspace 顶层 `.durio/rules/*.md` YAML frontmatter 路径匹配规则文件的启动快照，以及 Turn 附件与宿主文件工具 `read`/`write`/`edit` 命中时的独立结构化通道单次注入和 Trace 记账。
2. **Track D — 全局替换与撤销、文件树拖放移动与多选批量、QuickOpen `>` 工作台命令**：交付遵循两段式意图–结果记录、实时编辑器交接、同源匹配器、混合来源归因与 5 GB（`5,000,000,000` bytes）共享检查点容量的全局替换与恢复预检撤销；交付同一 Workspace 内的文件树拖放／无鼠标目录移动与多选批量移动／移到废纸篓；交付修复快捷键冲突、零占位、穷尽映射的 QuickOpen `>` 工作台命令模式与 `⌘⇧P`。
3. **Track E — 系统 `git clone` 克隆仓库**：交付遵循两段式耐久意图记录、宿主以用户身份直调系统 `git -c ... clone`（临时选项不持久化至目标仓库）、完整协议／URL／SSH／checkout 护栏、独占暂存目录发布与进程组收束后安全清理的仓库克隆能力，克隆后无缝接入打开为新项目或加入当前项目流程。

## Answer

本规格落实[票 22](22-project-workbench.md#answer)既有决议、2026-12-01 用户回复「全按推荐」确认的 Q1–Q7 决议，以及经 Codex（`gpt-6.2-astra` high）只读评审后由调度者最终采纳的全部硬化与拆票裁定（详见 Comments）。`ready-for-agent` 表示父规格与拆出的 6 张垂直实现子票（[155](155-global-instructions-and-instruction-management.md)–[160](160-quick-open-workbench-commands.md)）已明确可供排期与实施，**不表示已批准开始实施或「工作台 P2 能力」行已通过**。来源适用顺序为：用户后续明确指示 → 本票 Comments 记录的 2026-12-01 Q1–Q7 与评审收口裁定 → 票 22／09／19／25 的现行 Answer（以[票 40 收口](40-scope-and-acceptance-consolidation.md#answer)为准）→ 本规格正文。

## Problem Statement

在[规格 141](141-multi-project-and-multi-workspace.md)合入后，工作台已具备多项目、多 Workspace、项目识别页、多根文件树／搜索、按 Workspace 终端、两种审阅范围、跨 Workspace 续作 Task 与目标独占 `AGENTS.md` 注入，但对照「工作台 P2 能力（票 22）」仍有三类缺口，使日常真实项目开发与阶段清单收口尚未闭环：

1. **指令与规则体系不完整**：用户无法维护跨所有项目生效的全局指令；无法在项目页直观查看目标 Workspace 的说明文件加载顺序、截断情况与估算，也不能按单个说明文件或规则文件精细启停（且现有 Verification Plan 仅看 Workspace 总开关，不感知单文件关闭）；`.durio/rules/*.md` 规则文件尚无解析、按路径安全注入与 Trace 独立角色归属。
2. **基础编辑工作台缺批量效率工具**：全局搜索仅支持查找（不含替换），缺少遵循两段式耐久协议、实时编辑器交接、混合来源归因与手动代码检查点恢复预检的跨文件替换；文件树仅支持单选与同目录重命名，无法同根拖放移动或批量移动／删除；快速打开仅支持文件名与 `#` 项目切换，缺少 `>` 工作台命令入口与独立于 `⌘P` 的 `⌘⇧P`。
3. **缺少从远端 URL 克隆仓库入口**：用户必须切到外部终端手动 `git clone` 再回 durio 打开目录；同时既有本地 Git 面板命令跑在隔离沙箱内并屏蔽了系统凭证助手，不能直接承接私有 HTTPS／SSH 仓库克隆，且欢迎屏无 Workspace 归属下的克隆需要独立的耐久意图与半成品清理所有权。

## Solution

以三条正交轨道、**4 个无迁移冲突波次共 6 张垂直实现子票**（[155](155-global-instructions-and-instruction-management.md)–[160](160-quick-open-workbench-commands.md)）闭环工作台 P2 的全部剩余能力，完成后即可连同规格 141 的 Q7 裁定（将「受管临时副本列表」移至 P3）一次性关闭「工作台 P2 能力（票 22）」行：

- **Track C（指令与规则闭环，票 155–156）**：
  - **[155](155-global-instructions-and-instruction-management.md)**（Wave 1，Schema `v55 → v56`）：落地全局指令表、按文件说明开关表与 `turn_context` 角色扩展（`globalInstructions`/`instructionFile`/`ruleFile`＋`trigger_path`）；建立全局指令保存／准备／备份三处秘密防线；抽出一处统一说明文件解析入口供项目页、`turn_context` 与 Verification Plan 共用；交付顶层「指令」面板、项目页「说明文件与规则」分节骨架与 Trace 实际注入 `≈` token 估算。
  - **[156](156-rule-files-and-path-matched-injection.md)**（Wave 2，无迁移，Blocked by `155`）：落地目标 Workspace 顶层 `.durio/rules/*.md` 解析与边界限额、Run 启动快照，以及经独立结构化通道（绝不污染原始文件字节与工具输出 Blob）在 Turn 目标附件与宿主 `read`/`write`/`edit` 最终结果中单次注入规则块与 Trace 记账。
- **Track D（编辑与工作台操作闭环，票 158、157、160）**：
  - **[158](158-file-tree-move-and-batch-operations.md)**（Wave 1，无迁移）：交付同 Workspace 跨目录 `Move`（循环防护、禁覆盖、symlink 与嵌套边界、双边混合来源归因）、多选批量移动／移到废纸篓（同根分量折叠、集中 busy＋脏标签确认、临发布复核与部分成功同步）及无鼠标目标目录选择。
  - **[157](157-global-replace-checkpoint-and-undo.md)**（Wave 2，Schema `v56 → v57`，Blocked by `155, 158`）：交付独立于 Agent `Change Batch` 的两段式替换与撤销检查点表、实时 `EditorWrite` 交接、预览与执行同源匹配器、脏缓冲单次 Monaco 原子撤销替换、混合来源归因、`5,000,000,000` bytes（5 GB）共享容量保留清理与带 `DirectoryIdentity` 核对的恢复预检撤销。
  - **[160](160-quick-open-workbench-commands.md)**（Wave 4，无迁移，Blocked by `155, 157, 159`）：修复 `⌘P`／`⌘⇧P` 快捷键分发冲突，交付零占位、穷尽映射的 QuickOpen `>` 工作台命令模式与键盘回焦。
- **Track E（仓库克隆闭环，票 159）**：
  - **[159](159-system-git-clone-repository.md)**（Wave 3，Schema `v57 → v58`，Blocked by `157`）：交付宿主以用户身份直调系统 `git -c ... clone`（保留系统凭证助手与 `SSH_AUTH_SOCK`，临时配置绝不写入目标仓库）、完整 URL／协议／SSH／checkout 护栏、独占暂存目录无覆盖发布与进程组收束后清理、`clone_operation` 两段式耐久意图记录，以及直通打开新项目／加入当前项目的克隆对话框。

## User Stories

1. As a 用户，I want 在全局「指令」面板编写一段跨所有项目生效的全局指令（含总开关与已知秘密拦截保护），so that 我的个人编码约定总能先于项目说明文件自动生效，且随完整备份保留、不受清除单个项目影响、也绝不会经备份泄漏后续新增的凭证。
2. As a 用户，I want 在项目页一眼看清目标工作目录的全局指令、根说明文件（`AGENTS.md`／`CLAUDE.md`）、`.durio/rules/*.md` 规则文件与按需说明文件的加载顺序、生效状态、解析错误、截断与估算，并能按单个文件启停（停用后也不会经 Verification Plan 旁路进入模型），so that 我始终掌控发往模型的指令上下文。
3. As a 用户，I want 在 `.durio/rules/*.md` 中通过 frontmatter `paths`（或 `globs`）声明路径匹配规则，让 durio 仅在 Agent 读写（或我附加）命中文件时单次注入对应规则并在 Trace 中查到触发来源，同时不破坏原文件内容、分页或工具输出记录，so that 细粒度目录规范精准生效且不污染无关上下文。
4. As a 用户，I want 在全局搜索页预览并执行逐处、逐文件或全部替换（已打开的未保存缓冲留在内存并以单次 `⌘Z` 可撤销，正在被 Run 写入的文件默认跳过并可二次确认强制替换，先落检查点再写盘），且能一键「撤销替换」经版本与目录身份预检安全回退磁盘改动，so that 跨文件重构高效可靠且绝不静默覆盖后续修改。
5. As a 用户，I want 在文件树中同工作目录内拖放或键盘选择目录移动文件／文件夹，并用多选批量移到废纸篓或批量移动，且已打开的编辑器标签自动跟随更新、与在途 Run 并发时保持混合来源归因，so that 整理项目结构不必退回访达逐个操作。
6. As a 用户，I want 通过 `⌘⇧P` 或 `⌘P` 输入 `>` 模糊搜索并执行工作台的导航、项目、编辑与 Git 命令，so that 常用操作可纯键盘一步直达。
7. As a 用户，I want 在 durio 内直接输入 HTTPS／SSH 仓库地址并选定父目录克隆仓库，实时看到进度、随时取消并安全清理暂存目录，克隆完直接打开为新项目或加入当前项目，so that 拉取私有或公开仓库无需切出外部终端且凭证仍由系统 git 托管。

## Implementation Decisions

### 共同不变量

严格遵守[票 22 Answer](22-project-workbench.md#answer)、[票 09 Answer](09-file-git-recovery.md#answer)、[票 19 Answer](19-storage.md#answer)、[票 25 Answer](25-isolation-route.md#answer)、[ADR 0001](../../../docs/adr/0001-single-core-store-and-blob-store.md)、[GLOSSARY.md](../../../GLOSSARY.md) 与 [CODING_STANDARDS.md](../../../CODING_STANDARDS.md)：

- **术语与概念绝不混用**：严格区分「全局指令（Global Instructions）」「说明文件（Instruction File）」「规则文件（Rule File）」与「工作目录权限规则（Workspace Permission Rule）」，协议类型、数据库表名、Trace 角色与界面文案均使用明确区分的命名。
- **不扩权、不写目录标识**：全局指令、说明文件与规则文件均只进入模型上下文，不改变任何执行授权或审批规则；工作台不在 Workspace 目录内写入任何 durio 标识文件。
- **单一结论与决定来源**：说明文件有效集合解析（供项目页、`turn_context` 与 Verification Plan 共用）、已知秘密判定（含 `pending` 与 `confirmed` 集合）、目录保护校验（`ProtectedDirs`）、`EditorWrite` 编辑器交接、用户写入归因（`BatchWriters`）、`5,000,000,000` bytes（5 GB）检查点容量预算与项目彻底清除表及 Blob 归属清单均维持单一事实来源。
- **两段式副作用耐久（票 19 Q10）**：跨文件磁盘替换、替换撤销与仓库克隆均先持久化意图与恢复依据，再执行磁盘或外部进程副作用，再记录逐项结果；持久化失败绝不开启新副作用，崩溃重启后悬停意图如实核对或标为 `unknown`。
- **用户操作不污染 Agent 审阅批次，但纳入混合来源归因**：全局替换、替换撤销、文件树移动与批量操作均走用户磁盘发布协调，绝不进入 Agent `Change Batch` 审阅队列；但其写入（含结果未知的意图与移动的源／目标双路径）一律纳入 `BatchWriters` 用户写入集合，保证与活跃 Run 冲突时如实标为「混合来源」且 Agent 恢复绝不覆盖用户改动。

### 1. Track C — 全局指令、单文件说明开关与 `.durio/rules/*.md` 规则文件

#### 1.1 核心库存储与 Schema 演进（票 155：前向迁移 v55 → v56）

- 新增应用级单行表 `global_instructions`（`STRICT`，含正文、启用开关、更新时间）：随完整备份导出，绝不受项目彻底清除或 Workspace 移除影响。
- 新增按文件说明覆盖表 `workspace_instruction_override`（`STRICT`，复合主键 `(workspace_id, rel_path)`，外键关联 `workspace(id)`，含启用标志与更新时间）：与既有 `workspace.instructions_disabled` 总开关配合——总开关关闭时跳过该 Workspace 全部根说明与规则文件；总开关开启时按单文件覆盖决定各 `AGENTS.md`／`CLAUDE.md` 与 `.durio/rules/*.md` 的启停。按项目彻底清除归属删除并登记到核心库表清单。
- 在单事务内重建 `turn_context` 表以扩展 `role` 约束：完整保留 `STRICT`、`(turn_id, ordinal)` 主键、成对 `NULL`／状态 `CHECK`、出向外键、`turn_context_snapshot_blob` 索引及既有 `workspace_id`（含历史 `NULL` 行）；`role` 显式支持 `globalInstructions`、`instructionFile`、`ruleFile`、`projectManifest`、`projectFacts`、`attachment`；新增可空 `trigger_path` 列（历史行保持 `NULL`，不回填虚构触发），动态追加规则上下文行时的 `ordinal` 分配与同 Run 去重受同一事务保护。
- 下游持久化与清理适配：
  - 追踪内容清理须清空 `turn_context.trigger_path = NULL`（与 `tool_step.target` 口径一致），且附件枚举绝不把 `ruleFile` 或 `globalInstructions` 视为用户附件；
  - Trace 导出对 `trigger_path` 遵循与其他上下文路径一致的脱敏与清理可见边界；
  - 核心库 FTS5 维持既有来源白名单，全局指令、规则正文与路径绝不进入全文索引；
  - 同步维护旧库升级逆向测试辅助，并用非空 v55 数据与 `PRAGMA foreign_key_check` 验证迁移保真。

#### 1.2 全局指令契约、三处秘密防线与统一说明文件解析（票 155）

- **三处秘密防线**：
  1. 保存边界：校验 UTF-8 字节上限（32 KiB）与 `KnownSecrets`（同时覆及 `confirmed` 与 `pending` 凭证集合），命中已知秘密立即拒绝保存并提示移除。
  2. Turn 准备边界：使用宿主最新 `Redactor` 复核；若旧全局指令在保存后因用户新登记凭证而命中已知秘密，拒绝注入并记为 `Missing`（零明文落入 `snapshot_blob`、提示词、Trace 或导出），同时在全局「指令」面板展示告警横幅提示清理。
  3. 完整备份边界：完整备份在生成快照前检查已保存的全局指令是否命中当前已知秘密；若命中则明确拒绝创建备份并提示先修改或清空全局指令（不静默改写数据库快照，严守票 19 Q12「完整备份绝不含凭证」）。
- **注入顺序与隔离**：全局指令启用且非空时，严格先于目标 Workspace 的根说明文件注入，且**即使目标 Workspace 关闭了项目说明文件总开关，全局指令仍照常生效**；为空或关闭时不注入空块。
- **统一说明文件解析入口（单源决策）**：抽出共享解析逻辑决定目标 Workspace 生效的根说明文件，由项目页预览、`turn_context` 准备与 Verification Plan 材料读取三处共同消费。严格执行票 22 存在优先规则：`AGENTS.md` 与 `CLAUDE.md` 并存时，即便用户通过单文件开关停用了 `AGENTS.md`，也不静默回退到 `CLAUDE.md`（两者均记录为 `NotLoaded` 及各自明确原因）；停用后 Verification Plan 同样不再读取该文件，杜绝旁路泄漏。
- **界面落点与估算**：应用顶层面板区新增全局「指令」面板（与模型服务、工具链、数据管理并列）；项目页新增「说明文件与规则」分节骨架，展示全局指令入口、Workspace 总开关、根说明文件加载顺序／覆盖关系／单文件开关／截断与估算，以及按需说明文件（`README.md` 与子目录说明文件，标「需要时读取」）；同时在 Trace 的 `TurnContextCard`／ContextBreakdown 中展示实际注入条目的独立角色（全局指令／说明文件／规则文件）与实际注入 `≈` token 估算（项目页估算仅作预览，不替代实际注入记录）。

#### 1.3 `.durio/rules/*.md` 顶层发现、预算、三时点分离注入与记账（票 156）

- **发现与解析边界**：
  - 本期限定扫描目标 Workspace 根下 `.durio/rules/` 的**顶层** `.md` 普通文件（不递归子目录，严格匹配票 22 `.durio/rules/*.md` 路径形态），并校验 `.durio`、`.durio/rules` 目录与每个候选文件 canonicalize 后均未通过 symlink 逃出目标 Workspace。
  - 设定明确的扫描与解析上限（如顶层候选上限 64 个、单文件读取／解析前尺寸护栏），超限文件如实记为 `NotLoaded`（注明超限原因），避免超大目录全量预读。
  - 要求标准 YAML frontmatter（`---` 起止）声明 `paths`（字符串或字符串数组，`globs` 接受为同义别名），每条模式为相对目标 Workspace 根的 glob（拒绝 `/` 开头与 `..` 段）；缺少 frontmatter、`paths` 为空、YAML 语法错误、非法模式、非 UTF-8、越界 symlink 或命中已知秘密的文件绝不自动注入，记为 `NotLoaded` 或 `Missing` 并说明原因。
- **独立预算与排序**：
  - 预算严格分池、互不挤压：全局指令上限 32 KiB，目标根说明文件上限 32 KiB，单次 Run 动态注入的规则文件**合计上限 32 KiB**（单条超限按 UTF-8 字符边界截断，剩余预算不足以容纳下一条命中规则时如实记为 `NotLoaded` 并标明「剩余规则注入预算不足」）。
  - 命中优先级与排序：Turn 启动时的目标 Workspace 附件优先占用规则预算，同批次多个命中规则按相对路径字典序处理。Run 启动时对已启用的有效规则拍下只读内存快照（在途 Run 不随磁盘外部修改变动，下一 Run 重读）。
- **三时点严格分离（文件字节 ≠ 模型工具结果 ≠ Trace `sent`）**：
  - **绝不把规则正文拼进原始文件步骤字节或工具输出 Blob**：保留 `fileOpRequested` 原有文件字节返回、持久化脱敏与短连接输出读取通道原封不动，避免 Pi `edit` 首读用含规则字节改坏源码、避免 `write` 丢弃步骤返回值、避免 `read` 分页截断吃掉规则或污染工具输出 Blob。
  - 宿主在每次文件操作完成时，通过协议中与原始 `output` 分离的结构化字段携带本次新命中的已脱敏规则列表（含相对路径、触发路径与内容）；Gateway 在 `read`/`write`/`edit` 完成其正常分页、截断或成功消息并构造出最终 `AgentToolResult` **之后**，将转义定界的 `<durio-rule path=".durio/rules/...">...</durio-rule>` 作为独立内容块附加到该 `AgentToolResult` 交给模型，完整保留原分页提示与原文件字节。
  - **并发去重与事务记账**：单个 Run 共享一套规则去重与预算状态（覆盖 Turn 附件与并发 ToolCall）。仅在对应工具结果确定交付（或 Turn 附件确定入队）时才在核心库记为 `turn_context(role = ruleFile, state = sent, trigger_path, snapshot_blob)`；若工具步失败、`abandon`、取消、offset 越界报错或发生控制通道传输缺口导致模型未收到该结果，必须释放该规则的预留占用且不记为 `sent`，使后续成功读写仍可触发。
  - **显式声明触发时机**：Turn 目标附件在首个模型请求前注入；`read` 命中在返回文件内容时即刻注入（先于后续编辑）；未经先读的盲 `write`／`edit` 命中时，规则随该次工具完成结果返回并从模型下一步起生效（不阻断写入、不猜测 `bash` 路径）。兄弟 Workspace 同名相对路径绝不误触发目标 Workspace 规则。
  - 项目页「说明文件与规则」分节接入完整规则清单、匹配模式、解析异常原因与逐条单文件开关。

### 2. Track D — 文件树移动与批量、全局替换与检查点撤销、QuickOpen `>` 命令

#### 2.1 文件树同根拖放移动与多选批量操作（票 158，无 Schema 变更）

- **宿主移动与批量契约**：
  - `FileOperation` 协议新增 `Move { path, object, target_dir }`（同 Workspace 内跨目录移动）：校验源与目标目录均归属同一已登记 Workspace 且位于根内、不在 `ProtectedDirs` 禁区；移动源 symlink 时仅移动链接本身（不跟随目标），目标目录路径上的 symlink 不得逃出 Workspace 根；禁止把目录移入自身或子孙目录（防循环）；禁止移动已登记的子 Workspace 根目录本身；拒绝覆盖已存在目标（排他改名）；拒绝空操作（移动到原父目录）；按既有两段式日志写入 `file_operation` 表。
  - 新增批量移动／批量移到废纸篓宿主接口：请求显式携带来源与目标 `workspace_id`（宿主同样拒绝跨 Workspace 移动）；先按**路径分量**且**限定同一 Workspace** 折叠已被选中父目录涵盖的冗余子项（若选中父目录操作失败，被折叠子项绝不记为成功）；逐项在临发布前重新核对源 `object_id` 与目标目录身份，在 `begin_publication_for` 下执行并逐项返回成功清单与跳过／失败原因。
  - **混合来源双边归因**：更新 `BatchWriters` 对 `file_operation` 的解析，将 `Move` 的**源路径与目标路径**（含结果未知的悬停意图）全部计入用户写入集合。
- **前端多选、拖放、集中确认与无鼠标等价**：
  - 文件树支持 `⌘+点击` 切换选中、`⇧+点击` 连续多选与键盘等价操作，支持同 Workspace 内拖拽释放移动（跨 Workspace 释放立即拒绝并提示「不支持跨工作目录移动」），同时提供右键菜单／键盘可触发的「移动到…」目标目录选择对话框（无需鼠标即可完成移动）。
  - 单次拖放、批量移动与批量删除在执行前统一递归汇总涉及的 busy 后代文件与关联未保存脏标签：批量删除弹出单一确认框（列项数与清单，明确移到废纸篓、不永久删除）；涉及 busy 文件时做一次集中确认，二次提交**仅对已确认集合放行**。
  - 区分嵌套仓库标记、已登记子 Workspace 与普通子目录，不凭「同一树根」断言属于同一 Git 仓库。
  - 部分成功时仅对成功项同步已打开标签与草稿键（移动复用标签迁移并刷新源／目标两端目录，删除保留标签内容并标「已删除」），绝不把失败项错误同步。

#### 2.2 全局替换、两段式手动代码检查点与撤销替换（票 157：前向迁移 v56 → v57）

- **独立两段式检查点存储（绝不污染 `change_batch`）**：
  - 新增 `replace_operation`（`STRICT`，含 `id`、`project_id`、查询条件摘要、创建时间、整体状态 `pending`／`applied`／`partiallyApplied`／`undone`／`partiallyUndone`／`cleared`／`unknown` 与脏缓冲统计）、`replace_checkpoint_entry`（`STRICT`，关联 `operation_id`、`workspace_id`、`root_volume`、`root_object`、`rel_path`、`before_blob TEXT REFERENCES blob(id)`、`expected_before_sha256`、`expected_before_size`、`after_sha256`、`after_size`、编码／BOM 元信息、逐项状态 `pending`／`applied`／`skipped`／`failed`／`unknown`／`restored`／`held`／`cleared` 与跳详原因）及 `replace_undo_attempt`（记录每次撤销尝试的意图与结果）。
  - **先落依据，后写盘**：应用替换时，先将待改磁盘文件的原字节存入 `Blob Store`（`before_blob`），再在核心库提交 `replace_operation` 与全部逐文件 `pending` 意图记录；提交成功之后才逐文件发布写盘，并逐项回写实际结局（`applied`＋`after_sha256`/`after_size` 或 `skipped`/`failed`）。任何持久化失败立即中止，绝不新开磁盘副作用；崩溃重启后对悬停 `pending` 项按磁盘状态如实核对（可归类为 `notStarted`／`unknown`／`partiallyApplied`）。
  - **显式 Blob 归属与 5 GB 共享容量契约**：在项目彻底清除的 `project_blob_select_sql`／`blob_referenced_outside_project`、追踪清理与追踪彻底清除中为 `replace_checkpoint_entry.before_blob` 增加显式归属分支（验证同一 Blob 同时被另一项目或 Trace 引用时绝不误删）；将替换检查点与 Agent 批次检查点统一按 Blob ID 去重计入既有 **`5,000,000,000` bytes（5 GB）**／30 天检查点保留上限，清理事务内重查「撤销中／暂缓中」保护，释放引用与将 `replace_operation` 标记为不可恢复（`cleared`）在同一事务内原子完成。
- **同源匹配器、预览边界与编码保真**：
  - 预览生成与实际替换共用同一匹配器：对磁盘文件按真实解码文本与 `FileVersion` 计算精确匹配与正则捕获组替换结果，对已打开脏缓冲按编辑器当前文本与 revision 计算（支持识别仅在脏缓冲中出现的新匹配）；不依赖搜索 200 字符截断片段重建替换文本。
  - 当搜索触发 `SEARCH_LIMITS`（10,000 处／2,000 文件／30 s）或存在被跳过的不可用 Workspace 时，明确禁用无边界「全部替换」或显式限定并标注为「仅替换当前已预览范围」。
  - 磁盘写回按原文件解码出的 UTF-8／UTF-16 BOM 与字节范围精准替换匹配区间，完整保留未改动行的原始行尾字节（含混合行尾与非 BMP 字符），不经会统一全文件行尾的常规保存路径静默改写未改动行。
- **实时编辑器交接、脏缓冲双轨与强制 busy 约束**：
  - 宿主在最终磁盘发布前通过 `Buffers::reserve_editor` 取得并持有 `EditorWrite` 交接直至写盘完成（如需等待用户先释放再复核），采用替换专属策略而不使用通用 `WriteFirst`：
    - 预览时已为脏缓冲的文件：在前端编辑器内存缓冲内以**单次 Monaco 编辑事务**完成替换（一次 `⌘Z` 可完整撤销），保持未保存、不写盘、不建磁盘检查点；
    - 预览时为非脏磁盘文件、但临发布前已变脏的文件：跳过写盘并如实报告「已变为未保存缓冲，已跳过写盘」；
    - 干净已打开标签：磁盘写回后同步刷新内容与基准版本，若刷新间隙又变脏则保留内存修改并呈报冲突。
  - 命中活跃 Run 正在写入的 busy 文件默认跳过并列明原因；用户显式确认「强制替换被跳过项」时，**仅对用户确认的具体 busy 集合放行**，仍严格复核原预览 `FileVersion`、实时编辑器交接、`Workspace` 目录对象身份与发布条件，绝不静默切换为磁盘最新版本。
  - `BatchWriters` 纳入 `replace_checkpoint_entry`（含替换写盘、撤销写盘及悬停 `unknown` 意图），确保与活跃 Run 并发改同路径时标为「混合来源」，Agent 恢复绝不覆盖用户替换。
- **撤销替换与恢复预检**：
  - 撤销同样先写撤销意图记录并保留恢复前依据；整批预检逐文件核对当前磁盘 `FileVersion == after_version`、目标 `Workspace` 实时 `DirectoryIdentity` 与原记录 `(root_volume, root_object)` 一致（防止规格 141 异对象重新定位后将旧检查点写入拷贝目录）以及实时编辑器非脏（已变脏则判为 **Held（暂缓）**）。
  - 任一文件存在冲突或不可核实时默认整批暂缓、零磁盘写入；用户显式选择「仅恢复干净项」时仍逐项临发布复核版本、编辑器交接与目录对象身份再写回 `before_blob`；重复撤销幂等，绝不再次覆写已恢复项。若该次替换包含未保存脏缓冲替换项，结果明确提示用户在编辑器中以 `⌘Z` 撤销。

#### 2.3 QuickOpen `>` 工作台命令模式与 `⌘⇧P`（票 160，无 Schema 变更）

- 修复既有 `isQuickOpenKey` 判定使其严格区分 `⌘P`（`!shiftKey`）与 `⌘⇧P`（`shiftKey`），由文件面板与主工作台共用同一快捷键分发，纯前端 `QuickOpenMode = 'file' | 'project' | 'command'`，不新增无必要的宿主协议。
- 建立穷尽、零占位的首批命令注册表（按上下文可用性诚实置灰并标明原因，均直连既有真实界面与确认流程）：
  - **视图与面板**：切换到工作台、项目页、历史搜索；聚焦文件树、全局搜索、全局替换；打开／切换模型服务、工具链、数据管理、全局指令面板；切换到文件快速打开（`⌘P`）、切换项目（`#`）。
  - **项目与工作目录**：打开文件夹…、克隆仓库…、添加工作目录…、查看已归档项目与会话。
  - **编辑器与 Git**：保存当前文件、关闭当前标签、切换当前文件行尾（LF／CRLF）、刷新当前工作目录 Git 状态、初始化 Git（仅非 Git 时可用）、聚焦提交框（CommitBox，仅 Git 时可用）、打开分支切换器（BranchPicker，仅 Git 时可用）。
- 完整支持键盘打开、中英文模糊过滤、方向键导航、回车执行与取消后焦点回到触发处。

### 3. Track E — 系统 `git clone` 克隆仓库（票 159：前向迁移 v57 → v58）

- **两段式耐久意图记录（Schema `v57 → v58`）**：
  - 因欢迎屏克隆时尚无 `workspace_id`，不能塞入依赖 `workspace_id NOT NULL` 的 `file_operation`；新增独立表 `clone_operation`（`STRICT`，记录 `id`、脱敏后源地址、目标父目录与目录对象身份、目标文件夹名、独占暂存目录路径与身份、最终目标路径、落位模式 `newProject`／`addToProject`、目标 `project_id`、状态 `pending`／`cloning`／`published`／`registered`／`cancelled`／`failed`／`unknown`、起止时间与结局明细），遵循票 19 Q10 与 ADR 0001。
  - 崩溃重启时对未收束的 `clone_operation` 核对磁盘暂存目录并标为 `unknown`（如实披露是否残留暂存目录，不自动盲删）；应用退出时监督终止在途克隆进程组并等其收束。同步登记到项目彻底清除核心库表清单（项目彻底清除时仅清理指向该已删项目的关联记录或置空外键，不误删磁盘仓库）。
- **执行身份与系统 `git` 发现**：
  - 依据票 22 与票 25「`git clone` 到新目录由宿主以用户身份执行」，宿主直接复用 `Toolchain::git_program()`（直接检查 CLT `usr/bin/git`，不要求已登记 Node 或包管理器；未发现时提示工具链指引），保留用户本机 `HOME`、系统凭证助手与 `SSH_AUTH_SOCK`，durio 绝不采集、缓存或记录任何密码或私钥。
- **完整命令行、URL、协议、SSH 与检出护栏**：
  - **固定参数位置**：`git -c ... clone --progress --no-recurse-submodules -- <url> <staging_dir>`。全部临时 `-c` 必须放在 `clone` 子命令**之前**（确保仅作用于本次克隆进程、绝不持久化写入目标仓库 `.git/config`，自动测试回读目标 `.git/config` 证明）。
  - **干净非项目 `cwd` 与显式配置收窄**：在已核对的目标父目录（非项目仓库内）派生进程，显式传入 `-c core.hooksPath=/dev/null`、`-c core.fsmonitor=false`、`-c init.templateDir=`、`-c protocol.allow=never`、`-c protocol.https.allow=always`、`-c protocol.http.allow=always`、`-c protocol.ssh.allow=always`、`-c protocol.file.allow=always`、`-c protocol.ext.allow=never`、`-c http.followRedirects=initial`、以及清空检出期过滤执行配置（`-c filter.lfs.process=`、`-c filter.lfs.smudge=`、`-c filter.lfs.clean=`）并禁用子模块自动递归；设置 `GIT_TERMINAL_PROMPT=0`、`GIT_ASKPASS=/usr/bin/false`、`SSH_ASKPASS=/usr/bin/false`，SSH 启用非交互批处理（`BatchMode=yes`，拒绝未知主机交互卡死，保留 `SSH_AUTH_SOCK` 与用户 `~/.ssh`）并配置整体超时。
  - **严格 URL 与目标名解析**：拒绝以 `-` 开头（防参数注入）、含空白／控制字符或裸本地文件系统路径；拒绝 HTTP／HTTPS URL 内嵌 `user:pass@` 或 `token@` 凭据（防止口令写入 `.git/config` `origin`、日志与进度事件）；允许 `https://`、`http://`、`ssh://`（不含内嵌口令）、SCP 风格 `git@<host>:<path>`（不含内嵌口令）及 `file://`（单独校验空／`localhost` host、URL 解码真实路径且拒绝 `ProtectedDirs` 禁区）；目标文件夹名校验为单一安全路径分量（拒绝 `/`、`..`、`.` 与控制字符）。
  - **流式进度跨块脱敏**：持续流式推送 `--progress` stderr 至前端，并在缓冲跨块边界对已知秘密做流式脱敏。
- **独占暂存目录发布、取消收束清理与登记失败保留**：
  - 核对目标父目录真实路径、`DirectoryIdentity` 与 `ProtectedDirs`（拒主目录、根卷、系统目录、应用数据区与钥匙串），并校验最终目标路径尚不存在或为已核对身份的空目录（非空目录立即拒绝）。
  - 克隆写入父目录下 durio 独占唯一暂存目录（`.durio-clone-<uuid>.partial`，记录其 `DirectoryIdentity`）；进程退出码 0 且**整个进程组确认收束**后再原子无覆盖发布至最终目标路径（若目标原为预存在空目录，临发布前复核其 `DirectoryIdentity` 且仍为空后再落位；若期间变为非空或被外部替换则拒绝覆写并保留用户目录）。
  - 取消或失败路径：向独立进程组发 `SIGTERM`（宽限后 `SIGKILL`），**必须等待整个进程组确认收束**并核对暂存目录身份仍归本次操作后，才仅删除该暂存目录；若暂存目录被外部替换、出现外来内容或无法确认进程组收束，则保留目录并如实报告原因。
  - 登记解耦：克隆成功发布到最终目录后，调用既有 `Workbench::open` 或 `add_workspace` 完成登记；若后续登记失败（例如所选目标项目在克隆期间被归档），**绝不删除已克隆完成的仓库**，而是保留在磁盘并如实报错、提供「重试登记／打开」路径。
- **UI 入口**：欢迎屏、侧栏项目区、项目页「工作目录」分节与 QuickOpen `>` 提供「克隆仓库…」对话框，支持输入 URL、选择父目录、编辑目标文件夹名（默认从 URL 末段去 `.git` 推导）、选择「打开为新项目（默认）」或「加入当前项目作为工作目录」（活动未归档项目可选）。

## Sub-Ticket Plan（6 张垂直切片，4 波次无冲突 DAG）

| 子票                                                                                                   | 轨道／波次  | Blocked by                                                                                                                                                | Schema 变更    | 核心交付                                                                                                  |
| ------------------------------------------------------------------------------------------------------ | ----------- | --------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------- | --------------------------------------------------------------------------------------------------------- |
| [155：全局指令、按文件说明开关与说明文件管理页](155-global-instructions-and-instruction-management.md) | C1 / Wave 1 | none                                                                                                                                                      | **v55 → v56**  | 全局指令与三处秘密防线、按文件开关、`turn_context` 扩展、统一说明解析（含 Verification Plan）、项目页骨架 |
| [158：文件树同根拖放移动与多选批量操作](158-file-tree-move-and-batch-operations.md)                    | D2 / Wave 1 | none                                                                                                                                                      | 无（承接 v55） | 同根跨目录 `Move`、多选批量移动／废纸篓、临发布复核、symlink／嵌套边界、双边混合来源归因与无鼠标目录选择  |
| [156：`.durio/rules/*.md` 规则文件解析与按路径单次注入](156-rule-files-and-path-matched-injection.md)  | C2 / Wave 2 | [155](155-global-instructions-and-instruction-management.md)                                                                                              | 无（承接 v56） | 顶层 `.durio/rules/*.md` 解析与限额、启动快照、独立通道附件＋`read`/`write`/`edit` 单次注入与 Trace 记账  |
| [157：全局替换、手动代码检查点与撤销替换](157-global-replace-checkpoint-and-undo.md)                   | D1 / Wave 2 | [155](155-global-instructions-and-instruction-management.md)、[158](158-file-tree-move-and-batch-operations.md)                                           | **v56 → v57**  | 两段式替换与撤销检查点、实时 `EditorWrite` 交接、同源匹配器、脏缓冲原子替换、混合来源归因与 5 GB 共享保留 |
| [159：系统 `git clone` 克隆仓库](159-system-git-clone-repository.md)                                   | E1 / Wave 3 | [157](157-global-replace-checkpoint-and-undo.md)                                                                                                          | **v57 → v58**  | `clone_operation` 两段式耐久表、`git -c ... clone` 完整护栏、独占暂存发布与收束清理、克隆对话框与登记重试 |
| [160：QuickOpen `>` 工作台命令模式与 `⌘⇧P`](160-quick-open-workbench-commands.md)                      | D3 / Wave 4 | [155](155-global-instructions-and-instruction-management.md)、[157](157-global-replace-checkpoint-and-undo.md)、[159](159-system-git-clone-repository.md) | 无（承接 v58） | 区分 `⌘P`/`⌘⇧P` 快捷键、穷尽零占位 `>` 命令注册表（含导航／面板／克隆／替换／编辑／Git）与键盘回焦        |

## Testing Decisions

### 好测试的标准

沿用[规格 141](141-multi-project-and-multi-workspace.md)与[规格 150](150-persistence-p2-closing.md)原则：只验证外部可观察行为与关键失败模式（真实磁盘字节、编码／BOM／混合行尾、废纸篓与移动后对象身份、非空旧库迁移与外键完整性、发往假上游的真实请求上下文与完整输出 Blob／Trace 回读、受控模板阳性对照克隆与暂存目录清理、纯视图函数与快捷键状态机），不为冗余字段堆砌重复断言；行为变更与并发边界遵循[测试约定](../../../docs/agents/testing.md)。

### 复用既有测试接缝

沿用仓库三处既有测试接缝，不新增重型测试基础设施：

1. **接缝 ①（宿主模块与存储测试）**：临时 `AppDataArea`＋真实 SQLite `CoreStore`（含非空旧库升级夹具 v1／v7／v9／v51／v55→56→57→58、`PRAGMA foreign_key_check` 与逆向辅助）＋`BlobStore`＋真实临时目录与本机裸 Git 仓库（`file://`），覆盖全局指令存取与「先存后加凭证」的备份拒绝／Turn 拒绝、按文件说明开关与 Verification Plan 共用解析、顶层 `.durio/rules/*.md` 解析／限额／越界拦截、两段式替换与撤销意图／崩溃核对／强制 busy／混合来源归因／5 GB 共享容量与跨项目共享 Blob 清除、同根移动与批量操作的循环／覆盖／symlink／子项折叠／双边归因，以及 `git -c ... clone` 受控模板阳性对照、配置未持久化回读、取消收束清理、预存在空目录、外部替换保护、登记失败保留仓库与无 Node 工具链仅 CLT 克隆。
2. **接缝 ②（Run 编排端到端夹具）**：真实 Gateway、Pi SDK、宿主中继与本机假上游，验证：
   - 全局指令严格位于项目 `AGENTS.md` 之前，且 Workspace 总开关关闭时全局指令仍生效；
   - 单文件关闭 `AGENTS.md`（含与 `CLAUDE.md` 并存）后，真实请求与 Verification Plan 均不出现该文件内容；
   - 未命中 `.durio/rules/*.md` 与兄弟 Workspace 同名相对路径时，请求中零出现目标规则正文；
   - 附件及 `read`／`write`／`edit` 命中目标路径时，首次可见请求收到规则、同 Run 重复读写不重复注入，同时回读原文件未被规则字节改坏、原分页提示保留、ToolCall 输出 Blob 与 Trace `turn_context` 各自准确；步骤失败／`abandon`／offset 越界释放预留后，后续成功读写仍可触发；
   - Run 启动后外部修改磁盘规则文件，在途 Run 不变、下一 Run 生效；ContextBreakdown 展示实际注入 `≈` token 估算。
3. **接缝 ③（前端纯视图测试）**：Node 原生 test runner 测试全局指令与秘密告警视图、项目页说明文件与规则清单视图、搜索替换预览与同源匹配／脏缓冲单次撤销／暂缓状态机、文件树多选／拖放／无鼠标目录移动与集中确认状态、QuickOpen `>` 模糊筛选／`⌘P` vs `⌘⇧P` 快捷键分发／上下文禁用／回焦，以及克隆对话框 URL 解析／进度／取消／登记重试状态。

### 场景落点（对照 `p2.md`「工作台 P2 能力（票 22）」）

| 验收能力               | 子票 | 接缝 | 要证明的核心行为与关键失败模式                                                                                                                                                                              |
| ---------------------- | ---- | ---- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 全局指令与说明文件管理 | 155  | ①②③  | 全局指令保存／先存后加凭证拦截（Turn 拒绝＋备份拒绝）／跨项目先于 `AGENTS.md` 注入（总开关关时仍生效）；单文件关闭后 Turn 与 Verification Plan 均不泄回；并存停用 `AGENTS.md` 不回退；非空 v55→56 迁移保真  |
| 规则文件按路径注入     | 156  | ①②③  | 顶层 `.durio/rules/*.md` 仅在附件或 `read`/`write`/`edit` 命中时经独立通道单次注入并记 Trace；原文件字节、分页与输出 Blob 零污染；失败／abandon 释放预留；无 frontmatter／越界／超限记 `NotLoaded`          |
| 全局替换与撤销         | 157  | ①③   | 两段式先落检查点再写盘；同源匹配器；脏缓冲单次 Monaco 撤销不写盘；临发布变脏跳过／撤销变脏暂缓；保留 BOM 与未改行行尾；异对象重定位拒写；混合来源归因与 5 GB 共享保留／跨项目共享 Blob 清除；强制 busy 复核 |
| 拖放移动与多选批量     | 158  | ①③   | 同根拖放与无鼠标目录移动成功、标签与草稿键同步；循环／覆盖／跨根／移动子 Workspace 根被拒；批量分量折叠、父失败子不记成功、集中 busy 与脏标签确认；symlink 边界；Move 双边归因不进 Agent 批次               |
| QuickOpen `>` 命令     | 160  | ③    | `⌘P` 与 `⌘⇧P` 互不串扰；`>` 模糊匹配并触发穷尽清单中的真实回调（导航／面板／克隆／替换／编辑／Git）；不可用项诚实置灰；键盘导航与取消回焦                                                                   |
| 系统 `git clone`       | 159  | ①③   | `clone_operation` 两段式耐久；仅 CLT 无 Node 可克隆；`git -c ... clone` 模板 hook 阳性对照零触发且 `.git/config` 未持久化临时项；URL 禁内嵌口令与 `-`；独占暂存发布／收束清理／登记失败保留仓库             |

### 原生界面验收（自动证据全绿后在 cmux 执行）

1. **指令与规则闭环**：在全局「指令」面板保存全局指令，在项目页确认加载顺序、单文件开关与 `.durio/rules/*.md` 列表；跑通一条读写命中文件的 Run，在 Trace 中核对全局指令先于 `AGENTS.md`、命中规则带触发路径与 `≈` 估算可见，不命中时不出现。
2. **替换、文件树与命令面板**：在全局搜索页对含脏标签与干净文件的结果执行替换并验证脏标签保留未保存、磁盘文件已改，再点「撤销替换」核对恢复与脏标签提示；在文件树执行多选废纸篓与同根拖放／菜单移动；按 `⌘⇧P` 执行视图切换与打开克隆对话框。
3. **克隆仓库闭环**：经「克隆仓库…」对话框克隆一个本机裸仓库（或测试远端），观察实时进度并在完成后自动打开为新项目，再测试取消克隆确认不留暂存目录。

### 工程检查

按实际改动运行完整 `pnpm check`（含 `protocol:check`、`format:check`、`docs:check`、`lint:ts`、`typecheck`、`build:check`、`lint:rust`、`test`）；验证旧库升级夹具、`PRAGMA foreign_key_check` 与项目彻底清除表及 Blob 归属断言全部通过。

## Out of Scope

- **Codebase Intelligence（已移出初版）**：`@` 符号搜索、跨文件已解析跳转与代码索引库（已在票 38／40 移出初版，已随 Q7 同步清理 `GLOSSARY.md`「快速打开」中的过期「符号」字样）。
- **受管临时副本列表（票 14，P3）**：按规格 141 Q7 裁定从 `p2.md` 移入 `p3.md`，与多 Agent 子 worktree 一并交付，不在 P2 造空壳列表。
- **跨 Workspace 拖放移动**：明确不支持跨工作目录拖放搬迁文件，避免隐式跨 Git 仓库与权限边界操作。
- **内置 Git 凭证采集／SSH 密钥管理界面**：凭证完全由用户本机系统 `git` 与钥匙串／`ssh-agent` 处理，durio 不弹窗采集密码或私钥。
- **递归子目录 `.durio/rules/**`**、**快捷键自定义、多窗口、LSP 接入与全局替换之外的文件操作检查点撤销**：均不在本规格范围内。

## Further Notes

### 集成热点与协调提醒

- 协议生成物（`crates/protocol/` → `packages/protocol/`）、Tauri 命令注册、`App.tsx` 与 `FilesPanel.tsx` 为跨票热点，由波次集成者统一收口并复跑完整 `pnpm check`。
- `155`、`157`、`159` 按波次严格串行推进核心库 `MIGRATIONS`（`v55 → v56 → v57 → v58`）及项目彻底清除表清点清单，避免并发迁移编号冲突。
- `157` 依赖 `158` 先落地，避免两票同时修改 `store/review.rs`、`FilesPanel.tsx` 与编辑器交接逻辑。

### P2／P3 阶段清单 18 项逐项归属与收口

全部 6 张子票完成、经独立评审与用户接受后，在 [P2 阶段清单](../../../docs/acceptance/stages/p2.md) 与 [P3 阶段清单](../../../docs/acceptance/stages/p3.md) 同步按规格 141 **Q7 裁定**移交第 18 项，并登记「责任：工作台 P2 能力（票 22）」为 **通过**（如实区分自动证据、原生观察与用户接受状态）：

| #   | `p2.md`「工作台 P2 能力」条目                 | 证据归属来源                                                                                                                    |
| --- | --------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| 1   | 多项目与最近项目                              | [规格 141](141-multi-project-and-multi-workspace.md)（142–143）                                                                 |
| 2   | 置顶                                          | [规格 141](141-multi-project-and-multi-workspace.md)（142–143）                                                                 |
| 3   | 归档与恢复                                    | [规格 141](141-multi-project-and-multi-workspace.md)（142–143）                                                                 |
| 4   | 多 Workspace                                  | [规格 141](141-multi-project-and-multi-workspace.md)（145–148）                                                                 |
| 5   | 项目识别页                                    | [规格 141](141-multi-project-and-multi-workspace.md)（144）                                                                     |
| 6   | 说明文件与全局指令                            | 本规格 [155](155-global-instructions-and-instruction-management.md)（接续 148）                                                 |
| 7   | 规则文件                                      | 本规格 [156](156-rule-files-and-path-matched-injection.md)                                                                      |
| 8   | 全局替换与撤销                                | 本规格 [157](157-global-replace-checkpoint-and-undo.md)                                                                         |
| 9   | `>` 工作台命令                                | 本规格 [160](160-quick-open-workbench-commands.md)（`@` 已随票 38／40 移出初版）                                                |
| 10  | 拖放与批量                                    | 本规格 [158](158-file-tree-move-and-batch-operations.md)                                                                        |
| 11  | 嵌套仓库                                      | [规格 86](86-p2-git-operations.md)（88）                                                                                        |
| 12  | Git 字母／CommitBox／BranchPicker／初始化 Git | [规格 86](86-p2-git-operations.md)（88、93、96、97）＋[规格 141](141-multi-project-and-multi-workspace.md)（147）               |
| 13  | 两种审阅范围                                  | [规格 141](141-multi-project-and-multi-workspace.md)（147）                                                                     |
| 14  | 克隆                                          | 本规格 [159](159-system-git-clone-repository.md)                                                                                |
| 15  | 彻底清除                                      | [规格 141](141-multi-project-and-multi-workspace.md)（149）                                                                     |
| 16  | 缓冲草稿恢复                                  | P1 [票 51](51-editor-buffers-and-drafts.md)（强退恢复）＋[规格 141](141-multi-project-and-multi-workspace.md)（143 切项目恢复） |
| 17  | 终端按 Workspace                              | [规格 141](141-multi-project-and-multi-workspace.md)（147）                                                                     |
| 18  | 受管临时副本列表                              | 移交 P3（[票 14](14-multi-agent.md)，规格 141 Q7 裁定；本规格接受时更新 `p2.md`／`p3.md`）                                      |

### 按需读取入口

- 工作台与文件恢复契约：[票 22 Answer](22-project-workbench.md#answer)、[票 09 Answer](09-file-git-recovery.md#answer)
- 前置实现规格：[规格 86](86-p2-git-operations.md)、[规格 141](141-multi-project-and-multi-workspace.md)、[规格 150](150-persistence-p2-closing.md)
- 持久化、隔离与编码标准：[票 19 Answer](19-storage.md#answer)、[票 25 Answer](25-isolation-route.md#answer)、[ADR 0001](../../../docs/adr/0001-single-core-store-and-blob-store.md)、[GLOSSARY.md](../../../GLOSSARY.md)、[CODING_STANDARDS.md](../../../CODING_STANDARDS.md)
- 阶段验收与测试约定：[P2 阶段清单](../../../docs/acceptance/stages/p2.md)、[P3 阶段清单](../../../docs/acceptance/stages/p3.md)、[测试约定](../../../docs/agents/testing.md)

## Comments

- 2026-12-01：经第一轮设计访谈（Q1–Q7），用户回复「全按推荐」，七项产品方向正式确立，同日清理 `GLOSSARY.md`「快速打开」中过期「符号」一词并起草父规格 `154`。
- 2026-12-01：按用户授权邀请 Codex（`gpt-6.2-astra` high，`durio-spec-review`）对父规格 `154`（SHA-256 `bf5288c6…`）与 6 票拆分方案做只读源码对照评审，并由调度者逐条在源码中复核后作出最终裁定，全部 8 条硬伤与 4 条优化已吸纳进本规格正文并落盘为 6 张子票 [155](155-global-instructions-and-instruction-management.md)–[160](160-quick-open-workbench-commands.md)（4 波次 DAG）：
  1. **156 三时点分离与规则边界**：规则正文绝不拼入原始文件字节／ToolOutput Blob，改经独立结构化通道在最终 `AgentToolResult` 形成后附加转义 `<durio-rule>` 块；失败／`abandon`／取消／传输缺口释放预留不记 `sent`；收紧为顶层 `.durio/rules/*.md` 与候选数／独立 32 KiB 预算；明示盲 `write`/`edit` 随结果生效。
  2. **155 单源解析与三处秘密防线**：统一说明文件解析供项目页、`turn_context` 与 Verification Plan 共用（堵住单文件停用旁路泄漏，并守住 `AGENTS.md`/`CLAUDE.md` 并存不回退）；保存／Turn 准备复用含 `pending`+`confirmed` 的 `KnownSecrets`，并在 `create_full_backup` 命中已知秘密时明确拒绝备份；明确 `155` 不预先承诺 `156` 的规则解析；补非空旧库迁移与 `cleanup`/`export`/`fts` 边界。
  3. **157 两段式替换／撤销、实时交接、混合归因与 5 GB 容量**：先落 `before_blob` 与逐文件意图再写盘，撤销同样记意图并核对 `FileVersion`＋`DirectoryIdentity`；临发布经 `Buffers::reserve_editor` 持 `EditorWrite` 交接（替换遇脏跳过、撤销遇脏暂缓）；预览与执行共用同源匹配器、脏缓冲单次 Monaco 撤销、保留 BOM 与未改行行尾；接入 `BatchWriters` 混合来源归因与显式 `project_blob_select_sql` 归属；修正容量为 `5,000,000,000` bytes（5 GB）并与批次检查点去重共享。
  4. **158 批量对象绑定与双边归因**：请求绑定来源／目标 Workspace 身份，按路径分量同根折叠（父失败子不记成功），集中确认 busy 后代与关联脏标签并仅放行已确认集合；临发布复核 `object_id` 与目标目录身份；明确 symlink／嵌套仓库／子 Workspace 边界；`Move` 源与目标双路径接入 `BatchWriters`；补无鼠标目录移动入口。
  5. **159 `git -c` 位置修正、完整护栏、独占暂存发布与 `clone_operation` 耐久表**：固定 `git -c ... clone` 防止临时配置持久化入目标 `.git/config`，收窄协议／重定向／filter／SSH `BatchMode` 并拒 URL 内嵌口令；改用受控模板 hook 阳性对照；独占暂存目录发布、进程组确认收束后再安全清理、登记失败保留仓库；新增 `clone_operation` 两段式耐久表（Schema `v57 → v58`，移入 Wave 3 串行化迁移）。
  6. **160 快捷键修复与穷尽清单**：修复 `isQuickOpenKey` 区分 `⌘P` 与 `⌘⇧P`，穷尽列出全部真实命令（补上聚焦 CommitBox 与打开 BranchPicker），纯前端模式不增无谓宿主协议。
  7. **DAG 与 18 项映射**：确立 4 波次 6 票 DAG（Wave 1: `155 ∥ 158`；Wave 2: `156 ∥ 157` [`157 ← 155, 158`]；Wave 3: `159 ← 157`；Wave 4: `160 ← 155, 157, 159`），补齐 `p2.md` 18 项含 P1 票 `51` 的完整归属表。
- 2026-12-01：正式发布修订后的父规格 `154` 及 6 张垂直实现子票 [155](155-global-instructions-and-instruction-management.md)–[160](160-quick-open-workbench-commands.md)（均设 `Parent: 154`、`Stage: P2`、`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施）。未修改产品代码、未推送、未写 GitHub。
- 2026-12-02，四波次集成与双轴 `code-review`（`int/p2-workbench-closing-154`，基于 `main` `9c8a8d0b4`，产品提交止于 `8bdf40c9d`，`SCHEMA_VERSION = 58`、`PROTOCOL_VERSION = 14`，待用户接受）：完成全部 6 张子票 [155](155-global-instructions-and-instruction-management.md)–[160](160-quick-open-workbench-commands.md)的四波次实施、各票独立核验及双轴 `code-review` 修复与终审；最终产品提交 `8bdf40c9d` 通过完整 `pnpm check` exit 0（**2,674 通过** [desktop TS 846、Gateway TS 65、fixtures 155、Rust workspace 1,608]／0 失败／26 ignored／0 警告）：
  - Wave 1：[158](158-file-tree-move-and-batch-operations.md)（`ticket/158-file-tree-move-and-batch` @ `c219e9797`，合并 `625b9139d`，`verifier-ts` #25 ＋ `verifier-rust` #26）；[155](155-global-instructions-and-instruction-management.md)（`ticket/155-global-instructions-and-management` @ `e9167623c`，合并 `82654e608`，Schema v55→v56，`verifier-rust-2` #36 ＋ `verifier-ts` #42）。
  - Wave 2：[156](156-rule-files-and-path-matched-injection.md)（`ticket/156-rule-files-path-injection` @ `69403edfb`，合并 `dbef007a0`，`PROTOCOL_VERSION = 14`，`verifier-ts` #74 ＋ `verifier-rust` #75）；[157](157-global-replace-checkpoint-and-undo.md)（`ticket/157-global-replace-checkpoint-undo` @ `5fb57727c`，合并 `fa200da6c`，Schema v56→v57，`verifier-rust-157` #85 ＋ `verifier-ts-157` #86）。
  - Wave 3：[159](159-system-git-clone-repository.md)（`ticket/159-system-git-clone` @ `5e2b3973d`，合并 `a5efd6e03`，Schema v57→v58，`verifier-ts` #109 ＋ `verifier-rust` #110）。
  - Wave 4：[160](160-quick-open-workbench-commands.md)（`ticket/160-quick-open-workbench-commands` @ `20b71ea25`，合并 `750cbe166`，纯前端，`verifier-ts` #121）。
  - 双轴 `code-review`：对集成候选 `750cbe166` 开展 `review-154-std`（#126）与 `review-154-spec`（#127）审查，在 `fix/154-code-review` @ `8bdf40c9d`（线性快进至 `int/p2-workbench-closing-154`）修复全部 4 项阻塞缺陷（全局指令防线 ② `KnownSecrets.pending` 统一拦截、多 Workspace `ReplaceService::apply`/`undo` 原子 `publish_all_async` 消除 AB-BA 死锁、在途 `replace_operation` 纳入 Q6 `execution_blockers` 与失败收束、Phase-2 持久化失败如实汇报已写盘文件且撤销返回 `ReplaceUndoStatus::Unknown`）、新增跨票 Seam A/B/C 回归测试及 2 项清理（`store/review.rs` `workspace` 关联与 `coalesce(ended_at, settled_at)`、QuickOpen 统一经 `files.showQuick`），获终审批准：`review-154-std` **0 hard violations**（#141）、`review-154-spec` **0 findings**（#142）。
  - 当前状态：父规格 `154` 保持 `Status: ready-for-agent`、`State: open`，子票 `155`–`160` 均保持 `Status: ready-for-agent`、`State: open（已实现于 int/p2-workbench-closing-154，待用户接受）`（均未关闭）。原生界面验收尚未执行；[P2 阶段清单](../../../docs/acceptance/stages/p2.md)与 [P3 阶段清单](../../../docs/acceptance/stages/p3.md)收口登记留待用户接受后执行；`main` 保持在 `9c8a8d0b4` 未改动；未推送、未写 GitHub。
- 2026-12-02，cmux 原生界面验收（Round 1 修复 + Round 2 通过，`int/p2-workbench-closing-154` 最终产品提交 `eaf5cacc3`，待用户接受）：两轮 cmux 原生界面验收组合覆盖 S0–S4 共 **13/13 场景通过**，完整交付记录见[原生界面验收报告](../deliveries/154-workbench-p2-closing/native-20261202/README.md)（本机原始证据 `~/Durio-artifacts/p2-154-native/` 126/126 与 `~/Durio-artifacts/p2-154-native-r2/` 33/33，均为 ad-hoc deep-sealed debug 包，非 Tier A）：
  - Round 1（`91768d302`／产品 `8bdf40c9d`）：跑完 S0–S4，11/13 通过、检出 2 项缺陷——S1.2（[票 156](156-rule-files-and-path-matched-injection.md)）无效规则行仍渲染已勾选复选框；S3.2（[票 159](159-system-git-clone-repository.md)）中途取消克隆遇 macOS 瞬态 `Operation not permitted (os error 1)` 保留 1 个暂存目录。
  - 修复与门禁：`fix/154-native-findings` @ `eaf5cacc3`（完整 SHA `eaf5cacc36f9c4d3a5977283fb90532930c134c9`，线性快进至 `int/p2-workbench-closing-154`）修复两项缺陷，获独立双轴复审 `review-native-fix`（#151）**0 findings**（Standards 0／Spec 0）与全量 `pnpm check` exit 0（**2,680 通过** [desktop TS 846、Gateway TS 65、fixtures 155、Rust workspace 1,614]／0 失败／26 ignored／0 警告）。
  - Round 2（`eaf5cacc3`，`--no-fake`）：定向复验 R2-S0、R2-S1.2、R2-S3.2、R2-S4 **4/4 全通**，且 Round 1 126/126 校验和仍全部通过。
  - 当前状态：父规格 `154` 保持 `Status: ready-for-agent`、`State: open`，子票 `155`–`160` 均未关闭；[P2 阶段清单](../../../docs/acceptance/stages/p2.md)、[P3 阶段清单](../../../docs/acceptance/stages/p3.md)与 `main`（`9c8a8d0b4`）均未改动；未推送、未写 GitHub。
- 2026-12-02，用户接受并本地快进合入 `main`：用户显式确认按选项 1 接受父规格 `154` 及全部 6 张子票 [155](155-global-instructions-and-instruction-management.md)–[160](160-quick-open-workbench-commands.md)（最终产品提交 `eaf5cacc3` [`eaf5cacc36f9c4d3a5977283fb90532930c134c9`]，`SCHEMA_VERSION = 58`、`PROTOCOL_VERSION = 14`；完整 `pnpm check` exit 0，**2,680 通过** [desktop TS 846、Gateway TS 65、fixtures 155、Rust workspace 1,614]／0 失败／26 ignored／0 警告；双轴 `code-review` 与原生修复独立双轴复审 `review-native-fix` 均 0 findings；两轮 cmux 原生界面验收组合 S0–S4 **13/13 场景通过**，详见[原生界面验收报告](../deliveries/154-workbench-p2-closing/native-20261202/README.md)）。`main` 从 `9c8a8d0b4` 以 `git merge --ff-only` 快进至 `int/p2-workbench-closing-154`（保留 `int/p2-workbench-closing-154`，已合并的 `ticket/155..160` 与 `fix/154-*` 分支以 `git branch -d` 清理），父规格 `154` 与子票 `155`–`160` 正式置为本地 `closed`／`completed`；同步更新 [P2 阶段清单](../../../docs/acceptance/stages/p2.md)登记「责任：工作台 P2 能力（票 22）」通过，并按规格 141／154 Q7 裁定将原第 18 项「受管临时副本列表」移交 [P3 阶段清单](../../../docs/acceptance/stages/p3.md)；未推送、未写 GitHub。
