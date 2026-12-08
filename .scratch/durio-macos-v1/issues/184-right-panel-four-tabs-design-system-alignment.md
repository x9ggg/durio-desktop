# 184：右侧栏四标签页（改动／验证／过程／用量）与检查点时间轴组件级对齐

ID: 184
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: 181, 182
Parent: 178
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-08 从父规格 178 拆出为 Wave 4 并行子票，Blocked by 181, 182，ready-for-agent，尚未批准实施）
Implementation baseline: 531fddd38
Updated: 2026-12-08

父规格：[178：桌面前端内层组件、交互密度与设计稿全量精修对齐](178-desktop-ui-inner-components-and-design-alignment.md)（Wave 4，与 [185](185-trace-observability-datatable-and-request-detail.md) 文件正交并行；**零后端／零协议／零 Schema／零新增 runtime 依赖改动**）。依据：[一轮原型](../prototypes/20-workbench-interaction/README.md)（`SidePanel`、`ChangeList`、`DiffView`、`CheckpointList`、`CommitBox`、`BranchPicker`、`VerifyReport`、`StepList`、`StatList`、`ContextBreakdown`）、[二轮原型](../prototypes/28-workbench-interaction/README.md) 与 2026-12-08 Q4／Q11 裁定。

## What to build

将右侧可折叠面板（`RightPanel` 的 `改动`、`验证`、`过程`、`用量` 四个真实标签页）全面切换为设计系统组件，消除调试字段堆砌：① `改动` Tab 保留双范围 `Segmented`（`本会话批次改动` | `仓库未提交改动`）与票 28 逐文件接受/拒绝契约，移除文件卡片上裸露的 `runId`/`baselineId`/`ckpt`/字节数表，改用 `.du-change` 单行文件列表＋`.du-dv` 内联 Diff＋底部 `.du-cp` `CheckpointList` 检查点时间轴（承载批次固定与恢复），仓库未提交范围统一对齐 `.du-commit`、`.du-pop.du-bp` 与 `.du-cp` 提交历史；② `验证` Tab 将唯一 `VerificationPanel` 重绘为 `.du-vr`（`VerifyReport`）；③ `过程` Tab 重绘为 `.du-steps`（`StepList`）＋任务级停止/遗留恢复 `Notice`＋可折叠权限规则；④ `用量` Tab 与 `UsageCard` 重绘为 `.du-stats`（`StatList`）＋`.du-ctx`（`ContextBreakdown`），严守「缺失 ≠ 0」口径。

## Blocked by

- [181：对话主流折叠层级与内联卡片、单行 RunBar 上浮队列弹层及单底栏圆形发送 Composer](181-chat-stream-folding-runbar-pop-and-single-bar-composer.md)
- [182：文件树按钮墙收纳与浮层菜单、编辑器顶栏合并／ConflictView 及终端抽屉单行化](182-filetree-pop-menu-editor-bars-and-terminal-drawer.md)

## Scope & Implementation Contracts

- **文件所有权范围（与同波次 `185` 完全不交叠）**：`apps/desktop/src/rightPanel/*`、`apps/desktop/src/ReviewPanel.tsx`、`apps/desktop/src/DiffView.tsx`、`apps/desktop/src/GitChangesPanel.tsx`、`apps/desktop/src/GitCommitBox.tsx`、`apps/desktop/src/GitBranchPicker.tsx`、`apps/desktop/src/GitOperationBar.tsx`、`apps/desktop/src/GitHistoryPanel.tsx`、`apps/desktop/src/GitOperationLog.tsx`、`apps/desktop/src/GitPanelControls.tsx`、`apps/desktop/src/VerificationPanel.tsx`、`apps/desktop/src/UsageCard.tsx`、`apps/desktop/src/RecoveryPanel.tsx`（及对应 `reviewView.ts`/`verificationView.ts`/`usageView.ts` 纯展示扩展，与 `rightPanel/rightPanelContract.test.ts`、`GitCommitBox.test.ts`、`watchCoalesce.test.ts`、`reviewRestore.test.ts`）。
- **Tab 1 — `改动`（`ReviewPanel.tsx` + `DiffView.tsx` + `Git*.tsx`，Q11.1）**：
  - 保持顶部 `本会话批次改动` | `仓库未提交改动` `Segmented`、`resolveReviewFocusScope` 命令定位、`createWatchCoalescer`（`watchCoalesce.test.ts`）与恢复后 `executeRestore` / `rereadGit`（`reviewRestore.test.ts`）契约。
  - **本会话批次改动范围**：
    - 移除批次卡与文件卡上平铺的 `Run: run-xxx`、`基线: base-xxx`、`批次结果: ckpt-xxx` 与三行字节对比 `<Facts>`（底层批次身份留给 `Trace` 视图）；
    - 按批次倒序展示简洁批次组头 `.du-nav-h`（如 `第 N 批 · 工作目录名` + 待审阅计数 + `整批接受` / `整批拒绝` 紧凑按钮；整批恢复暂缓时以 `.du-notice-warn` 提供票 20/28 二选一出口：`只恢复无冲突项` / `手动合并`，并逐项列出跳过或范围外 `OutsideAgentReach` 对象）；
    - 文件列表采用 `.du-change` 单行条目（`file`/`pencil` 图标 + 淡色目录前缀 `.du-change-dir` + 主色文件名 `.du-change-name` + 审阅与来源标注 `Tag` [`待审阅` / `已接受 vN` / `已恢复` / `已移除` / `外部修改` / `含你的修改` / `归属不确定` / `范围外`] + 紧凑 `查看 Diff`、`接受此文件`、`拒绝此文件`）；展开内联 Diff 时切换为 `.du-dv`（`DiffView`，hunk 仅导航，自动通知 `RightPanel` 加宽至 `440px`）；
    - 面板底部以 `#179` `.du-cp`（`CheckpointList`）竖向时间轴呈现 `现在` 与当前可见批次检查点节点（支持批次固定 `pin_change_batch`、最早可恢复提示与针对该批的 `回到这里`）。
  - **仓库未提交改动范围**：
    - `GitChangesPanel` 已暂存／未暂存文件分组改用 `.du-change` 单行条目与紧凑暂存/取消暂存/丢弃按钮；
    - `GitCommitBox` 套用 `.du-commit`（分支芯片头、↑领先/↓落后计数、`.du-commit-msg` 提交框、待审阅文件 `text-active` 提醒——守住 `GitCommitBox.test.ts`）；
    - `GitBranchPicker` 套用 `.du-pop.du-bp`（分支搜索、当前分支勾选、新建分支与在途写入禁用提示）；
    - `GitOperationBar`（进行中的 merge/rebase/cherry-pick/revert 继续或中止）、`GitHistoryPanel`（`.du-cp` 提交时间轴）与 `GitOperationLog`（保留点击 ToolCall 触发 `durio:focus-tool-call` 跳转）统一采用设计系统排版，非 Git 目录保持干净的 `.du-empty` + `初始化 Git…`。
- **Tab 2 — `验证`（`VerificationPanel.tsx`，Q11.2）**：
  - 维持全局唯一 `VerificationPanel` 实例与 `createWatchCoalescer` 防抖重读；
  - 界面全面切换为设计稿 `.du-vr`（`VerifyReport`）：头部 `.du-vr-h` 展示 `Status` 汇总（`N 项通过`、`M 项失败`、`K 项未验证`）与刷新动作；分节 `.du-vr-sec` 渲染检查项与需求关联项（`.du-vr-head` 单行：状态图标 + 名称 + 等宽命令/来源摘要 + 判定词 + 展开箭头，展开后用 `.du-tool-body` 展示证据输出及复用理由，保留必需/补充/排除调整控件）；修复预算耗尽／无进展停止及三项用户决定（确认人工项、延长预算、**带缺口交付接受**）采用 `.du-vr-foot` 与 `.du-notice` 呈现；验证诊断问题列表支持一键跳转到编辑器对应文件行。
- **Tab 3 — `过程`（`ProcessTab.tsx` + `RecoveryPanel.tsx`，Q11.3）**：
  - 头部展示当前选中 Run 状态、轮次与工作目录及 `在追踪中查看完整请求` 入口；
  - 步骤列表切换为 `#179` `.du-steps`（`StepList`：语义图标 + 动作与等宽命令摘要 + 状态/耗时 + Git 效果紧凑 `Tag`，点击或 `durio:focus-tool-call` 命中可展开简要结果或跳往 `Trace`）；
  - 紧接其下以 `.du-notice` 承载当前 Run 控制/`#174` 任务级停止 `TaskStopControls`（逐项结果汇报与关联后台资源一并停止选项）及 `RecoveryPanel` 遗留进程核实释放；底部提供默认折叠的「工作目录权限规则」与「执行器绑定摘要」。
- **Tab 4 — `用量`（`UsageTab.tsx` + `UsageCard.tsx`，Q11.3）**：
  - 将 `TaskUsageCard` 与单次请求 `UsageCard` 升级为设计稿 `.du-stats`（`StatList`：左右对齐的 `已知输入 tokens`、`已知输出 tokens`、`其中缓存 / 推理`、`用量缺失`、`参考费用 ≈` + 价格簿版本说明、`历史缺口` 与分隔线 `.du-stats-sep`），严守票 11/20「缺失 ≠ 0」口径（`未返回`、`已知小计`、`部分估算`、`历史不完整` 绝不显示为 `0`）；
  - 中部保留 `ContextBreakdownView`（对齐 `.du-ctx` 进度条样式，严格保留 `testId="right-panel-context-breakdown"` 与 `ariaLabel="Turn 上下文构成"`）；底部附 `.du-step-link` `在追踪中查看每个请求`。

## Acceptance Criteria

- [ ] `crates/`、`packages/`、`apps/desktop/src-tauri/` 与 `apps/desktop/package.json` 零改动；`rightPanelContract.test.ts`、`GitCommitBox.test.ts`、`watchCoalesce.test.ts`、`reviewRestore.test.ts` 全部通过。
- [ ] `改动` Tab 在本会话批次范围不再裸露内部 `runId`/`baselineId`/`ckpt`/字节表，`.du-change` 文件级接受/拒绝、内联 Diff 展开自动加宽 `440px`、整批暂缓二选一、`OutsideAgentReach` 如实列举、`.du-cp` 检查点固定与恢复，以及仓库范围 Git 暂存/提交/分支切换/历史/操作记录全部测试通过。
- [ ] `验证` Tab 采用 `.du-vr` 结构，与 Run 结束、改动接受严格分开呈现，计划项必需性调整、自动修复预算及带缺口交付接受决定全绿。
- [ ] `过程` 与 `用量` Tab 分别采用 `.du-steps` 与 `.du-stats` + `.du-ctx` 结构，任务级停止逐项回报、遗留进程释放与「缺失 ≠ 0」费用估算全部单测通过。
- [ ] 变更纯函数通过 `crapper --threshold 10`、`dryer --threshold 0.8` 0 重复、`mutator` 变异 `KILLED`，完整 `scripts/agent-checks/heavy.sh pnpm check` exit 0。

## Comments

- 2026-12-08：从[父规格 178](178-desktop-ui-inner-components-and-design-alignment.md)拆出（Wave 4 并行子票，Blocked by [181](181-chat-stream-folding-runbar-pop-and-single-bar-composer.md)、[182](182-filetree-pop-menu-editor-bars-and-terminal-drawer.md)），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。未修改产品代码、未推送、未写 GitHub。
