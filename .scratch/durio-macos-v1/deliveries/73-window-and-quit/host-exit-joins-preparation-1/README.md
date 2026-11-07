# 真实 Follow 与 Drive 返回边界

当前只保存增量草稿。产品和永久测试仍是 55 合流控制的 180 输入，binding ce8decfb29f3879b0cf90dfe27367e7fc32d94ea3b904725611b6f30efac1e3f。草稿落点为 resources/task_joins.rs，复用现有 ResourcesFx、实际 Toolchain 登记、隔离账户目录、Gateway、监督器与有限命令。

## 两个来源

- Terminal 的 attach 启动真实 Follow。任务从 events 取得实际结果，先移除 live、写入最终实例、发送 ended=true，再执行最后一次 changed。新 cfg 扣点只在最后 changed 前等待，已经写入的结果保持原样。真实命令从标准输入取得 go 后输出 FROM_INPUT、exit7，必须有实际 Collected forced=false、无 stop 事实。确认退出读取实际 Ready。旧 close 只看 live/ended，可自然返回，随后实际 Host 清 marker，形成漏 Join 的业务失败。
- RunManager 的真实 drive 在 Gateway status sender 关闭后返回。先运行现有正常模型场景，必须实际 Completed、SYNTHETIC_MODEL_REPLY、仅一个请求、无 stop。新 cfg 扣点只放在 changed.is_err 的实际 return 之前。真实 Host shutdown 关闭 Gateway producer，自然推动该分支。旧 Host 可以先返回，观察同时继续取得同一个被扣住的真实 Drive 身份。

两个用例各有精确 FQN，独立捕获缺 Follow 和缺 Drive 两种失效。共用 shutdown_at_boundary 在等待前读取真实 Handle 的 id/is_finished。并行读取实际任务边界和 Host 结果或同一 Handle 的首个实际 poll Pending。Host 旧实现先返回时仍会取得真实任务身份，然后释放它，不等待不存在的 Pending 事件。实际 marker 在释放前封存。测试没有以时长决定业务成败。

## 仅测试的观察接缝

ExitTaskProbe 只供 cfg(test)，与原 pump 观察相同。它选择真实 spawn 的 Handle，保留 id 和实际 Join 结果。RED 时 fixture 暂存原先被 drop 的 Handle，不新增生产等待。Reached 使用已缓存的实际任务身份，读取 future 可取消且可重复读取。唯一测试调用者持有 release Sender，Drop 也能打开扣点。接缝始终在业务观察结束后才取 Handle 做 fixture Join。

GREEN 时把真实拥有权交给各自 Terminals 或 RunManager，cfg observer 只观察生产所等待的同一个 Handle，不再另存一份 owner。Join Pending 通知必须来自实际 Handle 的 poll，不能来自调用等待方法之前的通知。共享 helper 的范围是测试观察，既有 Host memo 汇总实际结果。正常运行入口和已有宽限按当前实现保留。

## 收束和锁序

场景先 catch_unwind，随后 release、选中实际任务 Join、实际 Host 收束、合成 upstream OwnedChild 回收和本次 pid/start 核对，全部完成后才断言业务。fixture 到期、非预期自然 exit91、编译或资源收束失败标 INVALID。没有额外信号或按 PID/backstop 清理。

任务登记只在各自内存锁内保存 Handle，等待前移出该锁。生产者关闭后才能等待会依赖其关闭事件的 Drive。Follow 的 last changed 在 ended 通知之后。必须在锁外等待通知、扣点和 Join。正常收束结果保留在原 Host memo，不因调用者取消而丢弃。

它们只证明这两个实际任务。service Watch、settle、answer_tool/output/reorder、Relay accept/connection/exchange、监督器尚未登记的 handshake 与 Tauri forward_status 继续逐来源闭合。显式 force 对真实未决的处理另沿同票 held-force 用例，不能用这两个普通 Join 等待推出强退完成。

## 后续有限检查

新增两个 FQN 为 run_manager::tests::recovery::quit::resources::task_joins::a_recorded_terminal_exit_does_not_allow_host_shutdown_to_skip_its_actual_follow_join 和同模块 a_completed_run_does_not_allow_host_shutdown_to_skip_its_actual_drive_join。应用后新 binding，首实际 artifact list，再按真实 RED、最小拥有迁移、同例 GREEN 推进。直接控制只覆盖确实改变的 Terminal 确认/取消、普通模型完成和真实干净 Host marker。当前未编译或执行。
