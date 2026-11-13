# 97：分支创建与切换

ID: 97
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: 93
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（仅发布本地实施票；远端恢复后创建真实映射）
Updated: 2026-11-14

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 用户在 BranchPicker 里从当前位置创建并切换到新分支，或切换到已有分支。未提交的内容不会被静默清理；Agent 还在写入时不能切换。

**Blocked by:** [93](93-panel-git-operations-init-and-staging.md)。

## Acceptance criteria

- [ ] BranchPicker 列出本地分支与远端跟踪分支，标出当前分支；被其他 worktree 占用的分支带标签且不可切换。
- [ ] 「创建分支」从当前 HEAD 创建并切换，工作区与 index 原样（P2 场景 7）；名称不合法或已存在时拒绝并说明。
- [ ] 选择远端跟踪分支时创建同名本地分支并跟踪它，不联网。
- [ ] 切换会覆盖未提交内容时被拒：界面列出阻塞文件，只提供「取消」与「先去提交」，工作区与 index 不变（P2 场景 7）。
- [ ] 该 Workspace 有未收束的写入 Run 时切换不可用并说明原因；切换执行期间持有写入归属，与 Agent 写入、恢复串行（P2 场景 8 的切换部分）。
- [ ] 有未保存缓冲时先走既有的未保存门控。
- [ ] 切换后：干净缓冲按磁盘新内容重载，脏缓冲进入冲突状态，版本变化的待审阅文件刷新审阅（P2 场景 9 的重载部分）；批次与检查点不被删除或改写。
- [ ] 游离 HEAD 时可以提交，并提供「从这里创建分支」。

## Scope and verification

不提供强制切换、自动 stash、丢弃后切换、检出任意提交、分支删除与重命名。切换前不自动建检查点。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ①②③；场景 7、8、9。领域依据：[票 41](41-git-operations-surface.md#answer) Q4、[票 09](09-file-git-recovery.md#answer)。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。
