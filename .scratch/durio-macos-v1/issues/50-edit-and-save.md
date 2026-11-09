# 50：打开、编辑并保存文件

ID: 50
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-09 76 最终重跑原生步骤 1–8 全部通过后再次本地关闭）
Assignee: none
Blocked by: 49
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（追加 2026-11-09 最终候选原生复核结果，保留原关闭；追加 2026-11-09 WebKit 文本检查改写路径输入后的重开，以及 76 最终重跑原生核验后的再次关闭；未同步远端）
Implementation commits: 88aeb5e8（修正口径存活补测，最终代码；hook `pnpm check` PASS）；4c60415c（宿主：协议、打开分类、版本核对保存、平台接缝）、12f9979b（界面：Monaco 编辑器面板）、ae0ea6c4（变异引出的边界测试；最终代码）；记录 fd4d9239；合并 1a3e8de7、合并树检查记录 1e5a75e0（集成分支快进至此）
Updated: 2026-11-09（76 最终重跑在签名 A 上原生步骤 1–8 全部通过，重开条件满足，再次本地关闭）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 接通 Monaco、标签页、文件类型和版本核对，保存失败不丢缓冲。

**Blocked by:** [49：打开目录进入工作台](49-open-workspace.md)。

## Acceptance criteria

- [ ] 从当前 Workspace 打开支持的文本文件，Monaco 显示真实内容、文件类型与标签状态；修改缓冲后明确显示未保存，保存成功后显示对应磁盘版本。
- [ ] 保存前核对当前目标与所依据的文件版本，版本不符或写入失败时保留缓冲并给出可操作的错误，不把失败当成已保存。
- [ ] 二进制、不支持编码／大小及外部或禁区文件按既定工作台规则显示可读、只读或拒绝状态，不静默破坏原内容。
- [ ] 编辑器本地诊断标明来源，与后续验证命令的问题结果分开；基本键盘／焦点行为符合既定交互，不引入 LSP 或专业 IDE 功能。
- [ ] 通过宿主文件入口与编辑器行为验证正常保存、版本冲突、权限失败和不支持文件；真实 WebView 中确认 Monaco 可编辑。

## Scope and verification

本票完成单文件打开到保存的可用路径；外部监听、缓冲冲突处置与异常恢复由 51 补齐。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 22](22-project-workbench.md)、[票 9](09-file-git-recovery.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Delivery record（2026-11-03，本地提交、未推送；待整合核对）

实施者：Claude Code 本地 implementer 子 agent（`ub-mode`），worktree `/Users/nineofour/.codex/worktrees/durio-p1-t50/Durio-desktop`，分支 `codex/p1-50-edit-and-save`，基线 `8b875156`。只用隔离 HOME、合成项目目录与临时数据区；未读真实应用数据区与凭证，未调用模型；未推送、合并或写 GitHub。交付材料：[deliveries/50-edit-and-save](../deliveries/50-edit-and-save/README.md)。父票 47 原字节不变（SHA-256 `30f281b1…f564`）。本记录不宣告 P1 任何阶段行通过。

**提交：** `4c60415c`（宿主：协议类型、按当前 Workspace 打开与分类、版本核对的原地保存、平台 `open_externally`、`workspace::access_problem` 合并 IO 失败归类）、`12f9979b`（界面：Monaco 0.57.0 随包、标签／状态栏／问题区／二进制信息卡／图片预览／关闭三选；判断全部在已测试的 `editorView.ts`）、`ae0ea6c4`（mutator 引出的行数与行尾边界测试，最终代码）。三个提交的 pre-commit hook 均运行 `pnpm check` 并通过（`checks/hook-commit-a-4c60415c-pass.txt`、`checks/hook-commit-b-12f9979b-pass.txt`、`checks/hook-commit-c-ae0ea6c4-pass.txt`；输入为各自的暂存树，工作区另有未暂存的票据文档）。之前的失败运行原样保留：A 的 hook 无 `cargo`、负载 40–80 下两次无关的网关日志／监督器计时失败；C 的第一次因票据文档未格式化。

### 实现

| 部分                                            | 内容                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| ----------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 协议（`crates/protocol` → `pnpm protocol:gen`） | 新增 `OpenFile`、`OpenedFile`、`FileVersion`（SHA-256＋字节数）、`FileContent`（text／image／binary）、`TextEncoding`、`LineEnding`、`ReadOnly`、`LargeLimit`、`FileRefusal`、`FileProblem`、`SaveFile`、`SaveOutcome`（saved／conflict／refused／readOnly／writeFailed）、`SaveConflict`；`impl From<FileProblem> for DirectoryProblem`。未改既有类型                                                                                                                                                                                                                                                         |
| 宿主 `editor.rs`                                | 相对路径按当前 Workspace 根拼接（目录不可用时拒绝）；解析链接后**先按路径判禁区**（应用数据区、凭证库）再读取；>100 MiB 按大小拒绝不读；图片（PNG／JPEG／GIF／WebP，≤20 MiB）预览；带 BOM 的 UTF-8／UTF-16 与无 BOM UTF-8 可编辑；含 NUL 为二进制（可「仍以文本打开（只读）」）；不能可靠解码、>20 MiB／>300,000 行／单行 >20,000 字符、Workspace 外（含链接指向外部）只读。保存：重新解析路径，指向别的文件／已删除／磁盘内容不是依据版本 → 冲突不写；按此刻磁盘字节重新判定可编辑性并沿用原编码与 BOM；按请求行尾统一换行后原地写入（`O_TRUNC`，保留文件对象、权限与链接）；写入失败重新读磁盘并交回此刻版本 |
| 平台接缝                                        | `Platform::open_externally`（`/usr/bin/open [-R]`），供信息卡「用默认应用打开／在访达中显示」；控制数据中的文件不交给系统                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| Tauri 命令                                      | `open_file`、`save_file`、`show_file`（阻塞线程池中执行）；页面能力仍只有 `core:default`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| 界面                                            | 路径输入（相对或绝对）→ 标签（同一真实文件一个标签，上限 50）→ Monaco（`tauri://` 下同源 module worker，CSP 未放宽）；⌘S 与保存按钮；行尾切换为可撤销编辑；状态栏写语言与能力级别（「编辑器本地补全与诊断」／「仅高亮」／「只读纯文本…」）、编码、行尾（混用时注明保存会统一）、磁盘版本与已保存／未保存；问题区标题「问题 · 编辑器本地诊断」并注明不含项目类型检查、验证命令结果不在此列，TS 忽略模块解析类错误码；冲突提供「用我的内容覆盖磁盘版本」（以冲突时看到的版本为依据）与「放弃我的修改，读取磁盘版本」；关闭未保存标签三选，Esc 取消、焦点回到触发处                                               |
| 核心库迁移                                      | 无（0 条）。标签与缓冲只在内存中，跨重启恢复属票 51                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |

### 验收逐项

| 验收条目                                                                                                    | 结论                   | 证据                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| ----------------------------------------------------------------------------------------------------------- | ---------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 打开支持的文本文件，Monaco 显示真实内容、文件类型与标签状态；修改后显示未保存，保存成功后显示对应磁盘版本 | 已证明                 | 宿主 `a_text_file_in_the_workspace_opens_editable_with_its_content_and_disk_version`、`saving_writes_the_buffer_and_reports_the_disk_version_it_wrote`；前端 `an opened file becomes the active tab…`、`an edit makes the tab unsaved…`、`a save sends the buffer…`、`the status bar names…`；实机 50-02／03／04（`shasum` 与界面显示的磁盘版本一致）、50-19                                                                                                                                                                                                                                                                                          |
| 2 保存前核对目标与依据版本；版本不符或写入失败时保留缓冲并给出可操作错误，不当成已保存                      | 已证明                 | 宿主 `a_save_based_on_a_version_the_disk_no_longer_holds_…`、`a_file_deleted_on_disk_is_a_conflict_and_is_not_recreated`、`a_link_that_now_points_at_another_file_is_a_conflict…`、`a_file_without_write_permission_fails_to_save…`、`a_file_that_cannot_be_read_back_for_the_version_check…`、`a_write_cut_short_is_reported_with_what_the_disk_holds_afterwards`（子进程以 RLIMIT_FSIZE 截断写入）、`a_path_that_became_a_folder_is_not_saved_over`、`files_of_a_workspace_whose_folder_became_unavailable_…`；前端 `a conflict keeps the buffer unsaved…`、`write failures, refusals and host errors are never shown as saved`；实机 50-05／06／07 |
| 3 二进制、不支持编码／大小、外部或禁区文件按规则显示可读、只读或拒绝，不静默破坏原内容                      | 已证明                 | 宿主 `crlf_and_a_utf8_bom_are_kept…`、`utf16_files_with_a_bom…`、`mixed_line_endings_are_reported…`、`a_file_that_cannot_be_decoded_reliably…`、`a_binary_file_gets_an_information_card…`、`an_image_is_previewed_from_its_bytes`、`a_file_over_an_editing_limit…`、`a_file_over_the_opening_limit_is_refused_without_being_read`、`a_file_outside_the_workspace…`、`a_link_in_the_workspace_to_a_file_outside_it…`、`files_in_control_data_are_refused_without_being_read_even_through_a_link`、`a_save_aimed_at_control_data_is_refused…`；实机 50-08～15、50-18                                                                                    |
| 4 编辑器本地诊断标明来源、与验证命令结果分开；基本键盘／焦点行为；不引入 LSP 或专业 IDE 功能                | 已证明（焦点环见缺口） | 前端 `problems are labelled as local editor diagnostics…`、`the language comes from the file name, and only local language features are claimed`、`closing an unsaved tab asks first…`；实机 50-03（TS2322 标「编辑器本地」，`./not-here` 未报模块解析错误）、⌘S（50-04、50-19）、Esc 取消（50-16）、对话中 Return 即保存并关闭（50-21）。未引入 LSP                                                                                                                                                                                                                                                                                                  |
| 5 经宿主入口与编辑器行为验证正常保存、版本冲突、权限失败与不支持文件；真实 WebView 中确认 Monaco 可编辑     | 已证明                 | 上列测试均经 `Editor` 宿主入口；实机两轮均为 `custom-protocol` debug 宿主在真实 WKWebView 中由 cmux-cua 键入并保存（README「实机观察」，截图 50-01～21）                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |

### RED→GREEN

- 宿主：`checks/red-editor`（桩：open 一律 NoWorkspace、save 一律 Refused）23 项断言失败 → `checks/green-editor` 24 项通过。`without_a_current_workspace_nothing_is_opened_or_saved` 在桩上即通过（反例，不计 RED）。
- 前端控制器：`checks/red-ts` 15 项（桩只渲染空状态，替身先断言宿主被调用，故多数在「宿主被调用」断言处失败）→ 实现后通过。实现后发现状态栏用例的测试夹具把 CRLF 文件按 LF 报告载入，属测试自身错误，改夹具后通过，未另存 RED。
- 组件去分支（crapper 引出）：`checks/red-ts-humble` 5 项（`tabsView`／`headerView`／`nonTextView`／`modelPlan`／`activeView` 为桩）→ 通过；同批的 `every refusal, file problem and read-only reason has its own message` 在桩上即通过（覆盖用例，不计 RED）。
- 补测（没有 RED，靠变异证明有效）：`a reload that cannot read the file…`、`the status bar says when a save is in flight…`、mutator 引出的 8 项（单位边界、权限提示、点文件、载入前行尾、opening 复位、保存返回值、关闭相邻标签、无冲突不覆盖）；平台 `a_path_the_system_cannot_open_or_reveal_is_reported_as_a_failure`。
- 最终 GREEN：`checks/green-editor`（宿主首个实现；`save_in` 拆分与边界补测后在 `ae0ea6c4` 的 hook 中通过）、`checks/green-ts` 31 项（`12f9979b` 内容）；`pnpm check` 见两次 hook。

### ub-mode 工具

- crapper：首轮 TS 组件（`MonacoView` 1190、`FileHeader` 306、`EditorPanel` 156、`followEditor` 35.5 等）超标（`checks/crapper-ts-first-report-transcribed.txt`：原始输出在重跑前被误删，为会话内打印的转录）→ 判断移入纯函数、`followEditor` 拆为单一职责函数、Monaco 胶水移入 `monacoBinding.ts`；最终 TS 本票函数最高 `languageFor` 9.1（`checks/crapper-ts-wip-humble.txt`）。Rust：`save_in` CC 12 → 拆为 `verified`／`editable_encoding`／`write`；本票函数最高 `classify` 9.0（`checks/crapper-rust-wip.txt`）。仍超标的 `GatewayPanel`（12）、`on_run_event`／`setup`（20）、`forward_status`（12）、`workspace::check`（10.1，筛选覆盖口径）均未被本票改动，未处理。Rust 覆盖率首次以全量 `cargo llvm-cov` 收集时无关的 `gateway::tests::both_output_streams_reach_the_log_as_complete_records` 在负载下失败、宿主覆盖为 0（无效运行，`checks/crapper-rust-invalid-full-coverage-run.txt`），改为只跑 `editor:: workspace:: host::` 收集。
- dryer（0.8）：`editor::problem` 与 `workspace::failure` 1.00 相同 → 合并为 `workspace::access_problem`＋`From<FileProblem> for DirectoryProblem`；复跑无候选（`checks/dryer-wip.txt`、`checks/dryer-after-dedup.txt`）。
- mutator：TS `editorView.ts` 首轮 115/145 KILLED → 补测后 135/145（`checks/mutator-ts-pre-b-1..3.txt`）；剩余 10 个为等价变异：9 处 `?? → ||`（左值只可能是非空字符串、对象或 undefined）与 1 处不可达的 `?.`（`encoding` 为空时宿主保证 `readOnly` 非空）。Rust `editor.rs`（`12f9979b` 的 git archive 隔离副本，`--no-coverage --timeout-factor 3`，测试 `cargo test -p durio-desktop editor::`）：30/33 KILLED，存活的 300,000 行边界、行尾平局与混用判断引出 `ae0ea6c4`，复跑 33/33（`checks/mutator-rust-editor-12f9979b.txt`、`-2.txt`）。手工变异 3/3 由预期用例 `compare` KILLED（`checks/manual-mutants/`）：先读取后判禁区、去掉依据版本核对、写入失败后不重读磁盘。`workspace::access_problem` 与平台 `open_externally` 未跑 mutator：前者由 49 的 `workspace::tests` 与本票测试覆盖四种归类，后者成功路径会启动外部应用，只有失败路径测试。

### 实机观察

两轮，均为 `custom-protocol` debug 宿主（页面经 `tauri://` 加载、worker 同源），隔离 HOME，当前 Workspace 经产品打开流程预置（不经系统面板）。第一轮（50-01～17）在组件去分支前的代码上；第二轮（50-18～21）在与 `12f9979b` 相同的前端上复核行尾切换、保存按钮、标签切换后 ⌘S、二进制卡与编辑器隐藏、关闭对话中键盘保存。磁盘字节以 `shasum`／`od -c` 核对。可复用脚本：[`scripts/desktop-check.sh`](../deliveries/50-edit-and-save/scripts/desktop-check.sh)（`seed`／`build`／`launch`；`seed` 已在新目录冒烟），供 51／52／53／60 的原生验证复用。

### 未覆盖与缺口

- **焦点环**：关闭对话以程序方式聚焦「保存」时 WebKit 不画焦点环（Return 确实作用于该按钮，50-21）；全键盘与 VoiceOver 走查未做，属票 22 P1 无障碍流程的后续工作。
- **退出与崩溃**：⌘Q／关窗不检查未保存缓冲，缓冲草稿与重启恢复不在本票（票 51 与生命周期退出协调）；外部修改监听、脏缓冲三选、另存为、外部删除后的重建同属票 51。
- **用户保存与 Agent 写入**：本票保存不建 Change Batch、不与 Run 写入归属协调，也不标「含你的修改」（票 53 及后续审阅票）；核对与写入之间没有 OS 文件锁，此间的外部写入由票 51 的监听发现。
- **混用行尾**：Monaco 会统一行尾，状态栏注明「保存时统一」，未做只读处理。
- **打开入口**：P1 文件树与快速打开属票 52，本票只有路径输入框；标签不跨项目切换或重启保存。
- 「用默认应用打开」未实机点按（会启动外部应用），失败路径由平台测试覆盖；「在访达中显示」已实机确认（50-13）。
- 未运行：Tier A 稳定签名构建（票 74）。无待授权事项。

## Closeout record（2026-11-03，本地关闭）

- 整合：合并提交 `1a3e8de7`（冲突仅 `host.rs`、`main.rs` 文本，三票行为与测试保留），集成分支 `codex/p1-remaining` 快进至 `1e5a75e0`；合并提交的 pre-commit `pnpm check` PASS，见 `deliveries/50-edit-and-save/checks/merge-1/pre-commit.txt`。
- 协调者核对：五项验收均有宿主／前端测试与实机观察（21 张截图，真实 WebView 中 Monaco 可编辑），证据路径逐一存在；无本票未决必需条件。
- 交接而非缺口：外部修改／删除、脏缓冲门控、⌘Q 未保存检查与缓冲恢复 → [票 51](51-buffer-and-external-changes.md)；文件树与快速打开 → [票 52](52-file-tree-and-search.md)；用户保存与 Agent 写入的混合来源标示 → [票 62](62-version-bound-review.md)；退出协调 → 票 73。已在 51、52、62 登记。
- 保留：「用默认应用打开」未实机点按、焦点环与无障碍走查（父规格 Out of Scope 不设无障碍门槛）、首份 TS crapper 原始输出误删后以转录替代、hook 中无关计时用例偶发失败等事实原样保留。原生观察为 ad-hoc debug 构建，不代表 Tier A。
- 可复用：`deliveries/50-edit-and-save/scripts/desktop-check.sh`（`seed`／`build`／`launch`）经产品打开流程在隔离数据区预置当前 Workspace，原生验证无需系统面板。
- 本次关闭不改父票 47，不代表 P1 阶段或 18 行验收通过；未推送、未写 GitHub。

## Reopen repair record（2026-11-06；本地提交，待协调者整合）

修复分支 `codex/p1-fix-50-sweep`，起点 `5e585528231a3370c1f1d8e11fb2e3d473f4ff8e`。代码提交 `88aeb5e840939cda643dd722d65546d55ba63807` 只调整 `editor/tests.rs`：新增 5 个用例并扩展既有 NUL 分类用例；产品实现不变。本次是覆盖缺口修复，未变异实现直接通过新增断言，没有新增行为，也没有以事后变异追造 RED。详细报告和操作日志见 [RESULT.md](../deliveries/50-edit-and-save/checks/sweep-fix-1/RESULT.md) 与 [LOG.md](../deliveries/50-edit-and-save/checks/sweep-fix-1/LOG.md)。

### 七个原 SURVIVED 的结论

| 原 editor.rs 位置与变异 | 新增正常入口观察                                     | 有效比较报告（均为 KILLED）                            |
| ----------------------- | ---------------------------------------------------- | ------------------------------------------------------ |
| 354 `> → >=`            | 100 MiB 文件恰等于打开阈值仍打开                     | `checks/sweep-fix-1/mutant-opening-limit.report.json`  |
| 365 `false → true`      | GIF 文件头即使能解码为 UTF-8，文本保存也不得覆盖图片 | `checks/sweep-fix-1/mutant-save-image.report.json`     |
| 488 `&& → \|\|`         | 强制文本请求和超过 20 MiB 的图片不进入预览           | `checks/sweep-fix-1/mutant-preview-filter.report.json` |
| 526 `>= → >`            | 完整 12 字节 WebP 头按图片分类                       | `checks/sweep-fix-1/mutant-webp-length.report.json`    |
| 526 `== → !=`           | WebP 与其他 RIFF／缺失尾标记区分                     | `checks/sweep-fix-1/mutant-webp-marker.report.json`    |
| 550 `0 → 1`             | NUL 样例不同时带 0x01；独立 0x01 文本仍可编辑        | `checks/sweep-fix-1/mutant-nul-byte.report.json`       |
| 575 `> → >=`            | 20 MiB 文本恰等于编辑阈值仍可编辑且实际保存          | `checks/sweep-fix-1/mutant-editing-limit.report.json`  |

报告路径均相对本票 `deliveries/50-edit-and-save/`。七份比较都来自同一未变异通过基线（61 个预期测试），只改变声明的 `editor.rs`，命中对应失败断言；没有超时、编译失败、零命中或运行中改源码的无效结果。源码恢复 SHA-256 为 `687775d9553eccf2e20007ec99c36ad8d4b09c10464eac575c747f7032161455`，与基线原字节一致。图片夹具只证明宿主按文件头分类和保存保护，不证明图片体可解码或真实 WebView 渲染。所有字节文件均在 Editor 输入域内，因此本轮七处无等价／不可测排除。

### 验收项与复用

| 验收项                     | 本轮结论与证据                                                                                                                         |
| -------------------------- | -------------------------------------------------------------------------------------------------------------------------------------- |
| 1 打开文本、修改与保存状态 | 沿用原宿主／前端／原生证据；新增 `a_file_at_the_editing_byte_limit_remains_editable_and_can_be_saved` 证明恰等于字节阈值的打开与保存。 |
| 2 版本核对及失败保留缓冲   | 原有冲突、权限与短写证据继续适用；新增 `an_image_header_cannot_be_overwritten_by_a_text_save` 证明宿主入口拒绝覆盖图片，磁盘字节不变。 |
| 3 文件分类、只读或拒绝     | 本轮七处均有正常 Editor 入口与有效变异比较，基线 61 项 PASS；原 Workspace 外与禁区证据复用。                                           |
| 4 本地诊断、键盘与焦点     | 未改前端，复用原 Delivery record；保留原有焦点环／无障碍观察边界。                                                                     |
| 5 宿主入口与真实 WebView   | 新增断言经正常 Editor::open/save；真实 Monaco 可编辑仍复用原 `50-01～21` 观察，本轮按限制不重开原生 app。                              |

### 检查、指标与边界

- 最终代码提交 `88aeb5e8` 的 pre-commit 一次运行完整 `pnpm check` PASS，原始输出为 `checks/sweep-fix-1/pre-commit-code.txt`。前端 320、Gateway 48、工具夹具 106 全通过，宿主 690 passed／15 默认 ignored，其他 workspace 检查通过。恢复后的受影响检查复用这次 hook，不另跑同范围。
- 冻结 `70c82114` 的原修正口径自动 sweep 与 3 个有效 KILLED 抽样继续保留；本轮用 `mutator --scan` 的真实位点解析，串行手工施加 7 个原存活变异，使用本票专用 clone `target/mutator-target` 和 `pnpm check:evidence run/compare`。没有采用自动工具的超时即 KILLED 标签，也不把旧 25 个工具标签全算作新手工证明。
- dryer 对测试文件按阈值 0.8 检查，无重复候选。crapper 检查本轮修改的 6 个测试函数，CC 最大 2；无新增 Rust llvm-cov 报告时保守按 0% 覆盖评分，CRAP 上界最大 6，均 < 10。原文件 4 个未修改 helper 在该保守口径为 12，未改动它们；没有产品函数变化，不继承其他票的指标例外。
- 首次格式检查的一处断行在基线前修正；没有失败的行为基线或无效变异运行。完整检查后一个本票 `platform/session` 的 `sleep 60` 夹具在逐 PID 身份复核前自然退出，未发送信号；`orphans-final.json` 确认本票及其工作副本无 PPID 1 进程。保留收尾原始记录。
- 新增迁移 0 条，协议／共享接口改动 0；与票 51 的潜在文本合并点为 `editor/tests.rs`。未开启真实 app，未访问真实模型、真实 Keychain、签名或 TCC，未写主线／GitHub／README／SYNC。原生与 Tier A 的原有边界保留，无本轮新增待授权事项。
- `State` 保持 open，`Assignee` 保留；由协调者整合核对后决定关闭。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：P1 剩余票 50–76 授权下认领实施；集成分支 `codex/p1-remaining`（基线 `d8b8edea`），本票分支 `codex/p1-50-edit-and-save`。未推送、未写 GitHub，父票 47 不改。
- 2026-11-03：实施提交 `4c60415c`、`12f9979b`、`ae0ea6c4`（最终代码，hook `pnpm check` 通过）；记录见 Delivery record。State 保持 open，待协调者整合核对；未推送、未写 GitHub。
- 2026-11-03：协调者整合核对通过，本地 closed／completed，清除认领；见 Closeout record。

- 2026-11-06：修正口径复核在固定候选 `1d17fb81` 上重现了缺口：WebP 的 `WEBP` 标记比较反转、无 BOM 二进制的 NUL 分类由 0 改成 1 后，原先通过的测试仍然通过。对照目录 `deliveries/p1-coordinator/mutator-sweep-1/checks/manual-50-51-resume1-valid/`（原始材料当前保存在独立 sweep worktree），报告 `editor-526-eq_to_ne-1.report.json` 和 `editor-550-0_to_1-1.report.json` 均为 SURVIVED，只有 `editor.rs` 改变。其余位点逐项复核。 原交付与 Closeout 保留。补测通过且整合核对后再关闭。

- 2026-11-06：认领复核修复，起始于已整合的 sweep 首批材料。7 个存活、3 个有效杀死抽样及原始对照已冻结在 `70c82114`；集成分支 `a0b5bd0e` 可回读[50／51 手工复核](../deliveries/p1-coordinator/mutator-sweep-1/summary/resume-1/50-51-manual.md)。

- 2026-11-06：修正口径补测交付：代码 `88aeb5e8`，7 个原 SURVIVED 全部有效 KILLED，61 项未变异基线 PASS，最终代码 hook `pnpm check` PASS。详见 Reopen repair record；不改本票关闭状态。
- 2026-11-09：最终候选原生复核（只追加，不改关闭状态）。在从 `78ce373d` 构建的隔离测试壳 N 中，normal-1 用 Monaco 键入并保存：保存先因依据版本过时被拒（「没有保存：磁盘上的文件已改变…」），选「用我的内容覆盖磁盘版本」后显示「已保存 · 磁盘版本 10edabf2 · 77 B」，磁盘内容等于缓冲。验收 5「真实 WebView 中 Monaco 可编辑」原先过时的原生身份由此在最终候选上重新取得，PASS，不重开。[原生观察记录](../deliveries/p1-native-final-run-2026-11-09/OBSERVED.md)
- 2026-11-09：协调者重开（此前全部 Closeout record、接受记录与证据保留不改）。缺陷：编辑器的「另存为路径」「文件路径」输入框（`EditorPanel.tsx`）是普通 `<input>`，没有关闭 WebKit 文本检查。WKWebView 会按 macOS「智能引号和破折号」设置，在用户逐键键入时把 `--` 替换成破折号、把直引号替换成弯引号，路径会被改写，保存或打开的不是用户键入的文件名。这与 76 Tier A 运行中命中[64](64-interactive-terminal.md)终端命令输入框的是同一根因。修复：`7c6fdd20`（分支 `codex/p1-repair64-smart-dash`，`1664d014` 已以 `--no-ff` 并入 INT，合并 `0ecbe7ad`），所有字面量输入改为展开共享的 `LITERAL`（`apps/desktop/src/literalInput.ts`：`autoCapitalize="off" autoCorrect="off" spellCheck={false}`），并新增扫描测试 `literalInput.test.ts`：`apps/desktop/src/*.tsx` 中每个非复选框的 `<input>`／`<textarea>` 都必须展开 `LITERAL` 或写明 `spellCheck={false}`，否则须列入自然语言白名单。RED `03-red`、GREEN `04-green`，手工变异 17/17 KILLED，提交 hook desktop 423、gateway 48、脚本 142、Rust 1122/0/26 通过（[交付说明](../deliveries/repair64-smart-dash-2026-11-09/README.md)、[整合记录](../integrations/repair64-smart-dash-2026-11-09/README.md)）。WebKit 的替换本身无法在单测中复现。继续条件：最终候选重新冻结、重签后完整重跑 76 时，完成交付说明中的原生核验步骤 7、8 并通过，再核对关闭。认领已清除。未推送、未写 GitHub。

## Closeout record（2026-11-06，重开后再次本地关闭）

原关闭、重开以及首次 SURVIVED 证据均保留。补测提交 `88aeb5e8`、票分支交付 `8ab803c0` 经合并 `67c1a074` 进入集成，核对记录 `574a185d`。唯一的代码变化是 `editor/tests.rs`。产品实现、迁移和控制协议没有变化。

- 正常宿主入口已覆盖打开与可编辑字节数上限、图片显式文本打开与保存保护、WebP 头分类、NUL 与 0x01 的区分。61 个基线用例通过，7 个原存活均由对应断言杀死。[逐项结果](../deliveries/50-edit-and-save/checks/sweep-fix-1/RESULT.md)。
- Merger 回读 7 份 compare 和 145 个输入的哈希；最终代码 hook 的完整 `pnpm check` 通过。原生编辑和保存验收沿用同一产品实现的既有证据；图片头夹具证明分类，不扩展为图像解码验收。[合并核对](../deliveries/50-edit-and-save/checks/merge-sweep-fix-1/merge-result.json)。

## Test helper repair（2026-11-06，child 报告行边界）

分支 `codex/p1-fix-50-child-report`，基线 `5f48b50fc7c59b00c722a27407930c65f76bc388`。本轮只在既有 `save_cut_short_child_process` 的报告格式串开头加入换行，保证单线程 libtest 的同行前缀不会遮住 `OUTCOME` 行首；父解析、RLIMIT_FSIZE、保存行为与产品代码不变。原父入口在 `RUST_TEST_THREADS=1` 下有效 RED，修复后在 1／4 下各 PASS；原始输出、回执、输入哈希与工具记录见 [RESULT.md](../deliveries/50-edit-and-save/checks/child-report-2026-11-06/RESULT.md)。

完整正常 hook 已在 `RUST_TEST_THREADS=4 CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2` 下一次 PASS；代码提交 `0e3fa0a544874462732bd20f300fc4a930704dfb` 的 tree 与放行暂存树 `ea37050b471b14606a216732247b144a6f725827` 完全一致。前端 324、Gateway 48、工具夹具 106、宿主 769 passed／18 默认 ignored，其余 workspace 通过。本轮存在流程偏差：误将 `git commit` 套入 `check:evidence`，未按 testing 约定与协调者要求只封装实际检查。原回执保留 `SOURCE_CHANGED`：其命令为 `git commit`，`evidence.mjs:236` 的 Git 身份比较检测到预期 HEAD 移动；全部输入前后哈希实际相同，正常 hook 与提交 exit 0。准确绑定见交付目录的 `normal-hook-binding.json`，不重跑已通过 gate。未新增产品行为、协议或迁移，不把本轮辅助修复计为产品变异 KILLED；当前产品验收状态不变，由协调者判断。

提交准备补充：已无重叠地快进到集成 `8c9e81a00f19a1c167088d0aaafa78875e9c81a0`，原暂存内容与 RED／GREEN 原始字节均保持；一行修复未改变。快进前后哈希见交付目录的 `pre-fast-forward-snapshot.json`／`post-fast-forward.json`。未重复已通过的定向检查；继承测试变化已由完整正常 hook 核对。

## Closeout record（2026-11-09，76 最终重跑原生核验后再次本地关闭）

重开原因是 WebKit 文本检查改写字面量输入，继续条件是在最终候选上重新冻结、重签并完整重跑 76 时通过原生步骤。该条件已满足：最终候选 INT `9c8d8c95`（产品字节与 `7c6fdd20` 一致）经 R3 final 冻结，并以 Apple Development（Team `4WSZ5T33CY`）签名为 A（CDHash `5dfe72ac…`）；在 A 上完整重跑 76 时，repair64 交付说明的原生步骤 1–8 全部通过。系统「智能引号和破折号」为默认开启，步骤 4 的对照证明替换当时确实生效，所以其余步骤有判别力。[64 原生核验](../deliveries/76-final-2026-11-09/repair64/README.md) · [76 最终重跑](../deliveries/76-final-2026-11-09/README.md) · [R3 final](../deliveries/r3-final-2026-11-09/README.md)

- 本票相关：步骤 7 在编辑器「另存为…」键入 `it's--a.txt` 并另存，Workspace 文件名字节为 `697427732d2d612e747874`（直引号 27、两个 2d）；在「文件路径」键入同名后「打开文件」，标签 `it's--a.txt` 打开且无错误（`step7-saveas-typed.png`、`step7-ls-bytes.txt`、`step7-open-by-path.png`）。
- 当前字节上的 hook：R3 final 在 `9c8d8c95` 上用独立 `./target` 跑普通 hook `pnpm check`，exit 0（Rust 1122／0／26 ignored，desktop 423、gateway 48、scripts 142），见 [01-ordinary-hook](../deliveries/r3-final-2026-11-09/01-ordinary-hook/)。之后 INT 只快进了 `.scratch/` 证据（`82a69de1`、`9ebaf99f`），本次关票复用该结果，不重跑。
- 其余验收项沿用重开前最近一次 Closeout record 的逐项证据。重开后的产品改动只给字面量输入加上 `LITERAL` 属性和扫描测试，不涉及这些项。
- 显示观察（不阻塞，交用户决定）：产品的等宽字体把 ` --` 渲染得像粘连（空格看似消失），存储字节和输出字节都是原样，判断为字体连字问题，与智能替换无关。
- 本次关闭是 50–75 授权内的技术交付，不代表 P1 整体通过；47、76 不变。原关闭、重开、首次失败与证据保留。[整合记录](../integrations/76-final-2026-11-09/README.md)。未推送、未合主线、未写 GitHub。
