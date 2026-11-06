# context3：有效3 KILLED，baseline／恢复PASS，窗口已释放

只执行已审三点，共5次exact cargo test：新baseline、c01–c03、最终同scope恢复。全部使用实际HEAD `1ae0f66e5d0594c0627f17a6648b5e70956c8cfb`、固定源码a4e、同一fixture／argv／ENV／inputs／Node/Pi runtime；比较及恢复结束前未移动HEAD。fixture SHA仍是 `4388bfd165a923a6ae9a028470d01d758c9e6cdce848e665025fd1d09e62d645`。

| 位点 | 变异 | 指定失败断言 | 结果 |
| --- | --- | --- | --- |
| c01 | `prior_turn:1018` delete `!` | turn 2 request carries SYNTHETIC_MODEL_REPLY | KILLED |
| c02 | `context_content:1345` `== -> !=` | the attachment sent in turn 1 still reads back as it was | KILLED |
| c03 | `context_content:1352` `== -> !=` | a missing context snapshot reads as absent | KILLED |

三次均是指定唯一目标的真实TEST_FAILED，预定诊断来自该目标默认捕获内的panic；每次还有同目标 `measurement_fixture_complete`，确认正常完整Fx shutdown之后两次Run都Completed、Attempt无InFlight、ToolCall／Terminal为空、登记fake无live。外层command_complete正常，signals_sent=0只指额外wrapper回收；真实有限self_check和产品原owned Child生命周期信号保留，没有称系统零信号。每点finally原字节恢复并touch，源SHA核对通过。

新baseline从 `2026-11-06T13:10:42.479Z` 到 `13:11:45.237Z`，receipt SHA为 `430b9741fabdb1775b17974831dc5b59060428defaa4038d29d1c20b8b203640`。最终恢复于 `13:17:11.443Z` PASS，receipt SHA为 `c8191ca894e103fa4b9b8d45916788e39981293a2f74a31c307a902f1cfc615d`。启动前空间6.918GiB，所有source／fixture／runtime／私有短根身份匹配，无target使用者。结束后 `13:17:45.352692Z` 再核cargo／rustc／rustdoc／本target执行者及精确lock／supervisor handles为空，明确释放当前Rust窗口；其后没有Rust运行。

[context3-results.json](context3-results.json) 绑定5个receipt、15份原始产物、3个compare报告、实际起止、预定诊断、完整proof及逐点恢复记录；`execution-context3-1/`保存preflight、每次launch／review、applied diff、source恢复SHA、sequence及释放回执，`runs/`保存原始回执／stdout／stderr。新增SURVIVED／INVALID均为0，没有重跑凑样本。

适用性只覆盖固定a4e源码加本测量fixture／runtime及记录的实际git身份，不能替代不同新tip完整hook、真实模型、native或用户验收。既有3022份更早sweep归档SHA未变，原context3准备51文件未改；首补充静态名称错误、ordinary SUN_LEN startup INVALID、4个compile INVALID与m11 LEGACY_INVALID全部保留。ordinary4、memory10、59／64和108用例未重跑，未改产品、关票、push或GitHub。

[remaining-after-context3.json](remaining-after-context3.json) 记录目前余39 Fx＋home1：57十一点、56两点、61二十四点、55两点，另55 home1；旧4个compile INVALID及m11另计且不调度。57只开始源码阅读后就按调度暂停，没有新57执行；下一步仅恢复57静态fixture准备，Rust须新窗口。
