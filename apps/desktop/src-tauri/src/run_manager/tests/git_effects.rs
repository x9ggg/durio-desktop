use super::*;
use crate::test_support::git::GitFixture;
use serde_json::{Value, json};

pub(super) fn repository(fx: &Fx) -> GitFixture {
    let git = GitFixture::new();
    git.git_at(&fx.workspace, &["init", "-b", "main"]);
    git.git_at(&fx.workspace, &["config", "user.name", "Fixture"]);
    git.git_at(
        &fx.workspace,
        &["config", "user.email", "fixture@example.invalid"],
    );
    git.git_at(&fx.workspace, &["add", "."]);
    git.git_at(&fx.workspace, &["commit", "-m", "before"]);
    git
}

fn effect(tool: &durio_protocol::app::ToolCallView) -> Value {
    serde_json::to_value(tool).unwrap()["gitEffects"].clone()
}

async fn probe(fx: &Fx, script: &str) -> durio_protocol::app::ToolCallView {
    fx.wait_workspace_idle(&fx.workspace_id).await;
    std::fs::write(
        fx.workspace.join("durio-probe.sh"),
        format!("set -e\n{script}\nprintf 'DURIO_PROBE_DONE\\n'\n"),
    )
    .unwrap();
    let run = fx.start("durio-fake:shell-probe");
    let detail = fx.finished(&run.id).await;
    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    let tool = detail.tool_calls.into_iter().next().unwrap();
    assert_eq!(
        tool.state,
        ToolCallState::Exited {
            exit_code: 0,
            signal: None
        },
        "Git observation must not replace the real tool outcome"
    );
    tool
}

#[tokio::test]
async fn git_effects_distinguish_non_repository_unchanged_and_failed_observations() {
    let fx = fx().await;
    let not_git = probe(&fx, "printf nongit > ordinary.txt").await;
    let _git = repository(&fx);
    let unchanged = probe(
        &fx,
        r#"git=/Library/Developer/CommandLineTools/usr/bin/git
printf 'only excluded state\n' > durio-marker.txt
"$git" add durio-marker.txt
"$git" stash push -qm observed-not-tracked
"$git" update-ref refs/remotes/origin/else HEAD
"$git" config observation.only value
"#,
    )
    .await;
    std::fs::write(fx.workspace.join(".git/HEAD"), "BROKEN\n").unwrap();
    let failed_before = probe(&fx, "printf 'ref: refs/heads/main\\n' > .git/HEAD").await;
    let failed_after = probe(&fx, "printf 'BROKEN\\n' > .git/HEAD").await;
    assert_eq!(
        effect(&not_git),
        Value::Null,
        "non-Git Workspace has no observation"
    );
    assert_eq!(
        effect(&unchanged)["state"],
        "unchanged",
        "index, stash, remote refs and configuration are not Git effects"
    );
    for tool in [&failed_before, &failed_after] {
        let observed = effect(tool);
        assert_eq!(
            observed["state"], "notCollected",
            "failed snapshots must remain visible: {observed}"
        );
        assert!(!observed["detail"].as_str().unwrap().is_empty());
    }
    fx.shutdown().await;
}

#[tokio::test]
async fn git_effects_record_each_tool_call() {
    let fx = fx().await;
    let git = repository(&fx);
    let initial = git.git_at(&fx.workspace, &["rev-parse", "HEAD"]);
    std::fs::write(fx.workspace.join("durio-git.sh"), r#"set -e
git=/Library/Developer/CommandLineTools/usr/bin/git
case "$1" in
commit) printf 'new content\n' > tracked.txt; "$git" add tracked.txt; "$git" commit -qm during; "$git" rev-parse HEAD > commit.sha;;
switch) "$git" switch -qc feature;;
rewrite) "$git" commit --amend -qm rewritten; "$git" rev-parse HEAD > rewritten.sha;;
esac
printf 'GIT_STEP_DONE\n'
"#).unwrap();
    let run = fx.start("durio-fake:git-effects");
    let detail = fx.finished(&run.id).await;
    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    assert_eq!(detail.tool_calls.len(), 3, "{detail:?}");
    let committed = std::fs::read_to_string(fx.workspace.join("commit.sha")).unwrap();
    let rewritten = git.git_at(&fx.workspace, &["rev-parse", "HEAD"]);
    let effects: Vec<_> = detail.tool_calls.iter().map(effect).collect();
    assert_eq!(
        effects[0]["state"], "changed",
        "the commit's ToolCall must retain Git effects: {effects:?}"
    );
    assert_eq!(
        effects[0]["effects"],
        json!([
            { "kind": "newCommit", "sha": committed.trim() },
            { "kind": "branchAdvanced", "branch": "main", "before": initial, "after": committed.trim() }
        ])
    );
    assert_eq!(
        effects[1]["effects"],
        json!([
            { "kind": "branchSwitched", "from": {"kind":"branch", "name":"main"}, "to": {"kind":"branch", "name":"feature"} },
            { "kind": "branchCreated", "name": "feature", "sha": committed.trim() }
        ])
    );
    assert_eq!(
        effects[2]["effects"],
        json!([
            { "kind": "newCommit", "sha": rewritten },
            { "kind": "historyRewritten", "branch": "feature", "before": committed.trim(), "after": rewritten }
        ])
    );
    for (tool, observation) in detail.tool_calls.iter().zip(&effects) {
        assert_eq!(observation["attributionUncertain"], false);
        assert!(
            observation["startedAt"].as_i64().unwrap() <= observation["endedAt"].as_i64().unwrap()
        );
        assert!(
            tool.result_request_id.is_some(),
            "the existing ModelRequest link survives"
        );
    }
    fx.shutdown().await;
}

#[tokio::test]
async fn git_effects_are_uncertain_when_a_terminal_finishes_inside_the_tool_window() {
    use durio_protocol::terminal::{StartTerminal, TerminalMode, TerminalState};
    let fx = fx().await;
    let _git = repository(&fx);
    std::fs::write(fx.workspace.join("durio-probe.sh"), "echo $$ > durio-shell.pid\nwhile [ ! -e durio-go ]; do sleep 0.02; done\nprintf 'DURIO_PROBE_DONE\\n'\n").unwrap();
    let run = fx.start("durio-fake:shell-probe");
    fx.slow_command_running(&run.id).await;
    let terminal = fx
        .terminals
        .start(&StartTerminal {
            workspace_id: fx.workspace_id.clone(),
            command: "/Library/Developer/CommandLineTools/usr/bin/git branch concurrent".into(),
            mode: TerminalMode::Pipes,
            service_port: None,
            read_only: None,
        })
        .await
        .unwrap();
    for _ in 0..400 {
        let view = fx
            .terminals
            .list()
            .unwrap()
            .into_iter()
            .find(|view| view.session_id == terminal.session_id)
            .unwrap();
        if matches!(view.instance.state, TerminalState::Exited { .. }) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let view = fx
        .terminals
        .list()
        .unwrap()
        .into_iter()
        .find(|view| view.session_id == terminal.session_id)
        .unwrap();
    assert!(
        matches!(view.instance.state, TerminalState::Exited { .. }),
        "terminal actually finishes before the tool: {view:?}"
    );
    std::fs::write(fx.workspace.join("durio-go"), "go").unwrap();
    let detail = fx.finished(&run.id).await;
    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    let observed = effect(&detail.tool_calls[0]);
    assert_eq!(observed["state"], "changed");
    assert_eq!(
        observed["attributionUncertain"], true,
        "a terminal that overlapped but already ended still makes attribution uncertain: {observed}"
    );
    assert_eq!(observed["effects"][0]["name"], "concurrent");
    let later = probe(
        &fx,
        "/Library/Developer/CommandLineTools/usr/bin/git branch later",
    )
    .await;
    assert_eq!(
        effect(&later)["attributionUncertain"],
        false,
        "past terminal activity does not taint a later ToolCall"
    );
    let active = fx
        .terminals
        .start(&StartTerminal {
            workspace_id: fx.workspace_id.clone(),
            command: "echo $$ > active-terminal.pid; read -r -t 60 line".into(),
            mode: TerminalMode::Pipes,
            service_port: None,
            read_only: None,
        })
        .await
        .unwrap();
    pid_in(&fx.workspace, "active-terminal.pid").await;
    let during = probe(
        &fx,
        "/Library/Developer/CommandLineTools/usr/bin/git branch while-active",
    )
    .await;
    assert_eq!(
        effect(&during)["attributionUncertain"],
        true,
        "a terminal already running at dispatch also overlaps"
    );
    fx.terminals
        .input(&active.instance.instance_id, "done\n", true);
    fx.terminals.close().await;

    let other = tempfile::tempdir().unwrap();
    let other_ws = fx
        .store
        .lock()
        .unwrap()
        .register_workspace(other.path().to_str().unwrap())
        .unwrap();
    fx.terminals
        .start(&StartTerminal {
            workspace_id: other_ws.id,
            command: "echo $$ > active-terminal.pid; read -r -t 60 line".into(),
            mode: TerminalMode::Pipes,
            service_port: None,
            read_only: None,
        })
        .await
        .unwrap();
    pid_in(other.path(), "active-terminal.pid").await;
    fx.store
        .lock()
        .unwrap()
        .register_workspace(fx.workspace.to_str().unwrap())
        .unwrap();
    let elsewhere = probe(
        &fx,
        "/Library/Developer/CommandLineTools/usr/bin/git branch workspace-only",
    )
    .await;
    assert_eq!(
        effect(&elsewhere)["attributionUncertain"],
        false,
        "a running terminal in another Workspace does not overlap this one"
    );
    fx.terminals.close().await;
    fx.shutdown().await;
}

#[tokio::test]
async fn git_effects_record_branch_deletion() {
    let fx = fx().await;
    let git = repository(&fx);
    git.git_at(&fx.workspace, &["branch", "temporary"]);
    let sha = git.git_at(&fx.workspace, &["rev-parse", "HEAD"]);
    let tool = probe(
        &fx,
        "/Library/Developer/CommandLineTools/usr/bin/git branch -D temporary",
    )
    .await;
    assert_eq!(
        effect(&tool)["effects"],
        json!([{ "kind": "branchDeleted", "name": "temporary", "sha": sha }])
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn git_effects_record_operation_start_and_end_for_real_conflicts() {
    let fx = fx().await;
    let git = repository(&fx);
    std::fs::write(fx.workspace.join("conflict.txt"), "base\n").unwrap();
    git.git_at(&fx.workspace, &["add", "conflict.txt"]);
    git.git_at(&fx.workspace, &["commit", "-m", "base"]);
    git.git_at(&fx.workspace, &["switch", "-c", "topic"]);
    std::fs::write(fx.workspace.join("conflict.txt"), "topic\n").unwrap();
    git.git_at(&fx.workspace, &["commit", "-am", "topic"]);
    git.git_at(&fx.workspace, &["switch", "main"]);
    std::fs::write(fx.workspace.join("conflict.txt"), "main\n").unwrap();
    git.git_at(&fx.workspace, &["commit", "-am", "main"]);
    let mut observed = Vec::new();
    for (operation, command) in [
        ("merge", "merge topic"),
        ("rebase", "rebase topic"),
        ("cherryPick", "cherry-pick topic"),
        ("revert", "revert --no-edit topic"),
    ] {
        let tool = probe(
            &fx,
            &format!(
                "if /Library/Developer/CommandLineTools/usr/bin/git {command}; then exit 91; fi"
            ),
        )
        .await;
        let abort = command.split_whitespace().next().unwrap();
        let ended = probe(
            &fx,
            &format!("/Library/Developer/CommandLineTools/usr/bin/git {abort} --abort"),
        )
        .await;
        observed.push((operation, effect(&tool), effect(&ended)));
    }
    for (operation, started, ended) in observed {
        let has = |effect: &Value, kind| {
            effect["effects"].as_array().is_some_and(|effects| {
                effects.contains(&json!({ "kind": kind, "operation": operation }))
            })
        };
        assert!(
            has(&started, "operationStarted"),
            "{operation} began in the real repository: {started}"
        );
        assert!(
            has(&ended, "operationEnded"),
            "{operation} ended in the real repository: {ended}"
        );
        for observation in [&started, &ended] {
            assert!(
                !observation["effects"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|effect| effect["kind"] == "newCommit"),
                "switching to existing history does not create commits: {observation}"
            );
        }
    }
    fx.shutdown().await;
}

#[tokio::test]
async fn git_effects_keep_the_whole_multistep_file_call_window() {
    multistep_observation(false).await;
}

#[tokio::test]
async fn git_effects_survive_stopping_between_file_tool_steps() {
    multistep_observation(true).await;
}

#[tokio::test]
async fn git_effects_report_a_failed_interrupted_file_call_record_on_its_own_run() {
    let fx = fx().await;
    let git = repository(&fx);
    let held = fx.manager.hold_next_tool_result_for_test();
    let run = fx.start("durio-fake:git-file-observation");
    tokio::time::timeout(Duration::from_secs(10), held.reached())
        .await
        .expect("the actual edit read has a recorded result");
    git.git_at(&fx.workspace, &["branch", "before-failed-record"]);
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_interrupted_tool_result BEFORE UPDATE OF state ON tool_call
         WHEN NEW.state = 'notStarted'
         BEGIN SELECT RAISE(ABORT, 'injected interrupted Git result failure'); END",
    );
    fx.manager.stop_run(&run.id).unwrap();
    held.release();
    fx.finished(&run.id).await;
    for _ in 0..400 {
        let detail = fx.manager.run_detail(&run.id).unwrap().unwrap();
        if detail.run.trace_gap.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let detail = fx.manager.run_detail(&run.id).unwrap().unwrap();
    let marker = std::fs::read_to_string(fx.workspace.join("durio-marker.txt")).unwrap();
    let requests = fx.upstream.captured().await.len();
    fx.shutdown().await;
    assert!(
        detail
            .run
            .trace_gap
            .as_deref()
            .unwrap_or_default()
            .contains("injected interrupted Git result failure"),
        "the interrupted ToolCall's own Run must show the failed record: {detail:?}"
    );
    assert_eq!(
        detail.tool_calls[0].state,
        ToolCallState::Running,
        "no invented end"
    );
    assert!(
        detail.tool_calls[0].git_effects.is_none(),
        "no invented observation"
    );
    assert_eq!(marker, "DURIO_WORKSPACE_MARKER\n");
    assert_eq!(requests, 1, "no later write or model request");
}

async fn multistep_observation(stop: bool) {
    let fx = fx().await;
    let git = repository(&fx);
    let held = fx.manager.hold_next_tool_result_for_test();
    let run = fx.start("durio-fake:git-file-observation");
    tokio::time::timeout(Duration::from_secs(10), held.reached())
        .await
        .expect("the actual file read reached its result");
    git.git_at(&fx.workspace, &["branch", "between-steps"]);
    if stop {
        fx.manager.stop_run(&run.id).unwrap();
    }
    held.release();
    let finished = fx.finished(&run.id).await;
    fx.tool_ended(&run.id, &finished.tool_calls[0].id).await;
    let detail = fx.manager.run_detail(&run.id).unwrap().unwrap();
    let observed = effect(&detail.tool_calls[0]);
    assert_eq!(
        detail.tool_calls[0].tool, "edit",
        "the fake upstream proposed the intended file tool"
    );
    assert_eq!(
        observed["state"], "changed",
        "the observation begins before the first step and closes with the whole ToolCall: {detail:?}"
    );
    assert_eq!(observed["effects"][0]["name"], "between-steps");
    if stop {
        assert!(matches!(
            detail.tool_calls[0].state,
            ToolCallState::NotStarted { .. }
        ));
        assert_eq!(
            std::fs::read_to_string(fx.workspace.join("durio-marker.txt")).unwrap(),
            "DURIO_WORKSPACE_MARKER\n"
        );
    } else {
        assert_eq!(detail.run.status, RunStatus::Completed);
        assert_eq!(
            std::fs::read_to_string(fx.workspace.join("durio-marker.txt")).unwrap(),
            "DURIO_WORKSPACE_EDITED\n"
        );
    }
    fx.shutdown().await;
}

#[tokio::test]
async fn git_effects_observe_service_start_and_control_tool_calls() {
    let fx = fx().await;
    let _git = repository(&fx);
    let port = crate::test_support::free_port();
    fx.listen_rule(&fx.workspace_id, port);
    std::fs::write(fx.workspace.join("serve.pl"), crate::test_support::SERVE_PL).unwrap();
    let run = fx.start(&format!(
        "durio-fake:git-service-observation durio-port={port}"
    ));
    let detail = fx.finished(&run.id).await;
    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    assert_eq!(detail.tool_calls.len(), 2);
    assert_eq!(detail.tool_calls[0].tool, "dev_server");
    assert_eq!(
        effect(&detail.tool_calls[0])["effects"][0]["name"],
        "during-service",
        "service start is a ToolCall too"
    );
    assert_eq!(
        effect(&detail.tool_calls[1])["state"],
        "unchanged",
        "service control also observes its window"
    );
    fx.terminals.close().await;
    fx.shutdown().await;
}

#[tokio::test]
async fn git_effects_record_advancing_a_branch_to_an_existing_commit() {
    let fx = fx().await;
    let git = repository(&fx);
    let before = git.git_at(&fx.workspace, &["rev-parse", "HEAD"]);
    git.git_at(&fx.workspace, &["switch", "-c", "ahead"]);
    git.git_at(
        &fx.workspace,
        &["commit", "--allow-empty", "-m", "already present"],
    );
    let after = git.git_at(&fx.workspace, &["rev-parse", "HEAD"]);
    git.git_at(&fx.workspace, &["switch", "main"]);
    let tool = probe(
        &fx,
        "/Library/Developer/CommandLineTools/usr/bin/git merge --ff-only ahead",
    )
    .await;
    assert_eq!(
        effect(&tool)["effects"],
        json!([{ "kind":"branchAdvanced", "branch":"main", "before":before, "after":after }]),
        "advancing HEAD is observable even though the commit was already reachable elsewhere"
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn git_effects_observe_first_commits_and_detached_head_without_inventing_commits_on_checkout()
{
    let fx = fx().await;
    let git = GitFixture::new();
    for args in [
        &["init", "-b", "main"][..],
        &["config", "user.name", "Fixture"],
        &["config", "user.email", "fixture@example.invalid"],
    ] {
        git.git_at(&fx.workspace, args);
    }
    let first = probe(
        &fx,
        "/Library/Developer/CommandLineTools/usr/bin/git commit --allow-empty -m first",
    )
    .await;
    let sha = git.git_at(&fx.workspace, &["rev-parse", "HEAD"]);
    assert_eq!(
        effect(&first)["effects"],
        json!([
            { "kind":"newCommit", "sha":sha }, { "kind":"branchCreated", "name":"main", "sha":sha }
        ])
    );
    let detached = probe(
        &fx,
        "/Library/Developer/CommandLineTools/usr/bin/git switch --detach HEAD",
    )
    .await;
    assert_eq!(
        effect(&detached)["effects"],
        json!([
            { "kind":"branchSwitched", "from":{"kind":"branch", "name":"main"}, "to":{"kind":"detached", "sha":sha} }
        ])
    );
    let commit = probe(
        &fx,
        "/Library/Developer/CommandLineTools/usr/bin/git commit --allow-empty -m detached",
    )
    .await;
    let next = git.git_at(&fx.workspace, &["rev-parse", "HEAD"]);
    assert_eq!(
        effect(&commit)["effects"],
        json!([
            { "kind":"newCommit", "sha":next },
            { "kind":"branchSwitched", "from":{"kind":"detached", "sha":sha}, "to":{"kind":"detached", "sha":next} }
        ])
    );
    fx.shutdown().await;
}
