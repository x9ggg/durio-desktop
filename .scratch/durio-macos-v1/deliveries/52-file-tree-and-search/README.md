# 票 52 交付材料：文件树操作与项目搜索

票据：[issues/52-file-tree-and-search.md](../../issues/52-file-tree-and-search.md)。分支 `codex/p1-52-file-tree-and-search`，基线 `f5f9bd17`。未推送、未写 GitHub；只用隔离 HOME、合成项目目录与临时数据区；未调用模型，未读写 Keychain，未调整 TCC／证书／签名。

## 目录

| 路径 | 内容 |
| --- | --- |
| `plans/` | `pnpm check:evidence` 计划 |
| `checks/red-*`、`checks/green-*` | RED／GREEN 原始记录 |
| `checks/crapper-*`、`checks/dryer-*`、`checks/mutator-*` | 质量工具原始输出（含无效运行） |
| `checks/manual-mutants/` | 6 个手工变异（Rust 3、TS 3）、基线、diff 与 compare 报告 |
| `checks/hook-*` | pre-commit hook 原始输出 |
| `screenshots/` | 实机截图 52-01～16，哈希见 `SHA256SUMS` |
| `desktop/` | 两轮实机的应用日志、磁盘状态与核心库记录 |
| `scripts/desktop-check.sh` | 票 50 脚本原样复制（`seed`／`build`／`launch`） |

## RED→GREEN

- 平台：`checks/red-platform`（桩：改名与移到废纸篓都返回成功）4 项失败 → `checks/green-platform` 4 项通过。
- 宿主：`checks/red-host`（桩：空列表、空清单、空搜索结果、一律拒绝）20 项全部失败 → `checks/green-host` 20 项通过。实现后发现 `case_whole_word_regex_and_globs_narrow_the_matches` 的期望把 3＋1＋1 处匹配算成 6，属测试自身错误，改为 5 后通过（RED 时该用例仍是断言失败，未另存）。
- 前端：`checks/red-ts` 36 项中 31 项失败（桩：空实现），5 项在桩上即通过，作反例不计 RED：`a rename elsewhere or of a sibling with a common prefix leaves tabs alone`、`without a workspace nothing is listed`、`cancel closes the dialog, and rename or delete without a selection does nothing`、`an empty search text does not ask the host`、`a disk change before any search, or switching workspaces, leaves no stale results behind` → `checks/green-ts` 通过。
- 文件树打开已打开的标签只重新核对、不移动光标：`checks/red-ts-tree-open`（旧行为：总是定位到 1:1）→ `checks/green-ts-tree-open`。
- 补测（无 RED，靠变异证明）：组件去分支后移入控制器与纯函数的逻辑（`confirm`／`key`／`activateRow`／`filesPanelView`／`workspaceTarget`／`isQuickOpenKey`／`revealTarget`）的覆盖用例，以及变异存活引出的打分、排序、初始状态、标签上限与移动后干净标签内容等用例（提交 `eb41a77c`）。其中 `fuzzyScore('oo','foo')` 的期望先误算为 10，改为 11。

## 质量工具

- crapper：TS 首轮 `DialogBody`／`TreeRow` 42、`QuickOpenDialog` 30、`reveal` 20、`FileTree`／`FilesPanel`／`useFollowWorkspace`／`useQuickOpenKey` 12（`crapper-ts-1.txt`）→ 判断移入 `fileTreeView.ts`／`searchView.ts`／`editorView.ts` 的已测函数，组件只渲染 → 本票函数最高 `carry` 9.6（`crapper-ts-2.txt`、`-3.txt`）；唯一 >10 的 `GatewayPanel` 12 非本票改动。Rust 前两次无效：同时给了 `--use-existing-coverage` 与 `--coverage-command`（覆盖率命令未运行）、报告目录不存在（`crapper-rust-1-invalid-*`、`-2-invalid-*`）；第三次 `list`／`plan` 各 10.0 → 拆出 `folder`、`rename` → 本票函数最高 `plan` 9.0（`crapper-rust-4.txt`）。`workspace::check`、`Editor::create` 9.6 非本票改动。
- dryer（0.8）：`editor::unreadable` 与本票同名函数、两份私有 `root()`、编辑器与文件树的 `update` 完全相同 → 复用 `editor::unreadable`、新增 `Workbench::root()`、导出泛型 `update`（`dryer-1..3.txt`）。剩余 `saveAsProblem`（editorView）与 `outcomeProblem`（searchView）0.82：两张不同结果类型的说明文字 switch，没有可共享的逻辑，按误报保留。
- mutator：TS（`c5ba33d2` 隔离副本，`--no-coverage --timeout-factor 3`）`fileTreeView.ts` 首轮 57 KILLED／10 存活 → 补测后只剩 4 个 `?? → ||` 等价变异；`searchView.ts` 46／38 → 补测并删去冗余的遍历顺序比较（`Array.prototype.sort` 稳定，它从未起作用）后 75 KILLED，剩 7 个等价变异（`?? → ||` 左值为数组、非零数或 undefined；`n > 0 → >=` 时 `indices[-1]` 为 undefined；`nameLength` 两侧同减的常数）；`editorView.ts` 只变异本票改动的行，38 KILLED → 补测后剩 5 个 `?? → ||` 等价变异。Rust（`--no-coverage --timeout-factor 3 --max-workers 4`，测试 `project_files::`）：`project_files.rs` 41/41、`project_files/search.rs` 29/29、平台 `rename_exclusive` 2/2。
- 手工变异（对象字面量中的处理函数与 Rust 运算符以外的失效方式，`compare` 全部 KILLED）：① 不核对列出时的对象 → `an_operation_on_an_object_that_changed…`；② 意图登记失败仍执行（`2b`；第一版 `2` 让 `act` 执行两次，编译失败，原样保留为无效）→ `an_operation_whose_intent_cannot_be_recorded…`；③ 不检查目录在 Workspace 内 → `names_and_paths_that_would_leave…`；④ 改名后不让标签跟随 → `renaming sends the listed object…`；⑤ 删除后不核对标签 → `deleting asks first…`；⑥ 对话确认从不删除 → `the dialog confirms by its kind…`。副本还原后逐字节核对一致。

## 实机观察（真实 Tauri WebView）

`custom-protocol` debug 宿主，隔离 HOME（`scratchpad/t52/gui/home`），合成项目 `scratchpad/t52/project`（含 `.gitignore`：`dist/`、`*.log`，以及 `node_modules/`），当前 Workspace 经 `desktop-check.sh seed` 走产品打开流程预置；GUI 锁取得后操作、结束后释放。

| 文件 | 场景 | 核对 |
| --- | --- | --- |
| 52-01 | 文件树：目录在前，`dist`／`node_modules`／`debug.log` 淡色（忽略），`.gitignore` 显示，`.git` 不显示；展开 `src` 懒加载 | — |
| 52-02 | 点 `app.ts` 在编辑器打开 | 磁盘版本 854eece3 |
| 52-03 | `app.ts` 未保存时把 `src` 重命名：标签跟到 `Source/app.ts`，缓冲与「未保存 · 依据 854eece3」保留 | `desktop/run1-after-rename.txt`：磁盘内容未变 |
| 52-04 | `notes.txt` 改名为已有的 `README.md`：对话保留并说明「已存在，没有覆盖」 | 记录 2：`exists` |
| 52-05 | 删除 `Source` 前确认：移到废纸篓、可在访达恢复；点名 `Source/app.ts` 有未保存修改、删除后保留在标签中 | — |
| 52-06 | 确认后：树中消失、提示已移到废纸篓；`app.ts` 标签标「已在磁盘删除」且仍未保存 | `desktop/run1-after-delete.txt` |
| 52-07 | 搜索 `needle`：只有 `README.md` 与 `docs/target.md`（忽略的 `dist`、`node_modules`、`debug.log` 未搜） | — |
| 52-08 | 搜索后外部改写 `docs/target.md`：结果标「搜索后磁盘有 2 次变化，结果可能已过期」 | e94c7ac1 → b9ef3595 |
| 52-09 | 点结果：打开 `docs/target.md` 并把光标放到 3:9；提示「在搜索后已改变（搜索时版本 e94c7ac1，现在 b9ef3595），位置可能不准确」 | — |
| 52-10／11 | ⌘P 快速打开：「列出 5 个文件（遵守忽略规则…）」，`gdm` 匹配 `docs/guide.md`，回车打开 | — |
| 52-12 | 第二轮启动：改名后的未保存缓冲以新路径 `Source/app.ts` 的草稿恢复，并标已在磁盘删除 | `desktop/run2-records.txt`：草稿只在新路径 |
| 52-13～15 | 第二轮：在 `docs` 中新建 `new-file.md`（名称原样、已打开）；外部新建 `docs/external.txt` 后树随监听事件重新列出 | `ls docs` |
| 52-16 | 勾选「包含忽略的文件」：`debug.log`、`dist/bundle.js`、`node_modules/pkg/index.js` 也有结果 | — |

第一轮发现并在 `c5ba33d2` 修正：WebView 输入框的 macOS 自动大写／自动更正把重命名的 `source` 提交成 `Source`、搜索框里的 `needle` 改成 `Needle`；名称、搜索、glob 与快速打开输入现关闭自动大写、自动更正与拼写检查，第二轮新建的 `new-file.md` 名称原样。核心库 `file_operation` 四行（改名 done、改名 exists、删除 done、新建 done）见 `desktop/run2-records.txt`。

## 未实机覆盖

- 移到废纸篓的成功路径只有实机（自动化只测失败路径，避免每次检查往用户废纸篓放文件）：合成目录 `Source`（含 `app.ts`、`util.ts`、`lib/deep.ts`）此刻在当前用户的废纸篓里，可直接清倒。终端读不到 `~/.Trash`（隐私保护），位置以 `/usr/bin/trash` 退出 0 与项目中已消失为据。
- 「在访达中显示」「复制路径」未实机点按。
