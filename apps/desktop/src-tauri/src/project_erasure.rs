//! Workspace 软移除与项目彻底清除的宿主编排服务（票 149；规格 141 §2.5、Q4／Q6）。
//!
//! - `remove_workspace(workspace_id)`：核查 Q6 活跃执行拦截 -> 核心库软移除、删草稿并切活动 Workspace ->
//!   提交后卸载该根的 `FileWatch` 并安全删除 `providers.noindex/*/<ws-id>/`、`index.noindex/<ws-id>/`、
//!   `copies/<ws-id>/`；绝不触碰用户磁盘文件；
//! - `storage_usage(project_id)`：返回项目与全局应用数据区占用；
//! - `preview_project_erasure(project_id)`：经只读 WAL 快照汇总删除范围、共享 Blob、派生目录、应用内副本与阻塞资源；
//! - `erase_project(project_id, copy_choice)`：核查 Q6 活跃执行 -> 先追加并 fsync `ledger::Entry::ProjectErasure` ->
//!   单事务叶到根删除全表记录 -> 提交后卸载监听、经 `CoreStore::release_blob` 释放独占 Blob（共享 Blob 自动保留）、
//!   清理全部子 Workspace 派生目录与用户显式勾选的应用内副本。

use std::path::Path;
use std::sync::{Arc, Mutex};

use durio_protocol::app::{
    CopyChoice, CopyOutcome, DirectoryState, EraseProjectOutcome, EraseProjectRefusal, InAppCopy,
    InAppCopyKind, ProjectErasurePreview, RemoveWorkspace, RemoveWorkspaceRefusal, StorageUsage,
};

use crate::blob_store::{BlobStore, Collect};
use crate::data_area::AppDataArea;
use crate::file_watch::FileWatch;
use crate::ledger::{Entry, Ledger};
use crate::storage_usage::{dedup_warnings, dir_bytes_no_follow};
use crate::store::{
    CoreStore, EraseProjectStored, ProjectErasing, RegisteredWorkspace, RemoveWorkspaceStored,
};
use crate::trace_cleanup::in_app_copies;
use crate::workspace::{directory_state, project_view};

pub struct ProjectErasure {
    store: Arc<Mutex<CoreStore>>,
    blobs: Arc<BlobStore>,
    area: Arc<AppDataArea>,
    files: Arc<FileWatch>,
    ledger: Ledger,
}

impl ProjectErasure {
    pub fn new(
        store: Arc<Mutex<CoreStore>>,
        blobs: Arc<BlobStore>,
        area: Arc<AppDataArea>,
        files: Arc<FileWatch>,
    ) -> Self {
        Self {
            ledger: Ledger::new(&area),
            store,
            blobs,
            area,
            files,
        }
    }

    /// 从项目软移除指定工作目录（票 149、Q6 裁定）。
    pub fn remove_workspace(&self, workspace_id: &str) -> Result<RemoveWorkspace, String> {
        let stored = CoreStore::lock(&self.store)?
            .remove_workspace(workspace_id, pick_next_available_workspace)
            .map_err(|e| format!("移除工作目录失败：{e}"))?;
        match stored {
            RemoveWorkspaceStored::WorkspaceNotFound => Ok(RemoveWorkspace::Refused {
                reason: RemoveWorkspaceRefusal::WorkspaceNotFound {
                    workspace_id: workspace_id.to_owned(),
                },
            }),
            RemoveWorkspaceStored::AlreadyRemoved => Ok(RemoveWorkspace::Refused {
                reason: RemoveWorkspaceRefusal::AlreadyRemoved {
                    workspace_id: workspace_id.to_owned(),
                },
            }),
            RemoveWorkspaceStored::ActiveExecutions(blockers) => Ok(RemoveWorkspace::Refused {
                reason: RemoveWorkspaceRefusal::ActiveExecutions { blockers },
            }),
            RemoveWorkspaceStored::Removed {
                workspace,
                removed_at,
                project,
                deleted_drafts,
            } => {
                // 提交后卸载该根监听器（不影响同仓其他 worktree）并安全清理派生目录，绝不动磁盘上的工作目录文件。
                self.files.unwatch_workspace(&workspace.id);
                let cleanup = self.area.remove_workspace_derived_dirs(&workspace.id);
                let project = Box::new(project_view(*project));
                let notice = format!(
                    "已从项目移除工作目录 {}（历史记录已保留并标记为「Workspace 已移除」，磁盘文件未变动）",
                    workspace.root_path
                );
                Ok(RemoveWorkspace::Removed {
                    workspace,
                    removed_at,
                    project,
                    deleted_drafts,
                    cleaned_dirs: cleanup.removed,
                    cleanup_warnings: cleanup.warnings,
                    notice,
                })
            }
        }
    }

    /// 统计项目与全局应用数据区存储占用（票 149）。
    pub fn storage_usage(&self, project_id: &str) -> Result<StorageUsage, String> {
        crate::storage_usage::measure(&self.store, &self.area, project_id)
    }

    /// 只读预演项目彻底清除（不写 WAL、不长时间占核心库锁；票 149）。
    pub fn preview_project_erasure(
        &self,
        project_id: &str,
    ) -> Result<ProjectErasurePreview, String> {
        let snapshot = CoreStore::lock(&self.store)?
            .cleanup_snapshot()
            .map_err(|e| format!("无法打开项目清除预演快照：{e}"))?;
        let preview = snapshot
            .preview_project_erasure(project_id)
            .map_err(|e| format!("读取项目清除预演失败：{e}"))?
            .ok_or_else(|| format!("找不到项目 {project_id}"))?;
        drop(snapshot);

        let storage = preview.storage;
        let mut derived_dirs = Vec::new();
        let mut derived_bytes = 0u64;
        let mut dir_warnings = Vec::new();
        for ws_id in &storage.all_workspace_ids {
            let (dirs, warnings) = self.area.workspace_derived_dirs(ws_id);
            dir_warnings.extend(warnings);
            for dir in dirs {
                derived_bytes =
                    derived_bytes.saturating_add(dir_bytes_no_follow(&dir, &mut dir_warnings));
                derived_dirs.push(dir.display().to_string());
            }
        }
        derived_dirs.sort();
        let warnings = dedup_warnings(dir_warnings);
        let (copies, copies_unverified) = in_app_copies(&self.area, storage.earliest_record_at);

        Ok(ProjectErasurePreview {
            project: storage.project,
            workspace_paths: storage.workspace_paths,
            active_workspace_count: storage.active_workspace_count,
            removed_workspace_count: storage.removed_workspace_count,
            row_counts: storage.row_counts,
            core_db_estimated_bytes: storage.core_db_estimated_bytes,
            exclusive_blob_bytes: storage.blobs.exclusive_bytes,
            exclusive_blob_count: storage.blobs.exclusive_count,
            shared_blob_bytes: storage.blobs.shared_bytes,
            shared_blob_count: storage.blobs.shared_count,
            shared_blob_paths: storage.blobs.shared_paths,
            derived_dirs,
            derived_bytes,
            copies,
            copies_unverified,
            warnings,
            blockers: preview.blockers,
        })
    }

    /// 彻底清除指定项目的全部应用内数据（票 149、Q4／Q6 裁定）。
    /// 提交前先将 `Entry::ProjectErasure` 写入并落盘账本；提交后卸载监听、经 `release_blob` 回收独占 Blob、
    /// 删除全部子 Workspace 派生目录与用户显式勾选的应用内副本。
    pub fn erase_project(
        &self,
        project_id: &str,
        choice: &CopyChoice,
    ) -> Result<EraseProjectOutcome, String> {
        let at = crate::shared::now_millis();
        let stored = CoreStore::lock(&self.store)?.erase_project(
            project_id,
            at,
            ProjectErasing::Erase,
            || {
                self.ledger.append(&Entry::ProjectErasure {
                    at,
                    project_id: project_id.to_owned(),
                })
            },
        )?;
        match stored {
            EraseProjectStored::NotFound => Ok(EraseProjectOutcome::Refused {
                reason: EraseProjectRefusal::ProjectNotFound {
                    project_id: project_id.to_owned(),
                },
            }),
            EraseProjectStored::ActiveExecutions(blockers) => Ok(EraseProjectOutcome::Refused {
                reason: EraseProjectRefusal::ActiveExecutions { blockers },
            }),
            EraseProjectStored::Erased {
                project,
                erased_at,
                earliest_record_at,
                workspace_ids,
                candidate_blobs,
                current_project,
            } => {
                // 1. 提交后卸载该项目全部 Workspace 的文件监听。
                for ws_id in &workspace_ids {
                    self.files.unwatch_workspace(ws_id);
                }
                let mut cleanup_warnings = Vec::new();
                // 2. 经既有 CoreStore::release_blob + BlobStore::collect 释放独占 Blob，共享 Blob 自动保留。
                let (released_blob_count, shared_blobs_kept_count) =
                    self.release_candidate_blobs(&candidate_blobs, &mut cleanup_warnings);
                // 3. 安全删除全部子 Workspace（含已软移除）的应用内派生目录，绝不动磁盘上的项目文件。
                let mut cleaned_dirs = Vec::new();
                for ws_id in &workspace_ids {
                    let cleaned = self.area.remove_workspace_derived_dirs(ws_id);
                    cleaned_dirs.extend(cleaned.removed);
                    cleanup_warnings.extend(cleaned.warnings);
                }
                // 4. 按用户逐份勾选处理应用内副本；未勾选的保留，提交后出现的记为 NotConfirmed。
                let (mut copies, copies_unverified) = in_app_copies(&self.area, earliest_record_at);
                for copy in &mut copies {
                    copy.outcome = Some(settle_copy_safely(copy, choice));
                }
                let current_project = current_project.map(|record| Box::new(project_view(*record)));
                let notice = format!(
                    "已彻底清除项目「{}」的应用内数据（磁盘上的项目文件未变动）",
                    project.name
                );
                Ok(EraseProjectOutcome::Erased {
                    project_id: project.id,
                    project_name: project.name,
                    erased_at,
                    current_project,
                    deleted_workspaces: workspace_ids.len() as u64,
                    released_blob_count,
                    shared_blobs_kept_count,
                    cleaned_dirs,
                    copies,
                    copies_unverified,
                    cleanup_warnings,
                    notice,
                })
            }
        }
    }

    fn release_candidate_blobs(
        &self,
        candidate_blobs: &[String],
        warnings: &mut Vec<String>,
    ) -> (u64, u64) {
        if candidate_blobs.is_empty() {
            return (0, 0);
        }
        let columns = match CoreStore::lock(&self.store)
            .and_then(|s| s.blob_reference_columns().map_err(|e| e.to_string()))
        {
            Ok(columns) if !columns.is_empty() => columns,
            Ok(_) => {
                warnings.push("核心库缺少 Blob 引用列信息，独占 Blob 将由维护作业稍后回收".into());
                return (0, 0);
            }
            Err(err) => {
                warnings.push(format!("读取 Blob 引用列失败：{err}"));
                return (0, 0);
            }
        };
        let cutoff = crate::shared::now_millis().saturating_sub(crate::maintenance::GRACE_MS);
        let mut released = 0u64;
        let mut shared_kept = 0u64;
        let mut fresh_deferred = 0u64;
        let mut export_deferred = false;
        for blob_id in candidate_blobs {
            // 与 `maintenance::collect_one` 同锁序、逐份加锁：先持 CoreStore，再进 Blob 写入闸，遵守 24h 安全宽限期。
            // 先核查是否仍被其他项目引用，确保 24h 内写入的共享 Blob 准确计入 `shared_kept` 而不误报为宽限期独占对象。
            let verdict = CoreStore::lock(&self.store).and_then(|mut store| {
                if store
                    .is_blob_referenced(blob_id, &columns)
                    .map_err(|e| e.to_string())?
                {
                    return Ok(Collect::Referenced);
                }
                self.blobs.collect(blob_id, cutoff, || {
                    store
                        .release_blob(blob_id, &columns, cutoff)
                        .map_err(|e| e.to_string())
                })
            });
            match verdict {
                Ok(Collect::Removed) => released += 1,
                Ok(Collect::Referenced) => shared_kept += 1,
                Ok(Collect::Fresh) => fresh_deferred += 1,
                Ok(Collect::Exporting) => export_deferred = true,
                Err(err) => warnings.push(format!("回收 Blob {blob_id} 失败：{err}")),
            }
        }
        if fresh_deferred > 0 {
            warnings.push(format!(
                "有 {fresh_deferred} 份 24 小时内写入的独占对象仍在并发安全宽限期内，暂未立即删盘，宽限期结束后将由后台维护自动回收"
            ));
        }
        if export_deferred {
            warnings.push("存在在途导出，部分独占 Blob 将在导出结束后由维护作业回收".into());
        }
        (released, shared_kept)
    }
}

/// 优先切到项目内下一个磁盘此刻 `Available` 的未移除 Workspace；全部不可用时回退首个未移除项，无则 `None`。
fn pick_next_available_workspace(remaining: &[RegisteredWorkspace]) -> Option<String> {
    remaining
        .iter()
        .find(|(ws, recorded)| {
            matches!(
                directory_state(&ws.root_path, *recorded),
                DirectoryState::Available { .. }
            )
        })
        .or_else(|| remaining.first())
        .map(|(ws, _)| ws.id.clone())
}

/// 一份应用内副本按用户勾选结果处置（不跟随符号链接）。
fn settle_copy_safely(copy: &InAppCopy, choice: &CopyChoice) -> CopyOutcome {
    if !choice.shown.contains(&copy.path) {
        return CopyOutcome::NotConfirmed;
    }
    if !choice.delete.contains(&copy.path) {
        return CopyOutcome::Kept;
    }
    let path = Path::new(&copy.path);
    let meta = match std::fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return CopyOutcome::Deleted,
        Err(err) => {
            return CopyOutcome::Failed {
                reason: err.to_string(),
            };
        }
    };
    let deleted = if meta.file_type().is_symlink() || !meta.is_dir() {
        std::fs::remove_file(path)
    } else {
        match copy.kind {
            InAppCopyKind::Replaced => std::fs::remove_dir_all(path),
            _ => std::fs::remove_file(path),
        }
    };
    match deleted {
        Ok(()) => CopyOutcome::Deleted,
        Err(err) => CopyOutcome::Failed {
            reason: err.to_string(),
        },
    }
}

#[cfg(test)]
mod tests;
