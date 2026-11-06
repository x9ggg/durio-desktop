# 73 生命周期只读准备（2026-11-06）
固定仓库：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop
固定 HEAD：85defb3ad6492353170bc7bbddfbba4379a80fb9（实际 git rev-parse 核实）；读取结束 git --no-optional-locks status --short 为空。
本次只读取已有决议、源码和证据，写入仅本报告；未认领 73、未改源码／tracker／Git、未编译、未运行测试／应用／GUI，也未读取真实默认数据区。
73 当前仍 State=open、Assignee=none、Blocked by=72；准备不解除阻塞：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/issues/73-window-and-quit.md:3–20。
72-A 已获用户批准但主体正在另一工作树同步／实施 M36；本报告不读该树瞬时文件，不把批准当作已完成。

## 1. 已定语义，实施时直接沿用
- 术语：Run 是逻辑执行；Terminal Session、实际进程、Background Job 分开，不能用窗口状态代替执行状态。
- 术语来源：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/GLOSSARY.md:43–45、175–197。
- 单窗口已定，多窗口、自动保存、Dock“打开最近使用”均不在本票范围：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/issues/22-project-workbench.md:75–81。
- 关窗：应用留在 Dock，继续维护活 Run、终端和独立作业；不因此停止、重启或创建身份。
- 重开：只恢复／核对同一宿主的实际视图，不重放命令；后台作业及输出重新可见。
- 依据：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/issues/10-execution-lifecycle.md:112–123、130–136；21-macos-deployment.md:126–127（同 issues 目录）。
- 主动退出：处理可持久记录，协调停止本应用拥有的执行和作业，展示运行／停止中／未确认对象。
- 退出前逐文件处理未保存缓冲；沿用保存／不保存／取消，不静默写 Workspace、不静默丢弃。
- 取消退出保留真实缓冲及活动；确认前不应预先调用 stop/shutdown，再假装取消后恢复原执行。
- 用户显式选择过的保存本身不应被取消动作偷偷回滚；确认后实际发生的停止也不能被伪造回活跃。
- 未保存、磁盘版本、草稿持久化和执行状态是独立事实；保存失败、冲突、必要记录失败均须显示并保留内容。
- 缓冲依据：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/issues/22-project-workbench.md:134–146、208–212。
- 强退／崩溃：保留异常与未决事实；下次启动交 72 核对，不自动重放工具、恢复批准或启动服务。
- 草稿恢复在应用数据区，恢复为“未保存的恢复内容”，核对磁盘，不自动写盘；不承诺尚未持久化编辑可恢复。
- 停止：协作取消→有限宽限→对明确拥有且可监督范围升级强制终止；信号成功、父进程退出、socket EOF 均非整组收束证明。
- 未决保持资源阻塞；身份不明／PID 复用不误接管或误杀；停止不能保证远端效果撤回。
- 依据：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/issues/10-execution-lifecycle.md:63–71、88–98、112–147。
- 不增加退出后常驻服务、LaunchAgent 或 daemon；拓扑中宿主消失即 Gateway／监督器收束。
- 依据：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/issues/21-macos-deployment.md:81–89、101–127。
- UI 沿用 Notice／RunBar／任务列表分层，“停止未决”归等你处理；关窗不停止，重开按宿主记录显示。
- 依据：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/issues/20-workbench-prototype.md:88–106；原型不是产品验收。
- 73 自身验收要求自动控制路径＋实际 macOS 关窗／重开／退出，有脏缓冲及后台服务：73-window-and-quit.md:22–34（同 issues 目录）。
- 票 10 默认值（非新门槛）：协作取消 5 s→SIGTERM 5 s→SIGKILL，12 s 未确认显示未决；Provider 终态等 10 s。
- 默认值来源：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/issues/10-execution-lifecycle.md:198–200；现代码局部时限不同，复用前核对所控制对象，不擅自扩大成本票全域时限重写。
- 父规格收口优先：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/issues/47-p1-create-and-run.md:98–104、134–138、170–209。
- 不追加 VoiceOver／WCAG 或性能新门槛：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/issues/23-quality-and-acceptance.md:53–59。

## 2. 85def 的实际源码接缝
### 宿主和退出标记
- Tauri 只在最终 Exit 执行 shutdown，当前没有 CloseRequested／ExitRequested／Reopen 分支。
- 源码：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/main.rs:625–635；Builder 默认配置在 637–707。
- setup 从 Tauri 实际 app_data_dir／app_cache_dir 直接进入 Host::launch，当前产品入口没有本轮原生隔离前置守卫。
- 源码：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/main.rs:567–584；tauri.conf.json:5、12–14（同 src-tauri 目录）。
- Host::shutdown 顺序是取出 Gateway→await gateway.shutdown→runs.close_supervisors→await terminals.close→area.exit_cleanly。
- 源码：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/host.rs:298–308；没有协调状态／取消／聚合结果返回。
- AppDataArea 持锁期间先写 PID 标记，正常退出才清空；BlockedStartup 用 exit_blocked 恢复上次异常依据。
- 源码：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/data_area.rs:26–52、80–111；host.rs:39–48。
- 因此不能用“shutdown 返回”无条件推出所有资源干净；强退、记录失败或仍未决时不能清成正常退出。
- 正常与异常标记必须由最终实际收束结果驱动，保存失败不能只写 stderr 后给 UI 假成功。

### Run、监督器、Gateway、Terminal／Background Job
- Run 查询 runs／run_detail 可复用；stop_run 经派发锁阻新步骤、登记停止、撤销中继、发 AbortRun 并有限等 Provider。
- 源码：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/run_manager.rs:1104–1204、1317–1333。
- 当前无“应用正在退出”的全局受理屏障；start_run 仍可受理，terminal.start／restart 也可开始活动，确认退出必须在真实受理边界封住竞态。
- start_run 来源：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/run_manager.rs:786–808；terminal.rs:194–250（同源码目录）。
- close_supervisors 实际只调 Hub.close；后者 abort accept、unlink socket，明确不影响已连接监督器。
- 源码：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/run_manager.rs:724–727；supervisor.rs:286–290。
- Gateway 断开会 drain live Run、记失败并 release；这是故障语义，不能作为正常退出的唯一停止／结局来源。
- 源码：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/run_manager.rs:1752–1786、1819–1873。
- release 会停止在途工具、关闭／延迟关闭监督器；这些任务仍异步完成，不能在 runtime 丢弃前不等实际结果。
- Supervisor.close_for 是一次性发送关闭原因；run_channel 关 socket 后等待监督器并核对每个未完成命令进程组，最后回送 Lost。
- 源码：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/supervisor.rs:770–785、797–862；当前 serve 的 run_channel JoinHandle 在 650–665 丢弃。
- 监督器日志 write_log 返回 JoinHandle，但 launch_supervisor 丢弃它，实际收束后日志尾部未被 await。
- 源码：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/supervisor.rs:303–373（尤其 337–343）。
- Gateway 已有可复用完成模式：shutdown await supervise；finish_collection 按真实组收束情况等待 log，write_log 末尾 flush。
- 源码：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/gateway.rs:184–189、408–427、848–889。
- 注意 Gateway.shutdown 目前也返回 ()；未决／日志缺口只打印，协调 UI 需得到可区分的结果，不把句柄完成当业务成功。
- Terminals.close 关闭全部 live（包括已接管 Job）的监督器，drain 后等待 ended，受 STOP_GRACE＋KILL_WAIT＋RESTART_MARGIN 限制。
- 源码：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/terminal.rs:577–590；它返回 () 且吞 timeout，没有退出资源汇总。
- Terminal.stop_live 可复用“先记停止意图再发 stop”的语义；用户请求写不进则拒绝，授权失效路径仍收束并报缺口。
- 源码：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/terminal.rs:730–760、804–808。
- Terminal end 记录真实 exit／Lost 与 collection，Pending 继续持有归属并观察；退出不能把 ended_at 等同 collection 已确认。
- 源码：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/terminal.rs:986–1043。
- Terminals.list 只查当前 Workspace，退出清单必须覆盖本应用全部 Workspace 的 Terminal／Job，不能直接把此列表当全量。
- 源码：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/terminal.rs:547–556；Run、Terminal、Job 的来源关系保留现有字段。

### 最新缓冲与草稿
- useEditor／MonacoBinding 由 Workbench 持有；当前 Tab 集合保存在 WebView 内存，宿主 draft DB 不是最新内容的唯一事实。
- 源码：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src/App.tsx:167–221；EditorPanel.tsx:46–89（同前端目录）。
- isDirty 依据 revision／EOL、recovered／carried；snapshot 直接读 Monaco 文本、EOL、revision。
- 源码：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src/editorView.ts:87–118；monacoBinding.ts:28–40、81–85。
- 草稿防抖实际为 400 ms；scheduleDraft 的 persist 是 void 异步，窗口销毁会丢内存和未完成工作。
- 源码：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src/monacoBinding.ts:39–40、132–153；不要宣称强退保证最后 400 ms。
- 保存返回 boolean 供协调复用；现关闭标签 removeTab 的 forget 为 fire-and-forget，退出“不保存”不能未经等待照搬。
- 源码：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src/editorView.ts:396–449、454–489、894–925。
- 逐文件 UI 已有三选及 Esc 取消／焦点返回，可复用交互和版本核对；退出流程需覆盖所有当前未保存标签并等必要异步结果。
- 源码：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src/EditorPanel.tsx:537–587；buffers.rs:42–72、181–217（Rust 路径为 src-tauri/src）。
- 建议隐藏既有 main WebView 而非销毁再创建：最小保留当前标签、Monaco 模型和活动身份；重开 show＋set_focus，再读宿主视图。
- 此为实施建议，不改变已定单窗口语义；取消／失败后仍使用原控制器，不通过重建窗口丢弃脏缓冲。

### 锁定 Tauri／macOS 原生入口（静态源码，未做原生实验）
- Cargo.lock 锁定 tauri 2.12.5、runtime 2.12.2、runtime-wry 2.12.3、tao 0.37.2、muda 0.20.0。
- 锁来源：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/Cargo.lock:2144–2147、3618–3621、3675–3678、3790–3818。
- CloseRequested.prevent_close：/Users/nineofour/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/tauri-2.12.5/src/app.rs:97–121。
- ExitRequested 的 code=None 是用户交互，Some 是程序 exit/restart；prevent_exit 对 restart 无效：同 app.rs:76–94、220–240。
- Reopen 来自 macOS applicationShouldHandleReopen：同 app.rs:275–282；tao-0.37.2/src/platform_impl/macos/app_delegate.rs:205–215（同 registry 根）。
- runtime-wry 在回调返回后立即 try_recv 取消信号；须同步 prevent_close／prevent_exit，再做异步协调，不可稍后才取消。
- 入口：/Users/nineofour/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/tauri-runtime-wry-2.12.3/src/lib.rs:4253–4269、4300–4312、4351–4378。
- 精确映射：最后窗口 Destroyed→ExitRequested(code=None):4256–4269；Message::RequestExit(code)→ExitRequested(code=Some):4300–4312；Event::LoopDestroyed→Exit:4131–4133。
- Reopen 只透传 has_visible_windows，在同一 runtime-wry 源码:4336–4342，不重建宿主或窗口；显示既有窗口需应用自己处理。
- AppHandle.exit 触发 RequestExit→ExitRequested→Exit；若发送失败会 cleanup 后 process::exit，故只在最终允许阶段调用。
- 来源：/Users/nineofour/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/tauri-2.12.5/src/app.rs:574–586、1449–1455；runtime-wry 同 lib.rs:2597–2603、4131–4133。
- show／hide／focus 已有 API：/Users/nineofour/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/tauri-2.12.5/src/webview/webview_window.rs:2334–2339、2387；Manager.get_webview_window 在 src/lib.rs:603。
- 重要静态链：Builder 未自定义 menu 时启用默认菜单，默认 macOS Quit 是 PredefinedMenuItem::quit。
- 来源：/Users/nineofour/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/tauri-2.12.5/src/app.rs:2408–2413；src/menu/menu.rs:178–195。
- 该 Quit 映射 NSApp terminate:，Tao 的 applicationWillTerminate 直接 AppState::exit→LoopDestroyed→最终 Exit。
- 来源：/Users/nineofour/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/muda-0.20.0/src/platform_impl/macos/mod.rs:921–945；tao-0.37.2/src/platform_impl/macos/app_delegate.rs:130–133；app_state.rs:271–275。
- Tao 的 delegate 注册表只有 WillTerminate、Reopen 等，未注册 applicationShouldTerminate:；全 tao-0.37.2/src 检索 applicationShouldTerminate／application_should_terminate／shouldTerminate／NSTerminate 无命中。
- 具体注册表：/Users/nineofour/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/tao-0.37.2/src/platform_impl/macos/app_delegate.rs:46–87；实际 delegate 创建／setDelegate 在 event_loop.rs:176–178。
- 因此静态推论是默认菜单／⌘Q 不经过可取消 ExitRequested；Dock“退出”亦需原生终止入口核对。没有实际运行，不能把静态推论写成已验收现象。
- 现有 API 候选：普通 MenuItem＋⌘Q→同一退出协调器，最终 AppHandle.exit；只能解决菜单／快捷键，不足以覆盖 Dock“退出”。
- 最小 macOS 适配候选：主线程对实际 Tao delegate 增加缺失的 applicationShouldTerminate:（或薄代理且完整转发其他回调），同步返回 NSTerminateCancel，非阻塞地转交同一协调器。
- 协调获准后走 AppHandle.exit 的 RequestExit 路径，并用协调状态允许最后一次 ExitRequested；不要从 delegate 重复调用 NSApp terminate:，也不要在 delegate 中等用户／阻塞主线程。
- 优先核对该单一 native gate 能否同时覆盖默认菜单／⌘Q／Dock；保持 Tao 的 Reopen、URL、激活及 WillTerminate 回调，避免无转发地替换 delegate。桥接部署可用 AppHandle.run_on_main_thread（tauri app.rs:496）。
- 这属于常规技术适配，不新增 HITL；实施后须在受管原生实例验证各入口、取消、重复请求和最终退出，不能以菜单替换或纯 reducer 用例冒充 Dock 覆盖。

## 3. 最小实施顺序、检查候选与必要待核
- 先等 72 真正关闭／整合；回读其新增确认请求／结果协议、Host command、UI、M36 迁移和真实入口证据，再确定 73 的未决汇总／收尾查询。
- 已整合基础：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/store/recovery.rs:24–105、162–213；run_manager/recovery.rs:17–115。
- 72-A 已定：针对具体遗留对象显式确认，保存对象／时间／说明，显示“用户确认、未经核对”，零信号记录与释放；73 不把它归为自动核实收束。
- 决议来源：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/issues/72-crash-reconciliation.md:186；当前85def没有该新增入口，不设计第二套解除机制。
- 最小接缝：测试可调的退出协调状态＋薄 Tauri 事件桥；申请时展示当前缓冲与全资源，取消不控制执行，确认后封受理边界、记停止意图、等实际结局／日志。
- 收尾顺序保留 Gateway 处理真实余帧和 Provider 结局的机会；最终只清有充分结果支持的 clean 标记，Pending 交 72 重开核对。
- 重复退出／旧确认／迟到完成用同一协调身份判定，防双 shutdown、过时批准或新活动漏入；不新增排队器、通用恢复产品或退出后服务。
- 自动候选：真实申请→取消不停止／不写盘；确认与新 Run／Terminal 受理交错；脏缓冲保存失败／新编辑、丢稿失败；重复退出；结果未决与标记；强杀→同区重开不重放。
- 执行候选必须经真实 Host／RunManager／Terminals／Supervisor 完成链，检查实际进程组、持久 collection、输出／日志尾部，不只断言协调器返回值。
- 可复用：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/run_manager/tests.rs:1681–1753（slow_command_running／GatedSupervisor），2109 起 RelayGapProbe；docs/agents/testing.md:78–92。
- 可复用：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/terminal/tests.rs:988–1012、1642–1688；gateway.rs:1917 起日志尾部用例；run_manager/tests/recovery.rs:163、251、1261。
- UI 草稿候选：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src/bufferView.test.ts:368–473；现有替身结果不能代替 Monaco／Tauri 原生证据。
- 原生候选：同一受管实例红钮／⌘W→Dock 重开，Run／终端／Job 身份与执行计数不变；脏缓冲＋后台服务时菜单／⌘Q／Dock 退出→取消／确认；明确强退后同隔离区重开。
- 原生前置必须独立 data/cache 双 guard、唯一 bundle ID、独立 marker／固定 hash；在 Host::launch 之前先拒绝实际路径越界与链接逃逸。
- 复用模式来源：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/deliveries/72-crash-reconciliation/native-1/native72_guard.rs:14–55；fail_closed_launcher.py:21–58；README.md:9–17。
- 不启用旧 native72 marker；新实验唯一自动入口在空环境也固定合成环境。退出后只读受管 PID／日志／合成库，禁止会自动启动默认 bundle 的 UI 状态查询。
- 事故与真实数据禁止自行恢复边界：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/deliveries/p1-coordinator/72-native-incident/README.md:3–15；本准备没有启动实验。
- 73 会触及已有 main.rs 函数：on_run_event:626、setup:569；若改转发则 forward_status:615。旧指标 on_run_event／setup=20，forward_status=12。
- 指标出处：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/deliveries/p1-coordinator/metrics-sweep-3/crapper-report-rust.txt:12–13、24（归档测量，不冒充85def新测量）。
- 实施时按 ub-mode 为自己修改的函数完成有效 RED→最小实现→CRAP<10／dryer／有效变异；本准备未执行任何检查。
- 条款：/Users/nineofour/.codex/skills/ub-mode/SKILL.md:29–34、103–123；沿用父规格复用规则，不因交接重跑仍适用的全量。
- 最近现行原文：/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/issues/73-window-and-quit.md:26：“确认退出后协调收束并记录实际结果；仍未确定的资源明确保留未决，不把关窗、信号发送或控制连接结束当作已完全退出。”；:27：“强制退出留下异常与未决事实，下次启动交给恢复流程核对，不自动重放工具或作业。”
- /Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/issues/10-execution-lifecycle.md:133 原文：“若用户明确强制退出，保留其与干净退出的区别；不能承诺残留进程和外部效果已经全部停止。”；这规定强退分类，没有规定退出协调里是否必须第二次明确确认。
- 唯一 HITL 候选：第一次确认退出并有界收束后仍未决时，自动结束应用进程，还是保留可见窗口等第二次明确“仍然退出／强制退出”？保留未决、不自动重放已经确定；未定的是是否需要第二次明确退出动作。
- 推荐后者，保持已停止／停止中真实状态，用户明确强退后保留异常／未决；不自动重启、自动放弃占用或把“取消退出”解释为复活已停止活动。
- 其余是可逆实现选择／待技术验证，不再询问已定关窗继续、三选、单窗口、无常驻服务或 72-A；此候选不影响当前只读准备，也不解除72阻塞。
