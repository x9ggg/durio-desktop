//! 按实际版本审阅与接受：在临时目录、合成主目录与临时应用数据区上，按宿主的顺序建立批次（登记、捕获基线、
//! 写入、收束、记下结果），再经宿主入口 [`Review`] 审阅、看 Inline Diff 与接受；用户保存经宿主的 [`Editor`]。

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use durio_protocol::app::{
    AcceptChanges, AcceptOutcome, AcceptRefusal, AcceptScope, Acceptance, ChangeBatchState,
    ChangeKind, ChangeSource, DiffSide, DiskObject, GapReason, LineEnding, NotTextReason,
    ObjectVersion, ProviderBinding, ReviewFile, ReviewState, SaveFile, SaveOutcome, ShownFile,
    StaleFile,
};
use sha2::{Digest, Sha256};

use super::*;
use crate::baseline::capture;
use crate::data_area::AppDataArea;
use crate::editor::Editor;
use crate::store::NewRun;
use crate::workspace::{ProtectedDirs, Workbench};

const SECRET: &str = "SYNTHETIC_REVIEW_SECRET";

#[tokio::test]
async fn workspace_boundary_review_keeps_history_but_rejects_a_replaced_root() {
    for symlink in [true, false] {
        let fx = fx().await;
        fx.write("edit.txt", "checkpoint text\n");
        let batch = fx.open_batch();
        fx.write("edit.txt", "batch text\n");
        fx.write("made.txt", "equal bytes\n");
        fx.settle(&batch);
        let shown = fx.shown("made.txt");
        fs::write(fx.outside.join("edit.txt"), "foreign diff text\n").unwrap();
        fs::write(fx.outside.join("made.txt"), "equal bytes\n").unwrap();
        fx.replace_workspace_root(symlink);

        let diff = fx.review.diff(&batch, "edit.txt").unwrap();
        assert!(matches!(
            diff.baseline,
            DiffSide::Text { ref text, .. } if text == "checkpoint text\n"
        ));
        assert!(
            matches!(diff.current, DiffSide::Unreadable { .. }),
            "a replacement Workspace root cannot supply current Diff content: {diff:?}"
        );
        assert!(
            fx.files()
                .iter()
                .all(|file| matches!(file.current, DiskObject::Unreadable { .. })),
            "live versions cannot be read from the replacement root"
        );
        let acceptance = fx
            .review
            .accept(&AcceptChanges {
                batch_id: batch,
                scope: AcceptScope::File,
                files: vec![shown],
            })
            .unwrap();
        assert!(
            matches!(
                acceptance,
                AcceptOutcome::Stale { files }
                    if matches!(files.as_slice(), [StaleFile { now: DiskObject::Unreadable { .. }, .. }])
            ),
            "same-content files under a replacement root cannot be accepted"
        );
    }
}

#[tokio::test]
async fn workspace_boundary_result_does_not_capture_another_root() {
    let fx = fx().await;
    fx.write("original.txt", "registered Workspace\n");
    let batch = fx.open_batch();
    let foreign = b"unique contents in the replacement root";
    fs::write(fx.outside.join("outside.txt"), foreign).unwrap();
    fx.replace_workspace_root(true);

    fx.settle(&batch);

    assert!(
        fx.blobs.get(&hex(&Sha256::digest(foreign))).is_err(),
        "settling a batch must never retain a Blob from a replacement Workspace root"
    );
    let files = fx.files();
    assert!(
        files.iter().all(|file| {
            matches!(file.change, ChangeKind::Unconfirmed { .. }) && file.result.is_none()
        }) && files.iter().any(|file| file.path == "original.txt"),
        "the failed capture cannot present an old file as deleted: {files:?}"
    );
}

pub(crate) struct Fx {
    _base: tempfile::TempDir,
    /// 当前 Workspace 的根目录（真实路径）。
    pub(crate) ws: PathBuf,
    /// 与 Workspace 并列、在它之外的目录。
    pub(crate) outside: PathBuf,
    pub(crate) area: Arc<AppDataArea>,
    pub(crate) store: Arc<Mutex<CoreStore>>,
    pub(crate) blobs: Arc<BlobStore>,
    pub(crate) workbench: Arc<Workbench>,
    pub(crate) editor: Editor,
    pub(crate) review: Review,
    pub(crate) workspace_id: String,
    pub(crate) run_id: String,
}

/// 已打开 `ws` 为当前 Workspace、并受理了一个 Run 的宿主。
pub(crate) async fn fx() -> Fx {
    let base = tempfile::tempdir().unwrap();
    let root = base.path().canonicalize().unwrap();
    let home = root.join("home");
    std::fs::create_dir_all(home.join("Library").join("Keychains")).unwrap();
    let data = root.join("apps").join("durio-data");
    std::fs::create_dir_all(&data).unwrap();
    let ws = root.join("projects").join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    let outside = root.join("projects").join("elsewhere");
    std::fs::create_dir_all(&outside).unwrap();
    let area = Arc::new(AppDataArea::acquire(&data).unwrap());
    let store = Arc::new(Mutex::new(CoreStore::open(area.clone()).unwrap().0));
    let blobs = Arc::new(BlobStore::new(area.clone()));
    let workbench = Arc::new(Workbench::new(
        store.clone(),
        ProtectedDirs::new(&home, area.root()),
    ));
    let opened_at = ws.clone();
    let opened = workbench.open(async move { Ok(Some(opened_at)) }).await;
    assert!(
        matches!(opened, durio_protocol::app::OpenWorkspace::Opened { .. }),
        "{opened:?}"
    );
    let workspace_id = store
        .lock()
        .unwrap()
        .current_workspace()
        .unwrap()
        .unwrap()
        .0
        .id;
    let run_id = accept_run(&store, &workspace_id, "r1");
    Fx {
        _base: base,
        ws,
        outside,
        editor: Editor::new(
            workbench.clone(),
            crate::write_lease::WriteCoordinator::new(),
        ),
        workbench,
        review: Review::new(store.clone(), blobs.clone()),
        area,
        store,
        blobs,
        workspace_id,
        run_id,
    }
}

pub(crate) fn accept_run(store: &Mutex<CoreStore>, workspace_id: &str, run_id: &str) -> String {
    let binding = ProviderBinding {
        agent_provider: "pi-sdk".into(),
        sdk_package: "@earendil-works/pi-coding-agent".into(),
        sdk_version: "1.4.0".into(),
        adapter_version: "0.1.0".into(),
        service_id: None,
        model_service: "fake-upstream (test)".into(),
        model_id: "fake-model".into(),
        protocol: "openai-responses".into(),
        upstream_base_url: "http://127.0.0.1:1/v1".into(),
        relay_endpoint: format!("http://127.0.0.1:2/runs/{run_id}/v1"),
        credential_source: None,
        model_source: None,
        parameters: None,
    };
    store
        .lock()
        .unwrap()
        .accept_run(NewRun {
            run_id,
            workspace_id,
            input: "change some files",
            binding: &binding,
        })
        .unwrap()
        .id
}

impl Fx {
    pub(crate) fn replace_workspace_root(&self, symlink: bool) -> PathBuf {
        let displaced = self.ws.with_file_name("displaced-ws");
        std::fs::rename(&self.ws, &displaced).unwrap();
        if symlink {
            std::os::unix::fs::symlink(&self.outside, &self.ws).unwrap();
        } else {
            std::fs::rename(&self.outside, &self.ws).unwrap();
        }
        displaced
    }

    pub(crate) fn write(&self, path: &str, content: &str) {
        let file = self.ws.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, content).unwrap();
    }

    /// 宿主建立批次的前半段：登记批次并写入完整基线（批次 open，持有写入归属）。
    pub(crate) fn open_batch(&self) -> String {
        let mut store = self.store.lock().unwrap();
        let batch = store.begin_change_batch(&self.run_id).unwrap();
        let baseline = capture(&self.ws, &Redactor::default(), &self.blobs, &|_| {}).unwrap();
        assert!(baseline.complete(), "{:?}", baseline.gaps);
        store
            .record_baseline(&batch, self.ws.to_str().unwrap(), &baseline)
            .unwrap();
        batch
    }

    /// 宿主建立批次的后半段：Run 结束（批次收束），写入者有了结局之后记下结果。
    pub(crate) fn settle(&self, batch: &str) {
        self.settle_with(batch, &Redactor::default());
    }

    pub(crate) fn settle_with(&self, batch: &str, secrets: &Redactor) {
        self.store
            .lock()
            .unwrap()
            .release_change_batches(&self.run_id)
            .unwrap();
        record_result(&self.store, &self.blobs, batch, secrets).unwrap();
    }

    pub(crate) fn reviews(&self) -> Vec<BatchReview> {
        self.review.batches(&self.workspace_id).unwrap()
    }

    pub(crate) fn files(&self) -> Vec<ReviewFile> {
        let [batch] = &self.reviews()[..] else {
            panic!("one reviewable batch: {:?}", self.reviews());
        };
        batch.files.clone()
    }

    pub(crate) fn file(&self, path: &str) -> ReviewFile {
        self.files()
            .into_iter()
            .find(|f| f.path == path)
            .unwrap_or_else(|| panic!("{path} is a change of the batch: {:?}", self.files()))
    }

    /// 界面此刻展示的对象及版本。
    pub(crate) fn shown(&self, path: &str) -> ShownFile {
        shown_file(&self.file(path))
    }

    pub(crate) fn accept(
        &self,
        batch: &str,
        scope: AcceptScope,
        files: Vec<ShownFile>,
    ) -> AcceptOutcome {
        self.review
            .accept(&AcceptChanges {
                batch_id: batch.into(),
                scope,
                files,
            })
            .unwrap()
    }

    pub(crate) fn acceptance_rows(&self) -> i64 {
        self.store
            .lock()
            .unwrap()
            .row_count_for_test("change_acceptance")
    }

    /// 用户在 durio 的编辑器里把 `path` 从此刻的磁盘版本改为 `text` 并保存。
    pub(crate) fn user_saves(&self, path: &str, text: &str) {
        let abs = self.ws.join(path);
        let base = sha(&std::fs::read(&abs).unwrap());
        let saved = self
            .editor
            .save(&SaveFile {
                workspace_id: Some(self.workspace_id.clone()),
                path: abs.to_str().unwrap().into(),
                target: abs.to_str().unwrap().into(),
                base,
                text: text.into(),
                eol: LineEnding::Lf,
                decision: None,
            })
            .unwrap();
        assert!(matches!(saved, SaveOutcome::Saved { .. }), "{saved:?}");
    }
}

pub(crate) fn shown_file(file: &ReviewFile) -> ShownFile {
    let DiskObject::Read { version } = &file.current else {
        panic!("the displayed object can be read: {file:?}");
    };
    ShownFile {
        path: file.path.clone(),
        version: version.clone(),
        object_identity: file.current_object_identity.clone(),
        rename_source: file.rename_source.as_ref().map(shown_rename_source),
    }
}

fn shown_rename_source(source: &ReviewRenameSource) -> ShownRenameSource {
    let DiskObject::Read { version } = &source.current else {
        panic!("the displayed rename source can be read: {source:?}");
    };
    ShownRenameSource {
        path: source.path.clone(),
        version: version.clone(),
        object_identity: source.object_identity.clone(),
    }
}

pub(crate) fn sha(bytes: &[u8]) -> String {
    crate::blob_store::hex(&Sha256::digest(bytes))
}

pub(crate) fn file_version(content: &str) -> ObjectVersion {
    ObjectVersion::File {
        sha256: sha(content.as_bytes()),
        size: content.len() as u64,
    }
}

pub(crate) fn read(content: &str) -> DiskObject {
    DiskObject::Read {
        version: file_version(content),
    }
}

const PENDING: ReviewState = ReviewState::Pending { superseded: None };

#[tokio::test]
async fn a_settled_batch_shows_what_was_created_modified_deleted_and_renamed_against_its_baseline()
{
    let fx = fx().await;
    fx.write("keep.txt", "unchanged\n");
    fx.write("edit.txt", "v1\n");
    fx.write("gone.txt", "bye\n");
    fx.write("old.txt", "moved content\n");
    fx.write("docs/a.md", "# docs\n");
    let batch = fx.open_batch();

    fx.write("edit.txt", "v2\n");
    std::fs::remove_file(fx.ws.join("gone.txt")).unwrap();
    std::fs::rename(fx.ws.join("old.txt"), fx.ws.join("new.txt")).unwrap();
    fx.write("made.txt", "new\n");
    std::fs::create_dir(fx.ws.join("out")).unwrap();
    fx.settle(&batch);

    let [review] = &fx.reviews()[..] else {
        panic!("{:?}", fx.reviews());
    };
    assert_eq!(review.batch_id, batch);
    assert_eq!(review.run_id, fx.run_id);
    assert_eq!(review.seq, 1);
    assert_eq!(review.state, ChangeBatchState::Released);
    assert_eq!(review.root_path, fx.ws.to_str().unwrap());
    assert!(
        review.result.is_some(),
        "the writer let go and its result was recorded"
    );
    let changes: Vec<_> = review
        .files
        .iter()
        .map(|f| {
            (
                f.path.as_str(),
                f.change.clone(),
                f.baseline.clone(),
                f.result.clone(),
            )
        })
        .collect();
    assert_eq!(
        changes,
        [
            (
                "edit.txt",
                ChangeKind::Modified,
                file_version("v1\n"),
                Some(file_version("v2\n"))
            ),
            (
                "gone.txt",
                ChangeKind::Deleted,
                file_version("bye\n"),
                Some(ObjectVersion::Absent)
            ),
            (
                "made.txt",
                ChangeKind::Created,
                ObjectVersion::Absent,
                Some(file_version("new\n"))
            ),
            (
                "new.txt",
                ChangeKind::Renamed {
                    from: "old.txt".into()
                },
                file_version("moved content\n"),
                Some(file_version("moved content\n"))
            ),
            (
                "out",
                ChangeKind::Created,
                ObjectVersion::Absent,
                Some(ObjectVersion::Directory)
            ),
        ],
        "unchanged files are not changes; a moved file is one rename"
    );
    for file in &review.files {
        assert_eq!(
            file.current,
            DiskObject::Read {
                version: file.result.clone().unwrap()
            },
            "nothing changed after the batch: {file:?}"
        );
        assert_eq!(file.sources, [], "{file:?}");
        assert_eq!(file.review, PENDING, "{file:?}");
    }
}

#[tokio::test]
async fn files_moved_to_identical_contents_at_once_stay_deletions_and_creations() {
    let fx = fx().await;
    fx.write("a.txt", "same\n");
    fx.write("b.txt", "same\n");
    let batch = fx.open_batch();
    std::fs::rename(fx.ws.join("a.txt"), fx.ws.join("c.txt")).unwrap();
    std::fs::rename(fx.ws.join("b.txt"), fx.ws.join("d.txt")).unwrap();
    fx.settle(&batch);

    let changes: Vec<_> = fx.files().into_iter().map(|f| (f.path, f.change)).collect();
    assert_eq!(
        changes,
        [
            ("a.txt".to_owned(), ChangeKind::Deleted),
            ("b.txt".to_owned(), ChangeKind::Deleted),
            ("c.txt".to_owned(), ChangeKind::Created),
            ("d.txt".to_owned(), ChangeKind::Created),
        ],
        "which file went where cannot be told from the contents"
    );
}

#[tokio::test]
async fn while_the_writer_holds_the_batch_there_is_nothing_to_accept() {
    let fx = fx().await;
    fx.write("edit.txt", "v1\n");
    let batch = fx.open_batch();
    fx.write("edit.txt", "v2\n");

    let [review] = &fx.reviews()[..] else {
        panic!("an open batch is listed: {:?}", fx.reviews());
    };
    assert_eq!(review.state, ChangeBatchState::Open);
    assert_eq!((&review.result, &review.files[..]), (&None, &[][..]));
    let shown = ShownFile {
        path: "edit.txt".into(),
        version: file_version("v2\n"),
        object_identity: None,
        rename_source: None,
    };
    assert_eq!(
        fx.accept(&batch, AcceptScope::File, vec![shown]),
        AcceptOutcome::Refused {
            reason: AcceptRefusal::NotSettled
        }
    );
    assert_eq!(fx.acceptance_rows(), 0);
}

#[tokio::test]
async fn accepting_a_file_binds_the_decision_to_the_version_shown() {
    let fx = fx().await;
    fx.write("edit.txt", "v1\n");
    fx.write("other.txt", "o1\n");
    let batch = fx.open_batch();
    fx.write("edit.txt", "v2\n");
    fx.write("other.txt", "o2\n");
    fx.settle(&batch);

    let outcome = fx.accept(&batch, AcceptScope::File, vec![fx.shown("edit.txt")]);

    let AcceptOutcome::Accepted { accepted_at } = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(
        fx.file("edit.txt").review,
        ReviewState::Accepted {
            acceptance: Acceptance {
                version: file_version("v2\n"),
                scope: AcceptScope::File,
                accepted_at,
            }
        }
    );
    assert_eq!(
        fx.file("other.txt").review,
        PENDING,
        "only the accepted file"
    );
    assert_eq!(
        std::fs::read_to_string(fx.ws.join("edit.txt")).unwrap(),
        "v2\n",
        "accepting writes nothing"
    );
}

#[tokio::test]
async fn an_acceptance_requires_one_file_or_a_nonempty_batch() {
    let fx = fx().await;
    let batch = fx.open_batch();
    fx.write("a.txt", "a\n");
    fx.write("b.txt", "b\n");
    fx.settle(&batch);

    for (scope, files) in [
        (AcceptScope::Batch, vec![]),
        (AcceptScope::File, vec![]),
        (
            AcceptScope::File,
            vec![fx.shown("a.txt"), fx.shown("b.txt")],
        ),
    ] {
        assert_eq!(
            fx.accept(&batch, scope, files),
            AcceptOutcome::Refused {
                reason: AcceptRefusal::InvalidRequest
            },
            "an invalid acceptance shape is refused before recording any decision"
        );
    }
    assert_eq!(fx.acceptance_rows(), 0);
    assert!(fx.files().iter().all(|file| file.review == PENDING));
}

#[tokio::test]
async fn a_view_older_than_the_disk_records_no_acceptance() {
    let fx = fx().await;
    fx.write("edit.txt", "v1\n");
    let batch = fx.open_batch();
    fx.write("edit.txt", "v2\n");
    fx.settle(&batch);
    let shown = fx.shown("edit.txt");
    fx.write("edit.txt", "v3 from elsewhere\n");

    let outcome = fx.accept(&batch, AcceptScope::File, vec![shown.clone()]);

    assert_eq!(
        outcome,
        AcceptOutcome::Stale {
            files: vec![StaleFile {
                path: "edit.txt".into(),
                shown: Some(shown.version),
                now: read("v3 from elsewhere\n"),
            }]
        }
    );
    assert_eq!(fx.acceptance_rows(), 0, "a stale view makes no decision");
    assert_eq!(fx.file("edit.txt").review, PENDING);
}

#[tokio::test]
async fn a_batch_review_cannot_accept_a_replacement_directory() {
    let fx = fx().await;
    let batch = fx.open_batch();
    fs::create_dir(fx.ws.join("made")).unwrap();
    fx.write("other.txt", "another batch change\n");
    fx.settle(&batch);
    let shown = vec![fx.shown("made"), fx.shown("other.txt")];

    fs::rename(fx.ws.join("made"), fx.outside.join("original-dir")).unwrap();
    fx.write("made/user.txt", "created after review\n");

    assert_eq!(fx.shown("made").version, shown[0].version);
    let outcome = fx.accept(&batch, AcceptScope::Batch, shown);
    assert!(
        matches!(&outcome, AcceptOutcome::Stale { files }
            if files.len() == 1 && files[0].path == "made"),
        "a batch review must reject a different directory at the same path: {outcome:?}"
    );
    assert_eq!(
        fx.acceptance_rows(),
        0,
        "a stale batch records no decisions"
    );
    assert!(fx.files().iter().all(|file| file.review == PENDING));

    let refreshed = vec![fx.shown("made"), fx.shown("other.txt")];
    assert!(matches!(
        fx.accept(&batch, AcceptScope::Batch, refreshed),
        AcceptOutcome::Accepted { .. }
    ));
    assert_eq!(fx.acceptance_rows(), 2);
}

#[tokio::test]
async fn an_inline_diff_cannot_accept_a_same_content_replacement() {
    let fx = fx().await;
    let batch = fx.open_batch();
    fx.write("made.txt", "equal bytes\n");
    fx.settle(&batch);
    let diff = fx.review.diff(&batch, "made.txt").unwrap();
    let DiffSide::Text { version, text } = diff.current else {
        panic!("the displayed file can be read");
    };
    assert_eq!(text, "equal bytes\n");
    let shown = ShownFile {
        path: diff.path,
        version,
        object_identity: diff.current_object_identity,
        rename_source: None,
    };

    fs::rename(fx.ws.join("made.txt"), fx.outside.join("original-file")).unwrap();
    fx.write("made.txt", "equal bytes\n");

    assert_eq!(fx.shown("made.txt").version, shown.version);
    let outcome = fx.accept(&batch, AcceptScope::File, vec![shown]);
    assert!(
        matches!(&outcome, AcceptOutcome::Stale { files }
            if files.len() == 1 && files[0].path == "made.txt"),
        "an inline diff must reject a different file with the same content: {outcome:?}"
    );
    assert_eq!(fx.acceptance_rows(), 0);
    let refreshed = fx.shown("made.txt");
    assert!(matches!(
        fx.accept(&batch, AcceptScope::File, vec![refreshed]),
        AcceptOutcome::Accepted { .. }
    ));
}

#[tokio::test]
async fn rename_review_rejects_open_views_after_the_source_is_recreated() {
    let fx = fx().await;
    fx.write("old.txt", "moved content\n");
    let batch = fx.open_batch();
    fs::rename(fx.ws.join("old.txt"), fx.ws.join("new.txt")).unwrap();
    fx.write("other.txt", "another batch change\n");
    fx.settle(&batch);
    let card = fx.shown("new.txt");
    let diff = fx.review.diff(&batch, "new.txt").unwrap();
    let DiffSide::Text { version, .. } = diff.current else {
        panic!("the displayed rename target can be read");
    };
    let inline = ShownFile {
        path: diff.path,
        version,
        object_identity: diff.current_object_identity,
        rename_source: diff.rename_source.as_ref().map(shown_rename_source),
    };
    let other = fx.shown("other.txt");

    fx.write("old.txt", "created at the original path\n");
    let refreshed = fx.shown("new.txt");
    assert_eq!(refreshed.version, card.version);
    assert_eq!(refreshed.object_identity, card.object_identity);

    for (scope, shown) in [
        (AcceptScope::File, vec![card.clone()]),
        (AcceptScope::Batch, vec![card, other.clone()]),
        (AcceptScope::File, vec![inline]),
    ] {
        assert_eq!(
            fx.accept(&batch, scope, shown),
            AcceptOutcome::Stale {
                files: vec![StaleFile {
                    path: "old.txt".into(),
                    shown: Some(ObjectVersion::Absent),
                    now: read("created at the original path\n"),
                }],
            },
            "a changed rename source makes the entire request stale"
        );
    }
    assert_eq!(fx.acceptance_rows(), 0, "a stale batch accepts nothing");
    assert!(matches!(
        fx.accept(&batch, AcceptScope::Batch, vec![refreshed, other]),
        AcceptOutcome::Accepted { .. }
    ));
    assert!(matches!(
        fx.file("new.txt").review,
        ReviewState::Accepted { .. }
    ));
}

#[tokio::test]
async fn rename_review_rechecks_the_source_version_and_identity_of_a_saved_acceptance() {
    let fx = fx().await;
    fx.write("old.txt", "moved content\n");
    let batch = fx.open_batch();
    fs::rename(fx.ws.join("old.txt"), fx.ws.join("new.txt")).unwrap();
    fx.settle(&batch);
    fx.write("old.txt", "source now exists\n");

    let current = fx.shown("new.txt");
    let AcceptOutcome::Accepted { accepted_at } =
        fx.accept(&batch, AcceptScope::File, vec![current.clone()])
    else {
        panic!("both displayed sides can be accepted");
    };
    let accepted = Acceptance {
        version: current.version,
        scope: AcceptScope::File,
        accepted_at,
    };
    assert_eq!(
        fx.file("new.txt").review,
        ReviewState::Accepted {
            acceptance: accepted.clone()
        },
        "the saved decision is read back while both sides match"
    );

    fx.write("old.txt", "changed source contents\n");
    assert_eq!(
        fx.file("new.txt").review,
        ReviewState::Pending {
            superseded: Some(accepted)
        },
        "changing only the source version supersedes the saved decision"
    );
    let refreshed = fx.shown("new.txt");
    let AcceptOutcome::Accepted { accepted_at } =
        fx.accept(&batch, AcceptScope::File, vec![refreshed.clone()])
    else {
        panic!("the new source version can be reviewed");
    };
    fs::rename(fx.ws.join("old.txt"), fx.outside.join("accepted-source")).unwrap();
    fx.write("old.txt", "changed source contents\n");
    assert_eq!(
        fx.file("new.txt").review,
        ReviewState::Pending {
            superseded: Some(Acceptance {
                version: refreshed.version,
                scope: AcceptScope::File,
                accepted_at,
            })
        },
        "replacing only the source with equal contents also supersedes the saved decision"
    );
    assert_eq!(fx.acceptance_rows(), 2, "both decisions remain in history");
}

#[tokio::test]
async fn rename_review_does_not_infer_a_missing_source_for_legacy_acceptances() {
    let fx = fx().await;
    fx.write("old.txt", "moved content\n");
    let batch = fx.open_batch();
    fs::rename(fx.ws.join("old.txt"), fx.ws.join("new.txt")).unwrap();
    fx.settle(&batch);

    let shown = fx.shown("new.txt");
    let legacy_version = serde_json::json!({
        "kind": "file",
        "sha256": sha(b"moved content\n"),
        "size": 14,
        "objectIdentity": shown.object_identity,
    });
    fx.store.lock().unwrap().inject_failure_for_test(&format!(
        "INSERT INTO change_acceptance (batch_id, path, version, scope, accepted_at)
         VALUES ('{batch}', 'new.txt', '{legacy_version}', 'file', 1);"
    ));
    assert_eq!(
        fx.file("new.txt").review,
        ReviewState::Pending {
            superseded: Some(Acceptance {
                version: shown.version.clone(),
                scope: AcceptScope::File,
                accepted_at: 1,
            })
        },
        "a historical decision for the target did not observe the absent source"
    );

    let legacy_request = serde_json::from_value(serde_json::json!({
        "batchId": batch,
        "scope": "file",
        "files": [{
            "path": shown.path,
            "version": shown.version,
            "objectIdentity": shown.object_identity,
        }]
    }))
    .unwrap();
    assert_eq!(
        fx.review.accept(&legacy_request).unwrap(),
        AcceptOutcome::Stale {
            files: vec![StaleFile {
                path: "old.txt".into(),
                shown: None,
                now: DiskObject::Read {
                    version: ObjectVersion::Absent,
                },
            }],
        }
    );
    assert_eq!(fx.acceptance_rows(), 1, "the legacy row is kept as history");
}

#[tokio::test]
async fn a_replacement_file_does_not_inherit_a_same_content_acceptance() {
    let fx = fx().await;
    let batch = fx.open_batch();
    fx.write("made.txt", "equal bytes\n");
    fx.settle(&batch);
    let shown = fx.shown("made.txt");
    let AcceptOutcome::Accepted { accepted_at } =
        fx.accept(&batch, AcceptScope::File, vec![shown.clone()])
    else {
        panic!("the original displayed object can be accepted");
    };

    fs::rename(fx.ws.join("made.txt"), fx.outside.join("accepted-file")).unwrap();
    fx.write("made.txt", "equal bytes\n");

    assert_eq!(fx.shown("made.txt").version, shown.version);
    assert_eq!(
        fx.file("made.txt").review,
        ReviewState::Pending {
            superseded: Some(Acceptance {
                version: shown.version,
                scope: AcceptScope::File,
                accepted_at,
            })
        },
        "a different file must not inherit acceptance of equal contents"
    );
    assert_eq!(fx.acceptance_rows(), 1, "the old decision remains recorded");
}

#[tokio::test]
async fn an_old_view_without_object_identity_cannot_accept_a_present_file() {
    let fx = fx().await;
    let batch = fx.open_batch();
    fx.write("made.txt", "new\n");
    fx.settle(&batch);
    let request = serde_json::from_value(serde_json::json!({
        "batchId": batch,
        "scope": "file",
        "files": [{ "path": "made.txt", "version": file_version("new\n") }]
    }))
    .unwrap();

    let outcome = fx.review.accept(&request).unwrap();
    assert!(
        matches!(outcome, AcceptOutcome::Stale { .. }),
        "a content-only request cannot establish which object was displayed: {outcome:?}"
    );
    assert_eq!(fx.acceptance_rows(), 0);
}

#[tokio::test]
async fn old_acceptances_without_identity_are_preserved_as_history_for_present_objects() {
    let fx = fx().await;
    fx.write("deleted.txt", "was here\n");
    let batch = fx.open_batch();
    fx.write("made.txt", "new\n");
    fs::remove_file(fx.ws.join("deleted.txt")).unwrap();
    fx.settle(&batch);

    // Seed the historical format, which recorded only the content version.
    let version = serde_json::to_string(&file_version("new\n")).unwrap();
    fx.store.lock().unwrap().inject_failure_for_test(&format!(
        r#"INSERT INTO change_acceptance (batch_id, path, version, scope, accepted_at)
           VALUES ('{batch}', 'made.txt', '{version}', 'file', 1),
                  ('{batch}', 'deleted.txt', '{{"kind":"absent"}}', 'file', 1);"#
    ));

    assert_eq!(
        fx.file("made.txt").review,
        ReviewState::Pending {
            superseded: Some(Acceptance {
                version: file_version("new\n"),
                scope: AcceptScope::File,
                accepted_at: 1,
            })
        },
        "a historical content-only acceptance cannot confirm a present object"
    );
    assert!(matches!(
        fx.file("deleted.txt").review,
        ReviewState::Accepted { .. }
    ));
    assert_eq!(fx.acceptance_rows(), 2);
}

#[tokio::test]
async fn accepting_the_whole_batch_takes_every_change_at_its_shown_version_or_nothing() {
    let fx = fx().await;
    fx.write("a.txt", "a1\n");
    fx.write("b.txt", "b1\n");
    let batch = fx.open_batch();
    fx.write("a.txt", "a2\n");
    std::fs::remove_file(fx.ws.join("b.txt")).unwrap();
    fx.write("c.txt", "c\n");
    fx.settle(&batch);
    let all = || vec![fx.shown("a.txt"), fx.shown("b.txt"), fx.shown("c.txt")];

    let missing = fx.accept(&batch, AcceptScope::Batch, all()[..2].to_vec());
    assert_eq!(
        missing,
        AcceptOutcome::Stale {
            files: vec![StaleFile {
                path: "c.txt".into(),
                shown: None,
                now: read("c\n"),
            }]
        },
        "a view without every change is not the batch"
    );
    let shown = all();
    fx.write("c.txt", "c changed\n");
    let one_stale = fx.accept(&batch, AcceptScope::Batch, shown);
    assert!(
        matches!(&one_stale, AcceptOutcome::Stale { files } if files.len() == 1 && files[0].path == "c.txt"),
        "{one_stale:?}"
    );
    assert_eq!(
        fx.acceptance_rows(),
        0,
        "nothing is accepted from a stale batch view"
    );

    let AcceptOutcome::Accepted { accepted_at } = fx.accept(&batch, AcceptScope::Batch, all())
    else {
        panic!("the refreshed view is accepted");
    };
    let reviews: Vec<_> = fx.files().into_iter().map(|f| (f.path, f.review)).collect();
    let accepted = |version| ReviewState::Accepted {
        acceptance: Acceptance {
            version,
            scope: AcceptScope::Batch,
            accepted_at,
        },
    };
    assert_eq!(
        reviews,
        [
            ("a.txt".to_owned(), accepted(file_version("a2\n"))),
            ("b.txt".to_owned(), accepted(ObjectVersion::Absent)),
            ("c.txt".to_owned(), accepted(file_version("c changed\n"))),
        ]
    );
}

#[tokio::test]
async fn a_save_after_acceptance_makes_the_file_pending_again_with_your_edits() {
    let fx = fx().await;
    fx.write("edit.txt", "v1\n");
    let batch = fx.open_batch();
    fx.write("edit.txt", "v2\n");
    fx.settle(&batch);
    let AcceptOutcome::Accepted { accepted_at } =
        fx.accept(&batch, AcceptScope::File, vec![fx.shown("edit.txt")])
    else {
        panic!("accepted");
    };

    fx.user_saves("edit.txt", "v2 plus mine\n");

    let file = fx.file("edit.txt");
    assert_eq!(
        file.review,
        ReviewState::Pending {
            superseded: Some(Acceptance {
                version: file_version("v2\n"),
                scope: AcceptScope::File,
                accepted_at,
            })
        },
        "the old acceptance does not carry over to the new content"
    );
    assert_eq!(file.sources, [ChangeSource::IncludesYourEdits]);
    assert_eq!(file.current, read("v2 plus mine\n"));
    assert_eq!(
        file.result,
        Some(file_version("v2\n")),
        "the batch result stays"
    );

    let again = fx.accept(&batch, AcceptScope::File, vec![fx.shown("edit.txt")]);
    assert!(matches!(again, AcceptOutcome::Accepted { .. }), "{again:?}");
    assert!(matches!(
        fx.file("edit.txt").review,
        ReviewState::Accepted { .. }
    ));
}

#[tokio::test]
async fn an_unexplained_change_after_acceptance_is_pending_with_uncertain_attribution() {
    let fx = fx().await;
    fx.write("edit.txt", "v1\n");
    let batch = fx.open_batch();
    fx.write("edit.txt", "v2\n");
    fx.settle(&batch);
    fx.accept(&batch, AcceptScope::File, vec![fx.shown("edit.txt")]);

    fx.write("edit.txt", "changed by another program\n");

    let file = fx.file("edit.txt");
    assert!(
        matches!(
            file.review,
            ReviewState::Pending {
                superseded: Some(_)
            }
        ),
        "{file:?}"
    );
    assert_eq!(file.sources, [ChangeSource::AttributionUncertain]);
}

#[tokio::test]
async fn a_save_during_the_batch_marks_its_result_as_including_your_edits() {
    let fx = fx().await;
    fx.write("edit.txt", "v1\n");
    fx.write("agent.txt", "a1\n");
    let batch = fx.open_batch();
    fx.write("agent.txt", "a2\n");
    fx.user_saves("edit.txt", "mine while it ran\n");
    fx.settle(&batch);

    let file = fx.file("edit.txt");
    assert_eq!(file.change, ChangeKind::Modified);
    assert_eq!(file.sources, [ChangeSource::IncludesYourEdits]);
    assert_eq!(fx.file("agent.txt").sources, []);
}

#[tokio::test]
async fn the_inline_diff_compares_the_baseline_with_what_is_on_disk_now() {
    let fx = fx().await;
    fx.write("edit.txt", "line 1\nline 2\n");
    fx.write("old.txt", "moved\n");
    std::fs::write(fx.ws.join("pic.bin"), [0u8, 159, 146, 150]).unwrap();
    let batch = fx.open_batch();
    fx.write("edit.txt", "line 1\nline two\n");
    std::fs::rename(fx.ws.join("old.txt"), fx.ws.join("new.txt")).unwrap();
    fx.write("made.txt", "made\n");
    std::fs::write(fx.ws.join("pic.bin"), [0u8, 1, 2]).unwrap();
    std::fs::create_dir(fx.ws.join("out")).unwrap();
    fx.settle(&batch);
    fx.write("edit.txt", "line 1\nline two\nline 3 after\n");

    let text = |content: &str| DiffSide::Text {
        version: file_version(content),
        text: content.into(),
    };
    let diff = fx.review.diff(&batch, "edit.txt").unwrap();
    assert_eq!(
        (diff.batch_id.as_str(), diff.path.as_str()),
        (batch.as_str(), "edit.txt")
    );
    assert_eq!(diff.baseline, text("line 1\nline 2\n"));
    assert_eq!(
        diff.current,
        text("line 1\nline two\nline 3 after\n"),
        "the disk now, not the batch result"
    );

    let created = fx.review.diff(&batch, "made.txt").unwrap();
    assert_eq!(
        created.baseline,
        DiffSide::Text {
            version: ObjectVersion::Absent,
            text: String::new()
        }
    );
    assert_eq!(created.current, text("made\n"));

    let renamed = fx.review.diff(&batch, "new.txt").unwrap();
    assert_eq!(
        renamed.baseline,
        text("moved\n"),
        "the baseline of where it came from"
    );

    let binary = fx.review.diff(&batch, "pic.bin").unwrap();
    assert_eq!(
        binary.current,
        DiffSide::NotText {
            version: ObjectVersion::File {
                sha256: sha(&[0, 1, 2]),
                size: 3
            },
            reason: NotTextReason::Binary
        }
    );
    let directory = fx.review.diff(&batch, "out").unwrap();
    assert_eq!(
        directory.current,
        DiffSide::NotText {
            version: ObjectVersion::Directory,
            reason: NotTextReason::NotAFile
        }
    );
    assert!(
        fx.review.diff(&batch, "untouched.txt").is_err(),
        "only the batch's changes have a diff"
    );
}

#[tokio::test]
async fn choosing_a_saved_checkpoint_compares_that_result_with_disk_without_changing_review() {
    let fx = fx().await;
    fx.write("file", "before batch\n");
    fx.write("deleted", "before deletion\n");
    let batch = fx.open_batch();
    assert!(
        fx.review.checkpoint_diff(&batch, "file").is_err(),
        "an open batch has no saved result to compare"
    );
    fx.write("file", "saved batch result\n");
    std::fs::remove_file(fx.ws.join("deleted")).unwrap();
    fx.settle(&batch);
    fx.write("file", "current disk\n");
    let review_before = fx.reviews();
    let diff = fx
        .review
        .checkpoint_diff(&batch, "file")
        .expect("the saved result checkpoint must be independently selectable");
    assert_eq!(
        diff.baseline,
        DiffSide::Text {
            version: file_version("saved batch result\n"),
            text: "saved batch result\n".into()
        }
    );
    assert_eq!(
        diff.current,
        DiffSide::Text {
            version: file_version("current disk\n"),
            text: "current disk\n".into()
        }
    );
    assert_eq!(
        fx.review.diff(&batch, "file").unwrap().baseline,
        DiffSide::Text {
            version: file_version("before batch\n"),
            text: "before batch\n".into()
        }
    );
    let deleted = fx.review.checkpoint_diff(&batch, "deleted").unwrap();
    assert_eq!(
        deleted.baseline,
        DiffSide::Text {
            version: ObjectVersion::Absent,
            text: String::new()
        }
    );
    assert!(fx.review.checkpoint_diff(&batch, "unknown").is_err());
    assert_eq!(
        fx.reviews(),
        review_before,
        "changing the comparison never changes review decisions"
    );
}

#[tokio::test]
async fn a_five_mib_text_still_has_an_inline_diff_but_one_more_byte_does_not() {
    let fx = fx().await;
    let before = "a".repeat(5 * 1024 * 1024);
    let after = "é".repeat(5 * 1024 * 1024 / 2);
    fx.write("large.txt", &before);
    let batch = fx.open_batch();
    fx.write("large.txt", &after);
    fx.settle(&batch);

    let diff = fx.review.diff(&batch, "large.txt").unwrap();
    assert!(
        matches!(diff.baseline, DiffSide::Text { version, text }
            if version == file_version(&before) && text == before),
        "the complete 5 MiB baseline remains text"
    );
    assert!(
        matches!(diff.current, DiffSide::Text { version, text }
            if version == file_version(&after) && text == after),
        "the complete 5 MiB UTF-8 disk version remains text"
    );

    let over_limit = format!("{after}!");
    fx.write("large.txt", &over_limit);
    assert_eq!(
        fx.review.diff(&batch, "large.txt").unwrap().current,
        DiffSide::NotText {
            version: file_version(&over_limit),
            reason: NotTextReason::TooLarge
        },
        "one extra byte keeps the version but omits the text"
    );
}

#[tokio::test]
async fn a_result_that_could_not_be_captured_is_unconfirmed_and_cannot_be_accepted() {
    let fx = fx().await;
    fx.write("notes.txt", "plain\n");
    let batch = fx.open_batch();
    fx.write("notes.txt", &format!("token={SECRET}\n"));
    fx.settle_with(&batch, &Redactor::new([SECRET.to_owned()]));

    let file = fx.file("notes.txt");
    assert_eq!(
        (file.change, file.result),
        (
            ChangeKind::Unconfirmed {
                reason: GapReason::SecretContent
            },
            None
        )
    );
    let outcome = fx.accept(&batch, AcceptScope::File, vec![fx.shown("notes.txt")]);
    assert_eq!(
        outcome,
        AcceptOutcome::Refused {
            reason: AcceptRefusal::Unconfirmed {
                path: "notes.txt".into()
            }
        }
    );
    assert_eq!(fx.acceptance_rows(), 0);
}

#[tokio::test]
async fn only_the_batchs_own_changes_can_be_accepted() {
    let fx = fx().await;
    fx.write("edit.txt", "v1\n");
    fx.write("keep.txt", "k\n");
    let batch = fx.open_batch();
    fx.write("edit.txt", "v2\n");
    fx.settle(&batch);
    let keep = ShownFile {
        path: "keep.txt".into(),
        version: file_version("k\n"),
        object_identity: None,
        rename_source: None,
    };

    assert_eq!(
        fx.accept(&batch, AcceptScope::File, vec![keep]),
        AcceptOutcome::Refused {
            reason: AcceptRefusal::NotInBatch {
                path: "keep.txt".into()
            }
        }
    );
    assert_eq!(
        fx.accept(
            "no-such-batch",
            AcceptScope::File,
            vec![fx.shown("edit.txt")]
        ),
        AcceptOutcome::Refused {
            reason: AcceptRefusal::UnknownBatch
        }
    );
    assert_eq!(
        fx.accept(&batch, AcceptScope::File, vec![]),
        AcceptOutcome::Refused {
            reason: AcceptRefusal::InvalidRequest
        }
    );
    assert_eq!(fx.acceptance_rows(), 0);
}

#[tokio::test]
async fn an_acceptance_that_cannot_be_recorded_is_an_error_not_an_acceptance() {
    let fx = fx().await;
    fx.write("edit.txt", "v1\n");
    let batch = fx.open_batch();
    fx.write("edit.txt", "v2\n");
    fx.settle(&batch);
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER no_acceptance BEFORE INSERT ON change_acceptance
         BEGIN SELECT RAISE(FAIL, 'disk full'); END;",
    );

    let request = AcceptChanges {
        batch_id: batch.clone(),
        scope: AcceptScope::File,
        files: vec![fx.shown("edit.txt")],
    };
    let failed = fx.review.accept(&request);

    assert!(failed.is_err(), "{failed:?}");
    assert_eq!(fx.file("edit.txt").review, PENDING);
}

#[tokio::test]
async fn a_batch_keeps_its_first_result() {
    let fx = fx().await;
    fx.write("edit.txt", "v1\n");
    let batch = fx.open_batch();
    fx.write("edit.txt", "v2\n");
    fx.settle(&batch);
    let first = fx.reviews()[0].result.clone();
    fx.write("edit.txt", "v3\n");
    fx.blobs.fail_puts_containing_for_test("v3");

    let again = record_result(&fx.store, &fx.blobs, &batch, &Redactor::default());

    assert!(
        again.is_ok(),
        "an already committed result must not be captured or inserted again: {again:?}"
    );
    assert_eq!(fx.reviews()[0].result, first);
    assert_eq!(fx.file("edit.txt").result, Some(file_version("v2\n")));
}

#[tokio::test]
async fn a_directory_replaced_by_a_link_is_not_read_through_the_link() {
    let fx = fx().await;
    fx.write("lib/x.txt", "inside\n");
    std::fs::write(fx.outside.join("x.txt"), "outside\n").unwrap();
    let batch = fx.open_batch();
    std::fs::remove_dir_all(fx.ws.join("lib")).unwrap();
    std::os::unix::fs::symlink(&fx.outside, fx.ws.join("lib")).unwrap();
    fx.settle(&batch);

    let link = fx.file("lib");
    assert_eq!(
        (link.change, link.current),
        (
            ChangeKind::Modified,
            DiskObject::Read {
                version: ObjectVersion::Symlink {
                    target: fx.outside.to_str().unwrap().into()
                }
            }
        )
    );
    let inner = fx.file("lib/x.txt");
    assert_eq!(inner.change, ChangeKind::Deleted);
    assert_eq!(
        inner.current,
        DiskObject::Read {
            version: ObjectVersion::Absent
        },
        "the file outside the Workspace is not read as lib/x.txt"
    );
    let diff = fx.review.diff(&batch, "lib/x.txt").unwrap();
    assert_eq!(
        diff.current,
        DiffSide::Text {
            version: ObjectVersion::Absent,
            text: String::new()
        }
    );
}

#[tokio::test]
async fn batches_of_other_workspaces_and_blocked_batches_are_not_listed() {
    let fx = fx().await;
    fx.write("edit.txt", "v1\n");
    let first = fx.open_batch();
    fx.write("edit.txt", "v2\n");
    fx.settle(&first);
    let second_run = accept_run(&fx.store, &fx.workspace_id, "r2");
    {
        let mut store = fx.store.lock().unwrap();
        let blocked = store.begin_change_batch(&second_run).unwrap();
        fx.write(".env", &format!("KEY={SECRET}\n"));
        let incomplete = capture(
            &fx.ws,
            &Redactor::new([SECRET.to_owned()]),
            &fx.blobs,
            &|_| {},
        )
        .unwrap();
        store
            .record_baseline(&blocked, fx.ws.to_str().unwrap(), &incomplete)
            .unwrap();
    }

    let listed: Vec<_> = fx.reviews().into_iter().map(|r| r.batch_id).collect();
    assert_eq!(listed, [first], "a blocked batch never wrote anything");
    assert_eq!(fx.review.batches("another-workspace").unwrap(), []);
}

/// R-H2: 并发清理在元数据读取与文件内容读取之间删掉 checkpoint_entry 时，diff 返回 Unreadable 而非 panic。
#[tokio::test]
async fn a_baseline_entry_removed_before_diff_content_read_returns_unreadable_without_panicking() {
    let fx = fx().await;
    fx.write("edit.txt", "before\n");
    let batch = fx.open_batch();
    fx.write("edit.txt", "after\n");
    fx.settle(&batch);
    let baseline_id = fx.reviews()[0].baseline_id.clone();
    let store = fx.store.clone();
    let _ = fx.review.before_saved_side.set(Box::new(move |cp, path| {
        if cp == baseline_id && path == "edit.txt" {
            store.lock().unwrap().inject_failure_for_test(&format!(
                "DELETE FROM checkpoint_entry WHERE checkpoint_id = '{cp}' AND path = '{path}';"
            ));
        }
    }));

    let diff = fx.review.diff(&batch, "edit.txt").unwrap();
    assert!(
        matches!(diff.baseline, DiffSide::Unreadable { .. }),
        "removed baseline entry during diff must yield DiffSide::Unreadable: {diff:?}"
    );
}

#[tokio::test]
async fn a_result_entry_removed_during_checkpoint_diff_does_not_panic() {
    let fx = fx().await;
    fx.write("edit.txt", "before\n");
    let batch = fx.open_batch();
    fx.write("edit.txt", "after\n");
    fx.settle(&batch);
    let result_cp = fx.reviews()[0]
        .result
        .as_ref()
        .unwrap()
        .checkpoint_id
        .clone();
    let result_blob = match fx.file("edit.txt").result.unwrap() {
        ObjectVersion::File { sha256, .. } => sha256,
        other => panic!("expected result file version: {other:?}"),
    };
    let store = fx.store.clone();
    let blob_path = fx.blobs.path_for_test(&result_blob);
    let _ = fx.review.before_saved_side.set(Box::new(move |cp, path| {
        if cp == result_cp && path == "edit.txt" {
            store.lock().unwrap().inject_failure_for_test(&format!(
                "DELETE FROM checkpoint_entry WHERE checkpoint_id = '{cp}' AND path = '{path}';"
            ));
            let _ = std::fs::remove_file(&blob_path);
        }
    }));

    let diff = fx.review.checkpoint_diff(&batch, "edit.txt").unwrap();
    assert!(
        matches!(diff.baseline, DiffSide::Unreadable { .. }),
        "removed result checkpoint entry & blob must yield DiffSide::Unreadable: {diff:?}"
    );
}

/// 票 140：`review_batches` 在做内存基线／结果 BTreeMap 比较前释放 `Mutex<CoreStore>`，不阻塞其他短操作。
#[tokio::test]
async fn settled_releases_core_store_lock_before_in_memory_checkpoint_diffing() {
    let fx = fx().await;
    fx.write("edit.txt", "before\n");
    fx.write("keep.txt", "same\n");
    let batch = fx.open_batch();
    fx.write("edit.txt", "after\n");
    fx.write("added.txt", "new\n");
    fx.settle(&batch);

    let store = fx.store.clone();
    let probed = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let probed_flag = probed.clone();
    let _ = fx.review.before_diff.set(Box::new(move || {
        probed_flag.store(true, std::sync::atomic::Ordering::SeqCst);
        assert!(
            store.try_lock().is_ok(),
            "CoreStore mutex must be released before in-memory BTreeMap checkpoint diffing"
        );
    }));

    let batches = fx.reviews();
    assert!(
        probed.load(std::sync::atomic::Ordering::SeqCst),
        "before_diff probe must run during review_batches"
    );
    let paths: Vec<_> = batches[0].files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["added.txt", "edit.txt"]);
}

/// 票 147：`review_batches_for_session` 与 `review_batches_for_project` 聚合同一 Project 下跨 Workspace
/// 的全部批次，准确携带 `workspace_id`、`workspace_label`、`workspace_removed`，且绝不混入其他 Session 或其他 Project。
#[tokio::test]
async fn session_and_project_review_batches_aggregate_across_workspaces_with_attribution() {
    use durio_protocol::app::{AddWorkspace, OpenWorkspace};

    let fx = fx().await;
    let project_id = fx.workbench.current_project().unwrap().unwrap().project.id;

    // Add Workspace B (`backend`) to the same Project.
    let backend_dir = fx._base.path().join("projects").join("backend");
    std::fs::create_dir_all(&backend_dir).unwrap();
    let backend_root = backend_dir.canonicalize().unwrap();
    let AddWorkspace::Added { view: view_b, .. } = fx
        .workbench
        .add_workspace(&project_id, async { Ok(Some(backend_root.clone())) })
        .await
    else {
        panic!("expected backend workspace added");
    };
    let ws_b = view_b.workspace.id;

    // Create a second independent Project with Workspace C (`other-proj`).
    let other_dir = fx._base.path().join("projects").join("other-proj");
    std::fs::create_dir_all(&other_dir).unwrap();
    let other_root = other_dir.canonicalize().unwrap();
    let OpenWorkspace::Opened { view: view_c, .. } = fx
        .workbench
        .open(async { Ok(Some(other_root.clone())) })
        .await
    else {
        panic!("expected other project opened");
    };
    let ws_c = view_c.workspace.id;

    // Batch B1: Run r1 in Workspace A (`ws`), inside session_1.
    fx.write("shared.txt", "a-v1\n");
    let b1 = fx.open_batch();
    fx.write("shared.txt", "a-v2\n");
    fx.settle(&b1);

    // Find session_1 created for r1.
    let session_1 = fx
        .store
        .lock()
        .unwrap()
        .run_detail(&fx.run_id)
        .unwrap()
        .unwrap()
        .run
        .session_id;

    // Batch B2: Run r2 in Workspace B (`backend`), attached to the SAME session_1 inside the same Project.
    let r2 = accept_run(&fx.store, &ws_b, "r2");
    let task_2 = fx
        .store
        .lock()
        .unwrap()
        .run_detail(&r2)
        .unwrap()
        .unwrap()
        .run
        .task_id;
    fx.store.lock().unwrap().inject_failure_for_test(&format!(
        "UPDATE task SET session_id = '{session_1}' WHERE id = '{task_2}'"
    ));
    std::fs::write(backend_root.join("shared.txt"), "b-v1\n").unwrap();
    let b2 = {
        let mut store = fx.store.lock().unwrap();
        let batch = store.begin_change_batch(&r2).unwrap();
        let base = capture(&backend_root, &Redactor::default(), &fx.blobs, &|_| {}).unwrap();
        store
            .record_baseline(&batch, backend_root.to_str().unwrap(), &base)
            .unwrap();
        batch
    };
    std::fs::write(backend_root.join("shared.txt"), "b-v2\n").unwrap();
    fx.store
        .lock()
        .unwrap()
        .release_change_batches(&r2)
        .unwrap();
    record_result(&fx.store, &fx.blobs, &b2, &Redactor::default()).unwrap();

    // Batch B3: Run r3 in Workspace A, DIFFERENT session inside Project 1.
    let r3 = accept_run(&fx.store, &fx.workspace_id, "r3");
    fx.write("other-session.txt", "s2-v1\n");
    let b3 = {
        let mut store = fx.store.lock().unwrap();
        let batch = store.begin_change_batch(&r3).unwrap();
        let base = capture(&fx.ws, &Redactor::default(), &fx.blobs, &|_| {}).unwrap();
        store
            .record_baseline(&batch, fx.ws.to_str().unwrap(), &base)
            .unwrap();
        batch
    };
    fx.write("other-session.txt", "s2-v2\n");
    fx.store
        .lock()
        .unwrap()
        .release_change_batches(&r3)
        .unwrap();
    record_result(&fx.store, &fx.blobs, &b3, &Redactor::default()).unwrap();

    // Batch B4: Run r4 in Workspace C, DIFFERENT Project.
    let r4 = accept_run(&fx.store, &ws_c, "r4");
    std::fs::write(other_root.join("foreign.txt"), "c-v1\n").unwrap();
    let b4 = {
        let mut store = fx.store.lock().unwrap();
        let batch = store.begin_change_batch(&r4).unwrap();
        let base = capture(&other_root, &Redactor::default(), &fx.blobs, &|_| {}).unwrap();
        store
            .record_baseline(&batch, other_root.to_str().unwrap(), &base)
            .unwrap();
        batch
    };
    std::fs::write(other_root.join("foreign.txt"), "c-v2\n").unwrap();
    fx.store
        .lock()
        .unwrap()
        .release_change_batches(&r4)
        .unwrap();
    record_result(&fx.store, &fx.blobs, &b4, &Redactor::default()).unwrap();

    // Verify review_batches_for_session covers BOTH ws and backend, excluding other session & other project.
    let session_batches = fx.review.batches_for_session(&session_1).unwrap();
    assert_eq!(session_batches.len(), 2);
    let by_id = |id: &str| {
        session_batches
            .iter()
            .find(|b| b.batch_id == id)
            .unwrap()
            .clone()
    };
    let rev_b1 = by_id(&b1);
    assert_eq!(rev_b1.workspace_id, fx.workspace_id);
    assert_eq!(rev_b1.workspace_label, "ws");
    assert!(!rev_b1.workspace_removed);
    assert!(!rev_b1.relocation_read_only);
    assert_eq!(rev_b1.relocation_read_only_reason, None);

    let rev_b2 = by_id(&b2);
    assert_eq!(rev_b2.workspace_id, ws_b);
    assert_eq!(rev_b2.workspace_label, "backend");
    assert!(!rev_b2.workspace_removed);
    assert!(!rev_b2.relocation_read_only);
    assert_eq!(rev_b2.relocation_read_only_reason, None);

    // Verify review_batches_for_project covers B1, B2, B3 and excludes B4 from other project.
    let project_ids: Vec<_> = fx
        .review
        .batches_for_project(&project_id)
        .unwrap()
        .into_iter()
        .map(|b| b.batch_id)
        .collect();
    assert_eq!(project_ids.len(), 3);
    assert!(project_ids.contains(&b1));
    assert!(project_ids.contains(&b2));
    assert!(project_ids.contains(&b3));
    assert!(!project_ids.contains(&b4));

    // Soft-remove backend Workspace: historical batch stays reviewable and marked removed.
    fx.store.lock().unwrap().inject_failure_for_test(&format!(
        "UPDATE workspace SET removed_at = 55555 WHERE id = '{ws_b}'"
    ));
    let after_remove = fx.review.batches_for_session(&session_1).unwrap();
    let removed_b2 = after_remove.iter().find(|b| b.batch_id == b2).unwrap();
    assert!(removed_b2.workspace_removed);
    assert_eq!(removed_b2.workspace_label, "backend");
    let diff = fx.review.diff(&b2, "shared.txt").unwrap();
    assert!(matches!(diff.baseline, DiffSide::Text { ref text, .. } if text == "b-v1\n"));
}

/// 票 171（B8）：批次结果写入遭遇真实 `SQLITE_FULL`（通过 `PRAGMA max_page_count`）时，
/// `record_result_and_release_typed` 经 `CoreStore::observe_sqlite_error` 精确返回 `StorageErrorKind::DiskFull`
/// 并激活 `StorageFullGate`，不误判为 `IoOther` 或损坏只读。
#[tokio::test]
async fn record_result_and_release_classifies_sqlite_full_as_disk_full() {
    let fx = fx().await;
    fx.write("note.txt", "before\n");
    let batch = fx.open_batch();
    for i in 0..40 {
        fx.write(&format!("f{i}.txt"), &format!("payload-{i}\n"));
    }
    fx.store
        .lock()
        .unwrap()
        .inject_failure_for_test("PRAGMA max_page_count = 1;");
    let err =
        super::record_result_and_release_typed(&fx.store, &fx.blobs, &batch, &Redactor::default())
            .expect_err("max_page_count=1 must trigger SQLITE_FULL during batch result write");
    assert_eq!(
        err.kind,
        crate::storage_gate::StorageErrorKind::DiskFull,
        "batch settlement SQLITE_FULL must classify as DiskFull: {err:?}"
    );
    assert!(
        fx.store.lock().unwrap().storage_full().is_active(),
        "batch settlement DiskFull must activate StorageFullGate"
    );
}
