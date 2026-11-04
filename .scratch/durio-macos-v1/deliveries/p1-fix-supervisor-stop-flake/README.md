# 监督器停止测试偶发超时：回归诊断与修复

P1 剩余票授权内的相关回归修复，无票号。分支 `codex/p1-fix-supervisor-stop-flake`，基线 `b6e23d09`（集成分支 tip）。

## 结论

**是产品缺陷，不是测试时限过紧。** macOS 上，一次 `killpg(SIGKILL)` 会漏掉与它同时正在 fork 出来的子进程。漏网的子进程（`sleep 30`）重新挂到 launchd 名下，但仍留在命令的进程组里，并持有命令输出管道的写端。监督器在 `spawn_blocking` 里读这个管道，一直等不到 EOF；`main` 返回后，tokio 运行时的 drop 会无限期等待阻塞任务（栈停在 `BlockingPool::shutdown`）。结果是：控制连接断开后命令没有停干净，监督器要等漏网子进程自己结束（本例 30 s）才退出。测试在 10 s 处报 `Elapsed`，只是把这个缺陷暴露出来。负载只会放大 `killpg` 与 bash fork 之间的竞争窗口。

原始失败：`.scratch/durio-macos-v1/deliveries/62-version-bound-review/checks/merge-1/pre-commit-attempt1-fail.txt`（supervisor.rs:319，`supervisor exits when the host goes away: Elapsed(())`）。

## 证据

| 内容 | 路径（相对本目录） | 结果 |
| --- | --- | --- |
| 负载复现脚本 | `scripts/load-repro.sh`：多个进程并发重复运行同一测试；存活 ≥ 5 s 的监督器由观察者记录 ps、lsof 与 `sample` | — |
| 修复前，原测试 4 进程 × 25 轮 | `repro/before-4x25/` | 0/100 失败 |
| 修复前，原测试 12 进程 × 100 轮（起始负载 22／55／55） | `repro/before-12x100/`：`results.txt`、`w*-r*.log`、`snapshots/` | **9/1200 失败**，均为 `Elapsed`，耗时 10.1 s；p50 0.061 s |
| 失败时的进程状态 | `repro/before-12x100/snapshots/supervisor-*.{ps,lsof,sleep-pipes,sample}.txt` | 监督器仍在运行；`sleep 30` 的 ppid 已变为 1，pgid 仍是命令组，fd 1／2 与监督器 fd 10 是同一管道的两端；`sample` 显示主线程在 `BlockingPool::shutdown`，阻塞线程在 `read_to_end` |
| 内核行为探针 | `scripts/fork-killpg-probe.py`；`repro/fork-killpg-probe-{1,once,sweep}.txt` | 组长不停 fork 时，一次 killpg 后组内仍有成员：53/100、42/100、60/200；反复 killpg 直到没有成员收到信号：0/200 |
| 修复后，原测试 12 × 100 | `repro/after-12x100/` | 0/1200；最长 0.102 s |
| 修复后，原测试 24 × 100（运行中负载 47） | `repro/after-24x100/` | 0/2400；p99 0.170 s，最长 0.197 s |
| 修复后，两条新测试 12 × 50 | `repro/after-new-test-12x50/`、`repro/after-natural-exit-test-12x50/` | 0/600、0/600 |

失败率与耗时分布表明，修复后不需要放宽时限。原有 10 s／20 s 时限比修复后的最长耗时高两个数量级，卡死时仍会在时限内失败并给出诊断，所以测试时限没有改动。

## 改动

- `crates/supervisor/src/main.rs`
  - `execute`：回收组长后反复 `killpg(SIGKILL)`，间隔 1 ms，直到不再有成员收到信号（`ESRCH`，或组内只剩僵尸时的 `EPERM`）。这样能覆盖收束途中新建的子进程：正在 fork 的父进程本身仍然存活，因此只要还有子进程正在创建，`killpg` 就会返回成功，循环继续。
  - `serve`：命令任务改由 `JoinSet` 托管；`kill_all` 之后等待全部任务结束再返回。否则任务会随运行时一起丢弃，上面的收束根本不会执行。
- `crates/supervisor/Cargo.toml`：tokio 增加 `time` feature（1 ms 间隔）。
- `crates/supervisor/tests/supervisor.rs`：新增两条测试、`assert_group_gone`（只把 ESRCH 视为组已消失）与 `Host::hang_up`。
  - `when_the_control_connection_ends_children_forked_during_the_stop_are_stopped_too`：四个子 shell 不停派生持有管道的 `sleep 30`，测试随后断开控制连接。
  - `a_command_that_ends_while_its_background_children_fork_leaves_nothing_behind`：组长自行结束，后台成员仍在 fork。

## 检查与 TDD 记录

- RED（第一条新测试，产品代码改动前）：`checks/red-1/`，TEST_FAILED，`supervisor exits once every member of the command's group is gone: Elapsed(())`；手工连跑 5 次均失败。GREEN：`checks/green-1/` PASS。
- **TDD 偏差**：第二条新测试是在修复之后补写的。原因是手工变异 `while let` → `if let`（只发一次 killpg）在 `checks/mutant-single-killpg/` 中存活：控制连接断开的路径上，`kill_all` 已经先发过一次 killpg。补写后，把 `b6e23d09` 的原始 `main.rs` 临时放回取得 RED（`checks/red-2-original-source/`：两条新测试都失败，分别报 `Elapsed` 与 `a frame in time: Elapsed`），随后从 HEAD 还原并 `touch`。这里放回的是真实旧实现，不是桩。
- 变异比较：`checks/compare-mutant-2-no-join-report.json` 为 KILLED，由控制连接测试杀死；`checks/compare-mutant-2-single-killpg-report.json` 为 KILLED，由自行结束测试杀死。基线是 `checks/green-2/`。第一轮的两份比较 `compare-mutant-{no-join,single-killpg}-report.json` 为 INVALID，因为基线 green-1 取自提交前，与变异体的 Git 身份不同。这两份原样保留。
- mutator（`checks/mutator-rust-a7cd1ca3.txt`，只变异改动的第 241、242 行）：`true -> false` KILLED（组消失后循环永不结束）。`1 -> 0`（间隔改为 0 ms）被报 KILLED，但手工施加同一变异后，整套测试连跑 3 次全部通过，因此判定为**负载下的误报**。它是等价变异：0 ms 与 1 ms 的差别只在于成员被杀但尚未变为僵尸的极短时间内是否忙等，测试无法观察。1 ms 间隔保留，用来让出当前线程运行时。
- crapper（`checks/crapper-rust-a7cd1ca3.txt`，llvm-cov 覆盖）：`execute` CC 8／90.6%／CRAP 8.1，`serve` CC 8／91.9%／8.0，均低于 10。`Running::kill` 覆盖率 0%（CRAP 6.0）是既有情况，本次未改。
- dryer：`checks/dryer-a7cd1ca3.txt` 无重复。`checks/dryer-2befac8c.txt` 报两条控制连接测试相似度 0.82，已在 `f7c2f87e` 抽出 `Host::hang_up` 消除；复测见 `checks/dryer-f7c2f87e.txt`，无重复。
- pre-commit（`pnpm check`，输入为各提交的暂存树）：`checks/pre-commit-a7cd1ca3.txt`、`pre-commit-2befac8c.txt`、`pre-commit-f7c2f87e.txt`，三次均为 PASS。最终代码提交是 `f7c2f87e`。

## 停止评审三点（testing.md）

1. **触发经过缺陷的真实来源**：两条测试都走真实监督器进程、真实 `sandbox-exec` 与 bash 3.2，由内核里 killpg 与 fork 的真实竞争触发，没有替换平台接缝。触发概率由并发 fork 放大：修复前 RED 5/5，修复后负载下 0/1200。
2. **两种顺序各有可观察证据**：fork 早于 killpg 完成时，由原测试 `when_the_control_connection_ends_running_commands_stop_and_the_supervisor_exits` 覆盖（命令进程被停止）。fork 与 killpg 同时进行时，由两条新测试覆盖，断言组被 ESRCH 证明已消失、监督器按时退出或 Finished 按时到达。另外，Kill 先于启动的顺序已有 `a_kill_that_arrives_with_its_exec_stops_the_command_before_it_starts`。
3. **迟到通知、取消或持久化失败不会掩盖副作用**：宿主断开后，Finished 帧写入失败只会被丢弃。等待任务结束保证在监督器打印「已终止仍在运行的命令」并退出之前，组内成员都已收束。这里不涉及持久化。

## 未覆盖与剩余风险

- 组内成员若无法收到信号（权限拒绝的 EPERM，或处于不可中断状态），且一直持有管道，监督器仍会等待。这是修复前就有的限制，这次没有改变。`setsid` 脱离进程组的进程同样不在收束范围内（模块文档：不做进程树崩溃恢复）。
- 同一内核行为也会影响其他只发一次 killpg 的调用方：`apps/desktop/src-tauri/src/gateway.rs` 的 `terminate` 用 `observe_group_within` 观察结果，漏网时会报 `Lingering`，不会误报已收束；`apps/desktop/src-tauri/src/toolchain.rs` 的登录 shell 超时路径只发一次 Kill。这两处不在本次范围内，没有改动，交协调者判断是否开票。

## 合并记录

### merge-1（2026-11-03）

- 把集成分支 `codex/p1-remaining`（tip `43cbbeb1`：票 56／协议 v5、Gateway 关机日志修复与文档）以 `--no-ff` 并入本分支，合并提交 `70414580`。无文本冲突；`Cargo.lock` 双方都未改动，合并后也无变化。`crates/supervisor` 只有本分支改动，`crates/protocol` 只有集成分支改动。
- 合并后 `cargo test -p durio-supervisor`：15/15 通过，含 `when_the_control_connection_ends_running_commands_stop_and_the_supervisor_exits` 与本分支两条新测试；`pnpm protocol:check` 通过。
- pre-commit（`pnpm check`）：`checks/merge-1/pre-commit.txt`，PASS。
