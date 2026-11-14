# 90：仓库未提交改动与 Diff 比较对象

ID: 90
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: 88
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（仅发布本地实施票；远端恢复后创建真实映射）
Updated: 2026-11-14

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 「改动」页签在「本会话批次改动」旁出现「仓库未提交改动」：状态头，以及已暂存、未暂存、未跟踪三组。点开任何一项看到的 diff 都标明在比较什么。

**Blocked by:** [88](88-git-identification-and-tree-status.md)。

## Acceptance criteria

- [ ] 「改动」页签并列「本会话批次改动」与「仓库未提交改动」，命名不同；非 Git Workspace 只有前者。
- [ ] 状态头显示当前分支或「游离 HEAD @短 SHA」，以及相对上游的领先／落后并标「相对上次获取」；该数字只用本地已有的远端跟踪引用得出，不联网。
- [ ] 已暂存、未暂存、未跟踪三组分开；忽略文件与嵌套仓库不列。
- [ ] 同一文件既有已暂存又有未暂存改动时在两组各出现一次，并标「部分暂存」。
- [ ] 同时属于本会话批次的文件带「待审阅」标记。
- [ ] 未暂存项的 diff 标题为工作区对 index，已暂存项为 index 对 HEAD（P2 场景 1）。
- [ ] DiffView 的可选基线增加 HEAD 与 index，与批次基线、检查点分开显示。

## Scope and verification

只读。暂存、提交、分支与合并冲突分组在后续票。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ①③；场景 1。领域依据：[票 22](22-project-workbench.md#answer)「多 Workspace 下的 Git 界面与两种审阅范围」、[票 41](41-git-operations-surface.md#answer) Q2。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。

## Comments

- 2026-11-14「自主裁定」：依据票 22 Answer「多 Workspace 下的 Git 界面与两种审阅范围」、票 41 Answer Q2 及规格 86 §8，“本会话批次改动”和“待审阅”必须来自当前 Session。既有 `Review::batches` 返回整个 Workspace；因此沿 `RunsPanel.tsx` 的 `inWorkspace`／续作 Task 选择入口，使用 `RunSummary.sessionId` 得到该 Session 在当前 Workspace 的 Run 集合，前端纯投影过滤批次。点击“新任务”后尚无 Session，显示选择 Run／发送新任务说明；尚未读到新受理 Run 时不沿用旧会话。没有改变 Session 存储、Run 受理或审批。切换会话、跨会话同路径待审阅和已打开 Diff 的清除见交付目录的 `red-session-scope`／`green-session-scope`、`red-session-diff-scope`／后续 GREEN 原始证据。
- 2026-11-14「自主裁定」：已有审阅 Diff 的批次基线来自写入前检查点；增加可独立选择的“批次结果检查点”，再与 Git 的 HEAD／index 放在不同选项组。检查点内容沿核心库／Blob 原有读取和版本校验，不改变接受状态。Git 未知／读取失败时保留范围入口并清空旧条目，以显示读取说明；确定为非 Git 后只保留本会话范围。
