# 83：测试命名与术语表对齐，补齐 Agent Write Reach 等术语

ID: 83
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: none
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-10 本地新建，远端恢复后创建真实映射）
Updated: 2026-11-10

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其范围、领域契约、验证规则与授权边界；编号为本地编号。本票是 P1 阶段判定后的跟进小修，不阻塞 47／76 的阶段判定与接受；修复产生新产品候选时，按 74／76 既有流程重新签名并做必要原生复核。

**What to build:** 按 docs/agents/domain.md 将 restore／restoreView 相关测试名改用 GLOSSARY 术语；经 domain-modeling 为「Agent 写入范围（Agent Write Reach）」「范围外（Outside Agent Reach）」「用户磁盘发布」「基线扫描阶段」「上游端点」补条目。

**来源：** Standards 复审 #1、#2（[STANDARDS](../deliveries/p1-coordinator/review-048ea270-20261110/STANDARDS.md)）：`restore/tests/provenance.rs`、`restoreView.test.ts` 用例名未用术语；`write_lease.rs` `DiskPhase`、`model_service.rs` `Endpoint` 不在 GLOSSARY。

## Acceptance criteria

- [ ] 相关测试名使用术语表名称，行为与断言不变。
- [ ] GLOSSARY 新增条目有 Avoid 与关系说明，与 53／62／70 票的现行决议一致。

## Scope and verification

按 ub-mode 与 [docs/agents/testing.md](../../../docs/agents/testing.md)：先取得真实 RED，再做最小实现；复用既有用例，不设测试数量配额。涉及界面的项以 WebKit 布局夹具或签名 A 原生复核为证据，普通浏览器不替代。

## Comments

- 2026-11-10：协调者按用户裁定「都按你建议」新建。来源为候选 048ea270 的两轴复审与原生复核观察（[处置记录](../deliveries/p1-coordinator/review-048ea270-20261110/README.md)）。未认领、未实施；未推送、未写 GitHub。

## 实施记录（2026-11-10）

分支 `codex/p1-fu-83`（基于 `codex/p1-followups-77-83`），worktree `.claude/worktrees/t83`。未推送。

- **GLOSSARY**（`95642c3b`）：按 domain-modeling 格式新增「上游端点（Upstream Endpoint）」（放在模型服务配置之后）、「用户磁盘发布（User Disk Publication）」「基线扫描阶段（Baseline Capture）」（放在混合来源之后），各带 _Avoid_ 与关系说明。含义取自 53 票 2026-11-08／09 发布／捕获协调记录（保存、另存为、文件树操作与重叠扫描互不交叠；外部程序与 Terminal 不在协调内）和 70 票 2026-11-09 同一解析记录（认证用途与请求目标同源；写法等价视为同一端点，同源不同路径拒发）。82 票的查询串／片段拒绝尚未合入，条目未写入。「Agent 写入范围」「范围外改动」两条在 GLOSSARY 已有（含 Avoid），本票未改动。
- **测试改名**（`3821c007`）：`restore/tests/provenance.rs` 中 `…kept_outside_the_agent_writes` 改为 `…kept_outside_agent_reach`，`a_rename_is_not_inferred_across_the_agent_writes` 改为 `…across_the_edge_of_agent_write_reach`；`restoreView.test.ts` 中两条 `outside the Agent writes` 改为 `Outside Agent Reach`。断言消息（provenance.rs:255）与 `run_manager/tests/recovery.rs` 的终端用例不属本票，均未改动。
- **证据**（`.scratch/checks/fu-83-rename/`，纯重构，RED 不适用）：`rust-before`／`rust-after` 两份均 PASS，同为 21 项 provenance 用例；`ts-before`／`ts-after` 两份均 PASS，同为 10 项 restoreView 用例；`same-bytes-but-names.py` 遮去四个名字后两份文件逐字节相同（输出与哈希见 `same-bytes-but-names.txt`）；提交 hook `pnpm check` PASS（`commit-hook-3821c007.log`：Rust 1128 passed／0 failed／26 ignored，Node 145／0）。
- **度量**：没有改动产品函数，crapper／dryer／mutator 不适用。

| 验收项                                                           | 现状                                            |
| ---------------------------------------------------------------- | ----------------------------------------------- |
| 相关测试名使用术语表名称，行为与断言不变                         | 通过：改名前后用例数与结果相同，遮名后字节相同  |
| GLOSSARY 新增条目有 Avoid 与关系说明，与 53／62／70 现行决议一致 | 通过（文档）：三条新增；两条 Reach 术语原已存在 |
