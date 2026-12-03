# 163：macOS Overlay 满屏壳层、五页路由与常驻门禁

ID: 163
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-12-04 用户接受）
Assignee: none
Blocked by: 162
Parent: 161
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-04 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: 171db2df6
Updated: 2026-12-04（用户接受并快进合入 main）

父规格：[161：桌面前端 UI 壳层与设计稿对齐](161-desktop-ui-shell-alignment.md)（Wave 2；唯一允许修改 `tauri.conf.json` 与 `capabilities/default.json` 的票，零 Rust 代码改动）。依据：[一轮原型](../prototypes/20-workbench-interaction/README.md)、[二轮原型](../prototypes/28-workbench-interaction/README.md)、[票 20 Answer](20-workbench-prototype.md#answer)、[票 28 Answer](28-workbench-prototype-round-2.md#answer) 与 [CODING_STANDARDS.md](../../../CODING_STANDARDS.md)。

## What to build

将桌面窗口升级为对齐原型 20 的 macOS Overlay 一体化满屏壳层：通过仅修改 `tauri.conf.json` 与 `capabilities/default.json` 启用 `titleBarStyle: "Overlay"`、`hiddenTitle: true`、默认 `1280×820`／最小 `900×640` 尺寸与最小窗口拖拽／主题权限；在 `apps/desktop/src/shell/` 建立三行垂直满屏壳层骨架（Row 1 固定 `52px` TitleBar＋红绿灯避让＋空白拖动；Row 2 全宽 `DevelopmentBanner`／`StoreCorruptionBanner` 独立通知槽；Row 3 满屏主区）、五页壳层路由（`workbench | settings | trace | project | history`）及对冻结 `workbenchCommandView.ts` 的显式兼容投影、响应式多栏互斥与用户展开意图记忆，并将 `HostGateDialog`、`CloseDialog`、`QuitPanel` 与启动恢复流提升至常驻可见壳层，确保折叠编辑器或切页时任何阻塞门禁绝不被隐藏；同时在过渡期内保持既有业务能力全部有可达入口、不出现空页。

## Blocked by

- [162：Durio UI 原语库、图标、Tokens 与三态主题底座](162-ui-primitives-tokens-and-theme-foundation.md)

## Scope & Implementation Contracts

- **窗口与权限配置（严格仅改 2 份 JSON，零 Rust 代码变更）**：
  - 修改 `apps/desktop/src-tauri/tauri.conf.json`：`main` 窗口设 `"width": 1280, "height": 820, "minWidth": 900, "minHeight": 640, "titleBarStyle": "Overlay", "hiddenTitle": true`（`main.rs:1749` 的正常窗与 `diagnostics_only` 窗均复用 `from_config`，保留现有 `syncWindowTitle()` 同步系统窗口标题）。
  - 修改 `apps/desktop/src-tauri/capabilities/default.json`：为 `main` 窗口增补 `"core:window:allow-start-dragging"` 与 `"core:window:allow-set-theme"`（保留 `"core:default"`、`"core:window:allow-set-title"`），同时在票 162 的主题控制器中正式激活原生窗口主题同步。
- **三行满屏壳层布局与 Overlay 顶栏（`apps/desktop/src/shell/`）**：
  - 根容器改为 `h-screen w-screen overflow-hidden flex flex-col bg-base text-body`，彻底替代 `App.tsx` 的 `max-w-6xl mx-auto p-8` 文档流。
  - **Row 1 — 固定 `52px` TitleBar**：左侧预留实机可完整容纳 macOS 三颗红绿灯的水平安全避让区（不自绘假红绿灯），紧接侧栏展开/收起按钮与当前视图／项目／会话标题；右侧提供真实工作台操作按钮（新会话、搜索/历史、切换终端抽屉、切换编辑器分栏、切换右侧栏、快捷打开设置）；仅顶栏空白区挂 `data-tauri-drag-region`，所有按钮、输入和可点击芯片显式禁止拖拽干扰点击。
  - **Row 2 — 独立全宽通知槽**：位于 `52px` TitleBar 之下、主区之上，承接 `DevelopmentBanner`（仍严格限 `import.meta.env.DEV`）与 `StoreCorruptionBanner`（跨全部五页常驻可见，含运行时损坏提示与重启恢复入口），绝不挤压或顶歪红绿灯。
  - **Row 3 — 满屏主区（`flex-1 min-h-0 overflow-hidden`）**：承接五页路由视图槽位；启动中、启动阻止、`StartupRecoveryPanel`（三选一恢复）与 `DiagnosticsExport` 在工作台未创建时同样在该主区满屏居中完整可操作。
- **五页路由、槽位契约与冻结 `workbenchCommandView.ts`**：
  - 独立实现壳层状态机（纯 TS 可测，如 `apps/desktop/src/shell/shellState.ts`）：
    - 维护五值路由 `ShellRoute = 'workbench' | 'settings' | 'trace' | 'project' | 'history'` 与当前设置分组 `SettingsSectionId`；
    - 维护面板状态与用户展开意图：默认启动态为 `sidebarOpen: true`、`editorOpen: false`、`rightPanelOpen: false`、`rightPanelTab: 'changes'`、`terminalOpen: false`；
    - **响应式互斥规则（本轮不做拖拽分隔条）**：编辑器分栏与右侧栏共用右侧主槽位、默认互斥；视口宽度 `< 1280px` 时展开编辑器分栏自动临时收起左侧栏，视口 `≥ 1280px` 时允许左侧栏＋对话＋文件树＋编辑器共存；在 `900px` 窄口下支持文件树独立折叠/临时展开；记录用户展开意图，视口拉宽或退出编辑器分栏后恢复原意图；隐藏的面板必须从布局与键盘焦点序列中完全移出。
    - 确立统一命令导航与单次聚焦请求契约（`route -> reveal pane/tab -> consume seq on visible DOM -> focus`），供后续 Wave 3–5 与 `App.tsx` 消费。
  - **零修改 `workbenchCommandView.ts`**：仅在构造 `WorkbenchCommandContext` 的纯桥接函数中将 `settings | trace` 显式映射为 `'workbench'`；壳层的可见性判断、标题显示与焦点调度绝不读取该兼容投影。
- **常驻全局门禁与过渡期零空页约束**：
  - 将 `HostGateDialog` 与 `CloseDialog` 从 `EditorPanel.tsx:174` 提升到常驻可见壳层（或门禁到达时先自动揭示对应编辑器并落焦），与 `QuitPanel`（原生 `<dialog>`）及 `QuickOpenDialog`/`CloneDialog` 共同处于不被折叠工作台面板掩盖的顶层；保留全部选项与结果回写。
  - 在 Wave 3–5 尚未迁移完毕前，壳层槽位须直接承接既有面板（设置／追踪／项目页／历史搜索／工作台各栏均有真实可操作内容，严禁在过渡合入点留白页或断开既有入口）。

## Acceptance Criteria

- [x] `apps/desktop/src-tauri/src/` 零代码改动；仅 `tauri.conf.json`（Overlay、`hiddenTitle`、`1280×820`、`900×640`）与 `capabilities/default.json`（`allow-start-dragging`、`allow-set-theme`）按规格更新；既有 51 个 `*View.ts` 零改动。
- [x] 新增壳层状态机纯 TS 单测覆盖：默认展开态、右侧栏与编辑器互斥、`< 1280px` 自动收左栏及 `1279→1280` 恢复用户原意图、五页路由与 `settings`/`trace` 下的 `WorkbenchCommandContext` 兼容投影、以及命令导航单次聚焦序列消费。
- [x] 编辑器折叠或处于 `settings`/`trace`/`project`/`history` 路由时，触发宿主写入门禁（`HostGateDialog`）、关闭脏标签确认（`CloseDialog`）、`StoreCorruptionBanner` 与 `QuitPanel` 均可见且可交互，无卡死。
- [x] 启动中、启动阻止、`StartupRecoveryPanel` 三选一恢复与 `DiagnosticsExport` 在工作台未创建时完整可操作；`DevelopmentBanner` 仅在 `DEV` 显示且位于 TitleBar 之下不顶歪红绿灯。
- [x] 本票合入后全部既有 P1/P2 功能均仍可达（零空页），完整 `pnpm check` exit 0，既有 2,680 条用例零回退。

## Comments

- 2026-12-02：从[父规格 161](161-desktop-ui-shell-alignment.md)拆出（Wave 2，Blocked by `162`），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。未修改产品代码、未推送、未写 GitHub。
- 2026-12-03，Wave 2 实现与合并（分支 `ticket/163-overlay-shell-routing-gates` @ `e0ca043a5` [有序提交 `fc9302b9c`／`93758bc90`／`e0ca043a5`]，合并提交 `1a0b74397`，零 Rust／协议／Schema／runtime 依赖改动，待用户接受）：按规格仅更新 `tauri.conf.json`（Overlay、`hiddenTitle`、`1280×820`、`900×640`）与 `capabilities/default.json`（`allow-start-dragging`、`allow-set-theme`）；在 `apps/desktop/src/shell/` 落地纯 TS 壳层状态机、五页路由与 `workbenchCommandView.ts` 显式兼容投影、单次聚焦调度、三行满屏 Overlay 壳层及 `TitleBar`／`GlobalBanners`；将 `EditorGlobalGates`（`HostGateDialog`＋`CloseDialog`）提升至常驻顶层并保留全部既有 P1/P2 可达入口与启动恢复流。证据目录 `.scratch/checks/163/`：`red-shell-state/receipt.json`、`red-shell-config/receipt.json`、`green-shell-state/receipt.json`、`green-shell-state-post-format/receipt.json`、`green-shell-config-post-format/receipt.json`、手动箭头函数变异比对 `report-mutant-route-title.json`（`KILLED`）与 `report-mutant-toggle-editor.json`（初轮 `SURVIVED`）→ 补测后 `report-mutant-toggle-editor-v2.json`（`KILLED`）。质量度量：`crapper --threshold 10` 全过（`shellState.ts` 24/24 函数 100.0% 覆盖，最高 CRAP 7.0）；`dryer --threshold 0.8` 报 0 处重复；`mutator --timeout-factor 3` 在 `shellState.ts` 击杀 100/102（98.0%，仅余 2 处非空字面量联合上的严格等价 `?? -> ||` 变异）＋ 2/2 手动箭头函数变异经 `pnpm check:evidence compare` 验证 `KILLED`。`int/desktop-ui-shell-161` 合并树与 `e0ca043a5` 零差异，受禁边界 diff 为空（`apps/desktop/src-tauri/` 仅改动 `tauri.conf.json` 与 `capabilities/default.json`），完整 `pnpm check` exit 0（**2,702 通过** [Desktop TS 868、Gateway TS 65、Fixtures 155、Rust workspace 1,614]／0 失败／26 ignored）。保持 `Status: ready-for-agent`、`State: open（已实现于 int/desktop-ui-shell-161，待用户接受）`；未推送、未写 GitHub。
- 2026-12-04，本地接受与结案：用户按选项 1 整批接受规格 `161`（`162`–`169`，最终产品候选 `464d03847`），本票正式置为本地 `closed`／`completed` 并随 `int/desktop-ui-shell-161` 快进合入 `main`；未推送、未写 GitHub。
