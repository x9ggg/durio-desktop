# 票 94 历史分页用例偶发失败诊断

分支 `fix/86-flake-94-history`，起点评审修复分支 tip `e389755560afac61b390202084320ba1f19d8c18`。修复提交 `e97815f07`（只改测试夹具）。证据根：`/Users/nineofour/Durio-artifacts/p2-git-86/flake-94-history/`。行动日志见 [ACTIONS.md](ACTIONS.md)。

## 结论

纯夹具缺陷，不是产品缺陷。git 2.54.0（Apple Git-157）在命令写入后执行 `git maintenance run --auto`，默认脱离到后台。夹具连续 121 次 `commit --allow-empty`，松散对象越过约 100 的阈值后，后台维护进程开始重打包（几何重打包、cruft pack、multi-pack-index）。它与夹具紧接着的提交并发运行，删掉了最新提交的对象，HEAD 因此悬空：

- 下一次 `git commit` 时出现 → `fatal: could not parse HEAD`（`test_support/git.rs:55`）
- 提交循环结束后才出现 → libgit2 读取历史报 `object not found`（`history_tests.rs:129`）

产品读取如实报告了对象缺失，对象确实已经不在了（失败仓库的 `fsck`：`HEAD: invalid sha1 pointer`）。

修复：`GitFixture::command_at` 经 `GIT_CONFIG_COUNT` 传入 `maintenance.auto=false`，夹具驱动的每次 git 调用、每个仓库里都不再有脱离的并发写者。没有加重试或 sleep。

## 证据

| 实验 | 结果 | 原件 |
| --- | --- | --- |
| 纯 git（不经 Rust）：与夹具相同的 git 与环境，init＋121 次空提交＋fsck，8 并行 × 40 轮 | 默认配置：3/320 报 `could not parse HEAD`，另一组 1/320 提交成功但 fsck 发现 HEAD 对象丢失；`maintenance.autoDetach=false`（维护在前台同步运行）：0/320；`maintenance.auto=false`：0/320 | `git-only/RESULTS.txt`、`gitloop.sh` |
| Rust 用例单跑 30 次（修前，heavy.sh 下与 merger 的 `pnpm check` 同期） | 1/30 `could not parse HEAD` | `rust-solo-prefix-30*` |
| Rust 用例 8 进程并行 × 25 轮（修前二进制 sha256 `ac49d807…`） | **5/200 失败**：2 次 `could not parse HEAD`，3 次 `object not found`，两种现象都复现 | `rust-prefix-25x8*`、`para.sh` |
| 同一循环 × 50 轮（修后二进制 sha256 `d20b840f…`） | **0/400 失败** | `rust-postfix-50x8*` |
| 修复提交的正常完整 hook（heavy.sh） | `pnpm check` PASS：Rust 1258 passed／0 failed／26 既有 ignored，fixtures 145／145 | `commit-fix-hook.log`（sha256 `fc1edbd2…`） |

`autoDetach=false` 一组仍有 9 个仓库被打包却全部完好，说明丢对象的条件是维护与后续写入并发，而非维护本身。

## 范围与未做

- 只改测试夹具 `apps/desktop/src-tauri/src/test_support/git.rs`，没有改产品函数，因此不涉及 CRAP 与变异；`phase: "red"` 证据只适用于产品缺陷，本条按任务要求以修前／修后循环作证。
- 产品自己的 git 写入（`git_panel` 的提交、继续等）在用户仓库里运行，用户的 git 也会在其后触发同样的后台维护；那属于 git 自身行为，与在终端执行相同命令一致，本轮不改产品。
- run_manager 测试里由 Run 命令执行的 git（`run_manager/tests/git_effects.rs`）不经此夹具，写入对象很少、达不到阈值，未改。
