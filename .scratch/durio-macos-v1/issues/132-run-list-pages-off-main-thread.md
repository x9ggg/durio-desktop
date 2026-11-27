# 132：Run 列表分页、不在主线程执行，以及选择

ID: 132
Type: task
Status: ready-for-agent
State: open
Assignee: durio-impl-132（2026-11-27 认领，分支 `impl/132`）
Blocked by: none
Parent: 125
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-27 本地新建；远端恢复并获授权后创建真实映射并回读）
Updated: 2026-11-27（新建）

父规格：[125：数据生命周期](125-data-lifecycle.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 有 100 万条 Run 时主界面也能很快操作：Run 列表按页读取、滚动加载，读取不在主线程执行。列表提供多选与「某日期之前的全部」两种选法，供 129–131 的清除与导出共用。

**Blocked by:** None（可立即开始）。

## Acceptance criteria

- [ ] `list_runs` 按页返回：每页 100 条，新的在前，用键集翻页。翻页期间有新 Run 写入时，不重复、不遗漏。
- [ ] 命令是异步命令，数据库读取放在阻塞线程，不在主线程执行。自动测试走真实的命令与运行时路径（教训见票 123）。
- [ ] 前端滚动到底时加载下一页；原来依赖全量列表的地方改用按身份读取，行为不变。
- [ ] Run 列表可以多选，也可以选「某日期之前的全部」。后者由宿主按日期求出 Run 集合，不靠前端翻完全部页。
- [ ] 原生复验：用 114 原生验收的 da-E 夹具（`/Users/nineofour/Durio-artifacts/p2-114-int/native-a/tools/bigstore.py` 重建，100 万条 Run），进入主界面后 2 秒内可以操作，列表首屏显示，滚动能加载下一页。

## Scope and verification

规格第 9 节。先核实前端哪些地方依赖全量列表。选择只提供选法与选中集合；「清除…」「导出…」的动作由 129–131 加。

验证沿用[父规格的 Testing Decisions](125-data-lifecycle.md#testing-decisions)：接缝 ① 与 ③；2 秒这一条靠原生复验，不在自动测试里计时。本票通过只证明本切片。

## Comments
