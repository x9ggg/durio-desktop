# 137：「未结束」「固定」「恢复中」各只有一种判定

ID: 137
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: none
Parent: 125
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-28 本地新建；远端恢复并获授权后创建真实映射并回读）
Updated: 2026-11-28（新建）

父规格：[125：数据生命周期](125-data-lifecycle.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。来源是规格 125 集成分支的代码评审（`~/Durio-artifacts/p2-125-int/review/code-review.md`，评审对象 `int/data-lifecycle-125` `1ec642532`）的 S-6。评审修复轮没有修这一条，由 GPT 6.2 Astra 代用户裁定另开本票。未批准实施。

**现象：** 评审时这几个判定各写了不止一遍：

- 「Run 未结束」有两种写法：`status IN ('accepted','running')` 与 `ended_at IS NULL`（`store/checkpoints.rs`、`store/cleanup.rs`）。
- 「固定」「恢复中」既在 `checkpoint_retention::judge` 里判断，又以 SQL 写在 `store/erasure.rs` 与 `store/checkpoints.rs` 两处。

事务内再核对一次是有意的设计，要保留；问题只是同一个谓词各写一遍，改一处容易漏另一处。这违反「一个决定只放一处」。

评审修复轮已经让内容清理与彻底清除共用「仍有进程在写」的谓词（P-3），并让恢复的了结与保护共用同一事实（D-1）。本票处理剩下的重复。

## Acceptance criteria

- [ ] 先列出评审修复合入后还剩哪些重复，写进 Comments。
- [ ] 「Run 未结束」只有一种判定；两种写法如果在某些状态下结果不同，先说明差在哪里、哪个对，再归并。
- [ ] 「固定」「恢复中」的判定只定义一次，保留规则与事务内最后核对都用它。
- [ ] 行为不变：检查点保留、内容清理、彻底清除的现有用例全部通过；删除事务内的最后核对仍在。

## Scope and verification

只做归并。两种「未结束」写法若结果不同，按哪个为准属于产品行为，先在 Comments 里提出，不自行决定。验证沿用[父规格的 Testing Decisions](125-data-lifecycle.md#testing-decisions)：接缝 ①。

## Comments

- 2026-11-28：按 Astra 对评审修复范围的裁定新建。未认领；未推送、未写 GitHub。
