# 一个真实 Relay pump 的 Join：静态最小提案

当前175输入、HEAD50ce、binding824c644c…1ac977c不变。**未应用测试/接缝/生产实现，未编译/执行**。source-pointer.json仅引用当前6个拥有源，不复制全量snapshot。先执行既定history/partial-stop组；本提案另外待root审阅/窗口。

## 单一来源和可见窗口

复用ResourcesFx的真实Host/Gateway/Pi/Relay/FakeUpstream、独立data/exec/account-home，输入现有`say hello to durio`。fake-model.mjs的普通单响应路径实际返回`SYNTHETIC_MODEL_REPLY`，无ToolCall、没有held场景的第二次请求和执行器干扰，不改假上游或造事件。装窄cfg(test) one-shot之后才start，选本Relay下一次实际stream_back产生的pump；实际run_id/attempt_id/task.id必须对应同一次spawn。

relay.rs::pump已经drop(tx)后形成ResponseRecord，并同步调用finish：真实响应Blob写入、finish_attempt、Recorded通知、可能的trace_gap都完成。扣点**紧接该finish返回、pump自身返回之前**，不持有Store/grants/Lifecycle/接缝锁；oneshot release只停住这一个真实任务。Provider已收到EOF，可以正常形成Run Completed；测试同时读实际Attempt Completed/200/ended/response Blob、response.completed及SYNTHETIC_MODEL_REPLY、Run Completed/同文本/零stop和上游captured=1。不是只等“非InFlight”。

## 两种顺序，均先正常清理再断言

case.rs是待接入resources::pump_join的可审阅骨架；SEAMS.md规定真实Join观测及两阶段接线。测试把**真实Host.shutdown future**与**该具体Join被真正poll为Pending的只读通知**做select。没有sleep或等待期限作为业务oracle。

- 旧实现没有pump等待分支：Pending通知绝不从spawn/计划等待/after-record发出，Host自然返回实际报告；先保存原报告、marker和仍扣住的实际任务身份，然后显式release，测试专属retainer正常await同一实际Join，Host/Gateway/Hub/upstream正常cleanup及捕获pid/start审计，最后要求不能出现“actual pump未完成但clean报告且marker已清”。自然返回就是可判的业务RED，不等一个不存在的事件。
- 最小GREEN预计：Host拥有的shutdown工作真正await该Join，**从实际JoinHandle.poll返回Pending那一次**发通知。select捕获其run/attempt/task身份和仍保持的marker，显式release之后同一Join必须实际Ready(Ok)，Host才返回正常报告并清marker。观察写在实际被await的future内部；去掉await后通知不会发生，旧路径直接返回，不能假绿。

Gate release/send是否成功只诊断；真正oracle是实际响应/记录、同一真实Join的Pending→Ready结果、actual Host报告与marker时序。不能以Receiver仍owned替代契约。当前接口无final/force；本用例只证明其底层shutdown不可漏掉这个已登记任务，**不追称实际final/cancel/force已验证**。Ready在此仅是记录投影，不能外推所有任务完成。

## 清理、边界和后续范围

一切业务断言延后到显式release→真实Join完成→Host正常shutdown memo结果→ResourcesFx.shutdown（upstream正常kill/wait、Gateway/Hub真实结果、所捕获身份不再live）之后。测试release Sender Drop也让pump的Receiver结束，保证setup异常不会把cfg gate无限锁住；setup/资源/超时/Join异常原样INVALID，不能当预期业务RED。完整实现测试时应把收集阶段panic捕获，先释放gate并走同一正常cleanup，再重抛，不增加PID/组信号或Fx backstop。

这只覆盖**已经spawn并登记的一条pump**。不证明旧exchange稍后spawn pump、accept/connection/exchange、Run.drive、Terminal follow或Tauri forward_status已全部Join；不能靠一次drain宣称它们均收束。全局final admission、父任务和迟到派生任务的闭合仍须各自真实来源。final/force和持久未知事实沿73-A另组；无新产品时限、隐式清理、用户解除、自动重启或执行平台。

后续最小范围：1新FQN exact list/真实RED，业务失败成立才把同一个Relay pump Join容器收为生产拥有并接入既有Host memo，在同例GREEN后仅跑实际受影响的真实普通模型完成与owner/clean-marker直接控制。此处plans只是静态占位，应用后必须重绑实际source，root另授执行范围。
