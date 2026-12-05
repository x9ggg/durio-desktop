//! 平台接缝（票 21「仓库与包边界」）。平台差异只允许出现在这里。已落地：① 路径与运行时定位、
//! ② 进程监督、③ 文件授权中 Workspace 根目录的系统位置、访问失败归类与目录对象身份（票 49）、
//! ④ 凭证库（票 69：登录钥匙串 generic password）。其余接缝等到有调用方时再加。

#[cfg(not(target_os = "macos"))]
compile_error!("durio 初版只支持 macOS");

use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;

mod group;
#[cfg(target_os = "macos")]
mod keychain;
#[cfg(target_os = "macos")]
mod macos;

pub use group::{
    GroupStop, Leader, StopPlan, SuspendedStopPolicy, confirm_owned_group, running_members,
    signal_verified_group, stop_group, stop_group_with_policy, stop_session,
    stop_session_with_policy,
};

pub trait Platform {
    /// ① 随包 Node 在 sidecar 目录（`scripts/fetch-sidecars.mjs` 的输出）中的可执行文件。
    fn node_executable(&self, sidecars: &Path) -> PathBuf;

    /// ① 创建目录（含上级）并限制为仅当前用户可访问，例如应用数据区 `run/`。
    fn create_private_dir(&self, dir: &Path) -> io::Result<()>;

    /// ① 将已存在的目录或文件排除出系统备份（macOS 上经 CoreServices `CSBackupSetItemExcluded`
    /// 写入项目级 Time Machine 排除标记，不依赖管理员权限；票 19 Q2、票 145）。
    fn exclude_from_backup(&self, path: &Path) -> io::Result<()>;

    /// ② 让子进程成为独立进程组的组长，之后可以整组收束。
    fn own_process_group(&self, command: &mut tokio::process::Command);

    /// ② 交互进程（票 64）：子进程开一个新会话（也就成为新进程组的组长，可以整组收束）；`controlling_terminal`
    /// 时把它的标准输出（须已是伪终端的从设备）设为该会话的控制终端。`pass` 在子进程里成为文件描述符 3，
    /// 其余描述符照常在 exec 时关闭。
    fn own_session(
        &self,
        command: &mut tokio::process::Command,
        controlling_terminal: bool,
        pass: std::os::fd::OwnedFd,
    );

    /// ② 新开一个伪终端，初始尺寸 `rows`×`cols`。
    fn open_terminal(&self, rows: u16, cols: u16) -> io::Result<Terminal>;

    /// ② 调整伪终端尺寸（经主设备）；前台进程组随之收到 SIGWINCH。
    fn resize_terminal(
        &self,
        controller: std::os::fd::BorrowedFd<'_>,
        rows: u16,
        cols: u16,
    ) -> io::Result<()>;

    /// ② 向以 `leader` 为组长的进程组发信号。组已不存在时返回 `Ok(false)`。
    fn signal_process_group(&self, leader: u32, signal: GroupSignal) -> io::Result<bool>;

    /// ② 进程组里是否还有成员。`Ok(false)` 只表示确认组已不存在；无权探测或探测失败返回
    /// `Err`，调用方不能把它当作已收束。
    fn process_group_alive(&self, leader: u32) -> io::Result<bool>;

    /// ② 子进程如何结束。
    fn exit_cause(&self, status: ExitStatus) -> ExitCause;

    /// ② 仍在运行的进程的身份与所在进程组。已退出（含尚未回收的僵尸）或不存在时为 `Ok(None)`；
    /// 无权查看等其他失败返回 `Err`，调用方不能把它当作已退出。
    fn running_process(&self, pid: u32) -> io::Result<Option<RunningProcess>>;

    /// ② 只在已核实 `pid` 是 `group` 中尚未回收的已退出成员时给出身份。消失、移组、仍在运行或没有
    /// 此项观测能力均不给证明；无法查看返回错误。不能用 [`Self::running_process`] 的 `None` 代替。
    fn exited_member(&self, _pid: u32, _group: u32) -> io::Result<Option<ProcessIdentity>> {
        Ok(None)
    }

    /// ② 进程组此刻的成员 pid，含已退出、尚未回收的成员。组不存在时为空。
    fn process_group_members(&self, group: u32) -> io::Result<Vec<u32>>;

    /// ② 会话 `session`（会话首进程的 pid）里此刻运行中的进程（已退出、尚未回收的不算）。会话不存在时为空。
    /// 交互 shell 的作业控制会把作业放进各自的进程组，但它们仍在同一会话里（票 64）。
    fn session_members(&self, session: u32) -> io::Result<Vec<u32>>;

    /// ② 进程 `pid` 此刻处于监听状态的 TCP socket 的本地地址（票 65：开发服务器的监听是否属于受管实例）。
    /// 进程已不存在时为空；无权查看等其他失败返回 `Err`。
    fn listening_sockets(&self, pid: u32) -> io::Result<Vec<std::net::SocketAddr>>;

    /// ② 向单个进程发信号。进程已不存在时返回 `Ok(false)`。
    fn signal_process(&self, pid: u32, signal: GroupSignal) -> io::Result<bool>;

    /// ② 子进程 `pid` 是否已退出。只观察、不回收：回收之前它的 pid（也是它所在组的组号）不会被复用。
    fn child_exited(&self, pid: u32) -> io::Result<bool>;

    /// ② 阻塞到子进程 `pid` 退出为止；同样只观察、不回收。在阻塞线程上调用。
    fn wait_child_exited(&self, pid: u32) -> io::Result<()>;

    /// ① 当前用户在账户记录中的主目录；不受 `HOME` 环境变量影响。
    fn user_home(&self) -> io::Result<PathBuf>;

    /// ① 当前用户在账户记录中的登录 shell；不受 `SHELL` 环境变量影响。
    fn login_shell(&self) -> io::Result<PathBuf>;

    /// ① 当前用户的数字 ID（工具按它命名的固定位置，如 pnpm 的锁目录）。
    fn user_id(&self) -> u32;

    /// ③ 用户凭证库所在的目录。
    fn credential_store(&self, home: &Path) -> PathBuf;

    /// ③ `real`（已解析链接的绝对路径）是不是根卷或系统目录；这些位置不能作为 Workspace 根目录。
    fn system_location(&self, real: &Path) -> Option<SystemLocation>;

    /// ③ 访问目录的错误属于哪种原因。
    fn access_failure(&self, error: &io::Error) -> AccessFailure;

    /// ③ `dir`（已解析链接的绝对路径）上目录对象的身份；`metadata` 是刚从 `dir` 读到的元数据。
    /// 所在卷给不出可靠身份时为 [`Identified::Unidentifiable`]。
    fn directory_identity(
        &self,
        dir: &Path,
        metadata: &std::fs::Metadata,
    ) -> io::Result<Identified>;

    /// ① 交给系统工具：用默认应用打开 `path`，或在访达（文件管理器）中显示它（`reveal`）。由用户发起，
    /// 以用户身份执行，不经执行隔离（票 22「入口与外部应用」、票 50 二进制信息卡）。
    fn open_externally(&self, path: &Path, reveal: bool) -> io::Result<()>;

    /// ③ 把 `from` 改名为 `to`（不跟随链接）；`to` 已存在时失败（`AlreadyExists`），不覆盖。
    /// 由用户在文件树中发起（票 22「用户文件操作」、票 52）。
    fn rename_exclusive(&self, from: &Path, to: &Path) -> io::Result<()>;

    /// ③ 把 `path`（不跟随链接）移到废纸篓，可在访达中恢复；不永久删除（票 22、票 52）。
    fn move_to_trash(&self, path: &Path) -> io::Result<()>;

    /// ① 读取 `path`（或最近存在的上级目录）所在卷的身份与可用空间（macOS `statfs`；票 171）。
    fn volume_space(&self, path: &Path) -> io::Result<VolumeSpace> {
        volume_space(path)
    }

    /// ② 读取已连接 Unix domain socket 对端的进程号与有效用户／组 ID（macOS `LOCAL_PEERPID` + `getpeereid`；票 176）。
    fn unix_peer_identity(&self, fd: std::os::fd::BorrowedFd<'_>) -> io::Result<UnixPeer> {
        unix_peer_identity(fd)
    }

    /// ① 读取当前操作系统本次启动的稳定开机会话标识（macOS `kern.bootsessionuuid`，不随 NTP 或休眠漂移；票 176）。
    fn boot_id(&self) -> io::Result<String> {
        boot_id()
    }
}

/// macOS `sockaddr_un.sun_path` 原始字节容量（含末尾 NUL 终止符；票 176）。
pub const UNIX_SUN_PATH_LIMIT: usize = 104;

/// Unix domain socket 对端进程与账户凭证（票 176）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnixPeer {
    pub pid: u32,
    pub uid: u32,
    pub gid: u32,
}

/// 核对 Unix domain socket 路径的原始字节长度（含末尾 NUL 终止符严格小于 [`UNIX_SUN_PATH_LIMIT`] 即 104 字节，
/// 覆盖多字节 UTF-8 与 `/var` → `/private/var` 展开，绝不截断误绑；票 176）。
pub fn validate_unix_socket_path(path: &Path) -> io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let bytes = path.as_os_str().as_bytes();
    if bytes.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Unix socket 路径不能为空",
        ));
    }
    if bytes.contains(&0) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Unix socket 路径包含非法 NUL 字节",
        ));
    }
    let with_nul = bytes.len().saturating_add(1);
    if with_nul >= UNIX_SUN_PATH_LIMIT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "Unix socket 路径原始字节长度含 NUL 为 {with_nul} 字节，达到或超过 macOS sun_path {UNIX_SUN_PATH_LIMIT} 字节上限，拒绝截断绑定：{}",
                path.display()
            ),
        ));
    }
    Ok(())
}

/// 所在卷的身份与可用容量快照（macOS `statfs`；票 171）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VolumeSpace {
    /// 稳定的卷标识（macOS `f_fsid` 十六进制）；同一已挂载卷上的路径归并至同一标识。
    pub volume_id: String,
    /// 卷挂载点路径（如 `/`、`/System/Volumes/Data`、`/Volumes/External`）。
    pub mount_point: String,
    /// 非特权用户当前可用字节数（`f_bavail * f_bsize`）。
    pub available_bytes: u64,
    /// 卷总容量字节数（`f_blocks * f_bsize`）。
    pub total_bytes: u64,
}

/// 卷空间探测接缝：生产走 [`SystemVolumeSpace`]（真实 macOS `statfs`），测试可注入闭包覆盖多卷空间（票 171）。
pub trait VolumeSpaceProbe: Send + Sync {
    fn volume_space(&self, path: &Path) -> io::Result<VolumeSpace>;
}

/// 生产默认探测实现：直接经 macOS `statfs` 查询真实卷空间。
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemVolumeSpace;

impl VolumeSpaceProbe for SystemVolumeSpace {
    fn volume_space(&self, path: &Path) -> io::Result<VolumeSpace> {
        volume_space(path)
    }
}

impl<F> VolumeSpaceProbe for F
where
    F: Fn(&Path) -> io::Result<VolumeSpace> + Send + Sync,
{
    fn volume_space(&self, path: &Path) -> io::Result<VolumeSpace> {
        self(path)
    }
}

/// 目录对象的身份：所在的卷与卷内的对象编号。目录改名、在卷内移动或只改时间等元数据时不变；
/// 路径上换成另一个目录，或同一挂载路径上换成另一个卷时不同（票 22、票 03）。
/// 只比较路径字符串不能区分「同一个目录」与「原路径上新建的目录」。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirectoryIdentity {
    /// 卷的 UUID：格式化时确定，跨卸载与重新挂载不变。设备号不行：每次挂载可能不同，
    /// 先后挂载的不同卷也可能拿到同一个。
    pub volume: [u8; 16],
    /// 卷内的对象编号。
    pub object: u64,
}

/// 读取目录对象身份的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Identified {
    Directory(DirectoryIdentity),
    /// 所在卷的格式不保证对象编号持久、且不会在对象删除后交给同一路径上的新目录（exFAT、FAT、
    /// 网络卷等），或卷没有 UUID：无法确认之后看到的是不是同一个目录。`file_system` 是卷格式名。
    Unidentifiable {
        file_system: String,
    },
}

/// 不能作为 Workspace 根目录的系统位置（票 22「用户主目录、根卷或系统目录」）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemLocation {
    /// 启动卷的根，含数据卷的另一条路径。
    RootVolume,
    /// 系统目录本身，或只属于系统的目录树中的位置。
    SystemDirectory,
}

/// 访问目录失败的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessFailure {
    /// 路径不存在：已移动、删除，或所在卷未挂载。
    Missing,
    /// 系统策略拒绝（macOS 为 EPERM：隐私与安全性未允许访问时就是这个结果，但仅凭它不能确认）。
    PolicyDenied,
    /// 文件权限不允许（EACCES），不是隐私与安全性的拒绝。
    PermissionDenied,
    /// 其他失败。
    Other,
}

/// ② 一个伪终端：主设备（宿主一侧读写）与从设备（交给进程作标准输入输出）及从设备的路径。
#[derive(Debug)]
pub struct Terminal {
    pub controller: std::os::fd::OwnedFd,
    pub device: std::os::fd::OwnedFd,
    pub path: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupSignal {
    /// 请求协作退出。
    Terminate,
    /// 强制终止。
    Kill,
    /// 挂起已声明且核实身份的进程组（POSIX SIGSTOP；保留资源与写入归属）。
    Suspend,
    /// 继续已挂起的进程组（POSIX SIGCONT）。
    Resume,
}

/// ② 一个进程实例：pid 会被复用，与启动时刻（微秒）一起才识别同一个进程。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessIdentity {
    pub pid: u32,
    pub started_micros: u64,
}

/// ② 一个仍在运行的进程：它的身份与此刻所在的进程组。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunningProcess {
    pub identity: ProcessIdentity,
    pub group: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitCause {
    Code(i32),
    Signal(i32),
}

#[cfg(target_os = "macos")]
pub fn current() -> impl Platform {
    macos::MacOs
}

#[cfg(target_os = "macos")]
pub fn macos_version() -> io::Result<String> {
    macos::product_version()
}

/// 核实 `path` 是否已标记为排除出 macOS Time Machine 备份（`CSBackupIsItemExcluded`）。
#[cfg(target_os = "macos")]
pub fn is_excluded_from_backup(path: &Path) -> io::Result<bool> {
    macos::is_excluded_from_backup(path)
}

/// 查询 `path`（或其最近存在的上级目录）所在卷的标识与可用字节数（macOS `statfs`；票 171）。
#[cfg(target_os = "macos")]
pub fn volume_space(path: &Path) -> io::Result<VolumeSpace> {
    macos::volume_space(path)
}

/// 查询已连接 Unix domain socket 对端的 PID、UID 与 GID（macOS `LOCAL_PEERPID` + `getpeereid`；票 176）。
#[cfg(target_os = "macos")]
pub fn unix_peer_identity(fd: std::os::fd::BorrowedFd<'_>) -> io::Result<UnixPeer> {
    macos::unix_peer_identity(fd)
}

/// 查询当前操作系统开机会话 UUID（macOS `kern.bootsessionuuid`；票 176）。
#[cfg(target_os = "macos")]
pub fn boot_id() -> io::Result<String> {
    macos::boot_id()
}

/// 当前进程的有效用户 ID（`geteuid`；票 176）。
#[cfg(target_os = "macos")]
pub fn effective_user_id() -> u32 {
    // SAFETY: geteuid 无前提、总是成功。
    unsafe { libc::geteuid() }
}

/// ④ 凭证库：按服务名与账户名（命名凭证引用）读写一项秘密（票 15、票 21）。只由宿主进程使用；
/// 秘密不经这里以外的路径落盘。
pub trait CredentialStore: Send + Sync {
    /// 读出秘密。
    fn read(&self, service: &str, account: &str) -> Result<String, CredentialFailure>;

    /// 新建或覆盖秘密。
    fn write(&self, service: &str, account: &str, secret: &str) -> Result<(), CredentialFailure>;
}

/// 读写凭证失败的原因；`code` 是系统给出的原始状态码（macOS 为 OSStatus），留作诊断。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialFailure {
    /// 凭证库里没有这一项。
    Missing,
    /// 访问被拒绝：用户取消授权对话框，或该项的访问控制不允许本应用。
    Denied { code: i32 },
    /// 凭证库不可用：不存在、只读、已锁定且不能弹出解锁，或系统服务不可用。
    Unavailable { code: i32 },
    /// 其他失败。
    Failed { code: i32 },
    /// 存着的内容不是 UTF-8 文本。
    NotText,
}

/// 当前用户的登录钥匙串（file-based，generic password；票 21、票 32 决议）。
#[cfg(target_os = "macos")]
pub fn login_keychain() -> impl CredentialStore {
    keychain::LoginKeychain
}
