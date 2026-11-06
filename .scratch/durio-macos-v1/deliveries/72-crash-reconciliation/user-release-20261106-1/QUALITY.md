# 72-A 质量范围与证据归属

## 已有检查

`checks/rust-coverage-merged-1/combined.json` 保留128次实际PASS执行、108唯一PASS（105预期唯一+3额外BlobStore）和6唯一ignored。20个Restore重复执行是范围选择偏差，原outer零命中RUNNER_ERROR未改写；不重跑这108项。56个新/直接受影响Rust函数CRAP最高9；不是整文件或未测Tauri交互均有覆盖的声明。

本票UI五文件的CRAP最高9，dryer阈值0.8无候选。334项前端覆盖的实际输入和后续68来源变化范围已单独记录；截至文案修正前，本票五文件仍相同。现runView.ts两条released文案/注释与相应既有用例已变；其他四文件及不变函数继续复用原检查。新label由batch-label-red-1/green-1针对有/无baseline的真实1 FAIL→1 PASS覆盖，不将旧334 c8伪称为当前全部输入。23个UI mutation点中6个因releaseLines文案/来源变化重测并独立TAP比较有效KILLED，另17个按未变函数hash复用；源码副本恢复后PASS。最初存活及错误CLI退出预期的记录均保留。原始输入、mutant、比较和自然exit1见 `checks/manual-ui-clues-integrated-2`，不把外部标签本身当证据。

## 当前Rust dryer

`checks/dryer-rust-receipt-current-1` 对14个本票涉及Rust文件以0.8阈值扫描。七个原始候选全部保留，不声称零重复：

| 候选 | 归属与处理 |
| --- | --- |
| main toolchain_status/model_settings | 既有未改Tauri薄适配，两个不同域的view转发；off_main已共享线程入口。 |
| events record_streamed_output/runs record_trace_gap | 既有未改UPDATE包装；不同生命周期条件和SQL字段。 |
| process_recoveries/review_batches | 新查询与旧查询已共用CoreStore::rows（prepare/query_map/collect只有一份）。剩余是SQL+行映射参数，工具抹去字面量后形状相同；不再制造第二层同义包装。 |
| restore batch_workspace/unsettled_run | one_text查询实现已共用，新增的仅未决writer SQL中的用户裁定门禁；查询含义不同。 |
| terminals/tools settle_collection | 既有未改的票59/64实现，不在本票重构。 |
| terminals set_service_ready/tools mark_tool_handed_over | 既有单条UPDATE包装；本票没有新增此重复算法。 |
| restore json_col/enum_col | 既有未改的两种序列化读取。 |

## 五个Rust定向mutation（已执行）

这是针对本票独立失效方式的有限选择，不以点数配额或57个scan候选声称充分性。脚本 `scripts/manual-rust-mutations.py` 仅改普通源码副本；Platform账户元数据在该副本固定到自建空account-home，避免Host自检访问真实home。产品161原输入须前后相同，源码副本每点恢复，末尾相同五项检查再PASS。

| 单点 | 新/改函数 | 必须命中的行为 |
| --- | --- | --- |
| explicit-stopped-action | store/process_release::explanation | 未勾选停止确认不能提交，原真实lease保留；对应Host输入门控用例。 |
| run-and-target-binding | store/process_release::validate | Run和具体ToolCall/实例任一不匹配均拒绝；对应store事务复核用例。 |
| remaining-writer-gate | store/process_release::settle_results | 两对象共享占用时释放一个不能提前结算结果；对应并发双击/双对象用例。 |
| durable-result-idempotence | review::record_result/result_needed | 已有结果时不再次capture/INSERT；v3捕获故障必须不影响旧v2结果。 |
| real-lease-readiness | RunManager::process_recoveries | 数据库资格不能使尚在排队的真实lease显示canConfirm；对应实际WriteCoordinator排队用例。 |

实际baseline5 PASS，五点均在指定行为用例有效KILLED，restored5 PASS，原产品三源码SHA不变。比较/原始输出/每轮APFS harness见checks/manual-rust-mutations-ee478-1，outer receipt PASS；所有mutant自然exit101，无timeout/signal/compile失败。每次用真实harness的完整名先 `--list`，再逐名 `--exact`，执行后实际集合必须等于五名计划。每点与先行同参数基线比较，诊断必须来自同一失败目标；仅自然Rust exit101的指定行为断言可判KILLED。编译失败、超时、signal、0命中或其他来源失败保持INVALID/INCOMPLETE，不追认。基线/变异/恢复所需的有限重复有独立目的，不重新跑整套108项。

此前Rust scan只有候选，没有本票新A的KILLED结论；旧72收束/审阅门禁变异属于其既有来源，不据其推断本票新用户裁定条件全部已测。事务UPDATE/结果/真正COMMIT失败及提交后释放前的实际边界已有有效RED/GREEN/恢复证据，不靠可能导致危险子链或超时的进程逻辑mutants补数字。

## 原生的适用边界

原生测试壳只用于新合成历史的UI确认与重开。账户元数据替代、自检synthetic commands、未签名本地bundle均明确记录；不证明真实账户HOME隔离、真实模型/Keychain/TCC或用户对真实对象的接受。旧observer编译失败/递归abort、native账户范围遗漏和SUN_LEN启动abort均保留，不当作产品回归或零信号证据。

## 完整候选复核

最终normal-hook-2：Node336/48/106，Rust922 PASS/0 FAIL/25 ignored，protocol/format/docs/typecheck/Clippy均PASS，提交树与检查暂存树相等。首hook的Clippy失败只经测试读锁词法块修复；实际新full执行变更后用例。生产函数/原mutation目标未变，CRAP/DRY/有效mutation按其具体范围复用；不再声称原161全输入或旧五文件c8 hash在测试/文案修改后全部相同。最终source/hash与范围见checks/final-product-audit-1.json。
