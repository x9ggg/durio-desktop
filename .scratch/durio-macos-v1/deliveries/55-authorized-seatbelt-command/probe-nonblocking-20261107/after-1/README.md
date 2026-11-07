# 55 probe AFTER：最小构造改动保持行为

状态：`AFTER_BOTH_PASS_BEHAVIOR_PRESERVED`。root 独立核对 BEFORE 后授权本窗口；已只把 listener 构造改为 Tokio 1.54.1 `bind.await → into_std`，立即得到 std listener，保留原错误上下文、port、真实边界命令、同 fd 所有权和原 std 单次立即 accept。没有新产品 deadline 或策略变化。

[product-only.diff](product-only.diff) 与 [source-frozen.json](source-frozen.json) 证明：相比 BEFORE 的 163 项源码输入，仅 `supervisor.rs` 的批准构造链改变；原测试字节未变。4 份构建生成 schema 不变，项目证据实际核对的 167 项输入各自前后稳定。BEFORE 源文件、测试文件和两个二进制自有副本均保留原字节。

- 重编采用与 BEFORE 完全相同的 Cargo argv、普通配置和环境，只有 desktop 需要正常重编；fresh=false、19.17s、exit 0、signal null、无额外信号。仍是普通 unit `259892bbead69c5d`，没有改 flags 凑旧 `3dc`。
- AFTER 自有 desktop binary SHA-256：`8593d2a42e1d28e38b2752e321914a6576f1cbdab35df4a6b0f491830cfcd106`。实际 compiler-artifact／.d 指向本工作树源码；自有 regular APFS 副本和来源见 [binary-binding.json](binary-binding.json)。
- Supervisor 源码与依赖未变，复用 BEFORE 已绑定的真实副本，SHA-256 `808319956a1efc15d7f803c1b99bd8ec6562810d9b45223c90e6566209f2c55b`。固定私有 Node、DURIO_TEST_SUPERVISOR 绑定和 PNPM error 约束均沿用；没有 Gateway／Pi／node_modules。

| 同一精确用例 | AFTER 实际结果 | 证据 |
| --- | --- | --- |
| `supervisor::tests::probe::a_queued_loopback_connection_fails_the_real_isolation_self_check` | 1 passed、0 failed、0 ignored，0.11s；同 fd 15 上的真实 queue／connector joined，仍返回原“边界内的命令连上了 loopback”诊断；PID 17363／start 1794016394220292 在业务断言前 not live，tmp empty | [receipt](receipts/queued-positive/receipt.json)、[stdout](receipts/queued-positive/stdout.txt)、[计划](plans/queued-positive.json) |
| `supervisor::tests::the_self_check_passes_through_the_real_boundary_and_leaves_nothing_behind` | 1 passed、0 failed、0 ignored，0.12s；真实 Supervisor／Seatbelt 自检 Passed，通过后 Run admission 仍成立；PID 17926／start 1794016394690228、18025／start 1794016394773186 均 not live，tmp empty | [receipt](receipts/seatbelt-negative/receipt.json)、[stdout](receipts/seatbelt-negative/stdout.txt)、[计划](plans/seatbelt-negative.json) |

两项参数／FQN 与 BEFORE 相同，仅绑定的新 desktop binary 路径与来源描述更新。两次测试进程均 exit 0、signal null、timedOut false、error null，marker 为 `extra_pid_cleanup=false`；零 INVALID。此为 PASS → 最小重构 → PASS，不追认 RED。

旧 `set_nonblocking(true)` 的 `true → false` 位点现已真正删除，且上述行为保持成立，记为 **retired，不计 K**。历史未测／超时／INVALID 原件与结论保持，未替换为 K。

最终审计见 [AFTER-RESULT.json](AFTER-RESULT.json)：原普通 3dc 六文件、COV 18 文件以及 BEFORE 源／binary 均完好；剩余 6.74 GiB、Rust 进程 0、target handles 0，窗口已回传 root。没有运行质量工具、全量检查、原生应用或提交；完整 channel／log Join 不在本次证明范围。

后续仅准备了 [quality-prep/PLAN.json](../quality-prep/PLAN.json) 和工具输入模板，等待 root 下一授权窗口。
