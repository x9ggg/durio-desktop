# 59：真实进程组收束 EPERM 调查计划

起点 `676479febb2c741e254f22417c06ad1bcbb8ab00`；独立分支 `codex/p1-fix-59-group-eperm`。此阶段仅核对源码、既有证据并准备有限诊断；尚未编译或执行新测试。重型检查窗口由协调者串行安排。

## 已有失败与事实

首个实际失败保留在 [03-commit-68](../../p1-coordinator/merge-quality-20261106/serial-20261106/03-commit-68/)，归属回执为 [03-failure-origin.json](../../p1-coordinator/merge-quality-20261106/serial-20261106/03-failure-origin.json)。原始字节不改写。

用例 `a_background_writer_that_ignores_the_stop_is_killed_after_the_grace_while_the_leader_is_held` 在原 `supervisor.rs:434` 得到 `Pending { running: [], detail: "无法查看进程组成员：Operation not permitted (os error 1)" }`，预期 `Collected { forced: true }`。相同二进制和 147 份 Rust/Cargo 输入此前两次通过。失败输出没有具体 PID，不能事后确定是哪次内核查询被拒。

`running_members` 的统一错误包装覆盖成员枚举、单 PID BSD 信息与 `killpg(0)`，当前文案不足以区分来源。`confirm_owned_group` 已经在保留 Owned leader 身份、独立等待退出后只读重核；新调查不得删除此身份保护或把真实权限拒绝视为已消失。

## 竞争解释与可证伪信号

1. 单 PID 的 `proc_pidinfo` 在成员退出期间被拒。预测：拒绝日志落在具体 PID 的普通／含退出成员 BSD 查询，后续有限只读观测可区分同一身份已经退出、持续拒绝和身份变化。
2. `killpg(0)` 在仅剩退出成员时被拒，而同组僵尸证明未能成立。预测：BSD 查询无权限错误，拒绝来自组探测；随后两次非空成员快照或逐成员 zombie 查询会出现可记录差异。
3. 持续的真实权限拒绝。预测：在进程仍运行或已退出且身份保持时，同一入口持续拒绝；应继续保留 Pending，不靠重试改成成功。

Apple 固定 XNU 的 [libproc 包装](https://github.com/apple-oss-distributions/xnu/blob/f6217f891ac0bb64f3d375211650a4c1ff8ca1ea/libsyscall/wrappers/libproc/libproc.c#L40)把 `proc_listpids` 系统调用失败转换为 0，当前 `list_pids` 仅处理负数错误。这是独立的错误约定疑点，尚未通过本机有限拒绝探针证明，也不是本次 EPERM 来源的结论。[内核 BSD 查询](https://github.com/apple-oss-distributions/xnu/blob/f6217f891ac0bb64f3d375211650a4c1ff8ca1ea/bsd/kern/proc_info.c#L2046)和[权限分支](https://github.com/apple-oss-distributions/xnu/blob/f6217f891ac0bb64f3d375211650a4c1ff8ca1ea/bsd/kern/proc_info.c#L2980)仅用作机制参考，不声称等于本机当前内核源码。

## 首轮有限实验

复用现有 Supervisor Host、Seatbelt、Stop 和 Finished 路径，保留 1500 ms grace、500 ms 的 leader/writer 状态观察与全部原断言。只把诊断副本中的无限 writer 改为：

```bash
(trap '' TERM; SECONDS=0; for ((i=0; i<500 && SECONDS<8; i++)); do echo x >> writer.log; sleep 0.02; done) &
echo $! > writer.pid
echo $$ > shell.pid
wait
```

writer 仍在 ready 前忽略 TERM，并以相同的 writer/sleep 关系经过真实 Stop；同时有有限迭代和自然退出截止。原无限 fixture 的原字节另存，不以替换后的运行冒充原输入完全相同。

临时 `[DEBUG-59-EPERM]` 仅记录区分上述解释所需的边界：BSD 查询失败时的 pid、include_exited、返回长度和原始 errno；成员枚举的零返回或错误；`killpg(0)` 拒绝；stop_group 和 Owned 重核的结果。先保存 errno，再打印，原返回值和保护分支保持不变。不添加盲重试，不跳过生产保护。

启动后记录本次 leader、writer、supervisor 的正 PID、启动时刻和 Workspace cwd。只跑 [单次计划](plans/bounded-writer.json)；若未复现，保留该样本并报告，不自行扩大到二十轮。诊断记录不是变异杀死证据。

## 失败后的有界收尾

正常产品 OwnedChild 保有未回收身份时，既有 Stop、killpg 与 kill_on_drop 仍是本次测试的一部分。诊断测试即使断言将失败，也先等待有限 writer 自然退出并保存同一身份的最终观测，再报告失败。不给未知进程发送信号；额外手工清理仅在核实 starttime、cwd 和身份后对正 PID 逐个 TERM，不发组信号或 SIGKILL。

取得可定位的失败后，才选择最小修复和必要回归。真正的 EPERM/EACCES 必须继续 fail-closed；任何收束结果都仍须由已消失或整个身份集合的退出证据支持。
