# 规格 161 交付与双轨验收报告：桌面前端 UI 壳层与设计稿对齐（2026-12-03）

本报告汇总[父规格 161：桌面前端 UI 壳层与设计稿对齐](../../issues/161-desktop-ui-shell-alignment.md)及全部 8 张实现子票（[162](../../issues/162-ui-primitives-tokens-and-theme-foundation.md)–[169](../../issues/169-webkit-layout-and-cmux-native-shell-acceptance.md)）在集成分支 `int/desktop-ui-shell-161` 上的集成结果、双轴代码评审、逐票 `ub-mode` 度量与**严格分栏的双轨验收结论**（轨道 A：Playwright WebKit 桩证据；轨道 B：cmux 原生 macOS `.app` 宿主验收）。

> **总览结论**
>
> - **工程实现与双轴评审（`#162`–`#168` + 两轮修复）**：**PASS**（产品候选 `4269fce6f`，完整 `pnpm check` exit 0：**2,777 通过** [Desktop TS 943、Gateway TS 65、Fixtures 155、Rust workspace 1,614]／0 失败／26 ignored；两轮双轴复审均 0 findings；累计受禁边界 diff 全空）。
> - **轨道 A — Playwright WebKit 桩证据（`#169` Track A）**：**PASS（9/9 通过，0 缺陷）**——Round 1 检出 4 项真实布局／焦点缺陷并在 `fix/169-webkit-defects` 修复；Round 2 在未改动夹具上复验 9/9 全绿。
> - **轨道 B — cmux 原生 `.app` 宿主验收（`#169` Track B）**：**未验证（受阻：当前 Herdr 会话未挂载 `mcp__cmux-cua__*`）**——已在候选 `4269fce6f` 上完成真实 macOS debug `durio.app` 打包与 ad-hoc deep-seal（`codesign --verify --deep --strict --verbose=4` exit 0，**非 Tier A Apple Development**），并备好整套 cmux 交接工具包（`~/Durio-artifacts/ui-shell-161/native/`），待在 cmux 会话中执行 6 组原生场景。
> - **票据与主线状态**：全部票据 `#161`–`#169` 保持 `Status: ready-for-agent`、`State: open`（未关闭、待 Track B cmux 执行与用户接受）；`main` 维持在 `b019f0993` 未改动；未推送、未写 GitHub。

---

## 1. 候选分支、提交链与边界审计

| 项目 | 钉死值 |
| --- | --- |
| 集成分支 | `int/desktop-ui-shell-161` |
| 基线 `main` | `b019f0993`（`b019f0993c7897037bf22542feb1001793051071`；规格 161 规划代码基线 `171db2df6`，`b019f0993` 仅增补规格文档） |
| 钉死产品候选 SHA | `4269fce6f`（`4269fce6f9c525670e2bf166bc801af447a9e75b`） |
| WebKit 夹具与回执并入提交 | `b93b55ee6`（`b93b55ee6793b12c911098f18ddf73a262d552b8`，`git diff 4269fce6f b93b55ee6 -- apps/ crates/ packages/ scripts/` 为空） |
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
| WebKit Fix | `#169` | `fix/169-webkit-defects` | `8a34f62f6` | `4269fce6f` | 修复 Track A WebKit R1 检出的 4 项真实布局／焦点缺陷（**钉死产品候选 SHA**） |
| Track A 夹具 | `#169` | `ticket/169-webkit-layout-harness` | `a362e937e` | `b93b55ee6` | 并入 Playwright WebKit 夹具与 R1/R2 证据回执（零产品代码变更） |

### 1.2 累计受禁边界审计（`b019f0993...HEAD`）

- `crates/`：空（0 改动）
- `packages/`（含 `packages/protocol/` 与 `packages/gateway/`）：空（0 改动）
- `apps/desktop/src-tauri/src/`：空（0 改动）
- `apps/desktop/src-tauri/` 全目录：仅允许且仅改动 2 份配置 JSON——`apps/desktop/src-tauri/tauri.conf.json` 与 `apps/desktop/src-tauri/capabilities/default.json`
- 既有全部 51 个 `apps/desktop/src/*View.ts`（含 `workbenchCommandView.ts`）：空（0 改动）
- `apps/desktop/package.json`、`apps/desktop/index.html`、`apps/desktop/src/tokens.css`：空（0 改动，零新增 runtime 依赖）
- 单文件体积门禁：提交范围内全部文件均 `<= 10 MiB`（大尺寸 PNG 截图与 `.app` 产物均归档仓库外 `~/Durio-artifacts/`）

---

## 2. 双轴独立代码评审汇总（Round 1 + Round 2）

| 轮次 | 评审对象 SHA | 规范轴（Standards） | 规格轴（Spec） | 发现与修复闭环 |
| --- | --- | --- | --- | --- |
| Round 1 初审 | `97e4e7145` | `review-161-std`（board `#30`）：4 项阻塞（`STD-1..4`） | `review-161-spec`（board `#29`）：3 项阻塞（`SPEC-1..3`，`SPEC-1` 与 `STD-3` 重叠） | 共 6 项去重阻塞发现 + 并发／无障碍预防项，在 `fix/161-code-review`（`d34b50573`、`95a5a6c59`，并入 `d1dfba99f`）全部闭环 |
| Round 1 复审 | `d1dfba99f` | `review-161-std`（board `#37`）：**PASS — 0 hard violations / 0 blocking** | `review-161-spec`（board `#36`）：**PASS — 0 spec findings** | `pnpm check` exit 0（2,771 通过 / 0 失败 / 26 ignored）；随后放行进入 Track A WebKit 验收 |
| Round 2 复审（WebKit 修复后） | `4269fce6f` | `review-169-std`（board `#49`）：**PASS — 0 hard violations / 0 blocking**（仅 1 条可选轻度 CSS 重复提示） | `review-169-spec`（board `#47`）：**PASS — 0 spec findings** | 覆盖 `d1dfba99f...4269fce6f` 10 份产品文件 + 3 份测试文件及累计边界审计；`pnpm check` exit 0（**2,777 通过 / 0 失败 / 26 ignored**） |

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
| `fix/169-webkit-defects` | `.scratch/checks/169-webkit-fix/`（`d1..d4-{red,green}`、`all-green`） | 全过（`dialogLifecycle` 最高 `6.1`） | 0 处重复 | `mutator` `ui/dialogLifecycle.ts` 11/11（100%） | **2,777 通过 / 0 失败 / 26 ignored** |

---

## 4. 轨道 A — Playwright WebKit 桩证据（PASS — 9/9 通过，0 缺陷）

> **证据性质声明**：本节全部数据来自 **Playwright WebKit (`webkit-2359`)** 加载真实 Vite 构建的 `App.tsx` + `styles.css` + `tokens.css` + `GeistMono-Variable.woff2` 与合成宿主桩（`.scratch/checks/169-webkit-harness/mockHost.js`）。它严格验证 WKWebView 排版引擎下的几何、断点、滚动、双主题与无障碍契约，**不等同于真实 macOS Tauri 宿主运行结果**（后者在下一节单独登记）。

### 4.1 两轮证据清单与校验和

| 轮次 | 被测产品 SHA | 结论 | 仓库内 `check:evidence` 回执 | 仓库外产物与 SHA-256 清单 | 清单文件 SHA-256 |
| --- | --- | --- | --- | --- | --- |
| Round 1（RED） | `d1dfba99f` | **DEFECTS FOUND**（6/9 通过、3/9 失败，检出 4 项真实缺陷） | `.scratch/checks/169/webkit-acceptance/`（`verdict: "TEST_FAILED"`） | `~/Durio-artifacts/ui-shell-161/webkit/`（21 PNG、`measurements.json`、`console-and-errors.log`、`sha256.txt` 共 23 项） | `dea7111aa9cb44cf71f6e6dcb36a789215ae3cf26b9d0863748fc23990678d48` |
| Round 2（GREEN） | `4269fce6f` | **PASS（9/9 通过、0 失败、0 缺陷）**（原样未改夹具复验） | `.scratch/checks/169/webkit-acceptance-r2/`（`verdict: "PASS"`） | `~/Durio-artifacts/ui-shell-161/webkit-r2/`（21 PNG、`measurements.json`、`console-and-errors.log`、`sha256.txt` 共 23 项） | `b5b2af2c86734e6662c84c6f033c5ffee19512dd68a8e06a99de3c8d1ce41048` |

### 4.2 Round 1 检出的 4 项真实缺陷与 Round 2 量化复验对照

| 缺陷 | Round 1 实测（`d1dfba99f`） | 修复提交（`5be10ab25` / `4269fce6f`） | Round 2 实测（`4269fce6f`） |
| --- | --- | --- | --- |
| 1. 左侧栏底栏 `.du-tree-foot` 横向溢出 | `sbFootOverflow: 22px`，`sbVerClippedPx: 21px`（`v0.1.0` 被裁为 `v0.1`） | `apps/desktop/src/runs/runs.css` 容器级收紧底栏间距与 `.du-btn-sm`（256px 装入 279px，留余 23px） | `sbFootOverflow: 0px`，`sbVerClippedPx: 0px`（全视口 Custard/Husk 单行无裁切） |
| 2. 窄口 `900×640` + 右侧栏展开时 `FloatingRunBar` 与 `ChatComposer` `SelectChip` 溢出卡片边界 | `RunBar`「暂停」溢出 `+13px`；模型 `SelectChip` 溢出卡片 `+68px`、溢出中栏 `+44px` | `SelectChip.tsx` + `styles.css` 给 `.du-chip` 加 `max-width: 100%; min-width: 0; overflow: hidden` 与文本省略；`FloatingRunBar.tsx` / `ChatTurnControls.tsx` 允许窄口折行 | `cardChildOverflows: []`（`0px` 溢出；`RunBar` 干净换行，`SelectChip` 优雅省略） |
| 3. 窄口 `900×640` 终端抽屉头 `.du-term-header` 溢出裁切按钮 | `.du-term-main: 380px`，`termHeaderScrollOverflow: 240px`，裁切「重启」「停止」「在浏览器中打开」「收起终端抽屉」4 按钮 | `editorTerminal.css` 将 `.du-term-drawer` 改为 `clamp(176px, 28%, 240px) minmax(0, 1fr)`；`TerminalPanel.tsx` 头部标题与动作组支持省略与换行 | `.du-term-main: 444px`，`termHeaderScrollOverflow: 0px`，`headerClippedControls: []`（`80×24`/`120×32` 均 0 裁切，`1280×820` 仍保持 `240px` 侧栏） |
| 4. `CloneDialog` 按 `Esc` 关闭后焦点未归还触发按钮 | `document.activeElement` 跌落 `document.body`（`null`） | `ui/dialogLifecycle.ts` 抽出共享 `readActiveFocusableElement` / `syncControlledDialogFocus`，`CloneDialog.tsx` 移除 `autoFocus` 改为 `useLayoutEffect` 捕获并在关闭/卸载归还焦点 | `focusAfterDialogEsc: "克隆仓库"`（精确归还触发元素） |

### 4.3 票 169 轨道 A 全量 7 项程序化断言结果（Round 2 @ `4269fce6f`）

| 断言项 | 覆盖矩阵 | Round 2 结果 | 量化事实 |
| --- | --- | --- | --- |
| 1. 4 视口 + `1279↔1280` 往返 + 零横滚与无异常换行 | `900×640`、`1100×760`、`1280×820`（默认/右侧栏/编辑器）与 `1279↔1280` | **PASS** | `1279` 自动收左栏至 `0px`/`hidden`、`1280` 恢复 `280px`、`1279` 再收起、关编辑器恢复；`hOverflow: 0`、`bodyOverflow: 0`、`sbFootOverflow: 0`、`cardChildOverflows: []`、`wrappedButtons: []`、`weirdCjkButtons: []`、`weirdCjkLabels: []` |
| 2. 双主题视觉与第三方同步 | `淡黄 · Custard` & `夜 · Husk` | **PASS** | Token 色值（`#FBF8EC`/`#F3EDD8`/`#29251A` vs `#16140D`/`#1C1912`/`#F0E9D2`）、Monaco 背景、xterm 前景/容器及 `plugin:window|set_theme` IPC 全部核实，21 张 PNG 截图视觉核验完成 |
| 3. 悬浮 `Composer`/`RunBar` 零遮挡 | `900×640`、`1100×760`、`1280×820` | **PASS** | `lastMessage`、`ApprovalCard`（批准/拒绝）与 `RecoveryPanel` 操作按钮零几何重叠且可直接命中 |
| 4. 区域独立滚动 | 侧栏会话、对话流、右侧栏 4 Tab、终端视口 | **PASS** | 滚轮事件下各容器独立滚动，`window.scrollY === 0` |
| 5. 隐藏面板隔离 | 折叠侧栏/编辑器/右侧栏/终端及非活动路由 | **PASS** | 占 `0×0`（`display: none`），80 + 40 次 `Tab` 轮询零焦点泄漏 |
| 6. 终端固定两档网格 | `80×24` & `120×32` | **PASS** | 抽屉限高 `280px <= 45vh`，`.du-term-viewport` 纵横滚动正常，`0px` 头部裁切、`0px` 整窗横滚 |
| 7. 23 条 `QuickOpen >` 命令 + 无障碍与自定义控件 | 23/23 `WORKBENCH_COMMAND_IDS` + 跨页落焦 + `Esc` 回焦 + 4 主页 A11y | **PASS** | 23/23 命令齐全，`Esc` 焦点回到「新建会话」，8 条从 `settings`/`trace` 跨页命令全部真实切页并落焦；工作台(121)/设置(23)/项目页(60)/历史(55) 零无标签按钮，有效 `tablist`/`tab`/`aria-selected`，无纯色状态指示，`Segmented`/`SelectChip`/`CloneDialog` `Esc` 回焦全绿；WebKit 运行期 0 `pageerror`、0 console error/warning、0 未处理 IPC |

---

## 5. 轨道 B — cmux 原生 `.app` 宿主验收（未验证 — 待 cmux 会话执行）

> **阻塞声明（按停止条件 #4 如实披露）**：当前 Herdr 编排会话**未挂载 `mcp__cmux-cua__*` MCP 工具**，无法在此会话中驱动真实 macOS 原生窗口。因此轨道 B 全部 6 组原生场景严格标记为 **`未验证（受阻：当前 Herdr 会话未挂载 mcp__cmux-cua__*）`**，绝不以 WebKit 桩证据冒充原生宿主验证。

### 5.1 预构建与 Ad-Hoc Deep-Seal 产物清单（已就绪）

已在候选产品提交 `4269fce6f`（合并 WebKit 夹具提交 `b93b55ee6`，对 `4269fce6f` 的产品代码 diff 为空）上经 `scripts/agent-checks/heavy.sh` 完成真实 macOS debug `.app` 构建、Tier A 资源预排与验证，并执行 ad-hoc deep-seal：

- **`.app` 路径与体积**：`/Users/nineofour/Durio-desktop/target/debug/bundle/macos/durio.app`（`600,948 KiB`，约 `589.68 MiB`）
- **签名口径**：ad-hoc deep-sealed debug（`codesign --force --deep --sign -`，`codesign --verify --deep --strict --verbose=4` 退出 `0`：`valid on disk`、`satisfies its Designated Requirement`；**明确声明：非 Tier A Apple Development 签名与公证**）
- **核心库／协议版本**：`SCHEMA_VERSION = 58`、`PROTOCOL_VERSION = 14`

| 随包二进制 / 入口 | 字节数 | SHA-256 |
| --- | --- | --- |
| `Contents/MacOS/durio-desktop` | `104,552,576` | `7f4df3c7b6e7334cbf94aa3f85c71e5510904eff24396212b83d8b52fc7fc44b` |
| `Contents/MacOS/durio-supervisor` | `4,921,696` | `d7621166c3bbdba16f4eb6d561d4cb6fe77f5078d974ceaf503f699b9e06b19f` |
| `Contents/Resources/durio/gateway/dist/main.mjs` | `12,129,410` | `dc36835c685f9a6430df497387c43c160a30071830275f8022a76244227a8f33` |
| `Contents/Helpers/node` | `146,471,056` | `de3c6e171868fd2ad3e6fab731f050536f0c59909b10f4ca872be44674af0a36` |

### 5.2 cmux 交接工具包与校验和（`~/Durio-artifacts/ui-shell-161/native/`）

隔离环境与夹具已由 `tools/setup-fixtures.sh --reset-home` 初始化完成（`/private/tmp/durio-161-native`，短链 `/tmp/d161`，隔离 `HOME=/tmp/d161/home`，`run/supervisor.sock` 路径 84 字节 `< macOS SUN_LEN 104`；当前零残留 `durio-desktop`/`durio-supervisor`/`fake-upstream` 进程）：

| 交接文件 | 路径 | SHA-256 |
| --- | --- | --- |
| 任务执行单 | `~/Durio-artifacts/ui-shell-161/native/BRIEF.md` | `2f3554f628ae3a498e867e4fa13e8383420da504e1bfd6d896b9907cd14164c3` |
| 构建清单 | `~/Durio-artifacts/ui-shell-161/native/BUILD.json` | `2b5ba7385e832fb5d94e78727f27a7055243bae7b95b5ae2df5d71248de63136` |
| 夹具基线校验（12 项） | `~/Durio-artifacts/ui-shell-161/native/repos-before.sha256` | `05f5393eae7287acab0f6504d209234dbc69067cbb7956a38f5fa2772f346404` |
| 隔离启动脚本 | `~/Durio-artifacts/ui-shell-161/native/tools/launch.sh` | `78705c877ea3720d1e74ff662dc64f3af36d8d1e95d7b645927abf5bbc933968` |
| 夹具重置脚本 | `~/Durio-artifacts/ui-shell-161/native/tools/setup-fixtures.sh` | `11ca263b1075a38f82633277968bb0f03414e21fd871ebd1a2f88a5dbe9ee42e` |
| 回环假上游脚本 | `~/Durio-artifacts/ui-shell-161/native/tools/start-fake-upstream.sh` | `582cb71b724dae6687777821809f304215b24c4e5bf52a116b662996e9a3a03b` |
| 工具包总清单 | `~/Durio-artifacts/ui-shell-161/native/kit-sha256.txt` | `8e43b7f10d405fb5ddd0b93d0d1c92ad0807412c67d91016b845c79818a37446` |

### 5.3 票 169 轨道 B 六组原生场景状态表

| 原生场景 | 票 169 验收要点 | 当前状态 |
| --- | --- | --- |
| S1 Overlay 顶栏与窗口 | 三颗原生红绿灯完整避让不遮挡按钮、仅空白区可拖动、按钮点击不误拖、Row 2 横幅不顶歪红绿灯 | **未验证（待 cmux 会话执行）** |
| S2 双反色主题与第三方配色 | 系统浅 + 应用暗（Husk）与系统暗 + 应用浅（Custard）下原生窗口、WebView、Monaco（含 Diff）与 xterm 视觉统一 | **未验证（待 cmux 会话执行）** |
| S3 启动、损坏三选一恢复与退出协调 | 启动阻塞、核心库损坏三选一恢复（`StartupRecoveryPanel`）、诊断导出（`DiagnosticsExport`）与 `QuitPanel` 在无工作台/折叠态完整可用 | **未验证（待 cmux 会话执行）** |
| S4 隐藏编辑器 `HostGateDialog` | 编辑器折叠状态下触发 `durio-fake:gated-write`，`HostGateDialog` 立即可见可聚焦并完成写入 | **未验证（待 cmux 会话执行）** |
| S5 切页保活（终端 + Monaco） | 后台终端持续输出期间跨页切换并折叠/展开抽屉无丢行无重复；Monaco 跨页保留未保存草稿、撤销栈与选区 | **未验证（待 cmux 会话执行）** |
| S6 历史 → Run → Trace → 改动／验证 | 历史搜索跨项目直达目标 Run → 独立追踪页 `projectId + workspaceFilter` 清理作用域 → 右侧栏「改动（仓库未提交 Git）」与「验证（Task 作用域）」 | **未验证（待 cmux 会话执行）** |

### 5.4 在 cmux 会话中执行轨道 B 的交接步骤

1. 在挂载了 `mcp__cmux-cua__*` 的 cmux 会话中，打开并严格按照 `~/Durio-artifacts/ui-shell-161/native/BRIEF.md` 执行；
2. 先运行 `BRIEF.md` 中的 Preflight 命令，核对 `int/desktop-ui-shell-161`、`4269fce6f` 为 `HEAD` 祖先且产品代码 diff 为空、`codesign --verify --deep --strict` 退出 `0`、4 份二进制 SHA-256 与 `BUILD.json` 一致；
3. 按顺序执行 `S0 → S1 → S2 → S3 → S4 → S5 → S6 → S7`，并在 `~/Durio-artifacts/ui-shell-161/native/` 产出 `RESULT.md`、`DONE.md` 与 `evidence-sha256.txt`；
4. 完成后回到调度会话补充本报告第 5 节与票 `169` 的原生结论，再提请用户整批接受并决定是否合入 `main`。
