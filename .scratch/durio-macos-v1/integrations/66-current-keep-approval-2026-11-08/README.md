# 66 重试 Keep 批准修复整合（2026-11-08）

重试接管使用本次 ToolCall 获批的 ID，随解析后的资源进入现有派发边界。第一次作业登记失败后，原服务仍由来源 Run 监督。第二次真实批准接管同一实例后，撤销该批准会停止该作业。[票 66](../../issues/66-background-job-handoff.md)保持 open，待受影响独立复审。

## 固定来源

- INT 基点 `5dd165f25845ebce0b5655cfc04203e685e98bb6`，tree `4e625034a353dc9e36f115931cf36d0dcf101514`，分支 `codex/p1-remaining`。
- 产品 `1cfe57acb2f10c7d91661f3eadec89a7281e2d80`，tree `903d358e295e6c386227d35d711cf7c2fbb239a6`，直接父提交为该 INT 基点。来源 `codex/p1-repair66-current-keep-approval` 的干净 tip `63cd55a56b321e2e5edddf9be60939647f5d225a`，tree `b91436ab2b445cf600173a94bbe286cd3ce57d2d`，直接父提交为产品，仅新增 75 份交付档案。
- 独立 sparse 树逐项核对 3 个产品路径及 75 份交付原件的字节和 Git 执行位。文档提交走普通 pre-commit 的暂存文档检查，交付索引与本报告按归档口径另核对相对链接。INT 以 `--ff-only` 推进，产品及来源档案沿用原提交。

## 证据与适用范围

- 历史定向回执固定在 `18bb585c`。核对 3 份回执与 9 份计划／stdout／stderr，每次运行的 280 个输入前后相同。业务 RED 经两次审批及一次真实 SQL 写入失败，撤销 B 后没有停止请求，原 PID 仍活、TCP 仍可连接。修复后 16 项作业用例 GREEN。恢复旧批准选择的窄变体只改 `services.rs`，同 16 项中仅目标回归失败并再次观察到 PID／TCP 存活，判为 KILLED。[RED](../../deliveries/66-current-keep-approval-2026-11-07/checks/01-retry-revoke-red/receipt.json) · [GREEN](../../deliveries/66-current-keep-approval-2026-11-07/checks/02-jobs-green/receipt.json) · [KILLED](../../deliveries/66-current-keep-approval-2026-11-07/checks/03-retry-source-compare.json)
- 最终产品首轮普通 hook 使用默认 libtest 并发，Desktop Rust 919 通过、1 失败、21 ignored。新回归通过，既有重复 Keep 用例从 `Asking::output` 报 `the call's output`。首次运行缺少可定位调用点的栈和数据库，失败发生于哪次输出读取及根因待定。同一 Desktop 与 Supervisor 产物单例 1/1 通过，两轮 hook 暂存 tree 相同。[首轮原始输出](../../deliveries/66-current-keep-approval-2026-11-07/checks/05-product-hook.stderr.txt#L2296) · [同产物单例](../../deliveries/66-current-keep-approval-2026-11-07/checks/06-repeat-keep-spot.stdout.txt)
- 第二轮普通 hook 使用 `RUST_TEST_THREADS=6`，通过协议、格式、类型、Clippy 及测试。Rust 1052 通过、0 失败、25 ignored，16 个作业用例均在内。Desktop／Gateway／脚本分别 412／48／131 通过。原始计数、测试二进制与 Supervisor 的编译来源及 SHA 见回读，私有临时目录保留，窗口已释放。整合只新增文档，复用以上产品运行结果。[普通 hook 回读](../../deliveries/66-current-keep-approval-2026-11-07/checks/07-product-hook-readback.json) · [窗口释放](../../deliveries/66-current-keep-approval-2026-11-07/checks/08-window-release.json) · [来源日志](../../deliveries/66-current-keep-approval-2026-11-07/LOG.md)
