# 119：Verification：报告解析支持边界

ID: 119
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-26 用户接受）
Assignee: none
Blocked by: none
Parent: 114
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-26 用户接受、本地 closed／completed 并合入 main；原生验收未做；远端恢复并获授权后创建真实映射、同步实现／评审修复／关闭并回读）
Updated: 2026-11-26（用户接受，本地合入 main）

父规格：[114：P2 近通过行收尾](114-p2-near-pass-rows.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 测试输出被截断、缺失或解析不了时，Verification 记为缺口，不推算测试数量；只看退出码的证据，用户能看出它的强度。

**Blocked by:** None（可立即开始）。

## Acceptance criteria

- [ ] 测试输出被截断时记为缺口，不给出测试数量。
- [ ] 测试输出缺失时记为缺口。
- [ ] 可识别框架（`node --test`、TAP、vitest、jest）的命令退出码为 0 但找不到可解析的汇总时，记为缺口，不判通过。
- [ ] 无法识别框架的命令只看退出码，界面标明这条证据只来自退出码。
- [ ] 支持范围不变：`node --test` spec 汇总、TAP 汇总与 `ok`／`not ok` 行、vitest 文本汇总、jest 文本汇总；不解析 JUnit XML 与 JSON 报告文件，不改测试命令。

## Scope and verification

盘点显示，无可解析汇总、exit 0、输出非空时，现有判定为通过且无测试数量。实施时先核实它对可识别框架是否也如此，以及界面是否已标明只看退出码；违反 `12:91` 的按原文修正，已满足的只补证据。

验证沿用[父规格的 Testing Decisions](114-p2-near-pass-rows.md#testing-decisions)：接缝 ①（验证判定）与 ③（证据强度的显示）。领域依据：[票 12](12-verification.md#answer) `12:91,97`、[票 67](67-verification-plan.md) `67:74`。本票通过只证明本切片，不自动宣告 P2「Verification 全部」行通过。

## Comments

- 2026-11-26，实现（分支 `impl/119`，起点 `94616c447`）：
  - 核实：宿主不截断命令输出（`supervisor` 与 `tool_state` 整段交出），所以「截断」只会表现为汇总残缺。修前 `outcome.rs` 对 `ℹ tests 10／ℹ pass 3` 推出共 10、通过 3 并判通过；可识别框架（`vitest`、`jest`、`node --test`、TAP）exit 0 而没有汇总时判为「通过：只有退出码作依据」，与认不出的命令无法区分。两处都违反 `12:91`，按原文修正。界面已有「通过：只有退出码作依据」（`verificationView.ts` 的 `outcomeText`），`67:74` 的「标明」已满足。
  - 实现（`apps/desktop/src-tauri/src/verification/outcome.rs`）：新增 `expected_report`，从条目实际运行的命令认出框架：发现的命令看 `package.json scripts.<名>` 来源里的脚本原文，调整过命令的条目只看调整后的命令，项目说明里的提及不算；认得出的是独立的 `vitest`／`jest`／`tap`／`tape` 程序名或带 `--test` 的 `node`。`classify` 增加 `expected` 参数，由 `verification::finish` 传入。`counts` 核对汇总的完整性：总数与各项合计不符（node spec、TAP 注释、vitest、jest）或 TAP 测试点没有计划行、点数与 `1..N` 不符时，记为 `MissingOutput`，不给用例数。没有可解析汇总时拆到 `without_report`：认得出框架且 exit 0 记为 `MissingOutput`（输出为空也一样）；认不出的照旧只看退出码。exit ≠ 0 的判定不变。没有新增协议变体，`MissingOutput` 的文档改为包含「报告不完整」。支持范围不变，不解析 JUnit XML 与 JSON 报告，不改测试命令。
  - 测试（`verification/tests.rs`）：新增 `a_truncated_report_is_a_gap_without_test_counts`（六种残缺汇总，exit 0／1 都记为缺口、结论未验证；按本机 Node v26.8.2 实测的完整 spec 汇总仍计数）、`a_recognised_framework_without_a_parsable_summary_is_a_gap_not_a_pass`（四种框架无汇总、空输出与无输出；认不出的命令同一输出判为无用例数的通过；有汇总照常计数；exit 1 仍判失败）、`the_framework_is_recognised_from_the_command_or_the_package_script_it_runs`（经 `discover` 的真实计划；12 条脚本加调整命令两例）。夹具调整：`run_manager/tests/verification.rs` 的 `NPM_PROJECT` 脚本由 `node --test` 改为 `node scripts/test.mjs`。原因：假 npm 只 echo、没有汇总，两条端到端用例（`a_planned_check_run_by_pi_is_evidence_bound_…`、`review_evidence::replaced_and_reregistered_tools_…`）本意就是「只看退出码」，按本票，写成 `node --test` 应当记为缺口。
  - 证据 `.scratch/checks/119/`（计划在 `plans/`）：RED `red-1/`（三条 TEST_FAILED，均为断言失败：截断汇总判为 `Passed{NodeTest 3/0/0 共 10}`；vitest 无汇总判为 `Passed{counts: None}`；`expected_report` 桩返回 None）；GREEN `green-1/`；变异基线 `green-2/`（拆出 `without_report` 并 rustfmt 之后）。`cargo test -p durio-desktop verification` 60／60 通过（改夹具之前有 2 条失败，见上）。
  - 变异：mutator `metrics/mutator-rust-1.txt` 对改动行 11／11 KILLED。手工变异（`plans/mutants.py`，`mutant-*-report.json`）5／5 KILLED：调整命令仍看脚本、不过滤来源（项目说明里的 vitest 被认作框架）、exit ≠ 0 也记缺口、TAP 无计划行仍计数、去掉 `tape`。
  - 度量：crapper（`metrics/crapper-rs-final.txt`，覆盖取自 `cargo llvm-cov` 只跑 `verification::tests`）：`outcome.rs` 全部函数覆盖 100%；改动函数 `by_output` 7（拆分前 12）、`without_report` 6、`expected_report` 6、`counts` 5、`summary` 7、`tap_points` 6、`segments` 8、`classify` 5。
  - 已有证据登记：缺失输出（Test 种类空输出或无输出）`outcomes_separate_…` 的 `silent test`、`not started`；只看退出码的界面标注 `verificationView.test.ts` 的 `outcomes keep infrastructure, missing output, zero tests and required skips apart from a pass`（「通过：只有退出码作依据」）与 `requirement plan rows without a current judgment do not infer confirmation from a passing command`；支持范围 `outcomes_separate_…`（TAP、node spec、vitest、jest）与 `tap_without_summary_comments_is_counted_from_its_test_points`；交给模型的计划说明 exit 0 不证明什么 `the_brief_lists_each_check_with_its_command_and_says_what_exit_0_does_not_prove`。
  - 备注：①报告不完整沿用 `MissingOutput`，界面显示「缺输出：<报告不完整…>」，没有为它单独设分类和前缀。②框架只从命令文本和脚本原文认出；脚本再转调别的脚本（如 `pnpm -r test`、`node scripts/run.mjs` 内部跑 vitest）认不出，按只看退出码处理并标明。③残缺的汇总里即使已经看到失败用例，也记为缺口，不判失败（`12:91` 的「仅保留可靠的局部结论」按最保守理解）。④`node --test` 认出时用 NodeTest 标识，输出若是 TAP 报告器格式同样能解析。
  - 未验证：没有启动应用，没有做原生界面复验；界面上的缺口文案只经视图函数与阅读代码核对。未推送、未写 GitHub；State、Status、验收框未改。
- 2026-11-26，合并（merger）：`impl/119`（HEAD `e3a7c03f5`，含 `7250c7b36` fix 与 `d28f5363d` 回并）以 `--no-ff` 并入 `int/p2-near-pass-114`，合并提交 `b17dd5980`，无冲突。合并结果的产品文件与 `impl/119` HEAD 不同（集成分支已有票 118 的 `run_manager/tests/verification/after_git.rs` 及其模块声明），所以没有复用实现者的日志，经 `scripts/agent-checks/heavy.sh pnpm check` 在合并树上重跑：exit 0，日志 `~/Durio-artifacts/p2-114-int/119-merge-b17dd5980-pnpm-check.log`（Rust 23 组 `test result: ok`、无 FAILED；票 118 的 `after_git::*` 用例在本票的判定改动下仍通过）。State、Status、验收框未改。
- 2026-11-26，评审修复（durio-fix-114，分支 `impl/114-review-fix`，起点 `int/p2-near-pass-114` 的 `e09759a49`；评审报告 `~/Durio-artifacts/p2-114-int/review/code-review.md`）：
  - S4（`fe376416e`）：`TAP_SUMMARY` 名称后接一个或多个空格，tape 的 `# pass  3` 能读出。`tape_summaries_are_read_as_tape_writes_them`；`.scratch/checks/114-review-fix/S4/red`（TEST_FAILED：合计为 0 的缺口）、`S4/green`。
  - S5（`fe376416e`）：同一输出里有几段完整汇总时 `tests` 也累加。`several_complete_summaries_in_one_output_add_up`；`.scratch/checks/114-review-fix/S5/red`、`S5/green`。
  - D1（`fe376416e`，2026-11-26 用户裁定）：残缺汇总里已经读到失败数（`failed > 0`）时判 `AssertionFailed`（结论失败），原因写明报告不完整；没读到失败的残缺汇总仍记为缺口（既有用例不变）。只有退出码 ≠ 0、汇总里没有失败数的残缺输出，仍按缺口处理。`a_truncated_report_that_already_shows_a_failure_is_a_failure`；`.scratch/checks/114-review-fix/D1/red`、`D1/green`。
  - S6（`fe376416e`）：经真实入口（Pi、假上游、`node --test` 脚本、合成 npm exit 0 无汇总）新增 `run_manager::tests::verification::a_recognised_test_script_that_exits_zero_without_a_summary_is_a_gap`。产品行为原本正确，没有 RED；`.scratch/checks/114-review-fix/S6/green`，变异 `expected_report(item)`→`None` KILLED（`S6/mutant-no-expected-report.json`）。
  - T3（`fe376416e`）：脚本来源标签前缀是 `plan::SCRIPT_SOURCE` 一个常量，`script_source` 与 `expected_report` 共用。`.scratch/checks/114-review-fix/T3/green`；`T3/relabel` 把常量文字改掉后识别用例仍 PASS。
  - mutator 对 `outcome.rs` 改动行 4／4 KILLED。
  - 度量见 `.scratch/checks/114-review-fix/metrics/README.md`。未推送、未写 GitHub；State、Status、验收框未改。
- 2026-11-26，协调者：已并入 `int/p2-near-pass-114`，评审修复也已并入。State 记为「已实现，待用户接受」。原生验收没有做：会话里没有界面驱动，用户裁定记为未验证。待确认的现状与评审裁定汇总在[规格 114 的 Comments](114-p2-near-pass-rows.md#comments)。未推送、未写 GitHub。
- 2026-11-26 用户回复「接受」：接受本票；原生验收未验证照原样保留。`main` 从 `1cd08564e` 以 `git merge --ff-only` 快进到 `int/p2-near-pass-114` 的 `ee52a74dc`，[合入回读](../deliveries/114-p2-near-pass/main-merge.json)；场景索引见 [SCENARIOS](../deliveries/114-p2-near-pass/SCENARIOS.md)。未推送、未写 GitHub。
