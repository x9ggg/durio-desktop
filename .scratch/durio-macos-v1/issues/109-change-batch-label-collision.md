# 109：同一会话里不同 Run 的批次标题可区分

ID: 109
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

处理顺序：第 9／9。协调者推荐的处理顺序，用户 2026-11-18 回复「9 条都开票，按你推荐排优先级」批准。编号即顺序。

**现象：** 同一会话里两个不同 Run 产生的批次都显示为「Change Batch #1」（`reviewView.ts` 的标题取 `batch.seq`）。两者并列或先后出现时，单看标题分不出是哪一个。

**来源：** [P2 Git 原生验收记录](../deliveries/86-p2-git/native-20261118/README.md)的观察；证据在 `/Users/nineofour/Durio-artifacts/p2-git-86/native-20261118/`：part3b（`ax/s12-3b-batch.tsv`）。

## Acceptance criteria

- [ ] 同一视图里出现的两个批次，标题或紧邻的说明能区分它们各自属于哪个 Run。

## 待裁定

`seq` 若本来就是 Run 内序号，这是呈现问题而不是数据问题；也可能是既有设计。先确认 `seq` 的含义再决定改标题还是补 Run 标识。

## Scope and verification

按 [docs/agents/testing.md](../../../docs/agents/testing.md)：行为变化先取得有效 RED，再做最小实现；复用既有用例与真实入口夹具。只改本票描述的现象，不顺手调整相邻行为。

## Comments

- 2026-11-18：按用户「9 条都开票」新建。未认领、未实施；未推送、未写 GitHub。
