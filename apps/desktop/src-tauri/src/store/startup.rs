//! 启动时打开核心库（票 48；票 19 Q11／Q13、票 21 启动步骤 ②）。
//!
//! 顺序：只读检查既有库（上次未正常退出时先做完整性核对）→ 较新版本拒绝 → 需要升级时
//! `VACUUM INTO backups/` 保存迁移前快照并核对 → 在一个事务里完成全部迁移。
//! 任何一步失败都不改动原库：只读检查不写入，迁移失败整体回滚，快照文件从不覆盖已有文件。

use std::path::Path;
use std::time::Duration;

use durio_protocol::app::{
    IntegrityCheck, MigrationProgress, PreMigrationSnapshot, PreviousExit, SchemaChange,
    StorageStartupIssue, StoreStartup,
};
use rusqlite::{Connection, OpenFlags};
use sha2::{Digest, Sha256};

use crate::data_area::AppDataArea;
use crate::storage_gate::{
    StorageErrorKind, classify_io_error, classify_sqlite_error, classify_sqlite_error_on_conn,
    is_sqlite_io_or_busy,
};

/// 打开前读到的、需要保护的既有核心库（只读连接）。
struct Existing {
    conn: Connection,
    version: u32,
}

#[derive(Debug)]
enum ProtectError {
    Corrupt(String),
    DiskFull(String),
    Snapshot(String),
}

/// 成功时附带的结果总是 [`StoreStartup::Ready`]。
pub(super) fn open(
    area: &AppDataArea,
    migrations: &[&str],
    progress: &dyn Fn(MigrationProgress),
) -> Result<(Connection, StoreStartup), StoreStartup> {
    let path = area.core_db();
    let target = migrations.len() as u32;
    let (integrity, existing) = inspect(&path, area.previous_exit())?;
    let from = existing.as_ref().map_or(0, |e| e.version);
    if from > target {
        // 旧构建遇到新 schema：拒绝打开，不尝试降级（票 19 Q11）。
        return Err(StoreStartup::NewerSchema {
            integrity,
            found: from,
            supported: target,
        });
    }
    let snapshot = protect(existing.as_ref(), &area.backups_dir(), target, progress).map_err(
        |err| match err {
            ProtectError::Corrupt(finding) => StoreStartup::Damaged {
                findings: vec![finding],
            },
            ProtectError::DiskFull(detail) => StoreStartup::StorageUnavailable {
                kind: StorageStartupIssue::DiskFull,
                integrity: integrity.clone(),
                detail,
            },
            ProtectError::Snapshot(detail) => StoreStartup::SnapshotFailed {
                integrity: integrity.clone(),
                from,
                to: target,
                detail,
            },
        },
    )?;
    let created = existing.is_none();
    drop(existing);

    let mut conn = match open_writable(&path) {
        Ok(conn) => conn,
        Err((kind, e)) => match kind {
            StorageErrorKind::Corruption => {
                return Err(StoreStartup::Damaged {
                    findings: vec![e.to_string()],
                });
            }
            StorageErrorKind::DiskFull => {
                return Err(StoreStartup::StorageUnavailable {
                    kind: StorageStartupIssue::DiskFull,
                    integrity,
                    detail: format!(
                        "因磁盘空间不足无法以可写方式打开核心库 {}：{e}",
                        path.display()
                    ),
                });
            }
            StorageErrorKind::IoOther => {
                return Err(StoreStartup::WriteOpenFailed {
                    integrity,
                    from,
                    to: target,
                    detail: format!("无法以可写方式打开核心库 {}：{e}", path.display()),
                    snapshot,
                });
            }
        },
    };
    if let Err((failed_version, kind, e)) = migrate(&mut conn, from, migrations, progress) {
        return Err(match kind {
            StorageErrorKind::Corruption => StoreStartup::Damaged {
                findings: vec![e.to_string()],
            },
            StorageErrorKind::DiskFull => StoreStartup::StorageUnavailable {
                kind: StorageStartupIssue::DiskFull,
                integrity,
                detail: format!("因磁盘空间不足，升到 v{failed_version} 的迁移失败：{e}"),
            },
            StorageErrorKind::IoOther => StoreStartup::MigrationFailed {
                integrity,
                from,
                to: target,
                failed_version,
                detail: e.to_string(),
                snapshot,
            },
        });
    }
    let schema = schema_change(created, from, target, snapshot);
    Ok((conn, StoreStartup::Ready { integrity, schema }))
}

/// 既有库需要升级时先保存迁移前快照；新数据区与已是目标版本的库不需要。
fn protect(
    existing: Option<&Existing>,
    dir: &Path,
    target: u32,
    progress: &dyn Fn(MigrationProgress),
) -> Result<Option<PreMigrationSnapshot>, ProtectError> {
    match existing {
        Some(existing) if existing.version < target => {
            progress(MigrationProgress::Snapshot);
            save_snapshot(&existing.conn, dir, existing.version).map(Some)
        }
        _ => Ok(None),
    }
}

fn schema_change(
    created: bool,
    from: u32,
    to: u32,
    snapshot: Option<PreMigrationSnapshot>,
) -> SchemaChange {
    match snapshot {
        Some(snapshot) => SchemaChange::Upgraded { from, to, snapshot },
        None if created => SchemaChange::Created { version: to },
        None => SchemaChange::Current { version: to },
    }
}

/// 返回实际做过的完整性核对，以及需要保护的既有库；新数据区（没有文件，或是空库）没有既有库。
/// 只读打开，不会改动任何内容。
fn inspect(
    path: &Path,
    previous: &PreviousExit,
) -> Result<(IntegrityCheck, Option<Existing>), StoreStartup> {
    if !path.exists() {
        if let PreviousExit::CorruptHalt { marker } = previous {
            return Err(StoreStartup::Damaged {
                findings: vec![format!(
                    "上次运行期间检测到核心库损坏并停写（退出标记 {marker}），当前未找到 core.db，已阻止自动重建"
                )],
            });
        }
        return Ok((IntegrityCheck::NotRun, None));
    }
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| classify_open_error(path, &e))?;
    let integrity = match previous {
        PreviousExit::Clean => IntegrityCheck::NotRun,
        PreviousExit::Abnormal { .. } => {
            check_integrity(&conn)?;
            IntegrityCheck::Passed
        }
        PreviousExit::CorruptHalt { marker } => {
            check_integrity(&conn)?;
            return Err(StoreStartup::Damaged {
                findings: vec![format!(
                    "上次运行期间检测到核心库损坏并进入停写保护态（退出标记 {marker}），已阻止直接打开，请选择恢复或新建空库"
                )],
            });
        }
    };
    let classify_read_error =
        |e: rusqlite::Error| classify_inspect_read_error(&conn, path, &integrity, &e);
    let version: u32 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .map_err(classify_read_error)?;
    // 读取 sqlite_schema 的 sql 长度迫使 SQLite 解码 schema 页与溢出页，确保外部篡改页字节时即刻命中 SQLITE_CORRUPT。
    let objects: u32 = conn
        .query_row(
            "SELECT count(*) FROM sqlite_schema WHERE coalesce(length(sql), 0) >= 0",
            [],
            |r| r.get(0),
        )
        .map_err(classify_read_error)?;
    let existing = (version > 0 || objects > 0).then_some(Existing { conn, version });
    Ok((integrity, existing))
}

/// 在已打开的 SQLite 连接上执行 `PRAGMA quick_check`（唯一共享实现，供启动检查、主动核对与完整备份校验共用）。
pub(crate) fn run_quick_check_on(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    conn.prepare("PRAGMA quick_check")?
        .query_map([], |r| r.get(0))?
        .collect()
}

/// 只读打开指定路径核心库并执行 `PRAGMA quick_check`（票 152、票 19 Q13）：
/// 唯一一行 `"ok"` 为通过；若命中 `SQLITE_CORRUPT` / `SQLITE_NOTADB`，以损坏发现项返回 `Ok(findings)`，
/// 普通文件权限／无法打开等错误返回 `Err(String)`。
pub(crate) fn run_quick_check(path: &Path) -> Result<Vec<String>, String> {
    let conn = match Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY) {
        Ok(conn) => conn,
        Err(e) if super::CoreStore::is_corruption_error(&e) => return Ok(vec![e.to_string()]),
        Err(e) => return Err(format!("无法以只读方式打开核心库 {}：{e}", path.display())),
    };
    conn.busy_timeout(Duration::from_secs(5))
        .map_err(|e| format!("无法设置核心库核对超时：{e}"))?;
    match run_quick_check_on(&conn) {
        Ok(findings) if findings.is_empty() => Ok(vec!["PRAGMA quick_check 未返回任何结果".into()]),
        Ok(findings) => Ok(findings),
        Err(e) if super::CoreStore::is_corruption_error(&e) => Ok(vec![e.to_string()]),
        Err(e) => Err(format!("核心库完整性核对失败 {}：{e}", path.display())),
    }
}

/// `PRAGMA quick_check`：只有唯一一行 `ok` 才算通过；查询本身遭遇满盘或底层 I/O 错误时
/// 绝不误报为核心库损坏（票 171、P0-1）。
fn check_integrity(conn: &Connection) -> Result<(), StoreStartup> {
    let findings = match run_quick_check_on(conn) {
        Ok(findings) => findings,
        Err(err) => return Err(classify_quick_check_error(conn, &err)),
    };
    if findings == ["ok"] {
        Ok(())
    } else if findings.is_empty() {
        Err(StoreStartup::Damaged {
            findings: vec!["PRAGMA quick_check 未返回任何结果".into()],
        })
    } else {
        Err(StoreStartup::Damaged { findings })
    }
}

fn classify_open_error(path: &Path, err: &rusqlite::Error) -> StoreStartup {
    match classify_sqlite_error(err) {
        StorageErrorKind::Corruption => StoreStartup::Damaged {
            findings: vec![err.to_string()],
        },
        StorageErrorKind::DiskFull => StoreStartup::StorageUnavailable {
            kind: StorageStartupIssue::DiskFull,
            integrity: IntegrityCheck::NotRun,
            detail: format!("因磁盘空间不足无法打开核心库 {}：{err}", path.display()),
        },
        StorageErrorKind::IoOther if is_sqlite_io_or_busy(err) => {
            StoreStartup::StorageUnavailable {
                kind: StorageStartupIssue::IoError,
                integrity: IntegrityCheck::NotRun,
                detail: format!("打开核心库 {} 遭遇底层存储 I/O 错误：{err}", path.display()),
            }
        }
        StorageErrorKind::IoOther => StoreStartup::Unreadable {
            detail: format!("无法打开核心库 {}：{err}", path.display()),
        },
    }
}

fn classify_quick_check_error(conn: &Connection, err: &rusqlite::Error) -> StoreStartup {
    match classify_sqlite_error_on_conn(conn, err) {
        StorageErrorKind::Corruption => StoreStartup::Damaged {
            findings: vec![err.to_string()],
        },
        StorageErrorKind::DiskFull => StoreStartup::StorageUnavailable {
            kind: StorageStartupIssue::DiskFull,
            integrity: IntegrityCheck::NotRun,
            detail: format!("核心库完整性核对因磁盘空间不足未完成：{err}"),
        },
        StorageErrorKind::IoOther => StoreStartup::StorageUnavailable {
            kind: StorageStartupIssue::IoError,
            integrity: IntegrityCheck::NotRun,
            detail: format!("核心库完整性核对遭遇底层 I/O 错误（非结构损坏）：{err}"),
        },
    }
}

fn classify_inspect_read_error(
    conn: &Connection,
    path: &Path,
    integrity: &IntegrityCheck,
    err: &rusqlite::Error,
) -> StoreStartup {
    match classify_sqlite_error_on_conn(conn, err) {
        StorageErrorKind::Corruption => StoreStartup::Damaged {
            findings: vec![err.to_string()],
        },
        StorageErrorKind::DiskFull => StoreStartup::StorageUnavailable {
            kind: StorageStartupIssue::DiskFull,
            integrity: integrity.clone(),
            detail: format!("因磁盘空间不足无法读取核心库版本 {}：{err}", path.display()),
        },
        StorageErrorKind::IoOther if is_sqlite_io_or_busy(err) => {
            StoreStartup::StorageUnavailable {
                kind: StorageStartupIssue::IoError,
                integrity: integrity.clone(),
                detail: format!(
                    "读取核心库版本 {} 遭遇底层存储 I/O 错误：{err}",
                    path.display()
                ),
            }
        }
        StorageErrorKind::IoOther => StoreStartup::VersionUnreadable {
            integrity: integrity.clone(),
            detail: format!("无法读取或解释核心库版本 {}：{err}", path.display()),
        },
    }
}

fn io_protect_error(err: &std::io::Error, msg: String) -> ProtectError {
    if classify_io_error(err) == StorageErrorKind::DiskFull {
        ProtectError::DiskFull(msg)
    } else {
        ProtectError::Snapshot(msg)
    }
}

/// 把既有库一致地复制成 `backups/core-v<版本>-<uuid>.db`：先写到 `.partial`，落盘并核对后才改名。
/// 失败时留下的 `.partial` 是失败材料，不会被当作快照。
fn save_snapshot(
    conn: &Connection,
    dir: &Path,
    version: u32,
) -> Result<PreMigrationSnapshot, ProtectError> {
    std::fs::create_dir_all(dir)
        .map_err(|e| io_protect_error(&e, format!("无法建立 {}：{e}", dir.display())))?;
    let path = dir.join(format!("core-v{version}-{}.db", uuid::Uuid::now_v7()));
    let partial = path.with_extension("db.partial");
    let shown = partial.display();
    let target = partial
        .to_str()
        .ok_or_else(|| ProtectError::Snapshot(format!("快照路径不是有效的 UTF-8：{shown}")))?;
    conn.execute("VACUUM INTO ?1", [target]).map_err(|e| {
        match classify_sqlite_error_on_conn(conn, &e) {
            StorageErrorKind::Corruption => ProtectError::Corrupt(e.to_string()),
            StorageErrorKind::DiskFull => {
                ProtectError::DiskFull(format!("VACUUM INTO {shown} 因磁盘空间不足失败：{e}"))
            }
            StorageErrorKind::IoOther => {
                ProtectError::Snapshot(format!("VACUUM INTO {shown} 失败：{e}"))
            }
        }
    })?;
    std::fs::File::open(&partial)
        .and_then(|f| f.sync_all())
        .map_err(|e| io_protect_error(&e, format!("快照 {shown} 无法落盘：{e}")))?;
    verify_snapshot(&partial, version)?;
    std::fs::rename(&partial, &path)
        .and_then(|()| std::fs::File::open(dir)?.sync_all())
        .map_err(|e| io_protect_error(&e, format!("快照 {shown} 无法完成：{e}")))?;
    let bytes = std::fs::read(&path)
        .map_err(|e| io_protect_error(&e, format!("无法读回快照 {}：{e}", path.display())))?;
    Ok(PreMigrationSnapshot {
        path: path.display().to_string(),
        schema_version: version,
        bytes: bytes.len() as u64,
        sha256: format!("{:x}", Sha256::digest(&bytes)),
    })
}

fn verify_snapshot(path: &Path, version: u32) -> Result<(), ProtectError> {
    let shown = path.display();
    let conn =
        Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|e| {
            if classify_sqlite_error(&e) == StorageErrorKind::DiskFull {
                ProtectError::DiskFull(format!("快照 {shown} 核对因磁盘空间不足失败：{e}"))
            } else {
                ProtectError::Snapshot(format!("快照 {shown} 核对失败：{e}"))
            }
        })?;
    let saved: u32 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .map_err(|e| {
            if classify_sqlite_error_on_conn(&conn, &e) == StorageErrorKind::DiskFull {
                ProtectError::DiskFull(format!("快照 {shown} 核对因磁盘空间不足失败：{e}"))
            } else {
                ProtectError::Snapshot(format!("快照 {shown} 核对失败：{e}"))
            }
        })?;
    if saved != version {
        return Err(ProtectError::Snapshot(format!(
            "快照 {shown} 核对失败：版本为 {saved}，应为 {version}"
        )));
    }
    match check_integrity(&conn) {
        Ok(()) => Ok(()),
        Err(StoreStartup::StorageUnavailable {
            kind: StorageStartupIssue::DiskFull,
            detail,
            ..
        }) => Err(ProtectError::DiskFull(format!(
            "快照 {shown} 完整性核对因磁盘空间不足未完成：{detail}"
        ))),
        Err(_) => Err(ProtectError::Snapshot(format!(
            "快照 {shown} 核对失败：完整性核对未通过"
        ))),
    }
}

fn open_writable(path: &Path) -> Result<Connection, (StorageErrorKind, rusqlite::Error)> {
    let conn = Connection::open(path).map_err(|e| (classify_sqlite_error(&e), e))?;
    let map = |e: rusqlite::Error| (classify_sqlite_error_on_conn(&conn, &e), e);
    conn.pragma_update(None, "journal_mode", "WAL")
        .map_err(map)?;
    conn.pragma_update(None, "synchronous", "FULL")
        .map_err(map)?;
    conn.pragma_update(None, "foreign_keys", true)
        .map_err(map)?;
    Ok(conn)
}

/// 全部迁移在一个事务内：要么升到本构建的版本，要么保持原版本（票 19 Q22「不出现半迁移库」）。
/// 失败时返回失败那条迁移把库升到的版本。每条迁移执行前回报它是第几条（票 117）。
fn migrate(
    conn: &mut Connection,
    from: u32,
    migrations: &[&str],
    progress: &dyn Fn(MigrationProgress),
) -> Result<(), (u32, StorageErrorKind, rusqlite::Error)> {
    let target = migrations.len() as u32;
    if from == target {
        return Ok(());
    }
    let tx_err = match conn.transaction() {
        Ok(mut tx) => {
            for (index, sql) in migrations.iter().enumerate().skip(from as usize) {
                progress(MigrationProgress::Migrating {
                    step: index as u32 + 1 - from,
                    of: target - from,
                });
                tx.execute_batch(sql)
                    .map_err(|e| (index as u32 + 1, classify_sqlite_error_on_conn(&tx, &e), e))?;
            }
            if let Err(e) = tx.pragma_update(None, "user_version", target) {
                return Err((target, classify_sqlite_error_on_conn(&tx, &e), e));
            }
            if let Err(e) = tx.execute_batch("COMMIT") {
                let kind = classify_sqlite_error_on_conn(&tx, &e);
                drop(tx);
                return Err((target, kind, e));
            }
            tx.set_drop_behavior(rusqlite::DropBehavior::Ignore);
            drop(tx);
            return Ok(());
        }
        Err(e) => e,
    };
    Err((
        from + 1,
        classify_sqlite_error_on_conn(conn, &tx_err),
        tx_err,
    ))
}

#[cfg(test)]
mod tests;
