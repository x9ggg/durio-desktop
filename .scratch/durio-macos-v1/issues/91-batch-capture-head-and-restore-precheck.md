# 91：批次与检查点记录捕获时的分支与 HEAD

ID: 91
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: 88
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（仅发布本地实施票；远端恢复后创建真实映射）
Updated: 2026-11-14

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 改动批次与代码检查点记下捕获时所在的分支与 HEAD。用户在另一个分支或提交上恢复旧批次时，预检明确告知这一差异。

**Blocked by:** [88](88-git-identification-and-tree-status.md)。

## Acceptance criteria

- [ ] Git Workspace 中新建的批次与检查点带有捕获时的分支与 HEAD；非 Git 目录为空。
- [ ] 核心库以前向迁移增加该信息；既有记录保持为空且可正常读取与恢复。
- [ ] 恢复预检在当前 HEAD 与捕获时不同时明示差异，并显示两边的分支或短 SHA。
- [ ] 文件版本与批次结果版本不符时仍按既有规则作冲突处理，默认整批暂缓；HEAD 不同本身不构成拒绝理由（P2 场景 9 的恢复部分）。
- [ ] 仓库在批次存续期间切换分支（由夹具以系统 git 完成）后，批次与检查点仍然存在且内容未变。
- [ ] 捕获时读取 HEAD 失败不阻止批次建立，记录为空。

## Scope and verification

不实现分支切换界面；不改变既有恢复规则与非 Git 行为。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ①，沿用恢复与基线的既有测试，并包含「从旧版本升级后数据仍在」的迁移测试；场景 9 的恢复部分。领域依据：[票 41](41-git-operations-surface.md#answer) Q4、[票 09](09-file-git-recovery.md#answer)。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。
