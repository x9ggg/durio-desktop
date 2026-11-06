# 票 58：Rust 变异复核续跑 1（阶段盘点）

候选固定在 `1d17fb81b577c2037f75a1b58d2f0882b292b362`；这是历史结果与漂移盘点，续跑结论另附。

## 结果边界

- 完整历史批次中 34 个位点：工具 KILLED 28、SURVIVED 6、UNCOVERED 0。
- KILLED 标签的证据类别：有失败用例（待诊断／抽样） 24；工具记录存活（待独立判定） 6；无效杀死：超时 4。
- 不完整／无效批次 1 个，不计作有效通过或杀死。
- 使用原修正口径：共享 `target/mutator-target`、`--timeout-factor 60`、`--max-workers 1`。旧 cap/cap2 存在向组 SIGKILL 的逻辑，续跑不复用。

## 逐批记录与源码适用性

| 批次 | 原基线 | 状态 | 源文件整体是否变动 | 所选行中已变动的旧行 | 耗时 |
| --- | --- | --- | --- | --- | --- |
| `checks/b3-58/mutator-pause.txt` | `65f557c6` | ok | 否 | 无 | 5383 s |
| `checks/b3-58/mutator-store-pauses.txt` | `65f557c6` | ok | 否 | 无 | 1201 s |
| `checks/b4-rm/mutator-run_manager.txt` | `ff82a86a` | 中断 | 是 | [2527] | — s |

选中行逐字相同及对应新行号见 `audit.json`；行号匹配不表示其他依赖与测试环境已经重新运行。

## 存活、超时与编译失败

| 原位置 | 当前行号 | 变异 | 原标签 | 证据类别 | 原源码行 |
| --- | --- | --- | --- | --- | --- |
| `apps/desktop/src-tauri/src/run_manager/pause.rs:43` | 43 | `false -> true`（同描述第 1 个） | SURVIVED | 工具记录存活（待独立判定） | `self.manager.set_parked(self.key, false);` |
| `apps/desktop/src-tauri/src/run_manager/pause.rs:82` | 82 | `\|\| -> &&`（同描述第 1 个） | SURVIVED | 工具记录存活（待独立判定） | `if idempotency_key.is_empty() \|\| idempotency_key.len() > MAX_IDEMPOTENCY_KEY {` |
| `apps/desktop/src-tauri/src/run_manager/pause.rs:82` | 82 | `> -> >=`（同描述第 1 个） | SURVIVED | 工具记录存活（待独立判定） | `if idempotency_key.is_empty() \|\| idempotency_key.len() > MAX_IDEMPOTENCY_KEY {` |
| `apps/desktop/src-tauri/src/run_manager/pause.rs:209` | 209 | `delete !`（同描述第 1 个） | KILLED | 无效杀死：超时 | `if !self.is_live(run_id) {` |
| `apps/desktop/src-tauri/src/run_manager/pause.rs:218` | 218 | `&& -> \|\|`（同描述第 1 个） | KILLED | 无效杀死：超时 | `unpoisoned(&self.gate.pauses).contains_key(run_id) && self.not_running(run_id).is_none()` |
| `apps/desktop/src-tauri/src/run_manager/pause.rs:225` | 225 | `delete !`（同描述第 1 个） | KILLED | 无效杀死：超时 | `None => (!self.pause_holds(&key.0)).then_some(Ok(())),` |
| `apps/desktop/src-tauri/src/run_manager/pause.rs:225` | 225 | `0 -> 1`（同描述第 1 个） | KILLED | 无效杀死：超时 | `None => (!self.pause_holds(&key.0)).then_some(Ok(())),` |
| `apps/desktop/src-tauri/src/run_manager/pause.rs:285` | 285 | `true -> false`（同描述第 1 个） | SURVIVED | 工具记录存活（待独立判定） | `return true;` |
| `apps/desktop/src-tauri/src/run_manager/pause.rs:293` | 293 | `true -> false`（同描述第 1 个） | SURVIVED | 工具记录存活（待独立判定） | `true` |
| `apps/desktop/src-tauri/src/store/pauses.rs:52` | 52 | `0 -> 1`（同描述第 1 个） | SURVIVED | 工具记录存活（待独立判定） | `return Err(rusqlite::Error::StatementChangedRows(0));` |

完整命令、原始文件哈希、诊断类别与行映射在 `audit.json`。
