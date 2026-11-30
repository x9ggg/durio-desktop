//! 73：真实终端启动停在监督器握手；合成账户目录不触及真实 HOME／Keychains。
use super::*;

#[tokio::test]
async fn a_terminal_start_waiting_for_handshake_cannot_cross_quit_confirmation() {
    blocked_terminal_start(false).await;
}

#[tokio::test]
async fn canceling_quit_does_not_resurrect_a_terminal_start_from_the_old_admission() {
    blocked_terminal_start(true).await;
}

async fn blocked_terminal_start(cancel: bool) {
    let account = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(account.path().join("Library/Keychains")).unwrap();
    let gate = crate::run_manager::GatedSupervisor::new();
    let mut fx = fx_in_home(true, gate.program(), Some(account.path().to_path_buf())).await;
    fx.cleanup_on_drop = false;
    let terminals = fx.terminals.clone();
    let first_request = fx.in_workspace(pipes("printf 'MUST_NOT_RUN\\n' > quit-escaped.txt"));
    let starting = tokio::spawn(async move { terminals.start(&first_request).await });
    let pid = gate.started().await;
    let before = durio_platform::Platform::running_process(&durio_platform::current(), pid)
        .unwrap()
        .unwrap()
        .identity;
    let requested = fx.hub.lifecycle.request(Vec::new());
    let id = requested.id.unwrap();
    fx.hub.lifecycle.begin_stop(&id).unwrap();
    if cancel {
        fx.hub.lifecycle.cancel(&id).unwrap();
    }
    gate.open();
    let result = starting.await.unwrap();
    // 原缺陷的命令是有限的：先等它实际写出并自然退出，失败证据不遗留待清理的命令。
    if let Ok(view) = &result {
        fx.ended(&view.session_id).await;
    }
    let escaped = std::fs::read_to_string(fx.workspace.join("quit-escaped.txt")).ok();
    let empty_before_fresh = fx.terminals.list().unwrap().is_empty();
    let fresh_ok = if cancel {
        let fresh = fx.terminals.start(&fx.in_workspace(pipes("exit 0"))).await;
        let ok = fresh.is_ok();
        if let Ok(view) = fresh {
            fx.ended(&view.session_id).await;
        }
        ok
    } else {
        true
    };
    fx.terminals.close().await;
    fx.hub.close();
    let report = fx.hub.wait_completion().await;
    let same_process = durio_platform::Platform::running_process(&durio_platform::current(), pid)
        .unwrap()
        .is_some_and(|now| now.identity == before);

    assert!(
        report.problems().is_empty(),
        "normal owned supervisor/launch/log completion failed: {report:?}"
    );
    assert!(
        !same_process,
        "the same captured owned handshake process remains live: {before:?}"
    );
    assert!(
        result.is_err(),
        "quit confirmation must reject the terminal start admitted before its handshake completed: {result:?}; actual command bytes: {escaped:?}"
    );
    assert!(
        escaped.is_none(),
        "a rejected late start must never reach the command dispatch"
    );
    assert!(
        empty_before_fresh,
        "a refused start leaves no terminal instance record"
    );
    assert!(
        fresh_ok,
        "cancel allows a new request without reviving the old one"
    );
}
