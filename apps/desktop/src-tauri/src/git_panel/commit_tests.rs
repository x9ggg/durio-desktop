//! 提交经真实 GitPanel 与监督器，核对仓库和可回读记录。
use super::tests::{Fx, refusal};
use super::*;
use crate::store::CoreStore;
use durio_protocol::git::GitTreeStatus;

#[tokio::test]
async fn committing_preserves_partial_staging_and_the_users_verbatim_message() {
    let fx = Fx::new().await;
    fx.repo.write("部分 文件.txt", "base\n");
    fx.repo.commit();
    fx.repo.write("部分 文件.txt", "staged\n");
    fx.repo.git(&["add", "."]);
    fx.repo.write("部分 文件.txt", "staged\nunstaged remains\n");
    fx.repo.write("untracked.txt", "not in commit\n");
    let message = "修复 '引号' 和 \"双引号\"\n\n# 保留原始内容\n  缩进与末尾空格  \n";
    let before = fx.repo.git(&["rev-parse", "HEAD"]);
    let record = fx
        .perform(GitPanelAction::Commit {
            message: message.into(),
        })
        .await;
    assert_eq!(
        fx.repo.git(&["show", "HEAD:部分 文件.txt"]),
        "staged",
        "commit must use the index without restaging the working file"
    );
    assert_eq!(
        std::fs::read_to_string(fx.repo.root.join("部分 文件.txt")).unwrap(),
        "staged\nunstaged remains\n"
    );
    assert!(
        !fx.repo
            .command_at(&fx.repo.root, &["cat-file", "-e", "HEAD:untracked.txt"])
            .status
            .success()
    );
    let object = fx
        .repo
        .command_at(&fx.repo.root, &["cat-file", "commit", "HEAD"]);
    let object = String::from_utf8(object.stdout).unwrap();
    assert_eq!(
        object.split_once("\n\n").unwrap().1,
        message,
        "commit message must retain Unicode, quoting, comments and whitespace"
    );
    let head = fx.repo.git(&["rev-parse", "HEAD"]);
    assert_ne!(head, before);
    assert_eq!(
        record.before.as_ref().unwrap().head.as_deref(),
        Some(before.as_str())
    );
    assert!(
        matches!(&record.result.as_ref().unwrap().after,
        GitPanelPosition::Known { position: Some(capture) } if capture.head.as_deref() == Some(head.as_str())),
        "the persisted result must carry the new commit SHA"
    );
    assert_eq!(fx.panel.records(&fx.workspace_id).unwrap(), vec![record]);
    let GitTreeStatus::Ready { changes, .. } =
        git_read::workspace_status(&fx.workbench, &fx.workspace_id).unwrap()
    else {
        panic!("repository status must refresh");
    };
    assert!(changes.staged.is_empty());
    assert_eq!(changes.unstaged.len(), 1);
    assert_eq!(changes.untracked.len(), 1);
    fx.close().await;
}

#[tokio::test]
async fn committing_on_a_detached_head_stays_detached_at_the_new_commit() {
    use durio_protocol::git::GitHead;
    let fx = Fx::new().await;
    fx.repo.write("file.txt", "first\n");
    fx.repo.commit();
    let first = fx.repo.git(&["rev-parse", "HEAD"]);
    fx.repo.write("file.txt", "second\n");
    fx.repo.commit();
    fx.repo.git(&["switch", "--detach", &first]);
    fx.repo.write("file.txt", "detached work\n");
    fx.repo.git(&["add", "."]);
    let branches = fx.repo.git(&[
        "for-each-ref",
        "--format=%(refname) %(objectname)",
        "refs/heads",
    ]);

    let record = fx
        .perform(GitPanelAction::Commit {
            message: "游离提交\n".into(),
        })
        .await;

    let head = fx.repo.git(&["rev-parse", "HEAD"]);
    assert_ne!(head, first, "the commit must create a new commit");
    assert_eq!(fx.repo.git(&["rev-parse", "HEAD^"]), first);
    assert_eq!(fx.repo.git(&["show", "HEAD:file.txt"]), "detached work");
    assert!(
        !fx.repo
            .command_at(&fx.repo.root, &["symbolic-ref", "-q", "HEAD"])
            .status
            .success(),
        "HEAD must stay detached after the commit"
    );
    assert_eq!(
        fx.repo.git(&[
            "for-each-ref",
            "--format=%(refname) %(objectname)",
            "refs/heads"
        ]),
        branches,
        "a detached commit must not move or create any branch"
    );
    assert!(
        matches!(&record.result.as_ref().unwrap().after,
        GitPanelPosition::Known { position: Some(capture) } if capture.head.as_deref() == Some(head.as_str())),
        "the persisted result must carry the new commit SHA"
    );
    let detached = GitHead::Detached { sha: head.clone() };
    assert_eq!(
        fx.panel.branches(&fx.workspace_id).unwrap().head,
        detached,
        "BranchPicker reads the detached HEAD at the new commit (shown as its short SHA with 从这里创建分支)"
    );
    let GitTreeStatus::Ready { repository, .. } =
        git_read::workspace_status(&fx.workbench, &fx.workspace_id).unwrap()
    else {
        panic!("repository status must refresh");
    };
    assert_eq!(repository.head, detached);
    fx.close().await;
}

#[tokio::test]
async fn blank_messages_and_empty_indexes_are_refused_before_any_operation_is_recorded() {
    let fx = Fx::new().await;
    fx.repo.write("file.txt", "base\n");
    fx.repo.commit();
    fx.repo.write("file.txt", "unstaged only\n");
    let head = fx.repo.git(&["rev-parse", "HEAD"]);
    let commit = |message: &str| {
        fx.panel.perform(
            &fx.workspace_id,
            GitPanelAction::Commit {
                message: message.into(),
            },
        )
    };
    let reason = refusal(commit("有信息\n").await);
    assert!(reason.contains("没有已暂存"), "{reason}");
    fx.repo.git(&["add", "."]);
    for message in ["", " \n\t"] {
        let reason = refusal(commit(message).await);
        assert!(reason.contains("提交信息"), "{reason}");
    }
    assert_eq!(fx.repo.git(&["rev-parse", "HEAD"]), head);
    assert_eq!(
        fx.repo.git(&["diff", "--cached", "--name-only"]),
        "file.txt"
    );
    assert!(
        fx.panel.records(&fx.workspace_id).unwrap().is_empty(),
        "a refused commit must not record or dispatch an operation"
    );
    fx.close().await;
}

#[tokio::test]
async fn staged_content_outside_the_workspace_sends_the_commit_to_the_repository_root() {
    let fx = Fx::in_subdirectory("app").await;
    fx.repo.write("app/inside.txt", "base\n");
    fx.repo.write("outside.txt", "base\n");
    fx.repo.commit();
    fx.repo.write("app/inside.txt", "inside\n");
    fx.repo.write("outside.txt", "outside\n");
    fx.repo.git(&["add", "."]);
    let head = fx.repo.git(&["rev-parse", "HEAD"]);
    let message = GitPanelAction::Commit {
        message: "整个 index\n".into(),
    };
    let reason = refusal(fx.panel.perform(&fx.workspace_id, message.clone()).await);
    assert!(reason.contains("仓库根"), "{reason}");
    assert_eq!(fx.repo.git(&["rev-parse", "HEAD"]), head);
    assert_eq!(
        fx.repo.git(&["diff", "--cached", "--name-only"]),
        "app/inside.txt\noutside.txt",
        "a refused commit keeps the whole index"
    );
    assert!(fx.panel.records(&fx.workspace_id).unwrap().is_empty());
    let root = git_read::root_to_open(&fx.workbench, &fx.workspace_id).unwrap();
    let durio_protocol::app::OpenWorkspace::Opened { view, .. } =
        fx.workbench.open(async { Ok(Some(root)) }).await
    else {
        panic!("the repository root must open");
    };
    let record = fx.panel.perform(&view.workspace.id, message).await.unwrap();
    assert!(
        matches!(
            &record.result.as_ref().unwrap().execution,
            GitPanelExecution::Finished {
                exit: Some(durio_protocol::supervisor::ExecExit::Code { code: 0 }),
                ..
            }
        ),
        "{record:?}"
    );
    assert_eq!(
        fx.repo.git(&["show", "--name-only", "--format=", "HEAD"]),
        "app/inside.txt\noutside.txt",
        "the repository root commits the whole index"
    );
    fx.close().await;
}

fn conflict(fx: &Fx, branch: &str, path: &str) {
    fx.repo.git(&["checkout", "-b", branch]);
    fx.repo.write(path, "theirs\n");
    fx.repo.commit();
    fx.repo.git(&["checkout", "main"]);
    fx.repo.write(path, "ours\n");
    fx.repo.commit();
    assert!(
        !fx.repo
            .command_at(&fx.repo.root, &["merge", branch])
            .status
            .success()
    );
}

#[tokio::test]
async fn unresolved_conflicts_are_refused_before_dispatch_and_outside_ones_point_to_the_root() {
    let fx = Fx::in_subdirectory("app").await;
    fx.repo.write("app/inside.txt", "base\n");
    fx.repo.write("outside.txt", "base\n");
    fx.repo.commit();
    conflict(&fx, "outside-theirs", "outside.txt");
    fx.repo.write("app/staged.txt", "inside\n");
    fx.repo.git(&["add", "app/staged.txt"]);
    let commit = || {
        fx.panel.perform(
            &fx.workspace_id,
            GitPanelAction::Commit {
                message: "合并\n".into(),
            },
        )
    };
    let head = fx.repo.git(&["rev-parse", "HEAD"]);
    let reason = refusal(commit().await);
    assert!(reason.contains("仓库根"), "{reason}");
    fx.repo.git(&["merge", "--abort"]);
    conflict(&fx, "inside-theirs", "app/inside.txt");
    let head_inside = fx.repo.git(&["rev-parse", "HEAD"]);
    let reason = refusal(commit().await);
    assert!(
        reason.contains("冲突") && !reason.contains("仓库根"),
        "{reason}"
    );
    assert_ne!(head, head_inside);
    assert_eq!(fx.repo.git(&["rev-parse", "HEAD"]), head_inside);
    assert_eq!(
        fx.repo.git(&["diff", "--name-only", "--diff-filter=U"]),
        "app/inside.txt"
    );
    assert!(fx.panel.records(&fx.workspace_id).unwrap().is_empty());
    fx.close().await;
}

#[tokio::test]
async fn a_missing_author_identity_is_refused_with_guidance_before_dispatch() {
    let fx = Fx::new().await;
    fx.repo.write("file.txt", "base\n");
    fx.repo.commit();
    fx.repo.git(&["config", "--unset", "user.name"]);
    fx.repo.write("file.txt", "staged\n");
    fx.repo.git(&["add", "."]);
    let head = fx.repo.git(&["rev-parse", "HEAD"]);
    let commit = || {
        fx.panel.perform(
            &fx.workspace_id,
            GitPanelAction::Commit {
                message: "身份\n".into(),
            },
        )
    };
    let reason = refusal(commit().await);
    assert!(
        reason.contains("user.name") && reason.contains("设置"),
        "the refusal names the missing identity and how to set it: {reason:?}"
    );
    fx.repo.git(&["config", "user.name", " "]);
    let reason = refusal(commit().await);
    assert!(
        reason.contains("user.name"),
        "a blank name is no identity: {reason}"
    );
    fx.repo.git(&["config", "--unset", "user.name"]);
    fx.repo.git(&["config", "--unset", "user.email"]);
    std::fs::write(
        fx.repo.area.path().join("synthetic-account/.gitconfig"),
        "[user]\n\tname = 账户 作者\n",
    )
    .unwrap();
    let reason = refusal(commit().await);
    assert!(
        reason.contains("user.email") && !reason.contains("user.name"),
        "{reason}"
    );
    assert_eq!(fx.repo.git(&["rev-parse", "HEAD"]), head);
    assert_eq!(
        fx.repo.git(&["diff", "--cached", "--name-only"]),
        "file.txt"
    );
    // 票 41 Q9 场景 6：缺作者身份与 hook 失败、强制签名一样「记录为失败」；派发前拒绝（规格 86 §3），git 没有启动。
    let records = fx.panel.records(&fx.workspace_id).unwrap();
    let refused: Vec<_> = records
        .iter()
        .map(
            |record| match &record.result.as_ref().map(|r| &r.execution) {
                Some(GitPanelExecution::NotStarted { detail }) => detail.as_str(),
                other => panic!("each refused commit is recorded as not started: {other:?}"),
            },
        )
        .collect();
    assert_eq!(
        refused.len(),
        3,
        "every refused commit is recorded: {records:?}"
    );
    assert!(
        refused[..2]
            .iter()
            .all(|detail| detail.contains("user.name"))
            && refused[2].contains("user.email")
            && !refused[2].contains("user.name"),
        "the record keeps the guidance the user saw: {refused:?}"
    );
    assert!(
        records
            .iter()
            .all(|record| matches!(record.action, GitPanelAction::Commit { .. }))
    );
    fx.repo
        .git(&["config", "user.email", "repository@example.invalid"]);
    commit().await.unwrap();
    assert_eq!(
        fx.repo.git(&["log", "-1", "--format=%an <%ae>"]),
        "账户 作者 <repository@example.invalid>",
        "the commit uses the account and repository identity the precheck read"
    );
    fx.close().await;
}

/// 票 105：缺作者身份在点击前就随状态下发给 CommitBox；原因与派发前预检记下的是同一句判定。
#[tokio::test]
async fn a_missing_author_identity_is_delivered_with_the_status_before_the_click() {
    let fx = Fx::new().await;
    fx.repo.write("file.txt", "base\n");
    fx.repo.commit();
    fx.repo.write("file.txt", "staged\n");
    fx.repo.git(&["add", "."]);
    let watch = crate::file_watch::FileWatch::new(Arc::new(|_| {}));
    let delivered = || match fx.panel.tree_status(&watch, &fx.workspace_id).unwrap() {
        GitTreeStatus::Ready { repository, .. } => repository.commit_unavailable,
        other => panic!("the repository must be readable: {other:?}"),
    };
    assert_eq!(
        delivered(),
        None,
        "with an identity the commit stays available"
    );

    // 账户层缺身份：仓库配置不设，合成账户主目录里没有 ~/.gitconfig。
    fx.repo.git(&["config", "--unset", "user.name"]);
    fx.repo.git(&["config", "--unset", "user.email"]);
    let reason = delivered().expect("a missing identity is a reason before the click");
    assert!(
        reason.contains("user.name")
            && reason.contains("user.email")
            && reason.contains("~/.gitconfig")
            && reason.contains("设置"),
        "the reason names what is missing and where to set it: {reason}"
    );
    let account = fx.repo.area.path().join("synthetic-account/.gitconfig");
    std::fs::write(&account, "[user]\n\tname = 账户 作者\n").unwrap();
    let reason = delivered().unwrap();
    assert!(
        reason.contains("user.email") && !reason.contains("user.name"),
        "{reason}"
    );

    // 状态过期的请求仍到达宿主：派发前预检照旧拒绝并留「未启动」记录，记下的就是下发的那句判定。
    let refused = refusal(
        fx.panel
            .perform(
                &fx.workspace_id,
                GitPanelAction::Commit {
                    message: "过期\n".into(),
                },
            )
            .await,
    );
    assert!(refused.starts_with(&reason), "{refused} / {reason}");
    let records = fx.panel.records(&fx.workspace_id).unwrap();
    assert!(
        matches!(&records[..], [record] if matches!(&record.result.as_ref().unwrap().execution,
            GitPanelExecution::NotStarted { detail } if detail == &refused)),
        "{records:?}"
    );

    std::fs::write(
        &account,
        "[user]\n\tname = 账户 作者\n\temail = account@example.invalid\n",
    )
    .unwrap();
    assert_eq!(
        delivered(),
        None,
        "the account identity makes the commit available"
    );
    fx.close().await;
}

fn failed_with(record: &GitPanelRecord, expected: &str) {
    let result = record.result.as_ref().unwrap();
    assert!(
        matches!(&result.execution,
            GitPanelExecution::Finished { exit: Some(durio_protocol::supervisor::ExecExit::Code { code }), .. } if *code != 0),
        "{record:?}"
    );
    let bytes: Vec<_> = result
        .output
        .iter()
        .flat_map(|chunk| chunk.data.iter().copied())
        .collect();
    assert!(
        String::from_utf8_lossy(&bytes).contains(expected),
        "missing {expected} from {:?}",
        String::from_utf8_lossy(&bytes)
    );
}

#[tokio::test]
async fn hook_and_signing_failures_keep_the_index_and_record_gits_raw_output() {
    use std::os::unix::fs::PermissionsExt;
    let fx = Fx::new().await;
    fx.repo.write("file.txt", "base\n");
    fx.repo.commit();
    fx.repo.write("file.txt", "staged\n");
    fx.repo.git(&["add", "."]);
    let head = fx.repo.git(&["rev-parse", "HEAD"]);
    let hook = fx.repo.root.join(".git/hooks/pre-commit");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::write(
        &hook,
        "#!/bin/sh\nprintf 'HOOK_REJECTED\\n\\377' >&2\nexit 7\n",
    )
    .unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    let commit = || {
        fx.panel.perform(
            &fx.workspace_id,
            GitPanelAction::Commit {
                message: "失败\n".into(),
            },
        )
    };
    let hooked = commit().await.unwrap();
    failed_with(&hooked, "HOOK_REJECTED");
    assert!(
        hooked
            .result
            .as_ref()
            .unwrap()
            .output
            .iter()
            .any(|chunk| chunk.data.contains(&255)),
        "raw hook bytes must be kept"
    );
    std::fs::remove_file(&hook).unwrap();
    fx.repo.git(&["config", "commit.gpgsign", "true"]);
    fx.repo.git(&["config", "gpg.program", "/usr/bin/false"]);
    let unsigned = commit().await.unwrap();
    failed_with(&unsigned, "gpg failed to sign");
    assert_eq!(fx.repo.git(&["rev-parse", "HEAD"]), head);
    assert_eq!(
        fx.repo.git(&["diff", "--cached", "--name-only"]),
        "file.txt"
    );
    assert_eq!(fx.repo.git(&["show", ":file.txt"]), "staged");
    assert_eq!(
        fx.panel.records(&fx.workspace_id).unwrap(),
        vec![hooked, unsigned],
        "both failures are recorded with their raw output"
    );
    fx.close().await;
}

#[tokio::test]
async fn committing_pending_review_files_keeps_their_review_and_leaves_unsaved_buffers_out() {
    use crate::redact::Redactor;
    use durio_protocol::app::{BufferDraft, FileVersion, LineEnding, ReviewState, TextEncoding};
    let fx = Fx::new().await;
    fx.repo.write("reviewed.txt", "base\n");
    fx.repo.commit();
    let store = fx.workbench.store();
    let run = crate::review::tests::accept_run(store, &fx.workspace_id, "run");
    let batch = CoreStore::lock(store)
        .unwrap()
        .begin_change_batch(&run)
        .unwrap();
    let baseline =
        crate::baseline::capture(&fx.repo.root, &Redactor::default(), &fx.blobs, &|_| {}).unwrap();
    CoreStore::lock(store)
        .unwrap()
        .record_baseline(&batch, fx.repo.root.to_str().unwrap(), &baseline)
        .unwrap();
    fx.repo.write("reviewed.txt", "agent edit\n");
    CoreStore::lock(store)
        .unwrap()
        .release_change_batches(&run)
        .unwrap();
    crate::review::record_result(store, &fx.blobs, &batch, &Redactor::default()).unwrap();
    CoreStore::lock(store)
        .unwrap()
        .put_draft(&BufferDraft {
            workspace_id: fx.workspace_id.clone(),
            path: "reviewed.txt".into(),
            target: fx.repo.root.join("reviewed.txt").to_str().unwrap().into(),
            base: FileVersion {
                sha256: "unsaved-base".into(),
                size: 11,
            },
            encoding: TextEncoding::Utf8,
            eol: LineEnding::Lf,
            text: "UNSAVED BUFFER\n".into(),
        })
        .unwrap();
    fx.repo.git(&["add", "reviewed.txt"]);
    let review = crate::review::Review::new(store.clone(), fx.blobs.clone());
    let before = review.batches(&fx.workspace_id).unwrap();
    assert!(matches!(
        before[0].files[0].review,
        ReviewState::Pending { .. }
    ));
    fx.perform(GitPanelAction::Commit {
        message: "含待审阅\n".into(),
    })
    .await;
    assert_eq!(fx.repo.git(&["show", "HEAD:reviewed.txt"]), "agent edit");
    assert_eq!(
        review.batches(&fx.workspace_id).unwrap(),
        before,
        "committing is not accepting: the review stays pending"
    );
    let drafts = CoreStore::lock(store)
        .unwrap()
        .drafts(&fx.workspace_id)
        .unwrap();
    assert_eq!(
        drafts.len(),
        1,
        "the unsaved buffer is neither saved nor dropped"
    );
    fx.close().await;
}

#[tokio::test]
async fn a_staged_rename_from_outside_the_workspace_also_needs_the_repository_root() {
    let fx = Fx::in_subdirectory("app").await;
    fx.repo.write("outside.txt", "moved into the Workspace\n");
    fx.repo.commit();
    fx.repo.git(&["mv", "outside.txt", "app/moved.txt"]);
    let head = fx.repo.git(&["rev-parse", "HEAD"]);
    let reason = refusal(
        fx.panel
            .perform(
                &fx.workspace_id,
                GitPanelAction::Commit {
                    message: "重命名\n".into(),
                },
            )
            .await,
    );
    assert!(reason.contains("仓库根"), "{reason}");
    assert_eq!(fx.repo.git(&["rev-parse", "HEAD"]), head);
    assert!(fx.panel.records(&fx.workspace_id).unwrap().is_empty());
    fx.close().await;
}

/// 随状态下发的提交原因（`GitRepository.commit_unavailable`）。
fn commit_reason(fx: &Fx, workspace_id: &str) -> Option<String> {
    match git_read::workspace_status(&fx.workbench, workspace_id).unwrap() {
        GitTreeStatus::Ready { repository, .. } => repository.commit_unavailable,
        other => panic!("the repository must be readable: {other:?}"),
    }
}

/// 派发前预检给出的原因必须就是状态里下发的那一句；信息非空，只看仓库状态。
async fn refused_as_delivered(fx: &Fx, workspace_id: &str, expected: &str) {
    let delivered = commit_reason(fx, workspace_id);
    let refused = refusal(
        fx.panel
            .perform(
                workspace_id,
                GitPanelAction::Commit {
                    message: "有信息\n".into(),
                },
            )
            .await,
    );
    assert!(refused.contains(expected), "{refused}");
    assert_eq!(
        delivered.as_deref(),
        Some(refused.as_str()),
        "the status carries the very reason the precheck refuses with"
    );
}

#[tokio::test]
async fn the_status_says_why_commit_is_unavailable_with_the_same_rule_the_precheck_uses() {
    let fx = Fx::new().await;
    fx.repo.write("file.txt", "base\n");
    fx.repo.commit();
    fx.repo.write("file.txt", "unstaged only\n");
    refused_as_delivered(&fx, &fx.workspace_id, "没有已暂存").await;
    fx.repo.git(&["add", "."]);
    assert_eq!(commit_reason(&fx, &fx.workspace_id), None);
    fx.repo.git(&["commit", "-qm", "staged"]);

    conflict(&fx, "theirs", "file.txt");
    refused_as_delivered(&fx, &fx.workspace_id, "冲突").await;
    fx.repo.git(&["checkout", "--ours", "--", "file.txt"]);
    fx.repo.git(&["add", "file.txt"]);
    assert_eq!(fx.repo.git(&["diff", "--cached", "--name-only"]), "");
    assert_eq!(
        commit_reason(&fx, &fx.workspace_id),
        None,
        "a merge resolved to HEAD is still completed by committing"
    );
    assert!(fx.panel.records(&fx.workspace_id).unwrap().is_empty());
    fx.close().await;

    let fx = Fx::in_subdirectory("app").await;
    fx.repo.write("app/inside.txt", "base\n");
    fx.repo.write("outside.txt", "base\n");
    fx.repo.commit();
    fx.repo.write("app/inside.txt", "inside\n");
    fx.repo.git(&["add", "."]);
    refused_as_delivered(&fx, &fx.workspace_id, "仓库根").await;
    fx.repo.write("outside.txt", "outside\n");
    fx.repo.git(&["add", "."]);
    refused_as_delivered(&fx, &fx.workspace_id, "Workspace 以外").await;
    assert!(fx.panel.records(&fx.workspace_id).unwrap().is_empty());
    fx.close().await;
}

/// 票 147：同项目内多 Git 仓库与非 Git 目录隔离——在仓库 A 暂存、提交、切分支严格只作用于仓库 A，
/// 仓库 B 的 HEAD、分支、暂存区与工作区完全不受影响；在非 Git 目录初始化 Git 不影响兄弟仓库。
#[tokio::test]
async fn staging_committing_and_switching_branch_in_repo_a_leaves_sibling_repo_b_untouched() {
    use durio_protocol::app::AddWorkspace;

    let fx = Fx::new().await;
    fx.repo.write("a.txt", "a-base\n");
    fx.repo.commit();
    let head_a_before = fx.repo.git(&["rev-parse", "HEAD"]);
    fx.repo.write("a.txt", "a-updated\n");

    let project_id = fx.workbench.current_project().unwrap().unwrap().project.id;

    let repo_b = fx.repo.area.path().join("repo-b");
    std::fs::create_dir_all(&repo_b).unwrap();
    fx.repo.git_at(&repo_b, &["init", "-b", "develop"]);
    fx.repo.git_at(&repo_b, &["config", "user.name", "Test"]);
    fx.repo
        .git_at(&repo_b, &["config", "user.email", "test@example.com"]);
    std::fs::write(repo_b.join("b.txt"), "b-base\n").unwrap();
    fx.repo.git_at(&repo_b, &["add", "b.txt"]);
    fx.repo.git_at(&repo_b, &["commit", "-qm", "b-init"]);
    let head_b_before = fx.repo.git_at(&repo_b, &["rev-parse", "HEAD"]);
    std::fs::write(repo_b.join("b.txt"), "b-staged\n").unwrap();
    fx.repo.git_at(&repo_b, &["add", "b.txt"]);
    std::fs::write(repo_b.join("b.txt"), "b-worktree\n").unwrap();
    let index_b_before = fx.repo.git_at(&repo_b, &["ls-files", "--stage"]);
    let status_b_before = fx.repo.git_at(
        &repo_b,
        &["status", "--porcelain=v1", "--untracked-files=all"],
    );

    let AddWorkspace::Added { view: view_b, .. } = fx
        .workbench
        .add_workspace(&project_id, async { Ok(Some(repo_b.clone())) })
        .await
    else {
        panic!("expected repo B added to project");
    };
    let ws_b = view_b.workspace.id;

    let plain = fx.repo.area.path().join("plain-ws");
    std::fs::create_dir_all(&plain).unwrap();
    let AddWorkspace::Added { view: view_c, .. } = fx
        .workbench
        .add_workspace(&project_id, async { Ok(Some(plain.clone())) })
        .await
    else {
        panic!("expected plain workspace added to project");
    };
    let ws_c = view_c.workspace.id;

    // Stage, commit, and create/switch branch in Repo A.
    fx.perform(GitPanelAction::Stage {
        path: "a.txt".into(),
    })
    .await;
    fx.perform(GitPanelAction::Commit {
        message: "repo A only commit\n".into(),
    })
    .await;
    fx.perform(GitPanelAction::CreateBranch {
        name: "topic-a".into(),
    })
    .await;

    // Repo A advanced and switched branch.
    assert_ne!(fx.repo.git(&["rev-parse", "HEAD"]), head_a_before);
    assert_eq!(fx.repo.git(&["show", "HEAD:a.txt"]), "a-updated");
    assert_eq!(fx.repo.git(&["symbolic-ref", "--short", "HEAD"]), "topic-a");

    // Repo B is 100% untouched: same HEAD, same branch, same staged index, same worktree content & status.
    assert_eq!(
        fx.repo.git_at(&repo_b, &["rev-parse", "HEAD"]),
        head_b_before
    );
    assert_eq!(
        fx.repo
            .git_at(&repo_b, &["symbolic-ref", "--short", "HEAD"]),
        "develop"
    );
    assert_eq!(
        fx.repo.git_at(&repo_b, &["ls-files", "--stage"]),
        index_b_before
    );
    assert_eq!(
        fx.repo.git_at(
            &repo_b,
            &["status", "--porcelain=v1", "--untracked-files=all"]
        ),
        status_b_before
    );
    assert_eq!(
        std::fs::read_to_string(repo_b.join("b.txt")).unwrap(),
        "b-worktree\n"
    );
    assert!(
        fx.panel.records(&ws_b).unwrap().is_empty(),
        "operations on Repo A must leave zero GitPanel records on Repo B"
    );

    // Non-Git Workspace C can be initialized independently without disturbing Repo A or Repo B.
    let init_record = fx.panel.perform(&ws_c, GitPanelAction::Init).await.unwrap();
    assert!(matches!(
        init_record.result.as_ref().map(|r| &r.execution),
        Some(GitPanelExecution::Finished {
            exit: Some(ExecExit::Code { code: 0 }),
            ..
        })
    ));
    assert!(matches!(
        git_read::workspace_status(&fx.workbench, &ws_c).unwrap(),
        GitTreeStatus::Ready { .. }
    ));
    assert_eq!(
        fx.repo.git_at(&repo_b, &["rev-parse", "HEAD"]),
        head_b_before
    );

    fx.close().await;
}
