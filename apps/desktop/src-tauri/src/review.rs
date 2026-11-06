//! 按实际版本审阅与接受改动（票 09、票 20、票 22、票 62）。
//!
//! - **批次结果**：写入者收束（最后一个在途命令有结局）之后、释放写入归属之前，按与基线相同的保护范围再捕获
//!   一次 Workspace（[`record_result`]）。基线与结果比较，就是这个批次真实可观察的创建、修改、删除与重命名；
//!   不据文件事件或命令推测。重命名只在「基线中的文件不在了、内容完全相同的文件出现在别处」且一一对应时判断。
//! - **审阅**：每项改动展示基线版本、批次结果版本与此刻磁盘上的版本。Inline Diff 比较基线与此刻的磁盘内容，
//!   不涉及 Git 的 HEAD 或 index。
//! - **接受**：是对此刻磁盘上某个具体版本的审阅决定，不写任何文件，也不是 Run 结束或 Verification。接受前
//!   重新读取磁盘核对展示的版本：任何一个已变（或整批接受漏了改动）都不记录。之后内容再变，旧接受保留为历史，
//!   但不作用于新内容，文件重新待审阅。
//! - **混合来源**：宿主的用户保存记录（票 51）表明批次期间或之后用户保存过该文件时标「含你的修改」；批次结果
//!   之后内容又变、却没有记录说明来源时标「归属不确定」。没有标示的改动只是批次期间观察到的改动，不据此断言
//!   出自 Agent（shell 命令期间的外部写入无法与之区分）。

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use durio_protocol::app::{
    AcceptChanges, AcceptOutcome, AcceptRefusal, AcceptScope, Acceptance, BatchResult, BatchReview,
    ChangeKind, ChangeSource, DiffSide, DiskObject, FileDiff, NotTextReason, ObjectVersion,
    ProtectionGap, ReviewFile, ReviewState, StaleFile,
};
use sha2::{Digest, Sha256};

use crate::baseline;
use crate::blob_store::{BlobStore, hex};
use crate::redact::Redactor;
use crate::store::{BaselineObject, CoreStore, RestoredWrite, ReviewBatch, WrittenSave};

/// Inline Diff 按文本比较的上限；更大的文件只比较版本。
const DIFF_BYTES: usize = 5 * 1024 * 1024;

/// 写入者收束后、释放写入归属前：捕获批次结果并记下。已有持久结果时成功返回，不重新捕获/插入；未决门禁优先。
pub fn record_result(
    store: &Mutex<CoreStore>,
    blobs: &BlobStore,
    batch_id: &str,
    root: &Path,
    secrets: &Redactor,
) -> Result<(), String> {
    if !result_needed(store, batch_id)? {
        return Ok(());
    }
    let captured = baseline::capture(root, secrets, blobs, &|_| {})
        .map_err(|e| format!("批次结果内容保存失败：{e}"))?;
    CoreStore::lock(store)?
        .record_batch_result(batch_id, &root.to_string_lossy(), &captured)
        .map(drop)
        .map_err(|e| format!("批次结果没能记下：{e}"))
}

fn result_needed(store: &Mutex<CoreStore>, batch_id: &str) -> Result<bool, String> {
    let store = CoreStore::lock(store)?;
    if store
        .batch_has_unsettled_writers(batch_id)
        .map_err(|e| format!("没能核对批次写入者的收束状态：{e}"))?
    {
        return Err("写入者收束尚未确认，批次结果继续等待核对".into());
    }
    Ok(store
        .review_batch(batch_id)
        .map_err(unread)?
        .is_none_or(|batch| batch.result.is_none()))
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
}

/// 已收束批次的记录，从核心库一次读出：结果捕获时间、改动、接受，以及各改动路径上的用户保存与恢复写入。
struct Settled {
    captured_at: i64,
    changes: Vec<Change>,
    acceptances: Vec<(String, Acceptance)>,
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
            root_path: row.root_path,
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
        Ok(FileDiff {
            batch_id: batch_id.to_owned(),
            path: path.to_owned(),
            baseline: self.baseline_side(&row.baseline_id, change),
            current: current_side(Path::new(&row.root_path), path),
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
        let (row, stale) = match self.checked(request)? {
            Ok(checked) => checked,
            Err(reason) => return Ok(AcceptOutcome::Refused { reason }),
        };
        if !stale.is_empty() {
            return Ok(AcceptOutcome::Stale { files: stale });
        }
        let files: Vec<_> = request
            .files
            .iter()
            .map(|f| (f.path.clone(), f.version.clone()))
            .collect();
        let accepted_at = self
            .store()?
            .record_acceptance(&row.id, request.scope, &files)
            .map_err(|e| format!("接受没能记下：{e}"))?;
        Ok(AcceptOutcome::Accepted { accepted_at })
    }

    /// 接受前的核对：请求形状、批次、写入者是否已收束，再按此刻的磁盘核对各文件（[`stale_files`]）。
    /// 返回批次与展示版本已过时的文件，或拒绝原因。
    fn checked(
        &self,
        request: &AcceptChanges,
    ) -> Result<Result<(ReviewBatch, Vec<StaleFile>), AcceptRefusal>, String> {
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
        let stale = stale_files(Path::new(&row.root_path), &settled, request);
        Ok(stale.map(|stale| (row, stale)))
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
        let root = Path::new(&row.root_path);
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
        versions(store.checkpoint_objects(&row.baseline_id).map_err(unread)?),
        versions(store.checkpoint_objects(result_id).map_err(unread)?),
        store.checkpoint_gaps(result_id).map_err(unread)?,
    );
    Ok(Some((changes, *captured_at)))
}

/// 审阅中的各文件：此刻的磁盘版本、来源标示与审阅状态。
fn files(row: &ReviewBatch, settled: &Settled) -> Vec<ReviewFile> {
    let root = Path::new(&row.root_path);
    settled
        .changes
        .iter()
        .zip(&settled.writes)
        .map(|(change, writes)| {
            let current = disk(root, &change.path);
            let window = (row.opened_at, settled.captured_at);
            let accepted: Vec<_> = settled
                .acceptances
                .iter()
                .filter(|(path, _)| *path == change.path)
                .map(|(_, acceptance)| acceptance)
                .collect();
            ReviewFile {
                path: change.path.clone(),
                change: change.kind.clone(),
                baseline: change.baseline.clone(),
                result: change.result.clone(),
                sources: sources(writes, window, change.result.as_ref(), &current),
                review: review_state(&accepted, &current, &writes.restores),
                current,
            }
        })
        .collect()
}

/// 接受前的核对：请求的每个文件都是本批次已确认结果的改动；整批接受须包含全部改动。返回展示版本已不是
/// 此刻磁盘版本（或整批接受时没有展示）的文件；不能接受时为拒绝原因。
fn stale_files(
    root: &Path,
    settled: &Settled,
    request: &AcceptChanges,
) -> Result<Vec<StaleFile>, AcceptRefusal> {
    for shown in &request.files {
        accepted_change(settled, &shown.path)?;
    }
    let shown: BTreeMap<_, _> = request
        .files
        .iter()
        .map(|f| (f.path.as_str(), &f.version))
        .collect();
    let mut stale = Vec::new();
    if request.scope == AcceptScope::Batch {
        for change in &settled.changes {
            if !shown.contains_key(change.path.as_str()) {
                accepted_change(settled, &change.path)?;
                let now = disk(root, &change.path);
                let path = change.path.clone();
                stale.push(StaleFile {
                    path,
                    shown: None,
                    now,
                });
            }
        }
    }
    for (path, version) in shown {
        let now = disk(root, path);
        if now
            != (DiskObject::Read {
                version: version.clone(),
            })
        {
            let shown = Some(version.clone());
            stale.push(StaleFile {
                path: path.to_owned(),
                shown,
                now,
            });
        }
    }
    stale.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(stale)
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
fn versions(objects: Vec<(String, BaselineObject)>) -> BTreeMap<String, ObjectVersion> {
    objects
        .into_iter()
        .map(|(path, object)| (path, version_of(object)))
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
    baseline: BTreeMap<String, ObjectVersion>,
    result: BTreeMap<String, ObjectVersion>,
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
            let before = baseline.get(path).cloned().unwrap_or(ObjectVersion::Absent);
            let (kind, after) = match gaps.get(path) {
                Some(reason) => (
                    ChangeKind::Unconfirmed {
                        reason: reason.clone(),
                    },
                    None,
                ),
                None => {
                    let after = result.get(path).cloned().unwrap_or(ObjectVersion::Absent);
                    (change_kind(&before, &after)?, Some(after))
                }
            };
            Some(Change {
                path: path.clone(),
                kind,
                baseline_path: path.clone(),
                baseline: before,
                result: after,
            })
        })
        .collect();
    pair_renames(changes)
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

/// 此刻磁盘版本被接受过即为已接受（取最近的一次）；否则待审阅，并带上最近一次（对别的版本的）接受。恢复写入
/// 产生新版本：在最近一次恢复写入这个路径之前的接受只是历史，即使内容相同也不作用于现在。
fn review_state(
    accepted: &[&Acceptance],
    current: &DiskObject,
    restores: &[RestoredWrite],
) -> ReviewState {
    let since = restores.last().map_or(i64::MIN, |r| r.ended_at);
    let matching = match current {
        DiskObject::Read { version } => accepted
            .iter()
            .rev()
            .find(|a| a.version == *version && a.accepted_at > since),
        DiskObject::Unreadable { .. } => None,
    };
    match matching {
        Some(acceptance) => ReviewState::Accepted {
            acceptance: (*acceptance).clone(),
        },
        None => ReviewState::Pending {
            superseded: accepted.last().map(|a| (*a).clone()),
        },
    }
}

/// 用户保存记录里的路径：编辑器以 Workspace 根目录拼上相对路径。
fn saved_path(root: &Path, rel: &str) -> String {
    root.join(rel).display().to_string()
}

pub(crate) fn disk(root: &Path, rel: &str) -> DiskObject {
    match read_object(root, rel) {
        Ok((version, _)) => DiskObject::Read { version },
        Err(detail) => DiskObject::Unreadable { detail },
    }
}

/// Workspace 中 `rel` 处此刻的对象及（文件的）内容。不跟随链接，上级目录也不：上级不是目录时，此处没有对象。
fn read_object(root: &Path, rel: &str) -> Result<(ObjectVersion, Option<Vec<u8>>), String> {
    let Some((meta, path)) = object_at(root, rel).map_err(|e| e.to_string())? else {
        return Ok((ObjectVersion::Absent, None));
    };
    let file_type = meta.file_type();
    if file_type.is_dir() {
        Ok((ObjectVersion::Directory, None))
    } else if file_type.is_symlink() {
        let target = fs::read_link(&path).map_err(|e| e.to_string())?;
        let target = target.to_str().ok_or("链接目标不是 UTF-8")?.to_owned();
        Ok((ObjectVersion::Symlink { target }, None))
    } else if file_type.is_file() {
        let bytes = fs::read(&path).map_err(|e| e.to_string())?;
        let sha256 = hex(&Sha256::digest(&bytes));
        let size = bytes.len() as u64;
        Ok((ObjectVersion::File { sha256, size }, Some(bytes)))
    } else {
        Err("不支持的特殊文件".to_owned())
    }
}

fn object_at(root: &Path, rel: &str) -> io::Result<Option<(fs::Metadata, PathBuf)>> {
    let mut at = root.to_path_buf();
    let mut parts = rel.split('/').peekable();
    while let Some(part) = parts.next() {
        at.push(part);
        let meta = match fs::symlink_metadata(&at) {
            Ok(meta) => meta,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        if parts.peek().is_none() {
            return Ok(Some((meta, at)));
        }
        if !meta.is_dir() {
            return Ok(None);
        }
    }
    Ok(None)
}

fn current_side(root: &Path, rel: &str) -> DiffSide {
    match read_object(root, rel) {
        Ok((version, Some(bytes))) => text_side(version, bytes),
        Ok((version, None)) => object_side(version),
        Err(detail) => DiffSide::Unreadable { detail },
    }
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
