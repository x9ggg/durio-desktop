# 129：追踪内容清理

ID: 129
Type: task
Status: ready-for-agent
State: open
Assignee: durio-impl-129（2026-11-27 认领，分支 `impl/129`）
Blocked by: 126, 132
Parent: 125
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-27 本地新建；远端恢复并获授权后创建真实映射并回读）
Updated: 2026-11-27（新建）

父规格：[125：数据生命周期](125-data-lifecycle.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 用户在 Run 列表里选中 Run，或选「某日期之前的全部」，点「清除…」做内容清理。删掉对话、请求、工具结果与附件，留下骨架、用量和费用。清理写进撤销与清除账本，快照恢复后重放，内容不会随旧核心库回来。

**Blocked by:** [126](126-blob-references-and-maintenance-job.md)（Blob 回收）、[132](132-run-list-pages-off-main-thread.md)（Run 列表的选择）。

## Acceptance criteria

- [ ] 经真实 Run 入口造出带 Trace 与附件的 Run，做内容清理后：
  - 用户输入原文、请求体、流事件、最终回复、工具参数与结果、附件，以及派生缓存都删除；
  - Run／Turn 的身份与关系、时间、状态、模型与 Provider、工具名与退出码、usage、费用与价格版本都保留；
  - 用量合计不变。
- [ ] Run 列表和 Trace 视图在原内容处显示「内容已清理」，不称完整；骨架里没有 Prompt 片段，也没有能还原已清内容的载荷。
- [ ] 改动批次与检查点不受影响。对已清理的 Run 再清理一次，没有额外效果。
- [ ] 进行中或暂停的 Run 不能清理，提示先结束；按日期选时自动跳过它们，并列出跳过了几个、为什么。
- [ ] 应用内确认框写明哪些附件仍被其他记录引用、因此仍在本机。
- [ ] 清理写一条账本。之后从清理前存下的快照做快照恢复，账本重放后结果与清理后一致，启动诊断写明「已按账本重放 N 条清除」。

## Scope and verification

规格第 5 节，以及第 6 节的账本部分：本票建立 `ledger/` 与快照恢复后的重放，130 复用。确认框里的应用内副本列表与「一并删除」由 130 加。先核实 Run、Turn、Session 的对应关系，以及 `turn.input` 之外还有哪些内联内容（规格「实施时需要核实的事实」第 2、3 条），还有账本重放应该接在快照恢复流程的哪一步。

验证沿用[父规格的 Testing Decisions](125-data-lifecycle.md#testing-decisions)：接缝 ①②③。本票通过只证明本切片。

## Comments
