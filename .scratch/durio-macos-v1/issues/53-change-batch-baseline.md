# 53：建立写入前基线与 Change Batch

ID: 53
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-09 最终候选 `78ce373d` 逐项核对后本地关闭）
Assignee: none
Blocked by: 48, 49
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Implementation commits: 6f4664c6570866462161c32c2febbf7cec323cd8（2026-11-06 两处存活补测与每实例测试接缝）；原实现 b5510963（宿主）, 196e7229（界面）, 6157146b（dryer 重复消除，最终代码）；记录 514bd3de；合并 8bf5359d、合并树检查记录 47d8c59f；原生补证 2dbeac93、fe45a00e（并入 37ff96cd）；2026-11-07 恢复边界修复产品 `bf9a9d4f`
Sync: pending（追加 2026-11-09 最终候选关闭记录，保留原关闭、重开、修复与复审历史；未同步远端；追加 2026-11-10 候选 048ea270 两轴复审处置）
Updated: 2026-11-10（追加候选 048ea270 两轴复审处置；保持 closed）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 捕获已有内容、串行取得写入归属；保护不完整时阻止新批次，并显示保护范围。

**Blocked by:** [48：升级数据前自动快照](48-upgrade-snapshot.md)、[49：打开目录进入工作台](49-open-workspace.md)。

## Acceptance criteria

- [ ] 在实际重叠 Workspace 取得受管写入归属，首次 Agent 写入前建立 Change Batch 与检查点；其他受管写入排队，用户已有内容属于基线。
- [ ] 文件内容与恢复所需元数据保存在受保护的核心库／Blob 依据中，项目脚本不能改写；内容与版本关联可回读，不使用影子 Git。
- [ ] 保护范围、再生物排除及不可恢复后果可见，ignore 不等于可丢弃；捕获失败、捕获中内容改变或支持限制导致基线不完整时阻止新批次。
- [ ] 恢复依据保持准确，不能用有损脱敏内容冒充原版本；不能同时满足安全与完整保护时明确失败和缺口，不继续写入。
- [ ] 验证既有内容保留、重叠写入串行、必要持久化失败及不完整基线；用户可查看批次身份、基线版本和保护状态。

## Scope and verification

交付可核验的写入前保护与占用状态；逐文件审阅／接受和恢复分别由 62、63 承接。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 9](09-file-git-recovery.md)、[票 19](19-storage.md)、[票 10](10-execution-lifecycle.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Delivery record（2026-11-03，本地提交、未推送；待协调者整合核对）

实施者：Claude Code implementer 子 agent，worktree `/Users/nineofour/.codex/worktrees/durio-p1-t53/Durio-desktop`，分支 `codex/p1-53-change-batch-baseline`，起点 `8b875156`，最终代码 `6157146b`。只用临时数据区、合成目录与合成凭证；未调用真实模型，未读写 Keychain／凭证，未调整 TCC、证书或签名；未推送、未写 GitHub。交付材料：[deliveries/53-change-batch-baseline](../deliveries/53-change-batch-baseline/README.md)（实现概要、证据索引与供 55／61／62／63 复用的接口形状）。

**迁移：** 在 `MIGRATIONS` 末尾追加 1 条（`-- 票 53：写入前基线与 Change Batch`）：`code_checkpoint`、`checkpoint_entry`、`checkpoint_exclusion`、`checkpoint_gap`、`change_batch` 五张表；旧库升级后没有批次，不为已有 Run 补造基线。测试只用 `MIGRATIONS.len()` 推导版本（顺带把既有升级用例里写死的 `10` 改为 `MIGRATIONS.len()`）。

**协议：** `RunDetail` 增加 `change_batches`；新增 `ChangeBatchView`、`ChangeBatchState`、`BaselineView`、`ProtectionExclusion`、`ExclusionRule`、`ProtectionGap`、`GapReason`；经 `pnpm protocol:gen` 生成，`protocol:check` 在三次 pre-commit 中通过。

### 验收项

| 验收项                                                                                                               | 结论                                                                                                                                                                        | 证据                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| -------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 实际重叠 Workspace 取得受管写入归属，首次 Agent 写入前建立 Change Batch 与检查点；其他受管写入排队；已有内容属于基线 | 已证明（shell ToolCall 这一当前唯一的 Agent 写入路径）                                                                                                                      | `the_first_command_runs_only_after_a_change_batch_holds_a_complete_baseline_of_what_was_there`（用户已有的 `durio-ran.log` 内容在基线中，命令追加而非覆盖）；`a_run_in_an_overlapping_workspace_waits_for_write_ownership_then_takes_the_first_runs_result_as_its_baseline`（嵌套目录另行登记的 Workspace 排队，前一 Run 释放后才建批次）；`a_second_command_in_the_same_run_reuses_its_open_batch_instead_of_waiting_for_itself`；`a_queued_command_whose_call_is_cancelled_leaves_the_queue_and_never_runs`；`write_lease::tests` 4 项（同目录、嵌套、同一目录不同路径、FIFO 不插队、放弃者出队）；RED `checks/red-run-manager`，green `checks/green-rust`，手工变异 m1／m2／m5／m6 |
| 内容与恢复元数据保存在受保护的核心库／Blob 依据中，项目脚本不能改写；可回读，不用影子 Git                            | 部分：存储位置与回读已证明；「项目脚本不能改写」目前依靠依据位于 Workspace 之外、宿主独占的应用数据区（票 49 拒绝与数据区重叠的 Workspace），OS 级阻止有待票 55 的 Seatbelt | `existing_content_is_captured_byte_for_byte_with_its_metadata_and_nothing_is_written_to_the_workspace`（字节、权限、mtime、链接本身、硬链接独立内容；Workspace 不变、无 `.git`）；`baseline_content_reads_back_only_while_it_matches_its_recorded_identity`（被改动／缺失的 Blob 报错）；`a_batch_is_recorded_before_its_baseline_and_reads_back_with_its_version_and_protection_scope`                                                                                                                                                                                                                                                                                               |
| 保护范围、再生物排除及不可恢复后果可见，ignore 不等于可丢弃；捕获失败、捕获中改变或支持限制导致不完整时阻止新批次    | 已证明（逻辑与界面纯函数）；原生 WebView 显示未实测，见缺口                                                                                                                 | `ignored_files_are_protected_and_only_git_metadata_and_dependencies_are_excluded`；`a_file_changed_while_it_was_read_leaves_a_gap_and_no_saved_version`；`entries_added_or_removed_while_a_directory_was_captured_leave_a_gap_on_that_directory`；`oversized_special_and_unreadable_objects_are_gaps_not_silently_skipped`；`an_incomplete_baseline_blocks_the_batch_and_the_command_never_runs`（m3 KILLED）；界面 `a change batch shows its identity, baseline version and what is protected` 等 3 项（`checks/red-ts`→`checks/green-ts`）                                                                                                                                          |
| 恢复依据准确，不以有损脱敏内容冒充原版本；不能同时满足安全与完整保护时明确失败和缺口，不继续写入                     | 已证明                                                                                                                                                                      | `content_names_and_link_targets_holding_a_known_secret_are_never_saved_and_leave_gaps`（Blob 库既无秘密也无 `[REDACTED]` 替身）；端到端 `an_incomplete_baseline_blocks_the_batch_and_the_command_never_runs`（`.env` 含宿主凭证 → 批次 blocked、命令未执行、数据区无明文）                                                                                                                                                                                                                                                                                                                                                                                                            |
| 验证既有内容保留、重叠写入串行、必要持久化失败及不完整基线；用户可查看批次身份、基线版本和保护状态                   | 已证明（持久化失败两处：批次登记、基线写入；查看经 `run_detail` 与界面纯函数）；原生界面截图缺                                                                              | `when_the_change_batch_cannot_be_recorded_the_command_never_runs`、`when_the_baseline_cannot_be_recorded_the_command_never_runs_and_the_batch_shows_no_baseline`、`a_baseline_that_cannot_be_written_leaves_the_batch_capturing_and_no_partial_checkpoint`、`a_blob_store_that_cannot_save_is_an_error_not_a_gap`、`an_unreadable_gap_record_is_an_error_not_a_complete_baseline`、`upgrading_the_previous_core_store_keeps_its_runs_and_makes_up_no_baseline`                                                                                                                                                                                                                        |

### 检查与质量工具

- 三次 pre-commit 的 `pnpm check` 全部 PASS（`checks/pre-commit-*.txt`；`6157146b` 为最终代码那一次）。
- crapper：改动函数 CRAP 全部 < 10（`checks/crapper-rust.txt`）；首次运行因既有计时用例失败导致覆盖率无效，原样保留。
- dryer：本票新增的一处重复在 `6157146b` 消除；最终只剩本票之前已有的一对用例（`checks/dryer-6157146b.txt`）。
- mutator：Rust 两轮、TS 一轮；除已删除的不可达分支、行号错位的 UNCOVERED 与已改写消除的等价变异外全部 KILLED；RunManager 接入另有 6 个手工变异经 `check:evidence compare` 判定 KILLED（`checks/manual-mutants`）。

### 偏差、首次失败与缺口

- **TDD 偏差：** `baseline.rs`、`write_lease.rs`、`store/batches.rs` 的实现与其单元测试同时写成，没有先保存这三块的 RED；有效 RED 只针对 RunManager 接入（测试写于接入之前，`checks/red-run-manager`）与界面（空骨架，`checks/red-ts`）。这三块的测试有效性由 mutator 两轮补证，不追认为 TDD。
- **首次失败（未经 evidence 保存）：** 首次运行 `write_lease` 单测 4 项失败——已取得的申请在其排队凭据丢弃时把自己的持有记录一并移出（归属被提前释放）；修为凭据只退出等待表后通过。同一次 `baseline` 单测 1 项因断言里缺口顺序写反而失败，改断言。首次端到端 RED 尝试因命令里误留的 `cat` 等待标准输入而挂起、未产生回执，停掉后重跑得到 `checks/red-run-manager`。
- **既有不稳定用例：** `gateway::tests::the_log_writer_finishes_once_both_streams_close` 在高负载下失败一次（首次 crapper），与本票无关；质量工具的测试命令跳过了它。
- **人工缺口：** Trace 详情中的 Change Batch 卡片未在原生 WebView 中实测——进入工作台需要系统「打开」面板选择目录，只能由用户手动操作。继续条件：用户用 `pnpm dev`（合成模型配置＋假上游）打开一个含 `.env`（写入合成凭证）与普通文件的目录，发送 `durio-fake:shell-ok`，在 Trace 详情核对批次 `blocked`、缺口 `.env`、ToolCall「未执行」；删去 `.env` 再发送一次，核对新批次完整、基线版本与保护范围。
- **范围说明：** 当前唯一的 Agent 写入路径是宿主 shell ToolCall，所以每条 shell 命令都按受管写入处理（只读命令也会建批次）；文件工具（61）、Seatbelt（55）接入同一 `write_batch` 入口。排队原因尚未在界面显示（排队中的 ToolCall 显示为执行中、监督器未启动），等待原因呈现属于 RunBar／生命周期票。保护范围不可由用户调整，超限或特殊文件只能先在目录中处理后重试。Run 结束时以「执行监督器已请求关闭、在途命令已有结局」作为释放归属的条件，逃出进程组的后代是否停止由票 59 核对。WAL＋FULL 的耐久边界沿用票 19，不声称 OS 崩溃不丢。

### 补证（2026-11-03）

补齐「Trace 详情中 Change Batch 卡片的原生 WebView 观察」（协调者 Comments 中本票保持 open 的唯一原因）。补证者：Claude Code implementer 子 agent，worktree `/Users/nineofour/.codex/worktrees/durio-p1-native-53-55/Durio-desktop`，分支 `codex/p1-native-53-55`。证据与 SHA-256：[deliveries/53-change-batch-baseline/native-2](../deliveries/53-change-batch-baseline/native-2/README.md)。

- **构建身份：** 提交 `1a4293df3ad01c9edbb40fa760fadb910434877d`（集成分支 tip，含 50、53、54、55、69），未改产品代码；`desktop-check.sh build` 的 `custom-protocol` debug 宿主，`durio-desktop` SHA-256 `9044446d5c4666d1812f1572856563a33b7f35207d00e70e9184765a3c992ed0`，`durio-supervisor` SHA-256 `8e95efef8ae837dab0ffd658a5255f262ce058736353e31ec02939c2875da89a`。
- **环境：** 隔离 HOME；`desktop-check.sh seed` 经产品打开流程预置当前 Workspace（不经系统面板）；模型走 `DURIO_MODEL_*` 开发接缝＋本机假上游 `scripts/fake-upstream/serve.mjs` 与合成凭证，未调用真实模型、未读写 Keychain；发送前在界面中隔离自检通过，并经「发现工具链」只读发现、登记本机 Homebrew node／npm／pnpm（只写隔离数据区）。
- **含 `.env` 时：** Workspace 为 `notes.md`、`durio-marker.txt` 与写有合成凭证的 `.env`。发送 `run durio-fake:shell-ok` 后卡片为「Change Batch #1 · 基线不完整，已阻止写入」，批次与基线版本（含捕获时间）可见，保护范围「2 个文件、0 个目录、0 个链接，共 67 字节；不按 ignore 规则排除」，保护状态「不完整：1 项未能保护，未开始写入」，未能保护「`.env` — 含宿主已知的秘密…未保存」；ToolCall「未执行」，执行者「未启动」，执行边界「未交给执行监督器」。Workspace 无 `durio-ran.log`、文件哈希不变；数据区与执行侧缓存不含合成凭证（截图 `53-n01`、`53-n02`）。
- **删去 `.env` 再发送：** 新 Run 的新批次保护状态「完整」，显示批次身份、基线版本与捕获时间、同一保护范围；Run 结束后卡片为「写入者已收束，写入归属已释放」；ToolCall 退出码 0，经监督器（pid 9957）在 Seatbelt 边界内执行，Workspace 出现 `durio-ran.log`（截图 `53-n03`、`53-n04`）。
- **核心库只读回读：** `change_batch` 依次为 `blocked`、`released`，都有基线；两个检查点各收录 `notes.md`、`durio-marker.txt`，`content_blob` 等于源文件 SHA-256；`checkpoint_gap` 只有 `.env`／`secretContent`（`core-db-readback.txt`）。
- **结论：** 继续条件所列的原生观察已全部满足，验收项 3、5 中「原生 WebView 显示未实测／原生界面截图缺」的缺口关闭。批次 `open` 状态的卡片（「基线完整，持有写入归属」）只在 Run 进行中出现，本次未截到。另有一次无效尝试：首次键入的标记首字母成了大写，假上游未匹配到工具场景，那次 Run 没有 ToolCall 与批次，已在交付 README 说明。本补证没有发现缺陷，没有改代码。State 保持 open，由协调者核对后关闭。

## Closeout record（2026-11-03，本地关闭）

- 整合：合并 `8bf5359d`（迁移最终第 12 条），记录 `47d8c59f`；原生补证分支 `codex/p1-native-53-55` 经合并 `37ff96cd` 并入，合并树 pre-commit `pnpm check` PASS（`deliveries/p1-coordinator/native-53-55-merge/`）。
- 协调者核对：验收 1、4、5 有宿主测试、手工变异与 RunManager 接入证据；验收 3、5 的可见部分已在原生 WebView 中观察（`.env` 阻止 → 删除后完整批次，核心库回读两批次、数据区无合成凭证，见上「补证」）；验收 2 的存储与回读由本票证明，项目脚本不能改写核心库／Blob 由[票 55](55-authorized-seatbelt-command.md)在产品路径 Seatbelt 下以 OS 级拒绝证明。
- 保留：`baseline.rs`、`write_lease.rs`、`store/batches.rs` 测试与实现同时写成的 TDD 偏差，以 mutator 补证但不追认；Run 进行中「持有写入归属」状态未截图；只读 shell 命令也建批次、界面不显示排队原因、保护范围不可调整等剩余风险原样保留。原生观察为 ad-hoc debug 构建，不代表 Tier A。
- 本次关闭不改父票 47，不代表 P1 阶段或 18 行验收通过；未推送、未写 GitHub。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：P1 剩余票 50–76 授权下认领实施；集成分支 `codex/p1-remaining`（基线 `d8b8edea`），本票分支 `codex/p1-53-change-batch-baseline`。未推送、未写 GitHub，父票 47 不改。
- 2026-11-03：合入集成分支 `codex/p1-remaining`（含票 54）。票 54 的工具链迁移已在集成分支，保持第 11 条原位原文；本票迁移移到其后，最终为 `MIGRATIONS` 第 12 条（升级后 `user_version` 为 12）。本票测试仍用 `MIGRATIONS.len()` 推导，不受影响；票 54 的升级用例 `upgrading_a_store_from_before_the_toolchain_keeps_its_records_and_registers_nothing` 原以 `MIGRATIONS.len() - 1` 表示「票 54 之前」，改为写死 `10`。协议冲突（`crates/protocol/src/app.rs`，两票都在文件末尾追加类型）按本票类型在前、票 54 类型在后合并，`pnpm protocol:gen` 无额外改动。合并 pre-commit 输出见 [checks/merge-1](../deliveries/53-change-batch-baseline/checks/merge-1/pre-commit.txt)。
- 2026-11-03（协调者）：已整合入集成分支（合并 `8bf5359d`，记录 `47d8c59f`，迁移第 12 条）。核对结论：AC2 中项目脚本的 OS 级拦截按交接由[票 55](55-authorized-seatbelt-command.md)第 2 项证明；批次卡片的原生 WebView 观察仍是本票必需证据，本票保持 open，待以隔离数据区预置 Workspace 的方式补做（无需系统面板时不列为人工缺口）。
- 2026-11-03：协调者整合与补证核对通过，本地 closed／completed，清除认领；见 Closeout record。

- 2026-11-06：在 `1d17fb81` 产品候选的 57 个相关通过用例中，`baseline.rs:179` 把单文件超限检查从 `>` 改为 `>=` 后仍全过，而票 09 规定仅超过 50 MB 才不纳入；该变异会把恰好 50,000,000 字节的文件误报为 TooLarge。原始报告在独立 sweep 的 `mutator-sweep-1/summary/resume-6/baseline-progress-1.json` 与对应检查输出。补测应从写前批次入口证明该边界，与事先冻结的原始结果比较；未变异产品没有被报告错误。 原交付与 Closeout 保留。补测通过且整合核对后再关闭。

- 2026-11-06：按完整 46 位点矩阵认领。两个可观察存活是恰好 50,000,000 字节及只改变 ctime 的读时版本一致性；其余原始结果与真正超时／编译无效分开保留。依据 [53 冻结结论](../deliveries/p1-coordinator/mutator-sweep-1/summary/resume-6/README.md)和 `53-site-matrix.json`，不重复已证实的全部位点。
- 2026-11-09：已知限制 C-1（review-72438546 Spec，P3；协调者裁定见 COORDINATOR-LOG 第 51 步）。开批后系统时钟回拨跨过开批时刻，用户在批次期间的一次保存登记的 `requested_at` 早于 `opened_at`，且这次保存半写后结果没有记下（`ended_at` 为 NULL），这条记录会被 `USER_WRITE_WINDOW` 的下界 `coalesce(ended_at, requested_at) >= opened_at`（`store/review.rs:101`）排除，文件被判为 Agent 改动，整批恢复可能覆盖用户写了一半的内容。修复前结果未知的记录不受时钟影响，这是本轮新下界带来的；已记下结果的记录本来就依赖墙钟。需三个罕见条件同时成立，改用单调序号需新增持久化字段，超出 P1，不改代码。交付记录中「本次没有改变时钟依赖」的说法已在[整合记录](../integrations/review-fix-b55db383-2026-11-09/README.md)与[交付](../deliveries/review-fix-b55db383-2026-11-09/README.md)末尾追加更正。复审原文：[SPEC.md](../deliveries/p1-coordinator/review-72438546-20261109/SPEC.md) §四。

## Sweep 补测记录（2026-11-06，本地待整合）

分支 `codex/p1-fix-53-sweep`，起点 `bccc84bb1bfa39dea75a6f7f0469e2c77d7e2443`，本地代码提交 `6f4664c6570866462161c32c2febbf7cec323cd8`。产品原有 `>` 与 `&&` 比较正确，本轮只补真实写前入口测试、每个 RunManager 实例独立的 `cfg(test)` after_read 接缝和大文件测试的有界等待预算；没有伪造产品 RED。交付索引：[sweep-fix-20261106/RESULT.md](../deliveries/53-change-batch-baseline/sweep-fix-20261106/RESULT.md)，完整行动与失败记录：[LOG.md](../deliveries/53-change-batch-baseline/sweep-fix-20261106/LOG.md)。

| 验收项                                          | 本轮结论与适用范围                                                                                                                                                     |
| ----------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1：写前建立批次、重叠写入串行、已有内容属于基线 | 既有 RunManager／write_lease 证据保留；新增恰好 50,000,000 字节的既有文件在批次中全量回读一致，命令得到执行且批次最终 Released。                                       |
| 2：受保护持久化、内容／版本回读、不用影子 Git   | 既有存储与票 55 的隔离依据保留；本轮从真实批次经 baseline::file_content 核对 50 MB 原字节，没有重跑原生或 OS 隔离验收。                                                |
| 3：完整保护或明确缺口并阻止批次                 | 新增证明：容量恰上限应完整；读取窗口中同一 inode 等长改写后恢复原 mtime，实际 ctime 改变，批次 Blocked 并登记 ChangedDuringCapture。                                   |
| 4：恢复依据准确、不以错误版本冒充原版本         | 新增证明：ctime 夹具先验证 dev／inode／size／mtime 相同、ctime 不同及磁盘内容已改变，再断言基线没有该文件版本、ToolCall NotStarted、没有 supervisor 或命令写入副作用。 |
| 5：失败路径与批次／保护状态可回读               | 两个新增用例均走真实 RunManager → Gateway／Pi SDK 1.4.0 → localhost 假上游 → 写前入口，并回读实际批次与命令结果；原 UI／持久化失败与原生证据、限制保留。               |

最终代码的两个用例为 `a_write_batch_accepts_a_file_of_exactly_fifty_million_bytes`、`a_write_batch_rejects_a_same_size_edit_with_its_mtime_restored`。未变异 [baseline PASS](../deliveries/53-change-batch-baseline/sweep-fix-20261106/checks/final/baseline/receipt.json)，两个坏操作符分别由专属批次断言有效杀死：[179 >→>=](../deliveries/53-change-batch-baseline/sweep-fix-20261106/checks/final/exact-limit-ge-report.json)、[293 &&→||](../deliveries/53-change-batch-baseline/sweep-fix-20261106/checks/final/ctime-or-report.json)。变异与基线的 argv／输入范围／环境一致，不把纯函数测试替代写前校验。[145 份输入 SHA 全部恢复](../deliveries/53-change-batch-baseline/sweep-fix-20261106/checks/final/input-restoration.json)，恢复后 [LLVM 插桩 2/2 PASS](../deliveries/53-change-batch-baseline/sweep-fix-20261106/checks/final/coverage-tests/receipt.json)。

本轮 mutator 为目标行扫描加两处顺序手工施加／canonical compare，不重复全部 46 点。冻结矩阵的旧 12 个仅工具 K 标签、store 错误列号诊断元数据等价、write_lease:73 编译无效、104 原 57 测 scope 超时及其独立队列单测的有限补证均原样保留；不宣称全部重新 KILLED，不重跑 900 秒已知挂起。最终单一当前 LLVM LCOV 下，改动入口 CRAP：open_batch 6.0、start 5.0，测试 helper finished 1.0／finished_with_poll_limit 4.0，新用例各 1.0；[crapper](../deliveries/53-change-batch-baseline/sweep-fix-20261106/checks/final/crapper-final-only.txt)、[dryer 无重复](../deliveries/53-change-batch-baseline/sweep-fix-20261106/checks/final/dryer.txt)。

首次命令误用 `--lib` 与两次覆盖构建命令选择错误均保留为无效运行，不追认为产品 RED。首次正常 hook 默认全并发为 703 passed／2 failed／16 ignored：50 MB 用例在 Capturing 时耗尽普通夹具约 15 秒等待；另一处是未改 prices 用例的合成临时数据区锁占用。已只给大文件用例延长到 3,600 次轮询（约 90 秒），其余用例保持 600 次，所有保护断言不变；价格用例未改，具体持锁者未确定。最终正常 [hook 完整 PASS](../deliveries/53-change-batch-baseline/sweep-fix-20261106/checks/final/pre-commit-code.txt)，显式 `RUST_TEST_THREADS=4`（Desktop 705 passed／0 failed／16 ignored），与首轮环境区别及受检树见 [code-commit.json](../deliveries/53-change-batch-baseline/sweep-fix-20261106/checks/final/code-commit.json)，原失败保留。

新增迁移 0 条，协议／共享接口无变化；并行整合可能接触 `run_manager.rs` 与其 `tests.rs`。未修改 Gateway／票 59、其他票、README／SYNC；没有原生应用、真实默认数据区、真实模型／凭证、签名或 TCC 操作。hook 后一度观察到 platform cwd 的短时 `sleep 60`，未确证具体来源、未发清理信号，随后自然退出；[最终 PPID1 盘点](../deliveries/53-change-batch-baseline/sweep-fix-20261106/checks/final/orphan-audit-final.json) 的本树 cwd／参数候选为 0。只完成本轮补测，票保持 open，原生／Tier A／阶段接受限制沿用原记录，交协调者整合核对后处理。

## Closeout record（2026-11-06，重开后再次本地关闭）

测试补强 `6f4664c6`、交付 `2cd6b804` 经合并 `a4fd975e` 整合到 `53ba3178`。产品判断原本正确；新增测试通过真实 RunManager 写前批次，证明恰好 50,000,000 字节可捕获、相同 inode／size／mtime 但 ctime 已变会阻止写入。[实施与验收映射](../deliveries/53-change-batch-baseline/sweep-fix-20261106/RESULT.md)。

- 两个原存活均由对应断言杀死，恢复后输入哈希保持。沿用冻结 46 位点的其它分层结论；旧 K 标签、编译无效和 104 原 scope 的超时均保留，没有合并成全数有效 KILLED。
- 首次全并发 hook 的大文件等待预算和临时价格库锁失败保留；只为大文件用例采用约 90 秒上限，其他用例保持约 15 秒。价格锁首失败未确定实际持锁者，不改价格产品代码。最终代码和合并检查显式 `RUST_TEST_THREADS=4`。
- 联合定向 51 项通过、3 项默认忽略；真实合并 hook 全部通过，desktop Rust 714 项通过、16 项默认忽略，平台和监督器也通过。迁移和协议没有变化。[整合证据](../deliveries/53-change-batch-baseline/checks/merge-sweep-20261106-1/RESULT.md)。

## 独立评审后续（2026-11-07，候选 7dfd0a07）

固定候选发现 Spec 1、Standards 1–2 的 Workspace 根及同名对象身份与 CleanOnly 父路径失效，本票据此重开。原验收、关闭记录及检查证据按历史保留。发现见[双轴原始评审与修复索引](../deliveries/p1-coordinator/review-7dfd-20261107/README.md)。

## 恢复边界修复整合（2026-11-07，保持 open）

写前基线、正常结算和人工解除遗留写入者的批次结果都打开登记的 Workspace 对象。根身份失效时保存捕获缺口，替换目录内容不进入 Blob。真实 RunManager／Gateway 的替换根回归和结算路径均有通过原件。

[整合记录与证据](../integrations/63-review-boundaries-2026-11-07/README.md)记录最终产品 `bf9a9d4f` 及快进来源 `7188f154`。实现已整合，待受影响独立复审；原关闭记录、失败原件和验收边界保留。

## 另存为目标与首次写前基线修复整合（2026-11-08）

首次采集在有效授权及目标交接内完成。真实监督器握手期间已完成的正常保存进入首批次写前基线。捕获观察到随后清理的临时空占位时，Pi 拒绝封存和写入。Workspace 捕获的票 09 外部竞争边界沿用。

产品 `453b7826271bbdd2a3210067ffb587c0bc2ee907` 与来源档案 `639afe5b` 已本地整合。沿用来源业务 RED、最终 4 项 GREEN 和普通产品 hook。当前保持 open，待受影响独立复审及适用的 51／63 最终原生长 IPC 核验。[整合报告](../integrations/51-53-61-save-as-target-2026-11-08/README.md)

2026-11-09：发布／捕获协调产品 `beab473c` 及归档 `13811a94` 已随 69 产品 `5bdf4c00` 快进进入 INT。非 `.scratch/` 字节和执行位与 `5bdf4c00` 一致，归档 59 项哈希复核匹配。该修复只证明半写内容不再进入扫描；扫描之后的用户新保存仍可能被归为 Agent 修改，这一残余 P1 待 53／62 实现者修复。本票保持 open。[整合记录](../integrations/69-53-admission-2026-11-09/README.md)

2026-11-09：53／62 批次来源与 Agent 写入范围修复（交付 `8cb9509b`）经合并提交 `c66b8f92` 进入 INT。合并后普通 hook 通过：Rust 1106／0／26 ignored，前端／Gateway／夹具 421／48／136。产品字节与执行位已核对。整批恢复把范围外改动作为保留项写入既有 `restore_item` 表的 JSON 结局列，不新增迁移。三条已知限制按协调者裁定不改：Terminal／shell 外部写入无法区分，毫秒窗口取保守判定，旧保存记录按请求路径。本票保持 open，待最终独立复审。[整合记录](../integrations/53-62-provenance-2026-11-09/README.md)

2026-11-09：已知限制补充（只追加，按 a9928e98 Spec 复审附带建议）：第一条「批次期间没有逐文件记录的外部写入无法与 Agent 区分」不只适用于 Terminal／shell，也适用于外部编辑器等其他程序在批次期间写入 Pi 的写入目标。这类写入落在 Agent 写入范围内，会被视为 Agent 改动并被整批恢复覆盖，属于票 09「未经协调的外部写竞争」的范围。[交付](../deliveries/review-fix-a9928e98-2026-11-09/README.md)

2026-11-09：a9928e98 最终复审缺陷修复整合。产品 `8b15659e` 与交付记录 `8b14d6d6` 从 INT `a9928e98` 快进进入 INT。非 `.scratch/` 字节与执行位与 `8b15659e` 一致，来源普通 hook PASS 按字节绑定复用：Rust 1117／0／26 ignored，前端／Gateway／夹具 421／48／136。本票相关项：写入范围（D1、D2、C-2、C-3）、C-1 半写失败保存、已知限制补充。协调者裁定接受 D2 偏离：真实路径含已知秘密时不登记目标，按整根处理，不把秘密写入核心库。本票保持 open。[整合记录](../integrations/review-fix-a9928e98-2026-11-09/README.md) · [交付](../deliveries/review-fix-a9928e98-2026-11-09/README.md)

2026-11-09：b55db383 受影响 Spec 复审修复整合。产品 `d530c3b2` 与交付记录 `72438546` 从 INT `b55db383` 快进进入 INT。非 `.scratch/` 字节与执行位与 `d530c3b2` 一致，来源普通 hook PASS 按字节绑定复用：Rust 1122／0／26 ignored，前端／Gateway／夹具 421／48／136。本票相关项：结果没能记下的文件树操作和保存只影响登记时刻落在窗口内的批次（P2），不再让之后每个批次整根暂缓。协调者裁定接受 `user_saves` 与文件树共用同一个 `USER_WRITE_WINDOW`。本票保持 open。[整合记录](../integrations/review-fix-b55db383-2026-11-09/README.md) · [交付](../deliveries/review-fix-b55db383-2026-11-09/README.md)

## Closeout record（2026-11-09，最终候选本地关闭）

最终候选是 INT `78ce373d`（tree `865f0958`），产品字节与 `d530c3b2`（tree `b4ba93e8`）一致；之后 INT 只快进了 `.scratch/` 原生证据 `f6f6c36b`。当前字节上的全量依据有两份：`d530c3b2` 提交时的来源普通 hook（[日志](../../checks/review-fix-b55db383/hook-1.log)，Rust 1122／0／26 ignored，前端 421、Gateway 48、夹具 136，绑定见[整合记录](../integrations/review-fix-b55db383-2026-11-09/README.md)），以及原生核验在 `78ce373d` 本身上用独立 target 重跑的普通 hook `pnpm check`（[绑定](../../checks/native-final-run-20261109/03-ordinary-hook/hook-binding.json)，exit 0，Rust 共 1122 项 ok，其中 Desktop 990 passed／22 ignored）。下文「当前 hook」指这两份。逐票判定依据[关票审计](../deliveries/p1-coordinator/TICKET-AUDIT.md)与[协调者日志](../deliveries/p1-coordinator/COORDINATOR-LOG.md)。

| 验收项                                                                                   | 适用证据                                                                                                                                                                                                                                                                                                                                                                                                                  |
| ---------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 首次 Agent 写入前建立批次与检查点；用户已有内容属于基线                                | beab473c 归档（59 项哈希复核）、[批次来源修复](../deliveries/repair53-62-provenance-2026-11-09/)、[a9928e98 修复](../deliveries/review-fix-a9928e98-2026-11-09/README.md)、[b55db383 修复](../deliveries/review-fix-b55db383-2026-11-09/README.md)；当前 hook                                                                                                                                                             |
| 2 内容与元数据存于受保护核心库／Blob，可回读，不用影子 Git                               | 存储与回读用例；项目脚本不能改写由票 55 在 Seatbelt 下以 OS 级拒绝证明；当前 hook                                                                                                                                                                                                                                                                                                                                         |
| 3 保护范围、再生物排除及不可恢复后果可见；基线不完整时阻止新批次                         | 用例（含 `runView.test.ts` 的 `an incomplete baseline is shown as blocked …`）；11-03 原生观察过 `.env` 阻止（debug 构建，身份过时）。本轮没有对阻止状态做原生走查，验收项不要求原生                                                                                                                                                                                                                                      |
| 4 恢复依据准确；不能同时满足安全与完整保护时明确失败                                     | 用例；当前 hook                                                                                                                                                                                                                                                                                                                                                                                                           |
| 5 验证既有内容保留、串行、持久化失败与不完整基线；用户可查看批次身份、基线版本和保护状态 | 自动：`runView.test.ts` 的 `a change batch shows its identity, baseline version and what is protected` 等；当前 hook。**原生（最终候选）**：normal-1 审阅面板显示 Change Batch #1、Run、基线与批次结果 id（含捕获时间）及逐文件版本（`run-1/ax/n1-03-opened.json`）。关闭期间的批次卡片原生未验证（合成 seed 无法在退出时保留进行中的批次），由退出路径自动用例（`run_manager/tests/recovery/quit/`）作证据，没有原生走查 |

- 11-03 协调者认定的「批次卡片原生 WebView 观察」由本日 normal-1 在最终候选上重新取得；票内继续条件「适用的 51／63 最终原生长 IPC 核验」已满足（见 51 本日关闭记录）。
- 已知限制 C-1（时钟回拨）已写入本票 Comments；交付记录「本次没有改变时钟依赖」已追加更正；review-72438546 原文已归档。
- 复审：[review-72438546](../deliveries/p1-coordinator/review-72438546-20261109/) 结论无回归，只余 C-1，已裁定为已知限制。
- 前置：48、49 已关闭。

本次关闭是 50–75 授权内的技术交付，不代表 Tier A 或 P1 整体通过（47 的 18 行中第 1、3、6、7、10、17 行未满足）。原关闭、重开、首次失败、INVALID 与存活记录均保留。未推送、未合主线、未写 GitHub。

## 候选 048ea270 两轴复审处置（2026-11-10，保持 closed）

- Standards 复审指出 `restore/tests/provenance.rs` 的用例名未用术语表词「Agent Write Reach／Outside Agent Reach」，记为已接受偏差，跟进票 [83](83-glossary-test-naming.md)。Spec 复审确认整批 Restore 只写 Agent 范围内改动、范围外保留、混合来源按冲突暂缓；批次期间未记录的外部写入仍判为 Agent 改动，为本票已接受限制。[处置记录](../deliveries/p1-coordinator/review-048ea270-20261110/README.md)
