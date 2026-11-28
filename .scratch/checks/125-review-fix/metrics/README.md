# 125 评审修复：度量（2026-11-28，impl/125-review-fix）

## CRAP

- 覆盖：Rust 用 `cargo llvm-cov` 跑 durio-desktop 全部用例，结果 1274 通过、0 失败、22 ignored（`lcov.info`、`llvm-cov.log`）；TS 用 Node 的 `--experimental-test-coverage` 跑三个视图测试文件（`lcov-ts.info`）。
- CC 取自 crapper 的 `crap.edn`（`crapper-rs.txt`／`crapper-ts.txt`），覆盖率按函数的行区间从 lcov 计算。只统计相对 `1ec642532` 有改动的函数，脚本输出见 `crap-changed.txt`。
- CRAP ≥ 10 的共 21 个。除 `main.rs` 的 `export_runs` 外，覆盖率都在 88% 以上，CRAP 基本等于 CC。CC 高主要是因为 crapper 把 Rust 的每个 `?` 计入圈复杂度（见 docs/agents/environment.md），再加上逐表执行 SQL 的循环和 `match` 分支：
  - 典型：`clear_free_text` CC 20／100%，`scrub_requirement` 17／98%，`clear_commands` 16／94%，`erase_in` 15／88%，`write_package` 14／98%，`copy_tree` 13／100%，`clean_in` 13／100%，`without_names` 12／95%（变异补测把覆盖从 47.6% 补到 95.2%）。
  - `export_runs`（main.rs）是 Tauri 命令层，CC 3、覆盖 0%（CRAP 12）：用例直接调用 `RunManager::export_runs`，不经命令层。
- 这些函数没有为降 CC 而拆分：修复范围不含顺手重构，拆分只会把 `?` 分摊到更多函数。是否要拆由协调者决定。

## 变异

mutator 只变异相对 `1ec642532` 的改动行（`--lines`），`--timeout-factor 3`，测试命令只跑相关模块。原始输出在 `mutator-*.txt`。

| 文件 | KILLED／执行 | 说明 |
| --- | --- | --- |
| store/cleanup.rs | 33/33 | |
| store/erasure.rs | 11/11 | |
| store/verification.rs | 7/7 | |
| store/restore.rs | 1/1 | |
| store/checkpoints.rs | 1/1 | |
| checkpoint_retention.rs | 16/16 | |
| ledger.rs | 7/7 | |
| trace_export.rs | 16/16 | |
| trace_cleanup.rs | 3/3 | |
| blob_store.rs | 4/4 | |
| approvalView.ts | 3/3 | |
| restoreView.ts | 第一轮 4/5，补测后 5/5 | 存活的是 `stateText` 的 `&&`→`||`：补了「中断但未了结」这一条（`-2.txt`） |
| contentCleanupView.ts | 第一轮 10/14，补测后 12/14，删死代码后无存活点 | 见下 |

contentCleanupView.ts 的存活变异：

- `:67 copies.length > 0`→`> 1`：补了只有一份副本的用例，已 KILLED。
- `:150 outcome?.kind`→`.kind`：补了结局为 null 的副本，已 KILLED。
- `:96`、`:170 ?? ''`→`||`：等价变异，null 与 `''` 都会被 `filter(Boolean)` 去掉。已删掉这两处多余的 `?? ''`，之后没有对应的变异点。

改动主要写在 SQL 文本里的条目没有变异点，由各自的 RED 作反向证明（证据目录见 `.scratch/checks/125-review-fix/<条目>/red`）：P-2 的会话条件、P-3 的进程谓词、P-13 的固定条件、D-1 的 `restoring`、T1 与 T1b 的列清理。
