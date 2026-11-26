# 117：迁移进度

ID: 117
Type: task
Status: ready-for-agent
State: open
Assignee: durio-impl-115（2026-11-26 认领，分支 `impl/115`，与 115 串行）
Blocked by: none
Parent: 114
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-26 本地新建；远端恢复并获授权后创建真实映射）
Updated: 2026-11-26

父规格：[114：P2 近通过行收尾](114-p2-near-pass-rows.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 新构建首次启动做迁移时，用户在启动页上看到它进行到哪个阶段、第几步；迁移结束前进不了主界面。

**Blocked by:** None（可立即开始）。

## Acceptance criteria

- [ ] 迁移期间启动页显示阶段：保存迁移前快照、迁移。
- [ ] 迁移阶段显示「第 k 步／共 n 步」，一步是一次 schema 迁移；不显示百分比。
- [ ] 迁移结束前不进入主界面，宿主不受理命令。

## Scope and verification

阶段与步数文案由纯视图函数得出。实施时先核实迁移步数能否在开始迁移前得知。

验证沿用[父规格的 Testing Decisions](114-p2-near-pass-rows.md#testing-decisions)：接缝 ①（启动流程）与 ③。票 115 改同一个启动页，二者宜由同一实现者串行完成。领域依据：[票 21](21-macos-deployment.md#answer)「期间显示进度、不接受新命令」与启动步骤表。本票通过只证明本切片，不自动宣告 P2「迁移」行通过。
