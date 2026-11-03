//! 执行监督器的可测部分；进程入口见 `main.rs`。

use durio_platform::GroupStop;
use durio_protocol::supervisor::ProcessCollection;

pub mod seatbelt;

/// 进程组的收束结果 → 回报给宿主的形式（纯函数）。宿主自己核对控制通道断开后留下的进程组时也用它。
pub fn collection_of(stopped: GroupStop) -> ProcessCollection {
    match stopped {
        GroupStop::Collected { forced } => ProcessCollection::Collected { forced },
        GroupStop::Lingering(running) => ProcessCollection::Pending {
            detail: format!("强制终止后仍有 {} 个成员在运行", running.len()),
            running,
        },
        GroupStop::Unconfirmed { detail, .. } => ProcessCollection::Pending {
            running: Vec::new(),
            detail,
        },
    }
}
