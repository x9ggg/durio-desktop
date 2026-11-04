# 票 64：本地交付材料

日期：2026-11-04。分支 `codex/p1-64-interactive-terminal`（自集成分支 `c93ac4d3`），worktree `/Users/nineofour/.codex/worktrees/durio-p1-t64/Durio-desktop`。责任票：[64：使用交互终端运行命令](../../issues/64-interactive-terminal.md)；验收对应与缺口以票内 Delivery record 为准。

仅本地提交，未推送、未写 GitHub。只用临时数据区、合成项目目录与合成规则；未调用模型，未读写 Keychain，未改 TCC、证书或签名。

## 设计

| 部分 | 做法 |
| --- | --- |
| 身份 | Terminal Session（`terminal_session`：命令、伪终端／管道、所属 Workspace）与对话 Session、Run 分开；每次运行是一个进程实例（`terminal_instance`，序号从 1 起），重启追加新实例、新身份、新执行监督器 |
| 执行边界 | 每个实例由它自己的执行监督器（`SupervisorHub::spawn`，隔离自检未通过即不启动）在同一 `sandbox-exec` profile 内运行；授权 = Run 命令的默认范围（`SupervisorHub::authorize`：Workspace、执行侧替代 home、实例临时目录、登记工具链）＋重验通过的 Workspace 规则，启动时记下（JSON） |
| 伪终端 | 监督器 `openpty` 新开伪终端，从设备作 stdin/stdout/stderr 并经 `setsid`＋`TIOCSCTTY` 设为新会话的控制终端；profile 只多放行这一个从设备（读写＋ioctl），仍不能新开伪终端；输出是一条 `terminal` 字节流 |
| 管道 | stdin、stdout、stderr 三条管道，两路输出分开回报（`stdout`／`stderr`），stdin 可关闭（EOF） |
| 进入边界确认 | 改经描述符 3（stdin 留给进程）；进不了边界即 `StartFailed` |
| 输入／尺寸／停止 | 指名实例：只交给当前仍在运行的实例，旧实例与已结束实例一律 `Refused`；停止复用 `Stop{exec_id, grace_ms}`→`stop_group(.., Leader::Owned, StopPlan)`，停止请求先记下（原因：用户停止／重启／授权撤销），结局与收束另记 |
| 收束 | 控制通道提前结束时宿主按记录的组长 `Leader::Recorded` 自己收束（`collect_orphan`），记为 Lost；收束未确认时会话保持占用（重启被拒），按间隔核对到组里没有运行中的成员才记为已收束 |
| 授权变化 | 运行中实例：此刻形成的授权比启动时大即「待重启生效」（只读、不改 profile）；它依赖的 Workspace 规则被删除时随即停止（`remove_workspace_rule` 之后 `Terminals::revoke_rule`） |
| 输出 | 宿主内存按实例保留（上限 4 MiB，丢弃最早段并记字节数），逐段推送 `terminal-output`；关闭视图不影响进程，重新打开先订阅再读回（按段号接续去重）；核心库不存输出 |
| 写入归属 | 设计判断：Workspace 写入归属只协调 Agent 写入者（票 09「同一 Workspace 的 Agent 写入串行…用户和外部编辑器仍可能并发」），用户终端与编辑器一样不排队、不建 Change Batch；写入保护按 Seatbelt 写入边界（禁区与 Workspace 外不可写）落实。交协调者确认 |
| 宿主重启 | 上次未记下结局的实例记为 `lost`（`宿主已重新启动，实例的结局未知`），不重启、不重连 |

## 目录

| 路径 | 内容 |
| --- | --- |
| `plans/` | `check:evidence` 计划 |
| `checks/red-supervisor` → `green-supervisor` | 监督器真实进程边界：6 项 RED（桩对 Spawn 只回 StartFailed）→ 监督器＋平台全部通过 |
| `checks/red-host-terminal` → `green-host-terminal` | 宿主终端 9 项 RED（`Terminals` 骨架）→ 9＋存储 4 项通过。RED 之后改过一个用例：授权比较先前在测试里持有核心库锁时又读工具链（测试自身死锁），改为实例仍运行时比较、数据区取实际路径 |
| `checks/red-ui-ts` → `green-ui-ts` | 前端终端视图 9 项 RED（导出骨架）→ 通过 |
| `checks/red-ui-ts-2-humble` | crapper 引出的组件判断外移：4 项 RED（桩）→ 由最终提交的 pre-commit 覆盖 |
| `checks/pre-commit-1/2/3.txt` | 三个代码提交（`c3f13c3e`、`ffa043b2`、`1ae25c57`）的 pre-commit `pnpm check`，均 PASS（输入为暂存树＝提交内容；宿主 503／504／506、监督器 24、平台、前端、Gateway、脚本） |
| `checks/crapper-*`、`dryer-1.txt`、`mutator-*` | 质量工具原始输出（见下） |
| `native/` | 原生观察的进程列表、核心库只读回读与应用日志 |
| `screenshots/` | 原生 WebView 截图（`SHA256SUMS.txt`） |

## 原生观察（真实 Tauri WebView，cmux-cua，GUI 锁内）

构建：`desktop-check.sh build`（前端 build＋`durio-supervisor`＋`durio-desktop --features tauri/custom-protocol`，代码 `ffa043b2` 的工作区——与该提交相同）；`seed` 预置隔离 HOME 与合成项目，经界面「发现工具链／确认登记」登记本机 Homebrew node／npm。xterm.js 6.0.0 DOM 渲染器。

| 截图 | 可见内容 |
| --- | --- |
| 64-01 | 伪终端 80×24：`stty size` 输出 `24 80`，键入 `hello`＋回车被回显并读入，状态「已退出 · 实例 #1 · 退出码 3」。命令里的 `'`／`"` 被系统键入替换成弯引号（`read: '‘': not a valid identifier`），这是输入合成的结果，不是终端行为 |
| 64-02 | 第二个会话：尺寸改为 120×32 后键入 `hi`：`24 80`→`hi`→`32 120`→`got:hi`，输出在进程结束前流式出现 |
| 64-03 | 「关闭视图」后列表仍为「运行中 · 实例 #1 · 组长 800」；`native/64-03-processes-after-view-closed.txt`：组 800 的 bash 与 `sleep 300` 仍在 |
| 64-04 | 「打开视图」后是同一实例 `01a1a3b4-ba42-…` 与同一输出 |
| 64-05 | 「重启」：旧组 800 已不在（进程列表为空），新实例 #2 `01a1a3b5-f796-…`、组长 6368，按 120×32 启动 |
| 64-06 | 「停止」：「已退出 · 实例 #2 · 被信号 15 终止 · 停止请求：用户请求停止」，组 6368 已不在 |
| 64-07 | 管道方式：`out` 与红色 `err` 分开，按行发送后关闭输入，`cat` 结束，「退出码 5」。行输入首字母丢失（`yped line`）为像素键入的焦点问题 |
| 64-08 | 运行中的 `sleep 600` 启动后，在隔离核心库中插入一条合成规则（`native/` 记录 SQL 结果）：它显示「授权在此实例启动后扩大：它仍按启动时的边界运行，新授权待重启生效」；之后新开的终端写 `../extra/w.txt` 成功（退出码 0） |
| 64-09 | 重启 `sleep 600`：实例 #2，待重启提示消失 |

⌘Q 之后 `native/64-10-processes-after-quit.txt`：durio-desktop、全部 durio-supervisor 与组 15843 都已退出。`native/64-11-core-store-readback.txt`：各实例的组长、停止原因、结局（退出码／信号）、收束结果与授权来源；退出时仍在运行的实例记为 `lost` 且收束 `collected`（宿主自己收束）。

未在原生界面观察：旧实例输入被拒（界面视图按实例身份重建，旧视图不再存在；由宿主用例证明）、收束未确认时重启被拒（需要合成不可收束的进程组，宿主用例证明）、宿主重启后实例记为丢失（存储用例证明）。

## 质量工具

- crapper：首轮 `crapper-ts-1`（TerminalScreen 42、TerminalPanel 20、TerminalRow 12）与 `crapper-rust-1`（interactive `prepare` 182、`execute` 72、`feed` 56、`own_session` 42、`serve` 23、`record` 20、`open_terminal` 20、`drain` 20、`state` 15、`settle` 12、`run` 12、`restart` 11.2、`deliver` 11）→ 外移判断、拆分、补测与让监督器正常退出写覆盖后：TS `crapper-ts-3` 本票函数全部 < 10（最高 `stateText` 7；`GatewayPanel` 12 为既有未改）；Rust `crapper-rust-3-ffa043b2` 除 `enter_session` 外全部 < 10。
- `enter_session`（CC 5、0%、CRAP 30）：fork 之后、exec 之前在子进程里执行（`setsid`、`TIOCSCTTY`、把确认管道交到描述符 3），插桩无法记录；其行为由监督器用例的可观察结果证明（伪终端用例里 `test -t 0`／`stty size`／尺寸跟随，边界用例里确认管道），失败分支只能在内核拒绝这些调用时出现。交协调者判断。
- `main.rs` 的 `on_run_event`／`setup`／`forward_status` 为既有未改函数；`remove_workspace_rule` 命令函数 CC 2。
- dryer `dryer-1.txt`：命中本票的只有 `store/terminals.rs` 的单条 UPDATE 语句与既有 store 写法结构相同（SQL 文本不同，归一化后相同），不是可合并的重复；无本票新增的 TS 重复。
- mutator（`git archive` 副本 `scratchpad/t64m`，`--no-coverage`）：首轮 `terminalView.ts` 45/47、`terminal.rs` 10/14、`store/terminals.rs` 5/5、`interactive.rs` 11/11；`1ae25c57` 补测后重跑存活点所在范围：`mutator-ts-terminalView-2.txt` 47/47、`mutator-rust-terminal-2.txt` 14/14（`STOP_GRACE + KILL_WAIT + RESTART_MARGIN` 的 `+→-` 是 Duration 下溢 panic 致失败，不是行为断言）。宿主 `supervisor.rs`、`macos.rs`、`seatbelt.rs` 改动行未跑 mutator。
- 手工变异 m1（`checks/manual-mutant-m1-no-ioctl.diff`／`.txt`，同一副本、事后还原）：profile 对分配的从设备去掉 `file-ioctl` 后，伪终端用例失败（等不到 `stty size` 输出而超时；其余交互用例通过），说明这一项放行是伪终端可用所必需的；失败诊断是超时，较弱。

## 偏差、首次失败与限制

- TDD 偏差：`store/terminals.rs` 的实现先于它的 4 个存储用例写成（未取得该层 RED）；`an_unconfirmed_collection_keeps_the_session_occupied_until_its_group_is_seen_empty` 为实现之后补的覆盖用例（无 RED）。宿主、监督器与前端行为均先有 RED。
- 首次失败：宿主终端首次 GREEN 运行挂起（测试自身持锁死锁，进程被手动结束，无证据目录）；`a_saved_rule…` 首次失败暴露真实缺陷——授权在实例临时目录建立之前形成，路径未解析为实际路径，之后核对待重启总是误报；改为先拉起监督器再形成授权。
- 观察：伪终端里 `tty` 打印 `not a tty`（`isatty`、`stty` 正常）——推测 `ttyname` 需要的设备名查询不在 profile 放行范围内，未改 profile。
- `bash -i` 等自建作业控制进程组的命令，其作业不在实例进程组的收束范围内（与票 59 披露的 `setsid` 脱离残余同类）；本票只运行 `/bin/bash -c <命令>`（非交互，无作业控制）。
- 退出时实例丢失的原因文本沿用监督器通道的 `Run 已结束，执行监督器已收束`，对终端不准确（文字问题，不影响结局与收束记录）。

## 复审更正（2026-11-04，协调者退回五项；上文原句保留）

材料在 `review-1/`：`plans/`、`checks/`（RED／GREEN、mutator、手工变异）、`tty-diagnosis.txt`、`crapper-rust.txt`、`pre-commit-*.txt`。修复提交 `6dfb1342`。

1. 作业控制的作业（上文「限制」中的 `bash -i` 一条更正为缺陷）：RED `checks/red-supervisor` 中 `a_stop_also_ends_jobs_an_interactive_shell_put_in_their_own_process_groups` 失败——`sleep 600 &` 在自己的进程组里，停止实例后仍在运行，而回报为 `Collected { forced: true }`。修复：平台 `session_members`（全部进程中 `getsid` 等于会话号且仍在运行的）与 `signal_process`；`stop_session` 复用进程组收束的步骤（`stopped_within`／`cooperated`／`forced` 改为对「谁在运行、怎么发信号」泛化）；监督器在组长进程组之后以同一宽限收束会话，`combined` 合并两者；宿主收到已收束的回报时再核对会话，仍有运行中的进程即记为未确认、保持占用，直到组与会话都空。限制：再次 `setsid` 脱离会话的进程不在范围内。
2. `tty`：见 `tty-diagnosis.txt`。`/dev/tty` 本来就可读写，失败的是 ttyname 列出 `/dev` 目录；交互进程的 profile 只多放行 `/dev` 目录本身的 `file-read-data`，一次性命令不变。上文「观察」一条更正为已修复。
3. `enter_session`：拆成 `setsid().and_then(take_terminal).and_then(pass_fd)`，各步仍只调用异步信号安全的系统调用；`crapper-rust.txt` 中 `enter_session` 2、`take_terminal`／`pass_fd` 6，本票函数全部 < 10。上文「交协调者判断」一条撤回。
4. mutator 与 m1：见本节补记。
5. 退出原因：`Supervisor::close_for(reason)`；`Terminals::close` 记为「应用退出，终端实例的执行监督器已关闭」。RED `checks/red-host-quit-reason` → GREEN `checks/green-host-quit-reason`。上文「限制」最后一条更正为已修复。

### 复审补记：mutator、m1 与修复中发现的两个问题

- m1 直接断言：新用例 `a_terminal_process_can_read_and_set_its_terminal_attributes`；同一副本中去掉从设备 `file-ioctl` 后以断言失败（`stty: TIOCGETD: Operation not permitted`／`SIZE_RC=1`），`review-1/manual-mutants/m1-compare-report-4.json` 为 KILLED（`m1-compare-report-1..3` 是比较声明写错的无效比较，原样保留）。
- mutator（`review-1/mutator-rust-*.txt`，副本 `scratchpad/t64m2`，按 `c93ac4d3`／`1ae25c57` 以来的改动行）：`seatbelt.rs` 改动行 0 个变异点（只有字符串）；宿主 `supervisor.rs` 改动行 0 个变异点（`deliver`／`forward_spawn` 等只有模式匹配，16 个站点都在未改代码上）；`group.rs` 1/1；`durio_supervisor` lib 1/1；`interactive.rs` 改动行 0 个；`macos.rs` 首轮 14/29，补断言（活进程 `signal_process` 为 `Ok(true)`、伪终端像素尺寸为 0）后重跑 `mutator-rust-macos-2.txt` 剩 11 个存活，均为等价：`openpty` 出参与名字缓冲的初值（49、50）、`PROC_ALL_PIDS` 忽略的参数（165）、`list_pids` 缓冲初值与字节换算（363、364，只影响扩容次数）与恰好填满时 `<`→`<=`（370，自票 49／59 的原逻辑搬来）、`take_terminal` 不需要终端时的返回值 0→1（402，只检查负数）与 `ioctl(1,…)`→`ioctl(0,…)`（405，伪终端方式下 0 和 1 是同一个从设备）。
- `terminal.rs` 改动行：mutator 两次在超时处理处崩溃（`PermissionError: os.killpg`，`mutator-rust-terminal-2/3/4.txt`；见环境坑「mutator 超时崩溃」），改用手工变异（`review-1/manual-mutants/m2..m4`，结论见票内）。为此把会话用例加强为「组长已退出、作业留在别的进程组」，使只看进程组的核对必然误判。
- 修复中发现并已修：① 关闭原因与句柄丢弃同时到达时可能取到 `Run 已结束`（`8e93594d`）；② 刚回报启动就停止时，bash 尚未写下进入边界的确认，旧实例被记为「无法进入执行边界」且没有收束结果，会话从此拒绝重启（`review-1/restart-race-diagnosis.txt` 连续 4/4 复现；`3753b9ce`：被停止时回报真实退出，未启动的实例不占用）。②的修复用例是事后补写的（无 RED）。
- 提交：`6dfb1342`、`8e93594d`、`3753b9ce`、`7096b130`；pre-commit `pnpm check`：`review-1/pre-commit-4/5/6.txt` PASS，`pre-commit-7.txt` 为负载约 178 时的首次尝试（gateway／run_manager 握手超时，原样保留），`pre-commit-7b.txt` 重试 PASS。
