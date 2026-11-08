# 53／51／61 Standards P1 与 62 Spec P3／Standards P2：批次来源与 Agent 写入范围

分支 `codex/p1-repair53-batch-user-provenance`，起点 `69d4f50b`（不含 69 修复 `5bdf4c00`，由 merger 合入最新 INT）。WIP 测试未先单独提交：普通 hook 会跑 `pnpm check`，带 RED 用例的提交必然失败；原 WIP 补丁与哈希保存在 [checks/wip-test.patch](checks/wip-test.patch)。

## 错误前提与修复

错误前提：「写入前后整个 Workspace 的快照差异等同于该批 Agent 写入的影响范围」。

- 完整快照仍原样记录并展示；另按真实记录得出每项改动的 `Origin`（`review.rs`、`store/review.rs`）。
  - Agent 范围：与批次窗口重叠、已交出（`handed_over_at`／`process_leader`）的该 Run ToolCall。全部是 Pi 写入步且目标是根目录下的真实路径时，范围是这些目标及 `mkdir -p` 建出的上级。shell／dev_server（没有步骤）、写入步没有目标或目标不在根下、与根目录重叠的 Agent 进程实例（dev_server、Background Job），以及找不到任何交出记录时，按整个根目录。
  - 用户写入：窗口内的保存（含结果没能记下的）与文件树操作（结果记下按实际 `absolute`／`previous`，没记下按意图两侧，作用于子树）。
- 范围外（`Outside`）：审阅照常列出，标 `outsideAgentReach`，另标「含你的修改」或「归属不确定」；整批恢复不选它，逐文件恢复拒绝为 `NotInBatch`，UI 不提供拒绝按钮。
- 范围内又有用户写入（`Mixed`）：恢复预检为新冲突 `mixedSource`，默认整批暂缓；审阅标「含你的修改」（结果未知时「归属不确定」）。
- 只有一侧在范围内的「删除＋同内容新建」不再合为重命名。
- 别名：保存记录改记实际写入的真实路径（Save 记 `target`，Save As 记解析后的目标），不再记经链接的请求路径。根目录本身已按 `realpath` 登记（macOS 返回磁盘实际大小写），嵌套 Workspace 按绝对真实路径比较。
- 62：重命名的来源同时按目标 B 与源 A 两侧的保存／恢复记录及当前版本判断；A 被另存或外部重建分别标「含你的修改」／「归属不确定」。
- 协议只新增 `ChangeSource::OutsideAgentReach` 与 `RestoreConflict::MixedSource`（app 协议，TS 重新生成）；无迁移，控制协议仍 v11。

## 证据

| 检查 | 结果 |
| --- | --- |
| RED | [01-red](checks/01-red/receipt.json)：9/9 按业务失败。WIP 真实 Pi＋嵌套 Save As 用例：整批 Restore 删除 B（`left: None`）；整根批次覆盖期间保存、删除文件树新建；Pi 精确批次回退范围外保存；经链接保存、结果未知保存、无目标写入步被覆盖／删除；62 两项来源为空。 |
| GREEN | [02-green](checks/02-green/receipt.json)：12/12（RED 9 项＋实现后补的重命名不跨范围推断、文件树结果未知、Agent dev_server 三项）。 |
| 受影响模块 | review／restore／editor／run_manager files／verification／store：llvm-cov 下 317 通过、5 ignored。 |
| CRAP | 改动函数最高 9.0（`user_file_operations`），其余 ≤8.0。[crapper](checks/quality/crapper.txt) |
| Dryer | 阈值 0.8 无候选。[dryer](checks/quality/dryer.txt) |
| Mutator | 改动行（review／restore 测试）：store/review.rs 11/11、restore.rs 1/1 被杀；review.rs 15 杀 2 存活。两项存活均为等价变异（保存路径与子树匹配的 `&&`→`||`；重命名两侧可达性比较中的 `!`），已改写去掉这两处（`UserWrite` 一律按子树保守匹配；比较改用 `outside`），未重跑变异。[报告](checks/quality/) |
| 普通 hook | 产品提交 `7ae6f01b`（tree `6d5e1e29`）经锁运行 `pnpm check` PASS：协议、格式、类型、Clippy；Rust 1099 通过、26 ignored；Desktop 420、Gateway 48、脚本夹具 136。[原始输出](checks/normal-hook.log) |

## 限制

- shell（及无可靠目标记录）的批次中，没有记录的外部写入仍无法与 Agent 区分，按 Agent 处理（票 09 竞争边界）。
- 用户自己的 Terminal 写入没有逐文件记录：在 Pi 精确批次中显示为范围外「归属不确定」，不被恢复；在 shell 批次中无法区分。
- 窗口按毫秒、取重叠的保守判定：边界同毫秒的保存可能被判为混合来源（暂缓而非覆盖）。
- 升级前的旧保存记录仍是请求路径；经别名的旧记录可能匹配不到。
- 整批恢复不为范围外改动写恢复项；它们只在审阅中可见。
- 未做原生 Tauri 走查。

## 追加（2026-11-09 收尾）：整批恢复列出保留的范围外改动

协调者裁定：整批 Restore 跳过范围外改动却仍显示「已恢复」，属于无声隐藏已观察到的变化。产品提交 `af344cad`（父 `3f9ab116`）。

- 协议在 app 协议中只新增 `RestoreItemOutcome::OutsideAgentReach`（「保留：不在 Agent 写入范围」），TS 重新生成；无迁移，控制协议不变。
- 持久化：保留项作为普通 `restore_item` 行写入既有表，`outcome` 列是既有的 JSON 文本，没有新增表、列或迁移。新取值只是该列 JSON 的一种新 tag；回退到旧版本读到它会解析失败（P1 未交付，没有旧版本读者）。**这一点请协调者确认。**
- 整批恢复：范围外改动排在选定项之后登记，`before` 为预检时磁盘对象，`target` 为基线版本，结局即记为保留，不写入。逐文件恢复仍拒绝为 `NotInBatch`。
- 整体状态不计保留项：Agent 范围内各项都恢复时仍是 `Restored`，保留项不阻塞也不算已恢复。`restored_writes`／`restored_since_task` 只取 `restored`，不受影响。
- 界面：结局逐项显示「保留：不在 Agent 写入范围（批次期间观察到的改动，未恢复）」；全部恢复的提示只计已恢复项并附「另有 N 项……保留原样」；恢复历史为「r / 可恢复项数 · 保留 N 项」；「只恢复无冲突项」不把保留项当作可恢复项。审阅中的既有标注没有改。

| 检查 | 结果 |
| --- | --- |
| RED | [Rust](checks/kept/02-rust-red/receipt.json)：记录只有 `a.txt`，缺少 `b.txt`／`x.txt` 两个保留项。[TS](checks/kept/01-ts-red/receipt.json)：提示仍是「已恢复全部 3 项」。协议变体先加（未使用），所以 RED 都是断言失败，不是编译失败。 |
| GREEN | [Rust](checks/kept/04-rust-green/receipt.json)、[TS](checks/kept/03-ts-green/receipt.json)、prettier 之后的 [TS](checks/kept/05-ts-green-formatted/receipt.json)。 |
| 普通 hook | 第 1 次 prettier 失败（[日志](checks/kept/hook-1-prettier-fail.log)），第 2 次 clippy `type_complexity` 失败（[日志](checks/kept/hook-2-clippy-fail.log)，加了 `Selection` 类型别名）。第 3 次 PASS：Rust 1100 通过、26 ignored；Desktop 421、Gateway 48、脚本夹具 136。 |
| CRAP | [Rust](checks/kept/quality/crapper-rust.txt)（llvm-cov，restore／review／store 共 210 个测试）：`carry_out` 8.0、`state_of` 6.0、`selected` 5.0、`origin` 4.0、`pair_renames` 3.0、`target` 3.0、`begin` 2.0。[TS 圈复杂度](checks/kept/quality/crapper-ts-cc.txt)：改到的 `itemText`／`recordText` 7、`restoreNotice` 6、`kept`／`restoreHistory` 2，新分支都被变异杀死。 |
| Dryer | [0.8](checks/kept/quality/dryer.txt)：两处候选都在没改动的 `store/restore.rs` 既有代码（`batch_workspace`／`unsettled_run`、`json_col`／`enum_col`），不是本次引入。 |

### Mutator（手工变异，`check:evidence compare`，[报告目录](checks/mutation/compare/)）

上一轮在 review.rs 改写的两处，最终代码首次验证：

- `Writers::origin` 子树匹配（`at.starts_with(&write.path)`）：第 1 轮 `r01` 改为精确相等后**存活**（[报告](checks/mutation/compare/r01-origin-subtree-exact.report.json)）。补测试 `a_file_tree_operation_on_a_directory_covers_the_files_under_it`（文件树删除目录，目录下的文件也是混合来源）后，`r11` KILLED。`any→all`（`r02`）KILLED。
- `pair_renames` 两侧可达性比较：`==→!=`（`r03`）与去掉过滤（`r04`）均 KILLED。

第 1 项改到的函数：`selected` 不保留（`r05`）、保留项记成已恢复（`r06`）、`state_of` 计入保留项（`r08`）均 KILLED。`begin` 中保留项的 `before` 改为不存在：第 1 轮 `r07` **存活**；在新测试中补上保留项 `target`／`before` 的断言后，`r17` KILLED。TS 侧 `t01`–`t05`（保留项文案、`kept` 谓词、无冲突项计数、历史计数、全部恢复计数）均 KILLED。合计 15 KILLED；2 个第 1 轮存活项已补测试，第 2 轮被杀。第 2 轮的基线是 `r10-baseline-2`：HEAD `af344cad` 加上未提交的测试补充，这些补充随本次追加一并提交。

## 已知限制（协调者裁定：不改）

- 用户在 Terminal／shell 中、批次期间的外部写入没有逐文件记录，无法与 Agent 写入区分（Pi 精确批次中显示为范围外「归属不确定」，shell 批次中按 Agent 处理）。
- 批次窗口按毫秒、取重叠判定，是保守做法：边界同毫秒的保存可能被判为混合来源，结果是暂缓，不会覆盖。
- 升级前的旧保存记录用的是请求路径，经别名的旧记录可能匹配不到。P1 尚未交付，没有真实旧记录。
- 上文「限制」中「整批恢复不为范围外改动写恢复项」一条已由本次追加取代。
