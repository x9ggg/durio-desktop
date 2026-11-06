# 票 72 续做验证记录（2026-11-06）

## Gateway 原卡住变异的补查

保留旧 `checks/mutator-rust-gateway.txt`：其中 1 个 26 分钟卡住、经人为结束才标 KILLED 的结果仍无效。旧记录没有对应变异身份，不能反推是哪一个，更不能用这次补查追认旧强停。历史原始进程记录只说明当时 `gateway::tests` 测试二进制卡住，未保存单点映射。

新 `checks/mutator-rust-gateway-recheck-1.txt` 对原来的同 12 个点全部重跑（`--mutate-all --no-coverage --verbose`）。口径为共享 `CARGO_TARGET_DIR=<本 worktree>/target`、`--timeout-factor 60`、`--max-workers 1`；使用已有共享缓存，不为每个副本冷编译。命令用 8 个精确目标覆盖这些失效方式：窗口边界、重启上限与退避、发布 revision、从未连接不重启、连上后以新实例重启、退避中退出、运行时缺失。原始输出逐点列出变异与测试命令。

全部 12 个变异自然结束，没有人工 TERM／KILL、超时或 runner 错误；11 KILLED、1 SURVIVED。存活仍为 `gateway.rs:397` 日志等待 1 s→0 s（既有代码搬移，测试未观察日志写完时机）。这轮用例范围比旧全体 `gateway::tests` 更窄，不声称已定位旧全套卡住的根因，也没有修改产品代码来掩盖卡住。

为避免只依赖 mutator 的标签，手工复核 `:220 connected_once=false→true`：在仅测试源副本中施加相同变异，基线 `checks/gateway-220-continued-baseline` PASS；变异 `gateway-220-continued-mutant` 为真实 `TEST_FAILED`，同一用例的捕获输出显示从未握手的 exit 7 被错误发布为 Restarting，断言期望的首次失败状态不再成立。`checks/gateway-220-continued-compare-2.json` 为 KILLED。首次 compare 选了该用例更晚一条断言的文案，而实际先在状态断言失败，因此 `gateway-220-continued-compare.json` 是 INVALID，原样保留。恢复副本源码并逐字节核对与产品原文件相同后，`gateway-220-continued-restored` PASS。产品源码从未施加变异。

先前 m1–m7 的有效手工变异结果继续保留；本轮没有重复覆盖仍有效的确定性检查。`checks/continued-orphan-audit.json` 对本 worktree 及其工作副本按 PPID=1／cwd 核查，没有归属本树的孤儿，不需要发信号。

## 检查与验收边界

- 新实验脚本／守卫：`checks/native-launcher-continued-check` PASS，`checks/native-guard-continued-green` 3/3 PASS。首次编写与运行即通过，未保存 RED，不当作产品 TDD RED→GREEN 证据。
- 原生实际观察：详见 [native-1/README.md](native-1/README.md)，其中单独披露非预期默认数据区迁移 [incident.md](native-1/incident.md)；该事件不计验收通过，不自行恢复或再次读取真实库。
- 暂存差异检查：受维护文档无空白错误；全体归档差异报告 7 处原始检查 stdout 的末尾空行，保留原字节，不为消除样式提示改写检查证据。
- 无产品实现、迁移、协议或共享接口变化；不重跑既有全量 `pnpm check`。此前产品提交 `133309bc` 的确定性结果仍适用。本轮提交只运行文档检查；hook 原输出另存 `checks/pre-commit-continued-evidence.txt`。
- 原生证明的对象为增加了 acquisition 前路径守卫与专属 identifier 的 debug Tauri 壳。真实 Tier A／签名／Keychain／TCC／真实模型验收仍属于后续 74／76 的固定候选与逐项授权范围。
- 身份不明的解除入口仍待裁定，票 72 保持 open；本轮不替用户决定或实现任何解除行为。

## 行动记录

1. 核对 HEAD／工作树与票据、简报和技能；保留既有实现及全部历史失败。
2. 构建 debug 页面／宿主；裸 binary 无法被 UI 工具识别后创建本地 bundle。首次 bundle 缺监督器；退出后 UI 观察自动重开并丢失隔离环境，产生已披露事故。
3. 立即停止 GUI，通知协调者；只核对并收束已知自身进程，不读真实库。归档已知／未知影响。
4. 在产品源之外构建专属测试壳；补 launcher／Tauri data+cache 守卫负例，验证空环境入口。只有该安全结构通过后才续 GUI。
5. 经原生产品入口登记工具链、受理合成 Run，记录实际命令 PID 与持久进程身份；仅对已再次核对的自身 app 做三次 SIGKILL／重开。
6. 对照旧有效规则快照与较新失效事实，在新派发点观察审批阻止；核对旧审批失效与明确继续的新 Run。正常退出，禁用 marker，保存截图／AX／隔离库和 hash；假上游退出，释放 GUI 锁。
7. 对原 12 个 Gateway 变异逐点重新执行，手工抽样以真实失败诊断复核；保留首次无效比较，恢复并检查源码。
8. 按 cwd 核查本树孤儿，结果为空；整理本票文档与原始证据，运行文档检查后作纯本地记录提交。
