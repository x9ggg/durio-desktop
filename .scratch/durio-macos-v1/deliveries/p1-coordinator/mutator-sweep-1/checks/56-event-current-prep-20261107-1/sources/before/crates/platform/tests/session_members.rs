//! 只读会话查询：返回列表只参与断言，不参与任何信号或清理。

use durio_platform::Platform;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

const SESSION_PROOF: &str = "DURIO_TEST_SESSION_PROOF";

#[test]
fn the_callers_session_lists_the_caller_as_a_positive_process() {
    let directory = tempfile::tempdir().unwrap();
    let proof = directory.path().join("session-proof.txt");
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "--exact",
            "the_isolated_caller_session_probe",
            "--ignored",
            "--color",
            "never",
        ])
        .env_clear()
        .env(SESSION_PROOF, &proof)
        .env("RUST_TEST_THREADS", "4")
        .current_dir(directory.path())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // 插桩子进程保留本轮唯一 profile 路径，不把覆盖率文件写入默认目录。
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    in_new_session(&mut command);
    let child = command.spawn().unwrap();
    let pid = child.id();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "the isolated caller must pass its session assertions: {}: {} {}",
        output.status,
        String::from_utf8_lossy(&output.stdout).replace('\n', " | "),
        String::from_utf8_lossy(&output.stderr).replace('\n', " | ")
    );
    let proof = std::fs::read_to_string(proof).expect("the exact probe must actually run");
    assert_eq!(proof, format!("pid={pid} sid={pid}\n"));
    println!("isolated caller: {}", proof.trim());
}

#[test]
#[ignore = "the parent explicitly runs this probe after setsid and exec"]
fn the_isolated_caller_session_probe() {
    let caller = std::process::id();
    // SAFETY: getsid 只查询当前进程的会话，不修改任何进程。
    let session = unsafe { libc::getsid(caller as libc::pid_t) };
    assert_eq!(
        session, caller as libc::pid_t,
        "the probe leads its session"
    );

    let members = durio_platform::current()
        .session_members(session as u32)
        .expect("querying the caller's session must not inspect PID 0 as the caller");

    assert!(members.contains(&caller), "{members:?}");
    assert!(members.iter().all(|pid| *pid > 0), "{members:?}");
    let proof = std::env::var_os(SESSION_PROOF).expect("the parent supplies its proof path");
    std::fs::write(proof, format!("pid={caller} sid={session}\n")).unwrap();
}

#[test]
fn a_known_finite_child_is_listed_in_its_own_session() {
    let mut command = Command::new("/bin/sleep");
    command
        .arg("2")
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    in_new_session(&mut command);
    let mut child = command.spawn().unwrap();
    let pid = child.id();
    // SAFETY: 只读查询刚创建且仍由本测试持有的子进程。
    let session = unsafe { libc::getsid(pid as libc::pid_t) };
    let members = durio_platform::current().session_members(pid);
    let status = child.wait().unwrap();

    assert_eq!(session, pid as libc::pid_t);
    assert_eq!(members.unwrap(), [pid]);
    assert!(status.success(), "the finite child exits naturally");
    println!("known finite child: pid={pid} sid={session}");
}

fn in_new_session(command: &mut Command) {
    // SAFETY: fork 后、exec 前只调用异步信号安全的 setsid，并在失败时读取 errno。
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() < 0 {
                Err(std::io::Error::last_os_error())
            } else {
                Ok(())
            }
        });
    }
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
