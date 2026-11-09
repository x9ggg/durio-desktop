# 77：切换 Workspace 后发送区不再沿用上一 Workspace 的续作 Task

ID: 77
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

**What to build:** RunsPanel 的续作 Task 状态随当前 Workspace 变化重置，Run 列表只显示当前 Workspace 的 Run，或至少不把别的 Workspace 的 Task 当作默认续作目标。

**来源：** 候选 048ea270 原生复核异常 (1)：用 `open -a` 切到 ws-card 后，发送区仍显示另一 Workspace 的「继续任务…第 4 轮」与其 Run 卡片（[native-048ea270 §异常](../deliveries/native-048ea270-2026-11-10/README.md)）。静态核对：宿主 `store/turns.rs` 对跨 Workspace 续作返回 `TaskElsewhere` 并拒收，消息不会发到错的 Workspace；缺陷在前端 `RunsPanel.tsx` 的 `task` 状态不随 `workspace` 变化重置，`list_runs` 不按 Workspace 过滤（[FACTS](../deliveries/p1-coordinator/review-048ea270-20261110/FACTS.md)）。

## Acceptance criteria

- [ ] 切换到另一个 Workspace 后，发送区回到「新任务」，不显示其他 Workspace 的 Task 行与卡片；原 Workspace 的 Task 可在切回后继续。
- [ ] 旧 Task 残留时直接发送，宿主仍返回「要继续的任务属于另一个 Workspace」，既有 `TaskElsewhere` 测试保留。
- [ ] 在签名 A 上用 `open -a` 切换两个 Workspace 复核发送区与 Run 列表。

## Scope and verification

按 ub-mode 与 [docs/agents/testing.md](../../../docs/agents/testing.md)：先取得真实 RED，再做最小实现；复用既有用例，不设测试数量配额。涉及界面的项以 WebKit 布局夹具或签名 A 原生复核为证据，普通浏览器不替代。

## Comments

- 2026-11-10：协调者按用户裁定「都按你建议」新建。来源为候选 048ea270 的两轴复审与原生复核观察（[处置记录](../deliveries/p1-coordinator/review-048ea270-20261110/README.md)）。未认领、未实施；未推送、未写 GitHub。
