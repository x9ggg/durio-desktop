# 73 独立原生方案（待 root 核对，尚未 build／launch）

只复用 72-A 的 v3 短 ID 防护思路，重新复制源文件到独立快照后修改；不复用其 marker、包、环境或编译产物，不改 original6ff 等旧 harness。产品源码与测试壳差异、编译输入和产物分别绑定 hash，首失败原件保留。

- 固定新根 /private/tmp/d73q1；bundle Durio73.app；identifier app.durio.t73q1。不用短目录 symlink。
- Tauri HOME=/private/tmp/d73q1/home；data=/private/tmp/d73q1/home/Library/Application Support/app.durio.t73q1；cache=/private/tmp/d73q1/home/Library/Caches/app.durio.t73q1。
- 合成账户 home=/private/tmp/d73q1/account-home，预建其空 Library/Keychains。只在壳的 Platform::user_home 返回此路径；与 Tauri HOME 分离。保留产品实际 self_check，其所有禁区探针与 canonicalize 只落在新根的自建目录。
- 唯一 launcher 不接收路径覆盖；空环境也显式设上述 HOME。核对 enabled marker、固定 testMarker、data/cache/account-home 及 app/supervisor hash，逐级拒绝 symlink/非自有目录，失败不 exec。
- 壳在 Host::launch 前先对 Tauri 实际 data/cache 进行词法 allowlist，越界时不 stat/canonicalize/读外部路径；随后核对本新根、marker、账户 home 和 socket UTF-8 预算。实际 supervisor.sock/gateway.sock 路径分别 87/84 字节，均严格小于 104；多字节／过长路径先拒绝。
- NoCredentials 明确拒绝真实凭证库读写。初始 RED 环境模型未配置；后续需活动 Run 时仅由固定本地假上游与常量 synthetic credential 提供环境映射，不继承 shell 或用户模型环境，不访问真实模型。

## 执行顺序

1. root 核对方案及串行 Rust/GUI 窗口后，冻结当前尚无 native gate 的产品快照 source-red，独立构建测试壳。先证明 launcher/Host guards 拒绝错 data/cache、marker、symlink、hash、账户目录及 UTF-8 socket 超限；只在新建夹具目录中做失败对照。
2. 开始前保存受控区目录清单／源码与产物 hash；用控制器 subprocess 启动唯一 launcher，登记 exec 后同一 PID、父子树和 sidecar 身份。只在进程仍存活时用 CUA/AX 读取视图。
3. 原生首个 RED：同一实例有脏 Monaco 缓冲，Cmd-Q/menu/Dock 退出应先保持 App 打开并显示可取消请求；当前默认退出会直接结束，保留这一实际失败。终端/服务使用有自终止期限的合成命令，记录实际 PID/实例；控制器只 wait/reap，不在退出后调用会自动重开的 App 状态查询。
4. 产品完成后创建新的 source-green 冻结快照与独立编译输入/包 hash；旧 RED 快照与包留存。逐项验证红钮/Cmd-W 隐藏后 Dock 重开同 WebView/Run/terminal/job 身份与实际输出；menu/Cmd-Q/Dock 统一入口；取消前零 stop；逐文件 save/discard/cancel、最后 400 ms 编辑、在途 put/drop、新 revision、失败保内容；确认后实际停止与日志尾部；未决到期保持打开，只有二次“仍然退出”才结束；显式强杀后同区重开核对且不重放。
5. 每轮退出由控制器自然 wait/reap，并仅回读新合成区、已登记 PID/日志；保存后快照与对象/命令计数对照。最终禁用新 marker，空环境入口拒绝后不再查询 App。必要清理只针对本轮已核实拥有的对象，身份不明者保留未决，不凭目录/PID线索发信号。

所有既有 native 失败、knownoldinvalidrawhash2 与 harness 覆盖限制继续保留，不追认旧输入为新结果。此文件是执行方案，不是原生验收结论。
