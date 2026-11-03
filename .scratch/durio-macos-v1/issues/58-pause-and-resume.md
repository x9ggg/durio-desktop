# 58：暂停与明确继续

ID: 58
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-04 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-58-pause-and-resume，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 57
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-04（认领，开始实施）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 模型、工具和文件动作进入可继续边界；显示“正在暂停”，暂停期间批准不会自动继续。

**Blocked by:** [57：处理越界审批与保存规则](57-scoped-approvals.md)。

## Acceptance criteria

- [ ] 用户请求暂停后立即阻止新步骤，界面先显示正在暂停；在途模型、工具或文件动作达到已确认可继续边界后才显示已暂停。
- [ ] 执行阶段、等待原因、连接状态与控制请求分别表达，暂停不被误写为完成、进程挂起或已停止全部资源。
- [ ] 暂停期间审批通过只更新授权结果，任务保持暂停，须用户明确继续；重复／迟到控制消息不导致重复派发。
- [ ] 继续核对 Run、资源、版本与有效授权；不能继续原执行时明确转到重建流程，不暗中创建新 Run 或重放动作。
- [ ] 使用实际模型／工具／文件路径的可控夹具验证在途暂停、等待审批时暂停、批准后仍暂停及继续后的下一步；界面与宿主事实一致。

## Scope and verification

交付 P1 任务暂停与继续；OS 进程挂起不是本票替代实现。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 10](10-execution-lifecycle.md)、[票 20](20-workbench-prototype.md)、[票 8](08-security-boundaries.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-04：票 57 交接（协调者登记）：暂停等待放在 `await_decision` 返回 Ok 之后、`write_batch` 之前，不要并入 halted，否则审批会被记为过时。
- 2026-11-04：前置 57 已关闭，认领实施；本票分支 `codex/p1-58-pause-and-resume`。未推送、未写 GitHub。
