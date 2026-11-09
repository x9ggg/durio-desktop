# 79：窄窗口下审阅卡「重命名（自 …）」不溢出，版本事实行「字节」不拆行

ID: 79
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

**What to build:** 审阅卡的重命名来源标签在窄宽度下换行或截断，版本事实行的单位与数值不被拆成两行。

**来源：** 候选 048ea270 原生复核与 review-card-layout 评审中记录的两项既知观察（[native-048ea270 §2](../deliveries/native-048ea270-2026-11-10/README.md)、[review-card-layout 整合](../integrations/review-fix-a9928e98-2026-11-09/README.md)）。

## Acceptance criteria

- [ ] 400px 与 460px 窗宽下，「重命名（自 …）」不产生横向滚动，「字节」与数值同在一行。
- [ ] WebKit 布局夹具覆盖这两个用例，既有 1100／460／400 用例不回退。

## Scope and verification

按 ub-mode 与 [docs/agents/testing.md](../../../docs/agents/testing.md)：先取得真实 RED，再做最小实现；复用既有用例，不设测试数量配额。涉及界面的项以 WebKit 布局夹具或签名 A 原生复核为证据，普通浏览器不替代。

## Comments

- 2026-11-10：协调者按用户裁定「都按你建议」新建。来源为候选 048ea270 的两轴复审与原生复核观察（[处置记录](../deliveries/p1-coordinator/review-048ea270-20261110/README.md)）。未认领、未实施；未推送、未写 GitHub。
