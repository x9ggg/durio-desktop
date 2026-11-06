//! 只读会话查询：返回列表只参与断言，不参与任何信号或清理。

use durio_platform::Platform;

#[test]
fn the_callers_session_lists_the_caller_as_a_positive_process() {
    let caller = std::process::id();
    // SAFETY: getsid 只查询当前进程的会话，不修改任何进程。
    let session = unsafe { libc::getsid(caller as libc::pid_t) };
    assert!(session > 0);

    let members = durio_platform::current()
        .session_members(session as u32)
        .expect("querying the caller's session must not inspect PID 0 as the caller");

    assert!(members.contains(&caller), "{members:?}");
    assert!(members.iter().all(|pid| *pid > 0), "{members:?}");
}

#[test]
fn an_absent_group_has_no_members_and_a_positive_init_leader_is_retained() {
    let platform = durio_platform::current();
    assert!(
        platform
            .process_group_members(libc::pid_t::MAX as u32)
            .unwrap()
            .is_empty()
    );
    let init_group = || {
        let output = std::process::Command::new("/bin/ps")
            .args(["-p", "1", "-o", "pgid="])
            .env_clear()
            .output()
            .unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout)
            .unwrap()
            .trim()
            .parse::<u32>()
            .unwrap()
    };
    let group = init_group();
    assert!(group > 0);
    let members = platform.process_group_members(group).unwrap();
    assert_eq!(init_group(), group);
    assert!(
        members.contains(&1),
        "PID 1 is a positive process identity: {members:?}"
    );
}
