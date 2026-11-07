# 首个Run记录失败不能短路其余独立对象（仅静态）

root指定的具体点：Host.request_quit_stops按Run stop_run?再按Terminal request_quit_stop?，首错误使后续对象被跳过；Life.begin_stop_with已经封受理/推进epoch/置Stopping，work?返回时未发布problems或可再次决策的Pending。不得回滚已发生停止，也不能伪造未写成的Run.stop_request。

## 同一真实入口与两个对象

case.rs拟放`recovery::quit::resources::full_stop::partial_failure` child，只追加mod，复用前一组已真实验证的explicit-exec probe/ResourcesFx，不复制整源/改产品。一个真实已派发Run trap命令（leader==script PID、exit5）；另一Workspace的真实独立Terminal（inline TERM trap安装后写自身PID、exit7），都ready后注入**stop.rs现有同一触发器**：

```sql
CREATE TRIGGER fail_stop BEFORE UPDATE OF stop_requested_at ON run
BEGIN SELECT RAISE(ABORT, 'injected stop record failure'); END
```

只破坏Run stop意图持久化，不破坏Terminal表停止/结果登记，因此第二对象是否实际尝试具有明确oracle。来源不是fake返回Err，也不创建额外PID或组清理。Terminal脚本finite12s/正常go，expiry91仍INVALID，沿现有时限。

调用真正Host.confirm_quit，保存at-reply Life、Run、Terminal事实。若Terminal没有stop事实，不等待必然不存在的结束制造timeout；随后用正常file go与Host/OwnedChild清理。已有Run停止实际生效，应在fallback前有真实Tool exit5/None/Collected forced=false/host_stop/DURIO_STOP_SEEN，原trace_gap保存injected错误，Run.stop_request仍None（不能为GREEN虚构持久事实）。第二Terminal必须在at-reply已经收到stop并在fallback前实际exit7/非强制；current短路实现预计让它零stop并在正常go下exit0，不能用cleanup后来关掉冒充产品尝试。

两个对象与当前Gateway/Hub正常收束、所捕获pid/start结束后，才断言业务。UI应能读同id Pending与原问题，非无问题的Stopping；返回cancel成功、再request产生新id，同Gateway/marker仍保持且旧已停活动不复活。测试同时观察真实对象和公共QuitView，绝不只assert返回Err。原Tool.host_stop随结束落库时点沿上一组已确认事实，不要求即时DB Tool结局。

## RED后最小方向（未实施）

仍用同一Life封受理/捕获临界区和短期Targets。各独立stop实际结果先全部收集，已生效部分不撤回，逐对象错误留给当前退出的problems；等待仍只核原ID实际结局，complete_stop借现有规则在有问题时Pending，不能丢error或临时错误把未尝试对象说成停了。不添另一Lifecycle/新停止策略/新时限。捕获/读取自身失败导致begin_stop_with callback Err的可见状态另在最终失败出口核对，本case只针对指定Run记录失败→第二对象短路来源。

当前175轻量source binding不变，case/plan未应用、编译、运行。后续实际单独加child为176（与history同批则177，须实际重新绑定），窗口由root协调。RED原件/首编译或fixture错误都保留；不得把timeout、expiry或资源断言失败当业务RED。无Cargo/full/native/commit/生产修改。

最终核对备注：owner start_shutdown的gateway.lock().ok()会吞poison。此处仅列为真实错误处理代码核对点，不为假想poison造panic测试、不改实现、不据此扩当前Rust范围。
