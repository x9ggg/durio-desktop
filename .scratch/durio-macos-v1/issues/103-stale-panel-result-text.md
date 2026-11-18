# 103：面板与审阅区的操作结果文字不在状态变化后残留

ID: 103
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: none
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-18 本地新建；远端恢复并获授权后创建真实映射）
Updated: 2026-11-18

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其范围、领域契约、测试接缝与授权边界；编号为本地编号。本票是 P2 Git 原生界面验收后的跟进票，不影响 87–100 的接受与 P2「Git 操作面」行的结果。

处理顺序：第 3／9。协调者推荐的处理顺序，用户 2026-11-18 回复「9 条都开票，按你推荐排优先级」批准。编号即顺序。

**现象：** 上一次操作的结果文字会留在界面上，与当前状态不符：外部切换分支后、Git 读取失败期间，CommitBox 下仍显示上一次的「Git 操作已完成 …」；恢复结果提示（「有冲突，整批暂缓…」「已恢复全部 1 项…」）不随所选批次或新会话清除；「已填入当前会话的输入框，可编辑后发送，或清空草稿取消。」在发送后不消失。

**来源：** [P2 Git 原生验收记录](../deliveries/86-p2-git/native-20261118/README.md)的观察；证据在 `/Users/nineofour/Durio-artifacts/p2-git-86/native-20261118/`：part2（`ax/s9-03-b-dirty.tsv`）；part3a 场景 14b（`shots/14b-01-not-collected.png`）；part3b（`ax/s9-3g-run2-done.tsv`、`ax/s12-3b-batch.tsv`）。

## Acceptance criteria

- [ ] Git 状态读取失败时，面板不再显示上一次面板操作的成功或失败结果。
- [ ] 外部造成 HEAD 或分支变化后，上一次面板操作的结果文字不再作为当前结果显示。
- [ ] 恢复结果提示只显示在它所属的批次上；切换批次或会话后不显示别的批次的结果。
- [ ] 「让 durio 解决」的预填提示在草稿发送或清空后消失。

## Scope and verification

按 [docs/agents/testing.md](../../../docs/agents/testing.md)：行为变化先取得有效 RED，再做最小实现；复用既有用例与真实入口夹具。只改本票描述的现象，不顺手调整相邻行为。

## Comments

- 2026-11-18：按用户「9 条都开票」新建。未认领、未实施；未推送、未写 GitHub。
