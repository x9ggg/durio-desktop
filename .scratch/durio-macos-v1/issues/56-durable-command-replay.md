# 56：重复提交与重连不重复执行

ID: 56
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-03 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-56-durable-command-replay，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 55
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-03（认领，开始实施）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 持久登记操作、幂等键及事件序号；重复、乱序和重放保持原操作身份，缺口明确可见。

**Blocked by:** [55：在授权范围内隔离执行命令](55-authorized-seatbelt-command.md)。

## Acceptance criteria

- [ ] UI 发起命令后，宿主在可靠登记事务提交后才返回 Accepted；相同幂等键与相同内容返回原操作，异内容复用键明确冲突。
- [ ] 命令、身份链与关键事件有持久序号／确认／重放依据；重复或乱序消息不重复执行命令、不重复生效，重连后的界面能恢复已记录事实。
- [ ] 外部副作用前后记录意图与结果；中间缺段保留待核对／未知，不把当前快照补造成缺失事件或自动重放未知副作用。
- [ ] 必要写入失败阻止依赖的新派发和模型发送，同时允许收束已有活动；Accepted 后强杀进程，已提交记录仍可查询。
- [ ] 以一次受限命令验证重复提交、异内容冲突、断线／重连、事件重放和存储失败，核对 Workspace 实际副作用只发生一次。

## Scope and verification

当前 UI revision 不充当持久事件日志；本票提供可靠命令／事件路径，完整进程恢复由 72 承接。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 7](07-agent-gateway.md)、[票 19](19-storage.md)、[票 10](10-execution-lifecycle.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：前置 55 已关闭，认领实施；本票分支 `codex/p1-56-durable-command-replay`。未推送、未写 GitHub。
