# 65：启动开发服务器并打开浏览器

ID: 65
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-04 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-65-development-server，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 64
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-04（认领实施）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 区分启动、就绪、退出和未知；端口冲突不接管无关进程，浏览器打开实际服务地址。

**Blocked by:** [64：使用交互终端运行命令](64-interactive-terminal.md)。

## Acceptance criteria

- [ ] 启动项目开发服务器时记录命令、实例、实际监听地址／端口及输出，界面区分启动中、就绪、已退出、失败与未确认。
- [ ] 就绪依据与受管实例、实际服务对应，不能仅凭端口监听判定；由宿主在外部浏览器打开实际地址。
- [ ] 本机服务访问与监听例外绑定方向、端口、期限和 Run；端口被占用时不终止或接管无关进程，更换端口需相应授权生效。
- [ ] 关闭服务视图不停止进程；显式停止只针对已登记实例，进程退出或控制丢失后状态与实际结果一致。
- [ ] 验证正常启动、端口冲突、启动失败、就绪后退出和未知状态；外部浏览器打开路径可演示，完整样本可操作性由 76 判定。

## Scope and verification

跨 Run 保留服务需 66 的独立 Background Job 接管，本票不遗留隐藏后台进程。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 10](10-execution-lifecycle.md)、[票 22](22-project-workbench.md)、[票 8](08-security-boundaries.md)、[票 25](25-isolation-route.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-04：票 64 交接（协调者登记）：长期进程复用终端实例模型（`terminal_session`／`terminal_instance`、实例绑定的输入／尺寸／停止、旧实例拒绝）与监督器 `Spawn`／`Stop`／`stop_session`（组长进程组后收束整个会话，仍有成员则未确认并保持占用）；授权变化后已运行实例显示「待重启生效」（票 57）。用户终端不取 Agent 写入归属（票 09 第 46／172 行），由 Agent 启动的开发服务器是否持有写入归属须按票 10 第 78 行判断（`dev server` 名称不是只读证明）。
- 2026-11-04：前置 64 已关闭，认领实施；本票分支 `codex/p1-65-development-server`。未推送、未写 GitHub。
