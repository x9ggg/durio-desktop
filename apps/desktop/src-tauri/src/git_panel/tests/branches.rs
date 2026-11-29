//! BranchPicker 的写操作：创建、切换与跟踪，经真实执行监督器在 Seatbelt 边界内执行（P2 场景 7、8、9）。
use super::*;

/// 用户可见的工作现场：index 的全部条目（模式、对象、阶段、路径）、工作区文件与 `git status` 的完整输出。
/// 不比较 index 原字节：Git 读取状态时会刷新其中的文件时间戳缓存，那不是内容变化。
pub(super) fn working_state(fx: &Fx, files: &[&str]) -> (String, Vec<Option<String>>, String) {
    let index = fx.repo.git(&["ls-files", "--stage"]);
    let contents = files
        .iter()
        .map(|path| std::fs::read_to_string(fx.repo.root.join(path)).ok())
        .collect();
    let status = fx
        .repo
        .git(&["status", "--porcelain=v1", "--untracked-files=all"]);
    (index, contents, status)
}

pub(super) fn current_branch(fx: &Fx) -> String {
    fx.repo.git(&["symbolic-ref", "--short", "HEAD"])
}

#[tokio::test]
async fn creating_a_branch_switches_from_head_and_carries_uncommitted_work_exactly() {
    let fx = Fx::new().await;
    fx.repo.write("staged.txt", "HEAD staged\n");
    fx.repo.write("unstaged.txt", "HEAD unstaged\n");
    fx.repo.commit();
    let head = fx.repo.git(&["rev-parse", "HEAD"]);
    fx.repo.write("staged.txt", "index version\n");
    fx.repo.git(&["add", "--", "staged.txt"]);
    fx.repo.write("staged.txt", "disk after staging\n");
    fx.repo.write("unstaged.txt", "unstaged disk\n");
    fx.repo.write("untracked.txt", "new file\n");
    let files = ["staged.txt", "unstaged.txt", "untracked.txt"];
    let before = working_state(&fx, &files);

    fx.perform(GitPanelAction::CreateBranch {
        name: "feature/new-work".into(),
    })
    .await;

    assert_eq!(
        current_branch(&fx),
        "feature/new-work",
        "creating a branch must switch to it"
    );
    assert_eq!(
        fx.repo.git(&["rev-parse", "HEAD"]),
        head,
        "the new branch starts at the current HEAD"
    );
    assert_eq!(
        working_state(&fx, &files),
        before,
        "the index, working files and status must be carried over unchanged"
    );
    fx.close().await;
}

#[tokio::test]
async fn invalid_or_existing_branch_names_are_refused_with_a_reason_and_change_nothing() {
    let fx = Fx::new().await;
    fx.repo.write("file", "base\n");
    fx.repo.commit();
    fx.repo.git(&["branch", "existing"]);
    fx.repo.write("file", "uncommitted\n");
    let refs = fx
        .repo
        .git(&["for-each-ref", "--format=%(refname) %(objectname)"]);
    let before = working_state(&fx, &["file"]);
    for (name, reason) in [
        ("bad..name", "不合法"),
        ("-leading", "不合法"),
        ("with space", "不合法"),
        ("HEAD", "不合法"),
        ("existing", "已存在"),
        ("main", "已存在"),
    ] {
        let refused = refusal(
            fx.panel
                .perform(
                    &fx.workspace_id,
                    GitPanelAction::CreateBranch { name: name.into() },
                )
                .await,
        );
        assert!(
            refused.contains(reason) && refused.contains(name),
            "creating {name:?} must be refused with an explanation naming it: {refused}"
        );
    }
    assert_eq!(current_branch(&fx), "main");
    assert_eq!(
        fx.repo
            .git(&["for-each-ref", "--format=%(refname) %(objectname)"]),
        refs,
        "a refused name must not create or move any reference"
    );
    assert_eq!(working_state(&fx, &["file"]), before);
    assert!(
        fx.panel.records(&fx.workspace_id).unwrap().is_empty(),
        "a request refused before dispatch must not be recorded as an executed operation"
    );
    fx.close().await;
}

#[tokio::test]
async fn a_branch_created_from_a_detached_head_keeps_that_commit() {
    let fx = Fx::new().await;
    fx.repo.write("file", "first\n");
    fx.repo.commit();
    let first = fx.repo.git(&["rev-parse", "HEAD"]);
    fx.repo.write("file", "second\n");
    fx.repo.commit();
    fx.repo.git(&["switch", "--detach", &first]);
    fx.repo.write("file", "work on the detached commit\n");

    fx.perform(GitPanelAction::CreateBranch {
        name: "rescue".into(),
    })
    .await;

    assert_eq!(current_branch(&fx), "rescue");
    assert_eq!(fx.repo.git(&["rev-parse", "rescue"]), first);
    assert_eq!(
        std::fs::read_to_string(fx.repo.root.join("file")).unwrap(),
        "work on the detached commit\n"
    );
    fx.close().await;
}

/// 两条分支：`topic` 改了 `a.txt`、`agent.txt` 并新增 `topic-only.txt` 与 `nested/topic.txt`；`other.txt` 两边相同。
fn two_branches(fx: &Fx) {
    fx.repo.write("a.txt", "main a\n");
    fx.repo.write("other.txt", "base\n");
    fx.repo.write("agent.txt", "agent base\n");
    fx.repo.commit();
    fx.repo.git(&["switch", "-c", "topic"]);
    fx.repo.write("a.txt", "topic a\n");
    fx.repo.write("agent.txt", "topic agent\n");
    fx.repo.write("topic-only.txt", "topic only\n");
    fx.repo.write("nested/topic.txt", "nested topic\n");
    fx.repo.commit();
    fx.repo.git(&["switch", "main"]);
}

/// 一个 Agent 批次改了 `agent.txt` 并已收束，随后用户把它提交到 main。
fn settled_agent_batch(fx: &Fx) -> crate::review::Review {
    let store = fx.workbench.store();
    let run = crate::review::tests::accept_run(store, &fx.workspace_id, "agent-run");
    let root = fx.repo.root.canonicalize().unwrap();
    let batch = {
        let mut store = store.lock().unwrap();
        let batch = store.begin_change_batch(&run).unwrap();
        let baseline = crate::baseline::capture(
            &root,
            &crate::redact::Redactor::default(),
            &fx.blobs,
            &|_| {},
        )
        .unwrap();
        store
            .record_baseline(&batch, root.to_str().unwrap(), &baseline)
            .unwrap();
        batch
    };
    fx.repo.write("agent.txt", "agent result\n");
    store.lock().unwrap().release_change_batches(&run).unwrap();
    crate::review::record_result(
        store,
        &fx.blobs,
        &batch,
        &crate::redact::Redactor::default(),
    )
    .unwrap();
    fx.repo.commit();
    crate::review::Review::new(store.clone(), fx.blobs.clone())
}

pub(super) fn checkpoint_rows(fx: &Fx) -> [i64; 3] {
    let store = CoreStore::lock(fx.workbench.store()).unwrap();
    ["change_batch", "code_checkpoint", "checkpoint_entry"].map(|t| store.row_count_for_test(t))
}

#[tokio::test]
async fn switching_branches_updates_files_keeps_unrelated_work_and_preserves_batches() {
    let fx = Fx::new().await;
    two_branches(&fx);
    let review = settled_agent_batch(&fx);
    fx.repo.write("other.txt", "edited other\n");
    fx.repo.write("notes.txt", "untracked notes\n");
    let batches = review.batches(&fx.workspace_id).unwrap();
    let recorded = |batches: &[durio_protocol::app::BatchReview]| {
        batches
            .iter()
            .map(|b| {
                let files: Vec<_> = b
                    .files
                    .iter()
                    .map(|f| (f.path.clone(), f.baseline.clone(), f.result.clone()))
                    .collect();
                (
                    b.batch_id.clone(),
                    b.baseline_id.clone(),
                    b.result.clone(),
                    files,
                )
            })
            .collect::<Vec<_>>()
    };
    let rows = checkpoint_rows(&fx);

    fx.perform(GitPanelAction::SwitchBranch {
        name: "topic".into(),
    })
    .await;

    assert_eq!(current_branch(&fx), "topic");
    let read = |path: &str| std::fs::read_to_string(fx.repo.root.join(path)).unwrap();
    assert_eq!(read("a.txt"), "topic a\n");
    assert_eq!(read("topic-only.txt"), "topic only\n");
    assert_eq!(
        read("other.txt"),
        "edited other\n",
        "unrelated work is carried"
    );
    assert_eq!(read("notes.txt"), "untracked notes\n");
    let after = review.batches(&fx.workspace_id).unwrap();
    assert_eq!(
        recorded(&after),
        recorded(&batches),
        "switching must not delete or rewrite batches and their checkpoints"
    );
    assert_eq!(
        checkpoint_rows(&fx),
        rows,
        "no checkpoint is created automatically before switching"
    );
    let agent = after[0]
        .files
        .iter()
        .find(|f| f.path == "agent.txt")
        .unwrap();
    assert_eq!(
        agent.current,
        crate::review::tests::read("topic agent\n"),
        "the pending review shows the version now on disk"
    );
    fx.close().await;
}

#[tokio::test]
async fn switching_to_the_current_a_missing_or_an_occupied_branch_is_refused_before_dispatch() {
    let fx = Fx::new().await;
    two_branches(&fx);
    let linked = fx.repo.area.path().join("linked");
    fx.repo.git(&[
        "worktree",
        "add",
        "-b",
        "elsewhere",
        linked.to_str().unwrap(),
    ]);
    for (name, reason) in [
        ("main", "当前分支"),
        ("ghost", "不存在"),
        ("elsewhere", "其他 worktree"),
    ] {
        let refused = refusal(
            fx.panel
                .perform(
                    &fx.workspace_id,
                    GitPanelAction::SwitchBranch { name: name.into() },
                )
                .await,
        );
        assert!(
            refused.contains(reason) && refused.contains(name),
            "switching to {name:?} must be refused with the reason: {refused}"
        );
    }
    assert_eq!(current_branch(&fx), "main");
    assert!(fx.panel.records(&fx.workspace_id).unwrap().is_empty());
    fx.close().await;
}

#[tokio::test]
async fn a_switch_that_would_overwrite_uncommitted_work_lists_the_blocking_files_and_changes_nothing()
 {
    let fx = Fx::new().await;
    two_branches(&fx);
    fx.repo.write("a.txt", "unstaged edit\n");
    fx.repo.write("agent.txt", "staged edit\n");
    fx.repo.git(&["add", "--", "agent.txt"]);
    fx.repo.write("topic-only.txt", "untracked collision\n");
    fx.repo
        .write("nested/topic.txt", "untracked inside a new directory\n");
    fx.repo.write("other.txt", "unrelated edit\n");
    let files = [
        "a.txt",
        "agent.txt",
        "topic-only.txt",
        "nested/topic.txt",
        "other.txt",
    ];
    let before = working_state(&fx, &files);

    let record = fx
        .panel
        .perform(
            &fx.workspace_id,
            GitPanelAction::SwitchBranch {
                name: "topic".into(),
            },
        )
        .await
        .expect("Git itself refuses the switch; the attempt is recorded");

    let result = record.result.unwrap();
    assert!(
        matches!(
            result.execution,
            GitPanelExecution::Finished {
                exit: Some(ExecExit::Code { code }),
                ..
            } if code != 0
        ),
        "{result:?}"
    );
    assert_eq!(
        result.switch_blockers,
        vec!["a.txt", "agent.txt", "nested/topic.txt", "topic-only.txt"],
        "exactly the uncommitted files the target would overwrite are listed"
    );
    assert_eq!(current_branch(&fx), "main");
    assert_eq!(
        working_state(&fx, &files),
        before,
        "a refused switch leaves the working files and index unchanged"
    );
    fx.close().await;
}

#[tokio::test]
async fn choosing_a_remote_tracking_branch_creates_a_same_name_local_branch_tracking_it_offline() {
    let fx = Fx::new().await;
    two_branches(&fx);
    let topic = fx.repo.git(&["rev-parse", "topic"]);
    fx.repo.git(&[
        "remote",
        "add",
        "origin",
        "https://upstream.example.invalid/repository.git",
    ]);
    fx.repo
        .git(&["update-ref", "refs/remotes/origin/feature", &topic]);
    fx.repo
        .git(&["update-ref", "refs/remotes/origin/topic", &topic]);
    for (remote, reason) in [("origin/topic", "已存在"), ("origin/ghost", "不存在")] {
        let refused = refusal(
            fx.panel
                .perform(
                    &fx.workspace_id,
                    GitPanelAction::TrackBranch {
                        remote: remote.into(),
                    },
                )
                .await,
        );
        assert!(
            refused.contains(reason),
            "tracking {remote:?} must be refused with the reason: {refused}"
        );
    }

    fx.repo.write("a.txt", "uncommitted edit\n");
    let refused = fx
        .panel
        .perform(
            &fx.workspace_id,
            GitPanelAction::TrackBranch {
                remote: "origin/feature".into(),
            },
        )
        .await
        .expect("Git itself refuses the switch; the attempt is recorded");
    assert_eq!(
        refused.result.unwrap().switch_blockers,
        vec!["a.txt"],
        "a refused tracking switch lists the files the remote version would overwrite"
    );
    assert_eq!(current_branch(&fx), "main");
    fx.repo.git(&["checkout", "--", "a.txt"]);

    let tracked = fx
        .perform(GitPanelAction::TrackBranch {
            remote: "origin/feature".into(),
        })
        .await;
    assert!(tracked.result.unwrap().moved_files);

    assert_eq!(current_branch(&fx), "feature");
    assert_eq!(fx.repo.git(&["rev-parse", "feature"]), topic);
    assert_eq!(
        fx.repo
            .git(&["rev-parse", "--abbrev-ref", "feature@{upstream}"]),
        "origin/feature",
        "the new local branch tracks the chosen remote-tracking branch"
    );
    assert_eq!(
        std::fs::read_to_string(fx.repo.root.join("a.txt")).unwrap(),
        "topic a\n"
    );
    fx.close().await;
}

pub(super) fn workspace_scope(fx: &Fx) -> crate::write_lease::WriteScope {
    let (root, identity) = CoreStore::lock(fx.workbench.store())
        .unwrap()
        .workspace_root(&fx.workspace_id)
        .unwrap()
        .unwrap();
    crate::write_lease::WriteScope::new(root, identity)
}

/// 仓库的 post-checkout 程序在切换写完文件后停住，直到夹具放行。
fn gated_checkout(fx: &Fx) {
    use std::os::unix::fs::PermissionsExt;
    let hook = fx.repo.root.join(".git/hooks/post-checkout");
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
async fn switching_is_unavailable_while_an_agent_writes_and_holds_write_ownership_while_git_runs() {
    let fx = Fx::new().await;
    two_branches(&fx);
    let scope = workspace_scope(&fx);
    let agent = fx
        .writes
        .acquire(scope.clone())
        .now_or_never()
        .expect("the fixture Agent takes the Workspace write ownership");
    let unavailable = fx.panel.branches(&fx.workspace_id).unwrap().unavailable;
    assert!(
        unavailable
            .as_deref()
            .is_some_and(|why| why.contains("正在写入")),
        "BranchPicker explains why switching is unavailable: {unavailable:?}"
    );
    let refused = refusal(
        fx.panel
            .perform(
                &fx.workspace_id,
                GitPanelAction::SwitchBranch {
                    name: "topic".into(),
                },
            )
            .await,
    );
    assert!(refused.contains("正在写入"), "{refused}");
    assert_eq!(current_branch(&fx), "main");
    assert!(fx.panel.records(&fx.workspace_id).unwrap().is_empty());
    drop(agent);
    assert_eq!(
        fx.panel.branches(&fx.workspace_id).unwrap().unavailable,
        None
    );

    gated_checkout(&fx);
    let panel = fx.panel.clone();
    let id = fx.workspace_id.clone();
    let switching = tokio::spawn(async move {
        panel
            .perform(
                &id,
                GitPanelAction::SwitchBranch {
                    name: "topic".into(),
                },
            )
            .await
    });
    entered_gate(&fx).await;
    assert!(
        fx.writes.acquire(scope.clone()).now_or_never().is_none(),
        "an Agent write or a restore must wait while the switch runs"
    );
    fx.repo.write("gate-release", "release\n");
    let record = switching.await.unwrap().unwrap();
    assert!(succeeded(&record), "{record:?}");
    assert!(record.result.as_ref().unwrap().moved_files);
    assert!(
        fx.writes.acquire(scope).now_or_never().is_some(),
        "the ownership is released once the switch has finished"
    );
    fx.close().await;
}

#[tokio::test]
async fn switching_is_refused_while_a_stopped_run_has_unsettled_processes() {
    let fx = Fx::new().await;
    two_branches(&fx);
    let run = crate::review::tests::accept_run(fx.workbench.store(), &fx.workspace_id, "stopping");
    crate::restore::tests::pending_collection(fx.workbench.store(), &run);
    let unavailable = fx.panel.branches(&fx.workspace_id).unwrap().unavailable;
    assert!(
        unavailable.as_deref().is_some_and(|why| why.contains(&run)),
        "the unsettled Run is named: {unavailable:?}"
    );
    let refused = refusal(
        fx.panel
            .perform(
                &fx.workspace_id,
                GitPanelAction::SwitchBranch {
                    name: "topic".into(),
                },
            )
            .await,
    );
    assert!(
        refused.contains(&run) && refused.contains("未收束"),
        "{refused}"
    );
    assert_eq!(current_branch(&fx), "main");
    fx.close().await;
}

/// 阻塞文件读不出时（这里是从尚无提交的分支切出，没有 HEAD 可比）结果如实说明，不当作没有阻塞文件；git 原始输出照旧保留。
#[tokio::test]
async fn a_refused_switch_whose_blocking_files_cannot_be_read_says_so_and_keeps_gits_output() {
    let fx = Fx::new().await;
    two_branches(&fx);
    fx.repo.git(&["switch", "--orphan", "scratch"]);
    fx.repo.write("a.txt", "untracked collision\n");

    let record = fx
        .panel
        .perform(
            &fx.workspace_id,
            GitPanelAction::SwitchBranch {
                name: "main".into(),
            },
        )
        .await
        .expect("Git itself refuses the switch; the attempt is recorded");

    let result = record.result.unwrap();
    assert!(
        matches!(
            result.execution,
            GitPanelExecution::Finished {
                exit: Some(ExecExit::Code { code }),
                ..
            } if code != 0
        ),
        "{result:?}"
    );
    assert_eq!(result.switch_blockers, Vec::<String>::new());
    let unread = result
        .switch_blockers_unread
        .as_deref()
        .expect("the result says the blocking files were not read");
    assert!(unread.contains("阻塞文件未读出"), "{unread}");
    let output: Vec<u8> = result
        .output
        .iter()
        .flat_map(|chunk| chunk.data.clone())
        .collect();
    assert!(
        String::from_utf8_lossy(&output).contains("a.txt"),
        "git's own refusal stays in the result: {result:?}"
    );
    assert_eq!(current_branch(&fx), "scratch");
    fx.close().await;
}

/// R-H6: switch_command / track_command / create_command 拒绝 `-` 开头的分支或远端名，
/// 且 track_command 传递明确的全限定引用 `refs/remotes/<remote>` 防止选项注入。
#[test]
fn branch_commands_reject_dash_prefixed_names_and_qualify_remote_tracking_refs() {
    let repo = GitFixture::new();
    repo.write("file", "base\n");
    repo.commit();
    repo.git(&["update-ref", "refs/heads/-f", "HEAD"]);
    repo.git(&[
        "remote",
        "add",
        "--",
        "-f",
        "https://example.invalid/dash-remote.git",
    ]);
    repo.git(&["update-ref", "refs/remotes/-f/topic", "HEAD"]);
    repo.git(&[
        "remote",
        "add",
        "origin",
        "https://example.invalid/origin.git",
    ]);
    repo.git(&["update-ref", "refs/remotes/origin/topic", "HEAD"]);
    repo.git(&["update-ref", "refs/remotes/origin/-evil", "HEAD"]);

    let root = repo.root.canonicalize().unwrap();
    let root = root.to_str().unwrap();

    assert!(
        create_command(root, "-f").is_err(),
        "create_command must reject leading '-'"
    );
    assert!(
        switch_command(root, "-f").is_err(),
        "switch_command must reject leading '-' even if refs/heads/-f exists"
    );
    assert!(
        track_command(root, "-f/topic").is_err(),
        "track_command must reject dash-prefixed remote names"
    );
    assert!(
        track_command(root, "origin/-evil").is_err(),
        "track_command must reject dash-prefixed local branch derived from remote"
    );

    let tracked_args = track_command(root, "origin/topic").expect("valid remote tracking branch");
    assert!(
        tracked_args
            .iter()
            .any(|a| a == "refs/remotes/origin/topic"),
        "track_command should pass unambiguous refs/remotes/<remote>: {tracked_args:?}"
    );
}
