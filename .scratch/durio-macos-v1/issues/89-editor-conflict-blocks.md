# 89：编辑器里的冲突块

ID: 89
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: none
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（仅发布本地实施票；远端恢复后创建真实映射）
Updated: 2026-11-14

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 打开含 Git 冲突标记的文件时，编辑器高亮每个冲突块，可以在冲突之间跳转，并对每一块一键采用当前、采用传入或两者都保留。

**Blocked by:** None（无前置，可立即开始）。

## Acceptance criteria

- [ ] 编辑器识别缓冲中的冲突标记块并高亮其当前侧与传入侧；含 diff3 风格的共同祖先段时同样识别。
- [ ] 提供上一处／下一处导航，并显示冲突块数量。
- [ ] 每块提供「采用当前」「采用传入」「两者都保留」，结果是去掉标记后的对应内容。
- [ ] 三个动作是普通缓冲编辑：可撤销，使缓冲变为未保存，不直接写盘。
- [ ] 标记不完整或嵌套异常的片段不被当作冲突块，也不被动作改动。
- [ ] 视图层能回答「这段文本是否仍含冲突标记」，供后续「标记为已解决」的警告使用。
- [ ] 不依赖仓库状态：任何含标记的文本文件都适用。

## Scope and verification

不做三方合并编辑器；不涉及暂存、继续或中止。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ③（视图函数），沿用编辑器既有视图测试的做法；场景 11 的块级动作部分。领域依据：[票 41](41-git-operations-surface.md#answer) Q6。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。
