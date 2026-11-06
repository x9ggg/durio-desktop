# 50：child 报告显式行边界（2026-11-06）

基线 `5f48b50fc7c59b00c722a27407930c65f76bc388`；工作树 `/Users/nineofour/.codex/worktrees/durio-p1-fix-50-child-report/Durio-desktop`，分支 `codex/p1-fix-50-child-report`。本轮只修复既有测试辅助输出，产品验收状态由协调者判断。

`save_cut_short_child_process` 在报告格式串开头加入 `\n`。单线程 libtest 会先输出没有换行的 `test … ... `，该换行保证 `OUTCOME` 仍位于行首。父测试继续只接受行首标记，原 RLIMIT_FSIZE、保存请求、磁盘回读与断言均未改变；未增加新测试。

| 检查 | 结果 | 原始回执 |
| --- | --- | --- |
| 原源码，`RUST_TEST_THREADS=1`，原父 exact 入口 | 有效 RED：父测试在 `the child reports the outcome` 处失败，exit 101 | [red-threads-1/receipt.json](red-threads-1/receipt.json) |
| 一行修复后，同入口，`RUST_TEST_THREADS=1` | PASS | [green-threads-1/receipt.json](green-threads-1/receipt.json) |
| 同一修复后，同入口，`RUST_TEST_THREADS=4` | PASS | [green-threads-4/receipt.json](green-threads-4/receipt.json) |

三次均使用 `cargo test --offline --locked -p durio-desktop editor::tests::a_write_cut_short_is_reported_with_what_the_disk_holds_afterwards -- --exact --color never`；父测试仍以管道捕获 child stdout。每次源码输入前后哈希稳定，RED→GREEN 仅 `editor/tests.rs` 改变。原 SHA-256 `de99c30046a3be1d58fd05cf86f2ce857409b6fddedb3a52bec3b9468f849fe2`，新 SHA-256 `8034f63a5fc7edc7640d0187e62207acb410b8dd6241ccaf944432c9ed04dd2c`。汇总与回执哈希见 [verification-summary.json](verification-summary.json)。

票 71 的原诊断 source／binary 哈希及两次父回执 artifact 已核对；其 child 两种线程配置均成功，差别是标记是否位于行首。旧证据保持原字节，指针与 SHA-256 见 [diagnosis-provenance.json](diagnosis-provenance.json)。本轮独立 RED 不替代或改写旧失败。

- crapper 显式检查测试文件：[crapper.txt](crapper.txt)。唯一修改函数 CC 1；工具使用 `--no-coverage`，不声称新增实测覆盖率，按最保守覆盖 0% 的 CRAP 上界为 2。
- dryer 阈值 0.8：[dryer.txt](dryer.txt)，无重复候选。mutator 的真实 scan：[mutator-scan.txt](mutator-scan.txt)，工具跳过测试路径，无产品变异位点；本轮执行变异 0，不声称 KILLED 或产品指标改善。工具参数和退出码见 [tool-runs.json](tool-runs.json)。
- 完整正常 pre-commit hook 已在 `RUST_TEST_THREADS=4 CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2` 下一次通过，代码提交 `0e3fa0a544874462732bd20f300fc4a930704dfb`；其 tree 精确等于放行的暂存树 `ea37050b471b14606a216732247b144a6f725827`，parent 为准备基线 `8c9e81a00f19a1c167088d0aaafa78875e9c81a0`。前端 324、Gateway 48、工具夹具 106、宿主 769 passed／18 默认 ignored，其余 workspace 检查通过。全范围与用例内部并发保留，未重试。
- 未改产品代码、协议、迁移、README／SYNC／map；未运行 GUI、真实模型、Keychain、签名或 TCC，未接触默认应用数据。未推送、未写主线或 GitHub，未发送进程清理信号。

操作日志见 [LOG.md](LOG.md)。

## 快进与提交准备记录

按协调者安排，本树以 `git merge --ff-only 8c9e81a00f19a1c167088d0aaafa78875e9c81a0` 吸收最新集成，保留既有暂存改动。旧基线 `5f48b50fc7c59b00c722a27407930c65f76bc388` 与集成新增路径均不触及本票改动；快进前的完整路径比较、29 个任务文件工作区／索引 SHA-256 和原暂存树 `655f0ac12c09a47ecbedce5f0d97d238c7dfd05a` 保存在 [pre-fast-forward-snapshot.json](pre-fast-forward-snapshot.json)。

快进后逐一核对原任务文件与暂存内容全部相同，原始 RED／GREEN 字节未改；立即快进后的暂存树为 `3b7c83a6ed76e6a757efe95f461aed32bdfec626`，见 [post-fast-forward.json](post-fast-forward.json)。本轮不重复原 exact 1／4 检查与指标，继承的其他测试变化由后续完整正常 hook 核对。原 `staged-candidate.json` 保留为历史准备记录，当前准备基线和补录后的暂存树另记于 `staged-candidate-after-ff.json`。此段记录放行前的准备状态；完整 hook 与提交结果见下文。


## 完整 hook 的准确绑定

[normal-hook-binding.json](normal-hook-binding.json) 核对正常 hook 的 `pnpm check` exit 0、实际提交／parent／tree，以及全部检查输入前后哈希一致。代码提交为 `0e3fa0a544874462732bd20f300fc4a930704dfb`，工作区源码 SHA-256 仍为上文新值。

原始 [normal-hook-4-0-2/receipt.json](normal-hook-4-0-2/receipt.json) 的标签保留为 `SOURCE_CHANGED`，不改成 PASS：本轮把 `git commit` 作为封装器命令，而 `evidence.mjs:236` 同时比较 `gitIdentity`；预期的 HEAD 移动也会触发该标签。这是本轮流程偏差：误将 `git commit` 套入 `check:evidence`，未按 `docs/agents/testing.md` 与协调者要求只封装实际检查。文件输入实际没有变化，git commit 与正常 hook 均 exit 0。回执及原始 stdout／stderr 哈希完整核对；不把该标签当成产品故障或变异结论，不重复已通过的完整 gate。
