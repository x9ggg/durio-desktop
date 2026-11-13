# 96：提交

ID: 96
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: 87, 93
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（仅发布本地实施票；远端恢复后创建真实映射）
Updated: 2026-11-14

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 用户在 CommitBox 里写提交信息并提交已暂存的内容。提交用用户自己的身份，仓库的 hook 照常运行；失败时看到原始输出。

**Blocked by:** [87](87-git-environment-and-agent-convention.md)、[93](93-panel-git-operations-init-and-staging.md)。

## Acceptance criteria

- [ ] 提交内容恰好是 index：外部做的部分暂存只提交已暂存的部分，工作区余下的修改仍在（P2 场景 4）。
- [ ] 提交前列出将提交的文件；index 为空时不能提交；提交信息必填并原样成为提交信息（含多行、引号与非 ASCII 字符）。
- [ ] 含待审阅改动的文件可以提交，CommitBox 提示数量；提交后这些文件的审阅状态不变（P2 场景 5）。
- [ ] 有未保存缓冲时列出清单；提交内容是磁盘版本，不含缓冲（P2 场景 5）。
- [ ] 缺少作者姓名或邮箱时在派发前拒绝并给出指引，仓库不发生变化。
- [ ] hook 失败、仓库强制签名时提交失败：界面显示 git 的原始输出，index 不变，结果记录为失败（P2 场景 6）。
- [ ] 成功的提交在两段式记录的结果里带提交 SHA；状态与提交历史随即刷新。
- [ ] 不提供 `--no-verify`、amend 与「生成提交信息」。

## Scope and verification

合并进行中的预填合并信息在票 99。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ①③；场景 4、5、6。领域依据：[票 41](41-git-operations-surface.md#answer) Q3。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。
