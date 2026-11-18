use super::*;
use crate::test_support::git_environment::{AUTHOR, EMAIL, account, assert_visible, probe};

#[tokio::test]
async fn git_environment_run_commits_as_the_user_without_exposing_private_configuration() {
    let home = account();
    let fx = fx_supervised_in_home(
        Model::Fake,
        GatewayLaunch::development,
        supervisor_program(),
        Some(home.path().to_path_buf()),
    )
    .await;
    std::fs::write(
        fx.workspace.join("durio-probe.sh"),
        probe(home.path(), true),
    )
    .unwrap();
    let run = fx.start("durio-fake:shell-probe");
    let detail = fx.finished(&run.id).await;
    let output = fx.records(&detail.tool_calls[0].id).output.unwrap();
    assert!(
        output.contains("NOSYSTEM=1"),
        "system configuration must be disabled: {output}"
    );
    assert!(
        output.contains(&format!("GLOBAL={}/tmp/", fx.exec_area.path().display())),
        "generated config is in this execution area: {output}"
    );
    assert!(output.contains("repository-config-survives"), "{output}");
    assert_eq!(output.matches("PRIVATE_REFUSED").count(), 2, "{output}");
    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    assert_visible(&fx.workspace, Some(AUTHOR), Some(EMAIL));
    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("observed-author.txt")).unwrap(),
        format!("{AUTHOR} <{EMAIL}>\n")
    );
}

/// 票 87：账户配置缺姓名或邮箱时，边界内的 git 不按用户名与主机名推断作者；Run 的提交被 git 拒绝，没有编造身份的提交。
#[tokio::test]
async fn git_environment_run_commit_without_an_account_identity_is_refused_instead_of_guessed() {
    for source in ["", "[user]\nname = name-only\n"] {
        let home = tempfile::tempdir().unwrap();
        std::fs::write(home.path().join(".gitconfig"), source).unwrap();
        let fx = fx_supervised_in_home(
            Model::Fake,
            GatewayLaunch::development,
            supervisor_program(),
            Some(home.path().to_path_buf()),
        )
        .await;
        std::fs::write(
            fx.workspace.join("durio-probe.sh"),
            probe(home.path(), true),
        )
        .unwrap();
        let run = fx.start("durio-fake:shell-probe");
        let detail = fx.finished(&run.id).await;
        let output = fx.records(&detail.tool_calls[0].id).output.unwrap();
        assert!(
            output.contains("identity unknown"),
            "git refuses to guess an author for {source:?}: {output}"
        );
        assert!(
            !fx.workspace.join("observed-author.txt").exists(),
            "no commit with an invented author for {source:?}: {output}"
        );
        assert!(!output.contains("DURIO_PROBE_DONE"), "{output}");
    }
}
