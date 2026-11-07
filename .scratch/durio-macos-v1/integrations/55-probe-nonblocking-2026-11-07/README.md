# 55 隔离自检构造本地整合（2026-11-07）

`codex/p1-remaining` 从干净的 `3fc708e94a6f19516566f76c73602b1c5ac7b608` fast-forward 至 `ed8bf905aefbcd343fbc18e237dee000fb8695b1`，树为 `d984d1b864641b08bbffaa01fdd5c41e2d8707f5`。产品提交 `a6f4986d0ef2a99fdceef753463e8956690bba13` 的树 `9cca90fe843410ee424da664dfa6f031b442273c` 与两次普通钩子的暂存树一致。fast-forward 复用原提交，没有新的合并提交或 pre-commit 调用。[合入回执](ff.json) · [原始 stdout](ff.stdout.txt) · [原始 stderr](ff.stderr.txt)

## 独立核对

- 产品增量限于 `SupervisorHub::probe` 中的 Tokio bind／`into_std` 构造与对应测试。标准库 `accept()` 继续作用在同一 fd 上。BEFORE／AFTER 的 163 个源码输入仅有该构造链不同，4 份生成配置一致。复核当前产品 Git blob、实体字节与 mode，以及 INT 现有生成配置。历史测量实际 HEAD 为 `50ce3a7a82bf9bc20ee78633ac4b47346abaf9c8`，收据身份保留。[独立读回](source-audit.json) · [来源结果](../../deliveries/55-authorized-seatbelt-command/probe-nonblocking-20261107/README.md)
- 三个版本的两条精确用例均有独立原始输出。排队阳性在同一 fd 有已完成握手与 `POLLIN`，返回原 loopback 拒绝诊断。Seatbelt 阴性以合成主目录覆盖真实边界，验证 Workspace canary、应用数据区和主目录访问、loopback 拒绝及后续 Run 派发。两例均观察所属 Supervisor 退出、临时目录清空及接收任务结束。核对 4 个自有二进制和 24 个旧目标状态的来源副本 SHA，以及两份自有 profraw。[BEFORE](../../deliveries/55-authorized-seatbelt-command/probe-nonblocking-20261107/before-1/BEFORE-RESULT.json) · [AFTER](../../deliveries/55-authorized-seatbelt-command/probe-nonblocking-20261107/after-1/AFTER-RESULT.json) · [插桩覆盖率](../../deliveries/55-authorized-seatbelt-command/probe-nonblocking-20261107/coverage-1/RESULT.json) · [留存副本](../../deliveries/55-authorized-seatbelt-command/probe-nonblocking-20261107/retained-artifacts.json)
- 9 个 scoped CRAP 值均低于 10，`probe` 为 9.0128，最高 9.4261。dryer 0.8 无重复候选，真实 mutator scan 在 `probe` 的 205–242 行返回 0 位点。原 bool 位点历史为 `NOT_VALIDLY_MEASURED`，现归 retired，计 0 新 K。[CRAP](../../deliveries/55-authorized-seatbelt-command/probe-nonblocking-20261107/coverage-1/scoped-crapper-gate.json) · [静态质量](../../deliveries/55-authorized-seatbelt-command/probe-nonblocking-20261107/quality-static-1/RESULT.json) · [退休记录](../../deliveries/55-authorized-seatbelt-command/probe-nonblocking-20261107/old-point-retirement.json)
- 归档提交只新增指定子树 230 个文件，共 5,844,673 字节，全部 Git blob、实体 SHA 和 mode 与来源吻合。Git 以 `100644` 保存其中的 36 份 `0600` 原件，已将 INT checkout 副本的 POSIX 权限同步为 `0600`。[逐项核对](source-audit.json) · [权限读回](ff.json)

## 普通钩子

正常重试 Git 退出 0，Node Desktop 367、Gateway 48、脚本夹具 125 项均通过。Rust workspace 为 932 通过、0 失败、25 忽略，两项精确用例均在全量中通过。读回验证 167 个来源和配置输入及三份依赖元数据绑定，维护文档子步骤为 `SKIP`。私有准备的成功安装使用 `--offline --frozen-lockfile --ignore-scripts`，依赖门槛保持 `error`。前三次准备失败、verification cache 原样私有复制及重试守卫的枚举校验修正均有记录。[正常结果](../../deliveries/55-authorized-seatbelt-command/probe-nonblocking-20261107/full-hook-2/RESULT.json) · [普通钩子 stdout](../../deliveries/55-authorized-seatbelt-command/probe-nonblocking-20261107/full-hook-2/commit.stdout.txt) · [普通钩子 stderr](../../deliveries/55-authorized-seatbelt-command/probe-nonblocking-20261107/full-hook-2/commit.stderr.txt) · [私有准备](../../deliveries/55-authorized-seatbelt-command/probe-nonblocking-20261107/full-runtime-4/READY.json) · [守卫修正](../../deliveries/55-authorized-seatbelt-command/probe-nonblocking-20261107/full-hook-2/preflight-guard-correction.json)

首轮 `TMPDIR` 为 189 字节，Gateway Unix socket 监听出现 `EINVAL`。逐一核对三个自有 Node worker（14948、14951、14972）的身份和祖先，再各发一次 TERM，Git 退出 1。长短路径诊断使用 `--test-force-exit`，结论限于路径致因。普通重试只改为 26 字节私有 `TMPDIR`，同一暂存树自然收束，外部信号 0。[首轮失败](../../deliveries/55-authorized-seatbelt-command/probe-nonblocking-20261107/full-hook-1/commit.FAILED.json) · [逐 PID 审计](../../deliveries/55-authorized-seatbelt-command/probe-nonblocking-20261107/full-hook-1/reviewed-worker-term.json) · [诊断边界](../../deliveries/55-authorized-seatbelt-command/probe-nonblocking-20261107/hook-tmpdir-diagnosis/scope.json) · [正常重试进程](../../deliveries/55-authorized-seatbelt-command/probe-nonblocking-20261107/full-hook-2/process.json)

## 当前台账与合流

原 62 点台账为 34 个原位点有效 K、4 retired、19 Fx（61）、4 旧 compile INVALID 与 m11 历史 timeout。共享 helper 仍是 1 site／3 scopes K。55 保持本地 closed／completed。73／74 保持 partial/open。73 合流后用其 `wait_completion` 适配 `probe::finish`，保留资源收束先于业务断言的顺序。原生 Desktop 启动及 18 行接受留给阶段验收。47／76 正文和其余责任票沿用既有版本。[责任票 55](../../issues/55-authorized-seatbelt-command.md) · [合流说明](../../deliveries/55-authorized-seatbelt-command/probe-nonblocking-20261107/README.md#合流)

本轮执行文档检查与普通文档提交。Cargo、全量、原生及夹具结果复用上面的产品证据。旧工件留在来源工作树。 [文档检查](documents-check.json) · [文档提交](maintenance-commit.json) · [钩子 stdout](maintenance-commit.stdout.txt) · [钩子 stderr](maintenance-commit.stderr.txt)
