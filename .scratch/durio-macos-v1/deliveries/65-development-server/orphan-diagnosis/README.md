# serve.pl 孤儿的机制（2026-11-04，协调者核对第 3 项）

结论：**两者都有，但根因相同，且产品退出路径确有缺陷**。宿主对每个执行监督器的句柄是 `tokio::process::Child`
（`kill_on_drop(true)`，`supervisor.rs` `launch_supervisor`），由 `run_channel` 任务持有。宿主运行时一旦丢弃，
该任务被取消、句柄随之丢弃，监督器被 SIGKILL，来不及在控制通道 EOF 上终止并收束它的交互会话；宿主自己的
`collect_orphan` 也在同一任务里，同样没机会运行。交互进程在自己的会话／进程组里，不随监督器的进程组被收束。

| 情形 | 证据 | 结果 |
| --- | --- | --- |
| 应用退出顺序：`Terminals::close()`（旧，只发关闭原因不等待）后立即丢弃运行时——即 `Host::shutdown` 之后进程退出 | `checks/red-host-quit`（`a_dev_server_still_running_when_the_app_quits_is_collected_not_orphaned`） | 服务存活为孤儿：**产品缺陷** |
| 同上，但关闭后在运行时内等 3 s 再丢弃 | `variant-wait-after-close.txt` 第一项 ok | 监督器与宿主有时间收束：不留孤儿 |
| 不关闭直接丢弃运行时（用例在停止服务前 panic 的情形） | `variant-wait-after-close.txt` 第二项 FAILED（`outlived the host`） | 孤儿：测试夹具情形；产品里只在宿主未经 `shutdown` 的异常退出（panic）时出现 |

处置：
- 产品：`Terminals::close` 改为 async，关闭全部实例的监督器后等各实例记下结局（上限＝停止宽限＋强制等待＋余量），
  `Host::shutdown` 等它返回：`checks/red-host-quit` → `checks/green-host-quit`。原生 ⌘Q 观察见 `native-2/`。
- 夹具：`terminal::tests::Fx` 的 `Drop` 按记录的组长收回仍未结束的实例（组与会话）；`fixture-drop-after-panic.txt`：
  服务运行中 panic 的临时用例结束后无 PPID 1 的 serve.pl（临时用例已删除）。被外部强杀（mutator 超时）的测试进程
  不会运行 `Drop`，仍可能残留，需按 PGID 收回。
- 范围外观察（未改）：Run 的一次性命令同样在各自进程组里，`RunManager::close_supervisors` 若也不等待，应用退出时
  可能有同类竞态；交协调者判断是否另开（票 59／73）。
