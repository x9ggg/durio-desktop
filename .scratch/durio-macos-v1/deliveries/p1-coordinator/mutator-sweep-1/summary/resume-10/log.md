# Rust mutator sweep 续跑10

- 第九批06a6cc0e已冻结，Git blob回读92份清单文件一致，产品仍1122a57c。当前任务继续安全独立范围；不改产品／tracker、不推送。
- 64先选择macos.rs的open_terminal、syscall、window_size共9点，只用既有platform --test terminal两个测试。已读完整测试：只创建PTY与pipe、核对FD_CLOEXEC、ioctl尺寸／像素字段与非TTY拒绝；不启动shell或子进程，没有会话枚举、信号或清理动作。
- macos.rs整文件在59修复后变化，未套用旧行号。按函数、原行文本、变异描述和同描述序号精确映射旧9点，3个目标函数body与1d17fb81逐字一致，保存新行与body SHA到attrib-1122a57c-platform-pty.json；其它platform位点不在此表。
- 新Rust batch启用已smoke验证的compile-budget wrapper，明确MS_MIN_LIMIT=180与理由，实际截止min(max(60×baseline,180s),900s)，逐次记录requested timeout/actual limit/minimum/reason。保留原算法no-coverage/mutate-all/max-workers1，共享target与CARGO_INCREMENTAL=0。
- 本次shell及子进程RLIMIT_CORE=0，实值在checks/resume10-64/limits.json。任何原生信号／崩溃继续按INVALID，不追认KILLED。每次开始前通过5GiB磁盘门槛；旧原始材料不删除。
- 九点34秒完成：4次具体失败，5个openpty出参初值存活按成功覆写／错误提前返回判为等价；不据此重开功能票。新基线2/2通过，10份raw成对完整，0无效、信号或TERM。
- 只取555 <→<=一个代表性canonical，KILLED并重比一致；没有重复5个等价S或逐K取样。恢复2/2预期测试PASS，产品路径diff为空；旧9批2211份清单文件未变。
- 新预算字段实读minimum=180；本批请求277.986秒高于下限，实际同为277.986秒，符合公式；未将配置下限冒充实际截止。
- 静态回读确认group.rs的stopped_within仍保留，仅函数行107→121、旧64条件112→126；不因全文件大diff推断删除或通过。它不在本PTY范围，后续优先审查其合成Platform测试，避免真实组信号。
- 冻结前653个PPID1 cwd可读，本树cwd/可执行文件均0，无信号动作；docs:check为SKIP（归档excluded），原始输出按原字节保留，手写summary/scripts单独检查。
