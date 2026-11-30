use super::*;
use crate::test_support::git::GitFixture;
use durio_protocol::git::{GitFileStatus, GitHead, GitRepository, GitTreeEntry};

#[test]
fn uncommitted_changes_keep_index_and_worktree_separate_with_workspace_scope() {
    let repo = GitFixture::new();
    repo.write("src/partial", "head\n");
    repo.write("outside", "base\n");
    repo.write(".gitignore", "src/ignored\n");
    repo.commit();
    repo.write("src/partial", "index\n");
    repo.git(&["add", "src/partial"]);
    repo.write("src/partial", "worktree\n");
    repo.write("src/untracked", "new\n");
    repo.write("src/ignored", "ignored\n");
    repo.write("outside", "outside\n");
    let nested = repo.root.join("src/nested");
    std::fs::create_dir(&nested).unwrap();
    repo.git_at(&nested, &["init", "-b", "nested"]);
    repo.write("src/nested/untracked", "nested\n");
    let before = std::fs::read(repo.root.join(".git/index")).unwrap();
    let status = serde_json::to_value(tree_status(&repo.root.join("src"))).unwrap();
    assert_eq!(
        status["changes"],
        serde_json::json!({
            "staged": [{"path":"partial", "status":"modified", "partiallyStaged":true}],
            "unstaged": [{"path":"partial", "status":"modified", "partiallyStaged":true}],
            "untracked": [{"path":"untracked", "status":"untracked", "partiallyStaged":false}],
            "conflicts": []
        }),
        "partial staging must preserve both distinct groups while excluding ignored and nested files"
    );
    assert_eq!(std::fs::read(repo.root.join(".git/index")).unwrap(), before);
}

#[test]
fn upstream_counts_compare_only_the_existing_remote_tracking_reference() {
    let repo = GitFixture::new();
    repo.write("base", "base\n");
    repo.commit();
    repo.git(&["switch", "-c", "remote-history"]);
    for text in ["remote one\n", "remote two\n"] {
        repo.write("remote", text);
        repo.commit();
    }
    repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    repo.git(&["switch", "main"]);
    repo.write("local", "local\n");
    repo.commit();
    repo.git(&[
        "remote",
        "add",
        "origin",
        "https://unreachable.invalid/repository",
    ]);
    repo.git(&["branch", "--set-upstream-to=origin/main"]);
    let status = serde_json::to_value(tree_status(&repo.root)).unwrap();
    assert_eq!(
        status["repository"]["upstream"],
        serde_json::json!({
            "name": "origin/main", "ahead": 1, "behind": 2
        }),
        "ahead and behind must describe the locally saved remote reference without fetching"
    );
    repo.git(&["checkout", "--detach"]);
    let status = serde_json::to_value(tree_status(&repo.root)).unwrap();
    assert!(
        status["repository"]["upstream"].is_null(),
        "detached HEAD has no upstream"
    );
}

fn repository(status: GitTreeStatus) -> GitRepository {
    match status {
        GitTreeStatus::Ready { repository, .. } => *repository,
        other => panic!("expected a readable repository, got {other:?}"),
    }
}

#[test]
fn identifies_a_repository_and_its_current_branch_without_changing_it() {
    let repo = GitFixture::new();
    repo.write("a.txt", "base\n");
    repo.commit();
    let before = std::fs::read(repo.root.join(".git/index")).unwrap();
    assert_eq!(
        tree_status(&repo.root),
        GitTreeStatus::Ready {
            repository: Box::new(GitRepository {
                root: repo.root.canonicalize().unwrap().display().to_string(),
                root_above_workspace: false,
                writes_unavailable: None,
                commit_unavailable: Some("没有已暂存的改动".into()),
                linked_worktree: false,
                head: GitHead::Branch {
                    name: "main".into()
                },
                branch_commit: Some(repo.git(&["rev-parse", "HEAD"])),
                upstream: None,
                operation: None,
                index_locked: false,
            }),
            entries: vec![],
            changes: Default::default(),
            nested: vec![],
        },
        "a Git Workspace must show its repository and branch"
    );
    assert_eq!(std::fs::read(repo.root.join(".git/index")).unwrap(), before);
}

/// 票 110：同一分支上的提交要能从仓库头部状态看出来；游离与未出生时没有分支提交。
#[test]
fn the_repository_status_tells_the_commit_its_branch_points_to() {
    let repo = GitFixture::new();
    assert_eq!(
        repository(tree_status(&repo.root)).branch_commit,
        None,
        "an unborn branch has no commit"
    );
    repo.write("a.txt", "base\n");
    repo.commit();
    let first = repository(tree_status(&repo.root));
    repo.write("a.txt", "next\n");
    repo.commit();
    let second = repository(tree_status(&repo.root));
    assert_eq!(first.head, second.head, "a commit is not a branch switch");
    assert_eq!(
        second.branch_commit,
        Some(repo.git(&["rev-parse", "HEAD"])),
        "a commit on the same branch shows in the status"
    );
    assert_ne!(first.branch_commit, second.branch_commit);
    repo.git(&["checkout", "--detach"]);
    assert_eq!(
        repository(tree_status(&repo.root)).branch_commit,
        None,
        "a detached HEAD keeps its commit only in `head`"
    );
}

/// 票 110：`index.lock` 的出现与消失只作为一项状态事实读出。
#[test]
fn the_repository_status_tells_whether_the_index_is_locked() {
    let repo = GitFixture::new();
    repo.write("a.txt", "base\n");
    repo.commit();
    let lock = repo.root.join(".git/index.lock");
    std::fs::write(&lock, "").unwrap();
    assert!(
        repository(tree_status(&repo.root)).index_locked,
        "another Git process holds the index"
    );
    std::fs::remove_file(&lock).unwrap();
    assert!(
        !repository(tree_status(&repo.root)).index_locked,
        "the lock is gone"
    );
}

#[test]
fn identifies_a_repository_above_the_selected_directory() {
    let repo = GitFixture::new();
    repo.write("src/a", "base\n");
    repo.commit();
    let found = repository(tree_status(&repo.root.join("src")));
    assert!(
        found.root_above_workspace,
        "the selected Workspace remains a repository subdirectory"
    );
    assert_eq!(
        found.root,
        repo.root.canonicalize().unwrap().display().to_string()
    );
}

#[test]
fn identifies_linked_worktrees_with_their_own_detached_head() {
    let repo = GitFixture::new();
    repo.write("a", "base\n");
    repo.commit();
    let linked = repo.area.path().join("linked");
    repo.git(&["worktree", "add", "--detach", linked.to_str().unwrap()]);
    let found = repository(tree_status(&linked));
    assert!(found.linked_worktree, "linked worktrees must be labelled");
    assert_eq!(
        found.head,
        GitHead::Detached {
            sha: repo.git(&["rev-parse", "HEAD"])
        }
    );
    assert_eq!(
        found.root,
        linked.canonicalize().unwrap().display().to_string()
    );
}

#[test]
fn an_unborn_repository_still_has_a_branch_and_a_plain_directory_is_not_a_repository() {
    let repo = GitFixture::new();
    assert_eq!(
        repository(tree_status(&repo.root)).head,
        GitHead::Branch {
            name: "main".into()
        }
    );
    assert!(
        !repo.root.join(".git/index").exists(),
        "reading an unborn repository never creates its index"
    );
    let plain = repo.area.path().join("plain");
    std::fs::create_dir(&plain).unwrap();
    assert_eq!(
        tree_status(&plain),
        GitTreeStatus::NotRepository { nested: vec![] }
    );
}

fn entries(status: GitTreeStatus) -> Vec<GitTreeEntry> {
    match status {
        GitTreeStatus::Ready { entries, .. } => entries,
        other => panic!("expected readable status, got {other:?}"),
    }
}

#[test]
fn reports_workspace_scoped_changes_and_does_not_execute_repository_programs() {
    use std::os::unix::fs::PermissionsExt;
    let repo = GitFixture::new();
    for path in [
        "src/modified",
        "src/deleted",
        "src/old-name",
        "src/clean",
        "outside",
    ] {
        repo.write(path, &format!("baseline {path}\n"));
    }
    repo.write(".gitignore", "src/ignored\n");
    repo.write(".gitattributes", "src/modified filter=sentinel\n");
    repo.commit();
    // 内容仍相同、stat 已变化：只读状态不能把 Git 的 stat 缓存写回 index。
    repo.write("src/clean", "baseline src/clean\n");
    repo.write("src/modified", "changed\n");
    repo.write("outside", "outside change\n");
    repo.write("src/added", "added\n");
    repo.git(&["add", "src/added"]);
    repo.git(&["mv", "src/old-name", "src/new-name"]);
    std::fs::remove_file(repo.root.join("src/deleted")).unwrap();
    repo.write("src/untracked", "untracked\n");
    repo.write("src/ignored", "ignored\n");
    let sentinel = repo.area.path().join("executed");
    let program = repo.area.path().join("program");
    std::fs::write(
        &program,
        format!("#!/bin/sh\ntouch '{}'\ncat\n", sentinel.display()),
    )
    .unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    repo.git(&["config", "core.fsmonitor", program.to_str().unwrap()]);
    repo.git(&["config", "filter.sentinel.clean", program.to_str().unwrap()]);
    repo.git(&[
        "config",
        "filter.sentinel.smudge",
        program.to_str().unwrap(),
    ]);
    repo.git(&["config", "credential.helper", program.to_str().unwrap()]);
    repo.git(&[
        "config",
        "core.hooksPath",
        repo.area.path().to_str().unwrap(),
    ]);
    std::fs::copy(&program, repo.area.path().join("post-index-change")).unwrap();
    let before = std::fs::read(repo.root.join(".git/index")).unwrap();
    assert_eq!(
        entries(tree_status(&repo.root.join("src"))),
        vec![
            GitTreeEntry {
                path: "added".into(),
                status: GitFileStatus::Added
            },
            GitTreeEntry {
                path: "deleted".into(),
                status: GitFileStatus::Deleted
            },
            GitTreeEntry {
                path: "modified".into(),
                status: GitFileStatus::Modified
            },
            GitTreeEntry {
                path: "new-name".into(),
                status: GitFileStatus::Renamed
            },
            GitTreeEntry {
                path: "untracked".into(),
                status: GitFileStatus::Untracked
            },
        ],
        "tree letters must describe only this Workspace, using rename destinations"
    );
    assert!(
        !sentinel.exists(),
        "host reads must not execute repository programs"
    );
    assert_eq!(
        std::fs::read(repo.root.join(".git/index")).unwrap(),
        before,
        "reads never refresh the on-disk index"
    );
}

#[test]
fn identifies_nested_repositories_without_reporting_their_internal_status() {
    let repo = GitFixture::new();
    repo.write("tracked", "base");
    repo.commit();
    let nested = repo.root.join("vendor/nested");
    std::fs::create_dir_all(&nested).unwrap();
    repo.git_at(&nested, &["init", "-b", "inside"]);
    std::fs::write(nested.join("untracked"), "inside").unwrap();
    let outside = GitFixture::new();
    std::os::unix::fs::symlink(&outside.root, repo.root.join("repository-link")).unwrap();
    let status = tree_status(&repo.root);
    match status {
        GitTreeStatus::Ready {
            entries, nested, ..
        } => {
            assert_eq!(
                nested,
                ["vendor/nested"],
                "nested repositories are labelled"
            );
            assert_eq!(
                entries,
                vec![GitTreeEntry {
                    path: "repository-link".into(),
                    status: GitFileStatus::Untracked
                }],
                "nested files are excluded, symlinks are ordinary Git entries"
            );
        }
        other => panic!("expected readable status, got {other:?}"),
    }
    // The enclosing directory need not itself be a repository.
    assert_eq!(
        tree_status(repo.area.path()),
        GitTreeStatus::NotRepository {
            nested: vec!["repository".into()]
        }
    );
}

#[test]
fn corrupted_index_returns_a_reason_instead_of_the_last_successful_status() {
    let repo = GitFixture::new();
    repo.write("tracked", "base");
    repo.commit();
    assert!(matches!(
        tree_status(&repo.root),
        GitTreeStatus::Ready { .. }
    ));
    std::fs::write(repo.root.join(".git/index"), b"corrupt index").unwrap();
    match tree_status(&repo.root) {
        GitTreeStatus::Failed { detail } => assert!(detail.contains("index"), "{detail}"),
        other => panic!("a corrupt index must invalidate all prior status: {other:?}"),
    }
}

#[test]
fn an_index_overwritten_in_place_with_a_short_invalid_body_is_not_reported_as_missing() {
    let repo = GitFixture::new();
    repo.write("tracked", "base");
    repo.commit();
    assert!(matches!(
        tree_status(&repo.root),
        GitTreeStatus::Ready { .. }
    ));
    // 原生验收（票 106）：原地覆写成 17 字节的无效内容，文件仍在。
    std::fs::write(repo.root.join(".git/index"), b"not a git index\n\n").unwrap();
    match tree_status(&repo.root) {
        GitTreeStatus::Failed { detail } => assert!(
            detail.contains("index") && !detail.contains("no longer exists"),
            "an index that exists but is invalid must not be reported as missing: {detail}"
        ),
        other => panic!("an invalid index must invalidate all prior status: {other:?}"),
    }
}

#[test]
fn an_unreadable_index_of_normal_length_is_not_reported_as_too_short() {
    use std::os::unix::fs::PermissionsExt;
    let repo = GitFixture::new();
    repo.write("tracked", "base");
    repo.commit();
    let index = repo.root.join(".git/index");
    // libgit2 打不开 index 时同样以 class=Index 报「no longer exists」，文件却是正常长度。
    std::fs::set_permissions(&index, std::fs::Permissions::from_mode(0o000)).unwrap();
    let status = tree_status(&repo.root);
    std::fs::set_permissions(&index, std::fs::Permissions::from_mode(0o644)).unwrap();
    match status {
        GitTreeStatus::Failed { detail } => assert!(
            detail.contains("index") && !detail.contains("最小长度"),
            "an index of normal length must not be reported as too short: {detail}"
        ),
        other => panic!("an unreadable index must invalidate all prior status: {other:?}"),
    }
}

#[test]
fn an_index_without_read_permission_is_reported_as_unreadable_instead_of_missing() {
    use std::os::unix::fs::PermissionsExt;
    let repo = GitFixture::new();
    repo.write("tracked", "base");
    repo.commit();
    let index = repo.root.join(".git/index");
    // 原生验收（票 111）：正常长度的 index 设为 chmod 000，文件仍在。
    std::fs::set_permissions(&index, std::fs::Permissions::from_mode(0o000)).unwrap();
    let status = tree_status(&repo.root);
    std::fs::set_permissions(&index, std::fs::Permissions::from_mode(0o644)).unwrap();
    match status {
        GitTreeStatus::Failed { detail } => assert!(
            !detail.contains("no longer exists") && detail.contains("无法读取"),
            "an index that exists but cannot be read must not be reported as missing: {detail}"
        ),
        other => panic!("an unreadable index must invalidate all prior status: {other:?}"),
    }
}

#[test]
fn only_an_index_shorter_than_the_minimum_length_is_reported_as_too_short() {
    let repo = GitFixture::new();
    repo.write("tracked", "base");
    repo.commit();
    let index = repo.root.join(".git/index");
    std::fs::write(&index, [b'x'; 31]).unwrap();
    match tree_status(&repo.root) {
        GitTreeStatus::Failed { detail } => {
            assert!(
                detail.contains("只有 31 字节，短于 Git index 的最小长度"),
                "{detail}"
            )
        }
        other => panic!("an invalid index must invalidate all prior status: {other:?}"),
    }
    std::fs::write(&index, [b'x'; 32]).unwrap();
    match tree_status(&repo.root) {
        GitTreeStatus::Failed { detail } => assert!(
            !detail.contains("最小长度"),
            "an index of the minimum length keeps libgit2's reason: {detail}"
        ),
        other => panic!("an invalid index must invalidate all prior status: {other:?}"),
    }
}

#[test]
fn an_invalid_index_long_enough_for_a_checksum_keeps_the_header_reason() {
    let repo = GitFixture::new();
    repo.write("tracked", "base");
    repo.commit();
    std::fs::write(
        repo.root.join(".git/index"),
        b"this is not a git index at all, only text\n",
    )
    .unwrap();
    match tree_status(&repo.root) {
        GitTreeStatus::Failed { detail } => {
            assert!(detail.contains("incorrect header signature"), "{detail}")
        }
        other => panic!("an invalid index must invalidate all prior status: {other:?}"),
    }
}

#[test]
fn staged_copies_are_distinguished_from_new_files() {
    let repo = GitFixture::new();
    repo.write(
        "original",
        "a complete original file\nwith enough content to copy\n",
    );
    repo.commit();
    std::fs::copy(repo.root.join("original"), repo.root.join("copy")).unwrap();
    repo.write("added", "an unrelated new file\n");
    repo.git(&["add", "copy", "added"]);
    assert_eq!(
        entries(tree_status(&repo.root)),
        vec![
            GitTreeEntry {
                path: "added".into(),
                status: GitFileStatus::Added
            },
            GitTreeEntry {
                path: "copy".into(),
                status: GitFileStatus::Copied
            },
        ],
        "only the copied file displays C; unrelated additions stay A"
    );
    let grouped = serde_json::to_value(tree_status(&repo.root)).unwrap();
    assert_eq!(
        grouped["changes"]["staged"],
        serde_json::json!([
            {"path":"added", "status":"added", "partiallyStaged":false},
            {"path":"copy", "status":"copied", "partiallyStaged":false}
        ]),
        "the grouped list preserves the same copy fact as the file tree"
    );
}

#[test]
fn a_merge_conflict_uses_a_distinct_tree_status() {
    let repo = GitFixture::new();
    repo.write("conflict", "base\n");
    repo.commit();
    repo.git(&["switch", "-c", "incoming"]);
    repo.write("conflict", "incoming\n");
    repo.commit();
    repo.git(&["switch", "main"]);
    repo.write("conflict", "current\n");
    repo.commit();
    assert!(
        !repo
            .command_at(&repo.root, &["merge", "incoming"])
            .status
            .success()
    );
    assert_eq!(
        entries(tree_status(&repo.root)),
        vec![GitTreeEntry {
            path: "conflict".into(),
            status: GitFileStatus::Conflict
        },]
    );
}

#[tokio::test]
async fn workspace_queries_and_open_root_refuse_a_stale_workspace_identity() {
    let repo = GitFixture::new();
    repo.write("src/a", "base");
    repo.commit();
    let workbench = repo.workbench();
    assert!(workspace_status(&workbench, "missing").is_err());
    let selected = repo.root.join("src");
    let opened = workbench.open(async { Ok(Some(selected.clone())) }).await;
    let durio_protocol::app::OpenWorkspace::Opened { view, .. } = opened else {
        panic!("{opened:?}");
    };
    let id = &view.workspace.id;
    assert!(repository(workspace_status(&workbench, id).unwrap()).root_above_workspace);
    assert_eq!(
        root_to_open(&workbench, id).unwrap(),
        repo.root.canonicalize().unwrap()
    );
    assert_eq!(
        workbench.root().unwrap().unwrap(),
        selected.canonicalize().unwrap(),
        "reading the shortcut never opens the root automatically"
    );
    assert!(
        workspace_status(&workbench, "stale-workspace").is_err(),
        "a late query must not read a different current Workspace"
    );
    assert!(
        root_to_open(&workbench, "stale-workspace").is_err(),
        "a late root shortcut must not redirect another Workspace"
    );
    std::fs::rename(&selected, repo.root.join("retired")).unwrap();
    std::fs::create_dir(&selected).unwrap();
    assert!(
        workspace_status(&workbench, id).is_err(),
        "a replaced directory cannot reuse the registration"
    );
    let plain = repo.area.path().join("plain");
    std::fs::create_dir(&plain).unwrap();
    let durio_protocol::app::OpenWorkspace::Opened { view, .. } =
        workbench.open(async { Ok(Some(plain)) }).await
    else {
        panic!("plain directory opens");
    };
    assert!(
        root_to_open(&workbench, &view.workspace.id).is_err(),
        "non-Git workspaces have no repository root shortcut"
    );
}

#[test]
fn metadata_targets_include_ancestor_and_linked_worktree_storage_outside_the_workspace() {
    let repo = GitFixture::new();
    repo.write("src/a", "base");
    repo.commit();
    let common = repo.root.join(".git").canonicalize().unwrap();
    assert_eq!(
        metadata_paths(&repo.root.join("src")).unwrap(),
        vec![common.clone()],
        "a subdirectory needs its ancestor repository metadata"
    );
    let linked = repo.area.path().join("linked");
    repo.git(&["worktree", "add", "-b", "linked", linked.to_str().unwrap()]);
    assert_eq!(
        metadata_paths(&linked).unwrap(),
        vec![common],
        "commonDir includes the linked HEAD/index and shared refs"
    );
    assert!(
        metadata_paths(&repo.root).unwrap().is_empty(),
        "the Workspace recursive watch already covers its own .git"
    );
    let plain = repo.area.path().join("plain");
    std::fs::create_dir(&plain).unwrap();
    assert!(metadata_paths(&plain).unwrap().is_empty());
}

#[test]
fn a_configured_workdir_elsewhere_is_not_presented_as_an_ancestor_repository() {
    let repo = GitFixture::new();
    repo.write("tracked", "base");
    repo.commit();
    let elsewhere = repo.area.path().join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    repo.git(&["config", "core.worktree", elsewhere.to_str().unwrap()]);
    assert!(
        matches!(tree_status(&repo.root), GitTreeStatus::Failed { .. }),
        "an unrelated workdir cannot be offered as this Workspace's parent repository"
    );
}

#[test]
fn submodules_remain_nested_when_uninitialized_and_do_not_hide_main_changes() {
    let source = GitFixture::new();
    source.write("inside", "base");
    source.commit();
    let repo = GitFixture::new();
    repo.git(&[
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        source.root.to_str().unwrap(),
        "vendor/module",
    ]);
    repo.commit();
    std::fs::write(
        repo.root.join(".git/modules/vendor/module/index"),
        b"corrupt nested index",
    )
    .unwrap();
    match tree_status(&repo.root) {
        GitTreeStatus::Ready {
            nested, entries, ..
        } => {
            assert_eq!(nested, ["vendor/module"]);
            assert!(
                entries.is_empty(),
                "nested index failure must not affect the main Repository"
            );
        }
        other => panic!("main Repository status remains readable: {other:?}"),
    }
    let modules = std::fs::read(repo.root.join(".gitmodules")).unwrap();
    repo.write(".gitmodules", "invalid [ config\n");
    match tree_status(&repo.root) {
        GitTreeStatus::Ready {
            nested, entries, ..
        } => {
            assert_eq!(nested, ["vendor/module"]);
            assert_eq!(
                entries,
                vec![GitTreeEntry {
                    path: ".gitmodules".into(),
                    status: GitFileStatus::Modified
                }]
            );
        }
        other => panic!("submodule configuration errors must not hide main file status: {other:?}"),
    }
    std::fs::write(repo.root.join(".gitmodules"), modules).unwrap();
    repo.git(&["submodule", "deinit", "-f", "vendor/module"]);
    match tree_status(&repo.root) {
        GitTreeStatus::Ready {
            nested, entries, ..
        } => {
            assert_eq!(
                nested,
                ["vendor/module"],
                "an uninitialized submodule is still a nested repository entry"
            );
            assert!(entries.is_empty());
        }
        other => panic!("main Repository remains readable: {other:?}"),
    }
}

#[test]
fn an_unstaged_rename_uses_its_destination_in_the_tree() {
    let repo = GitFixture::new();
    repo.write(
        "old",
        "an original file with enough distinct content for rename detection\n",
    );
    repo.commit();
    std::fs::rename(repo.root.join("old"), repo.root.join("new")).unwrap();
    assert_eq!(
        entries(tree_status(&repo.root)),
        vec![GitTreeEntry {
            path: "new".into(),
            status: GitFileStatus::Renamed
        }]
    );
}

/// 票 147：同 Project 含 2 个 Git 仓库＋1 个非 Git 目录时，并发读取 `git_tree_status`、分支与历史均成功且互不报错，
/// 且 `refresh_workspace` 不覆盖其他根的监听；已软移除或目录不可用的 Workspace 按显式 `workspace_id` 拒绝。
#[tokio::test]
async fn concurrent_multi_root_git_reads_succeed_across_two_repos_and_non_git_dir() {
    use durio_protocol::app::{AddWorkspace, OpenWorkspace};
    use durio_protocol::git_history::{GitHistoryRead, GitHistoryRequest};
    use std::sync::Arc;

    let repo_a = GitFixture::new();
    repo_a.write("a.txt", "alpha-v1\n");
    repo_a.commit();
    repo_a.write("a.txt", "alpha-v2\n");

    let repo_b_dir = repo_a.area.path().join("repo-b");
    std::fs::create_dir_all(&repo_b_dir).unwrap();
    repo_a.git_at(&repo_b_dir, &["init", "-b", "feature-b"]);
    repo_a.git_at(&repo_b_dir, &["config", "user.name", "Test"]);
    repo_a.git_at(&repo_b_dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(repo_b_dir.join("b.txt"), "beta-v1\n").unwrap();
    repo_a.git_at(&repo_b_dir, &["add", "b.txt"]);
    repo_a.git_at(&repo_b_dir, &["commit", "-qm", "init-b"]);
    std::fs::write(repo_b_dir.join("b.txt"), "beta-v2\n").unwrap();

    let plain_dir = repo_a.area.path().join("plain-notes");
    std::fs::create_dir_all(&plain_dir).unwrap();
    std::fs::write(plain_dir.join("notes.txt"), "plain\n").unwrap();

    let workbench = Arc::new(repo_a.workbench());
    let OpenWorkspace::Opened {
        view: view_a,
        project,
        ..
    } = workbench
        .open(async { Ok(Some(repo_a.root.clone())) })
        .await
    else {
        panic!("expected repo A opened");
    };
    let AddWorkspace::Added { view: view_b, .. } = workbench
        .add_workspace(&project.id, async { Ok(Some(repo_b_dir.clone())) })
        .await
    else {
        panic!("expected repo B added to same project");
    };
    let AddWorkspace::Added { view: view_c, .. } = workbench
        .add_workspace(&project.id, async { Ok(Some(plain_dir.clone())) })
        .await
    else {
        panic!("expected plain dir added to same project");
    };

    // Repo A stays current/active while all 3 workspaces are read concurrently.
    let watch = Arc::new(crate::file_watch::FileWatch::new(Arc::new(|_| {})));
    let ws_a = view_a.workspace.id.clone();
    let ws_b = view_b.workspace.id.clone();
    let ws_c = view_c.workspace.id.clone();

    let handles: Vec<_> = [
        (ws_a.clone(), "a"),
        (ws_b.clone(), "b"),
        (ws_c.clone(), "c"),
    ]
    .into_iter()
    .map(|(ws, kind)| {
        let wb = workbench.clone();
        let fw = watch.clone();
        std::thread::spawn(move || {
            for _ in 0..4 {
                let status = refresh_workspace(&wb, &fw, &ws).unwrap();
                match kind {
                    "a" => {
                        let GitTreeStatus::Ready { repository, .. } = status else {
                            panic!("repo A must be Ready, got {status:?}");
                        };
                        assert_eq!(repository.head, GitHead::Branch { name: "main".into() });
                        let branches = workspace_branches(&wb, &ws).unwrap();
                        assert_eq!(branches.head, GitHead::Branch { name: "main".into() });
                        let GitHistoryRead::Page { page } = workspace_history(
                            &wb,
                            &ws,
                            GitHistoryRequest::Page { cursor: None },
                        )
                        .unwrap() else {
                            panic!("expected history page for repo A");
                        };
                        assert_eq!(page.commits.len(), 1);
                        let diff = workspace_diff(&wb, &ws, "a.txt", GitComparison::WorktreeToHead)
                            .unwrap();
                        assert_eq!(diff.path, "a.txt");
                    }
                    "b" => {
                        let GitTreeStatus::Ready { repository, .. } = status else {
                            panic!("repo B must be Ready, got {status:?}");
                        };
                        assert_eq!(
                            repository.head,
                            GitHead::Branch {
                                name: "feature-b".into()
                            }
                        );
                        let branches = workspace_branches(&wb, &ws).unwrap();
                        assert_eq!(
                            branches.head,
                            GitHead::Branch {
                                name: "feature-b".into()
                            }
                        );
                        let GitHistoryRead::Page { page } = workspace_history(
                            &wb,
                            &ws,
                            GitHistoryRequest::Page { cursor: None },
                        )
                        .unwrap() else {
                            panic!("expected history page for repo B");
                        };
                        assert_eq!(page.commits.len(), 1);
                        assert_eq!(page.commits[0].title, "init-b");
                        let diff = workspace_diff(&wb, &ws, "b.txt", GitComparison::WorktreeToHead)
                            .unwrap();
                        assert_eq!(diff.path, "b.txt");
                    }
                    "c" => {
                        assert!(matches!(status, GitTreeStatus::NotRepository { .. }));
                        let branch_err = workspace_branches(&wb, &ws).unwrap_err();
                        assert!(
                            !branch_err.contains("当前 Workspace 已改变"),
                            "non-git error must not report singleton mismatch: {branch_err}"
                        );
                        let history_err = workspace_history(
                            &wb,
                            &ws,
                            GitHistoryRequest::Page { cursor: None },
                        )
                        .unwrap_err();
                        assert!(
                            !history_err.contains("当前 Workspace 已改变"),
                            "non-git history error must not report singleton mismatch: {history_err}"
                        );
                    }
                    _ => unreachable!(),
                }
            }
        })
    })
    .collect();

    for handle in handles {
        handle.join().unwrap();
    }

    // Soft-removed Workspace is refused by explicit workspace_id lookup.
    workbench
        .store()
        .lock()
        .unwrap()
        .inject_failure_for_test(&format!(
            "UPDATE workspace SET removed_at = 12345 WHERE id = '{ws_b}'"
        ));
    let removed_err = workspace_status(&workbench, &ws_b).unwrap_err();
    assert!(removed_err.contains("不存在或已移除"), "{removed_err}");
    assert!(
        workspace_diff(&workbench, &ws_b, "b.txt", GitComparison::WorktreeToHead)
            .unwrap_err()
            .contains("不存在或已移除")
    );

    // Unavailable Workspace (directory deleted) is refused cleanly.
    std::fs::remove_dir_all(&plain_dir).unwrap();
    let unavailable_err = workspace_status(&workbench, &ws_c).unwrap_err();
    assert!(unavailable_err.contains("不可读"), "{unavailable_err}");
}
