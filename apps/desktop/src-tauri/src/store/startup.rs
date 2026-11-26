//! 启动时打开核心库（票 48；票 19 Q11／Q13、票 21 启动步骤 ②）。
//!
//! 顺序：只读检查既有库（上次未正常退出时先做完整性核对）→ 较新版本拒绝 → 需要升级时
//! `VACUUM INTO backups/` 保存迁移前快照并核对 → 在一个事务里完成全部迁移。
//! 任何一步失败都不改动原库：只读检查不写入，迁移失败整体回滚，快照文件从不覆盖已有文件。

use std::path::Path;

use durio_protocol::app::{
    IntegrityCheck, MigrationProgress, PreMigrationSnapshot, PreviousExit, SchemaChange,
    StoreStartup,
};
use rusqlite::{Connection, OpenFlags};
use sha2::{Digest, Sha256};

use crate::data_area::AppDataArea;

/// 打开前读到的、需要保护的既有核心库（只读连接）。
struct Existing {
    conn: Connection,
    version: u32,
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
    let snapshot =
        protect(existing.as_ref(), &area.backups_dir(), target, progress).map_err(|detail| {
            StoreStartup::SnapshotFailed {
                integrity: integrity.clone(),
                from,
                to: target,
                detail,
            }
        })?;
    let created = existing.is_none();
    drop(existing);

    let mut conn = match open_writable(&path) {
        Ok(conn) => conn,
        Err(e) => {
            return Err(StoreStartup::WriteOpenFailed {
                integrity,
                from,
                to: target,
                detail: format!("无法以可写方式打开核心库 {}：{e}", path.display()),
                snapshot,
            });
        }
    };
    if let Err((failed_version, e)) = migrate(&mut conn, from, migrations, progress) {
        return Err(StoreStartup::MigrationFailed {
            integrity,
            from,
            to: target,
            failed_version,
            detail: e.to_string(),
            snapshot,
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
) -> Result<Option<PreMigrationSnapshot>, String> {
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
        return Ok((IntegrityCheck::NotRun, None));
    }
    let conn =
        Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|e| {
            StoreStartup::Unreadable {
                detail: format!("无法打开核心库 {}：{e}", path.display()),
            }
        })?;
    let integrity = match previous {
        PreviousExit::Clean => IntegrityCheck::NotRun,
        PreviousExit::Abnormal { .. } => {
            check_integrity(&conn)?;
            IntegrityCheck::Passed
        }
    };
    let unreadable_version = |e: rusqlite::Error| StoreStartup::VersionUnreadable {
        integrity: integrity.clone(),
        detail: format!("无法读取或解释核心库版本 {}：{e}", path.display()),
    };
    let version: u32 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .map_err(unreadable_version)?;
    let objects: u32 = conn
        .query_row("SELECT count(*) FROM sqlite_schema", [], |r| r.get(0))
        .map_err(unreadable_version)?;
    let existing = (version > 0 || objects > 0).then_some(Existing { conn, version });
    Ok((integrity, existing))
}

/// `PRAGMA quick_check`：只有唯一一行 `ok` 才算通过。
fn check_integrity(conn: &Connection) -> Result<(), StoreStartup> {
    let findings = quick_check(conn).unwrap_or_else(|e| vec![e.to_string()]);
    if findings == ["ok"] {
        Ok(())
    } else {
        Err(StoreStartup::Damaged { findings })
    }
}

fn quick_check(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    conn.prepare("PRAGMA quick_check")?
        .query_map([], |r| r.get(0))?
        .collect()
}

/// 把既有库一致地复制成 `backups/core-v<版本>-<uuid>.db`：先写到 `.partial`，落盘并核对后才改名。
/// 失败时留下的 `.partial` 是失败材料，不会被当作快照。
fn save_snapshot(
    conn: &Connection,
    dir: &Path,
    version: u32,
) -> Result<PreMigrationSnapshot, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("无法建立 {}：{e}", dir.display()))?;
    let path = dir.join(format!("core-v{version}-{}.db", uuid::Uuid::now_v7()));
    let partial = path.with_extension("db.partial");
    let shown = partial.display();
    let target = partial
        .to_str()
        .ok_or_else(|| format!("快照路径不是有效的 UTF-8：{shown}"))?;
    conn.execute("VACUUM INTO ?1", [target])
        .map_err(|e| format!("VACUUM INTO {shown} 失败：{e}"))?;
    std::fs::File::open(&partial)
        .and_then(|f| f.sync_all())
        .map_err(|e| format!("快照 {shown} 无法落盘：{e}"))?;
    verify_snapshot(&partial, version).map_err(|e| format!("快照 {shown} 核对失败：{e}"))?;
    std::fs::rename(&partial, &path)
        .and_then(|()| std::fs::File::open(dir)?.sync_all())
        .map_err(|e| format!("快照 {shown} 无法完成：{e}"))?;
    let bytes =
        std::fs::read(&path).map_err(|e| format!("无法读回快照 {}：{e}", path.display()))?;
    Ok(PreMigrationSnapshot {
        path: path.display().to_string(),
        schema_version: version,
        bytes: bytes.len() as u64,
        sha256: format!("{:x}", Sha256::digest(&bytes)),
    })
}

fn verify_snapshot(path: &Path, version: u32) -> Result<(), String> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| e.to_string())?;
    let saved: u32 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .map_err(|e| e.to_string())?;
    if saved != version {
        return Err(format!("版本为 {saved}，应为 {version}"));
    }
    match check_integrity(&conn) {
        Ok(()) => Ok(()),
        Err(_) => Err("完整性核对未通过".into()),
    }
}

fn open_writable(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "FULL")?;
    conn.pragma_update(None, "foreign_keys", true)?;
    Ok(conn)
}

/// 全部迁移在一个事务内：要么升到本构建的版本，要么保持原版本（票 19 Q22「不出现半迁移库」）。
/// 失败时返回失败那条迁移把库升到的版本。每条迁移执行前回报它是第几条（票 117）。
fn migrate(
    conn: &mut Connection,
    from: u32,
    migrations: &[&str],
    progress: &dyn Fn(MigrationProgress),
) -> Result<(), (u32, rusqlite::Error)> {
    let target = migrations.len() as u32;
    if from == target {
        return Ok(());
    }
    let tx = conn.transaction().map_err(|e| (from + 1, e))?;
    for (index, sql) in migrations.iter().enumerate().skip(from as usize) {
        progress(MigrationProgress::Migrating {
            step: index as u32 + 1 - from,
            of: target - from,
        });
        tx.execute_batch(sql).map_err(|e| (index as u32 + 1, e))?;
    }
    tx.pragma_update(None, "user_version", target)
        .and_then(|()| tx.commit())
        .map_err(|e| (target, e))
}

#[cfg(test)]
mod tests;
