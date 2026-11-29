# 127：检查点保留、清理与固定

ID: 127
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-29 用户接受）
Assignee: none
Blocked by: 126
Parent: 125
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-29 用户接受、本地 closed／completed 并合入 main；远端恢复并获授权后创建真实映射、同步实现／评审修复／原生验收／关闭并回读）
Updated: 2026-11-29（用户接受，本地合入 main）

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

- 2026-11-28，实现（durio-impl-127，分支 `impl/127`，起点 `int/data-lifecycle-125` 的 `b07979ec4`；产品提交 `34572fc5a` 与修正 `32bc31507` 各自通过提交 hook 的完整 `pnpm check`；交回前并入该分支 `969f954ac`（票 128、129、131），合并提交 `7f7735082` 通过提交 hook 的 `pnpm check`）：
  - 核实的事实（规格「实施时需要核实的事实」第 4 条）：
    - 检查点能定位到所属批次的收束时间：`change_batch.baseline_id` 与 `change_batch_result.checkpoint_id` 指向检查点，`change_batch.ended_at` 是写入者收束（释放写入归属）的时间；`capturing`／`open` 的批次没有 `ended_at`。
    - 「在途 Run 引用」的判定入口：批次所属 Run 的 `run.status IN ('accepted', 'running')`（暂停中的 Run 也未结束）。未收束的批次不进入候选。
    - 「恢复中」：`checkpoint_restore.ended_at IS NULL`；「冲突处理中」：最近一次恢复是 `Held` 或 `Partial`，且仍有待审阅的改动。
  - 「待审阅」的口径（2026-11-28 协调者裁定同意）：按批次自身版本判断，不按磁盘现状。批次写下的版本（结果版本）既没有被接受、此刻的磁盘也不是基线版本（没有被恢复回基线）时，才算待审阅。原因：接受之后磁盘又被之后的批次或用户改动时，审阅上该文件重新显示待审阅（`superseded`），如果按磁盘现状算，任何后来又被改过的旧批次都永远不会清理。
  - 实现：
    - 宿主模块 `checkpoint_retention.rs`：
      - `Retention::hold`（`:93`）：单独可调用的保留判断，返回理由 `Hold::{Pinned, PendingReview, Conflict, Restoring, RunInFlight}`；纯函数 `judge`（`:187`）、`pending`（`:214`）。票 130 复用它。
      - `Retention::sweep`（`:109`）：最早收束的在前，过期（收束后 30 天）或占用超过上限时清理；可以清理的才清理，断点（收束时间与批次身份）跨时间片保留，一轮走完清空。删除前经 `hold` 重新读取批次判断，核心库的清理事务里再核对一次固定、Run 与恢复。
      - `Retention::make_room`（`:146`）：写入批次开始前，占用超过上限时从最早的开始清理可以安全清理的（不看期限），仍超过就返回拒绝说明（原因与出路：取消固定、处理待审阅或冲突中的批次）。
      - 默认 `LIMITS`：30 天、5 GB（按十进制 5 000 000 000 字节）。测试用 `Retention::with_limits` 注入阈值；时钟由调用方传入。
    - 核心库 `store/checkpoints.rs`：候选批次、去重占用 `checkpoint_bytes`（`:58`，检查点条目引用的不同 Blob 的字节数之和）、清理 `clear_batch_checkpoints`（`:69`，删去基线与结果检查点的条目，记下清理时间；批次、检查点身份、恢复记录保留；解除的 Blob 引用由票 126 的回收器处理）、固定、`earliest_restorable_at`。
    - 迁移（`store.rs:1120`，排在 `MIGRATIONS` 末尾，129 之后）：`change_batch.pinned_at`、`change_batch.checkpoint_cleared_at`；旧批次升级后未固定、完好。降级夹具 `revert_blob_reference_indexes_for_test` 先撤去这两列；票 129 的账本重放夹具（`host.rs:1007`）同时撤去这两列、回到 129 之前的版本。
    - 维护作业：`maintenance.rs` 只登记一项（字段、构造、`run_once` 里先于 Blob 回收调用 `sweep`，日志记录的 `checkpoints` 字段）。
    - 写入闸：两条登记批次的入口在登记之前调用 `RunManager::checkpoint_room`（`run_manager.rs:2695`）：shell 路径 `:2630`，Pi 文件工具路径 `run_manager/files/write.rs:268`。拦下时命令 NotStarted，没有批次登记，Run 照常收束。
    - 恢复：检查点已清理的批次拒绝恢复，`RestoreRefusal::CheckpointCleared`（`restore.rs:309`）。
    - 协议：`ChangeBatchView.pinned`／`checkpointClearedAt`、`BatchReview.checkpointClearedAt`、`RestoreRefusal::CheckpointCleared`；命令 `pin_change_batch`（经 `Review::pin`，`review.rs:181`）与 `earliest_restorable`（经 `Review::earliest_restorable`，`review.rs:191`）。「最早可恢复到」是 Workspace 此刻的事实，不放进 `RunDetail`：最初放在 `RunDetail` 里时，批次结果在 Run 结束后才记下，Run 的记录随时间变化，`run_manager::tests::history::history_reads_back_after_a_restart_while_offline_and_later_edits_change_none_of_it` 在全量运行中失败（`red-history/`），修正为按 Workspace 读取（`32bc31507`）。
    - 界面：Run 面板批次区（`RunsPanel.tsx`）顶部「最早可恢复到 <时间>」（`EarliestRestorable`，`:643`，按 Workspace 与修订读取），每个批次一个「固定」开关；已清理批次显示「检查点已按保留规则清理：这个批次不能再恢复」，基线版本与保护范围显示「基线内容已清理」，固定开关禁用。改动面板的已清理批次状态为「检查点已按保留规则清理：改动不能再审阅或恢复」，整批／逐文件拒绝按钮禁用。
  - 场景落点（用例名与文件行号，路径相对 `apps/desktop/`）：
    - Git 能力与恢复「检查点过期／清理，仍有固定或待处理引用」①：
      - `checkpoint_retention::tests::a_checkpoint_expires_thirty_days_after_its_batch_settles_and_the_batch_stays`（`src-tauri/src/checkpoint_retention/tests.rs:59`）：29 天不清理、30 天清理；批次记录保留、没有可审阅的改动、占用归零；「最早可恢复到」清理前是基线时间、清理后为空。
      - `pinned_pending_conflicted_restoring_and_in_flight_checkpoints_are_kept`（`:94`）：五种理由各自挡住清理，`hold` 单独返回对应理由；接受改动后仍可清理（其余用例）；取消固定后重新参与保留规则。
      - `over_capacity_clears_the_oldest_until_the_deduplicated_bytes_fit`（`:188`）：去重计算（300 而不是 400），从最早的开始清理、回到上限即停；也覆盖「被之后的批次改过的已接受批次不算待审阅」。
      - `a_batch_restored_to_its_baseline_is_no_longer_pending`（`:340`）。
      - `a_cleared_batch_refuses_to_restore`（`:277`）：已清理批次的恢复被拒绝、什么都不写。
    - Git 能力与恢复「检查点过期／清理…」③：
      - `src/runView.test.ts:936` `票 127: a pinned batch offers to unpin and a cleared one says its checkpoint is gone and cannot be pinned`；
      - `src/runView.test.ts:958` `票 127: the batch area says how far back the Workspace can still be restored`；
      - `src/restoreView.test.ts:361` `票 127: a batch whose checkpoint was cleared offers no restore and says why if asked`；
      - `src/reviewView.test.ts:391` `票 127: a cleared batch reads as cleared by the retention rule, not as a batch without changes`。
    - Git 能力与恢复「检查点容量满且无法安全清理」①：`making_room_clears_what_it_safely_can_and_refuses_when_nothing_can_go`（`checkpoint_retention/tests.rs:307`）。
    - Git 能力与恢复「检查点容量满且无法安全清理」②：`run_manager::tests::a_full_checkpoint_store_with_nothing_safe_to_clear_stops_the_write_before_its_batch`（`src-tauri/src/run_manager/tests.rs:3562`）：真实 Gateway、Pi、假上游与监督器；shell 与 Pi 文件工具两条写入路径都在登记批次之前被拦下，说明原因与出路，没有写入；Run 照常收束（收束类写入不受影响）；固定的批次没有被清理。
    - 跨行「维护作业」①：
      - `the_maintenance_job_clears_expired_checkpoints_and_logs_the_pass`（`checkpoint_retention/tests.rs:213`）：作为维护作业的一项运行，结果写进宿主日志；
      - `a_sweep_yields_when_its_slice_is_used_and_the_next_resumes_from_the_break`（`:240`）：时间片用完让出，下次从断点继续、不重新判断断点之前保留的批次，一轮走完断点清空。
    - 迁移「从旧版本升级后数据仍在」：既有 `store::batches::tests::upgrading_old_checkpoints_keeps_their_contents_and_restores_without_inventing_git`（`src-tauri/src/store/batches/tests.rs:24`）经降级夹具撤去本票两列后重新升级，审阅结果（含 `checkpointClearedAt: null`）不变，只登记。
  - 验收条：
    - ①新实现（期限、去重容量、最早的先清理）。
    - ②新实现（五种保留理由；接受不等于固定）。
    - ③新实现（批次保留、已清理说明、恢复禁用与拒绝、「基线内容已清理」）。
    - ④新实现（固定开关、取消固定重新参与、「最早可恢复到」）。原生界面未验证。
    - ⑤新实现（写入前拦下并说明；收束不受影响）。
  - 证据 `.scratch/checks/127/`：
    - RED（全部 TEST_FAILED，命中预期断言）：`red-expiry/`、`red-holds/`、`red-capacity/`、`red-job/`、`red-slice/`、`red-restore/`、`red-room/`、`red-gate/`（只含 shell 路径；文件工具路径是 GREEN 之后加的，由变异 m12 证明）、`red-views/`。`invalid-red-job-compile-error/`、`invalid-red-slice-compile-error/` 是测试本身编译失败的运行，保留，不作结论。
    - GREEN：`green/`、`green-final/`（变异基线）、`green-views/`；`failed-green-views-old-shape/` 是既有整形用例未更新时的一次失败，保留。
    - `a_batch_restored_to_its_baseline_is_no_longer_pending` 首跑即通过（实现已有），由变异 m07 证明。
    - `red-history/`：「最早可恢复到」放在 `RunDetail` 时第一次合并尝试的 `pnpm check`，history 用例失败（见上）。
    - 提交 hook 的 `pnpm check` 日志：`commit/`（`34572fc5a`、`32bc31507`；`merge-attempt-2-failed-pnpm-check.log` 是第二次合并尝试，129 的账本重放夹具按「自己的迁移在最后」降级而失败，修好后合并提交 `7f7735082` 通过）。合并后 desktop `cargo test` 1229 通过／0 失败／22 ignored。
  - 变异（`mutants/`，基线 `green-final/`，14 个全部 KILLED，`*.compare.json`／`*.report.json` 为比较；每次由脚本还原源码并核对）：
    - m01 去掉固定、m02 去掉在途 Run、m03 去掉恢复中、m04 从不待审阅、m05 冲突当作待审阅：被 `pinned_pending_…_are_kept` 杀死；
    - m06 已接受又被后续改过仍算待审阅：被 `over_capacity_…` 杀死；
    - m07 已恢复回基线仍算待审阅：被 `a_batch_restored_…` 杀死；
    - m08 30 天改为严格大于：被 `a_checkpoint_expires_…` 杀死；
    - m09 不保存断点：被 `a_sweep_yields_…` 杀死；
    - m10 占用不去重：被 `over_capacity_…` 杀死；
    - m11 不拒绝已清理批次的恢复：被 `a_cleared_batch_refuses_to_restore` 杀死；
    - m12 去掉文件工具路径的闸、m13 去掉 shell 路径的闸：被 `a_full_checkpoint_store_…` 杀死；
    - m14 维护作业不登记：被 `the_maintenance_job_…` 杀死。
    - 局限：变异之后又有几处改动（删去未用的 `checkpoint_cleared_at` 读取函数；`clear` 改经 `hold` 重新读取批次，原来复用候选行，否则 `hold` 在非测试构建里没有调用方、clippy 拒绝；清理事务未生效时记为失败而不是已清理；「最早可恢复到」移出 `RunDetail`、到期用例加了它的断言），之后没有重做变异，只重跑了相关用例与完整 `pnpm check`。
  - 度量（`metrics/`：`cargo llvm-cov` 只跑 `checkpoint_retention::` 与写入闸用例得到 `lcov.info`；CC 取自 crapper，覆盖按函数行区间算，见 `crap.txt`；在上述 `clear` 改动之前测量）：`sweep` 9.7、`make_room` 9.0、`settled_batch` 8.2、`judge` 7.0、`clear_batch_checkpoints` 6.0、`clear`／`hold`／`candidate` 5.0、`count` 4.1，其余 ≤ 3。全部低于 10。
  - 备注（需要协调者知晓或裁定）：
    - ①「冲突处理中」的口径：最近一次恢复 `Held`／`Partial` 且仍有待审阅改动；冲突处理完（接受或恢复）即解除。
    - ②「恢复中」按 `checkpoint_restore.ended_at IS NULL`：进程中断留下的恢复（`Interrupted`）也一直保留，直到有恢复记下结束。
    - ③容量满时写入闸先同步清理可以安全清理的检查点再判断，不等下一次维护作业。
    - ④基线不完整（`blocked`）的批次也按期限与容量清理（从未写入，没有审阅理由）；它们在界面上不能固定。
    - ⑤5 GB 按十进制字节算。
    - ⑥已知窗口：判断待审阅要读磁盘，不在清理事务里；判断之后、清理之前磁盘又变的极短窗口没有覆盖。清理与开始恢复之间的竞争由清理事务核对未结束的恢复挡住一侧；恢复的预检若读到已清理的材料，会按材料缺失作为冲突，不写入。
    - ⑦第一次产品提交（`34572fc5a`）时没有用 `heavy.sh` 包住 `git commit`，那次 hook 的 `pnpm check` 可能与其他实现者的重型命令同时运行过；之后的提交都经 `heavy.sh`。
  - 未验证：
    - 原生复验不归本会话（没有界面驱动），记为未验证。复验步骤：
      1. 在 `impl/127` 上构建应用包；
      2. 用测试数据区跑一个会写文件的 Run，在 Run 面板批次区确认「最早可恢复到」与「固定」开关；固定后重开 Run 详情，开关仍为「取消固定」；
      3. 过期：退出应用，把该批次的 `change_batch.ended_at` 改到 31 天前（`sqlite3`），取消固定并接受改动后启动，进入主界面后看 `logs/host.log` 的 `"event":"maintenance"` 记录 `checkpoints.cleared = 1`，批次区显示「检查点已按保留规则清理」「基线内容已清理」，改动面板拒绝按钮禁用；
      4. 容量满：需要可注入阈值的构建，或在测试数据区放入超过 5 GB 的检查点内容并固定其批次；再发起写入 Run，命令被拦下并显示原因与出路。
    - 未推送，未写 GitHub；State、Status、验收框未改。
- 2026-11-28，合并（durio-merge-127）：`impl/127` 的 `87e0b9298`（含合并提交 `7f7735082`）以 `git merge --no-ff` 并入 `int/data-lifecycle-125`，合并提交 `b033ae8d0`；无冲突（`impl/127` 已包含集成分支此前的 HEAD `969f954ac`），合并结果的产品文件与 `impl/127` HEAD 完全相同。
  - 检查：重跑，不复用。`7f7735082` 那次 hook 的 `pnpm check` 日志没有留下，且合并时改了票 129 的账本重放夹具，故经 `scripts/agent-checks/heavy.sh pnpm check` 在合并结果上重跑：exit 0。日志 `.scratch/checks/127/merged/pnpm-check.log`（原件 `~/Durio-artifacts/p2-125-int/127-merged-pnpm-check.log`）。全仓 Rust 合计（23 行 `test result` 相加）1361 通过／0 失败／26 ignored，其中 desktop 1229 通过。
  - 被改的票 129 夹具：`apps/desktop/src-tauri/src/host.rs:968` `a_finished_run_before_the_cleanup_column`（`a_snapshot_restore_replays_the_ledger_so_cleaned_content_does_not_come_back`，`:1021`，使用它）。原来只撤去 `run.content_cleared_at`、`user_version` 降到 `SCHEMA_VERSION - 1`；现在同时撤去本票的 `change_batch.pinned_at`、`change_batch.checkpoint_cleared_at`，降到 `SCHEMA_VERSION - 2`（`:1007`–`:1014`），因为本票迁移排在 129 之后。
- 2026-11-28，评审修复（`impl/125-review-fix`）：修复范围见 `~/Durio-artifacts/p2-125-int/review/fix-scope.md`（裁定人 gpt-6.2-astra，用户授权），评审报告 `review/code-review.md`。证据在 `.scratch/checks/125-review-fix/<条目>/`，CRAP 与变异见 `.scratch/checks/125-review-fix/metrics/README.md`。每个提交的 pre-commit 都跑过完整 `pnpm check` 并通过；未推送，未写 GitHub；State、Status、验收框未改。
  - P-5＋S-3（`58df8926a`）：`make_room` 对每个候选单独判断：被并发清理或已改为受保护的跳过，无法核实的保留并继续处理后面的；每处理一个都重读去重占用，读不出总量时明确报「核对失败」。拒绝说明里的上限取自生效的 Limits，逐个列出挡住的批次、原因和出路；维护日志记下保留批次的身份与理由。
  - P-13（`51df60383`）：宿主在同一条语句里拒绝固定检查点已清理的批次，提示「检查点已按保留规则清理，无法固定」；仍允许取消固定。
- 2026-11-29，协调者：已并入 `int/data-lifecycle-125`，评审修复也已并入。State 记为「已实现，待用户接受」。原生验收还没有做，要在 cmux 里做，记为未验证。待确认的现状、裁定与已知限制汇总在[规格 125 的 Comments](125-data-lifecycle.md#comments)。未推送、未写 GitHub。
- 2026-11-29，协调者（原生验收）：原生 5 条通过，1 条未验证。通过的是「最早可恢复到」、固定与取消固定、过期批次清理后的说明、恢复按钮不起作用、已清理批次的「固定」开关禁用。未验证的是容量满时拦下写入：构建里没有注入阈值的入口，Astra 裁定按「原生未验证，自动证据通过」接受。已清理批次的开关旁没有就地说明、宿主的「无法固定」在界面路径上走不到，Astra 裁定维持现状，界面所见与宿主用例分别登记。记录见[规格 125 原生验收](../deliveries/125-data-lifecycle/native-20261129/README.md)。
- 2026-11-29 用户在提问框中选择「接受并快进 main」：接受本票；待确认的现状与已知限制按[规格 125 的 Comments](125-data-lifecycle.md#comments)所列一并接受。`main` 从 `dd21ea0ef` 以 `git merge --ff-only` 快进到 `int/data-lifecycle-125` 的 `87a9c2d44`，[合入回读](../deliveries/125-data-lifecycle/main-merge.json)；原生验收见[记录](../deliveries/125-data-lifecycle/native-20261129/README.md)。未推送、未写 GitHub。
