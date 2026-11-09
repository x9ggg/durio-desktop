# 80：降级实例退出时清理残留的 activate.sock

ID: 80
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

**What to build:** 隔离自检失败进入降级模式的实例在正常退出时清理自己建立的 `run/activate.sock`，与 `gateway.sock` 一致。

**来源：** 候选 048ea270 原生复核异常 (4)：D1 降级实例 ⌘Q 后隔离数据区残留 `run/activate.sock`，`gateway.sock` 已清理；下次启动会先删残留 socket（[native-048ea270 §3c](../deliveries/native-048ea270-2026-11-10/README.md)）。

## Acceptance criteria

- [ ] 降级实例正常退出后数据区 `run/` 下不残留 activate.sock；强退路径仍由下次启动清理，行为不变。
- [ ] 以真实入口夹具复现并覆盖降级退出路径。

## Scope and verification

按 ub-mode 与 [docs/agents/testing.md](../../../docs/agents/testing.md)：先取得真实 RED，再做最小实现；复用既有用例，不设测试数量配额。涉及界面的项以 WebKit 布局夹具或签名 A 原生复核为证据，普通浏览器不替代。

## Comments

- 2026-11-10：协调者按用户裁定「都按你建议」新建。来源为候选 048ea270 的两轴复审与原生复核观察（[处置记录](../deliveries/p1-coordinator/review-048ea270-20261110/README.md)）。未认领、未实施；未推送、未写 GitHub。
