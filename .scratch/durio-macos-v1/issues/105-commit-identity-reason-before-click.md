# 105：缺作者身份时 CommitBox 在提交前就给出原因

ID: 105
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

处理顺序：第 5／9。协调者推荐的处理顺序，用户 2026-11-18 回复「9 条都开票，按你推荐排优先级」批准。编号即顺序。

**现象：** 仓库配置里 `user.name` 为空时，CommitBox 提交前没有不可用原因，按钮可点；点击后才显示「Git 操作未启动：缺少提交者身份（user.name）；请在账户 Git 配置（~/.gitconfig）或仓库配置中设置后重试，未提交」并留一条记录。其它由仓库状态决定的原因已经随状态下发（`GitRepository.commitUnavailable`），身份预检（`git_read::commit_identity`）不在其中。账户层缺身份在原生环境里构造不出来，这条观察来自仓库层的空值。

**来源：** [P2 Git 原生验收记录](../deliveries/86-p2-git/native-20261118/README.md)的观察；证据在 `/Users/nineofour/Durio-artifacts/p2-git-86/native-20261118/`：part2 场景 6c 探索项（`ax/s6c-03-empty-name.tsv`、`s6c-01…`、`s6c-03…`）。

## Acceptance criteria

- [ ] 缺姓名或邮箱时，CommitBox 在点击前显示缺少哪一项和去哪里设置。
- [ ] 点击前的原因与派发前预检取自同一处判定（CODING_STANDARDS「一个决定只放一处」）。
- [ ] 账户层缺身份有一条经真实接缝的自动用例覆盖提交前的呈现；有身份时行为不变。

## 待裁定

票 41 写「缺失时拒绝并给指引」，现行为在点击后满足它；提前提示是否值得做由用户定。P-4 裁定保留了缺身份留「未启动」记录这一点：提前禁用按钮后这条记录不会再产生，需要一并裁定。协调者建议提前提示，并取消那条记录。

## Scope and verification

按 [docs/agents/testing.md](../../../docs/agents/testing.md)：行为变化先取得有效 RED，再做最小实现；复用既有用例与真实入口夹具。只改本票描述的现象，不顺手调整相邻行为。

## Comments

- 2026-11-18：按用户「9 条都开票」新建。未认领、未实施；未推送、未写 GitHub。
