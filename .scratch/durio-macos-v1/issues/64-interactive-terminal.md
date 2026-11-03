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
Updated: 2026-11-04（实施交付，待协调者整合核对）
Implementation commits: c3f13c3e, ffa043b2, 1ae25c57；记录见本票 Delivery record 与[交付 README](../deliveries/64-interactive-terminal/README.md)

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

## Delivery record（2026-11-04，本地提交、未推送；待协调者整合核对）

实施者：Claude Code implementer 子 agent，worktree `/Users/nineofour/.codex/worktrees/durio-p1-t64/Durio-desktop`，分支 `codex/p1-64-interactive-terminal`，基线 `c93ac4d3`。设计、证据、原生观察与限制见[交付 README](../deliveries/64-interactive-terminal/README.md)。未调用模型，未读写 Keychain，未改 TCC、证书或签名；未推送、未写 GitHub；父票 47 未改。

**提交：** `c3f13c3e`（监督器交互进程与伪终端、平台接缝、宿主 Terminals、迁移、协议、xterm 面板）、`ffa043b2`（CRAP 拆分与覆盖补齐、收束未确认占用用例）、`1ae25c57`（补杀 mutator 存活）。三次 pre-commit `pnpm check` 均 PASS（`checks/pre-commit-1/2/3.txt`）。

**迁移：** 新增 1 条（集成分支第 23 条，首行 `-- 票 64：`）：`terminal_session`、`terminal_instance`；`store/batches`、`store/pauses`、`store/turns` 三个升级用例撤掉这两张表。

**协议：** 监督器协议 `SupervisorCommand::{Spawn, Input, Resize}`、`SupervisorFrame::{Output, Exited}`、`OutputStream`、`TermSize`；`ExecExit` 增加 TS 导出；新模块 `durio_protocol::terminal`（`TerminalChanged`、`TerminalMode`、`StartTerminal`、`TerminalView`、`TerminalInstanceView`、`TerminalState`、`TerminalChunk`、`TerminalOutput`、`TerminalAnswer`，事件 `terminal-changed`／`terminal-output`）。`PROTOCOL_VERSION` 未改。新依赖：`@xterm/xterm` 6.0.0（精确版本，锁文件 integrity 与票 30 原型一致，来自本机 pnpm store）。

### 验收逐项

| 验收条目                                                                                        | 结论                                                   | 证据                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| ----------------------------------------------------------------------------------------------- | ------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 1 从工作台运行命令，流式输出与真实状态；Terminal Session、对话 Session、Run 与进程实例身份分开  | 已证明（自动＋原生）                                   | `terminal::tests::a_pty_terminal_streams_its_output…`（输出先于结束到达、会话与实例身份不同、事件推送）、`store::terminals::tests::a_session_reads_back…`；监督器 `a_terminal_process_gets_a_terminal…`；原生 64-01／64-02／64-06／64-07                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| 2 stdin、尺寸、停止绑定当前实例；重启建新实例，旧输入被拒                                       | 已证明（自动；重启与停止另有原生）                     | `after_a_restart_input_resize_and_stop_for_the_old_instance_are_refused_and_never_reach_the_new_one`（旧实例三种操作 Refused，新实例只收到新输入）、`a_stop_is_recorded_apart_from_the_real_end…`；前端 `input and stop go only to a running instance…`；原生 64-05（新实例身份与组长）、64-06                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| 3 非 PTY 保留 stdout／stderr、退出码和信号；PTY 保留字节流不伪造双流                            | 已证明（自动＋原生）                                   | 监督器 `without_a_terminal_stdout_and_stderr_stay_apart…`、`an_interactive_process_keeps_its_real_nonzero_exit_or_signal`（两种方式的退出码与信号）；宿主 `a_pipes_terminal_keeps_stdout_and_stderr_apart…`、PTY 用例断言只有 `terminal` 一路；原生 64-07（红色 stderr、退出码 5）、64-01／64-06                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| 4 同一授权、Seatbelt、写入保护和收束边界；关闭视图不结束进程，重开找到同一活动和输出            | 已证明（自动＋原生）；写入归属为设计判断，待协调者确认 | 授权：`a_terminal_runs_under_the_same_grant_and_boundary_as_a_run_command`（记下的授权与 `authorize` 相同、禁区读被拒）、`before_the_isolation_check_has_passed_no_terminal_starts…`；边界：监督器 `an_interactive_process_runs_inside_the_same_boundary_and_cannot_open_another_terminal`、`…boundary_cannot_be_entered_never_starts`，手工变异 m1（去掉从设备 ioctl 放行后伪终端用例失败）；收束：`a_stop_ends_an_interactive_process_and_its_whole_group`、`when_its_supervisor_disappears_the_instance_is_lost_and_its_group_is_collected_by_the_host`、`an_unconfirmed_collection_keeps_the_session_occupied…`；授权变化（票 57 交接）：`a_saved_rule_widens_only_new_terminals_marks_running_ones_restart_pending_and_its_removal_stops_them`、原生 64-08／64-09；关闭视图：`leaving_the_view_does_not_end_the_process…`、前端 `closing the view only hides it…`、`a terminal view replays the kept output…`，原生 64-03／64-04（进程列表 `native/64-03-…`） |
| 5 验证交互输入、尺寸、正常／非零／信号退出、旧实例输入与关闭视图；真实 WebView 中 xterm.js 可用 | 已证明（旧实例输入只有自动证据）                       | 以上用例；原生 Tauri WebView 中 xterm.js 6.0.0 键入、回显、尺寸、ANSI 颜色与重开读回（64-01～64-09，`screenshots/SHA256SUMS.txt`）                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |

### 检查与指标

- RED→GREEN：`checks/red-supervisor`→`green-supervisor`、`red-host-terminal`→`green-host-terminal`、`red-ui-ts`→`green-ui-ts`、`red-ui-ts-2-humble`（之后由 pre-commit 覆盖）。
- crapper：TS（组件纳入）本票函数全部 < 10（`crapper-ts-3.txt`）；Rust 除 `enter_session`（fork 后 exec 前在子进程运行，插桩记录不到，CC 5／CRAP 30）外全部 < 10（`crapper-rust-3-ffa043b2.txt`），该项交协调者判断。
- dryer：无本票可合并的重复（`dryer-1.txt`，store 单条 UPDATE 的结构相同属既有写法）。
- mutator（`git archive` 副本 `scratchpad/t64m`）：首轮 `terminalView.ts` 45/47、`terminal.rs` 10/14、`store/terminals.rs` 5/5、监督器 `interactive.rs` 11/11；补测后存活点重跑 `terminalView.ts` 47/47、`terminal.rs` 14/14（其中 `STOP_GRACE + KILL_WAIT + RESTART_MARGIN` 的 `+→-` 因 Duration 下溢 panic 而“杀死”，不是行为断言）。宿主 `supervisor.rs`、平台 `macos.rs`、`seatbelt.rs` 改动行未跑 mutator（只做了 m1 手工变异）。

### 未覆盖、偏差与继续条件

- 设计判断（交协调者）：用户终端不取 Agent 的 Workspace 写入归属、不建 Change Batch（依据票 09 Agent 写入串行、用户与外部编辑器可并发）；若要求终端也串行，需要决定长时 PTY 占用期间 Agent Run 如何排队。
- 未在原生界面观察：旧实例输入被拒、收束未确认时重启被拒、宿主重启后实例记为丢失（均有自动用例）。
- TDD 偏差：存储层实现先于其用例；收束占用用例为实现后补测（无 RED）。首次失败与已修缺陷（授权在临时目录建立前形成导致待重启误报）、伪终端内 `tty` 打印 `not a tty`、`bash -i` 作业控制组不在收束范围、退出时丢失原因文本沿用 `Run 已结束` 的问题见 README。
- 已知偶发用例本次未出现；无待授权项。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-04：票 57 交接（协调者登记）：授权扩大只影响新命令；已在运行的长生命周期进程（交互终端、后台作业）在授权变化后须显示「待重启生效」，当期由本票在出现长进程时落实并观察。
- 2026-11-04：票 59 交接（协调者登记）：交互进程的停止复用监督器 `Stop{exec_id, grace_ms}` 与 `durio_platform::stop_group(.., Leader::{Owned|Recorded}, StopPlan)`（先协作、宽限后强制、核对进程组成员）；停止请求与实际退出分别保存，收束未确认时保持占用。票 58：暂停判定在 `run_manager/pause.rs` 的 `pause_holds`，派发顺序 halted → pause_holds → 接缝 → 入队。
- 2026-11-04：前置已关闭，认领实施；本票分支 `codex/p1-64-interactive-terminal`。未推送、未写 GitHub。
- 2026-11-04：implementer 交付：提交 `c3f13c3e`、`ffa043b2`、`1ae25c57`（本地，未推送）；新增迁移 1 条；协议与监督器协议新增类型见 Delivery record；State 保持 open，待协调者整合核对。
