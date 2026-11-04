# 高负载偶发失败：回归诊断与修复

P1 剩余票授权内的相关回归修复，无票号。分支 `codex/p1-fix-load-flakes`，基线 `b198eb9e`（集成分支，含 50–60、62、63）。代码提交 `85a3a812`；没有新增迁移，没有改协议。

## 结论

| 首次失败 | 判定 | 引入 | 处理 |
| --- | --- | --- | --- |
| 1. `when_the_host_cannot_record_run_status_it_shows_the_gap_and_stops_the_run`（探针内容不含原因） | **测试缺陷** | 票 44（`f427e13a`） | 假 Gateway 改为写临时文件再改名 |
| 2a. 监督器 `a_stop_reaches_the_whole_process_group…`（`the leader exited`） | **产品缺陷** | 票 59（`a3c82d38`） | 监督器 `collect` 等组长可回收后再取退出 |
| 2b. 监督器 `a_command_reads_and_writes_only_where_its_grant_allows`（`a frame in time: Elapsed`） | **未复现，根因未定** | — | 未改动 |
| 3. `when_the_gateway_dies_mid_command…`（`Unknown { 命令进程在收束期限内没有退出 }`） | **产品缺陷，与 2a 同一机制** | 票 59 | 同 2a，一处修复 |
| 附带发现：监督器 `a_background_writer_that_ignores_the_stop…`、`a_stop_reaches…` 第二条断言 | 测试缺陷 | 票 59；监督器初版（`73767d45`） | 等前置条件成立、等进程消失 |

**不是暂停偶发修复（监督器二进制被替换）已消除的那一类。** 1、2a、3 的失败现场都不是监督器启动失败，机制各自独立，下文逐项给出。

## 1. Run 状态写不进核心库的用例：测试读到刚建出的空探针

**现象**：tests.rs 断言探针内容含 `injected status failure` 失败。上次诊断的猜测成立。

**机制证据**：临时插桩（未提交）让假 Gateway 另外把每次收到的 abortRun 追加到 `probe.log`，并在断言失败时打印两次读取的内容。负载下自然失败的现场是 `read="" now=""`，`probe.log` 只有一条 `Trace 无法继续可靠记录：Run 状态写入核心库失败：injected status failure`（`repro/before-status-probe-10x10-stress80/w9-r3.log`）。可见宿主只发了一次 abortRun，原因也正确。`writeFileSync` 先以 `O_TRUNC|O_CREAT` 建出文件再写入，测试的等待条件 `probe.exists()` 落在这两步之间。**产品行为正确。**

**修复**：假 Gateway 先写 `probe.tmp` 再 `renameSync` 到 `probe`。探针一出现，内容就已完整。等待条件和断言都没有改。

**对比**（单用例 10 进程 × 10 轮，另起 80 个忙循环，负载约 80–120；`repro/status-probe-ab-summary.txt`）：

| | 批次 | 失败 |
| --- | --- | --- |
| 修复前（插桩二进制） | 3 批 × 100 | 1、3、2，共 **6/300**，全部是空探针 |
| 修复后 | 2 批 × 100 | **0/200** |

修复前与修复后的批次交替运行。上次诊断在整包负载约 100 时测得修复前 4/12。

## 2a 与 3. 组长已在退出，监督器却回报「未退出」

**机制**：macOS 上，进程收到信号后先进入内核退出路径（`ps` 状态 E）。此时 `proc_pidinfo` 已返回 ESRCH，但要等它的地址空间回收完，`waitid(WNOHANG|WNOWAIT)` 才看得到退出。监督器的 `collect` 以 `stop_group` 判定「组里没有运行中的成员」为收束完成；票 59 的 `execute` 随即用 `child_exited(leader)`（WNOHANG）决定是否取退出状态。组长正处在这个窗口里时，结果是 `exit: None`，即被当作没有退出。

- 测试 2a 的 `finished()` 因此报 `the leader exited`。
- 宿主把 `Finished { exit: None }` 映射成 `Unknown { "命令进程在收束期限内没有退出；不会自动重新执行" }`。这是测试 3 首次失败里的原文，产品中只有这一处会产生这句话（`run_manager.rs` `tool_state`）。测试 3 中，Gateway 断开后宿主请命令协作退出，bash 组长被 SIGTERM 终止，与 2a 走的是同一条路径。

**窗口实测**（`scripts/exit-window-*.py`，`repro/exit-window/idle.txt`）：

- 从 ESRCH 到 waitid 可见，`exec sleep` 约 0.13 ms，bash 组长约 0.35 ms，持有 400 MB 的 perl 约 8–10 ms。
- 收束的探测间隔是 5 ms（`GRACE_POLL`），强制终止后是 1 ms（`KILL_POLL`）。空闲时窗口比间隔短，所以很少命中；负载下，退出中的线程得不到 CPU，窗口被拉长。
- 按 `durio_platform` 的判定顺序复刻、SIGTERM 后立即检查，300 轮中 282 次落在窗口里。

**修复**（`crates/supervisor/src/main.rs` `collect`）：收束结果为 `Collected`，且组长的等待任务尚未结束时，再等它可回收，最多 `KILL_WAIT`（2 s）。Collected 意味着组里已没有运行中的成员，组长只可能已在退出，所以这里只是等内核完成回收，不会把一个仍在运行的组长等成「已退出」。到期仍不可回收的，照旧回报 None。

**TDD 证据**：

- 新用例 `a_leader_still_exiting_when_its_group_is_empty_reports_its_real_exit`：组长持有 600 MB 已写入的内存，回收用时长于探测间隔，然后发停止请求。
- RED `checks/red-supervisor-leader-exit/`（TEST_FAILED，`the leader exited`），用例先于修复写成，手工连跑 5 次均失败。
- GREEN `checks/green-supervisor-leader-exit/`（PASS），修复后手工连跑 5 次均通过。

**对比**：

| 条件 | 修复前 | 修复后 |
| --- | --- | --- |
| 监督器测试二进制串行运行，100 个忙循环，负载 16→128（`repro/{before,after}-supervisor-bin-stress100-x*`） | **4/20**（`a_stop…` 1 次、`a_command_that_exits_on_the_stop…` 3 次，都是 `the leader exited`） | **0/40** |
| 测试 3 单用例 6 进程 × 10 轮，80 个忙循环，修复前后交替；`DURIO_TEST_SUPERVISOR` 指定前后两版监督器（`repro/gateway-dies-ab-summary.txt`） | Unknown 共 **1/300**（另有 Gateway 握手超时 7 次） | Unknown **0/300**（另有握手超时 12 次、下述 143/None 1 次） |

测试 3 自然复现率太低，前后对比本身不足以说明问题；它与 2a 是同一机制，依据是上面的唯一来源与同一停止路径，由 2a 的确定性 RED／GREEN 证明。

## 附带发现：负载更重时监督器测试的另两类失败（测试缺陷）

为了逼出 2b，把 4 个监督器测试二进制并发运行，另加 100 个忙循环。这时出现两类新失败。修复前，即原 `main.rs` 加插桩测试时为 10/24（`repro/diag4-before-fix-skip-perl-4par-x6-stress100/`）；只修 `main.rs`、未改测试时为 13/40（`repro/supervisor-bin-4par-x10-stress100/`）。

- `a_background_writer_that_ignores_the_stop…`（`the leader exited on the stop but is not reaped yet: ""`）：插桩显示失败时 `writer.log` 为 0 行，收束结果是 `Collected { forced: false }`（`repro/diag5-before-fix-writer-4par-x6-stress100/`）。也就是说，停止请求到达时 writer 子 shell 刚 fork 出来，还没执行 `trap '' TERM`，于是随 SIGTERM 一起退出，整组提前收束。用例只等了 pid 文件，没有等它的前提「writer 忽略 SIGTERM」成立。**修复**：发停止前先等 `writer.log` 出现第一行（trap 在循环之前执行）。
- `a_stop_reaches…` 的 `the background child is gone too`，以及 writer 用例的 `the writer was killed after the grace`：失败时后台进程的状态是 `?E`、ppid 为 1（`repro/diag3-skip-perl-4par-x6-stress100/`）。它已收到信号、正在内核里退出，`kill -0` 仍然成功。产品「组里没有运行中的成员」的判定本身正确，问题在测试在 Finished 到达的那一刻取样。**修复**：新增 `gone()`，在 5 s 内等进程消失，复用于 `what_a_command_leaves_running_in_the_background_ends_with_it` 中原有的同款循环。仍在运行的进程照样会失败。

修复后，同样条件下 **0/24**（`repro/after-supervisor-4par-x6-stress100/`）；包含新用例的整包为 **0/32**（`repro/after-supervisor-full-4par-x8-stress100/`）。

## 2b. 授权用例 20 s 内收不到帧：未复现

以下条件下都没有出现 `Elapsed`（最后一项除外，见说明）：

- 该用例 10 进程 × 10 轮，100 个忙循环：0/100，最长 1.37 s（`repro/grant-test-10x10-stress100/`）。
- 上文全部监督器整包运行（20＋40＋24＋32＋…轮，负载最高约 128）。
- 每轮先把监督器换成新文件，模拟首次 exec：0/15（`repro/fresh-supervisor-bin-stress100-x15/`）。
- 两次 `cargo test --workspace`，80 个忙循环（`repro/workspace-under-stress80/`）：**这两次运行对 2b 无效**。负载升到 168（其他 implementer 同时在跑），durio-desktop 有 91／101 个用例因 Gateway 握手 5 s 超时失败，cargo 随即停止，没有运行到监督器测试。这里原样保留，不计入上述统计。

已排除的方向有两个。第一，2a 的机制会让 Finished 很快到达（只是带着 None），不会造成 20 s 无帧。第二，暂停偶发那种中途替换不适用：`cargo test --workspace` 中，durio-desktop 的 `test_support` 以 `cargo build -p durio-supervisor` 构建出另一份特性组合的监督器（实测 4 723 568 → 4 155 712 字节、inode 改变）并替换 `target/debug/durio-supervisor`，但这发生在监督器集成测试开始之前，替换后的副本是完整文件，首次 exec 的耗时也落在 accept 阶段（会报 `supervisor connects`），与首次失败报的阶段不符。

代码里唯一无上限的等待是 `drained` 在 Collected 时读输出管道到 EOF。这条脚本没有后台进程，没有找到能一直持有写端的进程。**根因未定，没有改动。** 交协调者判断是否继续跟踪；如再出现，建议保存失败时监督器进程的 `sample` 与 `lsof`（可参考 `p1-fix-supervisor-stop-flake/scripts/load-repro.sh` 的观察者）。

## 检查

- crapper（llvm-cov 覆盖，`checks/crapper-rust-supervisor.txt`）：`collect` CC 3／94.4%／CRAP 3.0，`execute` 8／94.4%／8.0。
- mutator（`checks/mutator-rust-collect.txt`，只变异改动的第 346 行）：`&& -> ||`、`delete !` 两个变异都 KILLED。手工复核时，两者都使监督器在 `JoinHandle polled after completion` 处 panic，说明 `!exit.is_finished()` 这个守卫是必要的。「去掉等待」这一变异就是原实现，由 RED 证明会被检出。
- dryer：`checks/dryer.txt` 报新用例与两条停止用例相似（0.87／0.86），已抽出 `Host::stop_once_ready` 消除；复测见 `checks/dryer-2.txt`。剩余两项：
  - `run_manager/tests.rs:2418–2428`：既有代码，本次未触碰。
  - 监督器测试的 `gone()` 与 desktop 测试的 `gone()` 相似度 0.85。两者分属不同测试 crate，没有共享的测试支撑 crate，因此保留。
- pre-commit（`pnpm check`，输入为提交 `85a3a812` 的暂存树）：`checks/pre-commit-code.txt` PASS（desktop 505 通过）。第一次运行失败的原始输出原样保留在 `checks/pre-commit-code-attempt1-fail.txt`：失败用例是另一条 `a_cancel_received_while_the_supervisor_fails_its_handshake_stays_on_the_call`，期望「Provider 已请求停止」，实际得到「执行监督器在握手前退出」，当时负载约 97–121。它使用假监督器 `GatedSupervisor`，不经过本次改动的代码。本次没有调查，交协调者判断。

## 提交

- `85a3a812` fix(supervisor)：组长仍在退出时回报真实退出；三处测试缺陷（探针原子写入、writer 前置条件、`gone()`）。

## 偏差、首次失败与剩余风险

- 测试 1、2a 附带的两类测试缺陷都没有产品 RED：它们是测试缺陷，证据是失败现场的插桩输出与负载前后对比。插桩只用于诊断，没有提交；对应目录名带 `diag`。
- 一次无效运行已删除：`repro/before-status-probe-10x10-stress80/` 的第一次运行因为我的脚本 `cp` 失败，测试二进制不存在，100 轮都在 0.03 s 内退出，没有执行任何用例。删除后用同一路径重跑。这是对交付目录中自产无效记录的清理，如实记为偏差。
- **剩余 1**：测试 3 修复后的批次中出现过 1/300 `Exited { exit_code: 143, signal: None }`（期望 `signal: Some(15)`），即 bash 以退出码 143 正常退出，而不是被信号终止。它与本次修复无关，因为退出状态由 bash 本身决定，修复只改了何时去读它。直接探针 `scripts/bash-term-status.py` 在负载 91 下测得 200/200 都是被信号 15 终止。未能解释，也没有改动。
- **剩余 2**：2b 未复现，根因未定。
- **剩余 3**：`apps/desktop/src-tauri/src/gateway.rs` `terminate` 与 `toolchain.rs` `cut_off` 在 `stop_group` 之后用 `try_wait` 回收组长，同样会遇到「组长仍在退出」窗口，但它们不回报组长的退出状态，只是暂不回收（由 tokio 在之后回收）。本次没有改动。
- 监督器测试的 `when_the_control_connection_ends_running_commands_stop…` 中的 `!alive(&shell)` 也是取样式判定，理论上有同类风险，本次没有观察到失败，也没有改动。
- 建议：**重开票 59**，追加「Stop／收束后组长仍在退出时回报 exit None」这一产品缺陷事实及修复提交；票 44 不需要重开（只是测试缺陷）。2b 交协调者决定是否单独跟踪。
- 整合（2026-11-04，merger）：把 `codex/p1-remaining`（`6d8cfe2e`，自 `b198eb9e` 起只有票 59 重开的记录提交）并入本分支，合并 `12428e66`，无冲突，无迁移或协议改动。合并树上 `cargo test --workspace` 通过（durio-desktop 505 通过／14 忽略；durio-supervisor `tests/supervisor.rs` 19 通过；负载约 24–56），见 `checks/merge-1/cargo-workspace-run-1.txt`。合并提交只暂存文档，pre-commit 只做了文档检查（`checks/merge-1/pre-commit.txt` PASS），因此在合并树上另跑 `pnpm check`，结果 PASS（`checks/merge-1/pnpm-check.txt`，负载约 47–134）。已知的两条偶发失败本次都没有出现。之后集成分支快进到本分支。
