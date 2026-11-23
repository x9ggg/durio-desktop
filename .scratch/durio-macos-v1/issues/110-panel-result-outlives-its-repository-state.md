# 110：面板操作结果文字不在仓库状态变化后继续当作当前结果

ID: 110
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: none
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-23 本地新建；远端恢复并获授权后创建真实映射）
Updated: 2026-11-24

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其范围、领域契约、测试接缝与授权边界；编号为本地编号。本票承接[票 103](103-stale-panel-result-text.md) 的待裁定项①与 101–107 原生界面验收的两条同类观察，不影响 87–107 的接受与 P2「Git 操作面」行的结果。

**现象：** 上一次面板 Git 操作的结果文字，在仓库状态已经变化之后仍作为当前结果显示。已观察到四种情形：

1. 同一分支上 HEAD 被外部移动（提交、reset）后，「Git 操作已完成」仍在。票 103 只在分支名变化、游离 SHA 变化、分支↔游离切换时隐藏旧结果；`GitHead` 在分支上不带 SHA，视图看不出同分支的移动。
2. Git 读取失败时旧结果被隐藏，读取恢复且 HEAD 不变后它又显示出来。
3. 外部删掉 `.git/index.lock` 后，改动列表仍显示上一次的「…index.lock: File exists」；外部提交并开始合并后，CommitBox 仍显示「Git 操作已完成 [main 9f041bd] …」。
4. 手动点改动区的「刷新 Git」之后，上一次操作的结果文字仍然显示（2026-11-24 并入）。

**来源：** 票 103 Comments 2026-11-18 的待裁定项①②；[101–107 原生验收记录](../deliveries/p2-followups-101-107/native-20261120/README.md)「新观察」A 段第 2 条、B 段第 3 条，证据在 `/Users/nineofour/Durio-artifacts/p2-followups-101-107/native-20261120/`：`seg-a/ax/103-2b-same-branch-commit.tsv`、`seg-a/ax/106-4-recovered.tsv`、`seg-b/ax/105-1b-empty-name-refocus.tsv`、`seg-b/ax/107-3b-merging.tsv`。

## Acceptance criteria

- [ ] 同一分支上 HEAD 被外部移动后，上一次面板操作的结果文字不再作为当前结果显示。
- [ ] Git 读取失败后恢复时，失败之前的面板结果不重新出现。
- [ ] 外部变化使上一次结果所描述的前提不再成立时（例如 index.lock 已消失、已开始合并），该结果不再作为当前结果显示。
- [ ] 手动刷新 Git 状态之后，上一次面板操作的结果文字不再作为当前结果显示。
- [ ] 票 103 已覆盖的情形不回退；操作记录里的历史条目不受影响。

## 裁定（2026-11-23）

用户 2026-11-23 回复「都按推荐」，批准协调者的推荐：这三种情形合成一张票，不塞进票 103。实现方式未裁定。已知约束：让视图看出同分支 HEAD 移动需要协议带上分支上的 HEAD SHA，Rust 侧约 17 处构造点（票 103 Comments）；票 103 待裁定项②（调用本身抛错的提示、宿主报告「HEAD 未采集」的结果在 HEAD 变化时不隐藏）在本票实施时一并考虑。

本票只批准开票，未批准开始实施。

## Scope and verification

按 [docs/agents/testing.md](../../../docs/agents/testing.md)：行为变化先取得有效 RED，再做最小实现；复用既有用例与真实入口夹具。只改本票描述的现象，不顺手调整相邻行为。

## Comments

- 2026-11-23：按用户「都按推荐」新建。未认领、未实施；未推送、未写 GitHub。
- 2026-11-24：用户回复「都按推荐，继续」，批准协调者的推荐：[票 112 原生验收](../deliveries/p2-followups-112/native-20261123/README.md)的新观察 2（手动刷新之后上一次操作的结果文字仍在）并入本票，即上面第 4 种情形与对应的一条验收。同一轮的新观察 1（index 读取失败再恢复后，分支处重新出现更早那次切换分支的结果文字）是第 2 种情形的又一次观察，证据在 `/Users/nineofour/Durio-artifacts/p2-followups-112/native-20261123/`（`ax/n8*-*.tsv`）。仍只开票，未批准实施。
- 2026-11-24：用户回复「按推荐，先做 111 再做 110」，批准开始实施本票（在票 111 之后做本票）；此前「只批准开票，未批准开始实施」就本票解除。未授权推送与写 GitHub。
