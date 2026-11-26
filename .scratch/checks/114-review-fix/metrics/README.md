# 114 评审修复：变更函数度量（2026-11-26，impl/114-review-fix）

## CRAP（全部 < 10）

Rust 覆盖取自 `cargo llvm-cov` 只跑 `snapshot_restore::tests`、`host::tests`、`verification::tests`、`restore::tests` 与本轮两条 run_manager 用例（`lcov.info`）；TS 覆盖取自 Node 内置 `--experimental-test-coverage` 只跑三个视图测试文件。原始输出 `crapper-rs.txt`、`crapper-ts.txt`；未改动、未被这些用例运行的函数显示 0% 覆盖，不作结论。

| 函数 | 文件 | 条目 | CC | 覆盖 | CRAP |
| --- | --- | --- | --- | --- | --- |
| restore | snapshot_restore.rs | S1/S2/S3/T1 | 8 | 100% | 8.0 |
| choice | snapshot_restore.rs | T1 | 8 | 100% | 8.0 |
| refusal | snapshot_restore.rs | T1 | 4 | 100% | 4.0 |
| copy_partial | snapshot_restore.rs | S1/S2 | 3 | 68.8% | 3.3 |
| put_back | snapshot_restore.rs | S1 | 3 | 61.5% | 3.5 |
| install／before_replacing | snapshot_restore.rs | S1 | 2 | 100% | 2.0 |
| options | snapshot_restore.rs | T1 | 5 | 93.8% | 5.0 |
| Host::start_in_account | host.rs | T2 | 9 | 97.2% | 9.0 |
| offers_snapshot_restore（自由函数／BlockedStartup） | host.rs | T2 | 1／2 | 100% | 1.0／2.0 |
| by_output | verification/outcome.rs | D1 | 8 | 100% | 8.0 |
| summary | verification/outcome.rs | S4/S5 | 7 | 100% | 7.0 |
| expected_report | verification/outcome.rs | T3 | 6 | 100% | 6.0 |
| counts | verification/outcome.rs | D1 | 5 | 100% | 5.0 |
| Material::script_source | verification/plan.rs | T3 | 1 | 96.3% | 1.0 |
| settle_outcome | restore.rs | D2 | 6 | 87.0% | 6.1 |
| itemText | restoreView.ts | D2 | 9 | 100% | 9.0 |
| viewSnapshotChoices | snapshotRestoreView.ts | T1 | 5 | 100% | 5.0 |
| confirmSnapshotRestore | snapshotRestoreView.ts | T1 | 4 | 100% | 4.0 |
| viewStartup | startupView.ts | T2 | 5 | 100% | 5.0 |

`copy_partial`、`put_back` 未覆盖的是复制本身失败时删除 `.partial`、以及移回也失败时的提示分支。

## 变异

- mutator（`--lines` 取相对 `e09759a49` 的改动行，`--timeout-factor 3`）：
  - `outcome.rs` 4／4 KILLED（`mutator-outcome.txt`）：D1 的 `failed > 0`（`>`→`>=`、`0`→`1`），S5 的 `tests` 累加（`0`→`1`、`+`→`-`）。S4 的正则改动没有变异点，由 S4 的 RED 证明。
  - `snapshot_restore.rs` 3／3 KILLED（`mutator-snapshot_restore.txt`）：T1 门槛 `<=`→`<`；S3 的 `!earlier_marker` 删 `!`、`!= NotFound`→`==`。
  - `snapshotRestoreView.ts` 第一轮 4／6（`mutator-snapshotRestoreView.txt`）：`?? undefined`→`||` 存活（宿主不会给空字符串，等价变异），去掉这个多余的回退直接比较 `null`；`!snapshot ||`→`&&` 存活，补「名称不在列表里也没有确认框」一条断言。第二轮 7／7 KILLED（`mutator-snapshotRestoreView-2.txt`）。`startupView.ts`、`restoreView.ts` 改动行没有变异点。
- 手工变异（`check:evidence compare`，各条目目录下 `*-report.json`）：T1 `refusal` 的 `<=`→`<` KILLED；T2 `offers_snapshot_restore` 去掉 `MigrationFailed` KILLED；S6 `finish` 里 `expected_report(item)`→`None` KILLED；S7 基线不完整后不释放写入归属 KILLED（第二条命令永不执行）；S8 `tree_status` 恒返回 `Failed` KILLED。T3 另有 `T3/relabel`：把 `SCRIPT_SOURCE` 的文字改掉后识别用例仍 PASS，标签文案不再能静默破坏识别。D2 的 RED 即「`Failed` 改回 `Untouched`」的反向证明。
