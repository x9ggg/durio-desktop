# 回归修复：Gateway 日志写入者结束前未 flush

P1 剩余票授权内的相关回归修复，不对应新票号。分支 `codex/p1-fix-gateway-log-flush`，基线 `1a4293df3ad01c9edbb40fa760fadb910434877d`。

Implementation commits:

- `66ddaabb` fix(gateway): the log writer flushes before it ends

## 根因

`apps/desktop/src-tauri/src/gateway.rs` 的 `write_log` 用 `tokio::fs::File::write_all` 写子进程日志。tokio 的文件写入先把数据拷进内部缓冲，交给阻塞线程池执行，`write_all` 随即返回。`write_log` 写完最后一行后直接结束，`JoinHandle` 完成时这次写入可能仍排在阻塞池中，句柄丢弃也不会等待它。机器负载高时阻塞池调度变慢，`the_log_writer_finishes_once_both_streams_close` 在 writer 结束后立即读文件，就会看到缺行（已知表现是缺 `out-line`，原始输出见 `deliveries/69-model-settings-keychain/checks/merge-1/pre-commit-attempt-*-gateway-log-flake.txt`）。

打开失败时直接返回，不存在待落盘数据。写入错误与修复前一样忽略；`flush` 会带出上一次写入的错误，也一并忽略，行为没有变化。

同类检查：`rg "tokio::fs|OpenOptions|BufWriter|write_all"` 显示 `apps/desktop/src-tauri/src` 和 `crates` 下只有 `write_log` 一处使用 tokio `File`。其余异步 `write_all` 写的是 Unix socket 或管道，没有内部缓冲，`write_all` 返回时数据已交给内核；同步写入用的是 `std::fs`。因此没有其他位置需要修。

## 修复

`write_log` 在两路都 EOF 后执行 `let _ = file.flush().await;`，等最后一次写入完成后才结束；文档注释同步改为“已写的行全部落盘后结束”。

## 证据

| 内容 | 路径（相对本目录） | 结论 |
| --- | --- | --- |
| 确定性测试 | `gateway::tests::the_log_writer_ends_only_after_its_last_line_is_on_disk` | current-thread 运行时只配 1 个阻塞线程；日志文件打开后，测试用一个阻塞任务占住这个线程，再让子进程输出一行。没有 flush 时，writer 会在写入仍排队时结束；有 flush 时，writer 要等测试放开阻塞线程后才结束。两种情况都在 writer 结束时立即读文件。500 ms 超时只用于在修复后的路径上放开阻塞线程，不参与 RED 判定 |
| RED | `checks/red/`（计划 `plans/red.json`） | `TEST_FAILED`，panic 为 `the log writer ended before its last line reached the file: ""`；保存前手工连跑 20 次，20 次都失败 |
| GREEN | `checks/green/`（计划 `plans/green.json`） | `PASS`：新测试与原偶发用例 |
| 删除 flush 的变异 | `checks/mutant-no-flush/`、`checks/compare-no-flush.json`（计划 `plans/mutant-no-flush.json`、`plans/compare-no-flush.json`） | `KILLED`，杀死该变异的是新测试 |
| 负载复现 | `scripts/stress-old-test.sh`；`checks/stress-before-fix.txt`、`checks/stress-after-fix.txt` | 4 进程 × 250 次运行原偶发用例：修复前失败 29/1000，修复后 0/1000（同一脚本、同一机器） |
| crapper | `checks/crapper-gateway.txt` | `write_log` CC 7，覆盖率 96.9%，CRAP 7.0；`open_log` 3.0；gateway.rs 内所有函数都低于 10 |
| dryer | `checks/dryer-gateway.txt` | No duplicate candidates found |
| mutator | `checks/mutator-gateway.txt` | `write_log`／`open_log` 共 7 个变异点，测试命令限定 `gateway::tests`，7/7 KILLED。mutator 不会在 flush 语句上生成变异，这一处由上面的手工变异覆盖 |
| pre-commit `pnpm check` | `checks/pre-commit-fix.txt` | 输入为提交 `66ddaabb` 的暂存树，`{"status":"PASS",…,"exitCode":0}` |

crapper、dryer、mutator 和压力测试都在“基线加未提交修复”的工作区上运行；源文件内容与 `66ddaabb` 中的 `gateway.rs` 一致（mutator 运行前后 sha256 相同）。

## 未覆盖与剩余风险

- 原偶发用例在修复前的 1000 次运行中只失败 29 次，所以 0/1000 只是佐证；行为结论以确定性测试和删除 flush 的变异结果为准。
- 写入错误与 flush 错误仍不上报，保持修复前的行为；本次没有改变日志的错误处理。

## 合并记录

### merge-1（2026-11-03）

- 把集成分支 `codex/p1-remaining`（`f5f9bd17`，含票 51 的迁移第 15 条、notify 依赖、编辑器／缓冲改动及 docs 提交）以 `--no-ff` 并入本分支 `d895231b`，合并提交 `c5c79693`。
- 无文本冲突：自基线 `1a4293df` 起集成分支未改 `apps/desktop/src-tauri/src/gateway.rs`；本修复不涉及迁移与协议，`MIGRATIONS` 与协议生成物均取集成分支原样。合并带入的 README／SYNC 改动全部来自集成分支。
- 合并后定向测试 `cargo test -p durio-desktop gateway::tests`：25 passed，含 `the_log_writer_ends_only_after_its_last_line_is_on_disk` 与 `the_log_writer_finishes_once_both_streams_close`。
- 合并提交的 pre-commit `pnpm check`：`checks/merge-1/pre-commit.txt`，`{"status":"PASS",…,"exitCode":0}`，其中两条新／相关用例均为 `ok`。
