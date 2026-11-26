# 130：追踪彻底清除与应用内副本

ID: 130
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: 127, 129
Parent: 125
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-27 本地新建；远端恢复并获授权后创建真实映射并回读）
Updated: 2026-11-27（新建）

父规格：[125：数据生命周期](125-data-lifecycle.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 在同一个「清除…」入口里做彻底清除：选中的 Run 连同统计贡献、改动批次与检查点一起删除，合计显示「历史不完整」。确认框列出仍含这些记录的应用内副本，可以一并删除。彻底清除写进账本，快照恢复后不会复活。

**Blocked by:** [127](127-checkpoint-retention-and-pinning.md)（固定与待处理判断）、[129](129-trace-content-cleanup.md)（清除入口、确认框与账本）。

## Acceptance criteria

- [ ] 经真实 Run 入口造出的 Run，彻底清除后：
  - ModelRequest、Attempt、用量测量、ToolCall、Run 事件、审批记录都删除；
  - 只属于这些 Run 的 Turn／Session／Task 行删除，仍被别的 Run 引用的保留；
  - 它们的改动批次与检查点删除；
  - Run 从列表消失。
- [ ] 写一条「历史缺口」行，只含范围与时间，不含金额与内容；用量合计显示「历史不完整」。
- [ ] 保存的 Workspace 规则、工具链登记、模型服务配置与价格版本、磁盘上的项目文件都不变。
- [ ] 进行中或暂停的 Run 不能清除。有待审阅、冲突处理中、恢复中或已固定批次的 Run，不能彻底清除，并写明原因。按日期选时自动跳过这些 Run，并列出跳过的 Run 与原因。
- [ ] 确认框写明：合计将变为历史不完整；这些改动将不能再恢复；哪些附件仍被引用；还有哪些应用内副本含有这些记录，即晚于所选最早一个 Run 的迁移前快照，以及 `replaced/` 下的被替换库。
  - 「一并删除这些副本」默认不勾选。勾选后这些副本被删除，快照恢复列表随之变化；不勾选则保留。
  - 已导出的外部副本、Time Machine 不受应用控制，如实写明。
- [ ] 彻底清除写一条账本。之后从清除前存下的快照做快照恢复，账本重放后这些 Run 仍不存在，合计仍显示历史不完整。

## Scope and verification

规格第 6 节。账本与重放由 129 建立，本票只加彻底清除这一类条目及其重放。

验证沿用[父规格的 Testing Decisions](125-data-lifecycle.md#testing-decisions)：接缝 ①②③。本票通过只证明本切片。

## Comments
