# 121：既有 Git 项目里拒绝与恢复改动

ID: 121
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
Sync: pending（2026-11-26 用户接受、本地 closed／completed 并合入 main；2026-11-26～27 原生验收补做，2026-11-27 记录；远端恢复并获授权后创建真实映射、同步实现／评审修复／关闭／原生验收并回读）
Updated: 2026-11-27（原生验收补做记录）

父规格：[114：P2 近通过行收尾](114-p2-near-pass-rows.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 用户在一个已有未提交修改、未跟踪文件和已暂存内容的 Git 项目里让 Agent 工作，之后拒绝或恢复 Run 的改动时，自己原有的内容、index 和 HEAD 都原样保留。

**Blocked by:** None（可立即开始）。

## Acceptance criteria

- [ ] 经真实 Run 入口：Run 之前项目里有未提交修改、未跟踪文件，以及与工作区不同的已暂存内容；Run 写入后拒绝整个改动批次，Run 写入的内容回到基线，用户原有的三类内容原样保留。
- [ ] 同样的前提下按代码检查点恢复，结果同上。
- [ ] 两种情形下 index 字节不变，HEAD 与分支引用不变，工作区 diff 与暂存 diff 分别显示且不变。
- [ ] 一条输入影响多个执行批次时，记录实际建立的基线与批次，不在消息到达时伪造恢复点。

## Scope and verification

本行的「检查点」只指改动批次自动建立的代码检查点，不含手动检查点。

验证沿用[父规格的 Testing Decisions](114-p2-near-pass-rows.md#testing-decisions)：接缝 ②（真实 Gateway、Pi SDK、宿主中继、本机假上游与真实执行监督器），复用票 86 的真实仓库夹具摆出起始状态；一条输入多批次可用 ①②。中样本（本仓库固定提交的本地克隆）上的原生验收由协调者完成。领域依据：[票 09](09-file-git-recovery.md#answer) `09:105,140` 与验收场景表、[票 23](23-quality-and-acceptance.md#answer)。本票通过只证明本切片，不自动宣告 P2「既有项目改动保护」行或「Git 能力与恢复」行通过。

## Comments

- 2026-11-26，实现（分支 `impl/121`，基于 `94616c447`）：只补证据，没有改产品代码。核实结果：恢复路径（`restore.rs`）不调用任何 Git 操作，`git_precheck` 是单独的预检接口，恢复时不经过它；批次只在 `RunManager::write_batch` 取得写入归属后、首次受管写入前由 `open_batch` 登记并捕获基线，受理与排队时都不建批次；产品里没有「追加指示」入口，一条输入就是一个 Run，一个 Run 在结束前沿用同一个批次。新增测试模块 `apps/desktop/src-tauri/src/run_manager/tests/existing_project.rs`（只在 `tests.rs` 加了一行 `mod existing_project;`，没有动共享夹具与假上游），复用票 86 的 `GitFixture` 与 `git_effects::repository`。
  - 测试（接缝 ②：真实 Gateway、Pi SDK、宿主中继、假上游、真实执行监督器；拒绝与恢复经 `Restore::restore`，与界面 `restore_changes` 是同一入口）：
    - `rejecting_the_whole_batch_in_an_existing_git_project_leaves_the_users_content_index_and_head`：起始状态是已提交的仓库，加上未暂存修改 `tracked.txt`、暂存后工作区又改过的 `staged.txt`（暂存 diff 与工作区 diff 都非空且不同）、未跟踪的 `untracked.txt`；Run 用 shell 改写前两个文件，删除未跟踪文件，重命名 `clean.txt`，并新建一个文件；Run 结束时 index 字节不变；整批拒绝后，工作区全部文件字节、`.git/index` 原字节、`.git/HEAD`、`rev-parse HEAD`、`for-each-ref`、`git diff`、`git diff --cached` 都与 Run 之前逐项相等。
    - `restoring_each_file_from_the_code_checkpoint_leaves_the_users_content_index_and_head`：前提相同，按代码检查点逐文件恢复批次中的每一项，结果同上。
    - `an_input_queued_behind_another_writer_has_no_restore_point_until_its_batch_is_really_opened`：一条输入有三个命令，排在另一个 Run 的写入归属之后。受理时、第一个命令排队等归属时都没有批次；排队期间用户改了 `notes.txt`；取得归属后只建立一个批次，三个命令都归入它，基线里是排队期间用户改过的内容和前一个 Run 留下的文件；整批拒绝后用户的修改保留，前一个 Run 的结果不动。
  - 证据 `.scratch/checks/121/`（计划在 `plans/`）：GREEN `green/`、`green-formatted/`（rustfmt 之后，3/3 通过）。没有 RED：三条验收开始前就已满足，第一次运行即通过，按 testing.md 不当作 RED，改用变异证明用例能失败。
  - 变异（基线 `green/`，`mutant-*-report.json`，全部 KILLED）：`skip-remove`（恢复时跳过删除 Run 新建的文件）被三条用例杀死，诊断是「写入后读回的版本不是基线版本」；`restage`（恢复后用 libgit2 `add_all` 并写回 index，模拟隐式暂存）被拒绝与逐文件恢复两条用例的 index／暂存 diff 断言杀死；`queued-batch`（`write_batch` 在等写入归属之前先登记批次）被排队用例杀死。
  - 度量：没有改产品函数，所以不涉及 CRAP。
  - 已有相关证据（不重写）：`run_manager::tests::turns`（解决合并冲突的 Run 被拒绝后，未合并 index 字节不变）；`restore::tests::git_capture`（模块级证据：index 字节不变）。
  - 备注：①按代码检查点恢复，理解为逐文件恢复（`AcceptScope::File`），用来和整批拒绝（`AcceptScope::Batch`）区分；界面上「拒绝改动」本来就等于按检查点恢复（`restoreView.ts:1`），两者底层是同一机制。②票 09「一个 Run 多个追加 Turn」所说的「一条输入跨多个批次」，现在的产品做不出来，因为没有追加指示入口。本票证明的是：受理或排队不建立恢复点，批次和基线在实际取得写入归属时才建立，一条输入里的多个命令归入它实际建立的那一个批次。真正跨批次的情形要等追加指示实现之后再补，需要协调者裁定。③没有做「每个命令各开一个批次」的变异：现在的写入槽会等自己持有的归属，那样改会死锁，结果是超时，构不成有效变异。
  - 未验证：中样本上的原生验收（归协调者）；没有跑真实模型。State、Status 与验收框都没有改；没有推送，也没有写 GitHub。
- 2026-11-26，合并（merger）：以 `git merge --no-ff` 把 `impl/121` 的 `8cb890105`（含 `52374bfe6`、`7dbf96e62`，以及实现者先并入的 `36b1f0e6f`）并入 `int/p2-near-pass-114`，合并提交 `f15f5a89d`，无冲突。合并结果与 `impl/121` HEAD 的树完全相同（`git diff --stat f15f5a89d 8cb890105` 为空）。但实现者 hook 的 `pnpm check` 日志（`.scratch/checks/121/commit/pre-commit-pnpm-check.log`）只对应 `52374bfe6`，不含 122 的改动，`8cb890105` 也没有检查记录，所以没有复用，而是经 `scripts/agent-checks/heavy.sh pnpm check` 在 `f15f5a89d` 上重跑：exit 0，23 组 `test result: ok`，没有 FAILED，日志 `~/Durio-artifacts/p2-114-int/121-merge-f15f5a89d-pnpm-check.log`。删除 worktree `.claude/worktrees/impl-121`，分支 `impl/121` 保留。State、Status、验收框未改；未推送、未写 GitHub。
- 2026-11-26，评审修复（durio-fix-114，分支 `impl/114-review-fix`，起点 `int/p2-near-pass-114` 的 `e09759a49`；评审报告 `~/Durio-artifacts/p2-114-int/review/code-review.md`）：
  - S7（`d32e8b4f9`）：新增 `run_manager::tests::existing_project::one_input_opens_another_batch_after_its_first_baseline_was_incomplete`，假上游新链 `baseline-gap-then-write`：第一条写命令因 `.env` 含合成密钥基线不完整（批次 Blocked、基线照实登记、命令 NotStarted），测试删掉 `.env` 后放行第二条提出，同一 Run 再开一个基线完整的批次，基线是那一刻的磁盘。产品行为原本正确，没有 RED；`.scratch/checks/114-review-fix/S7/green`，变异「基线不完整后不释放写入归属」KILLED（`S7/mutant-keep-ownership-report.json`）。追加 Turn（D3）维持现状。第一次提交的 pre-commit 因无关用例 `a_server_is_kept_once_and_only_while_its_run_still_runs` 的随机端口被别的进程占用而失败（`.scratch/checks/114-review-fix/commit/s7-1-FAILED-port-in-use.log`），重跑通过。
  - 度量见 `.scratch/checks/114-review-fix/metrics/README.md`。未推送、未写 GitHub；State、Status、验收框未改。
- 2026-11-26，协调者：已并入 `int/p2-near-pass-114`，评审修复也已并入。State 记为「已实现，待用户接受」。原生验收没有做：会话里没有界面驱动，用户裁定记为未验证。待确认的现状与评审裁定汇总在[规格 114 的 Comments](114-p2-near-pass-rows.md#comments)。未推送、未写 GitHub。
- 2026-11-26 用户回复「接受」：接受本票；原生验收未验证照原样保留。`main` 从 `1cd08564e` 以 `git merge --ff-only` 快进到 `int/p2-near-pass-114` 的 `ee52a74dc`，[合入回读](../deliveries/114-p2-near-pass/main-merge.json)；场景索引见 [SCENARIOS](../deliveries/114-p2-near-pass/SCENARIOS.md)。未推送、未写 GitHub。
- 2026-11-27，原生验收（2026-11-26 补做）：中样本是本仓库 `f0c3fe356` 的 `git clone --local`（44,898 个跟踪文件）。整批拒绝与按代码检查点逐文件恢复两种情形下，用户的三类内容逐字节不变，HEAD 与分支引用不变，工作区 diff 与暂存 diff 分开显示且与磁盘一致，通过。**`.git/index` 字节两次都变了，记为存疑**：条目不变，只有一个文件的 stat 缓存被刷新；情形 1 可能受执行者自己 `git status` 干扰，情形 2 已排除（`GIT_OPTIONAL_LOCKS=0`，另开 `index-watch.sh`），写入者仍未确定。另外整批拒绝后 Git 面板两分钟以上不自动刷新，手动「刷新 Git」后才正确；这一项超出本票验收条目。2026-11-27 用户选择推荐项：两项一起开诊断票 [124](124-index-writer-and-git-panel-refresh-after-restore.md)；P2「既有项目改动保护」行维持「通过」，备注「index 字节存疑，见票 124」。本票保持 closed，Resolution 不改。记录见[规格 114 原生验收](../deliveries/114-p2-near-pass/native-20261126/README.md)，证据 `/Users/nineofour/Durio-artifacts/native-113-114/114b/`（`state-*/`、`index-watch-c1b.log`、`index-copy-1795721983.bin`、`ax/c1-*`、`ax/c1b-*`、`shots/c1-*`）。未推送、未写 GitHub。
