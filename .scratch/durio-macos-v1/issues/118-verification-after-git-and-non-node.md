# 118：Verification：Git 操作后证据失效，非 Node 项目

ID: 118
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

**What to build:** 用户切换分支、合并，或接受了「让 durio 解决」的结果之后，之前的验证证据如果检查过的文件变了，就不再算数；非 Node 项目的测试项如实显示为「未验证」。

**Blocked by:** None（可立即开始）。

## Acceptance criteria

- [ ] 已有验证证据后，Git 分支切换改变了它检查过的文件，判定为过时。
- [ ] 合并（面板「继续」完成，或在外部完成）改变了它检查过的文件，判定为过时。
- [ ] 接受「让 durio 解决」产出的改动批次后，受影响的验证证据判定为过时。
- [ ] 没有 `package.json` 的项目（一个 Python／uv 或 Cargo 夹具）：测试项为「未验证」并写明原因，不判失败，也不判通过。
- [ ] 登记 Verification 行已有证据的用例及票 12 行号：错误复用、人工项缺失与带缺口结束、自动修复预算与无进展停止、检查点恢复后证据失效。

## Scope and verification

沿用既有的磁盘清单比对机制，不为 Git 操作另设失效规则。不做非 Node 生态的命令发现；子 Worktree 整合属 P3。

验证沿用[父规格的 Testing Decisions](114-p2-near-pass-rows.md#testing-decisions)：接缝 ①，复用票 86 的真实仓库夹具；先例是「恢复后证据过时」。领域依据：[票 12](12-verification.md#answer) `12:105,131`、[票 22](22-project-workbench.md#answer) `22:115`。本票通过只证明本切片，不自动宣告 P2「Verification 全部」行通过。

## Comments

- 2026-11-26，实现（分支 `impl/118`，基于 `94616c447`）：只补测试，没有产品改动。核实的事实：判定 `verification/judge.rs` 的 `stale` 只比对取证时与此刻的磁盘清单（`changes`）、检查方法、工具链与恢复记录；清单 `verification/inputs.rs` 不含 `.git` 管理目录。因此分支切换、合并与接受改动批次之后，证据是否过时完全由检查过的文件有没有变来决定，不需要另设 Git 规则。没有 `package.json` 时，计划给出的测试项不带命令，理由是「没有 package.json：未发现测试入口」（`verification/plan.rs` 的 `test_item`），报告把它判为未验证并沿用这条理由（`judge.rs` 的 `checked`）。
  - 测试：新增 `run_manager/tests/verification/after_git.rs`（接缝 ①，用的是真实 Run 夹具 `fx_with_real_git`、票 86 的 `git_effects::repository`／`GitFixture`、真实面板与执行监督器；证据来自真实 Pi 的 `verify-held` 检查运行），共 5 条：
    1. `switching_to_a_branch_that_changes_a_checked_file_makes_the_evidence_stale`：面板 `SwitchBranch` 切到改了 src/a.js 的分支。
    2. `a_merge_completed_outside_durio_that_changes_a_checked_file_makes_the_evidence_stale`：终端里 `git merge`。
    3. `a_merge_continued_in_the_panel_that_changes_a_checked_file_makes_the_evidence_stale`：src/a.js 冲突，用户改好后在面板 `MarkResolved`，再 `Commit`。merge 的「继续」就是 CommitBox 提交，见 `git_panel.rs:586`。
    4. `accepting_the_batch_of_a_durio_conflict_resolution_leaves_the_earlier_evidence_stale`：冲突后，同一 Task 的下一个 Turn（shell-probe）改写 src/a.js，经 `Review::accept` 接受该批次。
    5. `a_python_project_without_package_json_leaves_the_test_item_unverified_with_its_reason`：pyproject.toml＋uv.lock＋pytest 用例。计划只有 requirement 与 script:test；测试项为未验证，理由含「没有 package.json」，没有证据，整体未验证而不是失败。

    前 4 条都断言：测试项未验证、没有证据、stale 原因写明「相关输入已变」与 src/a.js、原因不提 `.git`，整体未验证且 script:test 在缺口里。

  - 证据 `.scratch/checks/118/`（计划 `green.json`、`mutant.json`、`registered.json`）：GREEN `green/`、`green-formatted/`（rustfmt 之后，5 条通过）。行为本来就有，第一次运行就通过，所以**没有有效 RED**。第一次运行时第 4 条失败过，原因是探针脚本漏了 `DURIO_PROBE_DONE`，属于夹具错误，没有保存，也不算 RED。测试是否有效由变异证明。
  - 变异（基线 `green/`，均 KILLED）：①`judge.rs` `changes` 的 `if !changed.is_empty()` 改成 `if false && …`，前 4 条被杀死，诊断是 `left: (Passed`（`mutant-drift-compare.json`）；②`checked` 里无命令项的理由改成「尚未检查」，第 5 条被杀死（`mutant-reason-compare.json`）。两次都已用 `git checkout` 还原源码。
  - 度量：没有改动产品函数，不涉及 CRAP。
  - 既有用例登记（`registered/`，17 条预期用例都在通过的 61 条里）：
    - 错误复用（`12:146-147`）：`verification::judgment_tests::evidence_is_reused_while_its_inputs_method_and_toolchain_match_and_documents_do_not_count`、`file_dependency_config_method_toolchain_and_restore_changes_each_make_the_evidence_stale`、`run_manager::tests::verification::a_user_save_between_runs_makes_the_evidence_stale_while_a_document_change_keeps_it_reusable`、`verification::tests::a_check_wrapped_like_the_s6_run_is_not_evidence_and_the_brief_rules_out_each_wrapper`、`review_evidence::replaced_and_reregistered_tools_cannot_keep_a_historical_pass_in_reports_or_results`。
    - 人工项缺失与带缺口结束（`12:111,114-115`）：`judgment_tests::the_report_passes_only_when_every_required_item_has_applicable_passing_evidence`、`a_requirement_confirmation_goes_stale_when_any_file_the_requirement_or_a_restore_changes`、`verification::tests::ending_with_gaps_is_refused_until_it_holds_and_keeps_the_gaps_without_turning_them_into_a_pass`、`a_requirement_is_confirmed_only_for_requirement_items_on_the_version_the_user_saw`。
    - 自动修复预算与无进展停止（`12:121,123`）：`judgment_tests::repair_starts_at_the_first_unpassed_evidence_and_counts_rechecks_of_unpassed_items`、`rounds_deadline_and_model_requests_stop_rechecks_and_a_grant_raises_the_limit_without_resetting_use`、`two_rechecks_without_fewer_failures_stop_for_no_progress_until_the_user_extends`、`a_check_is_not_rerun_on_unchanged_inputs_after_a_known_result_or_while_its_last_outcome_is_unknown`、`verification::tests::the_repair_budget_is_extended_only_with_a_reason_once_repair_has_started`、`run_manager::tests::verification::repair_reruns_stop_on_unchanged_inputs_and_without_progress_and_a_new_turn_does_not_reset_them`。
    - 检查点恢复后证据失效（`12:105`）：`run_manager::tests::verification::a_restore_after_the_check_makes_its_evidence_stale_even_when_the_content_matches_again`、`judgment_tests::file_dependency_config_method_toolchain_and_restore_changes_each_make_the_evidence_stale`。
    - 无测试项目的计划层（`12:131`）：`verification::tests::without_a_usable_test_entry_the_test_item_has_no_command_and_says_why`。
  - 备注：①「让 durio 解决」在后端只是把草稿填进同一会话的输入框，用户发出后就是一个普通的下一 Turn。测试直接发出这个 Turn，没有经过前端的预填与发送。②第 4 条里，证据从冲突写入 src/a.js 起就已经过时；这条证明的是接受改动批次之后证据不会重新适用，不能单独证明「接受」这一步本身让证据失效（接受不写磁盘）。③只做了 uv 夹具，没有做 Cargo 夹具（票面写的是「或」）。
  - 未验证：没有启动应用，没有做原生界面验收。未推送、未写 GitHub；State、Status、验收框未改。
- 2026-11-26，合并（merger）：`git merge --no-ff impl/118` 把 `impl/118`（HEAD `4b443025f`，含 `b0fdf8774`、`e901d89e9`、`4b443025f`）并入 `int/p2-near-pass-114`，合并提交 `84af6ef41`，无冲突。检查复用、未重跑：合并结果的产品文件（除 `.scratch/` 与 `docs/`）与 `impl/118` HEAD 逐字相同（`git diff impl/118 HEAD -- . ':!.scratch' ':!docs'` 为空），`e901d89e9` 与 `4b443025f` 的产品树也相同；实现者提交 hook 的 `pnpm check` 日志 `.scratch/checks/118/commit/pnpm-check-after-merge.log` 跑完全部步骤（protocol、format、docs、typecheck、lint:rust、test），`ℹ fail 0` 三处、`test result: ok` 23 处、无失败，提交得以生成即 hook exit 0。State、Status、验收框未改。
- 2026-11-26，协调者：已并入 `int/p2-near-pass-114`，评审修复也已并入。State 记为「已实现，待用户接受」。原生验收没有做：会话里没有界面驱动，用户裁定记为未验证。待确认的现状与评审裁定汇总在[规格 114 的 Comments](114-p2-near-pass-rows.md#comments)。未推送、未写 GitHub。
- 2026-11-26 用户回复「接受」：接受本票；原生验收未验证照原样保留。`main` 从 `1cd08564e` 以 `git merge --ff-only` 快进到 `int/p2-near-pass-114` 的 `ee52a74dc`，[合入回读](../deliveries/114-p2-near-pass/main-merge.json)；场景索引见 [SCENARIOS](../deliveries/114-p2-near-pass/SCENARIOS.md)。未推送、未写 GitHub。
