//! Change Batch 与基线的持久记录：两段式、回读、阻止、收束、写入失败与旧库升级。

use std::path::PathBuf;
use std::sync::Arc;

use durio_protocol::app::{ExclusionRule, GapReason, RunDetail, SchemaChange, StoreStartup};

use super::*;
use crate::baseline::capture;
use crate::data_area::AppDataArea;
use crate::redact::Redactor;
use crate::store::MIGRATIONS;
use crate::store::runs::tests::{Fx, accept, fx};

fn root(fx: &Fx) -> PathBuf {
    fx._project.path().canonicalize().unwrap()
}

fn captured(fx: &Fx) -> Capture {
    capture(&root(fx), &Redactor::default(), &fx.blobs, &|_| {}).unwrap()
}

#[tokio::test]
async fn upgrading_old_checkpoints_keeps_their_contents_and_restores_without_inventing_git() {
    use durio_protocol::app::{
        AcceptScope, ConflictChoice, RestoreChanges, RestoreOutcome, RestoreState,
    };
    let fx = crate::review::tests::fx().await;
    let git = crate::test_support::git::GitFixture::new();
    git.git_at(&fx.ws, &["init", "-b", "main"]);
    git.git_at(&fx.ws, &["config", "user.name", "Fixture"]);
    git.git_at(&fx.ws, &["config", "user.email", "fixture@example.invalid"]);
    fx.write("legacy.txt", "legacy baseline\n");
    git.git_at(&fx.ws, &["add", "."]);
    git.git_at(&fx.ws, &["commit", "-m", "legacy history"]);
    let batch = fx.open_batch();
    fx.write("legacy.txt", "legacy result\n");
    fx.settle(&batch);
    let before = fx.reviews();
    let previous = MIGRATIONS
        .iter()
        .position(|sql| sql.contains("ADD COLUMN git_capture"))
        .unwrap();
    {
        let mut old = fx.store.lock().unwrap();
        old.revert_blob_reference_indexes_for_test();
        old.inject_failure_for_test(&format!(
            "DROP TRIGGER run_turn_seq; DROP INDEX run_task_turn; DROP INDEX run_workspace;
             ALTER TABLE run DROP COLUMN turn_seq;
             ALTER TABLE workspace_rule DROP COLUMN disabled;
             DROP TABLE git_panel_operation;
             ALTER TABLE tool_call DROP COLUMN git_effects;
             ALTER TABLE code_checkpoint DROP COLUMN git_capture; PRAGMA user_version = {previous};"
        ));
        let (upgraded, startup) = CoreStore::open(old._area.clone()).unwrap();
        assert!(
            matches!(startup, StoreStartup::Ready { schema: SchemaChange::Upgraded { from, .. }, .. } if from as usize == previous)
        );
        *old = upgraded;
        assert_eq!(
            old.run_detail(&fx.run_id).unwrap().unwrap().change_batches[0]
                .baseline
                .as_ref()
                .unwrap()
                .git_capture,
            None
        );
    }
    assert_eq!(
        fx.reviews(),
        before,
        "migration must retain every legacy review and checkpoint version"
    );
    let restore = crate::restore::Restore::new(
        fx.store.clone(),
        fx.blobs.clone(),
        crate::buffers::Buffers::new(fx.store.clone(), Arc::new(|_| {})),
        crate::write_lease::WriteCoordinator::new(),
    );
    assert_eq!(
        restore.precheck(&batch).unwrap(),
        durio_protocol::git::RestoreGitCheck::Unrecorded
    );
    let outcome = restore
        .restore(&RestoreChanges {
            batch_id: batch,
            scope: AcceptScope::Batch,
            paths: vec![],
            on_conflict: ConflictChoice::HoldBatch,
        })
        .await
        .unwrap();
    assert!(
        matches!(outcome, RestoreOutcome::Done { restore } if restore.state == RestoreState::Restored)
    );
    assert_eq!(
        std::fs::read(fx.ws.join("legacy.txt")).unwrap(),
        b"legacy baseline\n"
    );
}

fn detail(fx: &Fx, run_id: &str) -> RunDetail {
    fx.store.run_detail(run_id).unwrap().unwrap()
}

#[test]
fn a_batch_is_recorded_before_its_baseline_and_reads_back_with_its_version_and_protection_scope() {
    let mut fx = fx();
    let run = accept(&mut fx, "r1");
    let ws = root(&fx);
    std::fs::write(ws.join("notes.md"), b"user notes\n").unwrap();
    std::fs::create_dir_all(ws.join("node_modules/x")).unwrap();
    std::os::unix::fs::symlink("notes.md", ws.join("alias")).unwrap();

    let batch = fx.store.begin_change_batch(&run.id).unwrap();
    let [capturing] = &detail(&fx, &run.id).change_batches[..] else {
        panic!("one batch");
    };
    assert_eq!(
        (capturing.id.as_str(), capturing.seq, capturing.state),
        (batch.as_str(), 1, ChangeBatchState::Capturing)
    );
    assert_eq!(capturing.workspace_id, fx.workspace_id);
    assert_eq!((capturing.ended_at, &capturing.baseline), (None, &None));

    let capture = captured(&fx);
    let checkpoint = fx
        .store
        .record_baseline(&batch, ws.to_str().unwrap(), &capture)
        .unwrap();

    let [open] = &detail(&fx, &run.id).change_batches[..] else {
        panic!("one batch");
    };
    assert_eq!((open.state, open.ended_at), (ChangeBatchState::Open, None));
    let baseline = open.baseline.as_ref().unwrap();
    assert_eq!(baseline.checkpoint_id, checkpoint);
    assert_eq!(baseline.root_path, ws.to_str().unwrap());
    assert!(baseline.captured_at >= open.opened_at);
    assert_eq!(
        (
            baseline.files,
            baseline.directories,
            baseline.symlinks,
            baseline.bytes
        ),
        (1, 0, 1, 11)
    );
    assert_eq!(
        baseline.exclusions,
        [ProtectionExclusion {
            path: "node_modules".into(),
            rule: ExclusionRule::Dependencies
        }]
    );
    assert_eq!(baseline.gaps, []);

    let entry = fx
        .store
        .baseline_entry(&checkpoint, "notes.md")
        .unwrap()
        .unwrap();
    let BaselineObject::File { blob_id, byte_len } = &entry.object else {
        panic!("a file: {entry:?}");
    };
    assert_eq!(fx.blobs.get(blob_id).unwrap(), b"user notes\n");
    assert_eq!(*byte_len, 11);
    assert_eq!(entry.mode, 0o644);
    assert_eq!(
        fx.store
            .baseline_entry(&checkpoint, "alias")
            .unwrap()
            .unwrap()
            .object,
        BaselineObject::Symlink {
            target: "notes.md".into()
        }
    );
    assert_eq!(
        fx.store.baseline_entry(&checkpoint, "missing").unwrap(),
        None
    );
    assert_eq!(
        fx.store.baseline_paths(&checkpoint).unwrap(),
        ["alias", "notes.md"]
    );

    let second = fx.store.begin_change_batch(&run.id).unwrap();
    let batches = detail(&fx, &run.id).change_batches;
    assert_eq!(batches[1].id, second);
    assert_eq!(batches[1].seq, 2, "numbered within the Run");
}

#[test]
fn an_incomplete_baseline_blocks_its_batch_and_keeps_every_gap() {
    let mut fx = fx();
    let run = accept(&mut fx, "r1");
    let ws = root(&fx);
    std::fs::write(ws.join(".env"), b"KEY=sk-secret-for-batch-test\n").unwrap();
    std::fs::write(ws.join("ok.txt"), b"fine").unwrap();
    let secrets = Redactor::new(["sk-secret-for-batch-test".to_owned()]);
    let capture = capture(&ws, &secrets, &fx.blobs, &|_| {}).unwrap();
    assert!(!capture.complete());

    let batch = fx.store.begin_change_batch(&run.id).unwrap();
    fx.store
        .record_baseline(&batch, ws.to_str().unwrap(), &capture)
        .unwrap();

    let [blocked] = &detail(&fx, &run.id).change_batches[..] else {
        panic!("one batch");
    };
    assert_eq!(blocked.state, ChangeBatchState::Blocked);
    assert!(blocked.ended_at.is_some(), "a blocked batch holds nothing");
    let baseline = blocked.baseline.as_ref().unwrap();
    assert_eq!(
        baseline.gaps,
        [ProtectionGap {
            path: ".env".into(),
            reason: GapReason::SecretContent
        }]
    );
    assert_eq!(
        baseline.files, 1,
        "what could be protected is still recorded"
    );
}

#[test]
fn releasing_ends_open_and_capturing_batches_and_a_late_baseline_does_not_reopen_one() {
    let mut fx = fx();
    let run = accept(&mut fx, "r1");
    let ws = root(&fx);
    let opened = fx.store.begin_change_batch(&run.id).unwrap();
    fx.store
        .record_baseline(&opened, ws.to_str().unwrap(), &captured(&fx))
        .unwrap();
    let still_capturing = fx.store.begin_change_batch(&run.id).unwrap();

    fx.store.release_change_batches(&run.id).unwrap();
    let late = fx
        .store
        .record_baseline(&still_capturing, ws.to_str().unwrap(), &captured(&fx))
        .unwrap();

    let batches = detail(&fx, &run.id).change_batches;
    assert_eq!(
        batches.iter().map(|b| b.state).collect::<Vec<_>>(),
        [ChangeBatchState::Released, ChangeBatchState::Released]
    );
    assert!(batches.iter().all(|b| b.ended_at.is_some()));
    assert_eq!(
        batches[1]
            .baseline
            .as_ref()
            .map(|b| b.checkpoint_id.as_str()),
        Some(late.as_str()),
        "the baseline it did capture is kept"
    );
    assert!(
        fx.store
            .record_baseline(&still_capturing, ws.to_str().unwrap(), &captured(&fx))
            .is_err(),
        "a batch has one baseline"
    );
}

#[test]
fn a_baseline_that_cannot_be_written_leaves_the_batch_capturing_and_no_partial_checkpoint() {
    let mut fx = fx();
    let run = accept(&mut fx, "r1");
    let ws = root(&fx);
    std::fs::write(ws.join("a.txt"), b"a").unwrap();
    std::fs::create_dir(ws.join(".git")).unwrap();
    let capture = captured(&fx);
    let batch = fx.store.begin_change_batch(&run.id).unwrap();
    fx.store.inject_failure_for_test(
        "CREATE TRIGGER fail_exclusion BEFORE INSERT ON checkpoint_exclusion
         BEGIN SELECT RAISE(ABORT, 'injected checkpoint write failure'); END;",
    );

    let result = fx
        .store
        .record_baseline(&batch, ws.to_str().unwrap(), &capture);

    assert!(result.is_err());
    let [batch] = &detail(&fx, &run.id).change_batches[..] else {
        panic!("one batch");
    };
    assert_eq!(
        (batch.state, &batch.baseline),
        (ChangeBatchState::Capturing, &None)
    );
    for table in [
        "code_checkpoint",
        "checkpoint_entry",
        "checkpoint_exclusion",
    ] {
        assert_eq!(fx.store.row_count_for_test(table), 0, "{table}");
    }
}

#[test]
fn a_batch_needs_a_recorded_run() {
    let mut fx = fx();

    assert!(fx.store.begin_change_batch("no-such-run").is_err());
    assert_eq!(fx.store.row_count_for_test("change_batch"), 0);
}

/// 上一版本的库没有批次与检查点：升级保留已有 Run，它们没有批次，不补造基线；升级后照常建立新批次。
/// 上一版本的库由当前库去掉本迁移新增的表得到（本迁移只新增表）；其后票 69 的迁移（`model_settings` 表与
/// `run.credential_source` 列）、票 55 的迁移（`tool_call.execution_grant` 列）与票 51 的迁移（`buffer_draft`、
/// `buffer_decision`、`file_save` 表）一并去掉，升级时依次重做；票 60 的 `turn_context` 表与 `turn.prompt_blob`
/// 列同样去掉（`buffer_decision.turn_id` 随表一起去掉）；票 61 的 `tool_step` 表、票 67 的 `verification_plan`／`verification_check` 表与票 68 的三张表亦然。
#[test]
fn upgrading_the_previous_core_store_keeps_its_runs_and_makes_up_no_baseline() {
    let previous = MIGRATIONS
        .iter()
        .position(|sql| sql.contains("-- 票 53："))
        .unwrap();
    let mut old = fx();
    accept(&mut old, "old-run");
    old.store.revert_service_price_identity_for_test();
    old.store.inject_failure_for_test(&format!(
        "DROP TABLE exchange_rate; DROP TABLE price_rule;
         ALTER TABLE tool_call DROP COLUMN process_started; ALTER TABLE tool_call DROP COLUMN handed_over_at;
         ALTER TABLE run DROP COLUMN reconciled_at;
         ALTER TABLE attempt DROP COLUMN late_usage; ALTER TABLE attempt DROP COLUMN abandoned_at;
         DROP TABLE model_service_change; DROP TABLE model_service; ALTER TABLE model_settings DROP COLUMN service_id;
         ALTER TABLE run DROP COLUMN model_source; ALTER TABLE run DROP COLUMN model_parameters;
         DROP TABLE repair_grant; DROP TABLE verification_gap_acceptance; DROP TABLE verification_confirmation;
         DROP TABLE verification_check; DROP TABLE verification_plan;
         DROP TABLE tool_step; DROP TABLE background_job; DROP TABLE terminal_instance; DROP TABLE terminal_session;
         DROP TABLE restore_item; DROP TABLE checkpoint_restore;
         ALTER TABLE run DROP COLUMN stop_requested_at; ALTER TABLE run DROP COLUMN stop_reason;
         ALTER TABLE tool_call DROP COLUMN host_stop; ALTER TABLE tool_call DROP COLUMN process_leader;
         ALTER TABLE tool_call DROP COLUMN collection; ALTER TABLE approval DROP COLUMN revoked_at;
         ALTER TABLE workspace_rule DROP COLUMN removed_at;
         DROP TABLE turn_context; ALTER TABLE turn DROP COLUMN prompt_blob;
         DROP TABLE change_acceptance; DROP TABLE change_batch_result;
         DROP TABLE change_batch; DROP TABLE checkpoint_gap; DROP TABLE checkpoint_exclusion;
         DROP TABLE checkpoint_entry; DROP TABLE code_checkpoint;
         DROP TABLE model_settings; ALTER TABLE run DROP COLUMN credential_source;
         ALTER TABLE tool_call DROP COLUMN execution_grant;
         DROP TABLE file_save; DROP TABLE buffer_decision; DROP TABLE buffer_draft;
         DROP TABLE file_operation;
         DROP TABLE run_event_gap; DROP TABLE run_event; DROP TABLE command_receipt;
         DROP TABLE workspace_rule; DROP TABLE workspace_rule_set; DROP TABLE approval;
         ALTER TABLE tool_call DROP COLUMN access_sources;
         DROP TABLE run_control; DROP INDEX run_pause_open; DROP TABLE run_pause;
         PRAGMA user_version = {previous};"
    ));
    let Fx {
        _data: data,
        _project: project,
        store,
        blobs,
        workspace_id,
    } = old;
    drop((store, blobs));

    let area = Arc::new(AppDataArea::reacquire(data.path()).unwrap());
    let (store, ready) = CoreStore::open(area.clone()).unwrap();

    assert!(
        matches!(&ready, StoreStartup::Ready { schema: SchemaChange::Upgraded { from, .. }, .. } if *from as usize == previous),
        "{ready:?}"
    );
    let kept = store.run_detail("old-run").unwrap().unwrap();
    assert_eq!(
        kept.change_batches,
        [],
        "no baseline is made up for an earlier Run"
    );
    let mut fx = Fx {
        _data: data,
        _project: project,
        store,
        blobs: crate::blob_store::BlobStore::new(area),
        workspace_id,
    };
    let run = accept(&mut fx, "after-upgrade");
    let batch = fx.store.begin_change_batch(&run.id).unwrap();
    assert_eq!(detail(&fx, &run.id).change_batches[0].id, batch);
}

/// 基线内容只按登记的内容标识交出：被改动或缺失的 Blob 报错，不以其他字节冒充原版本。
#[test]
fn baseline_content_reads_back_only_while_it_matches_its_recorded_identity() {
    use crate::baseline::file_content;
    use crate::blob_store::GetFault;
    let mut fx = fx();
    let run = accept(&mut fx, "r1");
    let ws = root(&fx);
    std::fs::write(ws.join("a.txt"), b"original bytes").unwrap();
    std::fs::create_dir(ws.join("dir")).unwrap();
    let batch = fx.store.begin_change_batch(&run.id).unwrap();
    let capture = captured(&fx);
    let checkpoint = fx
        .store
        .record_baseline(&batch, ws.to_str().unwrap(), &capture)
        .unwrap();
    let Fx { store, blobs, .. } = fx;
    let store = std::sync::Mutex::new(store);
    let read = |path: &str| file_content(&store, &blobs, &checkpoint, path);

    assert_eq!(
        read("a.txt").unwrap().as_deref(),
        Some(&b"original bytes"[..])
    );
    assert_eq!(read("dir").unwrap(), None, "a directory has no content");
    assert_eq!(read("never-there").unwrap(), None);

    blobs.set_get_fault_for_test(Some(GetFault::Corrupt));
    let corrupt = read("a.txt").unwrap_err();
    assert!(corrupt.contains("内容与标识不符"), "{corrupt}");
    blobs.set_get_fault_for_test(None);

    let EntryKind::File(blob) = &capture
        .entries
        .iter()
        .find(|e| e.path == "a.txt")
        .unwrap()
        .kind
    else {
        panic!("a file");
    };
    std::fs::remove_file(blobs.path_for_test(blob.id())).unwrap();
    assert!(
        read("a.txt").is_err(),
        "missing content is not read as absent"
    );
}

/// 读不懂的缺口记录报错，不当作没有缺口（否则不完整的基线会显示为完整）。
#[test]
fn an_unreadable_gap_record_is_an_error_not_a_complete_baseline() {
    let mut fx = fx();
    let run = accept(&mut fx, "r1");
    let ws = root(&fx);
    std::fs::write(ws.join(".env"), b"KEY=sk-secret-for-batch-test\n").unwrap();
    let secrets = Redactor::new(["sk-secret-for-batch-test".to_owned()]);
    let capture = capture(&ws, &secrets, &fx.blobs, &|_| {}).unwrap();
    let batch = fx.store.begin_change_batch(&run.id).unwrap();
    fx.store
        .record_baseline(&batch, ws.to_str().unwrap(), &capture)
        .unwrap();
    fx.store.inject_failure_for_test(
        "UPDATE checkpoint_gap SET reason = '{\"kind\":\"somethingNew\"}'",
    );

    let read = fx.store.run_detail(&run.id);

    assert!(read.is_err(), "{read:?}");
}
