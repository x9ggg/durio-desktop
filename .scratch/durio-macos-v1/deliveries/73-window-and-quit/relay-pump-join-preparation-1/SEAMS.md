# 扣点、唯一Join拥有者与锁序（静态，尚无这些API）

## RED只加cfg(test)来源，不提前补生产等待

1. Relay测试构建加one-shot `hold_next_pump_after_record_for_test()`，返回PumpProbe。安装在ResourcesFx建立后、唯一Run start前；实际stream_back spawn时给它绑定run_id/attempt_id和**同一JoinHandle.id()**。没有命中的其他pump保持原有语义，不改变现有fake输入。
2. RED构建中只由该probe的cfg(test) retainer保留原本被丢弃的那个JoinHandle；它是**唯一拥有者**，不复制Join，不起wrapper任务代替pump，不abort。这个retainer在Host.shutdown选择结束之前绝不take/poll/await任务，所以不会替生产补上等待。生产非test构建完全不增加等待分支。after-record扣点来自pump函数内部finish返回后，取出test gate再释放接缝锁，发送记录身份后await release。
3. `probe.join_for_cleanup_after_release()`只在select已记录顺序且显式release之后使用。旧路径由它取出并真正await实际Join，保存Ready/JoinError；这发生于业务窗口之后，不能把其后来Pending通知追认为Host等待。相同实际task.id/attempt/run必须完整保留。
4. 预留窄只读`PendingObserver`：只在实际await该Join的future内、调用JoinHandle::poll得到Pending后发一次。RED没有Host await分支，故业务窗口内该通知不存在；保留Sender直到select结束，不让channel提前关闭假扮通知。

## GREEN的最小拥有迁移（仅RED后才可实施）

将同一个真实Join的拥有点从cfg-only retainer迁入**Relay自己的短小待收束集合**；不是第二套执行/生命周期平台。stream_back返回Response前同步登记该spawn的Handle与实际run/attempt身份。Host已有shutdown memo所拥有的工作通过RunManager的窄completion方法take出这些Handle，在同步锁外逐一真正await；结果/JoinError并入原ShutdownReport，不能另起Detached waiter或先清marker。probe只读绑定同一任务的Pending/Ready结果，不另抢Handle；RED专属cleanup入口在GREEN只能回读已收集的同一结果或在Host确未取走时接管同一Handle，禁止重复poll已完成Join。

真正Pending观测的核心必须如下（示意，不是已经应用的实现）：

```rust
let result = std::future::poll_fn(|cx| {
    let observed = std::pin::Pin::new(&mut *actual_join).poll(cx);
    if observed.is_pending() {
        // 这里位于真正被.await的future内，且已经poll了实际Join。
        observer.first_pending_once(actual_join.id(), &run_id, &attempt_id);
    }
    observed
}).await;
observer.actual_ready(actual_join_id, &run_id, &attempt_id, &result);
```

first_pending_once只能在这一处产生；spawn/after-record/“准备等待”都不能产生。actual_ready必须在该真实Join返回Ready后登记，不能用pump函数末尾的通知替代Tokio Join结果。Observer没有启动/取消/完成任务的能力，也不能制造ResponseRecord或结束事实。

## 锁顺序与来源限制

- arm/登记/capture只在自己的短同步锁内修改；不得同时持有Store/grants/Lifecycle。pump::finish已有Blob/Store锁全部释放后才进after-record gate。
- 同一Lifecycle门禁封受理/捕获，不在其内await任何Join；已有Host memo在任何等待前保持shutdown任务所有权。Relay只短锁移出Handle，真正await、Pending观察、release和Ready观察全部在锁外。
- Gateway正常shutdown之后、exit_cleanly之前必须核对这个已登记pump；不是把Terminal/Hub或记录写入完成视作它完成。memo caller取消也不能丢Handle/结果，复用既有owner语义。
- 单个已存在pump的来源没有解决exchange在drain之后才spawn后代的竞态；父exchange/accept/connection的admission及Join闭合仍独立待证明。未审新平台/超时/强制策略不在本提案。
- 真实stop/final测试若未来把Run.drive也Join，不能因本gate把记录已完成Run自动标记未知或重发；本例上游captured=1、原response和零stop事实必须保持。
