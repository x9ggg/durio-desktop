//! 平台接缝（票 21「仓库与包边界」）。平台差异只允许出现在这里；本票只落地两个接缝：
//! ① 路径与运行时定位、② 进程监督。其余接缝等到有调用方时再加。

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
