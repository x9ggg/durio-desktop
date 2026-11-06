# 1–12批复用索引

这些是证据层级与归档索引，不是整票关闭声明。进入新candidate后，先核对相关输入、依赖、scope与环境，复用仍适用的确定性结果；不要把旧工具标签、编译失败、超时或原生信号当作行为K。

| 批 | 本地冻结commit | 范围及有效性边界 |
| --- | --- | --- |
| 1 | 70c82114aa2b51816fa6c7869c6d4fb71677f214 | 原始46批及50–69逐票盘点；50／51手工复现14S，6个代表K；20份compare；旧ENOSPC／中断／baseline失败单列 |
| 2 | f94cb3d255d7542d817950b3c2ed0900ba9aea18 | 62／63 review.rs 33点，26具体测试失败、7S；3代表canonicalK；恢复39PASS；S由各票修复者接管 |
| 3 | 83deba97bee322155bffe3616322334dbec08e04 | 54 store/toolchain9点，8具体失败、1诊断列号等价S；3代表canonicalK |
| 4 | 27029387c43a5cb34c102968fe01c4891917bb95 | 54 toolchain30点，28具体失败、2S；167 containment缺覆盖，419 drop路径未实测泄漏；3代表canonicalK |
| 5 | 9f9551317f76a5b96f3dc8b5694d232bce97dfb8 | 54 platform account5点，3具体失败、1缓冲初值等价S、1 SIGSEGV INVALID；合计54共44点=39具体失败／4S／1INVALID |
| 6 | 6584fecf1e29410900c764df049eb6094fa8e853 | 53全46归属：30有本轮失败依据、12仅旧K标签、2新S、1诊断列号等价、1编译INVALID；104旧scope timeout保持INVALID，4独立now_or_never单测K另列 |
| 7 | 59868e4f1f2c112ba24ada6ddf275972ff02ed3e | 56 store/events7点全具体失败；纯CoreStore4测；3代表canonicalK |
| 8 | da603fd430ee0b8ee621cf4d5686e0837fa27875 | 61 file_tools2／tool_steps2／tools5共9点全具体失败；6个已启动canonical自然完成全K；恢复16PASS |
| 9 | 06a6cc0ed786d8f6e76c98b853be8768c4fcd1f9 | 56 EventStream21点：18原逐次具体失败；3原compile timeout保持INVALID，仅3点canonical预算补测全K；累计56已有28／33失败依据；此后新批设180s最小编译预算 |
| 10 | d6fb4f141cdb2228dc5fc6168adfa01eddd03b06 | 64 purePTY9点，4具体失败、5被openpty覆写的初始化等价S；1代表canonicalK；恢复2PASS |
| 11 | 6d566c7d77f361e803ecb791a03bd0d81cd03481 | 64 group1／supervisor lib1／store terminals3、55 allowed2，共7点=6具体失败／1当前消费链占位等价S；1代表canonicalK；64累计14／63已执行，55累计2／5 |
| 12 | 当前新增归档，hash由提交后回读回报 | 64未变异own-session RED、完整PROC_ALL及父→有限寿命子session PASS对照；0个mutant，九个枚举点等待修复后有效baseline |

每批明细在summary/resume-N，原始checks及frozen-files-resumeN.json。phase12另含精确source、5份receipt、6组17步raw与全部输入版本快照。旧57的23个审批点、60的43个具体失败仍是旧逐次证据，未冒称本轮canonical；父要求适度抽样，优先完成真正未有效测量的范围。

不再由sweep执行的范围：50／51／52／58／59／62／63已交专属修复者；65／66独立执行；64本轮新发现PID0接口缺口及余49行交fresh64。67／69已有修复，68旧结果含诊断列号等价与bool-pattern编译INVALID，均保留原类别。
