# 剩余两组修复的接续入口

这不是新的规格或开工记录。实际分配时使用协调者给定的完整 INT pin，先确认当时源码；保持 [IMPLEMENTER](IMPLEMENTER.md) 的授权、资源、证据和独立工作树要求。

## 57／61：最终 ToolCall 资源对象

产品 `b4b4dd72` 已[本地整合](../../../integrations/57-final-dispatch-2026-11-07/README.md)，两票保持 open，待受影响独立复审。下列为修复前的分配与核对依据。

- 责任发现：[Spec 第 2 项](spec.md)，沿用票 57 AC2、票 08 的实际资源与路径替换语义。外部 hardlink 已接受残余和路径型 Workspace 规则不被此次修复重新定义。
- 旧固定候选在 `RunManager::authorize_tool` 中核对 `prepared.declared`，经过 `ready_tool` 的 `authorized_seam`、检查输入准备后才走 `dispatch_with`。旧 grant 可在核对后、最终交出前遇到普通同名目录替换。
- 真实复现应在批准具体合成外部对象后，以已有接缝扣住最终派发，替换为另一个普通目录，再让真实命令继续；断言新对象无副作用、原操作未执行。保留原对象不变时的正控，以及停止／撤销在最终边界的既有证明；不把路径字符串不变当成对象未变。
- 51／73 的 late-write 修复正在将文件写入移入 `run_manager/files/write.rs`，引入 `dispatch_after_record`，把首次基线封存和交出记录放到同次持久化。新执行者应基于其整合后的接口，避免回退未持久脏门控、用户 Save 的基线归属、晚 Pause/Stop 或记录失败不交出。
- 67／68 正在将真实工具链身份绑定到 Verification。共享 `run_manager.rs` 的变动须保留该核对事实；不能把检查证据的工具链快照改回静态路径。

## 75：同毫秒修订不得改写原计价依据

- 责任发现：[Standards 第 8 项](standards.md)。票 75 已裁定 Q1–Q3=A：用户追加价格/汇率；发送时适用版本；新修订不重估旧 Attempt；第一版可回溯填补原本未知的历史。保留服务身份匹配和来源/版本展示。
- 旧固定候选 `store/runs.rs::mark_attempt_sent` 和价格/汇率记录都只保存毫秒，`costView.ts::inEffect` 用生效时刻及版本排序。同毫秒的发送后修订可被选中；`Prices::save_rate` 还在等待 CoreStore 锁之前取时。
- 回归要区分实际保存/发送顺序，而非靠 sleep 假设毫秒不同。至少保留同毫秒先发送后修订的价格与汇率、修订先完成后发送、第一版历史补缺及未来生效的已定行为。保存与发送失败的结果不能伪造已采用依据。
- 70 正在为每 Attempt 凭证版本追加 M39、修改最终发送记录；优先在其整合后实施共享 Attempt 路径。若需要新迁移，追加在最新末尾并保留旧 SQL 与升级材料，不预占或修改 M38/M39。

两组最终都需普通本地提交、fresh merger 串行整合和受影响独立复审。票状态仍 open，不因本准备文档改变。
