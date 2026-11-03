use std::io;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;

use crate::{AccessFailure, DirectoryIdentity, ExitCause, GroupSignal, Platform, SystemLocation};

pub(crate) struct MacOs;

impl Platform for MacOs {
    fn node_executable(&self, sidecars: &Path) -> PathBuf {
        sidecars.join("node").join("bin").join("node")
    }

    fn create_private_dir(&self, dir: &Path) -> io::Result<()> {
        std::fs::create_dir_all(dir)?;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
    }

    fn own_process_group(&self, command: &mut tokio::process::Command) {
        command.process_group(0);
    }

    fn signal_process_group(&self, leader: u32, signal: GroupSignal) -> io::Result<bool> {
        let signal = match signal {
            GroupSignal::Terminate => libc::SIGTERM,
            GroupSignal::Kill => libc::SIGKILL,
        };
        match killpg(leader, signal)? {
            Some(errno) if errno.raw_os_error() == Some(libc::ESRCH) => Ok(false),
            Some(errno) => Err(errno),
            None => Ok(true),
        }
    }

    fn process_group_alive(&self, leader: u32) -> io::Result<bool> {
        // 只有 ESRCH 证明组已消失。EPERM 只说明调用者不能向它发信号（权限或沙箱策略），
        // 组里可能仍有存活成员，所以和其他错误一样原样交给调用方。
        match killpg(leader, 0)? {
            None => Ok(true),
            Some(errno) if errno.raw_os_error() == Some(libc::ESRCH) => Ok(false),
            Some(errno) => Err(errno),
        }
    }

    fn exit_cause(&self, status: ExitStatus) -> ExitCause {
        match (status.code(), status.signal()) {
            (Some(code), _) => ExitCause::Code(code),
            // 已结束的子进程要么有退出码要么有终止信号。
            (None, signal) => ExitCause::Signal(signal.unwrap_or_default()),
        }
    }

    fn user_home(&self) -> io::Result<PathBuf> {
        // SAFETY: passwd 结构由 getpwuid_r 填写，其中的字符串指针指向我们提供且仍存活的 buf；
        // 没有找到记录时 found 为空，不读取 entry。
        unsafe {
            let mut entry: libc::passwd = std::mem::zeroed();
            let mut found: *mut libc::passwd = std::ptr::null_mut();
            let mut buf = vec![0 as libc::c_char; 16 * 1024];
            let rc = libc::getpwuid_r(
                libc::getuid(),
                &mut entry,
                buf.as_mut_ptr(),
                buf.len(),
                &mut found,
            );
            if rc != 0 {
                return Err(io::Error::from_raw_os_error(rc));
            }
            let dir = if found.is_null() {
                std::ptr::null()
            } else {
                entry.pw_dir
            };
            home_directory(dir)
        }
    }

    fn credential_store(&self, home: &Path) -> PathBuf {
        home.join("Library").join("Keychains")
    }

    fn system_location(&self, real: &Path) -> Option<SystemLocation> {
        if ROOT_VOLUME.iter().any(|root| real == Path::new(root)) {
            return Some(SystemLocation::RootVolume);
        }
        let in_system_tree = SYSTEM_TREES.iter().any(|tree| real.starts_with(tree))
            && !real.starts_with("/usr/local");
        let is_system_dir = SYSTEM_DIRS.iter().any(|dir| real == Path::new(dir));
        (in_system_tree || is_system_dir).then_some(SystemLocation::SystemDirectory)
    }

    fn access_failure(&self, error: &io::Error) -> AccessFailure {
        match error.raw_os_error() {
            Some(libc::ENOENT | libc::ENOTDIR) => AccessFailure::Missing,
            // 隐私与安全性（TCC）拒绝时，读取返回 EPERM（票 30 实测）。
            Some(libc::EPERM) => AccessFailure::PolicyDenied,
            Some(libc::EACCES) => AccessFailure::PermissionDenied,
            _ => AccessFailure::Other,
        }
    }

    fn directory_identity(&self, metadata: &std::fs::Metadata) -> DirectoryIdentity {
        use std::os::macos::fs::MetadataExt;
        // 不含设备号：外接卷每次挂载得到的设备号可能不同，同一个目录不能因此变成「另一个」。
        DirectoryIdentity {
            inode: metadata.st_ino(),
            born_ns: metadata
                .st_birthtime()
                .saturating_mul(1_000_000_000)
                .saturating_add(metadata.st_birthtime_nsec()),
        }
    }
}

/// 账户记录里的主目录字段；记录不存在（指针为空）或没有该字段时是错误。
///
/// # Safety
/// `dir` 为空，或指向仍然存活的 NUL 结尾字符串。
unsafe fn home_directory(dir: *const libc::c_char) -> io::Result<PathBuf> {
    use std::ffi::{CStr, OsStr};
    use std::os::unix::ffi::OsStrExt;
    if dir.is_null() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "账户记录中没有当前用户的主目录",
        ));
    }
    // SAFETY: 调用方保证非空的 dir 指向存活的 NUL 结尾字符串。
    let bytes = unsafe { CStr::from_ptr(dir) }.to_bytes();
    Ok(PathBuf::from(OsStr::from_bytes(bytes)))
}

/// 启动卷的根；`/System/Volumes/Data` 是数据卷的根，经 firmlink 与 `/` 下的用户数据是同一处。
const ROOT_VOLUME: [&str; 2] = ["/", "/System/Volumes/Data"];

/// 只属于系统的目录树：其中任何位置都不是项目目录（`/usr/local` 除外）。经数据卷路径
/// （`/System/Volumes/Data/...`）指向的位置也落在 `/System` 下，同样拒绝，不能借它绕过主目录规则。
const SYSTEM_TREES: [&str; 7] = [
    "/System",
    "/Library",
    "/bin",
    "/sbin",
    "/usr",
    "/dev",
    "/private/etc",
];

/// 系统目录本身；其中的具体项目目录（如 `/Applications/MAMP/htdocs`、`/private/tmp/app`）仍可打开。
const SYSTEM_DIRS: [&str; 10] = [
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
];

/// 成功返回 `Ok(None)`，系统调用失败返回 `Ok(Some(errno))`；pid 越界返回 `Err`。
fn killpg(leader: u32, signal: libc::c_int) -> io::Result<Option<io::Error>> {
    let pgid =
        libc::pid_t::try_from(leader).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    // SAFETY: killpg 只读取两个整数参数，没有内存安全前提。
    if unsafe { libc::killpg(pgid, signal) } == 0 {
        Ok(None)
    } else {
        Ok(Some(io::Error::last_os_error()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_home_field_is_an_error_and_a_present_one_is_that_path() {
        // SAFETY: 空指针与 NUL 结尾的字面量都满足 home_directory 的前提。
        let missing = unsafe { home_directory(std::ptr::null()) };
        let present = unsafe { home_directory(c"/Users/someone".as_ptr()) };

        assert_eq!(missing.map_err(|e| e.kind()), Err(io::ErrorKind::NotFound));
        assert_eq!(present.unwrap(), Path::new("/Users/someone"));
    }
}
