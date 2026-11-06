# 有限资源证明与业务快照

这是后续实际运行必须满足的规则；本阶段没有 runtime proof。

## 来源与冻结

五个变异场景和独立回归均从真实 Manager 提交输入，经真实 Gateway／Pi 1.4.0／合成 HTTPS 假上游和实际文件 Operations。`receive_tool` 消费观察仅复制实际计算后的 key／step／accepted，不阻塞、不改请求、不造 proposal、不选择回复。`wire-second` 的 step1 原始帧来自 Pi 在实际 step0 输出交还后产生的 `Abandon`；它的存在和消费结果分开观察。

每个 body 只冻结真实业务快照：Run、ToolCall、实际 frame、门控身份／文件／busy、磁盘、输出记录、上游请求与真实受理事实。业务要求在外层 `run` 完成清理和 proof 后断言。body 中缺少必要到达事实或等待上限为 `measurement_61_fixture_invalid`；没有将等待超时当作 K。

F2 单一故障只对合成库 `buffer_decision` INSERT 生效，ToolCall 结束记录仍然可写。原始 `Running` 可以作为资源已释放后的业务失败保留；它不是正确终态，独立回归和 r29 场景要求 `NotStarted`。

## 正常释放

外层捕获 body 的 panic 后仍执行同一释放路径。只从本 Fx 实际事件中收集 Asked id，经正常 `Buffers::answer(WriteFirst)` 释放；已回答／撤回的拒绝保留。只读 `measurement_pending` 必须归零。

对本 Fx 实际受理、仍为 Accepted／Running 的 Run 请求正常 `stop_run`，保存每个返回值；它不改变已冻结的业务快照。F2 应自然结束；`wire-second` 在冻结受理结果后使用这个正常停止，以有限结束被忽略的真实下一步。任何异常等待后同样先正常 stop，不造 ToolExecFinished，不改私有 FileCall。

正常释放等待最多 400×25ms；未归零是 INVALID。随后正常 Gateway shutdown／Fx Drop，保留原生产 OwnedChild／Supervisor／Gateway 的回收策略。只为测量实例移除 Fx 的额外裸 PID、进程组、数据库枚举清理；不改变真实生产策略。

## 实际只读 proof

最多 320×25ms 只读等待以下事实，缺失任一项为 INVALID：

1. 本 Fx 所有已接受 Run 不再 Accepted／Running，所有实际 Attempt 不再 InFlight；每组应恰有一个实际受理 Run。
2. 每个实际派发的文件步骤都有配对的原始 dispatch／`ExecOutcome::Finished`，key／ToolCall／step／command／Supervisor 一致。要求真实 `ExecExit::Code`、正 leader、实际 start identity 和 `Collected { forced: false }`；所有 leader 已结束。
3. 无派发的分支允许零 command pairs，例如门控记录失败或首步已被消费并明确拒绝；这是待验证业务路径，不要求伪造一次执行。非 last 的真实读同样保留原始完成事实，不用持久化 ToolCall 终态替代其进程证明。
4. 只观察实际已拥有的 Supervisor spawn registry、Gateway Child 和 FakeUpstream Child：正 PID＋start 身份先记录，正常 shutdown 后均不再运行；PID 复用保守失败。只对本 Fx 合成 data 的 fake registry 做正 PID 只读审计，登记 PID 不进入信号或清理入口。
5. Drop 前 active exec、unsettled writer、pending gate 均为零；正常收束后合成 exec `tmp/` 空。
6. 本 scope 不创建 Terminal；实际 Workspace terminal 列表及 unended terminal leader 记录均为空。不存在隐藏 frame lane、FIFO 写端或 fixture actor。

proof 的 `case` 必须与该精确失败／成功用例的业务快照和 binding 相同。持久 ToolCall 的业务状态另存为 `tools_business_snapshot`，不作为资源证明的替身。

## 外层异常与结果

900 秒 wrapper 上限只是 INVALID 截止。仅在捕获的本次真实后代、正 PID、start、原记录 cwd 和再次读取 cwd 全部匹配精确 worker／target／独占短根时，才可能逐 PID TERM；任何介入均 INVALID。没有组信号、KILL、未知 PID 或按数据库清理；阻止清理和保留现场均如实记录。

audit 必须在下一次 build 前保存该次 Cargo compiler-artifact 的实际 executable SHA、owner／device／inode／size、hash 前后身份，以及新 worker 的 manifest／src path。mtime 单独不证明缓存新鲜。默认捕获和 `--show-output` 保证资源／业务标记来自同一精确 FQN；无关用例打印不能提供证明。

新 baseline PASS、单点确实运行、精确失败目标与预声明诊断、完整 proof、正常 `command_complete`、恢复后检查和项目 compare 全部具备，才可由 root 核对为 K。SURVIVED 也要求完整 proof。独立 F2 回归的实际业务失败可成为有效 RED；它不得被归为 K，也不能被弱化后继续测量。所有失败、无效、存活、旧 pin 和旧 runtime lock 原件保留。
