# 58：暂停与明确继续

ID: 58
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（重开修复整合后再次本地关闭）
Assignee: none
Blocked by: 57
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（保留原关闭、重开及本轮再次关闭事实）
Updated: 2026-11-06（重开修复经整合核对，再次关闭）
Implementation commits: 1debd1c2, 57f8de58, 5159b4ec；记录见本票 Delivery record 与 Reopen validation 所在 docs 提交

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 模型、工具和文件动作进入可继续边界；显示“正在暂停”，暂停期间批准不会自动继续。

**Blocked by:** [57：处理越界审批与保存规则](57-scoped-approvals.md)。

## Acceptance criteria

- [ ] 用户请求暂停后立即阻止新步骤，界面先显示正在暂停；在途模型、工具或文件动作达到已确认可继续边界后才显示已暂停。
- [ ] 执行阶段、等待原因、连接状态与控制请求分别表达，暂停不被误写为完成、进程挂起或已停止全部资源。
- [ ] 暂停期间审批通过只更新授权结果，任务保持暂停，须用户明确继续；重复／迟到控制消息不导致重复派发。
- [ ] 继续核对 Run、资源、版本与有效授权；不能继续原执行时明确转到重建流程，不暗中创建新 Run 或重放动作。
- [ ] 使用实际模型／工具／文件路径的可控夹具验证在途暂停、等待审批时暂停、批准后仍暂停及继续后的下一步；界面与宿主事实一致。

## Scope and verification

交付 P1 任务暂停与继续；OS 进程挂起不是本票替代实现。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 10](10-execution-lifecycle.md)、[票 20](20-workbench-prototype.md)、[票 8](08-security-boundaries.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Delivery record（2026-11-04，本地提交、未推送；待协调者整合核对）

实施者：Claude Code implementer 子 agent，worktree `/Users/nineofour/.codex/worktrees/durio-p1-t58/Durio-desktop`，分支 `codex/p1-58-pause-and-resume`，基线 `0cf5d3d3`。设计、迁移、协议、证据与限制详见[交付 README](../deliveries/58-pause-and-resume/README.md)。未调用真实模型，未读写 Keychain，未改 TCC、证书或签名；未推送、未写 GitHub；父票 47 未改。

**提交：** `1debd1c2`（协议、迁移 1 条、宿主暂停／继续、界面、假上游场景与用例）、`57f8de58`（原生核对发现的主线程 panic 修复＋覆盖／变异驱动的补充用例）。

### 验收逐项

| 验收条目                                                                                                             | 结论                                      | 证据                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| -------------------------------------------------------------------------------------------------------------------- | ----------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 请求暂停后立即阻止新步骤，先显示正在暂停；在途模型、工具或文件动作到达可继续边界后才显示已暂停                     | 已证明（自动＋原生）                      | `run_manager::tests::pause::a_pause_while_a_command_runs…`（在途命令＋文件写跑完、结果记下不交还、上游请求数不变）、`a_pause_while_the_model_streams…`（在途模型收完、提出的命令不交出）、`a_pause_landing_after_the_last_wait_but_before_dispatch…`（派发点扣住）；`checks/red-host`→`green-host-2`；手工变异 m1、m2、m3 KILLED；`native/58-n04`→`n05`→`n06`                                                                                                                                                        |
| 2 执行阶段、等待原因、连接状态与控制请求分别表达，暂停不被误写为完成、进程挂起或已停止全部资源                       | 已证明（自动＋原生）                      | `RunSummary.status` 仍为 `running`，`pause` 两态单列，审批卡单列等待原因，`RunDetail.controls` 单列控制请求（各用例断言）；`pauseView` 用例断言文案不含完成／停止／挂起并注明 Run 尚未结束、进程未挂起、资源与授权保留；`store::pauses::tests` 6 项；`native/58-n01`、`n02`；连接状态沿用既有 Gateway 状态行                                                                                                                                                                                                         |
| 3 暂停期间审批通过只更新授权结果，任务保持暂停，须明确继续；重复／迟到控制消息不导致重复派发                         | 已证明（自动＋原生）                      | `an_approval_given_while_paused_only_updates_the_approval…`（批准后仍已暂停、不开批次、不交出；继续后只执行一次；迟到继续与重复批准不再执行）；`a_pause_while_a_command_runs…`（同键／异键重复暂停为 repeated、重复继续为 repeated、Run 结束后迟到的首个暂停副本为 repeated）；m4、m9 KILLED；`native/58-n01`→`n02`→`n03`（`written.log`、`durio-ran.log` 各一行）                                                                                                                                                   |
| 4 继续核对 Run、资源、版本与有效授权；不能继续原执行时明确转到重建流程，不暗中创建新 Run 或重放动作                  | 已证明（自动）；部分：重建入口本身属票 72 | `a_resume_that_cannot_continue_the_original_run…`（Gateway 消失→needsRebuild、Run 数不变、不交出）、`a_gap_while_paused…`、`host::tests::a_pause_left_open_when_the_app_last_stopped…`（`checks/red-restart`→`green-restart`）、`a_resume_whose_checks_fail…`（工具链不一致→refused、暂停保持；恢复后继续生效、继续不代替批准）；交出前照常重新形成并核对有效授权与声明资源（票 57 路径）；m5、m6、m7、m8 KILLED。Provider 版本不单独比对：Gateway 断开即结束全部执行中 Run，活 Run 的绑定不会改变（见 README 限制） |
| 5 用实际模型／工具／文件路径的可控夹具验证在途暂停、等待审批时暂停、批准后仍暂停及继续后的下一步；界面与宿主事实一致 | 已证明（自动＋原生）                      | 假上游新场景 `pause-gated`（在途命令写文件）、`model-held`（模型响应停住待 `/__fake/release`），真实 Pi SDK 1.4.0 经中继与监督器；界面 `native/58-n01`–`n06` 与 `native/store-rows.txt`、假上游请求计数一致；`checks/red-ui`→`green-ui-2`、`mutator-ts-pauseView.txt` 11/11                                                                                                                                                                                                                                          |

### 检查与指标

两个代码提交的 pre-commit `pnpm check` 均 PASS（`checks/pre-commit-feature.txt`、`pre-commit-fix.txt`，最终 cargo desktop 438 通过／13 忽略）。crapper：本票 Rust 函数最高 9.0、TS（含 `RunsPanel.tsx` 组件）最高 5；dryer 仅剩形状相同而语义不同的两对；mutator：`pause.rs`＋`store/pauses.rs` 36/36、`run_manager.rs` 改动行 3/3、`pauseView.ts` 11/11；手工结构变异 m1–m9 KILLED。详见 README。

### 迁移与协议（供整合）

- 新增 **1 条迁移**（`-- 票 58：`）：`run_pause`、唯一部分索引 `run_pause_open`、`run_control`；升级用例已撤掉。
- 协议新增 `app::RunPause`、`RunControlKind`、`RunControlOutcome`、`RunControlView`、`RunControlAnswer`；`RunSummary.pause`、`RunDetail.controls`；Tauri `pause_run`、`resume_run`。`control`（Gateway）协议未改。
- 与并行票可能冲突：`run_manager.rs`（`dispatch`、`halted`→`not_running`、`prepare_tool`／`run_tool` 拆分、`answer_tool`、`release`、`start`、`DispatchGate.pauses`、`ToolLife.parked`、`RunManager.runtime`）、`store.rs` 迁移末尾、`store/runs.rs` 摘要查询、`crates/protocol/src/app.rs`、`main.rs` 命令表、`RunsPanel.tsx`、`fake-model.mjs`、`run_manager/tests/approvals.rs`（助手改为 `pub(super)`）。

### 未覆盖、偏差与继续条件

TDD 偏差、首次失败（原生首击崩溃）与限制见 README「偏差、首次失败与限制」：模型调用不能中途暂停；暂停期间保持写入归属；停止 Run（59）须先结束暂停；重建入口（72）；部分情形只有自动证据。无待授权项。

## Closeout record（2026-11-04，本地关闭）

- 整合：合并 `2511273f`（无文本冲突，迁移最终第 20 条），集成分支快进至 `5ab1cf9b`。自本票基线以来集成分支只有纯文档提交 `d5fc37b8`，合并结果的代码树与本票最终代码提交 `57f8de58` 一致，沿用该提交 pre-commit `pnpm check` PASS；合并提交 hook 只做文档检查（`checks/merge-1/pre-commit.txt`），另跑 `cargo test -p durio-desktop store::` 78 通过、`protocol:check` 通过（首次未载入 cargo env exit 127，属无效运行）。前置 57 已关闭。
- 协调者核对：验收 1、2、3、5 有宿主、存储与界面测试，手工变异 m1–m9 KILLED，mutator 全杀，原生观察 58-n01..n06。第 4 项：继续前核对 Run、资源与有效授权，不能继续原执行时答复 `needsRebuild`、不建新 Run、不交出结果，已证明；以新 Run 重建的入口由 [票 72](72-crash-reconciliation.md) 验收项承接（「需要重建则由用户明确继续并创建新 Run」），不属本票缺口。Provider 版本不单独比对：Gateway 断开即结束全部执行中 Run，活 Run 的绑定不会改变，协调者认可。模型在途、Gateway 消失、继续核对不通过只有自动证据，父规格相应行证据形式为自动，不另列缺口。
- 交接：[票 59](59-revoke-and-stop-tree.md) 停止或撤销须先结束暂停，撤销判定加在 halted（已直接通知 59 实施者先并入集成分支）；[票 61](61-pi-coding-tools.md) 新工具走 `gate.tools` → `prepare_tool` → `run_tool` → `answer_tool` 即受暂停约束，新等待点用 `Parked` 标记；[票 72](72-crash-reconciliation.md) 重建入口与崩溃后 Run 仍显示「运行中」。
- 保留：宿主 RED 只证明 API 不存在（扣住点效力由手工变异补证）、四类用例写在实现之后、RED 后删除不可观察判定等 TDD 偏差；原生首击 SIGABRT（同步命令里 `tokio::spawn`）的首次失败与修复；若干 INVALID 运行（诊断写错、编译错误、`spawn cargo EAGAIN`）；在途模型调用不能中途暂停、暂停期间保持写入归属等限制。原生观察为 ad-hoc debug 构建，不代表 Tier A。
- 本次关闭不改父票 47，不代表 P1 阶段或 18 行验收通过；未推送、未写 GitHub。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-04：票 57 交接（协调者登记）：暂停等待放在 `await_decision` 返回 Ok 之后、`write_batch` 之前，不要并入 halted，否则审批会被记为过时。
- 2026-11-04：前置 57 已关闭，认领实施；本票分支 `codex/p1-58-pause-and-resume`。未推送、未写 GitHub。
- 2026-11-04：实施完成，提交 `1debd1c2`、`57f8de58`，交付记录见上；`State` 保持 open，待协调者整合核对。未推送、未写 GitHub。
- 2026-11-04：整合登记（merger）：合并提交 `2511273` 并入集成分支 `d5fc37b8`（仅文档，无冲突）；本票迁移（`-- 票 58：`，`run_pause`／`run_pause_open`／`run_control`）最终为 `MIGRATIONS` 第 20 条（索引 19，`user_version` 20），位于末尾。
- 2026-11-04：协调者整合核对通过，本地 closed／completed，清除认领；见 Closeout record。
- 2026-11-04：关闭后追加事实（协调者）：票 60 合并时 `a_resume_whose_checks_fail_keeps_the_run_paused_until_they_pass` 首轮失败一次（Run Completed 但未写入）。诊断（`deliveries/p1-fix-pause-flake/`）确认根因在测试支撑：子测试进程各自 `cargo build` 监督器，替换父进程正在启动的 `target/debug/durio-supervisor`，命令记为 NotStarted；暂停保持、继续核对与 `write_batch` 先后均正确，不是产品缺陷。修复 `9a519748` 经 `0b2ea416` 并入集成分支（`0ff9ffaf`）。本票不重开。

- 2026-11-06：已冻结批次 `70c82114` 的 `checks/b3-58/mutator-pause.txt` 及逐次输出记录了 `pause.rs:82` 的 `|| → &&` 存活。原基线 `65f557c6` 与当前实现该行相同：空键与超出上限是互斥条件，合并成 AND 会同时放过两类无效请求。应从真实暂停入口固定拒绝行为和边界，逐项判定同票剩余存活与超时标签；现有数据属于旧完整批次，尚未在新候选重新手工运行此变异。 原交付与 Closeout 保留。补测通过且整合核对后再关闭。

- 2026-11-06：前置 57 已本地关闭，认领修复。在 `70c82114` 已冻结的 6 个存活及 4 条 900 s 超时记录上复核；源报告位于[58 批次盘点](../deliveries/p1-coordinator/mutator-sweep-1/summary/resume-1/58.md)。

## Reopen validation（2026-11-06，补测与逐位点复核）

- 独占树 `/Users/nineofour/.codex/worktrees/durio-p1-fix-58-sweep/Durio-desktop`，分支 `codex/p1-fix-58-sweep`，基线 `d134ef5a`；代码提交 `5159b4ec146e887dbe67306b213e8e0fedd4330b`。本轮未改生产行为，仅扩展测试与一个 `cfg(test)` 的原 watcher Future 接缝；[源字节核对](../deliveries/58-pause-and-resume/reopen-2026-11-06/checks/source-restoration.json)证明其余生产源码逐字不变，全部变异已恢复并 touch。
- [逐项记录](../deliveries/58-pause-and-resume/reopen-2026-11-06/README.md)、[行动日志](../deliveries/58-pause-and-resume/reopen-2026-11-06/LOG.md)与[最终变异摘要](../deliveries/58-pause-and-resume/reopen-2026-11-06/checks/manual-final-summary.json)：旧 6 个存活与 4 个超时位点共 10 个，**9 个有效 KILLED、1 个 SURVIVED**。不再以旧全杀表述判定当前候选；旧结果、原始 RED／无效运行及 Closeout 均保留。

| 验收项                                | 本轮可复核结论与证据                                                                                                                                                                                                                                                                                                              |
| ------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1：阻新、正在暂停与边界               | 自动证据已证明：`pause_keys_reject_empty_and_overlong_values_but_accept_the_maximum_length` 固定空键、129／128 字节边界与受理记录；扩展 `an_approval_given_while_paused_only_updates_the_approval_and_the_run_stays_paused`，在明确离开旧审批边界、等待监督器握手时再次暂停必须为 Pausing；离开边界标记变异有效 KILLED。          |
| 2：阶段、等待与控制分别表达           | 沿用原宿主／视图证据；当前完整 hook 通过原有视图检查。新增 watcher 的实际 Future 单次 poll，证明边界记下或暂停结束后 watcher 终止；两个内部终止返回值变异有效 KILLED。没有新增原生或 Tier A 结论。                                                                                                                                |
| 3：批准不自动继续，重复不派发         | 扩展既有真实 Pi／审批／监督器用例，批准后仍保持暂停且无写入归属；两次明确继续后才执行一次。`the_step_wait_is_ready_without_a_pause_pending_while_paused_and_ready_after_resume` 在真实 Run／ToolCall 上固定 Ready → Pending → Ready，三个旧等待条件变异均由单次 poll 断言杀死，不依赖外层超时。原重复／迟到控制用例经 hook 通过。 |
| 4：继续核对与重建                     | 沿用当前实现和既有用例，完整 hook 覆盖继续核对失败、原执行已结束、记录缺口等情况；旧 `not_running` 的否定变异由真实摘要仍 Running 却拒绝“Run 已结束，不能暂停”的入口断言杀死。没有隐式新 Run 或重放的行为改动。                                                                                                                   |
| 5：真实模型／工具／文件路径的可控夹具 | 自动证据已证明：固定 Pi SDK、假上游、真实 RunManager／监督器／Seatbelt、临时 AppDataArea／Workspace 与合成凭证；本轮未打开原生产品、未访问默认开发数据区或真实模型／凭证。原生观察沿用原交付，未重新运行。                                                                                                                        |

- 检查：[基线](../deliveries/58-pause-and-resume/reopen-2026-11-06/checks/green-focused-1/receipt.json) 5/5、[恢复后](../deliveries/58-pause-and-resume/reopen-2026-11-06/checks/green-restored/receipt.json) 5/5；代码提交的 [pre-commit 原始输出](../deliveries/58-pause-and-resume/reopen-2026-11-06/checks/pre-commit-code-1.txt) 中 `pnpm check` PASS。首次 `live-is-ended` 比较因预写诊断不符为 INVALID，保留并按同一失败目标的实际诊断另存 `-2` KILLED，不重跑、不以等待失败追认。
- `crapper`：生产代码未改，复用旧证据；本轮复杂度扫描生产函数 CC 最高 9、测试接缝 1，CRAP 为 N/A，不冒充新覆盖率度量。`dryer` 阈值 0.8 无重复候选；`mutator` 本轮只扫描位点映射并手工复核 10 个争议点，旧修正口径整批保留，其他旧工具 KILLED 标签未因此冒称已独立复核。
- 剩余 **SURVIVED**：`store/pauses.rs:52` 的 `StatementChangedRows(0 → 1)` 只改变冲突错误附带的诊断数字，拒绝／事务回滚、原回执和暂停唯一性仍通过。当前生产调用在同一核心库 MutexGuard 内先检查回执，通常在进入此低层冲突分支前返回；CoreStore 错误载荷仍可被直接观察，因此不声称对所有调用者等价，也不增加只为杀死数字的断言。详见交付记录的调用范围证据，交协调者判断契约边界；**State 保持 open，Assignee 保留**。
- 收尾：[孤儿检查](../deliveries/58-pause-and-resume/reopen-2026-11-06/checks/orphans-after-hook.json)中本树 1 个孤儿 `sleep` 经 PID、启动时间和 cwd 复核后仅 TERM，复查 0；未对未知进程、进程组或 `durio-probe.sh` 操作。未新增迁移／协议／共享产品接口；不推送、不合主线、不写 GitHub，不改主题 README／SYNC 或父票 47。

## Reopen merge validation（2026-11-06，保持 open）

- 在票树将集成分支 `59bef0148fc3189129a661533e177ef9785439c9` 并入候选 `1072151cf520dcd6069be1436269266369943423`，合并提交 `db68dea6f196ee8501b1593f750114a290c41033`。无文本冲突；票 58 源码、迁移与协议均未变化，既有迁移仍为第 20 条。其他票与主题索引只按集成分支原文并入，原接受、Closeout 与重开事实均保留。
- [合并核验](../deliveries/58-pause-and-resume/checks/merge-reopen-1/README.md)：合并后暂停／暂停存储／编辑器定向检查 58 passed／2 ignored、11 个预期目标全命中；正常产品 hook 的 `pnpm check` PASS（desktop Rust 693 passed／15 ignored），原始输出和暂存树身份已归档。沿用仍适用的原生与自动证据，没有新原生或 Tier A 结论。
- 原始 10 个争议变异重新 compare 为 **9 KILLED、1 SURVIVED**，逐项从当前源码重建的变异哈希均匹配原实际运行。唯一 `store/pauses.rs:52` 数值差异保留为质量残余；当前用户路径在同一核心库锁内先检查回执，不观察该冲突错误数字，因此本次不另列用户验收行为缺口。CoreStore 错误载荷仍可被直接观察，未来调用者不作等价承诺，不声称全部杀死；**State 保持 open，Assignee 保留**，契约边界交协调者裁定。
- hook 后本树唯一孤儿 `sleep 60` 已核对 PID 77810、启动时间与 cwd，仅向该 PID TERM；未操作其他树进程或 `durio-probe.sh`。没有真实模型、默认开发数据、Keychain、签名或 TCC 操作，未推远端或合主线。

## Closeout record（2026-11-06，重开后再次本地关闭）

`5159b4ec` 补测，分支交付 `1072151c`；合并 `db68dea6` 后的集成记录为 `b7e6d1f9`。已有暂停逻辑未改变。测试通过真实暂停入口验证空键、超长键、最大合法键和再次暂停，用可终止的观察证明等待任务的完成／待定状态。原 6 个存活和 4 个被误标为 KILLED 的超时均有逐点手工对照。[修复报告](../deliveries/58-pause-and-resume/reopen-2026-11-06/README.md)。

- 9 个变异由有效行为断言杀死，含原 4 个超时；另一个仍存活。它只把直接调用核心库时的 `StatementChangedRows(0)` 诊断计数改成 1，事务拒绝并回滚。本次核对确认生产入口在同一个核心库锁内已先查回执，当前票的用户路径不能观察到该计数差异；未来加入直接调用者需要重新判断。这一项作为诊断质量残余保留。
- Merger 复核了全部 10 份比较，定向合并检查 58 项通过、2 项默认忽略；实际合并 hook 的 `pnpm check` 通过，其中 desktop Rust 693 项通过、15 项默认忽略。沿用相同产品行为的既有原生证据。原关闭、首次失败及 INVALID 对照保留。[合并核对](../deliveries/58-pause-and-resume/checks/merge-reopen-1/README.md)。
