# 票 64：自身会话枚举与剩余位点复核

- 2026-11-06：确认唯一工作树 `durio-p1-fix-64-session/Durio-desktop`，分支 `codex/p1-fix-64-session`，干净基线 `9cad3565b1cd4028cb279db9a361f3eb57559e14`。读取本树约定、父规格 47、票 64、领域与 Seatbelt ADR、共同简报及 sweep resume-12。采用 implement-spec、ub-mode、TDD；只做本票本地实现、检查与提交。
- 复用 sweep 已冻结的未变异真实 RED 与父→有限寿命子 session 阳性对照；不修改旧材料。新增独立只读公开 API 回归 `session_members.rs`，直接查询调用者 session，检查包含调用者且返回值全为正 PID；不运行旧 `session.rs` 的信号清理。
- 安全边界：枚举 mutant 的返回列表只用于断言；单进程信号 mutant 只对本轮创建、身份核实的有限寿命正 PID 子进程使用 TERM 并自然 wait。禁止任何枚举结果驱动清理、组信号、SIGKILL、危险 fork／无限忽略 TERM 夹具、GUI 与真实默认数据。

- 公开 API 新回归先以真实 EPERM 失败（`checks/own-session-red`），随后只在 libproc 返回边界过滤非正 PID；相同用例 GREEN。没有把权限错误改为空列表。
- 枚举首轮 11 点（9 个旧点及 2 个新 filter 点）均在只读独立探针执行。补全稳定 session 快照后，原满缓冲 `<=` 存活变异与错误排除 PID 1 的新变异被断言杀死。首次补测夹具错误假设 PID 1 的 BSD 身份可读，基线失败，未启动 mutant；该原始失败保留于 `enumeration-complete`，改为 ps 只读组号参考后 `enumeration-complete-2` 基线通过。
- 单 PID 5 点为 4 个真实断言失败、1 个 ESRCH 返回 true 存活。阳性只向身份连续核实的本轮 sleep2 子进程 TERM；拒绝对照在继承 deny signal 的独立测试子进程中操作自己的 sleep2 并自然 wait，保留 PermissionDenied。未对消失后可能复用的 PID 发信号来凑覆盖。
- 控制会话 6 点为 4 个真实失败、2 个存活；独立 PTY/null 标准输入证明 ioctl 使用 stdout，管道预先写入后关闭，所有 shell 只做有限的内建读／断言，正常 wait。未执行原 session.rs。
- 旧安全 14 点的 Platform trait、group.rs、supervisor lib、store terminals、PTY/存储测试源码与 1122a57c 逐字节一致（`reuse-safe14-source-audit.json`）。新 PID 过滤不经过纯 PTY、FakePlatform 或 SQLite 的旧 scope，因此复用该证据，不重复旧变异。
- 监督器EOF首轮夹具在边界失败路径忽略空帧，形成无限读空输出。首次终止预检因ps列计数不符而拒绝，没有发信号；修正核对后，对已确认本轮PID56260、启动时刻及worker cwd单PID TERM，监督器56262由已捕获后代链单PID TERM收回。原始运行归INVALID，后续补空帧断言并只重做265，实际失败；标准compare也KILLED。未调用组信号或KILL。
- 宿主首基线误用--lib，无此target，保留COMPILE_ERROR；第二次发现夹具fork后setpgrp尚未完成，保留首次实际失败；加入对已知子进程独立组身份的明确等待，第三次6/6PASS。
- 终端15点全部执行；第二个等待余量+→-初存活，增加有限假监督器（不产生Started/PID、无项目命令、8秒截止，Stop后2秒回报），公开restart标准比较KILLED。初始测试和后补测试的证据范围分开保存，不把Duration下溢当作这个边界的证明。
- 单PID权限标准比较首次因嵌套libtest同名输出形成ambiguous/INCOMPLETE，原输出及无效report保留；仅调整父测试的诊断呈现，另建signal-permission-2，标准KILLED。
- 最终旧49点：37实际测试失败、9存活、3E0609编译INVALID；两个新增正PID过滤点另有实际失败。风险抽样标准比较13个有效KILLED，另保留1个INCOMPLETE。读取每个失败的捕获段复核命中目标行为；3个编译错误与原信号无效记录均未当K。
- 运行6项公开平台测试的llvm-cov，PASS；保存LCOV。crapper改动函数list_pids为CC4、94.4%、CRAP4.0，相关session_members CRAP7.0。dryer阈值0.8仅剩两组未改既有重复；消除本轮控制会话夹具重复。
- 将四类最初夹具字节版本与旧回执输入SHA核对后归档；旧sweep五份回执15份原始产物哈希核对一致。记录完整源码恢复SHA、69次原始／标准运行及13个有效比较。仅保留ESRCH存活的实际安全缺口，不向未知或可能复用PID发信号。

- 正常本地提交 `dea92606a714015561c2ea230957da99335e366a` 经 pre-commit `pnpm check` PASS（Rust847 passed／0 failed／19 ignored），未绕过hook。暂存树与提交树同为 `a3436a3d01bc6ac211bfa77b89214bc7d665b3c6`，原始完整输出与SHA、开始结束时间均存入commit-binding。提交后逐文件比对当前源码、源码绑定与commit内容完全相同。
- 最终只读PPID1/cwd审计在本树及worker范围为0存活；没有清理信号。只补交门禁原始记录、源码／进程核对与归档清单，不重复已适用的检查；保留工作树供独立merger，未推送或合并主线。
