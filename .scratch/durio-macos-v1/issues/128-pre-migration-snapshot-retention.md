# 128：迁移前快照只保留 3 份

ID: 128
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: 126
Parent: 125
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-27 本地新建；远端恢复并获授权后创建真实映射并回读）
Updated: 2026-11-27（新建）

父规格：[125：数据生命周期](125-data-lifecycle.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 维护作业只保留时间最近的 3 份迁移前快照，更早的删除，数据区不再因每次升级而增大。快照恢复保留在 `replaced/` 下的被替换库不自动清理。

**Blocked by:** [126](126-blob-references-and-maintenance-job.md)（维护作业）。

## Acceptance criteria

- [ ] `backups/` 里超过 3 份迁移前快照时，维护作业删除较早的，只留时间最近的 3 份。
- [ ] `replaced/` 下的被替换库不被删除。
- [ ] 核心库未就绪时，例如停在启动阻止页或快照恢复页，不删除任何快照。
- [ ] 删除后，快照恢复的列表（票 115）只显示留下的快照。

## Scope and verification

规格第 4 节。快照的命名与存放位置见票 115、48 的实现。

验证沿用[父规格的 Testing Decisions](125-data-lifecycle.md#testing-decisions)：接缝 ①。本票通过只证明本切片。

## Comments
