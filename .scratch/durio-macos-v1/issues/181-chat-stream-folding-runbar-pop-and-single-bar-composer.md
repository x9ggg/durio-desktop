# 181：对话主流折叠层级与内联卡片、单行 RunBar 上浮队列弹层及单底栏圆形发送 Composer

ID: 181
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: 180
Parent: 178
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-08 从父规格 178 拆出为 Wave 3 并行子票，Blocked by 180，ready-for-agent，尚未批准实施）
Implementation baseline: 531fddd38
Updated: 2026-12-08

父规格：[178：桌面前端内层组件、交互密度与设计稿全量精修对齐](178-desktop-ui-inner-components-and-design-alignment.md)（Wave 3，与 [182](182-filetree-pop-menu-editor-bars-and-terminal-drawer.md)、[183](183-settings-de-nesting-project-history-and-global-dialogs.md) 文件正交并行；**零后端／零协议／零 Schema／零新增 runtime 依赖改动**）。依据：[一轮原型](../prototypes/20-workbench-interaction/README.md)（`ChatMessage`、`ToolCall`、`ToolGroup`、`TurnFold`、`ChangeCard`、`PermissionPrompt`、`VerifyReport`、`RunBar`、`Composer`）、[票 20 Answer](20-workbench-prototype.md#answer)、[票 170](170-p2-execution-lifecycle-closing.md) 与 2026-12-08 Q4–Q6／Q8–Q10 裁定。

## What to build

将工作台中栏（欢迎页、对话主流 `ChatStreamView`、底部悬浮 `FloatingRunBar` 与 `ChatComposer`）完整重绘为设计稿交互形态：① 扩展 `runView.ts` / `chatStreamModel.ts` 纯展示投影，拆分工具调用的语义图标、中文动词、等宽目标路径／命令与连续步骤折叠组（`ToolGroup` / `TurnFold`），在对话流中把工具步改为无边框单行 `.du-tool-head`、展开仅显示 `.du-tool-body` 干净输出/Diff 并提供跳往 `Trace` 查看协议记录的链接；② Agent 回复接入 `#179` 的离线受控轻量 Markdown `RichText`（含 `.du-codeblock` 与复制原文），内联审批、改动批次卡、验证摘要分别对齐 `.du-perm`、`.du-cc`、`.du-vr`；③ `FloatingRunBar` 收敛为恒定 `38px` 单行主条，将 `#173` 排队重排／确认／取消收进向上弹出的 `.du-runbar-pop`；④ `ChatComposer` 合并上下两条工具栏为单一 `.du-composer-bar` 底栏，采用 Provider 中立动态占位文案与 `32×32` 圆形黄色发送／运行中空输入深色停止联动按钮。

## Blocked by

- [180：TitleBar 五动作收敛、左侧 SessionNav 单行树与「归档项目」正名及扁平横幅](180-titlebar-session-nav-and-flat-banners.md)

## Scope & Implementation Contracts

- **文件所有权范围（与同波次 `182`、`183` 完全不交叠）**：`apps/desktop/src/chat/*`、`apps/desktop/src/runs/runDisplayParts.tsx`、`apps/desktop/src/runView.ts`、`apps/desktop/src/runView.test.ts`、`apps/desktop/src/literalInput.test.ts`（仅同步 `ChatComposer` 自然语言输入框白名单文案/标识）；对 `runView.ts` 既有供 `TraceDetailPane`/`ProcessTab` 调用的函数保持向后兼容导出，供 Wave 4 消费。
- **结构化工具投影与三级静音折叠（`runView.ts` + `chatStreamModel.ts` + `ChatStreamView.tsx`，Q4、Q10）**：
  - 在 `runView.ts` / `chatStreamModel.ts` 新增面向对话流的结构化工具步投影：从 `ToolCallView` 解析工具类别图标与中文动词（`read`→`读取`、`write`→`写入`、`edit`→`编辑`、`bash`→`运行`、`dev_server`→`后台服务`，其余未知工具回退 `调用`）、等宽目标摘要（文件路径或命令首行摘要）、状态指示（运行中脉冲点、失败退出码、`Git 效果` 标记、已清理态）及告警说明（含 `#172` 暂停期间文件变化重规划提示与权限待重启提示）。
  - 移除每轮消息上方的 `第 N 轮 · 当前选中 · 追踪` 与 `● 已完成` 调试行；用户消息采用 `.du-msg.du-msg-user > .du-bubble`（若属 `#173` 追加指示，在气泡下以 `.du-meta` 显示 `排队中` / `已接受 · 等安全边界再生效` / `已加入执行`）；Agent 回复采用 `.du-msg.du-msg-ai` 包裹 `#179` `<RichText />`（流式输出实时平稳渲染，已清理时显示已清理说明，底部附模型标识 `.du-meta` 与悬停可见的复制原文按钮）。
  - **折叠规则（铁律）**：
    - 连续的常规已完成无错误工具调用聚合成 `ToolGroup`（`.du-group`，如 `读取了 3 个文件，运行了 1 条命令`）；当整轮 `Run` 已正常完成且无未决阻塞时，常规工具组折入 `TurnFold`（`.du-fold`）；
    - **自动豁免展开**：任何处于运行中、失败／拒绝／未执行（含 `#172` 暂停恢复磁盘核对重规划）、或被 `durio:focus-tool-call` 焦点定位命中的 `ToolCall`，必须直接暴露在外（或自动展开其所在 `ToolGroup`/`TurnFold` 并滚动落焦），绝不把错误或跳转目标藏进折叠层；
    - 在对话流点击展开单条 `.du-tool-head` 时，若尚未加载输出且内容未清理，自动调用 `tool_call_records` 并以 `.du-tool-body`（`.du-out` / `.du-line-add` / `.du-line-del`）呈现干净的命令与输出或 Diff，底部仅附一个轻链接 `在追踪中查看协议记录`（点击切换到 `Trace` 视图并聚焦该 Run/ToolCall），不再在聊天流渲染 12 行执行监督器／`call_id`／来源请求 `<Facts>` 表。
- **三类内联卡片与状态 `Notice` 对齐（Q10.3）**：
  - 越界审批 `ApprovalCard` 对齐 `.du-perm`（`PermissionPrompt`：暖黄 `.du-perm-h` 顶栏含类别 `Tag`、`.du-perm-cmd` 等宽命令块、结构化范围说明、高危风险提示与 `.du-perm-f` 底栏 `拒绝` / `允许并保存本工作目录规则` / `允许一次`；过时/失效审批按票 20 转为不可操作的 `.du-notice` 说明）；
  - 改动批次卡对齐 `.du-cc`（`ChangeCard`：`32×32` `file-diff` 图标块、批次摘要标题与状态、动作按钮 `查看变更` 展开右侧栏「改动」Tab 并定位该批次）；
  - 验证摘要条对齐紧凑 `.du-vr`（`VerifyReport` 头部计数汇总：`通过`/`失败`/`未验证` `Status` 徽标 + 点击展开右侧栏「验证」Tab）；
  - 暂停两态、正在停止、停止未决（含 `核实已退出`）、失联/休眠核对中（`#175`）与崩溃中断继续（新 Run）统一采用设计稿 `.du-notice` 三载体规范呈现。
- **单行 `FloatingRunBar` 与 `.du-runbar-pop` 上浮排队弹层（Q9）**：
  - 移除 `FloatingRunBar.tsx` 下方常驻堆叠的第二张 `QueuedRunsList` 卡片；主条始终保持 `38px` 单行 `.du-runbar-row`（左侧状态点/暂停图标 + 当前状态与步骤摘要 + `并发 X/Y` / `排队 N` / `追问待生效 N` 计数 + 展开箭头，右侧紧凑 `处理审批`/`核实已退出`/`暂停`/`继续`/`停止` 按钮）。
  - 点击主条（当存在排队项或待生效追问时）切换向上弹出的 `.du-runbar-pop` 浮层（`bottom: calc(100% + 6px)`，带 `box-shadow: var(--shadow-pop)`，按 `Esc` 收起），在浮层内完整承载 `#173` 排队项列表及其 `确认启动`、`上移`、`下移`、`取消` 操作；当队列中出现 `needsUserConfirm === true` 条目时自动默认展开浮层提醒用户。
- **单一底栏 `ChatComposer` 与圆形 `.du-send`／`.du-send-stop` 联动（Q8）**：
  - 删除顶部 `ComposerWorkspaceBar` 与原生 `<input type="checkbox">`；保留 `SendGate`、`ComposerStatusStrip`、追问二选一 `FollowUpChoiceBanner` 与非空时的 `.du-att-row` 附件芯片行。
  - 输入框采用 Provider 中立的设计稿动态占位文案与可读 `aria-label`：无续作任务时 `说说你想做什么`、续作既有任务且无活跃 Run 时 `继续这个任务，或说一个新目标`、当前存在活跃 Run 时 `补充说明，或排一个后续请求`（同步更新 `literalInput.test.ts` 的 `PROSE` 白名单）。
  - 底部合并为单一 `.du-composer-bar`：
    - 左侧：`+` `IconButton`（`加入当前编辑器选区`，无选区时给出清晰提示或触发快速选文件入口）、目标工作目录 `SelectChip`（`icon="folder"`，展示短 `workspaceLabel`，`title` 给出完整路径；多工作目录时点击通过 `.du-pop` 切换目标工作目录）、说明文件开关芯片（`icon="book"`，点击切换当前工作目录说明文件加载开关并以明确视觉与 `aria-pressed` 表达开/关态）、以及仅在 `task.line.continuing` 为真时显示的轻量 `新任务` 重置按钮；
    - 右侧：只读当前模型服务 `SelectChip`（`icon="cpu"`，点击直达设置 → 模型服务）+ **`32×32` 圆形按钮 `.du-send`**：
      - 当 `activeRun` 存在且 `input.trim() === ''` 且可停止时：渲染为深色圆形停止按钮 `.du-send.du-send-stop`（内部 `stop` 方块图标，`aria-label="停止当前执行"`，点击调用 `stop_run`）；
      - 其余情形（无活跃 Run，或虽有活跃 Run 但用户已键入非空文本准备发起 `#173` 追问／入队）：渲染为黄色圆形发送按钮 `.du-send`（内部 `arrow-up` 图标，无活跃 Run 时 `aria-label="发送"`，有活跃 Run 时 `aria-label="追加指示"`，不可发时 `:disabled`）。
  - 维持 `useDockHeight` 动态测量流底留白，确保最后一条消息、审批按钮与恢复面板在任何视口下均零遮挡。

## Acceptance Criteria

- [ ] `crates/`、`packages/`、`apps/desktop/src-tauri/` 与 `apps/desktop/package.json` 零改动；`literalInput.test.ts` 递归扫描全绿。
- [ ] 对话流单元测试覆盖：`ToolGroup` 连续常规步骤聚合计数、`TurnFold` 正常结束折叠、运行中／失败／未执行（含 `#172` 漂移重规划）／`durio:focus-tool-call` 命中步骤自动展开豁免、Agent 回复 `RichText` 接入与内容清理后抹除。
- [ ] `FloatingRunBar` 单元测试验证主条单行结构、排队项收进 `.du-runbar-pop`、`needsUserConfirm` 自动展开、`Esc` 收起，以及 `确认启动`/`上移`/`下移`/`取消` 全部回调原样工作。
- [ ] `ChatComposer` 单元测试验证单一底栏结构、Provider 中立三态占位文案、多工作目录 `.du-pop` 切换、说明文件开关芯片，以及「运行中空输入 = 圆形 `.du-send-stop` 停止，运行中非空输入 = 圆形 `.du-send` 提交 `#173` 追问／二选一／入队」的完整状态机。
- [ ] 变更纯函数通过 `crapper --threshold 10`、`dryer --threshold 0.8` 0 重复、`mutator` 变异 `KILLED`，完整 `scripts/agent-checks/heavy.sh pnpm check` exit 0。

## Comments

- 2026-12-08：从[父规格 178](178-desktop-ui-inner-components-and-design-alignment.md)拆出（Wave 3 并行子票，Blocked by [180](180-titlebar-session-nav-and-flat-banners.md)），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。未修改产品代码、未推送、未写 GitHub。
