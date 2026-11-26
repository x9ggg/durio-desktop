# 122：同一仓库的两个 worktree 作为两个 Workspace

ID: 122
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

**What to build:** 用户把同一仓库的主工作树和一个 linked worktree 分别作为两个 Workspace 打开，两边的 Run 各自写入；durio 如实反映共享 refs 的变化，不假装两边隔离，宿主的 Git 路径也不执行仓库配置的程序。

**Blocked by:** None（可立即开始）。

## Acceptance criteria

- [ ] 主工作树与一个不嵌套的 linked worktree 作为两个 Workspace，两边各有一个写入 Run 时可以同时写入，不因属于同一仓库而互斥。
- [ ] 一边提交或改变分支后，另一边的 Git 面板如实显示共享分支引用的变化；另一边自己的 HEAD 未变时，恢复前检查不误报差异。
- [ ] 共享 Git 目录里配置的 hooks、filters 与 fsmonitor，在宿主的 Git 读取、批次的基线扫描阶段与恢复路径上都不被执行。
- [ ] linked worktree 放在主工作树目录之内时，按既有的嵌套 Workspace 规则共享写入归属，不回退。

## Scope and verification

不做多 Workspace 的界面（票 22）。

验证沿用[父规格的 Testing Decisions](114-p2-near-pass-rows.md#testing-decisions)：两边同时写入用接缝 ②，其余用 ①；复用票 86 的真实仓库夹具（含 linked worktree 与带 hook 的仓库），配置程序是否执行用标记文件判断。实施时先核实两个不嵌套的 Workspace 指向同一 Repository 时，写入归属确实互不排斥。领域依据：[票 09](09-file-git-recovery.md#answer) `09:109,110,141`。本票通过只证明本切片，不自动宣告 P2「Git 能力与恢复」行通过。

## Comments

- 2026-11-26，实现（分支 `impl/122`，基于 `int/p2-near-pass-114` 的 `94616c447`）：**没有改产品代码**，只补了测试证据。先核实了规格里的事实：写入归属只按 Workspace 根目录的真实路径和目录身份判断（`write_lease.rs` 的 `WriteScope::overlaps`；Run 的归属在 `run_manager.rs` 按 `accepted.workspace_root` 建立，恢复和面板切换也一样）。它不看 Repository，所以两个不嵌套的 worktree 写入互不排斥；嵌套的 worktree 因为路径包含而共享归属。恢复前检查 `restore/git_precheck.rs` 只比较本 worktree 的 HEAD（`git_read::capture_head` 经 libgit2 打开的是 worktree 自己的 HEAD）。宿主读取、基线扫描里的 `capture_head` 和恢复路径都不调用 `git` 可执行文件。四条验收在现有实现上都已满足，新用例第一次运行就通过，所以没有 RED；用例能区分缺陷，靠下面的变异证明。
  - 测试（新增 5 条，都放在本票自己的测试模块里，共享夹具没有改动，只在 `run_manager/tests.rs`、`restore/tests.rs`、`git_read.rs` 各加了一行 `mod`）：
    - 验收 1（接缝 ②）：`run_manager::tests::linked_worktrees::runs_in_the_main_worktree_and_a_linked_worktree_of_one_repository_write_at_the_same_time`（`run_manager/tests/linked_worktrees.rs:15`）。用真实 Gateway、Pi、假上游和执行监督器。主工作树的 Run 写入后停在文件闸门上，期间不嵌套的 linked worktree 里的 Run 完成写入，结束时主工作树的 Run 仍在 Running。两边批次只含各自写入的文件。
    - 验收 2（接缝 ①）：`git_read::linked_worktree_tests::the_linked_worktree_panel_shows_shared_branch_changes_made_in_the_main_worktree`（`git_read/linked_worktree_tests.rs:19`）。主工作树提交，再切到新分支 `fresh`。linked worktree 的 BranchPicker 列出 `fresh`，并显示它被主工作树占用；`main` 不再显示占用，可以选择；自己的 HEAD 仍是 `linked`；主工作树的新提交可以从 linked worktree 的历史读到。另一条 `restore::tests::linked_worktree::commits_and_branch_changes_in_the_main_worktree_leave_the_linked_restore_precheck_unchanged`（`restore/tests/linked_worktree.rs:32`）：主工作树提交、切分支、`branch -f main` 之后，linked worktree 的批次恢复前检查为 `Unchanged`，恢复成功，linked 的 index 和主工作树文件都不变。对照：linked 自己提交之后，检查变为 `Changed{head_changed: true}`。
    - 验收 3（接缝 ①）：`restore::tests::linked_worktree::programs_configured_in_the_shared_git_directory_never_run_for_the_baseline_host_reads_or_restore`（`restore/tests/linked_worktree.rs:86`）。在共享 Git 目录（主工作树的 `.git/config`）里配置 `core.fsmonitor`、`filter.sentinel.{clean,smudge,process}`、`credential.helper`、`core.hooksPath`，并在 hooksPath 和 `.git/hooks` 里各放 4 个 hook，`.gitattributes` 让被改动的文件走这个 filter。依次执行基线扫描（`open_batch`）、宿主读取（`tree_status`、`capture_head`、`observe`／`effects`）、批次收束、恢复前检查和整批恢复，之后标记文件都不存在。阳性对照：同一配置下，系统 `git status` 会生成标记文件。
    - 验收 4（接缝 ①）：`git_read::linked_worktree_tests::a_linked_worktree_inside_the_main_worktree_shares_its_write_ownership`（`git_read/linked_worktree_tests.rs:71`）。经 Workbench 真实登记主工作树、一个放在它里面的 linked worktree 和一个放在外面的 linked worktree，用核心库里登记的根目录和身份建立 `WriteScope`。主工作树持有归属时，里面那个等待，外面那个立即取得；主工作树释放后，里面那个取得。
  - 登记的既有用例：主工作树上的 hook、filter、fsmonitor 不执行，见 `git_read::tests::reports_workspace_scoped_changes_and_does_not_execute_repository_programs`（`git_read/tests.rs:228`）、`git_read::diff_tests::diffs_read_the_actual_head_index_and_worktree_versions_without_running_repository_programs`（`git_read/diff_tests.rs:23`）、`git_read::history_tests::history_files_are_scoped_to_the_workspace_and_never_run_repository_programs`（`git_read/history_tests.rs:239`）。嵌套规则见 `write_lease::tests::nested_workspaces_and_one_directory_registered_twice_share_one_write_ownership`（`write_lease/tests.rs:42`）、`separate_directories_are_written_at_the_same_time`（`:73`）。linked worktree 的识别和占用见 `git_read::branch_tests::branch_picker_lists_local_remote_and_other_worktree_occupancy`。
  - 证据 `.scratch/checks/122/`（计划和变异脚本在 `plans/`）：GREEN `green/`，PASS，5 条新用例连同 4 条名称相近的既有用例都通过。
  - 变异（基线 `green/`，`m*-report.json`，全部 KILLED，`killedBy` 都是各自对应的目标用例）：m1 `overlaps` 不再看路径包含，被验收 4 的用例杀死；m2 `overlaps` 恒为 true，即「同一仓库只许一个写入者」，被验收 1 的接缝 ② 用例杀死（诊断为 `run did not finish`）；m3 `capture_head` 改为读共享 Git 目录的 HEAD，被恢复前检查用例杀死；m4 BranchPicker 去掉主工作树的占用，被面板用例杀死；m5 基线扫描前调用一次系统 `git status`，被标记文件用例杀死。每个变异跑完都还原，并用 `git diff --quiet` 核对过。
  - 度量：没有改动产品函数，CRAP 不适用。
  - 备注：①「另一边的 Git 面板如实显示」按 BranchPicker 的分支列表、占用和 HEAD，以及历史按 sha 读取来验证。分支列表本身不带提交 sha，面板没有地方直接显示「分支指向哪个提交」，所以「分支前移」这一点只能间接证明（新提交从另一边可读）。②验收 3 的宿主读取在 linked worktree 上只覆盖 `tree_status`、`capture_head`、`observe`／`effects`；diff 和历史的「不执行」证据仍来自主工作树上的既有用例，没有在 linked worktree 上重做。libgit2 读取的是同一份共享配置，所以判断风险低。
  - 未验证：没有启动应用，也没有做原生界面验收（不归本票实现者）。未推送、未写 GitHub；State、Status、验收框都没改。
- 2026-11-26，合并（merger）：以 `git merge --no-ff` 把 `impl/122` 的 `2ae885a8c` 并入 `int/p2-near-pass-114`，合并提交 `ce4450c55`，无冲突。合并结果的产品文件（`.scratch/` 与 `docs` 之外）与 `impl/122` HEAD 完全相同（`git diff --stat ce4450c55 2ae885a8c -- . ':!.scratch' ':!docs'` 为空），因此复用实现者提交 hook 的 `pnpm check`，未重跑：日志 `~/Durio-artifacts/p2-122/pre-commit-pnpm-check.log` 末行 `"status":"PASS"`、`"exitCode":0`。删除 worktree `.claude/worktrees/impl-122`，分支 `impl/122` 保留。State、Status、验收框未改；未推送、未写 GitHub。
- 2026-11-26，评审修复（durio-fix-114，分支 `impl/114-review-fix`，起点 `int/p2-near-pass-114` 的 `e09759a49`；评审报告 `~/Durio-artifacts/p2-114-int/review/code-review.md`）：
  - S8（`d2db8ddcc`）：`programs_configured_in_the_shared_git_directory_never_run_for_the_baseline_host_reads_or_restore` 不再丢弃 `tree_status` 的结果，要求 `Ready` 且看得到 Agent 的改动。`.scratch/checks/114-review-fix/S8/green`；变异 `tree_status` 恒返回 `Failed` KILLED（`S8/mutant-read-fails-report.json`）。
  - 度量见 `.scratch/checks/114-review-fix/metrics/README.md`。未推送、未写 GitHub；State、Status、验收框未改。
- 2026-11-26，协调者：已并入 `int/p2-near-pass-114`，评审修复也已并入。State 记为「已实现，待用户接受」。原生验收没有做：会话里没有界面驱动，用户裁定记为未验证。待确认的现状与评审裁定汇总在[规格 114 的 Comments](114-p2-near-pass-rows.md#comments)。未推送、未写 GitHub。
- 2026-11-26 用户回复「接受」：接受本票；原生验收未验证照原样保留。`main` 从 `1cd08564e` 以 `git merge --ff-only` 快进到 `int/p2-near-pass-114` 的 `ee52a74dc`，[合入回读](../deliveries/114-p2-near-pass/main-merge.json)；场景索引见 [SCENARIOS](../deliveries/114-p2-near-pass/SCENARIOS.md)。未推送、未写 GitHub。
