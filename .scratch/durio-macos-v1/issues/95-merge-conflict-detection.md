# 95：合并冲突的检测与呈现

ID: 95
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: 90
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（仅发布本地实施票；远端恢复后创建真实映射）
Updated: 2026-11-14

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 仓库处于合并、变基等进行中的 Git 操作时，状态头如实显示；有合并冲突的文件单独成组并标明冲突类型，文件树上也能看到。

**Blocked by:** [90](90-uncommitted-changes-and-diff-targets.md)。

## Acceptance criteria

- [ ] 状态头显示进行中的 Git 操作类型（merge、rebase、cherry-pick、revert）与合并冲突文件数。
- [ ] 「仓库未提交改动」多出「合并冲突」一组，每个文件标冲突类型：双方修改、一方删除一方修改、双方新增等。
- [ ] 由 merge 与由 rebase 造成的合并冲突都能正确呈现；无冲突标记的冲突（二进制、一方删除一方修改）显示类型并注明需在终端或由 Agent 处理（P2 场景 10）。
- [ ] 文件树对合并冲突文件使用独立标记，不与 M／A／U／D／R／C 重复。
- [ ] 只呈现已发生的事实：不预测尚未进行的合并是否会冲突。
- [ ] 进行中的 Git 操作结束后（由夹具以系统 git 完成或中止），状态头与分组在下次刷新时消失。

## Scope and verification

只检测与呈现。标记为已解决、继续、中止与 Agent 辅助在后续票。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ①③；场景 10。领域依据：[票 41](41-git-operations-surface.md#answer) Q6。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。
