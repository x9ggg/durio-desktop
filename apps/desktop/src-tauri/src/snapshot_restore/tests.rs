//! 快照恢复：在临时数据区与真实核心库上列出快照、恢复、失败回到恢复前，之后经真实启动流程重新打开。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use durio_protocol::app::{SchemaChange, SnapshotChoice, SnapshotSchema, StoreStartup};
use rusqlite::Connection;

use super::{BEFORE_REPLACING, RULES_PENDING, options, restore};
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
    let shown: Vec<(&str, &SnapshotSchema, Option<&str>)> = listed
        .snapshots
        .iter()
        .map(|s| (s.name.as_str(), &s.schema, s.refusal.as_deref()))
        .collect();
    assert_eq!(
        shown,
        [
            (
                name(&garbage).as_str(),
                &SnapshotSchema::Unreadable {
                    detail: "不是 SQLite 数据库文件".into()
                },
                Some("无法读取版本（不是 SQLite 数据库文件），不能恢复")
            ),
            (
                name(&newer).as_str(),
                &SnapshotSchema::Version { version: NEWER },
                Some(format!("v{NEWER} 高于本构建支持的 v{SCHEMA_VERSION}，不能恢复").as_str())
            ),
            (
                name(&old).as_str(),
                &SnapshotSchema::Version { version: 6 },
                None
            ),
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

    let listed = options(&area, SCHEMA_VERSION).unwrap();
    let shown = listed.snapshots.iter().find(|s| s.name == name(&newer));
    assert_eq!(
        Some(refused.as_str()),
        shown.and_then(|s| s.refusal.as_deref()),
        "the refusal is the one the list showed"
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
    // 新核心库的临时文件无法建立。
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

/// 在快照副本与标记落盘之后、替换之前运行一次 `probe`（见 `BEFORE_REPLACING`）。
fn before_replacing(probe: impl FnOnce() + 'static) {
    BEFORE_REPLACING.with_borrow_mut(|slot| *slot = Some(Box::new(probe)));
}

/// 恢复留下的被替换目录（每次恢复一个）。
fn replaced_dir(data: &Path) -> PathBuf {
    let dirs: Vec<PathBuf> = std::fs::read_dir(data.join("replaced"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(dirs.len(), 1, "{dirs:?}");
    dirs[0].clone()
}

#[test]
fn the_current_core_store_stays_in_place_until_the_snapshot_copy_is_on_disk() {
    let data = tempfile::tempdir().unwrap();
    let area = area(data.path());
    let snapshot = upgraded_then_written_by_a_newer_build(&area);
    let before = file_digests(data.path());
    let seen = std::rc::Rc::new(std::cell::RefCell::new(None));
    let (core, partial, record) = (
        area.core_db(),
        area.core_db().with_extension("db.partial"),
        seen.clone(),
    );
    before_replacing(move || {
        *record.borrow_mut() = Some((core.exists().then(|| sha256(&core)), sha256(&partial)));
    });

    restore(&area, &name(&snapshot), SCHEMA_VERSION).unwrap();

    assert_eq!(
        seen.borrow_mut().take(),
        Some((
            Some(before["core.db"].clone()),
            before[&format!("backups/{}", name(&snapshot))].clone()
        )),
        "while the copy is written the old core store is still core.db; a crash then leaves it in use"
    );
}

#[test]
fn a_partial_copy_left_by_an_interrupted_restore_does_not_block_the_next_one() {
    let data = tempfile::tempdir().unwrap();
    let area = area(data.path());
    let snapshot = upgraded_then_written_by_a_newer_build(&area);
    std::fs::write(data.path().join("core.db.partial"), b"half a copy").unwrap();

    let restored = restore(&area, &name(&snapshot), SCHEMA_VERSION);

    assert!(restored.is_ok(), "{restored:?}");
    assert_eq!(sha256(&area.core_db()), sha256(&snapshot));
    assert!(!data.path().join("core.db.partial").exists());
}

#[test]
fn a_restore_that_fails_after_moving_the_core_store_moves_it_back() {
    let data = tempfile::tempdir().unwrap();
    let area = area(data.path());
    let snapshot = upgraded_then_written_by_a_newer_build(&area);
    std::fs::write(data.path().join("core.db-wal"), b"wal frames").unwrap();
    let before = file_digests(data.path());
    // core.db 移走之后，core.db-wal 在被替换目录里没有位置。
    let root = data.path().to_owned();
    before_replacing(move || {
        let obstacle = replaced_dir(&root).join("core.db-wal");
        std::fs::create_dir(&obstacle).unwrap();
        std::fs::write(obstacle.join("x"), b"x").unwrap();
    });

    let failed = restore(&area, &name(&snapshot), SCHEMA_VERSION).unwrap_err();

    assert!(failed.contains("core.db-wal"), "{failed}");
    let mut after = file_digests(data.path());
    after.retain(|file, _| !file.starts_with("replaced/"));
    assert_eq!(after, before, "everything is back in place");
}

#[test]
fn a_failed_restore_keeps_the_pending_marker_an_earlier_restore_left() {
    let data = tempfile::tempdir().unwrap();
    let area = area(data.path());
    let snapshot = upgraded_then_written_by_a_newer_build(&area);
    // 上一次恢复成功留下、尚未被启动消费的标记。
    std::fs::write(data.path().join(RULES_PENDING), b"core-v6-earlier.db").unwrap();
    std::fs::create_dir(data.path().join("core.db.partial")).unwrap();
    std::fs::write(data.path().join("core.db.partial/obstacle"), b"x").unwrap();

    restore(&area, &name(&snapshot), SCHEMA_VERSION).unwrap_err();

    assert_eq!(
        std::fs::read(data.path().join(RULES_PENDING)).unwrap(),
        b"core-v6-earlier.db",
        "the rules of the earlier restore are still disabled at the next start"
    );
}

#[test]
fn a_pending_marker_the_failed_restore_cannot_remove_is_named_in_the_reason() {
    use std::os::unix::fs::PermissionsExt;
    let data = tempfile::tempdir().unwrap();
    let area = area(data.path());
    let snapshot = upgraded_then_written_by_a_newer_build(&area);
    // 数据区根目录此后不可写：移走核心库失败，本次写下的标记也删不掉。
    let root = data.path().to_owned();
    before_replacing(move || {
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o555)).unwrap();
    });

    let failed = restore(&area, &name(&snapshot), SCHEMA_VERSION).unwrap_err();

    std::fs::set_permissions(data.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(
        data.path().join(RULES_PENDING).exists() && failed.contains(RULES_PENDING),
        "{failed}"
    );
}

#[test]
fn snapshot_and_replaced_layout_parsing_covers_snapshots_partials_replaced_dirs_and_rejects_noise()
{
    use super::{
        ParsedSnapshot, parse_replaced_dir, parse_snapshot_file, replaced_dir, replaced_store_dir,
    };

    let data = tempfile::tempdir().unwrap();
    let area = area(data.path());

    let ts = uuid::Timestamp::from_unix(uuid::NoContext, 1_700_000_123, 456_000_000);
    let id = uuid::Uuid::new_v7(ts);
    let snapshot = area.backups_dir().join(format!("core-v12-{id}.db"));
    let partial = area.backups_dir().join(format!("core-v12-{id}.db.partial"));
    assert_eq!(
        parse_snapshot_file(&snapshot),
        Some(ParsedSnapshot {
            id,
            saved_at_ms: 1_700_000_123_456,
            partial: false,
        })
    );
    assert_eq!(
        parse_snapshot_file(&partial),
        Some(ParsedSnapshot {
            id,
            saved_at_ms: 1_700_000_123_456,
            partial: true,
        })
    );
    let v4 = uuid::Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0001);
    for invalid in [
        format!("other-v12-{id}.db"),
        format!("core-v12-{id}.txt"),
        "core-v12-not-a-uuid.db".into(),
        format!("core-v12-{v4}.db"),
        "core-v12.db".into(),
    ] {
        assert_eq!(
            parse_snapshot_file(&area.backups_dir().join(&invalid)),
            None,
            "{invalid}"
        );
    }

    let replaced = replaced_store_dir(&area, 1_700_000_999_123);
    assert_eq!(replaced.parent(), Some(replaced_dir(&area).as_path()));
    assert_eq!(parse_replaced_dir(&replaced), Some(1_700_000_999_123));

    let corrupt_replaced = super::replaced_store_dir_with_suffix(&area, 1_700_000_999_456, true);
    assert_eq!(
        corrupt_replaced.parent(),
        Some(replaced_dir(&area).as_path())
    );
    assert!(
        corrupt_replaced
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n == "core-1700000999456-corrupt")
    );
    assert_eq!(
        parse_replaced_dir(&corrupt_replaced),
        Some(1_700_000_999_456)
    );

    for invalid in [
        "core-not-ms",
        "other-1700000000000",
        "core-",
        "core--corrupt",
        "core-abc-corrupt",
        "core--123-corrupt",
        "core-123-corrupt-corrupt",
        "core-123-other",
    ] {
        assert_eq!(
            parse_replaced_dir(&replaced_dir(&area).join(invalid)),
            None,
            "{invalid}"
        );
    }
}

#[test]
fn restore_with_corrupt_suffix_sidelines_damaged_store_to_corrupt_dir() {
    let data = tempfile::tempdir().unwrap();
    let area = area(data.path());
    let snapshot = upgraded_then_written_by_a_newer_build(&area);
    std::fs::write(data.path().join("core.db"), b"CORRUPT PAYLOAD").unwrap();
    std::fs::write(data.path().join("core.db-wal"), b"wal bytes").unwrap();

    let restored =
        super::restore_with_suffix(&area, &name(&snapshot), SCHEMA_VERSION, true).unwrap();

    assert!(
        restored.replaced.ends_with("-corrupt"),
        "corrupt restore must use -corrupt suffix: {}",
        restored.replaced
    );
    let replaced = Path::new(&restored.replaced);
    assert!(super::parse_replaced_dir(replaced).is_some());
    assert_eq!(
        std::fs::read(replaced.join("core.db")).unwrap(),
        b"CORRUPT PAYLOAD"
    );
    assert_eq!(
        std::fs::read(replaced.join("core.db-wal")).unwrap(),
        b"wal bytes"
    );
    assert_eq!(sha256(&area.core_db()), sha256(&snapshot));
}

#[test]
fn sideline_for_fresh_store_moves_damaged_core_files_keeps_blobs_backups_ledger_and_clears_marker()
{
    let data = tempfile::tempdir().unwrap();
    let area = area(data.path());
    std::fs::write(area.core_db(), b"corrupt core bytes").unwrap();
    std::fs::write(data.path().join("core.db-wal"), b"wal bytes").unwrap();
    std::fs::write(data.path().join("core.db-shm"), b"shm bytes").unwrap();
    std::fs::write(data.path().join("core.db-journal"), b"journal bytes").unwrap();
    std::fs::write(data.path().join("core.db.partial"), b"partial copy").unwrap();
    std::fs::write(data.path().join(RULES_PENDING), b"pending").unwrap();
    std::fs::create_dir_all(area.blob_dir().join("ab")).unwrap();
    std::fs::write(area.blob_dir().join("ab/blob1"), b"blob content").unwrap();
    std::fs::create_dir_all(area.backups_dir()).unwrap();
    std::fs::write(area.backups_dir().join("core-v55-snap.db"), b"snap content").unwrap();
    std::fs::create_dir_all(data.path().join("ledger")).unwrap();
    std::fs::write(
        data.path().join("ledger/erasures.jsonl"),
        b"{\"kind\":\"erasure\",\"at\":1,\"runIds\":[\"r1\"]}\n",
    )
    .unwrap();
    area.mark_corrupt_exit().unwrap();

    let before = file_digests(data.path());
    let created = super::sideline_for_fresh_store(&area).unwrap();

    let replaced = PathBuf::from(
        created
            .replaced
            .expect("existing core.db must be sidelined"),
    );
    assert_eq!(
        replaced.parent(),
        Some(super::replaced_dir(&area).as_path())
    );
    assert!(
        replaced
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with("-corrupt")),
        "fresh store sideline must use -corrupt suffix: {}",
        replaced.display()
    );
    assert!(super::parse_replaced_dir(&replaced).is_some());

    let expected_kept: BTreeMap<String, String> =
        ["core.db", "core.db-wal", "core.db-shm", "core.db-journal"]
            .into_iter()
            .map(|file| (file.to_owned(), before[file].clone()))
            .collect();
    assert_eq!(file_digests(&replaced), expected_kept);

    let after = file_digests(data.path());
    for gone in [
        "core.db",
        "core.db-wal",
        "core.db-shm",
        "core.db-journal",
        "core.db.partial",
        RULES_PENDING,
    ] {
        assert!(!after.contains_key(gone), "{gone} must be cleared");
    }
    for (file, digest) in &before {
        if file.starts_with("blobs/") || file.starts_with("backups/") || file.starts_with("ledger/")
        {
            assert_eq!(
                after.get(file),
                Some(digest),
                "{file} must remain untouched"
            );
        }
    }

    // exit.marker 已清为干净状态，下次启动不会再次被旧损坏标记拦住。
    drop(area);
    let reacquired = AppDataArea::reacquire(data.path()).unwrap();
    assert_eq!(
        *reacquired.previous_exit(),
        durio_protocol::app::PreviousExit::Clean
    );

    // 若 core.db 已不存在，sideline_for_fresh_store 如实返回 replaced = None 且不建空目录。
    let second = super::sideline_for_fresh_store(&reacquired).unwrap();
    assert_eq!(second.replaced, None);
    let replaced_count = std::fs::read_dir(data.path().join("replaced"))
        .unwrap()
        .count();
    assert_eq!(replaced_count, 1);
}
