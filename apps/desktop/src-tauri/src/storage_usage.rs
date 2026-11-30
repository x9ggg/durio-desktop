//! 项目与应用数据区全局存储占用统计（票 149；规格 141 §2.5）。
//!
//! 统计核心库估算字节与行数、独占 vs 共享 Blob 字节（经只读 WAL 快照，不写 WAL 也不长时间持锁），
//! 以及 `providers.noindex/`、`index.noindex/`、`copies/`、`blobs/`、`backups/`、`replaced/` 的磁盘字节；
//! 遍历目录绝不跟随符号链接，无法读取的目录如实记入 `warnings` 而不中断统计。

use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;

use durio_protocol::app::{GlobalStorageBreakdown, ProjectStorageBreakdown, StorageUsage};

use crate::data_area::AppDataArea;
use crate::snapshot_restore::replaced_dir;
use crate::store::CoreStore;

const CORE_SUFFIXES: [&str; 4] = ["", "-wal", "-shm", "-journal"];

/// 统计指定项目与全局应用数据区的存储占用。
pub fn measure(
    store: &Mutex<CoreStore>,
    area: &AppDataArea,
    project_id: &str,
) -> Result<StorageUsage, String> {
    let snapshot = CoreStore::lock(store)?
        .cleanup_snapshot()
        .map_err(|e| format!("无法打开存储占用只读快照：{e}"))?;
    let core = snapshot
        .project_storage(project_id)
        .map_err(|e| format!("读取项目核心库占用失败：{e}"))?
        .ok_or_else(|| format!("找不到项目 {project_id}"))?;
    drop(snapshot);

    let mut warnings = Vec::new();
    let (providers_bytes, index_bytes, copies_bytes) =
        project_derived_bytes(area, &core.all_workspace_ids, &mut warnings);

    let core_db_bytes = core_db_files_bytes(area, &mut warnings);
    let blobs_bytes = dir_bytes_no_follow(&area.blob_dir(), &mut warnings);
    let global_providers_bytes = dir_bytes_no_follow(&area.providers_dir(), &mut warnings);
    let backups_dir = area.backups_dir();
    let backups_bytes = dir_bytes_no_follow(&backups_dir, &mut warnings);
    let backups_count = count_entries_no_follow(&backups_dir, &mut warnings);
    let replaced = replaced_dir(area);
    let replaced_bytes = dir_bytes_no_follow(&replaced, &mut warnings);
    let replaced_count = count_entries_no_follow(&replaced, &mut warnings);
    let total_bytes = dir_bytes_no_follow(area.root(), &mut warnings);
    let warnings = dedup_warnings(warnings);

    Ok(StorageUsage {
        project: ProjectStorageBreakdown {
            project_id: core.project.id,
            project_name: core.project.name,
            core_db_estimated_bytes: core.core_db_estimated_bytes,
            row_counts: core.row_counts,
            exclusive_blob_bytes: core.blobs.exclusive_bytes,
            exclusive_blob_count: core.blobs.exclusive_count,
            shared_blob_bytes: core.blobs.shared_bytes,
            shared_blob_count: core.blobs.shared_count,
            providers_bytes,
            index_bytes,
            copies_bytes,
        },
        global: GlobalStorageBreakdown {
            data_area: area.root().display().to_string(),
            core_db_bytes,
            blobs_bytes,
            providers_bytes: global_providers_bytes,
            backups_bytes,
            backups_count,
            replaced_bytes,
            replaced_count,
            total_bytes,
        },
        warnings,
    })
}

/// 统计指定项目全部 Workspace（含已软移除）的派生目录字节占用。
fn project_derived_bytes(
    area: &AppDataArea,
    workspace_ids: &[String],
    warnings: &mut Vec<String>,
) -> (u64, u64, u64) {
    let providers_root = area.providers_dir();
    let index_root = area.index_dir();
    let copies_root = area.copies_dir();
    let mut providers_bytes = 0u64;
    let mut index_bytes = 0u64;
    let mut copies_bytes = 0u64;

    for ws_id in workspace_ids {
        let (dirs, dir_warnings) = area.workspace_derived_dirs(ws_id);
        warnings.extend(dir_warnings);
        for dir in dirs {
            let bytes = dir_bytes_no_follow(&dir, warnings);
            if dir.starts_with(&providers_root) {
                providers_bytes = providers_bytes.saturating_add(bytes);
            } else if dir.starts_with(&index_root) {
                index_bytes = index_bytes.saturating_add(bytes);
            } else if dir.starts_with(&copies_root) {
                copies_bytes = copies_bytes.saturating_add(bytes);
            }
        }
    }
    (providers_bytes, index_bytes, copies_bytes)
}

fn core_db_files_bytes(area: &AppDataArea, warnings: &mut Vec<String>) -> u64 {
    let core = area.core_db();
    let mut total = 0u64;
    for suffix in CORE_SUFFIXES {
        let path = std::path::PathBuf::from(format!("{}{suffix}", core.display()));
        match std::fs::symlink_metadata(&path) {
            Ok(meta) if !meta.file_type().is_symlink() && meta.is_file() => {
                total = total.saturating_add(meta.len());
            }
            Ok(_) => {}
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => warnings.push(format!("无法读取 {}：{err}", path.display())),
        }
    }
    total
}

/// 递归计算文件或目录占用的字节数，绝不跟随任何符号链接；读取失败记入 `warnings`。
pub(crate) fn dir_bytes_no_follow(path: &Path, warnings: &mut Vec<String>) -> u64 {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return 0,
        Err(err) => {
            warnings.push(format!("无法读取 {}：{err}", path.display()));
            return 0;
        }
    };
    if meta.file_type().is_symlink() {
        return 0;
    }
    if meta.is_file() {
        return meta.len();
    }
    if !meta.is_dir() {
        return 0;
    }
    let mut total = 0u64;
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => continue,
            Err(err) => {
                warnings.push(format!("无法读取 {}：{err}", dir.display()));
                continue;
            }
        };
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(err) => {
                    warnings.push(format!("无法读取 {} 中的条目：{err}", dir.display()));
                    continue;
                }
            };
            let entry_path = entry.path();
            let entry_meta = match std::fs::symlink_metadata(&entry_path) {
                Ok(meta) => meta,
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => continue,
                Err(err) => {
                    warnings.push(format!("无法读取 {}：{err}", entry_path.display()));
                    continue;
                }
            };
            if entry_meta.file_type().is_symlink() {
                continue;
            }
            if entry_meta.is_dir() {
                stack.push(entry_path);
            } else if entry_meta.is_file() {
                total = total.saturating_add(entry_meta.len());
            }
        }
    }
    total
}

fn count_entries_no_follow(dir: &Path, warnings: &mut Vec<String>) -> u64 {
    match std::fs::symlink_metadata(dir) {
        Ok(meta) if !meta.file_type().is_symlink() && meta.is_dir() => {}
        Ok(_) => return 0,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return 0,
        Err(err) => {
            warnings.push(format!("无法读取 {}：{err}", dir.display()));
            return 0;
        }
    }
    match std::fs::read_dir(dir) {
        Ok(entries) => {
            let mut count = 0u64;
            for entry in entries {
                match entry {
                    Ok(_) => count += 1,
                    Err(err) => {
                        warnings.push(format!("无法读取 {} 中的条目：{err}", dir.display()));
                    }
                }
            }
            count
        }
        Err(err) => {
            warnings.push(format!("无法读取 {}：{err}", dir.display()));
            0
        }
    }
}

/// 按首次出现顺序去重统计／预演告警，避免同一不可读路径在项目分解与全局遍历中重复上报。
pub(crate) fn dedup_warnings(warnings: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::with_capacity(warnings.len());
    warnings
        .into_iter()
        .filter(|w| seen.insert(w.clone()))
        .collect()
}
