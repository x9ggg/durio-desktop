//! ③ 用户文件操作的系统调用（票 52）：不覆盖的改名与移到废纸篓。只在临时目录中操作；废纸篓只验证失败路径，
//! 成功路径会把文件放进当前用户真实的废纸篓，由原生界面验证覆盖。

use std::io;

use durio_platform::Platform;

#[test]
fn renaming_never_replaces_what_is_already_at_the_destination() {
    let dir = tempfile::tempdir().unwrap();
    let (from, to) = (dir.path().join("a.txt"), dir.path().join("b.txt"));
    std::fs::write(&from, b"mine").unwrap();
    std::fs::write(&to, b"theirs").unwrap();

    let error = durio_platform::current()
        .rename_exclusive(&from, &to)
        .expect_err("an existing destination is not replaced");

    assert_eq!(error.kind(), io::ErrorKind::AlreadyExists, "{error}");
    assert_eq!(std::fs::read(&from).unwrap(), b"mine");
    assert_eq!(std::fs::read(&to).unwrap(), b"theirs");
}

#[test]
fn renaming_moves_a_file_or_folder_and_a_link_itself() {
    let dir = tempfile::tempdir().unwrap();
    let platform = durio_platform::current();
    std::fs::create_dir(dir.path().join("folder")).unwrap();
    std::fs::write(dir.path().join("folder").join("inner.txt"), b"x").unwrap();
    std::os::unix::fs::symlink("/nowhere", dir.path().join("link")).unwrap();

    platform
        .rename_exclusive(&dir.path().join("folder"), &dir.path().join("renamed"))
        .unwrap();
    platform
        .rename_exclusive(&dir.path().join("link"), &dir.path().join("link2"))
        .unwrap();

    assert_eq!(
        std::fs::read(dir.path().join("renamed").join("inner.txt")).unwrap(),
        b"x"
    );
    assert!(!dir.path().join("folder").exists());
    assert_eq!(
        std::fs::read_link(dir.path().join("link2")).unwrap(),
        std::path::Path::new("/nowhere"),
        "the link itself moves; its target is not followed"
    );
}

#[test]
fn a_missing_source_is_reported_as_missing() {
    let dir = tempfile::tempdir().unwrap();
    let error = durio_platform::current()
        .rename_exclusive(&dir.path().join("gone"), &dir.path().join("b"))
        .expect_err("nothing to rename");
    assert_eq!(error.kind(), io::ErrorKind::NotFound, "{error}");
}

#[test]
fn a_path_that_cannot_be_moved_to_the_trash_is_reported_as_a_failure() {
    let missing = tempfile::tempdir()
        .unwrap()
        .path()
        .join("never-created.txt");
    let error = durio_platform::current()
        .move_to_trash(&missing)
        .expect_err("a missing file is not trashed");
    assert!(error.to_string().contains("/usr/bin/trash"), "{error}");
}
