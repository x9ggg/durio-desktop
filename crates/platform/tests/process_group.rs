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
    // 被终止的成员短暂停留为僵尸时探测是 EPERM（票 59 复跑时在负载下遇到）：只有 ESRCH 证明组已消失。
    while !matches!(platform.process_group_alive(pid), Ok(false)) {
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

// ---- 票 59：进程身份、组成员与收束 ----

use durio_platform::{GroupStop, Leader, ProcessIdentity, StopPlan, stop_group};

fn now_micros() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_micros() as u64
}

/// 等子进程退出但不回收：之后它在组里是僵尸。
async fn exited_unreaped(pid: u32) {
    let platform = durio_platform::current();
    for _ in 0..400 {
        if platform.child_exited(pid).unwrap() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the child never exited");
}

#[tokio::test]
async fn a_running_process_is_known_by_its_start_and_group_and_an_exited_unreaped_one_keeps_its_place()
 {
    let before = now_micros();
    let (mut child, pid) = spawn_group("sleep 30");
    let platform = durio_platform::current();

    let running = platform.running_process(pid).unwrap().expect("it runs");
    assert_eq!(
        platform.exited_member(pid, pid).unwrap(),
        None,
        "live is not zombie"
    );
    let members = platform.process_group_members(pid).unwrap();
    let exited_while_running = platform.child_exited(pid).unwrap();
    platform
        .signal_process_group(pid, GroupSignal::Kill)
        .unwrap();
    exited_unreaped(pid).await;

    assert_eq!(running.identity.pid, pid);
    assert_eq!(running.group, pid, "it leads its own group");
    let started = running.identity.started_micros;
    assert!(
        (before.saturating_sub(1_000_000)..=now_micros()).contains(&started),
        "started at {started}, spawned after {before}"
    );
    assert_eq!(members, [pid]);
    assert!(!exited_while_running);
    assert_eq!(
        platform.running_process(pid).unwrap(),
        None,
        "an exited process no longer runs"
    );
    assert_eq!(
        platform.exited_member(pid, pid).unwrap(),
        Some(running.identity)
    );
    assert_eq!(
        platform.exited_member(pid, pid + 1).unwrap(),
        None,
        "wrong group is no proof"
    );
    assert_eq!(
        platform.process_group_members(pid).unwrap(),
        [pid],
        "until it is reaped its pid still holds the group"
    );
    assert!(
        platform.child_exited(pid).unwrap(),
        "observing does not reap"
    );
    child.wait().await.unwrap();
    assert_eq!(
        platform.exited_member(pid, pid).unwrap(),
        None,
        "reaped is no proof"
    );
    assert_eq!(
        platform.process_group_members(pid).unwrap(),
        Vec::<u32>::new()
    );
}

#[tokio::test]
async fn an_owned_unreaped_zombie_group_is_collected_without_waiting_for_reaping() {
    let before = now_micros();
    let (mut child, pid) = spawn_group("exit 0");
    let platform = durio_platform::current();
    exited_unreaped(pid).await;
    let proof = platform
        .exited_member(pid, pid)
        .unwrap()
        .expect("same-group zombie");
    assert_eq!(platform.running_process(pid).unwrap(), None);
    assert_eq!(platform.exited_member(pid, pid + 1).unwrap(), None);
    assert!(
        (before.saturating_sub(1_000_000)..=now_micros()).contains(&proof.started_micros),
        "zombie start must be its actual start: {proof:?}"
    );
    let stopped = stop_group(&platform, pid, Leader::Owned, QUICK).await;
    let reaped = child.wait().await.unwrap();
    assert_eq!(platform.exited_member(pid, pid).unwrap(), None);
    assert_eq!(proof.pid, pid);
    assert_eq!(stopped, GroupStop::Collected { forced: false });
    assert!(reaped.success());
}

#[tokio::test]
async fn waiting_for_a_child_to_exit_does_not_reap_it() {
    let (mut child, pid) = spawn_group("sleep 0.2");
    let platform = durio_platform::current();

    tokio::task::spawn_blocking(move || durio_platform::current().wait_child_exited(pid))
        .await
        .unwrap()
        .unwrap();

    assert!(platform.child_exited(pid).unwrap(), "it has exited");
    assert_eq!(
        platform.process_group_members(pid).unwrap(),
        [pid],
        "and is still there to be reaped"
    );
    child.wait().await.unwrap();
}

const QUICK: StopPlan = StopPlan {
    grace: Duration::from_secs(2),
    kill_wait: Duration::from_secs(3),
};

#[tokio::test]
async fn a_group_that_exits_on_terminate_within_the_grace_is_never_killed() {
    let (mut child, pid) = spawn_group("sleep 30 & wait");
    let platform = durio_platform::current();

    let stopped = stop_group(&platform, pid, Leader::Owned, QUICK).await;

    assert_eq!(stopped, GroupStop::Collected { forced: false });
    let status = child.wait().await.unwrap();
    assert_eq!(
        platform.exit_cause(status),
        durio_platform::ExitCause::Signal(15)
    );
}

#[tokio::test]
async fn members_that_ignore_terminate_are_killed_after_the_grace_until_none_runs() {
    let (mut child, pid) = spawn_group(
        // 后台的 sleep 也继承了忽略 SIGTERM：用 SIGKILL 结束它们，否则风暴会在宽限期里堆积成千上万个进程。
        "trap '' TERM; for i in 1 2 3 4; do (while :; do sleep 30 & kill -9 $!; done) & done; wait",
    );
    let platform = durio_platform::current();
    tokio::time::sleep(Duration::from_millis(200)).await; // 让 trap 与后台成员先就位
    let started = tokio::time::Instant::now();

    let stopped = stop_group(&platform, pid, Leader::Owned, QUICK).await;
    assert_eq!(stopped, GroupStop::Collected { forced: true });
    assert!(
        started.elapsed() >= QUICK.grace,
        "terminate first, kill only after the grace"
    );
    child.wait().await.unwrap();
    // 收束只要求没有运行中的成员；被终止的成员可能还要片刻才由 launchd 回收（期间探测为 EPERM），之后组才消失
    // （只有 ESRCH 证明）。
    let mut gone = false;
    for _ in 0..80 {
        if let Ok(false) = platform.process_group_alive(pid) {
            gone = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert!(gone, "no member outlived the stop");
}

#[tokio::test]
async fn a_recorded_leader_that_is_not_the_same_process_any_more_is_never_signalled() {
    let (mut child, pid) = spawn_group("sleep 30");
    let platform = durio_platform::current();
    let actual = platform.running_process(pid).unwrap().unwrap().identity;
    // 同一 pid、另一启动时刻：记录的是另一个进程（pid 已被复用）。
    let recorded = ProcessIdentity {
        started_micros: actual.started_micros + 1,
        ..actual
    };

    let stopped = stop_group(&platform, pid, Leader::Recorded(recorded), QUICK).await;

    assert!(
        matches!(stopped, GroupStop::Unconfirmed { .. }),
        "{stopped:?}"
    );
    assert!(
        child.try_wait().unwrap().is_none(),
        "the unrelated process was left alone"
    );
    let same = stop_group(&platform, pid, Leader::Recorded(actual), QUICK).await;
    assert_eq!(same, GroupStop::Collected { forced: false });
    child.wait().await.unwrap();
}

async fn wait_for_file(path: &std::path::Path) {
    for _ in 0..200 {
        if path.exists() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("marker file never appeared: {}", path.display());
}

#[tokio::test]
async fn suspended_non_writer_stops_cooperatively_via_term_and_cont_without_forced_kill() {
    use durio_platform::{SuspendedStopPolicy, signal_verified_group, stop_group_with_policy};

    let dir = tempfile::tempdir().unwrap();
    let ready = dir.path().join("ready");
    let handled = dir.path().join("handled");
    let script = format!(
        "trap 'printf term-handled > \"{}\"; exit 0' TERM; printf ok > \"{}\"; while :; do sleep 0.05; done",
        handled.display(),
        ready.display()
    );
    let (mut child, pid) = spawn_group(&script);
    let platform = durio_platform::current();
    wait_for_file(&ready).await;
    let actual = platform.running_process(pid).unwrap().unwrap().identity;

    assert!(
        signal_verified_group(
            &platform,
            pid,
            Leader::Recorded(actual),
            GroupSignal::Suspend
        )
        .unwrap()
    );
    tokio::time::sleep(Duration::from_millis(80)).await;
    assert!(
        platform.running_process(pid).unwrap().is_some(),
        "SIGSTOP'd process is still observed as alive on macOS"
    );

    let stopped = stop_group_with_policy(
        &platform,
        pid,
        Leader::Recorded(actual),
        QUICK,
        SuspendedStopPolicy::CooperativeResume,
    )
    .await;
    let status = child.wait().await.unwrap();

    assert_eq!(
        stopped,
        GroupStop::Collected { forced: false },
        "suspended non-writer must stop cooperatively via SIGTERM + SIGCONT without escalating to SIGKILL"
    );
    assert!(status.success(), "TERM trap should exit 0: {status:?}");
    assert_eq!(
        std::fs::read_to_string(&handled).unwrap_or_default(),
        "term-handled"
    );
}

#[tokio::test]
async fn suspended_writer_stops_immediately_with_forced_kill_and_zero_extra_writes() {
    use durio_platform::{SuspendedStopPolicy, signal_verified_group, stop_group_with_policy};

    let dir = tempfile::tempdir().unwrap();
    let ready = dir.path().join("ready");
    let log = dir.path().join("writes.log");
    let leaked = dir.path().join("leaked");
    let script = format!(
        "trap 'printf leaked > \"{}\"; exit 0' TERM; printf ok > \"{}\"; while :; do printf x >> \"{}\"; sleep 0.02; done",
        leaked.display(),
        ready.display(),
        log.display()
    );
    let (mut child, pid) = spawn_group(&script);
    let platform = durio_platform::current();
    wait_for_file(&ready).await;
    tokio::time::sleep(Duration::from_millis(60)).await;
    let actual = platform.running_process(pid).unwrap().unwrap().identity;

    assert!(
        signal_verified_group(
            &platform,
            pid,
            Leader::Recorded(actual),
            GroupSignal::Suspend
        )
        .unwrap()
    );
    tokio::time::sleep(Duration::from_millis(80)).await;
    let before = std::fs::read(&log).unwrap_or_default();
    tokio::time::sleep(Duration::from_millis(80)).await;
    assert_eq!(
        std::fs::read(&log).unwrap_or_default(),
        before,
        "process must not write while suspended"
    );

    let started = tokio::time::Instant::now();
    let stopped = stop_group_with_policy(
        &platform,
        pid,
        Leader::Recorded(actual),
        QUICK,
        SuspendedStopPolicy::ForceKill,
    )
    .await;
    let elapsed = started.elapsed();
    let status = child.wait().await.unwrap();

    assert_eq!(
        stopped,
        GroupStop::Collected { forced: true },
        "suspended writer must be collected via direct SIGKILL with forced: true"
    );
    assert!(
        elapsed < QUICK.grace,
        "ForceKill must skip cooperative grace ({elapsed:?} >= {:?})",
        QUICK.grace
    );
    assert_eq!(
        platform.exit_cause(status),
        durio_platform::ExitCause::Signal(9)
    );
    assert!(
        !leaked.exists(),
        "ForceKill must never send SIGCONT or let TERM handler run"
    );
    assert_eq!(
        std::fs::read(&log).unwrap_or_default(),
        before,
        "suspended writer must perform zero extra disk writes on stop"
    );
}

#[tokio::test]
async fn signal_verified_group_refuses_wrong_identity_and_suspends_resumes_real_group() {
    use durio_platform::signal_verified_group;

    let dir = tempfile::tempdir().unwrap();
    let ready = dir.path().join("ready");
    let log = dir.path().join("ticks.log");
    let script = format!(
        "printf ok > \"{}\"; while :; do printf t >> \"{}\"; sleep 0.02; done",
        ready.display(),
        log.display()
    );
    let (mut child, pid) = spawn_group(&script);
    let platform = durio_platform::current();
    wait_for_file(&ready).await;
    let actual = platform.running_process(pid).unwrap().unwrap().identity;
    let wrong = ProcessIdentity {
        started_micros: actual.started_micros + 1,
        ..actual
    };

    assert!(
        !signal_verified_group(
            &platform,
            pid,
            Leader::Recorded(wrong),
            GroupSignal::Suspend
        )
        .unwrap(),
        "wrong identity must never be signalled"
    );
    assert!(
        signal_verified_group(
            &platform,
            pid,
            Leader::Recorded(actual),
            GroupSignal::Suspend
        )
        .unwrap()
    );
    tokio::time::sleep(Duration::from_millis(80)).await;
    let paused_len = std::fs::read(&log).unwrap_or_default().len();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(
        std::fs::read(&log).unwrap_or_default().len(),
        paused_len,
        "suspended group stopped ticking"
    );

    assert!(
        signal_verified_group(
            &platform,
            pid,
            Leader::Recorded(actual),
            GroupSignal::Resume
        )
        .unwrap()
    );
    let mut grew = false;
    for _ in 0..50 {
        if std::fs::read(&log).unwrap_or_default().len() > paused_len {
            grew = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(grew, "resumed group continued writing");

    let stopped = stop_group(&platform, pid, Leader::Owned, QUICK).await;
    assert!(matches!(stopped, GroupStop::Collected { .. }));
    child.wait().await.unwrap();
}

#[tokio::test]
async fn child_exited_and_wait_child_exited_ignore_sigstop_until_real_exit() {
    let (mut child, pid) = spawn_group("sleep 30");
    let platform = durio_platform::current();
    let waiter =
        tokio::task::spawn_blocking(move || durio_platform::current().wait_child_exited(pid));
    tokio::time::sleep(Duration::from_millis(50)).await;

    assert!(
        platform
            .signal_process_group(pid, GroupSignal::Suspend)
            .unwrap()
    );
    tokio::time::sleep(Duration::from_millis(120)).await;
    assert!(
        !platform.child_exited(pid).unwrap(),
        "SIGSTOP must NEVER be misclassified as child_exited"
    );
    assert!(
        !waiter.is_finished(),
        "wait_child_exited must NOT wake up on SIGSTOP"
    );

    assert!(
        platform
            .signal_process_group(pid, GroupSignal::Kill)
            .unwrap()
    );
    tokio::time::timeout(Duration::from_secs(2), waiter)
        .await
        .expect("wait_child_exited finishes once process actually exits")
        .unwrap()
        .unwrap();
    assert!(platform.child_exited(pid).unwrap());
    child.wait().await.unwrap();
}
