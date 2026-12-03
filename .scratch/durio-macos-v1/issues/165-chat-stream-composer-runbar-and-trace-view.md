# 165：对话主流、悬浮 RunBar／Composer 与独立追踪视图分流

ID: 165
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-12-04 用户接受）
Assignee: none
Blocked by: 164
Parent: 161
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-04 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: 171db2df6
Updated: 2026-12-04（用户接受并快进合入 main）

父规格：[161：桌面前端 UI 壳层与设计稿对齐](161-desktop-ui-shell-alignment.md)（Wave 4，Blocked by `164`；零 Rust／协议／Schema 变更）。依据：[一轮原型](../prototypes/20-workbench-interaction/README.md)（对话流、`RunBar`、`Composer`、`Trace` 屏）、[票 20 Answer](20-workbench-prototype.md#answer)、[票 11 Answer](11-trace-and-usage.md#answer)、[GLOSSARY.md](../../../GLOSSARY.md) 与 [CODING_STANDARDS.md](../../../CODING_STANDARDS.md)。

## What to build

消费票 164 抽出的常驻共享 Run 状态宿主，将原 1,642 行的 `RunsPanel.tsx` 清晰分流为两处对齐原型 20 的界面：**工作台居中 `760px` 对话主流＋底部 `800px` 悬浮 `RunBar`/`Composer`**（聚焦人与 Agent 协作，保持纯文本输出、全量阻塞交互原地可达）与**独立全页「追踪视图」**（聚焦工程审计、Workspace 筛选、`RunPickBar` 多选、`RequestDetail`、`UsageCard`、`ContentCleanupBar` 与 `TraceExportButton`）；同时补齐 `HistorySearchPanel` 命中跨项目直达目标 Run 与 Git 操作记录 → 指定 ToolCall 焦点跳转，并按「零作弊、同票同步」原则维护相关静态源码测试。

## Blocked by

- [164：常驻共享 Run 宿主与左侧项目／会话融合树](164-shared-run-host-and-project-session-tree.md)

## Scope & Implementation Contracts

- **工作台对话主流（居中 `760px`）**：
  - **空会话／新会话态**：展示对齐原型 20 的 `Welcome` 视图（`Mark` 徽标、当前项目与工作目录概要、快捷打开文件夹／克隆仓库按钮、最近会话列表）与底部或居中 `Composer`。
  - **活跃会话流**：按时间正序展示所选会话的全部已加载 Turn：
    - 用户消息气泡（`run.input`，已清理内容时显示「内容已清理」）；
    - Agent 回复（**严格维持 React 纯文本节点＋`whitespace-pre-wrap`＋原样字面量复制语义，不做 Markdown 解析**）；
    - 可折叠工具调用步与 `GitEffect` 观察事实摘要；
    - 内联越界审批卡（`ApprovalCard` + `SaveAsRule` + 已失效审批不可操作提示）；
    - 改动批次摘要卡（展示变动数与审阅状态，点击展开右侧栏「改动」Tab 并定位该批次）；
    - 验证结果摘要条（严格区分 Run 结束／验证通过失败未验证／改动接受三类结论，点击展开右侧栏「验证」Tab）；
    - 暂停（`正在暂停`/`已暂停`）、停止链路（`停止未决`＋`核实已退出`）、断连与崩溃恢复（`RecoveryPanel` ＋ `继续（新 Run）`）状态 `Notice`。
  - **底部安全空间与阻塞动作可达性**：对话流底部预留真实 `padding-bottom` 匹配悬浮 `RunBar`＋`Composer` 高度，确保最后一条消息与审批／恢复按钮永不被遮挡；右侧栏关闭时全部阻塞交互（审批、暂停/继续、停止、遗留进程释放确认、未保存发送门禁 `SendGate`）均在对话区 100% 可达。
- **底部悬浮 `RunBar` 与 `Composer`（居中 `800px`）**：
  - `RunBar` 仅在当前会话/目标目录存在运行中、暂停中、待审批或停止未决 Run 时浮现于 `Composer` 之上，展示真实 Run 状态与 `RunControls`（`key={detail.run.id}`，不渲染无后端支持的多轮排队列表）。
  - `Composer` 集成目标工作目录选择片（`composerWorkspaceSelector`）、说明文件开关（`instructionsToggleView`）、下一步附件芯片列表（`attachmentLabel`）、当前模型服务只读状态芯片（点击直达「设置 → 模型服务与价格表」，不虚构多模型路由下拉）、自然语言输入框（保持 `literalInput.test.ts` 白名单匹配）与发送按钮（完整保留未保存缓冲 `SendGate` 三选一门禁）。
- **独立追踪视图（`ShellRoute = 'trace'`）**：
  - 承接全部底层请求审计、多选清理与导出能力：
    - 顶部／左侧工具栏包含按 Workspace 筛选（独立于左侧会话树全项目列表）、`RunPickBar`（日期／逐选多选，严格保留 `projectId + workspaceFilter` 作用域与不依赖 `revision` 契约）、`ContentCleanupBar`（严格保留 `key={runScopeId}` 与 `projectId + workspaceFilter` 作用域）与 `TraceExportButton`（JSON＋CSV）；
    - 中间为 Run 列表，点击任意 Run 在右侧 `440px` 详情栏展示 `TurnContextCard`／`ContextBreakdown`（`ContextRowView` 严格 `key={`${runId}:${row.ordinal}`}`）、逐次 `ModelRequest` 与 `Attempt`、`ToolCall` 与 `GitEffect`、`UsageCard`／`TaskUsageCard`（复用无 `revision` 依赖的 `usePriceBook`）；严守「缺失 ≠ 0」口径（`未返回`、`已知小计`、`部分估算`、`历史不完整`、`≈` 参考费用＋价格版本）。
  - **清理／彻底清除联动一致性**：在追踪页执行内容清理或彻底清除后，共享 Run 宿主同步抹除会话树摘要、对话主流流式缓存与追踪详情中的原内容，绝不漏出旧文本。
- **跨视图精准定位闭环**：
  - **历史搜索命中直达目标 Run**：补齐 `App.tsx` 的 `HistorySearchPanel` `onOpenHit`——在完成已归档项目解档、项目切换与未移除 Workspace 切换后，除更新 `selectedTask` 外，同步按命中 `runId`/`sessionId` 定位对话主流对应会话与目标 Run（覆盖命中不在当前首页分页时的定位／加载处理、已软移除 Workspace 历史回显，以及跨项目迟到响应隔离）。
  - **操作记录 → ToolCall 焦点跳转**：保持 `gitOperationLogView.ts` 的 `durio:focus-tool-call` 监听有效，从 Git 操作记录触发时切回可见会话或追踪详情并滚动聚焦目标 ToolCall。
- **静态源码测试严格同步（零作弊）**：
  - 严禁以空桥、注释骗正则或拼接全库源码通过检查。若 `ContentCleanupBar`／`RunPickBar`／`RunControls`／`ContextRowView`／`usePriceBook` 或自然语言输入框迁出 `RunsPanel.tsx` 至新的独立追踪或对话文件，须在**本票同步更新** `contentCleanupView.test.ts`、`runsPanelView.test.ts` 与 `literalInput.test.ts` 指向精确真实宿主文件（包含负断言核验目标文件内确实存在对应代码），并补充至少一条针对 `projectId + workspaceFilter` 清理作用域与历史命中定位目标 Run 的真实接线行为测试。

## Acceptance Criteria

- [x] 对话主流按原型 20 居中 `760px` 呈现当前会话多轮记录，Agent 回复保持纯文本 React 文本节点与字面量复制语义；悬浮 `RunBar`/`Composer` 不遮挡最后一条消息或审批按钮，且右侧栏折叠时所有阻塞动作（审批、暂停/继续、停止、恢复、`SendGate`）均可完成。
- [x] 独立追踪视图完整承接 Workspace 筛选、`RunPickBar` 多选、`ContentCleanupBar`（`key={runScopeId}` + `projectId/workspaceFilter`）、`TraceExportButton`、逐次 `ModelRequest`/`Attempt`/`ToolCall`/`TurnContext` 与 `UsageCard`/`TaskUsageCard`；清理后会话树、对话流与追踪详情同步清除旧文本。
- [x] `HistorySearchPanel` 命中后（含跨项目、已归档项目解档、已软移除 Workspace 与命中不在首页场景）能准确选中目标 Run 与对应会话／Task，且不会受跨项目迟到响应覆盖；`durio:focus-tool-call` 跳转正常工作。
- [x] `contentCleanupView.test.ts`、`runsPanelView.test.ts`、`literalInput.test.ts` 均指向真实所有权文件并全部通过（零空桥作弊），且新增真实作用域与历史定位测试通过。
- [x] 既有 51 个 `*View.ts` 与后端零改动，完整 `pnpm check` exit 0，既有 2,680 条用例零回退。

## Comments

- 2026-12-02：从[父规格 161](161-desktop-ui-shell-alignment.md)拆出（Wave 4，Blocked by `164`），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。未修改产品代码、未推送、未写 GitHub。
- 2026-12-03，Wave 4 实现与合并（分支 `ticket/165-chat-stream-composer-runbar-trace` @ `fc6e8ef45` [有序提交 `15aa9517e`／`fef0e7fc6`／`c0c0c7a98`／`fc6e8ef45`]，合并提交 `09dae37f0`，零后端／协议／Schema／runtime 依赖改动，待用户接受）：将原 `RunsPanel.tsx` 分流为居中 `760px` 对话主流（`apps/desktop/src/chat/ChatStreamView.tsx`、`ChatTurnControls.tsx`、`chatStreamModel.ts`，严格纯文本 `whitespace-pre-wrap`）、底部 `800px` 悬浮 `RunBar`／`Composer`（`FloatingRunBar.tsx`、`ChatComposer.tsx`）与独立全页追踪视图（`apps/desktop/src/trace/TraceView.tsx`、`TraceDetailPane.tsx`、`traceViewModel.ts`），并在 `runs/useRunHost.ts` 与 `runs/historyJump.ts` 补齐跨项目历史搜索直达目标 Run、清理联动缓存抹除及 `durio:focus-tool-call` 焦点路由，同步更新 `App.tsx` 与 `styles.css`。证据目录 `.scratch/checks/165/`：RED `red-history-jump/receipt.json`、`red-chat-stream/receipt.json`、`red-trace-view/receipt.json`；GREEN `green-history-jump/receipt.json`、`green-chat-stream/receipt.json`、`green-trace-view/receipt.json`、`green-165-final/receipt.json`；手动 TS 对象字面量变异（`historyJump.ts` `cancel` 箭头置空）`mutant-history-cancel-v2/receipt.json` 与 `compare-history-cancel-v2-report.json`（`KILLED`，killedBy `HistorySearchPanel handles unarchive/switch refusals, erased run detail, project-only hits, and explicit cancel`）。质量度量：`crapper` 涉及与新增模块（`runs/`、`chat/`、`trace/`、`RunsPanel.tsx`）最高 CC = `9`、全部函数 CRAP < 10；`dryer` 报 0 处重复；`mutator --no-coverage --timeout-factor 3` 击杀 `traceViewModel.ts` 17/19（89.5%）、`historyJump.ts` 28/34（82.4%，另手动 `cancel` 变异 `KILLED`）、`chatStreamModel.ts` 53/66（80.3%）。零作弊静态护栏测试同步指向真实宿主：`contentCleanupView.test.ts` → `trace/TraceView.tsx` + `runs/useRunHost.ts`；`runsPanelView.test.ts` → `trace/TraceView.tsx`、`runs/useRunHost.ts`、`trace/TraceDetailPane.tsx`、`chat/FloatingRunBar.tsx`、`UsageCard.tsx`；`literalInput.test.ts` → 4 项 `PROSE` 白名单迁至 `chat/ChatComposer.tsx`；`runs/sidebarAndHost.test.ts` 覆盖 `useRunHost.ts`、`chat/`、`trace/TraceView.tsx` 与 `App.tsx`。`int/desktop-ui-shell-161` 合入后完整 `pnpm check` exit 0（**2,754 通过** [Desktop TS 920、Gateway TS 65、Fixtures 155、Rust workspace 1,614]／0 失败／26 ignored），受禁边界 diff 为空（`apps/desktop/src-tauri/` 仅改动票 163 的 2 份 JSON）。保持 `Status: ready-for-agent`、`State: open（已实现于 int/desktop-ui-shell-161，待用户接受）`；未推送、未写 GitHub。
- 2026-12-04，本地接受与结案：用户按选项 1 整批接受规格 `161`（`162`–`169`，最终产品候选 `464d03847`），本票正式置为本地 `closed`／`completed` 并随 `int/desktop-ui-shell-161` 快进合入 `main`；未推送、未写 GitHub。
