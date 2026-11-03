# 62：按实际版本审阅与接受改动

ID: 62
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-03 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-62-version-bound-review，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 51, 55
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-03（认领，开始实施）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 展示基线 Diff、逐文件／整批接受及混合来源；内容再次变化使旧接受失效。

**Blocked by:** [51：保护脏缓冲与外部修改](51-buffer-and-external-changes.md)、[55：在授权范围内隔离执行命令](55-authorized-seatbelt-command.md)。

## Acceptance criteria

- [ ] 命令产生实际落盘改动后，按 Change Batch 展示创建、修改、删除、重命名与结果版本，Inline Diff 比较批次基线和真实磁盘结果。
- [ ] 用户可逐文件或整批接受当前展示版本；接受前重验对象和版本，过时视图不产生有效接受决定。
- [ ] 用户保存、外部改动或恢复改变相关内容时，旧接受失效并重新待审阅；混合来源显示含用户修改或归属不确定。
- [ ] 接受与 Run 结束、Verification 结论和磁盘写入事实分别表达；hunk 仅用于导航，非 Git 视图不伪造 HEAD／index。
- [ ] 通过受限 shell 产生改动并演示审阅／接受，验证后续保存、外部变化与批次混合来源导致的过时接受；结果与宿主事实一致。

## Scope and verification

接受是对已落盘版本的审阅决定；拒绝对应的恢复路径由 63 交付。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 9](09-file-git-recovery.md)、[票 20](20-workbench-prototype.md)、[票 22](22-project-workbench.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：票 50 交接（协调者登记）：用户保存目前不建 Change Batch、不与 Run 写入归属（票 53 `WriteCoordinator`）协调，也不标「含你的修改」；混合来源的标示与旧接受失效由本票处理。
- 2026-11-03：前置 51、55 已关闭，认领实施；本票分支 `codex/p1-62-version-bound-review`。未推送、未写 GitHub。
