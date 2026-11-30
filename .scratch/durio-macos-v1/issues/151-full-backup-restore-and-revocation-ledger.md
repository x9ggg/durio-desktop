# 151：完整备份、从备份恢复与撤权账本补全

ID: 151
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-12-01 用户接受）
Assignee: none
Blocked by: none
Parent: 150
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-01 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: b006bf57d
Updated: 2026-12-01（用户接受并快进合入 main）

父规格：[150：持久化 P2 收尾](150-persistence-p2-closing.md)（Wave 1，与 [153](153-core-store-fts5-and-cleanup-sync.md) 并行；**不改动核心库 Schema**）。依据：[票 19 Answer](19-storage.md#answer)（Q12、Q14、Q22）、[票 15 Answer](15-model-services.md#answer)、[CODING_STANDARDS.md](../../../CODING_STANDARDS.md) 及父规格确认默认 D3。

## Goal

交付用户手动「完整备份」与显式「从备份恢复」全链路（含全局 Q6 活跃执行拦截、安全移旁不删、缺失／损坏 Blob 补齐与诚实报告），并补齐 `ledger/` 对已撤授权（批准撤销、Workspace 权限规则删除、模型服务撤权／删除）的记录与重启重放，落实票 19 Q12「备份恢复不复活已撤授权或已清除内容；凭证不入备份、恢复后缺失引用如实显示」。

## Implementation Design

### 1. 共享原语抽取（单源决策，同时为票 152 铺路）

- `apps/desktop/src-tauri/src/snapshot_restore.rs`：
  - 将内部 `copy_partial` / `move_aside` / `install` / `put_back` 与 `RULES_PENDING` 抽为 `pub(crate)` 共享原语（如 `replace_core_from_partial(area, partial, marker_payload, corrupt_suffix: bool, sideline_providers: bool) -> Result<PathBuf, String>`），`restore()` 与 `full_backup::restore_backup()` 共用同一套原子移旁、落盘与失败回滚逻辑。
- `apps/desktop/src-tauri/src/store/project_erasure.rs`：
  - 为 `BlockerScope` 新增 `All` 变体；对外暴露 `CoreStore::all_execution_blockers(&self) -> rusqlite::Result<Vec<ExecutionBlocker>>`，实时宿主恢复直接复用与 `remove_workspace`/`erase_project` 完全同源的 Q6 阻塞检查。
- `apps/desktop/src-tauri/src/store.rs`：
  - 新增 `pub(crate) fn close_for_replacement(&mut self) -> rusqlite::Result<()>`：将 `self.conn` 替换为 `Connection::open_in_memory()?`，立刻关闭对 `core.db`/`-wal`/`-shm` 的真实文件句柄（不改 Schema）。

### 2. 撤权账本补全（`ledger.rs` + `store/` + `run_manager.rs`）

- `apps/desktop/src-tauri/src/ledger.rs` 新增 3 个 `Entry` 变体（向后兼容既有 JSONL）：
  - `ApprovalRevocation { at: i64, approval_id: String }`
  - `WorkspaceRuleRemoval { at: i64, rule_id: i64, workspace_id: String }`
  - `ModelServiceRevocation { at: i64, service_id: i64, action: ModelServiceLedgerAction }`（`Revoke` | `Delete`）
- `store/approvals.rs` 新增 `revoke_approval_with(..., before_commit)`、`remove_workspace_rule_with(..., before_commit)` 及幂等重放方法 `replay_approval_revocation(approval_id, at)`、`replay_workspace_rule_removal(rule_id, workspace_id, at)`。
- `store/model_settings.rs` 新增 `change_model_service_with(change, before_commit)` 及幂等重放方法 `replay_model_service_revocation(service_id, action, at)`：
  - `Delete`：目标服务存在且非 `Deleted` 时写入 `'delete'`。
  - `Revoke`：目标服务存在、当前非 `Revoked`/`Deleted`，且 `model_service_change` 中无 `changed_at >= at` 记录时写入 `'revoke'`（避免误撤「撤权 → 重启用 → 新备份」中的有效服务）。
- `run_manager.rs`：在 `revoke_approval`、`remove_workspace_rule`、`change_model_service`（`Revoke | Delete`）中沿用提交前先写账本落盘的两段语义；账本写入失败则事务回滚、不生效。
- `ledger::replay()`：重放全部 6 类条目并返回实际生效条数；重复重放幂等返回 0。

### 3. 完整备份创建、检验与恢复（`apps/desktop/src-tauri/src/full_backup.rs`）

- `create_backup(area, blobs, protected, parent_dir, app_version) -> Result<FullBackupCreated, String>`：
  1. 校验 `parent_dir` 存在且为真实目录，且解析链接后不等于、不位于也不包含 `area.root()` 及系统／凭证禁区。
  2. 持 `let _hold = blobs.export_hold();` 防止后台维护回收在途 Blob。
  3. 创建 `<parent>/durio-backup-<YYYYMMDD-HHMMSS>-<uuidv7前8位>.partial/`。
  4. 独立只读连接（`busy_timeout(5s)`）执行 `VACUUM INTO <staging>/core.db`，`sync_all`，复核 `PRAGMA quick_check == ["ok"]` 并读取 `user_version` 与 SHA-256。
  5. 打开 `<staging>/core.db` 只读连接，经 `blob_reference_columns()` 查出全部被实际引用的去重 Blob ID；逐份调用 `blobs.get_verified(&id)` 校验后落盘到 `<staging>/blobs/<aa>/<id>`；缺失或损坏的如实写入 `missing_blobs`（绝不写入坏字节）。
  6. 写出 `manifest.json`（`formatVersion: 1`、`appVersion`、`schemaVersion`、`createdAt`、`coreDb`、`blobs`、`missingBlobs`、`excluded`）并 `sync_all`，原子改名 `.partial` → 正式目录；失败时清理 `.partial`。
- `inspect_backup(backup_dir, area, supported_schema, model_sources) -> Result<FullBackupInspection, String>`：
  - 校验非符号链接目录且不重叠 `area.root()`；校验 `manifest.json`、`formatVersion == 1`、manifest 相对路径无 `..`/绝对路径逃逸、`schemaVersion <= supported_schema` 且 `core.db` 文件头 `user_version <= supported_schema`、`core.db` SHA-256 与 `PRAGMA quick_check`、全部 `manifest.blobs` 存在且内容 SHA-256 == `id`。
  - 任一不通过返回 `valid: false` 与明确 `refusal`（降级拒绝、校验和不符、文件缺失、损坏等）。
  - 校验通过时只读统计项目数、Workspace 数、Run 数，并读取备份内 `model_settings` 命名凭证引用，结合 `model_sources` 实时核查钥匙串，如实标出哪些凭证引用在本机缺失（绝不读取或暴露秘密明文）。
- `restore_backup(area, blobs, backup_dir, supported_schema, corrupt_suffix) -> Result<FullBackupRestored, String>`：
  - 复核校验 → 复制 `core.db` 至 `core.db.partial` 落盘并复核 SHA-256 → 逐份核对目标 `blobs/`：缺失或现有文件校验损坏时以备份已校验字节经 `BlobStore::put` 原子补齐／修复（已有完好 Blob 保持不动）→ 调用共享 `snapshot_restore::replace_core_from_partial(..., sideline_providers: true)` 将当前 `core.db`（含 `-wal`/`-shm`/`-journal`）与 `providers.noindex/`（若存在）移旁至 `replaced/core-<ms>/`（损坏时带 `-corrupt`）并落盘 `RULES_PENDING` 标记 → 原子安装新 `core.db` → 追加宿主日志 `"full-backup-restore"`。
- `Host::restore_from_full_backup(&self, backup_dir)`：
  - 序列化保护（防并发恢复／退出）→ 检验备份 → 核查 `all_execution_blockers()`（有活跃执行返回 `Refused { ActiveExecutions { blockers } }`，零改动）→ 准备 `core.db.partial` 与补齐 Blob → `self.shutdown().await` 停止 `Maintenance`／Gateway／监督器 → `CoreStore::lock(&store)?.close_for_replacement()` → 执行原子移旁安装 → Tauri 命令层触发 `app.request_restart()`。

### 4. Protocol、Tauri 命令与前端全局「数据管理」面板（D3）

- `crates/protocol/src/app.rs`（同步 `pnpm protocol:gen`）：新增 `BackupBlobGap`、`BackupCredentialRef`、`FullBackupCreated`、`FullBackupInspection`、`FullBackupRestoreRefusal`、`FullBackupRestoreOutcome`。
- `apps/desktop/src-tauri/src/main.rs`：新增 `create_full_backup`（弹出目录面板选择目标父目录）、`inspect_full_backup`（弹出目录面板选择备份目录或接受指定路径）、`restore_from_full_backup(backup_dir)`（支持 `Host`，预留票 152 接入 `BlockedStartup`）。
- 前端：`apps/desktop/src/dataManagementView.ts` + `dataManagementView.test.ts` + `DataManagementPanel.tsx`（挂载到 `App.tsx` 中 `<ToolchainPanel />` 下方）：
  - 「创建完整备份…」按钮与结果卡片（展示备份路径、大小、Blob 数量、排除项说明，及若有 `missingBlobs` 时的诚实跳过告警）。
  - 「从完整备份恢复…」按钮 → 展示校验结果与确认对话框（备份时间、schema 版本、项目／Run 数量、缺失凭证提醒、移旁保留至 `replaced/` 说明、自动重放账本与停用审批规则说明、Q6 阻塞清单）→ 确认恢复后自动重启。
  - 预留清晰分节供票 152 挂载「核心库完整性核对」。

## File Ownership

- **新增**：`apps/desktop/src-tauri/src/full_backup.rs`、`apps/desktop/src-tauri/src/full_backup/tests.rs`、`apps/desktop/src/DataManagementPanel.tsx`、`apps/desktop/src/dataManagementView.ts`、`apps/desktop/src/dataManagementView.test.ts`
- **修改**：`apps/desktop/src-tauri/src/ledger.rs`、`apps/desktop/src-tauri/src/snapshot_restore.rs`、`apps/desktop/src-tauri/src/store/approvals.rs`、`apps/desktop/src-tauri/src/store/model_settings.rs`、`apps/desktop/src-tauri/src/store/project_erasure.rs`（仅加 `BlockerScope::All`）、`apps/desktop/src-tauri/src/store.rs`（仅加 `close_for_replacement`）、`apps/desktop/src-tauri/src/run_manager.rs`（撤权写账本）、`apps/desktop/src-tauri/src/host.rs`、`apps/desktop/src-tauri/src/main.rs`、`crates/protocol/src/app.rs`（+ 生成 `packages/protocol/`）、`apps/desktop/src/App.tsx`、`apps/desktop/src/startupView.ts`

## Acceptance Criteria

- [x] 手动创建完整备份生成含 `manifest.json`、`core.db` 与全部当前引用 `blobs/` 的独立目录，全部 SHA-256 校验通过；备份中绝不含钥匙串凭证、`providers.noindex/`、`index.noindex/`、`copies/`、`ledger/`、`backups/`、`replaced/`、`logs/`；备份目标位于或包含 `AppDataArea` 时被拒绝；若存在缺失／损坏 Blob，备份如实列入 `missingBlobs` 而不复制坏字节。
- [x] `inspect_full_backup` 对缺失文件、篡改 `core.db`、篡改任意 Blob、路径逃逸、高版本 schema（降级）均明确拒绝；对合法备份准确报告统计与本机缺失的钥匙串凭证引用。
- [x] 实时宿主存在任意未结束／暂停 Run、运行中终端／后台作业、未确认收束进程、在途 Git 操作或恢复中批次时，`restore_from_full_backup` 拒绝恢复并逐项列出阻塞资源，当前核心库零改动。
- [x] 空闲恢复将当前 `core.db`（含 `-wal`/`-shm`/`-journal`）与 `providers.noindex/` 安全移旁到 `replaced/core-<ms>/`（绝不删除），补齐缺失／修复损坏 Blob，安装备份库；重启后自动完成必要迁移、重放全部账本条目（内容清理、Run 彻底清除、项目彻底清除、批准撤销、Workspace 规则删除、模型服务撤权与删除）并停用剩余保存规则，备份后的清除与撤权均不复活；「撤权→重启用→新备份」恢复不误撤有效服务；缺失钥匙串引用在 `ModelServicePanel` 如实显示 `CredentialProblem::Missing`。
- [x] 完整 `pnpm check` exit 0，含接缝 ① 与接缝 ③ 全部新增自动化测试。

## Comments

- 2026-11-30：从[父规格 150](150-persistence-p2-closing.md)拆出（Wave 1，与 [153](153-core-store-fts5-and-cleanup-sync.md) 并行，不改动核心库 Schema，采纳确认默认 D3），`Status: ready-for-agent`，`State: open`，发布于集成分支 `int/p2-persistence-closing-150`（基线 `b006bf57d`）。未实现产品、未推送、未写 GitHub。
- 2026-12-01，实现与核验（分支 `ticket/151-full-backup-restore-revocation-ledger` @ `f693de32d`，Wave 1，合并提交 `94225e506` ＋ 跨票 FTS 账本重放接缝测试 `77c23b359` 集成于 `int/p2-persistence-closing-150`，不改动核心库 Schema，待用户接受）：完成 `snapshot_restore.rs` 共享原子移旁／安装原语、`store/project_erasure.rs` 全局 Q6 `BlockerScope::All`、`CoreStore::close_for_replacement()`、撤权账本补全（`ApprovalRevocation`、`WorkspaceRuleRemoval`、`ModelServiceRevocation` 两段耐久写入与幂等重放）、`full_backup.rs` 创建／校验／恢复（`VACUUM INTO` 快照、引用 Blob SHA-256 校验与 `missingBlobs` 诚实报告、WAL 与 sidecar 拒绝、`Host::full_backup_op` 并发保护与 `Lifecycle::seal_if_idle` 封口、移旁 `replaced/core-<ms>/` 与缺失／损坏 Blob 补齐）、Protocol 与 Tauri 命令及全局 `<DataManagementPanel />`（`isDataManagementBusy` 单源忙碌门禁与 `inFlightRef`/`mountedRef` 防护）。双路独立核验通过：`verifier-ts`（#206，复核 `f693de32d` 全部 #197 修复，typecheck、Biome `lint:ts` 245 文件 0/0、Prettier、desktop TS 776/776 与 Vite `build` 通过）与 `verifier-rust`（#207，复核 `f693de32d` 全部 #199 修复，`cargo fmt`、`protocol:check`、clippy 0 警告、49/49 定向测试含 `full_backup::tests::*` 12/12 与 `quit_commands`／账本重放 3/3 通过）；跨票接缝测试 `77c23b359` 证明完整备份恢复＋账本重放后 FTS5 零命中；Wave 2 完成后集成分支 `409489c04` 通过完整 `pnpm check` exit 0（JS／TS 1,011 通过、Rust 1,540 通过／0 失败／26 ignored）。保持 `State: open（已实现于 int/p2-persistence-closing-150，待用户接受）`；未推送、未写 GitHub。
- 2026-12-01，用户接受并本地合入 `main`：`int/p2-persistence-closing-150` 完成双轴 `code-review` 修复提交 `b6d5634c4`（含 `create_full_backup` 接入 `StoreCorruptionGate`、`describeRestoreOutcome` 诚实呈现缺失／损坏 Blob 与 `service_state` 去重），独立终审通过（`review-150-spec` 0 findings #241、`review-150-std` 0 hard violations #242），完整 `pnpm check` exit 0（1,013 JS／TS [desktop 795、Gateway 63、fixtures 155] ＋ 1,542 Rust／0 失败／26 ignored）。用户接受选项 1，`main` 从 `b006bf57d` 快进至 `b6d5634c4`；本地状态置为 `closed`／`completed`（当前以自动证据为主，尚无专项原生 UI 冒烟）；未推送、未写 GitHub。
