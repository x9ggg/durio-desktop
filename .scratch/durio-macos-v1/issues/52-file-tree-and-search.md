# 52：文件树操作与项目搜索

ID: 52
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（补测整合，现有验收逐项核对后再次关闭）
Assignee: none
Blocked by: 51
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（同步原关闭、重开、修复、残余证据边界和再次关闭）
Implementation commits: ce7e289b（宿主＋平台＋协议＋迁移）、c5ba33d2（界面与编辑器导航）、eb41a77c（首次交付最终代码）；记录 9048c71b；合并 7e616a46、记录 e9307f59／25be35f7（首次关闭）；b83a2652275723081ef4b18bb60c4dfa7d994928（2026-11-06：存活复核与正常入口覆盖修复）
Updated: 2026-11-06（修正口径复核后再次关闭）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 支持基础文件操作、快速打开和全局搜索；路径及覆盖操作遵守同一保护规则。

**Blocked by:** [51：保护脏缓冲与外部修改](51-buffer-and-external-changes.md)。

## Acceptance criteria

- [ ] 在当前 Workspace 的文件树创建、重命名和删除文件／目录，结果与真实磁盘及打开标签同步；失败保留实际结果，不误报整批成功。
- [ ] 目标变化、同名冲突、脏缓冲及越界路径遵守已定门控；不静默覆盖用户内容，操作不能绕过 Workspace 的访问规则。
- [ ] 快速打开以目录遍历发现文件，全局搜索显示文件位置与匹配上下文；忽略规则、不可读项目和结果失效可解释，不依赖代码索引。
- [ ] 从文件树、快速打开或搜索结果导航到同一真实文件及位置，外部变化后重新核对；问题面板保留编辑器诊断与验证命令的来源差别。
- [ ] 验证文件操作的成功／冲突／失败及搜索导航，保留用户缓冲和后续外部变动；全局替换、LSP、别名扫描不在本票。

## Scope and verification

基础文件操作和导航贯通现有工作台；不增加代码索引、全局替换或 P2 管理面。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 22](22-project-workbench.md)、[票 9](09-file-git-recovery.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Delivery record（2026-11-03，本地提交、未推送；待整合核对）

实施者：Claude Code implementer 子 agent（`ub-mode`），worktree `/Users/nineofour/.codex/worktrees/durio-p1-t52/Durio-desktop`，分支 `codex/p1-52-file-tree-and-search`，基线 `f5f9bd17`。只用隔离 HOME、合成项目目录与临时数据区；未调用模型、未读写 Keychain、未调整 TCC／证书／签名；未推送、未写 GitHub。交付材料：[deliveries/52-file-tree-and-search](../deliveries/52-file-tree-and-search/README.md)。父票 47 未改。

**提交：** `ce7e289b`（hook `pnpm check` 第二次通过，第一次 rustfmt 未格式化：`checks/hook-commit-a-1..2.txt`）、`c5ba33d2`（hook 一次通过，`hook-commit-b-1.txt`）、`eb41a77c`（最终代码，hook 一次通过，`hook-commit-c-1.txt`）。三次 hook 的输入都是暂存树，工作区另有未跟踪的交付材料。

### 实现

| 部分                    | 内容                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| ----------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 平台接缝 ③              | `rename_exclusive`（`renamex_np` + `RENAME_EXCL`，目标已存在即失败、不跟随链接）、`move_to_trash`（`/usr/bin/trash`，不永久删除）                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| 宿主 `project_files.rs` | 懒加载列一层（目录在前、自然排序、显示点文件、隐藏 `.git`、按忽略规则标记、每层 2,000 项）；新建文件／文件夹、同目录改名、删除到废纸篓：路径与名称只允许普通分量，所在目录解析链接后须在 Workspace 内且不在禁区，改名／删除前按设备＋卷内编号核对仍是列出时的对象，目标已存在不覆盖；先登记意图再记录实际结果，登记失败不操作。快速打开清单与全局搜索按 `ignore` 0.4.34 遍历（Workspace 内 `.gitignore`／`.ignore`／`.git/info/exclude`，不要求 Git 仓库；默认排除 `node_modules`；不跟随链接；不建索引）；搜索按编辑器解码规则只搜文本，二进制／无法解码、>20 MB、读不到、链接分别计数，指向禁区的链接计为受限文件只计数；上限 10,000 处／2,000 文件／30 s；列与长度按 UTF-16 |
| 核心库迁移              | 1 条（`-- 票 52：`）：`file_operation`（Workspace、操作 JSON、登记时间、结果 JSON、结束时间；结果为空＝未知）。票 53 的升级用例相应多撤一张表                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| 协议                    | 新增 `EntryKind`、`TreeEntry`、`ListDirectory`、`FileOperation`、`FileOperationOutcome`、`UnreadablePath`、`ListFiles`、`SearchQuery`、`SearchOutcome`、`FileMatches`、`TextMatch`、`SearchStats`、`SearchLimit`；未改既有类型                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| Tauri 命令              | `list_directory`、`perform_file_operation`、`list_files`、`search_project`（阻塞线程池）                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| 界面                    | `fileTreeView.ts`（树、对话、操作后重新列出、监听事件重新列出）、`searchView.ts`（文件名模糊匹配、搜索请求与结果说明、过期标注）、`editorView.ts`（`navigate` 重新核对已打开标签并定位、结果版本不同时提醒；`moved` 让标签、未保存缓冲与草稿跟到新路径；`removed` 核对被删位置下的标签）、`FilesPanel.tsx`（只渲染；⌘P）。依赖新增 `ignore`、`globset`、`regex`、`walkdir`（crates.io，`Cargo.lock` 记录版本）                                                                                                                                                                                                                                                                 |

### 验收逐项

| 验收条目                                                                                               | 结论                      | 证据                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| ------------------------------------------------------------------------------------------------------ | ------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 创建、重命名、删除文件／目录，与磁盘及打开标签同步；失败保留实际结果，不误报成功                     | 已证明                    | 宿主 `creating_a_file_or_folder_never_replaces…`、`renaming_moves_the_same_object…`、`deleting_moves_the_item_to_the_trash_and_a_refused_trash_leaves_it_in_place`、`every_operation_records_its_intent_and_then_its_actual_outcome`；平台 `renaming_*`；前端 `creating a file in the selected folder…`、`renaming sends the listed object…`、`deleting asks first…`、`a changed object, an outside target, a refusal or a failure is reported and the folder is listed again`、`a host error is reported and not shown as done`、`renaming in the tree moves open tabs…`、`deleting in the tree marks open tabs…`；实机 52-03／04／06／14／15 与 `desktop/run*-*.txt` |
| 2 目标变化、同名冲突、脏缓冲与越界路径遵守门控，不静默覆盖、不绕过 Workspace 访问规则                  | 已证明（busy 提示见缺口） | 宿主 `an_operation_on_an_object_that_changed_since_it_was_listed_does_nothing`、`names_and_paths_that_would_leave_the_folder_or_the_workspace_are_refused`（`..`、绝对路径、链接到外部→OutsideWorkspace、链接到凭证库→ControlData）、`an_operation_whose_intent_cannot_be_recorded_changes_nothing`、`without_a_usable_workspace…`；前端删除确认点名未保存标签、改名后未保存缓冲与草稿跟随；手工变异①②③④⑤⑥ KILLED；实机 52-03、52-05、52-12                                                                                                                                                                                                                            |
| 3 快速打开以目录遍历发现文件；全局搜索显示位置与上下文；忽略规则、不可读项、结果失效可解释；不依赖索引 | 已证明                    | 宿主 `quick_open_*` 两项、`search_*` 与 `binary_large_unreadable_and_linked_files_are_counted_but_not_searched`、`invalid_patterns_and_globs…`；前端 `quick open walks the folder each time…`、`a disk change while quick open is shown…`、`the summary says what was not searched…`、`a disk change after a search marks the results…`；实机 52-07／08／10／16                                                                                                                                                                                                                                                                                                        |
| 4 从文件树、快速打开、搜索结果导航到同一真实文件及位置，外部变化后重新核对；问题面板保留来源差别       | 已证明                    | 前端 `navigating opens the file and moves the cursor…`、`navigating to an open tab checks the disk again first`、`opening from the tree without a position checks an open tab again…`、`a search result whose file changed since the search…`、`the editor reveals a navigation once…`；实机 52-02／09／11。问题面板沿用票 50「问题 · 编辑器本地诊断」，未混入其他来源（验证命令结果由 67／68 产生）                                                                                                                                                                                                                                                                   |
| 5 验证文件操作成功／冲突／失败与搜索导航，保留用户缓冲与后续外部变动；不含全局替换、LSP、别名扫描      | 已证明                    | 上列用例；RED／GREEN 见交付 README；未引入替换、LSP 或索引                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |

### 未覆盖与缺口

- **busy 提示**（票 22：命中当前 Run 正在写入的文件时提示「durio 正在修改此文件」）：没有实现。现有写入归属（票 53 `WriteCoordinator`）以整个 Workspace 为范围，没有「哪个文件正在被写」的事实，不据此猜测；首个能给出逐文件写入事实的受管写入在票 61。用户操作仍由宿主按对象核对，Agent 下一步按现有核对机制重新读取。
- **入口未全**：树用工具栏代替右键菜单；「搜索此文件夹」未实现；「添加到上下文」属票 60。拖放移动、多选批量、键盘等价操作与树的方向键导航属 P2／无障碍走查，未做。
- **受限文件**：只计指向应用数据区／凭证库的链接；代码库尚无按文件名的秘密规则（如 `.env`），未自行定义，留给定义该规则的票（08／61）。
- **忽略规则范围**：只读 Workspace 内的忽略文件，不读 Git 全局 excludesFile 与 Workspace 之上的 `.gitignore`；多 Workspace／「整个项目」范围属 P2。
- **改名中的未保存标签**：模型按新路径重建，撤销历史不保留；缓冲内容、依据版本与草稿保留。
- **废纸篓**：成功路径只有实机；合成目录 `Source` 留在当前用户废纸篓中（可清倒），终端无法列出 `~/.Trash` 核对。「在访达中显示」「复制路径」未实机点按。
- 原生观察为 ad-hoc debug 构建，不代表 Tier A（票 74）。无待授权事项。

## Closeout record（2026-11-03，本地关闭）

- 整合：合并 `7e616a46`（无文本冲突，迁移最终第 16 条），集成分支快进至 `25be35f7`；合并提交 pre-commit `pnpm check` 一次 PASS（`deliveries/52-file-tree-and-search/checks/merge-1/pre-commit.txt`）。
- 协调者核对：五项验收均有宿主／平台／前端测试、手工变异与实机观察（18 张截图），证据路径存在；CRAP 测量已纳入组件（本票最高 9.6）。
- 交接而非缺口：票 22 已定的「命中当前 Run 正在写入的文件时提示『durio 正在修改此文件』」需要逐文件写入事实，当前写入归属以整个 Workspace 为范围，逐文件事实随[票 61](61-pi-coding-tools.md)的受管 write／edit 出现，已在 61 登记。添加到上下文与编辑器选区对外接口交[票 60](60-turn-context-snapshots.md)。
- 保留：右键菜单（以工具栏代替）、「搜索此文件夹」、拖放、多选、方向键导航未做；受限文件仅计指向应用数据区／凭证库的链接；忽略规则不读 Git 全局排除与上级 `.gitignore`；改名中的未保存标签撤销历史丢失；实机删除把合成目录 `Source` 移入用户真实废纸篓（已告知用户可清倒）；一次 dryer 0.82 误报、两处事后改正的测试期望与无效运行原样保留。原生观察为 ad-hoc debug 构建，不代表 Tier A。
- 本次关闭不改父票 47，不代表 P1 阶段或 18 行验收通过；未推送、未写 GitHub。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：票 50 交接（协调者登记）：当前打开入口只有路径输入框，文件树与快速打开由本票接入；标签不跨项目切换或重启保存。
- 2026-11-03：前置 51 已关闭，认领实施；本票分支 `codex/p1-52-file-tree-and-search`。未推送、未写 GitHub。
- 2026-11-03：实施提交 `ce7e289b`、`c5ba33d2`、`eb41a77c`（最终代码，hook `pnpm check` 通过）；记录见 Delivery record。State 保持 open，待协调者整合核对；未推送、未写 GitHub。
- 2026-11-03：合入集成分支 `codex/p1-remaining`（`357b892e`，含 Gateway 日志 flush 修复、面板 CRAP 修复、票 53／55 原生补证），合并提交 `7e616a46`，无文本冲突。集成分支自本票基线 `f5f9bd17` 起未新增迁移，本票 `file_operation` 迁移保持 `MIGRATIONS` 第 16 条（升级后 `user_version` 为 16）；`store::batches::tests` 升级用例多撤 `file_operation` 一张表的写法不变。`gateway.rs` 自动合并：集成分支的 `write_log` flush 与其测试，和本票测试替身 `ProbeDenied` 的 `rename_exclusive`／`move_to_trash` 并存；`workspaceView.ts`（`noticeView`）与两个面板只来自集成分支，本票 `App.tsx` 改动与之独立。`Cargo.lock` 相对集成分支只多出 `bstr`、`crossbeam-deque`、`crossbeam-epoch`、`globset`、`ignore`；`pnpm protocol:check` 通过。合并 pre-commit `pnpm check` 一次 PASS（cargo desktop 359 通过／9 忽略，desktop 206、gateway 24、fixtures 36），见 [checks/merge-1](../deliveries/52-file-tree-and-search/checks/merge-1/pre-commit.txt)。
- 2026-11-03：协调者整合核对通过，本地 closed／completed，清除认领；见 Closeout record。

- 2026-11-06：协调者重开。修正口径批次 `mutator-sweep-1/checks/b3-52/mutator-project_files.txt` 已完成。例：`project_files.rs` 中 `files.len() > limit` 判定是否截断；恰好取满且没有更多文件时，替换为 `>=` 会误报截断，旧用例没有捕获。将原始 sweep 基线 `ff82a86a` 与集成 `1d17fb81` 比较，该文件、搜索实现及测试没有变化。8 处文件树／快速打开及 2 处搜索存活需按当前入口区分有效与等价，保存定向回执。原 Closeout 和原始运行均保留。

- 2026-11-06：Codex implementer 在独立树 `codex/p1-fix-52-sweep`（基线 `5caf33be`）完成覆盖修复，本地提交 `b83a2652275723081ef4b18bb60c4dfa7d994928`。先在当前旧 20 用例上手工复现原 10 项全部 SURVIVED，再补正常 `ProjectFiles` 入口断言；最终 23 用例通过（另 1 个隔离 HOME 子用例由父测试显式运行并确认命中）。8 个有效存活均由预期断言杀死；额外手工抽样原 KILLED 的 visible OR→AND 也 KILLED。详见[逐位点报告](../deliveries/52-file-tree-and-search/sweep-fix-2026-11-06/README.md)、`checks/final/*-report.json` 与 `checks/final-summary.json`。
- 2026-11-06：两项如实保留：`unnamed += 1 → 0` 在本机 APFS 上不能通过真实创建非法 UTF-8 名称构造（errno 92，合法 U+FFFD 对照成功），HFS 未实测；`elapsed >= limit → >` 仅一次时钟采样恰等于预算时不同，正常入口无法稳定控制，不声称数学等价。不为指标增加私有时钟／调用接缝，不改产品源码。原五项验收的文件操作／导航与原生证据按既有交付复用；本轮补强第 3 项忽略／截断／搜索说明及第 5 项相关回归覆盖。边界由协调者核对后再决定整合与关闭，本 implementer 不关闭本票。
- 2026-11-06：定向 mutator 使用共享 `target/mutator-target`、timeout factor 60、单 worker，11 个位点为 9 KILLED／2 SURVIVED／0 UNCOVERED，与手工一致。被改测试函数 CRAP 最坏值最高 6.0；Dryer 阈值 0.8 无候选。中间三份 INVALID 比较原样保留，最终轮全为有效比较。最终代码提交 hook `pnpm check` 首次通过（desktop TS 320、Gateway 48、脚本夹具 106，Rust desktop 688 通过／16 忽略，工作区其余 Rust 测试通过），原始输出为 `sweep-fix-2026-11-06/checks/pre-commit-code-1.txt`。本树可归属 PPID 1 夹具清单为空（`checks/cleanup-1.json`），没有发送清理信号。没有迁移、协议或共享接口变更；可能并行冲突仅 `project_files/tests.rs` 与本票记录。未打开原生应用、未读现实凭证、未调用模型、未签名、未调整 TCC、未推送或整合；父票和总览不变。

## Closeout record（2026-11-06，重开后再次本地关闭）

修复提交 `b83a2652`、交付 `151e0925` 经合并 `9eaa8e8b` 整合到 `a3058453`。前置 51 已再次关闭。原产品实现不变；变更仅补充正常入口的测试及证据。[修复报告](../deliveries/52-file-tree-and-search/sweep-fix-2026-11-06/README.md)。

- 10 个原存活中的 8 个可观察差异已被断言捕获；另抽样一个历史 KILLED，也取得真实失败诊断。合并后的 ProjectFiles 定向检查 23 项通过，完整 hook 通过，其中 desktop Rust 701 项通过、16 项默认忽略。原生文件操作和导航证据沿用原交付。[合并核对](../deliveries/52-file-tree-and-search/checks/merge-reopen-20261106-1/RESULT.md)。
- 两个原位点仍为 SURVIVED。非法 UTF-8 名称在本机 APFS 的两次创建均被拒绝（errno 92），合法替代字符对照可列出；其他文件系统未测。时间限额有零预算和提前停止的正常路径证据，采样时刻恰好等于预算的单次边界未能稳定观察。两项均不宣称跨平台等价或已杀死。
- 五项验收所要求的忽略、不可读项说明、截断和可解释限额已有适用的宿主／界面证据。上述平台与采样限制交最终评审，其他环境的新证据可触发重开。
