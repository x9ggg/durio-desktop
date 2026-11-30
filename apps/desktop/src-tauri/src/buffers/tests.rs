//! 未保存缓冲的保护：在临时目录、合成主目录与临时应用数据区上，经宿主入口 [`Buffers`] 与 [`Editor`] 保存草稿、
//! 强制退出后恢复（子进程以 SIGKILL 结束自己）、核对材料与磁盘状态，以及宿主写入前的门控与决定记录。

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use durio_protocol::app::{
    BufferDraft, BufferGateEvent, DiskState, DraftContent, FileContent, FileVersion, GateChoice,
    GateDecision, GateFile, LineEnding, OpenFile, OpenWorkspace, OpenedFile, PreviousExit,
    SaveFile, SaveOutcome, TextEncoding,
};
use sha2::{Digest, Sha256};

use super::*;
use crate::data_area::AppDataArea;
use crate::workspace::{ProtectedDirs, Workbench};

struct Fx {
    _base: Option<tempfile::TempDir>,
    data: PathBuf,
    ws: PathBuf,
    workspace_id: String,
    workbench: Arc<Workbench>,
    editor: Editor,
    buffers: Arc<Buffers>,
    events: Arc<Mutex<Vec<(String, serde_json::Value)>>>,
}

/// 宿主的一部分：在已取得的应用数据区上打开核心库，并以 `root/projects/ws` 为当前 Workspace。
async fn host_on(root: PathBuf, base: Option<tempfile::TempDir>, area: AppDataArea) -> Fx {
    let home = root.join("home");
    let ws = root.join("projects").join("ws");
    let area = Arc::new(area);
    let store = Arc::new(Mutex::new(CoreStore::open(area.clone()).unwrap().0));
    let workbench = Arc::new(Workbench::new(
        store.clone(),
        ProtectedDirs::new(&home, area.root()),
    ));
    let folder = ws.clone();
    let OpenWorkspace::Opened { view, .. } = workbench.open(async move { Ok(Some(folder)) }).await
    else {
        panic!("the workspace folder opens");
    };
    let events = Arc::new(Mutex::new(vec![]));
    let sink = events.clone();
    let buffers = Buffers::new(
        store,
        Arc::new(move |event: UiEvent| {
            let (name, payload) = event.into_event();
            sink.lock().unwrap().push((name.to_owned(), payload));
        }),
    );
    Fx {
        data: area.root().to_path_buf(),
        _base: base,
        ws,
        workspace_id: view.workspace.id,
        editor: Editor::new(
            workbench.clone(),
            crate::write_lease::WriteCoordinator::new(),
        ),
        workbench,
        buffers,
        events,
    }
}

async fn fx() -> Fx {
    let base = tempfile::tempdir().unwrap();
    let root = base.path().canonicalize().unwrap();
    std::fs::create_dir_all(root.join("home/Library/Keychains")).unwrap();
    std::fs::create_dir_all(root.join("projects/ws")).unwrap();
    let area = AppDataArea::acquire(&root.join("data")).unwrap();
    host_on(root, Some(base), area).await
}

impl Fx {
    fn put(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let path = self.ws.join(rel);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn opened(&self, rel: &str) -> OpenedFile {
        match self.editor.open(rel, false).unwrap() {
            OpenFile::Opened { file } => file,
            other => panic!("expected {rel} to open: {other:?}"),
        }
    }

    fn draft(&self, file: &OpenedFile, text: &str) -> BufferDraft {
        BufferDraft {
            workspace_id: self.workspace_id.clone(),
            path: file.path.clone(),
            target: file.target.clone(),
            base: file.version.clone(),
            encoding: TextEncoding::Utf8,
            eol: LineEnding::Lf,
            text: text.to_owned(),
        }
    }

    fn recover(&self) -> Vec<RecoveredDraft> {
        self.buffers
            .recover(&self.workspace_id, &self.editor)
            .unwrap()
    }

    fn store(&self) -> std::sync::MutexGuard<'_, CoreStore> {
        CoreStore::lock(self.workbench.store()).unwrap()
    }

    fn events(&self) -> Vec<(String, serde_json::Value)> {
        self.events.lock().unwrap().clone()
    }

    fn gate_events(&self) -> Vec<BufferGateEvent> {
        self.events()
            .into_iter()
            .filter(|(name, _)| name == durio_protocol::app::EVENT_BUFFER_GATE)
            .map(|(_, payload)| serde_json::from_value(payload).unwrap())
            .collect()
    }
}

fn version(bytes: &[u8]) -> FileVersion {
    FileVersion {
        sha256: Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
        size: bytes.len() as u64,
    }
}

fn intact(draft: &RecoveredDraft) -> &OpenedFile {
    match &draft.content {
        DraftContent::Intact { file } => file,
        other => panic!("expected intact recovery material: {other:?}"),
    }
}

fn text_of(file: &OpenedFile) -> &str {
    match &file.content {
        FileContent::Text { text, .. } => text,
        other => panic!("expected text: {other:?}"),
    }
}

// —— 草稿与强制退出后的恢复 ——

#[tokio::test]
async fn a_draft_follows_the_latest_edit_and_is_gone_once_the_buffer_is_saved_or_discarded() {
    let fx = fx().await;
    fx.put("notes.md", b"one\n");
    let file = fx.opened("notes.md");

    fx.buffers
        .put_draft(&fx.draft(&file, "one\ntwo\n"))
        .unwrap();
    fx.buffers
        .put_draft(&fx.draft(&file, "one\ntwo\nthree\n"))
        .unwrap();

    let [draft] = &fx.recover()[..] else {
        panic!("one draft per file");
    };
    assert_eq!(text_of(intact(draft)), "one\ntwo\nthree\n");

    fx.buffers
        .drop_draft(&fx.workspace_id, &file.target)
        .unwrap();
    assert_eq!(fx.recover(), vec![]);
    fx.buffers
        .drop_draft(&fx.workspace_id, &file.target)
        .unwrap();
    assert_eq!(fx.recover(), vec![], "forgetting a draft is idempotent");
}

#[tokio::test]
async fn a_draft_that_cannot_be_deleted_is_reported_and_remains_recoverable() {
    let fx = fx().await;
    let path = fx.put("notes.md", b"disk\n");
    let file = fx.opened("notes.md");
    fx.buffers.put_draft(&fx.draft(&file, "mine\n")).unwrap();
    fx.store().inject_failure_for_test(
        "CREATE TRIGGER no_drop BEFORE DELETE ON buffer_draft
         BEGIN SELECT RAISE(ABORT, 'injected: draft not deleted'); END;",
    );

    let failed = fx.buffers.drop_draft(&fx.workspace_id, &file.target);

    assert!(failed.unwrap_err().contains("injected: draft not deleted"));
    let [draft] = &fx.recover()[..] else {
        panic!("a failed deletion keeps the draft");
    };
    assert_eq!(text_of(intact(draft)), "mine\n");
    assert_eq!(std::fs::read(&path).unwrap(), b"disk\n");
}

#[tokio::test]
async fn a_draft_restores_the_normalized_buffer_line_endings_and_keeps_its_encoding() {
    let fx = fx().await;
    let disk = b"\xEF\xBB\xBFone\r\ntwo\nthree\r\n";
    let path = fx.put("mixed.md", disk);
    let file = fx.opened("mixed.md");
    assert!(matches!(
        file.content,
        FileContent::Text {
            mixed_eol: true,
            ..
        }
    ));

    // Monaco normalizes the model to its selected EOL before getValue() supplies the draft.
    for (eol, normalized) in [
        (LineEnding::Lf, "one\ntwo\nthree\nedited\n"),
        (LineEnding::Crlf, "one\r\ntwo\r\nthree\r\nedited\r\n"),
    ] {
        fx.buffers
            .put_draft(&BufferDraft {
                encoding: TextEncoding::Utf8Bom,
                eol,
                ..fx.draft(&file, normalized)
            })
            .unwrap();
        let [draft] = &fx.recover()[..] else {
            panic!("one draft per file");
        };
        assert_eq!(
            intact(draft).content,
            FileContent::Text {
                text: normalized.to_owned(),
                encoding: Some(TextEncoding::Utf8Bom),
                eol,
                mixed_eol: false,
                read_only: None,
            },
            "the restored buffer has its selected EOL, not the disk's mixed EOL warning"
        );
        assert_eq!(intact(draft).version, file.version);
        assert_eq!(
            draft.disk,
            DiskState::Present {
                version: file.version.clone()
            }
        );
        assert_eq!(std::fs::read(&path).unwrap(), disk, "recovery is read-only");
    }
}

#[tokio::test]
async fn a_draft_opened_through_a_link_keeps_its_path_and_target_when_the_link_moves() {
    let fx = fx().await;
    let original = fx.put("original.md", b"original\n");
    let other = fx.put("other.md", b"other\n");
    let link = fx.ws.join("alias.md");
    std::os::unix::fs::symlink(&original, &link).unwrap();
    let file = fx.opened("alias.md");
    assert_eq!(file.path, link.to_str().unwrap());
    assert_eq!(file.target, original.to_str().unwrap());
    fx.buffers
        .put_draft(&fx.draft(&file, "my unsaved changes\n"))
        .unwrap();

    assert_linked_draft(
        &fx,
        &file,
        DiskState::Present {
            version: file.version.clone(),
        },
    );
    std::fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink(&other, &link).unwrap();
    assert_linked_draft(
        &fx,
        &file,
        DiskState::Retargeted {
            now: other.to_str().unwrap().to_owned(),
        },
    );
    assert_eq!(std::fs::read(&original).unwrap(), b"original\n");
    assert_eq!(std::fs::read(&other).unwrap(), b"other\n");

    fx.buffers
        .drop_draft(&fx.workspace_id, &file.target)
        .unwrap();
    assert_eq!(fx.recover(), vec![], "forget uses the original real target");
}

fn assert_linked_draft(fx: &Fx, file: &OpenedFile, disk: DiskState) {
    let [draft] = &fx.recover()[..] else {
        panic!("the linked file has one draft");
    };
    assert_eq!(
        draft.path, file.path,
        "recovery keeps the opened symlink path"
    );
    assert_eq!(
        draft.target, file.target,
        "recovery keeps the original target"
    );
    let restored = intact(draft);
    assert_eq!(restored.path, file.path);
    assert_eq!(restored.target, file.target);
    assert_eq!(restored.in_workspace.as_deref(), Some("original.md"));
    assert_eq!(restored.version, file.version);
    assert_eq!(text_of(restored), "my unsaved changes\n");
    assert_eq!(draft.disk, disk, "recovery checks the opened link again");
}

/// 子进程：保存一份草稿后以 SIGKILL 结束自己（强制退出，没有任何退出处理）。
#[tokio::test]
#[ignore = "由 an_unsaved_buffer_survives_a_forced_exit_and_comes_back_with_its_disk_version 以子进程运行"]
async fn forced_exit_child_process() {
    let base = PathBuf::from(std::env::var("DURIO_TEST_BASE").unwrap());
    let area = AppDataArea::acquire(&base.join("data")).unwrap();
    let fx = host_on(base, None, area).await;
    let file = fx.opened("notes.md");
    if std::env::var_os("DURIO_TEST_QUIT_DISCARD").is_some() {
        cancel_quit_after_choosing_discard(&fx, &file).await;
        use durio_platform::Platform;
        let pid = std::process::id();
        let running = durio_platform::current()
            .running_process(pid)
            .unwrap()
            .unwrap();
        eprintln!(
            "test-owned child before SIGKILL: {:?}, exe={:?}, data={:?}",
            running.identity,
            std::env::current_exe().unwrap(),
            fx.data
        );
    } else {
        fx.buffers
            .put_draft(&fx.draft(&file, "one\nunsaved line\n"))
            .unwrap();
    }
    unsafe {
        libc::kill(libc::getpid(), libc::SIGKILL);
    }
}

async fn cancel_quit_after_choosing_discard(fx: &Fx, file: &OpenedFile) {
    use crate::lifecycle::Lifecycle;
    use crate::test_support::editor_bridge::EditorBridge;
    use serde_json::json;

    let mut frontend = EditorBridge::start(&fx.workspace_id, file);
    frontend.edit_without_a_draft("one\nunsaved line\n").await;
    let persisted = frontend.invoke(json!({ "kind": "flushDrafts" })).await;
    let commands: Vec<FrontendDraftCommand> =
        serde_json::from_value(persisted["outgoing"].clone()).unwrap();
    assert_eq!(
        commands.len(),
        1,
        "fixture INVALID: the debounce must finish a real put"
    );
    for command in commands {
        apply_frontend_draft(&fx.buffers, command);
    }
    assert_eq!(text_of(intact(&fx.recover()[0])), "one\nunsaved line\n");
    let life = Lifecycle::default();
    let id = life.request(Vec::new()).id.unwrap();
    let choice = frontend
        .invoke(json!({ "kind": "chooseQuitDiscard", "id": id }))
        .await;
    let commands: Vec<FrontendDraftCommand> =
        serde_json::from_value(choice["outgoing"].clone()).unwrap();
    for command in commands {
        apply_frontend_draft(&fx.buffers, command);
    }
    assert_eq!(
        life.cancel(&id).unwrap().phase,
        durio_protocol::lifecycle::QuitPhase::Idle
    );
    let canceled = frontend.invoke(json!({ "kind": "cancelQuit" })).await;
    assert_eq!(
        canceled["text"], "one\nunsaved line\n",
        "cancel kept the actual Monaco model"
    );
    assert_eq!(
        canceled["outgoing"],
        json!([]),
        "the clock did not flush another draft"
    );
    frontend.close().await;
}

#[tokio::test]
async fn an_unsaved_buffer_survives_a_forced_exit_and_comes_back_with_its_disk_version() {
    recover_after_forced_exit(false).await;
}

#[tokio::test]
async fn an_already_durable_draft_recovers_after_quit_discard_cancel_and_sigkill() {
    recover_after_forced_exit(true).await;
}

async fn recover_after_forced_exit(after_cancel: bool) {
    let base = tempfile::tempdir().unwrap();
    let root = base.path().canonicalize().unwrap();
    std::fs::create_dir_all(root.join("home/Library/Keychains")).unwrap();
    std::fs::create_dir_all(root.join("projects/ws")).unwrap();
    std::fs::write(root.join("projects/ws/notes.md"), b"one\n").unwrap();

    let mut command = std::process::Command::new(std::env::current_exe().unwrap());
    if after_cancel {
        command.env("DURIO_TEST_QUIT_DISCARD", "1");
    }
    let child = command
        .args([
            "--exact",
            "buffers::tests::forced_exit_child_process",
            "--ignored",
            "--nocapture",
        ])
        .env("DURIO_TEST_BASE", &root)
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    use std::os::unix::process::ExitStatusExt;
    assert_eq!(
        child.status.signal(),
        Some(libc::SIGKILL),
        "the child was killed, not exited: {:?}\n{}",
        child.status,
        String::from_utf8_lossy(&child.stderr)
    );

    if after_cancel {
        eprintln!(
            "child wait confirmed {:?}; {}",
            child.status,
            String::from_utf8_lossy(&child.stderr)
        );
    }
    let area = AppDataArea::reacquire(&root.join("data")).unwrap();
    assert!(
        matches!(area.previous_exit(), PreviousExit::Abnormal { .. }),
        "the next start sees the forced exit"
    );
    let fx = host_on(root, Some(base), area).await;
    if after_cancel {
        eprintln!(
            "reopened the same synthetic data area after SIGKILL: {:?}",
            fx.data
        );
    }
    let [draft] = &fx.recover()[..] else {
        panic!("the already durable draft was lost after SIGKILL (cancel={after_cancel})");
    };
    let file = intact(draft);
    assert_eq!(text_of(file), "one\nunsaved line\n");
    assert_eq!(
        file.version,
        version(b"one\n"),
        "with the disk version it was based on"
    );
    assert_eq!(file.target, fx.ws.join("notes.md").to_str().unwrap());
    assert_eq!(file.in_workspace.as_deref(), Some("notes.md"));
    assert_eq!(
        draft.disk,
        DiskState::Present {
            version: version(b"one\n")
        }
    );
    assert_eq!(
        std::fs::read(fx.ws.join("notes.md")).unwrap(),
        b"one\n",
        "recovery does not write the disk"
    );
}

#[tokio::test]
async fn a_recovered_draft_shows_a_newer_or_deleted_disk_and_never_overwrites_it() {
    let fx = fx().await;
    let changed = fx.put("changed.md", b"one\n");
    let deleted = fx.put("deleted.md", b"one\n");
    for rel in ["changed.md", "deleted.md"] {
        let file = fx.opened(rel);
        fx.buffers.put_draft(&fx.draft(&file, "mine\n")).unwrap();
    }
    std::fs::write(&changed, b"theirs\n").unwrap();
    std::fs::remove_file(&deleted).unwrap();

    let drafts = fx.recover();

    let disk: Vec<_> = drafts.iter().map(|d| d.disk.clone()).collect();
    assert_eq!(
        disk,
        vec![
            DiskState::Present {
                version: version(b"theirs\n")
            },
            DiskState::Deleted
        ]
    );
    for draft in &drafts {
        assert_eq!(intact(draft).version, version(b"one\n"), "the base is kept");
        assert_eq!(text_of(intact(draft)), "mine\n");
    }
    assert_eq!(std::fs::read(&changed).unwrap(), b"theirs\n");
    assert!(!deleted.exists());

    // 用恢复的缓冲保存仍按其依据核对：不会覆盖更新的磁盘内容。
    let file = intact(&drafts[0]);
    let outcome = fx
        .editor
        .save(&SaveFile {
            workspace_id: None,
            path: file.path.clone(),
            target: file.target.clone(),
            base: file.version.sha256.clone(),
            text: "mine\n".to_owned(),
            eol: LineEnding::Lf,
            decision: None,
        })
        .unwrap();
    assert!(matches!(outcome, SaveOutcome::Conflict { .. }));
    assert_eq!(std::fs::read(&changed).unwrap(), b"theirs\n");
}

#[tokio::test]
async fn damaged_recovery_material_is_reported_and_its_content_is_not_restored() {
    let fx = fx().await;
    fx.put("a.md", b"one\n");
    fx.put("b.md", b"one\n");
    for rel in ["a.md", "b.md"] {
        let file = fx.opened(rel);
        fx.buffers.put_draft(&fx.draft(&file, "mine\n")).unwrap();
    }
    fx.store().inject_failure_for_test(
        "UPDATE buffer_draft SET content = 'tampered' WHERE target LIKE '%/a.md';
         UPDATE buffer_draft SET encoding = 'latin1' WHERE target LIKE '%/b.md';",
    );

    let drafts = fx.recover();

    assert_eq!(drafts.len(), 2);
    for draft in &drafts {
        let DraftContent::Damaged { detail } = &draft.content else {
            panic!("damaged material is not restored: {draft:?}");
        };
        assert!(
            !detail.contains("tampered"),
            "the damaged content is not shown"
        );
    }
}

#[tokio::test]
async fn recovery_material_that_cannot_be_read_is_an_explicit_failure_not_an_empty_list() {
    let fx = fx().await;
    fx.put("a.md", b"one\n");
    let file = fx.opened("a.md");
    fx.buffers.put_draft(&fx.draft(&file, "mine\n")).unwrap();
    fx.store()
        .inject_failure_for_test("ALTER TABLE buffer_draft RENAME TO buffer_draft_lost;");

    let failed = fx.buffers.recover(&fx.workspace_id, &fx.editor);

    assert!(failed.is_err(), "{failed:?}");
}

#[tokio::test]
async fn a_draft_that_cannot_be_saved_is_reported() {
    let fx = fx().await;
    fx.put("a.md", b"one\n");
    let file = fx.opened("a.md");
    fx.store().inject_failure_for_test(
        "CREATE TRIGGER no_drafts BEFORE INSERT ON buffer_draft
         BEGIN SELECT RAISE(ABORT, 'injected: draft not saved'); END;",
    );

    let failed = fx.buffers.put_draft(&fx.draft(&file, "mine\n"));

    assert!(failed.unwrap_err().contains("injected: draft not saved"));
}

// —— 发送任务的门控决定与保存结果分开记录 ——

#[tokio::test]
async fn a_send_decision_is_recorded_apart_from_what_its_saves_actually_wrote() {
    let fx = fx().await;
    let path = fx.put("a.md", b"one\n");
    let file = fx.opened("a.md");
    std::fs::write(&path, b"changed outside\n").unwrap();

    let decision = fx
        .buffers
        .record_send(&GateDecision {
            workspace_id: fx.workspace_id.clone(),
            choice: GateChoice::Save,
            files: vec![GateFile {
                target: file.target.clone(),
                base: file.version.sha256.clone(),
            }],
        })
        .unwrap();
    let outcome = fx
        .editor
        .save(&SaveFile {
            workspace_id: None,
            path: file.path.clone(),
            target: file.target.clone(),
            base: file.version.sha256.clone(),
            text: "mine\n".to_owned(),
            eol: LineEnding::Lf,
            decision: Some(decision.clone()),
        })
        .unwrap();

    assert!(matches!(outcome, SaveOutcome::Conflict { .. }));
    let store = fx.store();
    let [recorded] = &store.decisions_for_test()[..] else {
        panic!("one decision");
    };
    assert_eq!(recorded.id, decision);
    assert_eq!(
        (recorded.occasion.as_str(), recorded.choice.as_deref()),
        ("sendTask", Some("save"))
    );
    assert_eq!(recorded.files[0].target, file.target);
    let [save] = &store.saves_for_test()[..] else {
        panic!("one save attempt");
    };
    assert_eq!(save.decision.as_deref(), Some(decision.as_str()));
    assert_eq!(save.written, None, "deciding to save is not having saved");
    assert!(save.outcome.as_deref().unwrap().contains("\"conflict\""));
}

#[tokio::test]
async fn a_send_decision_that_cannot_be_recorded_is_reported() {
    let fx = fx().await;
    fx.store().inject_failure_for_test(
        "CREATE TRIGGER no_decisions BEFORE INSERT ON buffer_decision
         BEGIN SELECT RAISE(ABORT, 'injected: decision not recorded'); END;",
    );

    let failed = fx.buffers.record_send(&GateDecision {
        workspace_id: fx.workspace_id.clone(),
        choice: GateChoice::DiskOnly,
        files: vec![],
    });

    assert!(
        failed
            .unwrap_err()
            .contains("injected: decision not recorded")
    );
}

// —— 宿主写入前的门控 ——

async fn prepare(
    buffers: &Arc<Buffers>,
    workspace: &str,
    targets: &[String],
) -> Result<bool, OverwriteFailure> {
    let editor = buffers
        .prepare_overwrite(workspace, None, targets, &mut OverwritePermit::default())
        .await?;
    Ok(editor.is_some())
}

#[tokio::test]
async fn an_in_flight_save_as_refuses_the_same_host_target_before_probing_the_editor() {
    use futures_util::FutureExt;

    let fx = fx().await;
    fx.buffers.bind_editor();
    let target = fx.ws.join("new.txt").display().to_string();
    let saving = fx.buffers.reserve_save_as(target.clone()).unwrap();

    let attempted =
        prepare(&fx.buffers, &fx.workspace_id, std::slice::from_ref(&target)).now_or_never();
    assert!(
        matches!(attempted, Some(Err(OverwriteFailure::Refused(detail))) if detail.contains("正在另存为"))
    );
    assert!(fx.gate_events().is_empty());

    drop(saving);
    assert!(fx.buffers.reserve_save_as(target).is_some());
}

#[tokio::test]
async fn a_host_write_over_clean_files_proceeds_without_asking_or_recording() {
    let fx = fx().await;
    let path = fx.put("a.md", b"one\n");

    let ready = prepare(
        &fx.buffers,
        &fx.workspace_id,
        &[path.to_str().unwrap().to_owned()],
    )
    .await
    .unwrap();

    assert!(ready);
    assert_eq!(fx.gate_events(), vec![]);
    assert_eq!(fx.store().decisions_for_test(), vec![]);
}

#[tokio::test(start_paused = true)]
async fn a_host_write_over_an_unsaved_buffer_waits_for_the_user_without_a_timeout() {
    let fx = fx().await;
    fx.put("a.md", b"one\n");
    fx.put("b.md", b"one\n");
    let dirty = fx.opened("a.md");
    let clean = fx.opened("b.md");
    fx.buffers.put_draft(&fx.draft(&dirty, "mine\n")).unwrap();

    let buffers = fx.buffers.clone();
    let workspace = fx.workspace_id.clone();
    let targets = vec![dirty.target.clone(), clean.target.clone()];
    let mut write = tokio::spawn(async move { prepare(&buffers, &workspace, &targets).await });
    // 一整天也不会替用户选择。
    tokio::time::sleep(Duration::from_secs(24 * 60 * 60)).await;
    assert!(
        tokio::time::timeout(Duration::from_millis(10), &mut write)
            .await
            .is_err(),
        "the write is still waiting"
    );

    let [BufferGateEvent::Asked { request }] = &fx.gate_events()[..] else {
        panic!("the UI is asked once: {:?}", fx.gate_events());
    };
    assert_eq!(
        request.files,
        vec![GateFile {
            target: dirty.target.clone(),
            base: dirty.version.sha256.clone()
        }],
        "only the file with an unsaved buffer is listed"
    );
    let [pending] = &fx.store().decisions_for_test()[..] else {
        panic!("the request is recorded before the user answers");
    };
    assert_eq!(
        (pending.occasion.as_str(), pending.choice.as_deref()),
        ("hostWrite", None)
    );

    fx.buffers
        .answer(&request.id, GateChoice::WriteFirst)
        .unwrap();
    assert!(!write.await.unwrap().unwrap());
    let [decided] = &fx.store().decisions_for_test()[..] else {
        panic!("one decision");
    };
    assert_eq!(decided.choice.as_deref(), Some("writeFirst"));
    assert!(
        fx.buffers.answer(&request.id, GateChoice::Discard).is_err(),
        "a decided request cannot be answered again"
    );
}

#[tokio::test]
async fn answers_that_do_not_belong_to_a_host_write_are_refused_and_it_keeps_waiting() {
    let fx = fx().await;
    fx.put("a.md", b"one\n");
    let dirty = fx.opened("a.md");
    fx.buffers.put_draft(&fx.draft(&dirty, "mine\n")).unwrap();
    let buffers = fx.buffers.clone();
    let workspace = fx.workspace_id.clone();
    let targets = vec![dirty.target.clone()];
    let write = tokio::spawn(async move { prepare(&buffers, &workspace, &targets).await });
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    let id = loop {
        if let [BufferGateEvent::Asked { request }] = &fx.gate_events()[..] {
            break request.id.clone();
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the UI was never asked"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    };

    for wrong in [
        GateChoice::DiskOnly,
        GateChoice::SaveAs,
        GateChoice::Cancel,
        GateChoice::Withdrawn,
    ] {
        assert!(fx.buffers.answer(&id, wrong).is_err(), "{wrong:?}");
    }
    assert!(
        fx.buffers
            .answer("no-such-request", GateChoice::Save)
            .is_err()
    );
    assert!(!write.is_finished());

    fx.buffers.answer(&id, GateChoice::Save).unwrap();
    assert!(!write.await.unwrap().unwrap());
    assert_eq!(
        fx.store().decisions_for_test()[0].choice.as_deref(),
        Some("save")
    );
}

#[tokio::test]
async fn a_host_write_that_stops_waiting_is_recorded_as_withdrawn_and_the_ui_is_told() {
    let fx = fx().await;
    fx.put("a.md", b"one\n");
    let dirty = fx.opened("a.md");
    fx.buffers.put_draft(&fx.draft(&dirty, "mine\n")).unwrap();

    let targets = [dirty.target.clone()];
    let waiting = prepare(&fx.buffers, &fx.workspace_id, &targets);
    // 写入方（例如已停止的 Run）不再等待。
    assert!(
        tokio::time::timeout(Duration::from_millis(50), waiting)
            .await
            .is_err()
    );

    let events = fx.gate_events();
    let [
        BufferGateEvent::Asked { request },
        BufferGateEvent::Withdrawn { id },
    ] = &events[..]
    else {
        panic!("asked, then withdrawn: {events:?}");
    };
    assert_eq!(&request.id, id);
    let [withdrawn] = &fx.store().decisions_for_test()[..] else {
        panic!("one decision");
    };
    assert_eq!(withdrawn.choice.as_deref(), Some("withdrawn"));
    assert!(fx.buffers.answer(id, GateChoice::Save).is_err());
}

#[tokio::test]
async fn a_host_write_gate_that_cannot_be_recorded_does_not_let_the_write_proceed() {
    let fx = fx().await;
    fx.put("a.md", b"one\n");
    let dirty = fx.opened("a.md");
    fx.buffers.put_draft(&fx.draft(&dirty, "mine\n")).unwrap();
    fx.store().inject_failure_for_test(
        "CREATE TRIGGER no_decisions BEFORE INSERT ON buffer_decision
         BEGIN SELECT RAISE(ABORT, 'injected: decision not recorded'); END;",
    );

    let failed = prepare(
        &fx.buffers,
        &fx.workspace_id,
        std::slice::from_ref(&dirty.target),
    )
    .await;

    assert!(failed.is_err(), "{failed:?}");
    assert_eq!(
        fx.gate_events(),
        vec![],
        "the UI is not asked about an unrecorded request"
    );
}

#[tokio::test]
async fn drafts_of_another_workspace_are_neither_recovered_nor_gated_here() {
    let fx = fx().await;
    fx.put("a.md", b"one\n");
    let file = fx.opened("a.md");
    fx.buffers.put_draft(&fx.draft(&file, "mine\n")).unwrap();
    let other = fx.ws.parent().unwrap().join("other");
    std::fs::create_dir_all(&other).unwrap();
    let OpenWorkspace::Opened { view, .. } =
        fx.workbench.open(async move { Ok(Some(other)) }).await
    else {
        panic!("the other folder opens");
    };

    assert_eq!(
        fx.buffers.recover(&view.workspace.id, &fx.editor).unwrap(),
        vec![]
    );
    assert!(
        prepare(
            &fx.buffers,
            &view.workspace.id,
            std::slice::from_ref(&file.target)
        )
        .await
        .unwrap()
    );
    let _ = &fx.data;
}

/// 真正的 followEditor 请求；持久化由本测试交给 Buffers，不用 Node 的数据库替身。
#[derive(serde::Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum FrontendDraftCommand {
    Put {
        draft: BufferDraft,
    },
    Drop {
        #[serde(rename = "workspaceId")]
        workspace_id: String,
        target: String,
    },
}

fn frontend_drafts(fx: &Fx, other_id: &str, files: &[OpenedFile]) -> Vec<FrontendDraftCommand> {
    let input = serde_json::json!({
        "workspaceId": fx.workspace_id, "otherId": other_id, "files": files,
    });
    let output = std::process::Command::new(crate::test_support::pinned_node())
        .arg(
            crate::test_support::repo_root()
                .join("apps/desktop/src-tauri/src/buffers/frontend-owner.fixture.ts"),
        )
        .arg(input.to_string())
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn apply_frontend_draft(buffers: &Buffers, command: FrontendDraftCommand) {
    match command {
        FrontendDraftCommand::Put { draft } => {
            buffers.put_draft(&draft).unwrap();
        }
        FrontendDraftCommand::Drop {
            workspace_id,
            target,
        } => {
            buffers.drop_draft(&workspace_id, &target).unwrap();
        }
    }
}

#[tokio::test]
async fn frontend_drafts_keep_their_workspace_when_the_store_is_reopened() {
    let mut fx = fx().await;
    fx.put("keep.md", b"one\n");
    fx.put("discard.md", b"one\n");
    let files = [fx.opened("keep.md"), fx.opened("discard.md")];
    let other = fx.ws.parent().unwrap().join("other");
    std::fs::create_dir_all(&other).unwrap();
    let OpenWorkspace::Opened { view, .. } =
        fx.workbench.open(async move { Ok(Some(other)) }).await
    else {
        panic!("the other folder opens");
    };
    let commands = frontend_drafts(&fx, &view.workspace.id, &files);
    assert_eq!(
        commands.len(),
        4,
        "two initial puts, a later edit and an explicit discard"
    );
    for command in commands {
        apply_frontend_draft(&fx.buffers, command);
    }
    let inactive_save = fx
        .editor
        .save(&SaveFile {
            workspace_id: None,
            path: files[0].path.clone(),
            target: files[0].target.clone(),
            base: files[0].version.sha256.clone(),
            text: "not written\n".into(),
            eol: LineEnding::Lf,
            decision: None,
        })
        .unwrap();
    assert_eq!(
        inactive_save,
        SaveOutcome::ReadOnly {
            reason: durio_protocol::app::ReadOnly::OutsideWorkspace
        }
    );
    let root = fx.ws.parent().unwrap().parent().unwrap().to_path_buf();
    let data = fx.data.clone();
    let base = fx._base.take();
    drop(fx);
    let area = AppDataArea::reacquire(&data).unwrap();
    let reopened = host_on(root, base, area).await;
    let recovered = reopened.recover();
    let [draft] = recovered.as_slice() else {
        panic!("only the retained buffer must recover under its original Workspace: {recovered:?}");
    };
    assert_eq!(draft.target, files[0].target);
    assert_eq!(
        text_of(intact(draft)),
        "latest edit\n",
        "the latest old-Workspace edit must survive reopening"
    );
    assert_eq!(intact(draft).version, files[0].version);
    assert_eq!(intact(draft).in_workspace.as_deref(), Some("keep.md"));
    assert_eq!(
        reopened
            .buffers
            .recover(&view.workspace.id, &reopened.editor)
            .unwrap(),
        vec![],
        "another Workspace must have no foreign drafts"
    );
    assert_eq!(std::fs::read(&files[0].path).unwrap(), b"one\n");
    assert_eq!(std::fs::read(&files[1].path).unwrap(), b"one\n");
}
