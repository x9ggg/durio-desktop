//! 按检查点拒绝与恢复改动（票 09「恢复、冲突与跨批次行为」、票 20、票 22、票 63）。
//!
//! 拒绝改动就是恢复请求：把批次中选定的改动恢复为写入前基线中的版本，不把 Workspace 整体回滚到某个目录快照，
//! 批次之外的内容（其他批次、之后才有的文件、按规则排除的目录）不动。只有 Agent 写入范围内的改动可以选定
//! （[`review::Origin`]）：范围之外、批次期间观察到的改动不被整批恢复写入（记录中逐项列为保留），也不能逐文件
//! 恢复。
//!
//! - **写入者已收束**：批次已有结果（写入者有了结局），Workspace 中没有收束未确认的命令（票 59：它仍持有写入
//!   归属），并且此刻能直接取得写入归属（与 Run 共用 [`WriteCoordinator`]）；任一不满足都不开始，不排队等待。
//! - **预检**：每一项此刻的磁盘必须仍是批次结果版本（否则是之后的改动），重命名的原路径必须空着，上级目录在
//!   （或在本次恢复中重建）且可写，恢复材料（按内容标识核对的基线内容）完好，结果版本已确认，批次期间没有用户
//!   写入同一对象（混合来源）。默认任一项冲突即
//!   整批暂缓、什么都不写；用户明确选择时只恢复无冲突项。
//! - **未保存缓冲**：整批实际写入持有目标的编辑器交接。等待用户选择时释放交接；选择后重新预检并重新取得交接
//!   （「保存并继续」保存出的新内容是冲突，不被覆盖）。
//! - **写入**：先记下恢复与各项的目标、恢复前此刻的对象（恢复前依据：只在磁盘仍是结果版本时写入，内容在结果
//!   检查点中），再逐项写入：写入前再核对一次此刻的磁盘，文件经同目录临时文件原样写入（权限位、修改时间按基线）
//!   后改名替换，写后读回核对；每项按实际磁盘记下恢复、未动、冲突或未知。不删改批次、检查点与接受记录。
//! - 恢复后的新版本由审阅按版本重新判断（标「已恢复」，恢复之前的接受不作用于它）；同一 Task 的下一个 Turn
//!   先告诉 Provider 哪些路径已恢复（[`provider_notice`]）。预检与写入之间仍可能有外部写入竞争：每项写入前的
//!   核对缩小但不消除这个窗口，也不是跨文件事务。

use std::collections::{BTreeMap, BTreeSet};
#[cfg(test)]
use std::fs;
use std::fs::File;
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use durio_protocol::app::{
    AcceptScope, ChangeKind, ConflictChoice, DiskObject, GapReason, ObjectVersion, RestoreChanges,
    RestoreConflict, RestoreItemOutcome, RestoreOutcome, RestoreRecord, RestoreRefusal,
};
use futures_util::FutureExt;
use rustix::fs::{self as at_fs, AtFlags, FileType, Mode, OFlags, RawMode, RenameFlags, Stat};

use crate::blob_store::BlobStore;
use crate::buffers::{Buffers, EditorWrite, OverwritePermit};
use crate::review::{self, Change, Observed, Origin, disk, observe, observe_at};
use crate::store::{BaselineObject, CoreStore, NewRestoreItem, ReviewBatch};
use crate::workspace_files::{
    Directory, EntryAt, ObjectIdentity, RegisteredRoot, missing_parent, require_version,
};
use crate::write_lease::{WriteCoordinator, WriteScope};

mod git_precheck;

#[cfg(test)]
type WriteProbe = Box<dyn Fn(&str) + Send + Sync>;

#[cfg(test)]
type MaterialProbe = Box<dyn Fn(&str, &str) + Send + Sync>;

/// 测试接缝：一项写入里可以注入失败的两步。
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WriteStep {
    /// 往同目录临时文件写入内容（临时文件已建立）。
    Stage,
    /// 目标名已空出（原来的目录已删除）之后，把暂存对象改名到目标名。
    Publish,
}

#[cfg(test)]
thread_local! {
    /// 测试接缝：设定后，下一次到达该步时不执行系统调用，以这个错误失败（如 ENOSPC），只生效一次。
    static WRITE_FAULT: std::cell::Cell<Option<(WriteStep, rustix::io::Errno)>> =
        const { std::cell::Cell::new(None) };
}

#[cfg(test)]
fn injected_fault(step: WriteStep) -> io::Result<()> {
    match WRITE_FAULT.with(|fault| fault.take()) {
        Some((at, errno)) if at == step => Err(errno.into()),
        other => {
            WRITE_FAULT.with(|fault| fault.set(other));
            Ok(())
        }
    }
}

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
    /// 测试接缝：读取基线条目之后、读取文件内容之前调用（模拟并发清理删掉条目）。
    #[cfg(test)]
    after_baseline_entry: std::sync::OnceLock<MaterialProbe>,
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

/// 可以开始的恢复：批次、所在 Workspace、选定的改动、整批中保留的范围外改动，以及持有中的写入归属（恢复结束时
/// 释放）。
struct Admitted {
    row: ReviewBatch,
    workspace_id: String,
    changes: Vec<Change>,
    kept: Vec<Change>,
    _lease: crate::write_lease::WriteLease,
}

/// 预检后的一项。
struct Planned {
    change: Change,
    /// 恢复前依据：预检时此刻磁盘上的对象。
    before: DiskObject,
    /// 能做时的动作；不能时为冲突。
    action: Result<Located, RestoreConflict>,
}

struct Candidate<'a> {
    change: &'a Change,
    before: DiskObject,
    action: Result<Action, RestoreConflict>,
}

struct Located {
    action: Action,
    parent: Parent,
    rename_source: Option<Parent>,
}

#[derive(Clone, Copy)]
enum Parent {
    Existing(ObjectIdentity),
    Rebuilt,
}

enum RebuildPlan {
    Pending,
    Eligible,
}

/// 选定要恢复的改动，以及整批恢复保留不动的范围外改动。
type Selection = (Vec<Change>, Vec<Change>);
type RebuildPlans = BTreeMap<String, RebuildPlan>;
type RebuiltDirectories = BTreeMap<String, ObjectIdentity>;

impl Planned {
    /// 实际写入的路径（重命名时是原路径）。
    fn written(&self) -> &str {
        written_path(
            &self.change.path,
            self.action.as_ref().ok().map(|located| &located.action),
        )
    }

    fn removes(&self) -> bool {
        matches!(
            self.action,
            Ok(Located {
                action: Action::Remove,
                ..
            })
        )
    }

    fn target(&self) -> ObjectVersion {
        target(&self.change)
    }
}

/// 要恢复到的版本：新建的是不存在，其余是基线版本。
fn target(change: &Change) -> ObjectVersion {
    match change.kind {
        ChangeKind::Created => ObjectVersion::Absent,
        _ => change.baseline.clone(),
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
            #[cfg(test)]
            after_baseline_entry: Default::default(),
        }
    }

    /// 恢复请求（见模块说明）。写入前的门控拒绝或必要记录失败返回 `Err`，不写入文件。
    pub async fn restore(&self, request: &RestoreChanges) -> Result<RestoreOutcome, String> {
        let Admitted {
            row,
            workspace_id,
            changes,
            kept,
            _lease,
        } = match self.admitted(request)? {
            Ok(admitted) => admitted,
            Err(reason) => return Ok(RestoreOutcome::Refused { reason }),
        };
        let (plan, editor) = self
            .gated(&row, &workspace_id, &changes, request.on_conflict)
            .await?;
        let record = self.carry_out(&row, request, plan, &kept)?;
        drop(editor);
        Ok(match record {
            Some(record) => RestoreOutcome::Done { restore: record },
            None => RestoreOutcome::Refused {
                reason: RestoreRefusal::CheckpointCleared,
            },
        })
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
        Ok(self
            .selected(&row, request)?
            .map(|(changes, kept)| Admitted {
                row,
                workspace_id,
                changes,
                kept,
                _lease: lease,
            }))
    }

    /// 每次选择后，磁盘预检与编辑器核对都要重做；所有实际写入使用同一次交接。
    async fn gated<'a>(
        &'a self,
        row: &ReviewBatch,
        workspace_id: &str,
        changes: &[Change],
        on_conflict: ConflictChoice,
    ) -> Result<(Vec<Planned>, Option<EditorWrite<'a>>), String> {
        let mut permit = OverwritePermit::default();
        loop {
            let plan = self.preflight(row, changes);
            if held(&plan, on_conflict) {
                return Ok((plan, None));
            }
            let targets = restore_targets(row, &plan);
            if let Some(editor) = self
                .buffers
                .prepare_overwrite(workspace_id, None, &targets, &mut permit)
                .await?
            {
                return Ok((plan, Some(editor)));
            }
        }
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
        if row.workspace_removed {
            return Ok(Err(RestoreRefusal::WorkspaceRemoved));
        }
        if row.relocation_identity_broken {
            return Ok(Err(RestoreRefusal::RelocationIdentityBroken {
                reason: review::RELOCATION_READ_ONLY_REASON.to_owned(),
            }));
        }
        if row.result.is_none() {
            return Ok(Err(RestoreRefusal::NotSettled));
        }
        if row.checkpoint_cleared_at.is_some() {
            return Ok(Err(RestoreRefusal::CheckpointCleared));
        }
        if let Some(run_id) = store.unsettled_run(&workspace_id).map_err(unread)? {
            return Ok(Err(RestoreRefusal::StopPending { run_id }));
        }
        let scope = WriteScope::new(&row.root.path, row.root.identity);
        Ok(Ok((row, workspace_id, scope)))
    }

    /// 请求选定的改动（按路径排序），以及整批恢复保留不动、要在记录中列出的范围外改动。
    fn selected(
        &self,
        row: &ReviewBatch,
        request: &RestoreChanges,
    ) -> Result<Result<Selection, RestoreRefusal>, String> {
        let store = CoreStore::lock(&self.store)?;
        let Some((changes, _)) = review::batch_changes(&store, row)? else {
            return Ok(Err(RestoreRefusal::NotSettled));
        };
        let (kept, changes): (Vec<_>, Vec<_>) = changes
            .into_iter()
            .partition(|c| matches!(c.origin, Origin::Outside { .. }));
        if request.scope == AcceptScope::Batch {
            return Ok(if changes.is_empty() {
                Err(RestoreRefusal::InvalidRequest)
            } else {
                Ok((changes, kept))
            });
        }
        let path = &request.paths[0];
        Ok(changes
            .into_iter()
            .find(|c| c.path == *path)
            .map(|c| (vec![c], Vec::new()))
            .ok_or_else(|| RestoreRefusal::NotInBatch { path: path.clone() }))
    }

    /// Check versions first, then place writes in parent-before-child order.
    fn preflight(&self, row: &ReviewBatch, changes: &[Change]) -> Vec<Planned> {
        let root = row.root.open();
        let mut candidates: Vec<_> = changes
            .iter()
            .map(|change| {
                let before = observe(&root, &change.path);
                let action = self.check(row, &root, change, &before);
                Candidate {
                    change,
                    before: before.disk,
                    action,
                }
            })
            .collect();
        candidates.sort_by(|a, b| a.written().cmp(b.written()));
        let leaving = candidates
            .iter()
            .filter(|p| matches!(p.action, Ok(Action::Remove | Action::Move { .. })))
            .map(|p| p.change.path.clone())
            .collect();
        let mut rebuilds = changes
            .iter()
            .filter(|change| change.baseline == ObjectVersion::Directory)
            .map(|change| (change.path.clone(), RebuildPlan::Pending))
            .collect();
        candidates
            .into_iter()
            .map(|candidate| candidate.locate(&root, &mut rebuilds, &leaving))
            .collect()
    }

    /// 一项的版本、占用与材料核对。
    fn check(
        &self,
        row: &ReviewBatch,
        root: &io::Result<Directory>,
        change: &Change,
        before: &Observed,
    ) -> Result<Action, RestoreConflict> {
        confirmed_version(change, before)?;
        if let Origin::Mixed { .. } = change.origin {
            return Err(RestoreConflict::MixedSource);
        }
        match &change.kind {
            ChangeKind::Created => Ok(Action::Remove),
            ChangeKind::Renamed { from } => {
                require_absent(from, disk(root, from))?;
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
        #[cfg(test)]
        if let Some(probe) = self.after_baseline_entry.get() {
            probe(checkpoint, path);
        }
        Ok(match entry.object {
            BaselineObject::File { blob_id, .. } => Material::File {
                bytes: self.blobs.get_verified(&blob_id).map_err(|e| {
                    missing(format!("基线内容不可用（{path}，Blob {blob_id}）：{e}"))
                })?,
                mode: entry.mode,
                modified_ns: entry.modified_ns,
            },
            BaselineObject::Directory => Material::Directory { mode: entry.mode },
            BaselineObject::Symlink { target } => Material::Symlink { target },
        })
    }

    /// 记下恢复，按选择暂缓或逐项写入，记下结束并读回记录。范围外的改动排在最后，记为保留，不写入。登记时检查点
    /// 已清理则为 None，什么都不写。登记之后从错误路径退出时当场了结这次恢复（评审修复 D-1）；了结也记不下时由下次
    /// 启动了结。
    fn carry_out(
        &self,
        row: &ReviewBatch,
        request: &RestoreChanges,
        mut plan: Vec<Planned>,
        kept: &[Change],
    ) -> Result<Option<RestoreRecord>, String> {
        let held = held(&plan, request.on_conflict);
        plan.sort_by(write_order);
        let Some(id) = self.begin(row, request, &plan, kept)? else {
            return Ok(None);
        };
        let done = self.write_all(row, &id, &plan, kept, held);
        if done.is_err()
            && let Ok(mut store) = CoreStore::lock(&self.store)
        {
            let _ = store.settle_restore(&id);
        }
        done.map(Some)
    }

    /// 逐项写入并记下结局，最后记下结束并读回记录。
    fn write_all(
        &self,
        row: &ReviewBatch,
        id: &str,
        plan: &[Planned],
        kept: &[Change],
        held: bool,
    ) -> Result<RestoreRecord, String> {
        let id = id.to_owned();
        for seq in plan.len()..plan.len() + kept.len() {
            CoreStore::lock(&self.store)?
                .end_restore_item(&id, seq, &RestoreItemOutcome::OutsideAgentReach)
                .map_err(|e| format!("保留项没能记下（{}）：{e}", kept[seq - plan.len()].path))?;
        }
        let mut rebuilt = RebuiltDirectories::new();
        for (seq, item) in plan.iter().enumerate() {
            let outcome = self.outcome(&row.root, item, held, &mut rebuilt);
            CoreStore::lock(&self.store)?
                .end_restore_item(&id, seq, &outcome)
                .map_err(|e| format!("恢复结局没能记下（{}）：{e}", item.change.path))?;
        }
        self.finish(&row.id, &id)
    }

    /// 一项的结局：冲突、整批暂缓时未动，否则写入。
    fn outcome(
        &self,
        root: &RegisteredRoot,
        item: &Planned,
        held: bool,
        rebuilt: &mut RebuiltDirectories,
    ) -> RestoreItemOutcome {
        match &item.action {
            Err(conflict) => RestoreItemOutcome::Conflict {
                conflict: conflict.clone(),
            },
            Ok(_) if held => RestoreItemOutcome::Untouched {
                detail: "同批有冲突，整批暂缓".to_owned(),
            },
            Ok(action) => self.write(root, item, action, rebuilt),
        }
    }

    /// 第一段：记下恢复与各项的目标、恢复前此刻的对象；记不下来时什么都不写。
    fn begin(
        &self,
        row: &ReviewBatch,
        request: &RestoreChanges,
        plan: &[Planned],
        kept: &[Change],
    ) -> Result<Option<String>, String> {
        let root = row.root.open();
        let items: Vec<NewRestoreItem> = plan
            .iter()
            .map(|p| NewRestoreItem {
                path: p.change.path.clone(),
                change: p.change.kind.clone(),
                target: p.target(),
                before: p.before.clone(),
            })
            .chain(kept.iter().map(|c| NewRestoreItem {
                path: c.path.clone(),
                change: c.kind.clone(),
                target: target(c),
                before: observe(&root, &c.path).disk,
            }))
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

    /// Reopen the registered root and bind the paths used by the actual write.
    fn write(
        &self,
        root: &RegisteredRoot,
        item: &Planned,
        located: &Located,
        rebuilt: &mut RebuiltDirectories,
    ) -> RestoreItemOutcome {
        #[cfg(test)]
        if let Some(seam) = self.before_write.get() {
            seam(&item.change.path);
        }
        let (replaced, written) = match apply_write(root, item, located, rebuilt) {
            Ok(written) => written,
            Err(conflict) => return RestoreItemOutcome::Conflict { conflict },
        };
        #[cfg(test)]
        if let Some(seam) = self.after_write.get() {
            seam(&item.change.path);
        }
        let outcome = settle_outcome(&root.open(), item, &written, replaced);
        if matches!(outcome, RestoreItemOutcome::Restored { .. })
            && let Ok(Some(identity)) = written
        {
            rebuilt.insert(item.change.path.clone(), identity);
        }
        outcome
    }
}

impl Candidate<'_> {
    fn written(&self) -> &str {
        written_path(&self.change.path, self.action.as_ref().ok())
    }

    fn locate(
        self,
        root: &io::Result<Directory>,
        rebuilds: &mut RebuildPlans,
        leaving: &BTreeSet<String>,
    ) -> Planned {
        let Self {
            change,
            before,
            action,
        } = self;
        let action = action.and_then(|action| {
            let root = root
                .as_ref()
                .map_err(|error| unreadable_change(error.to_string()))?;
            let located = placement(root, &change.path, &before, action, rebuilds, leaving)?;
            if matches!(located.action, Action::Put(Material::Directory { .. })) {
                rebuilds.insert(change.path.clone(), RebuildPlan::Eligible);
            }
            Ok(located)
        });
        Planned {
            change: change.clone(),
            before,
            action,
        }
    }
}

fn written_path<'a>(path: &'a str, action: Option<&'a Action>) -> &'a str {
    match action {
        Some(Action::Move { from, .. }) => from,
        _ => path,
    }
}

/// 此刻的磁盘仍是批次结果版本时成立；`true` 表示路径上的普通文件在批次之后被换成了内容相同的另一个对象。
fn confirmed_version(change: &Change, current: &Observed) -> Result<bool, RestoreConflict> {
    if let ChangeKind::Unconfirmed { reason } = &change.kind {
        return Err(RestoreConflict::Unconfirmed {
            reason: reason.clone(),
        });
    }
    let result = change.result.as_ref().expect("已确认的改动有结果版本");
    if current.disk != read(result.clone()) {
        return Err(RestoreConflict::ChangedSince {
            now: current.disk.clone(),
        });
    }
    if *result == ObjectVersion::Absent
        || current.identity() == change.result_identity && change.result_identity.is_some()
    {
        return Ok(false);
    }
    if change.result_identity.is_none() {
        return Err(unconfirmed("历史批次没有保存此对象的身份"));
    }
    // 内容仍是批次结果、只是对象被换过（例如切换分支再切回）：改写普通文件不丢内容，照常恢复。删除或移走它会
    // 处置一个不是批次写出的对象，仍然暂缓。
    let overwrites = !matches!(
        change.kind,
        ChangeKind::Created | ChangeKind::Renamed { .. }
    );
    if overwrites && matches!(result, ObjectVersion::File { .. }) {
        return Ok(true);
    }
    Err(RestoreConflict::Replaced)
}

fn require_absent(path: &str, now: DiskObject) -> Result<(), RestoreConflict> {
    if now == absent() {
        Ok(())
    } else {
        Err(RestoreConflict::Occupied {
            path: path.to_owned(),
            now,
        })
    }
}

fn unconfirmed(detail: impl Into<String>) -> RestoreConflict {
    RestoreConflict::Unconfirmed {
        reason: GapReason::Unreadable {
            detail: detail.into(),
        },
    }
}

fn unreadable_change(detail: String) -> RestoreConflict {
    RestoreConflict::ChangedSince {
        now: DiskObject::Unreadable { detail },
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
fn restore_targets(row: &ReviewBatch, plan: &[Planned]) -> Vec<String> {
    plan.iter()
        .filter(|p| p.action.is_ok())
        .flat_map(|p| [p.written(), p.change.path.as_str()])
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|rel| Path::new(&row.root.path).join(rel).display().to_string())
        .collect()
}

fn held(plan: &[Planned], choice: ConflictChoice) -> bool {
    choice == ConflictChoice::HoldBatch && plan.iter().any(|p| p.action.is_err())
}

fn parent_path(path: &str) -> &str {
    path.rsplit_once('/').map_or(".", |(parent, _)| parent)
}

fn parent_missing(path: &str) -> RestoreConflict {
    RestoreConflict::ParentMissing {
        path: parent_path(path).to_owned(),
    }
}

fn parent_entry<'a>(root: &Directory, path: &'a str) -> Result<EntryAt<'a>, RestoreConflict> {
    root.at(path).map_err(|error| {
        if missing_parent(&error) {
            parent_missing(path)
        } else {
            unreadable_change(error.to_string())
        }
    })
}

fn stat_parent(at: &EntryAt<'_>) -> Result<Stat, RestoreConflict> {
    at.parent
        .stat()
        .map_err(|error| unreadable_change(error.to_string()))
}

/// A child depends only on a parent that has passed preflight. A rename also binds its existing source parent.
fn placement(
    root: &Directory,
    path: &str,
    before: &DiskObject,
    action: Action,
    rebuilds: &RebuildPlans,
    leaving: &BTreeSet<String>,
) -> Result<Located, RestoreConflict> {
    let written = written_path(path, Some(&action));
    let removes_dir = matches!(action, Action::Remove) && *before == read(ObjectVersion::Directory);
    let parent = place_parent(root, written, rebuilds, removes_dir.then_some(leaving))?;
    let rename_source = match action {
        Action::Move { .. } => {
            let from = parent_entry(root, path)?;
            Some(Parent::Existing((&stat_parent(&from)?).into()))
        }
        _ => None,
    };
    Ok(Located {
        action,
        parent,
        rename_source,
    })
}

fn place_parent(
    root: &Directory,
    path: &str,
    rebuilds: &RebuildPlans,
    leaving: Option<&BTreeSet<String>>,
) -> Result<Parent, RestoreConflict> {
    let relative = parent_path(path);
    match rebuilds.get(relative) {
        Some(RebuildPlan::Eligible) => return Ok(Parent::Rebuilt),
        Some(RebuildPlan::Pending) => return Err(parent_missing(path)),
        None => {}
    }
    let at = parent_entry(root, path)?;
    let stat = stat_parent(&at)?;
    if stat.st_mode & 0o200 == 0 {
        return Err(RestoreConflict::NotWritable {
            path: relative.to_owned(),
        });
    }
    if let Some(leaving) = leaving {
        check_empty_after_removals(&at, path, leaving)?;
    }
    Ok(Parent::Existing((&stat).into()))
}

fn check_empty_after_removals(
    at: &EntryAt<'_>,
    rel: &str,
    leaving: &BTreeSet<String>,
) -> Result<(), RestoreConflict> {
    let empty = at
        .parent
        .child(at.name)
        .and_then(|dir| dir.entries())
        .is_ok_and(|entries| {
            entries.iter().all(|name| {
                name.to_str()
                    .is_ok_and(|name| leaving.contains(format!("{rel}/{name}").as_str()))
            })
        });
    if empty {
        Ok(())
    } else {
        Err(RestoreConflict::DirectoryNotEmpty)
    }
}

fn bind_parent<'a>(
    root: &Directory,
    path: &'a str,
    parent: Parent,
    rebuilt: &RebuiltDirectories,
) -> Result<EntryAt<'a>, RestoreConflict> {
    let expected = match parent {
        Parent::Existing(identity) => identity,
        Parent::Rebuilt => *rebuilt
            .get(parent_path(path))
            .ok_or_else(|| parent_missing(path))?,
    };
    let at = parent_entry(root, path)?;
    if ObjectIdentity::from(&stat_parent(&at)?) != expected {
        return Err(unconfirmed(format!(
            "上级目录 {} 的身份已变化",
            parent_path(path)
        )));
    }
    Ok(at)
}

fn apply_write(
    root: &RegisteredRoot,
    item: &Planned,
    located: &Located,
    rebuilt: &RebuiltDirectories,
) -> Result<(bool, io::Result<Option<ObjectIdentity>>), RestoreConflict> {
    let root = root
        .open()
        .map_err(|error| unreadable_change(error.to_string()))?;
    let written = bind_parent(&root, item.written(), located.parent, rebuilt)?;
    let source = located
        .rename_source
        .map(|parent| bind_parent(&root, &item.change.path, parent, rebuilt))
        .transpose()?;
    let current = source.as_ref().unwrap_or(&written);
    let now = observe_at(current);
    let replaced = confirmed_version(&item.change, &now)?;
    let written = match &located.action {
        Action::Put(material) => put(&written, material, now.stat.as_ref()),
        Action::Remove => {
            remove(current, now.stat.as_ref().expect("确认的删除有当前对象")).map(|()| None)
        }
        Action::Move { from, material } => {
            require_absent(from, observe_at(&written).disk)?;
            put(&written, material, None).and_then(|_| {
                remove(current, now.stat.as_ref().expect("确认的重命名有当前对象")).map(|()| None)
            })
        }
    };
    Ok((replaced, written))
}

/// 写入结果按此刻的磁盘判断：是基线版本即已恢复；仍是恢复前的对象为失败；其他为未知。
fn settle_outcome(
    root: &io::Result<Directory>,
    item: &Planned,
    written: &io::Result<Option<ObjectIdentity>>,
    replaced: bool,
) -> RestoreItemOutcome {
    let failed = match written {
        Ok(identity) if at_target(root, item, *identity) => {
            return RestoreItemOutcome::Restored { replaced };
        }
        Ok(_) => "写入后读回的版本不是基线版本".to_owned(),
        Err(e) if e.kind() == io::ErrorKind::DirectoryNotEmpty => {
            return RestoreItemOutcome::Conflict {
                conflict: RestoreConflict::DirectoryNotEmpty,
            };
        }
        Err(e) => e.to_string(),
    };
    if is_untouched(root, item) {
        RestoreItemOutcome::Failed {
            detail: format!("磁盘仍是恢复前的版本：{failed}"),
        }
    } else {
        RestoreItemOutcome::Unknown {
            detail: format!("写入中失败，磁盘已不是恢复前的版本：{failed}"),
        }
    }
}

fn at_target(
    root: &io::Result<Directory>,
    item: &Planned,
    installed: Option<ObjectIdentity>,
) -> bool {
    let path = &item.change.path;
    match &item.change.kind {
        ChangeKind::Renamed { from } => {
            disk(root, path) == absent() && disk(root, from) == read(item.target())
        }
        _ => {
            let now = observe(root, path);
            now.disk == read(item.target()) && installed.is_none_or(|id| now.identity() == Some(id))
        }
    }
}

fn is_untouched(root: &io::Result<Directory>, item: &Planned) -> bool {
    let now = observe(root, &item.change.path);
    let here = now.disk == item.before && now.identity() == item.change.result_identity;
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

/// Stage in the bound parent. If the expected target is absent, publish exclusively.
fn put(
    at: &EntryAt<'_>,
    material: &Material,
    before: Option<&Stat>,
) -> io::Result<Option<ObjectIdentity>> {
    let temp = format!(".durio-restore-{}", uuid::Uuid::now_v7());
    let identity = stage(&at.parent, &temp, material)?;
    let published = publish(at, &temp, before, identity.is_some());
    if published.is_err() {
        discard_stage(&at.parent, &temp, identity.is_some());
    }
    published.map(|()| identity)
}

fn publish(at: &EntryAt<'_>, temp: &str, before: Option<&Stat>, directory: bool) -> io::Result<()> {
    if let Some(before) = before {
        if directory || FileType::from_raw_mode(before.st_mode) == FileType::Directory {
            remove(at, before)?;
            #[cfg(test)]
            injected_fault(WriteStep::Publish)?;
        } else {
            require_version(before, at.stat()?.as_ref())?;
            return Ok(at_fs::renameat(&at.parent, temp, &at.parent, at.name)?);
        }
    }
    Ok(at_fs::renameat_with(
        &at.parent,
        temp,
        &at.parent,
        at.name,
        RenameFlags::NOREPLACE,
    )?)
}

fn stage(
    parent: &Directory,
    temp: &str,
    material: &Material,
) -> io::Result<Option<ObjectIdentity>> {
    match material {
        Material::File {
            bytes,
            mode,
            modified_ns,
        } => {
            let flags =
                OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
            let file = File::from(at_fs::openat(
                parent,
                temp,
                flags,
                Mode::from_raw_mode(0o600),
            )?);
            let written = prepare_file(&file, bytes, *mode, *modified_ns);
            if written.is_err() {
                discard_stage(parent, temp, false);
            }
            written.map(|()| None)
        }
        Material::Symlink { target } => {
            at_fs::symlinkat(target.as_str(), parent, temp)?;
            Ok(None)
        }
        Material::Directory { mode } => {
            at_fs::mkdirat(parent, temp, Mode::from_raw_mode(0o700))?;
            let prepared = prepare_directory(parent, temp, *mode);
            if prepared.is_err() {
                discard_stage(parent, temp, true);
            }
            prepared.map(Some)
        }
    }
}

fn prepare_file(file: &File, bytes: &[u8], mode: u32, modified_ns: i64) -> io::Result<()> {
    #[cfg(test)]
    injected_fault(WriteStep::Stage)?;
    io::Write::write_all(&mut &*file, bytes)?;
    let at = SystemTime::UNIX_EPOCH + Duration::from_nanos(modified_ns as u64);
    file.set_modified(at)?;
    Ok(at_fs::fchmod(file, Mode::from_raw_mode(mode as RawMode))?)
}

fn prepare_directory(parent: &Directory, name: &str, mode: u32) -> io::Result<ObjectIdentity> {
    let dir = parent.child(name)?;
    at_fs::fchmod(&dir, Mode::from_raw_mode(mode as RawMode))?;
    Ok((&dir.stat()?).into())
}

fn discard_stage(parent: &Directory, name: &str, directory: bool) {
    let _ = at_fs::unlinkat(parent, name, unlink_flags(directory));
}

fn unlink_flags(directory: bool) -> AtFlags {
    if directory {
        AtFlags::REMOVEDIR
    } else {
        AtFlags::empty()
    }
}

/// Unlink exactly in the checked parent; a directory must be empty.
fn remove(at: &EntryAt<'_>, before: &Stat) -> io::Result<()> {
    require_version(before, at.stat()?.as_ref())?;
    let directory = FileType::from_raw_mode(before.st_mode) == FileType::Directory;
    Ok(at_fs::unlinkat(
        &at.parent,
        at.name,
        unlink_flags(directory),
    )?)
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
pub(crate) mod tests;
