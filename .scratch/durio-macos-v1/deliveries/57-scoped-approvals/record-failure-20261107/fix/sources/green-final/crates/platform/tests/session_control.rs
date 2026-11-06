//! 有限、独立的会话入口；只等自己创建的命令自然退出，不发任何信号。

use std::io::Write;
use std::os::fd::{AsRawFd, OwnedFd};
use std::process::Stdio;

use durio_platform::Platform;

fn enter(controlling_terminal: bool, duplicate_pass: bool) {
    let platform = durio_platform::current();
    let (read, mut write) = std::io::pipe().unwrap();
    write.write_all(b"x\n").unwrap();
    drop(write);
    let pass = OwnedFd::from(read);
    let pass = if duplicate_pass {
        pass.try_clone().unwrap()
    } else {
        pass
    };
    println!("passed descriptor {}", pass.as_raw_fd());
    let terminal = controlling_terminal.then(|| platform.open_terminal(24, 80).unwrap());
    let mut command = tokio::process::Command::new("/bin/bash");
    command
        .args(["--noprofile", "--norc", "-c"])
        .arg(if controlling_terminal {
            "read -r token <&3 && test \"$token\" = x && test -t 1 && : </dev/tty"
        } else {
            "read -r token <&3 && test \"$token\" = x && ! test -t 1"
        })
        .env_clear()
        .stdin(Stdio::null())
        .stdout(
            terminal
                .as_ref()
                .map_or_else(Stdio::null, |t| Stdio::from(t.device.try_clone().unwrap())),
        )
        .stderr(Stdio::null());
    platform.own_session(&mut command, controlling_terminal, pass);
    // 直接由 std Command spawn：这个同步夹具无需创建 Tokio 的 kqueue 描述符。
    let mut child = command
        .as_std_mut()
        .spawn()
        .expect("enter an isolated session");
    drop(command);
    let status = child.wait().unwrap();
    assert!(
        status.success(),
        "the isolated session retains fd3 and its own terminal: {status}"
    );
}

#[test]
fn a_finite_session_keeps_its_passed_descriptor_without_a_terminal() {
    for duplicate in [false, true] {
        enter(false, duplicate);
    }
}

#[test]
fn a_finite_session_takes_only_its_stdout_terminal_and_keeps_its_passed_descriptor() {
    enter(true, false);
    enter(true, true);
}
