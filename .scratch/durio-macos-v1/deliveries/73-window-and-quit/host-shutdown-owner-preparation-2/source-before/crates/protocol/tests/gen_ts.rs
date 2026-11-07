//! `gen-ts` 命令行：写入生成文件、`--check` 能发现过期文件。

use std::process::Command;

fn gen_ts(args: &[&std::ffi::OsStr]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_gen-ts"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn written_file_passes_check_and_a_stale_one_fails() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("index.ts");

    assert!(gen_ts(&[file.as_os_str()]).status.success());
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        durio_protocol::typescript()
    );
    assert!(
        gen_ts(&["--check".as_ref(), file.as_os_str()])
            .status
            .success()
    );

    std::fs::write(&file, "export type Stale = 1;\n").unwrap();
    let stale = gen_ts(&["--check".as_ref(), file.as_os_str()]);
    assert!(!stale.status.success());
    assert!(String::from_utf8_lossy(&stale.stderr).contains("pnpm protocol:gen"));
}

#[test]
fn missing_arguments_print_usage() {
    let out = gen_ts(&[]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("usage"));
}

#[test]
fn generated_module_exports_the_protocol_version_the_host_enforces() {
    let ts = durio_protocol::typescript();
    let expected = format!(
        "export const PROTOCOL_VERSION = {};",
        durio_protocol::PROTOCOL_VERSION
    );
    assert!(ts.contains(&expected));
}
