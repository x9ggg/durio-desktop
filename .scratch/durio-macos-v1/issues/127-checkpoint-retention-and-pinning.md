# 127：检查点保留、清理与固定

ID: 127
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

**What to build:** 代码检查点按票 09 的默认值过期与清理：收束后 30 天，或去重后超过 5 GB 从最旧的开始。用户可以固定批次；待处理的永不清理。已清理的批次如实显示不能恢复。容量满、又没有可以安全清理的检查点时，新的写入批次被拦下。

**Blocked by:** [126](126-blob-references-and-maintenance-job.md)（维护作业与 Blob 回收）。

## Acceptance criteria

- [ ] 检查点在所属批次收束后 30 天过期；占用超过 5 GB 时从最旧的开始过期。5 GB 按检查点引用的不同 Blob 去重后的字节数算。
- [ ] 已固定的、待审阅的、冲突处理中的、恢复中的、仍被在途 Run 引用的检查点不清理。接受改动不算固定。
- [ ] 过期后批次记录保留：批次区显示「检查点已按保留规则清理」，恢复按钮禁用；看不到基线的地方显示「基线内容已清理」。没有表面可用、实际损坏的恢复点。
- [ ] Run 面板的批次区，每个批次有「固定」开关；取消固定后重新参与保留规则。区块顶部显示「最早可恢复到 <时间>」。
- [ ] 占用超过 5 GB 又没有可以安全清理的检查点时，要写入的 Run 在开始写之前被拦下，并说明原因与出路；收束和清理类的小写入不受影响。

## Scope and verification

规格第 3 节。先核实检查点能否定位到所属批次的收束时间，以及「在途 Run 引用」的判定入口。30 天与 5 GB 用可注入的时钟与阈值测，不真的写 5 GB。

验证沿用[父规格的 Testing Decisions](125-data-lifecycle.md#testing-decisions)：接缝 ①②③。本票通过只证明本切片，不自动宣告 P2「Git 能力与恢复」行的检查点一项通过。

## Comments
