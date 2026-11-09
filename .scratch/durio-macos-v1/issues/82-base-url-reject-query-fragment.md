# 82：模型服务地址保存时拒绝带查询串或片段的 base URL

ID: 82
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

**What to build:** `check_base_url` 在保存设置时拒绝含 `?` 查询串或 `#` 片段的地址并给出可操作原因；`Endpoint::target` 的拼接只对无查询串与片段的地址成立。

**来源：** Spec 复审 #2：`Endpoint::parse` 保留查询串与片段，`target()` 直接拼路径，`?k=1` 会得到 `/v1?k=1/responses`；用途与目标同源，「用途相同⇒目标相同」不变量仍成立，缺口是边界校验（[SPEC](../deliveries/p1-coordinator/review-048ea270-20261110/SPEC.md)、[处置](../deliveries/p1-coordinator/review-048ea270-20261110/README.md)）。票 70:205。

## Acceptance criteria

- [ ] 带查询串或片段的地址在保存时被拒绝，错误落在 BaseUrl 字段并说明原因；已存设置不受影响。
- [ ] 用途与目标仍由同一次解析得出，既有大小写、默认端口、IDN、尾斜杠用例保留。

## Scope and verification

按 ub-mode 与 [docs/agents/testing.md](../../../docs/agents/testing.md)：先取得真实 RED，再做最小实现；复用既有用例，不设测试数量配额。涉及界面的项以 WebKit 布局夹具或签名 A 原生复核为证据，普通浏览器不替代。

## Comments

- 2026-11-10：协调者按用户裁定「都按你建议」新建。来源为候选 048ea270 的两轴复审与原生复核观察（[处置记录](../deliveries/p1-coordinator/review-048ea270-20261110/README.md)）。未认领、未实施；未推送、未写 GitHub。
