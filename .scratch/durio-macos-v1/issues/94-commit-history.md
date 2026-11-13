# 94：提交历史

ID: 94
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: 90
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（仅发布本地实施票；远端恢复后创建真实映射）
Updated: 2026-11-14

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 用户可以浏览当前分支的提交历史，点开任一提交查看它改动的文件及其 diff。

**Blocked by:** [90](90-uncommitted-changes-and-diff-targets.md)。

## Acceptance criteria

- [ ] Git 面板提供当前分支的只读提交列表，每条显示短 SHA、标题、作者与时间。
- [ ] 列表分页加载；提交很多的仓库也能打开并继续翻页。
- [ ] 点开提交显示文件清单；每个文件的 diff 标题标明比较对象为该提交对其第一父提交，根提交按全新增显示。
- [ ] 合并提交按对第一父提交显示，并标明它是合并提交。
- [ ] 游离 HEAD 时列表从当前提交开始；空仓库显示「还没有提交」。
- [ ] 读取失败显示原因。

## Scope and verification

无图谱、blame、搜索与跨分支比较。durio 标记在票 100。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ①③。领域依据：[票 41](41-git-operations-surface.md#answer) Q2。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。
