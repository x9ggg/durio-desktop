# 持久化 P2 收尾：完整备份恢复、核心库损坏移旁与 FTS5 检索

ID: 150
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-12-01 用户接受）
Assignee: none
Blocked by: none
Parent: 01
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-01 用户接受、本地 closed／completed 并快进合入 main，同步登记 P2 持久化通过；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: b006bf57d
Updated: 2026-12-01（用户接受并快进合入 main）

地图：[durio macOS 初版](../map.md)。本票是 [P2 阶段清单](../../../docs/acceptance/stages/p2.md)中「持久化 P2（票 19）」余下 3 项能力的收尾实施规格，承接[规格 125 数据生命周期](125-data-lifecycle.md)与[规格 141 多项目与多 Workspace 底座](141-multi-project-and-multi-workspace.md)第 3 节交接契约，使用实现票分诊角色。范围与依据来自[票 19 Answer](19-storage.md#answer)（Q11–Q22 及默认值）、[票 15 Answer](15-model-services.md#answer)、[ADR 0001](../../../docs/adr/0001-single-core-store-and-blob-store.md)、[GLOSSARY.md](../../../GLOSSARY.md)、[CODING_STANDARDS.md](../../../CODING_STANDARDS.md)，以及 2026-11-30 确认采纳的 D1–D3 实现级默认收口（见 Comments）。前置决策票均已解决，[141](141-multi-project-and-multi-workspace.md) 已合入 `main`（`b006bf57d`），本票无阻塞。

## Question

在 `main`（`b006bf57d`，`SCHEMA_VERSION = 54`）的现有数据区、快照恢复、撤销与清除账本、多项目与项目清除底座之上，闭环[票 19](19-storage.md#answer)与 [P2 阶段清单](../../../docs/acceptance/stages/p2.md)中「持久化 P2」尚未交付的最后 3 项能力（外加消除 `p2.md` 第 48 行注明的 Blob「内容损坏」界面视图层测试缺口）：

1. **完整备份、从备份恢复与账本重放（票 19 Q12／Q22）**：手动创建带 `manifest.json` 与 SHA-256 校验的完整备份（一致 `core.db` 快照 + 全部当前引用 Blob，排除凭证与派生目录）；从完整备份校验并显式恢复（全局 Q6 活跃执行拦截、当前数据移旁至 `replaced/` 不删、补齐缺失／修复损坏 Blob、补全撤权账本条目并在恢复后自动重放全部清除与撤权、停用保存规则、如实报告缺失凭证引用）。
2. **核心库损坏检测、移旁与恢复（票 19 Q13／Q22）**：异常退出启动 `quick_check`、外部破坏（`SQLITE_CORRUPT`/`SQLITE_NOTADB`）归类、用户主动完整性核对、运行时损坏即时停写并引导进入启动恢复页；统一启动恢复页提供三项显式选择（从完整备份恢复、从迁移前快照恢复、新建空库（历史不可用）），损坏原库移旁至 `replaced/core-<ms>-corrupt/` 绝不自动重建；补齐 Blob「内容损坏」界面视图层用例。
3. **核心库 FTS5 全文检索与清除联动（票 19 Q19／Q22）**：单次前向迁移（v54 → v55）建立基于 `rusqlite` `bundled` FTS5（`tokenize='trigram'`）的全文检索表与外部内容同步触发器，覆盖既有核心实体的可读文本（每条 ≤ 64 KiB，绝不索引原始请求／响应 Blob、完整工具输出、附件与未脱敏秘密），与来源写入、追踪内容清理、追踪彻底清除、项目彻底清除及账本重放同事务原子维护，并交付异步历史检索命令与前端「历史搜索」视图。

## Answer

本规格落实[票 19](19-storage.md#answer)已确认的持久化契约与 2026-11-30 正式确认采纳的 3 项实现级默认收口（D1–D3，详见 Comments）：

- **D1（FTS5 `trigram` 1–2 字短词查询策略，票 153）**：对 1–2 字查询启用受限 `LIKE` 回退（仅查 `fts_document.body`，上限 50 条；已清理／已清除记录已在同事务删除故仍保 0 命中），同时在结果 `mode` 与界面诚实提示「1–2 字短词使用子串扫描，输入 ≥ 3 字启用 FTS5 全文索引」。
- **D2（运行中命中核心库损坏的界面处置路径，票 152）**：即时停写、中止维护作业、写 `corrupt:<pid>` 标记并在顶部停写横幅提供「重启并进入恢复页面」，重启后统一进入三选一启动恢复门禁（`BlockedStartup`），不在运行中主界面另造第二套内嵌恢复 UI。
- **D3（全局「数据管理」与「历史搜索」的 UI 落点，票 151–153）**：「数据管理」作为顶层全局面板挂载在 `App.tsx`（与 `ModelServicePanel`、`ToolchainPanel` 并列）；「历史搜索」作为工作台顶部第 3 个页签（`工作台 / 项目页 / 历史搜索`，无当前项目时也可全局搜索）。

`ready-for-agent` 表示父规格与拆出的 3 张实现子票（[151](151-full-backup-restore-and-revocation-ledger.md)–[153](153-core-store-fts5-and-cleanup-sync.md)）已明确可供排期与实施，**不表示已批准开始实施或「持久化 P2」行已通过**。来源适用顺序为：用户后续明确指示 → 本票 Comments 记录的 2026-11-30 D1–D3 确认默认 → 票 19／15／11／12 的现行 Answer（以[票 40 收口](40-scope-and-acceptance-consolidation.md#answer)为准）→ 本规格正文。

## Problem Statement

在[规格 125](125-data-lifecycle.md)与[规格 141](141-multi-project-and-multi-workspace.md)合入后，持久化层已具备单一核心库 WAL+FULL、内容寻址 Blob 库与回收、迁移前快照与快照恢复、两类追踪清除、Workspace 移除、项目彻底清除与基础账本重放，但在以下 3 处仍存在缺口，阻塞「持久化 P2（票 19）」登记为通过：

1. **缺少完整备份与从备份恢复，且撤权未入账本（票 19 Q12）**：
   - 宿主只有迁移前自动快照（`backups/core-v<ver>-<uuid>.db`，不含 Blob），没有用户可随时导出到外部目录的「完整备份」与「从备份恢复」命令及界面。
   - `ledger::Entry`（`apps/desktop/src-tauri/src/ledger.rs:24-39`）目前仅有 `ContentCleanup`、`Erasure`、`ProjectErasure`；`run_manager.rs` 中的批准撤销（`revoke_approval`）、Workspace 权限规则删除（`remove_workspace_rule`）与模型服务撤权／删除（`change_model_service`）尚未写入账本，导致从备份恢复时可能复活已撤授权或已删除模型服务。
2. **核心库损坏无恢复与新建空库入口，缺少主动与运行时检查（票 19 Q13）**：
   - `host.rs:47-52` 的 `offers_snapshot_restore()` 仅覆盖 `NewerSchema | MigrationFailed`，核心库损坏（`Damaged` / `Unreadable` / `VersionUnreadable`）停在诊断页后用户没有任何恢复或新建空库操作可用。
   - 正常退出后外部损坏 `core.db` 触发 `SQLITE_NOTADB`/`SQLITE_CORRUPT` 当前被归入 `VersionUnreadable`；宿主缺少用户主动发起的 `PRAGMA quick_check` 命令，也缺少运行中触发损坏时的停写保护与引导重启路径。
   - `docs/acceptance/stages/p2.md` 第 48 行注明：Blob「内容损坏」在前端纯视图层缺少用例，且 `runsPanelView.ts:279` 的 `followClearableContent` 在读取报错时仍保留上一次加载成功的 `value`。
3. **缺少核心库 FTS5 全文检索与清除同事务联动（票 19 Q19）**：
   - 核心库尚无 FTS5 索引，用户无法按关键字跨项目／项目内检索历史 Turn、模型最终回复、项目名与 Verification 结论；同时必须以自动化测试证明内容清理、彻底清除、项目清除、账本重放后 FTS 零命中，且已知凭证与大对象 Blob 绝不入索引。

## Solution

以 **2 个依赖波次、3 张垂直实现子票**（[151](151-full-backup-restore-and-revocation-ledger.md)–[153](153-core-store-fts5-and-cleanup-sync.md)）完成收尾，且**只有票 153 推进一次 Schema 迁移（v54 → v55）**，确保 Wave 1 零迁移冲突并行：

- **Wave 1（并行）**：
  - **[151：完整备份、从备份恢复与撤权账本补全](151-full-backup-restore-and-revocation-ledger.md)**：新建 `full_backup.rs`（`create_full_backup`、`inspect_full_backup`、`restore_from_full_backup`）、复用 `snapshot_restore.rs` 共享移旁／安装原语与 `project_erasure.rs` 全局 Q6 `BlockerScope::All`；在 `ledger.rs` 与 `run_manager.rs` 补全撤权与删规则账本写入及幂等重放；在 `App.tsx` 挂载全局 `<DataManagementPanel />`。
  - **[153：核心库 FTS5 全文检索与清除联动](153-core-store-fts5-and-cleanup-sync.md)**：新增前向迁移 v55 建立 `fts_document` + `fts_index`（FTS5 `tokenize='trigram'`）+ 同步触发器并回填既有未清理记录；在来源写入、内容清理、追踪清除、项目清除同事务维护（单条 ≤ 64 KiB）；交付 `search_history` 异步命令（含 1–2 字短词受控回退与诚实标注）与工作台「历史搜索」页签。
- **Wave 2（依赖 151）**：
  - **[152：核心库损坏检测、移旁、启动恢复门禁与 Blob 损坏视图用例](152-core-store-corruption-sideline-and-recovery.md)**：完善启动 `SQLITE_CORRUPT`/`SQLITE_NOTADB` 归类、新增用户主动 `check_store_integrity` 与运行时损坏停写闸门（写 `corrupt:<pid>` 标记并停维护作业）；将启动页升级为三选一恢复门禁（从完整备份恢复、从迁移前快照恢复、新建空库（历史不可用），移旁至 `replaced/core-<ms>-corrupt/`）；修复 `followClearableContent` 报错清旧值并补齐 Blob「内容损坏」前端视图层测试。

## User Stories

1. As a 用户，I want 一键将核心库一致快照与所有被引用的 Blob 备份到我自己选择的外部目录（附带清单与校验和，不含钥匙串凭证与可重建派生目录），so that 我能在升级、换机或重大操作前留下一份可核验的完整本地备份。
2. As a 用户，I want 在恢复完整备份前看到清单校验、Schema 兼容与缺失凭证引用提示，在无活跃执行时把当前核心库安全移旁至 `replaced/` 再恢复，并由应用在重启后自动重放账本里备份之后的清除与撤权，so that 旧备份绝不会复活我已清除的敏感追踪、已彻底清除的项目或已撤销的授权与模型服务。
3. As a 用户，I want 随时手动核对核心库完整性，且无论在异常退出重启还是运行中遇到核心库损坏时，durio 立刻停写、绝不自动重建，并将损坏文件移旁保留，给我明确的「从完整备份恢复」「从迁移前快照恢复」「新建空库（历史不可用）」三选一恢复页面，so that 我不会在不知情下丢数据或覆盖现场。
4. As a 用户，I want 在工作台按中英文子串搜索历史项目名、用户 Turn、模型最终回复与 Verification 结论，并确认已做内容清理、彻底清除或项目清除的内容以及凭证秘密绝不会出现在搜索结果里，so that 日常回溯历史高效可靠且不破坏清除边界。

## Implementation Decisions

### 共同不变量

严格遵守[票 19 Answer](19-storage.md#answer)、[ADR 0001](../../../docs/adr/0001-single-core-store-and-blob-store.md)、[GLOSSARY.md](../../../GLOSSARY.md)与 [CODING_STANDARDS.md](../../../CODING_STANDARDS.md)：

- **一个结论只有一个来源**：活跃执行阻塞判定全部经 `store::project_erasure::execution_blockers(conn, BlockerScope::{Workspace, Project, All})`；Blob 引用列发现全部经 `CoreStore::blob_reference_columns()`；核心库 `PRAGMA quick_check` 全部经 `store::startup::run_quick_check()`。
- **一个决定只放一处**：核心库替换与移旁统一收敛到 `snapshot_restore.rs` 的共享原子移旁／安装／回滚原语；完整备份检验与恢复统一收敛到 `full_backup.rs`，供实时 `Host` 与 `BlockedStartup` 共用；运行时损坏不另造第二套恢复界面，而是停写并借统一启动恢复门禁处理（D2）。
- **在边界解析失败即拒绝**：备份目录落在应用数据区／系统禁区立即拒绝；`manifest.json` 格式错误、版本号不兼容、文件缺失、路径越界、`core.db` 或任意声明 Blob 校验和不符、备份库 `quick_check` 不通过一律拒绝恢复且不改动当前核心库；FTS5 查询文本在宿主边界转义为安全字面量短语，不向前端暴露原始 SQL／FTS 语法错误。
- **结果如实列出被跳过的对象**：备份时若核心库引用的某些 Blob 在磁盘缺失或损坏，不静默忽略也不复制坏字节，如实记入 `manifest.missingBlobs` 并在备份结果与恢复预览中展示；恢复后缺失的钥匙串凭证引用如实按票 15 呈报；1–2 字短词查询如实标注检索模式（D1）。
- **单一 Schema 迁移归属**：只有票 153 推进 `SCHEMA_VERSION`（v54 → v55）；票 151 与票 152 不新增表或列。

### 1. 完整备份、从备份恢复与撤权账本（票 151）

#### 1.1 备份包布局与一致性保障

- **目录与原子落盘**：用户输入／经系统目录面板选择父目录后，先校验其真实路径不等于、不位于也不包含 `AppDataArea`（复用 `ProtectedDirs` 边界核对）；在父目录下创建暂存目录 `durio-backup-<UTC-YYYYMMDD-HHMMSS>-<uuidv7前8位>.partial/`，全部文件写入并 `sync_all()`、目录落盘后原子改名为正式目录；任一步失败清理 `.partial/` 且不留半成品。
- **一致快照与 Blob 冻结**：
  1. 先调用 `blobs.export_hold()` 冻结后台 `Maintenance` 的 Blob 回收。
  2. 以独立只读连接（`SQLITE_OPEN_READ_ONLY` + `busy_timeout(5s)`）对 `area.core_db()` 执行 `VACUUM INTO <staging>/core.db`，落盘并对新快照执行 `PRAGMA quick_check` 与读取 `user_version`。
  3. 在 `<staging>/core.db` 只读连接上调用 `blob_reference_columns()` 枚举此刻被快照实际引用的全部去重 Blob ID；逐份调用 `blobs.get_verified(&id)` 校验 SHA-256 后写入 `<staging>/blobs/<aa>/<id>`（若磁盘缺失或损坏则记入 `missing_blobs`，绝不写入损坏字节）。
  4. 写出 `manifest.json`（`formatVersion: 1`、`appVersion`、`schemaVersion`、`createdAt` UTC ms、`coreDb: { path, bytes, sha256 }`、`blobs: [{ id, path, bytes }]`、`missingBlobs: [{ id, reason }]`、`excluded` 明确排除清单）。
  5. **绝不含**：登录钥匙串凭证、`providers.noindex/`、`index.noindex/`、`copies/`、`ledger/`、`backups/`、`replaced/`、`logs/`。

#### 1.2 撤销与清除账本补全（票 19 Q12）

在 `apps/desktop/src-tauri/src/ledger.rs` 扩展 `Entry`（保持 JSONL 向后兼容，沿用现有提交前先追加并 `sync_all()` 的两段耐久顺序）：

- `ApprovalRevocation { at: i64, approval_id: String }`：在 `run_manager::revoke_approval()` 提交前写入；重放时幂等设置 `approval.revoked_at = coalesce(revoked_at, at)`（仅针对 `state = 'approved'`）。
- `WorkspaceRuleRemoval { at: i64, rule_id: i64, workspace_id: String }`：在 `run_manager::remove_workspace_rule()` 提交前写入；重放时幂等将匹配且未删规则标为 `removed_at = at` 并将 `workspace_rule_set.version + 1`。
- `ModelServiceRevocation { at: i64, service_id: i64, action: ModelServiceLedgerAction }`（`Revoke | Delete`）：在 `run_manager::change_model_service()` 执行 `Revoke` 或 `Delete` 提交前写入；重放语义：
  - `Delete`（终态不可逆）：只要 `service_id` 存在且当前状态非 `Deleted`，插入 `model_service_change(service_id, 'delete', at)`。
  - `Revoke`（可后续重新启用）：只要 `service_id` 存在、当前状态非 `Revoked`/`Deleted`，且恢复出的库内 `model_service_change` 中**不存在** `changed_at >= at` 的变更记录（避免误撤「撤权 → 重新启用 → 再拍新备份」后的有效服务），则插入 `model_service_change(service_id, 'revoke', at)`。
- 现有 `ContentCleanup`、`Erasure`、`ProjectErasure` 保持全量幂等重放；恢复后继续执行 `disable_rules_after_restore()` 停用其余未删规则，双保险防止权限复活。

#### 1.3 备份检验与显式恢复流程

- `inspect_full_backup(backup_dir)`：纯只读校验，不改动任何文件。核对目录非符号链接且不在禁区、`manifest.json` 与 `formatVersion == 1`、路径无越界、`manifest.schemaVersion <= SCHEMA_VERSION` 且 `core.db` 文件头 `user_version <= SCHEMA_VERSION`、`core.db` SHA-256 与 `PRAGMA quick_check == ["ok"]`、全部 `manifest.blobs` 存在且内容 SHA-256 等于其 `id`；读出备份内项目数、Run 数、以及 `model_settings` 引用的命名凭证清单（结合当前钥匙串如实标注哪些引用在本机缺失）。
- `restore_from_full_backup(backup_dir)`：
  - **实时宿主路径（`Host` 就绪）**：先复核 `inspect_full_backup`；再经 `CoreStore::all_execution_blockers()`（`BlockerScope::All`）核查全局全部项目与 Workspace，存在任意活跃 Run／暂停 Run／终端／后台作业／未确认收束进程／在途 Git 操作／恢复中批次时直接拒绝并逐项列出阻塞资源，零文件改动。无阻塞时：先把备份 `core.db` 复制到 `core.db.partial` 落盘校验、将备份中本机缺失或已损坏的 Blob 经 `BlobStore::put` 原子补齐／修复 → 经 `Host::shutdown().await` 停止 `Maintenance`／Gateway／监督器 → `CoreStore::close_for_replacement()` 关闭 `core.db` 文件句柄 → 复用 `snapshot_restore` 共享移旁原语将当前 `core.db`（含 `-wal`/`-shm`/`-journal`）与 `providers.noindex/`（若存在）移旁到 `replaced/core-<ms>/` 并写入 `RULES_PENDING` 标记 → 原子安装 `core.db.partial` → 记宿主日志 `"full-backup-restore"` → 触发 `app.request_restart()`。
  - **重启后自动执行**：复用 `host.rs:332-337` 启动序列——若备份版本低于当前构建先保存迁移前快照再单事务迁移 → `replay_ledger_after_restore()` 重放全部清除与撤权 → `disable_rules_after_restore()` 停用剩余保存规则并清除标记 → `ModelConfig::view()` 按真实钥匙串状态报告缺失凭证引用。

### 2. 核心库损坏检测、移旁、恢复与 Blob 损坏视图用例（票 152）

- **启动损坏归类与检查**：
  - `store/startup.rs` 抽出共享只读函数 `run_quick_check(path: &Path) -> Result<Vec<String>, String>`。
  - 无论上次是否正常退出，只要只读打开或读取 `user_version`/`sqlite_schema` 命中 `ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase`，统一归类为 `StoreStartup::Damaged { findings }`（不再模糊归为 `VersionUnreadable`），绝不自动重建。
- **用户主动核对与运行时停写闸门（D2）**：
  - 新增 `check_store_integrity` 命令（挂载于全局 `<DataManagementPanel />`），经 `run_quick_check(&area.core_db())` 在阻塞线程执行 `PRAGMA quick_check` 并返回 `{ ok, findings, checkedAt }`。
  - 新增 `Host` 级损坏停写闸门：一旦 `check_store_integrity` 发现 `!ok`，或 `CoreStore` 写路径遇到 `DatabaseCorrupt | NotADatabase`，立即：1）置停写标志（后续写操作一律拒绝）；2）中止 `maintenance` 后台任务；3）写入 `exit.marker = "corrupt:<pid>"`（且 `Host::shutdown()` 在停写态下绝不将其改回正常退出标记）；4）发出 `EVENT_STORE_CORRUPTION` 事件在主界面顶部呈现红色停写横幅与「重启并进入恢复页面」按钮。
- **统一三选一启动恢复门禁（`BlockedStartup` + `<StartupRecoveryPanel />`）**：
  - 扩展 `StartupReport` 携带显式恢复能力（`snapshotRestore`、`fullBackupRestore`、`freshStoreReset`），宿主校验与界面呈现使用同一判定函数：
    - `Damaged | Unreadable | VersionUnreadable`：提供全部三项——**(a) 从完整备份恢复**（复用 `full_backup::inspect_backup` / `restore_backup`）、**(b) 从迁移前快照恢复**（列出 `backups/` 或如实提示无快照）、**(c) 新建空库（历史不可用）**（`create_fresh_store`）。
    - `NewerSchema | MigrationFailed`：提供 **(a) 从完整备份恢复** 与 **(b) 从迁移前快照恢复**（不提供新建空库，避免误重置完好库）。
  - 损坏态执行任意恢复或新建空库时，受损 `core.db`（含 `-wal`/`-shm`/`-journal`）一律原子移旁到 `replaced/core-<ms>-corrupt/`（不删除，不触碰 `blobs/`、`backups/`、`ledger/`）；同步扩展 `snapshot_restore::parse_replaced_dir` 识别可选 `-corrupt` 后缀，保持 `storage_usage` 与 `in_app_copies` 一致。
  - 「新建空库（历史不可用）」须经明确二次确认（写明移旁路径、历史不可用范围、磁盘项目文件与钥匙串不动），完成后清除旧异常退出标记、写宿主日志 `"fresh-store-reset"` 并重启进入干净空库欢迎态。
- **消除 `p2.md` 第 48 行 Blob「内容损坏」UI 视图层缺口**：
  - 修正 `apps/desktop/src/runsPanelView.ts:279` 的 `followClearableContent`：读取失败时同步清空 `value: undefined`（不把旧正常内容与损坏报错并排展示）。
  - 在 `apps/desktop/src/runsPanelView.test.ts` 新增覆盖 Attempt 原始请求／响应、ToolCall 输出、Turn 上下文快照三类 Blob 损坏（宿主返回 `"内容损坏：内容与标识不符"`）的前端纯视图层用例，验证不暴露篡改字节、不伪装成「内容缺失」。

### 3. 核心库 FTS5 全文检索与清除联动（票 153）

- **Schema 迁移 v55（唯一迁移，单事务原子执行）**：
  - 新建 `fts_document`（`STRICT` 伴生表，带 `entity_kind`、`entity_id`、`project_id`、`workspace_id`、`task_id`、`run_id`、`turn_id`、`recorded_at`、`body` 与 `(entity_kind, entity_id)` 唯一约束）及外部内容 FTS5 虚表 `fts_index`（`content='fts_document', content_rowid='id', tokenize='trigram'`）与三条同步触发器（`AFTER INSERT` / `AFTER DELETE` / `AFTER UPDATE`）。
  - 迁移事务内回填既有核心库中**未做内容清理**（`r.content_cleared_at IS NULL`）的记录：
    1. `projectTitle`（`project.name`）
    2. `turnInput`（`turn.input`，`run_id = NULL` 以兼容共享 Turn）
    3. `runOutput`（非空 `run.output`）
    4. `verificationCheck`（从 `verification_check.result` 提取 `item_key`、结论、结果说明与问题消息，跳过已清理 Run）
    5. `verificationConfirmation`（`verification_confirmation.note`）
    6. `verificationGap`（`verification_gap_acceptance.conclusion` + `reason`）
  - 迁移回填与运行时写入均施加 **≤ 64 KiB** UTF-8 字符边界截断；测试逆向链 `store.rs::revert_turn_context_workspace_for_test` 顶部挂载 `revert_fts_for_test()`。
- **同事务维护与清除联动**：
  - 写入同步：`open_workspace`（新建项目）与 `rename_project` 同步 `projectTitle`；`accept_in` 同步 `turnInput`；`finish_run` 与 `fail_unfinished_runs`（若有已保存输出）同步 `runOutput`；`record_check`（若 Run 未清理）、`record_confirmation`、`record_gap_acceptance` 同步对应 Verification 结论。全部使用 `ON CONFLICT(entity_kind, entity_id) DO UPDATE`，绝不使用依赖 `recursive_triggers` 的 `INSERT OR REPLACE`。
  - 清除同事务删除：
    - `store/cleanup.rs::clear`：`DELETE FROM fts_document WHERE run_id = ?1 OR turn_id = (SELECT turn_id FROM run WHERE id = ?1)`。
    - `store/erasure.rs::erase`：`DELETE FROM fts_document WHERE run_id = ?1`；`!shared_turn` 时再删 `turn_id = ?1`；`erase_task` 内删 `task_id = ?1`。
    - `store/project_erasure.rs::delete_project_leaf_to_root`：`DELETE FROM fts_document WHERE project_id = ?1`（在删父表前执行，外键完整）；同步更新 `count_project_rows`、`estimate_project_db_bytes`（过滤 `fts_index*` 影子表）及 `all_core_tables_accounted_for_in_project_erasure`。
    - `ledger::replay()` 直接复用上述三处事务方法，因此账本重放自动同步删除 FTS 行。
  - **严格不入索引**：原始请求／响应 Blob（`attempt.*_blob`）、完整工具输出（`tool_call.output_blob`、`tool_step.output_blob`）、附件快照（`turn.prompt_blob`、`turn_context.snapshot_blob`）及已知凭证；全部写入文本均已过宿主脱敏边界。
- **查询 API 与前端「历史搜索」视图（D1、D3）**：
  - `search_history(query: HistorySearchQuery)`（异步 `off_main`，独立只读快照避免阻塞写锁）：
    - `query` 去除首尾空白，空串返回空结果。
    - `>= 3` 个 Unicode 字符：将查询转义为安全 FTS5 字面量短语（`"` 转 `""`）执行 `fts_index MATCH ?`，返回 `mode: 'fts5Trigram'`。
    - `1–2` 个 Unicode 字符：执行受限 `fts_document.body LIKE ? ESCAPE '\'` 回退（`LIMIT <= 50`），返回 `mode: 'shortQueryFallback'` 并在界面诚实提示「1–2 字短词使用子串扫描，输入 ≥ 3 字启用 FTS5 全文索引」。
    - 支持按 `project_id`（当前项目／全部项目）与 `entity_kinds` 筛选，返回命中的项目名、Workspace 标签（含已移除标注）、实体类型、时间、高亮摘要与跳转目标 ID（`projectId`、`runId`、`taskId`）。
  - 前端在 `<Workbench />` 顶部页签增加「历史搜索」（`<HistorySearchPanel />` + `historySearchView.ts`，无当前项目时也可全局搜索）。

### 4. 子票拆解与两波次依赖图（151–153）

```mermaid
flowchart LR
    T151["151 (Wave 1): 完整备份、恢复与撤权账本"]
    T153["153 (Wave 1): 核心库 FTS5 检索与清除联动 (v55)"]
    T152["152 (Wave 2): 核心库损坏检测、移旁与三选一恢复门禁"]

    T151 --> T152
```

| 波次   | 子票                                                                                                              | Blocked by                                              | Schema 变更             | 核心交付                                                                                                                                                                                                           |
| ------ | ----------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------- | ----------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Wave 1 | [151：完整备份、从备份恢复与撤权账本补全](151-full-backup-restore-and-revocation-ledger.md)                       | none                                                    | 无（保持 v54）          | `full_backup.rs`（创建／校验／恢复）、全局 Q6 `BlockerScope::All`、`ledger.rs` 补全撤权／删规则／模型服务撤权删除条目与重放、共享移旁原语、全局 `<DataManagementPanel />`                                          |
| Wave 1 | [153：核心库 FTS5 全文检索与清除联动](153-core-store-fts5-and-cleanup-sync.md)                                    | none                                                    | **唯一迁移：v54 → v55** | `store/fts.rs`、v55 `fts_document` + `fts_index`（`trigram`、≤ 64 KiB）+ 回填、写／清理／彻底清除／项目清除同事务维护、`search_history` 命令与 `<HistorySearchPanel />`                                            |
| Wave 2 | [152：核心库损坏检测、移旁、启动恢复门禁与 Blob 损坏视图用例](152-core-store-corruption-sideline-and-recovery.md) | [151](151-full-backup-restore-and-revocation-ledger.md) | 无（承接 v55）          | 启动 `SQLITE_CORRUPT`/`SQLITE_NOTADB` 归类、用户主动 `check_store_integrity`、运行时停写闸门与 `corrupt:<pid>`、三选一 `<StartupRecoveryPanel />` 与 `replaced/core-<ms>-corrupt/`、Blob「内容损坏」前端视图层测试 |

## Testing Decisions

### 好测试的标准

沿用[规格 125](125-data-lifecycle.md)与[规格 141](141-multi-project-and-multi-workspace.md)原则：只验证外部可观察行为（磁盘备份包目录与校验和、`replaced/` 移旁结果、`ledger/erasures.jsonl` 重放后的核心库与钥匙串状态、损坏启动与运行停写行为、`search_history` 命中与零命中结果、前端纯视图函数输出）。行为变更遵循有效 RED 与变异验证约定（见[测试约定](../../../docs/agents/testing.md)）。

### 共用测试接缝

沿用既有三处接缝，不新增重型夹具：

1. **接缝 ①（宿主模块接口）**：临时 `AppDataArea` + 真实 SQLite `CoreStore` + `BlobStore` + `FakeCredentials` + 真实备份目录，覆盖备份／篡改校验／降级拒绝／Q6 拦截／移旁恢复／全类账本重放、损坏检测／运行时停写／三选一恢复／新建空库、v54→v55 迁移回填／FTS 检索／清理清除零命中／无秘密泄漏。
2. **接缝 ②（Run 编排端到端夹具）**：真实 Gateway + 中继 + 假上游 + 凭证注入，验证 Run 产生的输入／输出与已知秘密经脱敏后 FTS 零明文、以及内容清理／彻底清除／账本重放后 FTS 零命中。
3. **接缝 ③（前端纯视图函数）**：Node 原生 test runner 测试 `dataManagementView.ts`、`startupRecoveryView.ts`、`startupView.ts`、`historySearchView.ts`、`runsPanelView.ts`（含 Blob「内容损坏」用例）。

### 场景落点（对应 `p2.md`「持久化 P2（票 19）」）

| 验收项                            | 子票 | 接缝 | 要证明的                                                                                                                                                                                                                                                                                                            |
| --------------------------------- | ---- | ---- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 完整备份创建与边界                | 151  | ①③   | `VACUUM INTO` 快照 + 全部当前引用 Blob + `manifest.json` 校验和一致；排除钥匙串/`providers.noindex/`/`index.noindex/`/`copies/`/`ledger/`；目标落在 `AppDataArea` 内被拒；缺失或损坏 Blob 如实记入 `missingBlobs`                                                                                                   |
| 备份恢复校验、Q6 拦截与移旁       | 151  | ①③   | 篡改 `core.db` 或任意 Blob、缺文件、高版本 schema（降级）、路径越界均拒绝且不改现库；全局任意活跃 Run／终端／后台作业／Git 操作／恢复中批次触发 Q6 拒绝；空闲恢复将旧库移旁到 `replaced/core-<ms>/` 不删除并补齐缺失 Blob                                                                                           |
| 备份恢复账本重放与缺失凭证        | 151  | ①③   | 备份后执行内容清理、Run 彻底清除、项目彻底清除、批准撤销、Workspace 规则删除、模型服务撤权／删除 → 恢复旧备份并重启重放后上述清除与撤权全部保持生效（零复活）；且「撤权→重启用→新备份」恢复不误撤；备份含缺失钥匙串引用时如实报 `CredentialProblem::Missing`                                                        |
| 核心库损坏检测、停写与三选一恢复  | 152  | ①③   | 异常退出损坏、正常退出外部损坏（`SQLITE_NOTADB`/`SQLITE_CORRUPT`）均阻止进入主界面且绝不自动重建；手动 `check_store_integrity` 与运行中损坏立刻停写、停维护并留 `corrupt:<pid>`；启动恢复页三选一（完整备份恢复、迁移前快照恢复、新建空库）均将损库移旁到 `replaced/core-<ms>-corrupt/`，恢复路径自动重放账本       |
| Blob「内容损坏」UI 视图层         | 152  | ③    | `followClearableContent` 在 Attempt／ToolCall／Turn 上下文 Blob 校验失败时清空旧载荷并直接呈现「内容损坏」，不展示篡改字节、不伪装「内容缺失」                                                                                                                                                                      |
| FTS5 迁移、检索、截断与清除零命中 | 153  | ①②③  | v54 含既有未清理／已清理 Run 升级到 v55 原子回填（已清理 Run 零回填）；中英文 ≥ 3 字命中 `fts5Trigram`、1–2 字命中 `shortQueryFallback` 且特殊字符不报错；超 64 KiB 文本安全截断；原始内容清理／彻底清除／项目清除／账本重放同事务删除 FTS 行后检索零命中；原始请求／响应／工具输出／附件 Blob 与已知凭证绝不入 FTS |

### 原生界面验收（自动证据全绿后在 cmux 执行）

1. **完整备份 → 清除／撤权 → 恢复重放闭环**：配置模型服务并跑通 1 条 Run → 在全局「数据管理」面板创建完整备份到外部临时目录 → 执行追踪彻底清除／项目清除与模型服务撤权 → 从该完整备份恢复并自动重启 → 核实启动诊断显示账本重放、已清除内容与已撤授权未复活、旧库完好留在 `replaced/`、移除钥匙串项后模型服务面板如实提示凭证缺失。
2. **核心库损坏与三选一恢复门禁**：在「数据管理」面板点击「核对核心库完整性」观察通过 → 关闭应用后人为破坏 `core.db` 字节 → 重启观察启动恢复门禁（绝不自动重建），先验证「新建空库（历史不可用）」移旁原库到 `replaced/core-<ms>-corrupt/` 并进入空库欢迎态；再构造损坏库验证经启动门禁「从完整备份恢复」回到原历史。
3. **FTS5 历史搜索与清除零命中**：在工作台「历史搜索」页签分别输入中文 ≥ 3 字、英文子串与 2 字短词验证命中与来源展示 → 对命中 Run 执行「内容清理」后再次检索同关键词确认零命中。

### 工程检查

按实际改动运行完整 `pnpm check`（含 `protocol:check`、`format:check`、`docs:check`、`typecheck`、`build:check`、`lint:rust`、`test`）；验证 `store.rs` 旧版本（v1/v2/v3/v4/v7/v9/v51/v54）升级夹具全部通过。

## Out of Scope

- **计划自动备份与云同步**（票 19 Q12 明确初版不做）。
- **项目记忆（票 18）、扩展准入（票 16）、Evals（票 13）**的专属表、账本条目与 FTS 文档类型：本规格建立可扩展的 `ledger::Entry` 与 `fts_document.entity_kind`，待上述独立规格落地时直接接入，不在本规格造空表。
- **磁盘空间阈值拦截（`< 5 GB` 警告／`< 1 GB` 阻止写入）与 WAL `journal_size_limit` 调优**：已随票 40 收口转入实现默认值／执行生命周期与质量收口范围（`p2.md`「持久化 P2」行不以此为门槛）。
- **Session / Task 独立手动重命名标题功能**：当前核心库无 `session.title`/`task.title` 列，本规格不新增标题编辑 UI。

## Further Notes

### 实施时需要核实的事实

- `CoreStore::close_for_replacement()` 在释放旧 `Connection` 后，确认 SQLite 已彻底关闭 `core.db`／`-wal`／`-shm` 句柄，且 `Host::shutdown()` 在已完成的 `shutdown_result` 上幂等返回、不会在重启退出阶段再写旧库或覆盖 `exit.marker`。
- `rusqlite` `bundled`（`libsqlite3-sys 0.35.0`）的 FTS5 `trigram` 在 `content='fts_document'` 外部内容模式下 `AFTER UPDATE` / `AFTER DELETE` 触发器执行 `INSERT INTO fts_index(fts_index, rowid, body) VALUES('delete', old.id, old.body)` 的精确行为（注意绝不使用会跳过 `DELETE` 触发器的 `INSERT OR REPLACE`）。
- `project_erasure/tests.rs::all_core_tables_accounted_for_in_project_erasure` 与 `store/project_erasure.rs::estimate_project_db_bytes` 对 FTS5 虚表与 4 张影子表（`fts_index*`）的过滤口径保持一致。

### P2 结果登记

全部 3 张子票完成、经独立核验与用户接受后，在 [P2 阶段清单](../../../docs/acceptance/stages/p2.md)登记「责任：持久化 P2（票 19）」为 **通过**（整合规格 125、规格 141 票 149 与本规格票 151–153 的全部 9 项证据，并注销 2026-11-29 备注中的 Blob「内容损坏」视图层缺口）。

### 按需读取入口

- 持久化决议：[票 19 Answer](19-storage.md#answer)、[ADR 0001](../../../docs/adr/0001-single-core-store-and-blob-store.md)、[GLOSSARY.md](../../../GLOSSARY.md)
- 前置实现规格：[规格 125 数据生命周期](125-data-lifecycle.md)、[规格 141 多项目与多 Workspace 底座](141-multi-project-and-multi-workspace.md)
- 编码与测试约定：[CODING_STANDARDS.md](../../../CODING_STANDARDS.md)、[docs/agents/testing.md](../../../docs/agents/testing.md)
- 阶段验收清单：[P2 阶段清单](../../../docs/acceptance/stages/p2.md)

## Comments

- 2026-11-30：承接规格 `141`（`b006bf57d`）发布收尾父规格 `150` 及 3 张实现子票 [151](151-full-backup-restore-and-revocation-ledger.md)–[153](153-core-store-fts5-and-cleanup-sync.md)。所有核心产品语义均已由票 19 Q11–Q22 敲定，以下 3 项位于票 19 授权实现边界内的实现级默认收口（D1–D3）正式确认为本规格默认值并写入正文与子票：
  - **D1（FTS5 `trigram` 1–2 字短词查询策略，票 153）**：采纳推荐默认——对 1–2 字查询启用受限 `LIKE` 回退（仅查 `fts_document.body`，上限 50 条；已清理／已清除记录同事务已删故仍保 0 命中），同时在结果 `mode` 与界面诚实提示「1–2 字短词使用子串扫描，输入 ≥ 3 字启用 FTS5 全文索引」（依据：票 19 Q19 明确授权实现决定是否补 `LIKE` 回退，保障中文两字词立即可搜且不破坏零命中不变量）。
  - **D2（运行中命中核心库损坏的界面处置路径，票 152）**：采纳推荐默认——即时停写、中止维护作业、写 `corrupt:<pid>` 标记并在顶部停写横幅提供「重启并进入恢复页面」，重启后统一进入三选一启动恢复门禁（`BlockedStartup`），不在运行中主界面另造第二套内嵌恢复 UI（依据：`CODING_STANDARDS.md`「一个决定只放一处」）。
  - **D3（全局「数据管理」与「历史搜索」的 UI 落点，票 151–153）**：采纳推荐默认——「数据管理」作为顶层全局面板挂载在 `App.tsx`（与 `ModelServicePanel`、`ToolchainPanel` 并列）；「历史搜索」作为工作台顶部第 3 个页签（`工作台 / 项目页 / 历史搜索`，无当前项目时也可全局搜索），不另建独立弹窗重构既有面板布局。
- 2026-11-30：在基于 `main`（`b006bf57d`）的新建集成分支 `int/p2-persistence-closing-150` 上正式发布父规格 `150` 及 3 张子实现票 [151](151-full-backup-restore-and-revocation-ledger.md)–[153](153-core-store-fts5-and-cleanup-sync.md)（`Parent: 150`、`Stage: P2`、`Status: ready-for-agent`、`State: open`、`Sync: pending`，按 2 波次 DAG 组织：Wave 1 为 `151` ∥ `153`，Wave 2 为 `152` ← `151`）。未实现产品、未推送、未写 GitHub。
- 2026-12-01，两波次集成（`int/p2-persistence-closing-150`，基于 `main` `b006bf57d`，产品提交止于 `409489c04`，`SCHEMA_VERSION = 55`，待用户接受）：完成全部 3 张子票 [151](151-full-backup-restore-and-revocation-ledger.md)–[153](153-core-store-fts5-and-cleanup-sync.md) 的两波次实施、独立双路核验（Rust／Protocol 与 TS／React）与跨票接缝测试；最终产品提交 `409489c04` 通过完整 `pnpm check` exit 0（JS／TS 1,011 通过、Rust 1,540 通过／0 失败／26 ignored，0 失败、0 警告）：
  - Wave 1：[151](151-full-backup-restore-and-revocation-ledger.md)（`ticket/151-full-backup-restore-revocation-ledger` @ `f693de32d`，合并 `94225e506` ＋ 跨票 FTS 账本重放接缝测试 `77c23b359`，`verifier-ts` #206 ＋ `verifier-rust` #207）；[153](153-core-store-fts5-and-cleanup-sync.md)（`ticket/153-core-store-fts5-cleanup-sync` @ `573cc0631`，合并 `ac5b1efbd` ＋ 跨票 FTS 账本重放接缝测试 `77c23b359`，唯一 Schema 迁移 v54 → v55，`verifier-ts` #201 ＋ `verifier-rust` #202）。
  - Wave 2：[152](152-core-store-corruption-sideline-and-recovery.md)（`ticket/152-core-store-corruption-recovery` @ `409489c04`，线性快进，`verifier-ts` #222 ＋ `verifier-rust` #228）。
  - 当前状态：父规格 `150` 保持 `State: open`，子票 `151`–`153` 均保持 `Status: ready-for-agent`、`State: open（已实现于 int/p2-persistence-closing-150，待用户接受）`（均未关闭）。原生界面验收尚未执行；[P2 阶段清单](../../../docs/acceptance/stages/p2.md)「持久化 P2（票 19）」结果登记留待用户接受后执行；`main` 保持在 `b006bf57d` 未改动；未推送、未写 GitHub。
- 2026-12-01，双轴独立代码评审通过、用户接受并快进合入 `main`：在 `int/p2-persistence-closing-150` 完成双轴 `code-review` 修复提交 `b6d5634c4`（完整 SHA `b6d5634c49d1bb2dcfe7c9ce233a6c7e444e4d15`），经独立终审通过：`review-150-spec` 0 findings（#241）、`review-150-std` 0 hard violations（#242）；完整 `pnpm check` exit 0（**1,013 JS／TS** [desktop 795、Gateway 63、fixtures 155] ＋ **1,542 Rust**／0 失败／26 既有 ignored）。用户 2026-12-01 接受选项 1，`main` 从 `b006bf57d` 以 `git merge --ff-only` 快进至 `b6d5634c4`（来源分支 `int/p2-persistence-closing-150` 保留，已合并的 `ticket/151..153` 分支清理），父规格 `150` 与全部子票 `151`–`153` 正式置为本地 `closed`／`completed`，并在 [P2 阶段清单](../../../docs/acceptance/stages/p2.md#结果)追加 `2026-12-01` 行登记「责任：持久化 P2（票 19）」**通过**（如实注明 151–153 当前仅依赖自动证据，尚未补做专项原生 UI 冒烟；未推送、未写 GitHub）。
