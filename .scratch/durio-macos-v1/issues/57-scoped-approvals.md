# 57：处理越界审批与保存规则

ID: 57
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-03 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-57-scoped-approvals，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 56
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-03（认领，开始实施）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 批准、拒绝、取消、超时和过时审批对应具体操作；保存规则需显式选择并在下次重验。

**Blocked by:** [56：重复提交与重连不重复执行](56-durable-command-replay.md)。

## Acceptance criteria

- [ ] 范围内操作按既定规则自动执行；越界请求显示实际资源、动作、用途、Run、期限与规则版本，只有匹配仍有效操作的批准才可生效。
- [ ] 拒绝、取消、超时、参数或资源变化、旧 Run 与迟到批准均不交出原操作；重复批准不导致重复执行。
- [ ] 临时补充授权只在当前 Run 有效；保存为 Workspace 规则由用户显式选择，下一次按实际资源与现行规则重验。
- [ ] 项目说明、模型文本和工具输出不能产生或扩大授权；界面区分请求等待、已拒绝、已过时和已生效的真实状态。
- [ ] 授权扩大只影响生效后新命令；现存长进程需要新权限时显示待重启，不能伪装已获得新 profile。
- [ ] 验证批准／拒绝／取消／超时、保存规则重验和最终派发前的状态交错；暂停与撤销语义分别由 58、59 接入同一边界。

## Scope and verification

仅实现当期工具与资源的审批路径，不增加新的账号、服务或任意扩权入口。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 8](08-security-boundaries.md)、[票 20](20-workbench-prototype.md)、[票 25](25-isolation-route.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：认领实施，本票分支 `codex/p1-57-scoped-approvals`。前置 56 的代码已整合（集成 `79747451`，迁移第 18 条），仍缺原生观察而保持 open——本票据已整合的 56 接口实施，**在 56 关闭前本票不得关闭**。未推送、未写 GitHub。
