//! 评审 4：经真实监督器握手扣住终端请求，验证启动目录和重启的实例身份。
use durio_protocol::app::OpenWorkspace;

use super::*;
use crate::run_manager::GatedSupervisor;

async fn gated_terminal() -> (GatedSupervisor, tempfile::TempDir, Fx) {
    let account = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(account.path().join("Library/Keychains")).unwrap();
    let gate = GatedSupervisor::new();
    let mut fx = fx_in_home(true, gate.program(), Some(account.path().to_path_buf())).await;
    fx.cleanup_on_drop = false;
    (gate, account, fx)
}

async fn settled_instance(fx: &Fx, id: &str) -> TerminalView {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let view = fx.terminals.instance_view(id).unwrap();
            if matches!(
                view.instance.collection,
                Some(ProcessCollection::Collected { .. })
            ) {
                break view;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the actual finite command and its group settled")
}

#[tokio::test]
async fn a_new_terminal_waiting_for_handshake_keeps_its_original_workspace() {
    terminal_workspace_switch(false).await;
}

#[tokio::test]
async fn a_terminal_restart_waiting_for_handshake_runs_only_in_its_sessions_workspace() {
    terminal_workspace_switch(true).await;
}

async fn terminal_workspace_switch(restart: bool) {
    let (gate, _account, fx) = gated_terminal().await;
    let command = fx.in_workspace(pipes("printf 'actual cwd\\n' >> terminal-cwd.txt"));
    let session = if restart {
        gate.open();
        let original = fx.start(command.clone()).await;
        settled_instance(&fx, &original.instance.instance_id).await;
        gate.block_next();
        Some(original.session_id)
    } else {
        None
    };
    let terminals = fx.terminals.clone();
    let starting = tokio::spawn(async move {
        match session {
            Some(session) => terminals.restart(&session, None).await,
            None => terminals.start(&command).await,
        }
    });
    gate.started().await;
    let other = tempfile::tempdir().unwrap();
    let switched = fx
        .terminals
        .workbench
        .open(std::future::ready(Ok(Some(other.path().to_owned()))))
        .await;
    gate.open();
    let started = starting
        .await
        .unwrap()
        .expect("the original Workspace remains usable");
    settled_instance(&fx, &started.instance.instance_id).await;
    let original_bytes = std::fs::read_to_string(fx.workspace.join("terminal-cwd.txt")).ok();
    let other_bytes = std::fs::read_to_string(other.path().join("terminal-cwd.txt")).ok();
    assert!(fx.terminals.close().await.is_empty());
    fx.hub.close();
    assert!(fx.hub.wait_completion().await.problems().is_empty());

    assert!(
        matches!(switched, OpenWorkspace::Opened { .. }),
        "{switched:?}"
    );
    let expected = "actual cwd\n".repeat(if restart { 2 } else { 1 });
    assert!(
        original_bytes.as_deref() == Some(expected.as_str())
            && other_bytes.is_none()
            && started.workspace_id == fx.workspace_id,
        "terminal dispatch switched away from its original Workspace: original {original_bytes:?}; newly opened {other_bytes:?}; registered in {}",
        started.workspace_id
    );
}

#[tokio::test]
async fn two_restarts_of_the_same_instance_cannot_launch_two_replacements() {
    let (gate, _account, fx) = gated_terminal().await;
    let command =
        pipes("printf 'ran\\n' >> restart-runs.txt; printf 'READY\\n'; read -r -t 6 line");
    gate.open();
    let original = fx.start(command).await;
    let old = &original.instance.instance_id;
    fx.until_output(old, OutputStream::Stdout, "READY").await;
    assert_eq!(
        fx.terminals.input(old, "finish\n", true),
        TerminalAnswer::Accepted
    );
    settled_instance(&fx, old).await;
    gate.block_next();

    let restart = || {
        let terminals = fx.terminals.clone();
        let session = original.session_id.clone();
        tokio::spawn(async move { terminals.restart(&session, None).await })
    };
    let first = restart();
    let first_pid = gate.take_started().await;
    let second = restart();
    let second_pid = gate.started().await;
    gate.open();
    let (first, second) = tokio::join!(first, second);
    let (first, second) = (first.unwrap(), second.unwrap());
    for replacement in [&first, &second]
        .into_iter()
        .filter_map(|result| result.as_ref().ok())
    {
        let id = &replacement.instance.instance_id;
        fx.until_output(id, OutputStream::Stdout, "READY").await;
        fx.terminals.input(id, "finish\n", true);
        settled_instance(&fx, id).await;
    }
    let stale_input = fx
        .terminals
        .input(old, "must not reach a replacement\n", true);
    let executions = std::fs::read_to_string(fx.workspace.join("restart-runs.txt")).unwrap();
    let shown = fx.view(&original.session_id);
    assert!(fx.terminals.close().await.is_empty());
    fx.hub.close();
    assert!(fx.hub.wait_completion().await.problems().is_empty());

    assert_ne!(
        first_pid, second_pid,
        "both requests reached their independent handshakes before dispatch"
    );
    assert!(matches!(stale_input, TerminalAnswer::Refused { .. }));
    assert!(
        first.is_ok() != second.is_ok() && executions == "ran\nran\n" && shown.instance.seq == 2,
        "two restarts of the same old instance launched more than one replacement: first={first:?}; second={second:?}; actual executions={executions:?}"
    );
}
