//! 拒绝改动＝恢复：在临时目录、合成主目录与临时应用数据区上，按宿主的顺序建立并收束批次（沿用审阅的夹具），
//! 再经宿主入口 [`Restore`] 恢复；未保存缓冲的门控经宿主的 [`Buffers`]，写入归属经同一个 [`WriteCoordinator`]。

use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use durio_protocol::app::{
    AcceptScope, BufferDraft, BufferGateEvent, ChangeKind, ChangeSource, ConflictChoice,
    GateChoice, LineEnding, OpenFile, RestoreChanges, RestoreConflict, RestoreItemOutcome,
    RestoreOutcome, RestoreRecord, RestoreRefusal, RestoreState, ReviewState, TextEncoding,
};

use super::*;
use crate::review::tests::{Fx as ReviewFx, file_version, fx as review_fx, read};
use crate::run_manager::UiEvent;
use crate::write_lease::WriteScope;

struct Fx {
    r: ReviewFx,
    buffers: Arc<Buffers>,
    writes: Arc<WriteCoordinator>,
    restore: Arc<Restore>,
    gates: Arc<Mutex<Vec<BufferGateEvent>>>,
}

async fn fx() -> Fx {
    let r = review_fx().await;
    let gates = Arc::new(Mutex::new(Vec::new()));
    let sink = gates.clone();
    let buffers = Buffers::new(
        r.store.clone(),
        Arc::new(move |event: UiEvent| {
            if let UiEvent::BufferGate(gate) = event {
                sink.lock().unwrap().push(gate);
            }
        }),
    );
    let writes = WriteCoordinator::new();
    let restore = Arc::new(Restore::new(
        r.store.clone(),
        r.blobs.clone(),
        buffers.clone(),
        writes.clone(),
    ));
    Fx {
        r,
        buffers,
        writes,
        restore,
        gates,
    }
}

fn request(
    batch: &str,
    scope: AcceptScope,
    paths: &[&str],
    on_conflict: ConflictChoice,
) -> RestoreChanges {
    RestoreChanges {
        batch_id: batch.into(),
        scope,
        paths: paths.iter().map(|p| (*p).to_owned()).collect(),
        on_conflict,
    }
}

impl Fx {
    async fn restore(
        &self,
        batch: &str,
        scope: AcceptScope,
        paths: &[&str],
        on_conflict: ConflictChoice,
    ) -> RestoreOutcome {
        self.restore
            .restore(&request(batch, scope, paths, on_conflict))
            .await
            .unwrap()
    }

    async fn restored(
        &self,
        batch: &str,
        scope: AcceptScope,
        paths: &[&str],
        on_conflict: ConflictChoice,
    ) -> RestoreRecord {
        match self.restore(batch, scope, paths, on_conflict).await {
            RestoreOutcome::Done { restore } => restore,
            refused => panic!("the restore was carried out: {refused:?}"),
        }
    }

    async fn whole(&self, batch: &str, on_conflict: ConflictChoice) -> RestoreRecord {
        self.restored(batch, AcceptScope::Batch, &[], on_conflict)
            .await
    }

    fn bytes(&self, path: &str) -> Option<Vec<u8>> {
        std::fs::read(self.r.ws.join(path)).ok()
    }

    fn exists(&self, path: &str) -> bool {
        std::fs::symlink_metadata(self.r.ws.join(path)).is_ok()
    }

    fn mode(&self, path: &str) -> u32 {
        std::fs::symlink_metadata(self.r.ws.join(path))
            .unwrap()
            .mode()
            & 0o7777
    }

    /// 批次（唯一一个）中记下的恢复。
    fn records(&self) -> Vec<RestoreRecord> {
        let [batch] = &self.r.reviews()[..] else {
            panic!("one reviewable batch");
        };
        batch.restores.clone()
    }

    fn gate_requests(&self) -> Vec<BufferGateEvent> {
        self.gates.lock().unwrap().clone()
    }
}

fn outcomes(record: &RestoreRecord) -> Vec<(String, Option<RestoreItemOutcome>)> {
    record
        .items
        .iter()
        .map(|i| (i.path.clone(), i.outcome.clone()))
        .collect()
}

fn outcome_of(record: &RestoreRecord, path: &str) -> RestoreItemOutcome {
    record
        .items
        .iter()
        .find(|i| i.path == path)
        .unwrap_or_else(|| panic!("{path} is an item: {record:?}"))
        .outcome
        .clone()
        .unwrap_or_else(|| panic!("{path} has an outcome"))
}

fn conflict_of(record: &RestoreRecord, path: &str) -> RestoreConflict {
    match outcome_of(record, path) {
        RestoreItemOutcome::Conflict { conflict } => conflict,
        other => panic!("{path} conflicts: {other:?}"),
    }
}

fn set_mtime(path: &Path, secs: u64) {
    let file = std::fs::File::options().write(true).open(path).unwrap();
    file.set_modified(
        SystemTime::UNIX_EPOCH + Duration::from_secs(secs) + Duration::from_nanos(123_456_789),
    )
    .unwrap();
}

fn mtime_ns(path: &Path) -> i64 {
    let meta = std::fs::symlink_metadata(path).unwrap();
    meta.mtime() * 1_000_000_000 + meta.mtime_nsec()
}

/// 真实保存／恢复完成后，只把本临时库中的记录放在指定毫秒，确定性覆盖时钟粒度边界。
/// 文件版本、改动与写入结果均来自产品入口；不直接构造 Review 的内部 Writes。
fn place_recorded_writes_at(fx: &Fx, restore: &RestoreRecord, at: i64, save_at: Option<i64>) {
    let mut sql = format!(
        "UPDATE checkpoint_restore SET requested_at = {at}, ended_at = {at} WHERE id = '{}';
         UPDATE restore_item SET ended_at = {at} WHERE restore_id = '{}' AND outcome IS NOT NULL;",
        restore.id, restore.id
    );
    if let Some(save_at) = save_at {
        sql.push_str(&format!(
            "UPDATE file_save SET requested_at = {save_at}, ended_at = {save_at}
             WHERE written_sha256 IS NOT NULL;"
        ));
    }
    fx.r.store.lock().unwrap().inject_failure_for_test(&sql);
}

fn captured_at(fx: &Fx, batch: &str) -> i64 {
    fx.r.reviews()
        .into_iter()
        .find(|review| review.batch_id == batch)
        .unwrap()
        .result
        .unwrap()
        .captured_at
}

/// 新批次的恢复把文件写回旧批次的结果，即使内容未变且恢复与旧结果在同一毫秒，旧批次也显示已恢复。
#[tokio::test]
async fn a_same_millisecond_restore_is_visible_even_when_the_result_content_matches() {
    let fx = fx().await;
    fx.r.write("a.txt", "base\n");
    let first = fx.r.open_batch();
    fx.r.write("a.txt", "result\n");
    fx.r.settle(&first);
    let at = captured_at(&fx, &first);

    let second = fx.r.open_batch();
    fx.r.write("a.txt", "base\n");
    fx.r.settle(&second);
    let restored = fx.whole(&second, ConflictChoice::HoldBatch).await;
    assert_eq!(restored.state, RestoreState::Restored);
    place_recorded_writes_at(&fx, &restored, at, None);
    fx.r.store.lock().unwrap().inject_failure_for_test(&format!(
        "UPDATE change_batch SET opened_at = {at}, ended_at = {at} WHERE id = '{second}';
         UPDATE code_checkpoint SET captured_at = {at}
         WHERE id = (SELECT baseline_id FROM change_batch WHERE id = '{second}')
            OR id = (SELECT checkpoint_id FROM change_batch_result WHERE batch_id = '{second}');"
    ));

    let first_review =
        fx.r.reviews()
            .into_iter()
            .find(|review| review.batch_id == first)
            .unwrap();
    let file = &first_review.files[0];
    assert_eq!(file.current, read("result\n"));
    assert_eq!(
        file.current,
        DiskObject::Read {
            version: file.result.clone().unwrap()
        }
    );
    assert_eq!(
        file.sources,
        [ChangeSource::Restored],
        "same content still has a restore source"
    );
}

/// 恢复与结果捕获同毫秒，内容已变：最近恢复仍说明此刻的版本，不能变成归属不确定。
#[tokio::test]
async fn a_same_millisecond_restore_explains_the_changed_current_version() {
    let fx = fx().await;
    fx.r.write("a.txt", "base\n");
    let batch = fx.r.open_batch();
    fx.r.write("a.txt", "result\n");
    fx.r.settle(&batch);
    let at = captured_at(&fx, &batch);
    let restored = fx.whole(&batch, ConflictChoice::HoldBatch).await;
    assert_eq!(restored.state, RestoreState::Restored);
    place_recorded_writes_at(&fx, &restored, at, None);

    let file = fx.r.file("a.txt");
    assert_eq!(file.current, read("base\n"));
    assert_eq!(
        file.sources,
        [ChangeSource::Restored],
        "the restore at capture time explains the current version"
    );
}

/// 恢复之后的用户保存与捕获同毫秒时，保存不能从最近写入候选中丢掉并另标归属不确定。
#[tokio::test]
async fn a_same_millisecond_save_after_restore_keeps_its_known_source() {
    restore_followed_by_save(0).await;
}

/// 结果捕获之后，恢复与用户保存同毫秒：按公开的保守排序规则，保存记录优先。
#[tokio::test]
async fn a_same_millisecond_save_and_restore_tie_prefers_the_user_save() {
    restore_followed_by_save(1).await;
}

async fn restore_followed_by_save(after_capture: i64) {
    let fx = fx().await;
    fx.r.write("a.txt", "base\n");
    let batch = fx.r.open_batch();
    fx.r.write("a.txt", "result\n");
    fx.r.settle(&batch);
    let at = captured_at(&fx, &batch) + after_capture;
    let restored = fx.whole(&batch, ConflictChoice::HoldBatch).await;
    fx.r.user_saves("a.txt", "user version\n");
    place_recorded_writes_at(&fx, &restored, at, Some(at));

    let file = fx.r.file("a.txt");
    assert_eq!(file.current, read("user version\n"));
    assert_eq!(
        file.sources,
        [ChangeSource::IncludesYourEdits],
        "the save is explained even when timestamps tie ({after_capture} ms after capture)"
    );
}

/// 旧接受与恢复恰同毫秒，恢复后用户存回相同内容也必须重新审阅，不能继承旧接受。
#[tokio::test]
async fn a_same_millisecond_acceptance_before_restore_stays_history() {
    let fx = fx().await;
    fx.r.write("a.txt", "base\n");
    let batch = fx.r.open_batch();
    fx.r.write("a.txt", "result\n");
    fx.r.settle(&batch);
    let accepted =
        fx.r.accept(&batch, AcceptScope::File, vec![fx.r.shown("a.txt")]);
    assert!(matches!(
        accepted,
        durio_protocol::app::AcceptOutcome::Accepted { .. }
    ));
    let at = captured_at(&fx, &batch);
    let restored = fx.whole(&batch, ConflictChoice::HoldBatch).await;
    fx.r.user_saves("a.txt", "result\n");
    place_recorded_writes_at(&fx, &restored, at, Some(at + 1));
    fx.r.store.lock().unwrap().inject_failure_for_test(&format!(
        "UPDATE change_acceptance SET accepted_at = {at} WHERE batch_id = '{batch}';"
    ));

    let file = fx.r.file("a.txt");
    assert_eq!(file.current, read("result\n"));
    let ReviewState::Pending {
        superseded: Some(acceptance),
    } = file.review
    else {
        panic!(
            "the acceptance at restore time remains history: {:?}",
            file.review
        );
    };
    assert_eq!(acceptance.accepted_at, at);
    assert_eq!(
        fx.r.acceptance_rows(),
        1,
        "the old decision is retained as history"
    );
}

/// 非 Git 目录：修改（含权限位）、删除、重命名、新建、删除目录、新建目录与链接改向的批次，整批恢复后每一项都
/// 回到基线的内容、权限、修改时间与链接目标；批次之外的内容（之后才有的文件、按规则排除的依赖目录）保持不动；
/// 批次、检查点与接受记录都还在。
#[tokio::test]
async fn rejecting_a_whole_batch_restores_its_baseline_exactly_and_leaves_everything_else() {
    let fx = fx().await;
    let ws = fx.r.ws.clone();
    fx.r.write("edit.txt", "v1\n");
    std::fs::set_permissions(ws.join("edit.txt"), std::fs::Permissions::from_mode(0o755)).unwrap();
    set_mtime(&ws.join("edit.txt"), 1_700_000_000);
    let baseline_mtime = mtime_ns(&ws.join("edit.txt"));
    fx.r.write("gone.txt", "gone\n");
    fx.r.write("old.txt", "moved\n");
    fx.r.write("docs/a.md", "doc\n");
    std::os::unix::fs::symlink("edit.txt", ws.join("link")).unwrap();
    assert!(!git_dir_exists(&ws));
    let batch = fx.r.open_batch();
    fx.r.write("edit.txt", "v2\n");
    std::fs::set_permissions(ws.join("edit.txt"), std::fs::Permissions::from_mode(0o644)).unwrap();
    std::fs::remove_file(ws.join("gone.txt")).unwrap();
    std::fs::rename(ws.join("old.txt"), ws.join("new.txt")).unwrap();
    fx.r.write("made.txt", "made\n");
    std::fs::remove_dir_all(ws.join("docs")).unwrap();
    fx.r.write("newdir/x.txt", "x\n");
    std::fs::remove_file(ws.join("link")).unwrap();
    std::os::unix::fs::symlink("made.txt", ws.join("link")).unwrap();
    fx.r.write("node_modules/pkg/index.js", "dep\n");
    fx.r.settle(&batch);
    let accepted =
        fx.r.accept(&batch, AcceptScope::File, vec![fx.r.shown("edit.txt")]);
    assert!(matches!(
        accepted,
        durio_protocol::app::AcceptOutcome::Accepted { .. }
    ));
    fx.r.write("later.txt", "made after the batch\n");
    let changes_before = fx.r.files();

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;

    assert_eq!(record.state, RestoreState::Restored, "{record:?}");
    assert!(
        record
            .items
            .iter()
            .all(|i| i.outcome == Some(RestoreItemOutcome::Restored { replaced: false })),
        "{:?}",
        outcomes(&record)
    );
    assert_eq!(fx.bytes("edit.txt").as_deref(), Some(&b"v1\n"[..]));
    assert_eq!(fx.mode("edit.txt"), 0o755, "the permission bits come back");
    assert_eq!(
        mtime_ns(&ws.join("edit.txt")),
        baseline_mtime,
        "the modification time comes back"
    );
    assert_eq!(fx.bytes("gone.txt").as_deref(), Some(&b"gone\n"[..]));
    assert_eq!(fx.bytes("old.txt").as_deref(), Some(&b"moved\n"[..]));
    assert!(!fx.exists("new.txt"), "the rename is undone");
    assert!(!fx.exists("made.txt"));
    assert_eq!(fx.bytes("docs/a.md").as_deref(), Some(&b"doc\n"[..]));
    assert!(
        !fx.exists("newdir"),
        "the new directory and what was made in it are gone"
    );
    assert_eq!(
        std::fs::read_link(ws.join("link")).unwrap(),
        Path::new("edit.txt")
    );
    assert_eq!(
        fx.bytes("later.txt").as_deref(),
        Some(&b"made after the batch\n"[..]),
        "not a whole-directory rollback"
    );
    assert!(
        fx.exists("node_modules/pkg/index.js"),
        "excluded content is left alone"
    );
    assert!(
        !git_dir_exists(&ws),
        "no Git is set up for a checkpoint restore"
    );

    assert_eq!(
        fx.r.acceptance_rows(),
        1,
        "acceptances are history, not removed"
    );
    let after = fx.r.files();
    assert_eq!(
        after
            .iter()
            .map(|f| (&f.path, &f.change, &f.baseline, &f.result))
            .collect::<Vec<_>>(),
        changes_before
            .iter()
            .map(|f| (&f.path, &f.change, &f.baseline, &f.result))
            .collect::<Vec<_>>(),
        "the batch keeps its changes and versions"
    );
    let edit = fx.r.file("edit.txt");
    assert_eq!(edit.current, read("v1\n"));
    assert_eq!(
        edit.sources,
        [ChangeSource::Restored],
        "the restore is a known writer"
    );
    assert!(
        matches!(
            edit.review,
            ReviewState::Pending {
                superseded: Some(_)
            }
        ),
        "the restored version is not the accepted one: {:?}",
        edit.review
    );
    assert_eq!(
        fx.r.file("new.txt").sources,
        [ChangeSource::Restored],
        "the rename's new path is gone because of the restore"
    );
    assert_eq!(record.batch_id, batch);
    assert_eq!(
        fx.records(),
        [record],
        "the restore reads back as it was reported"
    );
}

fn git_dir_exists(ws: &Path) -> bool {
    ws.join(".git").exists()
}

/// 一项在批次结果之后又被改动：默认整批暂缓，什么都不写；用户明确选择只恢复无冲突项时，其余项恢复，冲突项
/// 保留用户的内容，结果是部分恢复而不是整批成功。
#[tokio::test]
async fn one_later_change_holds_the_whole_batch_until_the_user_restores_only_the_clean_items() {
    let fx = fx().await;
    fx.r.write("a.txt", "a1\n");
    fx.r.write("b.txt", "b1\n");
    let batch = fx.r.open_batch();
    fx.r.write("a.txt", "a2\n");
    fx.r.write("b.txt", "b2\n");
    fx.r.settle(&batch);
    fx.r.write("b.txt", "b2 and mine\n");

    let held = fx.whole(&batch, ConflictChoice::HoldBatch).await;

    assert_eq!(held.state, RestoreState::Held);
    assert_eq!(
        conflict_of(&held, "b.txt"),
        RestoreConflict::ChangedSince {
            now: read("b2 and mine\n")
        }
    );
    assert!(matches!(
        outcome_of(&held, "a.txt"),
        RestoreItemOutcome::Untouched { .. }
    ));
    assert_eq!(
        fx.bytes("a.txt").as_deref(),
        Some(&b"a2\n"[..]),
        "nothing is written"
    );
    assert_eq!(fx.bytes("b.txt").as_deref(), Some(&b"b2 and mine\n"[..]));

    let partial = fx.whole(&batch, ConflictChoice::CleanOnly).await;

    assert_eq!(
        partial.state,
        RestoreState::Partial,
        "a partial restore is not a batch restore"
    );
    assert_eq!(
        outcome_of(&partial, "a.txt"),
        RestoreItemOutcome::Restored { replaced: false }
    );
    assert!(matches!(
        conflict_of(&partial, "b.txt"),
        RestoreConflict::ChangedSince { .. }
    ));
    assert_eq!(fx.bytes("a.txt").as_deref(), Some(&b"a1\n"[..]));
    assert_eq!(
        fx.bytes("b.txt").as_deref(),
        Some(&b"b2 and mine\n"[..]),
        "the user's edit stays"
    );
    assert_eq!(
        fx.records().iter().map(|r| r.state).collect::<Vec<_>>(),
        [RestoreState::Held, RestoreState::Partial]
    );
}

/// 之后在同名路径上出现的对象：删除的文件原处又有了新文件、新建的文件被改写、重命名的原路径被占用——都不覆盖、
/// 不删除，逐项报告冲突。
#[tokio::test]
async fn a_later_object_at_the_same_name_is_neither_overwritten_nor_deleted() {
    let fx = fx().await;
    let ws = fx.r.ws.clone();
    fx.r.write("gone.txt", "gone\n");
    fx.r.write("old.txt", "moved\n");
    let batch = fx.r.open_batch();
    std::fs::remove_file(ws.join("gone.txt")).unwrap();
    fx.r.write("made.txt", "made\n");
    std::fs::rename(ws.join("old.txt"), ws.join("new.txt")).unwrap();
    fx.r.settle(&batch);
    fx.r.write("gone.txt", "a new file with the old name\n");
    fx.r.write("made.txt", "rewritten later\n");
    fx.r.write("old.txt", "someone took the old name\n");

    let record = fx.whole(&batch, ConflictChoice::CleanOnly).await;

    assert_eq!(record.state, RestoreState::NothingRestored);
    assert_eq!(
        conflict_of(&record, "gone.txt"),
        RestoreConflict::ChangedSince {
            now: read("a new file with the old name\n")
        }
    );
    assert_eq!(
        conflict_of(&record, "made.txt"),
        RestoreConflict::ChangedSince {
            now: read("rewritten later\n")
        }
    );
    assert_eq!(
        conflict_of(&record, "new.txt"),
        RestoreConflict::Occupied {
            path: "old.txt".into(),
            now: read("someone took the old name\n")
        }
    );
    assert_eq!(
        fx.bytes("gone.txt").as_deref(),
        Some(&b"a new file with the old name\n"[..])
    );
    assert_eq!(
        fx.bytes("made.txt").as_deref(),
        Some(&b"rewritten later\n"[..])
    );
    assert_eq!(
        fx.bytes("old.txt").as_deref(),
        Some(&b"someone took the old name\n"[..])
    );
    assert_eq!(fx.bytes("new.txt").as_deref(), Some(&b"moved\n"[..]));
}

#[tokio::test]
async fn workspace_boundary_restore_leaves_a_replacement_root_intact() {
    for symlink in [true, false] {
        let fx = fx().await;
        let batch = fx.r.open_batch();
        fx.r.write("made.txt", "same bytes\n");
        fx.r.settle(&batch);
        fs::write(fx.r.outside.join("made.txt"), "same bytes\n").unwrap();
        let displaced = fx.r.replace_workspace_root(symlink);

        let record = fx.whole(&batch, ConflictChoice::CleanOnly).await;

        assert_eq!(
            fs::read(fx.r.ws.join("made.txt")).ok().as_deref(),
            Some(&b"same bytes\n"[..]),
            "a rejection against the old batch must leave the replacement Workspace root intact"
        );
        assert!(displaced.join("made.txt").is_file());
        assert!(matches!(
            conflict_of(&record, "made.txt"),
            RestoreConflict::ChangedSince {
                now: DiskObject::Unreadable { .. }
            }
        ));
    }
}

#[tokio::test]
async fn workspace_boundary_restore_checks_the_root_again_after_preflight() {
    let fx = fx().await;
    let batch = fx.r.open_batch();
    fx.r.write("made.txt", "same bytes\n");
    fx.r.settle(&batch);
    fs::write(fx.r.outside.join("made.txt"), "same bytes\n").unwrap();
    let ws = fx.r.ws.clone();
    let outside = fx.r.outside.clone();
    let _ = fx.restore.before_write.set(Box::new(move |_| {
        fs::rename(&ws, ws.with_file_name("displaced-ws")).unwrap();
        std::os::unix::fs::symlink(&outside, &ws).unwrap();
    }));

    let record = fx.whole(&batch, ConflictChoice::CleanOnly).await;

    assert_eq!(
        fs::read(fx.r.outside.join("made.txt")).ok().as_deref(),
        Some(&b"same bytes\n"[..]),
        "a Workspace root switched after preflight cannot be the target of a delete"
    );
    assert!(
        fx.r.ws
            .with_file_name("displaced-ws")
            .join("made.txt")
            .is_file()
    );
    assert!(matches!(
        conflict_of(&record, "made.txt"),
        RestoreConflict::ChangedSince {
            now: DiskObject::Unreadable { .. }
        }
    ));
}

#[tokio::test]
async fn workspace_boundary_restore_does_not_remove_equal_replacement_objects() {
    let fx = fx().await;
    let batch = fx.r.open_batch();
    fx.r.write("equal.txt", "same bytes\n");
    fx.r.write("clean.txt", "eligible for cleanup\n");
    fs::create_dir(fx.r.ws.join("empty")).unwrap();
    std::os::unix::fs::symlink("clean.txt", fx.r.ws.join("link")).unwrap();
    fx.r.settle(&batch);
    for path in ["equal.txt", "empty", "link"] {
        fs::rename(fx.r.ws.join(path), fx.r.outside.join(path)).unwrap();
    }
    fx.r.write("equal.txt", "same bytes\n");
    fs::create_dir(fx.r.ws.join("empty")).unwrap();
    std::os::unix::fs::symlink("clean.txt", fx.r.ws.join("link")).unwrap();

    let record = fx.whole(&batch, ConflictChoice::CleanOnly).await;

    assert!(
        ["equal.txt", "empty", "link"]
            .into_iter()
            .all(|path| fx.exists(path)),
        "equal content and type cannot authorize deletion of a different object: {record:?}"
    );
    assert_eq!(fx.bytes("equal.txt").as_deref(), Some(&b"same bytes\n"[..]));
    assert_eq!(fs::read_dir(fx.r.ws.join("empty")).unwrap().count(), 0);
    assert_eq!(
        fs::read_link(fx.r.ws.join("link")).unwrap(),
        Path::new("clean.txt")
    );
    for path in ["equal.txt", "empty", "link"] {
        assert_eq!(conflict_of(&record, path), RestoreConflict::Replaced);
    }
    assert!(!fx.exists("clean.txt"));
    assert_eq!(
        outcome_of(&record, "clean.txt"),
        RestoreItemOutcome::Restored { replaced: false }
    );
}

#[tokio::test]
async fn workspace_boundary_restore_rechecks_equal_content_at_the_write_boundary() {
    let fx = fx().await;
    let batch = fx.r.open_batch();
    fx.r.write("made.txt", "same bytes\n");
    fx.r.settle(&batch);
    let file = fx.r.ws.join("made.txt");
    let displaced = fx.r.outside.join("made.txt");
    let _ = fx.restore.before_write.set(Box::new(move |_| {
        fs::rename(&file, &displaced).unwrap();
        fs::write(&file, "same bytes\n").unwrap();
    }));

    let record = fx.whole(&batch, ConflictChoice::CleanOnly).await;

    assert_eq!(
        fx.bytes("made.txt").as_deref(),
        Some(&b"same bytes\n"[..]),
        "a same-content replacement after preflight must survive"
    );
    assert_eq!(conflict_of(&record, "made.txt"), RestoreConflict::Replaced);
}

/// 切换分支再切回：文件内容仍是批次结果，只是对象被 checkout 换过。改写普通文件不会丢掉任何内容，照常恢复。
#[tokio::test]
async fn a_file_replaced_with_the_same_content_after_a_branch_round_trip_is_restored() {
    let fx = fx().await;
    fx.r.write("a.txt", "a1\n");
    let batch = fx.r.open_batch();
    fx.r.write("a.txt", "a2\n");
    fx.r.settle(&batch);
    fs::rename(fx.r.ws.join("a.txt"), fx.r.outside.join("a.txt")).unwrap();
    fx.r.write("a.txt", "a2\n");

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;

    assert_eq!(record.state, RestoreState::Restored, "{record:?}");
    assert_eq!(
        outcome_of(&record, "a.txt"),
        RestoreItemOutcome::Restored { replaced: true }
    );
    assert_eq!(fx.bytes("a.txt").as_deref(), Some(&b"a1\n"[..]));
}

/// 符号链接被换成目标相同的另一个链接：不是普通文件，仍暂缓；原因是对象被替换，而不是读取失败。
#[tokio::test]
async fn a_link_replaced_with_the_same_target_is_held_as_replaced() {
    let fx = fx().await;
    let link = fx.r.ws.join("link");
    std::os::unix::fs::symlink("a1", &link).unwrap();
    let batch = fx.r.open_batch();
    fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink("a2", &link).unwrap();
    fx.r.settle(&batch);
    fs::rename(&link, fx.r.outside.join("link")).unwrap();
    std::os::unix::fs::symlink("a2", &link).unwrap();

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;

    assert_eq!(record.state, RestoreState::Held);
    assert_eq!(conflict_of(&record, "link"), RestoreConflict::Replaced);
    assert_eq!(fs::read_link(&link).unwrap(), Path::new("a2"));
}

#[tokio::test]
async fn a_legacy_result_is_reviewable_but_cannot_authorize_removing_an_existing_object() {
    let fx = fx().await;
    fx.r.write("gone.txt", "historical contents\n");
    let batch = fx.r.open_batch();
    fs::remove_file(fx.r.ws.join("gone.txt")).unwrap();
    fx.r.write("made.txt", "batch contents\n");
    fx.r.settle(&batch);
    fx.r.store
        .lock()
        .unwrap()
        .inject_failure_for_test("UPDATE checkpoint_entry SET object_identity = NULL");
    let diff = fx.r.review.diff(&batch, "gone.txt").unwrap();
    assert!(
        matches!(diff.baseline, durio_protocol::app::DiffSide::Text { text, .. } if text == "historical contents\n")
    );

    let record = fx.whole(&batch, ConflictChoice::CleanOnly).await;

    assert!(matches!(
        conflict_of(&record, "made.txt"),
        RestoreConflict::Unconfirmed { .. }
    ));
    assert_eq!(
        fx.bytes("made.txt").as_deref(),
        Some(&b"batch contents\n"[..])
    );
    assert_eq!(
        outcome_of(&record, "gone.txt"),
        RestoreItemOutcome::Restored { replaced: false }
    );
    assert_eq!(
        fx.bytes("gone.txt").as_deref(),
        Some(&b"historical contents\n"[..])
    );
}

#[tokio::test]
async fn workspace_boundary_clean_only_skips_children_of_an_unwritable_link() {
    let fx = fx().await;
    let locked = fx.r.ws.join("locked");
    let sub = locked.join("sub");
    let guard = fx.r.outside.join("file.txt");
    fs::write(&guard, "outside guard\n").unwrap();
    fx.r.write("locked/sub/file.txt", "historical child\n");
    let batch = fx.r.open_batch();
    fs::remove_dir_all(&sub).unwrap();
    std::os::unix::fs::symlink(&fx.r.outside, &sub).unwrap();
    fx.r.write("clean.txt", "remove me\n");
    fx.r.settle(&batch);
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();

    let record = fx.whole(&batch, ConflictChoice::CleanOnly).await;
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();

    assert_eq!(
        fs::read_to_string(guard).unwrap(),
        "outside guard\n",
        "CleanOnly must never write through the unrecovered parent's symlink"
    );
    assert_eq!(fs::read_link(&sub).unwrap(), fx.r.outside);
    assert_eq!(
        conflict_of(&record, "locked/sub"),
        RestoreConflict::NotWritable {
            path: "locked".into()
        }
    );
    assert_eq!(
        conflict_of(&record, "locked/sub/file.txt"),
        RestoreConflict::ParentMissing {
            path: "locked/sub".into()
        }
    );
    assert_eq!(
        outcome_of(&record, "clean.txt"),
        RestoreItemOutcome::Restored { replaced: false }
    );
    assert!(!fx.exists("clean.txt"));
}

#[tokio::test]
async fn workspace_boundary_clean_only_rechecks_a_parent_changed_after_preflight() {
    let fx = fx().await;
    let parent = fx.r.ws.join("parent");
    let guard = fx.r.outside.join("file.txt");
    fs::write(&guard, "outside guard\n").unwrap();
    fx.r.write("parent/file.txt", "historical child\n");
    let batch = fx.r.open_batch();
    fs::remove_dir_all(&parent).unwrap();
    fx.r.settle(&batch);
    let outside = fx.r.outside.clone();
    let _ = fx.restore.before_write.set(Box::new(move |path| {
        if path == "parent/file.txt" {
            fs::rename(&parent, parent.with_file_name("displaced-parent")).unwrap();
            std::os::unix::fs::symlink(&outside, &parent).unwrap();
        }
    }));

    let record = fx.whole(&batch, ConflictChoice::CleanOnly).await;

    assert_eq!(
        fs::read_to_string(guard).unwrap(),
        "outside guard\n",
        "a previously restored parent cannot authorize writes through a later symlink"
    );
    assert!(!fx.exists("displaced-parent/file.txt"));
    assert_eq!(
        outcome_of(&record, "parent"),
        RestoreItemOutcome::Restored { replaced: false }
    );
    assert_eq!(
        conflict_of(&record, "parent/file.txt"),
        RestoreConflict::ParentMissing {
            path: "parent".into()
        }
    );
}

#[tokio::test]
async fn workspace_boundary_restore_does_not_use_a_new_parent_at_the_old_path() {
    let fx = fx().await;
    fx.r.write("parent/file.txt", "historical child\n");
    let batch = fx.r.open_batch();
    fs::remove_file(fx.r.ws.join("parent/file.txt")).unwrap();
    fx.r.settle(&batch);
    let parent = fx.r.ws.join("parent");
    let old = fx.r.outside.join("parent");
    let _ = fx.restore.before_write.set(Box::new(move |_| {
        fs::rename(&parent, &old).unwrap();
        fs::create_dir(&parent).unwrap();
    }));

    let record = fx.whole(&batch, ConflictChoice::CleanOnly).await;

    assert!(
        !fx.exists("parent/file.txt"),
        "an absent result does not authorize writing into a replacement parent"
    );
    assert!(matches!(
        outcome_of(&record, "parent/file.txt"),
        RestoreItemOutcome::Conflict { .. }
    ));
}

#[tokio::test]
async fn clean_only_requires_the_planned_parent_to_have_restored_successfully() {
    let fx = fx().await;
    let parent = fx.r.ws.join("parent");
    fx.r.write("parent/file.txt", "historical child\n");
    let batch = fx.r.open_batch();
    fs::remove_dir_all(&parent).unwrap();
    fx.r.settle(&batch);
    let _ = fx.restore.before_write.set(Box::new(move |path| {
        if path == "parent" {
            fs::create_dir(&parent).unwrap();
        }
    }));

    let record = fx.whole(&batch, ConflictChoice::CleanOnly).await;

    assert!(!fx.exists("parent/file.txt"));
    assert!(matches!(
        conflict_of(&record, "parent"),
        RestoreConflict::ChangedSince { .. }
    ));
    assert_eq!(
        conflict_of(&record, "parent/file.txt"),
        RestoreConflict::ParentMissing {
            path: "parent".into()
        }
    );
}

#[tokio::test]
async fn clean_only_does_not_use_a_replacement_for_a_parent_in_conflict_at_preflight() {
    let fx = fx().await;
    let parent = fx.r.ws.join("parent");
    fx.r.write("parent/file.txt", "historical child\n");
    let batch = fx.r.open_batch();
    fs::remove_dir_all(&parent).unwrap();
    fx.r.settle(&batch);
    fs::create_dir(&parent).unwrap();

    let record = fx.whole(&batch, ConflictChoice::CleanOnly).await;

    assert!(
        !fx.exists("parent/file.txt"),
        "the child cannot be written into a later directory when its selected parent conflicted"
    );
    assert!(matches!(
        conflict_of(&record, "parent"),
        RestoreConflict::ChangedSince { .. }
    ));
    assert_eq!(
        conflict_of(&record, "parent/file.txt"),
        RestoreConflict::ParentMissing {
            path: "parent".into()
        }
    );
}

#[tokio::test]
async fn workspace_boundary_keeps_reachable_paths_with_search_only_ancestors() {
    let fx = fx().await;
    let path = "src/file.txt";
    let projects = fx.r.ws.parent().unwrap();
    let src = fx.r.ws.join("src");
    fx.r.write(path, "baseline text\n");
    let batch = fx.r.open_batch();
    fx.r.write(path, "batch text\n");

    let projects_mode = fs::metadata(projects).unwrap().permissions();
    let src_mode = fs::metadata(&src).unwrap().permissions();
    fs::set_permissions(projects, fs::Permissions::from_mode(0o111)).unwrap();
    fx.r.settle(&batch);
    let recorded =
        fx.r.files()
            .into_iter()
            .find(|file| file.path == path)
            .and_then(|file| file.result);
    fs::set_permissions(&src, fs::Permissions::from_mode(0o300)).unwrap();
    let diff = fx.r.review.diff(&batch, path);
    let restored = fx
        .restore
        .restore(&request(
            &batch,
            AcceptScope::File,
            &[path],
            ConflictChoice::HoldBatch,
        ))
        .await;
    fs::set_permissions(projects, projects_mode).unwrap();
    fs::set_permissions(&src, src_mode).unwrap();

    assert_eq!(
        recorded,
        Some(file_version("batch text\n")),
        "result capture must work through search-only Workspace ancestors"
    );
    assert!(matches!(diff.unwrap().current,
        durio_protocol::app::DiffSide::Text { text, .. } if text == "batch text\n"));
    assert!(matches!(restored.unwrap(),
        RestoreOutcome::Done { restore } if restore.state == RestoreState::Restored));
    assert_eq!(fx.bytes(path).as_deref(), Some(&b"baseline text\n"[..]));
}

/// 恢复材料缺失（基线内容的 Blob 不在了）：这一项不能准确恢复，默认整批暂缓；逐文件恢复它也只报告冲突。
#[tokio::test]
async fn missing_restore_material_is_a_conflict_not_a_guess() {
    let fx = fx().await;
    fx.r.write("a.txt", "a1 only in the checkpoint\n");
    fx.r.write("b.txt", "b1\n");
    let batch = fx.r.open_batch();
    fx.r.write("a.txt", "a2\n");
    fx.r.write("b.txt", "b2\n");
    fx.r.settle(&batch);
    let blob = crate::review::tests::sha(b"a1 only in the checkpoint\n");
    std::fs::remove_file(fx.r.blobs.path_for_test(&blob)).unwrap();

    let held = fx.whole(&batch, ConflictChoice::HoldBatch).await;
    assert_eq!(held.state, RestoreState::Held);
    assert!(matches!(
        conflict_of(&held, "a.txt"),
        RestoreConflict::MaterialMissing { .. }
    ));
    assert_eq!(fx.bytes("b.txt").as_deref(), Some(&b"b2\n"[..]));

    let one = fx
        .restored(
            &batch,
            AcceptScope::File,
            &["a.txt"],
            ConflictChoice::HoldBatch,
        )
        .await;
    assert_eq!(one.state, RestoreState::Held);
    assert_eq!(
        fx.bytes("a.txt").as_deref(),
        Some(&b"a2\n"[..]),
        "no lossy content stands in"
    );
}

/// 结果没能确认的改动不知道恢复会覆盖什么：冲突。
#[tokio::test]
async fn an_unconfirmed_result_cannot_be_restored() {
    let fx = fx().await;
    fx.r.write("a.txt", "a1\n");
    let batch = fx.r.open_batch();
    fx.r.write("a.txt", "SYNTHETIC_RESTORE_SECRET in the result\n");
    fx.r.settle_with(
        &batch,
        &crate::redact::Redactor::new(["SYNTHETIC_RESTORE_SECRET".to_owned()]),
    );

    let record = fx.whole(&batch, ConflictChoice::CleanOnly).await;

    assert!(matches!(
        conflict_of(&record, "a.txt"),
        RestoreConflict::Unconfirmed { .. }
    ));
    assert!(
        fx.bytes("a.txt")
            .unwrap()
            .starts_with(b"SYNTHETIC_RESTORE_SECRET")
    );
}

/// 写入中途的失败：每一项写入前按此刻的磁盘再核对一次（预检之后的改动是冲突），写入失败而磁盘未变是「未动」；
/// 其余项照常恢复，整体是部分恢复，逐项结局与磁盘一致。
#[tokio::test]
async fn a_failure_part_way_reports_each_item_as_it_really_ended() {
    let fx = fx().await;
    let ws = fx.r.ws.clone();
    fx.r.write("a.txt", "a1\n");
    fx.r.write("locked/b.txt", "b1\n");
    fx.r.write("c.txt", "c1\n");
    let batch = fx.r.open_batch();
    fx.r.write("a.txt", "a2\n");
    fx.r.write("locked/b.txt", "b2\n");
    fx.r.write("c.txt", "c2\n");
    fx.r.settle(&batch);
    let seam_ws = ws.clone();
    let _ = fx
        .restore
        .before_write
        .set(Box::new(move |path: &str| match path {
            "locked/b.txt" => std::fs::set_permissions(
                seam_ws.join("locked"),
                std::fs::Permissions::from_mode(0o555),
            )
            .unwrap(),
            "c.txt" => {
                std::fs::write(seam_ws.join("c.txt"), "c2 changed after the check\n").unwrap()
            }
            _ => {}
        }));

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;
    std::fs::set_permissions(ws.join("locked"), std::fs::Permissions::from_mode(0o755)).unwrap();

    assert_eq!(
        record.state,
        RestoreState::Partial,
        "{:?}",
        outcomes(&record)
    );
    assert_eq!(
        outcome_of(&record, "a.txt"),
        RestoreItemOutcome::Restored { replaced: false }
    );
    assert!(
        matches!(
            outcome_of(&record, "locked/b.txt"),
            RestoreItemOutcome::Failed { .. }
        ),
        "{:?}",
        outcomes(&record)
    );
    assert_eq!(
        conflict_of(&record, "c.txt"),
        RestoreConflict::ChangedSince {
            now: read("c2 changed after the check\n")
        }
    );
    assert_eq!(fx.bytes("a.txt").as_deref(), Some(&b"a1\n"[..]));
    assert_eq!(fx.bytes("locked/b.txt").as_deref(), Some(&b"b2\n"[..]));
    assert_eq!(
        fx.bytes("c.txt").as_deref(),
        Some(&b"c2 changed after the check\n"[..])
    );
    let leftovers: Vec<_> = std::fs::read_dir(&ws)
        .unwrap()
        .chain(std::fs::read_dir(ws.join("locked")).unwrap())
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with(".durio-restore"))
        .collect();
    assert_eq!(
        leftovers,
        Vec::<String>::new(),
        "no temporary file is left behind"
    );
    assert_eq!(fx.records(), [record]);
}

/// 写入者没有收束、另一个受管写入者持有 Workspace，或有命令的进程收束未确认时，不开始恢复：什么都不写、不记录。
#[tokio::test]
async fn a_restore_does_not_start_while_any_writer_still_holds_the_workspace() {
    let fx = fx().await;
    let ws = fx.r.ws.clone();
    fx.r.write("a.txt", "a1\n");
    let open = fx.r.open_batch();
    fx.r.write("a.txt", "a2\n");

    let refused = fx
        .restore(&open, AcceptScope::Batch, &[], ConflictChoice::HoldBatch)
        .await;
    assert_eq!(
        refused,
        RestoreOutcome::Refused {
            reason: RestoreRefusal::NotSettled
        }
    );

    fx.r.settle(&open);
    let lease = fx.writes.acquire(WriteScope::new(&ws, None)).await;
    let refused = fx
        .restore(&open, AcceptScope::Batch, &[], ConflictChoice::HoldBatch)
        .await;
    assert_eq!(
        refused,
        RestoreOutcome::Refused {
            reason: RestoreRefusal::WriterActive
        }
    );
    drop(lease);

    for bad in [
        request(&open, AcceptScope::File, &[], ConflictChoice::HoldBatch),
        request(
            &open,
            AcceptScope::Batch,
            &["a.txt"],
            ConflictChoice::HoldBatch,
        ),
    ] {
        assert_eq!(
            fx.restore.restore(&bad).await.unwrap(),
            RestoreOutcome::Refused {
                reason: RestoreRefusal::InvalidRequest
            }
        );
    }
    assert_eq!(
        fx.restore(
            &open,
            AcceptScope::File,
            &["never.txt"],
            ConflictChoice::HoldBatch
        )
        .await,
        RestoreOutcome::Refused {
            reason: RestoreRefusal::NotInBatch {
                path: "never.txt".into()
            }
        }
    );
    assert_eq!(
        fx.restore(
            "no-such-batch",
            AcceptScope::Batch,
            &[],
            ConflictChoice::HoldBatch
        )
        .await,
        RestoreOutcome::Refused {
            reason: RestoreRefusal::UnknownBatch
        }
    );

    let unsettled =
        crate::review::tests::accept_run(&fx.r.store, &fx.r.workspace_id, "r-unsettled");
    pending_collection(&fx.r.store, &unsettled);
    let refused = fx
        .restore(&open, AcceptScope::Batch, &[], ConflictChoice::HoldBatch)
        .await;
    assert_eq!(
        refused,
        RestoreOutcome::Refused {
            reason: RestoreRefusal::StopPending { run_id: unsettled }
        }
    );
    assert_eq!(fx.bytes("a.txt").as_deref(), Some(&b"a2\n"[..]));
    assert_eq!(fx.records(), []);
}

/// 一条命令的进程组收束未确认（票 59）。
pub(crate) fn pending_collection(store: &Mutex<CoreStore>, run_id: &str) {
    let mut store = store.lock().unwrap();
    store.inject_failure_for_test(&format!(
        "INSERT INTO model_request VALUES ('{run_id}-q1', '{run_id}', 1, 'agent', 1);
         INSERT INTO tool_call_proposal VALUES ('{run_id}', 'call_1', '{run_id}-q1');"
    ));
    let tool = store
        .register_tool_call(&crate::store::NewToolCall {
            run_id,
            provider_call_id: "call_1|fc",
            model_call_id: "call_1",
            tool: "bash",
            command: "sleep 100",
            workspace_root: "/ws",
            executor: "executionSupervisor",
            proposed_by: &format!("{run_id}-q1"),
        })
        .unwrap();
    store.inject_failure_for_test(&format!(
        "UPDATE tool_call SET collection = '{{\"state\":\"pending\",\"running\":[4242],\"detail\":\"synthetic\"}}'
         WHERE id = '{tool}'"
    ));
}

fn draft(fx: &Fx, path: &str, text: &str) {
    let OpenFile::Opened { file } = fx.r.editor.open(path, false).unwrap() else {
        panic!("{path} opens");
    };
    fx.buffers
        .put_draft(&BufferDraft {
            workspace_id: fx.r.workspace_id.clone(),
            path: file.path,
            target: file.target,
            base: file.version,
            encoding: TextEncoding::Utf8,
            eol: LineEnding::Lf,
            text: text.to_owned(),
        })
        .unwrap();
}

async fn asked(fx: &Fx) -> durio_protocol::app::BufferGateRequest {
    for _ in 0..1000 {
        if let Some(BufferGateEvent::Asked { request }) = fx.gate_requests().into_iter().next() {
            return request;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("the UI was never asked");
}

/// 恢复要覆盖有未保存缓冲的文件：写入前经宿主写入门控等用户选择（不超时、不替用户选），只列出有缓冲的目标；
/// 选择「放弃我的修改」后才写入。选择「保存并继续」时，保存出的新内容在写入前被核对为冲突，不被覆盖。
#[tokio::test]
async fn an_unsaved_buffer_on_a_target_is_asked_about_before_anything_is_written() {
    let fx = fx().await;
    fx.r.write("a.txt", "a1\n");
    fx.r.write("b.txt", "b1\n");
    let batch = fx.r.open_batch();
    fx.r.write("a.txt", "a2\n");
    fx.r.write("b.txt", "b2\n");
    fx.r.settle(&batch);
    draft(&fx, "a.txt", "a2 with unsaved typing\n");

    let restore = fx.restore.clone();
    let req = request(&batch, AcceptScope::Batch, &[], ConflictChoice::HoldBatch);
    let running = tokio::spawn(async move { restore.restore(&req).await });
    let gate = asked(&fx).await;
    let target = fx.r.ws.join("a.txt").to_str().unwrap().to_owned();
    assert_eq!(
        gate.files
            .iter()
            .map(|f| f.target.as_str())
            .collect::<Vec<_>>(),
        [target.as_str()],
        "only the target with an unsaved buffer"
    );
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(!running.is_finished(), "the restore waits for the user");
    assert_eq!(
        fx.bytes("a.txt").as_deref(),
        Some(&b"a2\n"[..]),
        "nothing written while asking"
    );
    assert_eq!(fx.bytes("b.txt").as_deref(), Some(&b"b2\n"[..]));

    fx.buffers.drop_draft(&fx.r.workspace_id, &target).unwrap();
    fx.buffers.answer(&gate.id, GateChoice::Discard).unwrap();
    let RestoreOutcome::Done { restore } = running.await.unwrap().unwrap() else {
        panic!("restored");
    };
    assert_eq!(restore.state, RestoreState::Restored);
    assert_eq!(fx.bytes("a.txt").as_deref(), Some(&b"a1\n"[..]));

    // 第二个批次：用户选择保存，保存的内容不被恢复覆盖。
    let again = fx.r.open_batch();
    fx.r.write("a.txt", "a3\n");
    fx.r.settle(&again);
    fx.gates.lock().unwrap().clear();
    draft(&fx, "a.txt", "a3 typed\n");
    let restore = fx.restore.clone();
    let req = request(
        &again,
        AcceptScope::File,
        &["a.txt"],
        ConflictChoice::HoldBatch,
    );
    let running = tokio::spawn(async move { restore.restore(&req).await });
    let gate = asked(&fx).await;
    fx.r.user_saves("a.txt", "a3 typed\n");
    fx.buffers.answer(&gate.id, GateChoice::Save).unwrap();
    let RestoreOutcome::Done { restore } = running.await.unwrap().unwrap() else {
        panic!("checked");
    };
    assert_eq!(restore.state, RestoreState::Held);
    assert_eq!(
        conflict_of(&restore, "a.txt"),
        RestoreConflict::ChangedSince {
            now: read("a3 typed\n")
        }
    );
    assert_eq!(fx.bytes("a.txt").as_deref(), Some(&b"a3 typed\n"[..]));
}

/// 恢复生成新版本：之前对同一内容的接受不被继承（恢复后用户又存回被接受过的内容，也要重新审阅）。
#[tokio::test]
async fn a_restore_makes_earlier_acceptances_history_even_for_the_same_content() {
    let fx = fx().await;
    fx.r.write("a.txt", "v1\n");
    let batch = fx.r.open_batch();
    fx.r.write("a.txt", "v2\n");
    fx.r.settle(&batch);
    fx.r.accept(&batch, AcceptScope::File, vec![fx.r.shown("a.txt")]);
    assert!(matches!(
        fx.r.file("a.txt").review,
        ReviewState::Accepted { .. }
    ));

    let record = fx
        .restored(
            &batch,
            AcceptScope::File,
            &["a.txt"],
            ConflictChoice::HoldBatch,
        )
        .await;
    assert_eq!(record.state, RestoreState::Restored);
    let restored = fx.r.file("a.txt");
    assert_eq!(restored.current, read("v1\n"));
    assert_eq!(restored.sources, [ChangeSource::Restored]);

    fx.r.user_saves("a.txt", "v2\n");

    let again = fx.r.file("a.txt");
    assert_eq!(again.current, read("v2\n"));
    assert!(
        matches!(
            again.review,
            ReviewState::Pending {
                superseded: Some(_)
            }
        ),
        "the acceptance from before the restore does not carry over: {:?}",
        again.review
    );
    assert_eq!(again.sources, [ChangeSource::IncludesYourEdits]);
    let accepted =
        fx.r.accept(&batch, AcceptScope::File, vec![fx.r.shown("a.txt")]);
    assert!(matches!(
        accepted,
        durio_protocol::app::AcceptOutcome::Accepted { .. }
    ));
    assert!(matches!(
        fx.r.file("a.txt").review,
        ReviewState::Accepted { .. }
    ));
}

/// 开始恢复后没有记下结束（进程中断）：读回为中断，没有结局的项效果未知，不补造。
#[tokio::test]
async fn an_interrupted_restore_reads_back_as_interrupted_with_unknown_items() {
    let fx = fx().await;
    fx.r.write("a.txt", "a1\n");
    let batch = fx.r.open_batch();
    fx.r.write("a.txt", "a2\n");
    fx.r.settle(&batch);
    let basis = fx.r.reviews()[0].result.clone().unwrap().checkpoint_id;
    let item = crate::store::NewRestoreItem {
        path: "a.txt".into(),
        change: ChangeKind::Modified,
        target: file_version("a1\n"),
        before: read("a2\n"),
    };
    fx.r.store
        .lock()
        .unwrap()
        .begin_restore(
            &batch,
            (AcceptScope::Batch, ConflictChoice::HoldBatch),
            &basis,
            &[item],
        )
        .unwrap();

    let [record] = &fx.records()[..] else {
        panic!("one restore");
    };
    assert_eq!(record.state, RestoreState::Interrupted);
    assert_eq!(record.ended_at, None);
    assert_eq!(outcomes(record), [("a.txt".to_owned(), None)]);
    assert_eq!(record.basis_checkpoint, basis);
}

/// 恢复写到一半磁盘满（ENOSPC）：已写完的项记为已恢复，写入失败而磁盘未变的项记为未动并写明原因，目标名已
/// 空出却没能放回的项记为未知；整次是部分恢复，不说成全部成功，也不自动重放。之后再次发起恢复时走既有的
/// 恢复前检查，不覆盖之后的新内容（票 120，`09:98,139`）。
#[tokio::test]
async fn a_disk_full_restore_reports_each_item_and_is_not_replayed() {
    let fx = fx().await;
    let ws = fx.r.ws.clone();
    fx.r.write("a.txt", "a1\n");
    fx.r.write("b.txt", "b1\n");
    fx.r.write("c", "c1\n");
    let batch = fx.r.open_batch();
    fx.r.write("a.txt", "a2\n");
    fx.r.write("b.txt", "b2\n");
    fs::remove_file(ws.join("c")).unwrap();
    fs::create_dir(ws.join("c")).unwrap();
    fx.r.settle(&batch);
    let disk_full = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let full = disk_full.clone();
    let _ = fx.restore.before_write.set(Box::new(move |path| {
        let step = match path {
            _ if !full.load(std::sync::atomic::Ordering::SeqCst) => return,
            "b.txt" => WriteStep::Stage,
            "c" => WriteStep::Publish,
            _ => return,
        };
        WRITE_FAULT.with(|fault| fault.set(Some((step, rustix::io::Errno::NOSPC))));
    }));

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;

    assert_eq!(
        record.state,
        RestoreState::Partial,
        "{:?}",
        outcomes(&record)
    );
    assert_eq!(
        outcome_of(&record, "a.txt"),
        RestoreItemOutcome::Restored { replaced: false }
    );
    let RestoreItemOutcome::Failed { detail } = outcome_of(&record, "b.txt") else {
        panic!(
            "the failed write left b.txt as it was: {:?}",
            outcomes(&record)
        );
    };
    assert!(detail.contains("No space left on device"), "{detail}");
    assert!(
        matches!(outcome_of(&record, "c"), RestoreItemOutcome::Unknown { .. }),
        "{:?}",
        outcomes(&record)
    );
    assert_eq!(fx.bytes("a.txt").as_deref(), Some(&b"a1\n"[..]));
    assert_eq!(fx.bytes("b.txt").as_deref(), Some(&b"b2\n"[..]));
    assert!(
        !fx.exists("c"),
        "the directory was removed, the file not put back"
    );
    let staged: Vec<_> = fs::read_dir(&ws)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with(".durio-restore-"))
        .collect();
    assert!(staged.is_empty(), "no staged leftovers: {staged:?}");
    assert_eq!(fx.records().len(), 1, "nothing replays the restore");

    disk_full.store(false, std::sync::atomic::Ordering::SeqCst);
    fx.r.write("b.txt", "user b3\n");
    let again = fx
        .restored(
            &batch,
            AcceptScope::File,
            &["b.txt"],
            ConflictChoice::HoldBatch,
        )
        .await;

    assert_eq!(again.state, RestoreState::Held, "{:?}", outcomes(&again));
    assert!(
        matches!(
            outcome_of(&again, "b.txt"),
            RestoreItemOutcome::Conflict { .. }
        ),
        "{:?}",
        outcomes(&again)
    );
    assert_eq!(fx.bytes("b.txt").as_deref(), Some(&b"user b3\n"[..]));
    assert_eq!(fx.bytes("a.txt").as_deref(), Some(&b"a1\n"[..]));
    assert_eq!(fx.records().len(), 2);
}

/// 恢复之后同一 Task 的下一个 Turn：交给 Provider 的消息先说明哪些路径已被恢复、之前的认识已过时；没有恢复时不加。
#[tokio::test]
async fn the_next_turn_after_a_restore_tells_the_provider_what_was_restored() {
    let fx = fx().await;
    let task =
        fx.r.store
            .lock()
            .unwrap()
            .run_detail(&fx.r.run_id)
            .unwrap()
            .unwrap()
            .run
            .task_id;
    assert_eq!(provider_notice(&fx.r.store, Some(&task)).unwrap(), None);
    fx.r.write("a.txt", "a1\n");
    let batch = fx.r.open_batch();
    fx.r.write("a.txt", "a2\n");
    fx.r.write("made.txt", "made\n");
    fx.r.settle(&batch);
    fx.whole(&batch, ConflictChoice::HoldBatch).await;

    let notice = provider_notice(&fx.r.store, Some(&task))
        .unwrap()
        .expect("a notice");
    for needle in ["a.txt", "made.txt", "restored", "read"] {
        assert!(notice.contains(needle), "{needle} in {notice}");
    }
    assert_eq!(
        provider_notice(&fx.r.store, None).unwrap(),
        None,
        "a new Task has no earlier context"
    );
}

/// 重命名的恢复写回原路径之后、删除新路径之前失败：磁盘既不是恢复前也不是基线，如实报告为未知，不说成已恢复或
/// 未动；原路径上写回的内容保留，记录与磁盘一致。
#[tokio::test]
async fn a_rename_restore_that_fails_half_way_is_reported_as_unknown() {
    let fx = fx().await;
    let ws = fx.r.ws.clone();
    fx.r.write("old.txt", "moved\n");
    std::fs::create_dir(ws.join("sub")).unwrap();
    let batch = fx.r.open_batch();
    std::fs::rename(ws.join("old.txt"), ws.join("sub/new.txt")).unwrap();
    fx.r.settle(&batch);
    assert!(matches!(
        fx.r.file("sub/new.txt").change,
        ChangeKind::Renamed { .. }
    ));
    let seam_ws = ws.clone();
    let _ = fx.restore.before_write.set(Box::new(move |_: &str| {
        std::fs::set_permissions(seam_ws.join("sub"), std::fs::Permissions::from_mode(0o555))
            .unwrap()
    }));

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;
    std::fs::set_permissions(ws.join("sub"), std::fs::Permissions::from_mode(0o755)).unwrap();

    assert_eq!(record.state, RestoreState::NothingRestored);
    assert!(
        matches!(
            outcome_of(&record, "sub/new.txt"),
            RestoreItemOutcome::Unknown { .. }
        ),
        "{:?}",
        outcomes(&record)
    );
    assert_eq!(fx.bytes("old.txt").as_deref(), Some(&b"moved\n"[..]));
    assert_eq!(fx.bytes("sub/new.txt").as_deref(), Some(&b"moved\n"[..]));
}

/// 实机核对用：在 `DURIO_SEED_DATA`（应用数据区，当前 Workspace 已由票 50 的种子登记为 `DURIO_SEED_WORKSPACE`）
/// 按宿主建立批次的顺序（受理 Run、登记批次、捕获基线、改动、收束、记下结果）留下一个已收束的批次，供在真实
/// 应用中拒绝／恢复。批次不是经真实 shell Run 产生的（那条路径由票 62 的原生走查证明）。
#[tokio::test]
#[ignore = "实机核对前手动运行，见票 63 交付 README"]
async fn seed_a_settled_batch_for_a_desktop_check() {
    use crate::data_area::AppDataArea;
    let data = std::path::PathBuf::from(std::env::var("DURIO_SEED_DATA").expect("DURIO_SEED_DATA"));
    let ws = std::path::PathBuf::from(
        std::env::var("DURIO_SEED_WORKSPACE").expect("DURIO_SEED_WORKSPACE"),
    )
    .canonicalize()
    .unwrap();
    let area = Arc::new(AppDataArea::acquire(&data).unwrap());
    let store = Arc::new(Mutex::new(CoreStore::open(area.clone()).unwrap().0));
    let blobs = BlobStore::new(area.clone());
    let workspace_id = store
        .lock()
        .unwrap()
        .current_workspace()
        .unwrap()
        .unwrap()
        .0
        .id;
    let write = |rel: &str, text: &str| std::fs::write(ws.join(rel), text).unwrap();
    write("edit.txt", "line 1\nline 2\nline 3\n");
    write("gone.txt", "this file will be deleted\n");
    write("old.txt", "this file will be renamed\n");
    write("made.txt", "placeholder\n");
    std::fs::remove_file(ws.join("made.txt")).unwrap();
    let run =
        crate::review::tests::accept_run(&store, &workspace_id, &uuid::Uuid::now_v7().to_string());
    let redactor = crate::redact::Redactor::default();
    let batch = {
        let mut s = store.lock().unwrap();
        let batch = s.begin_change_batch(&run).unwrap();
        let captured = crate::baseline::capture(&ws, &redactor, &blobs, &|_| {}).unwrap();
        assert!(captured.complete(), "{:?}", captured.gaps);
        s.record_baseline(&batch, ws.to_str().unwrap(), &captured)
            .unwrap();
        batch
    };
    write(
        "edit.txt",
        "line 1\nline 2 changed by the batch\nline 3\nline 4 added\n",
    );
    std::fs::remove_file(ws.join("gone.txt")).unwrap();
    std::fs::rename(ws.join("old.txt"), ws.join("new.txt")).unwrap();
    write("made.txt", "created by the batch\n");
    store.lock().unwrap().release_change_batches(&run).unwrap();
    crate::review::record_result(&store, &blobs, &batch, &redactor).unwrap();
    println!("SEEDED batch {batch} run {run}");
    drop(store);
    area.exit_cleanly().unwrap();
}

/// 写回的顺序：重命名的原路径在一个同批被删除的目录里时，先重建目录再写回原路径（按实际写入的路径排序，而不是
/// 按改动的路径）。
#[tokio::test]
async fn a_rename_out_of_a_deleted_directory_is_restored_after_the_directory() {
    let fx = fx().await;
    let ws = fx.r.ws.clone();
    fx.r.write("zdir/old.txt", "moved out\n");
    let batch = fx.r.open_batch();
    std::fs::rename(ws.join("zdir/old.txt"), ws.join("a-new.txt")).unwrap();
    std::fs::remove_dir(ws.join("zdir")).unwrap();
    fx.r.settle(&batch);
    assert!(matches!(
        fx.r.file("a-new.txt").change,
        ChangeKind::Renamed { .. }
    ));

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;

    assert_eq!(
        record.state,
        RestoreState::Restored,
        "{:?}",
        outcomes(&record)
    );
    assert_eq!(
        fx.bytes("zdir/old.txt").as_deref(),
        Some(&b"moved out\n"[..])
    );
    assert!(!fx.exists("a-new.txt"));
}

/// 父目录在预检前已只读：默认整批暂缓，先排序的可写文件也不能先恢复。
#[tokio::test]
async fn a_read_only_parent_holds_the_whole_batch_before_other_files_are_restored() {
    struct PermissionsOnDrop<'a>(&'a Path, std::fs::Permissions);
    impl Drop for PermissionsOnDrop<'_> {
        fn drop(&mut self) {
            let _ = std::fs::set_permissions(self.0, self.1.clone());
        }
    }

    let fx = fx().await;
    fx.r.write("a.txt", "a baseline\n");
    fx.r.write("locked/b.txt", "b baseline\n");
    let batch = fx.r.open_batch();
    fx.r.write("a.txt", "a result\n");
    fx.r.write("locked/b.txt", "b result\n");
    fx.r.settle(&batch);
    let locked = fx.r.ws.join("locked");
    let _permissions =
        PermissionsOnDrop(&locked, std::fs::metadata(&locked).unwrap().permissions());
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;

    assert_eq!(
        record.state,
        RestoreState::Held,
        "a read-only parent holds every item before any write"
    );
    assert_eq!(
        conflict_of(&record, "locked/b.txt"),
        RestoreConflict::NotWritable {
            path: "locked".into()
        }
    );
    assert_eq!(fx.bytes("a.txt").as_deref(), Some(&b"a result\n"[..]));
    assert_eq!(
        fx.bytes("locked/b.txt").as_deref(),
        Some(&b"b result\n"[..])
    );
    assert_eq!(fx.records()[0].state, RestoreState::Held);
}

/// put/remove 报成功之后、读回之前任一侧被外部修改：不把半边匹配记为已恢复，保留磁盘事实与未知记录。
#[tokio::test]
async fn a_successful_rename_write_is_unknown_when_either_path_changes_before_readback() {
    for (changed, expected_old, expected_new) in [
        ("old.txt", &b"external version\n"[..], None),
        (
            "new.txt",
            &b"baseline\n"[..],
            Some(&b"external version\n"[..]),
        ),
    ] {
        let fx = fx().await;
        fx.r.write("old.txt", "baseline\n");
        let batch = fx.r.open_batch();
        std::fs::rename(fx.r.ws.join("old.txt"), fx.r.ws.join("new.txt")).unwrap();
        fx.r.settle(&batch);
        assert_eq!(
            fx.r.file("new.txt").change,
            ChangeKind::Renamed {
                from: "old.txt".into()
            }
        );
        let ws = fx.r.ws.clone();
        let _ = fx.restore.after_write.set(Box::new(move |path| {
            assert_eq!(path, "new.txt");
            assert!(
                !ws.join("new.txt").exists(),
                "the actual remove completed before the probe"
            );
            assert_eq!(
                std::fs::read(ws.join("old.txt")).unwrap(),
                b"baseline\n",
                "the actual put completed before the probe"
            );
            std::fs::write(ws.join(changed), "external version\n").unwrap();
        }));

        let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;

        assert!(
            matches!(
                outcome_of(&record, "new.txt"),
                RestoreItemOutcome::Unknown { .. }
            ),
            "one matching rename side is not a completed restore: {changed}: {record:?}"
        );
        assert_eq!(fx.bytes("old.txt").as_deref(), Some(expected_old));
        assert_eq!(fx.bytes("new.txt").as_deref(), expected_new);
        let history = fx.records();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].id, record.id);
        assert_eq!(history[0].state, RestoreState::NothingRestored);
        assert!(matches!(
            outcome_of(&history[0], "new.txt"),
            RestoreItemOutcome::Unknown { .. }
        ));
        assert_eq!(
            fx.r.file("new.txt").sources,
            [ChangeSource::AttributionUncertain]
        );
    }
}

#[tokio::test]
async fn restoring_a_real_batch_asks_about_a_new_edit_before_the_first_draft() {
    use crate::test_support::editor_bridge::EditorBridge;

    let fx = fx().await;
    fx.buffers.bind_editor();
    fx.r.write("a.txt", "original\n");
    let batch = fx.r.open_batch();
    fx.r.write("a.txt", "agent change\n");
    fx.r.settle(&batch);
    let OpenFile::Opened { file } = fx.r.editor.open("a.txt", false).unwrap() else {
        panic!("fixture INVALID: the Restore target must open");
    };
    let mut frontend = EditorBridge::start(&fx.r.workspace_id, &file);
    frontend.edit_without_a_draft("JUST_TYPED\n").await;
    assert!(
        fx.buffers
            .recover(&fx.r.workspace_id, &fx.r.editor)
            .unwrap()
            .is_empty()
    );
    let req = request(&batch, AcceptScope::Batch, &[], ConflictChoice::HoldBatch);
    let mut running = Box::pin(fx.restore.restore(&req));
    let (gate, before_choice, outcome) = tokio::select! {
        gate = frontend.drive_gate(&fx.buffers, || fx.gate_requests()) => {
            let before_choice = fx.bytes("a.txt");
            fx.buffers.answer(&gate.id, GateChoice::WriteFirst).unwrap();
            let result = tokio::select! {
                next = frontend.drive_gate(&fx.buffers, || fx.gate_requests()) =>
                    panic!("this exact model already received its choice: {next:?}"),
                result = &mut running => result.unwrap(),
            };
            (Some(gate), before_choice, result)
        },
        result = &mut running => (None, fx.bytes("a.txt"), result.unwrap()),
    };
    frontend.close().await;

    assert!(
        matches!(outcome, RestoreOutcome::Done { restore } if restore.state == RestoreState::Restored),
        "the real Restore completed"
    );
    assert_eq!(fx.bytes("a.txt").as_deref(), Some(&b"original\n"[..]));
    let gate = gate.unwrap_or_else(|| {
        panic!("Restore overwrote an unsaved live buffer without asking: {before_choice:?}")
    });
    assert_eq!(
        gate.files,
        [durio_protocol::app::GateFile {
            target: file.target,
            base: file.version.sha256
        }]
    );
    assert_eq!(before_choice.as_deref(), Some(&b"agent change\n"[..]));
}

#[tokio::test]
async fn restore_does_not_overwrite_an_unsaved_model_owned_by_a_nested_workspace() {
    use crate::test_support::editor_bridge::EditorBridge;
    use crate::workspace::{ProtectedDirs, Workbench};
    use durio_protocol::app::OpenWorkspace;

    let fx = fx().await;
    fx.buffers.bind_editor();
    fx.r.write("nested/a.txt", "original\n");
    let batch = fx.r.open_batch();
    fx.r.write("nested/a.txt", "agent change\n");
    fx.r.settle(&batch);
    let root = fx.r.ws.parent().unwrap().parent().unwrap();
    let workbench = Workbench::new(
        fx.r.store.clone(),
        ProtectedDirs::new(&root.join("home"), &root.join("apps/durio-data")),
    );
    let OpenWorkspace::Opened { view, .. } = workbench
        .open(async { Ok(Some(fx.r.ws.join("nested"))) })
        .await
    else {
        panic!("fixture INVALID: nested Workspace must open");
    };
    assert_ne!(view.workspace.id, fx.r.workspace_id);
    let OpenFile::Opened { file } = fx.r.editor.open("a.txt", false).unwrap() else {
        panic!("fixture INVALID: the same target must open in the nested Workspace");
    };
    assert_eq!(file.target, fx.r.ws.join("nested/a.txt").to_str().unwrap());
    let mut frontend = EditorBridge::start(&view.workspace.id, &file);
    frontend.edit_without_a_draft("NESTED_OWNER_EDIT\n").await;
    let req = request(&batch, AcceptScope::Batch, &[], ConflictChoice::HoldBatch);
    let outcome = tokio::select! {
        result = fx.restore.restore(&req) => result,
        asked = frontend.drive_gate(&fx.buffers, || fx.gate_requests()) =>
            panic!("a foreign-owner buffer is not authorized by this Workspace's choice: {asked:?}"),
    };
    frontend.close().await;

    assert_eq!(
        fx.bytes("nested/a.txt").as_deref(),
        Some(&b"agent change\n"[..]),
        "Restore must refuse to overwrite a dirty buffer owned by a different Workspace at the same real target: {outcome:?}",
    );
    assert!(outcome.is_err_and(|e| e.contains("其他工作目录")));
}

#[tokio::test]
async fn restore_asks_about_a_second_target_edited_during_the_first_choice() {
    use crate::test_support::editor_bridge::EditorBridge;

    let fx = fx().await;
    fx.buffers.bind_editor();
    fx.r.write("a.txt", "original a\n");
    fx.r.write("b.txt", "original b\n");
    let batch = fx.r.open_batch();
    fx.r.write("a.txt", "agent a\n");
    fx.r.write("b.txt", "agent b\n");
    fx.r.settle(&batch);
    draft(&fx, "a.txt", "draft a\n");
    let OpenFile::Opened { file } = fx.r.editor.open("b.txt", false).unwrap() else {
        panic!("fixture INVALID: the second Restore target must open");
    };
    let mut frontend = EditorBridge::start(&fx.r.workspace_id, &file);
    let req = request(&batch, AcceptScope::Batch, &[], ConflictChoice::HoldBatch);
    let mut running = Box::pin(fx.restore.restore(&req));
    let first = tokio::select! {
        gate = frontend.drive_gate(&fx.buffers, || fx.gate_requests()) => gate,
        outcome = &mut running => panic!("fixture INVALID: missing first dirty target: {outcome:?}"),
    };
    assert_eq!(first.files.len(), 1);
    assert_eq!(
        first.files[0].target,
        fx.r.ws.join("a.txt").to_str().unwrap()
    );
    frontend.edit_without_a_draft("typed b\n").await;
    fx.buffers
        .answer(&first.id, GateChoice::WriteFirst)
        .unwrap();

    let second = tokio::select! {
        gate = frontend.drive_gate(&fx.buffers, || fx.gate_requests()) => gate,
        outcome = &mut running => panic!(
            "Restore wrote the second newly edited target without a choice: {outcome:?}; B={:?}",
            fx.bytes("b.txt"),
        ),
    };
    assert_eq!(second.files.len(), 1);
    assert_eq!(second.files[0].target, file.target);
    assert_eq!(fx.bytes("a.txt").as_deref(), Some(b"agent a\n".as_slice()));
    assert_eq!(fx.bytes("b.txt").as_deref(), Some(b"agent b\n".as_slice()));
    fx.buffers
        .answer(&second.id, GateChoice::WriteFirst)
        .unwrap();
    let outcome = tokio::select! {
        gate = frontend.drive_gate(&fx.buffers, || fx.gate_requests()) =>
            panic!("a preserved revision should keep its own WriteFirst choice: {gate:?}"),
        outcome = &mut running => outcome.unwrap(),
    };
    assert!(
        matches!(outcome, RestoreOutcome::Done { restore } if restore.state == RestoreState::Restored)
    );
    assert_eq!(
        fx.bytes("b.txt").as_deref(),
        Some(b"original b\n".as_slice())
    );
    frontend.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_clean_editor_handoff_orders_typing_after_restore_writes() {
    use crate::test_support::editor_bridge::EditorBridge;

    let fx = fx().await;
    fx.buffers.bind_editor();
    fx.r.write("a.txt", "baseline\n");
    let batch = fx.r.open_batch();
    fx.r.write("a.txt", "agent change\n");
    fx.r.settle(&batch);
    let OpenFile::Opened { file } = fx.r.editor.open("a.txt", false).unwrap() else {
        panic!("fixture INVALID: the Restore target must open");
    };
    let (reached, at_write) = tokio::sync::oneshot::channel();
    let (release, proceed) = std::sync::mpsc::channel();
    let seam = Mutex::new(Some((reached, proceed)));
    assert!(
        fx.restore
            .before_write
            .set(Box::new(move |path| {
                assert_eq!(path, "a.txt");
                let (reached, proceed) = seam.lock().unwrap().take().unwrap();
                reached.send(()).unwrap();
                tokio::task::block_in_place(|| proceed.recv_timeout(Duration::from_secs(10)))
                    .expect("fixture INVALID: did not release the real Restore write");
            }))
            .is_ok()
    );

    let mut frontend = EditorBridge::start(&fx.r.workspace_id, &file);
    let restore = fx.restore.clone();
    let req = request(&batch, AcceptScope::Batch, &[], ConflictChoice::HoldBatch);
    let running = tokio::spawn(async move { restore.restore(&req).await });
    let probe = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Some(event) = fx.gate_requests().into_iter().next() {
                return event;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("fixture INVALID: no actual Restore probe");
    frontend.answer_probe(&fx.buffers, &probe).await;
    tokio::time::timeout(Duration::from_secs(5), at_write)
        .await
        .expect("fixture INVALID: no actual Restore write")
        .unwrap();
    let during = frontend.type_text("TYPED_AT_RESTORE\n").await;
    assert_eq!(
        fx.bytes("a.txt").as_deref(),
        Some(b"agent change\n".as_slice())
    );
    release.send(()).unwrap();
    let outcome = running.await.unwrap().unwrap();
    assert!(
        matches!(outcome, RestoreOutcome::Done { restore } if restore.state == RestoreState::Restored)
    );
    assert_eq!(fx.bytes("a.txt").as_deref(), Some(b"baseline\n".as_slice()));
    frontend.edit_without_a_draft("EDIT_AFTER_RESTORE\n").await;
    frontend.close().await;
    assert_eq!(
        during["text"], "agent change\n",
        "Restore allowed typing before the protected write ended"
    );
}

#[tokio::test]
async fn confirming_quit_cancels_a_restore_waiting_for_the_actual_editor_probe() {
    use durio_protocol::app::EditorProbeAnswer;

    let fx = fx().await;
    fx.buffers.bind_editor();
    fx.r.write("a.txt", "original\n");
    let batch = fx.r.open_batch();
    fx.r.write("a.txt", "agent change\n");
    fx.r.settle(&batch);
    let req = request(&batch, AcceptScope::Batch, &[], ConflictChoice::HoldBatch);
    let life = Arc::new(crate::lifecycle::Lifecycle::default());
    let mut restoring = Box::pin(crate::restore_while_open(&life, &fx.restore, &req));
    let probe = tokio::select! {
        result = &mut restoring => panic!("fixture INVALID: the Restore did not wait for the probe: {result:?}"),
        event = async {
            loop {
                if let Some(BufferGateEvent::Probe { request }) = fx.gate_requests().into_iter().next() {
                    break request;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        } => event,
    };

    let id = life.request(Vec::new()).id.unwrap();
    life.begin_stop(&id).unwrap();
    let result = restoring.await;
    life.cancel(&id).unwrap();
    let released = fx
        .buffers
        .answer_probe(
            &probe.id,
            &probe.workspace_id,
            EditorProbeAnswer::Checked { files: vec![] },
        )
        .unwrap();
    assert!(
        released.has_changed().is_err(),
        "the canceled write no longer protects the editor"
    );

    assert!(result.is_err_and(|why| why.contains("退出已确认")));
    assert_eq!(fx.bytes("a.txt").as_deref(), Some(&b"agent change\n"[..]));
    assert!(
        fx.records().is_empty(),
        "the canceled Restore cannot return or record an invented result"
    );
}

mod git_capture;
mod linked_worktree;
mod provenance;

/// 评审修复 P-14：恢复在等用户答复编辑器时，保留规则清理了它的检查点；登记恢复时在同一事务里核对，回「检查点已按
/// 保留规则清理」，一个文件都不写。
#[tokio::test]
async fn a_checkpoint_cleared_while_the_restore_waits_for_the_editor_refuses_before_any_write() {
    let fx = fx().await;
    fx.r.write("a.txt", "a1\n");
    let batch = fx.r.open_batch();
    fx.r.write("a.txt", "a2\n");
    fx.r.settle(&batch);
    fx.r.store
        .lock()
        .unwrap()
        .finish_run(
            &fx.r.run_id,
            &durio_protocol::app::RunStatus::Completed,
            None,
        )
        .unwrap();
    draft(&fx, "a.txt", "a2 with unsaved typing\n");

    let restore = fx.restore.clone();
    let req = request(&batch, AcceptScope::Batch, &[], ConflictChoice::HoldBatch);
    let running = tokio::spawn(async move { restore.restore(&req).await });
    let gate = asked(&fx).await;
    assert!(
        fx.r.store
            .lock()
            .unwrap()
            .clear_batch_checkpoints(&batch, 99)
            .unwrap(),
        "the restore is not registered yet, so the cleanup goes ahead"
    );
    let target = fx.r.ws.join("a.txt").to_str().unwrap().to_owned();
    fx.buffers.drop_draft(&fx.r.workspace_id, &target).unwrap();
    fx.buffers.answer(&gate.id, GateChoice::Discard).unwrap();
    let outcome = running.await.unwrap().unwrap();
    assert_eq!(
        outcome,
        RestoreOutcome::Refused {
            reason: durio_protocol::app::RestoreRefusal::CheckpointCleared
        }
    );
    assert_eq!(
        fx.bytes("a.txt").as_deref(),
        Some(&b"a2\n"[..]),
        "nothing written"
    );
    assert!(
        fx.r.store
            .lock()
            .unwrap()
            .restores(&batch)
            .unwrap()
            .is_empty()
    );
}

/// 评审修复 D-1：这次执行记不下结局、从错误路径退出时当场了结：之后不再算「恢复中」，记录仍是中断、未记下结局的项
/// 效果未知。
#[tokio::test]
async fn a_restore_that_stops_on_an_unrecorded_outcome_is_settled_on_the_way_out() {
    let fx = fx().await;
    fx.r.write("a.txt", "a1\n");
    let batch = fx.r.open_batch();
    fx.r.write("a.txt", "a2\n");
    fx.r.settle(&batch);
    fx.r.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER synthetic_unrecorded BEFORE UPDATE OF outcome ON restore_item
         BEGIN SELECT RAISE(FAIL, 'synthetic disk full'); END;",
    );
    let req = request(&batch, AcceptScope::Batch, &[], ConflictChoice::HoldBatch);
    let failed = fx.restore.restore(&req).await.unwrap_err();
    assert!(failed.contains("恢复结局没能记下"), "{failed}");
    let record =
        fx.r.store
            .lock()
            .unwrap()
            .restores(&batch)
            .unwrap()
            .remove(0);
    assert_eq!(
        (record.ended_at, record.state),
        (None, RestoreState::Interrupted)
    );
    assert!(record.settled_at.is_some(), "{record:?}");
    assert!(record.items.iter().all(|i| i.outcome.is_none()));
}

/// R-H2: 并发清理在 baseline_entry 与内容读取之间删掉条目时，不得因 `.expect(...)` panic；
/// 缺失材料时按 RestoreConflict::MaterialMissing 报告。
#[tokio::test]
async fn a_baseline_entry_removed_between_reads_does_not_panic_and_reports_missing_material() {
    // 场景 A：条目与对应 Blob 一并被并发清理删掉 -> MaterialMissing，不 panic，工作区不动。
    {
        let fx = fx().await;
        fx.r.write("a.txt", "a1\n");
        let batch = fx.r.open_batch();
        fx.r.write("a.txt", "a2\n");
        fx.r.settle(&batch);
        let baseline_id = fx.r.reviews()[0].baseline_id.clone();
        let blob_id = match fx.r.file("a.txt").baseline {
            ObjectVersion::File { sha256, .. } => sha256,
            other => panic!("expected baseline file version: {other:?}"),
        };
        let store = fx.r.store.clone();
        let blob_path = fx.r.blobs.path_for_test(&blob_id);
        let _ = fx
            .restore
            .after_baseline_entry
            .set(Box::new(move |cp, path| {
                if cp == baseline_id && path == "a.txt" {
                    store.lock().unwrap().inject_failure_for_test(&format!(
                    "DELETE FROM checkpoint_entry WHERE checkpoint_id = '{cp}' AND path = '{path}';"
                ));
                    let _ = std::fs::remove_file(&blob_path);
                }
            }));

        let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;
        assert_eq!(record.state, RestoreState::Held);
        assert!(
            matches!(
                conflict_of(&record, "a.txt"),
                RestoreConflict::MaterialMissing { .. }
            ),
            "concurrently removed baseline entry & blob must become MaterialMissing: {record:?}"
        );
        assert_eq!(fx.bytes("a.txt").as_deref(), Some(&b"a2\n"[..]));
    }

    // 场景 B：仅 checkpoint_entry 在两次锁之间被删掉（Blob 仍在）-> 不得 panic，使用已读出的 blob_id 校验。
    {
        let fx = fx().await;
        fx.r.write("a.txt", "a1\n");
        let batch = fx.r.open_batch();
        fx.r.write("a.txt", "a2\n");
        fx.r.settle(&batch);
        let baseline_id = fx.r.reviews()[0].baseline_id.clone();
        let store = fx.r.store.clone();
        let _ = fx
            .restore
            .after_baseline_entry
            .set(Box::new(move |cp, path| {
                if cp == baseline_id && path == "a.txt" {
                    store.lock().unwrap().inject_failure_for_test(&format!(
                    "DELETE FROM checkpoint_entry WHERE checkpoint_id = '{cp}' AND path = '{path}';"
                ));
                }
            }));

        let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;
        assert_eq!(record.state, RestoreState::Restored);
        assert_eq!(fx.bytes("a.txt").as_deref(), Some(&b"a1\n"[..]));
    }
}

/// 票 147 / Q3 裁定与已移除 Workspace 恢复保护：
/// 1) 同目录对象身份 `(root_volume, root_object)` 移动后重新定位：修复旧 `root_path` 连接丢卷身份缺陷，
///    审阅与恢复按新路径继续工作并成功恢复文件；
/// 2) 不同目录对象（拷贝目录）重新定位：`relocation_identity_broken = 1`，仅保留只读审阅，预检与恢复均拒绝写入且说明原因；
/// 3) 已软移除 Workspace：`workspace_removed = true`，预检与恢复均拒绝写入且不改动磁盘。
#[tokio::test]
async fn q3_relocation_same_object_restores_while_different_object_and_removed_workspace_refuse_writes()
 {
    use durio_protocol::app::{DiffSide, RelocateWorkspace};
    use durio_protocol::git::RestoreGitCheck;

    // 1. Same-object move (`mv`) + relocate_workspace -> precheck & restore succeed at the new path!
    {
        let fx = fx().await;
        fx.r.write("edit.txt", "before\n");
        let batch = fx.r.open_batch();
        fx.r.write("edit.txt", "after\n");
        fx.r.settle(&batch);

        let moved = fx.r.ws.with_file_name("ws-moved");
        fs::rename(&fx.r.ws, &moved).unwrap();
        let moved_real = moved.canonicalize().unwrap();

        let RelocateWorkspace::NeedsConfirmation { preview } = fx
            .r
            .workbench
            .preview_relocate_workspace(&fx.r.workspace_id, async { Ok(Some(moved_real.clone())) })
            .await
        else {
            panic!("expected relocation preview for moved workspace");
        };
        assert!(
            preview.same_directory_object,
            "mv within the same APFS volume must preserve directory object identity"
        );
        let RelocateWorkspace::Relocated {
            same_directory_object,
            ..
        } =
            fx.r.workbench
                .confirm_relocate_workspace(&fx.r.workspace_id, &preview.confirmation)
                .await
        else {
            panic!("expected relocation confirmed");
        };
        assert!(same_directory_object);

        let [review] = &fx.r.reviews()[..] else {
            panic!("expected one batch after same-object relocation");
        };
        assert_eq!(review.root_path, moved_real.to_str().unwrap());
        assert_eq!(review.workspace_label, "ws-moved");
        assert!(!review.workspace_removed);
        assert!(!review.relocation_read_only);
        assert_eq!(review.relocation_read_only_reason, None);
        assert!(
            matches!(review.files[0].current, DiskObject::Read { .. }),
            "same-object relocation must resolve relocated path and verify volume/object identity: {:?}",
            review.files[0].current
        );
        assert!(
            fx.r.store
                .lock()
                .unwrap()
                .earliest_restorable_at(&fx.r.workspace_id)
                .unwrap()
                .is_some(),
            "same-object relocation must preserve earliest_restorable watermark"
        );

        assert_eq!(
            fx.restore.precheck(&batch).unwrap(),
            RestoreGitCheck::Unrecorded
        );
        let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;
        assert_eq!(record.state, RestoreState::Restored, "{record:?}");
        assert_eq!(
            fs::read_to_string(moved_real.join("edit.txt")).unwrap(),
            "before\n",
            "restore must write back to the relocated path"
        );
    }

    // 2. Different-object copy + relocate_workspace -> read-only review stays available; precheck & restore refuse writes!
    {
        let fx = fx().await;
        fx.r.write("edit.txt", "before\n");
        let batch = fx.r.open_batch();
        fx.r.write("edit.txt", "after\n");
        fx.r.settle(&batch);
        assert!(
            fx.r.store
                .lock()
                .unwrap()
                .earliest_restorable_at(&fx.r.workspace_id)
                .unwrap()
                .is_some()
        );

        let copied = fx.r.ws.with_file_name("ws-copied");
        fs::create_dir_all(&copied).unwrap();
        fs::write(copied.join("edit.txt"), "after\n").unwrap();
        fs::remove_dir_all(&fx.r.ws).unwrap();
        let copied_real = copied.canonicalize().unwrap();

        let RelocateWorkspace::NeedsConfirmation { preview } = fx
            .r
            .workbench
            .preview_relocate_workspace(&fx.r.workspace_id, async { Ok(Some(copied_real.clone())) })
            .await
        else {
            panic!("expected relocation preview for copied workspace");
        };
        assert!(!preview.same_directory_object);
        let RelocateWorkspace::Relocated {
            same_directory_object,
            ..
        } =
            fx.r.workbench
                .confirm_relocate_workspace(&fx.r.workspace_id, &preview.confirmation)
                .await
        else {
            panic!("expected relocation confirmed");
        };
        assert!(!same_directory_object);
        assert_eq!(
            fx.r.store
                .lock()
                .unwrap()
                .earliest_restorable_at(&fx.r.workspace_id)
                .unwrap(),
            None,
            "Q3 different-object relocation must clear earliest_restorable watermark"
        );

        let [review] = &fx.r.reviews()[..] else {
            panic!("expected one batch after different-object relocation");
        };
        assert!(review.relocation_read_only);
        assert!(
            review
                .relocation_read_only_reason
                .as_deref()
                .is_some_and(|r| r.contains("不同目录对象") && r.contains("只读审阅")),
            "{:?}",
            review.relocation_read_only_reason
        );
        let diff = fx.r.review.diff(&batch, "edit.txt").unwrap();
        assert!(matches!(diff.baseline, DiffSide::Text { ref text, .. } if text == "before\n"));

        let precheck_err = fx
            .restore
            .precheck(&batch)
            .expect_err("Q3 broken-identity batch must refuse restore precheck");
        assert!(precheck_err.contains("不同目录对象"), "{precheck_err}");

        let refused = fx
            .restore(&batch, AcceptScope::Batch, &[], ConflictChoice::HoldBatch)
            .await;
        assert!(
            matches!(
                refused,
                RestoreOutcome::Refused {
                    reason: RestoreRefusal::RelocationIdentityBroken { ref reason }
                } if reason.contains("不同目录对象")
            ),
            "Q3 broken-identity batch must refuse restore writes: {refused:?}"
        );
        assert_eq!(
            fs::read_to_string(copied_real.join("edit.txt")).unwrap(),
            "after\n",
            "refused restore must never modify disk"
        );
    }

    // 3. Soft-removed Workspace -> historical review stays visible; precheck & restore refuse writes!
    {
        let fx = fx().await;
        fx.r.write("edit.txt", "before\n");
        let batch = fx.r.open_batch();
        fx.r.write("edit.txt", "after\n");
        fx.r.settle(&batch);
        assert!(
            fx.r.store
                .lock()
                .unwrap()
                .earliest_restorable_at(&fx.r.workspace_id)
                .unwrap()
                .is_some()
        );

        fx.r.store.lock().unwrap().inject_failure_for_test(&format!(
            "UPDATE workspace SET removed_at = 77777 WHERE id = '{}'",
            fx.r.workspace_id
        ));
        assert_eq!(
            fx.r.store
                .lock()
                .unwrap()
                .earliest_restorable_at(&fx.r.workspace_id)
                .unwrap(),
            None,
            "soft-removed Workspace must clear earliest_restorable watermark"
        );

        let [review] = &fx.r.reviews()[..] else {
            panic!("expected historical batch to remain readable");
        };
        assert!(review.workspace_removed);
        let diff = fx.r.review.diff(&batch, "edit.txt").unwrap();
        assert!(matches!(diff.baseline, DiffSide::Text { ref text, .. } if text == "before\n"));

        let precheck_err = fx
            .restore
            .precheck(&batch)
            .expect_err("removed Workspace batch must refuse restore precheck");
        assert!(precheck_err.contains("已移除"), "{precheck_err}");

        let refused = fx
            .restore(&batch, AcceptScope::Batch, &[], ConflictChoice::HoldBatch)
            .await;
        assert_eq!(
            refused,
            RestoreOutcome::Refused {
                reason: RestoreRefusal::WorkspaceRemoved
            }
        );
        assert_eq!(
            fx.bytes("edit.txt").as_deref(),
            Some(&b"after\n"[..]),
            "removed Workspace restore refusal must leave disk untouched"
        );
    }
}
