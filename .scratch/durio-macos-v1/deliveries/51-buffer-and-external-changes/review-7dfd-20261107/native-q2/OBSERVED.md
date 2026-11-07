# Q2 原生验证

产品 `51298c75e1afb4eb438a7e4a5754d8d4554f68b9`，tree `2c09455553cb1815cc11898178d300034728fb77`。在 macOS 27.2 启动隔离 App `/private/tmp/d51q2/Durio51ReviewQ2.app`，id `app.durio.t51q2`，实际执行文件 SHA `4a334ba21b5d8040a5703f28c199298be4db4c932ce5a592e8c66a34c9ba9075`。监督器来自已保留的普通产品 hook 工件别名，SHA `55f9d5686a07df83d6850a32abf7075b047b371b5db11a98267c3cb474bb91c8`。每轮都核对实际 App PID、启动时间、image、Tauri 数据／缓存与独立账户根。原生验证使用 `NoCredentials`，前三轮无模型，合成轮只连接有私有 CA 的回环 HTTPS。见[产品、壳与运行时](built-binding.json)、[构建释放](release-after-bundle-2.json)和[运行释放](release-after-gui.json)。

## 不保存、取消、强退和重开

1. 实际系统目录面板登记 `/private/tmp/d51q2/workspace`。Go to Folder 的回车尝试未登记工作区，经路径候选的鼠标双击后，确认面板显示两份夹具并仅提交该隔离目录。Monaco 输入 `Q2-DRAFT-A-261107`，SQLite 持久修订 `1794053681727`。实际 Cmd-Q 进入 Review，选“不保存”后仍显示“取消”，同一行及原磁盘字节仍在，退出 proof 为空。见 [AX 原始行](AX-TRANSCRIPT.txt)、[已落草稿](observed-cancel-crash/durable.json)和[取消前读回](observed-cancel-crash/review-discard.json)。
2. 取消后 Monaco 仍显示同一内容，没有新键入。此后 SQLite 同内容草稿的新修订是 `1794053721323`。首个“取消后整行完全相同”比较过强并实际失败，改按内容、owner、目标和磁盘比对后再申请唯一一次强退。控制器复验 PID `83816`／启动／image 后对自有 App 发 SIGKILL，wait `-9`，观察到 Gateway 子进程退出。强退后草稿与原磁盘仍在，退出标记是 `83816`，同库 proof 为空。取消与发信号间隔约 32 秒。400 ms 内的取消／强退另由冻结计时与真实 CoreStore 强退回归覆盖。见[首比较](cancel-first-compare.txt)、[取消后](observed-cancel-crash/after-cancel.json)和[实际 wait](observed-cancel-crash/exit.json)。
3. 重开同一库，实际启动报告“上次未正常退出（退出标记 83816）”且 `quick_check` 通过，恢复标签和 Monaco 内容均正确，原磁盘字节未改。再次“不保存”后在最终确认前仍有草稿。确认后 App 自然退出 `0`，草稿消失，磁盘原样，SQLite 保留同次 proof `01a1b5f1-3208-72db-bd42-cb03afeff212`，marker 已压缩为空。第三轮实际报告“上次退出 正常退出”，同库同 proof 且无草稿，再次自然退出 `0`。非空 prepared marker 的等价性及迟发 COMMIT 错误由 Rust 定向回归覆盖。见[恢复后读回](observed-recover-finish/recovered.json)、[最终提交前](observed-recover-finish/before-finish.json)、[最终退出](observed-recover-finish/exit.json)和[正常重开](observed-clean-reopen/startup.json)。

## 草稿尚未落库时的真实 Pi 写入

- 首次合成证书缺少 Authority Key Identifier，Python 3.14 严格 TLS 正控在 App 启动前拒绝。保留首次入口、真实监听、错误和 Node 自然退出。补充 SKI／AKI，在第二次专属目录通过私有 CA 验证；两监听实际都为 `127.0.0.1`。模型服务是 `synthetic-native51`，真正的 Pi 1.4.0 经宿主中继访问 `https://localhost:54885/v1`。见[首 TLS 失败](model-fixture.driver.stderr.txt)、[首轮退出](synthetic-model/exit.json)和[第二轮正控](synthetic-model-2/ready.json)。
- 从原生工作台发送 `durio-fake:held-gated-write`，观察到一个已认证并在途的合成请求。真实 Monaco 的目标 `durio-marker.txt` 原先干净。实际按键 `z` 在 `1794054101648` 至 `1794054101658` ms，随后回环放行一条响应。Host 在 `1794054101911` ms 登记真实 `hostWrite`，同一次 SQLite 读事务在 `1794054101923` ms 看见等待选择的决定、空目标草稿及旧磁盘字节。首草稿修订为 `1794054102113`，比门控登记晚 202 ms。原生门控列出该文件及三个选择。见[在途请求](synthetic-model-2/held.json)、[放行](synthetic-model-2/release.json)、[时间线](synthetic-model-2/gate-timeline.jsonl)和 [AX 原始行](AX-TRANSCRIPT.txt)。
- 首次点击后门控仍开，草稿内容相同并出现新持久修订。后来实际登记第一条 `writeFirst`，最终复查产生第二条真实门控，磁盘仍为旧字节。记录证明了两个决议的顺序；本轮没有记录各次实时 Monaco 模型 token。第二条 `writeFirst` 于 `1794054221478` ms 登记，监督器交出于 `1794054221482` ms，`write` 实际 exit `0`。磁盘为 `WRITTEN_BY_DURIO\n`，Monaco 仍为 `z` 并显示“磁盘已改变”。真实批次基线与结果哈希分别为 `cdece965…` 和 `7019c903…`，另一份文件不变，模型收到工具结果并返回 `SYNTHETIC_GATED_WRITE_DONE`。见[后段 SQLite 原件](synthetic-model-2/post-write-readback.json)、[磁盘和草稿读回](observed-model-write/after-write.json)及[两次模型请求](synthetic-model-2/final.json)。
- 90 秒只读轮询在第二次用户选择之前结束，保留其真实 exit `1`。前段时间线有门控先于草稿的同库快照，最终结果来自后段单独只读事务和 App。四轮都由确切拥有的启动器退出后重置 marker，所有已观察的子进程均退出，合成服务正常 wait `0`。最后无模型端口、禁用 marker 与空环境拒绝 `64`。见[轮询首输出](synthetic-model-2/observe.stderr.txt)、[合成轮退出](observed-model-write/exit.json)和[全部释放原件](release-after-gui.json)。

[截图索引](screenshot-index.json)绑定八张原生 CUA JPEG 的实际字节、尺寸、观察时刻和 SHA。原始图像留在 CUA 执行记录中，Git 归档包含索引、[AX 原始行](AX-TRANSCRIPT.txt)和机器读回。51／73 保持 open，交给合流和受影响复审。
