# 回归修复：Gateway 关机时只等日志写入者 1 秒

P1 剩余票授权内的相关回归修复，不对应新票号。分支 `codex/p1-fix-gateway-shutdown-log`，基线 `0841b7a3`。

Implementation commits:

- `2ee85347` fix(gateway): shutdown waits for the log writer once the group is gone

## 现象

`gateway::tests::both_output_streams_reach_the_log_as_complete_records` 在协调者的 `cargo llvm-cov --workspace` 中失败一次（`deliveries/p1-coordinator/metrics-sweep-3/cov-workspace-supplement-1-invalid-flaky-gateway-test.txt` 第 388 行起）。断言里 stdout 记录是 `out-0`…`out-253`，期望 `out-0`…`out-299`：前缀完整、顺序正确，只缺尾部。同一输出显示子进程自行退出（`ExitedBeforeHandshake { exit: "退出码 0" }`），进程组收束结果为 `OnTerminate`，没有走到强杀。

## 根因

`apps/desktop/src-tauri/src/gateway.rs` 的 `supervise` 收束进程组后只等日志写入者 1 秒：`let _ = tokio::time::timeout(Duration::from_secs(1), log).await;`（票 43 引入）。而 `Gateway::shutdown` 的文档承诺返回时“stdio 日志已写完”。`write_log` 每写一行都要经过阻塞线程池往返一次，测试的 600 行在插桩构建加整套测试并发的负载下要写 1 秒以上。超时后 `supervise` 返回，`shutdown` 随之返回，写入者还在后台继续写。测试这时读到的就是截断的日志。应用退出时（`main.rs` 的 `RunEvent::Exit` → `Host::shutdown`）进程接着结束，尾部日志会真的丢掉，所以这是产品缺陷，不是测试假设错误。

四种假设的核对：

| 假设 | 结论 | 依据 |
| --- | --- | --- |
| shutdown 不等日志任务 | **成立**：只等 1 秒 | 诊断探针：失败的运行全部超过这 1 秒，通过的运行没有一次超过 |
| 子进程被强杀，管道里的数据丢了 | 不成立 | 子进程以退出码 0 自行退出，收束结果是 `OnTerminate`；写满的管道会让子进程阻塞，它能退出说明输出都已进入管道或被读走，写入者读到 EOF 前不会丢数据 |
| 乱序 | 不成立 | 实际得到的记录是期望序列的完整前缀 |
| 测试假设错误 | 不成立 | 测试依赖的正是 `shutdown` 文档承诺的行为 |

诊断探针（临时代码，未提交）在超时分支打印 `[durio-probe]`。在插桩二进制上加负载跑 60 次：33 次失败，每次都有探针输出；27 次通过，都没有。原始记录见 `checks/diagnosis-probe.txt`，其中列出了带探针源码的 sha256；探针移除后源码恢复为基线。

## 修复

`supervise`：`terminate` 确认整组已消失（`OnTerminate`／`AfterKill`）后，组里已经没有进程能占着 stdio 管道，写入者写完余下的行就会结束，所以直接等它结束（`log.await`）。组里可能还有成员（`Lingering`／`Unconfirmed`）时，管道可能一直不关，仍只等 1 秒，避免应用退出卡死。`Gateway::shutdown` 的文档按实际行为改写。其他函数未改。

## 同类关机路径检查

- `write_log` 只有两个调用方：`gateway::spawn`（即本修复）和 `supervisor.rs` 的 `launch_supervisor`。
- 执行监督器丢弃了写入者的 `JoinHandle`，没有任何接口承诺它的日志在某个时刻已写完。写入者在运行时内独立运行，读到 EOF 才结束；Run 结束不会截断它。应用退出时 `Host::shutdown` 只调用 `close_supervisors()` 关闭 socket，不等监督器进程和它的日志写入者，进程退出时没写完的监督器日志会丢失。这属于“应用退出不等监督器收束”这一更大的生命周期问题，不是这里的 1 秒截断。本次没有改动，列为剩余风险交协调者判断。
- 宿主日志（`host.rs`）用 `std::fs` 同步写，并在写完后 `sync_all`，不存在这个问题。
- Gateway 自身不派生子进程（`packages/gateway/src` 中没有 `child_process`；bash 工具通过宿主执行），整组消失后不会有逃出进程组的后代继续占着管道。

## 证据

路径均相对本目录。

| 内容 | 路径 | 结论 |
| --- | --- | --- |
| 确定性测试 | `gateway::tests::shutdown_returns_only_after_every_line_the_gateway_printed_is_in_the_log` | current-thread 运行时只给 1 个阻塞线程。日志文件打开后，用一个阻塞任务占住这个线程，再让假 Gateway 打印一行并以 0 退出，等状态变为 `ExitedBeforeHandshake` 后调用 `shutdown`。如果阻塞线程还被占着时 `shutdown` 就返回，说明它没等日志写完，立即读文件；否则 3 秒后放开阻塞线程，等 `shutdown` 返回后再读。3 秒只用来在修复后的路径上放开阻塞线程，RED 判定不依赖它 |
| RED | `checks/red/`（计划 `plans/red.json`） | `TEST_FAILED`，panic 为 `shutdown returned before the gateway's last line reached the log: ""`。保存前手工连跑 20 次，20 次都失败，失败信息相同 |
| GREEN | `checks/green/`（计划 `plans/green.json`） | `PASS`：`gateway::tests` 共 26 个用例，包括新测试、原偶发用例、`the_log_writer_ends_only_after_its_last_line_is_on_disk`、`a_gateway_that_exits_on_terminate_is_not_killed_and_shutdown_returns_promptly` 和 `shutdown_collects_descendants_that_ignore_terminate_after_the_leader_exits` |
| 手工变异：恒只等 1 秒（即修复前） | `checks/mutant-always-bounded/`、`checks/compare-always-bounded.json` | `KILLED`，由新测试杀死 |
| 负载复现 | `scripts/stress-records-test.sh`；`checks/stress-before-fix.txt`、`checks/stress-after-fix.txt` | 同一脚本、同一机器、同样负载（llvm-cov 插桩二进制，8 个进程各跑 40 次原偶发用例，另有 3 个后台循环反复跑整个测试二进制）：修复前 **47/320** 失败，失败信息全部是 `stdout records incomplete or out of order`；修复后 **0/320** |
| 探索性压测 | `checks/probes/` | 用的是早期版本的脚本（还没有 `LOAD` 选项）。不加负载时普通构建 0/200、0/1600，插桩构建 0/800；手工起 3 个全量测试循环作负载后 101/320。说明只有重负载才会触发 |
| crapper | `checks/crapper-gateway.txt` | `supervise` CC 8，覆盖率 92.5%，CRAP 8.0；gateway.rs 内所有函数都低于 10 |
| dryer | `checks/dryer-gateway.txt` | No duplicate candidates found |
| mutator | `checks/mutator-gateway.txt` | 改动行上只发现 1 个变异点（第 244 行 `1 -> 0`），报告为 KILLED。手工复核**不成立**，见下一行。mutator 不会对 `matches!` 条件生成变异，这部分由上面的手工变异覆盖 |
| 手工变异：有界分支 | `checks/mutant-bound-zero/`、`checks/compare-bound-zero.json`；`checks/mutant-always-unbounded/`、`checks/compare-always-unbounded.json` | 两个都是 `SURVIVED`：把 1 秒改成 0、把条件改成恒为真。`Lingering`／`Unconfirmed` 分支在测试中走不到：`supervise` 固定使用真实平台，真实进程很难构造出 SIGKILL 后仍存活或探测失败的组。mutator 报的 KILLED 是负载下的误报 |
| pre-commit `pnpm check` | `checks/pre-commit-fix.txt` | 输入为提交 `2ee85347` 的暂存树，`{"status":"PASS",…,"exitCode":0}`；desktop 360 passed，新测试与原偶发用例都是 `ok` |

crapper、dryer、mutator、GREEN 和修复后的压测都在“基线加未提交修复”的工作区上运行，`gateway.rs` 的 sha256 都是 `18ee8a78…`，与 `2ee85347` 中的文件一致；每次手工变异后都恢复源码并 `touch`。

## 未覆盖与剩余风险

- 有界分支（`Lingering`／`Unconfirmed` 时只等 1 秒）没有测试覆盖，两个手工变异存活，原因见上表。要覆盖它，需要让 `supervise` 可以注入平台，这超出了本次最小修复的范围。
- 整组确认消失后不再设上限。如果以后 Gateway 派生出脱离进程组、又继承了其 stdout／stderr 的后代，`shutdown` 会一直等到这个后代退出。目前 Gateway 不派生任何子进程。
- 执行监督器的日志在应用退出时可能缺尾部（见“同类关机路径检查”），本次未处理。
- 修复前的 47/320 来自人为加大的负载；修复后的 0/320 只是佐证，行为结论以确定性测试和变异结果为准。

## 合并记录

### merge-1：并入 `codex/p1-remaining`（2026-11-03）

- 合并提交 `fccb8ad9`：把集成分支 `e8c9fadc` 并入本分支（基线 `0841b7a3`；其间集成分支合入票 62（迁移第 17 条）、票 56（迁移第 18 条，协议 v5）及文档）。
- 无文本冲突。`apps/desktop/src-tauri/src/gateway.rs` 自动合并：集成分支只把测试 `after_the_handshake_host_frames_reach_the_gateway_and_its_frames_reach_the_host` 改为 `RunEvent` 帧；本分支改动 `supervise` 结尾、`Gateway::shutdown` 文档并新增测试，两处不重叠。本分支不涉及迁移、协议、README／SYNC。
- 定向检查：`cargo test -p durio-desktop gateway::` 26 passed，含 `shutdown_returns_only_after_every_line_the_gateway_printed_is_in_the_log` 与 `both_output_streams_reach_the_log_as_complete_records`。
- pre-commit `pnpm check`：`checks/merge-1/pre-commit.txt`，`{"status":"PASS",…,"exitCode":0}`；desktop Rust 393 passed／10 ignored，上述两个测试均为 `ok`；supervisor 13 passed（含 `when_the_control_connection_ends_running_commands_stop_and_the_supervisor_exits`）；node 测试 219／32／36 全部通过。
