# 168：右侧栏 4 Tab、唯一 Verification 与 23 条命令全量接线

ID: 168
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: 165, 166, 167
Parent: 161
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-02 从父规格 161 拆出，尚未批准实施；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: 171db2df6
Updated: 2026-12-02（从父规格 161 拆出，未批准实施）

父规格：[161：桌面前端 UI 壳层与设计稿对齐](161-desktop-ui-shell-alignment.md)（Wave 5，聚合 [165](165-chat-stream-composer-runbar-and-trace-view.md)、[166](166-editor-split-terminal-drawer-and-theme-sync.md)、[167](167-standalone-settings-project-and-history-views.md)；零 Rust／协议／Schema 变更）。依据：[一轮原型](../prototypes/20-workbench-interaction/README.md)（`SidePanel`）、[二轮原型](../prototypes/28-workbench-interaction/README.md)（双范围改动 Tab、文件级接受/拒绝、hunk 仅导航）、[规格 154 票 160](160-quick-open-workbench-commands.md) 与 [CODING_STANDARDS.md](../../../CODING_STANDARDS.md)。

## What to build

落地工作台右侧可折叠 4 Tab 面板（`320px`，详情／Diff 时支持加宽至 `440px`，默认折叠，零占位 Tab），收拢改动审阅＋Git 完整面板、全局唯一的 `VerificationPanel` 实例、当前 Run 过程摘要与用量概览；全量打通 `workbenchCommandView.ts` 全部 23 条工作台命令从任意五页触发的「切路由 → 展对应面板与内层 Tab → DOM 可见就绪后消费单次 seq 落焦 → `Esc` 回焦」确定性管道，并彻底清除 `App.tsx` 中全部历史竖排卡片与过渡代码。

## Blocked by

- [165：对话主流、悬浮 RunBar／Composer 与独立追踪视图分流](165-chat-stream-composer-runbar-and-trace-view.md)
- [166：分栏文件树／Monaco 编辑器／状态栏、终端抽屉与双主题同步](166-editor-split-terminal-drawer-and-theme-sync.md)
- [167：独立设置视图、项目页与历史搜索页壳层对齐](167-standalone-settings-project-and-history-views.md)

## Scope & Implementation Contracts

- **右侧可折叠面板 4 真实 Tab（严守 A2 零占位，无「子智能体」Tab）**：
  - 使用语义 `role="tablist"` / `role="tab"` / `aria-selected` / `role="tabpanel"` 与顶栏关闭按钮，默认折叠；查看内联 Diff 或展开长详情时支持切换至 `440px` 宽栏，并受票 163 响应式互斥规则管辖（与编辑器分栏共用右侧槽位）。
  - **Tab 1 — 改动（`changes`，保留 `ReviewPanel.tsx` 宿主）**：
    - 完整承接原型 28 双范围分段切换（`本会话批次改动` | `仓库未提交改动`）、文件级 `接受此文件`／`拒绝此文件` 与整批操作、恢复预检与暂缓二选一出口（`只恢复无冲突项` / `手动合并`）、恢复后 Git 重读（`rereadGit={files.control.git.reread}` 与 `executeRestore`，守住 `reviewRestore.test.ts` 与 `watchCoalesce.test.ts`）；
    - 内联 `DiffView` 遵循原型 28（hunk 仅导航 `上一处`/`下一处`）并跟随 Custard/Husk 双主题；
    - 仓库范围下完整承接 `GitChangesPanel`、`GitCommitBox`（守住 `GitCommitBox.test.ts`）、`GitBranchPicker`、`GitOperationBar`、`GitHistoryPanel`、`GitOperationLog`（点击 ToolCall 触发票 165 的 `durio:focus-tool-call` 跳转）以及非 Git 目录时的「初始化 Git…」。
  - **Tab 2 — 验证（`verification`，承载唯一 `VerificationPanel.tsx` 实例）**：
    - 全应用仅此一处挂载 `VerificationPanel`（绑定当前选中 Task 作用域，守住 `watchCoalesce.test.ts`），与项目页 `data-section="verification"` 入口及对话主流验证摘要条联动，点击即切回工作台并展开本 Tab。
  - **Tab 3 — 过程（`steps`）**：
    - 消费票 164 共享 Run 宿主，展示当前选中 Run 的步骤、工具调用与 Git 效果摘要、暂停/控制历史、工作目录权限规则（`RulesList`）与遗留进程恢复摘要，提供「在追踪中查看完整请求」直达独立追踪页并锁定同一 Run。
  - **Tab 4 — 用量（`usage`）**：
    - 消费共享 Run 宿主与既有 `UsageCard`/`TaskUsageCard`/`ContextBreakdown`，明确标示 Task 与单次请求范围、覆盖、缺失（`未返回` / `部分估算`）与参考费用版本口径，提供「在追踪中查看明细」直达独立追踪页。
- **23 条工作台命令全量落焦闭环（零修改 `workbenchCommandView.ts`）**：
  - 逐条核对并接线 `WORKBENCH_COMMAND_IDS` 全部 23 条命令，确保从任意五页（含 `settings` 与 `trace`）通过 `⌘⇧P` 或 `⌘P >` 执行均准确命中目标、真实聚焦且 `Esc` 焦点回到触发元素：
    - 视图与面板（12）：`view.workbench`/`view.project`/`view.history` 切路由；`panel.focusFileTree`/`panel.focusSearch`/`panel.focusReplace` 切至 `workbench` → 展编辑器分栏＋文件树 → 切对应内层 Tab → 落焦；`panel.modelService`/`panel.toolchain`/`panel.dataManagement`/`panel.globalInstructions` 切至 `settings` → 选对应分组 → 落焦；`quickOpen.files`/`quickOpen.projects` 保持 `keepOpen` 模式切换；
    - 项目与工作目录（4）：`project.openFolder`/`project.cloneRepository`/`project.addWorkspace` 保持既有动作；`project.viewArchived` 展开左侧栏 → 展开并滚动聚焦「已归档的项目与会话」；
    - 编辑器与 Git（7）：`editor.save`/`editor.closeTab`/`editor.toggleEol` 直接操作当前活动标签；`git.refresh`/`git.init` 保持既有动作；`git.focusCommitBox`/`git.openBranchPicker` 切至 `workbench` → 展开右侧栏「改动」Tab → 切「仓库未提交改动」范围 → DOM 就绪后聚焦提交框或打开分支选择器。
  - 补全单测验证全部 23 条命令在五页各路由下的路由动作、目标面板展开状态、焦点序列消费与不可用理由透传。
- **收口 `App.tsx` 旧竖排调试壳**：
  - 确认所有替代入口与命令全部接通后，彻底移除 `App.tsx` 中残留的旧竖排 `<Panel>` 调试卡片布局、旧 3-tab 顶部工作台切换卡与 `scrollIntoView(ref)` 顶层面板跳转代码。

## Acceptance Criteria

- [ ] 右侧可折叠面板完整承载 4 个真实 Tab（`改动` / `验证` / `过程` / `用量`），无「子智能体」或任何占位入口；`reviewRestore.test.ts`、`watchCoalesce.test.ts`、`GitCommitBox.test.ts` 全部原样通过。
- [ ] 全应用仅存在唯一 `VerificationPanel` 实例，从项目页「验证命令」与对话流验证摘要点击均可切回工作台并展开右侧栏「验证」Tab，作用域与当前选中 Task 一致。
- [ ] `WORKBENCH_COMMAND_IDS` 全部 23 条命令经单测与交互核对覆盖从 `workbench`/`settings`/`trace`/`project`/`history` 五页触发的路由切换、面板展开、内层 Tab 切换、真实 DOM 落焦与 `Esc` 回焦，且 `workbenchCommandView.ts` 本身零改动。
- [ ] `App.tsx` 已完全收拢为满屏桌面壳，零残留竖排调试卡片。
- [ ] 既有 51 个 `*View.ts` 与后端代码零改动，完整 `pnpm check` exit 0，既有 2,680 条用例零回退。

## Comments

- 2026-12-02：从[父规格 161](161-desktop-ui-shell-alignment.md)拆出（Wave 5，Blocked by `165, 166, 167`），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。未修改产品代码、未推送、未写 GitHub。
