# 已静态接入的单pump RED候选，待root窗口

前置177 GREEN dfe5c205…62680所有原件/worker/20receipt保留。当前179输入仅改relay.rs/resources.rs接入两个cfg/test child：relay/pump_probe.rs和resources/pump_join.rs；binding与4个changed-sources/逐文件diff固定实际源，无全量source/runtime复制。只rustfmt语法格式化，**未Cargo/编译/list/test/native/full/commit**。55当前Rust窗口，本agent无运行。

实际源：Shared::stream_back原tokio::spawn仍启动真实pump，无wrapper假任务；非test仍直接drop Handle，无生产等待。test只为装好的one-shot保留下一实际Handle，绑定其task.id/run_id/attempt_id；其余旧测试不保留。Shared::pump真实drop(tx)/finish(Blob+Attempt+notify/gap)后，锁外扣住自身返回，recorded身份取实际tokio::task::id()。Probe唯一test客户端持release Sender，panic Drop也打开，Shared不持Sender。当前Host无Probe等待，必须自然返回；cfg retainer在业务select结束前不take/poll该Handle。

Pending通知只有ProbeState::wait_actual内实际Pin::new(JoinHandle).poll得到Pending之后的一处send；函数自己被.await。RED只在select封存结果并显式release后的cleanup调用它，迟到通知不能倒改Window.pending。未来GREEN必须由已有Host memo拥有的工作真正await同一Handle；不允许在计划等待/after-record处发通知或先detached等待假装Host拥有结果。

case先真实一响应SYNTHETIC_MODEL_REPLY/Run Completed/Attempt Completed200/response.completed Blob与零stop、captured1，取真实Handle未完成快照；再真实review/confirm Ready并select Host.shutdown vs实际Pending。旧无等待分支自然返回、marker过早清空，然后显式release/actualJoin完成/正常Child与身份审计后才业务失败。所有capture panic捕获，始终release→actualJoin cleanup→ResourcesFx.shutdown，才重抛；post-Join读取保存Result到cleanup后再unwrap。send/Receiver是否owned只诊断。setup/Join/resource/timeout INVALID，不拿等不存在事件当RED。

准确入口：`run_manager::tests::recovery::quit::resources::pump_join::a_recorded_response_does_not_let_clean_host_shutdown_skip_its_actual_relay_pump_join`，plans/pump-join-list.json和pump-join-red.json。后续root窗口用现有run-host-quit-test.py该packet、全新checks目录；actual179/runtime/4GiB/ps/lsof/noinjection/artifact/provenance前检。若编译/fixture失配先原样保留并只修相关输入。先RED后生产等待，不扩final/force或allJoin。

只证明已spawn登记的一个pump，未证明accept/exchange迟到派生/Run.drive/Terminal/Tauri全部结束。55新helper未来合入要保留73 accept Mutex<Option<JoinHandle>>/wait_completion真实报告链，不拷贝55 WIP、不退回旧结构。final/cancel原则已接受，但实际入口/持久marker/force仍另组。
