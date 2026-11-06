//! 单进程 TERM 只作用于本测试创建并核实身份的有限寿命子进程。

use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};

use durio_platform::{ExitCause, GroupSignal, Platform};

struct FiniteChild(Child);

impl Drop for FiniteChild {
    fn drop(&mut self) {
        // 即使断言失败，也只等待这个 sleep 的自然期限；不发清理信号。
        let _ = self.0.wait();
    }
}

#[test]
fn term_reports_delivery_to_the_same_finite_child_and_retains_its_real_signal_exit() {
    delivered_term(false);
}

#[test]
fn term_reports_delivery_to_the_same_finite_child_group_and_retains_its_real_signal_exit() {
    delivered_term(true);
}

fn delivered_term(group: bool) {
    let mut child = finite_sleep();
    let platform = durio_platform::current();
    let pid = child.0.id();
    let before = platform
        .running_process(pid)
        .unwrap()
        .expect("known child is alive");
    assert_eq!(before.identity.pid, pid);
    assert_eq!(before.group, pid);
    assert!(before.identity.started_micros > 0);
    assert_eq!(platform.running_process(pid).unwrap(), Some(before));
    let delivered = if group {
        platform.signal_process_group(pid, GroupSignal::Terminate)
    } else {
        platform.signal_process(pid, GroupSignal::Terminate)
    };
    let status = child.0.wait().unwrap();
    assert!(
        delivered.unwrap(),
        "TERM delivery is reported for the known live child"
    );
    assert_eq!(
        platform.exit_cause(status),
        ExitCause::Signal(libc::SIGTERM)
    );
}

fn finite_sleep() -> FiniteChild {
    FiniteChild(
        Command::new("/bin/sleep")
            .arg("2")
            .process_group(0)
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    )
}

#[test]
fn a_denied_term_stays_an_error_and_the_known_finite_child_runs_to_its_own_end() {
    const CHILD: &str = "DURIO_TEST_DENIED_TERM_CHILD";
    if std::env::var_os(CHILD).is_some() {
        let mut child = finite_sleep();
        let platform = durio_platform::current();
        let pid = child.0.id();
        let before = platform
            .running_process(pid)
            .unwrap()
            .expect("known child is alive");
        assert_eq!(platform.running_process(pid).unwrap(), Some(before));
        let result = platform.signal_process(pid, GroupSignal::Terminate);
        assert_eq!(platform.running_process(pid).unwrap(), Some(before));
        let status = child.0.wait().unwrap();
        assert!(
            result.is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied),
            "a denied TERM is an error, never an absent or collected child"
        );
        assert!(
            status.success(),
            "denied TERM leaves the finite child to exit normally"
        );
        return;
    }
    let output = Command::new("/usr/bin/sandbox-exec")
        .args(["-p", "(version 1)(allow default)(deny signal)"])
        .arg(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "a_denied_term_stays_an_error_and_the_known_finite_child_runs_to_its_own_end",
            "--color",
            "never",
        ])
        .env(CHILD, "1")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let captured = String::from_utf8_lossy(&output.stdout);
    let diagnostic = captured
        .lines()
        .find(|line| line.starts_with("a denied TERM"))
        .unwrap_or("the child must pass its denied TERM assertions");
    assert!(
        output.status.success(),
        "the isolated denied TERM preserves its error: {}: {diagnostic}",
        output.status
    );
}
