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
