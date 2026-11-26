# 113：已打开的 diff 随仓库状态更新，读取失败时说明原因

ID: 113
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: none
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-26 本地新建；远端恢复并获授权后创建真实映射）
Updated: 2026-11-26

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其范围、领域契约、测试接缝与授权边界；编号为本地编号。本票承接 110、111 原生界面验收的新观察 1、2，是既有行为，不是这两票引入的，不影响 87–112 的接受与 P2「Git 操作面」行的结果。

**现象：**

1. 已打开的 diff 不随仓库状态更新：面板提交、外部提交、开始合并之后，diff 头仍显示旧的 blob。index 读取失败再恢复后它才重读，显示「文件尚有合并冲突，没有单一的 index 版本」；之后中止合并、暂存、切换分支，这句话一直留着。
2. index 读取失败时，diff 区只剩「比较基线」选择框和「关闭 Diff」按钮，没有任何说明。

**来源：** [110、111 原生验收记录](../deliveries/p2-followups-110-111/native-20261124/README.md)「新观察」第 1、2 条；证据在 `/Users/nineofour/Durio-artifacts/p2-followups-110-111/native-20261124/`：`ax/b3b-*`、`ax/a3-recovered-*`、`ax/b6e-after-*`、`ax/a2-diff-broken-*.tsv`。

## Acceptance criteria

- [ ] 已打开的 diff 在它所比较的内容变化后（提交、暂存、切换分支、开始或中止合并，含外部造成的）显示新的内容，不继续显示旧的 blob。
- [ ] 合并中止或冲突解决之后，「文件尚有合并冲突」这类说明不再保留。
- [ ] Git 读取失败时，diff 区说明当前无法显示的原因，不只剩控件。
- [ ] 不回退：已打开的 diff 在内容没有变化的重读中不闪、不丢失滚动位置与所选比较基线；票 111 给出的原因文字不变。

## 裁定（2026-11-26）

2026-11-26 用户在提问框中选择「开新票，先不实施」，批准协调者的推荐：两条观察合成一张票。协调者提交推荐时已标明这一条超出原始需求、可以不做。本票只批准开票，未批准开始实施；实现方式未裁定。

第四条验收是协调者开票时加的不回退条目，不在提交给用户的推荐原文里。

## Scope and verification

按 [docs/agents/testing.md](../../../docs/agents/testing.md)：行为变化先取得有效 RED，再做最小实现；复用既有用例与真实入口夹具。只改本票描述的现象，不顺手调整相邻行为。

## Comments

- 2026-11-26：按用户选择「开新票，先不实施」新建。未认领、未实施；未推送、未写 GitHub。
