# 61 十九点实际测量

产品为 `01b4ce0d593543a70d7c121e54b92dca05ebcc98`，全部 receipt 的实际 Git HEAD 为 `03e330fe5508642eececf34a3b7c36aabe9f96d0`。十一组精确 baseline 均 PASS，十九个 active 位点已实际测量，得到十七个行为 K 和两个实际编译 INVALID。原件索引核对了 30 份 receipt、90 份原始产物、30 份租约快照、28 份实际二进制审计及 19 份精确恢复记录。[完整来源与原件 SHA 索引](source-applicability-all19.json)

| 组 | 位点与实际结果 | 业务或编译差异 |
| --- | --- | --- |
| wire-first | rm52、rm54 均 K | 真实 step 0 分别得到 None 和 Some(false)，ToolCall 未登记 |
| wire-second | rm53、r35 均 K | 真实 step 1 在首步结果后被拒绝 |
| wire-repeat-first | rm55 K | 显式重放被接纳，实际 tool_step 重复键缺口终止原写入 |
| wire-total-decision | rm56、rm57 均 INVALID_COMPILE，0 K | 实际 E0004 分别缺 Some(true) 和 Some(false)，测试均未启动 |
| wire-output | rm88、rm89 均 K | marker 已持久化，实际输出获取却被拒绝 |
| wire-overlap | r27 K | 实际读取进行中，显式注入的重叠 step 1 被接纳 |
| F2-choice | r28 K | 来源身份错误导致真实 Asked 缺失和门控登记外键失败，磁盘保留原 marker |
| wire-nonread-edit | r31 K | 成功的非 Read List 被当作读取依据，后续 edit 实际改写 marker |
| F4-two-edit-runs | r36–r39 均 K | 目标 ToolCall 未结束或另一个仍活跃 Run 的 ToolCall 被错误结束 |
| F3-pause-result | r40、r41 均 K | 恢复前已发出第二次上游请求，baseline 保持 Paused 和一次请求 |
| F5-halted-edit-result | r42 K | 真实结束回调后的 RunChanged 中出现 ToolCall 标识 |

每个组复用自身适用的 PASS，各位点之后都核对了全部 339 份 baseline 源文件的字节、大小和 mode。恢复记录引用该组仍适用的 baseline PASS，没有实际重跑 restored 测试或生成额外执行 receipt。资源审计在正常 FIFO／队列释放、产品 stop／shutdown 之后检查实际进程身份，业务快照保持在此前观察到的状态。F4 的正常产品停止回退在 baseline 与变异中一致，其 K 来自 ToolCall 归属及状态断言。全部 wrapper 正常完成，干预信号数为 0。

每次执行都在独占窗口内按 Cargo compiler-artifact 对实际选中测试二进制核对身份及 SHA。归档保留各次 artifact SHA 和完整原始证据。共享 target 随后用于下一次编译，每个中间二进制的本体没有全部永久另存，历史已有 gzip 产物继续保留原范围。

私有运行时为 Node26.13／Pi1.4，模型上游和凭证为合成夹具。wire-repeat-first 显式重放首请求，wire-overlap 显式注入重叠 step 1，wire-nonread-edit 显式将首步改写为 List。F4 只暂扣并按原顺序释放两个真实 Pi Run 的原始帧。各组的精确 FQN、来源、完成边界与原字节 scope 均保存在索引。

旧 r29 继续保持 retired。共享 `not_started_for_gap` 是同一个位点的三个累计 scope，本次独立位点增量为 0。旧四份 compile INVALID、m11 旧 timeout、017b／751 档案、有效 F2 业务 RED、首 guard INVALID 及旧实际 binary gzip 证据继续由原档案链保存。私有依赖闭包沿历史安装 lock 冻结，当前源码 lock 单独绑定。两个新 compiler 控制按实际错误分类。组间 4 GiB 门槛暂停发生在下一组启动前，随后使用 root 新签发租约续跑。[原始历史入口](../../../CHECKPOINT-01b4ce0d-20261107.md) · [暂停及空间盘点](../root-window-remaining7-20261107-1/PAUSE-1.md)

最后窗口于 2026-11-07 04:16:37.690445 UTC 交回，执行 gate 已恢复原 sealed false binding。释放检查记录 0 个 Rust 构建进程、0 个共享 target 句柄、短临时目录为空，可用空间 5,544,157,184 bytes。[释放检查](F5-halted-edit-result/release.json)

root 已独立接受全部十七个行为 K 和两个实际编译控制。原 62 点累计为 51 K、4 retired、6 compile INVALID、m11 一份历史 timeout、0 待测，共享 helper 按同一个位点的三个 scope 独立列示。正式 INT 台账由后续 merger 更新。

root 在全部执行及窗口释放后有意关闭最后一份当前动态租约。完整有效旧原字节与三十份输出快照保持原值，新增关闭记录保存关闭后的原字节。[关闭附注](root-close-after-all19/close-note.json) · [关闭后租约原件](root-close-after-all19/closed-active-lease.json)

本地归档提交的身份由 Git 记录，全部实际执行仍绑定 receipt HEAD `03e330fe5508642eececf34a3b7c36aabe9f96d0`、产品 source pin `01b4ce0d593543a70d7c121e54b92dca05ebcc98` 和原 manifest。
