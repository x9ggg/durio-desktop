//! 平台接缝（票 21「仓库与包边界」）。平台差异只允许出现在这里。已落地：① 路径与运行时定位、
//! ② 进程监督、③ 文件授权中 Workspace 根目录的系统位置、访问失败归类与目录对象身份（票 49）。其余接缝等到有调用方时再加。

#[cfg(not(target_os = "macos"))]
compile_error!("durio 初版只支持 macOS");

use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;

#[cfg(target_os = "macos")]
mod macos;

pub trait Platform {
    /// ① 随包 Node 在 sidecar 目录（`scripts/fetch-sidecars.mjs` 的输出）中的可执行文件。
    fn node_executable(&self, sidecars: &Path) -> PathBuf;

    /// ① 创建目录（含上级）并限制为仅当前用户可访问，例如应用数据区 `run/`。
    fn create_private_dir(&self, dir: &Path) -> io::Result<()>;

    /// ② 让子进程成为独立进程组的组长，之后可以整组收束。
    fn own_process_group(&self, command: &mut tokio::process::Command);

    /// ② 向以 `leader` 为组长的进程组发信号。组已不存在时返回 `Ok(false)`。
    fn signal_process_group(&self, leader: u32, signal: GroupSignal) -> io::Result<bool>;

    /// ② 进程组里是否还有成员。`Ok(false)` 只表示确认组已不存在；无权探测或探测失败返回
    /// `Err`，调用方不能把它当作已收束。
    fn process_group_alive(&self, leader: u32) -> io::Result<bool>;

    /// ② 子进程如何结束。
    fn exit_cause(&self, status: ExitStatus) -> ExitCause;

    /// ① 当前用户在账户记录中的主目录；不受 `HOME` 环境变量影响。
    fn user_home(&self) -> io::Result<PathBuf>;

    /// ③ 用户凭证库所在的目录。
    fn credential_store(&self, home: &Path) -> PathBuf;

    /// ③ `real`（已解析链接的绝对路径）是不是根卷或系统目录；这些位置不能作为 Workspace 根目录。
    fn system_location(&self, real: &Path) -> Option<SystemLocation>;

    /// ③ 访问目录的错误属于哪种原因。
    fn access_failure(&self, error: &io::Error) -> AccessFailure;

    /// ③ `metadata` 所描述的目录对象的身份。
    fn directory_identity(&self, metadata: &std::fs::Metadata) -> DirectoryIdentity;
}

/// 目录对象的身份：目录改名或移动后不变；路径上换成另一个目录（哪怕同名、同路径）时不同。
/// 只比较路径字符串不能区分「同一个目录」与「原路径上新建的目录」（票 22、票 03）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirectoryIdentity {
    /// 文件系统内的对象编号。
    pub inode: u64,
    /// 对象的创建时间（自 Unix 纪元起的纳秒）；与编号一起，避免对象删除后编号被复用时误认。
    pub born_ns: i64,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupSignal {
    /// 请求协作退出。
    Terminate,
    /// 强制终止。
    Kill,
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
