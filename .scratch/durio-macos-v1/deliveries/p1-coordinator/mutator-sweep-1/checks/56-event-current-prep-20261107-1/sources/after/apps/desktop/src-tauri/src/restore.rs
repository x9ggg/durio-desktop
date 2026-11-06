//! 按检查点拒绝与恢复改动（票 09「恢复、冲突与跨批次行为」、票 20、票 22、票 63）。
//!
//! 拒绝改动就是恢复请求：把批次中选定的改动恢复为写入前基线中的版本，不把 Workspace 整体回滚到某个目录快照，
//! 批次之外的内容（其他批次、之后才有的文件、按规则排除的目录）不动。
//!
//! - **写入者已收束**：批次已有结果（写入者有了结局），Workspace 中没有收束未确认的命令（票 59：它仍持有写入
//!   归属），并且此刻能直接取得写入归属（与 Run 共用 [`WriteCoordinator`]）；任一不满足都不开始，不排队等待。
//! - **预检**：每一项此刻的磁盘必须仍是批次结果版本（否则是之后的改动），重命名的原路径必须空着，上级目录在
//!   （或在本次恢复中重建）且可写，恢复材料（按内容标识核对的基线内容）完好，结果版本已确认。默认任一项冲突即
//!   整批暂缓、什么都不写；用户明确选择时只恢复无冲突项。
//! - **未保存缓冲**：要写入的目标有未保存缓冲时先经宿主写入门控（[`Buffers::before_overwrite`]）等用户选择；
//!   选择之后重新预检（「保存并继续」保存出的新内容是冲突，不被覆盖）。
//! - **写入**：先记下恢复与各项的目标、恢复前此刻的对象（恢复前依据：只在磁盘仍是结果版本时写入，内容在结果
//!   检查点中），再逐项写入：写入前再核对一次此刻的磁盘，文件经同目录临时文件原样写入（权限位、修改时间按基线）
//!   后改名替换，写后读回核对；每项按实际磁盘记下恢复、未动、冲突或未知。不删改批次、检查点与接受记录。
//! - 恢复后的新版本由审阅按版本重新判断（标「已恢复」，恢复之前的接受不作用于它）；同一 Task 的下一个 Turn
//!   先告诉 Provider 哪些路径已恢复（[`provider_notice`]）。预检与写入之间仍可能有外部写入竞争：每项写入前的
//!   核对缩小但不消除这个窗口，也不是跨文件事务。

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use durio_protocol::app::{
    AcceptScope, ChangeKind, ConflictChoice, DiskObject, ObjectVersion, RestoreChanges,
    RestoreConflict, RestoreItemOutcome, RestoreOutcome, RestoreRecord, RestoreRefusal,
};
use futures_util::FutureExt;

use crate::baseline;
use crate::blob_store::BlobStore;
use crate::buffers::Buffers;
use crate::review::{self, Change, disk};
use crate::store::{BaselineObject, CoreStore, NewRestoreItem, ReviewBatch};
use crate::write_lease::{WriteCoordinator, WriteScope};

#[cfg(test)]
type WriteProbe = Box<dyn Fn(&str) + Send + Sync>;

/// 恢复的宿主入口。
pub struct Restore {
    store: Arc<Mutex<CoreStore>>,
    blobs: Arc<BlobStore>,
    buffers: Arc<Buffers>,
    writes: Arc<WriteCoordinator>,
    /// 测试接缝：每一项写入前（预检之后）以该项的路径调用。
    #[cfg(test)]
    before_write: std::sync::OnceLock<WriteProbe>,
    /// 测试接缝：实际写入之后、读回判定结局之前以该项的路径调用。
    #[cfg(test)]
    after_write: std::sync::OnceLock<WriteProbe>,
}

/// 基线中要恢复出来的对象。
#[derive(Debug, Clone)]
enum Material {
    File {
        bytes: Vec<u8>,
        mode: u32,
        modified_ns: i64,
    },
    Directory {
        mode: u32,
    },
    Symlink {
        target: String,
    },
}

/// 一项改动的恢复动作。
#[derive(Debug, Clone)]
enum Action {
    /// 把 `path` 写回基线对象（修改、删除）。
    Put(Material),
    /// 删除批次新建的对象。
    Remove,
    /// 重命名：在原路径 `from` 写回基线对象，再删除新路径。
    Move { from: String, material: Material },
}

/// 可以开始的恢复：批次、所在 Workspace、选定的改动，以及持有中的写入归属（恢复结束时释放）。
struct Admitted {
    row: ReviewBatch,
    workspace_id: String,
    changes: Vec<Change>,
    _lease: crate::write_lease::WriteLease,
}

/// 预检后的一项。
struct Planned {
    change: Change,
    /// 恢复前依据：预检时此刻磁盘上的对象。
    before: DiskObject,
    /// 能做时的动作；不能时为冲突。
    action: Result<Action, RestoreConflict>,
}

impl Planned {
    /// 实际写入的路径（重命名时是原路径）。
    fn written(&self) -> &str {
        match &self.action {
            Ok(Action::Move { from, .. }) => from,
            _ => &self.change.path,
        }
    }

    fn removes(&self) -> bool {
        matches!(self.action, Ok(Action::Remove))
    }

    fn target(&self) -> ObjectVersion {
        match self.change.kind {
            ChangeKind::Created => ObjectVersion::Absent,
            _ => self.change.baseline.clone(),
        }
    }
}

impl Restore {
    pub fn new(
        store: Arc<Mutex<CoreStore>>,
        blobs: Arc<BlobStore>,
        buffers: Arc<Buffers>,
        writes: Arc<WriteCoordinator>,
    ) -> Self {
        Self {
            store,
            blobs,
            buffers,
            writes,
            #[cfg(test)]
            before_write: Default::default(),
            #[cfg(test)]
            after_write: Default::default(),
        }
    }

    /// 恢复请求（见模块说明）。`Err` 只表示必要记录失败或门控没能登记：此时没有写入任何文件。
    pub async fn restore(&self, request: &RestoreChanges) -> Result<RestoreOutcome, String> {
        let Admitted {
            row,
            workspace_id,
            changes,
            _lease,
        } = match self.admitted(request)? {
            Ok(admitted) => admitted,
            Err(reason) => return Ok(RestoreOutcome::Refused { reason }),
        };
        let root = PathBuf::from(&row.root_path);
        let plan = self.preflight(&row, &root, &changes);
        let plan = if held(&plan, request.on_conflict) {
            plan
        } else {
            self.gated(&row, &workspace_id, &root, &changes, plan)
                .await?
        };
        let record = self.carry_out(&row, request, &root, plan)?;
        Ok(RestoreOutcome::Done { restore: record })
    }

    /// 开始恢复的条件：请求形状、写入者已收束、此刻能取得写入归属、选定的改动属于本批次。
    fn admitted(
        &self,
        request: &RestoreChanges,
    ) -> Result<Result<Admitted, RestoreRefusal>, String> {
        let single = request.scope == AcceptScope::File && request.paths.len() != 1;
        let batch = request.scope == AcceptScope::Batch && !request.paths.is_empty();
        if single || batch {
            return Ok(Err(RestoreRefusal::InvalidRequest));
        }
        let (row, workspace_id, scope) = match self.settled_batch(&request.batch_id)? {
            Ok(found) => found,
            Err(reason) => return Ok(Err(reason)),
        };
        let Some(lease) = self.writes.acquire(scope).now_or_never() else {
            return Ok(Err(RestoreRefusal::WriterActive));
        };
        Ok(self.selected(&row, request)?.map(|changes| Admitted {
            row,
            workspace_id,
            changes,
            _lease: lease,
        }))
    }

    /// 要写入的目标有未保存缓冲时，先等用户在门控中选择；选择之后磁盘可能已变（保存），重新预检。
    async fn gated(
        &self,
        row: &ReviewBatch,
        workspace_id: &str,
        root: &Path,
        changes: &[Change],
        plan: Vec<Planned>,
    ) -> Result<Vec<Planned>, String> {
        let targets: Vec<String> = plan
            .iter()
            .filter(|p| p.action.is_ok())
            .flat_map(|p| [p.written(), p.change.path.as_str()])
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(|rel| root.join(rel).display().to_string())
            .collect();
        let choice = self
            .buffers
            .before_overwrite(workspace_id, None, &targets)
            .await?;
        Ok(match choice {
            Some(_) => self.preflight(row, root, changes),
            None => plan,
        })
    }

    /// 已收束、写入者都已有结局的批次，连同它所在的 Workspace 与写入范围；否则为拒绝原因。
    fn settled_batch(
        &self,
        batch_id: &str,
    ) -> Result<Result<(ReviewBatch, String, WriteScope), RestoreRefusal>, String> {
        let store = CoreStore::lock(&self.store)?;
        let row = store.review_batch(batch_id).map_err(unread)?;
        let workspace = store.batch_workspace(batch_id).map_err(unread)?;
        let (Some(row), Some(workspace_id)) = (row, workspace) else {
            return Ok(Err(RestoreRefusal::UnknownBatch));
        };
        if row.result.is_none() {
            return Ok(Err(RestoreRefusal::NotSettled));
        }
        if let Some(run_id) = store.unsettled_run(&workspace_id).map_err(unread)? {
            return Ok(Err(RestoreRefusal::StopPending { run_id }));
        }
        let identity = store
            .workspace_root(&workspace_id)
            .map_err(unread)?
            .and_then(|(_, identity)| identity);
        let scope = WriteScope::new(&row.root_path, identity);
        Ok(Ok((row, workspace_id, scope)))
    }

    /// 请求选定的改动（按路径排序）。
    fn selected(
        &self,
        row: &ReviewBatch,
        request: &RestoreChanges,
    ) -> Result<Result<Vec<Change>, RestoreRefusal>, String> {
        let store = CoreStore::lock(&self.store)?;
        let Some((changes, _)) = review::batch_changes(&store, row)? else {
            return Ok(Err(RestoreRefusal::NotSettled));
        };
        if request.scope == AcceptScope::Batch {
            return Ok(if changes.is_empty() {
                Err(RestoreRefusal::InvalidRequest)
            } else {
                Ok(changes)
            });
        }
        let path = &request.paths[0];
        Ok(changes
            .into_iter()
            .find(|c| c.path == *path)
            .map(|c| vec![c])
            .ok_or_else(|| RestoreRefusal::NotInBatch { path: path.clone() }))
    }

    /// 逐项预检（见模块说明），再核对上级目录与新建目录中的其他内容。
    fn preflight(&self, row: &ReviewBatch, root: &Path, changes: &[Change]) -> Vec<Planned> {
        let mut plan: Vec<Planned> = changes
            .iter()
            .map(|change| {
                let before = disk(root, &change.path);
                let action = self.check(row, root, change, &before);
                Planned {
                    change: change.clone(),
                    before,
                    action,
                }
            })
            .collect();
        let rebuilt: BTreeSet<String> = plan
            .iter()
            .filter(|p| matches!(p.action, Ok(Action::Put(Material::Directory { .. }))))
            .map(|p| p.change.path.clone())
            .collect();
        let leaving: BTreeSet<String> = plan
            .iter()
            .filter(|p| p.removes() || matches!(p.action, Ok(Action::Move { .. })))
            .map(|p| p.change.path.clone())
            .collect();
        for item in plan.iter_mut().filter(|p| p.action.is_ok()) {
            if let Some(conflict) = placement(root, item, &rebuilt, &leaving) {
                item.action = Err(conflict);
            }
        }
        plan
    }

    /// 一项的版本、占用与材料核对。
    fn check(
        &self,
        row: &ReviewBatch,
        root: &Path,
        change: &Change,
        before: &DiskObject,
    ) -> Result<Action, RestoreConflict> {
        if let ChangeKind::Unconfirmed { reason } = &change.kind {
            let reason = reason.clone();
            return Err(RestoreConflict::Unconfirmed { reason });
        }
        let result = change.result.as_ref().expect("已确认的改动有结果版本");
        if *before
            != (DiskObject::Read {
                version: result.clone(),
            })
        {
            return Err(RestoreConflict::ChangedSince {
                now: before.clone(),
            });
        }
        match &change.kind {
            ChangeKind::Created => Ok(Action::Remove),
            ChangeKind::Renamed { from } => {
                let now = disk(root, from);
                if now
                    != (DiskObject::Read {
                        version: ObjectVersion::Absent,
                    })
                {
                    return Err(RestoreConflict::Occupied {
                        path: from.clone(),
                        now,
                    });
                }
                let material = self.material(&row.baseline_id, from)?;
                Ok(Action::Move {
                    from: from.clone(),
                    material,
                })
            }
            _ => self
                .material(&row.baseline_id, &change.baseline_path)
                .map(Action::Put),
        }
    }

    /// 基线中 `path` 的对象；文件内容按登记的内容标识核对，缺失或不符是冲突。
    fn material(&self, checkpoint: &str, path: &str) -> Result<Material, RestoreConflict> {
        let missing = |detail: String| RestoreConflict::MaterialMissing { detail };
        let entry = CoreStore::lock(&self.store)
            .map_err(missing)?
            .baseline_entry(checkpoint, path)
            .map_err(|e| missing(format!("读取基线失败：{e}")))?
            .ok_or_else(|| missing(format!("基线中没有 {path}")))?;
        Ok(match entry.object {
            BaselineObject::File { .. } => Material::File {
                bytes: baseline::file_content(&self.store, &self.blobs, checkpoint, path)
                    .map_err(missing)?
                    .expect("登记为文件的基线条目有内容"),
                mode: entry.mode,
                modified_ns: entry.modified_ns,
            },
            BaselineObject::Directory => Material::Directory { mode: entry.mode },
            BaselineObject::Symlink { target } => Material::Symlink { target },
        })
    }

    /// 记下恢复，按选择暂缓或逐项写入，记下结束并读回记录。
    fn carry_out(
        &self,
        row: &ReviewBatch,
        request: &RestoreChanges,
        root: &Path,
        mut plan: Vec<Planned>,
    ) -> Result<RestoreRecord, String> {
        let held = held(&plan, request.on_conflict);
        plan.sort_by(write_order);
        let id = self.begin(row, request, &plan)?;
        for (seq, item) in plan.iter().enumerate() {
            let outcome = self.outcome(root, item, held);
            CoreStore::lock(&self.store)?
                .end_restore_item(&id, seq, &outcome)
                .map_err(|e| format!("恢复结局没能记下（{}）：{e}", item.change.path))?;
        }
        self.finish(&row.id, &id)
    }

    /// 一项的结局：冲突、整批暂缓时未动，否则写入。
    fn outcome(&self, root: &Path, item: &Planned, held: bool) -> RestoreItemOutcome {
        match &item.action {
            Err(conflict) => RestoreItemOutcome::Conflict {
                conflict: conflict.clone(),
            },
            Ok(_) if held => RestoreItemOutcome::Untouched {
                detail: "同批有冲突，整批暂缓".to_owned(),
            },
            Ok(action) => self.write(root, item, action),
        }
    }

    /// 第一段：记下恢复与各项的目标、恢复前此刻的对象；记不下来时什么都不写。
    fn begin(
        &self,
        row: &ReviewBatch,
        request: &RestoreChanges,
        plan: &[Planned],
    ) -> Result<String, String> {
        let items: Vec<NewRestoreItem> = plan
            .iter()
            .map(|p| NewRestoreItem {
                path: p.change.path.clone(),
                change: p.change.kind.clone(),
                target: p.target(),
                before: p.before.clone(),
            })
            .collect();
        let (basis, _) = row.result.as_ref().expect("已收束的批次有结果");
        CoreStore::lock(&self.store)?
            .begin_restore(&row.id, (request.scope, request.on_conflict), basis, &items)
            .map_err(|e| format!("恢复没能记下，没有写入任何文件：{e}"))
    }

    /// 记下结束并读回这次恢复。
    fn finish(&self, batch_id: &str, id: &str) -> Result<RestoreRecord, String> {
        let store = &mut *CoreStore::lock(&self.store)?;
        store
            .end_restore(id)
            .map_err(|e| format!("恢复结束没能记下：{e}"))?;
        let records = store.restores(batch_id).map_err(unread)?;
        Ok(records
            .into_iter()
            .find(|r| r.id == id)
            .expect("刚记下的恢复"))
    }

    /// 写入一项：写入前按此刻的磁盘再核对，写后读回核对；失败时按实际磁盘判断结局。
    fn write(&self, root: &Path, item: &Planned, action: &Action) -> RestoreItemOutcome {
        #[cfg(test)]
        if let Some(seam) = self.before_write.get() {
            seam(&item.change.path);
        }
        let path = &item.change.path;
        let now = disk(root, path);
        if now != item.before {
            return RestoreItemOutcome::Conflict {
                conflict: RestoreConflict::ChangedSince { now },
            };
        }
        let written = match action {
            Action::Put(material) => put(root, path, material),
            Action::Remove => remove(&root.join(path)),
            Action::Move { from, material } => {
                let now = disk(root, from);
                if now
                    != (DiskObject::Read {
                        version: ObjectVersion::Absent,
                    })
                {
                    return RestoreItemOutcome::Conflict {
                        conflict: RestoreConflict::Occupied {
                            path: from.clone(),
                            now,
                        },
                    };
                }
                put(root, from, material).and_then(|()| remove(&root.join(path)))
            }
        };
        #[cfg(test)]
        if let Some(seam) = self.after_write.get() {
            seam(&item.change.path);
        }
        settle_outcome(root, item, written)
    }
}

/// 写入顺序：先由浅到深写回（上级目录先于其中的内容），再由深到浅删除。
fn write_order(a: &Planned, b: &Planned) -> std::cmp::Ordering {
    match (a.removes(), b.removes()) {
        (false, false) => a.written().cmp(b.written()),
        (true, true) => b.written().cmp(a.written()),
        (a, b) => a.cmp(&b),
    }
}

/// 有冲突且按默认整批暂缓。
fn held(plan: &[Planned], choice: ConflictChoice) -> bool {
    choice == ConflictChoice::HoldBatch && plan.iter().any(|p| p.action.is_err())
}

/// 上级目录在（或在本次恢复中重建）且可写；新建目录中没有本次恢复之外的内容。
fn placement(
    root: &Path,
    item: &Planned,
    rebuilt: &BTreeSet<String>,
    leaving: &BTreeSet<String>,
) -> Option<RestoreConflict> {
    let written = item.written();
    if let Some((parent, _)) = written.rsplit_once('/') {
        match disk(root, parent) {
            DiskObject::Read {
                version: ObjectVersion::Directory,
            } => {}
            _ if rebuilt.contains(parent) => return None,
            _ => {
                return Some(RestoreConflict::ParentMissing {
                    path: parent.to_owned(),
                });
            }
        }
    }
    let parent = root.join(written);
    let parent = parent.parent().expect("Workspace 内的路径有上级");
    let writable = fs::metadata(parent).is_ok_and(|m| m.permissions().mode() & 0o200 != 0);
    if !writable {
        let path = written.rsplit_once('/').map_or(".", |(p, _)| p).to_owned();
        return Some(RestoreConflict::NotWritable { path });
    }
    let created_dir = item.removes()
        && item.before
            == (DiskObject::Read {
                version: ObjectVersion::Directory,
            });
    if created_dir && !only_leaving(&root.join(written), written, leaving) {
        return Some(RestoreConflict::DirectoryNotEmpty);
    }
    None
}

/// 目录 `abs`（相对路径 `rel`）中的每一项都在本次恢复中删除或移走。
fn only_leaving(abs: &Path, rel: &str, leaving: &BTreeSet<String>) -> bool {
    fs::read_dir(abs).is_ok_and(|entries| {
        entries.into_iter().all(|entry| {
            entry.is_ok_and(|e| {
                e.file_name()
                    .to_str()
                    .is_some_and(|name| leaving.contains(&format!("{rel}/{name}")))
            })
        })
    })
}

/// 写入结果按此刻的磁盘判断：是基线版本即已恢复；仍是恢复前的对象为未动；其他为未知。
fn settle_outcome(root: &Path, item: &Planned, written: io::Result<()>) -> RestoreItemOutcome {
    let failed = match written {
        Ok(()) if at_target(root, item) => return RestoreItemOutcome::Restored,
        Ok(()) => "写入后读回的版本不是基线版本".to_owned(),
        Err(e) if e.kind() == io::ErrorKind::DirectoryNotEmpty => {
            return RestoreItemOutcome::Conflict {
                conflict: RestoreConflict::DirectoryNotEmpty,
            };
        }
        Err(e) => e.to_string(),
    };
    if is_untouched(root, item) {
        RestoreItemOutcome::Untouched {
            detail: format!("写入失败，磁盘未变：{failed}"),
        }
    } else {
        RestoreItemOutcome::Unknown {
            detail: format!("写入中失败，磁盘已不是恢复前的版本：{failed}"),
        }
    }
}

fn at_target(root: &Path, item: &Planned) -> bool {
    let path = &item.change.path;
    match &item.change.kind {
        ChangeKind::Renamed { from } => {
            disk(root, path) == absent() && disk(root, from) == read(item.target())
        }
        _ => disk(root, path) == read(item.target()),
    }
}

fn is_untouched(root: &Path, item: &Planned) -> bool {
    let here = disk(root, &item.change.path) == item.before;
    match &item.change.kind {
        ChangeKind::Renamed { from } => here && disk(root, from) == absent(),
        _ => here,
    }
}

fn absent() -> DiskObject {
    read(ObjectVersion::Absent)
}

fn read(version: ObjectVersion) -> DiskObject {
    DiskObject::Read { version }
}

/// 把 `rel` 写回基线对象。文件与链接先在同目录写成临时对象再改名替换；原处是目录时先删除（只删空目录）。
fn put(root: &Path, rel: &str, material: &Material) -> io::Result<()> {
    let path = root.join(rel);
    if let Material::Directory { mode } = material {
        if fs::symlink_metadata(&path).is_ok() {
            remove(&path)?;
        }
        fs::create_dir(&path)?;
        return fs::set_permissions(&path, fs::Permissions::from_mode(*mode));
    }
    let temp = path.with_file_name(format!(".durio-restore-{}", uuid::Uuid::now_v7()));
    let staged = stage(&temp, material).and_then(|()| {
        if fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir()) {
            fs::remove_dir(&path)?;
        }
        fs::rename(&temp, &path)
    });
    if staged.is_err() {
        let _ = fs::remove_file(&temp);
    }
    staged
}

/// 临时对象：文件按基线的内容、权限位与修改时间；链接按基线的目标原文（不跟随）。
fn stage(temp: &Path, material: &Material) -> io::Result<()> {
    match material {
        Material::File {
            bytes,
            mode,
            modified_ns,
        } => {
            let file = fs::File::create_new(temp)?;
            io::Write::write_all(&mut &file, bytes)?;
            let at = SystemTime::UNIX_EPOCH + Duration::from_nanos(*modified_ns as u64);
            file.set_modified(at)?;
            file.set_permissions(fs::Permissions::from_mode(*mode))
        }
        Material::Symlink { target } => std::os::unix::fs::symlink(target, temp),
        Material::Directory { .. } => unreachable!("目录不经临时对象"),
    }
}

/// 删除一个对象：文件或链接本身；目录只删空目录。
fn remove(path: &Path) -> io::Result<()> {
    if fs::symlink_metadata(path)?.is_dir() {
        fs::remove_dir(path)
    } else {
        fs::remove_file(path)
    }
}

fn unread(e: rusqlite::Error) -> String {
    format!("读取恢复依据失败：{e}")
}

/// 同一 Task 下一个 Turn 交给 Provider 的恢复说明：该 Task 最近一个 Turn 受理之后，其 Workspace 中由恢复写入的
/// 路径。之前对话里对这些文件的认识已过时；没有需要说明的恢复（或这是新的 Task）时为 None。
pub fn provider_notice(
    store: &Mutex<CoreStore>,
    task: Option<&str>,
) -> Result<Option<String>, String> {
    let Some(task) = task else {
        return Ok(None);
    };
    let restored = CoreStore::lock(store)?
        .restored_since_task(task)
        .map_err(unread)?;
    if restored.is_empty() {
        return Ok(None);
    }
    let lines: Vec<String> = restored
        .iter()
        .map(|(path, change)| match change {
            ChangeKind::Created => {
                format!("- {path}: removed (it did not exist before the change)")
            }
            ChangeKind::Renamed { from } => format!("- {path}: moved back to {from}"),
            _ => format!("- {path}: restored to its content before the change"),
        })
        .collect();
    Ok(Some(format!(
        "Note from durio (not from the user): since the previous turn the user rejected changes, and durio \
restored these paths in the workspace to their checkpoint versions from before the change:\n{}\nAnything earlier \
in this conversation about their contents is out of date; read them again before relying on them.",
        lines.join("\n")
    )))
}

#[cfg(test)]
mod tests;
