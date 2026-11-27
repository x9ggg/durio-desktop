//! 迁移前快照保留：在临时数据区与真实核心库上运行维护作业（接缝 ①），再看 `backups/`、`replaced/`
//! 与快照恢复的列表。

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use crate::blob_store::BlobStore;
use crate::data_area::AppDataArea;
use crate::maintenance::Maintenance;
use crate::store::{CoreStore, SCHEMA_VERSION};
use crate::test_support::{file_digests, snapshot_saved_at};

struct Fx {
    _data: tempfile::TempDir,
    area: Arc<AppDataArea>,
    store: Arc<Mutex<CoreStore>>,
}

fn fx() -> Fx {
    let data = tempfile::tempdir().unwrap();
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let (store, _) = CoreStore::open(area.clone()).unwrap();
    Fx {
        _data: data,
        store: Arc::new(Mutex::new(store)),
        area,
    }
}

impl Fx {
    fn run_maintenance(&self) {
        Maintenance::new(
            self.store.clone(),
            Arc::new(BlobStore::new(self.area.clone())),
            self.area.clone(),
            Arc::new(crate::shared::now_millis),
        )
        .run_once();
    }

    fn backups(&self) -> BTreeSet<String> {
        std::fs::read_dir(self.area.backups_dir())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect()
    }

    fn listed(&self) -> Vec<String> {
        crate::snapshot_restore::options(&self.area, SCHEMA_VERSION)
            .unwrap()
            .snapshots
            .into_iter()
            .map(|s| s.name)
            .collect()
    }

    fn last_record(&self) -> serde_json::Value {
        let log = std::fs::read_to_string(self.area.logs().host.path()).unwrap();
        log.lines()
            .rev()
            .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
            .find(|r| r["event"] == "maintenance")
            .expect("a maintenance record")
    }
}

/// 五份快照里只留保存时间最近的三份。v9 比 v10 早保存：按文件名排序会选错，按时间不会。
/// `replaced/` 下的被替换库和保存失败留下的 `.partial` 都不动；快照恢复只列出留下的三份。
#[test]
fn maintenance_keeps_only_the_three_latest_pre_migration_snapshots() {
    let fx = fx();
    let backups = fx.area.backups_dir();
    let oldest = snapshot_saved_at(&backups, 8, 1_700_000_000);
    let older = snapshot_saved_at(&backups, 10, 1_700_000_100);
    let kept: Vec<String> = [(9, 1_700_000_200), (10, 1_700_000_300), (11, 1_700_000_400)]
        .into_iter()
        .map(|(version, saved)| snapshot_saved_at(&backups, version, saved))
        .collect();
    let partial = "core-v12-0190a2b0-0000-7000-8000-000000000000.db.partial";
    std::fs::write(backups.join(partial), b"failed save").unwrap();
    let replaced = fx.area.root().join("replaced/core-1700000000000");
    std::fs::create_dir_all(&replaced).unwrap();
    std::fs::write(replaced.join("core.db"), b"the replaced store").unwrap();
    std::fs::write(replaced.join("core.db-wal"), b"its wal").unwrap();
    let replaced_before = file_digests(&fx.area.root().join("replaced"));

    fx.run_maintenance();

    let mut expected: BTreeSet<String> = kept.iter().cloned().collect();
    expected.insert(partial.to_owned());
    assert_eq!(
        fx.backups(),
        expected,
        "older snapshots {oldest}, {older} go"
    );
    assert_eq!(
        fx.listed(),
        kept.iter().rev().cloned().collect::<Vec<_>>(),
        "snapshot restore lists only the snapshots that are left"
    );
    assert_eq!(
        file_digests(&fx.area.root().join("replaced")),
        replaced_before,
        "replaced stores are never pruned"
    );
    let record = fx.last_record();
    assert_eq!(record["snapshots"]["kept"], 3, "{record}");
    assert_eq!(
        record["snapshots"]["removed"],
        serde_json::json!([oldest, older]),
        "{record}"
    );
}

/// 三份及以下全部保留；再跑一次也没有额外效果。
#[test]
fn three_snapshots_or_fewer_are_all_kept() {
    let fx = fx();
    let backups = fx.area.backups_dir();
    for (version, saved) in [(8, 1_700_000_000), (9, 1_700_000_100), (10, 1_700_000_200)] {
        snapshot_saved_at(&backups, version, saved);
    }
    let before = file_digests(&backups);

    fx.run_maintenance();
    fx.run_maintenance();

    assert_eq!(file_digests(&backups), before);
    assert_eq!(
        fx.last_record()["snapshots"]["removed"],
        serde_json::json!([])
    );
}
