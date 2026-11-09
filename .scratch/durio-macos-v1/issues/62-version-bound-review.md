# 62：按实际版本审阅与接受改动

ID: 62
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-09 两种来源标签原生补证合入、合并后 hook PASS 后本地关闭）
Assignee: Codex（fresh resume62_object_identity，gpt-6.1-sol max）
Blocked by: 51, 55
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（追加 2026-11-09 最终记账：保持 open 的缺口与继续条件；追加 76 最终重跑核对，仍缺两种来源标签；未同步远端；追加 2026-11-09 Closeout record：两种来源标签原生补证后本地关闭；追加 2026-11-10 卡片布局修复合入记录；追加 2026-11-10 候选 048ea270 两轴复审处置）
Updated: 2026-11-10（追加候选 048ea270 两轴复审处置；保持 closed）
Implementation commits: b03a0323（宿主）、6814626c（界面；最终代码）；记录 6c7b939a；合并 cfcb63f0、记录 e9e95edd（集成分支快进至此）；本次补测与指定集成合并 219485b3；2026-11-07 恢复边界修复产品 `bf9a9d4f`。2026-11-08 展示对象身份产品 `c627f2c1`，来源档案 `b8daa5b6`

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 展示基线 Diff、逐文件／整批接受及混合来源；内容再次变化使旧接受失效。

**Blocked by:** [51：保护脏缓冲与外部修改](51-buffer-and-external-changes.md)、[55：在授权范围内隔离执行命令](55-authorized-seatbelt-command.md)。

## Acceptance criteria

- [ ] 命令产生实际落盘改动后，按 Change Batch 展示创建、修改、删除、重命名与结果版本，Inline Diff 比较批次基线和真实磁盘结果。
- [ ] 用户可逐文件或整批接受当前展示版本；接受前重验对象和版本，过时视图不产生有效接受决定。
- [ ] 用户保存、外部改动或恢复改变相关内容时，旧接受失效并重新待审阅；混合来源显示含用户修改或归属不确定。
- [ ] 接受与 Run 结束、Verification 结论和磁盘写入事实分别表达；hunk 仅用于导航，非 Git 视图不伪造 HEAD／index。
- [ ] 通过受限 shell 产生改动并演示审阅／接受，验证后续保存、外部变化与批次混合来源导致的过时接受；结果与宿主事实一致。

## Scope and verification

接受是对已落盘版本的审阅决定；拒绝对应的恢复路径由 63 交付。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 9](09-file-git-recovery.md)、[票 20](20-workbench-prototype.md)、[票 22](22-project-workbench.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Delivery record（2026-11-03，本地提交、未推送；待协调者整合核对）

实施者：Claude Code implementer 子 agent（`ub-mode`），worktree `/Users/nineofour/.codex/worktrees/durio-p1-t62/Durio-desktop`，分支 `codex/p1-62-version-bound-review`，基线 `357b892e`。只用隔离 HOME、合成项目目录、临时数据区与合成凭证；未调用真实模型，未读写 Keychain／凭证，未调整 TCC、证书或签名；未推送、未写 GitHub。父票 47 未改。交付材料：[deliveries/62-version-bound-review](../deliveries/62-version-bound-review/README.md)（实现概要、证据索引、原生走查与供 63 复用的接口）。

**Implementation commits:** `b03a0323`（宿主：批次结果、审阅、接受、迁移、协议、Tauri 命令；hook `pnpm check` PASS）、`6814626c`（界面＋CRAP 拆分＋dryer 去重，最终代码；hook 前两次因既有 Gateway 日志用例在高负载下失败未提交，第三次 PASS）。记录与证据在其后的 docs 提交。

**迁移：** `MIGRATIONS` 末尾追加 1 条（`-- 票 62：`）：`change_batch_result`（每批次至多一个结果检查点）、`change_acceptance`（接受，只追加）。票 53 升级用例同时撤掉这两张表。测试不写死迁移序号。

**协议：** 只新增，不改既有类型：`ObjectVersion`、`DiskObject`、`ChangeKind`、`ChangeSource`、`AcceptScope`、`Acceptance`、`ReviewState`、`ReviewFile`、`BatchResult`、`BatchReview`、`DiffSide`、`NotTextReason`、`FileDiff`、`ShownFile`、`AcceptChanges`、`AcceptOutcome`、`StaleFile`、`AcceptRefusal`（`pnpm protocol:gen` 生成，两次 hook 的 `protocol:check` 通过）。Tauri 命令 `review_batches`、`review_diff`、`accept_changes`。

### 验收项

| 验收项                                                                                                         | 结论                                                                                                 | 证据                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| -------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 命令落盘改动后按 Change Batch 展示创建、修改、删除、重命名与结果版本；Inline Diff 比较批次基线和真实磁盘结果 | 已证明                                                                                               | 宿主 `review::tests::a_settled_batch_shows_what_was_created_modified_deleted_and_renamed_against_its_baseline`、`files_moved_to_identical_contents_at_once_stay_deletions_and_creations`、`the_inline_diff_compares_the_baseline_with_what_is_on_disk_now`、`a_directory_replaced_by_a_link_is_not_read_through_the_link`、`a_batch_keeps_its_first_result`；端到端（真实 Gateway＋Pi＋受限 shell）`run_manager::tests::what_a_command_left_on_disk_becomes_its_batch_result_and_is_reviewed_by_version`、`a_batch_result_is_recorded_before_the_next_overlapping_writer_takes_ownership`（手工变异 m1 KILLED）；RED `checks/host-red`→`checks/host-green`；原生 `62-01`～`62-03` |
| 2 逐文件或整批接受当前展示版本；接受前重验对象和版本，过时视图不产生有效接受决定                               | 已证明                                                                                               | `accepting_a_file_binds_the_decision_to_the_version_shown`、`a_view_older_than_the_disk_records_no_acceptance`（m2 KILLED）、`accepting_the_whole_batch_takes_every_change_at_its_shown_version_or_nothing`、`while_the_writer_holds_the_batch_there_is_nothing_to_accept`、`only_the_batchs_own_changes_can_be_accepted`、`a_result_that_could_not_be_captured_is_unconfirmed_and_cannot_be_accepted`、`an_acceptance_that_cannot_be_recorded_is_an_error_not_an_acceptance`；界面 `reviewView.test.ts` 10 项（`checks/ts-red`／`ts-red-2`→`ts-green-2`）；原生 `62-04`、`62-06`（旧 Diff 接受被拒、核心库无该版本接受行）、`62-07`、`62-11`                                     |
| 3 用户保存、外部改动或恢复改变相关内容时旧接受失效、重新待审阅；混合来源显示含用户修改或归属不确定             | 已证明（恢复由 63 交付；失效按「现在的版本是否被接受过」派生，对任何写入者——含将来的恢复——同样成立） | `a_save_after_acceptance_makes_the_file_pending_again_with_your_edits`（经宿主 `Editor::save`）、`an_unexplained_change_after_acceptance_is_pending_with_uncertain_attribution`、`a_save_during_the_batch_marks_its_result_as_including_your_edits`（m4 KILLED）；原生 `62-08`（外部改动，文件监听触发刷新）、`62-09`（编辑器保存）、`62-12`（批次期间保存 →「含你的修改」）                                                                                                                                                                                                                                                                                                      |
| 4 接受与 Run 结束、Verification 结论和磁盘写入事实分别表达；hunk 仅导航；非 Git 视图不伪造 HEAD／index         | 已证明                                                                                               | 接受不写文件（`accepting_a_file…` 断言磁盘不变）；界面 `the review never claims a Git HEAD or index`、`accept outcomes say what was recorded…`；Inline Diff 只读、关闭 revert 图标与 gutter 菜单，只有上一处／下一处（`reviewDiff.ts`；原生 `62-02`、`62-03`）；原生 `62-10`（Run「已完成」与批次收束在 Trace，审阅状态在审阅面板）                                                                                                                                                                                                                                                                                                                                               |
| 5 受限 shell 产生改动并演示审阅／接受，验证后续保存、外部变化与批次混合来源导致的过时接受；结果与宿主事实一致  | 已证明                                                                                               | 原生走查 `62-00`～`62-13`（Seatbelt 内的 `shell-probe`／`shell-gated`，合成上游）与 `native/core-db-readback.txt`（批次、结果捕获时间晚于收束、接受行、保存记录与磁盘 SHA-256 一致；隔离 HOME 无合成凭证）                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |

### 检查与质量工具

- hook `pnpm check`：`b03a0323`、`6814626c` 各一次 PASS；`6814626c` 之前两次失败为既有 `gateway::tests::both_output_streams_reach_the_log_as_complete_records` 在负载约 83 时失败（单独连跑 3 次通过），原样保留。
- crapper：Rust 本票函数最高 9.0（`stale_files`、`acceptances`；`crapper-rust-4.txt`），首个有效结果中 `review_batch` 13、`accept` 11 已拆分；TS 组件纳入（全部前端测试 c8），本票组件 ≤ 6、纯函数 ≤ 6（`crapper-ts-2.txt`）。超标的 `main.rs` `on_run_event`／`setup`／`forward_status` 与 `App.tsx` `GatewayPanel` 为既有、本票未改。两次无效 Rust 覆盖运行（覆盖目录不存在；高负载下两个既有用例偶发失败）保留。
- dryer（0.8）：本票两处真重复已消除；剩余为 `reviewView.ts` switch 文案函数与既有同类函数的结构匹配（不同领域枚举的文案映射），说明见交付 README。
- mutator：TS `reviewView.ts` 31/31、Rust `review.rs`＋`store/review.rs` 34/34 KILLED；手工变异 m1～m4 经 `check:evidence compare` KILLED（m1 首次 compare 诊断串写错为 INVALID，保留）。

### 偏差、首次失败与缺口

- **TDD：** 宿主与界面都先写测试、对返回空值的骨架取得 RED，再实现；骨架只有签名与数据形状（协议类型、迁移），没有先写实现再换桩。存储层函数（`store/review.rs`）无单独 RED，由 Review 层用例与 mutator 覆盖。
- **首次失败：** 首个原生截图因截图目录不存在未写盘（cmux 静默），之后从会话 tool-results 归档；首次 Rust crapper 覆盖目录不存在（无效）。
- **剩余风险与缺口：** shell 期间的外部写入无法与命令区分（无标示即「批次期间观察到的改动」）；「含你的修改」按保存路径与时间窗匹配，经链接路径保存匹配不到；权限位变化不算改动；结果没能记下的批次不可审阅、不补造（崩溃核对属 72）；打开的 Diff 是快照（从旧 Diff 接受由宿主判为过时）；只在 ad-hoc debug 构建观察，不代表 Tier A。无待授权事项。

## Closeout record（2026-11-03，本地关闭）

- 整合：合并 `cfcb63f0`（迁移最终第 17 条），集成分支快进至 `e9e95edd`；合并提交 pre-commit 第二次 `pnpm check` PASS，第一次因 supervisor 用例 `when_the_control_connection_ends_running_commands_stop_and_the_supervisor_exits` 负载下超时失败（`checks/merge-1/pre-commit-attempt1-fail.txt`，另行诊断）。
- 协调者核对：五项验收均有宿主／端到端测试、手工变异与原生走查（15 张截图、核心库回读与磁盘 SHA-256 一致），证据路径存在；CRAP 已纳入组件（Rust 最高 9.0、TS 最高 6）。
- 交接：检查点恢复与整批暂缓由[票 63](63-checkpoint-restore.md)使用 `CoreStore::review_batch`、`checkpoint_objects` 与 `Review::batches` 的 baseline／result／current 三版本；恢复写入走 `WriteCoordinator`、不删改接受记录、应记录来源以便 `review::sources` 标示。已在 63 登记。
- 保留：shell 执行期间外部写入无法区分来源、经链接路径保存的「含你的修改」匹配不到、仅权限位变化不算改动、结果未记下的批次不可审阅（崩溃核对属 72）、Diff 为快照、m1 手工变异仅按时序概率性杀死、两次无效 crapper 覆盖运行与 hook 偶发失败等事实原样保留。原生走查为 ad-hoc debug 构建，不代表 Tier A。
- 本次关闭不改父票 47，不代表 P1 阶段或 18 行验收通过；未推送、未写 GitHub。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：票 50 交接（协调者登记）：用户保存目前不建 Change Batch、不与 Run 写入归属（票 53 `WriteCoordinator`）协调，也不标「含你的修改」；混合来源的标示与旧接受失效由本票处理。
- 2026-11-03：前置 51、55 已关闭，认领实施；本票分支 `codex/p1-62-version-bound-review`。未推送、未写 GitHub。
- 2026-11-03：实施完成（`b03a0323`、`6814626c`），Delivery record 与交付目录已记录；State 保持 open，待协调者整合核对。未推送、未写 GitHub。
- 2026-11-03：合入集成分支 `codex/p1-remaining`（`0841b7a3`，含票 52 文件树／用户文件操作／快速打开／项目搜索、协调者 CRAP 清理与文档），合并提交 `cfcb63f0`。`store.rs` 迁移冲突：集成分支票 52 的 `file_operation` 保持第 16 条原位原文，本票 `change_batch_result`／`change_acceptance` 迁移移到其后，为 `MIGRATIONS` 第 17 条（升级后 `user_version` 为 17）；`store::batches::tests` 升级用例自动合并为两边各自多撤的表（`change_acceptance`、`change_batch_result`；`file_operation`）都撤，第 12–17 条依次重做。`host.rs`（`ProjectFiles`、`Review` 两个导入）与 `main.rs`（协议导入取并集）的文本冲突按双方保留；`run_manager.rs`、`store/batches.rs`、协议、`App.tsx`、`RunsPanel.tsx`、`runView.ts` 无冲突自动合并；`pnpm protocol:gen` 无变化、`protocol:check` 通过。合并 pre-commit `pnpm check` 第一次因与本合并无关的 `durio-supervisor` 用例 `when_the_control_connection_ends_running_commands_stop_and_the_supervisor_exits` 在高负载（load ≈ 78）下超时失败（单独重跑 3 次均通过，见 [attempt1](../deliveries/62-version-bound-review/checks/merge-1/pre-commit-attempt1-fail.txt)），第二次 PASS（cargo desktop 377 通过／9 忽略，desktop 216、gateway 24、fixtures 36），见 [checks/merge-1](../deliveries/62-version-bound-review/checks/merge-1/pre-commit.txt)。
- 2026-11-03：协调者整合核对通过，本地 closed／completed，清除认领；见 Closeout record。

- 2026-11-06：sweep 针对产品 `1d17fb81` 使用 39 个实际通过的用例复核。将 `review.rs:184` 的 `files.is_empty() || single` 变为 AND 后，同一组 39 个用例仍通过，原始记录为 sweep 树 `mutator-sweep-1/checks/resume2-62-63/mutator-review-retry1.jsonl.d/20261105T222716Z-19d3b8d1.out`；阶段投影见 `summary/resume-2/review-progress-2.json`。变异会放行空 Batch 请求或带多个文件的 File 范围请求。其余位点尚在复核；须按既有前置 51、55 及正常审阅入口处理。 原交付与 Closeout 保留。补测通过且整合核对后再关闭。

- 2026-11-06：51 已再次关闭，55 已关闭。认领 `review.rs` 的两个存活和本票仍缺失的修正口径位点。依据见[33 个位点的冻结结果](../deliveries/p1-coordinator/mutator-sweep-1/summary/resume-2/README.md)与 `checks/attrib-1d17fb81.json` 的票号归属；保留旧批次无效标签。

- 2026-11-06：本票 30 个归属位点已形成 29 个真实失败和一个编译无效，两个原存活已补。当前完整提交 hook 因上述 Gateway 收束断言未过，已登记于 59；保留现场，处理消费者回归后再跑正常 hook，62 继续 open。
- 2026-11-09：已知限制 C-1（review-72438546 Spec，P3；协调者裁定见 COORDINATOR-LOG 第 51 步）。开批后系统时钟回拨跨过开批时刻，用户在批次期间的一次保存登记的 `requested_at` 早于 `opened_at`，且这次保存半写后结果没有记下（`ended_at` 为 NULL），这条记录会被 `USER_WRITE_WINDOW` 的下界 `coalesce(ended_at, requested_at) >= opened_at`（`store/review.rs:101`）排除，文件被判为 Agent 改动，整批恢复可能覆盖用户写了一半的内容。修复前结果未知的记录不受时钟影响，这是本轮新下界带来的；已记下结果的记录本来就依赖墙钟。需三个罕见条件同时成立，改用单调序号需新增持久化字段，超出 P1，不改代码。交付记录中「本次没有改变时钟依赖」的说法已在[整合记录](../integrations/review-fix-b55db383-2026-11-09/README.md)与[交付](../deliveries/review-fix-b55db383-2026-11-09/README.md)末尾追加更正。复审原文：[SPEC.md](../deliveries/p1-coordinator/review-72438546-20261109/SPEC.md) §四。

## 修正口径补测交付（2026-11-06，保持 open）

**Implementation commits:** `219485b3b93733239a16f8b94e018c548fe9f037`（合并指定集成 `ce9b7fcb4c67d29f9a2abe9935ef225fd44b1710` 与本票两个宿主入口回归；正常完整hook PASS）。独立树 `codex/p1-fix-62-sweep`；原暂停HEAD `0739be73`、index tree `17cef937764487c31f7bb30ddce6bb9ba290aea9` 和测试blob均核对，精确保存/恢复patch后无冲突。详见[最终结果与验收映射](../deliveries/62-version-bound-review/sweep-fix-2026-11-06/RESULT.md)。

- 本票30个Rust归属位点：`review.rs`20个有效K、`store/review.rs`8个有效K、`store/batches.rs`1个有效K、`run_manager.rs`1个INVALID；合计29个有效K、1个INVALID、0存活。按文件矩阵与逐点原始证据见 `checks/final-site-results.json`。18个冻结结果和3个历史canonical样本核对后复用；本次补齐其余位点及手工抽样，无超时/编译失败冒充杀死。
- 两个原存活经正常 `Review::accept` / `Review::diff` 入口补测：拒绝空Batch/空File/File多文件请求，5MiB有效UTF-8仍显示完整文本，+1字节后TooLarge。真实坏操作符的首次RED及两个canonical KILLED保留在 `checks/boundary-manual/`。这是覆盖缺口修复，原产品条件正确，不追认历史TDD。
- `run_manager.rs:441` 的 self.0→self.1 只有E0609编译错误、零测试，canonical INVALID；不计有效杀死。初次误用 `--lib` 的无效基线同样保留。
- 原完整hook首失败（702通过/1失败/16忽略）保留在 `checks/code-hook-attempt1.txt`；Gateway的Unknown收束交叉回归由独立59实现者处理并随指定集成带入。原122份产物逐字节保留，没有改Gateway或重复无限TERM夹具。
- 四个变异生产文件/锁文件与暂停时未变，精确输入适用性见 `checks/resume-input-applicability.json`；无需重做仍适用的29个原始变异。新集成加本票补测共用的正常hook `checks/code-hook-attempt2.txt` 完整 `pnpm check` PASS：desktop714通过/0失败/16忽略，前端320、Gateway48、脚本106通过；此前Gateway失败目标与两个新Review测试均通过。实际提交树与被检暂存树一致，见 `checks/code-commit-result.json`。
- crapper对新增函数保守Cov0%时为6和2，均<10；dryer0.8无重复候选；mutator采用本树绝对热target、60倍、单worker，全部首失败/无效/存活与修复证据保留。新增迁移0条，协议/共享接口无变更。
- 收尾识别本树cwd下一个PPID1 sleep60，重核启动时间/命令/cwd后只对PID39705发TERM，已退出；最终可见cwd/PS路径无本树孤儿，回执见本交付目录。未用组信号/KILL清理。
- 原五项验收的自动入口本次完整hook均有通过记录；原生走查仍限原构建，未重跑原生产品/真实默认区、真实模型、Keychain/凭证、签名或TCC；未推送、未写远端、未合并主线，未改durio-probe.sh。State保持open，Assignee保留，待独立merger整合核对。

## Closeout record（2026-11-06，重开后再次本地关闭）

交付 `0a43a894`（代码合并 `219485b3`）经合并 `4ee7f211` 整合到 `e9cb8cbd`。两个正常 Review 宿主入口回归证明拒绝无效接受请求，以及 5 MiB 文本差异上限边界。[修复结果](../deliveries/62-version-bound-review/sweep-fix-2026-11-06/RESULT.md)。

- 本票 30 位点完成分层核对，29 个有有效测试失败依据，另 1 个将 tuple 字段 `self.0` 改成 `self.1` 无法编译，保留 E0609 INVALID；没有未处理的真实存活。
- 最初提交因 Gateway 收束失败受阻，暂存树／源码及 122 份产物留存。共享消费者修复合入后恢复，140 份最终产物以及原 122 份材料哈希保持。当前真实路径中的旧失败目标通过，历史失败继续保留。
- 联合正常入口 7/7，实际合并 hook 的完整检查通过，desktop Rust 716 项通过、16 项默认忽略，`RUST_TEST_THREADS=4`。原生审阅证据沿用原实现，未新增迁移或协议。[合并记录](../deliveries/62-version-bound-review/checks/merge-sweep-20261106-1/RESULT.md)。

## 独立评审后续（2026-11-07，候选 7dfd0a07）

固定候选发现 Spec 1、Standards 1–2 的 Workspace 根及同名对象身份与 CleanOnly 父路径失效，本票据此重开。原验收、关闭记录及检查证据按历史保留。发现见[双轴原始评审与修复索引](../deliveries/p1-coordinator/review-7dfd-20261107/README.md)。

## 恢复边界修复整合（2026-11-07，保持 open）

历史 Diff 继续从受保护检查点读取。登记的 Workspace 根不可确认时，当前磁盘侧显示不可读，旧根上的接受请求不生效。原有版本审阅协议不变。

[整合记录与证据](../integrations/63-review-boundaries-2026-11-07/README.md)记录最终产品 `bf9a9d4f` 及快进来源 `7188f154`。实现已整合，待受影响独立复审；原关闭记录、失败原件和验收边界保留。

## 展示对象身份修复整合（2026-11-08，保持 open）

批次卡片和 Inline Diff 传递宿主读取时的对象身份和版本。同名目录或同字节文件被替换时，旧视图的接受请求整体过时。已接受对象被替换后，当前对象回到待审阅，旧决定仍可查。旧记录缺身份且对象仍存在时需要重新审阅，原版本 JSON 保留。[交付原件](../deliveries/62-version-bound-review/review-object-identity-20261108/RESULT.md)

已随 74 组合产品整合。源候选有五项宿主业务 RED、八项宿主 GREEN 和十项界面 GREEN。首轮 `SOURCE_CHANGED` 及旧 TypeScript 夹具的 `TS2741` 均留档。待受影响独立复审和最终原生核验。[整合报告](../integrations/62-74-host-review-2026-11-08/README.md)

## 重命名双侧绑定整合（2026-11-08，保持 open）

卡片、整批接受和 Inline Diff 带上登记 Workspace 根中重命名源和目标的当前对象身份及版本。任一侧变化都会使旧视图过时。接受版本 JSON 增加可选的源观察，旧目标单侧记录继续可读作历史，当前接受状态需要两侧匹配。

组合产品 `af5b1966515abf2cf148853dc91db44514e32b63` 已本地整合。宿主 3 项、前端 11 项最终回归通过，来源普通 hook Rust 1086 通过、26 ignored，Desktop／Gateway／脚本 419／48／136 通过。外层 zsh 在提交后报 `read-only variable: status`，原始 hook PASS、暂存树和实际提交读回均留档。继续等待受影响 Spec／Standards 独立复审和最终原生核验。[整合报告](../integrations/62-74-final-repairs-2026-11-08/README.md) · [交付原件](../deliveries/62-version-bound-review/rename-pair-20261108/RESULT.md)

2026-11-09：53／62 批次来源与 Agent 写入范围修复（交付 `8cb9509b`）经合并提交 `c66b8f92` 进入 INT。合并后普通 hook 通过：Rust 1106／0／26 ignored，前端／Gateway／夹具 421／48／136。产品字节与执行位已核对。整批恢复把范围外改动作为保留项写入既有 `restore_item` 表的 JSON 结局列，不新增迁移。三条已知限制按协调者裁定不改：Terminal／shell 外部写入无法区分，毫秒窗口取保守判定，旧保存记录按请求路径。本票保持 open，待最终独立复审。[整合记录](../integrations/53-62-provenance-2026-11-09/README.md)

2026-11-09：a9928e98 最终复审缺陷修复整合。产品 `8b15659e` 与交付记录 `8b14d6d6` 从 INT `a9928e98` 快进进入 INT。非 `.scratch/` 字节与执行位与 `8b15659e` 一致，来源普通 hook PASS 按字节绑定复用：Rust 1117／0／26 ignored，前端／Gateway／夹具 421／48／136。本票相关项：写入范围（D1、D2、C-2、C-3）与复审视图删除冗余防御检查（S2）。协调者裁定接受 D2 偏离：真实路径含已知秘密时不登记目标，按整根处理，不把秘密写入核心库。本票保持 open。[整合记录](../integrations/review-fix-a9928e98-2026-11-09/README.md) · [交付](../deliveries/review-fix-a9928e98-2026-11-09/README.md)

2026-11-09：b55db383 受影响 Spec 复审修复整合。产品 `d530c3b2` 与交付记录 `72438546` 从 INT `b55db383` 快进进入 INT。非 `.scratch/` 字节与执行位与 `d530c3b2` 一致，来源普通 hook PASS 按字节绑定复用：Rust 1122／0／26 ignored，前端／Gateway／夹具 421／48／136。本票相关项：未记下结果的用户写入按登记时刻划窗（P2）；写入失败但读回磁盘等于依据版本的保存不再算用户写入（P3）；GLOSSARY 区分「含你的修改」与「归属不确定」。协调者裁定接受 `user_saves` 与文件树共用同一个 `USER_WRITE_WINDOW`。本票保持 open。[整合记录](../integrations/review-fix-b55db383-2026-11-09/README.md) · [交付](../deliveries/review-fix-b55db383-2026-11-09/README.md)

## 最终候选核对（2026-11-09，保持 open）

最终候选是 INT `78ce373d`（tree `865f0958`），产品字节与 `d530c3b2`（tree `b4ba93e8`）一致；之后 INT 只快进了 `.scratch/` 原生证据 `f6f6c36b`。当前字节上的全量依据有两份：`d530c3b2` 提交时的来源普通 hook（[日志](../../checks/review-fix-b55db383/hook-1.log)，Rust 1122／0／26 ignored，前端 421、Gateway 48、夹具 136，绑定见[整合记录](../integrations/review-fix-b55db383-2026-11-09/README.md)），以及原生核验在 `78ce373d` 本身上用独立 target 重跑的普通 hook `pnpm check`（[绑定](../../checks/native-final-run-20261109/03-ordinary-hook/hook-binding.json)，exit 0，Rust 共 1122 项 ok，其中 Desktop 990 passed／22 ignored）。下文「当前 hook」指这两份。逐票判定依据[关票审计](../deliveries/p1-coordinator/TICKET-AUDIT.md)与[协调者日志](../deliveries/p1-coordinator/COORDINATOR-LOG.md)。

| 验收项                                                                 | 适用证据                                                                                                                                                                                                                                        |
| ---------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 按批次展示各类改动，Inline Diff 比较基线与磁盘                       | [对象身份](../deliveries/62-version-bound-review/review-object-identity-20261108/RESULT.md)、[重命名双侧](../deliveries/62-version-bound-review/rename-pair-20261108/RESULT.md)等用例；当前 hook；原生 normal-1 Diff 视图                       |
| 2 接受前重验对象与版本                                                 | 同上；原生 normal-1：Diff 内「接受此文件（磁盘现在的版本）」后卡片「已接受 · 10edabf2b379」                                                                                                                                                     |
| 3 保存、外部改动、恢复使旧接受失效；混合来源显示含用户修改或归属不确定 | 自动：review-a9928e98 判定混合来源已解决，review-72438546 确认 GLOSSARY 与界面映射一致；原生 normal-1 显示「已恢复」「含你的修改」。**「归属不确定」「不在 Agent 写入范围」原生未验证**：合成 seed 只有夹具写入与本次用户保存，造不出这两种来源 |
| 4 接受与 Run 结束、Verification、磁盘写入分别表达                      | 用例；当前 hook                                                                                                                                                                                                                                 |
| 5 受限 shell 产生改动并演示审阅／接受及混合来源导致的过时接受          | 旧原生 `62-00..62-13`（11-03 debug）身份过时；本日原生只演示了恢复与用户保存两种来源                                                                                                                                                            |

- 判定：验收 3 要求界面显示「归属不确定」，验收 5 要求演示批次混合来源导致的过时接受，票内继续条件是最终原生核验；这两种标签没有原生证据，**保持 open**。
- 继续条件：在 76 的 Tier A 真实运行中，由真实 Pi 产生「归属不确定」「不在 Agent 写入范围」状态后，核验卡片标签与旧接受失效；其余证据不重做。关闭后解除 63 的前置。
- 已知限制 C-1 已写入本票 Comments；review-72438546 原文已归档。

## 76 最终重跑核对（2026-11-09，保持 open）

在最终签名 A（INT `9c8d8c95`，CDHash `5dfe72ac…`）上的 76 完整重跑（[76 最终重跑](../deliveries/76-final-2026-11-09/README.md)）给本票增加了真实 Pi 下的原生证据：S10 逐文件查看 `index.html` 的 Diff 后接受（版本 sha 与磁盘一致）、拒绝 `.gitignore`；S11 整批拒绝因冲突暂缓并逐项报告，选「只恢复无冲突项」恢复 24 项，恢复后不沿用旧验证结果（`shots/s10-*`、`shots/s11-*`）。

- 缺口不变：76-final 证据目录中检索「归属不确定」「不在 Agent 写入范围」均无命中，截图与日志也没有这两种来源标签。验收 3（界面显示归属不确定）和验收 5（批次混合来源导致的过时接受）仍没有原生证据，**保持 open**。
- 继续条件不变：在 Tier A 真实运行中让真实 Pi 产生这两种来源状态，核验卡片标签与旧接受失效；其余证据不重做。关闭后解除 63 的前置。[整合记录](../integrations/76-final-2026-11-09/README.md)。未推送、未写 GitHub。

## Closeout record（2026-11-09，两种来源标签原生补证后本地关闭）

继续条件是「在 Tier A 真实运行中由真实 Pi 产生『归属不确定』『不在 Agent 写入范围』，核验卡片标签与旧接受失效」。该条件已满足：[62 标签补证](../deliveries/62-labels-2026-11-09/README.md)（`codex/p1-62-label-evidence` `53df1c61`，已快进进入 INT）在签名 A（候选 9c8d8c95，CDHash `5dfe72ac…`，pid 3298）上用真实 Pi Run（2 个 ModelRequest／2 个 Attempt，均 completed 200）观察到 config.txt 同时带两种标签，接受后外部改动使 hello.txt 与 config.txt 的旧接受失效并重新待审阅，核心库只读副本解释了每个标签。当前字节：合并后 INT `60014fae`（tree `ebe0ebf2`）上经 heavy.lock、本树独立 `./target`、`CARGO_INCREMENTAL=0` 跑完整 `pnpm check`，exit 0：Rust 1128／0／26 ignored（Desktop 996／22），desktop 425、gateway 48、scripts 142；60014fae 相对 9c8d8c95 的产品改动只在等宽字体 CSS、RunSummary 断网字段与 Run 卡片说明、Verification 命令比较，不涉及审阅、接受与来源判定。[合并与签名记录](../deliveries/final-60014fae-2026-11-09/README.md)

| 验收项                                                                 | 证据                                                                                                                                                                                                                                                                                                                                                                               |
| ---------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 按批次展示各类改动，Inline Diff 比较基线与磁盘                       | 沿用既有证据：[对象身份](../deliveries/62-version-bound-review/review-object-identity-20261108/RESULT.md)、[重命名双侧](../deliveries/62-version-bound-review/rename-pair-20261108/RESULT.md)用例；原生 normal-1 Diff 视图；[76 最终重跑](../deliveries/76-final-2026-11-09/README.md) S10 Diff。本次补证另观察到新建、修改与基线／批次结果／磁盘三个版本                          |
| 2 接受前重验对象与版本，过时视图不产生有效接受                         | 沿用既有证据：上述用例；原生 normal-1「已接受 · 10edabf2b379」；76-final S10 接受时版本 sha 与磁盘一致。本次逐文件接受后卡片「已接受 · sha」                                                                                                                                                                                                                                       |
| 3 保存、外部改动、恢复使旧接受失效；混合来源显示含用户修改或归属不确定 | **本次满足**：截图 05、06 与 [db/readback.txt](../deliveries/62-labels-2026-11-09/db/readback.txt)。「含你的修改」与恢复沿用 76-final 与 normal-1                                                                                                                                                                                                                                  |
| 4 接受与 Run 结束、Verification、磁盘写入分别表达                      | 沿用既有证据：用例与当前 hook；76-final S6（Run 结束与 VerifyReport 分开显示）                                                                                                                                                                                                                                                                                                     |
| 5 受限 shell 产生改动并演示审阅／接受及混合来源导致的过时接受          | 混合来源导致的过时接受：**本次满足**（config.txt 范围外混合来源，接受后被外部改动而过时）。受限 shell 产生改动并审阅／接受：沿用 76-final S4、S5（真实 Pi 在 Seatbelt 边界内经 bash 运行 npm install 等 33 个 ToolCall，exit 0）与 S10、S11（对这些改动逐文件接受、拒绝与整批恢复）。本次改用 Pi 文件工具是因为 shell 调用会让写入范围按整个根目录计算，范围外标签在机制上不会出现 |

- 判定：五项验收都有适用证据，前置 51、55 已关闭，**本地关闭**。关闭后解除 63 的前置。
- 补证报告中的布局观察（config.txt 卡片「请重新确认当前磁盘版本」被挤成窄列）是显示问题，不影响判定，交协调者决定是否另开。
- 本次关闭是 50–75 授权内的技术交付，不代表 P1 整体通过；47、76 不变。未推送、未合主线、未写 GitHub。

## 卡片布局修复合入（2026-11-10，保持 closed）

上条 Closeout 记下的布局观察（config.txt 卡片的状态文字被挤成一字一行）已经修复，并合入 INT。分支 `codex/p1-fix-review-card-layout` 的 `a63c45e8` 以 `--no-ff` 并入 INT，得到候选 `048ea270`（tree `69d5ffa9`）。修复只改了 `ReviewPanel.tsx` 的 `FileRowView` 与 `BatchCardView` 两处布局：状态文字按内容取宽，按钮放进 `ml-auto flex flex-wrap` 组。WebKit 实测 1100、560、460、400px 四个宽度，状态文字都不会一字一行，按钮文字也都不会被拆开。审阅、接受与来源判定都没有改。

- 证据：[修复说明](../deliveries/review-card-layout-2026-11-09/README.md)；RED `review-card-layout-red-4`；GREEN `review-card-layout-green-5`（18/18）；变异 `.scratch/checks/review-card-layout-mutants`（收据加 compare，7 KILLED，3 等价存活）；评审 handoff `review-dd38875a/REVIEW.md`，含受影响复审，无硬缺陷。
- 协调者接受的两项评审结论：(a) 最后一次变异之后没有带收据的恢复检查。评审者用 18/18，以及 `ReviewPanel.tsx` 与 `4b62c3e1` 一致，确认源码已经恢复。(b) H3 只在 ≥400px 的宽度内等价。
- 合并后完整 `pnpm check` exit 0（Rust 1128／0／26，desktop 426、gateway 48、scripts 142）。见[合并与签名记录](../deliveries/final-048ea270-2026-11-10/README.md)。新签名 A 的 CDHash 为 `e98400f4…`，尚未启动，原生复核待做。
- 未推送、未合主线、未写 GitHub。

## 候选 048ea270 两轴复审处置（2026-11-10，保持 closed）

- Standards 复审指出 `restoreView.test.ts` 的用例名未用术语表词，并入 [83](83-glossary-test-naming.md)；Spec 复审对重命名双侧来源标签未发现缺陷。窄宽「重命名（自 …）」溢出与「字节」拆行开票 [79](79-review-narrow-layout.md)。[处置记录](../deliveries/p1-coordinator/review-048ea270-20261110/README.md)
