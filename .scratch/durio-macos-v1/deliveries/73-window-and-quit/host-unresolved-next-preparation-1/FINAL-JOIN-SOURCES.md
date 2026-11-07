# 后续final / cancel / Join：实际拥有点与最小来源（静态）

已定73-A原样：first-stop保留控制面；取消不复活旧工作；未决到期保持打开，第二次显式force才离开；commit/cancel在同一Host/Lifecycle门禁裁定，晚失败如实Pending且Gateway已停止、不自动重启，文件/草稿可工作；只有实际无未决且提交成立才清marker。这里不增加平台或新产品时限。

## 原子提交的必要顺序

当前Lifecycle只有request/begin_stop_with/cancel/complete_stop，main只接quit_view/cancel/native request，Host尚无finish/force入口。不能把一个不存在的方法、panic stub、reducer或UI disabled当真实业务RED。后续新入口测试必须经真正Gateway/Hub/记录收束，注明新行为的开发RED，不追认既有缺陷原件。

1. 同一Life锁检查id与Ready（force只允许本轮Pending）→关闭受理/保持epoch→同步登记**既有Host memo拥有的**shutdown工作→Committing。这一串与cancel互斥，不能设Committing后在await前丢失任务所有权。现有async memo锁不能在Life内await；需从同一memo抽出同步registration，等待借用owned Join放在锁外，具体最小封装以真实RED决定，不新建第二套生命周期。
2. cancel先赢：在实际commit门禁前观察扣点读Ready→立即cancel→放旧finish；必须返回当前Idle/拒绝旧id，真实Gateway同pid/start仍活、无shutdown.take、marker保持，新的可用动作按真实能力工作。不能仅用前端action token说明Host没关。
3. commit先赢：实际owned registration后/真实Gateway take前扣点→cancel必须明确拒绝Committing且不重新受理→放实际shutdown。真实Gateway/Hub退出/日志/持久结果全部返回后才Exiting和清marker；调用者future取消也不能丢掉这批结果或留下永远Committing。复用owner实际取消结果用例思路，不把Receiver可用性当契约。
4. 同序的晚失败：用已有效的真实gateway.log=目录(EISDIR)或marker.partial目录，实际Gateway已经收束后返回Pending与具体原错误，marker保留；重复finish返回同一实际结果。之后用户返回不复活旧Run/Gateway，新执行按真实Gateway能力拒绝，文件/草稿操作继续。没有自动重启。
5. 显式force另次调用只在真实Pending、同id门禁成立；持久未决与原OS/Attempt事实保留，不能自动调用72-A或冒称OS Collected。force不能走无条件clean-marker分支。真正重开核对原事实/原因作为oracle，不用临时内存view证明持久化。

## 实际Join拥有缺口（不外推当前9PASS）

| 实际源 | 当前拥有事实 | 最小可观察来源 |
|---|---|---|
| run_manager.rs构造中的drive及answer_tool/read/recovery定时任务 | drive/若干spawn句柄未登记；DB终态不等于消费者已经结束 | 实际Gateway断开已记录的最后事件/工具真实结局后、消费者退出前的窄cfg扣点；低层shutdown报告不能在仍拥有/未完成的consumer时声称clean，先完整正常释放再业务断言。 |
| relay.rs accept_loop / connection / exchange / pump | accept仅Drop abort未join，connection/exchange/pump直接spawn，已有sent/实际response落库与任务完成独立 | 优先一个实际pump来源：既有model-held明确release并完成真实响应/落库，在pump真实record之后、任务返回之前持窄扣点。at-reply保存Host.shutdown真实report/marker，不能clean漏掉仍未完成的记录consumer；随后显式release、实际完成与正常Child/身份审计后再断言。仅以时间未完成future或Receiver所有权为oracle不合格。 |
| terminal.rs Follow/events / watch_service / settle | close只等ended watch并忽略timeout结果，follow/service/settle的Join未汇总 | 复用真正有限Terminal/keep_service，实际终态已写入而Follow最后通知/持久失败仍受扣时，验证退出结果没有漏掉它；Pending identity只读核对绝不按PID补信号。 |
| main.rs forward_status | Tauri层spawn未保留结果 | 最后原生收口时与同WebView/统一native gate核对，不把Host-only PASS冒充Tauri消费者完成。 |

首个Join建议只取relay pump实际记录完成边界，先补具体最小cfg观察与完整测试草稿给root看再执行；不把这张表变成一个新通用任务平台。必须说明正常cleanup如何释放实际扣点并确认本次任务完成，保持actual upstream Completed200/响应内容与Gateway/Hub真实日志结果；不通过新增假事件制造Task错误。结果聚合仍落既有Host memo/ShutdownReport，失败/未决持久依据和force marker随后用实际final入口串起来。当前只识别拥有缺口，未运行/未修复，不能声称所有Join已证明。
