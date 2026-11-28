# 133：清除与内容清理的预演不长时间占住核心库

ID: 133
Type: task
Status: needs-triage
State: open
Assignee: none
Blocked by: none
Parent: 125
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-28 本地新建；远端恢复并获授权后创建真实映射并回读）
Updated: 2026-11-28（新建）

父规格：[125：数据生命周期](125-data-lifecycle.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。来源是规格 125 集成分支的代码评审（`~/Durio-artifacts/p2-125-int/review/code-review.md`，评审对象 `int/data-lifecycle-125` `1ec642532`）的 P-6。评审修复轮没有修这一条，由 GPT 6.2 Astra 代用户裁定另开本票。未批准实施。

**现象（读代码得出，耗时未实测）：** 内容清理与彻底清除的预演和正式执行走同一段删除，预演靠不提交来回滚（`store/cleanup.rs`、`store/erasure.rs`）。新命令本身经 `spawn_blocking` 执行，不占主线程；但它们与主线程上约 40 个同步命令（`run_detail`、`stop_run`、`pause_run`、`answer_approval` 等）共用一把 `Mutex<CoreStore>`。

按日期选中大量 Run 时，打开确认框就会在锁内把全部删除做一遍再回滚，WAL 随之膨胀；确认后再做一遍。这期间主线程上读库的同步命令都在等锁，事件摄取也被挡住。规格第 9 节只要求了 `list_runs`，这里是同一类问题的另一个入口。

## Acceptance criteria

- [ ] 先在 da-E 夹具（`/Users/nineofour/Durio-artifacts/p2-114-int/native-a/tools/bigstore.py` 重建，100 万条 Run）上实测：选「某日期之前的全部」后点「清理内容…」和「清除…」，记录预演与正式执行各自占锁多久、WAL 涨到多大、界面这期间能否操作。数据写进 Comments。
- [ ] 如果实测确认界面会卡住：给出方案并经分诊后实施，或另开修复票并链到这里。方案要保留两点：确认框里的数字与正式执行的结果一致；事务内的最后核对（进行中、固定、恢复中）不丢。
- [ ] 如果实测表明不成问题：记录数据与判断依据，关闭本票。

## Scope and verification

只处理清除与内容清理的占锁时间。把其余同步命令移出主线程不在本票范围。实测用的隔离实验按 [docs/agents/environment.md](../../../docs/agents/environment.md)，检查与证据按 [docs/agents/testing.md](../../../docs/agents/testing.md)。与[票 134](134-count-selected-runs-without-materializing.md)共用夹具，可以一起实测。

## Comments

- 2026-11-28：按 Astra 对评审修复范围的裁定新建。未认领；未推送、未写 GitHub。
