# 61：Pi 完成真实编码工具循环

ID: 61
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-04 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-61-pi-coding-tools，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 58, 59, 60
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-04（认领实施）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 接通受管 read／write／edit／ls／grep／find 与 bash，所有工具经过授权、保护和结果记录。

**Blocked by:** [58：暂停与明确继续](58-pause-and-resume.md)、[59：撤销授权与停止进程树](59-revoke-and-stop-tree.md)、[60：同一任务多轮对话与上下文快照](60-turn-context-snapshots.md)。

## Acceptance criteria

- [ ] 真实 Pi SDK 从任务输入发起编码循环：bash 继续委派，文件读写／编辑／列目录经 Operations 进入监督器边界，grep／find 使用已定替换工具。
- [ ] 当期启用工具共享 Workspace 范围、有效授权、写入保护、来源与完整结果记录；Gateway 不执行项目程序、不自动下载工具。
- [ ] 可在受保护的非 Git Workspace 创建并修改一个小项目，处理读取／编辑冲突、工具缺失、安装或命令非零退出，并让 Pi 收到正确关联的实际结果。
- [ ] 暂停、停止、撤销、过时审批及必要记录失败作用于每条工具路径；迟到结果不重新执行，未知副作用不重试掩盖。
- [ ] 每次模型发送经过现有中继并保留对应 Trace；默认扩展继续禁用，不引入其他 Provider。
- [ ] 自动检查通过真实 Pi、宿主工具入口与假上游验证生成／修改／命令闭环及相关失败；真实 P1 固定样本由 76 汇总确认。

## Scope and verification

本票启用 P1 实际 Coding 工具路径，复用既有中继和核心事实库；不增加第二条执行通道。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 7](07-agent-gateway.md)、[票 8](08-security-boundaries.md)、[票 9](09-file-git-recovery.md)、[票 10](10-execution-lifecycle.md)、[票 11](11-trace-and-usage.md)、[票 25](25-isolation-route.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：票 51 交接（协调者登记）：受管写入前须调用 `Buffers::before_overwrite(workspace, run, targets)`（`None` 无未保存缓冲；`Save`／`Discard` 用户已决定；`WriteFirst` 缓冲保留、写后由监听标出；错误时不写），并在原生 WebView 中观察该门控对话框——这是票 51 第 3 项在真实写入者上的落地证据。
- 2026-11-03：票 52 交接（协调者登记）：受管 write／edit 提供逐文件写入事实后，文件树须显示 busy 点，用户对该文件的新建／改名／删除先提示「durio 正在修改此文件」（可等待或仍执行，执行后 Agent 下一步重新核对），见票 22 用户文件操作决议；用户文件操作记录在 `file_operation` 表。
- 2026-11-04：票 58 交接（协调者登记）：新工具只要走 `gate.tools`，再经 `prepare_tool` → `run_tool` → `answer_tool`，即自动受暂停约束；新增的等待点用 `Parked` 标记（见 `run_manager/pause.rs`）。
- 2026-11-04：票 60 交接（协调者登记）：Turn 上下文由宿主 `turn_context.rs` 准备，`HostFrame::StartRun.context`（`RunContext`、`InstructionText`、`PriorTurn`）交给 Pi；历史只含此前各 Turn 交出的用户消息与 Run 回复，此前工具调用不进入后续 Run 上下文；快照读回缺失为 `null`、损坏报错。接口摘要见 `deliveries/60-turn-context-snapshots/README.md`。 项目说明文本不扩权（AGENTS.md 扩权说法不改变 ToolCall 授权）。
- 2026-11-04：前置 58、59、60 已关闭，认领实施；本票分支 `codex/p1-61-pi-coding-tools`。未推送、未写 GitHub。
