# 100：提交历史的 durio 标记与操作记录

ID: 100
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: 92, 94, 96
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（仅发布本地实施票；远端恢复后创建真实映射）
Updated: 2026-11-14

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 用户可以从提交历史追到是哪个 Run 的哪次工具调用产生了某个提交，并在一处列表里回顾这个工作目录的 Git 操作经过。

**Blocked by:** [92](92-git-effects-on-tool-calls.md)、[94](94-commit-history.md)、[96](96-commit.md)。

## Acceptance criteria

- [ ] 提交历史中，出现在某个 Run 期间的提交带 durio 标记；点击可跳到对应的 Run 与 ToolCall（P2 场景 13 的跳转部分）。
- [ ] 标记由提交 SHA 对照已记录的 Git 效果得出；用户在面板或终端做的提交不带标记。
- [ ] Git 面板提供「操作记录」列表，按时间合并两类条目：用户在面板发起的操作（含成功与失败）和 Run 期间观察到的 Git 效果。
- [ ] 面板操作条目显示操作、目标、结果与前后 HEAD；Git 效果条目可跳到对应的 ToolCall。
- [ ] Run 期间用户同时在面板提交时，重叠时段的 Git 效果标「归属不确定」（P2 场景 14 的归属部分）。
- [ ] Run 之外由终端或外部程序造成的变化不出现在「操作记录」里，列表对此有说明。
- [ ] 列表不另建存储：重开应用后由既有记录读回同样的内容。

## Scope and verification

不记录 Run 之外的仓库变化。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ①②③；场景 13、14。领域依据：[票 41](41-git-operations-surface.md#answer) Q8。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。
