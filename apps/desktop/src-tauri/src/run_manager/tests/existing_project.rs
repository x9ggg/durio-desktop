//! 票 121：既有 Git 项目里拒绝与恢复改动。经真实 Gateway、Pi SDK、宿主中继、假上游与真实执行监督器跑 Run；
//! 起始状态用票 86 的真实仓库夹具摆出：未提交修改、未跟踪文件，以及与工作区不同的已暂存内容。

use durio_protocol::app::{
    AcceptScope, BatchReview, ConflictChoice, RestoreChanges, RestoreOutcome, RestoreState,
};

use super::git_effects::repository;
use super::*;
use crate::test_support::git::GitFixture;

/// 用户自己在 Run 之前留下的、Git 能看到的一切：工作区文件、index 原字节、HEAD 与分支引用、两种 diff。
#[derive(Debug, PartialEq)]
struct UserState {
    files: Vec<(PathBuf, Vec<u8>)>,
    index: Vec<u8>,
    head_file: Vec<u8>,
    head: String,
    refs: String,
    worktree_diff: String,
    staged_diff: String,
}

fn user_state(fx: &Fx, git: &GitFixture) -> UserState {
    // 必须先读 .git/index 原字节再跑 git diff：porcelain `git diff` 遇到原子恢复后 inode／ctime 更新的干净跟踪文件时
    // 会刷新并原子重写 .git/index（即便设置了 GIT_OPTIONAL_LOCKS=0，见票 124 诊断）；先读到的才是 Run 与恢复留下的原字节。
    let index = std::fs::read(fx.workspace.join(".git/index")).unwrap();
    let mut files: Vec<_> = all_file_bytes(&fx.workspace)
        .into_iter()
        .filter(|(path, _)| !path.starts_with(fx.workspace.join(".git")))
        .collect();
    files.sort();
    UserState {
        files,
        index,
        head_file: std::fs::read(fx.workspace.join(".git/HEAD")).unwrap(),
        head: git.git_at(&fx.workspace, &["rev-parse", "HEAD"]),
        refs: git.git_at(&fx.workspace, &["for-each-ref"]),
        worktree_diff: git.git_at(&fx.workspace, &["diff"]),
        staged_diff: git.git_at(&fx.workspace, &["diff", "--cached"]),
    }
}

/// 既有项目：提交过的 tracked／staged／clean 三个文件，之后用户改了 tracked（未暂存）、把 staged 的新内容暂存后又在
/// 工作区改了一次（index 与工作区不同），还留了一个未跟踪文件。Run 的脚本改写、删除、重命名和新建，覆盖这三类内容。
fn existing_project(fx: &Fx) -> GitFixture {
    for (path, text) in [
        ("tracked.txt", "committed tracked\n"),
        ("staged.txt", "committed staged\n"),
        ("clean.txt", "committed clean\n"),
    ] {
        std::fs::write(fx.workspace.join(path), text).unwrap();
    }
    std::fs::write(
        fx.workspace.join("durio-probe.sh"),
        "printf 'agent\\n' > tracked.txt\n\
         printf 'agent\\n' > staged.txt\n\
         rm untracked.txt\n\
         mv clean.txt clean-renamed.txt\n\
         printf 'agent new\\n' > agent-new.txt\n\
         printf 'DURIO_PROBE_DONE\\n'\n",
    )
    .unwrap();
    let git = repository(fx);
    std::fs::write(fx.workspace.join("tracked.txt"), "user unstaged edit\n").unwrap();
    std::fs::write(fx.workspace.join("staged.txt"), "user staged content\n").unwrap();
    git.git_at(&fx.workspace, &["add", "staged.txt"]);
    std::fs::write(fx.workspace.join("staged.txt"), "user edit after staging\n").unwrap();
    std::fs::write(fx.workspace.join("untracked.txt"), "user untracked\n").unwrap();
    git
}

async fn agent_ran_in_existing_project() -> (Fx, GitFixture, UserState, BatchReview) {
    let fx = fx().await;
    let git = existing_project(&fx);
    let before = user_state(&fx, &git);
    assert!(
        !before.worktree_diff.is_empty() && !before.staged_diff.is_empty(),
        "the fixture has both an unstaged and a staged difference: {before:?}"
    );
    assert_ne!(before.worktree_diff, before.staged_diff);

    let run = fx.start("durio-fake:shell-probe");
    let detail = fx.finished(&run.id).await;
    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    let [batch] = &fx.settled(&fx.workspace_id).await[..] else {
        panic!("one batch");
    };
    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("tracked.txt")).unwrap(),
        "agent\n",
        "the Run really wrote over the user's content"
    );
    assert_eq!(
        user_state(&fx, &git).index,
        before.index,
        "the Run itself never staged"
    );
    let mut changed: Vec<_> = batch.files.iter().map(|f| f.path.as_str()).collect();
    changed.sort();
    assert_eq!(
        changed,
        [
            "agent-new.txt",
            "clean-renamed.txt",
            "staged.txt",
            "tracked.txt",
            "untracked.txt"
        ]
    );
    let batch = batch.clone();
    (fx, git, before, batch)
}

fn restorer(fx: &Fx) -> crate::restore::Restore {
    crate::restore::Restore::new(
        fx.store.clone(),
        fx.manager.blobs.clone(),
        fx.buffers.clone(),
        fx.manager.writes(),
    )
}

async fn restored(fx: &Fx, batch_id: &str, scope: AcceptScope, paths: Vec<String>) {
    let outcome = restorer(fx)
        .restore(&RestoreChanges {
            batch_id: batch_id.to_owned(),
            scope,
            paths,
            on_conflict: ConflictChoice::HoldBatch,
        })
        .await
        .unwrap();
    assert!(
        matches!(&outcome, RestoreOutcome::Done { restore } if restore.state == RestoreState::Restored),
        "{outcome:?}"
    );
}

#[tokio::test]
async fn rejecting_the_whole_batch_in_an_existing_git_project_leaves_the_users_content_index_and_head()
 {
    let (fx, git, before, batch) = agent_ran_in_existing_project().await;

    restored(&fx, &batch.batch_id, AcceptScope::Batch, vec![]).await;

    assert_eq!(
        user_state(&fx, &git),
        before,
        "the Run's writes are gone; the user's unstaged, staged and untracked content, index bytes, HEAD and refs remain"
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn restoring_each_file_from_the_code_checkpoint_leaves_the_users_content_index_and_head() {
    let (fx, git, before, batch) = agent_ran_in_existing_project().await;

    for file in &batch.files {
        restored(
            &fx,
            &batch.batch_id,
            AcceptScope::File,
            vec![file.path.clone()],
        )
        .await;
    }

    assert_eq!(
        user_state(&fx, &git),
        before,
        "restoring every file from the checkpoint gives the same result as rejecting the batch"
    );
    fx.shutdown().await;
}

/// 评审 S7（票 121 验收条 4）：一条输入影响多个执行批次。第一条写命令的基线不完整：批次与基线照实登记，命令未执行；
/// 同一 Run 的下一条写命令再开一个批次，基线是那一刻的磁盘。
#[tokio::test]
async fn one_input_opens_another_batch_after_its_first_baseline_was_incomplete() {
    use durio_protocol::app::{ChangeBatchState, GapReason, ProtectionGap};
    let fx = fx().await;
    std::fs::write(
        fx.workspace.join(".env"),
        format!("UPSTREAM_KEY={SYNTHETIC_UPSTREAM_KEY}\n"),
    )
    .unwrap();
    std::fs::write(fx.workspace.join("notes.txt"), "user\n").unwrap();

    let run = fx.start("durio-fake:baseline-gap-then-write");
    let mut refused = None;
    for _ in 0..400 {
        let detail = fx.manager.run_detail(&run.id).unwrap().unwrap();
        if matches!(
            detail.tool_calls.first().map(|t| &t.state),
            Some(ToolCallState::NotStarted { .. })
        ) {
            refused = Some(detail);
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let refused = refused.expect("the first command is refused for its incomplete baseline");
    assert_eq!(refused.change_batches.len(), 1, "{refused:?}");
    std::fs::remove_file(fx.workspace.join(".env")).unwrap();
    let mut released = false;
    for _ in 0..400 {
        if fx.upstream.release().await == 1 {
            released = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert!(
        released,
        "the second command's proposal reached the upstream"
    );
    let detail = fx.finished(&run.id).await;

    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    let [first, second] = &detail.tool_calls[..] else {
        panic!("two commands: {detail:?}");
    };
    assert!(
        matches!(&first.state, ToolCallState::NotStarted { detail } if detail.contains("基线不完整")),
        "{first:?}"
    );
    assert!(
        matches!(second.state, ToolCallState::Exited { exit_code: 0, .. }),
        "{second:?}"
    );
    let [blocked, opened] = &detail.change_batches[..] else {
        panic!("one input, two batches actually opened: {detail:?}");
    };
    assert_eq!(blocked.state, ChangeBatchState::Blocked);
    assert_eq!(
        blocked.baseline.as_ref().unwrap().gaps,
        [ProtectionGap {
            path: ".env".into(),
            reason: GapReason::SecretContent
        }],
        "the incomplete baseline is recorded as it was"
    );
    assert!(
        opened.baseline.as_ref().unwrap().gaps.is_empty(),
        "{opened:?}"
    );
    assert_eq!(
        fx.baseline_file(opened, "notes.txt").as_deref(),
        Some(&b"user\n"[..]),
        "the second baseline is the disk when that batch was opened"
    );
    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("notes.txt")).unwrap(),
        "agent step two\n"
    );
    fx.shutdown().await;
}

/// 一条输入（三个命令）排在另一个 Run 的写入归属之后：受理与排队期间没有批次；取得归属后在第一次写入前建立唯一
/// 的批次，基线是那一刻的磁盘（含排队期间用户的修改与前一个 Run 的结果），三个命令都归入它。
#[tokio::test]
async fn an_input_queued_behind_another_writer_has_no_restore_point_until_its_batch_is_really_opened()
 {
    let fx = fx().await;
    std::fs::write(fx.workspace.join("notes.txt"), "user before input\n").unwrap();
    std::fs::write(
        fx.workspace.join("durio-git.sh"),
        "case \"$1\" in\n\
         commit) printf 'agent step 1\\n' > notes.txt;;\n\
         switch) printf 'agent step 2\\n' > agent-step-2.txt;;\n\
         rewrite) printf 'agent step 3\\n' >> notes.txt;;\n\
         esac\n\
         printf 'GIT_STEP_DONE\\n'\n",
    )
    .unwrap();
    let first = fx.start("durio-fake:shell-gated");
    assert!(fx.appears(&fx.workspace.join("durio-shell.pid")).await);

    let queued = fx.start("durio-fake:git-effects");
    let batches = |run_id: &str| {
        fx.manager
            .run_detail(run_id)
            .unwrap()
            .unwrap()
            .change_batches
    };
    assert!(
        batches(&queued.id).is_empty(),
        "accepting a message is not a restore point"
    );
    let mut waiting = false;
    for _ in 0..400 {
        if !fx
            .manager
            .run_detail(&queued.id)
            .unwrap()
            .unwrap()
            .tool_calls
            .is_empty()
        {
            waiting = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert!(
        waiting,
        "the queued input's first command is waiting for write ownership"
    );
    assert!(
        batches(&queued.id).is_empty(),
        "a command queued for write ownership is not a restore point either"
    );
    std::fs::write(fx.workspace.join("notes.txt"), "user while queued\n").unwrap();

    std::fs::write(fx.workspace.join("durio-go"), "").unwrap();
    fx.finished(&first.id).await;
    let detail = fx.finished(&queued.id).await;
    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    assert_eq!(detail.tool_calls.len(), 3, "{detail:?}");
    let [batch] = &detail.change_batches[..] else {
        panic!("one input, one batch actually opened: {detail:?}");
    };
    assert_eq!(
        fx.baseline_file(batch, "notes.txt").as_deref(),
        Some(&b"user while queued\n"[..]),
        "the baseline is the disk when the batch was opened, not when the message arrived"
    );
    assert_eq!(
        fx.baseline_file(batch, "durio-shell.pid"),
        Some(std::fs::read(fx.workspace.join("durio-shell.pid")).unwrap()),
        "the earlier writer's result is part of the later baseline"
    );
    let reviewed = fx.settled(&fx.workspace_id).await;
    let review = reviewed
        .iter()
        .find(|b| b.batch_id == batch.id)
        .expect("the queued input's batch is reviewable");

    restored(&fx, &review.batch_id, AcceptScope::Batch, vec![]).await;

    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("notes.txt")).unwrap(),
        "user while queued\n"
    );
    assert!(!fx.workspace.join("agent-step-2.txt").exists());
    assert!(
        fx.workspace.join("durio-shell.pid").exists(),
        "the earlier Run's batch is not touched"
    );
    fx.shutdown().await;
}
