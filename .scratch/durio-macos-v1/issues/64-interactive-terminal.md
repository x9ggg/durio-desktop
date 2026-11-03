# 64：使用交互终端运行命令

ID: 64
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-04 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-64-interactive-terminal，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 59
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-04（认领实施）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 提供流式输出、必要 stdin／尺寸控制；输入与停止绑定实例，关闭视图不结束进程。

**Blocked by:** [59：撤销授权与停止进程树](59-revoke-and-stop-tree.md)。

## Acceptance criteria

- [ ] 用户从工作台运行安装／测试／构建所需命令，显示流式输出与真实状态；Terminal Session、对话 Session、Run 和进程实例身份分开。
- [ ] 必要的 stdin、终端尺寸和停止操作绑定当前具体实例；重启创建新实例，旧窗口或旧消息的输入被拒绝。
- [ ] 非 PTY 保留可观察 stdout／stderr、退出码和信号；PTY 保留实际字节流，不伪造可分离的双流。
- [ ] 终端执行遵守同一授权、Seatbelt、写入保护和收束边界；关闭视图不结束进程，重新打开能找到同一活动和输出。
- [ ] 验证交互输入、尺寸、正常／非零／信号退出、旧实例输入与关闭视图；真实 WebView 中确认 xterm.js 能使用。

## Scope and verification

只覆盖 P1 所需终端能力，不建设完整多终端／队列管理。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 10](10-execution-lifecycle.md)、[票 22](22-project-workbench.md)、[票 8](08-security-boundaries.md)、[票 25](25-isolation-route.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-04：票 57 交接（协调者登记）：授权扩大只影响新命令；已在运行的长生命周期进程（交互终端、后台作业）在授权变化后须显示「待重启生效」，当期由本票在出现长进程时落实并观察。
- 2026-11-04：票 59 交接（协调者登记）：交互进程的停止复用监督器 `Stop{exec_id, grace_ms}` 与 `durio_platform::stop_group(.., Leader::{Owned|Recorded}, StopPlan)`（先协作、宽限后强制、核对进程组成员）；停止请求与实际退出分别保存，收束未确认时保持占用。票 58：暂停判定在 `run_manager/pause.rs` 的 `pause_holds`，派发顺序 halted → pause_holds → 接缝 → 入队。
- 2026-11-04：前置已关闭，认领实施；本票分支 `codex/p1-64-interactive-terminal`。未推送、未写 GitHub。
