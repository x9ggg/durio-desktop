# 126：Blob 引用与回收，维护作业

ID: 126
Type: task
Status: ready-for-agent
State: open
Assignee: durio-impl-126（2026-11-27 认领，分支 `impl/126`）
Blocked by: none
Parent: 125
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-27 本地新建；远端恢复并获授权后创建真实映射并回读）
Updated: 2026-11-27（新建）

父规格：[125：数据生命周期](125-data-lifecycle.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** Blob 库按核心库里的实际引用回收，孤儿有 24 小时宽限期；读到缺失或内容对不上的 Blob 时如实标出。宿主里有一个可续跑的维护作业，先承担 Blob 回收，之后 127、128 在它上面加检查点清理与快照保留。

**Blocked by:** None（可立即开始）。

## Acceptance criteria

- [ ] 每一类引用都能挡住回收：现有的每个 `*_blob` 列，以及检查点条目。新增引用列时，这组测试能失败。
- [ ] 引用全部解除的 Blob 被回收；共享的 Blob 只要还有一处引用就保留。
- [ ] 既没有核心库引用、又早于 24 小时宽限期的孤儿被删除；宽限期内的不删。
- [ ] 读到的 Blob 文件不存在时标「内容缺失」，内容标识不符时标「内容损坏」，都不显示为完整。
- [ ] 维护作业启动时运行一次，之后每 6 小时一次，单次不超过 5 分钟。时间片用完就让出，下次从断点继续；重复执行不产生额外效果。
- [ ] 每一项删除前重新核对当时的资格；核心库未就绪时不运行；每次运行的范围与结果写进宿主日志。

## Scope and verification

规格第 1、2 节。先核实引用 Blob 的列与表的完整清单（规格「实施时需要核实的事实」第 1 条）。回收资格用存储的计数还是按引用列查询，由实施决定。时间与阈值用模块内可注入的时钟，不在测试里真的等。

验证沿用[父规格的 Testing Decisions](125-data-lifecycle.md#testing-decisions)：接缝 ① 与 ③。本票通过只证明本切片。

## Comments
