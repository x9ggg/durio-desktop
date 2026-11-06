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

/// 组长进程组与其会话的收束合在一起：两者都已收束才算已收束（任一强制过即为强制）；否则以未收束的那一方为准。
pub fn combined(group: GroupStop, session: GroupStop) -> GroupStop {
    match (group, session) {
        (GroupStop::Collected { forced: a }, GroupStop::Collected { forced: b }) => {
            GroupStop::Collected { forced: a || b }
        }
        (GroupStop::Collected { .. }, unsettled) | (unsettled, _) => unsettled,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_and_its_session_read_as_collected_only_when_both_are() {
        let collected = |forced| GroupStop::Collected { forced };
        assert_eq!(
            combined(collected(false), collected(false)),
            collected(false)
        );
        assert_eq!(combined(collected(false), collected(true)), collected(true));
        assert_eq!(combined(collected(true), collected(false)), collected(true));
        assert_eq!(
            combined(collected(false), GroupStop::Lingering(vec![9])),
            GroupStop::Lingering(vec![9])
        );
        assert_eq!(
            combined(GroupStop::Lingering(vec![7]), collected(true)),
            GroupStop::Lingering(vec![7])
        );
    }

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
            forced: false,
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
