use super::*;
use crate::test_support::git_environment::{AUTHOR, EMAIL, account, assert_visible, probe};

#[tokio::test]
async fn git_environment_live_terminals_keep_independent_configuration_snapshots() {
    let home = account();
    let fx = fx_in_home(true, supervisor_program(), Some(home.path().to_path_buf())).await;
    let first = fx.start(pipes(
        "cat \"$GIT_CONFIG_GLOBAL\" > before; echo READY; read -r go; cat \"$GIT_CONFIG_GLOBAL\" > after"
    )).await;
    fx.until_output(&first.instance.instance_id, OutputStream::Stdout, "READY")
        .await;
    std::fs::write(
        home.path().join(".gitconfig"),
        "[user]\nname = second-terminal\n",
    )
    .unwrap();
    let second = fx.start(pipes(&probe(home.path(), false))).await;
    fx.ended(&second.session_id).await;
    assert_visible(
        &fx.workspace,
        Some("second-terminal"),
        Some("xdg@example.invalid"),
    );
    assert_eq!(
        fx.terminals
            .input(&first.instance.instance_id, "go\n", false),
        TerminalAnswer::Accepted
    );
    fx.ended(&first.session_id).await;
    let before = std::fs::read(fx.workspace.join("before")).unwrap();
    let after = std::fs::read(fx.workspace.join("after")).unwrap();
    assert_eq!(
        before, after,
        "a new authorization must not overwrite a running terminal's identity"
    );
}

#[tokio::test]
async fn git_environment_unwritable_execution_area_refuses_the_terminal() {
    use std::os::unix::fs::PermissionsExt;
    let home = account();
    let fx = fx_in_home(true, supervisor_program(), Some(home.path().to_path_buf())).await;
    let directory = fx.exec_area.path().join("tmp");
    let permissions = std::fs::metadata(&directory).unwrap().permissions();
    std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o500)).unwrap();
    let refused = fx
        .terminals
        .start(&fx.in_workspace(pipes("echo ran > should-not-run")))
        .await;
    std::fs::set_permissions(&directory, permissions).unwrap();
    assert!(
        matches!(&refused, Err(reason) if reason.contains("Permission denied")),
        "an unavailable execution area must refuse execution: {refused:?}"
    );
    assert!(!fx.workspace.join("should-not-run").exists());
}

#[tokio::test]
async fn git_environment_unreadable_or_invalid_identity_refuses_execution() {
    use std::os::unix::fs::PermissionsExt;
    let home = account();
    let fx = fx_in_home(true, supervisor_program(), Some(home.path().to_path_buf())).await;
    let config = home.path().join(".gitconfig");
    let permissions = std::fs::metadata(&config).unwrap().permissions();
    std::fs::set_permissions(&config, std::fs::Permissions::from_mode(0o000)).unwrap();
    let started = fx
        .terminals
        .start(&fx.in_workspace(pipes("echo ran > should-not-run")))
        .await;
    std::fs::set_permissions(&config, permissions).unwrap();
    if let Ok(terminal) = &started {
        fx.ended(&terminal.session_id).await;
    }
    assert!(
        matches!(&started, Err(reason) if reason.contains("Git")),
        "unreadable global configuration must refuse execution: {started:?}"
    );
    assert!(!fx.workspace.join("should-not-run").exists());

    for invalid in [
        b"[unterminated\n".as_slice(),
        b"[user]\nname = \xff\n".as_slice(),
    ] {
        std::fs::write(&config, invalid).unwrap();
        let refused = fx
            .terminals
            .start(&fx.in_workspace(pipes("echo ran > should-not-run")))
            .await;
        assert!(
            matches!(&refused, Err(reason) if reason.contains("Git")),
            "invalid global configuration must refuse execution: {refused:?}"
        );
        assert!(!fx.workspace.join("should-not-run").exists());
    }
}

#[tokio::test]
async fn git_environment_terminal_uses_the_same_minimum_without_inventing_missing_identity() {
    let home = account();
    let fx = fx_in_home(true, supervisor_program(), Some(home.path().to_path_buf())).await;
    let started = fx.start(pipes(&probe(home.path(), false))).await;
    fx.ended(&started.session_id).await;
    let output = fx.text(&started.instance.instance_id, OutputStream::Stdout);
    assert!(
        output.contains("NOSYSTEM=1"),
        "system configuration must be disabled: {output}"
    );
    assert!(output.contains("DURIO_PROBE_DONE"), "{output}");
    assert_visible(&fx.workspace, Some(AUTHOR), Some(EMAIL));

    std::fs::write(
        home.path().join(".gitconfig"),
        "[user]\nname = global-name\n",
    )
    .unwrap();
    let fallback = fx.start(pipes(&probe(home.path(), false))).await;
    fx.ended(&fallback.session_id).await;
    assert_visible(
        &fx.workspace,
        Some("global-name"),
        Some("xdg@example.invalid"),
    );

    std::fs::remove_file(home.path().join(".config/git/config")).unwrap();
    for (source, name, email) in [
        ("[user]\nname = name-only\n", Some("name-only"), None),
        (
            "[user]\nemail = email-only@example.invalid\n",
            None,
            Some("email-only@example.invalid"),
        ),
        ("", None, None),
    ] {
        std::fs::write(home.path().join(".gitconfig"), source).unwrap();
        let next = fx.start(pipes(&probe(home.path(), false))).await;
        fx.ended(&next.session_id).await;
        assert_visible(&fx.workspace, name, email);
    }
}
