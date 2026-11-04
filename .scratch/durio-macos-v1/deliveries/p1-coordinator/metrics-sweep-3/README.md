# 协调者 Rust CRAP 扫描（集成分支 b6e17a36）

- 方法：`cov.sh`（逐成员 `cargo llvm-cov --lcov`，沿用 53／55／69 口径）＋`crapper --coverage-command`；原始报告 `crapper-rust-1.txt`，去 ANSI `crapper-report-rust.txt`；归属 `attribution.md`（`git log -L` 自 d8b8edea）。
- 非测试函数 CRAP ≥ 10：`DirectoryProblem::from` 30（P1 新增，票 50，按 crate 分开统计时 0%；工作区合并覆盖 `cov-workspace-supplement-2.txt`／`lcov-workspace.info` 下约 75%，CRAP≈5.4，协调者采用合并覆盖结论，不重开 50）；`setup` 20（P1 修改，票 69，Tauri 入口结构性 0%，记为 69 待修项）；`on_run_event` 20、`forward_status` 12（基线后未改动，不归 P1）。
- 合并覆盖第一次运行中 `gateway::tests::both_output_streams_reach_the_log_as_complete_records` 偶发失败（`cov-workspace-supplement-1-invalid-flaky-gateway-test.txt`，无效运行保留），另行诊断。
- 扫描未改动任何被跟踪文件；产生的 profraw 已删除。
