//! 追踪内容清理（票 129、票 11、票 19 Q16）：删除选中 Run 的对话、请求、流事件、回复、工具参数与结果、附件，
//! 留下骨架、用量与费用；每次清理在提交之前写一条撤销与清除账本。原内容的 Blob 解除引用后由维护作业回收。
//! 彻底清除（票 130）走同一入口：连同统计贡献、改动批次与检查点一起删除，写历史缺口，并列出仍含这些记录的应用内
//! 副本，用户勾选时一并删除。

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use durio_protocol::app::{
    CleanupRefusal, ContentCleanup, CopyChoice, CopyOutcome, InAppCopy, InAppCopyKind,
    RunSelection, TraceErasure,
};
use sha2::{Digest, Sha256};

use crate::blob_store::{BlobRef, BlobStore};
use crate::checkpoint_retention::{Hold, Retention};
use crate::data_area::AppDataArea;
use crate::ledger::{Entry, Ledger};
use crate::snapshot_restore::{parse_replaced_dir, parse_snapshot_file, replaced_dir};
use crate::store::{Cleaning, CoreStore, Erasing, RunScope};

pub struct TraceCleanup {
    store: Arc<Mutex<CoreStore>>,
    blobs: Arc<BlobStore>,
    area: Arc<AppDataArea>,
    ledger: Ledger,
}

/// 清理后必填的 Blob 引用改指这份空内容。
pub fn empty_blob(blobs: &BlobStore) -> Result<BlobRef, String> {
    blobs
        .put(b"", "application/octet-stream")
        .map_err(|e| format!("无法保存空内容：{e}"))
}

fn empty_blob_id() -> String {
    crate::blob_store::hex(&Sha256::digest(b""))
}

impl TraceCleanup {
    pub fn new(
        store: Arc<Mutex<CoreStore>>,
        blobs: Arc<BlobStore>,
        area: Arc<AppDataArea>,
    ) -> Self {
        Self {
            store,
            blobs,
            ledger: Ledger::new(&area),
            area,
        }
    }

    /// 预演（票 133）：经独立只读 WAL 快照求出范围、跳过的 Run 与仍在本机的附件，不写 WAL、不长时间占住核心库锁。
    #[cfg(test)]
    pub fn preview(
        &self,
        workspace_id: &str,
        selection: &RunSelection,
    ) -> Result<ContentCleanup, String> {
        self.preview_in(RunScope::Workspace(workspace_id), selection)
    }

    /// 按显式作用域预演追踪内容清理（票 133／148）：支持单 Workspace 或整个 Project 跨工作目录。
    pub fn preview_in(
        &self,
        scope: RunScope<'_>,
        selection: &RunSelection,
    ) -> Result<ContentCleanup, String> {
        let snapshot = CoreStore::lock(&self.store)?
            .cleanup_snapshot()
            .map_err(|e| format!("无法打开内容清理预演快照：{e}"))?;
        let (mut done, earliest) = snapshot
            .preview_content_cleanup_in(scope, selection, &empty_blob_id())
            .map_err(|e| e.to_string())?;
        if let Some(earliest) = earliest {
            (done.copies, done.copies_unverified) = in_app_copies(&self.area, earliest);
        }
        Ok(done)
    }

    /// 清理选择里的 Run。逐个选中时有不能清理的就整次不做，提示先结束；按日期选时跳过它们。
    /// 提交之后按 `choice` 处理仍含原文的应用内副本（评审修复 D-2）。
    #[cfg(test)]
    pub fn clean(
        &self,
        workspace_id: &str,
        selection: &RunSelection,
        choice: &CopyChoice,
    ) -> Result<ContentCleanup, String> {
        self.clean_in(RunScope::Workspace(workspace_id), selection, choice)
    }

    /// 按显式作用域执行追踪内容清理（票 129／148）。
    pub fn clean_in(
        &self,
        scope: RunScope<'_>,
        selection: &RunSelection,
        choice: &CopyChoice,
    ) -> Result<ContentCleanup, String> {
        let whole = matches!(selection, RunSelection::Runs { .. });
        let failed = |e: String| format!("内容清理未完成：{e}");
        let empty = empty_blob(&self.blobs).map_err(failed)?;
        let (mut done, earliest) = {
            let mut store = CoreStore::lock(&self.store).map_err(failed)?;
            let run_ids = store
                .selected_runs_in(scope, selection)
                .map_err(|e| failed(format!("读取所选 Run 失败：{e}")))?;
            let at = crate::shared::now_millis();
            let done = store.clean_run_content(
                &run_ids,
                &empty,
                at,
                Cleaning::Clean { whole },
                |done| {
                    self.ledger.append(&Entry::ContentCleanup {
                        at,
                        run_ids: done.cleared.clone(),
                    })
                },
            )?;
            let earliest = store.earliest_accepted(&done.cleared);
            (done, earliest)
        };
        // 迁移前快照与被替换库里同样有被清理的原文（评审修复 D-2）：列出，默认保留，只删用户勾选的。提交之后的问题
        // 不让整次报错。
        match earliest {
            Ok(Some(earliest)) => {
                (done.copies, done.copies_unverified) = in_app_copies(&self.area, earliest);
            }
            Ok(None) => {}
            Err(e) => done.copies_unverified = Some(format!("未能核实副本：{e}")),
        }
        for copy in &mut done.copies {
            copy.outcome = Some(settle(copy, choice));
        }
        Ok(done)
    }

    /// 彻底清除的预演（票 133）：经独立只读 WAL 快照求出范围、跳过的 Run 与原因、仍在本机的附件与应用内副本；
    /// 什么都不改，也不长时间占住核心库锁。
    #[cfg(test)]
    pub fn preview_erasure(
        &self,
        workspace_id: &str,
        selection: &RunSelection,
    ) -> Result<TraceErasure, String> {
        self.preview_erasure_in(RunScope::Workspace(workspace_id), selection)
    }

    /// 按显式作用域预演追踪彻底清除（票 133／148）。
    pub fn preview_erasure_in(
        &self,
        scope: RunScope<'_>,
        selection: &RunSelection,
    ) -> Result<TraceErasure, String> {
        let snapshot = CoreStore::lock(&self.store)?
            .cleanup_snapshot()
            .map_err(|e| format!("无法打开彻底清除预演快照：{e}"))?;
        let batches = snapshot
            .selection_batches_in(scope, selection)
            .map_err(|e| format!("读取所选 Run 的改动批次失败：{e}"))?;
        let held = self.held_batches(batches)?;
        let erased = snapshot
            .preview_trace_erasure_in(scope, selection, &held)
            .map_err(|e| e.to_string())?;
        let mut done = erased.done;
        if let Some(earliest) = erased.earliest {
            (done.copies, done.copies_unverified) = in_app_copies(&self.area, earliest);
        }
        Ok(done)
    }

    /// 彻底清除选择里的 Run。逐个选中时有不能清除的就整次不做；按日期选时跳过它们。提交之后按 `choice` 处理仍含
    /// 这些记录的应用内副本，逐份记下结局；提交之后的问题不再让整次报错（评审修复 S-1）。
    #[cfg(test)]
    pub fn erase(
        &self,
        workspace_id: &str,
        selection: &RunSelection,
        choice: &CopyChoice,
    ) -> Result<TraceErasure, String> {
        self.erase_in(RunScope::Workspace(workspace_id), selection, choice)
    }

    /// 按显式作用域执行追踪彻底清除（票 130／148）。
    pub fn erase_in(
        &self,
        scope: RunScope<'_>,
        selection: &RunSelection,
        choice: &CopyChoice,
    ) -> Result<TraceErasure, String> {
        let whole = matches!(selection, RunSelection::Runs { .. });
        let (run_ids, batches) = {
            let store = CoreStore::lock(&self.store)?;
            let run_ids = store
                .selected_runs_in(scope, selection)
                .map_err(|e| format!("读取所选 Run 失败：{e}"))?;
            let batches = store
                .selection_batches_in(scope, selection)
                .map_err(|e| format!("读取所选 Run 的改动批次失败：{e}"))?;
            (run_ids, batches)
        };
        let held = self.held_batches(batches)?;
        let at = crate::shared::now_millis();
        let erased = CoreStore::lock(&self.store)?.erase_runs(
            &run_ids,
            &held,
            at,
            Erasing::Erase { whole },
            |done| {
                self.ledger.append(&Entry::Erasure {
                    at,
                    run_ids: done.erased.clone(),
                })
            },
        )?;
        let mut done = erased.done;
        if let Some(earliest) = erased.earliest {
            (done.copies, done.copies_unverified) = in_app_copies(&self.area, earliest);
        }
        for copy in &mut done.copies {
            copy.outcome = Some(settle(copy, choice));
        }
        Ok(done)
    }

    /// 待审阅与冲突要读磁盘，在事务之外按票 127 的保留判断求出；固定与恢复中在事务里再核对一次。
    fn held_batches(
        &self,
        batches: Vec<(String, String)>,
    ) -> Result<HashMap<String, CleanupRefusal>, String> {
        if batches.is_empty() {
            return Ok(HashMap::new());
        }
        let retention = Retention::new(self.store.clone(), self.blobs.clone());
        let mut held = HashMap::new();
        for (run_id, batch_id) in batches {
            if held.contains_key(&run_id) {
                continue;
            }
            if let Some(hold) = retention.hold(&batch_id)? {
                held.insert(run_id, refusal(hold));
            }
        }
        Ok(held)
    }
}

fn refusal(hold: Hold) -> CleanupRefusal {
    match hold {
        Hold::Pinned => CleanupRefusal::Pinned,
        Hold::PendingReview => CleanupRefusal::PendingReview,
        Hold::Conflict => CleanupRefusal::Conflict,
        Hold::Restoring => CleanupRefusal::Restoring,
        Hold::RunInFlight => CleanupRefusal::Running,
    }
}

/// 仍可能含 `earliest` 之后受理的记录的应用内副本：此后保存的迁移前快照与失败材料，以及此后被替换的库。读不出的
/// 目录不让整次失败，另记「未能核实副本」与原因（评审修复 S-1）。文件名与 `replaced/` 布局复用
/// [`crate::snapshot_restore`]（票 136）。
pub fn in_app_copies(area: &AppDataArea, earliest: i64) -> (Vec<InAppCopy>, Option<String>) {
    let mut copies = vec![];
    let mut unverified = vec![];
    for (dir, kind) in [
        (area.backups_dir(), None),
        (replaced_dir(area), Some(InAppCopyKind::Replaced)),
    ] {
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                unverified.push(format!("无法读取 {}：{e}", dir.display()));
                continue;
            }
        };
        for entry in entries {
            let path = match entry {
                Ok(entry) => entry.path(),
                Err(e) => {
                    unverified.push(format!("无法读取 {}：{e}", dir.display()));
                    continue;
                }
            };
            let found = match kind {
                Some(kind) => parse_replaced_dir(&path).map(|at| (kind, at)),
                None => parse_snapshot_file(&path).map(|parsed| {
                    let kind = if parsed.partial {
                        InAppCopyKind::FailedSnapshot
                    } else {
                        InAppCopyKind::Snapshot
                    };
                    (kind, parsed.saved_at_ms as i64)
                }),
            };
            if let Some((kind, saved_at)) = found
                && saved_at >= earliest
            {
                copies.push(InAppCopy {
                    kind,
                    path: path.display().to_string(),
                    saved_at,
                    outcome: None,
                });
            }
        }
    }
    copies.sort_by_key(|c| c.saved_at);
    let unverified =
        (!unverified.is_empty()).then(|| format!("未能核实副本：{}", unverified.join("；")));
    (copies, unverified)
}

/// 一份副本按用户的选择处理：确认框里没有的不删；勾选的删除，删不掉的记下原因。
fn settle(copy: &InAppCopy, choice: &CopyChoice) -> CopyOutcome {
    if !choice.shown.contains(&copy.path) {
        return CopyOutcome::NotConfirmed;
    }
    if !choice.delete.contains(&copy.path) {
        return CopyOutcome::Kept;
    }
    let path = Path::new(&copy.path);
    let deleted = match copy.kind {
        InAppCopyKind::Replaced => std::fs::remove_dir_all(path),
        _ => std::fs::remove_file(path),
    };
    match deleted {
        Ok(()) => CopyOutcome::Deleted,
        Err(e) => CopyOutcome::Failed {
            reason: e.to_string(),
        },
    }
}

#[cfg(test)]
mod tests;
