//! 按实际版本审阅与接受改动（票 09、票 20、票 22、票 62）。
//!
//! - **批次结果**：写入者收束（最后一个在途命令有结局）之后、释放写入归属之前，按与基线相同的保护范围再捕获
//!   一次 Workspace（[`record_result`]）。基线与结果比较，就是这个批次真实可观察的创建、修改、删除与重命名；
//!   不据文件事件或命令推测。重命名只在「基线中的文件不在了、内容完全相同的文件出现在别处」且一一对应时判断。
//! - **审阅**：每项改动展示基线版本、批次结果版本与此刻磁盘上的版本。Inline Diff 比较基线与此刻的磁盘内容，
//!   不涉及 Git 的 HEAD 或 index。
//! - **接受**：是对此刻磁盘上某个具体版本的审阅决定，不写任何文件，也不是 Run 结束或 Verification。接受前
//!   重新读取磁盘核对展示的对象及版本，重命名同时核对原路径。任何一项已变或整批接受漏了改动时，都不记录。对象或版本之后变化，
//!   旧接受保留为历史，文件重新待审阅。
//! - **混合来源**：宿主的用户保存记录（票 51）表明批次期间或之后用户保存过该文件时标「含你的修改」；批次结果
//!   之后内容又变、却没有记录说明来源时标「归属不确定」。没有标示的改动只是批次期间观察到的改动，不据此断言
//!   出自 Agent（shell 命令期间的外部写入无法与之区分）。

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use durio_protocol::app::{
    AcceptChanges, AcceptOutcome, AcceptRefusal, AcceptScope, BatchResult, BatchReview, ChangeKind,
    ChangeSource, DiffSide, DiskObject, FileDiff, GapReason, NotTextReason, ObjectVersion,
    ProtectionGap, ReviewFile, ReviewRenameSource, ReviewState, ShownRenameSource, StaleFile,
};
use rustix::fs::{FileType, Stat};
use sha2::{Digest, Sha256};

use crate::baseline;
use crate::blob_store::{BlobStore, hex};
use crate::redact::Redactor;
use crate::store::{
    BaselineEntry, BaselineObject, CoreStore, RecordedAcceptance, RestoredWrite, ReviewBatch,
    WrittenSave,
};
use crate::workspace_files::{
    Directory, EntryAt, ObjectIdentity, RegisteredRoot, missing_parent, require_version,
};

/// Inline Diff 按文本比较的上限；更大的文件只比较版本。
const DIFF_BYTES: usize = 5 * 1024 * 1024;

/// 写入者收束后、释放写入归属前：捕获批次结果并记下。已有持久结果时成功返回，不重新捕获/插入；未决门禁优先。
pub fn record_result(
    store: &Mutex<CoreStore>,
    blobs: &BlobStore,
    batch_id: &str,
    secrets: &Redactor,
) -> Result<(), String> {
    let Some(root) = pending_result_root(store, batch_id)? else {
        return Ok(());
    };
    let captured = baseline::capture_workspace(&root, secrets, blobs, &|_| {})
        .map_err(|e| format!("批次结果内容保存失败：{e}"))?;
    CoreStore::lock(store)?
        .record_batch_result(batch_id, &root.path, &captured)
        .map(drop)
        .map_err(|e| format!("批次结果没能记下：{e}"))
}

fn pending_result_root(
    store: &Mutex<CoreStore>,
    batch_id: &str,
) -> Result<Option<RegisteredRoot>, String> {
    let store = CoreStore::lock(store)?;
    if store
        .batch_has_unsettled_writers(batch_id)
        .map_err(unread)?
    {
        return Err("写入者收束尚未确认，批次结果继续等待核对".into());
    }
    let batch = store
        .review_batch(batch_id)
        .map_err(unread)?
        .ok_or("不是可审阅的批次")?;
    Ok(batch.result.is_none().then_some(batch.root))
}

/// 审阅的宿主入口。
pub struct Review {
    store: Arc<Mutex<CoreStore>>,
    blobs: Arc<BlobStore>,
}

/// 一项改动：基线与结果比较得出（63 恢复据此预检）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Change {
    pub(crate) path: String,
    pub(crate) kind: ChangeKind,
    /// 基线中对应的路径（重命名时是原路径）。
    pub(crate) baseline_path: String,
    pub(crate) baseline: ObjectVersion,
    pub(crate) result: Option<ObjectVersion>,
    pub(crate) result_identity: Option<ObjectIdentity>,
}

/// 已收束批次的记录，从核心库一次读出：结果捕获时间、改动、接受，以及各改动路径上的用户保存与恢复写入。
struct Settled {
    captured_at: i64,
    changes: Vec<Change>,
    acceptances: Vec<RecordedAcceptance>,
    writes: Vec<Writes>,
}

/// 一个改动路径上有记录的写入：用户保存（票 51）与恢复（票 63）。
struct Writes {
    saves: Vec<WrittenSave>,
    restores: Vec<RestoredWrite>,
}

impl Settled {
    fn change(&self, path: &str) -> Option<&Change> {
        self.changes.iter().find(|c| c.path == path)
    }
}

impl Review {
    pub fn new(store: Arc<Mutex<CoreStore>>, blobs: Arc<BlobStore>) -> Self {
        Self { store, blobs }
    }

    /// Workspace 的可审阅批次，最近的在前。写入者仍持有归属的批次列出但没有改动。
    pub fn batches(&self, workspace_id: &str) -> Result<Vec<BatchReview>, String> {
        let rows = self.store()?.review_batches(workspace_id).map_err(unread)?;
        rows.into_iter().map(|row| self.review(row)).collect()
    }

    fn review(&self, row: ReviewBatch) -> Result<BatchReview, String> {
        let files = match self.settled(&row)? {
            Some(settled) => files(&row, &settled),
            None => Vec::new(),
        };
        let restores = self.store()?.restores(&row.id).map_err(unread)?;
        Ok(BatchReview {
            restores,
            result: row.result.map(|(checkpoint_id, captured_at)| BatchResult {
                checkpoint_id,
                captured_at,
            }),
            batch_id: row.id,
            run_id: row.run_id,
            seq: row.seq,
            state: row.state,
            opened_at: row.opened_at,
            baseline_id: row.baseline_id,
            root_path: row.root.path,
            files,
        })
    }

    /// 批次中一个改动的 Inline Diff：基线一侧读自检查点（按内容标识核对），另一侧是此刻的磁盘。
    pub fn diff(&self, batch_id: &str, path: &str) -> Result<FileDiff, String> {
        let row = self.batch(batch_id)?.ok_or("不是可审阅的批次")?;
        let settled = self
            .settled(&row)?
            .ok_or("写入者尚未收束，还没有可审阅的改动")?;
        let change = settled
            .change(path)
            .ok_or_else(|| format!("{path} 不是本批次的改动"))?;
        let baseline = self.baseline_side(&row.baseline_id, change);
        let root = row.root.open();
        let (current, current_object_identity) = current_side(&root, path);
        Ok(FileDiff {
            batch_id: batch_id.to_owned(),
            path: path.to_owned(),
            baseline,
            current,
            current_object_identity,
            rename_source: read_rename_source(&root, change),
        })
    }

    fn baseline_side(&self, checkpoint_id: &str, change: &Change) -> DiffSide {
        if !matches!(change.baseline, ObjectVersion::File { .. }) {
            return object_side(change.baseline.clone());
        }
        match baseline::file_content(
            &self.store,
            &self.blobs,
            checkpoint_id,
            &change.baseline_path,
        ) {
            Ok(Some(bytes)) => text_side(change.baseline.clone(), bytes),
            Ok(None) => unreachable!("基线中登记为文件的路径有内容标识"),
            Err(detail) => DiffSide::Unreadable { detail },
        }
    }

    /// 接受展示中的版本（见模块说明）。`Err` 只表示核心库读写失败：此时没有记录接受。
    pub fn accept(&self, request: &AcceptChanges) -> Result<AcceptOutcome, String> {
        let stale = match self.checked(request)? {
            Ok(stale) => stale,
            Err(reason) => return Ok(AcceptOutcome::Refused { reason }),
        };
        if !stale.is_empty() {
            return Ok(AcceptOutcome::Stale { files: stale });
        }
        let accepted_at = self
            .store()?
            .record_acceptance(request)
            .map_err(|e| format!("接受没能记下：{e}"))?;
        Ok(AcceptOutcome::Accepted { accepted_at })
    }

    /// 接受前的核对：请求形状、批次、写入者是否已收束，再按此刻的磁盘核对各文件（[`stale_files`]）。
    /// 返回展示已过时的文件，或拒绝原因。
    fn checked(
        &self,
        request: &AcceptChanges,
    ) -> Result<Result<Vec<StaleFile>, AcceptRefusal>, String> {
        let single = request.scope == AcceptScope::File && request.files.len() != 1;
        if request.files.is_empty() || single {
            return Ok(Err(AcceptRefusal::InvalidRequest));
        }
        let Some(row) = self.batch(&request.batch_id)? else {
            return Ok(Err(AcceptRefusal::UnknownBatch));
        };
        let Some(settled) = self.settled(&row)? else {
            return Ok(Err(AcceptRefusal::NotSettled));
        };
        Ok(stale_files(&row.root.open(), &settled, request))
    }

    fn batch(&self, batch_id: &str) -> Result<Option<ReviewBatch>, String> {
        self.store()?.review_batch(batch_id).map_err(unread)
    }

    /// 已收束（结果已记下）批次的记录；写入者仍持有归属或结果没能记下时为 None。
    fn settled(&self, row: &ReviewBatch) -> Result<Option<Settled>, String> {
        let store = self.store()?;
        let Some((changes, captured_at)) = batch_changes(&store, row)? else {
            return Ok(None);
        };
        let root = Path::new(&row.root.path);
        let writes = changes
            .iter()
            .map(|c| {
                Ok(Writes {
                    saves: store.written_saves(&saved_path(root, &c.path))?,
                    restores: store.restored_writes(&row.id, &c.path)?,
                })
            })
            .collect::<rusqlite::Result<_>>()
            .map_err(unread)?;
        Ok(Some(Settled {
            captured_at,
            acceptances: store.acceptances(&row.id).map_err(unread)?,
            changes,
            writes,
        }))
    }

    fn store(&self) -> Result<MutexGuard<'_, CoreStore>, String> {
        CoreStore::lock(&self.store)
    }
}

fn unread(e: rusqlite::Error) -> String {
    format!("读取审阅记录失败：{e}")
}

/// 已收束批次的改动与结果捕获时间；写入者仍持有归属或结果没能记下时为 None。
pub(crate) fn batch_changes(
    store: &CoreStore,
    row: &ReviewBatch,
) -> Result<Option<(Vec<Change>, i64)>, String> {
    let Some((result_id, captured_at)) = &row.result else {
        return Ok(None);
    };
    // 历史结果不证明此刻已收束；与结果捕获、重启占用使用同一持久写入者事实。
    if store.batch_has_unsettled_writers(&row.id).map_err(unread)? {
        return Ok(None);
    }
    let changes = changes(
        recorded_versions(store.checkpoint_objects(&row.baseline_id).map_err(unread)?),
        recorded_versions(store.checkpoint_objects(result_id).map_err(unread)?),
        store.checkpoint_gaps(result_id).map_err(unread)?,
    );
    Ok(Some((changes, *captured_at)))
}

/// 审阅中的各文件：此刻的磁盘版本、来源标示与审阅状态。
fn files(row: &ReviewBatch, settled: &Settled) -> Vec<ReviewFile> {
    let root = row.root.open();
    settled
        .changes
        .iter()
        .zip(&settled.writes)
        .map(|(change, writes)| {
            let (current, current_object_identity) = current_object(&root, &change.path);
            let rename_source = read_rename_source(&root, change);
            let window = (row.opened_at, settled.captured_at);
            let accepted: Vec<_> = settled
                .acceptances
                .iter()
                .filter(|recorded| recorded.path == change.path)
                .collect();
            ReviewFile {
                path: change.path.clone(),
                change: change.kind.clone(),
                baseline: change.baseline.clone(),
                result: change.result.clone(),
                sources: sources(writes, window, change.result.as_ref(), &current),
                review: review_state(
                    &accepted,
                    &current,
                    current_object_identity.as_deref(),
                    rename_source.as_ref(),
                    &writes.restores,
                ),
                current,
                current_object_identity,
                rename_source,
            }
        })
        .collect()
}

/// 接受前的核对：请求的每个文件都是本批次已确认结果的改动；整批接受须包含全部改动。返回展示版本已不是
/// 此刻磁盘上的对象及版本（或整批接受时没有展示）的文件；不能接受时为拒绝原因。
fn stale_files(
    root: &io::Result<Directory>,
    settled: &Settled,
    request: &AcceptChanges,
) -> Result<Vec<StaleFile>, AcceptRefusal> {
    let shown_changes = request
        .files
        .iter()
        .map(|shown| accepted_change(settled, &shown.path).map(|change| (shown, change)))
        .collect::<Result<Vec<_>, _>>()?;
    let mut stale = omitted_files(root, settled, request)?;
    for (shown, change) in shown_changes {
        let (now, object_identity) = current_object(root, &change.path);
        if !version_matches(
            &now,
            object_identity.as_deref(),
            &shown.version,
            shown.object_identity.as_deref(),
        ) {
            stale.push(StaleFile {
                path: shown.path.clone(),
                shown: Some(shown.version.clone()),
                now,
            });
        }
        stale.extend(stale_rename_source(
            root,
            change,
            shown.rename_source.as_ref(),
        )?);
    }
    stale.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(stale)
}

fn omitted_files(
    root: &io::Result<Directory>,
    settled: &Settled,
    request: &AcceptChanges,
) -> Result<Vec<StaleFile>, AcceptRefusal> {
    if request.scope != AcceptScope::Batch {
        return Ok(Vec::new());
    }
    let shown: BTreeSet<_> = request
        .files
        .iter()
        .map(|file| file.path.as_str())
        .collect();
    settled
        .changes
        .iter()
        .filter(|change| !shown.contains(change.path.as_str()))
        .map(|change| {
            accepted_change(settled, &change.path)?;
            Ok(StaleFile {
                path: change.path.clone(),
                shown: None,
                now: disk(root, &change.path),
            })
        })
        .collect()
}

fn stale_rename_source(
    root: &io::Result<Directory>,
    change: &Change,
    shown: Option<&ShownRenameSource>,
) -> Result<Option<StaleFile>, AcceptRefusal> {
    let current = read_rename_source(root, change);
    if rename_source_matches(current.as_ref(), shown) {
        return Ok(None);
    }
    let current = current.ok_or(AcceptRefusal::InvalidRequest)?;
    let shown = shown
        .filter(|source| source.path == current.path)
        .map(|source| source.version.clone());
    Ok(Some(StaleFile {
        path: current.path,
        shown,
        now: current.current,
    }))
}

/// 可以接受的改动：属于本批次，且结果版本已确认。
fn accepted_change<'a>(settled: &'a Settled, path: &str) -> Result<&'a Change, AcceptRefusal> {
    let change = settled
        .change(path)
        .ok_or_else(|| AcceptRefusal::NotInBatch {
            path: path.to_owned(),
        })?;
    if matches!(change.kind, ChangeKind::Unconfirmed { .. }) {
        return Err(AcceptRefusal::Unconfirmed {
            path: path.to_owned(),
        });
    }
    Ok(change)
}

/// 检查点对象按路径的版本。
#[derive(Debug)]
struct RecordedVersion {
    version: ObjectVersion,
    identity: Option<ObjectIdentity>,
}

fn recorded_versions(objects: Vec<(String, BaselineEntry)>) -> BTreeMap<String, RecordedVersion> {
    objects
        .into_iter()
        .map(|(path, entry)| {
            (
                path,
                RecordedVersion {
                    version: version_of(entry.object),
                    identity: entry.identity,
                },
            )
        })
        .collect()
}

fn version_of(object: BaselineObject) -> ObjectVersion {
    match object {
        BaselineObject::File { blob_id, byte_len } => ObjectVersion::File {
            sha256: blob_id,
            size: byte_len as u64,
        },
        BaselineObject::Directory => ObjectVersion::Directory,
        BaselineObject::Symlink { target } => ObjectVersion::Symlink { target },
    }
}

/// 基线与结果的差异（按路径排序）。结果中没能保护的路径记为未确认；其余按有无与版本比较，再把一一对应的
/// 「删除＋内容相同的创建」合为重命名。
fn changes(
    baseline: BTreeMap<String, RecordedVersion>,
    result: BTreeMap<String, RecordedVersion>,
    gaps: Vec<ProtectionGap>,
) -> Vec<Change> {
    let gaps: BTreeMap<_, _> = gaps.into_iter().map(|g| (g.path, g.reason)).collect();
    let paths: BTreeSet<&String> = baseline
        .keys()
        .chain(result.keys())
        .chain(gaps.keys())
        .collect();
    let changes = paths
        .into_iter()
        .filter_map(|path| {
            let before = recorded_version(baseline.get(path));
            let recorded = result.get(path);
            let (kind, after) = match covering_gap(&gaps, path) {
                Some(reason) => (
                    ChangeKind::Unconfirmed {
                        reason: reason.clone(),
                    },
                    None,
                ),
                None => {
                    let after = recorded_version(recorded);
                    (change_kind(&before, &after)?, Some(after))
                }
            };
            Some(Change {
                path: path.clone(),
                kind,
                baseline_path: path.clone(),
                baseline: before,
                result: after,
                result_identity: recorded.and_then(|object| object.identity),
            })
        })
        .collect();
    pair_renames(changes)
}

fn recorded_version(object: Option<&RecordedVersion>) -> ObjectVersion {
    object.map_or(ObjectVersion::Absent, |object| object.version.clone())
}

fn covering_gap<'a>(gaps: &'a BTreeMap<String, GapReason>, path: &str) -> Option<&'a GapReason> {
    Path::new(path)
        .ancestors()
        .filter_map(Path::to_str)
        .find_map(|path| gaps.get(if path.is_empty() { "." } else { path }))
}

fn change_kind(before: &ObjectVersion, after: &ObjectVersion) -> Option<ChangeKind> {
    match (before, after) {
        _ if before == after => None,
        (ObjectVersion::Absent, _) => Some(ChangeKind::Created),
        (_, ObjectVersion::Absent) => Some(ChangeKind::Deleted),
        _ => Some(ChangeKind::Modified),
    }
}

/// 删除的文件与内容相同的新建文件各只有一个时，合为一次重命名（记在新路径上）。
fn pair_renames(changes: Vec<Change>) -> Vec<Change> {
    let gone = unique_files(&changes, &ChangeKind::Deleted);
    let made = unique_files(&changes, &ChangeKind::Created);
    let renamed: BTreeMap<String, String> = gone
        .iter()
        .filter_map(|(sha, from)| Some((made.get(sha)?.clone(), from.clone())))
        .collect();
    let moved: BTreeSet<&String> = renamed.values().collect();
    changes
        .iter()
        .filter(|c| !moved.contains(&c.path))
        .cloned()
        .map(|mut c| {
            if let Some(from) = renamed.get(&c.path) {
                c.kind = ChangeKind::Renamed { from: from.clone() };
                c.baseline = c.result.clone().expect("新建文件有结果版本");
                c.baseline_path = from.clone();
            }
            c
        })
        .collect()
}

/// `kind`（删除或创建）的文件中，内容只出现一次的：内容摘要 → 路径。
fn unique_files(changes: &[Change], kind: &ChangeKind) -> BTreeMap<String, String> {
    let mut seen: BTreeMap<String, Vec<&String>> = BTreeMap::new();
    for change in changes.iter().filter(|c| c.kind == *kind) {
        let version = match kind {
            ChangeKind::Deleted => Some(&change.baseline),
            _ => change.result.as_ref(),
        };
        if let Some(ObjectVersion::File { sha256, .. }) = version {
            seen.entry(sha256.clone()).or_default().push(&change.path);
        }
    }
    seen.into_iter()
        .filter_map(|(sha, paths)| match paths[..] {
            [path] => Some((sha, path.clone())),
            _ => None,
        })
        .collect()
}

/// 来源标示（见模块说明）。`window` 是批次建立到结果捕获的时间（毫秒）。结果之后内容变了、或有恢复写入时，
/// 此刻的内容由最近一次有记录的写入（保存或恢复）说明；说明不了的变化是「归属不确定」。
fn sources(
    writes: &Writes,
    (opened_at, captured_at): (i64, i64),
    result: Option<&ObjectVersion>,
    current: &DiskObject,
) -> Vec<ChangeSource> {
    let during = writes
        .saves
        .iter()
        .any(|s| (opened_at..=captured_at).contains(&s.ended_at));
    let now = match current {
        DiskObject::Read { version } => Some(version),
        DiskObject::Unreadable { .. } => None,
    };
    let changed_after = result.is_some_and(|result| now.is_some_and(|now| now != result));
    let restored_after = writes.restores.iter().any(|r| r.ended_at >= captured_at);
    let explained = (changed_after || restored_after)
        .then(|| latest_writer(writes, captured_at, now))
        .flatten();
    let mut sources = Vec::new();
    if during || explained == Some(ChangeSource::IncludesYourEdits) {
        sources.push(ChangeSource::IncludesYourEdits);
    }
    if explained == Some(ChangeSource::Restored) {
        sources.push(ChangeSource::Restored);
    }
    if changed_after && explained.is_none() {
        sources.push(ChangeSource::AttributionUncertain);
    }
    sources
}

/// 结果之后最近一次有记录的写入（同一毫秒时保存在后）写下的正是此刻的内容时，它的来源。
fn latest_writer(
    writes: &Writes,
    captured_at: i64,
    now: Option<&ObjectVersion>,
) -> Option<ChangeSource> {
    let save = writes.saves.iter().rfind(|s| s.ended_at >= captured_at);
    let restore = writes.restores.iter().rfind(|r| r.ended_at >= captured_at);
    let save_is_latest = save.map(|s| s.ended_at) >= restore.map(|r| r.ended_at);
    match (save, restore) {
        (Some(save), _) if save_is_latest => {
            let saved =
                matches!(now, Some(ObjectVersion::File { sha256, .. }) if *sha256 == save.sha256);
            saved.then_some(ChangeSource::IncludesYourEdits)
        }
        (_, Some(restore)) => (now == Some(&restore.version)).then_some(ChangeSource::Restored),
        _ => None,
    }
}

/// 此刻的对象及版本被接受过即为已接受（取最近的一次）。在最近一次恢复写入这个路径之前的接受只作为历史。
fn review_state(
    accepted: &[&RecordedAcceptance],
    current: &DiskObject,
    current_object_identity: Option<&str>,
    rename_source: Option<&ReviewRenameSource>,
    restores: &[RestoredWrite],
) -> ReviewState {
    let since = restores.last().map_or(i64::MIN, |r| r.ended_at);
    let matching = accepted.iter().rev().find(|recorded| {
        recorded.acceptance.accepted_at > since
            && version_matches(
                current,
                current_object_identity,
                &recorded.acceptance.version,
                recorded.object_identity.as_deref(),
            )
            && rename_source_matches(rename_source, recorded.rename_source.as_ref())
    });
    match matching {
        Some(recorded) => ReviewState::Accepted {
            acceptance: recorded.acceptance.clone(),
        },
        None => ReviewState::Pending {
            superseded: accepted.last().map(|recorded| recorded.acceptance.clone()),
        },
    }
}

fn version_matches(
    current: &DiskObject,
    current_object_identity: Option<&str>,
    shown: &ObjectVersion,
    shown_object_identity: Option<&str>,
) -> bool {
    matches!(current, DiskObject::Read { version } if version == shown
        && current_object_identity == shown_object_identity)
}

fn rename_source_matches(
    current: Option<&ReviewRenameSource>,
    shown: Option<&ShownRenameSource>,
) -> bool {
    match (current, shown) {
        (None, None) => true,
        (Some(current), Some(shown)) => {
            current.path == shown.path
                && version_matches(
                    &current.current,
                    current.object_identity.as_deref(),
                    &shown.version,
                    shown.object_identity.as_deref(),
                )
        }
        _ => false,
    }
}

fn read_rename_source(root: &io::Result<Directory>, change: &Change) -> Option<ReviewRenameSource> {
    let ChangeKind::Renamed { from } = &change.kind else {
        return None;
    };
    let (current, object_identity) = current_object(root, from);
    Some(ReviewRenameSource {
        path: from.clone(),
        current,
        object_identity,
    })
}

fn current_object(root: &io::Result<Directory>, path: &str) -> (DiskObject, Option<String>) {
    let observed = observe(root, path);
    let object_identity = review_object_identity(observed.stat.as_ref());
    (observed.disk, object_identity)
}

/// Opaque across IPC. Use the identity from the same observation as the version.
fn review_object_identity(stat: Option<&Stat>) -> Option<String> {
    let identity = ObjectIdentity::from(stat?);
    let encoded = serde_json::to_vec(&identity).expect("对象身份可序列化");
    Some(hex(&Sha256::digest(encoded)))
}

/// 用户保存记录里的路径：编辑器以 Workspace 根目录拼上相对路径。
fn saved_path(root: &Path, rel: &str) -> String {
    root.join(rel).display().to_string()
}

pub(crate) struct Observed {
    pub(crate) disk: DiskObject,
    pub(crate) stat: Option<Stat>,
}

impl Observed {
    pub(crate) fn identity(&self) -> Option<ObjectIdentity> {
        self.stat.as_ref().map(ObjectIdentity::from)
    }
}

fn observed(result: Result<Contents, String>) -> Observed {
    match result {
        Ok(contents) => Observed {
            disk: DiskObject::Read {
                version: contents.version,
            },
            stat: contents.stat,
        },
        Err(detail) => Observed {
            disk: DiskObject::Unreadable { detail },
            stat: None,
        },
    }
}

pub(crate) fn disk(root: &io::Result<Directory>, rel: &str) -> DiskObject {
    observe(root, rel).disk
}

pub(crate) fn observe(root: &io::Result<Directory>, rel: &str) -> Observed {
    observed(read_object(root, rel))
}

pub(crate) fn observe_at(at: &EntryAt<'_>) -> Observed {
    observed(read_at(at))
}

struct Contents {
    version: ObjectVersion,
    bytes: Option<Vec<u8>>,
    stat: Option<Stat>,
}

impl Contents {
    fn absent() -> Self {
        Self {
            version: ObjectVersion::Absent,
            bytes: None,
            stat: None,
        }
    }
}

/// 上级已被删除或换成非目录时，此处没有对象。恢复写入另外要求能打开并确认实际父目录。
fn read_object(root: &io::Result<Directory>, rel: &str) -> Result<Contents, String> {
    let root = root.as_ref().map_err(ToString::to_string)?;
    match root.at(rel) {
        Ok(at) => read_at(&at),
        Err(error) if missing_parent(&error) => Ok(Contents::absent()),
        Err(error) => Err(error.to_string()),
    }
}

fn read_at(at: &EntryAt<'_>) -> Result<Contents, String> {
    let Some(stat) = at.stat().map_err(|error| error.to_string())? else {
        return Ok(Contents::absent());
    };
    let (version, bytes) = current_version(at, &stat)?;
    let latest = at.stat().map_err(|error| error.to_string())?;
    require_version(&stat, latest.as_ref()).map_err(|error| error.to_string())?;
    Ok(Contents {
        version,
        bytes,
        stat: Some(stat),
    })
}

fn current_version(
    at: &EntryAt<'_>,
    stat: &Stat,
) -> Result<(ObjectVersion, Option<Vec<u8>>), String> {
    match FileType::from_raw_mode(stat.st_mode) {
        FileType::Directory => Ok((ObjectVersion::Directory, None)),
        FileType::Symlink => {
            let target = at
                .parent
                .read_link(at.name)
                .map_err(|error| error.to_string())?;
            let target = target
                .to_str()
                .map_err(|_| "链接目标不是 UTF-8")?
                .to_owned();
            Ok((ObjectVersion::Symlink { target }, None))
        }
        FileType::RegularFile => {
            let size = stat.st_size as u64;
            if size > baseline::MAX_FILE_BYTES {
                return Err("文件超出代码检查点的单文件上限".into());
            }
            let bytes = at
                .parent
                .read_file(at.name, stat, baseline::MAX_FILE_BYTES)
                .map_err(|error| error.to_string())?;
            let sha256 = hex(&Sha256::digest(&bytes));
            Ok((ObjectVersion::File { sha256, size }, Some(bytes)))
        }
        _ => Err("不支持的特殊文件".to_owned()),
    }
}

fn current_side(root: &io::Result<Directory>, rel: &str) -> (DiffSide, Option<String>) {
    let contents = match read_object(root, rel) {
        Ok(contents) => contents,
        Err(detail) => return (DiffSide::Unreadable { detail }, None),
    };
    let identity = review_object_identity(contents.stat.as_ref());
    let side = match contents.bytes {
        Some(bytes) => text_side(contents.version, bytes),
        None => object_side(contents.version),
    };
    (side, identity)
}

/// 不是文件内容的一侧：不存在是空文本，目录与链接只比较版本。
fn object_side(version: ObjectVersion) -> DiffSide {
    match version {
        ObjectVersion::Absent => DiffSide::Text {
            version,
            text: String::new(),
        },
        version => DiffSide::NotText {
            version,
            reason: NotTextReason::NotAFile,
        },
    }
}

fn text_side(version: ObjectVersion, bytes: Vec<u8>) -> DiffSide {
    if bytes.len() > DIFF_BYTES {
        return DiffSide::NotText {
            version,
            reason: NotTextReason::TooLarge,
        };
    }
    match String::from_utf8(bytes) {
        Ok(text) if !text.contains('\0') => DiffSide::Text { version, text },
        _ => DiffSide::NotText {
            version,
            reason: NotTextReason::Binary,
        },
    }
}

#[cfg(test)]
pub(crate) mod tests;
