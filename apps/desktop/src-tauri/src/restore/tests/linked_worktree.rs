//! 票 122 经接缝 ①：Workspace 是同一 Repository 的 linked worktree（不嵌套），主工作树在它之外。另一边改动的是
//! 共享 refs；这边的恢复前检查只比较自己的 HEAD。共享 Git 目录里配置的程序，在基线扫描、宿主读取与恢复路径上都不执行。
use super::*;
use crate::test_support::git::GitFixture;
use durio_protocol::git::RestoreGitCheck;
use std::os::unix::fs::PermissionsExt;

/// 主工作树建在 `outside`，`ws`（已登记的空目录）成为它在 `linked` 分支上的 linked worktree。
fn linked_worktree(fx: &Fx) -> GitFixture {
    let git = GitFixture::new();
    let main = &fx.r.outside;
    git.git_at(main, &["init", "-b", "main"]);
    git.git_at(main, &["config", "user.name", "Fixture"]);
    git.git_at(main, &["config", "user.email", "fixture@example.invalid"]);
    fs::write(main.join("file.txt"), "baseline\n").unwrap();
    git.git_at(main, &["add", "."]);
    git.git_at(main, &["commit", "-qm", "baseline"]);
    git.git_at(
        main,
        &[
            "worktree",
            "add",
            "-qb",
            "linked",
            fx.r.ws.to_str().unwrap(),
        ],
    );
    git
}

#[tokio::test]
async fn commits_and_branch_changes_in_the_main_worktree_leave_the_linked_restore_precheck_unchanged()
 {
    let fx = fx().await;
    let git = linked_worktree(&fx);
    let main = fx.r.outside.clone();
    let batch = fx.r.open_batch();
    fx.r.write("file.txt", "agent\n");
    fx.r.settle(&batch);

    fs::write(main.join("file.txt"), "main moved on\n").unwrap();
    git.git_at(&main, &["commit", "-qam", "main moves the shared branch"]);
    git.git_at(&main, &["switch", "-qc", "elsewhere"]);
    git.git_at(&main, &["branch", "-qf", "main", "HEAD~1"]);
    let index =
        fs::read(git.git_at(&fx.r.ws, &["rev-parse", "--absolute-git-dir"]) + "/index").unwrap();

    assert_eq!(
        fx.restore.precheck(&batch).unwrap(),
        RestoreGitCheck::Unchanged,
        "the other worktree's commits and branch changes move shared refs, not this worktree's HEAD"
    );
    assert_eq!(
        fx.whole(&batch, ConflictChoice::HoldBatch).await.state,
        RestoreState::Restored
    );
    assert_eq!(fx.bytes("file.txt").unwrap(), b"baseline\n");
    assert_eq!(
        fs::read(git.git_at(&fx.r.ws, &["rev-parse", "--absolute-git-dir"]) + "/index").unwrap(),
        index,
        "restore preserves the linked worktree's index"
    );
    assert_eq!(
        fs::read_to_string(main.join("file.txt")).unwrap(),
        "main moved on\n",
        "restoring the linked worktree never writes the main worktree"
    );

    git.git_at(
        &fx.r.ws,
        &["commit", "-q", "--allow-empty", "-m", "this worktree moves"],
    );
    assert!(
        matches!(
            fx.restore.precheck(&batch).unwrap(),
            RestoreGitCheck::Changed {
                head_changed: true,
                ..
            }
        ),
        "a change of this worktree's own HEAD is still disclosed"
    );
}

#[tokio::test]
async fn programs_configured_in_the_shared_git_directory_never_run_for_the_baseline_host_reads_or_restore()
 {
    let fx = fx().await;
    let git = linked_worktree(&fx);
    let main = fx.r.outside.clone();
    fs::write(fx.r.ws.join(".gitattributes"), "file.txt filter=sentinel\n").unwrap();
    git.git_at(&fx.r.ws, &["add", ".gitattributes"]);
    git.git_at(&fx.r.ws, &["commit", "-qm", "attributes"]);
    let marker = fx.r.outside.parent().unwrap().join("executed");
    let program = fx.r.outside.parent().unwrap().join("program");
    fs::write(
        &program,
        format!("#!/bin/sh\ntouch '{}'\ncat\n", marker.display()),
    )
    .unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let hooks = fx.r.outside.parent().unwrap().join("hooks");
    fs::create_dir(&hooks).unwrap();
    for hook in [
        "post-index-change",
        "post-checkout",
        "reference-transaction",
        "pre-commit",
    ] {
        fs::copy(&program, hooks.join(hook)).unwrap();
        fs::copy(&program, main.join(".git/hooks").join(hook)).unwrap();
    }
    let program = program.to_str().unwrap();
    // 配置写进共享 Git 目录（主工作树的 .git/config），linked worktree 读到的是同一份。
    for (key, value) in [
        ("core.fsmonitor", program),
        ("filter.sentinel.clean", program),
        ("filter.sentinel.smudge", program),
        ("filter.sentinel.process", program),
        ("credential.helper", program),
        ("core.hooksPath", hooks.to_str().unwrap()),
    ] {
        git.git_at(&main, &["config", key, value]);
    }
    assert!(!marker.exists(), "the fixture itself ran nothing yet");

    let batch = fx.r.open_batch();
    fx.r.write("file.txt", "agent\n");
    // 宿主 Git 读取必须真的读完：失败时只返回 Failed，「没有执行」就证明不了什么。
    let status = crate::git_read::tree_status(&fx.r.ws);
    let durio_protocol::git::GitTreeStatus::Ready { changes, .. } = &status else {
        panic!("the host Git read completes in the linked worktree: {status:?}");
    };
    assert!(
        format!("{changes:?}").contains("file.txt"),
        "the read sees the agent's change: {changes:?}"
    );
    crate::git_read::capture_head(&fx.r.ws).unwrap();
    let before = crate::git_read::observe(&fx.r.ws).unwrap().unwrap();
    crate::git_read::effects(&fx.r.ws, &before).unwrap();
    fx.r.settle(&batch);
    assert_eq!(
        fx.restore.precheck(&batch).unwrap(),
        RestoreGitCheck::Unchanged
    );
    assert_eq!(
        fx.whole(&batch, ConflictChoice::HoldBatch).await.state,
        RestoreState::Restored
    );
    assert_eq!(fx.bytes("file.txt").unwrap(), b"baseline\n");
    assert!(
        !marker.exists(),
        "hooks, filters and fsmonitor of the shared Git directory must not run on the baseline scan, host reads or restore"
    );
    // 阳性对照：同一份配置下，系统 git 在这个 linked worktree 里确实会执行它们。
    let _ = git.command_at(&fx.r.ws, &["status"]);
    assert!(
        marker.exists(),
        "the configured programs are live for the linked worktree"
    );
}
