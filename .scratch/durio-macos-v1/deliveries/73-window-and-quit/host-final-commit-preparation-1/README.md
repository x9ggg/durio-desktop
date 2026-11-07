# final/cancel 两个真实入口用例（未应用）

当前179 Relay候选不变；source-pointer只引用拥有源。cases.rs拟放resources::final_commit，复用实际ResourcesFx数据/执行区、Gateway/Pi/合成账户与正常资源清理；不调用真实模型、不起额外命令。Host尚无finish/force API，因此这只是实际开发RED的case草稿；**不能拿编译失败、不存在API、panic stub或reducer叫RED**。后续首可运行入口须实际调用已有Host收束/marker链，再取原子门禁缺口的自然行为失败；按当时真实代码重新绑定，不伪造旧原始失败。

- cancel先赢：真实confirm Ready后进finish入口，在实际Life commit判定前、锁外扣住。取消成功变Idle，放旧请求；旧请求须拒绝或返回当前Idle，同一Gateway slot/pid/start实际还在、readiness仍可用、marker保持且新epoch受理开放。全部at-reply事实在正常fixture shutdown前。若最初可运行入口只凭旧Ready快照进入已有真实shutdown，这里会真的收束Gateway/清marker，再于业务断言失败。
- commit先赢：在已登记进既有memo的实际worker内、Gateway.take前扣住（不能在一个新测试专用任务发通知）。此时真实phase Committing、Gateway原slot/pid/start仍在、marker未清；Host取消拒绝、受理仍封。drop实际首次finish future，显式release；`wait_registered_shutdown_for_test`只借用**已经登记的同一个实际memo/Join**，未登记即None，绝不触发新cleanup。先核实际Gateway/日志/marker结果及自主Exiting，再调用重复finish；重复调用不能补首次状态发布。资源正常收束后业务断言，release.send成功只诊断。现有after-take owner夹具保留，不以它冒充before-take。

同步门禁沿已审原则：Life验证同id+Ready（force独立Pending），在同临界区登记既有memo拥有的工作、发布Committing；不在Life锁内await。若需将Gateway slot留在原位置到owned worker首poll，使用同一slot的共享所有权，实际take仍一次；before-take gate在该worker内，不新建执行平台。完成phase由owned工作自身发布，不能依赖外部等待者回调；memo Join结果需实际可重复读取。所有同步锁在等待前释放，不改变现有时限。

晚失败仍用现成真实来源：`quit.rs::a_failed_exit_marker_write_is_returned_instead_of_claiming_a_normal_exit` 在当前自建data中真实建`exit.marker.partial`目录，或`a_gateway_log_failure_keeps_exit_unconfirmed`在Gateway打开日志**前**设EISDIR。前者可直接在已ready ResourcesFx 上注入。观察同一Gateway确已收束、同id Pending/具体原问题/原marker、重复finish同实际结果；取消后不重启，正常文件保存/草稿仍可用。静态源码另见`gateway.rs::supervise`的`Ended::Shutdown => return report`未发布不可用，`RunManager::readiness/accept_new`会读watch最后值；晚失败后的case须用原本已配置且ready的合成Host，实际新Run应因Gateway不可用拒绝且不登记，不能用未配置模型或仍封门禁掩盖。此事实尚未执行。

force持久来源复用`history::unresolved::prior_attempt(false)`与**quit.rs本地隔离reopen**（非外层recovery同名真实账户helper）。第一次确认实际Pending/Unrecorded，普通finish拒绝且同Gateway/marker保持，只有显式force进入Exiting；保存旧marker bytes与未知Attempt请求/无response事实，再按既有两次runtime重开方式释放真正独占锁。下一真实Host启动`PreviousExit::Abnormal`且同Attempt仍Unrecorded/无造结果。各自当前Gateway/Hub正常清理后再断言。现有stop期限原样，不用等待超时当RED，不代办72-A，也不把低层fixture cleanup当force证据。晚失败和force是独立后续case来源，不提前在本轮改产品或扩运行。
