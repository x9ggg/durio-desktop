# 桌面前端 UI 壳层与设计稿对齐

ID: 161
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-12-04 用户接受）
Assignee: none
Blocked by: none
Parent: 01
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-04 用户按选项 1 接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: 171db2df6
Updated: 2026-12-04（用户接受并快进合入 main）

地图：[durio macOS 初版](../map.md)。本票是「桌面前端 UI 壳层与设计稿对齐」专项实施规格，基于 `main`（`171db2df6`，`SCHEMA_VERSION = 58`、`PROTOCOL_VERSION = 14`，工作台 P2 [规格 154](154-workbench-p2-closing.md) 与持久化 P2 [规格 150](150-persistence-p2-closing.md) 均已合入），把当前 `apps/desktop/src/App.tsx` 的竖排调试卡片收拢进设计稿的满屏桌面工作台壳层。视觉与交互基准取自仓库本地现成的[一轮交互原型](../prototypes/20-workbench-interaction/README.md)（`durio-tokens.css`、`durio-bundle.css`、`durio-bundle.js`、`app.js`）与[二轮交互原型](../prototypes/28-workbench-interaction/README.md)（修正与补充），行为与术语依据来自[票 20 Answer](20-workbench-prototype.md#answer)、[票 22 Answer](22-project-workbench.md#answer)、[票 28 Answer](28-workbench-prototype-round-2.md#answer)、[票 40 收口](40-scope-and-acceptance-consolidation.md#answer)、[GLOSSARY.md](../../../GLOSSARY.md)、[CODING_STANDARDS.md](../../../CODING_STANDARDS.md)，以及 2026-12-02 用户确认的 A1–A4 基础边界与 Codex（`gpt-6.2-astra` high）只读源码评审后的最终裁定（Q5–Q10，见 Comments）。前置工作台 P2 与持久化 P2 均已合入 `main`，本票无阻塞。

## Question

在 `main`（`171db2df6`，`SCHEMA_VERSION = 58`、`PROTOCOL_VERSION = 14`，既有自动检查 **2,680 通过** [desktop TS 846、Gateway TS 65、fixtures 155、Rust workspace 1,614]／26 ignored）之上，仅替换桌面前端壳层、组件库与视图组织（严格保留全部 51 个既有 `*View.ts` 纯逻辑模块与 Rust 宿主／协议／Schema，不顺手加新业务功能，不回退任何既有测试），完成与两轮原型的视觉与交互对齐：

1. **视觉原语与双主题底座**：基于既有 `tokens.css`（Custard 淡黄／Husk 夜色）与 Tailwind v4，自建零新 runtime 依赖的 `apps/desktop/src/ui/` Durio 原语库与精简 SVG 图标集；交付纯前端三态主题切换（跟随系统／淡黄 · Custard／夜 · Husk）并同步 Monaco、xterm 与 macOS 原生窗口外观。
2. **满屏桌面壳层与导航**：通过仅修改 `tauri.conf.json` 与 `capabilities/default.json` 启用 macOS `titleBarStyle: "Overlay"` 一体化顶栏（默认 `1280×820`、最小 `900×640`），收拢 `App.tsx` 竖排调试卡片为满屏桌面壳——`TitleBar`、左侧项目/会话融合树、对话主流＋底部悬浮 `RunBar`/`Composer`、右侧可折叠 4 Tab 面板（改动／验证／过程／用量）、分栏文件树/Monaco 编辑器/状态栏、底部可折叠终端抽屉，以及独立设置视图、独立追踪视图、独立项目页与独立历史搜索视图。
3. **无回退交互与双轨验收**：保留全部既有 P1＋P2 业务能力、23 条 `QuickOpen >` 工作台命令、11 项静态源码守卫与跨页状态保活（含隐藏编辑器时的宿主写入门禁可达性、终端延迟 `open` 保活、历史跨项目直达目标 Run 与唯一 Verification 实例），通过完整 `pnpm check`、Playwright WebKit 多视口/双主题几何回归与 cmux 原生桌面验收。

## Answer

本规格落实[票 20](20-workbench-prototype.md#answer)、[票 22](22-project-workbench.md#answer)、[票 28](28-workbench-prototype-round-2.md#answer)既有交互决议、2026-12-02 用户确认的 A1–A4 基础边界，以及与 Codex（`gpt-6.2-astra` high，`durio-ui-astra`）讨论并经源码复核后由调度者最终裁定的 Q5–Q10 架构决议（详见 Comments）。`ready-for-agent` 表示父规格与拆出的 8 张垂直实现子票（[162](162-ui-primitives-tokens-and-theme-foundation.md)–[169](169-webkit-layout-and-cmux-native-shell-acceptance.md)）已明确可供排期与实施，**不表示已批准开始实施或界面对齐已完成**。来源适用顺序为：用户后续明确指示 → 本票 Comments 记录的 2026-12-02 A1–A4 与 Q5–Q10 终审裁定 → 票 20／22／28 的现行 Answer（以[票 40 收口](40-scope-and-acceptance-consolidation.md#answer)为准，原型 28 修订优先于原型 20）→ 本规格正文。

## Problem Statement

在工作台 P2（[规格 154](154-workbench-p2-closing.md)）与持久化 P2（[规格 150](150-persistence-p2-closing.md)）合入后，durio 已经具备完整的底层多项目、多 Workspace、编辑器、文件树、搜索替换、Git、终端、Run/Trace、Verification、克隆、备份恢复与 FTS5 历史检索能力，但桌面前端呈现仍停留在功能验证期的「竖排调试卡片页」：

1. **信息架构与视口失衡**：`apps/desktop/src/App.tsx` 把 `StartupPanel`、`GatewayPanel`、`ModelServicePanel`、`GlobalInstructionsPanel`、`ToolchainPanel`、`DataManagementPanel` 六张全局配置/诊断卡片直接竖排压在 `<Workbench />` 之上，工作台内部又把 `FilesPanel`、`EditorPanel`（固定 `h-[420px]`）、`RunsPanel`（1,642 行混排对话、工具步、审批、Trace 详情与清理导出）、`TerminalPanel`、`ReviewPanel` 与 `VerificationPanel` 竖向堆叠在 `max-w-6xl` 文档流里，需要长距离滚动，无法像真实桌面 IDE/工作台一样满屏协同。
2. **视觉语言与主题未打通**：`tokens.css` 虽已拷贝原型 20 色板，但 `styles.css` 仅桥接了 14 个色值，缺少 `--bg-sidebar`/`--bg-hover`/`--bg-selected`/`--bg-diff-*`/`--shadow-*`/字号阶梯与全部图标原语；应用内无三态主题切换，且 Monaco 写死默认浅色 `vs`、xterm 写死 `bg-black` 与默认 ANSI 配色，与暖羊皮纸 Custard／夜色 Husk 割裂。
3. **跨视图接线存在隐藏缺陷**：`HostGateDialog` 目前嵌套在 `EditorPanel` 内部（`EditorPanel.tsx:174`），一旦编辑器折叠会导致宿主写入门禁不可见而卡死；`TerminalPanel` 在挂载时无条件调用 `term.open(container)`（`TerminalPanel.tsx:439`），在折叠/隐藏容器里违背 xterm 可见性契约；`ProjectPage.tsx:457` 与 `App.tsx:881` 存在双 `VerificationPanel` 实例；`App.tsx:796` 的历史命中跳转仅设置 `selectedTask` 而未定位目标 Run；`RunsPanel.tsx:147` 的 `useRunList` 未暴露 `hasMore` 且缺少按 `(projectId, sessionId)` 归并的会话导航。

## Solution

以 **6 个清晰波次、共 8 张垂直实现子票**（[162](162-ui-primitives-tokens-and-theme-foundation.md)–[169](169-webkit-layout-and-cmux-native-shell-acceptance.md)）完成前端 UI 壳层替换与设计稿对齐，全程 **0 Rust 逻辑改动、0 Protocol 改动、0 Schema 迁移、0 新 runtime npm 依赖、0 修改既有 51 个 `*View.ts`**：

- **Wave 1 — 原语、图标、Tokens 与三态主题底座（[票 162](162-ui-primitives-tokens-and-theme-foundation.md)）**：补全 `tokens.css` → Tailwind v4 `@theme inline` 语义映射与布局样式层，在 `apps/desktop/src/ui/` 自建 React 19 + TS Durio 原语组件库与 46 个精简 SVG 图标，建立三态主题控制器（`localStorage` + `main.tsx` 首绘前同步应用 + `prefers-color-scheme` 监听 + Monaco/xterm 主题工厂），升级 `literalInput.test.ts` 为递归扫描 `src/**/*.tsx` 并在现有可见入口率先验证。
- **Wave 2 — macOS Overlay 满屏壳层、五页路由与全局门禁（[票 163](163-macos-overlay-shell-routing-and-global-gates.md)，Blocked by `162`）**：仅改 `tauri.conf.json` 与 `capabilities/default.json` 开启 macOS Overlay 一体化顶栏（`1280×820` 默认、`900×640` 最小、`allow-start-dragging` + `allow-set-theme`），落地 `src/shell/` 满屏壳层骨架（52px TitleBar 含红绿灯避让与空白拖动、第二行全宽全局通知槽、五页路由 `workbench | settings | trace | project | history`、冻结 `workbenchCommandView.ts` 的显式兼容投影、响应式面板互斥与用户意图记忆、以及常驻可见的 `HostGateDialog`／`CloseDialog`／`QuitPanel`／`StartupRecoveryPanel`）。
- **Wave 3（三路并行）**：
  - **[票 164](164-shared-run-host-and-project-session-tree.md)**（Blocked by `163`）：从 `RunsPanel` 抽出常驻共享 Run 状态宿主（事件、100-Run 分页 `hasMore`、三类选择分离、受理幂等与清理同步），在左侧栏落地单棵「项目／会话融合树」（当前项目展开按 `(projectId, sessionId)` 归并的会话列表＋新会话空白态＋已归档折叠区＋固定 3 入口底栏）。
  - **[票 166](166-editor-split-terminal-drawer-and-theme-sync.md)**（Blocked by `163`）：重构文件树/搜索替换（`236px`）＋Monaco 编辑器（自适应剩余高度、隐藏恢复 `layout()`、状态栏与原型 28 审阅交互）分栏与底部可折叠终端抽屉（保持 `80×24`/`120×32` 两档固定网格＋首次可见非零面积延迟 `term.open()`＋隐藏保活），接入 Monaco/xterm Custard & Husk 热切换主题。
  - **[票 167](167-standalone-settings-project-and-history-views.md)**（Blocked by `163`）：收拢全部顶层调试卡片为 7 分组独立设置视图（外观、模型服务与价格表、全局指令、工具链、数据与备份、网关与启动诊断、只读快捷键表），对齐独立项目页（保留 `#144` 验证入口槽位但不再挂第二套 `VerificationPanel`）与独立历史搜索页视觉壳层。
- **Wave 4 — 对话主流、悬浮 RunBar/Composer 与独立追踪视图（[票 165](165-chat-stream-composer-runbar-and-trace-view.md)，Blocked by `164`）**：基于共享 Run 宿主将 `RunsPanel` 展示拆分为居中 `760px` 对话主流＋底部 `800px` 悬浮 `RunBar`/`Composer`（保持纯文本输出与全部阻塞审批/暂停/恢复交互可达）与独立全页「追踪视图」（Run 列表、Workspace 筛选、`RunPickBar` 多选、`RequestDetail`、`UsageCard`、`ContentCleanupBar`、`TraceExportButton`），补齐历史命中跨项目定位目标 Run 与操作记录 → ToolCall 焦点跳转。
- **Wave 5 — 右侧栏 4 Tab、唯一 Verification 与 23 条命令终极落焦（[票 168](168-right-panel-tabs-single-verification-and-commands.md)，Blocked by `165, 166, 167`）**：落地右侧可折叠 4 Tab 面板（`改动` / `验证` / `过程` / `用量`），收敛唯一 `VerificationPanel` 实例，全量接通 `workbenchCommandView.ts` 全部 23 条命令的跨页「切路由 → 展面板/Tab → DOM 就绪后消费 seq 落焦 → `Esc` 回焦」管道并收起旧过渡入口。
- **Wave 6 — 跨票 WebKit 布局回归与 cmux 原生界面验收闭环（[票 169](169-webkit-layout-and-cmux-native-shell-acceptance.md)，Blocked by `168`）**：编写并固化 Playwright WebKit 多视口（`900×640` / `1100×760` / `1280×820` 及 `1279↔1280` 断点往返）与 Custard/Husk 双主题几何/无障碍回归夹具，执行真实 Tauri bundle 的 cmux 原生视觉与交互验收，修复经证据证实的回归缺陷并出具完整验收交付报告。

## User Stories

1. As a 用户，I want 打开 durio 即看到与设计稿一致的满屏暖羊皮纸（Custard）或夜色（Husk）桌面壳层，带 macOS 原生红绿灯一体化顶栏且支持在设置里切换跟随系统／浅色／深色（连同 Monaco 编辑器与终端一起变色），so that 整个工作台视觉统一、不再被竖排调试卡片挤占空间。
2. As a 用户，I want 在左侧栏同时浏览与管理我的项目和当前项目的会话历史（支持置顶、重命名、打开文件夹、克隆、新建空白会话、加载更早记录、查看已归档的项目与会话），并从固定底栏一键切到设置、追踪与历史搜索，so that 多项目与多会话切换直观且零迷路。
3. As a 用户，I want 在居中对话主流中清晰阅读当前会话的输入与回复、折叠查看工具调用与 Git 效果、原地响应越界审批／暂停／恢复，并借助底部悬浮 `RunBar` 与 `Composer` 随时掌控目标目录、说明文件开关与附件，so that 与 Agent 协作专注无干扰且任何阻塞交互都不会藏在折叠面板里。
4. As a 用户，I want 按需从顶栏或 `⌘P` 展开分栏文件树与自适应满高 Monaco 编辑器（带状态栏、诊断计数、外部修改对比与合并冲突工具）以及底部可折叠终端抽屉，且窄屏与宽屏下自动互斥保护布局、切换页面后未保存缓冲和后台终端输出都不丢失不闪烁，so that 读改代码、跑终端与对话顺畅切换。
5. As a 用户，I want 在右侧可折叠面板用四个真实标签页集中查看改动审阅（本会话批次／仓库未提交＋Git 提交与分支）、验证计划与报告、当前 Run 过程摘要与用量概览，并在需要审计底层请求或清理导出时一键直达独立追踪页，so that 主工作区保持清爽而工程细节触手可及。
6. As a 用户，I want 原有的全部 23 条 `⌘⇧P` 工作台命令、项目页、历史搜索、数据备份恢复、工具链与退出协调在新壳层中 100% 继续工作且纯键盘可落焦，so that 换壳不回退任何已交付的 P1/P2 能力。

## Implementation Decisions

### 共同不变量与硬边界

严格遵守[票 20 Answer](20-workbench-prototype.md#answer)、[票 22 Answer](22-project-workbench.md#answer)、[票 28 Answer](28-workbench-prototype-round-2.md#answer)、[票 40 收口](40-scope-and-acceptance-consolidation.md#answer)、[GLOSSARY.md](../../../GLOSSARY.md) 与 [CODING_STANDARDS.md](../../../CODING_STANDARDS.md)：

- **零后端／零协议／零纯逻辑改动**：本专项不修改 `crates/`、不修改 `packages/protocol/`、不修改 `packages/gateway/`、不修改 `apps/desktop/src-tauri/src/` 任何 Rust 业务代码（`SCHEMA_VERSION` 维持 `58`，`PROTOCOL_VERSION` 维持 `14`），**冻结 `apps/desktop/src/` 既有全部 51 个 `*View.ts` 纯逻辑模块**。仅允许按 A3 修改 `apps/desktop/src-tauri/tauri.conf.json` 与 `apps/desktop/src-tauri/capabilities/default.json`。
- **零新 runtime 依赖、遵守离线 CSP**：不向 `apps/desktop/package.json` 添加新的 runtime 依赖（不引入 Radix／shadcn／lucide／React Router／Zustand）；严格遵守 `tauri.conf.json` 现有 CSP（`script-src 'self'`、`font-src 'self'`、`style-src 'self' 'unsafe-inline'`），绝不添加内联 `<script>` 或外链字体；保留本地 `GeistMono-Variable.woff2` 与 `font-feature-settings: 'liga' 0`。
- **零占位、原型 28 修订优先**：绝不渲染无后端支持的占位按钮或假 Tab（记忆、技能与 MCP、子智能体、评测、审计、多模型路由、RunBar 多轮排队、CodeGraph、`@` 符号、多窗口开关均不出现）；文件审阅严格遵循原型 28 修订（文件级 `接受此文件`/`拒绝此文件`，hunk 栏仅提供 `上一处`/`下一处` 导航，绝不恢复原型 20 逐 hunk 接受/拒绝）。
- **术语与结论单源**：所有界面文案严格沿用 `GLOSSARY.md`（区分「全局指令」「说明文件」「规则文件」「工作目录权限规则」「合并冲突」「改动接受」「项目验证」「项目归档」等），全部状态判断取自既有 `*View.ts` 或宿主返回值，视图不重算业务结论。
- **静态源码守卫零作弊**：仓库既有 11 项 `node:fs` 静态源码测试（`literalInput.test.ts`、`GitCommitBox.test.ts`、`font.test.ts`、`contentCleanupView.test.ts`、`projectIdentificationView.test.ts`、`projectView.test.ts`、`reviewRestore.test.ts`、`runsPanelView.test.ts`、`terminalView.test.ts`、`watchCoalesce.test.ts`、`workspaceManagementView.test.ts`）须持续守护真实接线——禁止用空桥、注释命中正则或拼全库文本绕过；移动所有权时同票更新精确目标文件路径断言（含负断言检查目标文件内确实存在对应代码）并补证至少一条真实交互/参数测试；`literalInput.test.ts` 升级为递归扫描 `src/**/*.tsx`。
- **无障碍与 cmux 可驱动**：所有纯图标按钮、侧栏折叠开关、右侧栏 Tab、顶栏动作、弹窗与分段控件必须具备唯一、稳定、可读的中文 `aria-label` 与语义角色（`button`/`tablist`/`tab`/`aria-selected`/`aria-expanded`/`aria-pressed`/`dialog`/`aria-modal`）；状态绝不只靠颜色表达；已有具真实语义的原生 `<select>` 可保留，若以自定义组件替换须完整验证方向键/`Enter`/`Esc`/焦点返回与 AX 状态。

### 1. 原语库、Tokens 与三态主题（Wave 1 · 票 162）

- **自建 `apps/desktop/src/ui/` 原语库**：按 React 19 + TS strict（无 `any`，过 Biome）复刻原型 20 `durio-bundle.js` 中本专项真实用到的原语组件：`Icon`（精简 SVG 路径表，覆盖壳层、导航、文件、Git、运行控制、追踪、设置与状态图标）、`Mark`（durio 徽标）、`Button`、`IconButton`、`SelectChip`、`Segmented`、`SearchField`、`TextField`、`Switch`、`Tag`、`StatusDot`（含待审批空心橙环 `.du-ring-dot`）、`Notice`、`Dialog`（原生 `<dialog>` + `showModal()` + `::backdrop` + `Esc` 回焦）、`EmptyState`、`StatTile`。原语内所有文本输入默认自带 `{...LITERAL}`（除非显式标为自然语言输入并登记于 `literalInput.test.ts` 白名单）。
- **Tokens 与样式体系**：保留 `apps/desktop/src/tokens.css` 与 `font.test.ts` 契约；补齐 `apps/desktop/src/styles.css` 的 `@theme inline` 映射（补全 `--bg-sidebar`、`--bg-hover`、`--bg-selected`、`--bg-diff-add`、`--bg-diff-del`、`--line-strong`、`--durio-edge`、`--durio-soft`、`--husk`、`--focus-ring`、`--chart-*`、`--syn-*`、`--shadow-composer`、`--shadow-pop`、`--shadow-window` 与布局常量），并保持 `GitCommitBox.test.ts` 的 `text-*` 校验与 `.monaco-editor .conflict-current/.conflict-incoming` 样式有效。
- **三态主题系统（纯前端，零后端变更）**：
  - 存储键记录三态偏好 `ThemePreference = 'system' | 'light' | 'dark'`（展示名：`跟随系统`、`淡黄 · Custard`、`夜 · Husk`），读取 `localStorage` 异常时安全回退 `'system'`。
  - 首屏在 `src/main.tsx` 调用 `createRoot(...).render(...)` **之前同步**写入 `<html data-theme>`（`'light'`／`'dark'` 设置属性，`'system'` 移除属性以激活 `tokens.css` 既有的 `@media (prefers-color-scheme: dark)` 媒体查询），杜绝首屏闪烁且无需内联 `<script>`。
  - 解析有效主题 `EffectiveTheme = 'light' | 'dark'` 并监听 `matchMedia('(prefers-color-scheme: dark)')` 实时更新；通过 `core:window:allow-set-theme` 同步调用 `getCurrentWindow().setTheme('light' | 'dark' | null)`（`'system'` 传 `null`），使 macOS 原生窗口外观与红绿灯随主题一致。
  - 提供 `durio-light` / `durio-dark` Monaco 主题定义（仅 `defineTheme` 一次，切换时原位 `setTheme`，覆盖普通与 diff 编辑器）与 xterm Custard/Husk `ITheme` 工厂（覆盖背景、前景、光标、选区与 ANSI 16 色，原位更新 `term.options.theme`）。

### 2. macOS Overlay 顶栏、满屏响应式壳层与全局门禁（Wave 2 · 票 163）

- **窗口与权限配置（仅两份 JSON）**：
  - `apps/desktop/src-tauri/tauri.conf.json`：`main` 窗口默认尺寸改为 `1280×820`、增加 `minWidth: 900`、`minHeight: 640`，开启 `titleBarStyle: "Overlay"` 与 `hiddenTitle: true`（`main.rs:1749` 的 `WebviewWindowBuilder::from_config` 正常启动与 `diagnostics_only` 均自动承接；原有 `syncWindowTitle()` 保持同步系统窗口标题）。
  - `apps/desktop/src-tauri/capabilities/default.json`：按最小权限原则增补 `core:window:allow-start-dragging` 与 `core:window:allow-set-theme`（保留 `core:default` 与 `core:window:allow-set-title`）。
- **三层垂直壳层与安全避让**：
  - **Row 1 — 固定 `52px` 顶栏（TitleBar）**：左侧预留经实机核实可完整容纳 macOS 三颗红绿灯的水平安全区（不绘制假红绿灯），紧接侧栏展开/收起按钮与当前视图/会话标题；右侧放真实工作台动作按钮（新会话、搜索/历史、切换终端抽屉、切换编辑器分栏、切换右侧栏、快捷打开设置/项目页）；仅顶栏空白区域标记 `data-tauri-drag-region`，所有按钮/控件显式不可拖动。
  - **Row 2 — 全宽全局横幅槽（独立于 TitleBar 之下）**：承载 `DevelopmentBanner`（仍严格限定 `import.meta.env.DEV`）与 `StoreCorruptionBanner`（跨全部五页常驻可见，含运行时损坏提示与重启恢复入口），绝不挤压或顶歪红绿灯。
  - **Row 3 — 满屏剩余高度主区（`min-h-0 flex-1 overflow-hidden`）**：承载五页主视图；启动中、启动阻止、`StartupRecoveryPanel`（三选一恢复）与 `DiagnosticsExport` 在工作台未创建时同样满屏居中可用。
- **五页路由与冻结 `workbenchCommandView.ts`**：
  - 壳层状态维护五值路由 `ShellRoute = 'workbench' | 'settings' | 'trace' | 'project' | 'history'`（其中 `settings` 带子分组 `SettingsSectionId`）。
  - 冻结 `workbenchCommandView.ts` 原三值 `viewMode: 'workbench' | 'project' | 'history'` 契约：仅在构造 `WorkbenchCommandContext` 的桥接函数处将 `'settings' | 'trace'` 显式映射为 `'workbench'`；壳层可见性、标题与焦点逻辑绝不读取该兼容投影，且测试验证在 `settings`/`trace` 页打开 `⌘⇧P` 执行命令的真实行为。
  - 确立统一命令管道「切路由 → 展开目标面板与内层 Tab → DOM 可见就绪后消费单次 focus seq 并聚焦」，彻底替代原 `App.tsx` 的顶层面板 `scrollIntoView(ref)`。
- **响应式多栏互斥与意图记忆（本轮不做拖拽分隔条）**：
  - 桌面宽屏（`≥ 1280px`）：默认 `左栏(280px) + 对话主流`；展开「文件树(`236px`) + 编辑器(`1.25fr`)」时可与左栏共存，但与右侧栏（`320px`，查看详细对比/请求详情时允许加宽至 `440px`）共用右侧主槽位、默认互斥。
  - 窄窗口（`900px–1279px`）：展开「文件树 + 编辑器」自动临时收起左栏且与右侧栏互斥；允许文件树在窄屏下独立折叠/临时展开以保证正文、Diff 与按钮不挤压；记住用户原展开意图，窗口拉宽或关闭编辑器后自动恢复。
  - 隐藏的面板必须真正移出布局与键盘 Tab 序列（不残留不可见焦点陷阱）。
- **常驻全局门禁（关键回归防护）**：
  - 将 `EditorPanel.tsx:174` 内的 `HostGateDialog` 与 `CloseDialog` 提升至壳层常驻可见层（或门禁到达时先自动揭示编辑器并落焦），确保即便编辑器当前折叠或用户位于设置／追踪／项目页，宿主写入等待门禁、未保存关闭确认与 `QuitPanel`（原生退出协调）均立即可见、可聚焦并保留全部选项与结果。

### 3. 共享 Run 宿主与左侧项目／会话融合树（Wave 3 · 票 164）

- **单一常驻 Run 状态宿主**：把 `RunsPanel.tsx` 中负责 `EVENT_RUN_CHANGED`/`EVENT_RUN_OUTPUT`/`EVENT_GATEWAY_STATUS` 订阅、100-Run 分页 `useRunList`、Run 详情读取与受理幂等的逻辑抽为常驻工作台层状态宿主（不改变既有 `*View.ts` 纯函数），供左侧会话树、对话主流、右侧栏（过程／用量）与独立追踪页共享同一份事实，消除重复订阅与状态分叉。
- **单棵项目／会话融合树（左侧栏 `280px`）**：
  - **顶部动作**：项目区标题＋`# 切换`、克隆仓库…、`+` 打开文件夹（保留全部既有 `ProjectSidebar` 交互与无障碍标签）。
  - **活动项目列表**：复用 `splitProjects`／`projectRowView` 排序（置顶＋最近），每项保留置顶、行内重命名、进入项目页、活跃资源确认与归档操作。
  - **当前项目会话子区（独立滚动，防止长列表挤走其他项目）**：
    - 顶部提供「+ 新会话」按钮。
    - 前端对当前项目全项目作用域已加载的 `RunPage.runs` 按 `(projectId, sessionId)` 归并，顺序按该会话最近一条 Run 降序排列。
    - `useRunList` 必须暴露 `hasMore`（`RunPage.next !== null`），列表尾部按 `hasMore` 显示「加载更早记录」（即使本页 100 条均归属已有会话、新增会话数为 0，只要 `hasMore` 为真仍允许继续翻页）。
    - **标题与清理语义**：仅当该会话已加载的 Run 中包含起始轮（`turnSeq === 1`）时使用首轮输入作标题，否则展示最早已读/最近输入并明确标示未读至起始轮（`turnSeq` 是 Task 内轮次，不伪造通用会话序号）；若 `contentClearedAt !== null`，侧栏标题与预览必须同步清空为已清理态，绝不泄露旧文本。
    - **状态指示零 N+1 请求**：禁止为补标题或待审批橙环给每一行逐个发起 `run_detail`／`task_runs` 请求；运行/失败/完成点直接取 `RunSummary.status`，暂停与停止未决直接取 `RunSummary.pause` 与 `RunSummary.stopRequest`/`unsettledProcesses`，待审批空心橙环仅取已加载 `RunDetail.approvals` 中的 pending 状态。
  - **三类选择独立建模与新会话空白态**：
    - 显式分离 ① 会话浏览选择（`selectedSessionKey`）、② 下轮续作绑定（`selectedTaskId` / 目标 Workspace，决定发送给谁与 Verification 作用域）、③ Trace 批量选定（`RunPick`）。
    - 点击「+ 新会话」：既调用 `resetTaskSelection`，又切入**空白撰写态**（清除当前浏览会话/Run 详情显示，绝不让旧 Run 的详情与控制按钮冒充新会话；待发草稿与附件去向明确保留并可见，绝不静默丢弃；发送经宿主受理后新会话才出现在树上）。
    - 切换项目当帧即隔离旧选择，所有分页回包与异步错误均校验 `scopeKey`，拒绝 A→B 切换后迟到的 A 页数据回灌。
  - **底部归档区与 3 入口底栏**：保留可展开的「已归档的项目与会话」区（复用 `loadArchivedProjectRuns`／`archivedRunRow`，覆盖已软移除 Workspace，保留恢复项目与停止活跃 Run/终端入口）；侧栏最底部固定 3 个真实入口按钮：**设置**、**追踪**、**历史搜索**，右侧展示精简版本/状态标识（绝不把跨项目活跃终端伪装为「全局任务」页）。

### 4. 分栏文件树／Monaco 编辑器／状态栏与终端抽屉（Wave 3 · 票 166）

- **分栏文件树（`236px`）**：承接 `FilesPanel` 全部既有能力（多根工作目录、Git 字母与嵌套仓库标识、右键菜单、`⌘`/`⇧` 多选批量移动与废纸篓、拖放与无鼠标目录移动、搜索与全局替换／撤销替换两个内层 Tab、设为当前工作目录、添加到上下文），采用原型 20 紧凑行高与语义图标，同时保留 `workspaceManagementView.test.ts` 与 `data-quick-open-dialog` 契约。
- **Monaco 编辑器分栏（`minmax(0, 1.25fr)`）**：
  - 彻底移除 `EditorPanel.tsx:671` 固定 `h-[420px]`，改为壳层驱动的弹性满高布局（`flex-1 min-h-0 min-w-0`）；顶部为标签栏（保留按项目标签隔离、脏点与关闭确认）＋路径面包屑＋审阅/外部修改/冲突操作条（严格沿用原型 28：文件级 `接受此文件`/`拒绝此文件`，合并冲突继续挂接 `ConflictTools`，外部修改继续挂接三选一与并排 `Compare` diff）。
  - 底部新增贴合设计稿的**编辑器状态栏**：展示当前光标行列（如可用）、编码、行尾（LF/CRLF 可点切换，复用既有 `editor.toggleEol`）、语言标识、本地诊断计数（点击聚焦问题列表或跳验证）与外部修改监听状态（只读 `syncView`，遵循原型 28 绝不改回开关）。
  - **实例保活与重绘**：路由、主题与窗口断点切换绝不更换 `MonacoView` `key`；当编辑器分栏从 `hidden` 恢复可见且容器宽高非零后，对原 Monaco 实例主动触发一次 `layout()`（同时覆盖普通与 diff 编辑器），确保窗口在隐藏期间缩放后首帧尺寸准确。
  - **热切换主题**：接入票 162 的 `durio-light` / `durio-dark` 主题，不重建 model、不丢草稿、不清空撤销栈与选区。
- **底部可折叠终端抽屉（限高独立滚动）**：
  - 承接 `TerminalPanel` 全部能力（按 Workspace 分组终端、跨项目活跃终端提示与定位、PTY／管道输入、Dev Server 检测与浏览器打开、后台作业保留与停止、输出截断提示 `droppedNotice`），布局对齐原型 20 左侧终端会话列表＋右侧命令头与输出屏。
  - **延续两档固定网格（`80×24` / `120×32`）＋延迟 `term.open()` 保活**：不引入无 `@xterm/addon-fit` 的脆弱像素测算 resize，改由限高可滚动视口完整展示固定网格；终端组件首次进入可见且父容器宽高非零时才调用 `term.open(container)`（遵循 xterm 官方 `open()` 契约），此后抽屉折叠或切页仅以 `hidden` 保活，同一 `instanceId` 绝不重复订阅或重放输出，且原位跟随 Custard/Husk 主题更新 `term.options.theme`。

### 5. 独立设置视图、项目页与历史搜索页（Wave 3 · 票 167）

- **独立设置视图（`ShellRoute = 'settings'`）**：采用左侧分组导航 `SettingsNav`（`240px`）＋右侧 `680px` 内容区，收拢原 `App.tsx` 顶层全部 6 张配置/诊断卡片为 7 个真实分组（无占位项）：
  1. **外观**：三态主题切换（跟随系统／淡黄 · Custard／夜 · Husk）＋当前生效主题说明。
  2. **模型服务与价格表**：承接 `ModelServicePanel`（含钥匙串状态与未保存提醒）与 `PriceBookPanel`。
  3. **全局指令**：承接 `GlobalInstructionsPanel`（含启用开关、UTF-8 字节与 `≈` token 估算、已知秘密拦截与告警横幅；保持与项目页规则及下一轮加载开关语义清晰分离）。
  4. **工具链**：承接 `ToolchainPanel`（发现、登记与复检）。
  5. **数据与备份**：承接 `DataManagementPanel`（完整备份创建与校验、恢复预览与执行、存储完整性检查）。
  6. **网关与启动诊断**：承接 `GatewayPanel`、`StartupPanel` 与 `DiagnosticsExport`（保留故障自检与诊断导出）。
  7. **快捷键**：只读快捷键清单（遵循原型 28 初版只读约束，数据源直接核对实际快捷键处理器与 `workbenchCommandView.ts` 注册表，杜绝漂移）。
- **独立项目页（`ShellRoute = 'project'`）**：承接 `ProjectPage` 全部既有分节（`项目识别`、`说明文件与规则`、`工作目录管理`、`危险区与彻底清除`）并套用原型 20 `.du-page`（`920px` 居中）与 `src/ui/` 原语；保留 `#144` 要求的 `data-section="verification"`「验证命令」分节入口，点击后直接切回工作台并展开右侧栏唯一 `VerificationPanel` 实例，**移除项目页内嵌的第二套 `VerificationPanel`** 以彻底消除双实例双 watcher 冲突。
- **独立历史搜索页（`ShellRoute = 'history'`）**：承接 `HistorySearchPanel`（FTS5 全文检索、范围与实体筛选片、结果片段），套用原型 20 `.du-page` 排版并支持从标题栏搜索入口、侧栏底栏与 `⌘⇧P` 快速打开；跳转契约与票 165 联动直达目标 Run。

### 6. 对话主流、悬浮 RunBar/Composer 与独立追踪视图（Wave 4 · 票 165）

- **对话主流（居中 `760px`）**：
  - 空会话／新会话态展示原型 20 `Welcome` 视图（`Mark` 徽标、项目与当前工作目录摘要、最近会话列表、打开文件夹与克隆仓库入口＋居中 `Composer`）。
  - 活跃会话态按时间顺序展示该会话全部已加载 Turn：用户消息气泡（`run.input`）、Agent 回复（**维持当前纯文本＋`whitespace-pre-wrap`＋React 文本节点＋原样字面量复制语义，不做 Markdown 解析**）、折叠式工具调用与 Git 效果列表、内联越界审批卡（`ApprovalCard` ＋ 规则保存）、改动批次摘要卡（点击打开右侧栏「改动」Tab 并选中该批次）、验证结果摘要条（点击打开右侧栏「验证」Tab）、以及按原型 20 三载体规范呈现的暂停／停止未决／断连／崩溃恢复 `Notice` 与 `RecoveryPanel`。
  - 流底预留足量 `padding-bottom`（随悬浮 dock 实高适配），保证最后一条消息、审批按钮与恢复操作绝不被底部 `RunBar`/`Composer` 遮挡；所有阻塞动作（审批、暂停/继续、停止、核实已退出、未保存发送门禁 `SendGate`）在右侧栏关闭时均 100% 可达。
- **底部悬浮 `RunBar` ＋ `Composer`（居中 `800px`）**：
  - `RunBar` 仅在当前会话/工作目录存在活跃运行、暂停、待审批或停止未决 Run 时浮现于 `Composer` 上方，呈现真实状态、步数、暂停/继续/停止控制（不渲染无后端支持的排队队列）；
  - `Composer` 收拢目标工作目录选择片（`composerWorkspaceSelector`）、说明文件开关（`instructionsToggleView`）、下一步附件芯片（`attachmentLabel`）、当前已配置模型只读芯片（点击直达「设置 → 模型服务」）、输入框（保留 `literalInput.test.ts` 的自然语言白名单）与发送按钮（保留 `SendGate` 未保存门禁）。
- **独立追踪视图（`ShellRoute = 'trace'`）**：
  - 承接原 `RunsPanel` 中的工程审计与成本清理能力：左侧或顶栏提供按工作目录筛选与 `RunPickBar`（日期/逐选多选，保留 `projectId + workspaceFilter` 作用域与 `runScopeId` remount 契约）、中间为 Run 列表与 `ContentCleanupBar`／`TraceExportButton`、右侧为 `440px` 详情区展示 `TurnContextCard`／`ContextBreakdown`、全部 `ModelRequest`／`Attempt`、`ToolCall` 与 `GitEffect` 明细、以及 `UsageCard`／`TaskUsageCard`（严守原型 20「缺失 ≠ 0」口径：`未返回`、`已知小计`、`部分估算`、`历史不完整`、`≈` 参考费用＋价格版本）。
  - Run 内容清理／彻底清除后，共享 Run 宿主同时清空会话树摘要、对话主流缓存与追踪详情，杜绝残留旧文。
- **跨视图精准定位**：
  - 补齐 `App.tsx` 的 `HistorySearchPanel` `onOpenHit`：切项目/解档/切目录后，除更新 `selectedTask` 外，同步按命中 `runId`/`sessionId` 选中对话主流中的对应会话与目标 Run（覆盖已归档项目、已软移除 Workspace、命中不在当前首页分页与跨项目迟到结果隔离）。
  - 完整保留 `gitOperationLogView.ts` 的 `durio:focus-tool-call` 跳转：点击 Git 操作记录中的 ToolCall 链接时，自动切至目标会话或追踪详情并滚动聚焦至该 ToolCall。

### 7. 右侧可折叠 4 Tab 面板与 23 条命令全量接线（Wave 5 · 票 168）

- **右侧可折叠面板（`320px` / 详情加宽 `440px`，默认折叠）**：仅渲染 4 个真实 Tab（`role="tablist"` + 语义 `aria-selected`），无「子智能体」假 Tab：
  1. **改动**：承接 `ReviewPanel` 完整能力——保留原型 28 双范围分段切换（`本会话批次改动` | `仓库未提交改动`）、文件级 `接受此文件`/`拒绝此文件` 与整批操作、恢复预检与暂缓二选一出口、恢复后 Git 重读（`rereadGit`）、`DiffView`（内联 diff + hunk 仅导航，必要时自动加宽至 `440px`），以及仓库范围内的 `GitChangesPanel`、`GitCommitBox`、`GitBranchPicker`、`GitOperationBar`、`GitHistoryPanel`、`GitOperationLog` 与非 Git 时的「初始化 Git…」。
  2. **验证**：承载全局唯一的 `VerificationPanel` 实例（绑定当前选中 Task 作用域，与项目页「验证命令」入口联动）。
  3. **过程**：展示当前选中 Run 的步骤、工具调用、控制历史、工作区权限规则（`RulesList`）与遗留进程恢复摘要，附「在追踪中查看完整请求」一键直达独立追踪页对应 Run。
  4. **用量**：展示当前 Run/Task 的 `UsageCard`/`TaskUsageCard` 与 `ContextBreakdown`，写明范围、覆盖、缺失与估算口径，附「在追踪中查看明细」一键直达。
- **23 条工作台命令全量落焦与收口**：
  - 核对并验证 `WORKBENCH_COMMAND_IDS` 全部 23 条命令从任意五页（含 `settings` 与 `trace`）触发均走确定性「切路由 → 展对应面板/Tab → DOM 就绪后消费 seq 落焦」管道，执行取消后 `Esc` 焦点回到触发处；
  - 彻底清除 `App.tsx` 中所有过渡期竖排调试面板与旧 `scrollIntoView(ref)` 路径。

### 8. 静态源码守卫迁移策略（跨票执行纪律）

以下 11 项既有静态测试在对应票迁移真实所有权时按「不弱化、不作弊、同票同步」原则处理：

| 测试文件                            | 责任票   | 同步规则                                                                                                                            |
| ----------------------------------- | -------- | ----------------------------------------------------------------------------------------------------------------------------------- |
| `font.test.ts`                      | 162      | 保持 `tokens.css` `--font-mono` 与 `styles.css` 单一 `Geist Mono` + `liga: 0` 原样通过，不改测试                                    |
| `literalInput.test.ts`              | 162、165 | 升级为递归扫描 `src/**/*.tsx`、按真实相对路径校验共享 `LITERAL` 引用；若自然语言输入迁出顶层文件，精确迁移 4 项白名单并保持一一匹配 |
| `GitCommitBox.test.ts`              | 162、168 | 保持 `GitCommitBox.tsx` 使用已声明主题色 token 与 `text-active` 待审阅警告契约，原样通过                                            |
| `projectView.test.ts`               | 164      | 保留 `ProjectSidebar.tsx` 归档历史按项目读取（`loadArchivedProjectRuns`/`archivedRunRow`），原样通过                                |
| `projectIdentificationView.test.ts` | 167      | 保留 `ProjectPage.tsx` 与 `App.tsx` 的 `watch_project`／`resolveProjectWatchStatuses` 契约，原样通过                                |
| `workspaceManagementView.test.ts`   | 166、167 | 保留 `ProjectPage.tsx`「设为当前目录」与 `FilesPanel.tsx`「设为当前工作目录」真实按钮，原样通过                                     |
| `terminalView.test.ts`              | 166      | 保留 `TerminalPanel.tsx` 的 `droppedNotice` 与 `onDropped:` 真实接线，原样通过                                                      |
| `watchCoalesce.test.ts`             | 168      | 保留 `ReviewPanel.tsx`、`VerificationPanel.tsx`、`gitTreeView.ts` 的 `createWatchCoalescer` 与 `WATCH_COALESCE_MS`，原样通过        |
| `reviewRestore.test.ts`             | 168      | 保留 `App.tsx` `rereadGit={files.control.git.reread}` 与 `ReviewPanel.tsx` `executeRestore` 接线，原样通过                          |
| `contentCleanupView.test.ts`        | 165      | 若 `ContentCleanupBar`/`RunPickBar` 迁入独立追踪视图组件，同票把文件断言指向精确新宿主并补证真实 `projectId + workspaceFilter` 行为 |
| `runsPanelView.test.ts`             | 164、165 | 若 `RunControls`/`ContextRowView`/`usePriceBook` 拆至对话或追踪宿主，同票更新精确目标文件（含负断言检查目标）并补证真实行为         |

## Sub-Ticket Plan（8 张垂直切片，6 波次无冲突 DAG）

| 子票                                                                                                                  | 波次   | Blocked by                                                                                                                                                                       | 后端／协议／Schema 变更                          | 核心交付                                                                                                            |
| --------------------------------------------------------------------------------------------------------------------- | ------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------- |
| [162：Durio UI 原语库、图标、Tokens 与三态主题底座](162-ui-primitives-tokens-and-theme-foundation.md)                 | Wave 1 | none                                                                                                                                                                             | 无                                               | `src/ui/` 原语与 46 图标、Tailwind v4 Tokens、三态主题控制器、Monaco/xterm 主题工厂、递归 `literalInput` 守卫       |
| [163：macOS Overlay 满屏壳层、五页路由与常驻门禁](163-macos-overlay-shell-routing-and-global-gates.md)                | Wave 2 | [162](162-ui-primitives-tokens-and-theme-foundation.md)                                                                                                                          | 仅 `tauri.conf.json` + `capabilities`（零 Rust） | Overlay 顶栏（`1280×820` / `900×640`）、三行壳层、五页路由＋命令兼容投影、响应式互斥、常驻 `HostGateDialog`/退出    |
| [164：常驻共享 Run 宿主与左侧项目／会话融合树](164-shared-run-host-and-project-session-tree.md)                       | Wave 3 | [163](163-macos-overlay-shell-routing-and-global-gates.md)                                                                                                                       | 无                                               | 共享 Run 状态宿主、`hasMore` 100-Run 分页、项目/会话融合树、新会话空白态、三类选择分离、归档区与 3 入口底栏         |
| [166：分栏文件树／Monaco 编辑器／状态栏、终端抽屉与双主题同步](166-editor-split-terminal-drawer-and-theme-sync.md)    | Wave 3 | [163](163-macos-overlay-shell-routing-and-global-gates.md)                                                                                                                       | 无                                               | `236px` 文件树/搜索替换、自适应满高 Monaco＋状态栏＋恢复 `layout()`、终端固定两档＋延迟 `term.open` 保活、双主题    |
| [167：独立设置视图、项目页与历史搜索页壳层对齐](167-standalone-settings-project-and-history-views.md)                 | Wave 3 | [163](163-macos-overlay-shell-routing-and-global-gates.md)                                                                                                                       | 无                                               | 7 分组独立设置页（收拢 6 张顶层卡片＋外观＋只读快捷键）、项目页对齐（去双 Verification 实例）、历史搜索页对齐       |
| [165：对话主流、悬浮 RunBar／Composer 与独立追踪视图分流](165-chat-stream-composer-runbar-and-trace-view.md)          | Wave 4 | [164](164-shared-run-host-and-project-session-tree.md)                                                                                                                           | 无                                               | `760px` 对话主流（纯文本）、`800px` 悬浮 `RunBar`/`Composer`、独立追踪页、历史命中定位目标 Run 与 ToolCall 焦点跳转 |
| [168：右侧栏 4 Tab、唯一 Verification 与 23 条命令全量接线](168-right-panel-tabs-single-verification-and-commands.md) | Wave 5 | [165](165-chat-stream-composer-runbar-and-trace-view.md)、[166](166-editor-split-terminal-drawer-and-theme-sync.md)、[167](167-standalone-settings-project-and-history-views.md) | 无                                               | 右侧栏 4 Tab（改动/验证/过程/用量）、唯一 Verification 收敛、23 条命令跨页落焦与 `Esc` 回焦、清理全部旧竖排入口     |
| [169：Playwright WebKit 多视口布局回归与 cmux 原生验收](169-webkit-layout-and-cmux-native-shell-acceptance.md)        | Wave 6 | [168](168-right-panel-tabs-single-verification-and-commands.md)                                                                                                                  | 无                                               | 4 视口＋断点往返＋双主题 WebKit 几何/AX 回归、真实 Tauri bundle cmux 原生视觉与交互验收、缺陷闭环与交付报告         |

## Testing Decisions

### 好测试的标准

沿用[测试约定](../../../docs/agents/testing.md)与[规格 154](154-workbench-p2-closing.md)：只验证外部可观察行为、真实几何布局与关键失败模式（三态主题解析与回退、会话跨页归并与 scope 隔离、新会话空白态不漏旧详情、响应式互斥与意图恢复、命令跨页路由→展开→落焦→`Esc` 回焦、WKWebView 零横滚与非遮挡几何、真实 Tauri 窗口与宿主写入门禁可达性），绝不以新增弱测试补偿删除旧测试。

### 三层验证接缝

1. **接缝 ①（Node 纯逻辑与壳层状态机测试）**：复用 `apps/desktop/sidecars/node/bin/node --test 'src/**/*.test.ts'`，覆盖全部既有 846 条前端测试与新增壳层纯逻辑测试（主题偏好解析/容错、面板互斥与意图恢复、五页路由与 `workbenchCommandView` 兼容投影、`(projectId, sessionId)` 跨 100-Run 分页归并、A→B 切项目迟到页隔离、清理后摘要抹除、新会话空白态与历史命中目标 Run 解析），以及升级后的递归 `literalInput.test.ts` 与全部 11 项静态源码守卫。
2. **接缝 ②（Playwright WebKit 布局与无障碍夹具，票 169）**：真实 WebKit 引擎（绝不用 Chromium 替代 WKWebView），覆盖 `900×640`、`1100×760`、`1280×820` 及 `1279↔1280` 断点往返，分别在 Custard（亮）与 Husk（暗）双主题下断言：
   - 整窗 `scrollWidth <= clientWidth`（零整窗横滚）、按钮单行不异常换行、中日韩文本不乱断行；
   - 悬浮 `Composer`/`RunBar` 绝不遮挡对话流最后一条消息、审批按钮或恢复操作；
   - 对话流、左侧会话区、右侧栏与终端各自独立滚动、互不抢滚；
   - 隐藏面板不占布局宽度且不进入键盘焦点序列；
   - 终端固定两档（`80×24`/`120×32`）在限高抽屉中可完整滚看；
   - 核对 23 条命令跨页打开并真实落焦、`Esc` 焦点回到触发元素；全部图标按钮、Tab、弹窗具备可读中文 `aria-label` 与语义角色，状态不只靠颜色表达。
3. **接缝 ③（cmux 原生 Tauri bundle 界面验收，票 169）**：针对实际构建出的 macOS `.app` bundle（隔离短路径 `HOME`、通过 `open -n --env HOME=...` 启动）验证：
   - Overlay 顶栏三颗原生红绿灯完整避让、仅空白区可拖窗、交互按钮不可拖；
   - 系统浅＋应用暗（Husk）与系统暗＋应用浅（Custard）双反色实机表现；
   - 启动阻塞、核心库损坏三选一恢复与诊断导出在无工作台时仍可操作；
   - 编辑器折叠状态下触发宿主写入门禁（`HostGateDialog`）立即可见并可正常回答；
   - 后台终端持续输出期间切页与折叠/展开抽屉无丢字、无重复回放，Monaco 切页保活未保存草稿、撤销栈与选区；
   - 历史搜索跨项目直达目标 Run 后切到 Trace 核对清理作用域；右侧栏「改动 → 仓库未提交 Git」与「验证」Task 作用域正确。
   - WebKit 桩证据与原生宿主结果严格分开登记，原生未覆盖处如实记为未验证。

### 工程检查与硬门禁

- 每张子票独立可合入，按 `docs/agents/testing.md` 执行适用检查；
- 最终集成候选绑定确切产品 SHA 运行完整 `pnpm check` exit 0（经 `scripts/agent-checks/heavy.sh` 执行）：确认 `protocol:check`、`format:check`、`docs:check`、`typecheck`、`lint:ts`、`build:check`、`lint:rust`、`test` 全通过，既有 **2,680 条通过用例**与 `26 ignored` 零回退、零删除；
- 变更边界核查：`git diff main...HEAD -- crates/ packages/ apps/desktop/src-tauri/src/` 为空，51 个既有 `*View.ts` 零改动。

## Out of Scope

- **未落地的后端业务能力（严格零占位）**：项目记忆（`#18`）、技能与 MCP 扩展（`#16`）、多 Agent／子智能体（`#14`）、智能体评测 Evals（`#13`）、独立审计页、多模型路由与推理强度切换（`#15`）、RunBar 多任务排队与断连重连（`#10`/`#23`）、受管临时副本列表（已移交 P3）。
- **已在票 38／40 移出初版的功能**：Codebase Intelligence（`CodeGraph`、`@` 符号搜索、语义检索/嵌入设置）、多窗口、快捷键自定义、自动保存、IDE 插件市场、内置调试器与 LSP。
- **本轮克制延后的前端增强**：分隔条拖拽调宽/调高与列宽持久化、`@xterm/addon-fit` 或自算字宽的终端动态网格 resize、Agent 输出的 Markdown 富文本解析与代码块一键复制（本轮严格维持 React 纯文本节点与原样字面量复制语义）。

## Further Notes

### 集成热点与协调提醒

- `apps/desktop/src/App.tsx` 与 `apps/desktop/src/styles.css` 为跨票热点：`#163` 先确立壳层槽位、路由状态与命令聚焦契约；Wave 3 的 `#164`/`#166`/`#167` 各自聚焦独立子目录与面板文件，跨文件接入 `App.tsx` 由波次集成者统一收口并复跑完整 `pnpm check`。
- 禁止在波次中途留下无入口的孤立能力：每张票在把某块能力迁入新壳层位置时，同票接通其入口与对应命令/静态测试，确认替代入口可用后再移除旧竖排卡片。

### 按需读取入口

- 视觉与交互原型：[一轮原型 README](../prototypes/20-workbench-interaction/README.md)、[二轮原型 README](../prototypes/28-workbench-interaction/README.md)
- 交互与产品决议：[票 20 Answer](20-workbench-prototype.md#answer)、[票 22 Answer](22-project-workbench.md#answer)、[票 28 Answer](28-workbench-prototype-round-2.md#answer)、[票 40 收口](40-scope-and-acceptance-consolidation.md#answer)
- 前置实现规格：[规格 141](141-multi-project-and-multi-workspace.md)、[规格 150](150-persistence-p2-closing.md)、[规格 154](154-workbench-p2-closing.md)
- 术语、标准与测试：[GLOSSARY.md](../../../GLOSSARY.md)、[CODING_STANDARDS.md](../../../CODING_STANDARDS.md)、[测试约定](../../../docs/agents/testing.md)、[子代理编排](../../../docs/agents/orchestration.md)、[本地环境](../../../docs/agents/environment.md)

## Comments

- 2026-12-02：基于 `main`（`171db2df6`）完成前端代码库与两轮原型全量审计；用户第一轮确认 A1–A4 四项基础边界（A1 自建 `src/ui/` 原语库＋补全 Tailwind v4 零新 runtime 依赖；A2 严格按真实能力零占位裁剪；A3 允许仅改 `tauri.conf.json` 与 `capabilities/default.json` 开启 macOS Overlay 一体化顶栏；A4 延续 `.scratch/durio-macos-v1/issues/` 连续编号 `#161+`）。
- 2026-12-02：按用户要求通过 `pat&mat` 与 Codex（`gpt-6.2-astra` high，`durio-ui-astra`）就 Q5–Q10 开展只读源码对照评审，经调度者在 `EditorPanel.tsx`、`TerminalPanel.tsx`、`ProjectPage.tsx`、`App.tsx` 与静态测试中逐项核实源码行号后作出最终裁定，并全部固化进父规格 `#161` 与 8 张子票 [162](162-ui-primitives-tokens-and-theme-foundation.md)–[169](169-webkit-layout-and-cmux-native-shell-acceptance.md)：
  1. **Q5（融合树与会话归并）**：采用单棵项目／会话融合树（当前项目展开独立滚动的会话子区）；`useRunList` 暴露 `hasMore` 应对 100-Run 分页跨页会话；区分已读起始轮与最近输入、清理后同步抹除侧栏摘要、禁止 N+1 请求；独立建模会话浏览／续作绑定／Trace 多选三类选择，新会话进入空白撰写态且不静默吞稿；底栏固定设置／追踪／历史搜索三入口。
  2. **Q6（窗口尺寸、互斥与保活）**：窗口默认 `1280×820`、最小 `900×640`；右侧栏与编辑器分栏互斥，`< 1280px` 展开编辑器临时收左栏并记忆意图，本轮延后拖拽分隔条；移除 `EditorPanel` 固定 `420px` 高并补齐隐藏恢复 `layout()`；将 `HostGateDialog`/`CloseDialog` 移出折叠编辑器至常驻可见壳层；终端延续 `80×24`/`120×32` 两档固定网格，首次可见非零面积再调用 `term.open()` 后隐藏保活。
  3. **Q7（三态主题与 Overlay 顶栏）**：纳入纯前端三态主题（`main.tsx` 首绘前同步应用，合规 CSP），补 `core:window:allow-set-theme` 与 `core:window:allow-start-dragging`，原位热切换 Monaco/xterm Custard & Husk 主题；固定第一行 `52px` TitleBar，第二行全宽独立承接 `DevelopmentBanner`/`StoreCorruptionBanner`，不顶歪红绿灯。
  4. **Q8（共享 Run 宿主、纯文本与静态守卫）**：抽出单一常驻 Run 宿主供会话树／对话主流／右侧栏／追踪页共享；本轮维持 React 纯文本输出（不做 Markdown 解析）；严守 11 项静态源码测试零作弊并升级 `literalInput.test.ts` 递归扫描 `src/**/*.tsx`。
  5. **Q9（五页路由、命令管道与单 Verification）**：壳层维护五值路由，冻结 `workbenchCommandView.ts` 等全部 51 个 `*View.ts`（仅构造上下文处显式兼容投影）；建立统一「切路由→展面板/Tab→DOM 就绪落焦→`Esc` 回焦」管道；补齐 `HistorySearchPanel` 跨项目直达目标 Run；收敛唯一 `VerificationPanel` 实例，项目页保留 `#144` 跳转入口不挂第二实例。
  6. **Q10（8 票 DAG 与三层门禁）**：拆分为 6 波次 8 张实现子票（`162` → `163` → `164 ∥ 166 ∥ 167` → `165` [←164] → `168` [←165,166,167] → `169` [←168]），设立工程 `pnpm check`、Playwright WebKit 多视口/双主题夹具与 cmux 原生 Tauri bundle 三层强门禁。
- 2026-12-02：正式发布父规格 `161` 与 8 张实现子票 [162](162-ui-primitives-tokens-and-theme-foundation.md)–[169](169-webkit-layout-and-cmux-native-shell-acceptance.md)（均设 `Parent: 161`、`Stage: P2`、`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施）。未修改产品代码、未推送、未写 GitHub。
- 2026-12-03，六波次集成、双轴评审、WebKit 验收与原生交接打包完成于 `int/desktop-ui-shell-161`（待 Track B cmux 执行与用户接受，详见[交付与双轨验收报告](../deliveries/161-desktop-ui-shell/README.md)）：
  - **实现与合并**：在基于 `main`（`b019f0993`）的 `int/desktop-ui-shell-161` 完成 Wave 1–5 全部 7 张实现票并入（`162` 合并 `4a470a455`、`163` 合并 `1a0b74397`、`164` 合并 `9cc512ee8`、`166` 合并 `a8c46f605`、`167` 合并 `1adc71db5` ＋ Wave 3 接线 `ba140b9c1`、`165` 合并 `09dae37f0`、`168` 合并 `97e4e7145`），全部票据 `crapper < 10`、`dryer` 0 重复、`mutator` + 手动对象字面量变异全杀。
  - **两轮双轴 `code-review`**：Round 1（`97e4e7145`）检出 6 项阻塞（`STD-1..4`、`SPEC-1..3`），于 `fix/161-code-review`（`95a5a6c59`，合并 `d1dfba99f`）闭环并通过复审（`review-161-spec` #36 = 0、`review-161-std` #37 = 0）；Round 2（`4269fce6f`，WebKit 缺陷修复后）复审再次 0 findings（`review-169-spec` #47 = 0、`review-169-std` #49 = 0）。
  - **轨道 A（Playwright WebKit 桩证据）**：**PASS（9/9 通过、0 缺陷）**。Round 1 RED（`d1dfba99f`，`.scratch/checks/169/webkit-acceptance/`）检出 4 项真实布局／焦点缺陷；`fix/169-webkit-defects`（`8a34f62f6`，合并为钉死产品候选 `4269fce6f`）修复；Round 2 GREEN（`4269fce6f`，`.scratch/checks/169/webkit-acceptance-r2/`）在未改夹具上 9/9 全绿；夹具与回执并入 `b93b55ee6`（零产品代码变动）。
  - **轨道 B（cmux 原生 `.app` 宿主验收）**：**未验证（受阻：当前 Herdr 会话未挂载 `mcp__cmux-cua__*`）**。已在 `4269fce6f` 上构建并 ad-hoc deep-seal 真实 debug `durio.app`（`codesign --verify --deep --strict --verbose=4` 退出 0，非 Tier A），并备好完整 cmux 交接工具包 `~/Durio-artifacts/ui-shell-161/native/`（`BUILD.json`、`BRIEF.md`、`repos-before.sha256`、`tools/*`、`kit-sha256.txt`）。
  - **门禁与边界**：最终 `pnpm check` exit 0（**2,777 通过** [Desktop TS 943、Gateway TS 65、Fixtures 155、Rust workspace 1,614]／0 失败／26 ignored）；相对 `main`（`b019f0993`）的 `crates/`、`packages/`、`apps/desktop/src-tauri/src/`、51 个既有 `*View.ts`、`apps/desktop/package.json`、`apps/desktop/index.html` 与 `apps/desktop/src/tokens.css` 均零改动（`src-tauri/` 仅改动 `tauri.conf.json` 与 `capabilities/default.json`）。`161`–`169` 全部保持 `open`，`main` 未改动，未推送、未写 GitHub。
- 2026-12-04，Track B cmux 原生验收三轮闭环与 S5 根修完成于 `int/desktop-ui-shell-161`（最新钉死产品候选 `464d03847`，详见[交付与双轨验收报告](../deliveries/161-desktop-ui-shell/README.md)）：
  - **S5 根修与局部授权边界**：Round 1（旧构建 `4269fce6f`，`native/` 209/209）实测 S0/S1 主路径/S2/S4/S6 部分通过、S5 失败。经双重复现确认，S5 终端空白系窗口完全遮挡挂起 `WKWebView` `rAF` 所致，S5 Monaco `⌘Z` 未撤销系 Tauri `2.12.5` 默认 macOS `Edit -> Undo` 菜单拦截所致。经用户局部授权在 `apps/desktop/src-tauri/src/native_menu.rs`（+ `main.rs` 3 行接入）与 `apps/desktop/src/editor/editHistoryMenu.ts` 根修，并在 `TerminalPanel.tsx`/`terminalLifecycle.ts` 补齐 `visibilitychange -> visible` 防御性刷新；经 S5 双轴复审 Round 2（`review-169-s5-r2-std` #67 = 0、`review-169-s5-r2-spec` #68 = 0）定稿产品候选 **`464d03847`**；其余全部受禁边界 diff 仍为空。
  - **Track A WebKit Round 3**：在 `464d03847` 上新增第 10 组 S5 流式终端保活 + `durio-edit-history` 撤销／重做／Find Widget 回落／xterm 拦截回归，实测 **10/10 PASS**（`98c21f0e1`，`webkit-r3/` 25/25 OK）。
  - **Track B cmux 原生 Round 2 & Round 3**：基于 `464d03847` 重建并 ad-hoc deep-seal 的同一份 `durio.app`（`601,124 KiB`，零重构建），Round 2（`native-r2/` 121/121 OK）验证 `R2-S0` 与 **`R2-S5` 全项 PASS**（非遮挡 40 行流式终端保活 + Monaco `⌘Z`/`⇧⌘Z` + `⌘F`/Composer 撤销）；Round 3（`native-r3/` 90/90 OK）按删除活跃 WAL/SHM 修订口径验证 **`R3-S3` PASS**（恢复壳层 + 9 行合法 JSON 隔离诊断包 + 核心库还原）、**`R3-S6` PASS**（`repo-alpha` + `repo-alpha-ws2` 2/1/1 追踪筛选）与 **`R3-S7` PASS**。三轮组合全覆盖 S0–S7。
  - **最终门禁与状态**：完整 `pnpm check` exit 0（**2,791 通过** [Desktop TS 951、Gateway TS 65、Fixtures 155、Rust workspace 1,620]／0 失败／26 ignored）。`161`–`169` 保持 `Status: ready-for-agent`、`State: open（已实现于 int/desktop-ui-shell-161，待用户接受）`；`main` 维持在 `b019f0993` 未改动；未推送、未写 GitHub。
- 2026-12-04，本地接受与结案：用户显式确认按选项 1 整批接受父规格 `161` 与子票 `162`–`169`（最终产品候选 `464d03847`，完整 `pnpm check` exit 0 共 2,791 通过／0 失败／26 ignored，双轴评审与复审均 0 findings，Track A WebKit R3 10/10 PASS，Track B cmux 原生三轮组合全覆盖 S0–S7 PASS）。本票与子票 `162`–`169` 正式本地置为 `State: closed`、`Resolution: completed（2026-12-04 用户接受）`，随后将 `main` 从 `b019f0993` 以 `git merge --ff-only` 快进至 `int/desktop-ui-shell-161`（保留 `int/desktop-ui-shell-161`，用 `git branch -d` 清理已合并的 `ticket/162..169` 与 `fix/*` 分支）；未推送、未写 GitHub。
- 2026-12-04，合入后全量双轴复审与 Swarm 整改闭环（产品提交 **`4ffd8370d`**，完整 SHA `4ffd8370d886d6f3b0d7c40e721fa1cefe170833`，详见[交付与双轨验收报告第 6 节](../deliveries/161-desktop-ui-shell/README.md)）：对 `232793b56` 开展三切片整改与交叉接线（UI 原语/46 图标全量采纳与 `Dialog` `<StrictMode>` 回焦修复、共享 `TONE_TO_DOT`、单源 `VerificationView` / `runStatus.ts` / `reconcileTraceDetail` 修复 Trace 工作目录筛选残留详情、`TitleBar` 会话标题、移除 `BootstrapShell` 未要求主题切换器与死代码/重复映射、macOS-only `native_menu.rs` 精简），经 Round 2 独立双轴复审双双通过（`review-std-r2` #32 = 0 hard violations、`review-spec-r2` #33 = 0 findings）；真实 pre-commit 完整 `pnpm check` exit 0 共 **2,809 通过** [Desktop TS 969、Gateway TS 65、Fixtures 155、Rust workspace 1,620]／0 失败／26 ignored，Playwright WebKit **10/10 PASS**，受禁边界零改动。`main` 已从 `232793b56` 以 `git merge --ff-only` 快进至 `4ffd8370d` 并清理已合并的 `fix/161-*` 分支；本票保持 `State: closed`、`Resolution: completed`、`Sync: pending`，未推送、未写 GitHub。
