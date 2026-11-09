# Standards 轴：fa714c1b...1ee2fa12（产品候选 048ea270）

结论：没有阻断级违规。硬违规 1 条：测试命名没用 GLOSSARY 术语。另有 1 处术语缺口、若干判断题。LITERAL 已覆盖本轮全部命令和路径输入框。各修复都有对应的 RED 证据目录。Endpoint 在入口解析一次，StepOp 把动作名收在一处，两者都符合 ub-mode。

| # | 级别 | 位置 | 依据／气味 |
|---|---|---|---|
| 1 | 硬 | restore/tests/provenance.rs `a_rename_is_not_inferred_across_the_agent_writes`、`…kept_outside_the_agent_writes`；restoreView.test.ts `changes outside the Agent writes…` | domain.md「测试名称使用术语表名称」：应写 Agent Write Reach／Outside Agent Reach |
| 2 | 软 | write_lease.rs `DiskPhase::{Publication,Capture}`／`publish`；model_service.rs `Endpoint` | 新领域概念（用户磁盘发布、基线扫描阶段、上游端点）不在 GLOSSARY，按 domain.md 应交 domain-modeling |
| 3 | 判断 | literalInput.test.ts 允许 `spellCheck={false}` 作为替代写法；ModelServicePanel:77、PriceBookPanel:139 仍在原地写 | 违反 ub-mode「一个决策一处」，留了第二个决策点（这两处不是命令／路径框，本轮也没改） |
| 4 | 判断 | review.rs `Origin::Mixed{recorded}` 与 `Outside{yours}` | Mysterious Name：同一含义（用户写入的结果已记下）用了两个名字 |
| 5 | 判断 | restoreView.ts `items.length - kept(record)` 出现 3 次 | Duplicated Code |
| 6 | 判断 | restore.rs `type Selection=(Vec<Change>,Vec<Change>)` | Data Clump：同类型二元组容易传反 |
| 7 | 判断 | restore.rs `Planned::target`→`target()`；store/review.rs `agent_targets` | Middle Man（一次性包装） |
| 8 | 判断 | diagnostics.rs `prune` 逐项 eprintln 之后，`retain_recent` 又打印返回的错误 | 首个失败日志重复 |
| 9 | 判断 | editor.rs `write_new(#[cfg(test)] created)`、WriteCoordinator `capture_waiting_for_publication` | 测试钩子穿进生产签名（仓库已有同类先例） |
| 10 | 判断 | runView.ts `describeRun(status, lastAttemptUnreachable=false)` | 默认值只服务测试调用，有 Speculative Generality 之嫌 |

张力判断：diagnostics `open_with_room`／`sync`、plan.rs `separator`／`is_blank` 等小函数是为降 CRAP 拆出来的，ub-mode 的 Crapper 允许这样拆，不按「一次性 helper」计。Endpoint 只在入口解析，内部直接信任，没有加防御性兜底。
