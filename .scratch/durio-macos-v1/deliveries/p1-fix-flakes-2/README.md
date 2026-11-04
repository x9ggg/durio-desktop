# 高负载偶发失败（第二批）：回归诊断与修复

P1 剩余票授权内的相关回归修复，无票号。分支 `codex/p1-fix-flakes-2`，基线 `5e74db47`（集成分支）。代码提交 `c93ea168`；没有新增迁移，没有改协议。

## 结论

| 首次失败 | 判定 | 引入 | 处理 |
| --- | --- | --- | --- |
| 1. `a_cancel_received_while_the_supervisor_fails_its_handshake_stays_on_the_call`（期望「Provider 已请求停止」，实际「握手前退出」） | **产品缺陷**（轻） | 票 59（`a3c82d38`） | `authorize_tool` 的 `select!` 改为 `biased`，停止分支在前；测试建立「两件事同时可见」的前提 |
| 2. 监督器 `a_command_reads_and_writes_only_where_its_grant_allows`（`a frame in time: Elapsed`） | **测试缺陷**（环境耗时进入了帧预算） | 票 55（`14e5c6ea`） | 用例先在边界外把两个新脚本各执行一次 |

两项都不是前两次偶发诊断里已经消除的机制。

## 1. 取消与握手失败同时可见时，结局靠随机

**机制**：票 59 让宿主在等监督器握手时同时等 `until_halted`，这样取消、停止或缺口都能立即生效：

```rust
let spawned = tokio::select! {
    spawned = slot.get_or_init(|| async { self.supervisors.spawn(run_id).await.map(Arc::new) }) => { … }
    why = self.until_halted(key) => { return Err(self.not_started(…, why)); }
};
```

`tokio::select!` 默认每次轮询都随机决定先查哪个分支。取消唤醒宿主任务以后、宿主任务真正被轮询之前，如果假监督器已经退出（闸门打开后它每 20 ms 查一次），两个分支同时就绪，宿主大约有一半概率选中「握手前退出」。握手失败这一支直接返回 `not_started`，不再核对 `halted`。其他等待返回以后都会再核对一次（`halted` 的文档写的是「每个等待之后与派发时都以它核对」），只有这里漏了。

**产品影响**：ToolCall 仍是 NotStarted，`stop_requested` 仍记为 true，命令也没有执行。错的是记下的未执行原因，以及回给 Provider 的原因：取消在前，却报成监督器不可用。这违背了票 59 的决定：等握手期间收到的取消立即生效，不等握手失败。握手成功一支没有这个问题，派发点的 `halted` 核对会拦下它。写入归属等待处（`write_batch` 的 `select!`）同理，之后还有核对。所以只改这一处。

**测试为什么在负载下才失败**：测试运行时是 `current_thread`，取消在测试体内同步生效，宿主任务要等测试体让出才轮询。原测试也没有确认宿主已经在等握手（`tool_registered` 的注释这样写，但并不保证）。只有在负载下，测试线程从 `gate.open()` 到下一次让出之间停顿超过脚本的轮询间隔，两件事才会同时可见。

**现场捕获**：临时插桩（`scripts/diag-desktop-authorize.patch`，未提交）在握手失败一支胜出时打印当时的 `halted`。负载下自然失败共 7 次，现场都一样：

```
[diag] spawn failure won the select: 执行监督器在握手前退出（Ok(ExitStatus(unix_wait_status(768)))）; halted at that moment: Some("Provider 已请求停止，命令未执行")
```

断言失败原文与首次失败逐字相同（`repro/diag-before-*/w2-r19.log` 等）。

**修复**（`run_manager.rs` `authorize_tool`）：`select!` 改为 `biased;`，`until_halted` 放在前面。两件事同时可见时，已经生效的停止优先。

**测试**（`run_manager/tests.rs`）：

- `GatedSupervisor` 被拉起时先把自己的 pid 原子写入 `started`（写临时文件再改名），新增 `started()` 等待它。这一步把「宿主正在等握手」变成可观察的事实。复用原在 `tests/stop.rs` 的 `pid_in`，它移到 `tests.rs`，供两处共用。
- `supervisor_exits_before_handshake` 的步骤：等 `started()`，再取消，再开闸，然后**阻塞**测试线程（单线程运行时），直到 `wait_child_exited` 看到假监督器已退出。宿主下一次轮询时，两件事已经同时成立。断言不变。
- 旧实现的选择是随机的，单次观察有一半概率漏检，所以取消用例重复 6 次，漏检概率为 1/64。

**证据**：

| 条件 | 路径 | 结果 |
| --- | --- | --- |
| RED（测试先写，修复前） | `checks/red-cancel-handshake/` | TEST_FAILED，`执行监督器在握手前退出`；另手工连跑 3 次，均失败 |
| GREEN | `checks/green-cancel-handshake/` | PASS |
| 机制放大，单次场景（循环改为 1），修复前与修复后各 4 × 10 | `repro/mechanism-before-both-visible-4x10/`、`repro/mechanism-after-both-visible-4x10/` | **24/40 失败**（约 50%，与随机选择相符）→ 0/40 |
| 变异：保留 `biased`，但把握手分支放在前面 | `checks/baseline-before-mutant/`、`checks/mutant-swap-branches/`、`checks/compare-swap-branches-report.json` | **KILLED**（确定性失败） |
| 新用例（×6）在负载下，修复后，4 × 5，另起 40 个忙循环，负载 63–152 | `repro/green-x6-after-4x5-stress40/` | 20/20 通过，共 120 个场景 |
| **原用例**负载对比，修复前（插桩）与修复后交替 | `cancel-handshake-ab-summary.txt` 及各 `repro/ab-*`、`repro/diag-before-*` | 见下 |

原用例负载对比只计有效运行。负载 130–180 时，大量运行在夹具阶段因「Gateway 未连接」失败，这些不计入：

| | 批次 | 有效运行 | 本缺陷 |
| --- | --- | --- | --- |
| 修复前 | diag（stress 60）、b、d（stress 60）、f（环境负载 63–80） | 132＋161＋10＋200＝503 | **7**（1、2、0、4） |
| 修复后 | a、c（stress 60）、e（环境负载 79–129） | 20＋38＋200＝258 | **0** |

自然复现率约 1.4%。自然条件下的对比只是旁证，修复有效性主要由确定性的 RED／GREEN、机制放大 24/40 → 0/40 和变异 KILLED 证明。

## 2. 授权用例 20 s 内收不到帧：新文件首次 exec 等 syspolicyd

**机制**：macOS 在新写出的可执行文件**第一次** exec 时，要等 syspolicyd 登记它的来源（日志 `com.apple.syspolicy.exec`：`Putting executable into provenance …`，见 `repro/syspolicyd-exec-last5m.txt`）。同一文件第二次 exec 就很快。这项登记由全系统共用，同时首次执行的新文件越多，排队越久：

- 负载约 145、无并发时，首次 0.43 s（最长 1.36 s），再次 0.02 s（`repro/firstexec-script-under-load.txt`）。
- 同时首次 exec 的新文件为 1、10、50、100、200 个时，首次耗时中位数分别是 0.44、0.45、1.07、3.6、4.9 s，最长 8.7 s；再次 exec 都在 0.1 s 以内（`repro/firstexec-burst-under-load.txt`）。
- 在 `sandbox-exec` 内同样存在：首次 0.28–0.46 s，再次 0.02–0.06 s（`repro/firstexec-inside-sandbox-exec.txt`）。

在 19 个监督器用例中，**只有这一个**会执行新写出的可执行文件（`tools/bin/greet` 和复制出的 `elsewhere/greet`），而且两个都在同一条命令里。`unlisted` 虽然会被边界拒绝读取，但 exec 本身得到放行（`process-exec*`），同样要等这次登记。命令运行时间因此是两次首次 exec 之和，结果帧 Finished 也就随之推迟。产品行为本身正确：输出、退出与拒绝都符合预期，只是慢。

**复现**：用 `scripts/firstexec-flood.py` 起 300 个线程，不断写出新脚本并各执行一次（flood 内首次 exec 中位数 9–16 s），同时串行运行这个用例。临时插桩（`scripts/diag-supervisor-tests.patch`，未提交）记录每帧的耗时，超时时保存监督器的 `ps`、`lsof` 与 `sample`。

| 条件 | 路径（`repro/`） | 结果 |
| --- | --- | --- |
| 修复前，首次 exec flood | `grant-under-firstexec-flood-k300/`、`before-grant-under-firstexec-flood-k300-b/` | **8/12 失败**：`a frame in time: Elapsed`，与首次失败同一断言。通过的 4 次中，Finished 在 18.5–19.8 s 才到 |
| 失败现场 | 上一行目录下的 `diag-*.txt` | 6 份现场都一样：Hello、Started 都已收到，bash 仍在运行，其子进程 `/bin/sh …/elsewhere/greet` 停在 exec。此前 `tools/bin/greet` 已耗时约 9 s |
| 对照 A：同样 300 线程、同样频率，但反复 exec 同一个已执行过的脚本 | `control-grant-under-reexec-flood-k300/` | 0/6，Finished 0.76–0.97 s |
| 对照 B：首次 exec flood 下，跑不执行新文件的 `the_home_is_invisible…` | `control-home-under-firstexec-flood-k300/` | 0/6，Finished 47–64 ms |
| 修复后，首次 exec flood | `after-grant-under-firstexec-flood-k300/` | **0/8**，Finished 31–91 ms |

两个对照排除了「进程启动压力」和「一般 CPU 负载」：只有「新文件首次 exec」加上「用例执行新文件」同时成立时才会失败。

**修复**（`crates/supervisor/tests/supervisor.rs`）：建好两个脚本以后，先在边界外各执行一次，确认成功；之后的边界断言（放行、拒绝、计数）不变。帧预算没有放大。

**为什么判定为测试缺陷**：这段耗时来自系统登记新文件，不是边界或监督器的行为。帧预算原本用来等命令结束，没有预期命令要排队等 syspolicyd。

**与首次失败的关系**：首次失败发生在 59 的 merge-2 `cargo test --workspace` 中，负载约 128，当时还有其他 implementer 在构建。cargo 构建、测试中的假监督器脚本、工具链脚本都会产生大量新可执行文件。本次没有捕获到首次失败那一次的现场，所以「当时 syspolicyd 正在排队」是推断：机制能稳定产生同一断言、同一帧位置，并且是这个用例与其他监督器用例唯一的区别。上次诊断在单纯 CPU 压力下 0/100 未复现，与对照 A 的结论一致。

上次诊断提出的几个方向，本次的结论：

- `drained` 读到 EOF：现场的输出管道写端仍由在运行的 bash 持有，属于正常状态，不是泄漏。
- 监督器帧写入／flush：现场 Hello、Started 都已到达，监督器在等命令。
- 读取端超时：读取端只是如实超时。
- 监督器二进制自身首次 exec：耗时落在 accept 阶段，会报 `supervisor connects`，与首次失败的阶段不符。

## 检查

- crapper（llvm-cov，desktop 全包 505 通过，`checks/crapper-rust-desktop.txt`）：`authorize_tool` CC 8／97.7%／CRAP 8.0，`not_started` 3.0。测试函数在该口径下覆盖率显示为 0%（llvm-cov 不统计测试代码），CRAP 只按复杂度计：`started` 改为调用 `pid_in` 后 CC 为 1；`supervisor_exits_before_handshake` CC 3。监督器只改了测试代码，没有单独测量。
- mutator：改动行 0 个变异点（`checks/mutator-scan-desktop.txt`）。改用手工变异：「去掉 `biased`」就是原实现，由 RED 检出；「把握手分支放到前面」KILLED（见上）。源码已还原，sha256 核对一致（`checks/run_manager.sha256`）。
- dryer（`checks/dryer.txt`）：报告的两项都是既有重复（`tests.rs` 2438 行，以及两个 crate 的 `gone()`），本次没有新增。`started` 原本与 `stop.rs` 的 `pid_in` 同构，已改为复用。
- pre-commit（`pnpm check`，输入为提交 `c93ea168` 的暂存树，write-tree 见 `checks/pre-commit-code-input.txt`）：`checks/pre-commit-c93ea168.txt` PASS（desktop 505 通过／14 忽略，监督器 19 通过）。
- 本 worktree 路径下没有残留的 PPID 为 1 的 `bin/node -e` 进程。

## 偏差、首次失败与剩余风险

- 首次失败原文：
  - 1：`.scratch/durio-macos-v1/deliveries/p1-fix-load-flakes/checks/pre-commit-code-attempt1-fail.txt`
  - 2：`.scratch/durio-macos-v1/deliveries/59-revoke-and-stop-tree/checks/merge-2/cargo-workspace-run-1.txt`
- 两份插桩只用于诊断，没有提交，补丁保存在 `scripts/`。`repro/diag-*` 与 `ab-before-*` 使用的是插桩后的修复前二进制，插桩只增加打印。
- `repro/ab-before-orig-test-10x20-stress60-b/summary.txt` 是事后补生成的：脚本输出接到 `head` 后被 SIGPIPE 截断，没写出汇总。日志未改动。
- `repro/mechanism-before-both-visible-4x10/` 本应无额外压力，但脚本在 macOS 上执行 `seq 1 0` 时实际起了 2 个忙循环（见该目录 `stress.txt`）。脚本随后改为计数循环。
- 1 的 RED 是概率性的：旧实现单次漏检概率约 1/2，重复 6 次后约 1/64。RED 运行和手工 3 次都失败了。
- 剩余风险：
  - 新文件首次 exec 的排队也会影响产品：宿主等监督器握手的期限是 `HANDSHAKE_TIMEOUT` 5 s。应用刚安装或更新后，第一次拉起监督器时，如果系统里同时有大量新可执行文件，可能超过这个期限。用户机器上通常不会出现这么多新文件，本次没有改动。
  - 桌面测试的假监督器、工具链脚本也是新写出的文件，在 flood 下同样会受影响（例如超过 5 s 握手期限）。本次只修了已经出现失败的这一个用例。
  - 负载 130 以上时，桌面用例普遍出现「Gateway 未连接」（夹具握手 5 s），这是已知问题，不在本次范围内。
- 建议：
  - **重开票 59**，追加「取消与握手失败同时可见时，未执行原因随机」这一产品缺陷事实，以及修复提交 `c93ea168`。
  - 票 55 不需要重开，它只是测试缺陷。

- 整合（2026-11-04，merger）：集成分支 `38a88554` 并入本分支为合并 `5e6f79db`，无文本冲突（`run_manager/tests.rs`、`tests/stop.rs`、`crates/supervisor/tests/supervisor.rs` 自动合并，`pid_in` 只在 `tests.rs`，`biased` 与预热执行保留）；票 64 新增路径中没有同时等握手与停止的无 `biased` `select!`（终端 `begin` 直接等握手、不并列停止；唯一新增 `select!` 为监督器 `collect` 的组长退出×停止请求）。合并树 `cargo test --workspace` 0 失败（durio-desktop 524 通过／14 忽略，durio-platform 38／3，durio-protocol 4／0，durio-supervisor 33／0），pre-commit `pnpm check` PASS，证据 `checks/merge-1/`。未推送、未写 GitHub。
