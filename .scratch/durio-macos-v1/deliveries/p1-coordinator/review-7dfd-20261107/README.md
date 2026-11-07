# 固定候选独立双轴评审与修复

候选 `7dfd0a07cd7c141468e624babb418bc1c058b5ee`；产品 `28ef9f08`；协调归档前 INT `bc665cf6d29f8ba9f885119b59f9df0b587ca19c`。独立 [Spec](spec.md) 9 项、[Standards](standards.md) 10 项；存在重叠，不相加成独立缺陷总数。Standards 另 1 项可选查询优化，当前不作阻塞。两份评审均仅静态审查，未新跑检查。

| 修复组 | 责任票 | 对应发现 | 当前状态 |
| --- | --- | --- | --- |
| restore | 53, 62, 63 | Spec 1；Standards 1–2：Workspace 根及同名对象身份、CleanOnly 父路径恢复失败 | 首修已整合。第二轮发现的 51／63 写入交接修复亦已整合，等待独立复审及新原生核验。62 接受对象身份缺口待修，相关票保持 open。[51／63 整合](../../../integrations/51-editor-handoff-2026-11-07/README.md) |
| terminal | 59, 64, 65, 66 | Spec 3–5；Standards 3：最终授权、撤销后输入、重启身份、Stop 与 Keep 顺序及未知结果 | 首修和第二轮发现的 66 重试 Keep 批准修复均已整合，四票保持 open，待受影响独立复审。[66 整合](../../../integrations/66-current-keep-approval-2026-11-08/README.md) |
| tool-dispatch | 57, 61 | Spec 2：最终 ToolCall 派发重新核对批准对象 | 产品 `b4b4dd72` 已[本地整合](../../../integrations/57-final-dispatch-2026-11-07/README.md)；五项真实 RED、22 项 GREEN、四个定向 KILLED 与普通完整 hook，两票仍 open，待受影响独立复审 |
| buffers | 51, 73 | Spec 6：未持久脏状态门控及退出承诺前保留持久草稿 | 73 已再次技术关闭，q2 仍绑定旧候选。51 的写入交接修复已整合，保持 open，待受影响独立复审及新原生长 IPC 核验。[51／63 整合](../../../integrations/51-editor-handoff-2026-11-07/README.md) |
| model | 69, 70, 71 | Spec 7–8；Standards 4：凭证轮换与最终发送顺序、HTTP redirect 重发/采集 | 已实现并[本地整合](../../../integrations/70-review-send-2026-11-07/README.md)。M39、实际发送顺序与首响应记录已合入。复用组合 91 项 LLVM 和普通完整 hook；三票仍 open，待受影响独立复审 |
| verification | 67, 68 | Spec 9；Standards 5–7：工具链有效性、精确命令、Required skip 失效与输入边界 | 已整合，第二轮两轴复审无本组新增发现；61／63前置修复仍进行，票暂保留open |
| prices | 75 | Standards 8：发送后同毫秒修订不得重估 | 待修复 |
| tier-a | 74 | Standards 9–10：完整资源清单和安全临时下载 | 首修已整合，第二轮发现HTML入口缺失及staged运行时固定来源复核缺口；73前置恢复，继续同票资源与Host切片 |

先修已实现范围的缺陷；74 的既定 Host 剩余工作随后继续。依赖图及 18 行定义不变；重开不抹去既有成果。各组 fresh implementer 独立 worktree，从本归档后的 INT 出发，merger 串行整合；共同实现面按实际冲突协调。各修复组当前状态见上表，47／76 保持用户接受边界。

首批已分配 repair63_review_boundaries、repair64_review_lifecycle、repair74_review_assets，均从 `9be731f6` 的 fresh 独立树开始；首批准备时恢复组持唯一 Rust 窗口，终端静态准备，74 先执行独立 Node 检查。其后缓冲、模型、Verification 与 ToolCall 最终对象核对已分配；价格仍待分配。

63 已在未改产品代码上取得 10 项真实业务 RED；[协调者核对](root-63-red-audit.json)确认 192 输入前后稳定，仅 3 个测试文件不同于 pin，3 份原始产物 SHA 一致。首编译错误独立保留，不算 RED。首批回归准备阶段，63 释放 Rust 窗口进行实现，64 准备真实入口回归。74 随后完成 Node 24 项、质量测量及普通产品提交 hook，原件已随资源修复整合。

64 的实际入口取得 10 项业务 RED 与 1 项 Stop-first 正控；[协调核对](root-64-red-audit.json)确认 200 输入前后稳定，10 个测试／接缝文件由保存 patch 从 pin 重建一致，其余 190 输入与 pin 相同，3 份原始产物 SHA 相符。随后原基点 GREEN 11 项通过。产品 `aca3edff` 已快进整合，组合候选 82 项 LLVM 回归及普通完整 hook 通过。所选位点及首轮无效夹具另见[整合与证据适用范围](../../../integrations/64-review-lifecycle-2026-11-07/README.md)。51／73 缓冲组已从 `60db1795` 分配 fresh repair51_review_buffer_gates，先做 Node 及真实入口回归。

后续迁移顺序：已整合 M37 为对象身份；51/73 追加 M38 `quit_completion`，把 prepared-quit marker 与同事务删除/提交凭证对应，失败或无法核实不判 Clean；70 已追加 M39 `attempt.credential_version`，旧值保留 NULL。原有 SQL 不改，最终组合的升级夹具须保留各新项逆转。

51/73 初始修复产品 `12face33`／归档 `a6ade961` 已有普通 full 404／48／130／Rust1020 pass、25 ignored，以及20项失败路径和107项LLVM。它们不覆盖后来取得真实 RED 的“首答clean→等基线→新dirty”顺序。q1隔离包虽已构建并通过guard、仍未启动；最终GUI须绑定完整收口后的候选，不把旧包当作新代码实证。
