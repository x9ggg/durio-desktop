# 111：index 存在但不可读时，Git 读取失败的原因文字如实

ID: 111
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

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其范围、领域契约、测试接缝与授权边界；编号为本地编号。本票是 101–107 原生界面验收后的跟进票，超出票 106 的验收范围，不影响 87–107 的接受与 P2「Git 操作面」行的结果。

**现象：** 对正常长度（638 字节）的 `.git/index` 执行 `chmod 000` 后，界面显示「Git 读取失败：failed to read index: '…/.git/index' no longer exists; class=Index (10)」。文件其实存在，只是没有读权限；外部 git 报的是 `index file open failed: Permission denied`。旧状态确实没有显示，问题只在原因文字。票 106 的评审修复 S2 只改写「短于最小长度」的情形，正常长度时保留 libgit2 的原因，所以这不算票 106 失败。

**来源：** [101–107 原生验收记录](../deliveries/p2-followups-101-107/native-20261120/README.md)「新观察」A 段第 1 条与票 106 抽查一行；证据在 `/Users/nineofour/Durio-artifacts/p2-followups-101-107/native-20261120/`：`seg-a/106-3-disk.txt`、`seg-a/ax/106-3-index-chmod000.tsv`。

## Acceptance criteria

- [ ] index 文件存在但没有读权限时，原因文字不说文件不存在，并说明是无法读取。
- [ ] index 文件存在但内容过短时，diff、面板、冲突这几条读取路径的原因文字也不说文件不存在，与头部状态读取给出的原因一致。
- [ ] 票 106 的两条验收不回退：内容无效的 index 的原因文字如实；读取失败时不显示旧状态（票 41 Q9 场景 3）。

## 裁定（2026-11-23）

用户 2026-11-23 回复「都按推荐」，批准协调者的推荐：开一张小票。协调者提交推荐时已标明这一条超出原始需求、可以不做。

本票只批准开票，未批准开始实施。

用户同日回复「106 那条也并进 111 的验收」：票 106 实现者备注①并入本票，即上面第二条验收。备注原文：只有头部状态读取路径（`git_read.rs` 的 `tree_status`）改写了原因；diff、面板、冲突读取各自调用 `repo.index()`，遇到过短的 index 仍会报「no longer exists」。

## Scope and verification

按 [docs/agents/testing.md](../../../docs/agents/testing.md)：行为变化先取得有效 RED，再做最小实现；复用既有用例与真实入口夹具。只改本票描述的现象，不顺手调整相邻行为。

## Comments

- 2026-11-23：按用户「都按推荐」新建。未认领、未实施；未推送、未写 GitHub。
- 2026-11-23：用户回复「106 那条也并进 111 的验收」。票 106 实现者备注①由「相邻未裁定项」改为本票第二条验收。仍只开票，未批准实施。
- 2026-11-24：用户回复「按推荐，先做 111 再做 110」，批准开始实施本票（先做本票）；此前「只批准开票，未批准开始实施」就本票解除。未授权推送与写 GitHub。
