# 169：Playwright WebKit 多视口布局回归与 cmux 原生验收

ID: 169
Type: task
Status: ready-for-agent
State: open（已实现于 int/desktop-ui-shell-161，待用户接受）
Assignee: none
Blocked by: 168
Parent: 161
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-04 产品候选 464d03847 已完成 S5 双因根修与双轴复审 R2 0 findings、Track A Playwright WebKit R3 10/10 PASS 与 Track B cmux 原生三轮组合覆盖 S0–S7 全通过；全量 pnpm check exit 0 共 2,791 通过／0 失败／26 ignored；保持 open 待用户接受；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: 171db2df6
Updated: 2026-12-04（Track A WebKit R3 10/10 PASS 与 Track B cmux 原生 Round 1+2+3 组合全通过 @ 464d03847，保持 open 待用户接受）

父规格：[161：桌面前端 UI 壳层与设计稿对齐](161-desktop-ui-shell-alignment.md)（Wave 6，最终质量与视觉/交互验收闭环）。依据：[一轮原型](../prototypes/20-workbench-interaction/README.md)、[二轮原型](../prototypes/28-workbench-interaction/README.md)、[测试约定](../../../docs/agents/testing.md)、[子代理编排](../../../docs/agents/orchestration.md)、[本地环境](../../../docs/agents/environment.md) 与 [票 79](79-review-narrow-layout.md)／[票 85](85-composer-narrow-buttons.md) 的 WebKit 布局验收范式。

## What to build

在全部壳层实现票（`162`–`168`）集成完成后，对桌面前端 UI 壳层执行双轨客观验收并闭环所有经证据证实的回归缺陷：① 编写并固化 **Playwright WebKit 多视口、断点往返与双主题几何／无障碍自动化回归夹具**（严格使用 WebKit 引擎贴合 WKWebView）；② 在 **cmux** 中针对真实构建出的 macOS `.app` bundle 执行**原生桌面视觉与核心交互端到端验收**；③ 留存结构化交付验收报告（WebKit 桩证据与原生宿主结果严格分开登记，大尺寸截图／原始资产落盘 `~/Durio-artifacts/` 并记录 SHA-256，不把大文件提交进仓库），并在最终候选 SHA 上以完整 `pnpm check` exit 0 收口。

## Blocked by

- [168：右侧栏 4 Tab、唯一 Verification 与 23 条命令全量接线](168-right-panel-tabs-single-verification-and-commands.md)

## Scope & Implementation Contracts

- **轨道 A — Playwright WebKit 布局、主题与无障碍回归夹具（绝不用 Chromium 替代）**：
  - 覆盖 4 组关键视口与断点切换：`900×640`（最小窗口）、`1100×760`（既有窗口基线）、`1280×820`（新默认／原型基准）以及 `1279px ↔ 1280px` 断点往返（验证窄口自动收左栏及拉宽后恢复用户展开意图）。
  - 覆盖双主题：`淡黄 · Custard`（亮）与 `夜 · Husk`（暗），同时输出对比截图用于对照原型 20／28 核验视觉层次、留白与边界。
  - 必须包含程序化几何与交互断言（非纯肉眼看图）：
    1. 整窗零横滚（`document.documentElement.scrollWidth <= document.documentElement.clientWidth`），关键按钮单行不异常换行、CJK 文案无异常断行；
    2. 底部悬浮 `Composer`／`RunBar` 与对话流最后一条消息、内联审批按钮和恢复操作的 `getBoundingClientRect()` 无重叠遮挡；
    3. 左侧会话子区、对话主流、右侧栏 4 Tab 与底部终端各自独立滚动互不抢滚；
    4. 隐藏的面板不占用布局宽度且不在键盘 Tab 焦点序列内；
    5. 终端固定两档（`80×24`／`120×32`）在限高抽屉内可完整滚看；
    6. 核对全部 23 条 `QuickOpen >` 命令映射，并抽查复杂目标（`git.focusCommitBox`、`panel.focusReplace`、`panel.dataManagement`、`project.viewArchived` 等）从非目标页触发、正确展开并真实落焦、`Esc` 焦点归还触发元素；
    7. 核查无障碍语义：图标按钮、分段控件、Tab、弹窗均具可读中文 `aria-label` 与标准 ARIA 角色，状态指示不只靠颜色表达；任何替换原 `<select>` 的自定义控件须实测方向键、`Enter`、`Esc`、焦点归还与 AX 状态。
- **轨道 B — cmux 真实 Tauri Bundle 原生界面验收**：
  - 遵循 `docs/agents/orchestration.md` 与 `docs/agents/environment.md`（独立原生验收执行者角色、短路径隔离 `HOME` 保证 `supervisor.sock < 104` 字节、`open -n --env HOME=... durio.app` 启动、AX 查询用 `include_screenshot: false` 配 `query`／`max_depth: 3`，关键画面用 `screenshot_out_file` 留档核验）：
    1. **Overlay 顶栏与窗口**：实测 macOS 三颗原生红绿灯完整避让不遮挡按钮，顶栏空白区可拖动窗口、按钮区点击不误拖；`DevelopmentBanner`／`StoreCorruptionBanner` 位于顶栏下方不顶歪红绿灯；
    2. **双反色主题与第三方配色**：验证「系统浅＋应用暗（Husk）」与「系统暗＋应用浅（Custard）」下原生窗口外观、WebView、Monaco（含 Diff）与 xterm 视觉统一；
    3. **启动与损坏恢复**：验证启动中／启动阻止／核心库损坏三选一恢复／诊断导出与原生退出协调（`QuitPanel`）在无工作台或折叠态下完整可用；
    4. **隐藏编辑器触发宿主写入门禁**：在编辑器分栏折叠状态下触发宿主写入门禁，核实 `HostGateDialog` 立即可见、可聚焦并能正常回答完成写入；
    5. **切页保活（终端＋Monaco）**：后台终端持续输出期间在工作台／设置／追踪／项目页间切换并折叠/展开抽屉，核实输出无丢失、无重复；Monaco 切页返回后未保存缓冲草稿、撤销栈与选区完整保留；
    6. **历史 → Run → Trace → 改动／验证全链路**：从历史搜索跨项目直达目标 Run，进入独立追踪页核对 `projectId + workspaceFilter` 清理作用域，切回工作台右侧栏核对「改动 → 仓库未提交 Git」操作与「验证」Task 作用域正确。
- **缺陷闭环、证据归档与最终门禁**：
  - 所有经 WebKit 或 cmux 发现的布局／焦点／交互缺陷须就地修复（仍严格守住零 Rust 逻辑／零 Protocol／零 Schema／零改 51 `*View.ts` 硬边界），修复后走复测闭环；
  - 验收交付报告落盘 `.scratch/durio-macos-v1/deliveries/161-desktop-ui-shell/`（WebKit 桩证据与原生宿主结果严格分栏，原生未覆盖项如实标「未验证」，绝不混为一谈）；大尺寸截图与原始日志存于 `~/Durio-artifacts/` 并附 SHA-256 清单（遵守 pre-commit 单文件 `≤ 10 MiB` 约束）；
  - 在最终候选产品 SHA 上经 `scripts/agent-checks/heavy.sh` 运行完整 `pnpm check` exit 0，记录完整通过计数与 `git diff main...HEAD` 边界审计结果。

## Acceptance Criteria

- [x] Playwright WebKit 夹具覆盖 `900×640`、`1100×760`、`1280×820`、`1279↔1280` 往返与 Custard／Husk 双主题，全部几何、非遮挡、滚动隔离、隐藏面板隔离、终端滚看、23 条命令跨页落焦／`Esc` 回焦、无障碍语义与 S5 流式终端保活／`durio-edit-history` 撤销重做断言全绿（Round 3 10/10 PASS @ `464d03847`）。
- [x] 真实 macOS `.app` bundle 在 cmux 中完成上述 6 组原生场景验证并留存候选 SHA、AX 树摘录、关键截图与必要宿主回读证据（大文件存 `~/Durio-artifacts/` 附 SHA-256），WebKit 桩证据与原生结果严格分栏记录、任何未测项如实标注未验证（Round 1 @ `4269fce6f` `native/` 209/209 覆盖 S0/S1 主路径/S2/S4/S6 部分；Round 2 @ `464d03847` `native-r2/` 121/121 覆盖 R2-S0 与 R2-S5 终端流式保活 + Monaco `⌘Z`/`⇧⌘Z` + `⌘F`/Composer 撤销全通过；Round 3 @ 同预构建 `464d03847` `native-r3/` 90/90 覆盖 R3-S3 隔离诊断导出 + R3-S6 同项目双工作目录 2/1/1 筛选 + R3-S7 干净退出全通过；工作台 Row 2 横幅未原生触发及 R3-S6 切筛选右侧详情留存旧选中项两处观察已透明披露于交付报告）。
- [x] 边界审计确认：`crates/`、`packages/`、`apps/desktop/src/monacoBinding.ts` 与既有 51 个 `*View.ts` 相对 `main`（`171db2df6`）零业务改动，`apps/desktop/package.json` 零新增 runtime 依赖；`apps/desktop/src-tauri/src/` 仅包含经用户局部授权用于 S5 `Edit -> Undo/Redo` 菜单根修的 `native_menu.rs` 与 `main.rs` 3 行接入。
- [x] 最终候选产品 SHA 通过完整 `pnpm check` exit 0，既有 **2,680 条通过用例**与 `26 ignored` 零回退、零删除。

## Comments

- 2026-12-02：从[父规格 161](161-desktop-ui-shell-alignment.md)拆出（Wave 6，Blocked by `168`），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。未修改产品代码、未推送、未写 GitHub。
- 2026-12-03，Wave 6 双轨验收状态更新（详见[交付与双轨验收报告](../deliveries/161-desktop-ui-shell/README.md)）：
  - **轨道 A（Playwright WebKit 桩证据）— PASS（9/9 通过、0 缺陷）**：
    - Round 1 RED（`d1dfba99f`，`.scratch/checks/169/webkit-acceptance/`，`~/Durio-artifacts/ui-shell-161/webkit/sha256.txt` SHA-256 `dea7111aa9cb44cf71f6e6dcb36a789215ae3cf26b9d0863748fc23990678d48`）：检出 4 项真实缺陷（侧栏底栏 `.du-tree-foot` 溢出 22px、`900×640` + 右侧栏 `FloatingRunBar`/`SelectChip` 溢出、`900×640` `.du-term-header` 裁切 4 按钮、`CloneDialog` `Esc` 未回焦）。
    - 缺陷修复与独立复审：`fix/169-webkit-defects`（`5be10ab25`、`8a34f62f6`，并入 `int/desktop-ui-shell-161` @ `4269fce6f`）按 TDD 闭环全部 4 项缺陷（`.scratch/checks/169-webkit-fix/`，`crapper <= 6.1`、`dryer` 0 重复、`mutator` 11/11 全杀），获 Round 2 双轴复审 0 findings（`review-169-spec` #47 = 0、`review-169-std` #49 = 0）。
    - Round 2 GREEN（`4269fce6f`，`.scratch/checks/169/webkit-acceptance-r2/`，`~/Durio-artifacts/ui-shell-161/webkit-r2/sha256.txt` SHA-256 `b5b2af2c86734e6662c84c6f033c5ffee19512dd68a8e06a99de3c8d1ce41048`）：原样未改夹具复验 9/9 全绿，0 缺陷、0 pageerror/console error/warning/unhandled IPC。夹具与回执经 `ticket/169-webkit-layout-harness`（`a362e937e`）合并入 `int/desktop-ui-shell-161`（`b93b55ee6`，零产品代码差异）。
  - **轨道 B（cmux 原生 `.app` 宿主验收）— 未验证（受阻：当前 Herdr 会话未挂载 `mcp__cmux-cua__*`）**：
    - 已在钉死候选 `4269fce6f` 上构建并 ad-hoc deep-seal 真实 debug `durio.app`（`/Users/nineofour/Durio-desktop/target/debug/bundle/macos/durio.app`，`600,948 KiB`，`codesign --verify --deep --strict --verbose=4` 退出 0，**非 Tier A Apple Development**；`durio-desktop` SHA-256 `7f4df3c7b6e7334cbf94aa3f85c71e5510904eff24396212b83d8b52fc7fc44b`）。
    - 已在 `~/Durio-artifacts/ui-shell-161/native/` 备妥 `BUILD.json`、`BRIEF.md`（覆盖全部 6 组原生场景 S1–S6 + S0/S7）、`repos-before.sha256`、`tools/{setup-fixtures,start-fake-upstream,launch}.sh` 与 `kit-sha256.txt`（SHA-256 `8e43b7f10d405fb5ddd0b93d0d1c92ad0807412c67d91016b845c79818a37446`），隔离路径 `/private/tmp/durio-161-native`（短链 `/tmp/d161`，`supervisor.sock` 84 字节）。
    - 全部 6 组原生场景保持未勾选与「未验证（待 cmux 会话执行）」。
  - **门禁与状态**：完整 `pnpm check` exit 0（**2,777 通过** [Desktop TS 943、Gateway TS 65、Fixtures 155、Rust workspace 1,614]／0 失败／26 ignored），累计受禁边界 diff 为空。保持 `Status: ready-for-agent`、`State: open`，待 Track B cmux 执行与用户接受；未推送、未写 GitHub。
- 2026-12-03（后续），Track B Round 1 实测复盘、S5 根修与 Track A Round 3 状态更新（详见[交付与双轨验收报告](../deliveries/161-desktop-ui-shell/README.md)）：
  - **轨道 B Round 1（旧构建 `4269fce6f`）— FAIL**：已在 cmux 真实原生宿主完成首轮执行，证据完好保留于 `~/Durio-artifacts/ui-shell-161/native/`（`RESULT.md`、`evidence-sha256.txt` 共 **209 项**，清单 SHA-256 `6b32f2496d1538262a47b34180bd155712c78cc01b700ae66dd3749272fd1750`）。S0、S1 主路径、S2、S4 通过；S5 失败（终端视口空白 + Monaco 首次 `⌘Z` 未撤销）；S3 隔离诊断导出文件与 S6 同项目双工作目录筛选受阻；S7 正常退出收尾通过。
  - **S5 两项失败双重复现定位与根修闭环（最新产品候选 `464d03847`）**：
    - （a）S5 终端空白系 cmux 验收期间 `durio.app` 窗口完全遮挡导致 `WKWebView` 挂起 `rAF` 所致，前端在 `TerminalPanel.tsx` + `terminalLifecycle.ts` 补齐 `visibilitychange -> visible` 防御性刷新（不破坏单实例保活与延迟 `term.open()`）；
    - （b）S5 Monaco `⌘Z` 未撤销系既有 macOS Tauri 默认 `Edit -> Undo` 菜单拦截所致，经用户局部授权在 `apps/desktop/src-tauri/src/native_menu.rs`（+ `main.rs` 3 行接入）与 `apps/desktop/src/editor/editHistoryMenu.ts` 根修（`fix/169-native-s5` → `52e9a7e09`；审查整改 `fix/169-native-s5-review` → `464d03847`），通过双轴复审 Round 2（`review-169-s5-r2-std` #67 = 0 findings、`review-169-s5-r2-spec` #68 = 0 findings），`pnpm check` exit 0（0 失败）。
  - **轨道 A Playwright WebKit Round 3（`464d03847`）— PASS（10/10 通过、0 缺陷）**：新增第 10 组 S5 流式终端保活 + `durio-edit-history` 撤销／重做／Find Widget 回落／xterm 拦截回归，实测 10/10 全绿（`0` pageerror / console error / warning / unhandled IPC）。回执 `.scratch/checks/169/webkit-acceptance-r3/`（`verdict: "PASS"`）经 `ticket/169-webkit-s5-r3`（`67ef17da8`）以 `--no-ff` 合入 `int/desktop-ui-shell-161`（`98c21f0e1`，`git diff 464d03847 98c21f0e1 -- apps packages crates scripts` 为空）；产物归档 `~/Durio-artifacts/ui-shell-161/webkit-r3/`（25 项，`sha256.txt` SHA-256 `5c8c0ad4cfa192757b6473928c614013553fac927ab946fb67836ee963733703`）。
  - **轨道 B Round 2（新构建 `464d03847`，目录 `~/Durio-artifacts/ui-shell-161/native-r2/`）— BLOCKED（R2-S0 与 R2-S5 全项 PASS，R2-S3 因任务单未删活跃 WAL 掩盖损坏而暂停）**：`evidence-sha256.txt` **121/121 OK**（清单 SHA-256 `e6f3c9f4ff9d8835d58414836e40dbdce322190dc3fe41b788dd5025129f2d1d`）。前置非遮挡窗口下 40 行流式终端保活 `001`–`040` + `TERM_KEEPALIVE_DONE` 零丢行零重复；Monaco 切页后 `⌘Z` 撤销回干净态且脏点消失、`⇧⌘Z` 完整重做；`⌘F` 查找框与 Composer 原生撤销及 `⌘Q` → `QuitPanel` 均实机通过。
- 2026-12-04，Track B Round 3 收口通过，双轨验收全闭环（详见[交付与双轨验收报告](../deliveries/161-desktop-ui-shell/README.md)）：
  - **轨道 B Round 3（同一预构建 `464d03847`／`5afa003db`，零重构建，目录 `~/Durio-artifacts/ui-shell-161/native-r3/`）— PASS**：`evidence-sha256.txt` **90/90 OK**（清单 SHA-256 `118cd95d8252beea6765749e8900d246695fd580d99e1caa92d5cdae64d0f7db`）。
    - **R3-S3 PASS**：备份 `core.db`/`-wal`/`-shm` 后删除活跃 WAL/SHM 并覆写 `core.db`，只读 SQLite 预检返回 exit 1（`file is not a database`）；启动进入居中恢复壳层，经原生保存面板导出 `/private/tmp/durio-161-native-r3/diag-export/durio-diagnostics.jsonl`（3,307 B，9 行逐行合法 JSON），还原核心库后 `quick_check=ok`、Schema 58。
    - **R3-S6 PASS**：`repo-alpha` + `repo-alpha-ws2` 同项目双工作目录各完成一条假上游 Run，独立追踪页按「全部工作目录」/ `repo-alpha` / `repo-alpha-ws2` 分别精确显示 2 / 1 / 1 条与对应作用域（透明记录：切到 `repo-alpha` 时右侧详情仍显示先前选中的 `repo-alpha-ws2` 上下文，直至点选列表其他 Run）。
    - **R3-S7 PASS**：经 `QuitPanel` 干净退出、零残留进程与 socket、`exit.marker` 0 字节、`host.log` 正常关停、12/12 夹具一致、受跟踪 Git 状态干净、共享锁空闲。
  - **历史证据与状态**：Round 1（209/209）、Round 2（121/121）、Round 3（90/90）与 WebKit R3（25/25）四份清单均独立复核全通；完整 `pnpm check` exit 0（**2,791 通过** [Desktop TS 951、Gateway TS 65、Fixtures 155、Rust workspace 1,620]／0 失败／26 ignored）。保持 `Status: ready-for-agent`、`State: open（已实现于 int/desktop-ui-shell-161，待用户接受）`；`main` 未改动，未推送、未写 GitHub。
