# 167：独立设置视图、项目页与历史搜索页壳层对齐

ID: 167
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-12-04 用户接受）
Assignee: none
Blocked by: 163
Parent: 161
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-04 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: 171db2df6
Updated: 2026-12-04（用户接受并快进合入 main）

父规格：[161：桌面前端 UI 壳层与设计稿对齐](161-desktop-ui-shell-alignment.md)（Wave 3，与 [164](164-shared-run-host-and-project-session-tree.md)、[166](166-editor-split-terminal-drawer-and-theme-sync.md) 并行；零 Rust／协议／Schema 变更）。依据：[一轮原型](../prototypes/20-workbench-interaction/README.md)（`SettingsNav`、`SettingsSection`、`SettingRow`、`.du-page`）、[二轮原型](../prototypes/28-workbench-interaction/README.md)（只读快捷键、项目危险区、备份恢复与启动诊断）、[规格 141](141-multi-project-and-multi-workspace.md)、[规格 150](150-persistence-p2-closing.md)、[规格 154](154-workbench-p2-closing.md) 与 [GLOSSARY.md](../../../GLOSSARY.md)。

## What to build

彻底收拢原 `App.tsx` 中压在工作台之上的 6 张全局调试卡片（`StartupPanel`、`GatewayPanel`、`ModelServicePanel`＋`PriceBookPanel`、`GlobalInstructionsPanel`、`ToolchainPanel`、`DataManagementPanel`）为对齐原型 20 的**独立设置视图（7 个真实分组，左侧 `SettingsNav`＋右侧 `680px` 内容区）**；同步将独立**项目页（`ProjectPage.tsx`）**与独立**历史搜索页（`HistorySearchPanel.tsx`）**升级至 `.du-page`（`920px` 居中）与 `src/ui/` 原语风格，并在项目页收敛第二套 `VerificationPanel` 实例，仅保留 `#144` 要求的「验证命令」分节跳转入口。

## Blocked by

- [163：macOS Overlay 满屏壳层、五页路由与常驻门禁](163-macos-overlay-shell-routing-and-global-gates.md)

## Scope & Implementation Contracts

- **独立设置视图（`ShellRoute = 'settings'`）**：
  - 布局对齐原型 20：左侧 `SettingsNav`（分组列表＋返回工作台按钮，支持按分组高亮与键盘切换），右侧独立滚动 `680px` 内容区（`SettingsSection` / `SettingRow`），全部分组真实可用、零占位：
    1. **外观（`appearance`）**：三态主题切换（`跟随系统`／`淡黄 · Custard`／`夜 · Husk`），展示当前有效主题并实时触发票 162/166 的 WebView、原生窗口、Monaco 与 xterm 主题切换。
    2. **模型服务与价格表（`modelService`）**：完整承接 `ModelServicePanel`（协议、端点校验、钥匙串凭证状态、停用与轮换反馈）与 `PriceBookPanel`（单价与汇率规则、`PRICE_BOOK_CHANGED` 广播）。
    3. **全局指令（`globalInstructions`）**：完整承接 `GlobalInstructionsPanel`（总开关、正文编辑、UTF-8 32 KiB 上限与 `≈` token 估算、已知秘密拦截与告警横幅；文案明确区分全局指令与项目说明文件／规则文件／工作目录权限规则）。
    4. **工具链（`toolchain`）**：完整承接 `ToolchainPanel`（发现、登记、复检与 `TOOLCHAIN_CHECKED` 广播）。
    5. **数据与备份（`dataManagement`）**：完整承接 `DataManagementPanel`（完整备份包含/排除明示、创建/校验/恢复与撤权账本说明、核心库完整性检查）。
    6. **网关与启动诊断（`diagnostics`）**：完整承接 `GatewayPanel`、`StartupPanel` 与 `DiagnosticsExport`（保留故障详情、进程事实与诊断包导出；阻塞启动恢复仍由票 163 壳层在无工作台时直接全屏承载）。
    7. **快捷键（`shortcuts`）**：只读快捷键清单（遵循原型 28 初版不支持自定义快捷键的决议），条目直接核对现有真实快捷键处理器（`⌘P`、`⌘⇧P`、`⌘S`、`Esc` 等）与 `workbenchCommandView.ts` 注册表，杜绝文案漂移。
  - 原 `panel.modelService`、`panel.toolchain`、`panel.dataManagement`、`panel.globalInstructions` 四个命令入口在设置视图就绪后即刻切入对应设置分组并落焦，确保旧顶层卡片下线前新入口已完全接管。
- **独立项目页（`ShellRoute = 'project'`，保留 `ProjectPage.tsx` 宿主）**：
  - 采用原型 20 `.du-page`（`920px` 居中）＋返回工作台顶栏＋`src/ui/` 原语重排全部既有分节：
    - 项目识别（`watch_project` 与 `resolveProjectWatchStatuses`，守住 `projectIdentificationView.test.ts` 全部正负断言）；
    - 说明文件与规则（全局指令跳转按钮、Workspace 总开关、根说明优先级与单文件开关、`.durio/rules/*.md` 列表与状态、按需说明文件）；
    - 工作目录管理（添加、设为当前目录［守住 `workspaceManagementView.test.ts` 断言］、重新定位、移除）；
    - 危险区（存储占用明细、阻塞资源与项目彻底清除确认流）。
  - **消除双 `VerificationPanel` 实例**：保留 `#144` 要求的 `data-section="verification"`「验证命令」分节卡片与状态引导，移除 `ProjectPage.tsx:457` 直接内嵌的第二个 `<VerificationPanel />`，点击「打开 Verification 面板」直接切回工作台并展开右侧栏唯一 `VerificationPanel` 实例（避免双实例双 watcher 与作用域漂移）。
- **独立历史搜索页（`ShellRoute = 'history'`，保留 `HistorySearchPanel.tsx` 宿主）**：
  - 采用 `.du-page`（`920px` 居中）＋`src/ui/` `SearchField` 与筛选片重排 FTS5 历史检索界面，保留跨项目／当前项目作用域切换、实体筛选片、键盘聚焦请求（`focusSeq`）与命中跳转契约（供票 165 联动定位目标 Run）。

## Acceptance Criteria

- [x] 原 `App.tsx` 顶层 6 张竖排调试卡片全部迁入独立设置视图 7 分组并真实可用（零占位、零功能丢失），`panel.modelService`／`panel.toolchain`／`panel.dataManagement`／`panel.globalInstructions` 切换至对应设置分组且可聚焦。
- [x] 「外观」分组支持三态主题切换并持久化，刷新重开后按偏好首屏生效无闪烁；「快捷键」分组为只读清单且与真实快捷键实现逐条一致。
- [x] `ProjectPage.tsx` 不再挂载第二套 `VerificationPanel`，保留 `data-section="verification"` 分节入口并可一键跳至工作台验证面板；`projectIdentificationView.test.ts` 与 `workspaceManagementView.test.ts` 原样通过。
- [x] `HistorySearchPanel.tsx` 完成 `.du-page` 壳层对齐且保留全部既有 FTS5 检索与键盘聚焦行为。
- [x] 既有 51 个 `*View.ts` 与后端零改动，完整 `pnpm check` exit 0，既有 2,680 条用例零回退。

## Comments

- 2026-12-02：从[父规格 161](161-desktop-ui-shell-alignment.md)拆出（Wave 3，Blocked by `163`，与 `164`/`166` 并行），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。未修改产品代码、未推送、未写 GitHub。
- 2026-12-03，Wave 3 实现、合并与壳层接线（分支 `ticket/167-standalone-settings-project-history` @ `71f09d078` [有序提交 `f0a60a890`／`3434dd98b`／`8220d2b72`／`71f09d078`]，合并提交 `1adc71db5`，Wave 3 统一接线提交 `ba140b9c1`，零后端／协议／Schema／runtime 依赖改动，待用户接受）：新增 `apps/desktop/src/settings/`（7 分组独立 `SettingsView`、`SettingsNav` 键盘导航、只读 `shortcutsData.ts` 真实处理器核对、`SettingsSection`／`SettingRow`、`settings.css`），将 `ProjectPage.tsx`（移除重复 `VerificationPanel` 实例，保留 `data-section="verification"` 跳转入口）、`HistorySearchPanel.tsx`（`.du-page`、`Segmented`、`SearchField`）与 5 个设置子面板对齐 `src/ui/` 原语；在 `App.tsx` 中用 `SettingsView` 替代过渡 `ShellSettingsSlot`、传入含 `GatewayPanel`／`StartupPanel`／`DiagnosticsExport` 兜底的 `diagnosticsSlot`、清理过渡助手并为 `ProjectPage` 与 `HistorySearchPanel` 接入 `onBackToWorkbench` 且移除 `ProjectPage` 已弃用 `editor` 属性。证据目录 `.scratch/checks/167/`：`red-settings-v2/receipt.json`、`red-views/receipt.json`、`green-settings/receipt.json`、`green-settings-final/receipt.json`、`green-views/receipt.json`、`green-views-final/receipt.json`、手动变异 `mutant-nav-arrowdown/receipt.json` 与 `compare-nav-arrowdown-report.json`（`KILLED`，exit 0）。质量度量：`crapper`（纯模块 6 个函数 100.0% 覆盖，最高 CRAP 3.0；`src/settings/` TSX 均 `CC <= 6`）；`dryer --threshold 0.8` 经复用 `ToolchainPanel.Line` 去重后报 0 处重复；`mutator --timeout-factor 3` 击杀 6/6（100.0%）＋手动 TS 对象字面量变异经 `pnpm check:evidence compare` 验证 `KILLED`。`int/desktop-ui-shell-161` 接线后完整 `pnpm check` exit 0（**2,742 通过** [Desktop TS 908、Gateway TS 65、Fixtures 155、Rust workspace 1,614]／0 失败／26 ignored），受禁边界 diff 为空（`apps/desktop/src-tauri/` 仅改动票 163 的 2 份 JSON）。保持 `Status: ready-for-agent`、`State: open（已实现于 int/desktop-ui-shell-161，待用户接受）`；未推送、未写 GitHub。
- 2026-12-04，本地接受与结案：用户按选项 1 整批接受规格 `161`（`162`–`169`，最终产品候选 `464d03847`），本票正式置为本地 `closed`／`completed` 并随 `int/desktop-ui-shell-161` 快进合入 `main`；未推送、未写 GitHub。
