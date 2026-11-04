//! ② 会话的收束（票 64）：交互 shell 的作业控制把作业放进别的进程组，它们仍在组长开的会话里。

use std::time::Duration;

use durio_platform::{GroupSignal, GroupStop, Platform, StopPlan, stop_session};

const PLAN: StopPlan = StopPlan {
    grace: Duration::from_millis(300),
    kill_wait: Duration::from_secs(2),
};

/// 开新会话的会话首进程：`script` 里把一个 `sleep` 放进另一个进程组（`setpgrp`），返回首进程与那个进程。
async fn session_with_a_job(trap_term: bool) -> (tokio::process::Child, u32) {
    let dir = tempfile::tempdir().unwrap();
    let marker = dir.path().join("job.pid");
    let ignore = if trap_term {
        "\\$SIG{TERM}='IGNORE';"
    } else {
        ""
    };
    let script = format!(
        "/usr/bin/perl -e \"{ignore} setpgrp(0,0); open(F,'>{m}'); print F \\$\\$; close F; sleep 60\" & sleep 60",
        m = marker.display()
    );
    let (_keep, pass) = std::io::pipe().unwrap();
    let mut command = tokio::process::Command::new("/bin/sh");
    command.args(["-c", &script]);
    durio_platform::current().own_session(&mut command, false, pass.into());
    let child = command.spawn().unwrap();
    for _ in 0..400 {
        if let Ok(text) = std::fs::read_to_string(&marker)
            && !text.is_empty()
        {
            std::mem::forget(dir);
            return (child, text.trim().parse().unwrap());
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the job never started");
}

fn running(pid: u32) -> bool {
    durio_platform::current()
        .running_process(pid)
        .unwrap()
        .is_some()
}

#[tokio::test]
async fn a_session_lists_its_members_across_process_groups() {
    let platform = durio_platform::current();
    let (mut leader, job) = session_with_a_job(false).await;
    let session = leader.id().unwrap();

    let members = platform.session_members(session).unwrap();
    assert!(
        members.contains(&session) && members.contains(&job),
        "{members:?}"
    );
    assert_ne!(
        platform.running_process(job).unwrap().unwrap().group,
        session
    );

    assert!(
        platform.signal_process(job, GroupSignal::Kill).unwrap(),
        "a live process is signalled"
    );
    leader.kill().await.unwrap();
    leader.wait().await.unwrap();
}

#[tokio::test]
async fn stopping_a_session_asks_every_member_to_exit_first() {
    let (mut leader, job) = session_with_a_job(false).await;
    let session = leader.id().unwrap();

    let stopped = stop_session(&durio_platform::current(), session, PLAN).await;

    assert_eq!(stopped, GroupStop::Collected { forced: false });
    assert!(!running(job));
    leader.wait().await.unwrap();
}

#[tokio::test]
async fn a_member_that_ignores_the_request_is_killed_after_the_grace() {
    let (mut leader, job) = session_with_a_job(true).await;
    let session = leader.id().unwrap();

    let stopped = stop_session(&durio_platform::current(), session, PLAN).await;

    assert_eq!(stopped, GroupStop::Collected { forced: true });
    assert!(!running(job));
    leader.wait().await.unwrap();
}

#[tokio::test]
async fn without_a_grace_the_members_are_killed_at_once() {
    let (mut leader, job) = session_with_a_job(false).await;
    let session = leader.id().unwrap();
    let plan = StopPlan {
        grace: Duration::ZERO,
        ..PLAN
    };

    assert_eq!(
        stop_session(&durio_platform::current(), session, plan).await,
        GroupStop::Collected { forced: true }
    );
    assert!(!running(job));
    leader.wait().await.unwrap();
}

#[tokio::test]
async fn an_empty_session_is_collected_and_a_gone_process_is_not_signalled() {
    let platform = durio_platform::current();
    let mut gone = tokio::process::Command::new("/usr/bin/true")
        .spawn()
        .unwrap();
    let pid = gone.id().unwrap();
    gone.wait().await.unwrap();

    assert_eq!(platform.session_members(pid).unwrap(), Vec::<u32>::new());
    assert_eq!(
        stop_session(&platform, pid, PLAN).await,
        GroupStop::Collected { forced: false }
    );
    assert!(
        !platform
            .signal_process(pid, GroupSignal::Terminate)
            .unwrap()
    );
    assert!(
        platform
            .signal_process(u32::MAX, GroupSignal::Kill)
            .is_err()
    );
}
