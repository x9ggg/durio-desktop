# 59：撤销授权与停止进程树

ID: 59
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-04 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-59-revoke-and-stop-tree，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 57
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-04（认领，开始实施）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 撤销立即阻止新派发，停止核对后代与实例身份；未决结果继续占用资源，不误报已停止。

**Blocked by:** [57：处理越界审批与保存规则](57-scoped-approvals.md)。

## Acceptance criteria

- [ ] 停止或收窄／撤销授权在与最终工具派发、模型发送一致的边界生效；迟到批准与旧规则不能在失效后释放新动作。
- [ ] 按有效宽限先协作、再升级强制终止，覆盖准备、握手与在途执行；停止请求事实和实际退出／信号分别保存。
- [ ] 核对声明范围内后代、后台 writer 和孤儿的真实状态；组长退出、发送信号或 socket 断开不单独证明所有所需进程已退出。
- [ ] PID 复用、身份不明或收束结果不确定时不误杀无关进程，显示停止未决并保持 Workspace／资源占用，直到事实可核对。
- [ ] 从真实停止与撤销入口验证停止先于派发、派发先于停止、握手失败、迟到结果和缺口写入失败；已发生副作用保留真实结果。

## Scope and verification

只收束已登记的执行责任范围；不将未知进程状态写成成功，不新增隔离路线或预算门槛。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 10](10-execution-lifecycle.md)、[票 8](08-security-boundaries.md)、[票 20](20-workbench-prototype.md)、[票 25](25-isolation-route.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：回归修复交接（协调者登记）：macOS 上单次 `killpg(SIGKILL)` 可能漏掉同一时刻正在 fork 的子进程（内核探针与现场见 `deliveries/p1-fix-supervisor-stop-flake/`）；执行监督器已改为重复 killpg 直至 ESRCH／仅剩僵尸，并在 kill_all 后等全部命令任务结束。`gateway.rs` 的 `terminate` 与 `toolchain.rs` 登录 shell 超时路径仍只发一次 kill（Gateway 漏掉时报 `Lingering`，不误报已收束），由本票的停止进程树统一处理。
- 2026-11-04：票 57 交接（协调者登记）：撤销加在 `effective` 的过滤和派发锁内的 halted；规则删除要让 `workspace_rule_set.version` 加一。
- 2026-11-04：前置 57 已关闭，认领实施；本票分支 `codex/p1-59-revoke-and-stop-tree`。未推送、未写 GitHub。
