# 票 50 修正口径补测日志

- 起点：2026-11-06；`codex/p1-fix-50-sweep`，`5e585528231a3370c1f1d8e11fb2e3d473f4ff8e`，工作区干净。读适用 AGENTS、测试／领域／研究约定、47／50、22 与 09 相关决议、ub-mode、tdd、共用简报及交接。
- 复用冻结 `70c82114` 的 `summary/resume-1/50-51-manual.md` 与原始有效对照；七个原 SURVIVED 均为可观察分类／保存契约缺少测试，不预先宣告等价。三个历史 KILLED 抽样原样保留，未重跑无变化的旧范围。
- 只扩展 `editor/tests.rs`：NUL／0x01 区分、GIF 头保存拒绝、12 字节 WebP／其他 RIFF／缺尾标记、强制文本与超大图片、20 MiB 编辑和 100 MiB 打开边界。所有调用都经过正常 Editor 入口；图片头夹具不证明图片体可解码或真实 WebView 渲染。
- 无产品行为变化，故不制造 RED 或把后续变异失败称作原实现 RED。使用未变异通过基线＋同范围七个受控变异的 compare 证明新增覆盖有效。
- 本票自有 APFS clone `target/debug` 再 clone 至 `target/mutator-target/debug`；后续均显式使用该 target，保留集成与其他票缓存。首次 `cargo fmt --check` 发现一处断行，随后只格式化本票测试文件；未修改产品代码。
- runner 使用 mutator 的真实位点解析、一次只改 `editor.rs` 一个位点；原字节恢复后 touch。计时器设最大值，现场监督；没有使用会按组发 KILL 的历史 cap／watchdog。所有检查输出、比较与无效运行均保留。
- 首个未变异基线：61 个预期用例全部 PASS。新用例在现有产品上即通过，没有补写实现后倒造 RED。`mutator --scan` 保存当前真实候选位点，七个原存活以该解析器逐一施加、经 `check:evidence compare` 复核；本次没有使用自动 mutator 的超时即 KILLED 结论。
- 度量：dryer（包含测试、阈值 0.8）无重复候选；crapper 显式检查测试文件，改动函数最大 CC 2。在没有新增 Rust llvm-cov 报告时，`--use-existing-coverage` 将覆盖率保守记 0%，这些改动函数的 CRAP 上界为 6，全部 < 10。原文件内 4 个未改动的 helper 在这一保守口径为 12，未为降低指标改动它们。本轮没有产品函数变化，未重建全量 Rust 插桩产物或重新归属其他票指标。
- 代码提交 `88aeb5e840939cda643dd722d65546d55ba63807`：仅暂存 `editor/tests.rs`，pre-commit 一次运行完整 `pnpm check` PASS，原始输出在 `pre-commit-code.txt`。前端 320、Gateway 48、工具夹具 106 全通过；宿主 690 passed／15 默认 ignored，其他 workspace 测试通过。恢复后的完整检查复用此 hook，不额外重跑 61 项。
- 收尾 `orphans-after-mutants.json` 无孤儿；完整检查之后看到本票 `crates/platform` cwd 的 PID 73957（PPID 1、`sleep 60`），定位为 `crates/platform/tests/session.rs:22` 的合成夹具。逐 PID TERM 前严格回读身份时进程已自然结束，守卫报 `AssertionError: PID identity changed; do not signal` 并中止，未发信号。`orphans-final.json` 再查本票及其工作副本无 PPID 1 进程。未处理其他工作树的进程、durio-probe.sh 或未知 PID。
- 最后确认无本票构建进程后，只删除本票 `target/mutator-target/debug/incremental` 增量缓存；`cache-cleanup.json` 保存对象与可用空间前后值，回收约 1.2 GiB。保留 debug 可执行产物、基线、七个变异、原始输出和全部历史证据；未碰其他 worktree 的缓存。
- 票 50 的修复记录只追加本轮事实，保持 open／当前认领；README、SYNC、其他票和主线不变。最终文档提交只保存证据与本票记录，沿用 `88aeb5e8` 的确定性代码检查。
