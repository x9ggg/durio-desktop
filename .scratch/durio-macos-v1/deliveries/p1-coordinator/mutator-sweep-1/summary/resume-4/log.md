# Rust mutator sweep 续跑4

- 责任worktree：/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop；唯一写者；分支codex/p1-mutator-sweep。
- 产品候选固定1d17fb81；当前HEAD83deba97是证据提交，产品路径无改动。此前冻结70c82114、f94cb3d2、83deba97均已发协调者；首批已合入a0b5bd0e。
- 活动批次：checks/resume4-54/mutator-toolchain.txt（toolchain.rs票54的30点），执行session21462。共享target/mutator-target，timeout-factor60、单worker，CARGO_INCREMENTAL=0；逐PID TERM监督器，不使用旧cap/cap2。
- 测试范围toolchain:: store::，显式skip seed_及a_hung_login_shell_whose_children_keep_forking_leaves_nothing_behind（忽略TERM的fork风暴）；后者位置toolchain/tests.rs:559，已通知协调者。
- 54已完成store/toolchain.rs9点：8个真实测试失败+1个既有错误列号等价；canonical3/3 KILLED，恢复155 tests PASS，冻结83deba97。仍未跑macos.rs的5点。
- 50/51全部14个存活、52十个存活、58六个存活及四个历史超时、62/63 review.rs七个存活，均已交协调者分派，不重复其已接管项。62/63其他文件仍未测。
- 第4批完成后用scripts/analyse-resume2.py生成完整投影；对实际TEST_FAILED首/中/尾做canonical抽样，避免把编译、超时、零命中或环境失败算作杀死。manual-safe-resume3.py可用；参数需额外skip migrating_child_process和marker_update_child_process，expected155，避免把默认ignored helper列作必过。
- 恢复后同范围检查、重读raw哈希/compare、盘点本树cwd或可执行路径的PPID1；只按证明身份的单PID TERM，若TERM不足保留现场报告。七个遗留durio-probe.sh不动。无KILL、组信号或pkill清理授权。
- 不修改旧冻结文件，manifest1/2/3应保持哈希不变。最新真实hook输出在/private/tmp/durio-p1-sweep-freeze-resume3-commit.txt，下一增量补存到checks。归档doc检查SKIP，不跑无关pnpm check；commit只含本交付目录，不加冒名共同作者，不推送。
- 协调者刚回收旧无.git测量副本的闲置Cargo缓存，磁盘约10GiB；每新批次仍守5GiB前置门槛，不删本树mutator-target或原始材料。
- 后续缺口主要53 baseline/write_lease、54余项、55/56、run_manager归属行、61/64及62/63余文件；68当前74个可变异点已有b2完整记录，唯一存活为错误列号（非数据读列）。
- 不启动默认宿主/原生应用，不访问默认数据区、真实模型/Keychain/签名/TCC；已核对store startup子夹具强制使用DURIO_TEST_*临时路径，缺参不会回退默认。
- toolchain.rs30点完整结束1059s：28实际失败、2S；163/463/642三点canonical均KILLED；恢复155 PASS；31 raw与3 compare重读一致。
- 与原81edd161报告同文行核对旧163/390均KILLED；不同候选/范围，不追认旧失败原因。
