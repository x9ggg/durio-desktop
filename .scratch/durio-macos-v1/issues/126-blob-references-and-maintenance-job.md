# 126：Blob 引用与回收，维护作业

ID: 126
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-29 用户接受）
Assignee: none
Blocked by: none
Parent: 125
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-29 用户接受、本地 closed／completed 并合入 main；远端恢复并获授权后创建真实映射、同步实现／评审修复／原生验收／关闭并回读）
Updated: 2026-11-29（用户接受，本地合入 main）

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

- 2026-11-27，实现（durio-impl-126，分支 `impl/126`，起点 `int/data-lifecycle-125` 的 `dd21ea0ef`，交回前两次并入该分支：`e6291b787`（票 123）与 `8935a0f2c`（票 132），后一次在 `MIGRATIONS` 末尾冲突，按集成分支顺序把 126 的索引迁移排在 132 之后；合并提交 `623f4c422` 通过提交 hook 的完整 `pnpm check`）：
  - 核实的事实（规格「实施时需要核实的事实」第 1 条）：当前 schema 里引用 Blob 的列共 10 个，全部带 `REFERENCES blob(id)`：`attempt.request_blob`／`response_blob`、`checkpoint_entry.content_blob`（检查点条目）、`git_panel_operation.result_blob`、`tool_call.output_blob`、`tool_step.output_blob`、`turn.prompt_blob`、`turn_context.snapshot_blob`、`verification_check.inputs_blob`、`verification_confirmation.inputs_blob`。所有 `put` 的调用方都在同一事务里 `insert_blob` 并写引用列，或只在内存里暂存（`run_manager/files.rs:278` 的 `call.read` 是同一份 `tool_step.output_blob`；基线捕获在写 `checkpoint_entry` 之前先落盘，由宽限期覆盖）。`restore_item.target`／`before` 与 `change_acceptance.version` 的 JSON 里带内容的 SHA-256，但恢复读的是依据检查点的 `checkpoint_entry`，这些 JSON 不需要 Blob 内容，所以不算引用。核心库开着 `foreign_keys`，删除仍被引用的登记会被外键拒绝，这是第二道保护。读取侧已有：Blob 不存在时 `get_verified` 报 NotFound，视图显示「…的内容缺失」（票 71）；标识不符原来报「内容与标识不符」，作为错误显示，不显示为完整。
  - 实现：
    - 回收资格按引用列查询，不存计数。`CoreStore::blob_reference_columns`（`store/blobs.rs:10`）从 schema 读出外键指向 `blob` 的列与所有 `*_blob` 列；`release_blob`（`:32`）在一个事务里核对此刻有没有引用，以及登记是否早于宽限期，满足才删登记。新迁移给 10 个引用列各建一个索引（`store.rs:1085`），核对一份 Blob 不用扫全表。
    - `BlobStore` 加了写入闸：`put` 遇到已有的同内容时续期修改时间（`renew`，`blob_store.rs:118`）。`collect`（`:150`）持闸核对文件修改时间早于宽限期，再按引用删登记，最后删文件。锁的顺序是先核心库连接、后写入闸；`put` 不持核心库连接，所以不会死锁。标识不符的错误改为「内容损坏：内容与标识不符」。
    - 维护作业 `maintenance.rs`：`Maintenance::start`（`:70`）在 Tokio 上启动时跑一次，之后每 6 小时一次；每次在阻塞线程上运行一个 5 分钟的时间片（`run_once`，`:92`）。时钟可以注入。Blob 回收按分片 `00`…`ff`、分片内按标识顺序处理目录里的文件和核心库里的登记，每处理一份推进断点。时间片用完就让出，下次从断点继续；一轮走完后断点清空。每次运行的范围与结果（`from`／`to`／`complete`／`removed`／`referenced`／`fresh`／`failed`）作为 `event: "maintenance"` 写进宿主日志。127、128 往 `run_once` 里加自己的工作项即可，本票没有预写。
    - 宿主接线：`host.rs:419` 在 RunManager 启动成功之后、构造 `Host` 之前启动作业，不在迁移那一段；启动被阻止时走不到这里。`host/shutdown.rs:79` 在收束时停下作业。
  - 场景落点（用例名与文件行号，路径相对 `apps/desktop/`）：
    - 持久化 P2「共享 Blob」①：
      - `maintenance::tests::every_kind_of_reference_holds_a_blob_past_the_grace_period`（`src-tauri/src/maintenance/tests.rs:59`，清单 `REFERENCE_COLUMNS` 在 `:45`）：10 列逐一挡住回收；同时有一份无引用的对照被删掉，运行没有 `failed`；schema 里的引用列与清单逐项相等，所以新增引用列时这条用例失败。
      - `a_shared_blob_stays_until_its_last_reference_is_gone`（`:135`）：共享 Blob 解除一处引用后仍保留，全部解除后文件与登记都删掉。
      - `an_orphan_is_deleted_only_after_the_grace_period`（`:172`）：23 小时不删，25 小时删。
      - `writing_the_same_content_again_restarts_the_grace_period`（`:195`）。
    - 持久化 P2「Blob 缺失或内容标识不符」①：
      - `blob_store::tests::a_missing_blob_reads_as_missing_and_a_changed_one_as_damaged`（`src-tauri/src/blob_store.rs:297`），新增。
      - `run_manager::tests::a_damaged_record_that_still_reads_as_a_record_is_reported_not_shown`（`src-tauri/src/run_manager/tests.rs:1403`），本票加了「内容损坏」断言。
      - 既有 `a_missing_record_reads_as_missing_but_a_damaged_one_is_reported`（`:1373`），只登记。
    - 持久化 P2「Blob 缺失或内容标识不符」③：既有 `src/runView.test.ts:465` `票 71: a record whose content is gone, one still to come and one never saved read apart`、`:807` `票 71: a saved output or a delivered result whose record is gone is a missing record…`，只登记。
    - 跨行「维护作业」①：
      - `a_run_yields_when_its_slice_is_used_and_the_next_resumes_and_rechecks`（`maintenance/tests.rs:214`）：时间片用完让出，下次从断点继续；上次扫描时无引用、轮到它之前被引用的 Blob 不删；走完一轮后再跑一次，没有额外删除。
      - `the_job_runs_at_start_and_then_every_six_hours`（`:278`）。
      - `host::tests::a_ready_host_runs_maintenance_and_logs_it`（`src-tauri/src/host.rs:688`）。
      - `host::tests::a_blocked_start_does_not_run_maintenance`（`:709`）：核心库未就绪时不运行。
  - 验收条：
    - ①～③新实现。
    - ④基本是只补证据：缺失原本就显示「内容缺失」；损坏原本作为错误显示，本票把文案补上「内容损坏」。
    - ⑤⑥新实现。
  - 证据 `.scratch/checks/126/`：
    - RED：
      - `red-refs/`：回收器还是空壳，无引用的对照没有被删，TEST_FAILED。
      - `red-damaged/`：文案还没有「内容损坏」，TEST_FAILED。同一次运行里其余 8 条首跑即通过，因为在第一条用例转 GREEN 时，回收、宽限期、续期、时间片、调度和宿主接线已经一起写好了。这几条行为没有单独的 RED，改由下面的变异证明。
    - GREEN：
      - `green/`；
      - 并入集成分支后的 `green-merged/`；
      - `green-merged-2/`：调度用例改为最多等模拟 13 小时，原来没有上限，m7 时会一直挂住；
      - `green-final/`：拆分 `collect_blobs`、`collect` 之后；
      - `green-final-2/`：拆出 `BlobPass::count` 之后，为最终版本。
    - 全量 `cargo test` 1194 通过／0 失败；产品提交 `7aede1df2` 通过提交 hook 的 `pnpm check`。
  - 变异（`mutants/`，全部 KILLED，源码已还原并核对）：
    - 以 `green-merged/` 为基线：
      - m1：`release_blob` 不查引用。外键拒绝删除，`failed` 非空，被引用列用例杀死。
      - m3：续期不改修改时间。
      - m4：让出时不保存断点。原来的诊断串选错，比较判 INVALID；同一份记录用 `m4b` 重比，KILLED。
      - m5：从不让出。
      - m6：间隔改为 3 小时。
    - 以 `green-merged-2/` 为基线：
      - m7：不写宿主日志。第一次运行时调度用例无限等待，被我中止，记录保留。`-2` 是重跑。
      - m8：去掉「内容损坏」。第一次运行被我误杀，判 RUNNER_ERROR；`-2` 的诊断串选错，判 INVALID；`m8b-…-2` 重比，KILLED。
    - 以 `green-final/` 为基线：m2 去掉宽限期核对。第一版 m2 针对拆分前的源码，KILLED；拆分后重做为 `m2c`，KILLED。`m2b-not-applied-by-mistake/` 是一次脚本笔误、变异没有施加的运行，保留，不作结论。
  - 度量（`metrics/`：`cargo llvm-cov` 只跑 `maintenance::`、`blob_store::` 与两条宿主用例，得到 `lcov.info`；crapper 对不上 lcov，CC 取自 `crapper-rs.txt`，覆盖按函数行区间算，见 `coverage-by-lines.txt`）：
    - `put` 9.3、`collect` 9.1、`release_blob` 8.0、`ids_with_prefix` 8.0、`collect_blobs` 7.0；
    - `count` 5.1、`blob_reference_columns` 5.0、`start` 4.3、`modified_ms` 4.2、`renew` 4.0、`reference_columns` 4.0；
    - `shard_ids` 3.3、`get_verified` 3.1、`blob_ids_with_prefix` 3.0、`collect_one` 2.0、`run_once` 2.0。
    - 全部低于 10。`collect_blobs` 原来 CC 16，拆出 `reference_columns`／`shard_ids`／`collect_one`／`BlobPass::count` 后降到 7。测试夹具 `reference_blob_for_test` 的 CC 是 13，只在测试构建里。
  - 备注：
    - ①新增迁移（引用列索引）后，从当前 schema 往回拆的旧库夹具要先删掉这些索引。改动是 `revert_blob_reference_indexes_for_test`（`store.rs:1234`），接在 `revert_user_process_recovery_for_test` 与 `store/batches/tests.rs` 的一处内联夹具里。之后加迁移的票（127～132）合并时，会在 `MIGRATIONS` 末尾冲突。
    - ②既有用例 `a_running_host_expires_old_log_archives_without_waiting_for_rotation`（`host.rs:1538`）逐字节比较宿主日志。现在启动时那一次维护作业也写宿主日志，所以改成等维护记录写完再取基准。
    - ③资格判定以文件修改时间与登记的 `created_at` 计宽限期，两者都要早于 24 小时；被引用的 Blob 即使文件已经缺失也保留登记，读取时照常显示「内容缺失」。
    - ④作业的断点只在内存里，应用重启后从头扫；重复执行没有额外效果。
    - ⑤`put` 中断留下的 `.tmp*` 临时文件不在标识格式内，不回收。
    - ⑥本票没有删除空的分片目录。
  - 未验证：
    - 原生复验（宿主日志里出现 `maintenance` 记录、过期孤儿被删）不归本会话，记为未验证。复验步骤：
      1. 在 `impl/126` 上构建应用包；
      2. 在测试数据区 `blobs/<前两位>/` 下放一个 64 位十六进制文件名、修改时间早于 24 小时的文件（`touch -t`），再放一个修改时间是现在的；
      3. 启动，进入主界面后看 `logs/host.log` 里的 `"event":"maintenance"` 记录：前一个文件被删，后一个保留；
      4. 再用 `user_version = 99` 的核心库启动到阻止页，确认没有 `maintenance` 记录。
    - 大库上时间片的实际吞吐（百万级 Run）没有测。
    - 未推送，未写 GitHub；State、Status、验收框未改。

- 2026-11-27 merger：impl/126 并入 int/data-lifecycle-125。
  - 并入 `impl/126` HEAD `fc46d9dbc`；合并提交 `8d3118e43`（`--no-ff`），无冲突。
  - 合并结果的产品文件（非 `.scratch/` 与 docs）与 `impl/126` HEAD 完全相同；因实现者合并提交 `623f4c422` 的 hook 未留日志，仍经 `scripts/agent-checks/heavy.sh pnpm check` 重跑：exit 0。
  - 日志 `~/Durio-artifacts/p2-125-int/126-merged-pnpm-check.log`，副本 `.scratch/checks/126/merged/pnpm-check.log`。
  - 全仓 Rust（23 行 test result 相加）：1334 通过／0 失败／26 ignored。
  - State、Status、验收框未改；未推送，未写 GitHub。
- 2026-11-29，协调者：已并入 `int/data-lifecycle-125`，评审修复也已并入。State 记为「已实现，待用户接受」。原生验收还没有做，要在 cmux 里做，记为未验证。待确认的现状、裁定与已知限制汇总在[规格 125 的 Comments](125-data-lifecycle.md#comments)。未推送、未写 GitHub。
- 2026-11-29，协调者（原生验收）：原生通过。宿主日志每次启动都有 `maintenance` 记录；过期的孤儿 Blob 被删，宽限期内的还在。孤儿是应用退出后手工放的。记录见[规格 125 原生验收](../deliveries/125-data-lifecycle/native-20261129/README.md)。
- 2026-11-29 用户在提问框中选择「接受并快进 main」：接受本票；待确认的现状与已知限制按[规格 125 的 Comments](125-data-lifecycle.md#comments)所列一并接受。`main` 从 `dd21ea0ef` 以 `git merge --ff-only` 快进到 `int/data-lifecycle-125` 的 `87a9c2d44`，[合入回读](../deliveries/125-data-lifecycle/main-merge.json)；原生验收见[记录](../deliveries/125-data-lifecycle/native-20261129/README.md)。未推送、未写 GitHub。
