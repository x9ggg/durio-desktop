# 92：Git 效果记在 ToolCall 上

ID: 92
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

**What to build:** Agent 在 Run 里让仓库发生了变化（提交、切换或增删分支、改写历史、开始或结束合并类操作）时，会话时间线上对应的 ToolCall 显示这次 Git 效果。

**Blocked by:** [88](88-git-identification-and-tree-status.md)。

## Acceptance criteria

- [ ] Run 的工作目标是 Git Workspace 时，每次 ToolCall 派发前与结果到达后各取一份观察快照（HEAD、当前分支、本地分支引用、进行中的 Git 操作）；非 Git Workspace 不观察。
- [ ] 脚本化 Run 依次提交、切换分支、改写历史后，三种 Git 效果各自记在对应的 ToolCall 上，新提交带 SHA（P2 场景 13 的记录部分）。
- [ ] ToolCall 记录区分三种取值：有效果、无变化、未采集（带原因）；快照读取失败记为未采集且不影响该 ToolCall 的执行与结果（P2 场景 14 的未采集部分）。
- [ ] 同一时段该 Workspace 有运行中的终端实例时，Git 效果标「归属不确定」。
- [ ] Git 效果随 ToolCall 记录持久化，重开应用后可读回；沿用 ToolCall 到 ModelRequest 的既有关联，不新建到 Trace 的关联。
- [ ] 会话时间线上该 ToolCall 显示效果摘要、「归属不确定」与「未采集」；界面写明不跟踪 index、stash、远端引用与仓库配置。
- [ ] 文案只表述「发生在该 ToolCall 期间」，不声称由 Agent 造成。

## Scope and verification

面板操作造成的「归属不确定」、提交历史里的 durio 标记与「操作记录」列表在票 100。Provider 原生工具执行的粒度降级不在本票。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ②，由假上游脚本化 bash 中的 git 命令；场景 13、14。领域依据：[票 41](41-git-operations-surface.md#answer) Q8。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。
