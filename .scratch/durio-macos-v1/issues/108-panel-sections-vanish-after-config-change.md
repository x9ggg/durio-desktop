# 108：外部修改仓库配置后，面板的提交、分支、历史与操作记录不短暂消失

ID: 108
Type: task
Status: needs-info
State: open
Assignee: none
Blocked by: none
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-18 本地新建；远端恢复并获授权后创建真实映射）
Updated: 2026-11-23

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其范围、领域契约、测试接缝与授权边界；编号为本地编号。本票是 P2 Git 原生界面验收后的跟进票，不影响 87–100 的接受与 P2「Git 操作面」行的结果。

处理顺序：第 8／9。协调者推荐的处理顺序，用户 2026-11-18 回复「9 条都开票，按你推荐排优先级」批准。编号即顺序。

**现象：** 外部修改 `.git/config` 后有一次界面快照里，CommitBox、分支、提交历史、操作记录整块缺失，「改动」区下面直接是上一次的失败结果文字；几秒后恢复。只观察到一次，没有稳定复现步骤。

**来源：** [P2 Git 原生验收记录](../deliveries/86-p2-git/native-20261118/README.md)的观察；证据在 `/Users/nineofour/Durio-artifacts/p2-git-86/native-20261118/`：part2 场景 6b（`ax/s6b-04-pre.tsv` 对比 `ax/s6b-04b-panel.tsv`）。

## Acceptance criteria

- [ ] 给出稳定的复现步骤，或说明它是一次状态刷新中的正常过渡。
- [ ] 若是缺陷：状态刷新期间这些区块不消失，或显示加载中的说明。

## Scope and verification

按 [docs/agents/testing.md](../../../docs/agents/testing.md)：行为变化先取得有效 RED，再做最小实现；复用既有用例与真实入口夹具。只改本票描述的现象，不顺手调整相邻行为。

## Comments

- 2026-11-18：按用户「9 条都开票」新建。未认领、未实施；未推送、未写 GitHub。
- 2026-11-23：用户回复「都按推荐」，批准协调者的推荐：与票 109 一起派一次复现尝试；复现不出来就按「一次状态刷新中的过渡」记录并关闭。
