# 原生补验方案

复用 [73 q3 的 guard 思路](/Users/nineofour/.codex/worktrees/durio-p1-73-window-quit/Durio-desktop/.scratch/durio-macos-v1/deliveries/73-window-and-quit/metrics-native-1/)，不复用它的包、启用 marker、数据、凭证替身、运行进程或观测结论。[实际新候选](native/built-binding.json)、[源与壳差异](native/source-binding.json)、[锁定 Node／Pi](native/runtime-binding.json)已绑定，未启动构建产物。真实 GUI 操作仅在 root 核对该候选并给定窗口后运行。Node/Rust 测试的外部 Monaco 与 Tauri IPC 替身不计入原生验收。

- 新固定根 `/private/tmp/d51q1`；包 `/private/tmp/d51q1/Durio51Review.app`、identifier `app.durio.t51q1`。由短路径确保实际 supervisor.sock/gateway.sock 都 <104 UTF-8 字节，不借 symlink 缩短。固定 Tauri HOME `/private/tmp/d51q1/home`，实测数据和 cache 分别是 `home/Library/Application Support/app.durio.t51q1` 和 `home/Library/Caches/app.durio.t51q1`。固定合成账户目录 `/private/tmp/d51q1/account-home`，预建它自己的空 `Library/Keychains`。Workspace 在该测试根的 `workspace/`，放两个可辨别文本文件。
- Launcher 拒绝一切路径覆盖、未启用 marker、symlink 路径段、错误 uid/权限、App／worker hash 不符。以固定白名单环境启动，不继承模型或凭证变量；Host 启动前按 Tauri 返回值核对词法路径白名单，再核对自建根、账户与 socket 预算。先证明失败对照不 stat/canonicalize 外部路径、不进入 Host。测试壳明确 NoCredentials（所有真实凭证 API 拒绝）；第一轮模型不配置。第二轮若获 root 合成配置窗口，只映射本机本轮受控 HTTPS 端口与常量 synthetic credential；由本轮受控上游回执确定端口后写入 marker，证书须是固定根内的自有常规文件；不用信任库、不签名、不改 TCC。
- 控制器只启动该 launcher；核验实际 exec 的 PID、启动时刻、bundle path 及 child 进程树。只在已核实例活着时用 CUA/AX 操作；退出后不用会自动重开的查询入口。读库只读，指向新 guard 根内明确文件；不搜默认开发目录。候选物化、壳与失败对照入口是 [native/prepare.py](native/prepare.py)、[native/build.py](native/build.py)；它们不启动 App。
- 实际 Monaco 输入 A，等待新隔离 core.db 回读草稿 A。用真实 Cmd-Q 进入 Review，选择“不保存”，确认草稿 A 尚在、磁盘仍为原内容。先用 Cancel 返回，不输入任何字节；明确记录选择后和取消后原草稿存在。对自有 App 以已核 PID/启动时刻/实际路径做一次强退、wait/reap，按同一 guard/launcher 重开，验证恢复标签内容与原磁盘版本，并核对异常退出（普通 PID 或无同次 SQLite proof 的 `prepared-quit` 都是异常）。若无法把“取消→强退”控制在 400 ms 内，此次只证明取消前材料仍在与重开恢复，不声称覆盖最短窗口（该窗口另由冻结时钟及真实 CoreStore SIGKILL 回归覆盖）。
- 再选“不保存”，正常确认退出，核对只删除明确选择的草稿、没有 Workspace 写入、实际自然 exit。M38 中正常退出应由实际重开判定；非空 `prepared-quit:<pid>:<id>` 只有与核心库同次 `quit_completion` 一致才等价于已清空。Pending／force 沿用 73-A；真实 Rust 覆盖 COMMIT 失败且标记无法重写仍异常、显式 force 仍结束且保留未成功丢弃的草稿。
- 若 root 给合成模型窗口：真实 Pi 已在途且受控释放一个待覆盖文件的写入，在记录时刻输入新 dirty 编辑，看到门控前读取磁盘未变；选“让 durio 先写”后核对新磁盘内容与保留的 dirty 模型。只在观测证实门控时还没有该草稿时算作原生 pre-debounce 回归；单次体验若未命中该时序，明确为有限观察。停止所有已登记合成工作，正常 quit 后禁用 marker；空环境 launcher 验证被拒。仅处理本轮确切拥有的对象。

以上是历史 q1 方案和未启动候选，保留其所有输入和构建对照。真实原生操作改用 [q2 入口](native-q2/OBSERVE.md)：`/private/tmp/d51q2/Durio51ReviewQ2.app`，`app.durio.t51q2`，对应最终产品 `51298c75…`。壳独立重命名 Host、平台和依赖该平台的 Supervisor library Cargo 包；仍在包内放普通产品 hook 已核对的 `durio-supervisor` 可执行文件。构建分 guard 与打包，任一步遇共享空间守卫就先保留已经完成的原件，后续只接续必要阶段。真实 GUI 仍须协调者在核对最终绑定后安排。

实际结果见 [q2 原生观察](native-q2/OBSERVED.md)。复用通过的 guard 与实际 51 hook 监督器，未重新打包 q1。合成 TLS 仅配置信任本轮证书的客户端，未写系统信任设置。候选和回环夹具均已结束，marker 已恢复 disabled。
