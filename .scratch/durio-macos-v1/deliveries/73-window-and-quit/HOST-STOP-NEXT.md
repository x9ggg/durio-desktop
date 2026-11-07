# 12 GREEN 后的下一行为切片准备

复用现有 preparation / HOST-ADMISSION-NEXT，不重新扩展产品决议。当前 candidate1 的169源保持冻结；这里仅记录下一组真实入口和资源约束，尚无新测试源码或运行授权。

1. **完整 review 对象。** 复用实际 Host + self_check + Gateway/Pi/FakeUpstream；合成环境来源闭包不触真实 credentials。经 Host 自己的 inspect/register 登记两个确切合成工具。真实 Run / 已派发 ToolCall / retained Background Job 与等待中的 ModelRequest 分别来自既有 shell-gated、kept-dev-server 和受控上游场景；request/repeat 只读不 stop，完整列出实际 IDs/Workspace 根，正常释放上游、停止自有实例并收束后再断言。恢复未知对象用既有 left_running/reopen 原来源；已 ended/Collected 排除，Pending 未解除列为未决，72-A 已适用用户解除只改变占用依据，不能写作 OS Collected 或再当当前 live。
2. **首次确认只停工作。** 新的真实 `Host.confirm_quit` 入口先有明确拒绝的可编译骨架，再以两个 Workspace 的有限 Pipes 做业务 RED。确认在同一 Lifecycle 门禁内封受理并捕获 / 请求停止原 targets；不能在 cancel 之后重新扫到新请求并停止。等待实际命令 / collection / 记录，Gateway、relay 和查询入口仍活着；取消后只有新 terminal/Run 可受理，旧活动不复活。capture Gateway、supervisor、command 的 pid+started_micros；所有自然释放与正常 shutdown 在业务断言前，无 Fx backstop 或裸 PID/组信号。
3. **final/cancel 两种真实顺序。** 用同一真实 Host 和本次 Gateway 身份，在不可逆提交前后各一个 cfg(test) 扣点：cancel 先赢，finish 不得 shutdown，marker 非空且同 Gateway/新终端可用；committing 先赢，cancel 返回明确拒绝，放闸后实际 Gateway/监督器/记录完成才 Exiting 和清 marker。不是只对 reducer 断言。
4. **提交后的真实失败。** 在 committing 扣点之后把自建 `exit.marker.partial` 变成目录，制造实际 marker 写失败。finish 必须返回 Pending、保留同一真实失败 / 非空 marker；Gateway 已停止要如实显示。返回后文件 / 草稿仍可用，新的执行按实际关闭能力拒绝。重复 finish 不能把取走 Gateway 当干净；只有 Pending 中第二次显式 force 才 Exiting，异常依据不清。现有日志 EISDIR / marker 原件继续复用，不能冒充新的原始 RED。

实际所有权仍有以下接缝，后续逐项用真实来源 RED 收紧：

- `RunManager::drive` 的 Join 当前丢弃，且 self 持 relay sender；不能靠等待 channel 自然 close。最终提交关闭控制面后须显式结束并排空已到 Gateway / relay 事件，保留真正记录失败。
- Relay accept / accepted HTTP connection / exchange / pump 各是不同任务；已决定发送的 exchange/pump 不能因 Provider 断开而丢真实结果。未完成的 Attempt 是未决，不能假造取消远端完成。
- Terminal follow / service watch、工具结束记录和 Change Batch settle 需保留完成 / 错误依据。Supervisor 的 Channel/Log/Launch Join 完成不等于消费者持久化完成。
- 首次 stop-owned 不能调用当前最终 `Host.shutdown` 关闭 Gateway/Hub 取得结果。Ready 之后的 final commit/cancel 必须在 Host/Lifecycle 同一把原子门禁裁定，不能依赖前端 disabled。

不引入新执行平台；在现有 Host / RunManager / Terminals / Relay 的所有权内保留句柄和结果，Lifecycle 继续是共享退出身份与受理状态。遇到新的产品分歧交 root，不重新问已决定的 73-A。
