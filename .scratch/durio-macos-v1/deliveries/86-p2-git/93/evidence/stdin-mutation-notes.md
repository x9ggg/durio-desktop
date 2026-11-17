# stdin 关闭存活变异的调查

日期：2026-11-14。实际当前变异为 `GitPanel::dispatch` 的 `supervisor.input(exec_id, vec![], true)` 改为 `false`。第一轮实际存活，不能因普通子命令不读stdin就直接判等价。

本机系统Git为`2.54.0 (Apple Git-157)`（早先真实命令探查见`git-command-semantics.json`）。只读核对上游固定`v2.54.0`源码后发现：

- [fsmonitor.c](https://github.com/git/git/blob/v2.54.0/fsmonitor.c#L146-L174) 的`query_fsmonitor_hook`调用`capture_command`，没有为输入设置独立重定向。
- [run-command.h](https://github.com/git/git/blob/v2.54.0/run-command.h#L243-L248) 的该包装把NULL输入交给`pipe_command`；[run-command.c](https://github.com/git/git/blob/v2.54.0/run-command.c#L1341-L1394) 只在提供输入时创建输入管道。保持默认0的输入描述符表示继承父进程输入，见[同一头文件](https://github.com/git/git/blob/v2.54.0/run-command.h#L79-L96)。因此fsmonitor可能观察Git继承的stdin，构成真实可测差异。
- 普通hook使用另一条路径：[hook.c](https://github.com/git/git/blob/v2.54.0/hook.c#L395-L424) 默认无stdin，特殊feed/file另行提供；普通filter则由[convert.c](https://github.com/git/git/blob/v2.54.0/convert.c#L601-L658)用独立管道送入文件内容。原filter回归不能替代fsmonitor的stdin事实。

采用原有真实仓库/监督器接缝：在临时仓库配置一个fsmonitor程序，以Fcntl非阻塞读取直接记录EOF或OPEN，再返回合法fsmonitor响应。它不以等待时限、工具超时或零测试作为失败；不使用替代Git二进制，也不引入新的测试入口。上游分析只指导夹具，最终判断必须以本机真实Seatbelt运行的基线与变异证据为准。

真实 22 例基线已通过；候选产生明确 `PANEL_STDIN_OPEN`，基线为 EOF，目标断言失败并由 comparison 判定 K。`mutation-audit-final.json` 绑定当前接受原件；原存活记录保留，不改写为等价或早先已杀死。
