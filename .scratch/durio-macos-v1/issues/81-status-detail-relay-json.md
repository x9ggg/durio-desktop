# 81：run.status_detail 不再保存 relay 的原始 JSON 错误文本

ID: 81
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

**What to build:** 模型调用失败时核心库 `run.status_detail` 保存结构化或面向用户的原因，relay 的原始 JSON 只保留在 Attempt 记录中。

**来源：** 候选 60014fae 与 048ea270 原生复核观察 (b)：卡片已显示纯文本提示，但 `run.status_detail` 仍存 `durio-relay API error (502): {"message":…,"type":"durio_relay"}`（[native-60014fae R5](../deliveries/native-60014fae-2026-11-10/README.md)）。

## Acceptance criteria

- [ ] 新写入的 `status_detail` 不含 relay JSON 原文；Attempt 的原文仍可在 Trace 中回读。
- [ ] 不迁移既有行，旧值的展示路径不变；若需迁移，由协调者编号。

## Scope and verification

按 ub-mode 与 [docs/agents/testing.md](../../../docs/agents/testing.md)：先取得真实 RED，再做最小实现；复用既有用例，不设测试数量配额。涉及界面的项以 WebKit 布局夹具或签名 A 原生复核为证据，普通浏览器不替代。

## Comments

- 2026-11-10：协调者按用户裁定「都按你建议」新建。来源为候选 048ea270 的两轴复审与原生复核观察（[处置记录](../deliveries/p1-coordinator/review-048ea270-20261110/README.md)）。未认领、未实施；未推送、未写 GitHub。
