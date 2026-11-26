# 111：index 存在但不可读时，Git 读取失败的原因文字如实

ID: 111
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-26 用户接受）
Assignee: none
Blocked by: none
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-26 用户接受、本地 closed／completed 并合入 main；远端恢复并获授权后创建真实映射、同步实现／验收／关闭并回读）
Updated: 2026-11-26（用户接受，本地合入 main）

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其范围、领域契约、测试接缝与授权边界；编号为本地编号。本票是 101–107 原生界面验收后的跟进票，超出票 106 的验收范围，不影响 87–107 的接受与 P2「Git 操作面」行的结果。

**现象：** 对正常长度（638 字节）的 `.git/index` 执行 `chmod 000` 后，界面显示「Git 读取失败：failed to read index: '…/.git/index' no longer exists; class=Index (10)」。文件其实存在，只是没有读权限；外部 git 报的是 `index file open failed: Permission denied`。旧状态确实没有显示，问题只在原因文字。票 106 的评审修复 S2 只改写「短于最小长度」的情形，正常长度时保留 libgit2 的原因，所以这不算票 106 失败。

**来源：** [101–107 原生验收记录](../deliveries/p2-followups-101-107/native-20261120/README.md)「新观察」A 段第 1 条与票 106 抽查一行；证据在 `/Users/nineofour/Durio-artifacts/p2-followups-101-107/native-20261120/`：`seg-a/106-3-disk.txt`、`seg-a/ax/106-3-index-chmod000.tsv`。

## Acceptance criteria

- [x] index 文件存在但没有读权限时，原因文字不说文件不存在，并说明是无法读取。（自动化覆盖；2026-11-24 原生验收通过）
- [x] index 文件存在但内容过短时，diff、面板、冲突这几条读取路径的原因文字也不说文件不存在，与头部状态读取给出的原因一致。（自动化覆盖；2026-11-24 原生验收：头部原因通过，diff 与冲突两条路径界面到不了，未验证）
- [x] 票 106 的两条验收不回退：内容无效的 index 的原因文字如实；读取失败时不显示旧状态（票 41 Q9 场景 3）。（自动化覆盖；2026-11-24 原生验收通过）

## 裁定（2026-11-23）

用户 2026-11-23 回复「都按推荐」，批准协调者的推荐：开一张小票。协调者提交推荐时已标明这一条超出原始需求、可以不做。

本票只批准开票，未批准开始实施。

用户同日回复「106 那条也并进 111 的验收」：票 106 实现者备注①并入本票，即上面第二条验收。备注原文：只有头部状态读取路径（`git_read.rs` 的 `tree_status`）改写了原因；diff、面板、冲突读取各自调用 `repo.index()`，遇到过短的 index 仍会报「no longer exists」。

## Scope and verification

按 [docs/agents/testing.md](../../../docs/agents/testing.md)：行为变化先取得有效 RED，再做最小实现；复用既有用例与真实入口夹具。只改本票描述的现象，不顺手调整相邻行为。

## Comments

- 2026-11-23：按用户「都按推荐」新建。未认领、未实施；未推送、未写 GitHub。
- 2026-11-23：用户回复「106 那条也并进 111 的验收」。票 106 实现者备注①由「相邻未裁定项」改为本票第二条验收。仍只开票，未批准实施。
- 2026-11-24：用户回复「按推荐，先做 111 再做 110」，批准开始实施本票（先做本票）；此前「只批准开票，未批准开始实施」就本票解除。未授权推送与写 GitHub。
- 2026-11-24，实现（分支 `impl/111`，修复提交 `59ad18ce0`，基于 `9763698b4`）：`apps/desktop/src-tauri/src/git_read.rs` 的 `index_error` 先看 libgit2 错误是否为 `class=Index`，再按实际打开 index 文件的结果改写原因：打开报 `PermissionDenied` 时为「index 文件无法读取：'<路径>' 没有读权限」；能打开且短于 32 字节时仍为票 106 的「index 文件内容无效：'<路径>' 只有 <N> 字节，短于 Git index 的最小长度」；文件不存在、其它打开失败或长度正常时保留 libgit2 原文。改写规则只在 `index_error` 一处，由新增的 `read_index` 调用；`read_tree` 不再自己包一层。`read_index` 接在每条读取路径**第一次**打开 index 的地方：`git_read/nested.rs` 的 `with_gitlinks`（头部状态 `git_tree_status`、diff `git_diff`、放弃预览 `git_discard_preview` 都先经它）与 `git_read/conflicts.rs` 的 `unresolved`（`git_in_progress`）。index 打开失败后读取就此结束，所以 `diff.rs`、`panel.rs`、`conflicts.rs::read` 里后面的 `repo.index()` 不变（见变异）。`nested.rs:31` 因此被覆盖，它是 diff 与头部状态第一次读取 index 的地方。
  - 测试：新增 `git_read::tests::an_index_without_read_permission_is_reported_as_unreadable_instead_of_missing`（chmod 000，经 `tree_status`）；`git_read::diff_tests::a_short_index_gives_the_diff_the_same_reason_as_the_status_read`（经 `workspace_diff`，原因与 `tree_status` 的 `detail` 逐字相等）；`git_read::conflict_tests::a_short_index_gives_the_in_progress_read_the_same_reason_as_the_status_read`（真实合并冲突后经 `workspace_in_progress`，逐字相等）；`git_panel::tests::a_short_index_gives_the_discard_preview_the_status_read_reason`（经 `GitPanel::preview_discard`）。既有断言未改动。
  - 证据 `.scratch/checks/111/`（计划在 `plans/`）：RED `red/`（前三条 TEST_FAILED：chmod 000 报「no longer exists」；diff 与进行中读取报「no longer exists」，而头部状态是「只有 17 字节…」）；修前回归 `regression-before/`（放弃预览用例与票 106 的 5 条 index 用例修前即通过；放弃预览先读头部状态，修前就给出同一原因，所以这一条不算 RED）；GREEN `green/`、`green-final/`、`green-formatted/`（10 条通过；最后一份在 rustfmt 之后）。
  - 变异（基线 `green-formatted/`，`fmt-mutant-*-report.json`，全部 KILLED）：`PermissionDenied`→`NotFound` 被 chmod 000 用例杀死；`<`→`<=` 被 `only_an_index_shorter_than_the_minimum_length_is_reported_as_too_short` 杀死；`class !=`→`==` 与去掉 `read_index` 的 `map_err` 各被 6 条用例杀死；`nested.rs` 改回 `repo.index()` 被头部、diff、放弃预览、进行中读取 6 条用例杀死；`unresolved` 改回 `repo.index()` 被进行中读取用例杀死。早先把 `diff.rs:136`、`panel.rs:169`、`conflicts.rs:13` 也接到 `read_index` 时，这三处变异都 SURVIVED（`mutant-{diff,panel,conflicts-read}-site-report.json`：它们从来不是第一次打开），因此已还原为 `repo.index()`。`mutant-*`、`final-mutant-*` 是还原或 rustfmt 之前的同类记录。
  - 度量：crapper（`metrics/crapper-rs-final.txt`，覆盖取自 `cargo llvm-cov` 只跑 `git_read::` 与放弃预览用例，`metrics/llvm-cov.txt`）：`index_error` CC 5、覆盖 92.9%、CRAP 5.0；`read_index` 1.0；`with_gitlinks` 6.0；`unresolved` 3.0；`read_tree` 4.0。全量覆盖运行（`metrics/crapper-rs.txt`）因无关的计时用例失败、没有产出 lcov，不作结论。提交 hook 的完整 `pnpm check` exit 0（desktop Node 573、gateway 48、fixtures 145；Rust 1273 通过／0 失败／26 ignored，其中主 crate 1141／22 ignored），日志 `commit/pre-commit-pnpm-check.log`；第一次提交尝试因 `nested.rs` 未过 rustfmt 被拒，日志 `commit-attempt-1-rustfmt-fail/`。
  - 备注：①只有 `PermissionDenied` 改写为「无法读取」；EIO 等其它打开失败保留 libgit2 原文。②`diff.rs`、`panel.rs`、`conflicts.rs::read` 后面的 `repo.index()` 仍是直接调用，以后如果调整调用顺序，它们可能变成第一次打开。③一次读取中，第一次打开之后 index 才被换掉（libgit2 在 `statuses` 刷新时报同样的文字）这种情形，原先 `read_tree` 的整层包装会改写，现在不再改写；没有用例覆盖，未处理。④以 root 运行时 chmod 000 挡不住读取，chmod 用例沿用既有写法，没有加环境探测。
  - 未验证：没有启动应用，也没有做原生界面复验。界面最终显示的文字（「Git 读取失败：…」等前缀）靠阅读代码核对。未推送、未写 GitHub；State、Status、验收框未改。
- 2026-11-24：协调者核对实现。产品改动在 `git_read.rs`（`index_error` 按实际打开结果判定没有读权限，新增 `read_index`）、`git_read/nested.rs` 与 `git_read/conflicts.rs`（两处第一次打开 index 的地方改用 `read_index`），与实现记录一致；从提交 hook 日志重新计数：Rust 1273 通过／0 失败／26 ignored，desktop 573、gateway 48、fixtures 145，日志 sha256 `4adad0889d566f8e7abd6e158b4ccc21c89ff48da1f049ab1ce27967c717a896`；6 个 `fmt-mutant-*-report.json` 都是 KILLED。接受的取舍：改写规则只接在每条路径第一次打开 index 的两处，其余三处仍直接 `repo.index()`，靠各路径的用例守住；一次读取中途 index 才被换成坏文件的情况不再改写原因（原先 `read_tree` 的整体包装会改写），没有用例覆盖。只有没有读权限被改写，其它打开失败仍是 libgit2 的原文。State 记为已实现，待用户接受；未推送、未写 GitHub。
- 2026-11-24：在 `impl/110`（`18e870f93`，含本票）的开发构建上做了原生界面验收，记录见[原生验收记录](../deliveries/p2-followups-110-111/native-20261124/README.md)。A-1 通过：`chmod 000` 后显示「Git 读取失败：index 文件无法读取：'…/.git/index' 没有读权限; class=Index (10)」，不出现「no longer exists」，旧状态不显示，恢复后状态回来。A-2 头部原因通过；diff 与冲突两条读取路径未验证：头部读取失败时界面不显示这两个区域，也不发起对应读取，原生到不了，只有自动测试覆盖。A-3 通过。
- 2026-11-26 用户在提问框中选择：接受本票。diff 与冲突两条读取路径的原生未验证照原样保留。

## Acceptance and main integration record（2026-11-26）

2026-11-26 用户在提问框中选择「接受并并入 main」，批准协调者的推荐：接受本票，并授权本地合入 `main`。`main` 从 `9763698b4` 以 `git merge --ff-only` 快进到 `impl/110` 的 `3f2d98606`，无冲突；`impl/110` 同时包含票 111。产品文件与通过提交 hook 完整 `pnpm check` 的 `84964d041` 相同，复用该次检查，[合入回读](../deliveries/p2-followups-110-111/main-merge.json)。原生界面验收见 [native-20261124](../deliveries/p2-followups-110-111/native-20261124/README.md)，其中未验证的条目与限制照原样保留。未推送、未写 GitHub。
