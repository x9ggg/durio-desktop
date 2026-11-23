use super::*;
use crate::test_support::git::GitFixture;
use durio_protocol::app::DiffSide;

fn text(side: DiffSide) -> String {
    match side {
        DiffSide::Text { text, .. } => text,
        other => panic!("expected text, got {other:?}"),
    }
}

async fn open(repo: &GitFixture, root: &Path) -> (crate::workspace::Workbench, String) {
    let workbench = repo.workbench();
    let durio_protocol::app::OpenWorkspace::Opened { view, .. } =
        workbench.open(async { Ok(Some(root.to_owned())) }).await
    else {
        panic!("temporary Workspace must open");
    };
    (workbench, view.workspace.id)
}

#[tokio::test]
async fn diffs_read_the_actual_head_index_and_worktree_versions_without_running_repository_programs()
 {
    use std::os::unix::fs::PermissionsExt;
    let repo = GitFixture::new();
    repo.write("src/partial", "HEAD version\n");
    repo.write(".gitattributes", "src/partial filter=sentinel\n");
    repo.commit();
    repo.write("src/partial", "index version\n");
    repo.git(&["add", "src/partial"]);
    repo.write("src/partial", "disk version\n");
    let marker = repo.area.path().join("executed");
    let program = repo.area.path().join("program");
    std::fs::write(
        &program,
        format!("#!/bin/sh\ntouch '{}'\ncat\n", marker.display()),
    )
    .unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    for key in [
        "core.fsmonitor",
        "filter.sentinel.clean",
        "filter.sentinel.smudge",
        "credential.helper",
    ] {
        repo.git(&["config", key, program.to_str().unwrap()]);
    }
    repo.git(&[
        "config",
        "core.hooksPath",
        repo.area.path().to_str().unwrap(),
    ]);
    std::fs::copy(&program, repo.area.path().join("post-index-change")).unwrap();
    let before = std::fs::read(repo.root.join(".git/index")).unwrap();
    let (workbench, id) = open(&repo, &repo.root.join("src")).await;
    for (comparison, old, new) in [
        (
            GitComparison::IndexToHead,
            "HEAD version\n",
            "index version\n",
        ),
        (
            GitComparison::WorktreeToIndex,
            "index version\n",
            "disk version\n",
        ),
        (
            GitComparison::WorktreeToHead,
            "HEAD version\n",
            "disk version\n",
        ),
    ] {
        let diff = workspace_diff(&workbench, &id, "partial", comparison)
            .expect("Git diff must provide the two actual compared versions");
        assert_eq!(diff.path, "partial");
        assert_eq!(diff.comparison, comparison);
        assert_eq!(
            text(diff.baseline),
            old,
            "the baseline must come from the selected Git version"
        );
        assert_eq!(
            text(diff.current),
            new,
            "the current side must match this comparison's target"
        );
    }
    assert!(
        !marker.exists(),
        "Diff reads must never execute repository programs"
    );
    assert_eq!(
        std::fs::read(repo.root.join(".git/index")).unwrap(),
        before,
        "Diff reads preserve the index byte for byte"
    );
}

#[tokio::test]
async fn absent_git_versions_are_empty_sides_for_new_untracked_and_deleted_files() {
    let repo = GitFixture::new();
    repo.write("new", "new file\n");
    repo.git(&["add", "new"]);
    let (workbench, id) = open(&repo, &repo.root).await;
    let staged = workspace_diff(&workbench, &id, "new", GitComparison::IndexToHead)
        .expect("an unborn HEAD is an empty baseline");
    assert_eq!(text(staged.baseline), "");
    assert_eq!(text(staged.current), "new file\n");
    repo.commit();
    repo.write("untracked", "untracked file\n");
    let untracked = workspace_diff(&workbench, &id, "untracked", GitComparison::WorktreeToIndex)
        .expect("an untracked file has an empty index side");
    assert_eq!(text(untracked.baseline), "");
    assert_eq!(text(untracked.current), "untracked file\n");
    repo.write("added", "added after HEAD\n");
    repo.git(&["add", "added"]);
    let added = workspace_diff(&workbench, &id, "added", GitComparison::IndexToHead).unwrap();
    assert_eq!(text(added.baseline), "");
    assert_eq!(text(added.current), "added after HEAD\n");
    std::fs::remove_file(repo.root.join("new")).unwrap();
    let unstaged = workspace_diff(&workbench, &id, "new", GitComparison::WorktreeToIndex).unwrap();
    assert_eq!(text(unstaged.baseline), "new file\n");
    assert_eq!(text(unstaged.current), "");
    repo.git(&["add", "new"]);
    let deleted = workspace_diff(&workbench, &id, "new", GitComparison::IndexToHead).unwrap();
    assert_eq!(text(deleted.baseline), "new file\n");
    assert_eq!(text(deleted.current), "");
}

#[tokio::test]
async fn diff_requests_cannot_read_nested_repositories_ignored_files_or_paths_outside_the_workspace()
 {
    let repo = GitFixture::new();
    repo.write("nested/file", "main repository version\n");
    repo.write("outside", "outside\n");
    repo.write("src/inside", "inside\n");
    repo.write(".gitignore", "ignored\n");
    repo.commit();
    repo.git_at(&repo.root.join("nested"), &["init", "-b", "inside"]);
    repo.write("ignored", "ignored contents\n");
    let (workbench, id) = open(&repo, &repo.root).await;
    for path in [
        "nested/file",
        "ignored",
        ".git/config",
        "../outside",
        "",
        "/etc/passwd",
    ] {
        assert!(
            workspace_diff(&workbench, &id, path, GitComparison::WorktreeToIndex).is_err(),
            "excluded or invalid path must be refused before returning content: {path}"
        );
    }
    let durio_protocol::app::OpenWorkspace::Opened { view, .. } = workbench
        .open(async { Ok(Some(repo.root.join("src"))) })
        .await
    else {
        panic!("repository subdirectory must open");
    };
    let inside = workspace_diff(
        &workbench,
        &view.workspace.id,
        "inside",
        GitComparison::IndexToHead,
    )
    .unwrap();
    assert_eq!(text(inside.current), "inside\n");
    let error = workspace_diff(
        &workbench,
        &view.workspace.id,
        "../outside",
        GitComparison::IndexToHead,
    )
    .unwrap_err();
    assert!(
        error.contains("Workspace"),
        "an existing file outside the selected Workspace must be diagnosed as a Workspace path violation: {error}"
    );
}

#[tokio::test]
async fn renamed_files_compare_their_original_paths_at_each_git_boundary() {
    let repo = GitFixture::new();
    let original =
        "one original line\ntwo unchanged lines\nthree unchanged lines\nfour unchanged lines\n";
    repo.write("old", original);
    repo.commit();
    repo.git(&["mv", "old", "staged"]);
    let indexed = format!("{original}index addition\n");
    repo.write("staged", &indexed);
    repo.git(&["add", "staged"]);
    std::fs::rename(repo.root.join("staged"), repo.root.join("working")).unwrap();
    let (workbench, id) = open(&repo, &repo.root).await;
    let staged = workspace_diff(&workbench, &id, "staged", GitComparison::IndexToHead).unwrap();
    assert_eq!(
        text(staged.baseline),
        original,
        "a staged rename compares against the HEAD source path"
    );
    assert_eq!(text(staged.current), indexed);
    let unstaged =
        workspace_diff(&workbench, &id, "working", GitComparison::WorktreeToIndex).unwrap();
    assert_eq!(
        text(unstaged.baseline),
        indexed,
        "a worktree rename compares against its index source path"
    );
    assert_eq!(text(unstaged.current), indexed);
    let head = workspace_diff(&workbench, &id, "working", GitComparison::WorktreeToHead).unwrap();
    assert_eq!(
        text(head.baseline),
        original,
        "HEAD baseline follows both rename boundaries"
    );
    assert_eq!(text(head.current), indexed);
    let status = serde_json::to_value(tree_status(&repo.root)).unwrap();
    assert_eq!(status["changes"]["staged"][0]["path"], "staged");
    assert_eq!(status["changes"]["unstaged"][0]["path"], "working");
}

#[tokio::test]
async fn git_symlinks_and_binary_blobs_keep_their_kind_instead_of_becoming_text() {
    use durio_protocol::app::{NotTextReason, ObjectVersion};
    let repo = GitFixture::new();
    let secret = repo.area.path().join("outside");
    std::fs::write(&secret, "outside contents must not be read").unwrap();
    std::os::unix::fs::symlink(&secret, repo.root.join("link")).unwrap();
    std::fs::write(repo.root.join("binary"), b"\0one").unwrap();
    repo.commit();
    std::fs::remove_file(repo.root.join("link")).unwrap();
    std::os::unix::fs::symlink("other-target", repo.root.join("link")).unwrap();
    std::fs::write(repo.root.join("binary"), b"\0two").unwrap();
    repo.git(&["add", "link", "binary"]);
    let (workbench, id) = open(&repo, &repo.root).await;
    let link = workspace_diff(&workbench, &id, "link", GitComparison::IndexToHead).unwrap();
    assert_eq!(
        link.baseline,
        DiffSide::NotText {
            version: ObjectVersion::Symlink {
                target: secret.display().to_string()
            },
            reason: NotTextReason::NotAFile,
        },
        "a Git symlink is the link object, never its target contents or an ordinary text blob"
    );
    assert_eq!(
        link.current,
        DiffSide::NotText {
            version: ObjectVersion::Symlink {
                target: "other-target".into()
            },
            reason: NotTextReason::NotAFile,
        }
    );
    let binary = workspace_diff(&workbench, &id, "binary", GitComparison::IndexToHead).unwrap();
    for side in [binary.baseline, binary.current] {
        assert!(matches!(
            side,
            DiffSide::NotText {
                reason: NotTextReason::Binary,
                ..
            }
        ));
    }
}

#[tokio::test]
async fn an_unmerged_index_is_not_presented_as_an_empty_staged_file() {
    let repo = GitFixture::new();
    repo.write("file", "base\n");
    repo.commit();
    repo.git(&["switch", "-c", "incoming"]);
    repo.write("file", "incoming\n");
    repo.commit();
    repo.git(&["switch", "main"]);
    repo.write("file", "current\n");
    repo.commit();
    assert!(
        !repo
            .command_at(&repo.root, &["merge", "incoming"])
            .status
            .success()
    );
    let (workbench, id) = open(&repo, &repo.root).await;
    for comparison in [GitComparison::WorktreeToIndex, GitComparison::IndexToHead] {
        assert!(
            workspace_diff(&workbench, &id, "file", comparison).is_err(),
            "an unmerged path has no single index version and must not be compared with an empty file"
        );
    }
}

#[tokio::test]
async fn a_short_index_gives_the_diff_the_same_reason_as_the_status_read() {
    let repo = GitFixture::new();
    repo.write("file", "content\n");
    repo.commit();
    let (workbench, id) = open(&repo, &repo.root).await;
    // 票 106 的原生验收：原地覆写成 17 字节的无效内容，文件仍在。
    std::fs::write(repo.root.join(".git/index"), b"not a git index\n\n").unwrap();
    let GitTreeStatus::Failed { detail } = tree_status(&repo.root) else {
        panic!("an invalid index must fail the status read");
    };
    let error =
        workspace_diff(&workbench, &id, "file", GitComparison::WorktreeToIndex).unwrap_err();
    assert!(
        !error.contains("no longer exists") && error == detail,
        "the diff must give the status read's reason for the same index: {error} / {detail}"
    );
}

#[tokio::test]
async fn diff_queries_refuse_stale_workspace_identity_replaced_roots_and_corrupt_metadata() {
    let repo = GitFixture::new();
    repo.write("file", "content\n");
    repo.commit();
    let (workbench, id) = open(&repo, &repo.root).await;
    assert!(workspace_diff(&workbench, "stale", "file", GitComparison::IndexToHead).is_err());
    assert!(workspace_diff(&workbench, &id, "file", GitComparison::IndexToHead).is_ok());
    std::fs::write(repo.root.join(".git/index"), b"corrupt index").unwrap();
    let error =
        workspace_diff(&workbench, &id, "file", GitComparison::WorktreeToIndex).unwrap_err();
    assert!(error.contains("index"), "{error}");
    std::fs::rename(&repo.root, repo.area.path().join("displaced")).unwrap();
    std::fs::create_dir(&repo.root).unwrap();
    repo.git(&["init", "-b", "replacement"]);
    repo.write("file", "replacement\n");
    assert!(
        workspace_diff(&workbench, &id, "file", GitComparison::WorktreeToIndex).is_err(),
        "a replacement directory must not answer for an existing Workspace registration"
    );
}
