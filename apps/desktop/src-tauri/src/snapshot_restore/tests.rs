//! 快照恢复：在临时数据区与真实核心库上列出快照、恢复、失败回到恢复前，之后经真实启动流程重新打开。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use durio_protocol::app::{SchemaChange, SnapshotChoice, SnapshotSchema, StoreStartup};
use rusqlite::Connection;

use super::{options, restore};
use crate::data_area::AppDataArea;
use crate::store::{CoreStore, MIGRATIONS, SCHEMA_VERSION};
use crate::test_support::{file_digests, sha256};

const NEWER: u32 = SCHEMA_VERSION + 1;

fn area(data: &Path) -> Arc<AppDataArea> {
    Arc::new(AppDataArea::reacquire(data).unwrap())
}

/// 一个停在 v6 的旧库经真实启动流程升级，留下一份 v6 的迁移前快照；之后核心库被「较新的构建」写成
/// v`NEWER`。返回快照路径。
fn upgraded_then_written_by_a_newer_build(area: &Arc<AppDataArea>) -> PathBuf {
    {
        let conn = Connection::open(area.core_db()).unwrap();
        for sql in &MIGRATIONS[..6] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 6).unwrap();
    }
    let snapshot = match CoreStore::open(area.clone()).map(|(_, ready)| ready) {
        Ok(StoreStartup::Ready {
            schema: SchemaChange::Upgraded { snapshot, .. },
            ..
        }) => PathBuf::from(snapshot.path),
        other => panic!("the old store must be upgraded: {other:?}"),
    };
    let newer = Connection::open(area.core_db()).unwrap();
    newer.pragma_update(None, "user_version", NEWER).unwrap();
    snapshot
}

/// 一份由较新构建保存的快照（版本高于本构建）。
fn newer_snapshot(area: &AppDataArea) -> PathBuf {
    let path = area
        .backups_dir()
        .join(format!("core-v{NEWER}-{}.db", uuid::Uuid::now_v7()));
    std::fs::copy(area.core_db(), &path).unwrap();
    path
}

fn name(path: &Path) -> String {
    path.file_name().unwrap().to_str().unwrap().to_owned()
}

#[test]
fn the_restore_entry_lists_every_pre_migration_snapshot_with_its_time_and_version_without_touching_them()
 {
    let data = tempfile::tempdir().unwrap();
    let area = area(data.path());
    let before_upgrade = crate::shared::now_millis() as u64;
    let old = upgraded_then_written_by_a_newer_build(&area);
    let after_upgrade = crate::shared::now_millis() as u64;
    let newer = newer_snapshot(&area);
    let garbage = area
        .backups_dir()
        .join(format!("core-v3-{}.db", uuid::Uuid::now_v7()));
    std::fs::write(&garbage, [b'x'; 100]).unwrap();
    std::fs::write(area.backups_dir().join("core-v5-x.db.partial"), b"failed").unwrap();
    let before = file_digests(data.path());

    let listed = options(&area, SCHEMA_VERSION).unwrap();

    assert_eq!(file_digests(data.path()), before, "listing changes no file");
    assert_eq!(
        (listed.data_area.as_str(), listed.supported),
        (data.path().to_str().unwrap(), SCHEMA_VERSION)
    );
    let shown: Vec<(&str, &SnapshotSchema)> = listed
        .snapshots
        .iter()
        .map(|s| (s.name.as_str(), &s.schema))
        .collect();
    assert_eq!(
        shown,
        [
            (
                name(&garbage).as_str(),
                &SnapshotSchema::Unreadable {
                    detail: "不是 SQLite 数据库文件".into()
                }
            ),
            (
                name(&newer).as_str(),
                &SnapshotSchema::Version { version: NEWER }
            ),
            (name(&old).as_str(), &SnapshotSchema::Version { version: 6 }),
        ],
        "newest first; the failed .partial is not a snapshot"
    );
    let SnapshotChoice { path, saved_at, .. } = &listed.snapshots[2];
    assert_eq!(Path::new(path), old);
    assert!(
        (before_upgrade..=after_upgrade).contains(saved_at),
        "{before_upgrade} <= {saved_at} <= {after_upgrade}"
    );
}

#[test]
fn restoring_keeps_the_replaced_store_and_the_next_startup_migrates_the_snapshot_after_a_new_snapshot()
 {
    let data = tempfile::tempdir().unwrap();
    let area = area(data.path());
    let snapshot = upgraded_then_written_by_a_newer_build(&area);
    std::fs::write(data.path().join("core.db-wal"), b"wal frames").unwrap();
    std::fs::write(data.path().join("core.db-shm"), b"shared memory").unwrap();
    std::fs::create_dir_all(area.blob_dir().join("ab")).unwrap();
    std::fs::write(area.blob_dir().join("ab/blob"), b"blob").unwrap();
    let before = file_digests(data.path());

    let restored = restore(&area, &name(&snapshot), SCHEMA_VERSION).unwrap();

    let replaced = Path::new(&restored.replaced);
    assert_eq!(replaced.parent().unwrap(), data.path().join("replaced"));
    let kept: BTreeMap<String, String> = ["core.db", "core.db-wal", "core.db-shm"]
        .into_iter()
        .map(|file| (file.to_owned(), before[file].clone()))
        .collect();
    assert_eq!(
        file_digests(replaced),
        kept,
        "the replaced store is kept whole"
    );
    assert_eq!(Path::new(&restored.snapshot), snapshot);
    assert_eq!(
        sha256(&area.core_db()),
        before[&format!("backups/{}", name(&snapshot))],
        "the core store is now the snapshot"
    );
    let after = file_digests(data.path());
    assert!(!after.contains_key("core.db-wal") && !after.contains_key("core.db-shm"));
    for (file, digest) in &before {
        if file.starts_with("backups/") || file.starts_with("blobs/") {
            assert_eq!(&after[file], digest, "{file} is untouched");
        }
    }

    let reopened = CoreStore::open(area.clone()).map(|(_, ready)| ready);
    let Ok(StoreStartup::Ready {
        schema:
            SchemaChange::Upgraded {
                from,
                to,
                snapshot: fresh,
            },
        ..
    }) = reopened
    else {
        panic!("the restored store is migrated as usual: {reopened:?}");
    };
    assert_eq!((from, to), (6, SCHEMA_VERSION));
    assert_ne!(Path::new(&fresh.path), snapshot, "a new snapshot first");
    assert_eq!(
        fresh.schema_version, 6,
        "the new snapshot holds the restored store"
    );
}

#[test]
fn a_snapshot_newer_than_this_build_or_not_in_the_list_is_refused_without_changing_anything() {
    let data = tempfile::tempdir().unwrap();
    let area = area(data.path());
    upgraded_then_written_by_a_newer_build(&area);
    let newer = newer_snapshot(&area);
    let before = file_digests(data.path());

    let refused = restore(&area, &name(&newer), SCHEMA_VERSION).unwrap_err();
    let unknown = restore(&area, "../core.db", SCHEMA_VERSION).unwrap_err();

    assert!(
        refused.contains(&format!("v{NEWER}")) && refused.contains(&format!("v{SCHEMA_VERSION}")),
        "{refused}"
    );
    assert!(unknown.contains("没有这份迁移前快照"), "{unknown}");
    assert_eq!(file_digests(data.path()), before);
}

#[test]
fn a_restore_that_fails_partway_puts_the_core_store_back_as_it_was() {
    let data = tempfile::tempdir().unwrap();
    let area = area(data.path());
    let snapshot = upgraded_then_written_by_a_newer_build(&area);
    std::fs::write(data.path().join("core.db-wal"), b"wal frames").unwrap();
    // 当前库已移走之后，新核心库的临时文件无法建立。
    std::fs::create_dir(data.path().join("core.db.partial")).unwrap();
    std::fs::write(data.path().join("core.db.partial/obstacle"), b"x").unwrap();
    let before = file_digests(data.path());

    let failed = restore(&area, &name(&snapshot), SCHEMA_VERSION).unwrap_err();

    assert!(failed.contains("core.db.partial"), "{failed}");
    assert_eq!(
        file_digests(data.path()),
        before,
        "everything is back in place"
    );
}

#[test]
fn a_snapshot_at_this_builds_version_is_restored_and_opens_without_migrating() {
    let data = tempfile::tempdir().unwrap();
    let area = area(data.path());
    drop(CoreStore::open(area.clone()).unwrap());
    std::fs::create_dir_all(area.backups_dir()).unwrap();
    let current = area.backups_dir().join(format!(
        "core-v{SCHEMA_VERSION}-{}.db",
        uuid::Uuid::now_v7()
    ));
    std::fs::copy(area.core_db(), &current).unwrap();

    restore(&area, &name(&current), SCHEMA_VERSION).unwrap();

    let reopened = CoreStore::open(area.clone()).map(|(_, ready)| ready);
    assert!(
        matches!(
            reopened,
            Ok(StoreStartup::Ready {
                schema: SchemaChange::Current {
                    version: SCHEMA_VERSION
                },
                ..
            })
        ),
        "{reopened:?}"
    );
}
