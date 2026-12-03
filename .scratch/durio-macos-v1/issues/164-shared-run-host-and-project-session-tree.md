# 164：常驻共享 Run 宿主与左侧项目／会话融合树

ID: 164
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

父规格：[161：桌面前端 UI 壳层与设计稿对齐](161-desktop-ui-shell-alignment.md)（Wave 3，与 [166](166-editor-split-terminal-drawer-and-theme-sync.md)、[167](167-standalone-settings-project-and-history-views.md) 并行；零 Rust／协议／Schema 变更）。依据：[一轮原型](../prototypes/20-workbench-interaction/README.md)（`SessionNav`、`app.js`）、[票 20 Answer](20-workbench-prototype.md#answer)、[规格 141](141-multi-project-and-multi-workspace.md)、[GLOSSARY.md](../../../GLOSSARY.md) 与 [CODING_STANDARDS.md](../../../CODING_STANDARDS.md)。

## What to build

从 `RunsPanel.tsx` 中抽出单一常驻共享 Run 状态宿主（统一持有 `EVENT_RUN_CHANGED`／`EVENT_RUN_OUTPUT`／`EVENT_GATEWAY_STATUS` 订阅、100-Run 分页 `useRunList` 与 `hasMore`、三类独立选择态、受理幂等与详情读取），在不新增后端协议的前提下，将左侧栏重构为对齐原型 20 视觉语言的单棵「项目／会话融合树」：活动项目按置顶＋最近排序，当前选中项目在树内展开独立滚动的会话子区（按 `(projectId, sessionId)` 归并当前项目已读 Run、支持「+ 新会话」空白撰写态与「加载更早记录」翻页），保留全部既有项目管理、已归档项目与会话只读区，并在最底部固定 3 个真实入口（设置、追踪、历史搜索）。

## Blocked by

- [163：macOS Overlay 满屏壳层、五页路由与常驻门禁](163-macos-overlay-shell-routing-and-global-gates.md)

## Scope & Implementation Contracts

- **单一常驻共享 Run 状态宿主**：
  - 将原 `RunsPanel.tsx` 内的 Run 列表分页（`useRunList`，`store/runs.rs` 每页 100 条）、实时输出流、状态事件监听、Run 详情读取与价格表/清理刷新协调抽为常驻共享状态层，供左侧会话树、对话主流（票 165）、右侧栏（票 168）与独立追踪页（票 165）共同读取同一份权威状态。
  - `useRunList` 必须显式暴露 `hasMore`（`RunPage.next !== null`），并与 Trace 自己的按 Workspace 筛选明确分离（侧栏会话始终基于当前项目的全项目 Run 列表，避免在 Trace 筛选单个目录后误删侧栏其他目录会话）。
  - 每次分页回包、流事件与错误均校验当前 `scopeKey`；切换项目当帧即隔离旧选择，绝不把 A→B 切换后迟到的 A 页数据回灌进 B 项目。
- **按 `(projectId, sessionId)` 归并的纯逻辑投影与护栏**：
  - 新增纯 TS 会话归并模块（不改既有 51 个 `*View.ts`）：对当前项目已加载的 `RunSummary[]` 按 `(projectId, sessionId)` 归并，会话顺序按该会话最近一条 Run 的时间降序排列。
  - **跨 100-Run 分页边界**：即使单个长会话占满当前页导致新翻页新增会话数为 0，只要 `hasMore` 为真，列表末尾的「加载更早记录」按钮仍保持可用。
  - **标题与清理语义**：仅当该会话已加载的 Run 中包含起始轮（`turnSeq === 1`）时标为首轮标题，否则使用最早已读/最近输入并明确标明（`turnSeq` 是 Task 内轮次，不伪造通用会话序号）；当 `contentClearedAt !== null` 时，会话树标题与预览同步清空为「内容已清理」态，绝不泄露旧输入文本。
  - **零 N+1 请求的状态指示**：禁止为补标题或橙环对每一行请求 `run_detail`／`task_runs`；运行/失败/完成指示直读 `RunSummary.status`，暂停与停止未决直读 `RunSummary.pause` 与 `RunSummary.stopRequest`/`unsettledProcesses`，待审批空心橙环（`.du-ring-dot`）仅取已加载 `RunDetail.approvals` 中的 pending 状态。
- **三类选择分离与「+ 新会话」空白撰写态**：
  - 严格分离三种选择：① 会话浏览选择（`selectedSessionKey`）、② 下轮续作绑定（`selectedTaskId` / 目标 Workspace，决定发送续作目标与 Verification 作用域）、③ Trace 批量选定（`RunPick`）。
  - 点击「+ 新会话」：除调用既有 `resetTaskSelection` 将 `task` 置 `null` 外，显式切入空白撰写态并清空/隔离当前浏览的旧 Run 详情与操作按钮（防止 `turnContextView.ts:144` 保留旧 `run` 导致旧详情冒充新会话）；待发草稿与附件去向明确保留并可见，绝不静默吞掉；实际发送经宿主受理后，新会话立即出现在会话树顶部（兼容刚受理但列表尚未完成重读的窗口）。
- **左侧栏视觉与功能保真（`ProjectSidebar.tsx`）**：
  - 保留 `ProjectSidebar.tsx` 宿主路径与 `projectView.test.ts` 契约（`loadArchivedProjectRuns`、`archivedRunRow`、禁止 `workspaceIds.map(`）；继续复用 `splitProjects`／`projectRowView` 与全部项目管理能力（打开文件夹 `+`、克隆仓库…、`#` 切换、置顶、行内重命名、打开项目页按钮、活跃资源确认、归档与从归档恢复／停止活跃资源，含已软移除 Workspace 历史）。
  - 当前项目会话子区采用独立滚动容器，防止长会话列表把其他项目与底栏挤出视口；高频切换项目时保持焦点与滚动位置稳定。
  - 侧栏底栏严格按 A2 零占位裁剪，仅固定 3 个真实入口按钮：**设置**、**追踪**、**历史搜索**（均带可读中文 `aria-label` 与当前激活态 `aria-current`），右侧显示精简应用版本标识（不虚构「记忆」「技能与 MCP」「全局任务」入口）。

## Acceptance Criteria

- [x] 既有 51 个 `*View.ts`、Rust 宿主与协议零改动；`ProjectSidebar.tsx` 保留全部既有项目管理与归档能力且 `projectView.test.ts` 原样通过。
- [x] 新增纯 TS 单元测试覆盖：100-Run 分页单会话跨页、`hasMore` 在新增会话数为 0 时仍可继续翻页、首轮 vs 未读至起始轮标题规则、`contentClearedAt !== null` 摘要同步抹除、A→B 切项目迟到页与错误隔离、刚受理尚未回读列表的即时呈现、新会话空白态不漏旧详情且不吞待发草稿/附件、以及软移除目录历史展示。
- [x] 左侧融合树不因渲染会话列表产生逐行 `run_detail`／`task_runs` N+1 调用；暂停、停止未决与已读待审批橙环各自语义独立、不只靠颜色表达。
- [x] 侧栏底栏仅暴露「设置」「追踪」「历史搜索」3 个真实入口并正确驱动壳层五页路由，零占位按钮。
- [x] 完整 `pnpm check` exit 0，既有 2,680 条用例零回退。

## Comments

- 2026-12-02：从[父规格 161](161-desktop-ui-shell-alignment.md)拆出（Wave 3，Blocked by `163`，与 `166`/`167` 并行），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。未修改产品代码、未推送、未写 GitHub。
- 2026-12-03，Wave 3 实现、合并与壳层接线（分支 `ticket/164-shared-run-host-and-session-tree` @ `db3f7d8c0` [有序提交 `3e6964615`／`09710b149`／`e64487ed7`／`db3f7d8c0`]，合并提交 `9cc512ee8`，Wave 3 统一接线提交 `ba140b9c1`，零后端／协议／Schema／runtime 依赖改动，待用户接受）：抽出 `apps/desktop/src/runs/` 单一常驻共享 Run 状态宿主（`useRunHost`、`sessionTree`、`runListController`、`runSelection`、`runDetailController`、`sidebarFooter`、`runs.css`），重构 `ProjectSidebar.tsx` 为项目／会话融合树（独立滚动会话子区、`+ 新会话`、`加载更早记录`、零 N+1 详情调用、固定 3 入口底栏），并将 `RunsPanel.tsx` 与 `App.tsx` 统一接入单一提升的 `runHost`（含 `TitleBar.onNewSession`、`ProjectSidebar` 与 `selectedTask`／`reviewSession` 同步）。证据目录 `.scratch/checks/164/`：`red-runs-core/receipt.json`、`green-runs-core/receipt.json`、`green-runs-final/receipt.json`、`green-runs-v2/receipt.json`、手动 TS 对象字面量变异 `mutant-new-session-detail-leak-v2/receipt.json` 与 `compare-new-session-detail-leak-v2-report.json`（`KILLED`，exit 0）。质量度量：`crapper --threshold 10` 全过（纯模块 32 个函数 100.0% 覆盖，最高 CRAP 9.0）；`dryer --threshold 0.8` 报 0 处重复；`mutator --timeout-factor 3` 在 `runDetailController.ts` 与 `runListController.ts` 100% 击杀、`runSelection.ts`（34/36，仅 2 处非空 ID 等价 `?? -> ||`）与 `sessionTree.ts`（仅 3 处等价 `?? -> ||`）零真实存活，另手动变异 `KILLED`。`int/desktop-ui-shell-161` 接线后完整 `pnpm check` exit 0（**2,742 通过** [Desktop TS 908、Gateway TS 65、Fixtures 155、Rust workspace 1,614]／0 失败／26 ignored），受禁边界 diff 为空（`apps/desktop/src-tauri/` 仅改动票 163 的 2 份 JSON）。保持 `Status: ready-for-agent`、`State: open（已实现于 int/desktop-ui-shell-161，待用户接受）`；未推送、未写 GitHub。
- 2026-12-04，本地接受与结案：用户按选项 1 整批接受规格 `161`（`162`–`169`，最终产品候选 `464d03847`），本票正式置为本地 `closed`／`completed` 并随 `int/desktop-ui-shell-161` 快进合入 `main`；未推送、未写 GitHub。
