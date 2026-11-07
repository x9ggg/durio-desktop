# 73 下一 Rust 切片（尚未执行）

基点 a8b290b3，当前未提交源不是该 HEAD 树。D 为本交付目录。root57持窗口期间这里只准备源与计划，不执行 cargo/build/App。所有入口先按同一 FQN `--bin durio-desktop -- --exact --list` 核对恰一名，再以固定 Node 直连 evidence.mjs 执行对应新目录；每次原始失败／编译错误保留。增量0、jobs2、threads1。进入窗口时重新冻结实际当次输入，不将较早 host-admission-red-1 的168份字节冒称当前整树。

| 计划前缀（D/checks/） | 实际来源与观察 |
| --- | --- |
| run-admission | 真实 RunManager/Pi/Gateway/中继：确认后新请求不得留下Run记录或上游发送；cancel后只允许新提交 |
| tool-dispatch | GatedSupervisor已spawn/ToolCall已登记、握手仍挂起：确认后打开真实握手闸门，命令必须NotStarted且无Workspace副作用 |
| tool-dispatch-before-control | 真实命令已写PID后才确认，释放文件闸门，保留exit5、实际输出与Collected |
| model-send | 真实中继BeforeDecision扣点关闭共享受理，假上游零发送、无ModelRequest已发送记录 |
| model-send-before-control | AfterDecision才关闭受理，已经决定发出的请求仍有真实记录与结束 |
| host-all-workspaces | 真实Host两个Workspace各一个有限Pipes实例，request/repeat/cancel后同ID仍可input；快照应列两个实例，cancel前零stop且Gateway仍在 |
| job-admission | 真实Pi服务Ready后确认，再keep_service不得新增Background Job；直接stop仍可用，先取得真实Collected并释放已发模型请求再断言 |
| supervisor-handshake | 自检后另一个真实pid握手前自然exit3；Hub报告必须保留该pid自身的collection，不能用自检child或日志EOF代替 |
| supervisor-canceled-handshake | 自检后扣住真实pid握手，abort调用者后放开闸门；Hub仍持有Child至实际收束、清pending token并保留该pid的collection |

具体 FQN 与所有输入在各 `*-red.json`／`*-green.json`（两个control）和 `*-list.json`。代码只在 `run_manager/tests/quit.rs`、`run_manager/tests/recovery/quit.rs` 第一项及 `supervisor/tests/quit.rs`。全部data/exec/Workspace/account-home/Library/Keychains为自建TempDir，显式统一ProtectedDirs/Locations/Hub；真实self_check保留，正常platform字节不改。Run/Host fixture使用本轮新授权的内存CA/localhost，仅test client信任；监督器两项没有Relay/test_tls链。没有真实Provider、Keychain、系统信任、签名、TCC或默认数据读取。

## 最小实现与所有权

先以共享Lifecycle锁封Run最终受理、命令最终交出、中继首次/重试发送、keep_service。锁序从Lifecycle向既有Run派发锁／中继grants／核心库；已交出的工作照实结束，不把关闭受理改成重写历史。跨Workspace枚举只读核心库真实记录与本进程所有权，不切Workspace，不把所有历史ended记录当live，不将72-A用户解除写作OS Collected。

握手阶段的Child目前归可取消调用future，错误分支丢收束结果。拟将launch放入Hub持有的受管任务，调用者仅等oneshot；调用被放弃时任务负责实际terminate/collect、pending token清理和日志Join。observe/reap所得第一份collection直接保留，不再对已reaped child执行第二次terminate。Hub等待被取消时Join所有权仍保留。

本切片不声称实现完整stop-owned/final-commit：后续Host首次确认仅停止已受理资源，Gateway/relay/drive控制面保留；final-commit与cancel必须同一原子门禁。Relay已发送exchange/pump、Run工具/批次记录与Terminal实际结束任务必须有真实pending/完成/失败结果，不能从Run结束或exit.marker推断全收束。

## 观察与清理边界

新isolated fixture显式设置 `Fx.extra_cleanup=false`，Drop立即返回，不调用kill_fakes／kill_unended_terminals；默认旧测试维持原样。这个最小字段/早退与57已知接缝同名独立实施，未复制57 WIP。先前“backstop前capture”准备文本原字节保留于HOST-ADMISSION-NEXT-pre-fixture-fix.md，root已明确否决其作为新窗口清理方案。

Gateway启动使用自建临时包装器记录其本次实际Child的pid，exec回同一固定Node与原参数。fixture在进程仍运行时只读取得pid＋started_micros身份；另外捕获Owned FakeUpstream，以及实际命令／服务的监督器和命令身份。用例正常有限结束后仅用Gateway.shutdown、SupervisorHub正常close/Join和FakeUpstream自己持有的Child.kill().await＋wait，取得真实收束报告。shutdown后仅按已捕获身份只读核对，不再发任何外部PID／组信号，之后才断言行为。FakeUpstream新增pid/shutdown测试辅助仅作用于自己的Child。

跨WorkspaceHost测试两命令有10秒自然期限，发送go后等实际结束，再Host.shutdown，没有Fx backstop。监督器两项直接持有Hub，没有Fx backstop；取消后打开真实gate防止回归留下无限包装器，只由Hub正常收束，原件保留。本切片不宣称Run.drive等其余Join已完整覆盖。
