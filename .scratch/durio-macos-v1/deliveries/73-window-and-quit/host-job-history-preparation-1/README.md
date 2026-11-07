# 下一只读清单：Job与恢复未知事实

当前172实际WIP输入逐字节保存在source-before，非HEAD树。这里保存实际job-case.rs/history-cases.rs、两个已有测试模块的拟修改完整源、2RED+1positive-control exact计划和binding；尚未应用、编译或运行。应用后应为173输入，生产投影尚未补本组缺口。

- Job：复用实际Host/Pi/FakeUpstream kept-dev-server；经真正answer_approval批准这一次loopback监听（不写SQL规则），用户keep_service保留实例，显式release令来源Run正常完成。记录服务实例/监督器pid+started，切到别的Workspace后review/cancel，实际HTTP200证明同一服务仍工作；stop-serving文件让原serve.pl自己exit0，alarm20只作期限守卫（91无效），要求Collected forced=false、无停止意图，再断言实际Job ID/原根/Active，来源Run不能再当live。没有额外信号或重启。
- Unknown历史RED：沿72原left_running(None)及真实Host重开链产生Unknown ToolCall/Pending OS事实；无历史进程启动，不对PID发信号。review/cancel不能自动72-A解除或改成Collected；当前Gateway/自检正常收束后，原未知事实仍保留异常marker并以真实Tool ID/原根/Unresolved出现，不能漏掉或说当前命令仍在运行。
- 已解除历史正对照：同来源，经实际confirm_process_release显式用户入口提交事实，再review/cancel。保持Unknown+OS Pending与适用的用户事实分别存在，允许原已决clean exit，不能把这条历史再提升为Active/Stopping/Unresolved。允许清单不列非阻塞历史或以Ended单列；不把用户事实当OS收束。

正常Host Gateway/supervisor结果及捕获当前进程的身份结束先审计，之后才做业务断言；历史未决是持久事实，不能把预期的unsettled问题混同当前Child清理失败。其余数据/home/Library/Keychains/工具链/ProtectedDirs均自建，真实self_check/正常supervisor_program保留，默认数据/真实Keychain/provider/信任修改/签名/TCC禁令不变。本轮许可的内存localhost CA只用于测试客户端。无Fx/backstop/override或PID/组清理。

尚未覆盖恢复Unknown Terminal/Job或Unrecorded Attempt的完整分类，也未覆盖完整stop-owned/final/cancel/所有记录Join。它们仍沿HOST-STOP-NEXT逐实际来源补，不用这三项外推整票完成。
