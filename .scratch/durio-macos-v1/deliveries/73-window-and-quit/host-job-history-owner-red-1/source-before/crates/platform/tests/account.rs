//! ① 账户记录中的登录 shell 与用户 ID（票 54：工具链发现与 pnpm 锁目录），以系统命令为对照。

use std::path::{Path, PathBuf};

use durio_platform::Platform;

fn run(program: &str, args: &[&str]) -> String {
    let out = std::process::Command::new(program)
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "{program} {args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

/// 目录服务里当前用户的登录 shell，作为与本接缝无关的对照。
fn directory_services_shell() -> PathBuf {
    let user = run("/usr/bin/id", &["-un"]);
    let record = run(
        "/usr/bin/dscl",
        &[".", "-read", &format!("/Users/{user}"), "UserShell"],
    );
    let shell = record
        .strip_prefix("UserShell:")
        .unwrap_or_else(|| panic!("unexpected dscl output {record:?}"));
    PathBuf::from(shell.trim())
}

#[test]
fn the_login_shell_is_the_one_in_the_account_record() {
    let shell = durio_platform::current().login_shell().unwrap();

    assert_eq!(shell, directory_services_shell());
    assert!(shell.is_absolute());
}

const CHILD_OUT: &str = "DURIO_TEST_LOGIN_SHELL_OUT";

#[test]
#[ignore = "由 the_login_shell_ignores_the_shell_variable 以子进程运行"]
fn report_login_shell_child() {
    let out = std::env::var(CHILD_OUT).expect("only run as a child process");
    let shell = durio_platform::current().login_shell().unwrap();
    std::fs::write(out, shell.to_str().unwrap()).unwrap();
}

#[test]
fn the_login_shell_ignores_the_shell_variable() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("shell.txt");
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "report_login_shell_child", "--ignored"])
        .env("SHELL", "/somewhere/else/fish")
        .env(CHILD_OUT, &out)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap();
    assert!(status.success(), "child: {status}");

    let reported = std::fs::read_to_string(&out).unwrap();

    assert_eq!(Path::new(&reported), directory_services_shell());
}

#[test]
fn the_user_id_is_the_one_id_reports() {
    let id: u32 = run("/usr/bin/id", &["-u"]).parse().unwrap();

    assert_eq!(durio_platform::current().user_id(), id);
}
