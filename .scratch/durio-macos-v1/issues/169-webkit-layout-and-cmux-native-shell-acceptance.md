# 169：Playwright WebKit 多视口布局回归与 cmux 原生验收

ID: 169
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: 168
Parent: 161
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-02 从父规格 161 拆出，尚未批准实施；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: 171db2df6
Updated: 2026-12-02（从父规格 161 拆出，未批准实施）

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

- [ ] Playwright WebKit 夹具覆盖 `900×640`、`1100×760`、`1280×820`、`1279↔1280` 往返与 Custard／Husk 双主题，全部几何、非遮挡、滚动隔离、隐藏面板隔离、终端滚看、23 条命令跨页落焦／`Esc` 回焦与无障碍语义断言全绿。
- [ ] 真实 macOS `.app` bundle 在 cmux 中完成上述 6 组原生场景验证并留存候选 SHA、AX 树摘录、关键截图与必要宿主回读证据（大文件存 `~/Durio-artifacts/` 附 SHA-256），WebKit 桩证据与原生结果严格分栏记录、任何未测项如实标注未验证。
- [ ] 边界审计确认：`crates/`、`packages/`、`apps/desktop/src-tauri/src/` 与既有 51 个 `*View.ts` 相对 `main`（`171db2df6`）零业务改动，`apps/desktop/package.json` 零新增 runtime 依赖。
- [ ] 最终候选产品 SHA 通过完整 `pnpm check` exit 0，既有 **2,680 条通过用例**与 `26 ignored` 零回退、零删除。

## Comments

- 2026-12-02：从[父规格 161](161-desktop-ui-shell-alignment.md)拆出（Wave 6，Blocked by `168`），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。未修改产品代码、未推送、未写 GitHub。
