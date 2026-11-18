# 102：被拒或未启动的面板 Git 操作在「操作记录」里的去留一致

ID: 102
Type: task
Status: needs-triage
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

处理顺序：第 2／9。协调者推荐的处理顺序，用户 2026-11-18 回复「9 条都开票，按你推荐排优先级」批准。编号即顺序。

**现象：** 面板操作在派发前被拒时，进不进「操作记录」不一致。提交失败、缺作者身份的「未启动」各成一条；项目工具链未登记的「未启动」（`workspace_execution.rs` 的「项目工具链未登记或与登记不一致，未启动」）、分支名非法或已存在的拒绝不留记录。

**来源：** [P2 Git 原生验收记录](../deliveries/86-p2-git/native-20261118/README.md)的观察；证据在 `/Users/nineofour/Durio-artifacts/p2-git-86/native-20261118/`：part1 场景 11.3（`ax/s11-14-ui-after-confirm.tsv`）；part2 补点 B（`ax/b-03-after-stage.tsv`、`ax/s7a-03-invalid-name.tsv`、`ax/s7a-06-existing-name.tsv`）与 6a／6b／6c 的对照。

## Acceptance criteria

- [ ] 同一类拒绝在「操作记录」里的去留有一条成文规则，写进票 100 或规格 86 的 Comments，实现与它一致。
- [ ] 按规则应留记录的拒绝，条目写明未启动及原因，不冒称失败或成功。
- [ ] 按规则不留记录的拒绝，界面仍给出可见原因。

## 待裁定

票 41 Q8 写「操作记录只含面板发起的操作与 Run 期间的 Git 效果」，没有区分输入校验类拒绝与环境前提类拒绝。协调者建议：用户已经明确发起、因环境前提没能运行的（工具链未登记、隔离自检未过、缺身份）留「未启动」记录；纯输入校验（分支名非法、已存在、空提交信息）不留。

## Scope and verification

按 [docs/agents/testing.md](../../../docs/agents/testing.md)：行为变化先取得有效 RED，再做最小实现；复用既有用例与真实入口夹具。只改本票描述的现象，不顺手调整相邻行为。

## Comments

- 2026-11-18：按用户「9 条都开票」新建。未认领、未实施；未推送、未写 GitHub。
