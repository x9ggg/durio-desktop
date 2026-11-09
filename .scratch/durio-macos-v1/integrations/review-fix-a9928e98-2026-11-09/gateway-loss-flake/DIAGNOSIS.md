# gateway-loss flake 诊断（2026-11-09）

对象：`run_manager::tests::services::when_the_gateway_is_lost_the_runs_server_is_taken_down_with_it`
在 INT 53 整合的 check-1 中失败一次（`a9928e98:.scratch/checks/int53-merge-20261109/check-1/stdout.txt:1643-1655`）。
工作树：`durio-p1-repair53-batch-user-provenance`，HEAD `c66b8f9203e6f0b4fb78bd6b9df9946570f5c44c`，没有改产品代码，也没有建分支。

## 结论（未确认根因）

1. **失败发生在准备阶段，Gateway 还没被 kill。** panic 位置 `services.rs:343:24` 在 `Asking::output`
   （`records.output.expect("the call's output")`）。它是在 `Asking::started`（`services.rs:356-360`）的
   `assert!` 组装失败信息时被调用的。也就是说，`dev_server start` 这次 ToolCall 已经结束，状态不是
   `Exited { exit_code: 0 }`，而且没有记录输出。用例后面的 `kill -9` 网关、`stop_reason == "Gateway 已断开"`、
   `!serving(port)` 这几步都没执行到。
   → 这次失败**不能作为**「Gateway 丢失后 dev server 没被收掉」（票 59／65）的证据。
2. 启动请求结束却没有输出，只有 `NotStarted` 这一类（`run_manager/services.rs::start_service`／
   `run_manager.rs::authorize_tool`）。可能的来源有：端口占用（`Terminals::port_free`）、工具链不可用、
   `until_halted`（Run 已停止或出现缺口）、执行监督器拉起或握手失败（`HANDSHAKE_TIMEOUT` 5s）、
   `launch_for_run` 失败、派发点 Halted。真实的 detail 在 `{tool:?}` 里，但失败信息本身先 panic 了，
   detail 被吞掉，**原件里没有留下原因**。这是测试辅助函数的可诊断性缺陷。
3. 对照失败日志：只有隔离自检、自检监督器收束、Gateway Connected 三行。和通过时的 `--nocapture` 输出相比，
   缺少「Gateway 断开」及其后的各行，与第 1 条一致。

## 复现

| 运行 | 负载 | 结果 |
|---|---|---|
| INT check-1／check-2／hook（原件） | `cargo test --workspace` 默认线程 | 1 失败 / 3 |
| INT rerun-b 单跑（原件） | 单用例 | 0 / 5 |
| 本次 stress-1..8（check:evidence） | 全量 desktop bin，`--test-threads 16` | 0 / 8（974 passed） |
| 本次 stress32-1..8（check:evidence，带临时 `[DEBUG-gw53]` 诊断，已撤） | `--test-threads 32` | 0 / 8（974 passed） |

这次共跑 16 次全量（约 31 分钟），一次也没复现。失败率可能低于约 1/17，目前无法估计。
已在时限内停止。

## 已排除或削弱的假设

- **端口 TOCTOU（`free_port` 释放后被别人占用）**：实测 macOS 回环 `bind(0)` 按顺序分配
  （2000/2000 递增 1，`checks/portrate.py`），全量测试负载下计数器约 47 端口/s（`checks/portrate.log`），
  绕回一圈约需 350s，远大于这个用例从 `free_port` 到 `port_free` 的秒级窗口。由临时端口复用造成冲突的可能性很低，
  但还不能排除机器上其他进程显式监听同一端口。
- 未排除：在负载或外部干扰下，执行监督器握手超过 5s，或者 held Run 被停止。前者属于产品的超时路径，
  但返回 `NotStarted` 本身就是规格要求的行为。

## 建议（未实施）

- 最小改动，只改测试：`Asking::started` 的失败信息不再调用会 panic 的 `output()`，改成打印
  `tool_call_records(..).map(|r| r.output)`（Option）。这样下次失败时 `NotStarted { detail }` 能留在原件里。
  这是诊断改进，不是修复。
- 等拿到 detail 再判断：若是端口占用或握手超时，属于测试或环境问题（例如重试或延长测试时限）；
  若是 Run 被停止或出现缺口，再按产品问题开 RED。

## 证据

`checks/`：`stress-plan.json`、`stress32-plan.json`、`stress.sh`、`run.log`，各轮
`stress-N/`、`stress32-N/`（receipt、stdout、stderr），以及 `portrate.py`、`portrate.log`。
