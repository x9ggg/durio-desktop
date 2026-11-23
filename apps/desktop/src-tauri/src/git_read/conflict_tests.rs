use super::*;
use crate::test_support::git::GitFixture;
use serde_json::{Value, json};

fn divergent() -> GitFixture {
    let repo = GitFixture::new();
    for (path, text) in [
        ("src/text", "base\n"),
        ("src/binary", "base\0"),
        ("src/deleted", "base\n"),
        ("outside", "base\n"),
        ("src/nested/hidden", "base\n"),
    ] {
        repo.write(path, text);
    }
    repo.commit();
    repo.git(&["switch", "-c", "topic"]);
    for (path, text) in [
        ("src/text", "incoming\n"),
        ("src/binary", "incoming\0"),
        ("src/deleted", "incoming\n"),
        ("src/added", "incoming\n"),
        ("outside", "incoming\n"),
        ("src/nested/hidden", "incoming\n"),
    ] {
        repo.write(path, text);
    }
    repo.commit();
    repo.git(&["switch", "main"]);
    for (path, text) in [
        ("src/text", "current\n"),
        ("src/binary", "current\0"),
        ("src/added", "current\n"),
        ("outside", "current\n"),
        ("src/nested/hidden", "current\n"),
    ] {
        repo.write(path, text);
    }
    repo.git(&["rm", "src/deleted"]);
    repo.commit();
    repo
}

async fn opened(repo: &GitFixture) -> (crate::workspace::Workbench, String) {
    let workbench = repo.workbench();
    let durio_protocol::app::OpenWorkspace::Opened { view, .. } = workbench
        .open(async { Ok(Some(repo.root.join("src"))) })
        .await
    else {
        panic!("temporary Workspace must open");
    };
    (workbench, view.workspace.id)
}

fn read(workbench: &crate::workspace::Workbench, id: &str) -> Value {
    serde_json::to_value(workspace_status(workbench, id).unwrap()).unwrap()
}

#[tokio::test]
async fn merge_conflicts_report_the_actual_operation_stages_and_markerless_files_then_clear_on_abort()
 {
    let repo = divergent();
    let (workbench, id) = opened(&repo).await;
    let before = read(&workbench, &id);
    assert!(
        before["entries"].as_array().unwrap().is_empty(),
        "divergent branches alone do not predict conflicts"
    );
    let merge = repo.command_at(&repo.root, &["merge", "topic"]);
    assert!(
        !merge.status.success(),
        "fixture must produce real merge conflicts"
    );
    repo.git_at(&repo.root.join("src/nested"), &["init", "-b", "nested"]);
    let index = std::fs::read(repo.root.join(".git/index")).unwrap();
    let status = read(&workbench, &id);
    assert_eq!(
        status["repository"]["operation"], "merge",
        "in-progress merge must be reported by the Workspace host entry"
    );
    assert_eq!(
        status["changes"]["conflicts"],
        json!([
            {"path":"added", "kind":"bothAdded", "binary":false},
            {"path":"binary", "kind":"bothModified", "binary":true},
            {"path":"deleted", "kind":"deletedByUs", "binary":false},
            {"path":"text", "kind":"bothModified", "binary":false}
        ]),
        "unmerged index stages must describe scoped conflict types including files without markers"
    );
    assert_eq!(status["changes"]["staged"], json!([]));
    assert_eq!(status["changes"]["unstaged"], json!([]));
    assert_eq!(status["changes"]["untracked"], json!([]));
    assert!(
        status["entries"]
            .as_array()
            .unwrap()
            .iter()
            .all(|entry| entry["status"] == "conflict")
    );
    assert_eq!(
        std::fs::read(repo.root.join(".git/index")).unwrap(),
        index,
        "conflict reading never resolves or changes index"
    );
    assert_eq!(
        std::fs::read_to_string(repo.root.join("src/deleted")).unwrap(),
        "incoming\n"
    );
    repo.git(&["merge", "--abort"]);
    let ended = read(&workbench, &id);
    assert!(ended["repository"]["operation"].is_null());
    assert_eq!(
        ended["changes"]["conflicts"],
        json!([]),
        "aborting merge clears conflicts on the next refresh"
    );
}

#[tokio::test]
async fn rebase_cherry_pick_and_revert_conflicts_use_their_real_operation_and_clear_after_abort() {
    for (command, operation, deletion) in [
        ("rebase", "rebase", "deletedByThem"),
        ("cherry-pick", "cherryPick", "deletedByUs"),
        ("revert", "revert", "deletedByUs"),
    ] {
        let repo = divergent();
        let (workbench, id) = opened(&repo).await;
        let result = repo.command_at(&repo.root, &[command, "topic"]);
        assert!(
            !result.status.success(),
            "{command} fixture must stop with actual conflicts"
        );
        let status = read(&workbench, &id);
        assert_eq!(status["repository"]["operation"], operation);
        let conflicts = status["changes"]["conflicts"].as_array().unwrap();
        assert!(
            conflicts
                .iter()
                .any(|file| file["path"] == "text" && file["kind"] == "bothModified")
        );
        if command != "revert" {
            assert!(
                conflicts
                    .iter()
                    .any(|file| file["path"] == "deleted" && file["kind"] == deletion),
                "rebase sides describe the actual unmerged index, not the user's former branch"
            );
        }
        repo.git(&[command, "--abort"]);
        let ended = read(&workbench, &id);
        assert!(ended["repository"]["operation"].is_null());
        assert_eq!(ended["changes"]["conflicts"], json!([]));
    }
}

#[tokio::test]
async fn rename_conflicts_keep_deleted_and_one_sided_paths_visible_until_external_completion() {
    let repo = GitFixture::new();
    repo.write("src/original", "shared\n");
    repo.commit();
    repo.git(&["switch", "-c", "topic"]);
    repo.git(&["mv", "src/original", "src/incoming"]);
    repo.commit();
    repo.git(&["switch", "main"]);
    repo.git(&["mv", "src/original", "src/current"]);
    repo.commit();
    let (workbench, id) = opened(&repo).await;
    assert!(
        !repo
            .command_at(&repo.root, &["merge", "topic"])
            .status
            .success()
    );
    let status = read(&workbench, &id);
    assert_eq!(
        status["changes"]["conflicts"],
        json!([
            {"path":"current", "kind":"addedByUs", "binary":false},
            {"path":"incoming", "kind":"addedByThem", "binary":false},
            {"path":"original", "kind":"bothDeleted", "binary":false}
        ])
    );
    assert!(!repo.root.join("src/original").exists());
    assert!(
        status["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["path"] == "original" && entry["status"] == "conflict")
    );
    repo.git(&["add", "-A"]);
    let resolved = read(&workbench, &id);
    assert_eq!(
        resolved["repository"]["operation"], "merge",
        "staging the last conflict does not complete merge"
    );
    assert_eq!(resolved["changes"]["conflicts"], json!([]));
    repo.git(&["commit", "-m", "resolved rename conflict"]);
    let completed = read(&workbench, &id);
    assert!(completed["repository"]["operation"].is_null());
    assert_eq!(completed["changes"]["conflicts"], json!([]));
    assert_eq!(completed["entries"], json!([]));
}

#[tokio::test]
async fn a_short_index_gives_the_in_progress_read_the_same_reason_as_the_status_read() {
    let repo = divergent();
    let (workbench, id) = opened(&repo).await;
    assert!(
        !repo
            .command_at(&repo.root, &["merge", "topic"])
            .status
            .success()
    );
    // 票 106 的原生验收：原地覆写成 17 字节的无效内容，文件仍在。
    std::fs::write(repo.root.join(".git/index"), b"not a git index\n\n").unwrap();
    let detail = read(&workbench, &id)["detail"].as_str().unwrap().to_owned();
    let error = workspace_in_progress(&workbench, &id).err().unwrap();
    assert!(
        !error.contains("no longer exists") && error == detail,
        "the conflict count must give the status read's reason for the same index: {error} / {detail}"
    );
}

#[tokio::test]
async fn a_missing_conflict_blob_is_a_read_failure_instead_of_an_invented_text_classification() {
    let repo = divergent();
    let (workbench, id) = opened(&repo).await;
    assert!(
        !repo
            .command_at(&repo.root, &["merge", "topic"])
            .status
            .success()
    );
    assert_eq!(read(&workbench, &id)["state"], "ready");
    let oid = repo.git(&["rev-parse", "topic:src/binary"]);
    std::fs::remove_file(
        repo.root
            .join(".git/objects")
            .join(&oid[..2])
            .join(&oid[2..]),
    )
    .unwrap();
    let failed = read(&workbench, &id);
    assert_eq!(
        failed["state"], "failed",
        "unreadable conflict content must not silently become a normal text conflict"
    );
    assert!(!failed["detail"].as_str().unwrap().is_empty());
    assert!(failed.get("changes").is_none());
}
