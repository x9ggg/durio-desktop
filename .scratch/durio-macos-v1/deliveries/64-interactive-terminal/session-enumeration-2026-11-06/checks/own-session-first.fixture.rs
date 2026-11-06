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
