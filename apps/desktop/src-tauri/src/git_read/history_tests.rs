use super::workspace_history;
use crate::test_support::git::GitFixture;
use durio_protocol::app::DiffSide;
use durio_protocol::app::OpenWorkspace;
use durio_protocol::git::GitFileStatus;
use durio_protocol::git_history::{GitCommitDetails, GitCommitDiff};
use durio_protocol::git_history::{
    GitHistoryCursor, GitHistoryPage, GitHistoryRead, GitHistoryRequest,
};

async fn open(repo: &GitFixture) -> (crate::workspace::Workbench, String) {
    let workbench = repo.workbench();
    let OpenWorkspace::Opened { view, .. } =
        workbench.open(async { Ok(Some(repo.root.clone())) }).await
    else {
        panic!("temporary Workspace must open")
    };
    (workbench, view.workspace.id)
}

fn details(workbench: &crate::workspace::Workbench, id: &str, sha: &str) -> GitCommitDetails {
    match workspace_history(workbench, id, GitHistoryRequest::Commit { sha: sha.into() })
        .expect("commit files must be readable")
    {
        GitHistoryRead::Commit { details } => details,
        other => panic!("expected commit details, got {other:?}"),
    }
}

fn diff(workbench: &crate::workspace::Workbench, id: &str, sha: &str, path: &str) -> GitCommitDiff {
    match workspace_history(
        workbench,
        id,
        GitHistoryRequest::Diff {
            sha: sha.into(),
            path: path.into(),
        },
    )
    .expect("commit diff must be readable")
    {
        GitHistoryRead::Diff { diff } => diff,
        other => panic!("expected commit diff, got {other:?}"),
    }
}

fn text(side: DiffSide) -> String {
    match side {
        DiffSide::Text { text, .. } => text,
        other => panic!("expected text, got {other:?}"),
    }
}

#[tokio::test]
async fn commit_files_and_diff_compare_saved_objects_with_the_first_parent_including_root_additions()
 {
    let repo = GitFixture::new();
    repo.git(&["config", "diff.renames", "false"]);
    repo.write("changed", "before\n");
    repo.write("deleted", "removed\n");
    repo.write("old-name", "renamed body\n");
    repo.commit();
    let root = repo.git(&["rev-parse", "HEAD"]);
    let (workbench, id) = open(&repo).await;
    let initial = details(&workbench, &id, &root);
    assert_eq!(initial.first_parent, None);
    assert_eq!(initial.files.len(), 3);
    assert!(
        initial
            .files
            .iter()
            .all(|file| file.status == GitFileStatus::Added)
    );
    let initial_diff = diff(&workbench, &id, &root, "changed");
    assert_eq!(initial_diff.first_parent, None);
    assert_eq!(text(initial_diff.baseline), "");
    assert_eq!(text(initial_diff.current), "before\n");
    repo.write("changed", "after\n");
    repo.write("added", "added body\n");
    std::fs::remove_file(repo.root.join("deleted")).unwrap();
    repo.git(&["mv", "old-name", "new-name"]);
    repo.commit();
    let head = repo.git(&["rev-parse", "HEAD"]);
    repo.write("changed", "working tree is irrelevant\n");
    let changed = details(&workbench, &id, &head);
    assert_eq!(changed.first_parent.as_deref(), Some(root.as_str()));
    let rows: Vec<_> = changed
        .files
        .iter()
        .map(|file| (file.path.as_str(), file.status))
        .collect();
    assert_eq!(
        rows,
        vec![
            ("added", GitFileStatus::Added),
            ("changed", GitFileStatus::Modified),
            ("deleted", GitFileStatus::Deleted),
            ("new-name", GitFileStatus::Renamed)
        ]
    );
    for (path, old, new) in [
        ("changed", "before\n", "after\n"),
        ("deleted", "removed\n", ""),
        ("added", "", "added body\n"),
        ("new-name", "renamed body\n", "renamed body\n"),
    ] {
        let compared = diff(&workbench, &id, &head, path);
        assert_eq!(compared.sha, head);
        assert_eq!(compared.path, path);
        assert_eq!(compared.first_parent.as_deref(), Some(root.as_str()));
        assert_eq!(
            text(compared.baseline),
            old,
            "first parent version for {path}"
        );
        assert_eq!(
            text(compared.current),
            new,
            "saved commit version for {path}"
        );
    }
}

fn page(
    workbench: &crate::workspace::Workbench,
    id: &str,
    cursor: Option<GitHistoryCursor>,
) -> GitHistoryPage {
    match workspace_history(workbench, id, GitHistoryRequest::Page { cursor })
        .expect("commit history must be readable")
    {
        GitHistoryRead::Page { page } => page,
        other => panic!("expected history page, got {other:?}"),
    }
}

#[tokio::test]
async fn history_pages_show_real_commit_metadata_without_duplicates_and_reject_changed_head() {
    let repo = GitFixture::new();
    for number in 0..121 {
        repo.git(&["commit", "--allow-empty", "-m", &format!("change {number}")]);
    }
    let head = repo.git(&["rev-parse", "HEAD"]);
    let (workbench, id) = open(&repo).await;
    let first = page(&workbench, &id, None);
    assert_eq!(first.commits.len(), 50, "the first page must be bounded");
    assert_eq!(first.commits[0].sha, head);
    assert_eq!(first.commits[0].title, "change 120");
    assert_eq!(first.commits[0].author, "Fixture");
    assert!(first.commits[0].time > 0);
    assert!(!first.commits[0].merge);
    let second = page(&workbench, &id, first.next.clone());
    assert_eq!(second.commits.len(), 50);
    let third = page(&workbench, &id, second.next);
    assert_eq!(third.commits.len(), 21);
    assert!(third.next.is_none(), "the last page has no more button");
    let actual: Vec<_> = first
        .commits
        .iter()
        .chain(&second.commits)
        .chain(&third.commits)
        .map(|c| c.sha.clone())
        .collect();
    let expected: Vec<_> = repo
        .git(&["rev-list", "--topo-order", "HEAD"])
        .lines()
        .map(str::to_owned)
        .collect();
    assert_eq!(
        actual, expected,
        "all current-branch commits appear once in order"
    );
    repo.git(&["commit", "--allow-empty", "-m", "new head"]);
    assert!(
        workspace_history(
            &workbench,
            &id,
            GitHistoryRequest::Page { cursor: first.next }
        )
        .unwrap_err()
        .contains("HEAD")
    );
}

#[tokio::test]
async fn history_starts_at_detached_head_and_an_unborn_repository_has_no_commits() {
    let repo = GitFixture::new();
    let (workbench, id) = open(&repo).await;
    assert!(
        page(&workbench, &id, None).commits.is_empty(),
        "an unborn branch is an empty history, not a read failure"
    );
    repo.write("file", "root\n");
    repo.commit();
    let root = repo.git(&["rev-parse", "HEAD"]);
    repo.write("file", "next\n");
    repo.commit();
    repo.git(&["checkout", "--detach", &root]);
    let detached = page(&workbench, &id, None);
    assert_eq!(detached.commits.len(), 1);
    assert_eq!(
        detached.commits[0].sha, root,
        "detached history starts from this worktree's HEAD"
    );
    assert!(detached.next.is_none());
}

#[tokio::test]
async fn merge_history_includes_both_parents_but_files_and_diff_use_only_the_first_parent() {
    let repo = GitFixture::new();
    repo.write("base", "base\n");
    repo.commit();
    repo.git(&["checkout", "-b", "side"]);
    repo.write("incoming", "side contribution\n");
    repo.commit();
    let side = repo.git(&["rev-parse", "HEAD"]);
    repo.git(&["checkout", "main"]);
    repo.write("main", "main contribution\n");
    repo.commit();
    let parent = repo.git(&["rev-parse", "HEAD"]);
    repo.git(&["merge", "--no-ff", "side", "-m", "merge side"]);
    let head = repo.git(&["rev-parse", "HEAD"]);
    let (workbench, id) = open(&repo).await;
    let commits = page(&workbench, &id, None).commits;
    assert_eq!(commits[0].sha, head);
    assert!(commits[0].merge);
    assert!(commits.iter().any(|commit| commit.sha == side));
    assert!(commits.iter().any(|commit| commit.sha == parent));
    let merge = details(&workbench, &id, &head);
    assert!(merge.commit.merge);
    assert_eq!(merge.first_parent.as_deref(), Some(parent.as_str()));
    assert_eq!(merge.files.len(), 1);
    assert_eq!(merge.files[0].path, "incoming");
    let compared = diff(&workbench, &id, &head, "incoming");
    assert_eq!(text(compared.baseline), "");
    assert_eq!(text(compared.current), "side contribution\n");
}

#[tokio::test]
async fn history_files_are_scoped_to_the_workspace_and_never_run_repository_programs() {
    use std::os::unix::fs::PermissionsExt;
    let repo = GitFixture::new();
    repo.write("outside", "outside workspace\n");
    repo.write("src/file", "inside\n");
    repo.write("src/nested/file", "nested\n");
    repo.write(".gitattributes", "* filter=sentinel diff=sentinel\n");
    repo.commit();
    let head = repo.git(&["rev-parse", "HEAD"]);
    repo.git_at(&repo.root.join("src/nested"), &["init", "-b", "nested"]);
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
        "diff.sentinel.command",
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
    let workbench = repo.workbench();
    let OpenWorkspace::Opened { view, .. } = workbench
        .open(async { Ok(Some(repo.root.join("src"))) })
        .await
    else {
        panic!("subdirectory Workspace must open")
    };
    let id = &view.workspace.id;
    assert_eq!(page(&workbench, id, None).commits[0].sha, head);
    let files = details(&workbench, id, &head).files;
    assert_eq!(
        files
            .iter()
            .map(|file| file.path.as_str())
            .collect::<Vec<_>>(),
        vec!["file"],
        "history files obey the Workspace and nested repository boundary"
    );
    assert_eq!(
        text(diff(&workbench, id, &head, "file").current),
        "inside\n"
    );
    for path in [
        "../outside",
        "outside",
        "nested/file",
        "/etc/passwd",
        ".git/config",
        "",
    ] {
        assert!(
            workspace_history(
                &workbench,
                id,
                GitHistoryRequest::Diff {
                    sha: head.clone(),
                    path: path.into()
                }
            )
            .is_err(),
            "excluded history path {path}"
        );
    }
    assert!(
        !marker.exists(),
        "history reads cannot execute repository programs"
    );
    assert_eq!(
        std::fs::read(repo.root.join(".git/index")).unwrap(),
        before,
        "history reads never rewrite the index"
    );
}

#[tokio::test]
async fn history_preserves_binary_and_symlink_kinds_and_cross_boundary_renames() {
    use durio_protocol::app::ObjectVersion;
    let repo = GitFixture::new();
    repo.write("src/outgoing", "outgoing content\n");
    repo.write("incoming", "incoming content\n");
    repo.write("src/unchanged", "unchanged\n");
    repo.write("src/link", "previous ordinary file\n");
    repo.commit();
    repo.git(&["mv", "src/outgoing", "outgoing"]);
    repo.git(&["mv", "incoming", "src/incoming"]);
    std::fs::write(repo.root.join("src/binary"), [0, 0xff, 2]).unwrap();
    std::fs::remove_file(repo.root.join("src/link")).unwrap();
    std::os::unix::fs::symlink("../../outside", repo.root.join("src/link")).unwrap();
    repo.git(&["add", "."]);
    repo.git(&[
        "update-index",
        "--add",
        "--cacheinfo",
        &format!("160000,{},src/submodule", repo.git(&["rev-parse", "HEAD"])),
    ]);
    repo.git(&["commit", "-m", "changed kinds and scoped paths"]);
    let sha = repo.git(&["rev-parse", "HEAD"]);
    let workbench = repo.workbench();
    let OpenWorkspace::Opened { view, .. } = workbench
        .open(async { Ok(Some(repo.root.join("src"))) })
        .await
    else {
        panic!("subdirectory Workspace must open")
    };
    let id = &view.workspace.id;
    let files = details(&workbench, id, &sha).files;
    assert_eq!(
        files
            .iter()
            .map(|file| (file.path.as_str(), file.status))
            .collect::<Vec<_>>(),
        vec![
            ("binary", GitFileStatus::Added),
            ("incoming", GitFileStatus::Added),
            ("link", GitFileStatus::Modified),
            ("outgoing", GitFileStatus::Deleted)
        ]
    );
    assert_eq!(text(diff(&workbench, id, &sha, "incoming").baseline), "");
    assert_eq!(text(diff(&workbench, id, &sha, "outgoing").current), "");
    assert!(matches!(
        diff(&workbench, id, &sha, "binary").current,
        DiffSide::NotText { .. }
    ));
    assert!(
        matches!(diff(&workbench, id, &sha, "link").current, DiffSide::NotText { version: ObjectVersion::Symlink { target }, .. } if target == "../../outside")
    );
    assert!(
        workspace_history(
            &workbench,
            id,
            GitHistoryRequest::Diff {
                sha: sha.clone(),
                path: "unchanged".into()
            }
        )
        .unwrap_err()
        .contains("没有该文件改动")
    );
}

#[tokio::test]
async fn history_failures_disclose_invalid_commits_metadata_cursors_and_workspace_identity() {
    let repo = GitFixture::new();
    let workbench = repo.workbench();
    assert!(
        workspace_history(
            &workbench,
            "missing",
            GitHistoryRequest::Page { cursor: None }
        )
        .unwrap_err()
        .contains("Workspace")
    );
    repo.write("file", "root\n");
    repo.commit();
    let sha = repo.git(&["rev-parse", "HEAD"]);
    let OpenWorkspace::Opened { view, .. } =
        workbench.open(async { Ok(Some(repo.root.clone())) }).await
    else {
        panic!("Workspace must open")
    };
    let id = &view.workspace.id;
    assert!(
        workspace_history(
            &workbench,
            "previous-workspace",
            GitHistoryRequest::Page { cursor: None }
        )
        .unwrap_err()
        .contains("Workspace 已改变")
    );
    for invalid in [
        "HEAD",
        "../outside",
        "0000000000000000000000000000000000000000",
    ] {
        assert!(
            !workspace_history(
                &workbench,
                id,
                GitHistoryRequest::Commit {
                    sha: invalid.into()
                }
            )
            .unwrap_err()
            .is_empty()
        );
    }
    assert!(
        workspace_history(
            &workbench,
            id,
            GitHistoryRequest::Page {
                cursor: Some(GitHistoryCursor {
                    head: sha.clone(),
                    offset: usize::MAX
                })
            }
        )
        .unwrap_err()
        .contains("偏移无效")
    );
    repo.git(&["checkout", "--orphan", "empty"]);
    assert!(
        workspace_history(
            &workbench,
            id,
            GitHistoryRequest::Page {
                cursor: Some(GitHistoryCursor {
                    head: sha,
                    offset: 50
                })
            }
        )
        .unwrap_err()
        .contains("HEAD 已改变")
    );
    std::fs::write(repo.root.join(".git/HEAD"), "malformed HEAD").unwrap();
    assert!(
        !workspace_history(&workbench, id, GitHistoryRequest::Page { cursor: None })
            .unwrap_err()
            .is_empty(),
        "corrupt metadata returns its reason, not an empty history"
    );
    std::fs::rename(&repo.root, repo.area.path().join("original-root")).unwrap();
    std::fs::create_dir(&repo.root).unwrap();
    assert!(
        workspace_history(&workbench, id, GitHistoryRequest::Page { cursor: None })
            .unwrap_err()
            .contains("Workspace 不可读")
    );
}

#[tokio::test]
async fn a_full_last_history_page_has_no_phantom_next_page() {
    let repo = GitFixture::new();
    for _ in 0..50 {
        repo.git(&["commit", "--allow-empty", "-m", "entry"]);
    }
    let (workbench, id) = open(&repo).await;
    let last = page(&workbench, &id, None);
    assert_eq!(last.commits.len(), 50);
    assert!(
        last.next.is_none(),
        "exactly one full page has no continuation"
    );
}
