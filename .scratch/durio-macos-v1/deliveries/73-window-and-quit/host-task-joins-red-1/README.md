# Follow 与 Drive 的真实 Join RED 候选

当前 182 输入绑定 c7944bd15b6688f7b884ded7d6fa60a855ad31b8289c9b3209fb2fa6a0489243。head 与 branch 从本树 Git 动态读取，分别为 36ea3c89541c29478e8c5d9e31406d8fb9ab0daf 和 codex/p1-73-window-quit。180 原件的四个变动源在 before，另有逐文件 before.json、changes.json、diff 与 changed-sources。原 180 binding、receipt 和 raw 保留。

实际加入 test_support/exit_task_probe.rs 与 resources/task_joins.rs 两个文件。四个已有源只接两个永久用例、cfg 字段和实际 spawn/return 接缝。非测试入口仍 drop 同一个原始 tokio::spawn Handle，Host::finish_shutdown 和生产等待未改。

Terminal 的测试调用者在 start 前安装一次 probe。真实 Follow 先处理实际 events、移除 live、写 end、发 ended，然后在最后 changed 前扣住。RunManager 的真实 Drive 仍在 status.changed 错误时返回，只在其前按已装 probe 扣住。drive 的测试构造暂存同一真实 Handle，未装 probe 的旧测试没有新等待。

cfg observer 自己不 spawn。selected_task_id 来自实际 Handle.id，Reached 来自被扣住的实际任务内 tokio::task::id，watch 缓存让重复读取与取消保持安全。首 Pending 的唯一发送点在实际 JoinHandle.poll 返回 Pending 之后。业务 select 结束前 fixture 不取或 poll 这个 Handle。释放 Sender 只有 fixture 调用者持有，Drop 也会放行。

两个 actual 来源和业务 oracle 见 cases。有限 Terminal 从 go 输入自然 exit7、实际 Collected forced=false、FROM_INPUT、无 stop；正常模型 Run 实际 Completed、SYNTHETIC_MODEL_REPLY、单请求且无 stop。Host 旧实现应自然提前返回，之后才 release、Join 和正常资源审计，最后断言 marker 和同一实际 Join 是否被等待。Drive 的 reached 由真实 Gateway producer 关闭推动，Host 返回分支仍会继续读到同一实际 Drive，避免等待一个旧代码不存在的 Pending 事件。

新增 FQN 位于 run_manager::tests::recovery::quit::resources::task_joins。plans/follow-list.json 与 follow-red.json、drive-list.json 与 drive-red.json 供同一 check:evidence runner。当前仅静态接入和 diff 检查，未编译、list 或执行。61 持有 Rust 窗口，后续等待 root 租约。

GREEN 将实际拥有交给原 Terminals/RunManager，并从现有 memo 收束结果，只让 cfg observer 观察同一个实际被等待的 Handle。预计直接控制为现有 Terminal 确认 Ready/取消 epoch、真实普通模型完成和 clean Host marker。此组只证明 Follow 与 Drive；其余派生和 final/force 仍待完成。
