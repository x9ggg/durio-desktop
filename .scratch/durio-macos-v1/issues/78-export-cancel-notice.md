# 78：诊断导出被保存面板取消时给出可见提示

ID: 78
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

**What to build:** 诊断导出在保存面板返回取消或无路径时，界面显示「未导出」与原因，而不是静默恢复按钮；Go to Folder 中按 Return 导致整个面板关闭的行为如实提示。

**来源：** 74 观察项：Go to Folder 用 Return 收起会关闭整个保存面板，不写文件，界面无提示；Escape 只关 Go to Folder（[native-048ea270 §3a](../deliveries/native-048ea270-2026-11-10/README.md)）。Spec 复审 #4（[SPEC](../deliveries/p1-coordinator/review-048ea270-20261110/SPEC.md)）。

## Acceptance criteria

- [ ] 保存面板取消或未返回路径时，导出入口显示未导出及原因，按钮状态与事实一致。
- [ ] 正常导出与 blocked 场景导出的既有证据与行为不变。
- [ ] 在签名 A 上复核 Return 收起 Go to Folder 的路径。

## Scope and verification

按 ub-mode 与 [docs/agents/testing.md](../../../docs/agents/testing.md)：先取得真实 RED，再做最小实现；复用既有用例，不设测试数量配额。涉及界面的项以 WebKit 布局夹具或签名 A 原生复核为证据，普通浏览器不替代。

## Comments

- 2026-11-10：协调者按用户裁定「都按你建议」新建。来源为候选 048ea270 的两轴复审与原生复核观察（[处置记录](../deliveries/p1-coordinator/review-048ea270-20261110/README.md)）。未认领、未实施；未推送、未写 GitHub。
