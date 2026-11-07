# 55 隔离自检的 listener 构造

`SupervisorHub::probe` 通过 Tokio 在 `127.0.0.1:0` 上构造 listener，随后立即 `into_std` 转移同一 socket，保留原 std `accept()` 与诊断。产品提交 `a6f4986d0ef2a99fdceef753463e8956690bba13`，验证树 `9cca90fe843410ee424da664dfa6f031b442273c`。

已排队连接用例在产品的同一个 fd 上完成真实 loopback 握手和 `poll(POLLIN)`，再断言原有诊断。真实 Supervisor／Seatbelt 用例验证 Workspace canary 可读写，应用数据区、合成主目录和 loopback 被拒，并保留自检通过后的 Run 派发断言。两例都观察自有 Supervisor 身份结束和临时目录移除，再关闭 Hub、等待接收任务结束。通道与日志任务的完整 Join 由 73 验证。 [BEFORE](before-1/README.md) · [AFTER](after-1/README.md)

## 验证

- 同两个真实精确用例在构造改动前后各通过一次。167 份实际输入中只有产品构造链变化，测试字节和有效编译配置一致。 [BEFORE 结果](before-1/BEFORE-RESULT.json) · [AFTER 结果](after-1/AFTER-RESULT.json)
- 两项 host-only instrumented 用例生成实际 LLVM 覆盖率。scoped crapper 的 9 行均低于 10，`probe` 为 9.0128，最高 9.4261。dryer 0.8 无候选，真实 mutator scan 在指定构造范围内为 0 位点。旧 bool 的历史状态保留为 `NOT_VALIDLY_MEASURED`，本次 retired，计 0 K。 [覆盖率](coverage-1/RESULT.json) · [静态质量](quality-static-1/RESULT.json) · [退休记录](old-point-retirement.json)
- 正常提交钩子 `pnpm check` 通过，Desktop 367、Gateway 48、脚本夹具 125，Rust workspace 932 通过／0 失败／25 忽略。提交树与首次暂存树完全一致，两项自检用例在全量中也通过。 [钩子结果](full-hook-2/RESULT.json) · [原始日志](full-hook-2/commit.stderr.txt)

## 首轮钩子失败与重试

首轮的私有 `TMPDIR` 长 189 字节，Gateway 夹具监听 Unix socket 时触发 `EINVAL`。同一 Gateway 用例仅切换至 26 字节路径便通过。两条诊断命令都带 `--test-force-exit`，只用于定位路径问题。首轮三个身份已核对的自有 worker 各收一次 `TERM`，Git 最终返回 1。正常重试仅缩短 `TMPDIR`，保留原暂存树、环境其余项和项目命令，退出码 0，额外信号 0。 [首轮原始日志](full-hook-1/commit.stderr.txt) · [信号记录](full-hook-1/reviewed-worker-term.json) · [诊断边界](hook-tmpdir-diagnosis/scope.json) · [重试来源绑定](full-hook-2/process.json)

私有运行时准备前三次失败、重试守卫的枚举校验修正均保留。真正执行钩子所用的 Node、pnpm 与依赖元数据已绑定，三份依赖元数据前后相同。普通 Cargo 刷新共享 3dc 的 binary、.d 和三个 fingerprint；旧 ordinary/COV 工件及 BEFORE／AFTER 的已核验副本留在本工作树。 [私有运行时](full-runtime-4/READY.json) · [守卫修正](full-hook-2/preflight-guard-correction.json) · [本地工件](retained-artifacts.json)

## 合流

73 将 `SupervisorHub.accept` 改为 `Mutex<Option<JoinHandle>>` 并提供 `wait_completion`。合流时让 `probe::finish` 在 `Hub.close` 后复用该完成接口，保留现有资源与业务断言的顺序。交付范围是本地技术验证，原生 Desktop 启动留在阶段验收。 [执行记录](LOG.md) · [Rust 窗口交回](full-hook-2/RUST-RELEASE.json)

固定版本的第一方依据位于基线档案 `.scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1/checks/55-remaining-prep-20261107/`。Tokio 1.54.1／Mio 1.2.4 的构造设置 nonblocking，`into_std` 转移同一 fd 并保持该模式。
