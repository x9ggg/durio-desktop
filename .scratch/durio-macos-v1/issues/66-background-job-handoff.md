# 66：将服务接管为 Background Job

ID: 66
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-05 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-66-background-job-handoff，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 65
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-05（认领实施）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 跨 Run 保留服务前完成独立授权与监督交接；提供持久状态和明确停止入口。

**Blocked by:** [65：启动开发服务器并打开浏览器](65-development-server.md)。

## Acceptance criteria

- [ ] 用户选择跨 Run 保留开发服务器时，在原临时授权到期前完成 Background Job 的独立授权、持久记录与监督交接。
- [ ] 任务 Run 结束后服务仍有独立可见身份、有效权限、资源占用和输出入口，不把 Run completed 当作服务已经停止。
- [ ] 未完成接管或接管记录失败时按原 Run 收束，不遗留仅靠旧临时授权存活的隐藏进程。
- [ ] 作业停止或授权撤销按已登记实例及进程树核对，身份不明或收束不确定保留未决；不误杀同端口的其他进程。
- [ ] 验证正常接管、授权到期／撤销、交接中失败、重复接管与停止；作业可在关闭视图后重新找到，重启核对由 72 接入。

## Scope and verification

仅交付 P1 服务的后台接管路径，不提前建设通用队列或多 Agent 调度。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 10](10-execution-lifecycle.md)、[票 8](08-security-boundaries.md)、[票 20](20-workbench-prototype.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-04：票 57 交接（协调者登记）：授权扩大只影响新命令；已在运行的长生命周期进程（交互终端、后台作业）在授权变化后须显示「待重启生效」，当期由本票在出现长进程时落实并观察。
- 2026-11-05：票 65 交接（协调者登记）：65 不提供保留／接管入口，Run 结束一律按原 Run 收束；实例 `owner` 为 `Run`（`terminal_instance.run_id`，迁移第 29 条），接管时改为 `Job` 并建立 Job 自己的授权；`dev_server` 结果中的实例身份即接管对象；工作台对 Run 的实例拒绝重启；监听例外按端口走票 57 审批，可存为 Workspace 规则。核心库写不下停止请求时 Run 结束不停止服务（票 64「先记下再生效」）。
- 2026-11-05：前置 65 已关闭，认领实施；本票分支 `codex/p1-66-background-job-handoff`。未推送、未写 GitHub。
