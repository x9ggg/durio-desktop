# 64：自身会话枚举修复与余 49 位点复核

唯一工作树 `/Users/nineofour/.codex/worktrees/durio-p1-fix-64-session/Durio-desktop`，分支 `codex/p1-fix-64-session`，基线 `9cad3565b1cd4028cb279db9a361f3eb57559e14`。实施者 Codex fresh `fix64_session`。本地代码、检查和提交；未推送、未写 GitHub。64 保持 open，前置 59 仍 open；整票收口由协调者负责。

## 变更与公开回归

产品改动仅为 `crates/platform/src/macos.rs::list_pids`：libproc 的实际写入前缀截取完后，先过滤非正 `pid_t`，再转为 `u32`。PID 0 具有特殊调用者／进程组语义，不能作为普通进程身份交给后续接口；合法 PID 1 仍保留。其余身份查询失败继续返回错误，没有把 EPERM 改为空列表或已收束。

新公开 API 回归 `the_callers_session_lists_the_caller_as_a_positive_process` 在原代码下真实失败：PermissionDenied／EPERM（[RED](checks/own-session-red/receipt.json)），最小修复后相同命令通过（[GREEN](checks/own-session-green/receipt.json)）。另钉住不存在组为空及 PID 1 保留。旧 sweep 的五份回执、15 份原始产物逐字节核对通过，见 [reused-red-artifact-verification.json](checks/reused-red-artifact-verification.json)。原四份失败及父→有限寿命子 session 阳性对照均按原字节保留。

新增安全覆盖按现有真实入口展开：

- `session_members.rs`／只读独立探针：调用者、已知独立子 session、全部可读稳定 session、缺失组及 PID 1；返回列表只参与断言。
- `session_control.rs`：子进程自己的 stdout PTY、null stdin、FD 3 跨 exec；所有 shell 只做有输入 EOF 的内建读／断言并自然 wait，不发信号。
- `signal_process.rs`：只向本轮创建、连续核实 PID／启动微秒身份的 sleep2 子进程 TERM；拒绝对照在独立 deny-signal 测试进程中操作它自己的有限子进程并自然 wait。
- 宿主 `terminal::tests::finite_*`：临时 SQLite／Workspace、真实监督器与 Seatbelt、`read -t 2` 有界命令；一个 fork 作业 sleep2 自行结束。该 scope 关闭旧 `Fx` 的 KILL 兜底，不依据成员枚举清理。
- 监督器 `finite_interactive_*`：真实字节流、两次输入、EOF 与边界失败；失败收尾仅 TERM 本测试启动且身份仍相同的监督器正 PID。
- 重启晚到结果：有限假监督器只经真实控制协议回报，Stop 后两秒回报合成退出帧，8 秒硬期限；不报 Started、不伪造 PID、不执行项目命令。自检仍委派真实监督器。公开 `restart` 在原等待预算内成功，缩短余量变异提前拒绝，标准 compare KILLED。

## 49 个旧位点与新增逻辑

逐行来源、原归属序号、精确 diff、实际失败用例、原始输出 SHA 和历史无效记录均在 [site-matrix.json](checks/site-matrix.json)。判定读取逐次原始输出，不用 mutator 的累计 KILLED 标签替代有效性。

| 范围 | 位点 | 实际测试失败 | 存活 | 编译 INVALID |
| --- | ---: | ---: | ---: | ---: |
| 宿主 terminal.rs | 15 | 14 | 1 | 0 |
| macos.rs 枚举／单进程信号／控制终端 | 20 | 13 | 7 | 0 |
| interactive.rs | 13 | 9 | 1 | 3 |
| supervisor main collect | 1 | 1 | 0 | 0 |
| 合计 | 49 | 37 | 9 | 3 |

新增 `pid > 0` 的两个静态位点另计：放进 PID 0 与错误排除 PID 1 均实际失败，不混进旧 49 分母。

37 个实际失败里，`terminal.rs:253` 第一个 `+→-` 是 Duration 下溢 panic，明确不是语义断言。第二个 `+→-` 初测存活，新增晚到结果回归后由公开 restart 拒绝结果杀死，未拿下溢替代这个边界。

9 个存活的限定说明：

| 位点 | 说明 |
| --- | --- |
| `macos.rs:143 0→1` | PROC_ALL 枚举参数在本机六个只读对照中没有改变列表；保留原存活，不扩大为所有内核行为的证明。 |
| `macos.rs:401 0→1` | 完整写入前缀截取后才消费，初始化值不进入结果。 |
| `macos.rs:402 *→/` | 改变缓冲增长次数；最终仍以实际写入长度取前缀，当前契约下结果相同。 |
| `macos.rs:409 /→*` | 未截掉的尾部全为初始 0，随后正 PID 过滤移除；没有把这项等价解释用于原始未过滤实现。 |
| `macos.rs:178 false→true` | **保留缺口**：只向身份核实的活子进程发 TERM 的 scope 不命中 ESRCH；未向已回收、可能被复用的 PID 发信号来凑覆盖。不是等价结论。 |
| `macos.rs:538 0→1` | 不取控制终端时，0／1 都经 `syscall` 作为非负成功处理。 |
| `macos.rs:541 ioctl 参数 0→1` | 独立新 PTY／新 session 的两条路径观察相同；未声称覆盖其他终端所有权条件。 |
| `interactive.rs:264 0→1` | 只发送成功读取的前缀，缓冲初始化不成为输出。 |
| `terminal.rs:718 true→false` | 当前消费者忽略 watch Closed 的错误；发送后随即关闭、记录已先落库，两种值均唤醒并重读记录。保留源头与消费者推导，不声称自定义阻塞 Notify 的全域等价。 |

三个编译 INVALID 是 `Interactives.0→.1`，均为 E0609，不是测试杀死。所有原始输出保留。

## 标准比较、指标与复用

[canonical-summary.json](checks/canonical-summary.json) 有 13 个有效 KILLED，分别覆盖 PID 0、空列表／权限错误、稳定成员完整性、单 PID 投递、FD 3／stdout 终端、边界失败、EOF、管道尺寸、session 未决与重启晚到结果。另保留一次 INCOMPLETE 标准比较；修正夹具输出后另建目录重做，没有覆盖旧记录。

mutator 使用共享本树暖 `target`、`CARGO_INCREMENTAL=0`、`--no-coverage --mutate-all --timeout-factor 60 --max-workers 1`；预算 `min(max(60×baseline,180s),900s)`。命令监督器仅按本次捕获的后代链、启动时刻逐 PID TERM；没有组信号或 KILL 清理。标准 evidence 自身超时置最大值，由相同单 PID 监督器负责预算；超时、编译、信号和零命中均不算有效 K。每次恢复原字节并 touch，恢复 SHA 与 [最终源码绑定](checks/final-source-bindings.json) 留存。

- [覆盖率回执](checks/coverage/receipt.json)：6 个公开平台测试通过，未执行旧 session／process_group／真实 Keychain 夹具；[LCOV](checks/coverage.lcov.info) 对应本次输入。
- [crapper](checks/crapper-final.txt)：改动函数 `list_pids` CC 4、94.4%、CRAP 4.0；相关 `session_members` 100%、CRAP 7.0。
- [dryer ≥0.8](checks/dryer-final.txt)：仅两组未修改的监督器既有重复；新控制会话测试的重复已消除。
- 旧安全 14 点复用 resume-10／11；Platform trait、group、supervisor lib、store terminals 和相关旧测试逐字节一致，见 [复用审计](checks/reuse-safe14-source-audit.json)。新过滤不经过这些纯 PTY、FakePlatform／SQLite scope；没有机械重跑旧变异。

## 首次失败与无效记录

- 真正产品 RED 是调用者 session 的 EPERM；原 raw 与回执保留。
- `enumeration-complete` 的基线误设 PID 1 BSD 身份可读，未开始 mutant；改用 ps 的只读组号对照，另存 `enumeration-complete-2`。
- EOF 首次变异使边界失败夹具忽略空帧，测试无法结束。先核对本轮 test PID／启动时刻／cwd，单 PID TERM；监督器由已记录后代链单 PID TERM 收回。原工具标签 KILLED 在矩阵中纠正为 INVALID，干预记录在 [relay-first-invalid-intervention.json](checks/relay-first-invalid-intervention.json)。补空帧断言后重做为实际失败及标准 KILLED。
- `host-finite-baseline` 错选不存在的 `--lib`，COMPILE_ERROR；`-2` 捕获 fork 子进程尚未完成 setpgrp 的夹具竞态，加入明确等待组身份后 `-3` 六项通过。这两次不算产品失败或有效基线。
- 单 PID 权限标准比较首轮因嵌套 libtest 同名输出成为 ambiguous／INCOMPLETE；原输出完整保留于 `canonical/signal/permission-is-not-absence`。夹具改为向外传一行实际拒绝诊断后，`canonical/signal-permission-2` 基线及比较有效。
- 最初 own-session、控制会话、信号、宿主与监督器夹具的字节版本均保存在 `checks/*first.fixture.rs`，核对相应原回执的输入 SHA 后才归档。

## 提交门禁与范围

代码提交 `dea92606a714015561c2ea230957da99335e366a` 的正常 pre-commit `pnpm check` PASS；Rust 汇总 847 passed、0 failed、19 ignored（ignored 不算通过）。暂存树与提交树同为 `a3436a3d01bc6ac211bfa77b89214bc7d665b3c6`，见 [commit-binding.json](checks/commit-binding.json) 和 [原始完整输出](checks/pre-commit-code.txt)。[提交源码核对](checks/commit-source-match.json) 确认全部受影响源码与该提交一致；后续仅补交归档与记录，复用这次确定性门禁，不重复全量检查。

[最终只读进程审计](checks/final-process-audit.json) 未发现本树或其 worker 路径下存活的 PPID 1 进程，没有发清理信号。完整归档的 [SHA 清单](checks/bundle-manifest.json) 可由 `scripts/verify-bundle.py` 复核。

没有迁移、协议类型或共享接口变更。未运行原生 GUI、真实模型、真实 Keychain、签名或 TCC 操作，未访问默认宿主数据，未处理遗留 durio-probe 或其他进程。当前明确剩余的是 ESRCH 分支安全覆盖与上述限定存活范围；本次不宣称整票或 P1 通过。
