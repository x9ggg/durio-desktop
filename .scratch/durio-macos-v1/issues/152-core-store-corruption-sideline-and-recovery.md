# 152：核心库损坏检测、移旁、启动恢复门禁与 Blob 损坏视图用例

ID: 152
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-12-01 用户接受）
Assignee: none
Blocked by: 151
Parent: 150
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-01 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: b006bf57d
Updated: 2026-12-01（用户接受并快进合入 main）

父规格：[150：持久化 P2 收尾](150-persistence-p2-closing.md)（Wave 2，依赖 [151](151-full-backup-restore-and-revocation-ledger.md)；**不改动核心库 Schema**）。依据：[票 19 Answer](19-storage.md#answer)（Q13、Q22）、[P2 阶段清单](../../../docs/acceptance/stages/p2.md)第 25 与第 48 行、[CODING_STANDARDS.md](../../../CODING_STANDARDS.md) 及父规格确认默认 D2、D3。

## Goal

补齐核心库损坏的全周期检测与显式恢复体验（启动异常退出 `quick_check`、外部损坏 `SQLITE_CORRUPT`/`SQLITE_NOTADB` 归类、用户主动完整性核对、运行中损坏即时停写并引导进入统一启动恢复门禁），提供「从完整备份恢复」「从迁移前快照恢复」「新建空库（历史不可用）」三项显式恢复入口（受损文件移旁至 `replaced/core-<ms>-corrupt/`，绝不自动重建），同时修复并补齐 `p2.md` 第 48 行注明的 Blob「内容损坏」界面视图层用例。

## Implementation Design

### 1. 损坏检测、主动核对与运行时停写闸门（D2）

- `apps/desktop/src-tauri/src/store/startup.rs`：
  - 抽出 `pub(crate) fn run_quick_check(path: &Path) -> Result<Vec<String>, String>`（只读打开并执行 `PRAGMA quick_check`，唯一一行 `"ok"` 为通过），供启动检查与用户主动核对共用。
  - 在 `inspect()` 中，无论 `PreviousExit` 是 `Clean` 还是 `Abnormal`，凡打开或读取 `user_version`/`sqlite_schema` 命中 `rusqlite::ErrorCode::DatabaseCorrupt | rusqlite::ErrorCode::NotADatabase`，统一归类为 `StoreStartup::Damaged { findings }`，绝不自动重建。
- `apps/desktop/src-tauri/src/data_area.rs`：
  - 新增 `mark_corrupt_exit(&self) -> Result<(), String>`：写入 `exit.marker = "corrupt:<pid>"`（不匹配 `prepared-quit` 且非空，保证下次启动必然判定 `PreviousExit::Abnormal` 并跑 `PRAGMA quick_check`）。
- `apps/desktop/src-tauri/src/store.rs` & `host.rs`：
  - 新增运行中损坏停写状态（`Arc<Mutex<Option<CoreStoreCorruption>>>`）：
    - `Host::check_store_integrity(&self) -> Result<StoreIntegrityReport, String>`：阻塞线程调用 `run_quick_check(&self.area.core_db())`；若 `!ok` 立刻触发 `halt_on_corruption(findings, "manualCheck")`。
    - 新增 `CoreStore::is_corruption_error(err: &rusqlite::Error) -> bool`（匹配 `DatabaseCorrupt | NotADatabase`）与停写检查：一旦停写锁置位，拒绝后续新写入并中止 `maintenance`、调用 `area.mark_corrupt_exit()`、发出 `EVENT_STORE_CORRUPTION` 事件；`Host::shutdown()` 处于损坏停写态时绝不调用 `exit_cleanly()` 覆盖 `corrupt:<pid>`。

### 2. 移旁命名兼容与 `BlockedStartup` 三选一恢复动作

- `apps/desktop/src-tauri/src/snapshot_restore.rs`：
  - 扩展 `parse_replaced_dir(path)` 兼容 `core-<ms>` 与 `core-<ms>-corrupt` 两种目录名，保证 `storage_usage` 与 `trace_cleanup::in_app_copies` 统一可见。
  - 扩展 `restore()` 支持损坏态移旁后缀 `-corrupt`。
  - 新增 `sideline_for_fresh_store(area: &AppDataArea) -> Result<FreshStoreCreated, String>`：复用同一 `move_aside()` 原语将受损 `core.db`（含 `-wal`/`-shm`/`-journal`）移旁至 `replaced/core-<ms>-corrupt/`（若原文件存在），不触碰 `blobs/`、`backups/`、`ledger/`，清除 `exit.marker` 以便下次干净建库，返回移旁目录路径。
- `apps/desktop/src-tauri/src/host.rs`：
  - 统一恢复能力判定（单源）：
    - `offers_snapshot_restore`：`NewerSchema | MigrationFailed | Damaged | Unreadable | VersionUnreadable`
    - `offers_full_backup_restore`：`NewerSchema | MigrationFailed | Damaged | Unreadable | VersionUnreadable | SnapshotFailed | WriteOpenFailed`
    - `offers_fresh_store`：`Damaged | Unreadable | VersionUnreadable`
  - 在 `BlockedStartup` 上实现：
    - `inspect_full_backup(&self, backup_dir)` → 复用 `full_backup::inspect_backup()`
    - `restore_full_backup(&self, backup_dir)` → 复用 `full_backup::restore_backup(..., corrupt_suffix: is_corrupt)`（写入 `RULES_PENDING`，重启自动重放账本与停用规则）
    - `restore_snapshot(&self, name)` → 已有，损坏态使用 `-corrupt` 移旁后缀
    - `create_fresh_store(&self)` → 仅 `offers_fresh_store` 允许；调用 `sideline_for_fresh_store(&self.area)` 并记宿主日志 `"fresh-store-reset"`；若此前启动被阻断且本次已显式完成移旁恢复，退出时不再把旧损坏异常标记写回覆盖。
- `apps/desktop/src-tauri/src/main.rs`：
  - 将 `inspect_full_backup` 与 `restore_from_full_backup` 统一按 `Host` 或 `BlockedStartup` 分派，不造第二套重复命令。
  - 新增 `create_fresh_store`（仅 `BlockedStartup`，完成后 `app.request_restart()`）、`check_store_integrity`（`Host`）、`store_corruption_status`（`Host`）、`restart_for_recovery`（`Host` 停写态安全重启进入启动恢复门禁）。

### 3. Protocol 与前端界面（三选一恢复门禁 + 主动核对 + Blob 损坏视图用例，D2、D3）

- `crates/protocol/src/app.rs`（同步 `pnpm protocol:gen`）：
  - `StartupReport` 扩展 `full_backup_restore: bool`、`fresh_store_reset: bool`（保留 `snapshot_restore: bool` 兼容）。
  - 新增 `EVENT_STORE_CORRUPTION`、`CoreStoreCorruption`、`StoreIntegrityReport`、`FreshStoreCreated`。
- 前端恢复门禁：`apps/desktop/src/startupRecoveryView.ts` + `startupRecoveryView.test.ts` + `StartupRecoveryPanel.tsx`（在 `App.tsx` 中替代原仅限快照的 `<SnapshotRestorePanel />`）：
  - 清晰呈现三张可选恢复卡片（按宿主 `StartupReport` 能力开关显示）：
    1. **从完整备份恢复**（选目录 → 检验摘要与缺失凭证提示 → 确认 → 移旁并重启）
    2. **从迁移前快照恢复**（复用 `snapshotRestoreView.ts` 列表与确认框）
    3. **新建空库（历史不可用）**（仅损坏态可见；二次确认框写明移旁路径 `replaced/core-<ms>-corrupt/`、历史不可用范围、磁盘文件与钥匙串不动）
- 前端运行时损坏与主动核对：
  - `DataManagementPanel.tsx` + `dataManagementView.ts` 新增「核心库完整性核对」按钮与结果反馈。
  - `App.tsx` 订阅 `EVENT_STORE_CORRUPTION` 并在顶部渲染红色停写横幅（列明发现的问题与「重启并进入恢复页面」按钮）。
- **关闭 `p2.md` 第 48 行 Blob「内容损坏」UI 视图层缺口**：
  - `apps/desktop/src/runsPanelView.ts`：`followClearableContent` 在 `read()` 拒绝时输出 `{ value: undefined, error: String(error) }`（防止旧正常载荷残留）。
  - `apps/desktop/src/runsPanelView.test.ts`：新增测试覆盖 Attempt 请求／响应、ToolCall 输出与 Turn 上下文快照三类 Blob 返回 `"内容损坏：内容与标识不符"` 时的控制器输出，断言 `value === undefined` 且 `error` 明确包含 `"内容损坏"`（不展示篡改字节、不误报 `"内容缺失"`）。

## File Ownership

- **新增**：`apps/desktop/src/StartupRecoveryPanel.tsx`、`apps/desktop/src/startupRecoveryView.ts`、`apps/desktop/src/startupRecoveryView.test.ts`
- **修改**：`apps/desktop/src-tauri/src/store/startup.rs`、`apps/desktop/src-tauri/src/data_area.rs`、`apps/desktop/src-tauri/src/snapshot_restore.rs`、`apps/desktop/src-tauri/src/store.rs`、`apps/desktop/src-tauri/src/host.rs`、`apps/desktop/src-tauri/src/host/shutdown.rs`、`apps/desktop/src-tauri/src/main.rs`、`crates/protocol/src/app.rs`（+ 生成 `packages/protocol/`）、`apps/desktop/src/App.tsx`、`apps/desktop/src/DataManagementPanel.tsx`、`apps/desktop/src/dataManagementView.ts`、`apps/desktop/src/dataManagementView.test.ts`、`apps/desktop/src/startupView.ts`、`apps/desktop/src/startupView.test.ts`、`apps/desktop/src/runsPanelView.ts`、`apps/desktop/src/runsPanelView.test.ts`

## Acceptance Criteria

- [x] 异常退出后损坏库、正常退出后被外部篡改头字节／页字节的 `core.db` 均归类为 `Damaged` 并阻止进入主界面，原库毫发无损、绝不自动重建；启动报告明确启用三项恢复能力。
- [x] 用户主动运行 `check_store_integrity` 在完好库返回 `ok: true`；在损坏库或运行中命中 `SQLITE_CORRUPT`/`SQLITE_NOTADB` 时立即停写、停维护作业、写 `corrupt:<pid>` 标记且正常关闭不抹除该标记，重启必进启动恢复门禁。
- [x] 启动恢复门禁的三种路径均通过端到端验证：
  - (a) 从完整备份恢复：受损库移旁至 `replaced/core-<ms>-corrupt/`，备份安装后重启自动重放账本并停用保存规则；
  - (b) 从迁移前快照恢复：受损库移旁至 `replaced/core-<ms>-corrupt/`，快照安装后重启自动迁移并重放账本；
  - (c) 新建空库（历史不可用）：受损库移旁至 `replaced/core-<ms>-corrupt/`，`blobs/`、`backups/`、`ledger/` 不删，重启后以空库就绪进入欢迎态。
- [x] `parse_replaced_dir`、`storage_usage` 与 `in_app_copies` 正确识别 `replaced/core-<ms>-corrupt/`。
- [x] `runsPanelView.test.ts` 覆盖 Attempt、ToolCall、Turn 上下文三类 Blob「内容损坏」的界面视图层行为（清空旧值、呈现「内容损坏」、绝不伪装「内容缺失」），彻底消除 `p2.md` 第 48 行缺口。
- [x] 完整 `pnpm check` exit 0，含接缝 ① 与接缝 ③ 全部新增自动化测试。

## Comments

- 2026-11-30：从[父规格 150](150-persistence-p2-closing.md)拆出（Wave 2，`Blocked by: 151`，不改动核心库 Schema，采纳确认默认 D2、D3），`Status: ready-for-agent`，`State: open`，发布于集成分支 `int/p2-persistence-closing-150`（基线 `b006bf57d`）。未实现产品、未推送、未写 GitHub。
- 2026-12-01，实现与核验（分支 `ticket/152-core-store-corruption-recovery` @ `409489c04`，含实现 `b18704ca3` 与 Rust 复审修复 `409489c04`，Wave 2，线性快进集成于 `int/p2-persistence-closing-150`，不改动核心库 Schema 承接 v55，待用户接受）：完成 `store/startup.rs::run_quick_check` 共享检查与异常／外部损坏统一归类 `StoreStartup::Damaged`、用户主动 `check_store_integrity` 与 `StoreCorruptionGate` 运行时停写闸门（覆盖主连接写路径及 `Host::search_history`／`CleanupSnapshot`／`TraceSnapshot` 独立只读连接、停维护作业、写 `corrupt:<pid>` 且关闭不抹除、`Lifecycle` `sealed` 标志封口防止恢复竞态）、`BlockedStartup` 三选一恢复门禁（完整备份恢复、迁移前快照恢复、新建空库（历史不可用），受损库移旁 `replaced/core-<ms>-corrupt/`，`restore_lock` 持有期内落盘 `exit_cleanly` 与 `recovered` 标志，`parse_replaced_dir`／`storage_usage`／`in_app_copies` 识别 `-corrupt`）、统一三卡片 `<StartupRecoveryPanel />` + `startupRecoveryView.ts`、`DataManagementPanel` 完整性核对与 `App.tsx` `StoreCorruptionBanner`，以及修复 `runsPanelView.ts::followClearableContent` 失败清旧值并补齐 Attempt／ToolCall／Turn 上下文三类 Blob「内容损坏」前端视图层测试。双路独立核验通过：`verifier-ts`（#222，核验 `b18704ca3` 全部 TS／React 与 Protocol-TS，typecheck、Biome `lint:ts` 251 文件 0/0、Prettier、desktop TS 793/793 与 Vite `build` 通过；`409489c04` 仅改 6 个 Rust 文件，TS 批准自动承接）与 `verifier-rust`（#228，复核 `409489c04` 全部 #223 Rust 修复，`cargo fmt`、`protocol:check`、clippy 0 警告、44/44 ＋ 22/22 定向测试通过）；`409489c04` 通过完整 `pnpm check` exit 0（JS／TS 1,011 通过、Rust 1,540 通过／0 失败／26 ignored）。保持 `State: open（已实现于 int/p2-persistence-closing-150，待用户接受）`；未推送、未写 GitHub。
- 2026-12-01，用户接受并本地合入 `main`：`int/p2-persistence-closing-150` 完成双轴 `code-review` 修复提交 `b6d5634c4`（含共享只读损坏观测器 `ObservedReadOnlyConn` 与 `PreviousExit::CorruptHalt` 单一来源解析），独立终审通过（`review-150-spec` 0 findings #241、`review-150-std` 0 hard violations #242），完整 `pnpm check` exit 0（1,013 JS／TS [desktop 795、Gateway 63、fixtures 155] ＋ 1,542 Rust／0 失败／26 ignored）。用户接受选项 1，`main` 从 `b006bf57d` 快进至 `b6d5634c4`；本地状态置为 `closed`／`completed`（当前以自动证据为主，尚无专项原生 UI 冒烟）；未推送、未写 GitHub。
