# 73 实施准备增量（2026-11-06）

本轮仅只读准备。固定来源为 `/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop` 的 Git 对象 `a54f5b3a4ae518d273c2644070e9279c3777631e`；未读 72 瞬时 WIP。未认领、建 worktree、改源码或 tracker、编译、测试、launch；唯一写入为本目录。72 关闭与新实施基线必须由 root 另行交回。

复用原报告 `.scratch/durio-macos-v1/deliveries/73-window-and-quit/preparation-20261106/README.md`，不另写大计划。已读 `implement-spec`、`ub-mode`、`tdd`，以及适用项目说明、GLOSSARY、ADR 0001/0003 和责任票已决部分。相对原报告 `85defb3a`，本次固定基线的产品差异只有 Verification 展示与测试；以下接缝仍适用。

## 实施切片与真实 RED 入口

1. **先把实际结果接到退出结论。** 在现有 Host 及 SupervisorHub 的所有权内保存并等待 `run_channel`、日志和记录消费者的完成；不要新增执行平台。`Host::shutdown`、`Gateway::shutdown`、`Terminals::close` 需交回可区分的资源／记录结果。仅全部可证明收束时允许清正常退出 marker；未决及显式“仍然退出”保留非空异常 marker，并复用 72 已有逐对象事实，下次核对不重放。首个 RED 经真实 Gateway／监督器输出末尾 sentinel，调用宿主退出路径后立即核对日志尾部与进程组、持久 collection；另经真实文件写入失败证明错误被返回，不能只断言协调 reducer。
2. **用一个共享退出状态管受理与确认。** Host 持有一次退出身份／阶段与全局受理状态，RunManager／Terminals 共享它。确认前仅展示，取消不发 stop。确认必须同时封新 Run、终端启动／重启、既有 Run 新派发与 Job 接管；已进入的异步启动须完成登记／取消并被本次清单覆盖，之后再汇总全 Workspace。不能“先读 live，再设布尔值”。沿用派发锁处理两种顺序，并核对模型最终发送边界。首个 RED 复用 `GatedSupervisor` 扣住终端握手，使退出确认与其交错；打开闸门后检查没有漏入资源、第二 Workspace 及 Background Job 未被当前列表漏掉。复用 `slow_command_running` 与派发闸门证明确认之后无新命令副作用，确认之前已交出的结果仍保留。
3. **最新缓冲与异步草稿先完成，再确认执行停止。** 逐文件直接取得 Monaco 当前 snapshot（文本／EOL／revision 与模型 generation），沿用保存／不保存／取消。每个异步步骤结束后复核内容版本；新编辑须重新处理，不能让旧选择覆盖新内容。明确 flush 最后 400 ms、等待在途 put/drop，按文件串行草稿操作或等价的最小版本屏障；“不保存”必须等旧 put 后可靠 drop，失败保留内容并显示。首个 RED 复用 `bufferView.test.ts` 的真实 editor controller，用 deferred put/save/drop 制造旧 put 晚到、新编辑晚于保存、删除失败；直接检查最终保存内容／草稿恢复结果和退出是否继续。Monaco／WebView 的最新输入仍需后续原生证明。
4. **最后接薄 native gate 与同一窗口。** CloseRequested 同步 prevent_close 后 hide；Reopen show/focus 同一 main WebView，只刷新真实视图。静态锁定的默认 macOS Quit 可能绕过 ExitRequested：沿用原报告的 `applicationShouldTerminate:` 最小适配，保留 Tao 其他 delegate 行为；同步 cancel，异步交同一退出协调器，最终允许时才 AppHandle.exit。自动测试覆盖重复请求、旧确认及迟到完成；原生实例验证红钮／Cmd-W／Dock reopen 身份不变，以及 menu／Cmd-Q／Dock Quit 取消、确认、未决后的二次“仍然退出”。不能把菜单替换当作 Dock 覆盖。

## 已核对的代码接缝（均相对固定 Git 对象）

- `apps/desktop/src-tauri/src/host.rs:298–308` 无条件清 marker；`data_area.rs:80–101` 的 marker 写错只打印，必须让协调结果看见它。
- `run_manager.rs:790–808,827–937` 新受理不与退出互斥；`dispatch_with:2593–2612` 是真实命令派发锁，模型发送还有共用 DispatchGate。`keep_service:1273–1277` 可改变资源归属，不能漏封。
- `terminal.rs:262–288` 在 spawn.await 之后才登记并交出命令；因此入口单次布尔检查不足。`list:548–556` 只有当前 Workspace；`close:580–589` drain live 并吞 timeout，不能拿它当完整退出结果或丢掉继续观察的身份。
- `supervisor.rs:337–343` 丢日志句柄；`serve:650–665` 丢 run_channel 句柄；`close:286–290` 只关 accept，不关已连接监督器。`run_channel:842–862` 的实际收束和 Lost 交付之后还需要等待消费者持久化。
- `gateway.rs:184–189,408–427` 等句柄但不返回 collection／日志结果；`write_log:858–888` 连 open/write/flush 错误也吞掉。不可把 JoinHandle 完成直接当日志成功。
- `monacoBinding.ts:81–85,144–153` 有最新 snapshot，定时草稿是 fire-and-forget；`editorView.ts:894–927` 的 put/drop 吞失败，且 drafted 在 drop 成功前已清。退出要有可靠完成结果，不能沿用关闭标签的 fire-and-forget 删除。

## 沿用边界与交接条件

- 73-A 已在固定票 Answer 明确：仍未决则保持 App 打开；只有再次“仍然退出”才结束 Host。取消／返回不复活已停止活动；不自动调用 72-A 的逐对象用户解除。
- 正式实施先回读 root 指定的 72 关闭 commit／73 worktree，核对 M36 与未决查询／用户确认入口，再认领和首个有效 RED。Rust、fullhook 与原生资源继续按 root 串行安排。
- 新原生实验从旧 harness 复制到独立路径再改、重建；短 identifier，唯一受管 launcher，Host 前实际 data/cache/account-home 双层 guard 与 UTF-8 socket 预算。合成 account-home 与 Tauri HOME 分离，NoCredentials；实际 self_check 保留但只访问自建目录。退出后控制器 wait/reap，不用会重启默认 bundle 的状态查询。
- 真实默认 `app.durio.desktop.dev` 数据区仍禁止任何 read/stat/list/open/修复；真实 Keychain／模型／签名／TCC 均不触及。保留 original6ff 产品 harness、包、首失败与原件。
- 后续按 `check:evidence` 保存实际 RED／GREEN／变异，改动函数 CRAP < 10、dryer >= 0.8 重复消除；本准备没有 live 验证结论。

## 本轮动作与理由

1. 读技能、固定项目说明与责任票：沿用现行语义、授权和验证边界。
2. 比较 `85defb3a..a54f5b3a` 的相关产品路径：确认可复用既有准备，不读并行 WIP。
3. 按上述固定行段阅读 Host／RunManager／Terminals／Supervisor／Gateway／Monaco／草稿及既有真实来源 fixture：缩小竞态和完成链切片。
4. 仅保存本增量：交回 root，等待 72 关闭与正式实施基线。
