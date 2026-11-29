# 130：追踪彻底清除与应用内副本

ID: 130
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-29 用户接受）
Assignee: none
Blocked by: 127, 129
Parent: 125
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-29 用户接受、本地 closed／completed 并合入 main；远端恢复并获授权后创建真实映射、同步实现／评审修复／原生验收／关闭并回读）
Updated: 2026-11-29（用户接受，本地合入 main）

父规格：[125：数据生命周期](125-data-lifecycle.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 在同一个「清除…」入口里做彻底清除：选中的 Run 连同统计贡献、改动批次与检查点一起删除，合计显示「历史不完整」。确认框列出仍含这些记录的应用内副本，可以一并删除。彻底清除写进账本，快照恢复后不会复活。

**Blocked by:** [127](127-checkpoint-retention-and-pinning.md)（固定与待处理判断）、[129](129-trace-content-cleanup.md)（清除入口、确认框与账本）。

## Acceptance criteria

- [ ] 经真实 Run 入口造出的 Run，彻底清除后：
  - ModelRequest、Attempt、用量测量、ToolCall、Run 事件、审批记录都删除；
  - 只属于这些 Run 的 Turn／Session／Task 行删除，仍被别的 Run 引用的保留；
  - 它们的改动批次与检查点删除；
  - Run 从列表消失。
- [ ] 写一条「历史缺口」行，只含范围与时间，不含金额与内容；用量合计显示「历史不完整」。
- [ ] 保存的 Workspace 规则、工具链登记、模型服务配置与价格版本、磁盘上的项目文件都不变。
- [ ] 进行中或暂停的 Run 不能清除。有待审阅、冲突处理中、恢复中或已固定批次的 Run，不能彻底清除，并写明原因。按日期选时自动跳过这些 Run，并列出跳过的 Run 与原因。
- [ ] 确认框写明：合计将变为历史不完整；这些改动将不能再恢复；哪些附件仍被引用；还有哪些应用内副本含有这些记录，即晚于所选最早一个 Run 的迁移前快照，以及 `replaced/` 下的被替换库。
  - 「一并删除这些副本」默认不勾选。勾选后这些副本被删除，快照恢复列表随之变化；不勾选则保留。
  - 已导出的外部副本、Time Machine 不受应用控制，如实写明。
- [ ] 彻底清除写一条账本。之后从清除前存下的快照做快照恢复，账本重放后这些 Run 仍不存在，合计仍显示历史不完整。

## Scope and verification

规格第 6 节。账本与重放由 129 建立，本票只加彻底清除这一类条目及其重放。

验证沿用[父规格的 Testing Decisions](125-data-lifecycle.md#testing-decisions)：接缝 ①②③。本票通过只证明本切片。

## Comments

- 2026-11-28，实现（durio-impl-130，分支 `impl/130`，起点 `int/data-lifecycle-125` 的 `39c652277`；交回前集成分支 tip 仍是 `39c652277`）：
  - 核实的事实：
    1. 外键冲突（核心库 `foreign_keys=ON`）：`workspace_rule.approval_id` NOT NULL 指向审批；`background_job.source_run_id`、`terminal_instance.run_id` 指向 Run；`verification_plan` 的 CHECK 要求自动发现的版本有 `turn_id`。票原文没有覆盖，经协调者转裁定人 durio-judge-125b（gpt-6.2-astra，用户授权）裁定第 1–7 条，全文见 `~/Durio-artifacts/p2-125-int/decisions.md` 末节。第 4–7 条（门控决定、需求来源摘录、共享 AgentInstance、提交回执）是裁定人核实代码后补的同类冲突。
    2. Turn 与 Run 一一对应（票 129 已核实）；AgentInstance 在同一 Task、同一 Provider 内复用（`store/turns.rs` 的 `agent_for`），不能按 Run 删。
    3. 应用内副本：迁移前快照与失败材料按 `backups/core-v<版本>-<UUIDv7>.db[.partial]` 命名，时刻取自 UUIDv7；被替换库是 `replaced/core-<毫秒>`。「晚于所选最早一个 Run」按被清除 Run 中最早的受理时刻比较。
    4. 票 131 导出的缺口清单没有历史缺口，已接上。
    5. 界面上的用量合计只有 Task 范围（`UsageCard`）与单个请求两处，没有 Workspace 合计。「历史不完整」显示在 Task 合计上；整个 Task 都被清除时它已不在界面上，缺口只出现在导出的缺口清单里（见备注 1）。
  - 实现：
    - 迁移（`store.rs` 的 `MIGRATIONS` 末尾，排在 127 之后）：
      - 重建 `workspace_rule`，`approval_id` 可空，并加 `approval_erased_at`，两者成对。
      - 重建 `verification_plan`：调整的版本仍须 `turn_id` 为空；自动发现的版本只有 `turn_erased_at` 非空时 `turn_id` 才可为空，即新发现的计划仍须绑定实际 Turn。这张表被检查、确认与带缺口结束引用，所以照票 08 的做法延迟外键、复制、重建、写回。
      - 新增 `buffer_decision.turn_erased_at`，以及 `history_gap` 表（Workspace、所涉 Task、受理时间范围、清除时刻）。
      - 降级夹具：`revert_trace_erasure_for_test` 撤去本票迁移，接在 `revert_blob_reference_indexes_for_test` 开头；票 129 的账本重放夹具（`host.rs:968`）改为先撤去本票、再降到 `SCHEMA_VERSION - 3`。
    - 核心库 `store/erasure.rs`：
      - `CoreStore::erase_runs`：`Preview`／`Erase { whole }`／`Replay`，在一个事务里完成，`before_commit` 写账本。
      - 事务内核对：暂停、未结束、进程（`UNSETTLED_WRITERS`，仍在运行与收束未确认分两种原因）、固定、恢复中；待审阅与冲突由调用方在事务外按票 127 的 `Retention::hold` 判断后传入。
      - 删除顺序：规则来源置空 → 已收束的开发服务器、后台作业、两类 `process_recovery` 与无实例的终端会话 → 批次、检查点、恢复与接受 → 审批、检查证据、工具步骤、ToolCall、提案、Attempt、模型请求、事件、控制与暂停 → 门控决定断开 Run 与 Turn（Turn 记为已使用）→ Turn 上下文、Run、Turn。
      - 共享的 AgentInstance 保留；没有剩余 Run 的 Task 连同计划、检查、确认、带缺口结束与修复延长一起删除，最后删无引用的 Session。
      - 共享 Task：计划版本保留，`turn_id` 置空；各版本与用户确认里该 Turn 的需求来源摘录换成「来源输入已彻底清除」。定位方法：第 k 个不是占位的需求来源，就是此刻仍在的第 k 个 Turn。带缺口结束采用的证据是该 Run 的 ToolCall 时，证据改为空，失效原因记「证据已彻底清除」；这一步在删 ToolCall 之前做。
      - 每个 Workspace 写一行历史缺口。`task_history_gaps` 读回。
    - 宿主 `trace_cleanup.rs`：
      - `TraceCleanup::preview_erasure`／`erase(…, delete_copies)`，接同一个「清除…」入口。
      - `in_app_copies` 列出晚于最早受理时刻的快照、`.db.partial` 与被替换库。勾选时在提交之后删除，删除失败如实报出。
    - 账本 `ledger.rs`：新增 `Entry::Erasure`，重放走 `Erasing::Replay`：不看此刻状态，落实已获准的清除。
    - 导出 `trace_export.rs`：manifest 的缺口清单加入 `historyGap`（`TraceSnapshot::history_gaps`），只有范围与时间。
    - 其余裁定：
      - `store/verification.rs` 读回空来源时仍是 `Discovered { turn_id: None }`，原来会读成用户调整。
      - `verification/judge.rs` 遇到需求来源是占位时，确认判为不能核实。
      - `store/turns.rs` 绑定门控决定时排除 `turn_erased_at`。
      - `run_manager.rs` 的 startRun 回执指向已清除的 Run 时返回 `RunAcceptance::Erased`；`run_manager/pause.rs` 的 pauseRun 回执指向已清除的暂停时，报「原操作已彻底清除，未再执行」。两者都不再派发。
    - 协议（`pnpm protocol:gen`）：
      - `CleanupRefusal` 新增 6 种原因：固定、待审阅、冲突、恢复中、进程仍在运行、进程未确认。
      - 新增 `TraceErasure`、`InAppCopy`／`InAppCopyKind`、`HistoryGap`。
      - `WorkspaceRuleView.approvalId` 与 `PlanOrigin::Discovered.turnId` 改为可空；`RunAcceptance` 新增 `erased`。
      - 新命令 `preview_trace_erasure`、`erase_runs`、`task_history_gaps`（异步，经 `off_main`）。
    - 界面：
      - `ContentCleanupBar.tsx` 的「清除…」先选内容清理或彻底清除。彻底清除的确认框文案来自 `confirmTraceErasure`；有副本时显示「一并删除这些副本」，默认不勾选。结果行来自 `erasureOutcome`。
      - Task 用量卡显示「历史不完整」（`usageView.ts`、`UsageCard.tsx`）。
      - 计划标题显示「自动发现（来源 Turn 已彻底清除）」；带缺口结束显示「证据已彻底清除：…」。
      - 提交回执指向已清除的 Run 时提示「原 Run … 已彻底清除，未再执行」。
  - 场景落点（规格「Trace 管理」行，路径相对 `apps/desktop/`）：
    - 彻底清除 ②：
      - `run_manager::tests::erasure::erasing_runs_deletes_their_records_and_batches_keeps_what_others_share_and_leaves_a_gap`（`src-tauri/src/run_manager/tests/erasure.rs:145`）。经真实 Gateway、Pi、中继、监督器与假上游，跑三个 Run：A 越界写入，审批存为规则；B 继续同一 Task 并改动；C 是另一个目标。清除 A、C 之后：
        - 每个身份（Run、Turn、模型请求、Attempt、ToolCall、审批、批次、基线检查点）在核心库任何表任何列里都不再出现，只剩 `command_receipt`（裁定第 7 条）；
        - C 的 Task、Session 删除，A 的 Task 仍被 B 引用；B 逐字段不变；列表只剩 B；
        - 一条历史缺口，键只有 workspaceId、taskIds、from、to、erasedAt；
        - Workspace、项目、工具链、模型服务、价格表逐行不变，项目文件逐字节不变；
        - 规则只少了来源，之后的 Run 仍按规则放行（裁定第 1 条）。

        再清除其余 Run，20 张记录表一行不剩。

      - `erasing_a_turn_of_a_shared_task_keeps_its_plans_without_that_input_and_a_retried_start_is_told`（`erasure.rs:300`），覆盖裁定第 3、5、7 条：计划版本保留、读作自动发现且来源为空；各版本里只换掉被删 Turn 的输入；同键再提交得到 `erased`，不再派发；共享 AgentInstance 保留（第 6 条，删错会触发外键失败）。
    - 彻底清除 ①：
      - `store::verification::tests::a_gap_acceptance_keeps_its_decision_when_its_evidence_run_is_erased`（`src-tauri/src/store/verification/tests.rs:641`，第 5 条）；
      - `store::turns::tests::a_send_gate_decision_whose_turn_was_erased_stays_used`（`src-tauri/src/store/turns/tests.rs:641`，第 4 条）；
      - `verification::judgment_tests::a_requirement_confirmation_whose_source_input_was_erased_cannot_be_verified`（`src-tauri/src/verification/judgment_tests.rs:466`，第 5 条）；
      - `trace_cleanup::tests::a_finished_run_with_accepted_changes_is_erased`（`src-tauri/src/trace_cleanup/tests.rs:226`）：已收束的开发服务器连同会话一起删除（第 2 条）。
    - 彻底清除 ③：
      - `src/contentCleanupView.test.ts:158`（确认框：合计将变为历史不完整、改动不能再恢复、附件仍在本机、应用内副本、外部副本与 Time Machine 不受应用控制）、`:211`（结果行）；
      - `src/usageView.test.ts:226`（历史不完整）；
      - `src/verificationView.test.ts:161`、`:670`；
      - `src/runView.test.ts:271`。
    - 清除的前提与跳过 ①：`trace_cleanup::tests::a_run_that_cannot_be_erased_is_refused_when_picked_and_skipped_by_date_with_its_reason`（`trace_cleanup/tests.rs:170`）。八种情形逐一覆盖：未结束、暂停、固定、待审阅、冲突、恢复中、进程运行中、进程未确认。每种情形下预演什么都不改，逐个选中时整次拒绝，按日期选时跳过并写明原因。③：`src/contentCleanupView.test.ts:187`。
    - 清除不随快照恢复复活 ①：
      - `host::tests::a_snapshot_restore_replays_the_ledger_so_an_erased_run_does_not_come_back`（`src-tauri/src/host.rs:1136`）：真实 `Host::start` 升级留下快照 → 彻底清除 → 账本一条 `erasure` → 阻止启动 → 恢复 → `ledgerReplay` 为 1，Run 不在，Task 的历史缺口与清除后相同；
      - 同一前提用例的末段：账本重放不论旧状态都清除。
    - 应用内副本 ①：`trace_cleanup::tests::the_in_app_copies_holding_the_runs_are_listed_and_deleted_only_when_asked`（`trace_cleanup/tests.rs:267`）：更新的快照、`.db.partial` 与被替换库列出，更早的不列；不勾选全部保留，勾选全部删除；快照恢复列表随之变化。③：`src/contentCleanupView.test.ts:158`。
    - 导出缺口清单 ①：`trace_export::tests::an_erasure_s_history_gap_is_listed_among_the_export_gaps`（`src-tauri/src/trace_export/tests.rs:576`）。
  - 验收条：
    - ①～③新实现。
    - ④新实现；另加进程两种原因（裁定第 2 条）。
    - ⑤新实现：确认框与勾选删除；`.db.partial` 按裁定 A3 列入。原生界面未验证。
    - ⑥新实现。
  - 证据 `.scratch/checks/130/`：
    - RED（全部 TEST_FAILED，命中预期断言）：`red-e2e/`、`red-preconditions/`、`red-copies/`、`red-replay/`、`red-export/`、`red-gate/`、`red-shared-task/`、`red-judge/`、`red-gap-acceptance/`、`red-ui/`。
      - 其中 e2e、前提、副本、重放、共享 Task、门控、裁判、带缺口结束 8 个 RED 是先写实现、再把对应行为临时改成桩跑出来的，桩在 plan 的 `environment` 里写明；导出与界面的 RED 是测试先于实现。
      - 共享 Task 的 RED 同时为三处行为打了桩，三处各自由变异 m13、m14 补证。
    - 无效运行（保留，不作结论）：
      - `invalid-red-e2e-compile-error/`、`invalid-red-gap-acceptance-compile-error/`：测试本身编译失败；
      - `invalid-red-e2e-pending-review/`、`-2/`：夹具在所有 Run 结束后才接受改动，B、C 自己写下的版本没有被接受，被票 127 的待审阅规则正确拒绝。改为每个 Run 结束后立即接受，并等批次结果记下（结果在 Run 结束后才写）。`red-e2e/` 在这次夹具修正之前录下，失败点是「Run A 仍在」。
    - GREEN：`green-*/`；`failed-green-e2e-second-erase/` 与 `failed-green-gap-acceptance-scrub-after-delete/` 是两次真实失败，后者暴露了改写证据排在删 ToolCall 之后的缺陷，已修正。
    - 变异基线：`baseline-{e2e,cleanup,replay,gapacc,ui}/`，取自最终源码。
    - 首次全量 `cargo test` 中 e2e 因批次结果尚未记下而失败一次（接受返回 `InvalidRequest`），已按上面的等待修正。
  - 变异（`mutants/`，17 个全部 KILLED，每次由脚本还原并核对 SHA-256）：
    - m01 规则来源不置空、m02 共享 AgentInstance 被删、m12 开发服务器实例不删：都由外键失败杀死；
    - m03 不写历史缺口；
    - m04 忽略事务外的待审阅与冲突判断、m05 忽略进程、m06 把未确认读成运行中；
    - m07 副本不按时刻筛选；
    - m08 一律删除副本：`m08-*.compare.json` 的预期诊断写错，判 INVALID，保留；重比 `m08b-*` 为 KILLED，预演本身就会删副本；
    - m09 不写账本、m10 重放时也看状态；
    - m11 不改写带缺口结束的证据；
    - m13 回执指向已清除的 Run 时报错，而不是返回 erased；
    - m14 需求来源定位错一位；
    - u1 逐个选中有拒绝时仍可确认、u2 丢掉历史不完整、u3 不列副本。
  - 度量（`metrics/`；Rust 覆盖取自 `cargo llvm-cov`，只跑本票 10 条用例；CC 取自 crapper；覆盖按函数行区间从 lcov 计算，脚本 `coverage-by-lines.py`）：
    - Rust：
      - `erase` CC 37、97.6%、CRAP 37.0。crapper 把每个 `?` 计一次分支；函数本身是顺序的删除语句，没有拆分。
      - `scrub_requirement` 17.6、`standing` 16.0、`erase_in` 15.4、`scrub_gap_evidence` 15.0、`TraceCleanup::erasure` 13.0、`erase_runs` 10.0、`in_app_copies` 10.0、`snapshot_at` 10.0、`ledger::replay` 9.5，其余不超过 9。
      - `pause_run` 显示 0%：本票只在它开头加了已清除回执的判断，这次度量的用例没有走到它，见未验证 2。
    - TS：`confirmTraceErasure` 8.0、`reportView` 7.0、`planHeading` 5.0、`erasureOutcome` 4.0，其余不超过 3，均 100%。
  - 检查：产品提交 `7a60b7170` 经 `heavy.sh` 通过提交 hook 的 `pnpm check`（`commit/pre-commit.log`，`exitCode` 0），desktop `cargo test` 1239 通过／0 失败／22 ignored。
  - 备注（需要协调者知晓或裁定）：
    1. 「用量合计显示历史不完整」只落在 Task 用量卡上：界面没有 Workspace 范围的合计。整个 Task 都被清除时，缺口只能从导出的缺口清单看到。要不要加 Workspace 级提示，请裁定。
    2. 导出把该 Workspace 的全部历史缺口写进清单，不按所选范围筛选：缺口只有时间与 Task，判断不了与所选 Run 的关系。
    3. 待审阅与冲突在事务之外判断（要读磁盘），与票 127 一样，判断之后、提交之前有一个极短窗口；固定与恢复中在事务里再核对一次。
    4. 历史缺口每次清除按 Workspace 写一行；按日期选、全部跳过时不写。
    5. `WorkspaceRuleView.approvalId` 现在可空，但界面目前不显示规则来源，所以「来源审批已彻底清除」的文案没有落点。
    6. `erase` 的 CC 偏高（见度量），按 ub-mode 留到评审再看是否拆分。
  - 未验证：
    1. 原生复验由协调者在 cmux 里做。步骤：
       1. 在本分支 HEAD 构建（`pnpm --filter @durio/desktop tauri build`），用隔离 HOME 启动。
       2. 配置假上游，在 Workspace 里先发 `durio-fake:shell-ok` 并接受改动，再在同一 Task 里继续发一次。
       3. 勾选第一个 Run，点「清除…」→「彻底清除」，核对确认框：历史不完整、改动不能再恢复、附件、应用内副本（升级留下的迁移前快照）、外部副本与 Time Machine 的说明；「一并删除这些副本」默认不勾。
       4. 确认后，Run 从列表消失，Task 用量卡显示「历史不完整」。
       5. 固定一个批次，或留一个待审阅的批次，再试：确认按钮禁用并写明原因；按日期选时列出跳过的个数与原因。
       6. 退出，用 `sqlite3` 把 `core.db` 的 `user_version` 改为 99，再启动；在启动页恢复清除前的快照，重启后启动诊断显示「已按账本重放 1 条清除」，Run 仍不在。
    2. pauseRun 回执指向已清除暂停的分支（裁定第 7 条）没有自动用例：要先在运行中受理暂停，再结束并清除 Run，现有夹具做不到，只经评审核对。
  - 未推送，未写 GitHub；State、Status、验收框未改。
- 2026-11-28，合并（durio-merge-130，merger）：
  - `git merge --no-ff impl/130` 并入 `int/data-lifecycle-125`，合并提交 `62e5c704c`；并入 `7a60b7170`（产品）与 `5f6830d66`（记录），impl/130 起点即集成分支当时 tip `39c652277`，无冲突。
  - 检查：合并结果的产品文件（除 `.scratch/` 与 `docs/`）与 `impl/130` HEAD `5f6830d66` 无差异（`git diff impl/130 HEAD` 为空），复用产品提交 `7a60b7170` 的提交 hook `pnpm check`：`.scratch/checks/130/commit/pre-commit.log`，`exitCode` 0，全仓 Rust 1371 通过／0 失败／26 ignored；未重跑。
  - `.claude/worktrees/impl-130` 按协调者更正保留（裁定人 durio-judge-125c 在用），分支 `impl/130` 保留。未推送，未写 GitHub；State、Status、验收框未改。
- 2026-11-28，评审修复（`impl/125-review-fix`）：修复范围见 `~/Durio-artifacts/p2-125-int/review/fix-scope.md`（裁定人 gpt-6.2-astra，用户授权），评审报告 `review/code-review.md`。证据在 `.scratch/checks/125-review-fix/<条目>/`，CRAP 与变异见 `.scratch/checks/125-review-fix/metrics/README.md`。每个提交的 pre-commit 都跑过完整 `pnpm check` 并通过；未推送，未写 GitHub；State、Status、验收框未改。
  - S-1（`22d7a97b3`）：彻底清除一旦提交，就总是返回结果并刷新列表；每份副本各有结局（已删、保留、未经确认、失败及原因），读不出副本目录时报「未能核实副本」；命令改为接收 CopyChoice。
- 2026-11-29，协调者：已并入 `int/data-lifecycle-125`，评审修复也已并入。State 记为「已实现，待用户接受」。原生验收还没有做，要在 cmux 里做，记为未验证。待确认的现状、裁定与已知限制汇总在[规格 125 的 Comments](125-data-lifecycle.md#comments)。未推送、未写 GitHub。
- 2026-11-29，协调者（原生验收）：原生有一条经裁定算失败，其余通过。失败的是：逐个选中做彻底清除、整次被拒时，确认框没有「本次未清理任何 Run」这句（评审修复 S-2＋D-3 要求两类拒绝框都显示）。Astra 裁定接受本票之前要改，字面就是这句；修复在 `impl/130-refusal-line` 上做。通过的有：确认框、Run 消失与「历史不完整」、副本逐份的结局、拒绝与跳过的逐个原因、快照恢复后不回来、共享附件仍能打开。100 万条合成 Run 上按日期全选的预演约 7 分钟后报「FOREIGN KEY constraint failed」，作为夹具诊断项记进[票 133](133-cleanup-preview-lock-time.md)；Astra 裁定不单凭它拦住本票，但如果受支持的真实或迁移数据也会失败，就要在接受本票前修。记录见[规格 125 原生验收](../deliveries/125-data-lifecycle/native-20261129/README.md)。
- 2026-11-29，拒绝文案修复（`impl/130-refusal-line`）：
  - 来源：[规格 125 原生验收](../deliveries/125-data-lifecycle/native-20261129/README.md)（上一条）判失败的一项，裁定人 GPT 6.2 Astra 裁定接受本票前要改，字面就是「本次未清理任何 Run」。
  - 产品提交 `df3f5c1c3`：`apps/desktop/src/contentCleanupView.ts` 一行，逐个选中、整次被拒时的确认框在拒绝原因后补上「；本次未清理任何 Run」；按日期选的跳过行不变。测试 `contentCleanupView.test.ts` 同步更新，并断言按日期选时没有这句。
  - 用例：「票 130: a run that cannot be erased blocks a pick with its reason and is skipped by date」。
  - 证据 `.scratch/checks/130-refusal-line/{red,green}/`：RED 为 TEST_FAILED（12 过 1 败），GREEN 13/13。
  - 变异两个都被杀：去掉这句；按日期分支也加这句（后者手动跑，没存证据）。
  - 检查：`.scratch/checks/130-refusal-line/commit/pnpm-check.log`（提交 hook 的完整 `pnpm check`），Rust 全工作区 1408 通过／0 失败／26 ignored；Node 842（apps/desktop 649、gateway 48、fixtures 145），0 失败。
  - 未验证：原生的定向核对（逐个选中被拒时确认框出现这句）还没做。
- 2026-11-29，合并（merger）：
  - `git merge --no-ff impl/130-refusal-line` 并入 `int/data-lifecycle-125`，合并提交 `f304ab36e`；并入 `df3f5c1c3`（产品）与 `7118c98c1`（把集成分支 tip `950309368` 并回 impl 的合并），无冲突。
  - 检查：合并结果的产品文件（除 `.scratch/` 与 `docs/`）与 `impl/130-refusal-line` HEAD `7118c98c1` 无差异（`git diff impl/130-refusal-line HEAD` 为空），复用 `df3f5c1c3` 提交 hook 的 `pnpm check`（日志同上）；日志本身不记 exit code，以提交已生成（hook 非 0 会阻止提交）、日志无 `ELIFECYCLE`、各套件 0 失败为依据。未重跑。
  - worktree 与分支 `impl/130-refusal-line` 保留，由协调者清理。未推送，未写 GitHub；State、Status、验收框未改。
- 2026-11-29，协调者（原生补做）：拒绝文案的修复已原生核对通过（被测 `32cae9aca`）。逐个选中有已固定批次的、尚未结束的 Run：确认框有「本次未清理任何 Run」，确认按钮不可用，点了没有写入；按日期选时没有这句；内容清理的拒绝框仍有这句。没有造有待审阅批次的 Run。新观察：同时选中可清除与不可清除的 Run 时，标题写「彻底清除 1 个 Run」而整次被拒，记为现状，待用户接受时裁定。记录见[补做](../deliveries/125-data-lifecycle/native-20261129/README.md#补做票-132-的-2-秒计时与票-130-的拒绝文案)。
- 2026-11-29 用户在提问框中选择「接受并快进 main」：接受本票；待确认的现状与已知限制按[规格 125 的 Comments](125-data-lifecycle.md#comments)所列一并接受。`main` 从 `dd21ea0ef` 以 `git merge --ff-only` 快进到 `int/data-lifecycle-125` 的 `87a9c2d44`，[合入回读](../deliveries/125-data-lifecycle/main-merge.json)；原生验收见[记录](../deliveries/125-data-lifecycle/native-20261129/README.md)。未推送、未写 GitHub。
