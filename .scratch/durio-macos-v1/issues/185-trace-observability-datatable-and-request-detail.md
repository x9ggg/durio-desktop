# 185：独立追踪页观测表格（StatTiles + DataTable）与右侧分段 RequestDetail 对齐

ID: 185
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: 181, 183
Parent: 178
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-08 从父规格 178 拆出为 Wave 4 并行子票，Blocked by 181, 183，ready-for-agent，尚未批准实施）
Implementation baseline: 531fddd38
Updated: 2026-12-08

父规格：[178：桌面前端内层组件、交互密度与设计稿全量精修对齐](178-desktop-ui-inner-components-and-design-alignment.md)（Wave 4，与 [184](184-right-panel-four-tabs-design-system-alignment.md) 文件正交并行；**零后端／零协议／零 Schema／零新增 runtime 依赖改动**）。依据：[一轮原型](../prototypes/20-workbench-interaction/README.md)（`TraceScreen`：`.du-obs`、`StatTiles`、`DataTable`、`RequestDetail`、`Waterfall`、`CodeBlock`）、[票 11 Answer](11-trace-and-usage.md#answer)、[票 125](125-data-lifecycle.md) 与 2026-12-08 Q4／Q13.1 裁定。

## What to build

在不修改任何后端协议、严格保留 100-Run 分页（百万条 Run 性能保障、零 N+1 请求）与 `RunPick` 批量清理／导出作用域契约的前提下，将独立追踪视图（`TraceView` + `TraceDetailPane`）从臃肿的调试卡片堆叠彻底重绘为设计稿观测台形态：① 中栏改为 `.du-obs` 布局——顶部范围面包屑/标题与工作目录 `.du-select` 筛选 + `StatTiles` KPI 统计砖 + 紧凑多选/清理/导出操作栏 + **Run 级高密度 `DataTable`（`.du-dt`）**；② 右侧 `440px` 详情栏改为设计稿 `.du-rd`（`RequestDetail`）三分段面板（`请求与尝试` | `上下文与工具` | `绑定与规则`），承接从工作台对话流移出的全部底层协议事实（`executionSupervisor`、`call_id`、授权边界、进程收束、脱敏字段、采集缺口、`.du-wf` 尝试时间线与 `.du-codeblock` 原始请求/响应负载）。

## Blocked by

- [181：对话主流折叠层级与内联卡片、单行 RunBar 上浮队列弹层及单底栏圆形发送 Composer](181-chat-stream-folding-runbar-pop-and-single-bar-composer.md)
- [183：设置页内嵌面板去套娃与 SettingRow 化、独立项目／历史页及全局弹窗对齐](183-settings-de-nesting-project-history-and-global-dialogs.md)

## Scope & Implementation Contracts

- **文件所有权范围（与同波次 `184` 完全不交叠）**：`apps/desktop/src/trace/*`、`apps/desktop/src/ContentCleanupBar.tsx`、`apps/desktop/src/TraceExportButton.tsx`、`apps/desktop/src/contentCleanupView.test.ts`、`apps/desktop/src/runsPanelView.test.ts`。
- **中栏 `.du-obs` 观测页与 Run 级 `DataTable`（`TraceView.tsx` + `ContentCleanupBar.tsx` + `TraceExportButton.tsx`，Q13.1）**：
  - **顶部 `.du-obs-h` 头部**：左侧展示当前项目范围面包屑 `.du-crumb`、标题与当前筛选作用域说明；右侧采用 `#179` `.du-select` 承载按工作目录筛选（切换工作目录时继续通过 `reconcileTraceDetail` 清理不匹配旧详情，零残留）。
  - **`StatTiles` KPI 行**：展示已加载 Run 数（及 `hasMore` 分页状态）、已加载模型调用数、已清理内容计数、记录缺口／停止未决计数。
  - **紧凑选择、清理与导出栏**：
    - `RunPickBar` 保持**不接收 `revision` 参数**（守住百万条 Run 下不随 `EVENT_RUN_CHANGED` 重算计数的 `runsPanelView.test.ts` 契约），日期输入与按钮切换为紧凑 `.du-field-box` / `Button`；
    - `ContentCleanupBar` 保持 `key={runScopeId}` 与 `projectId` + `workspaceFilter` 作用域（守住 `contentCleanupView.test.ts`），两类清除（**追踪内容清理** vs **追踪彻底清除**）的确认框统一采用 `.du-dialog` 规范并完整保留共享附件引用提示与逐选拒绝「本次未清理任何 Run」文案；
    - `TraceExportButton`（导出 JSON＋附件／CSV）统一采用设计系统 `Button`（`icon="download"`）。
  - **高密度 `DataTable`（`.du-dt`）替换臃肿 Run 卡片流**：
    - 使用 `#179` `DataTable`（`.du-dt-wrap > table.du-dt`），列为：勾选框列（`aria-label="选中此 Run"`，绑定 `togglePick`）、时间/序号、轮次与输入摘要（含 `#173` 关联追问标记；若 `contentClearedAt !== null` 显示已清理态绝不漏旧文）、工作目录 `Tag`（标明 `· 已移除` 如适用）、模型调用数（`.du-num`）、状态／缺口（`StatusDot` + 暂停/停止未决/崩溃重整简述，在途可停止 Run 附紧凑停止动作）；
    - 选中行高亮 `.du-dt-on`（左侧 `2px` `--durio-edge` 边条），支持点击与键盘 `Enter`/`Space` 切换右侧详情，滚动容器 `nearBottom` 自动继续加载下一页 100 条 Run。
- **右侧 `440px` `.du-rd`（`RequestDetail`）三分段详情栏（`TraceDetailPane.tsx` + `traceViewModel.ts`，Q4、Q13.1）**：
  - 顶部 `.du-rd-h` + `.du-rd-meta`：展示当前选中 Run 的标题、状态（`traceState`）、工作目录与时间骨架；若存在活跃控制或遗留进程，紧接呈现 `RunControls`（严格保留 `key={detail.run.id}`）与 `RecoveryPanel`。
  - `.du-rd-tabs` `Segmented`（`role="tablist"`）切换三个清晰分组：
    1. **`请求与尝试`（默认页签）**：顶部展示 Task 范围汇总，随后逐次列出 `ModelRequestView` 及其 `AttemptView[]`——包含 `.du-wf`（`Waterfall` 尝试耗时与失败/流中断状态条）、用量与参考费用（严守「缺失 ≠ 0」与价格版本说明）、`.du-kv2` 参数/凭证版本/脱敏/采集缺口表（无 final 事件明确写 `无 final 事件（采集缺口）`），以及按需读取的 `.du-codeblock` 原始请求与响应 JSON/流记录（已清理时明确显示内容已清理但骨架与用量保留）。
    2. **`上下文与工具`**：顶部渲染 `ContextBreakdownView`（严格保留 `testId="context-breakdown"`）与下轮说明文件加载开关，下方以 `.du-pm` 可折叠行渲染逐条 `ContextRowView`（严格保留 `key={`${detail.run.id}:${row.ordinal}`}` 与按需读取交给模型的内容）；紧接列出该 Run 的全部越界审批、`ChangeBatch`（含最早可恢复提示与批次固定 `Switch`）及全部 `ToolCall`（完整呈现 `.du-kv2` 底层协议事实：`executionSupervisor`、`call_id`、有效授权、补充授权来源、宿主停止原因、进程收束与 `.du-codeblock` 完整输出）。**当收到 `durio:focus-tool-call` 或从对话流点击「在追踪中查看协议记录」跳转时，自动切至 `上下文与工具` 分组并滚动聚焦目标 `ToolCall`**。
    3. **`绑定与规则`**：以 `.du-kv2` 呈现完整 `ProviderBinding`（Provider、SDK/Adapter 版本、模型服务、协议、上游与中继端点、凭证来源与参数），并在下方展示当前工作目录的 `RulesList`（保留零静默吞错契约）。

## Acceptance Criteria

- [ ] `crates/`、`packages/`、`apps/desktop/src-tauri/` 与 `apps/desktop/package.json` 零改动；`contentCleanupView.test.ts` 与 `runsPanelView.test.ts` 全部静态与行为断言通过（零空壳绕过）。
- [ ] `TraceView` 中栏以 `.du-dt` `DataTable` 呈现 Run 列表，逐项勾选、按日期前全选、工作目录筛选（2/1/1 过滤与失配详情自动清空）、100-Run 滚动翻页、内容清理/彻底清除（含确认 `.du-dialog` 与清理后摘要即时抹除）及导出均 100% 正常工作。
- [ ] `TraceDetailPane` 采用 `440px` `.du-rd` 三分段结构，所有从对话流精简移出的底层协议字段（`ProviderBinding`、`ToolCall` 执行监督器与 `call_id`、`Attempt` 原始负载与采集缺口）在追踪详情中 100% 完整可查，且 `durio:focus-tool-call` 跨页跳转能自动切入 `上下文与工具` 分组并高亮目标 `ToolCall`。
- [ ] 变更纯函数通过 `crapper --threshold 10`、`dryer --threshold 0.8` 0 重复、`mutator` 变异 `KILLED`，完整 `scripts/agent-checks/heavy.sh pnpm check` exit 0。

## Comments

- 2026-12-08：从[父规格 178](178-desktop-ui-inner-components-and-design-alignment.md)拆出（Wave 4 并行子票，Blocked by [181](181-chat-stream-folding-runbar-pop-and-single-bar-composer.md)、[183](183-settings-de-nesting-project-history-and-global-dialogs.md)），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。未修改产品代码、未推送、未写 GitHub。
