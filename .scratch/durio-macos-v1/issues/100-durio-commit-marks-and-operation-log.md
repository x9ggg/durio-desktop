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

## Comments

- 2026-11-18 自主裁定（A1）：「操作记录」按时间合并时，面板操作取意图登记时刻（`started_at`），Git 效果取所在 ToolCall 的登记时刻（`requested_at`）。「无变化」的观察不列出；「未采集」列出并带原因（票 41 Q8「读取失败记 Git 效果未采集，不当作无变化」，CODING_STANDARDS「结果如实列出被跳过的对象」）。非 Git 时的 ToolCall 没有观察，不列出。两类条目都只读既有记录（`git_panel_operation`、`tool_call.git_effects`），不新增表或列。
- 2026-11-18 自主裁定（A2）：durio 标记取自 ToolCall 上记录的「新提交」效果（含改写历史后的新提交），指向记录它的 Run 与 ToolCall；用户在面板**成功**提交后结束时的 HEAD SHA 不带标记，失败的面板提交不排除任何 SHA。Run 之外由终端或外部程序做的提交本就不被观察，因而没有标记；Run 期间由终端或外部程序做的提交与 Agent 的提交无法区分，按票 41「只表述发生在该 ToolCall 期间」照样带标记，并随该 Git 效果显示「归属不确定」。同一 SHA 若出现在多条效果里，以时间最早的 ToolCall 为准（界面取第一条）。
- 2026-11-18 自主裁定（A3）：面板操作与 ToolCall 观察时段的交叠判定和终端交叠放在同一处 SQL（`store/git_effects.rs::user_overlap`）。条件为：同一 Workspace 的面板意图已登记，且其结果结束时刻不早于观察开始，或结果没能记下（`ended_at` 为空，按 93 契约视作仍在进行）。没有再核对「意图登记早于观察结束」：Git 效果在 ToolCall 结束时才写入，此前登记的意图都应计入；仅在观察结束与写入之间极窄的时间里登记的面板操作会被偏保守地算作交叠。
- 2026-11-18 自主裁定（A4，已披露限制）：93 交接要求 `collection: pending` 不能当作进程已收束。「操作记录」里，这类面板条目明确显示「Git 命令已退出，进程收束未确认」。但归属交叠只按核心库里的 `ended_at`（收到结局的时刻）计算，没有在收束 pending 时把交叠时段延长到之后：pending 只会在强制终止后仍有成员存活时出现，三处接缝都造不出这种情况，写出来的实现也没有诚实的测试能覆盖。若要支持，需要在核心库记下「已收束时刻」，这超出本票「不另建存储」的范围。
- 2026-11-18 自主裁定（A5）：跳转经前端窗口事件 `durio:focus-tool-call` 实现。Run 列表收到后选中该 Run 与 Task，并把对应的 ToolCall 卡片滚动到视野内、加高亮。Run 不在列表里时不跳转。判定在纯视图函数 `toolCallJump`／`followToolCallJumps` 中完成，组件只负责接线。
