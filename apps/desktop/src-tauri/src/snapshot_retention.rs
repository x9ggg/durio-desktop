//! 迁移前快照保留（票 128、票 19 默认值）：维护作业只留时间最近的 3 份迁移前快照，更早的删除。
//! 快照恢复留在 `replaced/` 下的被替换库不在 `backups/` 里，不受影响。

use crate::data_area::AppDataArea;

/// 一次保留的结果，写进维护作业的宿主日志记录。
#[derive(Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotPrune {
    kept: u64,
    removed: Vec<String>,
    failed: Vec<String>,
}

/// 保留的份数。
const KEEP: usize = 3;

/// 按此刻 `backups/` 里的快照核对：保留时间最近的 3 份，删除其余。快照的认定与先后沿用快照恢复的
/// 列表（文件名里的 UUIDv7），所以删除之后恢复页列出的正是留下的那几份；`.partial` 失败材料不算快照。
pub fn prune(area: &AppDataArea) -> SnapshotPrune {
    let mut result = SnapshotPrune::default();
    let snapshots = match crate::snapshot_restore::options(area, crate::store::SCHEMA_VERSION) {
        Ok(listed) => listed.snapshots,
        Err(e) => {
            result.failed.push(e);
            return result;
        }
    };
    result.kept = snapshots.len().min(KEEP) as u64;
    // 列表从新到旧；删除按从旧到新记录。
    for snapshot in snapshots.into_iter().skip(KEEP).rev() {
        match std::fs::remove_file(&snapshot.path) {
            Ok(()) => result.removed.push(snapshot.name),
            Err(e) => result
                .failed
                .push(format!("无法删除 {}：{e}", snapshot.path)),
        }
    }
    result
}

#[cfg(test)]
mod tests;
