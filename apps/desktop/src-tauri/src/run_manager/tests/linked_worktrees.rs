//! 票 122 经接缝 ②：同一 Repository 的主工作树与一个不嵌套的 linked worktree 作为两个 Workspace，各自的写入 Run
//! 同时写入。写入归属按 Workspace 的实际目录判定，不因共享 Git 目录而互斥。
use super::git_effects::repository;
use super::*;

fn probe(root: &std::path::Path, script: &str) {
    std::fs::write(
        root.join("durio-probe.sh"),
        format!("{script}\nprintf 'DURIO_PROBE_DONE\\n'\n"),
    )
    .unwrap();
}

#[tokio::test]
async fn runs_in_the_main_worktree_and_a_linked_worktree_of_one_repository_write_at_the_same_time()
{
    let fx = fx_with_real_git().await;
    let git = repository(&fx);
    let elsewhere = tempfile::tempdir().unwrap();
    let linked = elsewhere.path().canonicalize().unwrap().join("linked");
    git.git_at(
        &fx.workspace,
        &["worktree", "add", "-qb", "linked", linked.to_str().unwrap()],
    );
    let linked_id = fx
        .store
        .lock()
        .unwrap()
        .register_workspace(linked.to_str().unwrap())
        .unwrap()
        .id;

    probe(
        &fx.workspace,
        "echo $$ > durio-shell.pid\nprintf 'main wrote this\\n' > main.txt\nwhile [ ! -e durio-go ]; do sleep 0.02; done",
    );
    let main_run = fx.start("durio-fake:shell-probe").id;
    fx.slow_command_running(&main_run).await;

    probe(&linked, "printf 'linked wrote this\\n' > linked.txt");
    let linked_run =
        match fx
            .manager
            .start_run(&new_turn(&linked_id, "durio-fake:shell-probe", &key()))
        {
            Ok(RunAcceptance::Accepted { run, .. }) => run.id,
            other => panic!("the linked worktree's Run is accepted: {other:?}"),
        };
    let linked_detail = fx.finished(&linked_run).await;
    assert_eq!(
        linked_detail.run.status,
        RunStatus::Completed,
        "the linked worktree's Run writes while the main worktree's Run still holds its own: {linked_detail:?}"
    );
    assert_eq!(
        std::fs::read_to_string(linked.join("linked.txt")).unwrap(),
        "linked wrote this\n"
    );
    let main_status = fx
        .manager
        .run_detail(&main_run)
        .unwrap()
        .unwrap()
        .run
        .status;
    assert_eq!(
        main_status,
        RunStatus::Running,
        "both Runs are writing at the same time"
    );
    let linked_files: Vec<String> = fx.settled(&linked_id).await[0]
        .files
        .iter()
        .map(|file| file.path.clone())
        .collect();
    assert!(
        linked_files.contains(&"linked.txt".to_owned())
            && !linked_files.contains(&"main.txt".to_owned()),
        "the linked worktree's batch holds only its own writes: {linked_files:?}"
    );

    std::fs::write(fx.workspace.join("durio-go"), "go").unwrap();
    let main_detail = fx.finished(&main_run).await;
    assert_eq!(
        main_detail.run.status,
        RunStatus::Completed,
        "{main_detail:?}"
    );
    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("main.txt")).unwrap(),
        "main wrote this\n"
    );
    let main_files: Vec<String> = fx.settled(&fx.workspace_id).await[0]
        .files
        .iter()
        .map(|file| file.path.clone())
        .collect();
    assert!(
        main_files.contains(&"main.txt".to_owned())
            && !main_files.contains(&"linked.txt".to_owned()),
        "the main worktree's batch holds only its own writes: {main_files:?}"
    );
    fx.shutdown().await;
}
