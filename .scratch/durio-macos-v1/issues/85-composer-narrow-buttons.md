# 85：1100 宽窗口下发送区「继续任务」状态的按钮不被挤成多行

ID: 85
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
Updated: 2026-11-10（本地新建）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其范围、领域契约、验证规则与授权边界；编号为本地编号。本票是 77–83 并入 main 后的跟进小修，不阻塞 47／76 的阶段判定与接受；修复产生新产品候选时，按 74／76 既有流程重新签名并做必要原生复核。

**What to build:** 发送区处于「继续任务…」状态且续作说明较长时，「新任务」与「加入编辑器选区」两个按钮各自保持单行；续作说明自己换行或截断。

**来源：** 票 77 在签名 A `a38eaf6b` 上的原生复核观察 1（[原生复核记录](../deliveries/native-a38eaf6b-2026-11-10/README.md)）。窗口宽 1100 时，续作说明把右侧两个按钮挤成窄列：「新任务」一字一行，「加入编辑器选区」拆成 3 行（[s1](../deliveries/native-a38eaf6b-2026-11-10/t77/shots/s1-ws60014fae-continuing.png)、[s3](../deliveries/native-a38eaf6b-2026-11-10/t77/shots/s3-switch2-back-ws60014fae.png)、[s5](../deliveries/native-a38eaf6b-2026-11-10/t77/shots/s5-switch4-back-ws60014fae.png)）。「新任务」状态下两个按钮都是单行（[s2](../deliveries/native-a38eaf6b-2026-11-10/t77/shots/s2-switch1-ws-card.png)）。两轴评审核对过：77–83 没有一张票覆盖它，79 只管审阅卡。

## Acceptance criteria

- [ ] 1100 宽窗口、续作说明超过一行时，「新任务」与「加入编辑器选区」各自单行，发送区不产生横向滚动。
- [ ] 「新任务」状态的布局不变，既有 1100／460／400 布局用例不回退。

## Scope and verification

按 ub-mode 与 [docs/agents/testing.md](../../../docs/agents/testing.md)：先取得真实 RED，再做最小实现；复用既有用例，不设测试数量配额。以 WebKit 布局夹具或签名 A 原生复核为证据，普通浏览器不替代。

## Comments

- 2026-11-10：按用户裁定「按建议做」新建。未认领、未实施；未推送、未写 GitHub。
