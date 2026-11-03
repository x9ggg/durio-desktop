# 测试遗留的孤儿假 Gateway：回归修复

P1 剩余票授权内的相关回归修复，无票号。分支 `codex/p1-fix-orphan-gateways`，基线 `dd590669`（集成分支 tip）。代码提交 `025bc70b`。

## 结论

- **真实 Gateway 已正确，不是产品缺陷。** 宿主进程被 SIGKILL 后，内核关闭控制 socket，`packages/gateway/src/control.ts` 收到 `close`，返回 `hostGone`，`main.ts` 随后无条件 `process.exit()`。新测试在 5 s 内观察到真实 Gateway 消失。把 `main.ts` 的 `process.exit()` 改成常驻定时器做手工变异后，这条测试失败（KILLED）。产品代码没有改动；`gateway.rs` 只把 `TERMINATE_GRACE`／`KILL_WAIT` 改为 `pub(crate)`，供测试夹具推导宽限期。
- **孤儿来自测试夹具。** 假 Gateway 脚本（`gateway.rs` 的 `Fixture::fake`、`run_manager/tests.rs` 的 `fake_gateway`，以及假 Gateway 拉起的子进程脚本）用 `setInterval` 常驻，控制连接关闭后也不退出。产品代码用 `own_process_group` 把它们放进各自的进程组，所以测试 panic（运行时被丢弃，tokio `Child` 不随 drop 结束进程）或测试进程被 mutator 强杀（只杀测试进程自己的组）时，没有任何东西结束它们。修复前的 RED 直接复现了这两条路径。

## 改动（只涉及测试代码）

- `apps/desktop/src-tauri/src/test_support.rs`
  - `fake_guard_js(area_root)`：插在每个假进程脚本开头。脚本把自己的 pid 登记到 `<数据区>/test-fakes/`，在失去宿主后自行退出。失去宿主有两种情况：一是父进程变了（测试进程消失、被 launchd 收养；每 200 ms 检查一次 `process.ppid`，这个值实时读取，已核实）；二是经 `fakeGuard(socket)` 登记的控制连接 `close`（跟在 `end`／`error` 之后，也包括自己关闭）。退出前再等宿主收束一个进程组最多需要的时间（`TERMINATE_GRACE + KILL_WAIT + 1 s` = 6 s），因此宿主自己收束假进程的既有测试（SIGTERM 协作退出、组长退出后 SIGKILL 子进程、自己断开通道后被收束）仍然在测原来的东西。定时器都调用了 `unref`，本来会自然退出的脚本不会被拖住。
  - `kill_fakes(area_root)`：夹具 drop 时调用（含 panic 展开）。对每个登记的 pid，先用 `ps -ww -o args=` 确认它的命令行里仍带着登记目录（已退出进程的 pid 可能被复用），再对进程组和进程本身发 SIGKILL。
  - `KilledChild` / `report_and_die` / `gone_within`：以子进程运行一个 `#[ignore]` 用例。子用例写下要观察的 pid 后对自己发 SIGKILL，父用例检查这些 pid 是否在时限内消失，超时仍存活的由父用例结束，失败的检查不会自己留下孤儿。`gone_within` 把未回收的僵尸算作已结束，原因见下文「首次失败」。
- `gateway.rs` 测试：`Fixture` 增加 `Drop`（调用 `kill_fakes`）和 `guard()`；`hello()` 返回 `fakeGuard(s)`；两处子进程脚本加上 guard。
- `run_manager/tests.rs`：`Fx` 增加 `Drop`（调用 `kill_fakes`）；`fake_gateway` 用 `fakeGuard(net.connect(…))`。`replay.rs` 的 `scripted_gateway` 经 `fake_gateway` 一并生效。
- stdio：产品代码拉起假 Gateway 时 stdin 为 null，stdout／stderr 接到宿主管道；子进程脚本用 `stdio: 'ignore'`；`KilledChild` 的子测试进程 stdout 为 null，stderr 写入文件。测试进程被强杀后，这些进程都不会占住 mutator 的输出管道。

## 新测试

| 测试 | 证明什么 |
| --- | --- |
| `gateway::tests::real_gateway_exits_when_its_host_process_is_killed`（子用例 `real_gateway_then_killed_host_process`） | 真实 Gateway 握手后，宿主进程被 SIGKILL，Gateway 在 5 s 内退出 |
| `gateway::tests::fake_gateways_do_not_outlive_a_killed_test_process`（子用例 `fake_gateways_then_killed_test_process`） | 已握手的、从不握手的、带着无视 SIGTERM 的子进程的假 Gateway，在测试进程被 SIGKILL 后 10 s 内全部退出（4 个 pid） |
| `gateway::tests::a_panicking_test_takes_its_fake_gateways_down_with_it` | 测试 panic 后 2 s 内（短于 6 s 宽限期，所以只能是夹具 drop 结束了它们），已握手与从不握手的假 Gateway 都已结束 |
| `run_manager::tests::a_fake_gateway_does_not_outlive_a_killed_test_process`（子用例 `fake_gateway_fixture_then_killed_test_process`） | 完整 `Fx`（假上游、监督器、Run 管理器）下的 `fake_gateway`，在测试进程被 SIGKILL 后 10 s 内退出 |
| `run_manager::tests::a_panicking_test_takes_its_fake_gateway_down_with_it` | `Fx` 在 panic 展开中 drop，2 s 内结束假 Gateway |

已有的 `real_gateway_exits_when_the_host_disappears` 覆盖「宿主端连接突然关闭」：任务被中止，连接 EOF，没有收束信号。

## 证据（相对本目录）

| 内容 | 路径 | 结果 |
| --- | --- | --- |
| 真实 Gateway：SIGKILL 宿主与连接突然关闭 | `checks/product-green/` | PASS（2/2） |
| 真实 Gateway 变异：`main.ts` 收到 hostGone 后不退出 | `checks/product-mutant-no-exit/`；`checks/compare-product-mutant-report.json` | KILLED，两条测试都失败，诊断为 `the gateway should not outlive its host` |
| RED：gateway 夹具（修复前） | `checks/red-gateway-fixtures/` | TEST_FAILED：SIGKILL 后 4 个假进程 10 s 后仍全部存活；panic 后 2 个假进程仍存活 |
| RED：run_manager 夹具（修复前） | `checks/red-run-manager-fixtures/` | TEST_FAILED：SIGKILL 后 10 s 仍存活；`fake gateway … outlived the panic` |
| GREEN：run_manager 夹具 | `checks/green-run-manager-fixtures/` | PASS |
| GREEN：gateway 夹具，首次 | `checks/green-gateway-fixtures/` | TEST_FAILED，panic 测试报 1 个存活，原因是僵尸未被回收，见下文 |
| GREEN：gateway 夹具，修正判定后 | `checks/green-gateway-fixtures-2/` | PASS |
| 变异：去掉 ppid 检查 | `checks/mutant-no-ppid-watch/`；`checks/compare-mutant-no-ppid-watch-report.json` | KILLED。存活的是从不握手的假进程和子进程，两个已握手的假进程仍按控制连接 `close` 退出，说明两种退出路径各自生效 |
| 变异：`kill_fakes` 改为空操作 | `checks/mutant-kill-fakes-noop/`；`checks/compare-mutant-kill-fakes-noop-report.json` | 原始输出中 panic 测试失败（`fakes outlived the panic`，2 个存活）；比较判定 **INVALID**：工具把该用例中刻意触发的第一次 panic 当作诊断来源，原样保留 |
| 最终 GREEN（新测试与 4 条保持语义的既有收束测试） | `checks/green-final/` | PASS（10/10） |
| 僵尸探针 | `repro/zombie-probe.txt` | 与 SIGKILL 检查并发运行时，6 次中有 5 次在 panic 测试里看到僵尸；单独运行 8 次都没有看到 |
| dryer | `checks/dryer-025bc70b.txt` | 唯一报告（`run_manager/tests.rs` 2364–2374）是既有代码，不在本次改动范围内 |
| pre-commit（`pnpm check`，输入为 `025bc70b` 的暂存树） | `checks/pre-commit-025bc70b.txt` | PASS；durio-desktop 398 passed，13 ignored |

## 孤儿计数（本 worktree 路径下 PPID=1 的 `bin/node -e`）

计数脚本：`orphan-counts/count.sh`。两次 `cargo test -p durio-desktop` 的完整输出：`orphan-counts/cargo-test-run-{1,2}.txt`，两次都是 398 passed，0 failed。

| 时点 | 文件 | 计数 |
| --- | --- | --- |
| 开工时 | `orphan-counts/start.txt` | 0 |
| 第 1 次运行前／后（结束后再等 8 s） | `orphan-counts/before-run-1.txt`／`after-run-1.txt` | 0 → 0 |
| 第 2 次运行前／后 | `orphan-counts/before-run-2.txt`／`after-run-2.txt` | 0 → 0 |
| pre-commit 前／后 | `orphan-counts/before-pre-commit.txt`／`after-pre-commit.txt` | 0 → 0 |

两次运行发生在最后一次只改格式的修改（`cargo fmt`，以及按 clippy `await_holding_lock` 调整 panic 测试里取 pid 与加锁的先后）之前。`green-final` 和 pre-commit 运行的是最终代码。注意，全部通过的套件在修复前也不会留下孤儿，孤儿只出现在 panic 或强杀路径上，这些路径由上面的 RED／GREEN 证明。

## 首次失败与偏差

- 在用 `check:evidence` 保存 RED 之前，先手工跑过一次 `cargo test gateway::tests::`，未保存。两条新夹具测试按预期失败；但当时子用例没有上报带子进程的假 Gateway 组长的 pid，这个进程（PID 30658，本 worktree 路径）留成了孤儿，已按 PID 结束。随后补上组长 pid，再保存正式 RED。
- 首次 GREEN 失败：这个假进程其实已经被 SIGKILL，只是作为僵尸还没被 tokio 回收（它是测试进程自己的子进程，`kill(pid, 0)` 对僵尸仍然成功）。探针确认后，`gone_within` 改为把 `ps` 状态为 `Z` 的进程算作已结束。
- mutator／crapper：没有改动产品函数，因此没有运行（只有两处常量改了可见性）。改动的都是测试支撑代码，按 crapper 的口径，测试函数显示 0% 覆盖，没有可比的指标意义。

## 未覆盖与剩余风险

- 夹具 drop 时结束进程组依赖登记的 pid。如果假进程在写下登记文件之前就失去宿主（启动最初的几毫秒），只能靠 ppid 检查，在 6 s 内退出。
- 组长已退出并被回收后，组内其他成员由各自脚本的 guard 处理（子进程脚本同样带 guard）。不带 guard、由测试另行拉起的 Node 脚本不在本次范围内；`FakeUpstream` 本来就在 stdin 结束时退出，并设置了 `kill_on_drop`。
- 其他 worktree 和 mutator 工作副本中已有的孤儿按要求没有处理，需由协调者或各自的 owner 清理。基线早于本修复的分支和副本，在合入前仍会产生孤儿。

## 合并记录（merge-1）

2026-11-04 在本 worktree 执行 `git merge --no-ff --no-commit codex/p1-remaining`（集成分支 tip `af1e6d7a`），合并提交 `3c0763ad`。基线 `dd590669` 之后，集成分支只合入了票 56 的原生补证与 docs（`.scratch` 记录、README、SYNC），本分支没有改动这些文件，所以没有冲突，也没有迁移和协议变化。

| 检查 | 证据（`checks/merge-1/`） | 结果 |
| --- | --- | --- |
| `cargo test -p durio-desktop -- gateway:: run_manager::`（合并后的工作区） | `cargo-test-gateway-run_manager.txt` | 108 passed，0 failed，4 ignored |
| 上述运行前／后（结束后等 8 s）孤儿计数 | `orphans-before-cargo-test.txt`／`orphans-after-cargo-test.txt` | 0 → 0 |
| pre-commit（合并提交） | `pre-commit.txt` | PASS；暂存差异只有文档，hook 只做了文档检查 |
| `pnpm check`（合并提交 `3c0763ad`，显式运行） | `pnpm-check.txt`；`pnpm-check-head.txt` | exit 0；durio-desktop 398 passed，13 ignored |
| `pnpm check` 前／后孤儿计数 | `orphans-before-pnpm-check.txt`／`orphans-after-pnpm-check.txt` | 0 → 0 |

计数脚本仍是 `orphan-counts/count.sh`。第一次调用 cargo 时把两个过滤器写在 `--` 之前，cargo 报参数错误、没有运行测试；那份输出已删除，表中是改正后重跑的结果。
