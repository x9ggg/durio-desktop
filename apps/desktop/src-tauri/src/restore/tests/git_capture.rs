use super::*;
use crate::test_support::git::GitFixture;
use durio_protocol::git::{GitCapture, RestoreGitCheck};

fn repository(fx: &Fx) -> GitFixture {
    let git = GitFixture::new();
    git.git_at(&fx.r.ws, &["init", "-b", "main"]);
    git.git_at(&fx.r.ws, &["config", "user.name", "Fixture"]);
    git.git_at(
        &fx.r.ws,
        &["config", "user.email", "fixture@example.invalid"],
    );
    git
}

#[tokio::test]
async fn a_batch_keeps_its_captured_git_position_after_a_branch_switch() {
    let fx = fx().await;
    let git = repository(&fx);
    fx.r.write("file.txt", "baseline\n");
    git.git_at(&fx.r.ws, &["add", "."]);
    git.git_at(&fx.r.ws, &["commit", "-m", "baseline"]);
    let head = git.git_at(&fx.r.ws, &["rev-parse", "HEAD"]);
    let batch = fx.r.open_batch();
    let before = serde_json::to_value(
        fx.r.store
            .lock()
            .unwrap()
            .run_detail(&fx.r.run_id)
            .unwrap()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        before["changeBatches"][0]["baseline"]["gitCapture"],
        serde_json::json!({"branch": "main", "head": head}),
        "a batch must expose its captured branch and HEAD through its baseline"
    );
    fx.r.write("file.txt", "agent\n");
    fx.r.settle(&batch);
    git.git_at(&fx.r.ws, &["switch", "-c", "other"]);
    assert_eq!(
        serde_json::to_value(fx.restore.precheck(&batch).unwrap()).unwrap(),
        serde_json::json!({
            "state": "changed", "headChanged": false,
            "captured": { "branch": "main", "head": head },
            "current": { "branch": "other", "head": head }
        }),
        "a different branch must be disclosed without claiming a different HEAD"
    );
    let after = serde_json::to_value(
        fx.r.store
            .lock()
            .unwrap()
            .run_detail(&fx.r.run_id)
            .unwrap()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        before["changeBatches"][0]["baseline"], after["changeBatches"][0]["baseline"],
        "switching branches must not rewrite the captured checkpoint"
    );
    assert_eq!(
        fx.whole(&batch, ConflictChoice::HoldBatch).await.state,
        RestoreState::Restored
    );
    assert_eq!(fx.bytes("file.txt").unwrap(), b"baseline\n");
}

#[tokio::test]
async fn another_head_is_disclosed_before_restore_without_refusing_unchanged_files() {
    let fx = fx().await;
    let git = repository(&fx);
    fx.r.write("file.txt", "baseline\n");
    git.git_at(&fx.r.ws, &["add", "."]);
    git.git_at(&fx.r.ws, &["commit", "-m", "baseline"]);
    let head = git.git_at(&fx.r.ws, &["rev-parse", "HEAD"]);
    let batch = fx.r.open_batch();
    fx.r.write("file.txt", "agent\n");
    fx.r.settle(&batch);
    git.git_at(&fx.r.ws, &["switch", "-c", "other"]);
    git.git_at(&fx.r.ws, &["commit", "--allow-empty", "-m", "another HEAD"]);
    let current = git.git_at(&fx.r.ws, &["rev-parse", "HEAD"]);
    let index = fs::read(fx.r.ws.join(".git/index")).unwrap();

    assert_eq!(
        fx.restore.precheck(&batch).unwrap(),
        RestoreGitCheck::Changed {
            head_changed: true,
            captured: GitCapture {
                branch: Some("main".into()),
                head: Some(head)
            },
            current: Some(GitCapture {
                branch: Some("other".into()),
                head: Some(current.clone())
            }),
        },
        "restore precheck must expose both positions before any file is written"
    );
    assert_eq!(
        fx.bytes("file.txt").unwrap(),
        b"agent\n",
        "precheck is read only"
    );
    assert!(fx.records().is_empty());
    assert_eq!(
        fx.whole(&batch, ConflictChoice::HoldBatch).await.state,
        RestoreState::Restored,
        "HEAD difference alone is not a file conflict"
    );
    assert_eq!(fx.bytes("file.txt").unwrap(), b"baseline\n");
    assert_eq!(
        fs::read(fx.r.ws.join(".git/index")).unwrap(),
        index,
        "restore preserves index bytes"
    );
    assert_eq!(git.git_at(&fx.r.ws, &["rev-parse", "HEAD"]), current);
}

#[tokio::test]
async fn files_changed_on_another_head_still_hold_the_whole_restore() {
    let fx = fx().await;
    let git = repository(&fx);
    fx.r.write("file.txt", "baseline\n");
    fx.r.write("other.txt", "baseline other\n");
    git.git_at(&fx.r.ws, &["add", "."]);
    git.git_at(&fx.r.ws, &["commit", "-m", "baseline"]);
    let batch = fx.r.open_batch();
    fx.r.write("file.txt", "agent\n");
    fx.r.write("other.txt", "agent other\n");
    fx.r.settle(&batch);
    git.git_at(&fx.r.ws, &["switch", "-c", "other"]);
    fx.r.write("file.txt", "later work\n");
    git.git_at(&fx.r.ws, &["add", "file.txt"]);
    git.git_at(&fx.r.ws, &["commit", "-m", "later change"]);
    let index = fs::read(fx.r.ws.join(".git/index")).unwrap();
    assert!(matches!(
        fx.restore.precheck(&batch).unwrap(),
        RestoreGitCheck::Changed { .. }
    ));
    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;
    assert_eq!(record.state, RestoreState::Held);
    assert!(matches!(
        conflict_of(&record, "file.txt"),
        RestoreConflict::ChangedSince { .. }
    ));
    assert_eq!(fx.bytes("file.txt").unwrap(), b"later work\n");
    assert_eq!(fx.bytes("other.txt").unwrap(), b"agent other\n");
    assert_eq!(fs::read(fx.r.ws.join(".git/index")).unwrap(), index);
}

#[tokio::test]
async fn unavailable_or_non_git_capture_does_not_block_a_batch_or_invent_a_position() {
    for corrupt in [false, true] {
        let fx = fx().await;
        let git = repository(&fx);
        if corrupt {
            fs::write(fx.r.ws.join(".git/HEAD"), "invalid HEAD\n").unwrap();
        } else {
            fs::remove_dir_all(fx.r.ws.join(".git")).unwrap();
        }
        fx.r.write("file.txt", "baseline\n");
        let batch = fx.r.open_batch();
        let baseline =
            fx.r.store
                .lock()
                .unwrap()
                .run_detail(&fx.r.run_id)
                .unwrap()
                .unwrap()
                .change_batches[0]
                .baseline
                .clone()
                .unwrap();
        assert_eq!(
            baseline.git_capture, None,
            "unknown HEAD must not be invented"
        );
        fx.r.write("file.txt", "agent\n");
        fx.r.settle(&batch);
        assert_eq!(
            fx.restore.precheck(&batch).unwrap(),
            RestoreGitCheck::Unrecorded
        );
        assert_eq!(
            fx.whole(&batch, ConflictChoice::HoldBatch).await.state,
            RestoreState::Restored
        );
        assert_eq!(fx.bytes("file.txt").unwrap(), b"baseline\n");
        drop(git);
    }
}

#[tokio::test]
async fn unborn_detached_and_result_checkpoints_keep_their_actual_capture_positions() {
    let fx = fx().await;
    let git = repository(&fx);
    fx.r.write("file.txt", "baseline\n");
    let batch = fx.r.open_batch();
    let baseline =
        fx.r.store
            .lock()
            .unwrap()
            .run_detail(&fx.r.run_id)
            .unwrap()
            .unwrap()
            .change_batches[0]
            .baseline
            .clone()
            .unwrap();
    assert_eq!(
        baseline.git_capture,
        Some(GitCapture {
            branch: Some("main".into()),
            head: None
        })
    );
    assert_eq!(
        fx.restore.precheck(&batch).unwrap(),
        RestoreGitCheck::Unchanged
    );
    git.git_at(&fx.r.ws, &["add", "."]);
    git.git_at(&fx.r.ws, &["commit", "-m", "first commit"]);
    let head = git.git_at(&fx.r.ws, &["rev-parse", "HEAD"]);
    git.git_at(&fx.r.ws, &["switch", "--detach"]);
    fx.r.write("file.txt", "agent\n");
    fx.r.settle(&batch);
    let result = fx.r.reviews()[0].result.clone().unwrap();
    assert_eq!(
        fx.r.store
            .lock()
            .unwrap()
            .checkpoint_git_capture(&result.checkpoint_id)
            .unwrap(),
        Some(GitCapture {
            branch: None,
            head: Some(head.clone())
        })
    );
    assert_eq!(
        fx.restore.precheck(&batch).unwrap(),
        RestoreGitCheck::Changed {
            head_changed: true,
            captured: baseline.git_capture.unwrap(),
            current: Some(GitCapture {
                branch: None,
                head: Some(head)
            }),
        }
    );
}

#[tokio::test]
async fn precheck_reports_missing_or_unreadable_git_without_reusing_old_status() {
    let fx = fx().await;
    let _git = repository(&fx);
    fx.r.write("file.txt", "baseline\n");
    let batch = fx.r.open_batch();
    fs::write(fx.r.ws.join(".git/HEAD"), "broken HEAD\n").unwrap();
    assert!(
        matches!(fx.restore.precheck(&batch).unwrap(), RestoreGitCheck::Unavailable { detail } if !detail.is_empty())
    );
    fs::remove_dir_all(fx.r.ws.join(".git")).unwrap();
    assert_eq!(
        fx.restore.precheck(&batch).unwrap(),
        RestoreGitCheck::Changed {
            head_changed: true,
            captured: GitCapture {
                branch: Some("main".into()),
                head: None
            },
            current: None,
        },
        "a removed unborn repository is not an unchanged HEAD"
    );
    fx.r.replace_workspace_root(true);
    assert!(
        matches!(
            fx.restore.precheck(&batch).unwrap(),
            RestoreGitCheck::Unavailable { .. }
        ),
        "precheck must not read Git metadata through a replaced Workspace root"
    );
    assert!(
        fx.restore
            .precheck("unknown-batch")
            .unwrap_err()
            .contains("批次不存在")
    );
}
