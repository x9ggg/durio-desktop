//! ① 账户主目录与 ③ Workspace 根目录的系统位置、访问失败归类（票 49）。

use std::io;
use std::path::{Path, PathBuf};

use durio_platform::{AccessFailure, Platform, SystemLocation};

fn location(path: &str) -> Option<SystemLocation> {
    durio_platform::current().system_location(Path::new(path))
}

#[test]
fn the_root_volume_and_the_data_volume_path_to_it_are_root_volumes() {
    for root in ["/", "/System/Volumes/Data"] {
        assert_eq!(location(root), Some(SystemLocation::RootVolume), "{root}");
    }
}

#[test]
fn system_directories_and_the_trees_only_the_system_owns_are_refused() {
    for system in [
        "/System",
        "/System/Library/CoreServices",
        "/System/Volumes/Data/Users/someone",
        "/Library",
        "/Library/Application Support",
        "/bin",
        "/sbin/launchd-helper",
        "/usr",
        "/usr/share/man",
        "/dev",
        "/private/etc",
        "/private/etc/apache2",
        "/Applications",
        "/Users",
        "/Volumes",
        "/private",
        "/private/var",
        "/private/tmp",
        "/private/var/folders",
        "/opt",
        "/cores",
        "/usr/local",
    ] {
        assert_eq!(
            location(system),
            Some(SystemLocation::SystemDirectory),
            "{system}"
        );
    }
}

#[test]
fn concrete_project_directories_inside_shared_locations_are_not_system_locations() {
    for project in [
        "/usr/local/src/app",
        "/Applications/MAMP/htdocs",
        "/Users/someone/code/app",
        "/Users/Shared/app",
        "/Volumes/USB",
        "/Volumes/USB/project",
        "/private/tmp/project",
        "/private/var/folders/2z/abc/T/project",
        "/opt/project",
        "/usrlocal",
        "/Systematic",
    ] {
        assert_eq!(location(project), None, "{project}");
    }
}

#[test]
fn access_failures_are_told_apart_by_the_os_error() {
    let platform = durio_platform::current();
    let cases = [
        (libc::ENOENT, AccessFailure::Missing),
        (libc::ENOTDIR, AccessFailure::Missing),
        (libc::EPERM, AccessFailure::PolicyDenied),
        (libc::EACCES, AccessFailure::PermissionDenied),
        (libc::EIO, AccessFailure::Other),
    ];
    for (errno, expected) in cases {
        let error = io::Error::from_raw_os_error(errno);
        assert_eq!(platform.access_failure(&error), expected, "{error}");
    }
    assert_eq!(
        platform.access_failure(&io::Error::other("no os error")),
        AccessFailure::Other
    );
}

#[test]
fn a_directory_the_file_mode_forbids_is_a_permission_failure_not_a_policy_denial() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let locked = dir.path().join("locked");
    std::fs::create_dir(&locked).unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();

    let error = std::fs::read_dir(&locked).unwrap_err();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o700)).unwrap();

    assert_eq!(
        durio_platform::current().access_failure(&error),
        AccessFailure::PermissionDenied,
        "{error}"
    );
}

#[test]
fn a_directory_that_is_gone_is_missing() {
    let dir = tempfile::tempdir().unwrap();

    let error = std::fs::read_dir(dir.path().join("moved-away")).unwrap_err();

    assert_eq!(
        durio_platform::current().access_failure(&error),
        AccessFailure::Missing
    );
}

/// `dir`（APFS 上的临时目录）处目录对象的身份。
fn identity(dir: &Path) -> durio_platform::DirectoryIdentity {
    let metadata = std::fs::metadata(dir).unwrap();
    match durio_platform::current().directory_identity(dir, &metadata) {
        Ok(durio_platform::Identified::Directory(identity)) => identity,
        other => panic!("expected an identity: {other:?}"),
    }
}

/// 以与本接缝无关的系统工具对照：`df` 给出挂载点，`diskutil` 给出该卷的 Volume UUID。
fn volume_uuid_reported_by_diskutil(dir: &Path) -> String {
    let df = std::process::Command::new("/bin/df")
        .arg("-P")
        .arg(dir)
        .output()
        .unwrap();
    let df = String::from_utf8(df.stdout).unwrap();
    let mount = df
        .lines()
        .nth(1)
        .unwrap()
        .split_whitespace()
        .last()
        .unwrap();
    let info = std::process::Command::new("/usr/sbin/diskutil")
        .args(["info", mount])
        .output()
        .unwrap();
    let info = String::from_utf8(info.stdout).unwrap();
    let line = info
        .lines()
        .find(|line| line.trim_start().starts_with("Volume UUID:"))
        .unwrap_or_else(|| panic!("no Volume UUID for {mount}: {info}"));
    line.split(':').nth(1).unwrap().trim().replace('-', "")
}

#[test]
fn a_directory_is_identified_by_its_volume_and_its_object_number() {
    use std::os::unix::fs::MetadataExt;
    let dir = tempfile::tempdir().unwrap();

    let found = identity(dir.path());

    let volume: String = found.volume.iter().map(|b| format!("{b:02X}")).collect();
    assert_eq!(volume, volume_uuid_reported_by_diskutil(dir.path()));
    assert_eq!(found.object, std::fs::metadata(dir.path()).unwrap().ino());
}

#[test]
fn a_directory_keeps_its_identity_when_only_its_times_change() {
    let base = tempfile::tempdir().unwrap();
    let path = base.path().join("project");
    std::fs::create_dir(&path).unwrap();
    let original = identity(&path);
    let born = std::fs::metadata(&path).unwrap().created().unwrap();

    let status = std::process::Command::new("/usr/bin/touch")
        .args(["-t", "202001010000"])
        .arg(&path)
        .status()
        .unwrap();
    assert!(status.success(), "touch: {status}");

    assert_ne!(
        std::fs::metadata(&path).unwrap().created().unwrap(),
        born,
        "macOS moved its creation time"
    );
    assert_eq!(identity(&path), original);
}

#[test]
fn a_directory_keeps_its_identity_when_moved_and_a_new_one_at_the_same_path_has_another() {
    let base = tempfile::tempdir().unwrap();
    let path = base.path().join("project");
    let moved = base.path().join("moved");
    std::fs::create_dir(&path).unwrap();
    let original = identity(&path);

    std::fs::rename(&path, &moved).unwrap();
    std::fs::create_dir(&path).unwrap();

    assert_eq!(identity(&moved), original, "moving keeps the directory");
    assert_ne!(
        identity(&path),
        original,
        "a new directory at the old path is another directory"
    );

    // 从备份恢复等方式会保留原目录的创建时间：创建时间相同，也仍是另一个目录。
    use std::os::macos::fs::FileTimesExt;
    let born = std::fs::metadata(&moved).unwrap().created().unwrap();
    std::fs::File::open(&path)
        .unwrap()
        .set_times(std::fs::FileTimes::new().set_created(born))
        .unwrap();
    assert_eq!(std::fs::metadata(&path).unwrap().created().unwrap(), born);
    assert_ne!(
        identity(&path),
        original,
        "same creation time, another directory"
    );
}

#[test]
fn the_credential_store_is_the_keychains_folder_of_that_home() {
    assert_eq!(
        durio_platform::current().credential_store(Path::new("/Users/someone")),
        Path::new("/Users/someone/Library/Keychains")
    );
}

/// 目录服务里当前用户的主目录，作为与本接缝无关的对照。
fn directory_services_home() -> PathBuf {
    let user = std::process::Command::new("/usr/bin/id")
        .arg("-un")
        .output()
        .unwrap();
    let user = String::from_utf8(user.stdout).unwrap();
    let record = std::process::Command::new("/usr/bin/dscl")
        .args([
            ".",
            "-read",
            &format!("/Users/{}", user.trim()),
            "NFSHomeDirectory",
        ])
        .output()
        .unwrap();
    let record = String::from_utf8(record.stdout).unwrap();
    let home = record
        .trim()
        .strip_prefix("NFSHomeDirectory:")
        .unwrap_or_else(|| panic!("unexpected dscl output {record:?}"));
    PathBuf::from(home.trim())
}

const CHILD_OUT: &str = "DURIO_TEST_USER_HOME_OUT";

#[test]
#[ignore = "由 the_account_home_is_used_even_when_home_points_elsewhere 以子进程运行"]
fn report_user_home_child() {
    let out = std::env::var(CHILD_OUT).expect("only run as a child process");
    let home = durio_platform::current().user_home().unwrap();
    std::fs::write(out, home.to_str().unwrap()).unwrap();
}

#[test]
fn the_account_home_is_used_even_when_home_points_elsewhere() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("home.txt");
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "report_user_home_child", "--ignored"])
        .env("HOME", dir.path())
        .env(CHILD_OUT, &out)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap();
    assert!(status.success(), "child: {status}");

    let reported = std::fs::read_to_string(&out).unwrap();

    assert_eq!(Path::new(&reported), directory_services_home());
}
