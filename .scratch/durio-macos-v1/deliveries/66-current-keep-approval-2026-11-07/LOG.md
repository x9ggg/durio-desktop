# 66：用实际批准接管重试的服务

- 从协调者给定 INT `18bb585c3675909d077b2bc3c77c678d183f8ae1`、tree `e04d4009c3b5152189b2857aa63b88ec11188974` 建 fresh 独立分支 `codex/p1-repair66-current-keep-approval`。no-checkout 后用 sparse 规则与 `git read-tree -mu HEAD` 只物化产品、维护文档、票据、已裁定 66 决议与新交付路径；HEAD/tree/clean 复核通过。
- 阅读本仓库约定、GLOSSARY、相关 ADR、责任票 66／10、已裁定 `design-question.md`、协调简报及固定候选 Spec 第 2 项。沿用 implement-spec、ub-mode、tdd。确认 `AccessAction::Keep` 始终不被旧授权覆盖；A 的作业 INSERT 失败在修改实例归属之前，仍由 Run 监督；B 的审批已登记并生效时，实例扫描会先拿到 A。
- 只用 `clonefile(2)` 从 70 已核定私有树克隆依赖，保留相对符号链接并检查所有源链接不出树；比较 package manifests／pnpm 和 runtime 锁文件原字节。固定 Node、Codex、许可与字体按 runtime lock 校验通过。未复制 target 或历史大档案。
- 先只改真实宿主回归：经既有 `keep_answered` 两次答复真实审批，经窄 SQL INSERT 失败留在同 Run，然后移除触发器并核对 B 交接同一实例、PID 与 TCP。B 撤销后读取原实例请求停止的可见状态；如未请求，保存 PID/TCP 实际观测并由工作台停止清理，避免失败泄漏测试服务。待唯一窗口执行 RED 后改产品。
- 14:41 UTC 获唯一密集验证窗口。锁定 51 已有实际编译的监督器 alias `durio_supervisor-2d47de66d4db7c2b`（SHA `d46fa1b9571ef0d30100e0b9d2242f8888e6e429d57a8208c4af414d29502174`），平台／监督器／协议源码、manifest 和 Cargo 锁逐字节等价；74 的新协议对象未用作监督器。Cargo 实际为桌面用例在本树编译协议和平台，未用只因路径不同而重复构建的监督器。
- [单例业务 RED](checks/01-retry-revoke-red/receipt.json)：A 与 B 为独立 ToolCall 的审批；第一次触发实际 SQL 写失败，B 成功接管相同实例。撤销 B 确认 Applied 后仍无停止请求，PID 68763 活着，TCP 62829 仍可连接；随即由测试清理。首绑定尝试误把 51 的桌面日志也纳入，拒绝不同桌面来源；按实际用途筛出 51 的平台／监督器原始编译行后[绑定成功](checks/01-retry-revoke-red-platform-binding.json)，没有重跑。14:42:40 UTC 交回窗口，已确认相关 PID 和私有 TMPDIR 消失。
- 原因是实例身份在重试间相同，批准身份因 ToolCall 不同而不同。批准等待成功时返回该请求自己的 ID，经 `PreparedTool` 与已解析资源一起携带；Keep 用同一个派发入口向现有 `Terminals::hand_over` 传入该 ID，删除按实例回查及重复派发等待。仍由派发锁排序撤销、停止和作业交接；无协议、迁移或公共接口变化。
- 静态 dryer（0.8）无候选；crapper 未带覆盖的圈复杂度 3–8，最终按真实覆盖测量。mutator 自动定位的两处在未改动的资源筛选与到期计算；另准备将旧审批选择接回的窄手工变体，验证同一业务断言。
- 74 第一段 Host GREEN 释放窗口后，在原 pin 运行[后台作业 16 项 GREEN](checks/02-jobs-green/receipt.json)。通过回归、工作台保留、重复 Keep、拒绝／到期、Run 停止和 Gateway 丢失、作业进程组与失败收束，含真实 Pi。桌面编译和复用 Worker 见[实际绑定](checks/02-jobs-green-platform-binding.json)。以该桌面 SHA 导出 LLVM，改动五个函数 CRAP 最高 8.1。
- 将旧实例审批优先选择仅加回 `keep_approved`，其它输入不动，用同一 16 项测试执行。[变异比较](checks/03-retry-source-compare.json) KILLED：15 通过，只有目标回归失败；真实撤销 B 后 PID 24175 与 TCP 64142 仍活。保留 [raw](checks/03-retry-source-mutant/) 与实际产物绑定；`finally` 恢复字节并复核与 GREEN 一致。

## 接续至最新集成基线

- 把 3 份 WIP 和 51 份交付原件按 SHA、模式保存到 `/private/tmp/durio66-resume.ahgga6`。旧基线 `18bb585c` 是 `5dd165f2` 的祖先，后者对三个改动路径零差异。原样快进后回读一致，见[接续快照](checks/04-resume-inputs.json)。历史 RED、16 项 GREEN、KILLED 和 LLVM 均保留原始候选身份，未重复运行。
- 普通 hook 前核对固定 Node、Codex、许可与字体、依赖声明及 worktree 内依赖链接。使用独立 Cargo workspace wrapper 路径隔离该轮工作区产物。离线预构建监督器，按编译参数、实际文件 SHA 与源核对平台和协议依赖，见[链接记录](checks/04-bound-preflight-bindings.json)。当前两次普通 hook 皆使用既有合成上游和测试客户端私有 CA。
- [首次普通 hook](checks/05-product-hook.stderr.txt#L2296) 在 Desktop Rust 919 通过、21 ignored 后失败，未生成提交。既有重复 Keep 用例在 `Asking::output` 触发 `the call's output`，新撤销 B 回归通过。夹具的两个服务启动断言和重复 Keep 结果读取都会调用该方法。首轮没有调用栈和可归属的数据库，无法确认发生阶段及根因。静态核对表明 ToolCall 以 Run 与调用 ID 定位，dev_server 不经 ToolStep，Blob 先写、状态与引用同一核心库事务提交。未改等待条件或夹具。
- 对首轮同 SHA Desktop 与 Supervisor 仅执行[失败单例](checks/06-repeat-keep-spot.stdout.txt)，1/1 通过。首轮采用 libtest 默认并发，本机逻辑 CPU 10，未单独采集默认线程数。必需普通 hook 的第二轮显式设 `RUST_TEST_THREADS=6` 降低本机夹具竞争，并启用 `RUST_BACKTRACE=1`。两轮 staged tree 原字节一致。
- [第二轮普通 hook](checks/07-product-hook.stderr.txt) 通过协议、格式、类型、Clippy 与测试。Rust 1052 通过、0 失败、25 ignored，Desktop、Gateway 与脚本分别 412、48、131 通过，后台作业 16 项全部在内。产品提交 `1cfe57acb2f10c7d91661f3eadec89a7281e2d80`，父 `5dd165f25845ebce0b5655cfc04203e685e98bb6`，tree `903d358e295e6c386227d35d711cf7c2fbb239a6`。
- [回读](checks/07-product-hook-readback.json) 核实实际测试 binary 与正常 Supervisor alias 的 SHA、平台和协议链接来源。两者均来自本树，未出现旧 q1 测试壳账户路径。首读把无 `extra-filename` 的 rustdoc 测试命令也当作 rustc 编译，保留[首读错误](checks/07-product-hook-readback.stderr.txt)，纠正过滤后只读成功。
- [18:09:47 UTC 窗口释放](checks/08-window-release.json)。两轮普通 hook 的私有 TMPDIR 留有合成脚本夹具目录，`rmdir` 因目录非空退出，原目录保留。未发现相关编译或服务进程与目标句柄。当前票保持 open，等串行合入及受影响独立复审。
