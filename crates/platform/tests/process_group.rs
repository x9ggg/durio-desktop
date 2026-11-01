//! ② 进程监督接缝：整组收束的实际行为。

use std::time::Duration;

use durio_platform::{GroupSignal, Platform};

fn spawn_group(script: &str) -> (tokio::process::Child, u32) {
    let platform = durio_platform::current();
    let mut command = tokio::process::Command::new("/bin/sh");
    // 不继承测试进程的 stdio：测试若被外部工具强杀，残留的组不会占住其输出管道。
    command
        .args(["-c", script])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    platform.own_process_group(&mut command);
    let child = command.spawn().unwrap();
    let pid = child.id().unwrap();
    (child, pid)
}

/// 组内成员全部消失前一直返回 Ok(true)；用 SIGTERM 探测在这里无副作用，因为组已被收束。
async fn group_gone_within(pid: u32, limit: Duration) -> bool {
    let platform = durio_platform::current();
    let deadline = tokio::time::Instant::now() + limit;
    while tokio::time::Instant::now() < deadline {
        if !platform
            .signal_process_group(pid, GroupSignal::Terminate)
            .unwrap()
        {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    false
}

#[tokio::test]
async fn terminate_reaches_the_leader_and_its_descendants() {
    let (mut child, pid) = spawn_group("sleep 30 & wait");
    let platform = durio_platform::current();

    assert!(
        platform
            .signal_process_group(pid, GroupSignal::Terminate)
            .unwrap()
    );

    tokio::time::timeout(Duration::from_secs(5), child.wait())
        .await
        .unwrap()
        .unwrap();
    assert!(
        group_gone_within(pid, Duration::from_secs(5)).await,
        "background sleep should be gone too"
    );
}

#[tokio::test]
async fn kill_stops_a_group_that_ignores_terminate() {
    let (mut child, pid) = spawn_group("trap '' TERM; while :; do sleep 1; done");
    let platform = durio_platform::current();
    tokio::time::sleep(Duration::from_millis(200)).await; // 让 trap 先生效

    platform
        .signal_process_group(pid, GroupSignal::Terminate)
        .unwrap();
    assert!(
        tokio::time::timeout(Duration::from_millis(500), child.wait())
            .await
            .is_err()
    );

    platform
        .signal_process_group(pid, GroupSignal::Kill)
        .unwrap();
    tokio::time::timeout(Duration::from_secs(5), child.wait())
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn group_stays_alive_while_a_descendant_survives_the_reaped_leader() {
    let (mut child, pid) = spawn_group("(trap '' TERM; while :; do sleep 1; done) & exit 0");
    let platform = durio_platform::current();
    child.wait().await.unwrap(); // 组长退出并被回收

    let alive_after_leader = platform.process_group_alive(pid).unwrap();
    platform
        .signal_process_group(pid, GroupSignal::Kill)
        .unwrap();

    assert!(
        alive_after_leader,
        "the background descendant keeps the group alive"
    );
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while platform.process_group_alive(pid).unwrap() {
        assert!(
            tokio::time::Instant::now() < deadline,
            "group should be gone after SIGKILL"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn exit_cause_distinguishes_codes_from_signals() {
    let platform = durio_platform::current();
    let code = tokio::process::Command::new("/bin/sh")
        .args(["-c", "exit 7"])
        .status()
        .await
        .unwrap();
    let killed = tokio::process::Command::new("/bin/sh")
        .args(["-c", "kill -9 $$"])
        .status()
        .await
        .unwrap();

    assert_eq!(
        platform.exit_cause(code),
        durio_platform::ExitCause::Code(7)
    );
    assert_eq!(
        platform.exit_cause(killed),
        durio_platform::ExitCause::Signal(9)
    );
}

#[test]
fn private_dir_is_created_for_the_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let base = tempfile::tempdir().unwrap();
    let dir = base.path().join("a/run");

    durio_platform::current().create_private_dir(&dir).unwrap();

    assert_eq!(
        std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
        0o700
    );
}

#[tokio::test]
async fn probing_a_group_does_not_disturb_it() {
    let (mut child, pid) = spawn_group("while :; do sleep 1; done");
    let platform = durio_platform::current();

    let mut observations = Vec::new();
    for _ in 0..3 {
        observations.push(platform.process_group_alive(pid).unwrap());
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let still_running = child.try_wait().unwrap().is_none();
    platform
        .signal_process_group(pid, GroupSignal::Kill)
        .unwrap();
    child.wait().await.unwrap();

    assert_eq!(observations, [true, true, true]);
    assert!(still_running, "the probe must not deliver a real signal");
}

#[test]
fn a_group_the_caller_may_not_signal_is_not_reported_as_gone() {
    // 组 1 是 launchd 所在的组：始终存活且属 root。普通用户探测得到 EPERM，root 探测成功；
    // 两种情况都不能报告为组已消失。
    let probe = durio_platform::current().process_group_alive(1);

    assert!(
        !matches!(probe, Ok(false)),
        "a live group was reported as gone: {probe:?}"
    );
}
