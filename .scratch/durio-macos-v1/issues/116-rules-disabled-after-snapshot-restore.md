# 116：快照恢复后停用保存的审批规则

ID: 116
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: 115
Parent: 114
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-26 本地新建；远端恢复并获授权后创建真实映射）
Updated: 2026-11-26

父规格：[114：P2 近通过行收尾](114-p2-near-pass-rows.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 做过快照恢复后，快照里保存的审批规则一律先停用，由用户在审批规则列表里逐条重新启用，快照之后撤销过的权限不会悄悄恢复生效。

**Blocked by:** [115](115-snapshot-restore-entry.md)。

## Acceptance criteria

- [ ] 快照恢复的确认框写明：恢复后保存的审批规则会停用。
- [ ] 快照恢复后，在启动流程完成迁移、进入主界面之前，恢复出的库里所有 Workspace 的保存规则停用，不删除。
- [ ] 停用恰好发生一次：之后的重启不再停用用户重新启用的规则；停用中途退出后再启动，规则仍全部停用。
- [ ] 快照早于停用状态出现的 schema 版本时，迁移完成后其中的规则同样停用。
- [ ] 停用的规则不参与审批匹配：原本由它放行的操作重新需要审批。
- [ ] 审批规则列表把这些规则显示为「快照恢复后已停用」，提供逐条「重新启用」；重新启用后规则恢复生效。
- [ ] 停用与重新启用都使规则集版本前进，与既有的删除规则走同一生效路径。

## Scope and verification

不做账本重放；模型服务配置等其余记录按快照原样恢复。停用状态以核心库前向迁移新增；待处理标记放在核心库之外的数据区里，停用与清除标记在同一事务里完成。

验证沿用[父规格的 Testing Decisions](114-p2-near-pass-rows.md#testing-decisions)：接缝 ①（启动流程与审批匹配）与 ③（审批规则列表）；核心库迁移沿用「从旧版本升级后数据仍在」的测试方式。领域依据：[票 19](19-storage.md#answer)「撤销不随恢复回退」、[票 57](57-scoped-approvals.md)、[票 59](59-revoke-and-stop-tree.md)。本票通过只证明本切片，不自动宣告 P2「迁移」行通过。
