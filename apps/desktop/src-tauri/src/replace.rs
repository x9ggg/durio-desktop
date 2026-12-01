//! 全局替换、两段式手动代码检查点与撤销替换宿主服务（票 157、票 19 Q10）。
//!
//! - 预览与执行共用 [`crate::project_files::search`] 同源匹配器（含正则捕获组与脏缓冲实时文本）；
//! - 写盘前经 [`Buffers::inspect_and_reserve_for_replace`] 取得并持有 `EditorWrite` 交接直至落盘
//!   （不走通用 `WriteFirst`：预览后变脏跳过写盘，撤销遇脏判为 Held）；
//! - 遵循两段式耐久顺序：先落全部 `before_blob` 与逐文件 `pending` 意图再写盘，持久化失败立即中止；
//! - 磁盘写回保留原 UTF-8／UTF-16 BOM、非 BMP 字符与未改动行混合行尾；
//! - 撤销替换执行三重预检（磁盘版本、`DirectoryIdentity`、实时编辑器非脏），默认整批暂缓零写入，
//!   「仅恢复干净项」临发布仍逐项复核，重复撤销幂等。

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs::File;
use std::io::{self, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use durio_platform::DirectoryIdentity;
use durio_protocol::app::{
    FileRefusal, FileVersion, SearchLimit, SearchQuery, SearchStats, TextEncoding, UnreadablePath,
};
use durio_protocol::replace::{
    ApplyReplaceOutcome, ApplyReplaceRequest, DirtyBufferInput, ReplaceAppliedItem,
    ReplaceEntryStatus, ReplaceFailedItem, ReplaceFilePreview, ReplaceFileTarget,
    ReplaceMatchPreview, ReplaceOperationStatus, ReplaceOperationSummary, ReplacePreviewOutcome,
    ReplacePreviewRequest, ReplacePreviewSource, ReplaceRestoredItem, ReplaceSkipReason,
    ReplaceSkippedItem, ReplaceUndoConflict, ReplaceUndoConflictReason, ReplaceUndoMode,
    ReplaceUndoRefusal, ReplaceUndoStatus, UndoReplaceOutcome, UndoReplaceRequest,
};
use globset::GlobSet;
use regex::Regex;
use rustix::fs::{self as at_fs, FileType, Mode, OFlags, RawMode};

use crate::blob_store::{BlobRef, BlobStore};
use crate::buffers::{Buffers, EditorWrite};
use crate::checkpoint_retention::{
    LIMITS as RETENTION_LIMITS, Limits as RetentionLimits, Retention,
};
use crate::editor::{
    Decoded, EDIT_BYTES, decode, editable_encoding, encode_preserving_eol, line_endings, version,
};
use crate::project_files::search::{
    SearchInputError, apply_spans, compile_globs, compile_pattern, scan_text,
};
use crate::project_files::{
    Limits, ProjectFiles, SEARCH_LIMITS, ScopedRoot, relative, relative_to, walk_failure, walker,
};
use crate::shared::now_millis;
use crate::store::{
    BeginUndoOutcome, CoreStore, NewReplaceEntry, NewReplaceOperation, StoredReplaceEntry,
    UndoAttemptItem, UndoItemOutcome,
};
use crate::workspace::{Workbench, access_problem};
use crate::workspace_files::{RegisteredRoot, require_version};
use crate::write_lease::{WriteCoordinator, WriteScope};

/// 读取某 Workspace 当前正被活跃 Run 写入的相对路径集合；产品中接 `RunManager::busy_files`，测试可注入。
pub type BusyProvider = Arc<dyn Fn(&str) -> Vec<String> + Send + Sync>;

/// 崩溃重启核对一条悬停替换操作的分类结论。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplaceRecoveryKind {
    NotStarted,
    PartiallyApplied,
    Unknown,
}

/// 崩溃重启核对单条替换操作的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReconciledReplaceOperation {
    pub operation_id: String,
    pub kind: ReplaceRecoveryKind,
    pub not_started_entries: u32,
    pub applied_entries: u32,
    pub unknown_entries: u32,
}

#[cfg(test)]
pub type PhaseHook = Box<dyn Fn(&str) + Send + Sync>;

pub struct ReplaceService {
    store: Arc<Mutex<CoreStore>>,
    blobs: Arc<BlobStore>,
    workbench: Arc<Workbench>,
    project_files: Arc<ProjectFiles>,
    buffers: Arc<Buffers>,
    writes: Arc<WriteCoordinator>,
    busy: BusyProvider,
    retention_limits: RetentionLimits,
    #[cfg(test)]
    pub before_disk_write: std::sync::OnceLock<PhaseHook>,
    #[cfg(test)]
    pub before_undo_write: std::sync::OnceLock<PhaseHook>,
}

impl ReplaceService {
    pub fn new(
        store: Arc<Mutex<CoreStore>>,
        blobs: Arc<BlobStore>,
        workbench: Arc<Workbench>,
        project_files: Arc<ProjectFiles>,
        buffers: Arc<Buffers>,
        writes: Arc<WriteCoordinator>,
        busy: BusyProvider,
    ) -> Self {
        Self::with_retention_limits(
            store,
            blobs,
            workbench,
            project_files,
            buffers,
            writes,
            busy,
            RETENTION_LIMITS,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn with_retention_limits(
        store: Arc<Mutex<CoreStore>>,
        blobs: Arc<BlobStore>,
        workbench: Arc<Workbench>,
        project_files: Arc<ProjectFiles>,
        buffers: Arc<Buffers>,
        writes: Arc<WriteCoordinator>,
        busy: BusyProvider,
        retention_limits: RetentionLimits,
    ) -> Self {
        Self {
            store,
            blobs,
            workbench,
            project_files,
            buffers,
            writes,
            busy,
            retention_limits,
            #[cfg(test)]
            before_disk_write: Default::default(),
            #[cfg(test)]
            before_undo_write: Default::default(),
        }
    }

    /// 预览全局替换（同源匹配器；默认使用 `SEARCH_LIMITS`）。
    pub fn preview(
        &self,
        request: &ReplacePreviewRequest,
    ) -> Result<ReplacePreviewOutcome, String> {
        self.preview_within(request, SEARCH_LIMITS)
    }

    /// 按给定上限预览全局替换（上限跨根累加；支持测试确定性触发上限）。
    pub fn preview_within(
        &self,
        request: &ReplacePreviewRequest,
        limits: Limits,
    ) -> Result<ReplacePreviewOutcome, String> {
        let (pattern, include, exclude) = match prepare_query(&request.query) {
            Ok(compiled) => compiled,
            Err(err) => return Ok(err.into_preview_outcome()),
        };
        let resolved = match self
            .project_files
            .resolve_scope(request.query.scope.as_ref())?
        {
            Ok(resolved) => resolved,
            Err(reason) => return Ok(ReplacePreviewOutcome::Refused { reason }),
        };
        let mut runner = PreviewRunner::new(
            pattern,
            include,
            exclude,
            &request.replacement,
            request.query.regex,
            limits,
            self.workbench.protected(),
            resolved.skipped,
            &request.dirty_buffers,
            &self.busy,
        );
        runner.scan_roots(&resolved.roots, request.query.include_ignored);
        Ok(runner.finish())
    }

    /// 列出项目最近的替换操作摘要（供界面展示「撤销替换」入口与状态）。
    pub fn recent_operations(
        &self,
        project_id: &str,
        limit: usize,
    ) -> Result<Vec<ReplaceOperationSummary>, String> {
        CoreStore::lock(&self.store)?
            .recent_replace_operations(project_id, limit)
            .map_err(|e| format!("读取替换历史失败：{e}"))
    }

    /// 崩溃重启后核对所有悬停在 `pending` 状态的替换操作，按磁盘实际字节分类为
    /// `NotStarted`／`PartiallyApplied`／`Unknown`，绝不伪造已应用。
    pub fn reconcile_pending(&self) -> Result<Vec<ReconciledReplaceOperation>, String> {
        let pending = CoreStore::lock(&self.store)?
            .pending_replace_operations()
            .map_err(|e| format!("读取未完成替换记录失败：{e}"))?;
        let mut reconciled = Vec::with_capacity(pending.len());
        let now = now_millis();
        for op in pending {
            let entries = CoreStore::lock(&self.store)?
                .replace_entries(&op.id)
                .map_err(|e| format!("读取替换条目失败：{e}"))?;
            reconciled.push(self.reconcile_one_operation(&op.id, &entries, now)?);
        }
        Ok(reconciled)
    }

    fn reconcile_one_operation(
        &self,
        operation_id: &str,
        entries: &[StoredReplaceEntry],
        now: i64,
    ) -> Result<ReconciledReplaceOperation, String> {
        let mut not_started = 0u32;
        let mut applied = 0u32;
        let mut unknown = 0u32;
        for entry in entries {
            match entry.status {
                ReplaceEntryStatus::Applied => applied += 1,
                ReplaceEntryStatus::Pending => {
                    let unchanged = entry_matches_before_on_disk(entry);
                    let (next_status, reason) = if unchanged {
                        not_started += 1;
                        (
                            ReplaceEntryStatus::NotStarted,
                            "崩溃恢复核对：磁盘仍为替换前版本，未写入",
                        )
                    } else {
                        unknown += 1;
                        (
                            ReplaceEntryStatus::Unknown,
                            "崩溃恢复核对：磁盘已不同于替换前版本或无法核对，实际结果未知",
                        )
                    };
                    CoreStore::lock(&self.store)?
                        .record_replace_entry_outcome(
                            entry.id,
                            next_status,
                            None,
                            0,
                            Some(reason),
                            now,
                        )
                        .map_err(|e| format!("更新崩溃核对条目失败：{e}"))?;
                }
                ReplaceEntryStatus::Unknown => unknown += 1,
                _ => {}
            }
        }
        let (kind, op_status) = if applied > 0 {
            (
                ReplaceRecoveryKind::PartiallyApplied,
                ReplaceOperationStatus::PartiallyApplied,
            )
        } else if unknown > 0 {
            (
                ReplaceRecoveryKind::Unknown,
                ReplaceOperationStatus::Unknown,
            )
        } else {
            (
                ReplaceRecoveryKind::NotStarted,
                ReplaceOperationStatus::NotStarted,
            )
        };
        CoreStore::lock(&self.store)?
            .finish_replace_operation(operation_id, op_status, now)
            .map_err(|e| format!("更新崩溃核对操作状态失败：{e}"))?;
        Ok(ReconciledReplaceOperation {
            operation_id: operation_id.to_owned(),
            kind,
            not_started_entries: not_started,
            applied_entries: applied,
            unknown_entries: unknown,
        })
    }

    /// 执行磁盘全局替换：
    /// 1. 取得并持有实时 `EditorWrite` 交接与 `WriteCoordinator` 发布租约；
    /// 2. 逐项核对 Workspace 身份、非脏缓冲、busy 策略、原预览 `FileVersion` 与可编辑性；
    /// 3. 核对 5 GB 共享检查点容量并在 Phase 1 先落 `before_blob` 与逐文件 `pending` 意图；
    /// 4. Phase 2 逐文件保留 BOM 与混合行尾写盘并立即写结局，持久化失败立即中止、零新写盘。
    pub async fn apply(
        &self,
        request: &ApplyReplaceRequest,
    ) -> Result<ApplyReplaceOutcome, String> {
        let (pattern, _, _) = match prepare_query(&request.query) {
            Ok(compiled) => compiled,
            Err(err) => return Ok(err.into_apply_outcome()),
        };
        if request.targets.is_empty() {
            return Ok(ApplyReplaceOutcome::Refused {
                detail: "没有待写入磁盘的替换目标".to_owned(),
            });
        }
        let force_busy: HashSet<(&str, &str)> = request
            .force_busy_targets
            .iter()
            .map(|t| (t.workspace_id.as_str(), t.path.as_str()))
            .collect();

        // 阶段 1：按 workspace_id 排序先取得全部 EditorWrite 交接（期间绝不持有任何 Publication 租约），
        // 避免跨多重叠 Workspace 等待 WebView 探针期间与并发 protect_baseline 发生 AB-BA 死锁。
        let ws_ids = distinct_workspace_ids(&request.targets);
        let mut ws_info: HashMap<String, WorkspaceApplyCtx> = HashMap::new();
        let mut editor_leases: Vec<EditorWrite<'_>> = Vec::new();
        let mut reserved_ws = Vec::new();
        let mut dirty_abs: HashSet<String> = HashSet::new();

        for ws_id in &ws_ids {
            let Some((ws, recorded_id)) = self.workbench.registration_of(ws_id)? else {
                continue;
            };
            if ws.project_id != request.project_id {
                continue;
            }
            let abs_targets = collect_abs_targets(&ws.root_path, ws_id, &request.targets);
            let (dirty, editor_write) = match self
                .buffers
                .inspect_and_reserve_for_replace(ws_id, &abs_targets)
                .await
            {
                Ok(res) => res,
                Err(err) => {
                    return Ok(ApplyReplaceOutcome::Refused {
                        detail: String::from(err),
                    });
                }
            };
            dirty_abs.extend(dirty);
            editor_leases.push(editor_write);
            reserved_ws.push((ws_id.clone(), ws, recorded_id));
        }

        // 阶段 2：单次原子取得全部目标 Workspace 的 Publication 租约，随后在持锁状态下复核路径、身份与可用性。
        let pub_scopes: Vec<WriteScope> = reserved_ws
            .iter()
            .map(|(_, ws, recorded_id)| WriteScope::new(&ws.root_path, *recorded_id))
            .collect();
        let pub_leases = self.writes.publish_all_async(pub_scopes).await;

        for (ws_id, ws, recorded_id) in reserved_ws {
            let Some((live_ws, live_id)) = self.workbench.registration_of(&ws_id)? else {
                ws_info.insert(
                    ws_id,
                    WorkspaceApplyCtx {
                        root_path: ws.root_path,
                        identity: recorded_id,
                        busy_set: HashSet::new(),
                        unavailable: Some(refusal_detail(&FileRefusal::NoWorkspace)),
                    },
                );
                continue;
            };
            if live_ws.root_path != ws.root_path || live_id != recorded_id {
                ws_info.insert(
                    ws_id,
                    WorkspaceApplyCtx {
                        root_path: live_ws.root_path,
                        identity: live_id.or(recorded_id),
                        busy_set: HashSet::new(),
                        unavailable: Some(
                            "工作目录在准备写盘期间发生路径或对象身份变更，已跳过".to_owned(),
                        ),
                    },
                );
                continue;
            }
            match Workbench::verify_registered_available(live_ws, live_id) {
                Ok(live_ws) => {
                    let busy_set: HashSet<String> = (self.busy)(&ws_id).into_iter().collect();
                    ws_info.insert(
                        ws_id,
                        WorkspaceApplyCtx {
                            root_path: live_ws.root_path,
                            identity: live_id.or(recorded_id),
                            busy_set,
                            unavailable: None,
                        },
                    );
                }
                Err(reason) => {
                    ws_info.insert(
                        ws_id,
                        WorkspaceApplyCtx {
                            root_path: ws.root_path,
                            identity: recorded_id,
                            busy_set: HashSet::new(),
                            unavailable: Some(refusal_detail(&reason)),
                        },
                    );
                }
            }
        }

        let now = now_millis();
        let mut prepared_writes: Vec<PreparedDiskWrite> = Vec::new();
        let mut skipped: Vec<ReplaceSkippedItem> = Vec::new();
        let mut db_entries: Vec<NewReplaceEntry> = Vec::new();
        let mut prepared_to_db_idx: Vec<usize> = Vec::new();
        let mut seen_targets: HashSet<(&str, &str)> = HashSet::new();

        for target in &request.targets {
            if !seen_targets.insert((target.workspace_id.as_str(), target.path.as_str())) {
                continue;
            }
            let seq = db_entries.len() as u32;
            match self.preflight_apply_target(
                target,
                &ws_info,
                &dirty_abs,
                &force_busy,
                &pattern,
                &request.replacement,
                request.query.regex,
            ) {
                Ok(mut write) => {
                    write.seq = seq;
                    prepared_to_db_idx.push(db_entries.len());
                    db_entries.push(NewReplaceEntry {
                        seq,
                        workspace_id: write.workspace_id.clone(),
                        root_path: write.root_path.clone(),
                        root_identity: Some(write.root_identity),
                        rel_path: write.rel_path.clone(),
                        before_blob: None, // 在写入 BlobStore 后填入
                        expected_before: write.expected_before.clone(),
                        encoding: write.encoding,
                        mixed_eol: write.mixed_eol,
                        status: ReplaceEntryStatus::Pending,
                        skip_reason: None,
                        ended_at: None,
                    });
                    prepared_writes.push(write);
                }
                Err(skip) => {
                    let (root_path, root_identity, recordable) =
                        match ws_info.get(&target.workspace_id) {
                            Some(ctx) => (ctx.root_path.clone(), ctx.identity, true),
                            None => (String::new(), None, false),
                        };
                    if recordable && !target.path.is_empty() {
                        db_entries.push(NewReplaceEntry {
                            seq,
                            workspace_id: target.workspace_id.clone(),
                            root_path,
                            root_identity,
                            rel_path: target.path.clone(),
                            before_blob: None,
                            expected_before: target.expected_version.clone(),
                            encoding: TextEncoding::Utf8,
                            mixed_eol: false,
                            status: ReplaceEntryStatus::Skipped,
                            skip_reason: Some(skip.detail.clone()),
                            ended_at: Some(now),
                        });
                    }
                    skipped.push(*skip);
                }
            }
        }

        // 若没有任何可写盘文件，不污染检查点与 Blob，仍如实返回全部跳过明细。
        if prepared_writes.is_empty() {
            let op_id = uuid::Uuid::now_v7().to_string();
            let status = if skipped.is_empty() {
                ReplaceOperationStatus::Applied
            } else {
                ReplaceOperationStatus::PartiallyApplied
            };
            drop(pub_leases);
            drop(editor_leases);
            return Ok(ApplyReplaceOutcome::Completed {
                operation_id: op_id,
                status,
                applied: Vec::new(),
                skipped,
                failed: Vec::new(),
                dirty_buffers: request.dirty_buffers.clone(),
                can_undo: false,
                persistence_error: None,
            });
        }

        // 写盘前核对 5 GB 共享检查点容量：超出时先清理最旧的未受保护检查点，仍不足则拒绝写入。
        let retention = Retention::with_limits(
            self.store.clone(),
            self.blobs.clone(),
            self.retention_limits,
        );
        if let Err(detail) = retention.make_room() {
            drop(pub_leases);
            drop(editor_leases);
            return Ok(ApplyReplaceOutcome::Refused { detail });
        }

        // Phase 1a：先把全部目标磁盘文件原字节落入 BlobStore（先落依据，后写盘）。
        for (idx, write) in prepared_writes.iter().enumerate() {
            let blob_ref: BlobRef = match self
                .blobs
                .put(&write.original_bytes, "application/octet-stream")
            {
                Ok(blob) => blob,
                Err(e) => {
                    drop(pub_leases);
                    drop(editor_leases);
                    return Ok(ApplyReplaceOutcome::Refused {
                        detail: format!(
                            "写入替换前检查点 Blob 失败（{}），未修改任何磁盘文件：{e}",
                            write.rel_path
                        ),
                    });
                }
            };
            db_entries[prepared_to_db_idx[idx]].before_blob = Some(blob_ref);
        }

        // Phase 1b：在核心库单事务内提交 replace_operation 与全部逐文件 pending 意图。
        let operation_id = uuid::Uuid::now_v7().to_string();
        let new_op = NewReplaceOperation {
            id: &operation_id,
            project_id: &request.project_id,
            query: &request.query,
            replacement: &request.replacement,
            scope_limited: request.scope_limited,
            dirty_buffers: &request.dirty_buffers,
            created_at: now,
        };
        let entry_ids =
            match CoreStore::lock(&self.store)?.begin_replace_operation(&new_op, &db_entries) {
                Ok(ids) => ids,
                Err(e) => {
                    drop(pub_leases);
                    drop(editor_leases);
                    return Ok(ApplyReplaceOutcome::Refused {
                        detail: format!("登记替换意图失败，未修改任何磁盘文件：{e}"),
                    });
                }
            };

        #[cfg(test)]
        if let Some(hook) = self.before_disk_write.get() {
            hook(&operation_id);
        }

        // Phase 2：在仍持有 EditorWrite 与 DiskPhaseLeases 的条件下逐文件写盘并立即落库结局。
        // 磁盘写回成功后立即纳入 applied（绝不因后续持久化失败掩盖已发生的磁盘写入）；
        // 任何持久化失败立即了结 replace_operation 并中止，绝不开启下一个文件的磁盘写入。
        let mut applied: Vec<ReplaceAppliedItem> = Vec::new();
        let mut failed: Vec<ReplaceFailedItem> = Vec::new();
        let mut persistence_error: Option<String> = None;

        for (idx, write) in prepared_writes.iter().enumerate() {
            let entry_id = entry_ids[prepared_to_db_idx[idx]];
            let outcome = write_verified_replace(write);
            let ended = now_millis();
            match outcome {
                Ok(after_version) => {
                    applied.push(ReplaceAppliedItem {
                        workspace_id: write.workspace_id.clone(),
                        path: write.rel_path.clone(),
                        absolute: Path::new(&write.root_path)
                            .join(&write.rel_path)
                            .display()
                            .to_string(),
                        before_version: write.expected_before.clone(),
                        after_version: after_version.clone(),
                        replaced_count: write.replaced_count,
                    });
                    let mut store = CoreStore::lock(&self.store)?;
                    if let Err(e) = store.record_replace_entry_outcome(
                        entry_id,
                        ReplaceEntryStatus::Applied,
                        Some(&after_version),
                        write.replaced_count,
                        None,
                        ended,
                    ) {
                        persistence_error = Some(format!(
                            "持久化 {} 的替换结果失败，已立即中止后续磁盘写入：{e}",
                            write.rel_path
                        ));
                        let _ = store.settle_replace_operation(&operation_id, now_millis());
                        break;
                    }
                }
                Err(DiskWriteAbort::Skipped(skip)) => {
                    let skip_detail = skip.detail.clone();
                    skipped.push(*skip);
                    let mut store = CoreStore::lock(&self.store)?;
                    if let Err(e) = store.record_replace_entry_outcome(
                        entry_id,
                        ReplaceEntryStatus::Skipped,
                        None,
                        0,
                        Some(&skip_detail),
                        ended,
                    ) {
                        persistence_error = Some(format!(
                            "持久化 {} 的跳过状态失败，已立即中止后续磁盘写入：{e}",
                            write.rel_path
                        ));
                        let _ = store.settle_replace_operation(&operation_id, now_millis());
                        break;
                    }
                }
                Err(DiskWriteAbort::Failed(detail)) => {
                    failed.push(ReplaceFailedItem {
                        workspace_id: write.workspace_id.clone(),
                        path: write.rel_path.clone(),
                        detail: detail.clone(),
                    });
                    let mut store = CoreStore::lock(&self.store)?;
                    if let Err(e) = store.record_replace_entry_outcome(
                        entry_id,
                        ReplaceEntryStatus::Failed,
                        None,
                        0,
                        Some(&detail),
                        ended,
                    ) {
                        persistence_error = Some(format!(
                            "持久化 {} 的失败状态失败，已立即中止后续磁盘写入：{e}",
                            write.rel_path
                        ));
                        let _ = store.settle_replace_operation(&operation_id, now_millis());
                        break;
                    }
                }
            }
        }

        let mut final_status = if persistence_error.is_some() {
            ReplaceOperationStatus::Unknown
        } else if !applied.is_empty() && skipped.is_empty() && failed.is_empty() {
            ReplaceOperationStatus::Applied
        } else if !applied.is_empty() || !skipped.is_empty() {
            ReplaceOperationStatus::PartiallyApplied
        } else {
            ReplaceOperationStatus::Unknown
        };

        if persistence_error.is_none() {
            let mut store = CoreStore::lock(&self.store)?;
            if let Err(e) =
                store.finish_replace_operation(&operation_id, final_status, now_millis())
            {
                persistence_error = Some(format!("记下替换结束状态失败：{e}"));
                final_status = ReplaceOperationStatus::Unknown;
                let _ = store.settle_replace_operation(&operation_id, now_millis());
            }
        }

        drop(pub_leases);
        drop(editor_leases);

        Ok(ApplyReplaceOutcome::Completed {
            operation_id,
            status: final_status,
            can_undo: !applied.is_empty() && persistence_error.is_none(),
            applied,
            skipped,
            failed,
            dirty_buffers: request.dirty_buffers.clone(),
            persistence_error,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn preflight_apply_target(
        &self,
        target: &ReplaceFileTarget,
        ws_info: &HashMap<String, WorkspaceApplyCtx>,
        dirty_abs: &HashSet<String>,
        force_busy: &HashSet<(&str, &str)>,
        pattern: &Regex,
        replacement: &str,
        regex_mode: bool,
    ) -> Result<PreparedDiskWrite, Box<ReplaceSkippedItem>> {
        let make_skip = |reason: ReplaceSkipReason, detail: String| {
            Box::new(ReplaceSkippedItem {
                workspace_id: target.workspace_id.clone(),
                path: target.path.clone(),
                expected_version: target.expected_version.clone(),
                reason,
                detail,
            })
        };
        let Some(ctx) = ws_info.get(&target.workspace_id) else {
            return Err(make_skip(
                ReplaceSkipReason::WorkspaceUnavailable {
                    detail: "工作目录不存在或不属于当前项目".to_owned(),
                },
                "工作目录不存在或不属于当前项目，已跳过".to_owned(),
            ));
        };
        if let Some(ref unavailable) = ctx.unavailable {
            return Err(make_skip(
                ReplaceSkipReason::WorkspaceUnavailable {
                    detail: unavailable.clone(),
                },
                format!("工作目录不可用（{unavailable}），已跳过"),
            ));
        }
        let Some(identity) = ctx.identity else {
            return Err(make_skip(
                ReplaceSkipReason::WorkspaceUnavailable {
                    detail: "无法确认工作目录对象身份".to_owned(),
                },
                "无法确认工作目录对象身份，已跳过".to_owned(),
            ));
        };
        if target.path.is_empty() || relative(&target.path).is_none() {
            return Err(make_skip(
                ReplaceSkipReason::InvalidPath,
                "目标路径无效，已跳过".to_owned(),
            ));
        }
        let abs = Path::new(&ctx.root_path).join(&target.path);
        let abs_str = abs.display().to_string();
        if dirty_abs.contains(&abs_str) {
            return Err(make_skip(
                ReplaceSkipReason::BecameDirty,
                "已变为未保存缓冲，已跳过写盘".to_owned(),
            ));
        }
        if ctx.busy_set.contains(&target.path)
            && !force_busy.contains(&(target.workspace_id.as_str(), target.path.as_str()))
        {
            return Err(make_skip(
                ReplaceSkipReason::Busy,
                "活跃执行正在写入此文件，默认已跳过（可二次确认强制替换）".to_owned(),
            ));
        }
        let reg_root = RegisteredRoot {
            path: ctx.root_path.clone(),
            identity: Some(identity),
        };
        let root_dir = reg_root.open().map_err(|e| {
            make_skip(
                ReplaceSkipReason::WorkspaceUnavailable {
                    detail: e.to_string(),
                },
                format!("工作目录核对失败（{e}），已跳过"),
            )
        })?;
        if self.workbench.protected().holds(&abs) {
            return Err(make_skip(
                ReplaceSkipReason::Restricted,
                "目标位于受保护禁区，已跳过".to_owned(),
            ));
        }
        let at = match root_dir.at(&target.path) {
            Ok(at) => at,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return Err(make_skip(
                    ReplaceSkipReason::Deleted,
                    "文件已在磁盘删除，已跳过".to_owned(),
                ));
            }
            Err(e) => {
                return Err(make_skip(
                    ReplaceSkipReason::Unreadable {
                        detail: e.to_string(),
                    },
                    format!("无法访问目标路径（{e}），已跳过"),
                ));
            }
        };
        let Some(stat) = at.stat().map_err(|e| {
            make_skip(
                ReplaceSkipReason::Unreadable {
                    detail: e.to_string(),
                },
                format!("无法读取目标状态（{e}），已跳过"),
            )
        })?
        else {
            return Err(make_skip(
                ReplaceSkipReason::Deleted,
                "文件已在磁盘删除，已跳过".to_owned(),
            ));
        };
        let ftype = FileType::from_raw_mode(stat.st_mode);
        if ftype == FileType::Symlink {
            let restricted = abs
                .canonicalize()
                .is_ok_and(|real| self.workbench.protected().holds(&real));
            if restricted {
                return Err(make_skip(
                    ReplaceSkipReason::Restricted,
                    "符号链接指向受保护禁区，已跳过".to_owned(),
                ));
            }
            return Err(make_skip(
                ReplaceSkipReason::InvalidPath,
                "不跟随符号链接写盘，已跳过".to_owned(),
            ));
        }
        if ftype != FileType::RegularFile {
            return Err(make_skip(
                ReplaceSkipReason::InvalidPath,
                "目标不是普通文件，已跳过".to_owned(),
            ));
        }
        if (stat.st_mode & 0o222) == 0 {
            return Err(make_skip(
                ReplaceSkipReason::ReadOnly {
                    detail: "文件为只读权限".to_owned(),
                },
                "文件为只读，无法写入，已跳过".to_owned(),
            ));
        }
        let disk_bytes = at
            .parent
            .read_file(at.name, &stat, EDIT_BYTES)
            .map_err(|e| {
                make_skip(
                    ReplaceSkipReason::Unreadable {
                        detail: e.to_string(),
                    },
                    format!("无法读取文件内容（{e}），已跳过"),
                )
            })?;
        let current_version = version(&disk_bytes);
        if current_version != target.expected_version {
            return Err(make_skip(
                ReplaceSkipReason::VersionChanged {
                    current: current_version,
                },
                "磁盘文件版本已变化，与预览不一致，已跳过".to_owned(),
            ));
        }
        let encoding = editable_encoding(&disk_bytes).map_err(|ro| {
            make_skip(
                ReplaceSkipReason::ReadOnly {
                    detail: format!("{ro:?}"),
                },
                "文件此刻为只读或不可编辑类型，已跳过".to_owned(),
            )
        })?;
        let Decoded::Text(_, decoded_text) = decode(&disk_bytes) else {
            return Err(make_skip(
                ReplaceSkipReason::ReadOnly {
                    detail: "无法解码文本".to_owned(),
                },
                "文件无法可靠解码，已跳过".to_owned(),
            ));
        };
        let (_, mixed_eol) = line_endings(&decoded_text);
        let scanned = scan_text(
            pattern,
            &decoded_text,
            Some((replacement, regex_mode)),
            None,
        );
        let Some((new_text, replaced_count)) = apply_spans(
            &decoded_text,
            &scanned.spans,
            target.match_indices.as_deref(),
        ) else {
            return Err(make_skip(
                ReplaceSkipReason::NoMatches,
                "所选匹配项不存在或无变化，已跳过".to_owned(),
            ));
        };
        let new_bytes = encode_preserving_eol(&new_text, encoding);
        Ok(PreparedDiskWrite {
            seq: 0,
            workspace_id: target.workspace_id.clone(),
            root_path: ctx.root_path.clone(),
            root_identity: identity,
            rel_path: target.path.clone(),
            original_bytes: disk_bytes,
            expected_before: target.expected_version.clone(),
            new_bytes,
            encoding,
            mixed_eol,
            replaced_count,
        })
    }

    /// 撤销替换（带三重预检：磁盘版本、`DirectoryIdentity`、实时编辑器非脏）：
    /// - 任一冲突默认整批暂缓（`HoldAll`）、零磁盘写入并记录 `held` 状态；
    /// - `CleanOnly` 仅恢复未冲突项，临发布前仍逐项复核版本、编辑器交接与目录身份；
    /// - 重复撤销幂等，绝不覆写已恢复项；若原替换包含未保存脏缓冲项，结果携带明确 `⌘Z` 提示。
    pub async fn undo(&self, request: &UndoReplaceRequest) -> Result<UndoReplaceOutcome, String> {
        let (op, entries, active_undo) = {
            let store = CoreStore::lock(&self.store)?;
            let op = store
                .replace_operation(&request.operation_id)
                .map_err(|e| format!("读取替换记录失败：{e}"))?;
            let Some(op) = op else {
                return Ok(UndoReplaceOutcome::Refused {
                    reason: ReplaceUndoRefusal::NotFound,
                    detail: "找不到对应的全局替换记录".to_owned(),
                });
            };
            let entries = store
                .replace_entries(&op.id)
                .map_err(|e| format!("读取替换检查点失败：{e}"))?;
            let active = store
                .replace_undo_active(&op.id)
                .map_err(|e| format!("核对撤销状态失败：{e}"))?;
            (op, entries, active)
        };

        if op.cleared_at.is_some() || op.status == ReplaceOperationStatus::Cleared {
            return Ok(UndoReplaceOutcome::Refused {
                reason: ReplaceUndoRefusal::CheckpointCleared,
                detail: "该次替换的检查点已按保留策略清理，无法撤销".to_owned(),
            });
        }
        if op.status == ReplaceOperationStatus::Pending {
            return Ok(UndoReplaceOutcome::Refused {
                reason: ReplaceUndoRefusal::OperationInFlight,
                detail: "该次替换尚未结束，请等待完成或重启核对后再撤销".to_owned(),
            });
        }
        if active_undo {
            return Ok(UndoReplaceOutcome::Refused {
                reason: ReplaceUndoRefusal::UndoInFlight,
                detail: "该次替换正在撤销恢复中，请勿重复操作".to_owned(),
            });
        }

        let mut already_restored = Vec::new();
        let mut candidates = Vec::new();
        let mut unknowns = Vec::new();
        for entry in entries {
            match entry.status {
                ReplaceEntryStatus::Restored => {
                    already_restored.push(ReplaceRestoredItem {
                        workspace_id: entry.workspace_id.clone(),
                        path: entry.rel_path.clone(),
                        absolute: Path::new(&entry.root_path)
                            .join(&entry.rel_path)
                            .display()
                            .to_string(),
                        restored_version: entry.expected_before.clone(),
                    });
                }
                ReplaceEntryStatus::Applied | ReplaceEntryStatus::Held => candidates.push(entry),
                ReplaceEntryStatus::Unknown | ReplaceEntryStatus::Pending => unknowns.push(entry),
                ReplaceEntryStatus::Skipped
                | ReplaceEntryStatus::Failed
                | ReplaceEntryStatus::Cleared
                | ReplaceEntryStatus::NotStarted => {}
            }
        }

        if candidates.is_empty() && unknowns.is_empty() {
            let status = if !already_restored.is_empty() {
                ReplaceUndoStatus::AlreadyUndone
            } else {
                ReplaceUndoStatus::NothingToUndo
            };
            return Ok(UndoReplaceOutcome::Completed {
                attempt_id: None,
                operation_id: op.id,
                status,
                restored: Vec::new(),
                already_restored,
                conflicts: Vec::new(),
                clean_remaining: 0,
                dirty_buffer_reminders: op.dirty_buffers,
                persistence_error: None,
            });
        }

        // 阶段 1：先按 workspace_id 排序取得全部 EditorWrite 交接（期间零 Publication 租约持有），
        // 阶段 2：再单次原子取得全部 Publication 租约并复核各 Workspace 路径与身份。
        let ws_ids: Vec<String> = candidates
            .iter()
            .map(|e| e.workspace_id.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let mut ws_live: HashMap<String, WorkspaceUndoCtx> = HashMap::new();
        let mut editor_leases: Vec<EditorWrite<'_>> = Vec::new();
        let mut reserved_ws = Vec::new();
        let mut dirty_abs: HashSet<String> = HashSet::new();

        for ws_id in &ws_ids {
            let reg = self.workbench.registration_of(ws_id)?;
            let Some((ws, current_identity)) = reg else {
                ws_live.insert(
                    ws_id.clone(),
                    WorkspaceUndoCtx {
                        root_path: String::new(),
                        removed: true,
                        unavailable: None,
                    },
                );
                continue;
            };
            let mut abs_targets = Vec::new();
            for e in candidates.iter().filter(|e| e.workspace_id == *ws_id) {
                abs_targets.push(
                    Path::new(&ws.root_path)
                        .join(&e.rel_path)
                        .display()
                        .to_string(),
                );
                if e.root_path != ws.root_path {
                    abs_targets.push(
                        Path::new(&e.root_path)
                            .join(&e.rel_path)
                            .display()
                            .to_string(),
                    );
                }
            }
            abs_targets.sort();
            abs_targets.dedup();
            let (dirty, editor_write) = match self
                .buffers
                .inspect_and_reserve_for_replace(ws_id, &abs_targets)
                .await
            {
                Ok(res) => res,
                Err(err) => {
                    let detail = String::from(err);
                    return Ok(UndoReplaceOutcome::Refused {
                        reason: ReplaceUndoRefusal::StoreFailed {
                            detail: detail.clone(),
                        },
                        detail,
                    });
                }
            };
            dirty_abs.extend(dirty);
            editor_leases.push(editor_write);
            reserved_ws.push((ws_id.clone(), ws, current_identity));
        }

        let pub_scopes: Vec<WriteScope> = reserved_ws
            .iter()
            .map(|(_, ws, recorded_id)| WriteScope::new(&ws.root_path, *recorded_id))
            .collect();
        let pub_leases = self.writes.publish_all_async(pub_scopes).await;

        for (ws_id, ws, recorded_id) in reserved_ws {
            match self.workbench.registration_of(&ws_id)? {
                None => {
                    ws_live.insert(
                        ws_id,
                        WorkspaceUndoCtx {
                            root_path: String::new(),
                            removed: true,
                            unavailable: None,
                        },
                    );
                }
                Some((live_ws, live_id))
                    if live_ws.root_path != ws.root_path || live_id != recorded_id =>
                {
                    ws_live.insert(
                        ws_id,
                        WorkspaceUndoCtx {
                            root_path: live_ws.root_path,
                            removed: false,
                            unavailable: Some(
                                "工作目录在准备撤销期间发生路径或对象身份变更，已暂缓恢复"
                                    .to_owned(),
                            ),
                        },
                    );
                }
                Some((live_ws, _)) => {
                    ws_live.insert(
                        ws_id,
                        WorkspaceUndoCtx {
                            root_path: live_ws.root_path,
                            removed: false,
                            unavailable: None,
                        },
                    );
                }
            }
        }

        // 三重预检：磁盘版本 == after_version、Workspace 实时 DirectoryIdentity == (root_volume, root_object)、实时编辑器非脏。
        let mut clean_plans: Vec<PlannedUndoWrite> = Vec::new();
        let mut conflicts: Vec<ReplaceUndoConflict> = Vec::new();
        let mut attempt_items: Vec<UndoAttemptItem> = Vec::new();
        let mut held_entry_ids: Vec<i64> = Vec::new();

        for entry in &unknowns {
            let detail = entry
                .skip_reason
                .clone()
                .unwrap_or_else(|| "替换结果未知，无法安全自动恢复".to_owned());
            let reason = ReplaceUndoConflictReason::OutcomeUnknown {
                detail: detail.clone(),
            };
            conflicts.push(ReplaceUndoConflict {
                workspace_id: entry.workspace_id.clone(),
                path: entry.rel_path.clone(),
                reason: reason.clone(),
                detail: detail.clone(),
            });
            attempt_items.push(UndoAttemptItem {
                entry_id: entry.id,
                workspace_id: entry.workspace_id.clone(),
                root_path: entry.root_path.clone(),
                rel_path: entry.rel_path.clone(),
                before_disk: None,
                expected_after: entry.after_version.clone(),
                outcome: Some(UndoItemOutcome::Held { reason }),
                detail: Some(detail),
            });
        }

        for entry in &candidates {
            let ws_ctx = ws_live.get(&entry.workspace_id);
            match self.preflight_undo_entry(entry, ws_ctx, &dirty_abs) {
                Ok(plan) => {
                    let item_index = attempt_items.len();
                    attempt_items.push(UndoAttemptItem {
                        entry_id: entry.id,
                        workspace_id: entry.workspace_id.clone(),
                        root_path: plan.current_root.clone(),
                        rel_path: entry.rel_path.clone(),
                        before_disk: Some(plan.before_disk.clone()),
                        expected_after: Some(plan.expected_after.clone()),
                        outcome: None,
                        detail: None,
                    });
                    clean_plans.push(PlannedUndoWrite { item_index, ..plan });
                }
                Err(boxed) => {
                    let (conflict, before_disk) = *boxed;
                    held_entry_ids.push(entry.id);
                    attempt_items.push(UndoAttemptItem {
                        entry_id: entry.id,
                        workspace_id: entry.workspace_id.clone(),
                        root_path: ws_ctx
                            .filter(|c| !c.root_path.is_empty())
                            .map_or_else(|| entry.root_path.clone(), |c| c.root_path.clone()),
                        rel_path: entry.rel_path.clone(),
                        before_disk,
                        expected_after: entry.after_version.clone(),
                        outcome: Some(UndoItemOutcome::Held {
                            reason: conflict.reason.clone(),
                        }),
                        detail: Some(conflict.detail.clone()),
                    });
                    conflicts.push(conflict);
                }
            }
        }

        let now = now_millis();

        // 默认整批暂缓：存在任意冲突时零磁盘写入，记录暂缓尝试与恢复前依据，并将相关条目标为 held 以受保留清理保护。
        if (!conflicts.is_empty() && request.mode == ReplaceUndoMode::HoldAll)
            || clean_plans.is_empty()
        {
            let all_candidate_ids: Vec<i64> = candidates.iter().map(|e| e.id).collect();
            let attempt_id = match CoreStore::lock(&self.store)?.record_replace_undo_held(
                &op.id,
                request.mode,
                &attempt_items,
                &all_candidate_ids,
                now,
            ) {
                Ok(BeginUndoOutcome::Started(id)) => id,
                Ok(BeginUndoOutcome::NotFound) => {
                    drop(pub_leases);
                    drop(editor_leases);
                    return Ok(UndoReplaceOutcome::Refused {
                        reason: ReplaceUndoRefusal::NotFound,
                        detail: "找不到对应的全局替换记录".to_owned(),
                    });
                }
                Ok(BeginUndoOutcome::Cleared) => {
                    drop(pub_leases);
                    drop(editor_leases);
                    return Ok(UndoReplaceOutcome::Refused {
                        reason: ReplaceUndoRefusal::CheckpointCleared,
                        detail: "该次替换的检查点已按保留策略清理，无法撤销".to_owned(),
                    });
                }
                Ok(BeginUndoOutcome::Active) => {
                    drop(pub_leases);
                    drop(editor_leases);
                    return Ok(UndoReplaceOutcome::Refused {
                        reason: ReplaceUndoRefusal::UndoInFlight,
                        detail: "该次替换正在撤销恢复中，请勿重复操作".to_owned(),
                    });
                }
                Err(e) => {
                    drop(pub_leases);
                    drop(editor_leases);
                    return Ok(UndoReplaceOutcome::Refused {
                        reason: ReplaceUndoRefusal::StoreFailed {
                            detail: e.to_string(),
                        },
                        detail: format!("登记暂缓撤销记录失败：{e}"),
                    });
                }
            };
            drop(pub_leases);
            drop(editor_leases);
            return Ok(UndoReplaceOutcome::Completed {
                attempt_id: Some(attempt_id),
                operation_id: op.id,
                status: ReplaceUndoStatus::Held,
                restored: Vec::new(),
                already_restored,
                conflicts,
                clean_remaining: clean_plans.len() as u32,
                dirty_buffer_reminders: op.dirty_buffers,
                persistence_error: None,
            });
        }

        // Phase 1（撤销意图落库，事务内重查 cleared_at IS NULL 与无并发撤销）。
        let attempt_id = match CoreStore::lock(&self.store)?.begin_replace_undo(
            &op.id,
            request.mode,
            &attempt_items,
            now,
        ) {
            Ok(BeginUndoOutcome::Started(id)) => id,
            Ok(BeginUndoOutcome::NotFound) => {
                drop(pub_leases);
                drop(editor_leases);
                return Ok(UndoReplaceOutcome::Refused {
                    reason: ReplaceUndoRefusal::NotFound,
                    detail: "找不到对应的全局替换记录".to_owned(),
                });
            }
            Ok(BeginUndoOutcome::Cleared) => {
                drop(pub_leases);
                drop(editor_leases);
                return Ok(UndoReplaceOutcome::Refused {
                    reason: ReplaceUndoRefusal::CheckpointCleared,
                    detail: "该次替换的检查点已按保留策略清理，未写入磁盘".to_owned(),
                });
            }
            Ok(BeginUndoOutcome::Active) => {
                drop(pub_leases);
                drop(editor_leases);
                return Ok(UndoReplaceOutcome::Refused {
                    reason: ReplaceUndoRefusal::UndoInFlight,
                    detail: "该次替换正在撤销恢复中，未写入磁盘".to_owned(),
                });
            }
            Err(e) => {
                drop(pub_leases);
                drop(editor_leases);
                return Ok(UndoReplaceOutcome::Refused {
                    reason: ReplaceUndoRefusal::StoreFailed {
                        detail: e.to_string(),
                    },
                    detail: format!("登记撤销替换意图失败，未写入磁盘：{e}"),
                });
            }
        };

        // 存在冲突项（CleanOnly 模式）时先将冲突条目标记为 held，确保未恢复项受保留保护。
        for &entry_id in &held_entry_ids {
            let mut store = CoreStore::lock(&self.store)?;
            if let Err(e) = store.record_replace_undo_item(
                &attempt_id,
                entry_id,
                ReplaceEntryStatus::Held,
                &attempt_items,
            ) {
                let _ = store.settle_replace_undo(&attempt_id, now_millis());
                drop(store);
                drop(pub_leases);
                drop(editor_leases);
                return Ok(UndoReplaceOutcome::Refused {
                    reason: ReplaceUndoRefusal::StoreFailed {
                        detail: e.to_string(),
                    },
                    detail: format!("登记暂缓项状态失败，未写入磁盘：{e}"),
                });
            }
        }

        #[cfg(test)]
        if let Some(hook) = self.before_undo_write.get() {
            hook(&attempt_id);
        }

        // Phase 2（撤销写盘）：仍持有全部 EditorWrite 与 DiskPhaseLeases，逐项临发布再核对版本与 DirectoryIdentity。
        // 磁盘写回成功后立即纳入 restored（绝不因后续持久化失败掩盖已写盘文件或伪报 Held）。
        let mut restored: Vec<ReplaceRestoredItem> = Vec::new();
        let mut persistence_error: Option<String> = None;

        for plan in &clean_plans {
            match write_verified_undo(plan) {
                Ok(restored_version) => {
                    restored.push(ReplaceRestoredItem {
                        workspace_id: plan.workspace_id.clone(),
                        path: plan.rel_path.clone(),
                        absolute: Path::new(&plan.current_root)
                            .join(&plan.rel_path)
                            .display()
                            .to_string(),
                        restored_version: restored_version.clone(),
                    });
                    attempt_items[plan.item_index].outcome = Some(UndoItemOutcome::Restored {
                        version: restored_version,
                    });
                    let mut store = CoreStore::lock(&self.store)?;
                    if let Err(e) = store.record_replace_undo_item(
                        &attempt_id,
                        plan.entry_id,
                        ReplaceEntryStatus::Restored,
                        &attempt_items,
                    ) {
                        persistence_error = Some(format!(
                            "持久化 {} 的撤销结果失败，已立即中止后续恢复写入：{e}",
                            plan.rel_path
                        ));
                        let _ = store.settle_replace_undo(&attempt_id, now_millis());
                        break;
                    }
                }
                Err(conflict) => {
                    attempt_items[plan.item_index].outcome = Some(UndoItemOutcome::Held {
                        reason: conflict.reason.clone(),
                    });
                    attempt_items[plan.item_index].detail = Some(conflict.detail.clone());
                    conflicts.push(*conflict);
                    let mut store = CoreStore::lock(&self.store)?;
                    if let Err(e) = store.record_replace_undo_item(
                        &attempt_id,
                        plan.entry_id,
                        ReplaceEntryStatus::Held,
                        &attempt_items,
                    ) {
                        persistence_error = Some(format!(
                            "持久化 {} 的冲突状态失败，已立即中止后续恢复写入：{e}",
                            plan.rel_path
                        ));
                        let _ = store.settle_replace_undo(&attempt_id, now_millis());
                        break;
                    }
                }
            }
        }

        let (mut undo_status, attempt_status, next_op_status) = if persistence_error.is_some() {
            (ReplaceUndoStatus::Unknown, "unknown", op.status)
        } else if conflicts.is_empty() && !restored.is_empty() {
            (
                ReplaceUndoStatus::Undone,
                "undone",
                ReplaceOperationStatus::Undone,
            )
        } else if !restored.is_empty() {
            (
                ReplaceUndoStatus::PartiallyUndone,
                "partiallyUndone",
                ReplaceOperationStatus::PartiallyUndone,
            )
        } else {
            (ReplaceUndoStatus::Held, "held", op.status)
        };

        if persistence_error.is_none() {
            let mut store = CoreStore::lock(&self.store)?;
            if let Err(e) = store.finish_replace_undo(
                &attempt_id,
                &op.id,
                attempt_status,
                next_op_status,
                &attempt_items,
                now_millis(),
            ) {
                persistence_error = Some(format!("记下撤销结束状态失败：{e}"));
                undo_status = ReplaceUndoStatus::Unknown;
                let _ = store.settle_replace_undo(&attempt_id, now_millis());
            }
        }

        drop(pub_leases);
        drop(editor_leases);

        Ok(UndoReplaceOutcome::Completed {
            attempt_id: Some(attempt_id),
            operation_id: op.id,
            status: undo_status,
            restored,
            already_restored,
            conflicts,
            clean_remaining: 0,
            dirty_buffer_reminders: op.dirty_buffers,
            persistence_error,
        })
    }

    fn preflight_undo_entry(
        &self,
        entry: &StoredReplaceEntry,
        ws_ctx: Option<&WorkspaceUndoCtx>,
        dirty_abs: &HashSet<String>,
    ) -> Result<PlannedUndoWrite, Box<(ReplaceUndoConflict, Option<FileVersion>)>> {
        let fail =
            |reason: ReplaceUndoConflictReason, detail: String, before: Option<FileVersion>| {
                Box::new((
                    ReplaceUndoConflict {
                        workspace_id: entry.workspace_id.clone(),
                        path: entry.rel_path.clone(),
                        reason,
                        detail,
                    },
                    before,
                ))
            };
        let Some(ws) = ws_ctx.filter(|w| !w.removed && !w.root_path.is_empty()) else {
            return Err(fail(
                ReplaceUndoConflictReason::WorkspaceUnavailable {
                    detail: "工作目录已移除或不存在".to_owned(),
                },
                "所属工作目录已移除或不存在，已暂缓恢复".to_owned(),
                None,
            ));
        };
        if let Some(ref detail) = ws.unavailable {
            return Err(fail(
                ReplaceUndoConflictReason::WorkspaceUnavailable {
                    detail: detail.clone(),
                },
                detail.clone(),
                None,
            ));
        }
        let Some(expected_identity) = entry.root_identity else {
            return Err(fail(
                ReplaceUndoConflictReason::WorkspaceRelocatedDifferentObject,
                "原检查点缺少目录对象身份，已暂缓恢复".to_owned(),
                None,
            ));
        };
        // 核对实时 Workspace DirectoryIdentity == (root_volume, root_object)（阻止异对象重新定位后误写拷贝目录）。
        if let Err((reason, detail)) = check_live_identity(&ws.root_path, expected_identity) {
            return Err(fail(reason, detail, None));
        }

        // 检查实时编辑器缓冲非脏。
        let current_abs = Path::new(&ws.root_path)
            .join(&entry.rel_path)
            .display()
            .to_string();
        let original_abs = Path::new(&entry.root_path)
            .join(&entry.rel_path)
            .display()
            .to_string();
        if dirty_abs.contains(&current_abs) || dirty_abs.contains(&original_abs) {
            return Err(fail(
                ReplaceUndoConflictReason::DirtyBuffer,
                "文件在编辑器中存在未保存修改，已暂缓恢复".to_owned(),
                None,
            ));
        }

        // 检查磁盘版本 == after_version。
        let Some(expected_after) = entry.after_version.clone() else {
            return Err(fail(
                ReplaceUndoConflictReason::OutcomeUnknown {
                    detail: "缺少替换后版本记录".to_owned(),
                },
                "缺少替换后版本记录，无法安全恢复".to_owned(),
                None,
            ));
        };
        let reg_root = RegisteredRoot {
            path: ws.root_path.clone(),
            identity: Some(expected_identity),
        };
        let root_dir = reg_root.open().map_err(|e| {
            fail(
                ReplaceUndoConflictReason::WorkspaceUnavailable {
                    detail: e.to_string(),
                },
                format!("打开工作目录失败（{e}），已暂缓恢复"),
                None,
            )
        })?;
        let at = match root_dir.at(&entry.rel_path) {
            Ok(at) => at,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return Err(fail(
                    ReplaceUndoConflictReason::Deleted,
                    "文件已在磁盘删除，已暂缓恢复".to_owned(),
                    None,
                ));
            }
            Err(e) => {
                return Err(fail(
                    ReplaceUndoConflictReason::Unreadable {
                        detail: e.to_string(),
                    },
                    format!("无法访问磁盘文件（{e}），已暂缓恢复"),
                    None,
                ));
            }
        };
        let Some(stat) = at.stat().map_err(|e| {
            fail(
                ReplaceUndoConflictReason::Unreadable {
                    detail: e.to_string(),
                },
                format!("无法读取磁盘文件状态（{e}），已暂缓恢复"),
                None,
            )
        })?
        else {
            return Err(fail(
                ReplaceUndoConflictReason::Deleted,
                "文件已在磁盘删除，已暂缓恢复".to_owned(),
                None,
            ));
        };
        if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
            return Err(fail(
                ReplaceUndoConflictReason::Unreadable {
                    detail: "目标已不是普通文件".to_owned(),
                },
                "目标已不是普通文件（可能已被替换为链接或目录），已暂缓恢复".to_owned(),
                None,
            ));
        }
        let disk_bytes = at
            .parent
            .read_file(at.name, &stat, EDIT_BYTES)
            .map_err(|e| {
                fail(
                    ReplaceUndoConflictReason::Unreadable {
                        detail: e.to_string(),
                    },
                    format!("读取磁盘文件失败（{e}），已暂缓恢复"),
                    None,
                )
            })?;
        let current_version = version(&disk_bytes);
        if current_version != expected_after {
            return Err(fail(
                ReplaceUndoConflictReason::DiskModified {
                    expected: expected_after,
                    current: current_version.clone(),
                },
                "文件在替换后已被再次修改，与替换后版本不一致，已暂缓恢复".to_owned(),
                Some(current_version),
            ));
        }

        // 核对并读取原字节 before_blob。
        let Some(ref blob_id) = entry.before_blob else {
            return Err(fail(
                ReplaceUndoConflictReason::CheckpointCorrupted {
                    detail: "检查点原字节引用缺失".to_owned(),
                },
                "检查点原字节引用已缺失，无法恢复".to_owned(),
                Some(current_version),
            ));
        };
        let before_bytes = self.blobs.get_verified(blob_id).map_err(|e| {
            fail(
                ReplaceUndoConflictReason::CheckpointCorrupted {
                    detail: e.to_string(),
                },
                format!("检查点原字节损坏或缺失（{e}），无法恢复"),
                Some(current_version.clone()),
            )
        })?;

        Ok(PlannedUndoWrite {
            item_index: 0,
            entry_id: entry.id,
            workspace_id: entry.workspace_id.clone(),
            current_root: ws.root_path.clone(),
            expected_identity,
            rel_path: entry.rel_path.clone(),
            before_disk: current_version,
            expected_after,
            before_bytes,
        })
    }
}

struct WorkspaceApplyCtx {
    root_path: String,
    identity: Option<DirectoryIdentity>,
    busy_set: HashSet<String>,
    unavailable: Option<String>,
}

struct WorkspaceUndoCtx {
    root_path: String,
    removed: bool,
    unavailable: Option<String>,
}

struct PreparedDiskWrite {
    seq: u32,
    workspace_id: String,
    root_path: String,
    root_identity: DirectoryIdentity,
    rel_path: String,
    original_bytes: Vec<u8>,
    expected_before: FileVersion,
    new_bytes: Vec<u8>,
    encoding: TextEncoding,
    mixed_eol: bool,
    replaced_count: u32,
}

struct PlannedUndoWrite {
    item_index: usize,
    entry_id: i64,
    workspace_id: String,
    current_root: String,
    expected_identity: DirectoryIdentity,
    rel_path: String,
    before_disk: FileVersion,
    expected_after: FileVersion,
    before_bytes: Vec<u8>,
}

enum DiskWriteAbort {
    Skipped(Box<ReplaceSkippedItem>),
    Failed(String),
}

fn prepare_query(query: &SearchQuery) -> Result<(Regex, GlobSet, GlobSet), SearchInputError> {
    Ok((
        compile_pattern(query)?,
        compile_globs(&query.include)?,
        compile_globs(&query.exclude)?,
    ))
}

impl SearchInputError {
    fn into_preview_outcome(self) -> ReplacePreviewOutcome {
        match self {
            Self::InvalidPattern(detail) => ReplacePreviewOutcome::InvalidPattern { detail },
            Self::InvalidGlob { glob, detail } => {
                ReplacePreviewOutcome::InvalidGlob { glob, detail }
            }
        }
    }

    fn into_apply_outcome(self) -> ApplyReplaceOutcome {
        match self {
            Self::InvalidPattern(detail) => ApplyReplaceOutcome::InvalidPattern { detail },
            Self::InvalidGlob { glob, detail } => ApplyReplaceOutcome::InvalidGlob { glob, detail },
        }
    }
}

fn distinct_workspace_ids(targets: &[ReplaceFileTarget]) -> Vec<String> {
    targets
        .iter()
        .map(|t| t.workspace_id.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn collect_abs_targets(
    root_path: &str,
    workspace_id: &str,
    targets: &[ReplaceFileTarget],
) -> Vec<String> {
    let mut out = Vec::new();
    for t in targets {
        if t.workspace_id == workspace_id && !t.path.is_empty() && relative(&t.path).is_some() {
            out.push(Path::new(root_path).join(&t.path).display().to_string());
        }
    }
    out.sort();
    out.dedup();
    out
}

fn refusal_detail(reason: &FileRefusal) -> String {
    match reason {
        FileRefusal::NoWorkspace => "工作目录不存在或已移除".to_owned(),
        FileRefusal::WorkspaceUnavailable { problem } => format!("目录不可用（{problem:?}）"),
        other => format!("{other:?}"),
    }
}

/// 崩溃恢复辅助：核对悬停 `pending` 条目的目标文件在磁盘上是否仍与 `expected_before` 字节完全一致。
fn entry_matches_before_on_disk(entry: &StoredReplaceEntry) -> bool {
    let Some(identity) = entry.root_identity else {
        return false;
    };
    let root = RegisteredRoot {
        path: entry.root_path.clone(),
        identity: Some(identity),
    };
    let Ok(dir) = root.open() else {
        return false;
    };
    let Ok(at) = dir.at(&entry.rel_path) else {
        return false;
    };
    let Ok(Some(stat)) = at.stat() else {
        return false;
    };
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
        return false;
    }
    let Ok(bytes) = at.parent.read_file(at.name, &stat, EDIT_BYTES) else {
        return false;
    };
    version(&bytes) == entry.expected_before
}

/// 在已绑定的目录对象身份下再次核对原版本后，以同目录临时文件 + fsync + 原子改名写回替换字节。
fn write_verified_replace(write: &PreparedDiskWrite) -> Result<FileVersion, DiskWriteAbort> {
    let skip = |reason: ReplaceSkipReason, detail: String| {
        DiskWriteAbort::Skipped(Box::new(ReplaceSkippedItem {
            workspace_id: write.workspace_id.clone(),
            path: write.rel_path.clone(),
            expected_version: write.expected_before.clone(),
            reason,
            detail,
        }))
    };
    let reg = RegisteredRoot {
        path: write.root_path.clone(),
        identity: Some(write.root_identity),
    };
    let root_dir = reg.open().map_err(|e| {
        skip(
            ReplaceSkipReason::WorkspaceUnavailable {
                detail: e.to_string(),
            },
            format!("写盘前工作目录身份核对失败（{e}），已跳过"),
        )
    })?;
    let at = root_dir.at(&write.rel_path).map_err(|e| {
        skip(
            ReplaceSkipReason::Unreadable {
                detail: e.to_string(),
            },
            format!("写盘前无法打开目标路径（{e}），已跳过"),
        )
    })?;
    let Some(stat) = at
        .stat()
        .map_err(|e| DiskWriteAbort::Failed(format!("写盘前读取文件状态失败：{e}")))?
    else {
        return Err(skip(
            ReplaceSkipReason::Deleted,
            "写盘前文件已被删除，已跳过".to_owned(),
        ));
    };
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
        return Err(skip(
            ReplaceSkipReason::InvalidPath,
            "写盘前目标已不是普通文件，已跳过".to_owned(),
        ));
    }
    if (stat.st_mode & 0o222) == 0 {
        return Err(skip(
            ReplaceSkipReason::ReadOnly {
                detail: "文件为只读权限".to_owned(),
            },
            "写盘前文件已变为只读，无法写入，已跳过".to_owned(),
        ));
    }
    let current_bytes = at
        .parent
        .read_file(at.name, &stat, EDIT_BYTES)
        .map_err(|e| DiskWriteAbort::Failed(format!("写盘前复核读取失败：{e}")))?;
    let current = version(&current_bytes);
    if current != write.expected_before {
        return Err(skip(
            ReplaceSkipReason::VersionChanged { current },
            "写盘前磁盘版本已变化，已跳过".to_owned(),
        ));
    }
    atomic_replace_file(&at, &stat, &write.new_bytes, ".durio-replace-")
        .map_err(|e| DiskWriteAbort::Failed(format!("磁盘写入失败：{e}")))?;
    Ok(version(&write.new_bytes))
}

fn check_live_identity(
    root: &str,
    expected: DirectoryIdentity,
) -> Result<(), (ReplaceUndoConflictReason, String)> {
    let path = Path::new(root);
    let real = path.canonicalize().map_err(|e| {
        (
            ReplaceUndoConflictReason::WorkspaceUnavailable {
                detail: e.to_string(),
            },
            format!("无法访问工作目录（{e}），已暂缓恢复"),
        )
    })?;
    if real != path {
        return Err((
            ReplaceUndoConflictReason::WorkspaceRelocatedDifferentObject,
            "工作目录路径已变为符号链接或指向不同位置，拒绝将旧检查点写回".to_owned(),
        ));
    }
    let meta = std::fs::metadata(&real).map_err(|e| {
        (
            ReplaceUndoConflictReason::WorkspaceUnavailable {
                detail: e.to_string(),
            },
            format!("无法读取工作目录元数据（{e}），已暂缓恢复"),
        )
    })?;
    match durio_platform::Platform::directory_identity(&durio_platform::current(), &real, &meta) {
        Ok(durio_platform::Identified::Directory(live_id)) if live_id == expected => Ok(()),
        Ok(durio_platform::Identified::Directory(_)) => Err((
            ReplaceUndoConflictReason::WorkspaceRelocatedDifferentObject,
            "所属工作目录已重新定位到不同目录对象（拷贝目录），拒绝将旧检查点写回新目录".to_owned(),
        )),
        Ok(durio_platform::Identified::Unidentifiable { file_system }) => Err((
            ReplaceUndoConflictReason::WorkspaceUnavailable {
                detail: format!("卷格式 {file_system} 无法提供可靠目录对象身份"),
            },
            format!("工作目录所在卷（{file_system}）无法确认对象身份，已暂缓恢复"),
        )),
        Err(e) => Err((
            ReplaceUndoConflictReason::WorkspaceUnavailable {
                detail: e.to_string(),
            },
            format!("无法读取工作目录对象身份（{e}），已暂缓恢复"),
        )),
    }
}

/// 撤销写盘：临发布前再次验证 `DirectoryIdentity` 与 `current_version == expected_after`，再原子写回 `before_bytes`。
fn write_verified_undo(plan: &PlannedUndoWrite) -> Result<FileVersion, Box<ReplaceUndoConflict>> {
    let fail = |reason: ReplaceUndoConflictReason, detail: String| {
        Box::new(ReplaceUndoConflict {
            workspace_id: plan.workspace_id.clone(),
            path: plan.rel_path.clone(),
            reason,
            detail,
        })
    };
    if let Err((reason, detail)) = check_live_identity(&plan.current_root, plan.expected_identity) {
        return Err(fail(reason, detail));
    }
    let reg = RegisteredRoot {
        path: plan.current_root.clone(),
        identity: Some(plan.expected_identity),
    };
    let root_dir = reg.open().map_err(|e| {
        fail(
            ReplaceUndoConflictReason::WorkspaceUnavailable {
                detail: e.to_string(),
            },
            format!("临发布复核打开工作目录失败（{e}）"),
        )
    })?;
    let at = root_dir.at(&plan.rel_path).map_err(|e| {
        if e.kind() == io::ErrorKind::NotFound {
            fail(
                ReplaceUndoConflictReason::Deleted,
                "临发布复核发现文件已被删除".to_owned(),
            )
        } else {
            fail(
                ReplaceUndoConflictReason::Unreadable {
                    detail: e.to_string(),
                },
                format!("临发布复核无法访问文件（{e}）"),
            )
        }
    })?;
    let Some(stat) = at.stat().map_err(|e| {
        fail(
            ReplaceUndoConflictReason::Unreadable {
                detail: e.to_string(),
            },
            format!("临发布复核读取文件状态失败（{e}）"),
        )
    })?
    else {
        return Err(fail(
            ReplaceUndoConflictReason::Deleted,
            "临发布复核发现文件已被删除".to_owned(),
        ));
    };
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
        return Err(fail(
            ReplaceUndoConflictReason::Unreadable {
                detail: "目标已不是普通文件".to_owned(),
            },
            "临发布复核发现目标已不是普通文件".to_owned(),
        ));
    }
    let disk_bytes = at
        .parent
        .read_file(at.name, &stat, EDIT_BYTES)
        .map_err(|e| {
            fail(
                ReplaceUndoConflictReason::Unreadable {
                    detail: e.to_string(),
                },
                format!("临发布复核读取磁盘内容失败（{e}）"),
            )
        })?;
    let current = version(&disk_bytes);
    if current != plan.expected_after {
        return Err(fail(
            ReplaceUndoConflictReason::DiskModified {
                expected: plan.expected_after.clone(),
                current,
            },
            "临发布复核发现磁盘文件已变化，已中止恢复该文件".to_owned(),
        ));
    }
    atomic_replace_file(&at, &stat, &plan.before_bytes, ".durio-replace-undo-").map_err(|e| {
        fail(
            ReplaceUndoConflictReason::Unreadable {
                detail: e.to_string(),
            },
            format!("写回原字节失败（{e}）"),
        )
    })?;
    Ok(version(&plan.before_bytes))
}

fn atomic_replace_file(
    at: &crate::workspace_files::EntryAt<'_>,
    before_stat: &rustix::fs::Stat,
    bytes: &[u8],
    prefix: &str,
) -> io::Result<()> {
    let temp = format!("{prefix}{}", uuid::Uuid::now_v7());
    let mode_bits = (before_stat.st_mode & 0o7777) as RawMode;
    let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let fd = at_fs::openat(&at.parent, &temp, flags, Mode::from_raw_mode(mode_bits))?;
    let mut file = File::from(fd);
    let write_res = (|| -> io::Result<()> {
        file.write_all(bytes)?;
        let _ = at_fs::fchmod(&file, Mode::from_raw_mode(mode_bits));
        file.sync_all()?;
        Ok(())
    })();
    drop(file);
    if let Err(err) = write_res {
        let _ = at_fs::unlinkat(&at.parent, &temp, at_fs::AtFlags::empty());
        return Err(err);
    }
    if let Err(err) = require_version(before_stat, at.stat()?.as_ref()) {
        let _ = at_fs::unlinkat(&at.parent, &temp, at_fs::AtFlags::empty());
        return Err(err);
    }
    if let Err(err) = at_fs::renameat(&at.parent, &temp, &at.parent, at.name) {
        let _ = at_fs::unlinkat(&at.parent, &temp, at_fs::AtFlags::empty());
        return Err(err.into());
    }
    Ok(())
}

// —— 同源预览扫描器 ——

struct PreviewRunner<'a> {
    pattern: Regex,
    include: GlobSet,
    exclude: GlobSet,
    replacement: &'a str,
    regex_mode: bool,
    limits: Limits,
    protected: &'a crate::workspace::ProtectedDirs,
    started: Instant,
    files: Vec<ReplaceFilePreview>,
    stats: SearchStats,
    dirty_by_key: HashMap<(String, String), &'a DirtyBufferInput>,
    visited_dirty: HashSet<(String, String)>,
    busy_provider: &'a BusyProvider,
}

impl<'a> PreviewRunner<'a> {
    #[allow(clippy::too_many_arguments)]
    fn new(
        pattern: Regex,
        include: GlobSet,
        exclude: GlobSet,
        replacement: &'a str,
        regex_mode: bool,
        limits: Limits,
        protected: &'a crate::workspace::ProtectedDirs,
        skipped_workspaces: Vec<durio_protocol::app::SkippedWorkspace>,
        dirty_buffers: &'a [DirtyBufferInput],
        busy_provider: &'a BusyProvider,
    ) -> Self {
        let mut dirty_by_key = HashMap::new();
        for buf in dirty_buffers {
            let norm = normalize_rel(&buf.path);
            dirty_by_key.insert((buf.workspace_id.clone(), norm), buf);
        }
        Self {
            pattern,
            include,
            exclude,
            replacement,
            regex_mode,
            limits,
            protected,
            started: Instant::now(),
            files: Vec::new(),
            stats: SearchStats {
                searched: 0,
                matches: 0,
                limit: None,
                binary: 0,
                too_large: 0,
                restricted: 0,
                links: 0,
                unreadable: Vec::new(),
                skipped_workspaces,
            },
            dirty_by_key,
            visited_dirty: HashSet::new(),
            busy_provider,
        }
    }

    fn reached(&self) -> Option<SearchLimit> {
        if self.stats.matches >= self.limits.matches {
            Some(SearchLimit::Matches)
        } else if self.files.len() >= self.limits.files {
            Some(SearchLimit::Files)
        } else if self.started.elapsed() >= self.limits.time {
            Some(SearchLimit::Time)
        } else {
            None
        }
    }

    fn scan_roots(&mut self, roots: &[ScopedRoot], include_ignored: bool) {
        let mut busy_by_ws: HashMap<String, HashSet<String>> = HashMap::new();
        for scoped in roots {
            let set: HashSet<String> = (self.busy_provider)(&scoped.workspace_id)
                .into_iter()
                .collect();
            busy_by_ws.insert(scoped.workspace_id.clone(), set);
        }

        'roots: for scoped in roots {
            if let Some(limit) = self.reached() {
                self.stats.limit = Some(limit);
                break;
            }
            for entry in walker(&scoped.root, include_ignored, |_| true).build() {
                if let Some(limit) = self.reached() {
                    self.stats.limit = Some(limit);
                    break 'roots;
                }
                match entry {
                    Ok(entry) => self.visit_entry(scoped, &entry, &busy_by_ws),
                    Err(e) => self.stats.unreadable.push(walk_failure(scoped, &e)),
                }
                if self.stats.limit.is_some() {
                    break 'roots;
                }
            }
        }

        // 补充扫描属于当前作用域、但未被磁盘遍历访问到的已打开脏缓冲（例如刚编辑出新匹配或命中忽略规则）。
        if self.stats.limit.is_none() {
            let root_map: HashMap<&str, &ScopedRoot> =
                roots.iter().map(|r| (r.workspace_id.as_str(), r)).collect();
            let mut unvisited: Vec<((String, String), &'a DirtyBufferInput)> = self
                .dirty_by_key
                .iter()
                .filter(|(key, _)| !self.visited_dirty.contains(*key))
                .map(|(key, dirty)| (key.clone(), *dirty))
                .collect();
            unvisited.sort_by(|(a, _), (b, _)| a.cmp(b));
            for (key, dirty) in unvisited {
                if let Some(limit) = self.reached() {
                    self.stats.limit = Some(limit);
                    break;
                }
                let Some(scoped) = root_map.get(key.0.as_str()) else {
                    continue;
                };
                if !self.matches_globs(&key.1) {
                    continue;
                }
                self.scan_dirty_buffer(scoped, &key.1, dirty);
                if self.stats.limit.is_some() {
                    break;
                }
            }
        }
    }

    fn matches_globs(&self, rel: &str) -> bool {
        let included = self.include.is_empty() || self.include.is_match(rel);
        included && !self.exclude.is_match(rel)
    }

    fn visit_entry(
        &mut self,
        scoped: &ScopedRoot,
        entry: &ignore::DirEntry,
        busy_by_ws: &HashMap<String, HashSet<String>>,
    ) {
        let Some(file_type) = entry.file_type().filter(|t| !t.is_dir()) else {
            return;
        };
        let rel = normalize_rel(&relative_to(&scoped.root, entry.path()));
        if !self.matches_globs(&rel) {
            return;
        }
        if file_type.is_symlink() {
            let restricted = entry
                .path()
                .canonicalize()
                .is_ok_and(|real| self.protected.holds(&real));
            if restricted {
                self.stats.restricted += 1;
            } else {
                self.stats.links += 1;
            }
            return;
        }
        if !file_type.is_file() {
            return;
        }
        let key = (scoped.workspace_id.clone(), rel.clone());
        if let Some(dirty) = self.dirty_by_key.get(&key).copied() {
            self.visited_dirty.insert(key);
            self.scan_dirty_buffer(scoped, &rel, dirty);
            return;
        }
        self.scan_disk_file(scoped, entry.path(), rel, busy_by_ws);
    }

    fn scan_dirty_buffer(&mut self, scoped: &ScopedRoot, rel: &str, dirty: &DirtyBufferInput) {
        self.stats.searched += 1;
        let remaining = self.limits.matches.saturating_sub(self.stats.matches);
        let scanned = scan_text(
            &self.pattern,
            &dirty.text,
            Some((self.replacement, self.regex_mode)),
            Some(remaining),
        );
        if scanned.truncated {
            self.stats.limit = Some(SearchLimit::Matches);
        }
        if scanned.spans.is_empty() {
            return;
        }
        self.stats.matches += scanned.spans.len() as u64;
        let matches = scanned
            .spans
            .into_iter()
            .map(|s| {
                let replacement_preview = s.replacement_preview();
                ReplaceMatchPreview {
                    match_index: s.match_index,
                    line: s.line,
                    column: s.column,
                    length: s.length,
                    before: s.before,
                    text: s.text,
                    after: s.after,
                    replacement_preview,
                    replacement_text: s.replacement,
                }
            })
            .collect();
        self.files.push(ReplaceFilePreview {
            workspace_id: scoped.workspace_id.clone(),
            workspace_label: scoped.workspace_label.clone(),
            path: rel.to_owned(),
            target: dirty.target.clone(),
            source: ReplacePreviewSource::DirtyBuffer,
            version: dirty.base.clone(),
            revision: Some(dirty.revision),
            generation: Some(dirty.generation),
            busy: false,
            read_only: None,
            read_only_permission: false,
            matches,
        });
    }

    fn scan_disk_file(
        &mut self,
        scoped: &ScopedRoot,
        path: &Path,
        rel: String,
        busy_by_ws: &HashMap<String, HashSet<String>>,
    ) {
        let meta = match std::fs::metadata(path) {
            Ok(meta) => meta,
            Err(e) => {
                self.stats.unreadable.push(UnreadablePath {
                    workspace_id: scoped.workspace_id.clone(),
                    workspace_label: scoped.workspace_label.clone(),
                    path: rel,
                    problem: access_problem(&e),
                });
                return;
            }
        };
        if meta.len() > EDIT_BYTES {
            self.stats.too_large += 1;
            return;
        }
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) => {
                self.stats.unreadable.push(UnreadablePath {
                    workspace_id: scoped.workspace_id.clone(),
                    workspace_label: scoped.workspace_label.clone(),
                    path: rel,
                    problem: access_problem(&e),
                });
                return;
            }
        };
        let Decoded::Text(_, text) = decode(&bytes) else {
            self.stats.binary += 1;
            return;
        };
        self.stats.searched += 1;
        let remaining = self.limits.matches.saturating_sub(self.stats.matches);
        let scanned = scan_text(
            &self.pattern,
            &text,
            Some((self.replacement, self.regex_mode)),
            Some(remaining),
        );
        if scanned.truncated {
            self.stats.limit = Some(SearchLimit::Matches);
        }
        if scanned.spans.is_empty() {
            return;
        }
        self.stats.matches += scanned.spans.len() as u64;
        let read_only = editable_encoding(&bytes).err();
        let read_only_permission = meta.permissions().readonly();
        let busy = busy_by_ws
            .get(&scoped.workspace_id)
            .is_some_and(|set| set.contains(&rel));
        let matches = scanned
            .spans
            .into_iter()
            .map(|s| {
                let replacement_preview = s.replacement_preview();
                ReplaceMatchPreview {
                    match_index: s.match_index,
                    line: s.line,
                    column: s.column,
                    length: s.length,
                    before: s.before,
                    text: s.text,
                    after: s.after,
                    replacement_preview,
                    replacement_text: None,
                }
            })
            .collect();
        self.files.push(ReplaceFilePreview {
            workspace_id: scoped.workspace_id.clone(),
            workspace_label: scoped.workspace_label.clone(),
            path: rel.clone(),
            target: scoped.root.join(&rel).display().to_string(),
            source: ReplacePreviewSource::Disk,
            version: version(&bytes),
            revision: None,
            generation: None,
            busy,
            read_only,
            read_only_permission,
            matches,
        });
    }

    fn finish(self) -> ReplacePreviewOutcome {
        let mut reasons = Vec::new();
        if let Some(limit) = self.stats.limit {
            let label = match limit {
                SearchLimit::Matches => "10,000 处匹配",
                SearchLimit::Files => "2,000 个文件",
                SearchLimit::Time => "30 秒",
            };
            reasons.push(format!("已达到搜索上限（{label}），仅替换当前已预览范围"));
        }
        if !self.stats.skipped_workspaces.is_empty() {
            let names: Vec<&str> = self
                .stats
                .skipped_workspaces
                .iter()
                .map(|w| w.workspace_label.as_str())
                .collect();
            reasons.push(format!(
                "已跳过不可用工作目录（{}），仅替换当前已预览范围",
                names.join("、")
            ));
        }
        let scope_limited = !reasons.is_empty();
        ReplacePreviewOutcome::Previewed {
            files: self.files,
            stats: self.stats,
            scope_limited,
            scope_limit_reasons: reasons,
        }
    }
}

fn normalize_rel(path: &str) -> String {
    path.trim_start_matches("./").to_owned()
}

#[cfg(test)]
mod tests;
