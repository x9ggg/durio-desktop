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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_group_with_no_running_member_reads_as_collected() {
        assert_eq!(
            collection_of(GroupStop::Collected { forced: true }),
            ProcessCollection::Collected { forced: true }
        );
        assert_eq!(
            collection_of(GroupStop::Lingering(vec![7, 8])),
            ProcessCollection::Pending {
                running: vec![7, 8],
                detail: "强制终止后仍有 2 个成员在运行".into(),
            }
        );
        let unconfirmed = GroupStop::Unconfirmed {
            kind: std::io::ErrorKind::PermissionDenied,
            detail: "无法查看进程组成员".into(),
        };
        assert_eq!(
            collection_of(unconfirmed),
            ProcessCollection::Pending {
                running: vec![],
                detail: "无法查看进程组成员".into(),
            }
        );
    }
}
