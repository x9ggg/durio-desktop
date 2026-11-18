# 104：面板拒绝原因显示在对应控件处，前提满足后不再保留

ID: 104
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

处理顺序：第 4／9。协调者推荐的处理顺序，用户 2026-11-18 回复「9 条都开票，按你推荐排优先级」批准。编号即顺序。

**现象：** 不属于提交的拒绝原因也显示在 CommitBox「提交已暂存改动」按钮下方：分支创建被拒（「分支名「…」不合法」「分支「…」已存在」）、工具链未登记都在那里，而发起操作的 BranchPicker 或文件行附近没有提示。工具链未登记的提示在登记成功后仍留在原处，直到下一次操作结果替换它。

**来源：** [P2 Git 原生验收记录](../deliveries/86-p2-git/native-20261118/README.md)的观察；证据在 `/Users/nineofour/Durio-artifacts/p2-git-86/native-20261118/`：part2 补点 B 与 7a（`ax/b-03-after-stage.tsv`、`ax/s7a-03-invalid-name.tsv`、`ax/s7a-06-existing-name.tsv`）。

## Acceptance criteria

- [ ] 分支创建、切换、跟踪被拒的原因显示在 BranchPicker 处。
- [ ] 暂存、取消暂存、放弃、标记已解决被拒的原因显示在改动列表处。
- [ ] 工具链登记成功后，「项目工具链未登记…」不再显示。
- [ ] 提交被拒的原因仍在 CommitBox，既有用例不回退。

## Scope and verification

按 [docs/agents/testing.md](../../../docs/agents/testing.md)：行为变化先取得有效 RED，再做最小实现；复用既有用例与真实入口夹具。只改本票描述的现象，不顺手调整相邻行为。

## Comments

- 2026-11-18：按用户「9 条都开票」新建。未认领、未实施；未推送、未写 GitHub。
