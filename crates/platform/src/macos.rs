use std::io;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;

use crate::{ExitCause, GroupSignal, Platform};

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
}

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
