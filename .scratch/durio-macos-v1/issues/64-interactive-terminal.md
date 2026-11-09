# 64：使用交互终端运行命令

ID: 64
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-09 76 最终重跑原生步骤 1–8 全部通过后再次本地关闭）
Assignee: none
Blocked by: 59
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（追加 2026-11-09 最终候选关闭记录，以及 76 Tier A 运行发现智能破折号改写终端命令后的重开、两轮修复整合结果、76 最终重跑原生核验后的再次关闭；保留原关闭、重开、修复与复审历史；未同步远端；追加 2026-11-09 mono-dash 修复合入记录；追加 2026-11-10 mono-dash 原生复核 PASS）
Updated: 2026-11-10（mono-dash 在候选 60014fae 签名 A 上五个表面原生通过，保持 closed）
Implementation commits: c3f13c3e, ffa043b2, 1ae25c57；复审修复 6dfb1342, 8e93594d, 3753b9ce, 7096b130；CRAP 重开修复 f63024cd；自身会话枚举与安全补测 dea92606；受控自身 session 与 errno 分类 d5c0920e；记录见本票 Delivery record 与[交付 README](../deliveries/64-interactive-terminal/README.md)；2026-11-07 终端生命周期修复产品 `aca3edff`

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

### 复审更正（2026-11-04，协调者核对 `5d48a900` 后退回五项；上文原句保留）

- 写入归属的设计判断已由协调者接受，依据票 09 第 46 行（同一 Workspace 的 Agent 写入串行，用户和外部编辑器仍可能并发）与第 172 行（单写入规则约束 Run，冲突规则另定）。
- 更正「`bash -i` 作业控制组不在收束范围」：这是缺陷而非限制。RED `review-1/checks/red-supervisor`（停止后作业仍在运行却回报 `Collected { forced: true }`）→ 修复 `6dfb1342`：监督器在组长进程组之后按同一宽限收束整个会话（`stop_session`，会话号即组长 pid，组长未回收前不会复用），宿主再核对会话里是否仍有运行中的进程、有则记为未确认并保持占用；GREEN `review-1/checks/green-supervisor`、`green-host-quit-reason`（含 `a_collection_reported_while_its_session_still_runs_is_recorded_as_unconfirmed`），平台 `crates/platform/tests/session.rs`。限制：再次 `setsid` 脱离该会话的进程不在范围内。
- 更正「`tty` 显示 not a tty 未处理」：诊断（`review-1/tty-diagnosis.txt`）表明 `/dev/tty` 可读写、`isatty`／`stty` 正常，失败的是 ttyname 列出 `/dev` 目录被 Seatbelt 拒绝；交互进程的 profile 只多放行 `(allow file-read-data (literal "/dev"))`，不放行其他设备。RED→GREEN 同上（`a_terminal_process_knows_its_terminal_name_and_can_use_dev_tty`、`only_a_terminal_profile_grants_its_own_device_and_the_dev_directory_listing`）。
- 更正「`enter_session` CRAP 30 交协调者判断」：拆为 `enter_session`（CC 1）＋`take_terminal`／`pass_fd`（CC 2，CRAP 6），仍只调用异步信号安全的系统调用；`review-1/crapper-rust.txt` 本票函数全部 < 10。
- 更正「退出时丢失原因沿用 Run 已结束」：`Supervisor::close_for` 带原因，应用退出时为「应用退出，终端实例的执行监督器已关闭」；RED `review-1/checks/red-host-quit-reason` → GREEN。
- mutator 补跑（宿主 `supervisor.rs`、`macos.rs`、`seatbelt.rs`、`group.rs` 改动行等）与 m1 直接断言：见 `review-1/` 与下方更正补记。
- 复审补记（mutator 与 m1）：m1 有直接断言 `a_terminal_process_can_read_and_set_its_terminal_attributes`，变异以断言失败（`stty: TIOCGETD: Operation not permitted`），`review-1/manual-mutants/m1-compare-report-4.json` KILLED。mutator：`seatbelt.rs`、宿主 `supervisor.rs`、`interactive.rs` 改动行上没有变异点；`group.rs` 1/1、`durio_supervisor` lib 1/1；`macos.rs` 补断言后 11 个存活均为等价（逐项说明见 README）；`terminal.rs` 改动行 mutator 两次超时崩溃，改为手工变异 m2–m4（会话核对、`settled` 的 `&&`、核对循环取反），都以断言 KILLED（`review-1/manual-mutants/*-compare.json`）。
- 复审中另发现并修复两处：关闭原因与句柄丢弃同时到达时取到 `Run 已结束`（`8e93594d`）；刚启动即停止时实例被误记为「无法进入执行边界」且无收束结果，会话从此拒绝重启（`review-1/restart-race-diagnosis.txt` 4/4 复现；`3753b9ce`，修复用例事后补写，无 RED）。会话用例加强为「组长已退出、作业在别的进程组」（`7096b130`）。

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

### CRAP 重开修复（2026-11-05，本地提交、未推送；待协调者复核）

实施者：Claude Code implementer 子 agent，worktree `/Users/nineofour/.codex/worktrees/durio-p1-fix-64-crap/Durio-desktop`，分支 `codex/p1-fix-64-crap`，基线 `b91ed320`。提交 `f63024cd`（只改测试）。证据目录 `deliveries/64-interactive-terminal/checks/crap-into-event/`（下文简称 `crap/`）；计划 `plans/into-event-{green,mutant}.json`，手工变异脚本 `scripts/into-event-mutant.sh`。

- **复测（确认 14.3）：** HEAD `b91ed320` 上全部 durio-desktop 用例的 llvm-cov 覆盖率加 crapper：`into_event` CC 8、53.8%、CRAP 14.3（`crap/2-baseline-b91ed320.txt`）。第 1 次运行中，`gateway::tests::after_the_handshake_the_socket_only_opens_tool_output_reads_of_this_instance` 在负载 18.9 下握手超时（`HandshakeTimeout { seconds: 5 }`），crapper 因此把覆盖率记为 0%。该输出原样保留在 `crap/1-baseline-…-failed-gateway-handshake-under-load.txt`，第 2 次 648 passed。
- **原因：行为未被测到，不是结构问题。** 逐行命中（`crap/2-baseline-into_event-line-hits.txt`）显示，没被执行的是 `FileWatch`（票 51）、`TerminalChanged`、`TerminalOutput`（票 64）三个分支，即 26 行里的 12 行。`terminal.rs` 的用例在 `UiEvent` 转成 Tauri 事件之前就截取了它，没有经过 `into_event`。补测前施加四个手工变异，旧用例全部 SURVIVED（`crap/compare-4-before-pinning-*-report.json`）：三个分支各自改成错误的事件名（例如终端输出发到 `terminal-changed`，界面会收不到输出），以及把 `TerminalOutput` 的载荷缩成只剩 `data` 字符串。
- **修复：钉住行为，不拆分。** 在既有用例 `run_manager::tests::ui_events_map_to_their_tauri_event_names_and_payloads` 中，按面板实际监听的事件名和读取的字段补了三条断言：`file-watch`（带 `kind`）、`terminal-changed`（`sessionId`）、`terminal-output`（整段 `instanceId`／`index`／`stream`／`data`）。产品代码未改，match 保持 7 个分支：分支全被覆盖后 CC 8 低于 10，拆分只会增加间接层。GREEN 见 `crap/6-green-pinned`。`crap/5-invalid-edit-not-applied-same-as-3` 是一次无效运行：编辑没有生效，跑的仍是旧用例，保留但不作证据。
- **复测（修复后）：** 全量用例 648 passed，`into_event` 覆盖率 100%、CRAP 8.0，各行均有命中（`crap/10-after-pinning.txt`、`crap/10-after-pinning-into_event-line-hits.txt`）。
- **变异：**
  - mutator 用修正口径运行：`CARGO_TARGET_DIR=/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target`（共享）、`--timeout-factor 60`、`--max-workers 1`、`--no-coverage --mutate-all`，行 176–202。`into_event` 的变异点为 0（`crap/8-mutator-into_event.txt`），工具不会对 match 分支或常量路径做变异，因此改用手工变异。
  - 同样四个手工变异在补测后全部 KILLED（`crap/compare-7-pinned-*-report.json`，`check:evidence compare` 退出 0），失败都来自该用例的对应断言：
    - m1（`FileWatch` → `buffer-gate`）："the files panel hears a watched change on file-watch"
    - m2（`TerminalChanged` → `terminal-output`）："the terminal panel hears its session change on terminal-changed"
    - m3（`TerminalOutput` → `terminal-changed`）与 m4（载荷只剩 `"boom\n"`）："the terminal panel receives the whole output chunk on terminal-output"
  - 变异记录在 `crap/manual-mutants/`。补测前后施加的是同一组变异，第二轮的记录覆盖了同名文件，内容相同。
- **dryer：** 改动文件中只有一处 1.00 重复，位于 `run_manager/tests.rs:2489–2499`，是既有代码，不在本次改动内（`crap/9-dryer.txt`）。
- **票 64 改过的其他函数：** 在 `run_manager.rs` 中，票 64 的提交 `c3f13c3e` 除 `into_event` 外，只改了 `UiEvent` 枚举的变体，以及 `RunDeps`／`RunManager` 的 `supervisors` 字段类型，不涉及其他函数。修复后全文件最高的是 `revoke_approval`／`refusal`／`run_tool`，都是 9.0，没有 ≥ 10 的函数。
- **检查：** 提交 `f63024cd` 时 pre-commit `pnpm check` PASS（`crap/11-pre-commit-1.txt`，输入为暂存树）。
- **偏差：** 这是钉住既有行为，没有 RED；以补测前存活、补测后被杀死的手工变异代替。未调用模型，未读写 Keychain，未推送，未写 GitHub。

## Closeout record（2026-11-04，本地关闭）

- 整合：协调者核对后退回五项（`bash -i` 作业控制进程组不在收束范围——确定缺陷；PTY 内 `tty` 失败诊断；`enter_session` CRAP 30；监督器／平台改动行未跑 mutator 与超时式手工变异；终端丢失原因文本），均在 `review-1/` 修复并给出 RED／GREEN 或原始输出（会话收束 `stop_session`＋宿主会话核对；Seatbelt 只放行交互进程读取 `/dev` 目录以使 ttyname 可用；拆分后各函数 CRAP ≤ 6；m1 改为断言失败）；复审另修两处竞态。经合并 `af3ef993` 并入集成分支，快进至 `4b6af8a0`，迁移最终第 24 条，`PROTOCOL_VERSION` 保持 6（只改监督器协议与 terminal 模块）。合并时为 clippy `large_enum_variant` 改为 `Launched::Ready(Box<Host>)`；交互收束经同一 `collect`，带负载修复的组长回收等待。合并提交 pre-commit `pnpm check` 第 2 次 PASS（第 1 次 clippy 失败与两次负载下全量失败输出均保留于 `checks/merge-1/`）。
- 协调者核对：验收 ①③④⑤ 有监督器真实进程（sandbox-exec）、宿主与界面测试及原生观察（`screenshots/64-01`..`64-09`，xterm.js 6.0.0 在真实 WebView 可用，票 57「待重启生效」原生可见）；② 旧实例输入被拒、收束未确认时重启被拒、宿主重启后实例记为丢失只有自动证据。原生观察构建早于 `review-1` 修复；修复集中在监督器／平台进程边界（由真实 Seatbelt 进程用例证明）与一处原因文本，协调者判定不需重做原生观察。设计判断「用户终端不取 Agent 的 Workspace 写入归属、不建 Change Batch」协调者接受，依据票 09 第 46／172 行。
- 交接：[票 65](65-development-server.md) 复用终端实例、监督器 `Spawn`／`Stop`／`stop_session` 与会话收束；[票 72](72-crash-reconciliation.md) 宿主重启后终端实例记为丢失的核对。
- 保留：存储层先于用例、收束占用用例与「刚启动即停止」竞态修复 `3753b9ce` 用例事后补写（无 RED）等 TDD 偏差；首次宿主测试死锁未留证据目录；mutator 在 `terminal.rs` 两次崩溃改用手工变异 m2–m4、`macos.rs` 11 个等价存活（理由在 README）、`seatbelt.rs`／宿主 `supervisor.rs` 改动行无变异点。限制：再次 `setsid` 脱离会话的进程不在收束范围；系统键入会把引号换成弯引号（原生驱动现象，非产品）。原生观察为 ad-hoc debug 构建，不代表 Tier A。流程：本票 mutator 工作副本遗留 fork 风暴夹具（PGID 84318，PPID 1，忽略 TERM），持续约 1 h 抬高负载，由协调者按 PGID 结束。
- 本次关闭不改父票 47，不代表 P1 阶段或 18 行验收通过；未推送、未写 GitHub。

## Closeout record（2026-11-05，重开后再次本地关闭；2026-11-04 的原 Closeout 保留）

- **重开原因**：`run_manager.rs` 中 `UiEvent::into_event` 的 CRAP 为 14.3（CC 8，覆盖率 53.8%）。本票提交改动了该函数。
- **修复**：
  - 原因是行为没测到。`FileWatch`（票 51）、`TerminalChanged`、`TerminalOutput` 三个分支从未执行，因为 `terminal.rs` 的用例在事件转换之前就截取了 `UiEvent`。
  - 修复分支 `p1-fix-64-crap` 只补测试：`f63024cd` 在既有用例 `ui_events_map_to_their_tauri_event_names_and_payloads` 中，补上面板实际监听的事件名与字段断言；`064eff52` 为记录。
  - 修复后 CRAP 降到 8.0（CC 8，覆盖率 100%）。`run_manager.rs` 中最高为 9.0，本票改过的函数没有 ≥ 10 的。
  - 经合并 `ec506b5a` 进入集成分支（`fb006f5a`），pre-commit `pnpm check` PASS（`checks/merge-2/`）。
- **协调者核对**：
  - mutator 在 `into_event` 上没有变异点，改用 4 个手工变异：补测前都存活，补测后都 KILLED（`check:evidence compare`）。
  - 证据目录：`checks/crap-into-event/`。
  - 这是钉住既有行为，没有 RED，以补测前后的变异结果代替。
  - 首次基线运行因 `gateway::tests` 握手在负载下超时而无效，原样保留。
- 本票其余 Rust 改动行的修正口径变异复核，仍在待排的全轮复核批次中。
- 本次关闭不改父票 47，不代表 P1 阶段或 18 行验收通过；未推送、未写 GitHub。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-04：票 57 交接（协调者登记）：授权扩大只影响新命令；已在运行的长生命周期进程（交互终端、后台作业）在授权变化后须显示「待重启生效」，当期由本票在出现长进程时落实并观察。
- 2026-11-04：票 59 交接（协调者登记）：交互进程的停止复用监督器 `Stop{exec_id, grace_ms}` 与 `durio_platform::stop_group(.., Leader::{Owned|Recorded}, StopPlan)`（先协作、宽限后强制、核对进程组成员）；停止请求与实际退出分别保存，收束未确认时保持占用。票 58：暂停判定在 `run_manager/pause.rs` 的 `pause_holds`，派发顺序 halted → pause_holds → 接缝 → 入队。
- 2026-11-04：前置已关闭，认领实施；本票分支 `codex/p1-64-interactive-terminal`。未推送、未写 GitHub。
- 2026-11-04：implementer 交付：提交 `c3f13c3e`、`ffa043b2`、`1ae25c57`（本地，未推送）；新增迁移 1 条；协议与监督器协议新增类型见 Delivery record；State 保持 open，待协调者整合核对。
- 2026-11-04：按协调者退回五项修复（会话收束、ttyname、`enter_session` 拆分、mutator／m1、退出原因），另修两处竞态；仍在本分支，未并入集成分支。
- 2026-11-04：merger 整合：合并提交 `af3ef993`（`codex/p1-remaining` 5e74db47 并入本分支）；本票迁移移到票 63 之后，为第 24 条（`-- 票 64：`，`MIGRATIONS.len()` = 24），三个升级夹具同时撤掉 63 与 64 的表；监督器 `collect` 保留负载修复的组长可回收等待，交互路径经同一 `collect`；合并引入的 clippy `large_enum_variant` 改为 `Launched::Ready(Box<Host>)`；`PROTOCOL_VERSION` 保持 6；检查输出见 `deliveries/64-interactive-terminal/checks/merge-1/`。
- 2026-11-04：协调者整合核对通过，本地 closed／completed，清除认领；见 Closeout record。
- 2026-11-05：协调者重开（原 Closeout record 保留不改）。票 66 补测 CRAP 时查出，`run_manager.rs` 的 `UiEvent::into_event` 带覆盖率测得 CRAP 14.3（圈复杂度 8，覆盖率 53.8%），见 `deliveries/66-background-job-handoff/checks/crapper-rust-hitl-cov.txt`。同一函数的历次测量：票 61 关闭时 6.4（6／77.8%，`61-pi-coding-tools/checks/crapper-rust-2.txt`）；票 62、63 时 5.6；票 67、68 的测量（`67-verification-plan/checks/crapper-rust-3.txt`、`68-verification-and-bounded-repair/checks/crapper-rust-2.txt`）都是 14.3，但两票不改该函数，未处理。`git blame` 显示该函数中有 9 行来自本票提交「feat(64): run workbench commands in an interactive terminal…」，另有 2 行来自票 65。按简报「改动过的既有函数 ≥ 10 也要处理」，以及票 54 因 CRAP 重开的先例，本票指标不成立。待派修复，修复后由协调者复核再关闭。未推送、未写 GitHub。
- 2026-11-05：implementer 交付 CRAP 重开修复：提交 `f63024cd` 只补测试，`into_event` 由 CRAP 14.3（53.8%）降到 8.0（100%），手工变异 m1–m4 在补测前存活、补测后被杀死；见 Delivery record「CRAP 重开修复」。State 保持 open，待协调者复核；未推送、未写 GitHub。
- 2026-11-05：CRAP 修复经合并 `ec506b5a` 进入集成分支（`fb006f5a`）；协调者核对通过，再次本地 closed／completed，清除认领；见第二份 Closeout record。

- 2026-11-06：未施加变异的 `1122a57c` 平台代码在独立新 session 中查询自身会话，实际返回 PermissionDenied。只读原始 `PROC_ALL_PIDS` 缓冲确认内核返回了 PID 0；`getsid(0)` 的特殊语义指向当前调用者，而 `running_process(0)` 被拒绝。已用父调用者查询自己创建的有限寿命子 session 作阳性对照，正确返回已知子 PID 并自然退出，无任何信号。证据在独立 sweep 的 `mutator-sweep-1/checks/readonly-probe-*` 与即将冻结的 phase12。当前只证明成员枚举错误，不声称发生过错误终止或控制进程。修复后再在通过的只读入口上复核相关位点，不能在失败基线上开始变异。 原交付与 Closeout 保留。补测通过且整合核对后再关闭。

- 2026-11-06：第 12 批原始证据已冻结于 `299672ad` 并归入集成 `9cad3565`。fresh implementer 在 `codex/p1-fix-64-session`、独立工作树 `/Users/nineofour/.codex/worktrees/durio-p1-fix-64-session/Durio-desktop` 认领枚举修复和剩余 49 位点。59 仍开放，当前工作限于可独立证明的平台与终端部分，整票关闭继续等待前置。枚举变异只运行只读探针，禁止把发现的成员交给信号或清理。已完成和剩余精确索引见 `deliveries/p1-coordinator/mutator-sweep-1/summary/resume-12/`。
- 2026-11-06：fresh Codex 实现者在 `codex/p1-fix-64-session`、基线 `9cad3565b1cd4028cb279db9a361f3eb57559e14` 修复自身 session 枚举：在 libproc 返回边界过滤非正 PID，保留合法 PID 1 与原权限错误。公开 API 回归先真实 EPERM RED 后 GREEN；旧四份 RED 及阳性对照原字节保留。余 49 旧位点为 37 个实际测试失败、9 个存活、3 个 E0609 编译 INVALID；新增过滤两个位点另计。13 个标准 compare 有效 KILLED；保留首次信号／INCOMPLETE 与夹具失败。存活含一个未安全证明的 ESRCH 返回值分支，不称全杀死或全域等价。详见[本轮交付](../deliveries/64-interactive-terminal/session-enumeration-2026-11-06/README.md)。CRAP `list_pids` 为 4.0，未新增迁移或协议；最终提交与正常门禁绑定见该目录 `checks/commit-binding.json`。64、59 保持 open，完整收口由协调者负责；未推送、未写 GitHub，未操作原生 GUI、真实模型、Keychain、签名、TCC 或默认宿主数据。
- 2026-11-06：本轮代码提交 `dea92606a714015561c2ea230957da99335e366a` 已经正常 pre-commit `pnpm check` PASS，暂存树与提交树 `a3436a3d01bc6ac211bfa77b89214bc7d665b3c6` 一致；Rust847 passed／0 failed／19 ignored。最终源码逐文件与提交核对一致，PPID1/cwd只读审计无本树残留。后续纯记录提交复用该门禁；本票保持open，待独立整合者核对，ESRCH安全覆盖缺口及限定存活范围见本轮交付。
- 2026-11-09：协调者重开（2026-11-09 最终候选 `78ce373d` 的 Closeout record 及此前全部接受记录与证据保留不改）。76 Tier A 固定样本运行（A′ CDHash `bec636f2…`，产品 `d347ecba`）在 S8 准备时经产品「终端」面板键入 `npm run dev -- --host …`，终端 WebView 输入框把 `--` 自动替换为破折号（macOS 智能破折号），命令被改写，vite 报 Unused args 退出 1；改为 `npm run dev` 后就绪。终端输入未原样送达，真实 Tier A 上的终端可用性（验收 2、5 相关）因此不再成立。证据：[76 运行 README](../deliveries/76-run-2026-11-09/README.md)「其它观察」、[运行日志](../deliveries/76-run-2026-11-09/real-run/log.md) 10:17–10:18Z 行、`shots/s8-01-terminal-cmd.png`、`s8-02-terminal-run.png`。修复在分支 `codex/p1-repair64-smart-dash` 进行，尚未整合；修复后须在最终候选上重新冻结、重签并完整重跑 76（协调者日志第 140–141 步）。认领已清除。未推送、未写 GitHub。
- 2026-11-09：修复整合（保持 open）。根因：WKWebView 文本检查在宿主 `<input>` 未关闭 `spellcheck` 时，按系统「智能引号和破折号」设置替换 `--` 与引号；xterm 与 Monaco 自带 `spellcheck="false"`，不受影响。第一轮 `4ccff6b4`：终端「终端命令」「开发服务器端口」「标准输入」三个文本输入关闭文本检查；RED `01-red`、GREEN `02-green`，mutator 3/3 KILLED（需 `--preserve-symlinks`，首跑 3 个 SURVIVED 为工具假象），手工删除属性 9/9 KILLED。第二轮 `7c6fdd20`（协调者裁定同根因只在一处决定）：`LITERAL` 移到 `apps/desktop/src/literalInput.ts`，终端三处、文件树／搜索、编辑器两处路径、Verification 改用的命令都展开它；`literalInput.test.ts` 扫描全部非复选框输入，取代 `terminalPanel.test.ts`；RED `03-red`、GREEN `04-green`，手工变异 17/17 KILLED，CRAP 最坏 6，hook desktop 423、gateway 48、脚本 142、Rust 1122/0/26 通过。分支 `codex/p1-repair64-smart-dash` `1664d014` 以 `--no-ff` 并入 INT（合并 `0ecbe7ad`），非 `.scratch/` 与 `7c6fdd20` 逐字节一致（[交付说明](../deliveries/repair64-smart-dash-2026-11-09/README.md)、[整合记录](../integrations/repair64-smart-dash-2026-11-09/README.md)）。同一缺陷涉及的 50、51、67 已重开。继续条件与 50、51、67 相同：最终候选重新冻结、重签后完整重跑 76 时完成原生核验（交付说明原生步骤 7、8）；本票终端部分同时按步骤 1–6 核验。未推送、未写 GitHub。

## Independent integration（2026-11-06，保持 open）

fresh Codex merger 将 integration `5f48b50fc7c59b00c722a27407930c65f76bc388` 合入本票候选 `ee36f8402c8d271dc683142a96a75648b869b833`，合并提交 `826d3bad30d75f03d082922bf83568bfeb32a1c1`。仅本票文本冲突，保留双方历史；产品源码无冲突。README／SYNC 保留 integration 原字节，迁移仍为 75=v33、72=v34，没有新增迁移或协议变更。59 最新 `refused` 的 None 阴性自检守卫、bounded stop、Gateway 非回收观察与实际 collect，72 persistent Pending／Review／Restore 守卫，63 after_write 边界均保留。

当前 21 项宿主联测、2 项监督器有限命令回归、2 项只读公开平台 API 回归通过。宿主联测首次误把 `finite_fx` 辅助函数列为 expectedTest，实际 21 项均通过但回执为 INCOMPLETE；原计划／回执／输出保留，修正清单后另存有效 PASS，没有产品源码变化。正常 merge commit 的完整 pre-commit `pnpm check` PASS（`RUST_TEST_THREADS=4`；desktop 769／0／18 ignored，Rust 全 Workspace 汇总 895／0／21 ignored）；ignored 不算通过。256 个产品输入检查前后相同，检查前暂存树和提交树均为 `c72c23767c88ead608bbd7f01008360456007a5c`。

本轮 593 份归档、31 份回执及 canonical 13 K／1 INVALID 原始哈希核对通过；49 旧位点仍按 37 个实际失败、9 个存活、3 个 E0609 编译 INVALID 记录，新增过滤两个失败另计。8 个存活仅保留限定解释，ESRCH false→true 仍是安全覆盖缺口；没有向已回收、可能复用或无归属 PID 发信号。State 保持 open，59 writer-readiness 后续与本票接受／关闭仍交协调者；72 A／B 未答，73 不启动。整合绑定、独立双轴核对、首次审计／INCOMPLETE 与全部限制见[本轮整合记录](../deliveries/64-interactive-terminal/checks/merge-session-2026-11-06/RESULT.md)。未推送、未写 GitHub 或主线；未操作 GUI、真实模型、Keychain、签名、TCC 或默认宿主数据。

## 受控自身 session 与安全 errno 分类补测（2026-11-06，待独立 merger）

fresh Codex `fix64_isolated_probe` 在独立工作树 `/Users/nineofour/.codex/worktrees/durio-p1-fix-64-isolated-session/Durio-desktop`、分支 `codex/p1-fix-64-isolated-session`、干净基线 `fcf0edca41ed2eb68110fc48cdb3251eed3a45ac` 修复测试前提并做行为保持重构。详见[本轮交付](../deliveries/64-interactive-terminal/isolated-session-2026-11-06/README.md)。

75 正常完整 hook 中，公开自身 session 测试实际因 EPERM 失败；原始日志逐字节复制并保留 SHA。本次没有保存到导致该次 EPERM 的具体 PID，不作身份推断。测试直接查询 Codex 的 ambient session，可能包含不可读成员；生产 API 传播权限错误是既定 fail-closed 契约。本树未改动版本这次恰好 PASS，保留记录但不当有效 RED。

公开自查现由父持有的 Child 在 `setsid` 后 exec 实际 test harness，子探针断言 `SID == PID` 并调用实际 `session_members`；父核对临时证明文件排除零命中。另保留已知有限子 session 阳性，两者自然 wait，枚举列表只用于断言。顶层 ignored helper 只由父显式执行，ignored 不计通过。隔离副本精确撤销非正 PID 过滤后，真实父入口因原 API 的 EPERM 失败，标准 compare 为 KILLED；恢复 SHA 并 touch 后通过。

`signal_process` 与 `signal_process_group` 共用一个私有纯 `signal_error(io::Error) -> io::Result<bool>`；API、参数保护和原成功分支不改。纯分类覆盖 ESRCH=false、EPERM／EINVAL／EIO 原 errno 与无 errno 错误；现有有限 Child 的真实 TERM／拒绝回归保持，另补同一有限独立组 Child TERM 的真实 SIGTERM 结果。没有向缺失、已回收、可能复用或无归属 PID 发信号。此项是 refactor，无原始 RED；旧 ESRCH 存活记录保持原字节，新 false→true 及 ==→!= 均由纯分类失败和标准 compare KILLED 证明，不冒充 OS 缺 PID 信号调用。

10 项定向覆盖通过、1 helper 顶层 ignored；覆盖率只插桩本 crate 与测试，不 cold 全依赖。改动产品函数 CRAP：新分类 2.0、单进程信号 5.0、组信号 6.6；测试夹具最高 2.7。dryer ≥0.8 无重复；mutator 仅选新分类两点，两个标准比较复核均 KILLED。首次 canonical symlink 入口未执行、无回执，保留为 INVALID 并在新目录重做。原 49 位点矩阵、原 S 与各次原始归档不改。

正常代码提交 `d5c0920e68a43c66c2a50fd456271460bcb7b9ba` 的完整 pre-commit `pnpm check` PASS，保持内部 4 线程并发、`CARGO_INCREMENTAL=0`、`CARGO_BUILD_JOBS=2`。Desktop Rust 769／0／18 ignored；Rust 全 Workspace 合计 898／0／22 ignored；ignored 不计通过。放行暂存树与提交树同为 `8882c015f6d5eb54e04846be78bdbc4d55ebbde3`，产品输入检查前后相同，覆盖源码与提交字节一致。原始输出、绑定和最终只读审计见本轮交付 `checks/normal-hook-binding.json`、`pre-commit-code.txt`、`post-hook-process-audit.json`；可读 cwd／本树 executable 范围无本树 PPID1 残留，没有手工清理信号。无 ENOSPC，正常本地提交无 Co-Authored-By。后续纯记录归档复用此门禁。

State 保持 open，待独立 merger 与协调者核对。无迁移、协议或公共接口变化；未推送、未写 GitHub、未合 main，未操作 GUI、真实模型、Keychain、签名、TCC 或默认宿主数据。

## Closeout record（2026-11-06，复核后本地关闭）

59 在本次协调收口中关闭。自身会话非正 PID 过滤、隔离 session 真实自查与两个信号入口共用 errno 分类已独立整合至 c03d483e292c6cfbc6dde3121c6860e1694cd6e4。复用正常完整 hook Rust898／0／22 ignored及当前150份归档、16回执、3个标准 KILLED 和256产品输入核对；既有真实 WebView 终端观察继续按原范围适用。原49旧点的37失败／9存活／3编译INVALID保留，ESRCH存活由共享纯分类有效比较补足，其余8个限定存活解释沿用，不宣称全域等价。没有向缺失PID发信号，原EPERM成员身份仍未知。见 [隔离自查整合](../deliveries/64-interactive-terminal/checks/merge-isolated-session-2026-11-06/RESULT.md)与[本轮范围](../deliveries/64-interactive-terminal/isolated-session-2026-11-06/README.md)。本票五项验收成立，进程组外 setsid 与 debug 原生证据的限制保留。

本次按既有授权设为 closed／completed 并清除认领。历史关闭、重开、首失败及无效运行保持原文。GitHub 待同步，阶段47／76仍由用户接受与关闭。

## 独立评审后续（2026-11-07，候选 7dfd0a07）

固定候选的 Spec 3–5、Standards 3 发现终端最终授权、撤销后输入、重启身份及 Stop／Keep 边界缺陷。本票据此重开，原验收、关闭记录及检查证据按历史保留。[双轴原始评审与修复索引](../deliveries/p1-coordinator/review-7dfd-20261107/README.md)

## 本地修复交付（2026-11-07）

候选 `aca3edff6cea09cf51a3705742b3c4535b68e74f` 覆盖 Spec 3–5、Standards 3。终端派发与删规则按同一边界排序，开始收束即拒绝新输入；新建／重启绑定原 Workspace，重启只替换指定旧实例。Agent Stop 在最终派发点核对仍属本 Run，和 Keep 互斥；真实退出及收束已确认才返回成功。无迁移及 IPC/Gateway wire 变化。

修复前 10 个业务 RED、1 个正控通过；修复后 11 项通过，组合候选 82 项插桩邻接回归通过。正常提交的 `pnpm check` PASS：前端 402、Gateway 48、脚本夹具 130、Rust 1008 通过／25 ignored。原始回执、所选变异、质量测量及边界见[交付记录](../deliveries/64-interactive-terminal/review-7dfd-20261107/RESULT.md)。证据限于本机 Seatbelt、合成 Workspace、固定 Node／Pi、假上游和有限进程组。

## 终端生命周期修复整合（2026-11-07，保持 open）

产品 `aca3edff` 随来源 `d0126703` 快进进入本地集成分支。实现已整合，待受影响独立复审。[整合记录与验证原件](../integrations/64-review-lifecycle-2026-11-07/README.md)

## Closeout record（2026-11-09，最终候选本地关闭）

最终候选是 INT `78ce373d`（tree `865f0958`），产品字节与 `d530c3b2`（tree `b4ba93e8`）一致；之后 INT 只快进了 `.scratch/` 原生证据 `f6f6c36b`。当前字节上的全量依据有两份：`d530c3b2` 提交时的来源普通 hook（[日志](../../checks/review-fix-b55db383/hook-1.log)，Rust 1122／0／26 ignored，前端 421、Gateway 48、夹具 136，绑定见[整合记录](../integrations/review-fix-b55db383-2026-11-09/README.md)），以及原生核验在 `78ce373d` 本身上用独立 target 重跑的普通 hook `pnpm check`（[绑定](../../checks/native-final-run-20261109/03-ordinary-hook/hook-binding.json)，exit 0，Rust 共 1122 项 ok，其中 Desktop 990 passed／22 ignored）。下文「当前 hook」指这两份。逐票判定依据[关票审计](../deliveries/p1-coordinator/TICKET-AUDIT.md)与[协调者日志](../deliveries/p1-coordinator/COORDINATOR-LOG.md)。

| 验收项                                                 | 适用证据                                                                                                                                                                                                                                                           |
| ------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 1 流式输出与真实状态；四种身份分开                     | Delivery record「验收逐项」用例＋原生 64-01～64-09；当前 hook                                                                                                                                                                                                      |
| 2 stdin、尺寸、停止绑定当前实例；重启建新实例          | `after_a_restart_input_resize_and_stop_for_the_old_instance_are_refused_and_never_reach_the_new_one` 等；`aca3edff` 让重启绑定原 Workspace 并只替换指定旧实例；当前 hook                                                                                           |
| 3 非 PTY 双流与退出事实；PTY 保留字节流                | 监督器与宿主用例＋原生；当前 hook                                                                                                                                                                                                                                  |
| 4 同一授权、Seatbelt、写入保护与收束；关视图不结束进程 | 授权与边界用例；`aca3edff` 删规则与派发同锁、开始收束即拒绝新 stdin；当前 hook                                                                                                                                                                                     |
| 5 真实 WebView 中 xterm.js 可用                        | 原生 [64-01～64-09](../deliveries/64-interactive-terminal/screenshots/)（11-04 debug 构建）。`TerminalPanel.tsx`、`terminalView.ts` 自 `7dfd0a07` 起无改动（`git log 7dfd0a07..78ce373d` 对这两个文件为空），宿主侧改动不影响 xterm 渲染，沿用原范围，身份旧但适用 |

- 复审映射：票头「待受影响独立复审」实际由 [review-fixed-20261107](../deliveries/p1-coordinator/review-fixed-20261107/README.md) 覆盖（含 `aca3edff`，无新发现）；之后终端相关产品改动由 [review-final-20261108](../deliveries/p1-coordinator/review-final-20261108/README.md) 与 [review-a9928e98](../deliveries/p1-coordinator/review-a9928e98-20261109/)–[review-72438546](../deliveries/p1-coordinator/review-72438546-20261109/) 覆盖，无 64 发现。
- 前置：59 已于本日先行关闭。

本次关闭是 50–75 授权内的技术交付，不代表 Tier A 或 P1 整体通过（47 的 18 行中第 1、3、6、7、10、17 行未满足）。原关闭、重开、首次失败、INVALID 与存活记录均保留。未推送、未合主线、未写 GitHub。

## Closeout record（2026-11-09，76 最终重跑原生核验后再次本地关闭）

重开原因是 WebKit 文本检查改写字面量输入，继续条件是在最终候选上重新冻结、重签并完整重跑 76 时通过原生步骤。该条件已满足：最终候选 INT `9c8d8c95`（产品字节与 `7c6fdd20` 一致）经 R3 final 冻结，并以 Apple Development（Team `4WSZ5T33CY`）签名为 A（CDHash `5dfe72ac…`）；在 A 上完整重跑 76 时，repair64 交付说明的原生步骤 1–8 全部通过。系统「智能引号和破折号」为默认开启，步骤 4 的对照证明替换当时确实生效，所以其余步骤有判别力。[64 原生核验](../deliveries/76-final-2026-11-09/repair64/README.md) · [76 最终重跑](../deliveries/76-final-2026-11-09/README.md) · [R3 final](../deliveries/r3-final-2026-11-09/README.md)

- 本票相关：步骤 2 「终端命令」逐键键入 `echo a -- b --port 1`，`terminal_session.command` hex 为原样 `--`（无 `E28094`）；步骤 3 伪终端 exit 0、输出无 `—`；步骤 5 管道模式「标准输入」键入 `x -- y`，`cat` 原样输出；步骤 6 `npm run dev -- --host 127.0.0.1`＋端口 5173 原样存储，Vite 在 127.0.0.1:5173 就绪、无 Unused args（即 S8 的 dev server）。真实 Tier A 上终端输入原样送达，验收 2、5 中因重开而不成立的部分恢复成立。
- 当前字节上的 hook：R3 final 在 `9c8d8c95` 上用独立 `./target` 跑普通 hook `pnpm check`，exit 0（Rust 1122／0／26 ignored，desktop 423、gateway 48、scripts 142），见 [01-ordinary-hook](../deliveries/r3-final-2026-11-09/01-ordinary-hook/)。之后 INT 只快进了 `.scratch/` 证据（`82a69de1`、`9ebaf99f`），本次关票复用该结果，不重跑。
- 其余验收项沿用重开前最近一次 Closeout record 的逐项证据。重开后的产品改动只给字面量输入加上 `LITERAL` 属性和扫描测试，不涉及这些项。
- 显示观察（不阻塞，交用户决定）：产品的等宽字体把 ` --` 渲染得像粘连（空格看似消失），存储字节和输出字节都是原样，判断为字体连字问题，与智能替换无关。
  - 追记（2026-11-09）：用户在对话中同意一并修复（「等字体问题也一起修了」，由协调者转述）。根因：打包的 Geist Mono 1.700 默认开 `liga`，把 `--` 换成一格宽的连字。修复在分支 `codex/p1-fix-mono-dash`：`styles.css` 的 Geist Mono `@font-face` 加了 `font-feature-settings: 'liga' 0`。证据见 [fix-mono-dash](../deliveries/fix-mono-dash-2026-11-09/README.md)。还没合入 INT，要等重签 A 后原生复核。
- 本次关闭是 50–75 授权内的技术交付，不代表 P1 整体通过；47、76 不变。原关闭、重开、首次失败与证据保留。[整合记录](../integrations/76-final-2026-11-09/README.md)。未推送、未合主线、未写 GitHub。

## mono-dash 显示修复合入（2026-11-09，保持 closed）

`codex/p1-fix-mono-dash` `08bfc9fb` 以 `--no-ff` 并入 INT（合并 `c1456b54`）：`styles.css` 的 Geist Mono `@font-face` 加 `font-feature-settings: 'liga' 0`，并有 `font.test.ts`。复审 review-fa4941b2 无硬缺陷，3 个可选项已补。合并后 INT `60014fae`（tree `ebe0ebf2`）上经 heavy.lock、本树独立 `./target`、`CARGO_INCREMENTAL=0` 跑完整 `pnpm check`，exit 0：Rust 1128／0／26 ignored（Desktop 996／22），desktop 425、gateway 48、scripts 142。新候选 A（`final-60014fae/signed/a/durio.app`，CDHash `bace8705…`）已构建签名、尚未启动；` --` 不再粘连的原生复核按协调者计划在新 A 上进行。本票状态不变。[合并与签名记录](../deliveries/final-60014fae-2026-11-09/README.md)。未推送、未写 GitHub。

## mono-dash 原生复核（2026-11-10，保持 closed）

签名 A（候选 60014fae，CDHash `bace8705…`）上逐键键入，五个表面全部通过，空格与两个连字符分明、不粘连，存储字节原样（[原生复核](../deliveries/native-60014fae-2026-11-10/README.md) §3）：终端命令 `echo a -- b --port 1`（输入框、命令卡、xterm 输出；hex `6563686F2061202D2D2062202D2D706F72742031`）；管道 `cat` 标准输入 `x -- y`；Agent 的 `npm run dev -- --host 127.0.0.1 --port 5173 --strictPort`（审批卡、终端卡、ToolCall #28）；另存为 `it's--a.txt`（输入框、编辑器标签与标题、文件树）；Verification 改用命令 `npm test -- --run "a b"`（计划 v3 存储原样，无 `E28094`）。截图 `mono/m1-*`–`m5-*`。本票状态不变。未推送、未写 GitHub。
