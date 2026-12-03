# 规格 161 交付与双轨验收报告：桌面前端 UI 壳层与设计稿对齐（2026-12-03）

本报告汇总[父规格 161：桌面前端 UI 壳层与设计稿对齐](../../issues/161-desktop-ui-shell-alignment.md)及全部 8 张实现子票（[162](../../issues/162-ui-primitives-tokens-and-theme-foundation.md)–[169](../../issues/169-webkit-layout-and-cmux-native-shell-acceptance.md)）在集成分支 `int/desktop-ui-shell-161` 上的集成结果、双轴代码评审、逐票 `ub-mode` 度量与**严格分栏的双轨验收结论**（轨道 A：Playwright WebKit 桩证据；轨道 B：cmux 原生 macOS `.app` 宿主验收）。

> **总览结论**
>
> - **工程实现与双轴评审（`#162`–`#168` + 两轮 WebKit/Review 修复 + S5 原生根修两轮复审）**：**PASS**（最新产品候选 **`464d03847`** [`464d03847cf234c7d2dc593390da06f06150fa7f`]；完整 `pnpm check` exit 0／0 失败；经用户局部授权在 `apps/desktop/src-tauri/src/native_menu.rs` + `main.rs`（+3 行）与 `apps/desktop/src/editor/editHistoryMenu.ts` 根修 macOS `Edit -> Undo/Redo` 菜单拦截，并补齐终端 `visibilitychange -> visible` 防御性刷新；S5 双轴复审 Round 2 均 0 findings；其余全部受禁边界 diff 全空）。
> - **轨道 A — Playwright WebKit 桩证据（`#169` Track A）**：**PASS（Round 3：10/10 通过，0 缺陷）**——Round 1 检出 4 项真实布局／焦点缺陷并在 `fix/169-webkit-defects` 修复；Round 2 在 `4269fce6f` 上原样复验 9/9 全绿；Round 3 在最新候选 `464d03847` 上新增第 10 组 S5 流式终端保活 + `durio-edit-history` 撤销／重做／Find Widget 回落／xterm 拦截回归，实测 10/10 全绿（回执 `.scratch/checks/169/webkit-acceptance-r3/`，产物 `~/Durio-artifacts/ui-shell-161/webkit-r3/`）。
> - **轨道 B — cmux 原生 `.app` 宿主验收（`#169` Track B）**：
>   - **Round 1（旧构建 `4269fce6f`）**：**FAIL**（证据完好保留于 `~/Durio-artifacts/ui-shell-161/native/`，209 项 SHA-256）——S0、S1 主路径、S2、S4 通过；S5 失败（终端视口空白 + Monaco 首次 `⌘Z` 未撤销）；S3 隔离诊断导出文件与 S6 同项目双工作目录筛选受阻；S7 正常退出收尾通过。S5 两项失败根因均已双重复现定位并在 `464d03847` 根修闭环。
>   - **Round 2（新构建 `464d03847`，目录 `~/Durio-artifacts/ui-shell-161/native-r2/`）**：**待补跑**（覆盖 `R2-S0`、`R2-S5` 前置不遮挡终端保活 + Monaco `⌘Z`/`⇧⌘Z` 撤销重做、`R2-S3` 隔离诊断导出文件、`R2-S6` `repo-alpha-ws2` 同项目双工作目录筛选与 `R2-S7` 干净退出）。
> - **票据与主线状态**：全部票据 `#161`–`#169` 保持 `Status: ready-for-agent`、`State: open（已实现于 int/desktop-ui-shell-161，待用户接受）`（未关闭、待 Track B Round 2 cmux 补跑与用户接受）；`main` 维持在 `b019f0993` 未改动；未推送、未写 GitHub。

---

## 1. 候选分支、提交链与边界审计

| 项目 | 钉死值 |
| --- | --- |
| 集成分支 | `int/desktop-ui-shell-161` |
| 基线 `main` | `b019f0993`（`b019f0993c7897037bf22542feb1001793051071`；规格 161 规划代码基线 `171db2df6`，`b019f0993` 仅增补规格文档） |
| 钉死产品候选 SHA（最新） | `464d03847`（`464d03847cf234c7d2dc593390da06f06150fa7f`；上一轮 Track B R1 旧构建候选为 `4269fce6f`） |
| WebKit R3 夹具与回执并入提交 | `98c21f0e1`（`98c21f0e12f8b90ec31f4dc7de6b816c1311c6bf`，`git diff 464d03847 98c21f0e1 -- apps packages crates scripts` 为空；早期 R1/R2 并入为 `b93b55ee6`） |
| 核心库／协议版本 | `SCHEMA_VERSION = 58`，`PROTOCOL_VERSION = 14`（零变更） |

### 1.1 全量波次分支与合并提交清单

| 波次 / 阶段 | 票号 | 分支 | 来源 HEAD | 合并 / 集成提交 | 说明 |
| --- | --- | --- | --- | --- | --- |
| Wave 1 | `#162` | `ticket/162-ui-primitives-theme` | `d141c0647` | `4a470a455` | `src/ui/` 15 原语 + 46 SVG 图标、Tailwind v4 Token 桥、三态主题底座、递归 `literalInput` |
| Wave 2 | `#163` | `ticket/163-overlay-shell-routing-gates` | `e0ca043a5` | `1a0b74397` | Overlay 顶栏（仅 2 份 JSON）、三行壳层、5 页路由、响应式互斥、常驻 `EditorGlobalGates` |
| Wave 3 | `#164` | `ticket/164-shared-run-host-and-session-tree` | `db3f7d8c0` | `9cc512ee8` | 单一常驻 `useRunHost`、100-Run `hasMore`、项目/会话融合树、3 入口底栏 |
| Wave 3 | `#166` | `ticket/166-editor-split-terminal-drawer-theme` | `49108bd12` | `a8c46f605` | `236px` 文件树、满高 Monaco + 状态栏 + 恢复 `layout()`、终端延迟 `term.open` + 双主题 |
| Wave 3 | `#167` | `ticket/167-standalone-settings-project-history` | `71f09d078` | `1adc71db5` | 7 分组独立设置页、项目页（去双 `VerificationPanel`）、历史搜索页对齐 |
| Wave 3 接线 | `#164/#166/#167` | `int/desktop-ui-shell-161` | — | `ba140b9c1` | 将 Wave 3 三路并行模块统一接入 `App.tsx` 壳层槽位 |
| Wave 4 | `#165` | `ticket/165-chat-stream-composer-runbar-trace` | `fc6e8ef45` | `09dae37f0` | `760px` 纯文本对话主流、`800px` 悬浮 `RunBar`/`Composer`、独立 `TraceView`、历史定位目标 Run |
| Wave 5 | `#168` | `ticket/168-right-panel-tabs-and-commands` | `f7061b5fc` | `97e4e7145` | 4 Tab `RightPanel`、全局唯一 `VerificationPanel`、23 条命令 5 路由管道、清理旧竖排壳 |
| Review Fix R1 | `#161` | `fix/161-code-review` | `95a5a6c59` | `d1dfba99f` | 修复双轴评审 R1 全部 6 项阻塞缺陷（`STD-1..4`、`SPEC-1..3`）及并发／无障碍预防项 |
| WebKit Fix | `#169` | `fix/169-webkit-defects` | `8a34f62f6` | `4269fce6f` | 修复 Track A WebKit R1 检出的 4 项真实布局／焦点缺陷（Track B R1 旧构建候选 SHA） |
| Track A R1/R2 夹具 | `#169` | `ticket/169-webkit-layout-harness` | `a362e937e` | `b93b55ee6` | 并入 Playwright WebKit 夹具与 R1/R2 证据回执（零产品代码变更） |
| 交付文档 R1 | `#161/#169` | `int/desktop-ui-shell-161` | — | `e7123aa6c` | 首轮双轨交付报告与本地票据状态打包 |
| S5 原生修复 | `#169` | `fix/169-native-s5` | `55a27e8ae` | `52e9a7e09` | 经用户局部授权在 `native_menu.rs` + `main.rs`（+3 行）路由 macOS `Edit -> Undo/Redo` 至 `durio-edit-history`、`editHistoryMenu.ts` 调度 Monaco/原生控件、终端 `visibilitychange -> visible` 防御性刷新 |
| S5 复审整改 | `#169` | `fix/169-native-s5-review` | `eefaad37b` | `464d03847` | 收敛 `EXCLUDED_NATIVE_SELECTOR` 支持 Monaco Find Widget 撤销、补强 `native_menu.rs` 监听断言、重构声明式 `SubmenuSpec` 与跨平台 `#[cfg]`（**最新钉死产品候选 SHA**） |
| Track A R3 夹具 | `#169` | `ticket/169-webkit-s5-r3` | `67ef17da8` | `98c21f0e1` | 新增第 10 组 S5 流式终端保活 + `durio-edit-history` 闭环 WebKit 回归测试与 R3 回执（零产品代码变更） |

### 1.2 累计受禁边界审计（`b019f0993...HEAD`）

- `crates/`：空（0 改动）
- `packages/`（含 `packages/protocol/` 与 `packages/gateway/`）：空（0 改动）
- `apps/desktop/src-tauri/src/`：在 Track B Round 1 复现 macOS 默认 `Edit -> Undo` 菜单拦截后，**经用户局部授权**仅新增 `apps/desktop/src-tauri/src/native_menu.rs` 与 `apps/desktop/src-tauri/src/main.rs` 3 行接入（`mod native_menu;`、`.menu(native_menu::build)`、`.on_menu_event(native_menu::handle_event)`）；零其他 Rust 逻辑改动、零协议／Schema 改动
- `apps/desktop/src-tauri/` 配置：仅包含既有 `#163` 允许的 2 份配置 JSON——`apps/desktop/src-tauri/tauri.conf.json` 与 `apps/desktop/src-tauri/capabilities/default.json`
- 既有全部 51 个 `apps/desktop/src/*View.ts`（含 `workbenchCommandView.ts`）与 `apps/desktop/src/monacoBinding.ts`：空（0 改动）
- `apps/desktop/package.json`、`apps/desktop/index.html`、`apps/desktop/src/tokens.css`：空（0 改动，零新增 runtime 依赖）
- 单文件体积门禁：提交范围内全部文件均 `<= 10 MiB`（大尺寸 PNG 截图与 `.app` 产物均归档仓库外 `~/Durio-artifacts/`）

---

## 2. 双轴独立代码评审汇总（Shell R1/R2 + S5 原生修复 R1/R2）

| 轮次 | 评审对象 SHA | 规范轴（Standards） | 规格轴（Spec） | 发现与修复闭环 |
| --- | --- | --- | --- | --- |
| Shell Round 1 初审 | `97e4e7145` | `review-161-std`（board `#30`）：4 项阻塞（`STD-1..4`） | `review-161-spec`（board `#29`）：3 项阻塞（`SPEC-1..3`，`SPEC-1` 与 `STD-3` 重叠） | 共 6 项去重阻塞发现 + 并发／无障碍预防项，在 `fix/161-code-review`（`d34b50573`、`95a5a6c59`，并入 `d1dfba99f`）全部闭环 |
| Shell Round 1 复审 | `d1dfba99f` | `review-161-std`（board `#37`）：**PASS — 0 hard violations / 0 blocking** | `review-161-spec`（board `#36`）：**PASS — 0 spec findings** | `pnpm check` exit 0（2,771 通过 / 0 失败 / 26 ignored）；随后放行进入 Track A WebKit 验收 |
| Shell Round 2 复审（WebKit 修复后） | `4269fce6f` | `review-169-std`（board `#49`）：**PASS — 0 hard violations / 0 blocking**（仅 1 条可选轻度 CSS 重复提示） | `review-169-spec`（board `#47`）：**PASS — 0 spec findings** | 覆盖 `d1dfba99f...4269fce6f` 10 份产品文件 + 3 份测试文件及累计边界审计；`pnpm check` exit 0（2,777 通过 / 0 失败 / 26 ignored） |
| S5 原生修复 Round 1 | `52e9a7e09` | `review-169-s5-std`（board `#60`）：FAIL（3 actionable findings：1 Medium `.monaco-editor` 排除过宽阻断 Find Widget 撤销、2 Low 空监听断言与跨平台 `#[cfg]`；+ 1 advisory `MenuFactory` Middle Man） | `review-169-s5-spec`（board `#59`）：**PASS — 0 findings**（局部授权边界与 S5 语义核验通过） | 在 `fix/169-native-s5-review`（`eefaad37b`，并入 `464d03847`）全部闭环并精简 `native_menu.rs`（720 → 600 行） |
| S5 原生修复 Round 2 复审 | `464d03847` | `review-169-s5-r2-std`（board `#67`）：**PASS — 0 findings** | `review-169-s5-r2-spec`（board `#68`）：**PASS — 0 findings** | 3 项 findings 与结构精简全部核验关闭；全部 6 份目标文件 SHA-256 与 RED/GREEN/mutant 回执逐字节一致；`pnpm check` exit 0（0 失败） |

---

## 3. 逐票 `ub-mode` 度量与 TDD 证据总表

| 票号 / 修复 | 证据目录（`.scratch/checks/`） | `crapper`（阈值 `< 10`） | `dryer`（阈值 `< 0.8`） | `mutator` 与手动对象字面量变异 | 合并后 `pnpm check` |
| --- | --- | --- | --- | --- | --- |
| `#162` | `.scratch/checks/162/`（`literal-recursive-*`、`theme-*`、`ui-*`、`mutant-*`） | 全过（32 函数 `< 10`，最高 `9.0`；TSX `CC <= 9`） | 0 处重复 | `monacoTheme` 5/5、`dialogLifecycle` 8/8、`theme` 24/24、`segmentedNav` 非等价全杀 + 2 手动 `KILLED` | 2,692 通过 / 0 失败 / 26 ignored |
| `#163` | `.scratch/checks/163/`（`red/green-shell-*`、`report-mutant-*`） | 全过（`shellState` 24/24 100%，最高 `7.0`） | 0 处重复 | `shellState` 100/102（余 2 等价 `??->||`）+ 2/2 手动箭头变异 `KILLED` | 2,702 通过 / 0 失败 / 26 ignored |
| `#164` | `.scratch/checks/164/`（`red/green-runs-*`、`mutant-new-session-*`） | 全过（32 函数 100%，最高 `9.0`） | 0 处重复 | `runDetail/runList` 100%，`runSelection` 34/36（2 等价）、`sessionTree` 仅 3 等价 + 手动 `KILLED` | 2,742 通过（Wave 3 接线后） |
| `#166` | `.scratch/checks/166/`（`editor/terminal-lifecycle-*`、`panel-contracts-*`、`mutant-*`） | 全过（20/20 100%，最高 `9.0`） | 0 处重复 | `terminalLifecycle` 17/18（1 防御性可选链）、`editorLifecycle` 全杀 + 2 手动 `KILLED` | 2,742 通过（Wave 3 接线后） |
| `#167` | `.scratch/checks/167/`（`red/green-settings*`、`red/green-views*`、`mutant-nav-*`） | 全过（6 函数 100%，最高 `3.0`；TSX `CC <= 6`） | 0 处重复 | `mutator` 6/6（100%）+ 手动 `ArrowDown` 变异 `KILLED` | 2,742 通过（Wave 3 接线后） |
| `#165` | `.scratch/checks/165/`（`red/green-{history-jump,chat-stream,trace-view}`、`mutant-history-cancel-v2`） | 全过（最高 `CC = 9`，全部 `< 10`） | 0 处重复 | `traceViewModel` 17/19、`historyJump` 28/34、`chatStreamModel` 53/66 + 手动 `cancel` 变异 `KILLED` | 2,754 通过 / 0 失败 / 26 ignored |
| `#168` | `.scratch/checks/168/`（`red/green-{right-panel-model,command-pipeline,right-panel-contract}`、`mutant-command-branchpicker-v2`） | 全过（15/15 `< 10`，最高 `9.2`；TSX `CC <= 10`） | 0 处重复 | `commandPipeline` 33/33、`rightPanelModel` 34/34 非等价全杀（3 等价）+ 手动 `git.openBranchPicker` 变异 `KILLED` | 2,767 通过 / 0 失败 / 26 ignored |
| `fix/161-code-review` | `.scratch/checks/161-review-fix/`（`red/green-{std1,chat-fixes,spec2,preventatives}*`） | 全过（最高 `<= 9.2`） | 0 处重复 | `mutator` 13/13（100%） | 2,771 通过 / 0 失败 / 26 ignored |
| `fix/169-webkit-defects` | `.scratch/checks/169-webkit-fix/`（`d1..d4-{red,green}`、`all-green`） | 全过（`dialogLifecycle` 最高 `6.1`） | 0 处重复 | `mutator` `ui/dialogLifecycle.ts` 11/11（100%） | 2,777 通过 / 0 失败 / 26 ignored |
| `fix/169-native-s5` + `fix/169-native-s5-review` | `.scratch/checks/169-native-s5/`（`{edit-history,terminal,rust}-{red,green*}`、`terminal-mutant-compare.json`）与 `.scratch/checks/169-native-s5-review/`（`edit-history-{red,green}`、`rust-green-final`） | 全过（`editHistoryMenu.ts` 最高 `5.0`，`native_menu.rs` 最高 `6.0`，均 `< 10`） | 0 处重复 | `editHistoryMenu.ts` 25/25 `KILLED`、`native_menu.rs` 5/5 覆盖点 `KILLED`（3 处离主线程 `muda` 调用 uncovered）、`terminal-mutant-compare.json` `KILLED` | **exit 0（全套门禁通过，0 失败）** |

---

## 4. 轨道 A — Playwright WebKit 桩证据（PASS — Round 3：10/10 通过，0 缺陷）

> **证据性质声明**：本节全部数据来自 **Playwright WebKit (`webkit-2359`)** 加载真实 Vite 构建的 `App.tsx` + `styles.css` + `tokens.css` + `GeistMono-Variable.woff2` 与合成宿主桩（`.scratch/checks/169-webkit-harness/mockHost.js`）。它严格验证 WKWebView 排版引擎下的几何、断点、滚动、双主题、无障碍与前端 S5 保活／菜单历史路由契约，**不等同于真实 macOS Tauri 宿主运行结果**（后者在下一节单独登记）。

### 4.1 三轮证据清单与校验和

| 轮次 | 被测产品 SHA | 结论 | 仓库内 `check:evidence` 回执 | 仓库外产物与 SHA-256 清单 | 清单文件 SHA-256 |
| --- | --- | --- | --- | --- | --- |
| Round 1（RED） | `d1dfba99f` | **DEFECTS FOUND**（6/9 通过、3/9 失败，检出 4 项真实缺陷） | `.scratch/checks/169/webkit-acceptance/`（`verdict: "TEST_FAILED"`） | `~/Durio-artifacts/ui-shell-161/webkit/`（21 PNG、`measurements.json`、`console-and-errors.log`、`sha256.txt` 共 23 项） | `dea7111aa9cb44cf71f6e6dcb36a789215ae3cf26b9d0863748fc23990678d48` |
| Round 2（GREEN） | `4269fce6f` | **PASS（9/9 通过、0 失败、0 缺陷）**（原样未改夹具复验） | `.scratch/checks/169/webkit-acceptance-r2/`（`verdict: "PASS"`） | `~/Durio-artifacts/ui-shell-161/webkit-r2/`（21 PNG、`measurements.json`、`console-and-errors.log`、`sha256.txt` 共 23 项） | `b5b2af2c86734e6662c84c6f033c5ffee19512dd68a8e06a99de3c8d1ce41048` |
| Round 3（GREEN + S5） | `464d03847` | **PASS（10/10 通过、0 失败、0 缺陷）**（既有 9 组全绿 + 新增第 10 组 S5 流式终端保活与 `durio-edit-history` 闭环） | `.scratch/checks/169/webkit-acceptance-r3/`（`verdict: "PASS"`） | `~/Durio-artifacts/ui-shell-161/webkit-r3/`（23 PNG、`measurements.json`、`console-and-errors.log`、`sha256.txt` 共 25 项，`shasum -a 256 -c` 25/25 OK） | `5c8c0ad4cfa192757b6473928c614013553fac927ab946fb67836ee963733703` |

### 4.2 Round 1 检出的 4 项真实缺陷与 Round 2 量化复验对照

| 缺陷 | Round 1 实测（`d1dfba99f`） | 修复提交（`5be10ab25` / `4269fce6f`） | Round 2 实测（`4269fce6f`） |
| --- | --- | --- | --- |
| 1. 左侧栏底栏 `.du-tree-foot` 横向溢出 | `sbFootOverflow: 22px`，`sbVerClippedPx: 21px`（`v0.1.0` 被裁为 `v0.1`） | `apps/desktop/src/runs/runs.css` 容器级收紧底栏间距与 `.du-btn-sm`（256px 装入 279px，留余 23px） | `sbFootOverflow: 0px`，`sbVerClippedPx: 0px`（全视口 Custard/Husk 单行无裁切） |
| 2. 窄口 `900×640` + 右侧栏展开时 `FloatingRunBar` 与 `ChatComposer` `SelectChip` 溢出卡片边界 | `RunBar`「暂停」溢出 `+13px`；模型 `SelectChip` 溢出卡片 `+68px`、溢出中栏 `+44px` | `SelectChip.tsx` + `styles.css` 给 `.du-chip` 加 `max-width: 100%; min-width: 0; overflow: hidden` 与文本省略；`FloatingRunBar.tsx` / `ChatTurnControls.tsx` 允许窄口折行 | `cardChildOverflows: []`（`0px` 溢出；`RunBar` 干净换行，`SelectChip` 优雅省略） |
| 3. 窄口 `900×640` 终端抽屉头 `.du-term-header` 溢出裁切按钮 | `.du-term-main: 380px`，`termHeaderScrollOverflow: 240px`，裁切「重启」「停止」「在浏览器中打开」「收起终端抽屉」4 按钮 | `editorTerminal.css` 将 `.du-term-drawer` 改为 `clamp(176px, 28%, 240px) minmax(0, 1fr)`；`TerminalPanel.tsx` 头部标题与动作组支持省略与换行 | `.du-term-main: 444px`，`termHeaderScrollOverflow: 0px`，`headerClippedControls: []`（`80×24`/`120×32` 均 0 裁切，`1280×820` 仍保持 `240px` 侧栏） |
| 4. `CloneDialog` 按 `Esc` 关闭后焦点未归还触发按钮 | `document.activeElement` 跌落 `document.body`（`null`） | `ui/dialogLifecycle.ts` 抽出共享 `readActiveFocusableElement` / `syncControlledDialogFocus`，`CloneDialog.tsx` 移除 `autoFocus` 改为 `useLayoutEffect` 捕获并在关闭/卸载归还焦点 | `focusAfterDialogEsc: "克隆仓库"`（精确归还触发元素） |

### 4.3 票 169 轨道 A 全量程序化断言结果（Round 3 @ `464d03847`，10/10 PASS）

| 断言项 | 覆盖矩阵 | Round 3 结果 | 量化事实 |
| --- | --- | --- | --- |
| 1. 4 视口 + `1279↔1280` 往返 + 零横滚与无异常换行 | `900×640`、`1100×760`、`1280×820`（默认/右侧栏/编辑器）与 `1279↔1280` | **PASS** | `1279` 自动收左栏至 `0px`/`hidden`、`1280` 恢复 `280px`、`1279` 再收起、关编辑器恢复；`hOverflow: 0`、`bodyOverflow: 0`、`sbFootOverflow: 0`、`cardChildOverflows: []`、`wrappedButtons: []`、`weirdCjkButtons: []`、`weirdCjkLabels: []` |
| 2. 双主题视觉与第三方同步 | `淡黄 · Custard` & `夜 · Husk` | **PASS** | Token 色值（`#FBF8EC`/`#F3EDD8`/`#29251A` vs `#16140D`/`#1C1912`/`#F0E9D2`）、Monaco 背景、xterm 前景/容器及 `plugin:window|set_theme` IPC 全部核实，23 张 PNG 截图视觉核验完成 |
| 3. 悬浮 `Composer`/`RunBar` 零遮挡 | `900×640`、`1100×760`、`1280×820` | **PASS** | `lastMessage`、`ApprovalCard`（批准/拒绝）与 `RecoveryPanel` 操作按钮零几何重叠且可直接命中 |
| 4. 区域独立滚动 | 侧栏会话、对话流、右侧栏 4 Tab、终端视口 | **PASS** | 滚轮事件下各容器独立滚动，`window.scrollY === 0` |
| 5. 隐藏面板隔离 | 折叠侧栏/编辑器/右侧栏/终端及非活动路由 | **PASS** | 占 `0×0`（`display: none`），80 + 40 次 `Tab` 轮询零焦点泄漏 |
| 6. 终端固定两档网格 | `80×24` & `120×32` | **PASS** | 抽屉限高 `280px <= 45vh`，`.du-term-viewport` 纵横滚动正常，`0px` 头部裁切、`0px` 整窗横滚 |
| 7. 23 条 `QuickOpen >` 命令 + 无障碍与自定义控件 | 23/23 `WORKBENCH_COMMAND_IDS` + 跨页落焦 + `Esc` 回焦 + 4 主页 A11y | **PASS** | 23/23 命令齐全，`Esc` 焦点回到「新建会话」，8 条从 `settings`/`trace` 跨页命令全部真实切页并落焦；工作台(121)/设置(23)/项目页(60)/历史(55) 零无标签按钮，有效 `tablist`/`tab`/`aria-selected`，无纯色状态指示，`Segmented`/`SelectChip`/`CloneDialog` `Esc` 回焦全绿 |
| 8. S5 流式终端保活 + `durio-edit-history` 撤销／重做闭环（Round 3 新增第 10 组） | `./scripts/stream-counter.sh 40 0.25` 跨页/折展/`visibilitychange` + Monaco 草稿两轮切页 + `undo`/`redo` + Find Widget + xterm 拦截 | **PASS** | `.xterm-rows` 实渲染 `TERM_KEEPALIVE_LINE_019..040` 与 `TERM_KEEPALIVE_DONE`（23 行），`terminal_output` 调用 1 次、`terminal-output` 监听增量 1 次、`xtermSameInstance: true`；Monaco `// KEEPALIVE_DRAFT_169` 两轮切页后经 `durio-edit-history` `undo` 撤销并回清脏态、`redo` 恢复；`⌘F` `.find-widget textarea` 正常回落 `document.execCommand('undo')` 不误撤代码缓冲；聚焦 `.xterm-helper-textarea` 时 `execCommand` 调用 0 次；整套 WebKit R3 运行期 0 `pageerror`、0 console error/warning、0 未处理 IPC |

---

## 5. 轨道 B — cmux 原生 `.app` 宿主验收（Round 1 FAIL；Round 2 待补跑）

> **严格分栏与状态声明**：Track B Round 1 已在 cmux 真实 macOS `.app` 宿主（旧构建 `4269fce6f`）上执行并给出 **FAIL** 结论（全部原始证据完好保留于 `~/Durio-artifacts/ui-shell-161/native/`，绝不覆盖）；S5 两项失败根因已双重复现定位并在最新产品候选 **`464d03847`** 完成根修与 Round 2 双轴复审（0 findings）。**Track B Round 2（新构建 `464d03847`，目录 `~/Durio-artifacts/ui-shell-161/native-r2/`）尚未在真实原生宿主补跑**，所有待补跑项均明确标记为「待补跑」，绝不以 Track A WebKit R3（10/10 PASS）冒充原生宿主验证。

### 5.1 Track B Round 1（旧构建 `4269fce6f`）— FAIL 归档与根因定位

- **被测构建（旧候选 `4269fce6f`，并入 WebKit R1/R2 夹具与首轮交付文档 `e7123aa6c`）**：
  - `.app`：`/Users/nineofour/Durio-desktop/target/debug/bundle/macos/durio.app`（`600,948 KiB`，ad-hoc deep-sealed debug，`codesign --verify --deep --strict --verbose=4` exit 0，**非 Tier A Apple Development**；`SCHEMA_VERSION = 58`、`PROTOCOL_VERSION = 14`）
  - 随包二进制 SHA-256：`durio-desktop` `7f4df3c7b6e7334cbf94aa3f85c71e5510904eff24396212b83d8b52fc7fc44b`、`durio-supervisor` `d7621166c3bbdba16f4eb6d561d4cb6fe77f5078d974ceaf503f699b9e06b19f`、`gateway/dist/main.mjs` `dc36835c685f9a6430df497387c43c160a30071830275f8022a76244227a8f33`、`Helpers/node` `de3c6e171868fd2ad3e6fab731f050536f0c59909b10f4ca872be44674af0a36`
- **归档证据（完整保留，零覆写）**：
  - 结果报告：`~/Durio-artifacts/ui-shell-161/native/RESULT.md`（与 `DONE.md`、`BUILD.json`、`BRIEF.md`、`repos-before.sha256`、`kit-sha256.txt`）
  - 全量证据清单：`~/Durio-artifacts/ui-shell-161/native/evidence-sha256.txt`（**209 项**，清单 SHA-256 `6b32f2496d1538262a47b34180bd155712c78cc01b700ae66dd3749272fd1750`）

| Round 1 场景（旧构建 `4269fce6f`） | 结论 | 实测摘要 |
| --- | --- | --- |
| S0 启动健康 | **PASS** | `1280×820`，Schema 58，Gateway 协议 14 已连接，Seatbelt passed，零 panic/crash |
| S1 Overlay 顶栏与窗口 | **主路径 PASS，Row 2 横幅未验证** | 红绿灯避让、空白区拖窗、按钮点击不误拖均通过；健康启动无 DEV 横幅，S3 进恢复壳层，未触发工作台 Row 2 横幅 |
| S2 双反色主题与第三方配色 | **PASS** | 系统浅 + Husk、系统深 + Custard 下窗口、WebView、Monaco（含 Diff）与 xterm 视觉统一，系统已恢复原外观 |
| S3 退出协调、损坏恢复与诊断导出 | **部分通过，隔离导出文件受阻** | `QuitPanel` 与损坏三选一恢复壳层通过；原生保存面板指向旧轮路径，本轮隔离目录未见导出文件 |
| S4 隐藏编辑器 `HostGateDialog` | **PASS** | 折叠态触发 `SendGate` + `HostGateDialog`，完成写入 `WRITTEN_BY_DURIO` |
| S5 切页保活（终端 + Monaco） | **FAIL** | 后台 40 行流式输出完整落盘但终端视口空白；Monaco 保留草稿、脏态与选区但首次 `⌘Z` 未撤销 |
| S6 历史 → Run → Trace → 改动／验证 | **部分通过，同项目双工作目录筛选受阻** | 跨项目跳转、Trace 440px 与内容清理作用域、改动与验证面板均通过；原生打开面板未完成 `repo-alpha-ws2` 登记 |
| S7 收尾 | **正常退出通过** | 经 `QuitPanel` 干净退出，零残留进程与 socket（Git 启动前已有未跟踪 `.DS_Store`） |

#### Round 1 S5 两项失败的双重复现根因与根修闭环（`464d03847`）

1. **（a）S5 终端视口空白**：经双重复现确认，系 cmux 验收期间 `durio.app` 窗口完全被遮挡导致 macOS `WKWebView` 挂起 `requestAnimationFrame`（`rAF`）渲染循环所致；前端同时在 `TerminalPanel.tsx` + `terminalLifecycle.ts` 补齐 `document` `visibilitychange -> visible` 防御性 `screen.refresh()`（受 `visibleRef` 与 `gate.isVisible()` 双守卫，不破坏单实例保活与延迟 `term.open()` 契约）。
2. **（b）S5 Monaco `⌘Z` 未撤销**：经双重复现确认，系既有 macOS Tauri 默认 `Edit -> Undo` 原生菜单项在 AppKit 层直接拦截 `⌘Z` 未下发至 Monaco 所致；经用户局部授权在 `apps/desktop/src-tauri/src/native_menu.rs`（+ `main.rs` 3 行接入）将 `Edit -> Undo / Redo` 替换为自定义项并在 `main` 窗口聚焦时发射 `durio-edit-history` 本地事件，由前端 `apps/desktop/src/editor/editHistoryMenu.ts` + `monacoHost.ts` + `App.tsx` 精准路由（Monaco 普通／Diff 修改侧直达 `trigger('menu', action, null)`；Find Widget 与普通 `<input>`/`<textarea>` 回落 `document.execCommand`；`.xterm-helper-textarea` 与 Monaco 内部隐藏输入节点安全拦截）。该修复已通过双轴复审 Round 2（`review-169-s5-r2-std` #67 = 0 findings、`review-169-s5-r2-spec` #68 = 0 findings），钉死在产品候选 **`464d03847`**，并在 Track A WebKit Round 3（`98c21f0e1`）完成 10/10 自动化回归。

### 5.2 Track B Round 2（新构建 `464d03847`，目录 `~/Durio-artifacts/ui-shell-161/native-r2/`）— 待补跑

基于最新产品候选 **`464d03847`**（合并 WebKit R3 夹具 `98c21f0e1` 及本文档更新，对 `464d03847` 的产品代码 diff 为空）重新构建并 ad-hoc deep-seal `durio.app`，并在独立归档目录 **`~/Durio-artifacts/ui-shell-161/native-r2/`**（绝不覆写 Round 1 `native/` 证据）执行以下补跑矩阵：

| Round 2 补跑场景（新构建 `464d03847`） | 验收要点 | 当前状态 |
| --- | --- | --- |
| `R2-S0` 新构建启动健康 | 核对新构建 `464d03847` 签名、二进制 SHA-256、Schema 58、Gateway 协议 14、Seatbelt 与零崩溃 | **待补跑** |
| `R2-S5` 前置不遮挡终端保活 + Monaco `⌘Z`/`⇧⌘Z` | 保持 `durio.app` 窗口前置不被完全遮挡，验证后台流式终端跨页与抽屉折展后完整渲染无空白；验证 Monaco 草稿两轮切页后原生 `⌘Z` 撤销（回清脏态）与 `⇧⌘Z` 重做 | **待补跑** |
| `R2-S3` 隔离诊断导出文件 | 在当前隔离目录内落盘并核验 `durio-diagnostics.jsonl` 文件存在且内容有效 | **待补跑** |
| `R2-S6` 同项目双工作目录筛选 | 登记 `repo-alpha-ws2` 并验证 Trace 页 `projectId + workspaceFilter` 在同项目双工作目录下的精确筛选与清理作用域 | **待补跑** |
| `R2-S7` 干净退出 | 经 `QuitPanel` 干净退出，核对零残留进程、零残留 socket 与共享锁释放 | **待补跑** |

完成后回填 `~/Durio-artifacts/ui-shell-161/native-r2/` 结论、SHA-256 清单与本报告第 5.2 节、票 `169` 结论，再提请用户整批接受并决定是否合入 `main`。
