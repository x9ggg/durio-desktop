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
