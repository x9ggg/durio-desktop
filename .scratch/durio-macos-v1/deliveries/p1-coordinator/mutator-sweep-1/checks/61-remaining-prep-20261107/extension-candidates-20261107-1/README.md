# #61 其余 12 点：静态源码候选

状态：**source-only 静态通过；未编译、未运行、没有 baseline／RED／K／S**。原 8 点和独立 F2 回归走 [新产品最小包](../CONTINUATION-20261107.md)；本目录不进入其执行窗口。

旧源 pin `017b0a5b1eb6da79bf5c81d1f42c77198632d477` 上的候选实际源、完整补丁、20 点重映射与全源 SHA 保存在 [source-only-017b0a5b-1](source-only-017b0a5b-1/)。该源 worker 是本树自己的 `target/mutation-workers/61-extension-source-only-017b0a5b-1`，没有 Cargo target、runtime 安装或执行。新产品 pin `7511556b` 需要新的 foundation／prepare 适配并另建 bound／worker，不能沿用旧 pin 身份。

| 点 | 场景 | 有限来源与结束 |
| --- | --- | --- |
| RM55 | wire-repeat-first | 真实 Pi gated-write 到达实际未保存缓冲门控后，独立控制 peer 在同一认证 Unix socket 重放首步。第一条命令尚未派发，重复登记失败不会靠强停命令结束。回答实际门控或保留其已撤回事实，正常产品结束。 |
| files r27 | wire-overlap | 真实 edit step0 读取 FIFO，确认 reader 后请求实际暂停；控制 peer 在同一 socket 注入重叠 Abandon step1。冻结实际消费结果；自然写入 FIFO 并关闭后才正常继续和结束。 |
| files r31 | wire-nonread-edit | 真实 Pi edit 的实际 ToolCall／Trace，控制 peer 显式把首步改为成功非 Read 的 List，合成目录列出的字节与 marker 一致。Pi 据实际输出自然产生后写；检查磁盘、ToolCall 与实际 dispatch，不能用私有 read 字段断言替代业务。 |
| pause r40／41 | F3-pause-result | 真实 last FIFO read、实际暂停、自然 EOF；观察真实 Paused 或真实后续上游请求／终态。没有观察到暂停本身不作 K；截止均 INVALID。 |
| files r36–39 | F4-two-edit-runs | 两个真实 edit-unmatched Run。独立按 Run lane 扣住首个 step>0 及该 Run 全部后续原帧，不改 seq／内容；正常 stop 第一 Run，保留产品 fallback 后的原始业务状态，检查另一 Run 未被结束。业务快照后逐 lane 原序释放。 |
| pause r42 | F5-halted-edit-result | 真实 nonlast FIFO edit read，实际暂停、自然 EOF、Paused 后正常 stop；只读观察实际 unfinished ending callback 返回，保存此后 RunChanged id，正常收束后断言其属于原 Run。 |
| RM56／57 | wire-total-decision | 独立 match-arm literal 点，静态怀疑非穷尽。需要实际 E0004 compiler-message 与 source／argv 绑定才归 `INVALID_COMPILE`；本包不会为这两点生成 K compare。 |

前 3 行属于**显式控制协议健壮性输入**，不是 Pi 1.4 串行 Operations 自然产生的行为，也不扩大原生产 Pi 可达性结论。`measurementMain.ts` 仍运行真实 Pi、真实 `runControlChannel` 与宿主认证 socket。没有私调 `receive_tool`，没有 SQL 造 proposal／ToolCall，没有写 `gate.tools` 或伪造工具回复。

FIFO 释放内容在 Run 开始前登记，writer 由外层 Fx 持有；body panic 后仍先写入合成内容并关闭。按 Run frame lanes 在原 Gateway 进程内同步独立排队，扣住一个 Run 不阻塞其他 Run。统一正常释放先清空全部 FIFO writer／原序 lane，再只读等真实命令自然结局，随后正常产品 stop／Gateway shutdown；资源 proof 和正 PID＋start identity 审计完成后才进行业务断言。没有额外裸 PID、组信号、KILL 或数据库枚举清理。

资源 helper 已支持双 Run 的按实际 dispatch 身份配对，不假设并发事件相邻。原始持久 `Running` 仅作为业务事实保存，不替代资源证明，不弱化 NotStarted 要求。任何超时、信号、编译、资源缺失或源码漂移都是 INVALID；actual K 仍需相同精确失败用例的预声明业务诊断、fresh baseline、恢复后结果、artifact audit、项目 compare 和 root 原因核对。

静态验证只包括私有 Node `--check`、Python AST、Rust tree-sitter AST、源补丁生成与本树只读源码核对。尚无 runtime bundle／执行授权；`prepare.py`／`audit.py`／`verify_static.py` 是下一轮重绑的候选模板。动作见 [LOG](LOG.md)。
