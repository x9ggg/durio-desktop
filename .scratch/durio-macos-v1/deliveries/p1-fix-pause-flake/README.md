# 暂停用例偶发失败：回归诊断与修复

P1 剩余票授权内的相关回归修复，无票号。分支 `codex/p1-fix-pause-flake`，基线 `7767e7fd`（集成分支，含 57、58、60）。修复提交 `9a519748`。

## 结论

**根因在测试支撑，不在产品代码，也不是 58、60 引入的。** 这个用例的步骤是：继续核对失败，再次继续，然后批准。批准之后宿主为这次命令拉起执行监督器，监督器没能启动。按设计，命令记为 NotStarted，模型收到「执行监督器不可用，命令未执行」后正常回复，Run 结束为 Completed，`written.log` 不存在。这正是首次失败看到的现象。产品在这里的行为符合规格：暂停保持与继续都正确，写入没有被跳过却报完成，继续之后的写入与 Run 结束之间也没有竞态。

监督器启动失败的来源是 `test_support::supervisor_program()`。每个测试进程在第一次用到监督器时执行一次 `cargo build -p durio-supervisor`，以子进程运行夹具的用例也不例外：`replay::an_accepted_submission_survives_a_forced_exit_of_the_host` 和 `a_fake_gateway_does_not_outlive_a_killed_test_process`（`KilledChild`）的子进程同样会构建。即使不需要重编，`cargo build` 也会删除 `target/debug/durio-supervisor` 再重新复制一份（实测 inode 改变，链接数为 1）。父进程里此时正在启动监督器的用例可能遇到三种情况：

1. 文件不存在，报 ENOENT。
2. 文件只复制了一半，内核在握手前以 SIGKILL 结束进程。
3. 文件完整，但这是新文件的第一次 exec。macOS 会先检查新的可执行文件：空闲时约 0.3 s（第二次 exec 约 0.01 s），负载下最长测到 2.8 s。并发和负载会把这段时间推过 `HANDSHAKE_TIMEOUT`（5 s）。

首次失败的现场与此吻合：

- 机器负载约 5–10，另一票在跑变异，系统持续在检查新构建的二进制。
- 失败用例运行期间，replay 的子进程用例正好并发，它在失败用例之后 6 行完成。
- 失败输出里只有隔离自检那一次的「监督器收束」行，没有本 Run 的监督器行。不过，监督器正常启动的成功运行中，也有 15% 的这一行打印在 `finished()` 返回之后，见 `repro/log-order-probe-8x5/`。所以这一点只是旁证。

**原始失败没有逐字节复现**：自然条件下复现率很低，见下表。根因由三方面支撑：这一机制能精确产生同一现象；它在负载下确实导致监督器启动失败；修复后这个来源消失。

关于集成分支 `c93ac4d3`：它含 59，`not_running` 增加了用户停止。这条改动与根因无关，与修复也无关。59 没有新增以子进程运行测试的位置。`git merge-tree HEAD c93ac4d3` 无冲突。

首次失败原文：`.scratch/durio-macos-v1/deliveries/60-turn-context-snapshots/checks/merge-1/cargo-desktop-run-1-failed-first.txt`（pause.rs:443，`left: None`）。

## 复现与对比

| 条件 | 路径（相对 `repro/`） | 结果 |
| --- | --- | --- |
| 单用例 16 进程 × 20 轮，不重复构建（`CARGO=/usr/bin/true`），负载 12–35 | `before-single-16x20-no-rebuild/` | 0/320 |
| 整包 3 进程 × 8 轮，不重复构建，负载 77–133 | `before-full-3x8-no-rebuild/` | 0/24（无任何失败） |
| 单用例 12 进程 × 15 轮，每个进程各自 `cargo build`（跨进程替换） | `before-single-12x15-each-process-builds/` | 2/180，都在夹具的隔离自检失败（ENOENT 1 次、握手前 SIGKILL 1 次） |
| 机制放大：按 cargo 的方式反复「删除再复制」监督器，同时跑本用例 4 × 10 | `mechanism-replaced-binary-4x10/` | 8/40 **精确复现现象**（Completed、未写入；ToolCall NotStarted：「握手前退出（SIGKILL）」6 次、ENOENT 2 次）；另有 15 次失败在夹具阶段 |
| 同进程自然触发：本用例与两个子进程用例同跑（真实 cargo），60 轮；负载下另跑 40 轮 | `before-inprocess-children-60/`、`before-inprocess-children-40-under-load/` | 0/60、0/40 |
| 负载进程与上一行的子进程构建共用同一个监督器文件 | `before-full-3x12-load-while-children-rebuild/` | 子进程构建期间（第 1–5 轮）有 4 次监督器启动失败：**「5s 内未完成握手」3 次**、SIGKILL 1 次；第 6–12 轮没有子进程构建，没有这类失败 |
| 新文件首次 exec 耗时 | `first-exec-idle.txt`、`first-exec-under-load.txt` | 空闲 0.28–0.44 s，第二次 0.01 s；负载 6–65 时最长 2.8 s |
| 整包运行中监督器文件被替换的次数（真实 cargo，各 3 轮） | `before-binary-replacements-full-3/`、`after-binary-replacements-full-3/` | 修复前每轮 3 次（开始时 1 次，运行到第 5 s 和第 15 s 时各 1 次，此时数百个用例正在启动监督器）；**修复后每轮 1 次**（只在开始时，所有用例都还在等 `Once`） |
| 整包 12 轮（真实 cargo），另一份隔离副本整包并发造负载（约 100） | `before-ab-full-12-isolated-load/`、`after-ab-full-12-isolated-load/` | 监督器启动失败：修复前 0/12，修复后 0/12。负载进程 0/26 对 0/26 |

本机此前也出现过同一机制：`deliveries/57-scoped-approvals/checks/red-host/stdout.txt` 中有一条「执行监督器不可用，命令未执行：执行监督器 5s 内未完成握手」。那次是 RED 运行，失败原因因此被掩盖。

最后一行的前后对比在自然条件下都是 0，不能单独证明修复有效。修复的有效性由两项证据给出：确定性的 RED／GREEN 用例，以及「运行中途被替换」由每轮 2 次降为 0。

## 改动（`9a519748`）

- `apps/desktop/src-tauri/src/test_support.rs`
  - 新增 `child_test(test)`：父进程先完成构建，再把监督器路径经 `DURIO_TEST_SUPERVISOR` 交给子测试进程。路径本身就是环境变量的值，所以构建这一步不能省略。
  - `supervisor_program()` 在子进程里直接返回这个路径，不再构建。
  - `KilledChild::run` 改用 `child_test`。
- `run_manager/tests/replay.rs`：replay 的子进程改用 `child_test`。
- `run_manager/tests.rs`：新增 `a_child_test_process_leaves_the_supervisor_binary_of_its_parent_in_place`，复用已有子进程夹具 `fake_gateway_fixture_then_killed_test_process`，断言父进程使用的监督器文件 inode 不变。
- `run_manager/tests/pause.rs`：最后一条断言失败时打印 ToolCall，便于诊断。断言本身没有放宽，也没有改等待方式。

产品代码没有改动。未新增迁移，也未改协议。

## 检查与 TDD 记录

- RED：`checks/red-1/`，TEST_FAILED，`target/debug/durio-supervisor was replaced`（inode 203071098 → 203071110）。测试先写，修复后写。
- GREEN：`checks/green-1/`，PASS。
- 手工变异（mutator 在改动行上扫描到 0 个变异点，`--scan`）：
  - `checks/compare-no-early-return-report.json`：子进程忽略传来的路径、照常构建，KILLED。
  - `checks/compare-no-env-report.json`：`child_test` 不传路径，KILLED。
  - 两者都由新用例杀死，源码已还原并核对 sha256。
  - replay 一侧的改动没有单独的变异记录，由「整包中途替换次数 2 → 0」覆盖。
- crapper：`checks/crapper-rust.txt`，llvm-cov 全包 464 通过。`supervisor_program` CC 2／96%／2.0，`child_test` 1／100%／1.0，`KilledChild::run` 1／95%／1.0，均低于 10。`report_and_die` 在父进程里是 0% 覆盖（它只在子进程中运行），属于既有情况，CRAP 6.0。
- dryer：`checks/dryer.txt`，无重复。
- pre-commit（`pnpm check`，输入为提交 `9a519748` 的暂存树）：`checks/pre-commit-9a519748.txt`，PASS，desktop 464 通过。

## 偏差、首次失败与剩余风险

- 原始失败本身没有复现，根因结论是机制推断，不是同一现场的直接观测。修复后，同进程内唯一的中途替换来源已去掉。
- 修复覆盖的是**同一个测试进程**的子进程。两个独立的测试进程在同一个 `target/` 里并发运行时（例如同一 worktree 里 `pnpm check` 与 `cargo test` 同时跑，或本诊断中多进程并发跑 `cargo test`），后启动者在开始时的 `cargo build` 仍会替换前者正在使用的文件。这是使用约束，本次没有处理。
- 另一个与本问题无关的偶发失败：`run_manager::tests::when_the_host_cannot_record_run_status_it_shows_the_gap_and_stops_the_run`，在 tests.rs:1171 断言 probe 文件内容。负载约 100 时，修复前对比中失败 4/12、负载进程 1/26，`before-full-3x12-*` 中也出现过。修复后的 12 轮中为 0。疑似测试只核对 `probe.exists()` 就去读，假 Gateway 的 `writeFileSync` 可能还没写完。本次没有调查，交协调者判断是否开票。同批负载下另有 `a_trace_gap_asks_the_gateway_to_stop_the_run`（200 对 503）、`a_repeated_request_for_a_call_still_in_progress…` 等各 1–2 次失败，都只在负载 100 以上出现，同样未调查。
- 脚本在 `scripts/`：`rep.sh`、`full.sh`、`exp2.sh`、`exp3.sh`、`order.sh`、`ab.sh`、`firstexec.py`、`inode-watch.py`。脚本内写的是本次 scratchpad 路径。诊断用的临时探针（打印 ToolCall 与 `finished()` 返回时刻）没有提交。
- 建议：**不需要重开票 58 或 60**。

整合（merge-1）：合并提交 `0b2ea416` 把集成分支 `c93ac4d3`（含 59 的 `4711f51a` 与 60 原生补证）并入本分支，无文本冲突；59 没有新增以子进程运行测试的入口，无需再改走 `child_test`。合并树 `cargo test -p durio-desktop` 491 通过、13 忽略，`test_support` 相关 3 例通过；pre-commit（`pnpm check`）PASS，原始输出 `checks/merge-1/pre-commit.txt`。
