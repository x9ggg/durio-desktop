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
