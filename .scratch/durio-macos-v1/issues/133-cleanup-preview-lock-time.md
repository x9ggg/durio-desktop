# 133：清除与内容清理的预演不长时间占住核心库

ID: 133
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-30 用户接受）
Assignee: none
Blocked by: none
Parent: 125
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-30 用户接受、本地 closed／completed 并快进合入 main；da-E 百万 Run 实测待按需补做；远端恢复并获授权后创建真实映射并回读）
Updated: 2026-11-30（用户接受并快进合入 main）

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
- 2026-11-29，协调者：规格 125 原生验收在 100 万条 Run 的夹具上给出了实测（[记录](../deliveries/125-data-lifecycle/native-20261129/README.md)第 1 部分）。Astra 据此裁定本票改为 `ready-for-agent`，仍未批准实施。
  - 实测：按日期全选 1000000 个 Run 后做内容清理的预演，20 分钟没有出现确认框，宿主 CPU 约 100%，WAL 从 0 涨到约 15.6 MB；这期间不依赖宿主的前端操作可用。20 分钟是等待的下限，不是实测的持锁时间。
  - 目标：同一选择能完成预演并给出准确的确认框；期间依赖核心库的操作可以响应；确认执行时仍在事务内复核保护条件。两类清除的预演与正式执行各自的耗时、实际持锁时间、WAL 大小、宿主操作的响应，做改动前后的对照。验收条目第 1 条的实测按这几项补齐。
  - 另一个独立的诊断项（不算性能结果）：同一夹具上彻底清除的预演约 426 秒后报「FOREIGN KEY constraint failed」。夹具 `bigstore.py` 把所有 Run 连到同一个 Turn；真实入口每次新建 Turn（`store/runs.rs`），彻底清除逐个 Run 删它的 Turn（`store/erasure.rs`）。这个差异能解释报错，但还没有确认是哪条语句先失败。要做的对照：用小规模、每个 Run 有自己的 Turn、共享 Task 与 Session 的有效数据重做一次。如果受支持的真实数据或迁移来的数据也会失败，就转为票 130 接受前的正确性修复，并保住其余 Run 的引用；报错时还应说明是哪类约束、有什么出路。
- 2026-11-30，实现并入 `int/audit-fixes-20261130`（待用户接受）：来源分支 `swarm/p2-followups` 提交 `4c7aa119b`（`--no-ff` 合并提交 `3bedece9b`），经独立核验 `verifier-rust` 通过（board #35）。
  - 改动：`store/cleanup.rs`、`store/erasure.rs`、`trace_cleanup.rs` 将预演从事务内写删再回滚改为只读 WAL 快照连接 `CleanupSnapshot`（`CoreStore::cleanup_snapshot` + `busy_timeout(5s)`），读出快照后立即释放 `Mutex<CoreStore>`，预演零 WAL 写入且与正式执行共用同一集合 CTE、分类与附件引用谓词；正式执行保留事务内保护条件复核。同时将逐 Run 查批次改为单次 JOIN（`selection_batches`），为 `DELETE FROM turn` 补齐共享 Turn 防护（解决 `bigstore.py` 共享 Turn 触发的 `FOREIGN KEY constraint failed` 诊断项），并在内容清理与彻底清除中去重 `run_ids`、修复 0 字节 `SharedAttachment` 误判。
  - 未验证项：da-E 100 万条 Run 夹具上的改动前后实测（预演／正式执行耗时、实际持锁时间、WAL 大小与宿主操作响应）尚未运行，若用户要求，需在原生／夹具环境补跑计时对照。
  - 状态改为「已实现，待用户接受」；未并入 `main`，未推送、未写 GitHub。
- 2026-11-30，用户接受并本地合入 `main`：用户回复「全按推荐推进」，批准接受本票并快进 `main`（`09e824e4a` → `e716914c4`，来源 `int/audit-fixes-20261130`）。本地状态置为 `closed`／`completed`；未推送、未写 GitHub。
