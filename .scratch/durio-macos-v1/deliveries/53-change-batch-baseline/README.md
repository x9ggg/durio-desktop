# 票 53 交付：写入前基线与 Change Batch

分支 `codex/p1-53-change-batch-baseline`，起点 `8b875156`（集成分支 `codex/p1-remaining` 的认领提交），worktree `/Users/nineofour/.codex/worktrees/durio-p1-t53/Durio-desktop`。只用临时应用数据区、合成项目目录与合成凭证；未调用真实模型，未读写 Keychain／凭证，未改动 TCC 或签名；未推送、未写 GitHub。

## 实现概要

| 部分 | 位置 | 说明 |
| --- | --- | --- |
| 写入归属 | `apps/desktop/src-tauri/src/write_lease.rs` | `WriteCoordinator::acquire(WriteScope) -> WriteLease`：实际重叠（同一路径、包含关系、登记身份相同）的受管写入按申请顺序串行，不插队；租约丢弃即释放，未取得就放弃的申请退出队列 |
| 写入前基线捕获 | `apps/desktop/src-tauri/src/baseline.rs` | `capture(root, secrets, blobs, after_read) -> io::Result<Capture>`：不跟随链接、只读；内容原样进 Blob 库；不读 ignore；排除 `.git`、`node_modules` 并列出；读取失败、捕获中改动、超限（50 MB）、特殊文件、非 UTF-8、含已知秘密都记为缺口；Blob 写入失败是 Err 而非缺口。`file_content(store, blobs, checkpoint, path)` 按 SHA-256 核对后回读 |
| 持久记录 | `store/batches.rs`、`store.rs` 迁移末尾一条 | 两段式：`begin_change_batch`（capturing）→ `record_baseline`（一个事务写检查点、条目、排除、缺口，批次改 open／blocked）→ `release_change_batches`（released）；`baseline_entry` 供 62／63 读取 |
| Run 接入 | `run_manager.rs` | shell ToolCall 登记后、交给监督器前调用 `write_batch`：取得归属（排队期间取消／停止即退出）→ 登记批次 → 捕获 → 写基线；基线完整才执行；同一 Run 后续命令沿用；批次或基线写不进核心库按记录缺口停止 Run；Run 结束时批次收束，归属在最后一个在途命令有结局后释放 |
| 协议与界面 | `crates/protocol/src/app.rs`、`packages/protocol/src/index.ts`、`apps/desktop/src/runView.ts`、`RunsPanel.tsx` | `RunDetail.changeBatches`；新增 `ChangeBatchView`、`ChangeBatchState`、`BaselineView`、`ProtectionExclusion`、`ExclusionRule`、`ProtectionGap`、`GapReason`；Trace 详情显示批次身份、基线版本、保护范围与状态、排除项后果及缺口 |

（各项证据与结论见责任票 Delivery record。）

## 提交

| 提交 | 内容 | 提交时检查 |
| --- | --- | --- |
| `b5510963` | 宿主：写入归属、基线捕获、迁移与记录、RunManager 接入、协议类型 | pre-commit `pnpm check` PASS（`checks/pre-commit-b5510963.txt`，输入为暂存树＝工作区，UI 文件当时还原为起点版本） |
| `196e7229` | 界面：Trace 详情的 Change Batch 卡片 | pre-commit `pnpm check` PASS（`checks/pre-commit-196e7229.txt`） |
| `6157146b` | 存储：消除 dryer 指出的重复结构（行为不变）——最终代码 | pre-commit `pnpm check` PASS（`checks/pre-commit-6157146b.txt`） |

## 证据索引

| 路径 | 内容 |
| --- | --- |
| `checks/red-run-manager` | 端到端 RED：6 项全部失败，原因均为产品尚无批次／基线（命令直接执行、无 `change_batches`、嵌套 Workspace 的命令未排队），见 stdout。计划 `plans/red-run-manager.json` |
| `checks/red-ts` | 界面 RED：`describeChangeBatch` 为返回空内容的骨架，3 项失败 |
| `checks/green-rust` | 31 项通过：`baseline::`、`write_lease::`、`store::batches::`、`blob_store::` 与 7 个端到端用例（含之后补的排队中取消用例）|
| `checks/green-ts` | 界面 3 项通过（同文件 23 项全过） |
| `checks/manual-mutants` | RunManager 接入的 6 个手工变异（不建批次、每条命令重取归属、不完整基线放行、不记收束、排队不响应取消、建完基线即丢归属），均 KILLED；基线 PASS；脚本 `plans/manual-mutants.py`。`run-log-…` 记录第 6 个首次因锚点（rustfmt 换行）不匹配未运行、修正后单独运行 |
| `checks/mutator-rust-round1.txt` | 第一轮：`baseline.rs` 17／17 KILLED、`write_lease.rs` 11 KILLED＋1 UNCOVERED（不可达分支，随后删除）；`store/batches.rs` 基线失败（升级用例的数据区锁偶发未释放，随后改用 `reacquire`）；`blob_store.rs`／`run_manager.rs` 因参数拼接错误未运行 |
| `checks/mutator-rust-round2.txt` | 第二轮：`write_lease.rs`、`store/batches.rs`（17 KILLED，1 UNCOVERED 随后补测）、`blob_store.rs:133`、`run_manager.rs:819,883` 全部 KILLED |
| `checks/mutator-ts.txt` | `runView.ts` 新函数：8 KILLED，2 个等价变异（`?? -> ||`）随后改写消除 |
| `checks/crapper-rust.txt` | 改动 Rust 函数 CRAP 全部 < 10（最高 `start_run` 9.1、`prepare_tool` 9.0、`Walk::file` 9.0、`batch_row` 9.0）；之后的改动只降低复杂度 |
| `checks/crapper-first-run-invalid-coverage.txt` | 首次 crapper：覆盖率命令里既有用例 `gateway::tests::the_log_writer_finishes_once_both_streams_close` 计时失败，Rust 覆盖率全为 0，无效；其中 TS 部分（`runView` 新函数 CRAP ≤ 3）有效 |
| `checks/dryer-196e7229.txt`、`checks/dryer-6157146b.txt` | 前者发现本票新增的一处结构重复（随后在 `6157146b` 消除）；最终只剩本票之前已有的一对用例 |

## 接口形状（供 55、61、62、63 复用）

- 写入归属：`WriteCoordinator::acquire(WriteScope::new(root, identity)) -> WriteLease`；future 可取消（丢弃即出队），租约丢弃即释放。实例目前由 `RunManager::start` 创建；63 的恢复等宿主写入需要共用时，把它提到 `RunDeps`／`Host` 注入即可，不需改接口。
- 受管写入入口：`RunManager::write_batch(request, tool_call_id, redactor) -> Result<WriteSlot, ToolExecResult>`——61 的 write／edit 工具与 55 的 Seatbelt 命令在交给执行者前调用同一入口；持有返回的 `WriteSlot` 直到操作有结局。
- 基线读取：`CoreStore::baseline_entry(checkpoint, path) -> Option<BaselineEntry{mode, modified_ns, object: File{blob_id, byte_len}|Directory|Symlink{target}}>`；`baseline::file_content(&Mutex<CoreStore>, &BlobStore, checkpoint, path)` 只交出与 SHA-256 一致的字节。批次与基线视图经 `RunDetail.change_batches`。
- 批次生命周期：`capturing → open | blocked`，`capturing/open → released`；62 的结果版本与接受、63 的恢复记录可在 `change_batch` 上追加，不改既有列。
