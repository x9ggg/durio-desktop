use std::io;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;

use core_foundation::base::TCFType;
use core_foundation::url::{CFURL, CFURLRef};

use crate::{
    AccessFailure, DirectoryIdentity, ExitCause, GroupSignal, Identified, Platform,
    ProcessIdentity, RunningProcess, SystemLocation, Terminal, UnixPeer, VolumeSpace,
};

#[link(name = "CoreServices", kind = "framework")]
unsafe extern "C" {
    fn CSBackupSetItemExcluded(item: CFURLRef, exclude: u8, exclude_by_path: u8) -> i32;
    fn CSBackupIsItemExcluded(item: CFURLRef, exclude_by_path: *mut u8) -> u8;
}

pub(crate) fn is_excluded_from_backup(path: &Path) -> io::Result<bool> {
    backup_exclusion_status(path).map(|(excluded, _)| excluded)
}

fn backup_exclusion_status(path: &Path) -> io::Result<(bool, bool)> {
    let url = path_cfurl(path)?;
    let mut by_path: u8 = 0;
    // SAFETY: `url` 是有效 CFURLRef，`by_path` 是可写局部变量。
    let excluded = unsafe { CSBackupIsItemExcluded(url.as_concrete_TypeRef(), &mut by_path) };
    Ok((excluded != 0, by_path != 0))
}

fn path_cfurl(path: &Path) -> io::Result<CFURL> {
    let metadata = std::fs::symlink_metadata(path)?;
    CFURL::from_path(path, metadata.is_dir()).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("无法为路径构造 CFURL：{}", path.display()),
        )
    })
}

pub(crate) struct MacOs;

pub(crate) fn product_version() -> io::Result<String> {
    let output = std::process::Command::new("/usr/bin/sw_vers")
        .env_clear()
        .arg("-productVersion")
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other(format!("sw_vers：{}", output.status)));
    }
    String::from_utf8(output.stdout)
        .map(|version| version.trim().to_owned())
        .map_err(io::Error::other)
}

impl Platform for MacOs {
    fn node_executable(&self, sidecars: &Path) -> PathBuf {
        sidecars.join("node").join("bin").join("node")
    }

    fn create_private_dir(&self, dir: &Path) -> io::Result<()> {
        std::fs::create_dir_all(dir)?;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
    }

    fn exclude_from_backup(&self, path: &Path) -> io::Result<()> {
        let url = path_cfurl(path)?;
        // SAFETY: `url` 是刚构造的有效 CFURLRef；exclude=1（排除）、exclude_by_path=0（写项目级元数据，
        // 无需 root 权限且随目录移动保留）。
        let status = unsafe { CSBackupSetItemExcluded(url.as_concrete_TypeRef(), 1, 0) };
        if status == 0 {
            Ok(())
        } else {
            Err(io::Error::other(format!(
                "CSBackupSetItemExcluded 失败（OSStatus {status}）：{}",
                path.display()
            )))
        }
    }

    fn own_process_group(&self, command: &mut tokio::process::Command) {
        command.process_group(0);
    }

    fn own_session(
        &self,
        command: &mut tokio::process::Command,
        controlling_terminal: bool,
        pass: std::os::fd::OwnedFd,
    ) {
        use std::os::fd::AsRawFd;
        let fd = pass.as_raw_fd();
        // SAFETY: 闭包在 fork 之后、exec 之前运行，只调用异步信号安全的系统调用，不分配内存。
        // `pass` 随闭包一起由 Command 持有，直到 spawn 之后 Command 被丢弃。
        unsafe {
            command.pre_exec(move || {
                let _ = &pass;
                enter_session(controlling_terminal, fd)
            });
        }
    }

    fn open_terminal(&self, rows: u16, cols: u16) -> io::Result<Terminal> {
        use std::os::fd::{FromRawFd, OwnedFd};
        let mut size = window_size(rows, cols);
        let (mut controller, mut device) = (-1, -1);
        let mut name = [0 as libc::c_char; 128];
        // SAFETY: 出参都是有效的局部变量；`name` 足够 openpty 写入设备名（macOS 上不超过 128 字节）。
        let opened = unsafe {
            libc::openpty(
                &mut controller,
                &mut device,
                name.as_mut_ptr(),
                std::ptr::null_mut(),
                &mut size,
            )
        };
        syscall(opened)?;
        // SAFETY: openpty 成功时两个描述符都是刚打开、只归这里所有的。
        let (controller, device) = unsafe {
            (
                OwnedFd::from_raw_fd(controller),
                OwnedFd::from_raw_fd(device),
            )
        };
        for fd in [&controller, &device] {
            close_on_exec(fd)?;
        }
        // SAFETY: openpty 写入的是以 NUL 结尾的设备名。
        let path = unsafe { std::ffi::CStr::from_ptr(name.as_ptr()) };
        Ok(Terminal {
            controller,
            device,
            path: PathBuf::from(path.to_string_lossy().into_owned()),
        })
    }

    fn resize_terminal(
        &self,
        controller: std::os::fd::BorrowedFd<'_>,
        rows: u16,
        cols: u16,
    ) -> io::Result<()> {
        use std::os::fd::AsRawFd;
        let size = window_size(rows, cols);
        // SAFETY: 描述符在借用期间有效，`size` 是有效的 winsize。
        syscall(unsafe { libc::ioctl(controller.as_raw_fd(), libc::TIOCSWINSZ, &size) })
    }

    fn signal_process_group(&self, leader: u32, signal: GroupSignal) -> io::Result<bool> {
        let signal = posix_signal(signal);
        match killpg(leader, signal)? {
            Some(errno) => signal_error(errno),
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

    fn running_process(&self, pid: u32) -> io::Result<Option<RunningProcess>> {
        Ok(bsd_info(pid, false)?.map(process_from_bsd))
    }

    fn exited_member(&self, pid: u32, group: u32) -> io::Result<Option<ProcessIdentity>> {
        Ok(bsd_info(pid, true)?
            .filter(|info| info.pbi_status == libc::SZOMB && info.pbi_pgid == group)
            .map(|info| process_from_bsd(info).identity))
    }

    fn process_group_members(&self, group: u32) -> io::Result<Vec<u32>> {
        let group =
            u32::try_from(libc::pid_t::try_from(group).map_err(|_| io::ErrorKind::InvalidInput)?)
                .expect("非负 pid_t 可放进 u32");
        list_pids(PROC_PGRP_ONLY, group)
    }

    fn session_members(&self, session: u32) -> io::Result<Vec<u32>> {
        let session = libc::pid_t::try_from(session).map_err(|_| io::ErrorKind::InvalidInput)?;
        let mut running = Vec::new();
        for pid in list_pids(PROC_ALL_PIDS, 0)? {
            // SAFETY: getsid 只读取内核状态；进程已不在时返回 -1。
            if unsafe { libc::getsid(pid as libc::pid_t) } == session
                && self.running_process(pid)?.is_some()
            {
                running.push(pid);
            }
        }
        Ok(running)
    }

    fn listening_sockets(&self, pid: u32) -> io::Result<Vec<std::net::SocketAddr>> {
        let pid = libc::c_int::try_from(pid).map_err(|_| io::ErrorKind::InvalidInput)?;
        let mut listening = Vec::new();
        for fd in list_fds(pid)? {
            if fd.proc_fdtype == libc::PROX_FDTYPE_SOCKET as u32
                && let Some(address) = listening_address(pid, fd.proc_fd)?
            {
                listening.push(address);
            }
        }
        Ok(listening)
    }

    fn signal_process(&self, pid: u32, signal: GroupSignal) -> io::Result<bool> {
        let pid = libc::pid_t::try_from(pid).map_err(|_| io::ErrorKind::InvalidInput)?;
        let signal = posix_signal(signal);
        // SAFETY: kill 只发信号。
        if unsafe { libc::kill(pid, signal) } == 0 {
            return Ok(true);
        }
        signal_error(io::Error::last_os_error())
    }

    fn child_exited(&self, pid: u32) -> io::Result<bool> {
        let info = wait_unreaped(pid, libc::WNOHANG)?;
        Ok(is_exited_siginfo(&info))
    }

    fn wait_child_exited(&self, pid: u32) -> io::Result<()> {
        if self.child_exited(pid)? {
            return Ok(());
        }
        wait_proc_exit_kqueue(pid)?;
        // NOTE_EXIT 触发后子进程可能仍在完成退出收尾；确认 waitid 见到真实退出再返回，保证调用方立即观测到 child_exited == true。
        while !self.child_exited(pid)? {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        Ok(())
    }

    fn user_home(&self) -> io::Result<PathBuf> {
        account_field(|entry| entry.pw_dir, "主目录")
    }

    fn login_shell(&self) -> io::Result<PathBuf> {
        account_field(|entry| entry.pw_shell, "登录 shell")
    }

    fn user_id(&self) -> u32 {
        // SAFETY: getuid 总会成功，没有前提。
        unsafe { libc::getuid() }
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

    fn directory_identity(
        &self,
        dir: &Path,
        metadata: &std::fs::Metadata,
    ) -> io::Result<Identified> {
        use std::os::macos::fs::MetadataExt;
        // 设备号只用来确认三次读取落在同一个已挂载的卷上（同一时刻，已挂载的卷各有不同的设备号）；
        // 它不进入身份。创建时间也不进入：只改时间（touch -t）就会把它回拨。
        let dev = metadata.st_dev() as libc::dev_t;
        let volume = statfs(dir)?;
        // SAFETY: fsid_t 是只含 [i32; 2] 的 repr(C) 结构（libc 未公开字段）；第一个值是卷的设备号。
        let [volume_dev, _] =
            unsafe { std::mem::transmute::<libc::fsid_t, [i32; 2]>(volume.f_fsid) };
        same_volume(volume_dev, dev)?;
        let file_system = c_text(&volume.f_fstypename);
        if !STABLE_OBJECT_IDS.contains(&file_system.as_str()) {
            return Ok(Identified::Unidentifiable { file_system });
        }
        let (root_dev, uuid) = volume_uuid(&volume.f_mntonname)?;
        same_volume(root_dev, dev)?;
        if uuid == [0; 16] {
            return Ok(Identified::Unidentifiable { file_system });
        }
        Ok(Identified::Directory(DirectoryIdentity {
            volume: uuid,
            object: metadata.st_ino(),
        }))
    }

    fn open_externally(&self, path: &Path, reveal: bool) -> io::Result<()> {
        let mut open = std::process::Command::new("/usr/bin/open");
        if reveal {
            open.arg("-R");
        }
        let status = open
            .arg(path)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()?;
        if status.success() {
            Ok(())
        } else {
            Err(io::Error::other(format!("/usr/bin/open 以 {status} 结束")))
        }
    }

    fn rename_exclusive(&self, from: &Path, to: &Path) -> io::Result<()> {
        use std::os::unix::ffi::OsStrExt;
        let from = std::ffi::CString::new(from.as_os_str().as_bytes())?;
        let to = std::ffi::CString::new(to.as_os_str().as_bytes())?;
        // SAFETY: 两个参数都是 NUL 结尾的字符串；RENAME_EXCL 让目标已存在时以 EEXIST 失败而不替换。
        if unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) } == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    fn move_to_trash(&self, path: &Path) -> io::Result<()> {
        let output = std::process::Command::new("/usr/bin/trash")
            .arg(path)
            .stdin(std::process::Stdio::null())
            .output()?;
        if output.status.success() {
            return Ok(());
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(io::Error::other(format!(
            "/usr/bin/trash 以 {} 结束：{}",
            output.status,
            stderr.trim()
        )))
    }

    fn volume_space(&self, path: &Path) -> io::Result<VolumeSpace> {
        volume_space(path)
    }

    fn unix_peer_identity(&self, fd: std::os::fd::BorrowedFd<'_>) -> io::Result<UnixPeer> {
        unix_peer_identity(fd)
    }

    fn boot_id(&self) -> io::Result<String> {
        boot_id()
    }
}

pub(crate) fn unix_peer_identity(fd: std::os::fd::BorrowedFd<'_>) -> io::Result<UnixPeer> {
    use std::os::fd::AsRawFd;
    let raw = fd.as_raw_fd();
    let mut pid: libc::pid_t = 0;
    let mut len = std::mem::size_of::<libc::pid_t>() as libc::socklen_t;
    // SAFETY: `raw` 是调用方借用的有效 socket fd，`pid` 与 `len` 为合法栈上出参。
    let rc = unsafe {
        libc::getsockopt(
            raw,
            libc::SOL_LOCAL,
            libc::LOCAL_PEERPID,
            (&raw mut pid).cast(),
            &mut len,
        )
    };
    if rc != 0 {
        return Err(io::Error::last_os_error());
    }
    if len as usize != std::mem::size_of::<libc::pid_t>() || pid <= 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("LOCAL_PEERPID 返回无效进程号：{pid}"),
        ));
    }
    let mut uid: libc::uid_t = 0;
    let mut gid: libc::gid_t = 0;
    // SAFETY: `raw` 是有效 Unix domain socket fd，`uid`/`gid` 为合法栈上出参。
    if unsafe { libc::getpeereid(raw, &mut uid, &mut gid) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(UnixPeer {
        pid: pid as u32,
        uid,
        gid,
    })
}

pub(crate) fn boot_id() -> io::Result<String> {
    let mut buf = [0u8; 128];
    let mut len = buf.len();
    // SAFETY: 静态 NUL 结尾 sysctl 名称，`buf` 与 `len` 有效且只写入不超长字节。
    let rc = unsafe {
        libc::sysctlbyname(
            c"kern.bootsessionuuid".as_ptr(),
            buf.as_mut_ptr().cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    if rc != 0 {
        return Err(io::Error::last_os_error());
    }
    let slice = &buf[..len.min(buf.len())];
    let trimmed = slice
        .iter()
        .position(|&b| b == 0)
        .map_or(slice, |nul| &slice[..nul]);
    let text = String::from_utf8(trimmed.to_vec())
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "kern.bootsessionuuid 返回空标识",
        ));
    }
    Ok(trimmed.to_owned())
}

pub(crate) fn volume_space(path: &Path) -> io::Result<VolumeSpace> {
    let target = existing_ancestor(path)?;
    let stat = statfs(target)?;
    Ok(volume_space_from_statfs(&stat))
}

fn existing_ancestor(path: &Path) -> io::Result<&Path> {
    if path.as_os_str().is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "查询卷空间的路径为空",
        ));
    }
    let mut current = Some(path);
    while let Some(candidate) = current {
        match std::fs::symlink_metadata(candidate) {
            Ok(_) => return Ok(candidate),
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                current = candidate.parent().filter(|p| !p.as_os_str().is_empty());
            }
            Err(err) => return Err(err),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::NotFound,
        format!("找不到可用于查询卷空间的上级目录：{}", path.display()),
    ))
}

fn volume_space_from_statfs(volume: &libc::statfs) -> VolumeSpace {
    // SAFETY: fsid_t 是只含 [i32; 2] 的 repr(C) 结构（macOS libc 未公开字段）。
    let [fsid0, fsid1] = unsafe { std::mem::transmute::<libc::fsid_t, [i32; 2]>(volume.f_fsid) };
    let block_size = u64::from(volume.f_bsize);
    VolumeSpace {
        volume_id: format!("{:08x}:{:08x}", fsid0 as u32, fsid1 as u32),
        mount_point: c_text(&volume.f_mntonname),
        available_bytes: volume.f_bavail.saturating_mul(block_size),
        total_bytes: volume.f_blocks.saturating_mul(block_size),
    }
}

/// 对象编号由卷格式保证持久、且不会交给后来的另一个对象的卷格式（`statfs` 的 `f_fstypename`）。
/// APFS：编号取自卷超级块的 `apfs_next_obj_id`（「下一个将分配给文件系统对象的标识」，
/// Apple File System Reference 2020-06-22）。HFS+：目录编号（CNID）按 `nextCatalogID` 递增分配，
/// 只有 32 位编号用尽回绕后才会复用（TN1150）。exFAT、FAT 的编号由目录项位置合成，删除后在
/// 同一位置新建会拿到同一个编号（票 49 review-2 实测 FAT），网络卷取决于服务器，都不在其中。
const STABLE_OBJECT_IDS: [&str; 2] = ["apfs", "hfs"];

fn statfs(path: &Path) -> io::Result<libc::statfs> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(path.as_os_str().as_bytes())?;
    let mut out = std::mem::MaybeUninit::<libc::statfs>::uninit();
    // SAFETY: path 是 NUL 结尾的字符串；返回 0 时 statfs 已写满 out。
    if unsafe { libc::statfs(path.as_ptr(), out.as_mut_ptr()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: 见上。
    Ok(unsafe { out.assume_init() })
}

/// 两次读取得到的设备号不同：读取之间卷被卸载或换成了另一个。
fn same_volume(seen: libc::dev_t, expected: libc::dev_t) -> io::Result<()> {
    if seen == expected {
        Ok(())
    } else {
        Err(io::Error::other("读取目录所在的卷时，卷发生了变化"))
    }
}

/// 定长 C 字符数组中 NUL 之前的文本。
fn c_text(chars: &[libc::c_char]) -> String {
    let bytes: Vec<u8> = chars
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as u8)
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// `include_exited` 对应内核的 findzomb：arg 非零才包含尚未回收的退出进程（票 59 本机受控实验）。
fn bsd_info(pid: u32, include_exited: bool) -> io::Result<Option<libc::proc_bsdinfo>> {
    let pid = libc::c_int::try_from(pid).map_err(|_| io::ErrorKind::InvalidInput)?;
    // SAFETY: proc_bsdinfo 是纯数据结构，全零是合法值。
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
    // SAFETY: 缓冲区是一个 proc_bsdinfo，大小如实给出。
    let filled = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTBSDINFO,
            u64::from(include_exited),
            (&raw mut info).cast(),
            size,
        )
    };
    if filled == size {
        return Ok(Some(info));
    }
    if filled != 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "进程信息长度不符",
        ));
    }
    match io::Error::last_os_error() {
        e if e.raw_os_error() == Some(libc::ESRCH) => Ok(None),
        e => Err(e),
    }
}

/// 正在运行与已退出成员共用同一处身份、组号映射。
fn process_from_bsd(info: libc::proc_bsdinfo) -> RunningProcess {
    RunningProcess {
        identity: ProcessIdentity {
            pid: info.pbi_pid,
            started_micros: info.pbi_start_tvsec * 1_000_000 + info.pbi_start_tvusec,
        },
        group: info.pbi_pgid,
    }
}

/// waitid 被信号打断后仍继续等同一个子进程；其他错误保留给调用方。
fn retry_interrupted(mut wait: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    loop {
        match wait() {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            other => return other,
        }
    }
}

/// libproc 按 `kind`／`arg` 列出的进程（含尚未回收的已退出进程）。
fn list_pids(kind: u32, arg: u32) -> io::Result<Vec<u32>> {
    let mut capacity = 64;
    loop {
        let mut pids: Vec<libc::pid_t> = vec![0; capacity];
        let bytes = (capacity * std::mem::size_of::<libc::pid_t>()) as libc::c_int;
        // SAFETY: 缓冲区有 `bytes` 字节；proc_listpids 返回写入的字节数，失败为 -1。
        let filled = unsafe { libc::proc_listpids(kind, arg, pids.as_mut_ptr().cast(), bytes) };
        if filled < 0 {
            return Err(io::Error::last_os_error());
        }
        if filled < bytes {
            pids.truncate(filled as usize / std::mem::size_of::<libc::pid_t>());
            // PROC_ALL_PIDS 也可能列出内核 PID 0；它不能作为普通进程身份进入 getsid/kill 等接口。
            return Ok(pids
                .into_iter()
                .filter(|pid| *pid > 0)
                .map(|pid| pid as u32)
                .collect());
        }
        // 写满了：可能还有，放大后重新列出。
        capacity *= 4;
    }
}

/// 进程打开的描述符。进程已不存在时为空。
fn list_fds(pid: libc::c_int) -> io::Result<Vec<libc::proc_fdinfo>> {
    let mut capacity = 64;
    loop {
        // SAFETY: proc_fdinfo 是纯数据结构，全零是合法值。
        let mut fds: Vec<libc::proc_fdinfo> = vec![unsafe { std::mem::zeroed() }; capacity];
        let bytes = capacity as libc::c_int * libc::PROC_PIDLISTFD_SIZE;
        // SAFETY: 先清 errno（失败时它才可信）；缓冲区有 `bytes` 字节，返回写入的字节数，失败为 0 并置 errno。
        let filled = unsafe {
            *libc::__error() = 0;
            libc::proc_pidinfo(
                pid,
                libc::PROC_PIDLISTFDS,
                0,
                fds.as_mut_ptr().cast(),
                bytes,
            )
        };
        if filled <= 0 {
            // 没有置 errno 的 0：进程没有任何描述符（僵尸与已回收的进程置 ESRCH）。
            return match io::Error::last_os_error() {
                e if matches!(e.raw_os_error(), Some(0 | libc::ESRCH)) => Ok(Vec::new()),
                e => Err(e),
            };
        }
        if filled < bytes {
            fds.truncate((filled / libc::PROC_PIDLISTFD_SIZE) as usize);
            return Ok(fds);
        }
        // 写满了：可能还有，放大后重新列出。
        capacity *= 4;
    }
}

/// `struct socket_fdinfo`（<sys/proc_info.h>）的大小与用到的字段偏移。libc crate 没有这个结构；数值由 C 编译
/// 取得（票 65 交付 `experiments/socket-fdinfo-offsets.*`），内核按大小如实填写，大小不符时不解读。
mod socket_fdinfo {
    pub const SIZE: usize = 792;
    /// `psi.soi_kind`
    pub const KIND: usize = 256;
    /// `psi.soi_proto.pri_tcp.tcpsi_ini.insi_lport`：int，低 16 位是网络字节序的端口。
    pub const LOCAL_PORT: usize = 268;
    /// `insi_vflag`
    pub const VFLAG: usize = 288;
    /// `insi_laddr.ina_6`
    pub const LOCAL_V6: usize = 312;
    /// `insi_laddr.ina_46.i46a_addr4`
    pub const LOCAL_V4: usize = 324;
    /// `psi.soi_proto.pri_tcp.tcpsi_state`
    pub const TCP_STATE: usize = 344;
    pub const PROC_PIDFDSOCKETINFO: libc::c_int = 3;
    pub const SOCKINFO_TCP: i32 = 2;
    pub const TSI_S_LISTEN: i32 = 1;
    pub const INI_IPV6: u8 = 2;
}

/// 描述符 `fd` 是处于监听状态的 TCP socket 时为它的本地地址。描述符或进程刚好不在了也算不是。
fn listening_address(pid: libc::c_int, fd: i32) -> io::Result<Option<std::net::SocketAddr>> {
    use socket_fdinfo::*;
    let mut info = [0u8; SIZE];
    // SAFETY: 缓冲区有 SIZE 字节，大小如实给出。
    let filled = unsafe {
        libc::proc_pidfdinfo(
            pid,
            fd,
            PROC_PIDFDSOCKETINFO,
            info.as_mut_ptr().cast(),
            SIZE as libc::c_int,
        )
    };
    if filled != SIZE as libc::c_int {
        return match io::Error::last_os_error() {
            e if matches!(e.raw_os_error(), Some(libc::ESRCH | libc::EBADF)) => Ok(None),
            e => Err(e),
        };
    }
    let int = |at: usize| i32::from_ne_bytes(info[at..at + 4].try_into().expect("4 字节"));
    if int(KIND) != SOCKINFO_TCP || int(TCP_STATE) != TSI_S_LISTEN {
        return Ok(None);
    }
    let port = u16::from_be(int(LOCAL_PORT) as u16);
    let ip: std::net::IpAddr = if info[VFLAG] & INI_IPV6 != 0 {
        <[u8; 16]>::try_from(&info[LOCAL_V6..LOCAL_V6 + 16])
            .expect("16 字节")
            .into()
    } else {
        <[u8; 4]>::try_from(&info[LOCAL_V4..LOCAL_V4 + 4])
            .expect("4 字节")
            .into()
    };
    Ok(Some((ip, port).into()))
}

/// [`Platform::own_session`] 交给子进程的描述符号。
const PASSED_FD: i32 = 3;

/// 子进程在 exec 之前：开新会话，需要时把标准输出（伪终端从设备）设为控制终端，把 `fd` 交到描述符 3。
/// 只在 fork 出的子进程里运行，只调用异步信号安全的系统调用。
///
/// # Safety
/// 只能在 fork 之后、exec 之前的子进程里调用。
unsafe fn enter_session(controlling_terminal: bool, fd: i32) -> io::Result<()> {
    // SAFETY: 见函数说明；三步都只是系统调用。
    unsafe {
        syscall(libc::setsid())
            .and_then(|()| syscall(take_terminal(controlling_terminal)))
            .and_then(|()| syscall(pass_fd(fd)))
    }
}

/// 需要时把标准输出（伪终端从设备）设为本会话的控制终端；不需要时什么都不做（返回 0）。
///
/// # Safety
/// 只能在 fork 之后、exec 之前的子进程里调用。
unsafe fn take_terminal(controlling_terminal: bool) -> i32 {
    if !controlling_terminal {
        return 0;
    }
    // SAFETY: 见函数说明。
    unsafe { libc::ioctl(1, libc::TIOCSCTTY as _, 0) }
}

/// 把 `fd` 交到描述符 3：dup2 到同一个号上不清除 close-on-exec，要另外清除。
///
/// # Safety
/// 只能在 fork 之后、exec 之前的子进程里调用。
unsafe fn pass_fd(fd: i32) -> i32 {
    // SAFETY: 见函数说明。
    unsafe {
        if fd == PASSED_FD {
            return libc::fcntl(fd, libc::F_SETFD, 0);
        }
        libc::dup2(fd, PASSED_FD)
    }
}

/// 系统调用的返回值：负数为失败（原因在 errno）。
fn syscall(result: i32) -> io::Result<()> {
    if result < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn window_size(rows: u16, cols: u16) -> libc::winsize {
    libc::winsize {
        ws_row: rows,
        ws_col: cols,
        ws_xpixel: 0,
        ws_ypixel: 0,
    }
}

fn close_on_exec(fd: &std::os::fd::OwnedFd) -> io::Result<()> {
    use std::os::fd::AsRawFd;
    // SAFETY: 描述符有效。
    syscall(unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) })
}

/// `getattrlist` 按请求的属性依次写回：总长度、卷根的设备号（`ATTR_CMN_DEVID`）、卷 UUID。
#[repr(C, packed(4))]
struct VolumeAttributes {
    length: u32,
    dev: libc::dev_t,
    uuid: [u8; 16],
}

/// `mount`（`statfs` 给出的挂载点，即卷根）处的设备号与卷 UUID。卷属性只能在卷根上读取。
fn volume_uuid(mount: &[libc::c_char]) -> io::Result<(libc::dev_t, [u8; 16])> {
    let mut request = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: libc::ATTR_CMN_DEVID,
        volattr: libc::ATTR_VOL_INFO | libc::ATTR_VOL_UUID,
        dirattr: 0,
        fileattr: 0,
        forkattr: 0,
    };
    let mut out = VolumeAttributes {
        length: 0,
        dev: 0,
        uuid: [0; 16],
    };
    // SAFETY: mount 是 statfs 填写的 NUL 结尾路径；out 的布局与所请求属性的返回格式一致
    // （4 字节对齐依次排列），大小如实传入；没有 UUID 的卷不写这一段，保持全零。
    let rc = unsafe {
        libc::getattrlist(
            mount.as_ptr(),
            (&raw mut request).cast(),
            (&raw mut out).cast(),
            std::mem::size_of::<VolumeAttributes>(),
            0,
        )
    };
    if rc != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok((out.dev, out.uuid))
}

/// 当前用户账户记录（`getpwuid_r`）里由 `pick` 取出的路径字段（`what` 为字段名）。
fn account_field(pick: fn(&libc::passwd) -> *mut libc::c_char, what: &str) -> io::Result<PathBuf> {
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
        let field = (!found.is_null()).then(|| pick(&entry).cast_const());
        // 字段指针指向仍然存活的 buf。
        account_path(field, what)
    }
}

/// 账户记录里的路径字段（`what` 为字段名）；记录不存在（None）或没有该字段（空指针）时是错误。
///
/// # Safety
/// `field` 为 None、空指针，或指向仍然存活的 NUL 结尾字符串。
unsafe fn account_path(field: Option<*const libc::c_char>, what: &str) -> io::Result<PathBuf> {
    use std::ffi::{CStr, OsStr};
    use std::os::unix::ffi::OsStrExt;
    let Some(field) = field.filter(|field| !field.is_null()) else {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("账户记录中没有当前用户的{what}"),
        ));
    };
    // SAFETY: 调用方保证非空的 field 指向存活的 NUL 结尾字符串。
    let bytes = unsafe { CStr::from_ptr(field) }.to_bytes();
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

/// 仅在 `waitid` 报告真实退出（`CLD_EXITED`／`CLD_KILLED`／`CLD_DUMPED`）时为 true；
/// macOS XNU 上 `waitid(WEXITED | WNOWAIT)` 在子进程收到 `SIGSTOP` 时也会返回 `CLD_STOPPED`，绝不误判为已退出（票 174）。
fn is_exited_siginfo(info: &libc::siginfo_t) -> bool {
    // SAFETY: waitid 成功时 si_pid 已写入（或保持清零）。
    let pid = unsafe { info.si_pid() };
    pid != 0
        && matches!(
            info.si_code,
            libc::CLD_EXITED | libc::CLD_KILLED | libc::CLD_DUMPED
        )
}

/// 经 macOS `kqueue(EVFILT_PROC, NOTE_EXIT)` 阻塞等待 `pid` 真正退出，不回收僵尸且对 `SIGSTOP`／`SIGCONT` 完全免疫（票 174）。
fn wait_proc_exit_kqueue(pid: u32) -> io::Result<()> {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    // SAFETY: kqueue() 无前置条件，返回新文件描述符或 -1。
    let raw = unsafe { libc::kqueue() };
    if raw < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: raw 是刚创建的合法 kqueue fd，由 OwnedFd 独占并在函数返回时关闭。
    let kq = unsafe { OwnedFd::from_raw_fd(raw) };
    let change = libc::kevent {
        ident: pid as usize,
        filter: libc::EVFILT_PROC,
        flags: libc::EV_ADD | libc::EV_ONESHOT,
        fflags: libc::NOTE_EXIT,
        data: 0,
        udata: std::ptr::null_mut(),
    };
    let mut out: libc::kevent = unsafe { std::mem::zeroed() };
    let mut events = 0;
    let registered = retry_interrupted(|| {
        // SAFETY: kq 有效，`change` 与 `out` 是栈上合法结构体。
        let rc = unsafe { libc::kevent(kq.as_raw_fd(), &change, 1, &mut out, 1, std::ptr::null()) };
        if rc < 0 {
            Err(io::Error::last_os_error())
        } else {
            events = rc;
            Ok(())
        }
    });
    match registered {
        Ok(()) if events > 0 => {
            if (out.flags & libc::EV_ERROR) != 0 {
                let err = io::Error::from_raw_os_error(out.data as i32);
                if err.raw_os_error() == Some(libc::ESRCH) {
                    return Ok(());
                }
                return Err(err);
            }
            Ok(())
        }
        Ok(()) => Ok(()),
        Err(e) if e.raw_os_error() == Some(libc::ESRCH) => Ok(()),
        Err(e) => Err(e),
    }
}

/// waitid(P_PID) 只观察、不回收（WNOWAIT）子进程的退出；`flags` 可加 WNOHANG。
fn wait_unreaped(pid: u32, flags: libc::c_int) -> io::Result<libc::siginfo_t> {
    let id = libc::id_t::try_from(pid).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    // SAFETY: siginfo_t 是纯数据结构，全零是合法值。
    let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
    // SAFETY: info 是可写的 siginfo_t；WNOWAIT 不回收子进程。
    let rc = unsafe {
        libc::waitid(
            libc::P_PID,
            id,
            &raw mut info,
            libc::WEXITED | libc::WNOWAIT | flags,
        )
    };
    if rc != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(info)
}

/// libproc 的 `PROC_PGRP_ONLY`：按进程组列出进程（含尚未回收的已退出进程）。
const PROC_PGRP_ONLY: u32 = 2;
/// libproc 的 `PROC_ALL_PIDS`：列出全部进程。
const PROC_ALL_PIDS: u32 = 1;

/// 只有 ESRCH 证明信号目标已不存在；权限与其他失败保持原错误。
fn signal_error(error: io::Error) -> io::Result<bool> {
    if error.raw_os_error() == Some(libc::ESRCH) {
        Ok(false)
    } else {
        Err(error)
    }
}

/// 成功返回 `Ok(None)`，系统调用失败返回 `Ok(Some(errno))`；pid 越界返回 `Err`。
fn posix_signal(signal: GroupSignal) -> libc::c_int {
    match signal {
        GroupSignal::Terminate => libc::SIGTERM,
        GroupSignal::Kill => libc::SIGKILL,
        GroupSignal::Suspend => libc::SIGSTOP,
        GroupSignal::Resume => libc::SIGCONT,
    }
}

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
    fn a_signal_error_proves_absence_only_for_esrch() {
        assert!(
            !signal_error(io::Error::from_raw_os_error(libc::ESRCH)).unwrap(),
            "ESRCH is absence, never successful signal delivery"
        );
        for errno in [libc::EPERM, libc::EINVAL, libc::EIO] {
            assert_eq!(
                signal_error(io::Error::from_raw_os_error(errno))
                    .unwrap_err()
                    .raw_os_error(),
                Some(errno),
                "other signal failures retain their errno"
            );
        }
        let error = signal_error(io::Error::other("signal failed without errno")).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::Other);
        assert_eq!(error.to_string(), "signal failed without errno");
    }

    #[test]
    fn bsd_identity_keeps_pid_group_and_the_full_microsecond_start() {
        // SAFETY: 测试数据的全零 proc_bsdinfo 合法，只赋值这里消费的原生字段。
        let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
        info.pbi_pid = 43;
        info.pbi_pgid = 42;
        info.pbi_start_tvsec = 7;
        info.pbi_start_tvusec = 23;
        assert_eq!(
            process_from_bsd(info),
            RunningProcess {
                identity: ProcessIdentity {
                    pid: 43,
                    started_micros: 7_000_023
                },
                group: 42,
            }
        );
    }

    #[test]
    fn an_interrupted_wait_retries_but_other_errors_do_not() {
        use std::collections::VecDeque;
        let mut steps = VecDeque::from([
            Err(io::ErrorKind::Interrupted),
            Err(io::ErrorKind::Interrupted),
            Ok(()),
        ]);
        retry_interrupted(|| {
            steps
                .pop_front()
                .expect("no extra retry")
                .map_err(io::Error::from)
        })
        .unwrap();
        assert!(steps.is_empty(), "wait through both interruptions");

        let mut denied = Some(io::Error::from(io::ErrorKind::PermissionDenied));
        let error =
            retry_interrupted(|| Err(denied.take().expect("do not retry permission errors")))
                .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    }

    #[test]
    fn a_missing_account_field_is_an_error_and_a_present_one_is_that_path() {
        // SAFETY: None、空指针与 NUL 结尾的字面量都满足 account_path 的前提。
        let no_record = unsafe { account_path(None, "主目录") };
        let missing = unsafe { account_path(Some(std::ptr::null()), "登录 shell") };
        let present = unsafe { account_path(Some(c"/Users/someone".as_ptr()), "主目录") };

        assert_eq!(
            no_record.map_err(|e| e.to_string()),
            Err("账户记录中没有当前用户的主目录".to_owned())
        );
        assert_eq!(
            missing.map_err(|e| (e.kind(), e.to_string())),
            Err((
                io::ErrorKind::NotFound,
                "账户记录中没有当前用户的登录 shell".to_owned()
            ))
        );
        assert_eq!(present.unwrap(), Path::new("/Users/someone"));
    }

    #[test]
    fn exclude_from_backup_marks_directory_and_file_and_csbackup_verifies_it() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir
            .path()
            .join("providers.noindex")
            .join("pi-sdk")
            .join("ws-1");
        std::fs::create_dir_all(&nested).unwrap();
        let child = nested.join("state.json");
        std::fs::write(&child, "{}").unwrap();
        let standalone = dir.path().join("standalone.json");
        std::fs::write(&standalone, "{}").unwrap();

        assert_eq!(
            backup_exclusion_status(&nested).unwrap(),
            (false, false),
            "fresh directory is not excluded before calling exclude_from_backup"
        );
        MacOs.exclude_from_backup(&nested).unwrap();
        assert_eq!(
            backup_exclusion_status(&nested).unwrap(),
            (true, false),
            "CSBackupIsItemExcluded must report item-level exclusion (excludeByPath = false)"
        );
        assert!(
            is_excluded_from_backup(&child).unwrap(),
            "children inside an excluded directory inherit Time Machine exclusion"
        );
        // 再次调用保持幂等。
        MacOs.exclude_from_backup(&nested).unwrap();
        assert!(is_excluded_from_backup(&nested).unwrap());

        // 对独立文件同样生效。
        assert_eq!(
            backup_exclusion_status(&standalone).unwrap(),
            (false, false)
        );
        MacOs.exclude_from_backup(&standalone).unwrap();
        assert_eq!(backup_exclusion_status(&standalone).unwrap(), (true, false));

        // 不存在的路径不能静默成功。
        let missing = dir.path().join("does-not-exist");
        let err = MacOs.exclude_from_backup(&missing).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn volume_space_reports_consistent_volume_id_and_falls_back_to_existing_ancestor() {
        use crate::VolumeSpaceProbe;

        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("a").join("b");
        std::fs::create_dir_all(&nested).unwrap();

        let root_space = MacOs.volume_space(dir.path()).unwrap();
        let nested_space = MacOs.volume_space(&nested).unwrap();
        let missing_child = MacOs
            .volume_space(&nested.join("not-yet-created").join("file.db"))
            .unwrap();

        assert_eq!(root_space.volume_id, nested_space.volume_id);
        assert_eq!(root_space.volume_id, missing_child.volume_id);
        assert_eq!(root_space.mount_point, missing_child.mount_point);
        assert!(!root_space.mount_point.is_empty());
        assert!(root_space.total_bytes > 0);
        assert!(root_space.available_bytes <= root_space.total_bytes);

        let err = MacOs.volume_space(Path::new("")).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);

        // Closure probe allows deterministic per-volume overrides in tests.
        let override_probe = |path: &Path| {
            Ok(VolumeSpace {
                volume_id: format!("mock:{}", path.display()),
                mount_point: "/Volumes/Mock".into(),
                available_bytes: 128 * 1024 * 1024,
                total_bytes: 1024 * 1024 * 1024,
            })
        };
        let mocked = override_probe.volume_space(dir.path()).unwrap();
        assert_eq!(mocked.available_bytes, 128 * 1024 * 1024);
        assert_eq!(mocked.mount_point, "/Volumes/Mock");
    }

    #[test]
    fn unix_peer_identity_reports_connected_pid_and_uid_and_boot_id_is_stable() {
        use std::os::fd::AsFd;
        use std::os::unix::net::{UnixListener, UnixStream};

        let dir = tempfile::tempdir().unwrap();
        let sock = dir.path().join("peer.sock");
        let listener = UnixListener::bind(&sock).unwrap();
        let client = UnixStream::connect(&sock).unwrap();
        let (server, _) = listener.accept().unwrap();

        let expected_pid = std::process::id();
        let expected_uid = crate::effective_user_id();
        let server_sees = MacOs.unix_peer_identity(server.as_fd()).unwrap();
        let client_sees = MacOs.unix_peer_identity(client.as_fd()).unwrap();

        assert_eq!(server_sees.pid, expected_pid);
        assert_eq!(server_sees.uid, expected_uid);
        assert_eq!(client_sees.pid, expected_pid);
        assert_eq!(client_sees.uid, expected_uid);

        let b1 = MacOs.boot_id().unwrap();
        let b2 = crate::boot_id().unwrap();
        assert!(!b1.is_empty());
        assert_eq!(b1, b2, "kern.bootsessionuuid must stay stable across calls");
    }

    #[test]
    fn validate_unix_socket_path_checks_raw_utf8_bytes_strictly_under_104_including_nul() {
        // 102 ASCII bytes + NUL = 103 < 104 -> allowed.
        let ok_102 = PathBuf::from(format!("/{}", "a".repeat(101)));
        assert_eq!(ok_102.as_os_str().len(), 102);
        crate::validate_unix_socket_path(&ok_102).unwrap();

        // 103 ASCII bytes + NUL = 104 -> rejected (must be strictly < 104 including NUL).
        let bad_103 = PathBuf::from(format!("/{}", "a".repeat(102)));
        assert_eq!(bad_103.as_os_str().len(), 103);
        let err = crate::validate_unix_socket_path(&bad_103).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
        assert!(err.to_string().contains("104"));

        // Multibyte CJK HOME: 35 Chinese chars = 105 bytes (> 103) even though char count is 35!
        let multibyte = PathBuf::from(format!(
            "/Users/{}/jobs/0123456789abcdef.sock",
            "中文目录测试".repeat(5)
        ));
        assert!(multibyte.to_string_lossy().chars().count() < 104);
        assert!(multibyte.as_os_str().as_encoded_bytes().len() + 1 >= 104);
        let err = crate::validate_unix_socket_path(&multibyte).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);

        // Empty path rejected.
        assert_eq!(
            crate::validate_unix_socket_path(Path::new(""))
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidInput
        );
    }
}
