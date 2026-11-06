# 票 53：两个冻结存活位点的真实入口补测

起点 `bccc84bb1bfa39dea75a6f7f0469e2c77d7e2443`，独占分支 `codex/p1-fix-53-sweep`，worktree `/Users/nineofour/.codex/worktrees/durio-p1-fix-53-sweep/Durio-desktop`。票保持 `open`，由协调者整合核对后处理状态。

本轮未改正确的产品比较。新增两个 `RunManager.start_run` 回归，经过真实 Gateway／Pi SDK 1.4.0、localhost 假上游与写前批次入口。ctime 回归通过每个 RunManager 实例独立的 `cfg(test)` 接缝，把外部编辑安排在既有 `baseline::capture` 的 `after_read` 窗口；生产编译时该回调仍为空。

| 边界 | 未变异产品与用例观察 | 坏操作符的实际失败 |
| --- | --- | --- |
| 恰好 50,000,000 字节 | 批次完整，记录的基线内容全量回读相同，命令写入发生，最终 `Released` | `>` → `>=` 错误阻止批次，`Blocked` 不等于预期 `Released`；[canonical KILLED](checks/final/exact-limit-ge-report.json) |
| 等长改写后恢复 mtime | 先断言 dev／inode／size／mtime 相同、ctime 确实不同、磁盘内容已变；随后批次 `Blocked`、明确 `ChangedDuringCapture`、基线没有该文件版本、ToolCall `NotStarted` 且无 supervisor／命令写入 | `&&` → `||` 错误放行批次，`Released` 不等于预期 `Blocked`；[canonical KILLED](checks/final/ctime-or-report.json) |

两个测试分别是 `run_manager::tests::a_write_batch_accepts_a_file_of_exactly_fifty_million_bytes`、`run_manager::tests::a_write_batch_rejects_a_same_size_edit_with_its_mtime_restored`。未用纯 `same_version` 单测替代产品写前校验；坏操作符的失败诊断均来自对应用例的批次状态断言，ctime 夹具有效性断言先于该断言通过。

## 本轮检查

- [通过基线](checks/final/baseline/receipt.json)：2/2 PASS；[两个变异与复原源码 SHA](checks/final/restoration.json)；[145 份输入哈希全部恢复](checks/final/input-restoration.json)。每次恢复后 touch，防止 Cargo 沿用变异产物。
- [恢复后 LLVM 插桩入口运行](checks/final/coverage-tests/receipt.json)：2/2 PASS；[构建、harness、二进制与 LCOV SHA](checks/final/coverage-manifest.json)；原始 LCOV 压缩归档在 [coverage.lcov.gz](checks/final/coverage.lcov.gz)。仅插桩本包测试 harness，依赖复用本树热 target，不声称其他消费者获得覆盖。
- [crapper 原始输出](checks/final/crapper-final-only.txt)：改动入口 `open_batch` CRAP 6.0（覆盖 94.9%）、`start` 5.0（95.5%）；测试等待 helper `finished` 1.0、`finished_with_poll_limit` 4.0；两个新用例各 1.0。单一当前 Rust LCOV 的选择与历史报告临时隐藏／恢复在 [crapper-inputs.json](checks/final/crapper-inputs.json)。报告中有限范围未覆盖的其他既有函数未改，不把该结果当作全文件指标通过。
- [dryer 原始输出](checks/final/dryer.txt)：两个改动文件没有重复候选。
- [mutator 扫描](checks/mutator-sites.txt)列出目标行的三个操作符位点；本轮只对两个冻结存活操作符顺序手工施加并取有效 compare。293 的 `==` → `!=` 既有位点不重复执行。没有启动自动 mutator worker，不伪称跑过 46 点全量或新的 60× 调度。
- 首次正常 hook 为默认全并发：[原始输出](checks/pre-commit-code.txt)保存 Desktop 703 passed／2 failed／16 ignored。本票 50 MB 用例在 `Capturing` 时触发 Fx.finished 的 600×25ms 夹具等待上限；另一失败为未改 `prices` 的合成临时数据区锁占用。随后保持默认 helper 600 次，只给本用例 3,600 次（约 90 秒）；内容、批次与命令断言不变，并在 `checks/final` 重新绑定证据。最终正常 hook 显式 `RUST_TEST_THREADS=4` 完整 PASS（Desktop 705 passed／0 failed／16 ignored，workspace 其余检查通过）：[原始输出](checks/final/pre-commit-code.txt)、[暂存树／SHA／环境](checks/final/staged-code-tree.json)。本地代码提交 `6f4664c6570866462161c32c2febbf7cec323cd8` 的树与受检暂存树一致，见 [code-commit.json](checks/final/code-commit.json)；后续仅记录文档，复用此检查。

## 冻结证据的复用与分类

沿用 [resume-6 冻结结论](../../p1-coordinator/mutator-sweep-1/summary/resume-6/README.md)及 [46 位点矩阵](../../p1-coordinator/mutator-sweep-1/summary/resume-6/53-site-matrix.json)，不改原始结果。其适用性与矩阵 SHA 在 [reused-source-applicability.json](checks/reused-source-applicability.json)：`baseline.rs`、`write_lease.rs`、`blob_store.rs`、`store/batches.rs` 与冻结产品候选 `1d17fb81` 字节相同。

除本轮两个原存活取得新的 canonical KILLED 外，原 30 个在 resume-6 有可归属失败的位点、12 个只保留旧工具 K 标签的位点、1 个 `store/batches.rs:329` 错误列号诊断元数据等价、`write_lease.rs:73` 编译无效的分层不变。`write_lease.rs:104` 原 57 测 scope 仍为 `INVALID_TIMEOUT`；4 个独立队列单测的补证保持其有限范围，不追认原 restore 消费者已结束。不重跑原 900 秒挂起。

本轮首次 `--lib` 命令误用保留为 [COMPILE_ERROR](checks/baseline/receipt.json)。两次覆盖率构建命令选择错误分别保留 `coverage-build.*`、`coverage-single-target-build.*`；最终修正后才取通过覆盖率。这些无效运行不是产品 RED，也不改变冻结矩阵分类。完整行动记录见 [LOG.md](LOG.md)。

## 范围与限制

- 新增迁移 0 条；协议、共享接口无变化。可能与并行票整合冲突的代码文件只有 `apps/desktop/src-tauri/src/run_manager.rs` 和其 `tests.rs`。
- 本轮只用临时应用数据区／Workspace／执行侧目录、合成凭证与假上游；没有原生应用、默认数据区、真实模型、真实 Keychain、签名或 TCC 操作。正常脚本检查中的 Keychain 辅助脚本使用合成 `security` 与假 HOME，未执行真实钥匙串验收。
- 原生界面历史证据和其限制保留，本轮没有重跑，不扩张为新的 Tier A 或 P1 阶段验收。
- PPID1／cwd 只读盘点见 `checks/orphan-audit-*.json`；基线／变异／覆盖结束均为 0；最终 hook 后一度观察到 platform cwd 的 PPID1 `sleep 60`，其启动处于本次 hook 窗口，但没有确证具体 fixture 来源，未发送信号；随后自然退出。最终 [orphan-audit-final.json](checks/final/orphan-audit-final.json) 的本树 cwd／参数候选均为 0。不可读 cwd 不推断归属；未手工调用 `durio-probe.sh`。
- `prices` 的失败路径确为 `tempfile::tempdir` 合成目录；用例在 drop 后立即重开同目录，测试 helper 对初开／重开共用 `acquire`。无 backtrace 不能确认哪次 acquire 或持锁者；已有 test-only `AppDataArea::reacquire` 说明并发 fork→exec 暂持 fd 锁的窗口。本票不改 prices，原失败保留。
- 已知 Gateway 消费者收束回归由独立修复者处理；正常 hook 如遇此失败，保留并交回，不修改 Gateway／票 59，也不反复重试。
