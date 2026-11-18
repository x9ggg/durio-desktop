//! 合并冲突的收尾：标记为已解决、继续与中止，经真实执行监督器在 Seatbelt 边界内执行（P2 场景 8、11）。
use super::branches::{checkpoint_rows, current_branch, working_state, workspace_scope};
use super::*;
use durio_protocol::git_effects::GitOperation;

fn commit_as(fx: &Fx, message: &str) {
    fx.repo.git(&["add", "-A"]);
    fx.repo.git(&["commit", "-q", "-m", message]);
}

/// main 与 topic 都改了 a.txt；topic 修改 gone.txt 而 main 删除了它（没有冲突标记的冲突）。
fn diverged(fx: &Fx) {
    fx.repo.write("a.txt", "base\n");
    fx.repo.write("gone.txt", "base\n");
    commit_as(fx, "base");
    fx.repo.git(&["switch", "-q", "-c", "topic"]);
    fx.repo.write("a.txt", "theirs\n");
    fx.repo.write("gone.txt", "theirs\n");
    commit_as(fx, "topic change");
    fx.repo.git(&["switch", "-q", "main"]);
    fx.repo.write("a.txt", "ours\n");
    fx.repo.git(&["rm", "-q", "gone.txt"]);
    commit_as(fx, "main change");
}

fn conflicted(fx: &Fx, args: &[&str]) {
    assert!(
        !fx.repo.command_at(&fx.repo.root, args).status.success(),
        "the fixture {args:?} must stop at a real merge conflict"
    );
}

fn unmerged(fx: &Fx) -> String {
    fx.repo.git(&["diff", "--name-only", "--diff-filter=U"])
}

fn mark(path: &str) -> GitPanelAction {
    GitPanelAction::MarkResolved { path: path.into() }
}

fn operation(fx: &Fx) -> Option<GitOperation> {
    fx.panel.in_progress(&fx.workspace_id).unwrap().operation
}

#[tokio::test]
async fn marking_resolved_stages_files_and_deletions_and_committing_the_prepared_message_completes_the_merge()
 {
    let fx = Fx::new().await;
    diverged(&fx);
    conflicted(&fx, &["merge", "topic"]);
    fx.repo.write("a.txt", "resolved by hand\n");
    std::fs::remove_file(fx.repo.root.join("gone.txt")).unwrap();
    fx.perform(mark("a.txt")).await;
    fx.perform(mark("gone.txt")).await;
    assert_eq!(unmerged(&fx), "", "both conflicts are marked resolved");
    let refused = refusal(fx.panel.perform(&fx.workspace_id, mark("a.txt")).await);
    assert!(
        refused.contains("冲突"),
        "only an unresolved conflict can be marked: {refused}"
    );
    assert_eq!(fx.repo.git(&["show", ":a.txt"]), "resolved by hand");
    assert_eq!(
        fx.repo.git(&["ls-files", "--", "gone.txt"]),
        "",
        "marking a deleted file stages its deletion"
    );

    let progress = fx.panel.in_progress(&fx.workspace_id).unwrap();
    assert_eq!(progress.operation, Some(GitOperation::Merge));
    assert!(
        progress
            .continue_unavailable
            .as_deref()
            .is_some_and(|why| why.contains("CommitBox")),
        "a merge is completed by committing, not by a continue command: {progress:?}"
    );
    assert_eq!(
        progress.merge_message.as_deref(),
        Some("Merge branch 'topic'\n"),
        "CommitBox is offered git's prepared merge message without its comment lines"
    );
    fx.perform(GitPanelAction::Commit {
        message: progress.merge_message.unwrap(),
    })
    .await;
    assert_eq!(
        fx.repo
            .git(&["rev-list", "--parents", "-n", "1", "HEAD"])
            .split(' ')
            .count(),
        3,
        "the commit completes the merge with both parents"
    );
    assert_eq!(
        fx.repo.git(&["log", "-1", "--format=%B"]),
        "Merge branch 'topic'"
    );
    assert_eq!(operation(&fx), None);
    let records = fx.panel.records(&fx.workspace_id).unwrap();
    assert_eq!(records.len(), 3, "the refused mark records nothing");
    assert!(
        records.iter().all(|record| record.result.is_some()),
        "every step keeps its intent and its result: {records:?}"
    );
    fx.close().await;
}

fn subjects(fx: &Fx) -> String {
    fx.repo.git(&["log", "--format=%s"])
}

fn exit_code(record: &GitPanelRecord) -> Option<i32> {
    match record.result.as_ref().map(|result| &result.execution) {
        Some(GitPanelExecution::Finished {
            exit: Some(ExecExit::Code { code }),
            ..
        }) => Some(*code),
        _ => None,
    }
}

fn workspace_conflicts(fx: &Fx) -> Vec<String> {
    let GitTreeStatus::Ready { changes, .. } =
        git_read::workspace_status(&fx.workbench, &fx.workspace_id).unwrap()
    else {
        panic!("the Workspace stays a readable repository");
    };
    changes.conflicts.into_iter().map(|c| c.path).collect()
}

#[tokio::test]
async fn continuing_a_rebase_accepts_gits_messages_and_a_later_conflict_returns_to_the_conflict_view()
 {
    let fx = Fx::new().await;
    fx.repo.write("a.txt", "base\n");
    commit_as(&fx, "base");
    fx.repo.git(&["switch", "-q", "-c", "topic"]);
    fx.repo.write("a.txt", "first\n");
    commit_as(&fx, "first topic commit");
    fx.repo.write("a.txt", "second\n");
    commit_as(&fx, "second topic commit");
    fx.repo.git(&["switch", "-q", "main"]);
    fx.repo.write("a.txt", "main\n");
    commit_as(&fx, "main commit");
    fx.repo.git(&["switch", "-q", "topic"]);
    conflicted(&fx, &["rebase", "main"]);
    assert_eq!(
        fx.panel
            .in_progress(&fx.workspace_id)
            .unwrap()
            .merge_message,
        None,
        "only a merge offers its prepared message to CommitBox"
    );

    fx.repo.write("a.txt", "first on main\n");
    fx.perform(mark("a.txt")).await;
    let next = fx
        .panel
        .perform(&fx.workspace_id, GitPanelAction::Continue)
        .await
        .unwrap();
    assert!(
        exit_code(&next).is_some_and(|code| code != 0),
        "git stops at the next commit's conflict: {next:?}"
    );
    assert_eq!(operation(&fx), Some(GitOperation::Rebase));
    assert_eq!(
        workspace_conflicts(&fx),
        ["a.txt"],
        "the new conflict is presented again"
    );
    assert!(
        fx.panel
            .in_progress(&fx.workspace_id)
            .unwrap()
            .continue_unavailable
            .is_some()
    );

    fx.repo.write("a.txt", "second on main\n");
    fx.perform(mark("a.txt")).await;
    let continued = fx.perform(GitPanelAction::Continue).await;
    assert!(
        continued.result.unwrap().moved_files,
        "continuing may move working files, so open buffers are rechecked"
    );
    assert_eq!(operation(&fx), None);
    assert_eq!(current_branch(&fx), "topic");
    assert_eq!(
        subjects(&fx),
        "second topic commit\nfirst topic commit\nmain commit\nbase",
        "the rebased commits keep git's prepared messages"
    );
    assert_eq!(
        std::fs::read_to_string(fx.repo.root.join("a.txt")).unwrap(),
        "second on main\n"
    );
    fx.close().await;
}

#[tokio::test]
async fn continuing_a_cherry_pick_or_a_revert_commits_with_gits_prepared_message() {
    let fx = Fx::new().await;
    fx.repo.write("a.txt", "base\n");
    commit_as(&fx, "base");
    fx.repo.git(&["switch", "-q", "-c", "topic"]);
    fx.repo.write("a.txt", "picked\n");
    commit_as(&fx, "pick me");
    fx.repo.git(&["switch", "-q", "main"]);
    fx.repo.write("a.txt", "main\n");
    commit_as(&fx, "main commit");
    conflicted(&fx, &["cherry-pick", "topic"]);
    assert_eq!(operation(&fx), Some(GitOperation::CherryPick));
    fx.repo.write("a.txt", "main and picked\n");
    fx.perform(mark("a.txt")).await;
    fx.perform(GitPanelAction::Continue).await;
    assert_eq!(operation(&fx), None);
    assert_eq!(fx.repo.git(&["log", "-1", "--format=%s"]), "pick me");

    fx.repo.write("a.txt", "later\n");
    commit_as(&fx, "later commit");
    conflicted(&fx, &["revert", "HEAD~1"]);
    assert_eq!(operation(&fx), Some(GitOperation::Revert));
    fx.repo.write("a.txt", "reverted\n");
    fx.perform(mark("a.txt")).await;
    // 票 99 A5：继续不取写入归属（规格 86 §3 只让切换与中止取），Agent 正在写入时照样可以继续。
    let agent = fx
        .writes
        .acquire(workspace_scope(&fx))
        .now_or_never()
        .expect("the fixture Agent takes the Workspace write ownership");
    assert_eq!(
        fx.panel
            .in_progress(&fx.workspace_id)
            .unwrap()
            .continue_unavailable,
        None
    );
    fx.perform(GitPanelAction::Continue).await;
    drop(agent);
    assert_eq!(operation(&fx), None);
    assert_eq!(
        fx.repo.git(&["log", "-1", "--format=%s"]),
        "Revert \"pick me\""
    );
    assert_eq!(fx.repo.git(&["show", "HEAD:a.txt"]), "reverted");
    fx.close().await;
}

#[tokio::test]
async fn continuing_is_unavailable_until_every_conflict_in_the_repository_is_resolved() {
    let fx = Fx::in_subdirectory("app").await;
    fx.repo.write("app/inside.txt", "base\n");
    fx.repo.write("outside.txt", "base\n");
    commit_as(&fx, "base");
    fx.repo.git(&["switch", "-q", "-c", "topic"]);
    fx.repo.write("app/inside.txt", "picked\n");
    fx.repo.write("outside.txt", "picked\n");
    commit_as(&fx, "pick me");
    fx.repo.git(&["switch", "-q", "main"]);
    fx.repo.write("app/inside.txt", "main\n");
    fx.repo.write("outside.txt", "main\n");
    commit_as(&fx, "main commit");
    conflicted(&fx, &["cherry-pick", "topic"]);
    let head = fx.repo.git(&["rev-parse", "HEAD"]);
    let unavailable = |fx: &Fx| {
        fx.panel
            .in_progress(&fx.workspace_id)
            .unwrap()
            .continue_unavailable
    };
    let reason = unavailable(&fx).expect("two conflicts are unresolved");
    assert!(reason.contains("未解决"), "{reason}");
    let refused = refusal(
        fx.panel
            .perform(&fx.workspace_id, GitPanelAction::Continue)
            .await,
    );
    assert!(refused.contains("未解决"), "{refused}");

    // 子目录 Workspace 的执行边界不覆盖上级的仓库元数据（票 93/96），这里由用户在终端标记 Workspace 内的冲突。
    fx.repo.write("app/inside.txt", "resolved\n");
    fx.repo.git(&["add", "app/inside.txt"]);
    assert!(
        workspace_conflicts(&fx).is_empty(),
        "the Workspace itself shows no conflict any more"
    );
    let reason =
        unavailable(&fx).expect("the conflict outside the Workspace still blocks continuing");
    assert!(reason.contains("未解决"), "{reason}");
    let refused = refusal(
        fx.panel
            .perform(&fx.workspace_id, GitPanelAction::Continue)
            .await,
    );
    assert!(refused.contains("未解决"), "{refused}");
    assert_eq!(fx.repo.git(&["rev-parse", "HEAD"]), head);
    assert_eq!(operation(&fx), Some(GitOperation::CherryPick));
    assert!(
        fx.panel.records(&fx.workspace_id).unwrap().is_empty(),
        "refused continues record nothing"
    );

    fx.repo.write("outside.txt", "resolved\n");
    fx.repo.git(&["add", "outside.txt"]);
    let reason =
        unavailable(&fx).expect("the subdirectory cannot run git (spec 86 US2, ticket 22)");
    assert!(
        !reason.contains("未解决") && reason.contains("打开仓库根"),
        "every conflict in the repository is resolved; only the root can continue: {reason}"
    );
    let root = git_read::root_to_open(&fx.workbench, &fx.workspace_id).unwrap();
    let durio_protocol::app::OpenWorkspace::Opened { view, .. } =
        fx.workbench.open(async { Ok(Some(root)) }).await
    else {
        panic!("the repository root must open");
    };
    assert_eq!(
        fx.panel
            .in_progress(&view.workspace.id)
            .unwrap()
            .continue_unavailable,
        None,
        "every conflict in the repository is resolved"
    );
    fx.close().await;
}

#[tokio::test]
async fn aborting_returns_the_repository_to_before_the_operation_and_drops_the_resolutions() {
    let fx = Fx::new().await;
    diverged(&fx);
    let files = ["a.txt", "gone.txt"];
    let before_merge = (
        fx.repo.git(&["rev-parse", "HEAD"]),
        working_state(&fx, &files),
    );
    let checkpoints = checkpoint_rows(&fx);
    conflicted(&fx, &["merge", "topic"]);
    fx.repo.write("a.txt", "resolved by hand\n");
    fx.perform(mark("a.txt")).await;
    assert_eq!(
        fx.panel
            .in_progress(&fx.workspace_id)
            .unwrap()
            .abort_unavailable,
        None
    );
    let aborted = fx.perform(GitPanelAction::Abort).await;
    assert!(aborted.result.as_ref().unwrap().moved_files);
    assert_eq!(operation(&fx), None);
    assert_eq!(
        (
            fx.repo.git(&["rev-parse", "HEAD"]),
            working_state(&fx, &files)
        ),
        before_merge,
        "HEAD, index and working files are back to before the merge"
    );
    assert_eq!(
        checkpoints,
        checkpoint_rows(&fx),
        "no checkpoint is created before aborting"
    );
    let records = fx.panel.records(&fx.workspace_id).unwrap();
    assert_eq!(
        records.last(),
        Some(&aborted),
        "the abort keeps its intent and result"
    );

    fx.repo.git(&["switch", "-q", "topic"]);
    let before_rebase = (
        fx.repo.git(&["rev-parse", "HEAD"]),
        working_state(&fx, &files),
    );
    conflicted(&fx, &["rebase", "main"]);
    fx.perform(GitPanelAction::Abort).await;
    assert_eq!(operation(&fx), None);
    assert_eq!(current_branch(&fx), "topic");
    assert_eq!(
        (
            fx.repo.git(&["rev-parse", "HEAD"]),
            working_state(&fx, &files)
        ),
        before_rebase
    );
    let refused = refusal(
        fx.panel
            .perform(&fx.workspace_id, GitPanelAction::Abort)
            .await,
    );
    assert!(refused.contains("没有进行中"), "{refused}");
    fx.close().await;
}

/// 仓库的 reference-transaction 程序在中止更新引用时停住，直到夹具放行。
fn gated_references(fx: &Fx) {
    use std::os::unix::fs::PermissionsExt;
    let hook = fx.repo.root.join(".git/hooks/reference-transaction");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::write(
        &hook,
        r#"#!/bin/sh
printf started > gate-started
count=0
while [ "$count" -lt 500 ]; do
  if [ -e gate-release ]; then exit 0; fi
  count=$((count + 1))
  /bin/sleep 0.01
done
exit 93
"#,
    )
    .unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[tokio::test]
async fn aborting_is_unavailable_while_a_write_run_is_unsettled_and_holds_write_ownership_while_git_runs()
 {
    let fx = Fx::new().await;
    diverged(&fx);
    conflicted(&fx, &["merge", "topic"]);
    let abort_unavailable = |fx: &Fx| {
        fx.panel
            .in_progress(&fx.workspace_id)
            .unwrap()
            .abort_unavailable
    };
    let scope = workspace_scope(&fx);
    let agent = fx.writes.acquire(scope.clone()).now_or_never().unwrap();
    let reason = abort_unavailable(&fx).expect("an Agent write blocks aborting");
    assert!(
        reason.contains("正在写入") && reason.contains("中止"),
        "{reason}"
    );
    let refused = refusal(
        fx.panel
            .perform(&fx.workspace_id, GitPanelAction::Abort)
            .await,
    );
    assert!(
        refused.contains("正在写入") && refused.contains("中止"),
        "{refused}"
    );
    assert_eq!(operation(&fx), Some(GitOperation::Merge));
    drop(agent);

    let run = crate::review::tests::accept_run(fx.workbench.store(), &fx.workspace_id, "stopping");
    crate::restore::tests::pending_collection(fx.workbench.store(), &run);
    let reason = abort_unavailable(&fx).expect("an unsettled Run blocks aborting");
    assert!(reason.contains(&run) && reason.contains("中止"), "{reason}");
    let refused = refusal(
        fx.panel
            .perform(&fx.workspace_id, GitPanelAction::Abort)
            .await,
    );
    assert!(
        refused.contains(&run) && refused.contains("未收束"),
        "{refused}"
    );
    assert_eq!(operation(&fx), Some(GitOperation::Merge));
    assert!(fx.panel.records(&fx.workspace_id).unwrap().is_empty());
    fx.close().await;
}

#[tokio::test]
async fn aborting_holds_the_workspace_write_ownership_until_git_has_finished() {
    let fx = Fx::new().await;
    diverged(&fx);
    conflicted(&fx, &["merge", "topic"]);
    let scope = workspace_scope(&fx);
    gated_references(&fx);
    let panel = fx.panel.clone();
    let id = fx.workspace_id.clone();
    let aborting = tokio::spawn(async move { panel.perform(&id, GitPanelAction::Abort).await });
    entered_gate(&fx).await;
    assert!(
        fx.writes.acquire(scope.clone()).now_or_never().is_none(),
        "an Agent write or a restore must wait while the abort runs"
    );
    fx.repo.write("gate-release", "release\n");
    let record = aborting.await.unwrap().unwrap();
    assert!(succeeded(&record), "{record:?}");
    assert_eq!(operation(&fx), None);
    assert!(
        fx.writes.acquire(scope).now_or_never().is_some(),
        "the ownership is released once the abort has finished"
    );
    fx.close().await;
}

#[tokio::test]
async fn a_merge_resolved_to_the_current_version_is_still_completed_by_committing() {
    let fx = Fx::new().await;
    diverged(&fx);
    conflicted(&fx, &["merge", "topic"]);
    fx.repo.write("a.txt", "ours\n");
    std::fs::remove_file(fx.repo.root.join("gone.txt")).unwrap();
    fx.perform(mark("a.txt")).await;
    fx.perform(mark("gone.txt")).await;
    assert_eq!(
        fx.repo.git(&["diff", "--cached", "--name-only"]),
        "",
        "keeping the current side leaves nothing staged against HEAD"
    );
    let message = fx
        .panel
        .in_progress(&fx.workspace_id)
        .unwrap()
        .merge_message
        .unwrap();
    fx.perform(GitPanelAction::Commit { message }).await;
    assert_eq!(operation(&fx), None);
    assert_eq!(
        fx.repo
            .git(&["rev-list", "--parents", "-n", "1", "HEAD"])
            .split(' ')
            .count(),
        3
    );
    fx.close().await;
}
