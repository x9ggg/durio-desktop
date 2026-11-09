# 63：按检查点拒绝与恢复改动

ID: 63
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-09 前置 62 关闭后复核证据仍适用于合并候选 60014fae，本地关闭）
Assignee: Codex（fresh repair51_final_editor_handoff，gpt-6.1-sol max）
Blocked by: 59, 62
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（追加 2026-11-09 最终记账：保持 open 的缺口与继续条件；追加 76 最终重跑核对；未同步远端；追加 2026-11-09 Closeout record：62 关闭后复核并本地关闭）
Updated: 2026-11-09（前置 62 关闭，证据复核仍适用于 60014fae，本地关闭）
Implementation commits: fa5887a9（宿主＋界面）、9b826429（原实施补测）、48e10572（独立版本／恢复记录补测与测试接缝）；记录见各轮交付；2026-11-07 恢复边界修复产品 `bf9a9d4f`

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 先核对写入者、版本和恢复材料；冲突默认整批暂缓，部分恢复逐项报告实际结果。

**Blocked by:** [59：撤销授权与停止进程树](59-revoke-and-stop-tree.md)、[62：按实际版本审阅与接受改动](62-version-bound-review.md)。

## Acceptance criteria

- [ ] 逐文件拒绝或整批恢复前，先核实写入者已收束，并预检当前对象、版本、权限和完整恢复材料；停止未决时不开始恢复。
- [ ] 同一批任一文件有后续改动或冲突时默认整批暂缓，用户可明确选择合并或只恢复无冲突项，不静默覆盖自己的修改。
- [ ] 恢复保留恢复前依据，逐项报告成功、未动、冲突和未知；不做全目录盲回滚，不误删后来同名对象，不清除历史。
- [ ] 恢复生成的新版本使相关接受、Verification 和 Provider 上下文重新判断，不继承旧已通过状态。
- [ ] 验证非 Git 基线准确恢复、删除／重命名、后续同名文件、材料缺失及部分失败；部分恢复不冒充整批成功。

## Scope and verification

使用已有受保护检查点，不引入 Git 工作流或完整备份管理。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 9](09-file-git-recovery.md)、[票 20](20-workbench-prototype.md)、[票 22](22-project-workbench.md)、[票 10](10-execution-lifecycle.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Delivery record（2026-11-04，本地提交、未推送；待协调者整合核对）

实施者：Claude Code implementer 子 agent（`ub-mode`），worktree `/Users/nineofour/.codex/worktrees/durio-p1-t63/Durio-desktop`，分支 `codex/p1-63-checkpoint-restore`，基线 `c93ac4d3`。只用隔离 HOME、合成项目目录、临时数据区；未调用真实模型，未读写 Keychain／凭证，未调整 TCC、证书或签名；未推送、未写 GitHub。父票 47 未改。交付材料：[deliveries/63-checkpoint-restore](../deliveries/63-checkpoint-restore/README.md)。

**Implementation commits:** `fa5887a9`（宿主恢复、记录、审阅联动、Provider 说明、界面；hook `pnpm check` 第二次 PASS）、`9b826429`（补杀第一次 mutator 存活变异的用例，最终代码；hook 第二次 PASS，第一次因本票票据未格式化被 `docs:check` 拒绝）。

**迁移：** `MIGRATIONS` 末尾追加 1 条（`-- 票 63：`）：`checkpoint_restore`（一次恢复：批次、范围、冲突选择、依据检查点、请求／结束时间）、`restore_item`（各项目标版本、恢复前对象与结局，两段式）。票 53、58、60 三个升级用例都撤掉这两张表（票 58／60 的夹具也降级整库，否则重做迁移时表已存在）。测试不写死迁移序号。

**协议：** 新增 `RestoreChanges`、`ConflictChoice`、`RestoreConflict`、`RestoreItemOutcome`、`RestoreItem`、`RestoreState`、`RestoreRecord`、`RestoreOutcome`、`RestoreRefusal`；修改既有类型：`ChangeSource` 加 `Restored`，`BatchReview` 加 `restores: Vec<RestoreRecord>`。Tauri 命令 `restore_changes`。共享接口：`RunManager::writes()`（与恢复共用 `WriteCoordinator`）、`review::{Change, batch_changes, disk}` 改为 crate 可见；`run_manager.rs` 只在 `accept_new` 加两行并去掉 `UiEvent::BufferGate` 的 `expect(dead_code)`；`buffers.rs`／`store/buffers.rs` 去掉同类 `expect`。

### 验收项

| 验收项                                                                                            | 结论                                                       | 证据                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| ------------------------------------------------------------------------------------------------- | ---------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 恢复前核实写入者已收束，预检对象、版本、权限和完整恢复材料；停止未决时不开始                    | 已证明                                                     | `restore::tests::a_restore_does_not_start_while_any_writer_still_holds_the_workspace`（无结果 `NotSettled`、另一写入者持有归属 `WriterActive`、收束未确认 `StopPending`，均不写不记）、`missing_restore_material_is_a_conflict_not_a_guess`、`an_unconfirmed_result_cannot_be_restored`、`a_failure_part_way_reports_each_item_as_it_really_ended`（写入前再核对、不可写目录）；RED `checks/host-red` → GREEN `checks/host-green`；原生 `63-03`（门控等用户选择期间磁盘未变） |
| 2 同批任一文件有后续改动或冲突默认整批暂缓；用户可明确选择合并或只恢复无冲突项，不静默覆盖        | 已证明                                                     | `one_later_change_holds_the_whole_batch_until_the_user_restores_only_the_clean_items`、`an_unsaved_buffer_on_a_target_is_asked_about_before_anything_is_written`（「保存并继续」的内容成为冲突、不被覆盖）；界面 `restoreView` 8 项；原生 `63-01`（暂缓、无写入）、`63-04`（只恢复无冲突项）、`63-05`（合并＝打开 Diff 手动处理，durio 不写冲突项）                                                                                                                           |
| 3 保留恢复前依据，逐项报告成功、未动、冲突和未知；不全目录盲回滚，不误删后来同名对象，不清除历史  | 已证明                                                     | `rejecting_a_whole_batch_restores_its_baseline_exactly_and_leaves_everything_else`（批次外文件、排除目录不动；接受与批次记录保留）、`a_later_object_at_the_same_name_is_neither_overwritten_nor_deleted`、`a_rename_restore_that_fails_half_way_is_reported_as_unknown`、`an_interrupted_restore_reads_back_as_interrupted_with_unknown_items`；原生 `native/core-db-readback.txt`                                                                                            |
| 4 恢复生成的新版本使相关接受、Verification 和 Provider 上下文重新判断，不继承旧已通过             | 部分（接受、Provider 已证明；Verification 尚无实现可继承） | `a_restore_makes_earlier_acceptances_history_even_for_the_same_content`（恢复后再存回被接受过的内容仍待审阅）、`run_manager::tests::turns::the_turn_after_a_restore_tells_the_provider_the_restored_paths_are_out_of_date`（真实 Gateway＋Pi 对假上游：第 2 Turn 请求体先列出恢复路径）、`restore::tests::the_next_turn_after_a_restore_tells_the_provider_what_was_restored`；Verification 由票 67／68 按恢复记录的版本判断                                                  |
| 5 验证非 Git 基线准确恢复、删除／重命名、后续同名文件、材料缺失及部分失败；部分恢复不冒充整批成功 | 已证明                                                     | 上列宿主用例（内容、权限位、纳秒修改时间、链接目标、删除目录、新建目录、重命名）；`Partial`／`NothingRestored` 与界面「部分恢复（x / n），不是整批恢复」；原生 `63-04`、回读中修改时间与基线 `modified_ns` 一致                                                                                                                                                                                                                                                               |

**票 51／62／59 交接落实：** 写入前 `Buffers::before_overwrite(workspace, None, targets)`，并在原生 WebView 中观察到门控对话框与 `buffer_decision`（`63-03`，选择 `discard` 后写入）；批次经 `CoreStore::review_batch`／`checkpoint_objects` 读取，`current ≠ result` 作为整批暂缓依据，写入走 `WriteCoordinator`，不删改 `change_acceptance`，恢复来源在 `review::sources` 标「已恢复」；`tool_call.collection` Pending 时不开始恢复。

### 检查与质量工具

- hook `pnpm check`：`fa5887a9` 第一次失败（`checks/pre-commit-product-attempt1.txt`：mutator 并行负载下既有用例 `run_manager::tests::when_the_gateway_dies_mid_command_the_command_and_supervisor_are_collected`，命令结局读作 Unknown；单独连跑 3 次通过 `checks/rerun-gateway-dies-mid-command.txt`），第二次 PASS（`-attempt2.txt`）。输入为暂存树＝工作区产品文件。
- crapper：Rust 第三轮本票与改动函数全部 < 10（最高 `placement` 9.5、`accept_new` 9.0、`sources` 9.0；`crapper-rust-3.txt`），首轮 7 个 ≥ 10 已拆分；TS 组件纳入（全部前端测试 c8），`RestoreNoticeView` 12 去分支后本票最高 `conflictText` 8（`crapper-ts-2.txt`）。覆盖运行跳过三个已知负载偶发用例（含简报所列 `a_resume_whose_checks_fail…`、`when_the_host_cannot_record_run_status…`）。
- dryer（0.8）：本票一处重复已消除；剩余两处为既有代码。
- mutator：TS `restoreView.ts` 15/15 KILLED（`mutator-ts-1.txt`）。Rust `restore.rs`＋`store/restore.rs`＋`review.rs`（隔离副本，测试 `restore:: review::`）第一次 81/89（`mutator-rust-1.txt`）：本票 3 个可杀存活（重命名新路径读回为不存在、恢复记录 `batch_id` 列、写回按实际写入路径排序）由 `9b826429` 补用例；第二次 87/89（`mutator-rust-2.txt`）。剩余：`review.rs:474` `>=`→`>`（恢复与结果捕获同一毫秒的边界，没有时钟接缝时等价）；`review.rs:184` `||`→`&&` 属票 62 既有 `checked`，本票未改。`latest_writer` 的两处 `>=` 第二次被杀，依赖毫秒时序，属概率性杀死。

### 偏差、首次失败与缺口

- **TDD：** 宿主与界面先写测试、对骨架（`Restore::restore` 拒绝、`provider_notice` None、`restoreView` 空值）取得 RED，再实现。偏差：存储层（`store/restore.rs`，含整体状态判断 `state_of`）与协议、迁移一起先写，没有单独 RED，其读回用例在 RED 中即通过；`a_rename_restore_that_fails_half_way_is_reported_as_unknown` 是实现后为覆盖「未知」分支补的用例（未取 RED）。RED 运行中 `a_restore_does_not_start…` 的断言顺序有误（停止未决设置后仍断言 `NotInBatch`），GREEN 前改正测试顺序；RED 失败点是第一条 `NotSettled` 断言，有效。
- **首次失败：** 首次全量测试中票 58、60 的升级夹具失败（`checks/rust-full-1-upgrade-fixtures-fail.txt`），已补撤表；hook 首次失败见上。
- **剩余风险与缺口：** 见交付 README「未覆盖与缺口」（Verification 尚无实现、写入竞争窗口、门控期间持有写入归属、权限位不计入版本、合并为手工、原生走查批次由宿主批次 API 合成且只在 ad-hoc debug 构建）。无待授权事项。

## Closeout record（2026-11-04，本地关闭）

- 整合：合并 `b604df72`（无文本冲突，迁移最终第 23 条），集成分支快进至 `f63fdf2f`；合并提交 pre-commit `pnpm check` PASS（`checks/merge-1/pre-commit.txt`），`cargo test -p durio-desktop` 505 通过／14 忽略。前置 59、62 已关闭。
- 协调者核对：验收 1、2、3、5 有宿主、存储、界面测试与原生观察（`63-01`..`63-05`、`native/core-db-readback.txt`）。第 4 项：恢复前的接受即使内容相同也不再生效、Provider 上下文由下一 Turn 重新判断（真实 Gateway＋Pi 对假上游）已证明；Verification 尚无实现，可继承状态不存在——「恢复生成的新版本也重新判断」由 [票 68](68-verification-and-bounded-repair.md) 验收项承接（已登记交接），不属本票缺口。原生走查的批次由 ignored 种子用例按宿主顺序合成，shell→批次路径由已关闭票 62 证明，协调者接受。
- 交接落实：票 51 `Buffers::before_overwrite` 门控在原生 WebView 观察到（`63-03`，buffer_decision 记为 discard），即票 51 第 3 项在真实写入者上的落地证据之一；票 62 的批次读取与 `current≠result` 暂缓依据、`WriteCoordinator` 写入、恢复来源标示；票 59 的 collection Pending 检查。
- 保留：存储层与骨架同写无单独 RED、Unknown 用例实现后补等 TDD 偏差；两次 hook 首次失败（负载下 `when_the_gateway_dies_mid_command…` 偶发、票据未格式化），原始输出在 `checks/`——前者交协调者偶发诊断；mutator 剩余 `review.rs:474` 判等价、`review.rs:184` 属票 62 既有代码。限制：逐项核对缩小但不消除写入竞争窗口、非跨文件事务；门控回答前 restore 持有写入归属；只改权限位不算冲突；「合并」为用户手动编辑。原生观察为 ad-hoc debug 构建，不代表 Tier A。
- 本次关闭不改父票 47，不代表 P1 阶段或 18 行验收通过；未推送、未写 GitHub。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：票 51 交接（协调者登记）：恢复写入前须调用 `Buffers::before_overwrite(workspace, run, targets)`（`None` 无未保存缓冲；`Save`／`Discard` 用户已决定；`WriteFirst` 缓冲保留、写后由监听标出；错误时不写），并在原生 WebView 中观察该门控对话框——这是票 51 第 3 项在真实写入者上的落地证据。
- 2026-11-03：票 62 交接（协调者登记）：批次结果是与基线同构的检查点，经 `CoreStore::review_batch`、`checkpoint_objects` 读取；`Review::batches` 给出每项改动的 baseline／result／current，`current ≠ result` 即有后续改动，可作整批暂缓依据；恢复写入走 `WriteCoordinator`，不删改 `change_acceptance` 记录，并记录恢复来源供 `review::sources` 标示（否则显示为「归属不确定」）。
- 2026-11-04：票 59 交接（协调者登记）：恢复前须看 `RunSummary.unsettled_processes` 或 ToolCall 的 `collection` 是否为 Pending——收束未确认的命令仍持有写入归属（`hold_until_settled`），不得在其上恢复。
- 2026-11-04：前置已关闭，认领实施；本票分支 `codex/p1-63-checkpoint-restore`。未推送、未写 GitHub。
- 2026-11-04：实施完成（`fa5887a9`、`9b826429`），Delivery record 与交付目录已记录；State 保持 open，待协调者整合核对。未推送、未写 GitHub。
- 2026-11-04：整合（merger 登记）：合并提交 `b604df72`（`codex/p1-remaining` 52ed75eb 并入本票，无文本冲突）；最终迁移序号为第 23 条（`-- 票 63：` checkpoint_restore、restore_item），集成分支原有 22 条原位不动。验证：`cargo test -p durio-desktop` 505 通过／14 忽略、`pnpm -r typecheck`、`pnpm protocol:check`、desktop 前端 254/254，hook `pnpm check` 通过，见 `deliveries/63-checkpoint-restore/checks/merge-1/pre-commit.txt`。
- 2026-11-04：协调者整合核对通过，本地 closed／completed，清除认领；见 Closeout record。

- 2026-11-06：针对产品 `1d17fb81` 的 `mutator-review-retry1` 合成批次，基线与 `review.rs:474` 的 `ended_at >= captured_at → >` 变异均 39 项通过。此处使用整数毫秒，恢复记录与捕获时间相同且磁盘版本也相同时，严格大于会跳过最近写入者，影响恢复来源的显示；当前证据未显示文件内容恢复错误。详见独立 sweep 的 `summary/resume-2/review-progress-4.json` 与其原始输出。前置 62 已重开；等同批数据收齐后按入口补证。 原交付与 Closeout 保留。补测通过且整合核对后再关闭。

- 2026-11-06：62 已再次关闭；59 的已知产品修复已整合但剩余归属位点仍复核，59 继续 open。按原始授权先准备与该复核独立的版本／恢复记录边界，不冒充整票就绪或关闭。使用已冻结 review.rs 的 5 个同毫秒边界，并补本票 restore/store 的修正口径结果；实际停止/未决集成结论在前置完成后核对。

## Independent boundary preparation（2026-11-06，保持 open）

本地代码提交：`48e1057205b9b83117a9d289d071e380ea7064c8`，分支 `codex/p1-fix-63-sweep`，起点 `81d567df9ff66d88989f32e5e519c63c28eb76df`。交付：[sweep-2026-11-06](../deliveries/63-checkpoint-restore/sweep-2026-11-06/README.md)。没有改生产构建的恢复行为；只加 `cfg(test)` after_write 接缝与七个真实入口行为场景，保留 actual put/remove，所有旧变异行原字节不变。

- 验收 1 的独立预检部分：预检前父目录已只读时整批 Held，可写的其它项不先恢复。实际进程收束前置与新门控仍待最终整合核对，不由临时库 pending 字段代替。
- 验收 2、3、5：既有冲突／非 Git／删除重命名／缺失材料／部分失败场景在 38 项 Review/Restore scope 中通过；新增重命名写后读回交错，分别改变任一侧，观察真实磁盘、Unknown、持久恢复状态与归属不确定，未冒充整批恢复。
- 验收 4 的版本部分：五个同毫秒边界均有独立有效比较，旧接受失效与保存／恢复来源经实际 Review/Restore/Editor 入口证明。未扩大为原生／真实模型或所有 Verification 接受。
- 71 个归属位点完成盘点：67 个有实际失败证据（适用复用与 canonical），4 个编译无效；原五个同毫秒存活和初批两个新存活全部保留，追加补测后无未解释存活。具体逐点出处见 `checks/final-site-summary.json`。
- 38 项最终基线、恢复检查通过；正常代码提交 hook `pnpm check` PASS（RUST_TEST_THREADS=4，原始 `checks/precommit-product.txt`）。产品恢复模块 CRAP 全部 < 10，write 8.4／最高 placement 9.2，dryer 无重复；新增／改动测试辅助函数 CC ≤ 2。
- 首次无效运行保留：两次测试枚举参数错误、新测试字段 E0609、LLVM 导出父目录缺失（38 测试已过，只复用现有 profile 重新导出）。均未伪称 RED 或变异杀死；原 TDD 偏差和原关闭记录保留。
- 无新迁移、无协议／共享产品接口变化。共享文件为 restore.rs 的测试接缝及 restore/tests.rs；72 的 result guard／持久恢复不在本树修改，最终 merger 处理 selected/review 边界相容性。
- 本轮为独立边界准备交付；State 继续 open，认领保留。59 收束前置、72 新守卫相容性与整票接受在最终整合时核对。未推送、未写 GitHub、未合主线，未调用真实模型，未读写真实 Keychain，未操作签名／TCC 或原生 app。

- 收尾审计：原98份证据未变；首轮见本树平台测试目录sleep孤儿，任何信号前复核已自然退出，第二轮本树PPID1 cwd为0。原盘点与复核保留，未发清理信号，不据此推断新的进程收束结论。

## Independent integration（2026-11-06，保持 open）

fresh merger 在本票树 `07414f612696400e2de56d7e529c9144fa6d4a7f` 吸收集成 `d49a88b35402f8fe55654873a58efb5885a90157`，合并提交 `57bd8c4fdab25e1225eaf5bb96e0d4a768a20905`，没有文本冲突。README／SYNC 保留集成版本；72 的 `batch_has_unsettled_writers` 读取守卫、Restore 无可选结果时安全返回 NotSettled、Gateway 非回收观察与实际 collect 均保留。迁移原文原位不变，仍为 75=v33、72=v34，无新迁移或协议变更。

当前候选的 46 项真实入口定向检查通过：38 项 Review／Restore 包含五个同毫秒边界、只读父目录整批预检，以及实际 put/remove 之后分别外改重命名两侧的 Unknown 与持久记录；另 8 项 Host 检查覆盖 Pending 跨重启仍拒绝 Review 接受、Restore 原因顺序、无内存 lease 的安全 NotSettled，以及实际 Collected 后重新允许展示、接受和恢复。149 个输入前后相同。正常合并提交 hook 完整 `pnpm check` PASS，desktop Rust 759 PASS／18 ignored，其余 Workspace 零失败；提交 tree 与检查前暂存树一致，检查期间产品源码未变。当前候选结果不以旧 723／752 项通过代替。

71 个旧变异行在当前候选逐字节保留，版本／恢复测试与存储实现未变；复用原 67 个实际失败覆盖和 4 个 compile INVALID 的分类。七个边界 canonical 及额外比较共 9 份唯一报告的 receipt／原始产物 hash 与实际失败用例匹配；原 98 份证据、全部 344 份既有 63 交付和 742 份 72 交付均未改。没有重跑全部历史变异，也不把复用结论称作当前候选新杀死。完整绑定与原始输出见 [merge-boundaries-20261106-1](../deliveries/63-checkpoint-restore/checks/merge-boundaries-20261106-1/RESULT.md)。

本次只完成独立边界与 72 守卫相容性的本地整合准备；59 仍 open，不能据此宣称其进程收束前置已完成或关闭 63。72 的解除入口 A/B 仍待用户，73 不启动。未推送、未合主线或写 GitHub，未操作 GUI、真实默认应用数据、真实模型／Keychain、签名或 TCC；没有进程组／KILL 清理，没有删除 worktree 或 target。

## Closeout record（2026-11-06，复核后本地关闭）

59 在本次协调收口中关闭，62 已关闭。恢复预检、同毫秒版本来源、实际 put/remove 后外改与部分失败，以及 72 未决写入者门控均已在集成代码核对。复用独立整合 ed7f19e0 的46项真实入口检查、正常完整 hook 759／0／18 ignored，以及67个实际失败覆盖／4个 compile INVALID 的精确归属，产品相关输入继续适用。见 [独立整合](../deliveries/63-checkpoint-restore/checks/merge-boundaries-20261106-1/RESULT.md)。本票五项验收成立，原 TDD 偏差、首失败与恢复范围限制保留。72-A 新确认入口由72负责后续交叉验证。

本次按既有授权设为 closed／completed 并清除认领。历史关闭、重开、首失败及无效运行保持原文。GitHub 待同步，阶段47／76仍由用户接受与关闭。

## 独立评审后续（2026-11-07，候选 7dfd0a07）

固定候选发现 Spec 1、Standards 1–2 的 Workspace 根及同名对象身份与 CleanOnly 父路径失效，本票据此重开。原验收、关闭记录及检查证据按历史保留。发现见[双轴原始评审与修复索引](../deliveries/p1-coordinator/review-7dfd-20261107/README.md)。

## 恢复边界修复交付（2026-11-07，保持 open）

Spec 1 和 Standards 1–2 的修复已在独立分支 `codex/p1-review-fix63` 本地提交。最终产品 `bf9a9d4fa3c63142a3b52c4f64c4aa0216d06a99`，tree `aa8d732cdc9355b6273f81a0ed7cc961b9a14034`。捕获、审阅和恢复绑定登记的 Workspace 根，检查点记录对象身份，CleanOnly 子项只在依赖的父项实际成功后写入。旧检查点仍可读，只查找权限的可达路径也继续工作。

最终普通 hook 通过，Desktop／Gateway／脚本为 402／48／130，Rust 997 通过、25 ignored。11 项边界 GREEN、117 项插桩控制、独立定点变异与首轮失败原件均保留。此交付已由 fresh merger 整合，待受影响独立复审。[结果与原始证据](../deliveries/63-checkpoint-restore/review-repair-20261107/RESULT.md)

## 恢复边界修复整合（2026-11-07，保持 open）

第 37 条迁移追加可空对象身份，历史 NULL 保留。自动恢复核对对象身份和内容版本，CleanOnly 子项须绑定父项实际恢复出的目录。保留只查找权限兼容，以及票 09 所述同父目录最后一次叶对象核验到写入之间的外部竞争。

[整合记录与证据](../integrations/63-review-boundaries-2026-11-07/README.md)记录最终产品 `bf9a9d4f` 及快进来源 `7188f154`。实现已整合，待受影响独立复审；原关闭记录、失败原件和验收边界保留。

## 编辑器写入交接复审修复（2026-11-07）

Restore 每次选择后重新预检，并在实际批量写入结束前持有整组可写目标的编辑器交接。等待 A 期间的新 B 修改触发自己的选择。另经真实 before_write 证实在首个副作用前目标仍受保护。原冲突策略、按项结局和已登记根边界继续适用。

本地产品 `8301138226cbfc1a89b77c69ccbabf085e866073`。两个宿主 RED 已复现，最终宿主定向 20/20，正常完整 hook 通过。真实浏览器验证限 Monaco，原生 App 和真人 IME 未复测。修复已整合，保持 open，待独立复审。[整合与原始证据](../integrations/51-editor-handoff-2026-11-07/README.md)

真实 Tauri/WebView 长 IPC 待最终适用 74 候选原生核验。旧 q2 对应此前的交接。核验方案见[最小原生复核](../deliveries/51-63-editor-handoff-2026-11-07/NATIVE-PLAN.md)。

## 本轮 OutsideAgentReach 改动说明与最终候选核对（2026-11-09，保持 open）

本轮 restore 相关改动（只追加说明，未改验收）：

- 53／62 交付 `8cb9509b`（产品 `7ae6f01b`，收尾 `af344cad`）经合并提交 `c66b8f92` 进入 INT。审阅来源新增 `ChangeSource::OutsideAgentReach`（不在 Agent 写入范围）；整批恢复遇到源与目标来源不一致时给出 `RestoreConflict::MixedSource`。
- 整批 Restore 原先跳过 Agent 写入范围外的改动却报「已恢复」，违反「不得无声隐藏已观察到的变化」（COORDINATOR-LOG 第 18 步）。现改为非冲突结局 `RestoreItemOutcome::OutsideAgentReach`，作为保留项逐项列在结果中，不写回磁盘。
- 保留项作为普通 `restore_item` 行写入，结局放在既有 `outcome` JSON 列的新 tag，不新增表、列或迁移（协调者裁定，第 27 步）；P1 尚未交付，没有旧版本读者。
- 之后 `8b15659e`、`d530c3b2` 改了写入范围与 `USER_WRITE_WINDOW` 判定，restore 侧行为由 review-a9928e98（回归表 63:25–29 通过）、review-8b14d6d6、review-72438546 覆盖，无 63 回归。[整合记录](../integrations/53-62-provenance-2026-11-09/README.md) · [交付](../deliveries/repair53-62-provenance-2026-11-09/)

最终候选核对：最终候选是 INT `78ce373d`（tree `865f0958`），产品字节与 `d530c3b2`（tree `b4ba93e8`）一致；之后 INT 只快进了 `.scratch/` 原生证据 `f6f6c36b`。当前字节上的全量依据有两份：`d530c3b2` 提交时的来源普通 hook（[日志](../../checks/review-fix-b55db383/hook-1.log)，Rust 1122／0／26 ignored，前端 421、Gateway 48、夹具 136，绑定见[整合记录](../integrations/review-fix-b55db383-2026-11-09/README.md)），以及原生核验在 `78ce373d` 本身上用独立 target 重跑的普通 hook `pnpm check`（[绑定](../../checks/native-final-run-20261109/03-ordinary-hook/hook-binding.json)，exit 0，Rust 共 1122 项 ok，其中 Desktop 990 passed／22 ignored）。下文「当前 hook」指这两份。逐票判定依据[关票审计](../deliveries/p1-coordinator/TICKET-AUDIT.md)与[协调者日志](../deliveries/p1-coordinator/COORDINATOR-LOG.md)。

| 验收项                                                            | 适用证据                                                                                                                                                                                             |
| ----------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 恢复前核实写入者收束并预检对象、版本、权限与材料                | [恢复边界修复](../integrations/63-review-boundaries-2026-11-07/README.md)、[编辑器交接](../integrations/51-editor-handoff-2026-11-07/README.md)；当前 hook；原生 normal-1 Restore 门控出现时磁盘未变 |
| 2 后续改动或冲突默认整批暂缓；用户可选合并或只恢复无冲突项        | 用例（含 MixedSource、OutsideAgentReach 保留项）；当前 hook                                                                                                                                          |
| 3 逐项报告成功、未动、冲突与未知；不盲回滚                        | 同上；原生 normal-1 `restore_item` outcome=restored，提示「已恢复全部 1 项为写入前基线的版本」                                                                                                       |
| 4 恢复新版本使接受、Verification、Provider 上下文重新判断         | 用例；Verification 部分由 68 承接（既有交接）；原生 normal-1 恢复后卡片回到待审阅                                                                                                                    |
| 5 非 Git 基线准确恢复、删除／重命名、同名对象、材料缺失与部分失败 | 用例；当前 hook；原生 normal-1 磁盘回到 `line 1\nline 2\nline 3\n`（isSeedBaseline=true）                                                                                                            |

- 原生：[原生观察记录](../deliveries/p1-native-final-run-2026-11-09/OBSERVED.md) normal-1 第 3–5 步（Restore 门控 → 让 durio 先写、缓冲保留 → 基线回读 → 再编辑）全部 PASS，票内原生长 IPC 条件已满足。
- 判定：验收项各有适用证据，但前置 **62 仍 open**（缺两种来源标签的原生证据），按「所有前置关闭后才关闭」的既有门槛**保持 open**。
- 继续条件：62 关闭后复核本节证据是否仍适用于当时候选，适用即关闭，不需另做原生。

## 76 最终重跑核对（2026-11-09，保持 open）

最终签名 A（INT `9c8d8c95`）上的 76 完整重跑（[76 最终重跑](../deliveries/76-final-2026-11-09/README.md)）在真实 Pi 产生的批次上补充了本票原生证据：S10 拒绝 `.gitignore`（恢复操作即删除，结果与磁盘一致）；S11 整批拒绝因冲突默认暂缓并逐项报告，选「只恢复无冲突项」恢复 24 项，有前后清单，恢复后 VerifyReport 不沿用旧结果（`shots/s10-03-reject-gitignore.png`、`shots/s11-01..03`）。对应验收 2、3、4。

- 缺口不变：前置 **62 仍 open**（两种来源标签没有原生证据），按「所有前置关闭后才关闭」**保持 open**。
- 继续条件：62 关闭后复核本节与上节证据是否仍适用于当时候选，适用即关闭。[整合记录](../integrations/76-final-2026-11-09/README.md)。未推送、未写 GitHub。

## Closeout record（2026-11-09，前置 62 关闭后本地关闭）

继续条件是「62 关闭后复核本节与上节证据是否仍适用于当时候选，适用即关闭」。62 已于本日关闭（两种来源标签原生补证）；另一前置 59 早已关闭。当前候选是合并后 INT `60014fae`：合并后 INT `60014fae`（tree `ebe0ebf2`）上经 heavy.lock、本树独立 `./target`、`CARGO_INCREMENTAL=0` 跑完整 `pnpm check`，exit 0：Rust 1128／0／26 ignored（Desktop 996／22），desktop 425、gateway 48、scripts 142。60014fae 相对 9c8d8c95（76 最终重跑所用 A）的产品改动只有等宽字体 CSS、`RunSummary.last_attempt_unreachable` 与 Run 卡片断网说明、Verification `command_identity` 空白归一与 Pi 摘要，前两项不涉及检查点、恢复与逐项报告；S6 改动只改变计划命令与实际命令的比较规则（`judge::stale` 共用），恢复后不沿用旧验证结果仍有合并后 hook 覆盖，Verification 侧由 68 承接，所以 normal-1 与 76-final S10、S11 的原生证据及上节逐项映射仍适用。

- 判定：验收 1–5 有适用证据，前置全部关闭，**本地关闭**。
- 本次关闭是 50–75 授权内的技术交付，不代表 P1 整体通过；47、76 不变。[合并与签名记录](../deliveries/final-60014fae-2026-11-09/README.md)。未推送、未合主线、未写 GitHub。
