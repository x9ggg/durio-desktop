# 53：建立写入前基线与 Change Batch

ID: 53
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-03 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-53-change-batch-baseline，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 48, 49
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Implementation commits: b5510963（宿主）, 196e7229（界面）, 6157146b（dryer 重复消除，最终代码）；记录另行提交
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-03（实施完成、本地提交；待协调者整合核对）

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

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：P1 剩余票 50–76 授权下认领实施；集成分支 `codex/p1-remaining`（基线 `d8b8edea`），本票分支 `codex/p1-53-change-batch-baseline`。未推送、未写 GitHub，父票 47 不改。
- 2026-11-03：合入集成分支 `codex/p1-remaining`（含票 54）。票 54 的工具链迁移已在集成分支，保持第 11 条原位原文；本票迁移移到其后，最终为 `MIGRATIONS` 第 12 条（升级后 `user_version` 为 12）。本票测试仍用 `MIGRATIONS.len()` 推导，不受影响；票 54 的升级用例 `upgrading_a_store_from_before_the_toolchain_keeps_its_records_and_registers_nothing` 原以 `MIGRATIONS.len() - 1` 表示「票 54 之前」，改为写死 `10`。协议冲突（`crates/protocol/src/app.rs`，两票都在文件末尾追加类型）按本票类型在前、票 54 类型在后合并，`pnpm protocol:gen` 无额外改动。合并 pre-commit 输出见 [checks/merge-1](../deliveries/53-change-batch-baseline/checks/merge-1/pre-commit.txt)。
- 2026-11-03（协调者）：已整合入集成分支（合并 `8bf5359d`，记录 `47d8c59f`，迁移第 12 条）。核对结论：AC2 中项目脚本的 OS 级拦截按交接由[票 55](55-authorized-seatbelt-command.md)第 2 项证明；批次卡片的原生 WebView 观察仍是本票必需证据，本票保持 open，待以隔离数据区预置 Workspace 的方式补做（无需系统面板时不列为人工缺口）。
