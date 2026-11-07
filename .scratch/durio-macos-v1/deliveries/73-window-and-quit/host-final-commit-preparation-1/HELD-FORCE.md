# 当前在途模型响应的第二次退出选择

`model-held` 走真实 Gateway、Pi、Relay 和合成 HTTP。假上游先写 SSE `response.created`，再等 `/__fake/release`。草稿先从实际 registry 取得未完成的 pump，并匹配持久 Sent Attempt。首次确认使用既有时限，读取同一个未决对象、原 Gateway 身份和 marker。第二次调用走真实 `Host::force_quit`。

`held-force-case.rs` 比较真实 force 返回和这个具体 Handle 首次实际 `poll(Pending)`。故障分支封存事实，随后释放假上游并通过实际 Host owner 正常收束。成功分支要求在释放上游之前实际返回 Exiting，且原 Gateway 已收束，既有 memo 交还真实结果。`wait_registered_shutdown_for_test` 只读已登记任务，立即 poll 时尚未完成就保留 None。fixture 收束的结果与强退边界分开保存。

合成上游 Child 由独立 fixture runtime 启动和回收。成功分支先结束已获准退出的旧 Host runtime，再关闭仍被扣住的上游。这样原 Host 来不及因 fixture 关闭连接而写入新的网络结果。第二个实际 Host 用 `quit.rs` 本地隔离 reopen 打开同一 data/exec。旧 marker 必须读作 `PreviousExit::Abnormal`，同一 Sent Attempt 由现有恢复代码投影为 `Unrecorded`，请求 Blob 保留且没有响应或结束时间。新旧资源分别核对。真实原生退出在原生组验证。

应用时只需拆出 `ResourcesFx::with_upstream` 供原 `new` 与此用例复用，并让已存在的 history 两个收束 helper 对 `quit` 测试子模块可见。生产入口和读取既有 memo 的接缝沿同目录 `cases.rs`。当前没有真实 force API，首个可运行结果按实际开发顺序记录。

普通收束先完成派生者，再等待它已登记的后代。Relay 的接收关闭后要收束连接与 exchange，最后才能取全量 pump。仍在等待响应的强退分支保留实际未知及异常 marker，并以既有停止预算为界处理已完成和未决任务。这里没有新增期限或合成完成。Drive 或 UI watcher 若依赖发送方结束，应先收束发送方，再观察其真实 Join。每个剩余接缝使用已发生事件和实际任务边界验证。
