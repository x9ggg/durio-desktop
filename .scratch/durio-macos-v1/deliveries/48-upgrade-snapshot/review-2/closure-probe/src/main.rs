//! 票 48 review-2 残留闭合探针：用工作区的 data_area.rs／store/startup.rs 生成真实启动报告。
//! 每个场景一个临时数据区；异常退出由真实 AppDataArea 取得后不经正常退出释放形成。
#![allow(dead_code)]
include!("fixture.rs");
#[path = "/Users/nineofour/Durio-desktop/apps/desktop/src-tauri/src/data_area.rs"]
mod data_area;
mod store {
    #[path = "/Users/nineofour/Durio-desktop/apps/desktop/src-tauri/src/store/startup.rs"]
    pub mod startup;
    pub fn open(
        area: &crate::data_area::AppDataArea,
    ) -> Result<(rusqlite::Connection, durio_protocol::app::StoreStartup), durio_protocol::app::StoreStartup> {
        startup::open(area, crate::MIGRATIONS)
    }
}
use rusqlite::{Connection, OpenFlags};
use sha2::{Digest, Sha256};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

fn digest(path: &Path) -> Option<String> {
    std::fs::read(path).ok().map(|b| format!("{:x}", Sha256::digest(b)))
}

fn p0_v7(data: &Path) {
    let conn = Connection::open(data.join("core.db")).unwrap();
    for sql in &MIGRATIONS[..6] {
        conn.execute_batch(sql).unwrap();
    }
    conn.execute_batch(P0_ROWS).unwrap();
    for sql in &MIGRATIONS[6..] {
        conn.execute_batch(sql).unwrap();
    }
    conn.pragma_update(None, "user_version", MIGRATIONS.len()).unwrap();
}

fn main() {
    let root = std::path::PathBuf::from(std::env::args().nth(1).unwrap());
    let scenarios: [(&str, bool, bool, fn(&Path)); 5] = [
        ("empty-readonly-abnormal", true, true, |d| {
            Connection::open(d.join("core.db")).unwrap().execute_batch("VACUUM").unwrap()
        }),
        ("empty-writable-abnormal", true, false, |d| {
            Connection::open(d.join("core.db")).unwrap().execute_batch("VACUUM").unwrap()
        }),
        ("nofile-abnormal", true, false, |_| {}),
        ("p0-header-high-bit-abnormal", true, false, |d| {
            p0_v7(d);
            let db = d.join("core.db");
            let mut bytes = std::fs::read(&db).unwrap();
            assert_eq!(&bytes[60..64], &[0, 0, 0, 7]);
            bytes[60] ^= 0x80;
            std::fs::write(&db, bytes).unwrap();
        }),
        ("negative-version-clean", false, false, |d| {
            Connection::open(d.join("core.db"))
                .unwrap()
                .execute_batch("CREATE TABLE item (id TEXT); INSERT INTO item VALUES ('kept'); PRAGMA user_version = -1;")
                .unwrap()
        }),
    ];
    let mut out = serde_json::Map::new();
    for (name, abnormal, readonly, make) in scenarios {
        let data = root.join(name);
        std::fs::create_dir(&data).unwrap();
        make(&data);
        let db = data.join("core.db");
        if abnormal {
            drop(data_area::AppDataArea::acquire(&data).unwrap());
        }
        let raw = db.exists().then(|| {
            let c = Connection::open_with_flags(&db, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
            let quick: String = c.pragma_query_value(None, "quick_check", |r| r.get(0)).unwrap();
            let version: i64 = c.pragma_query_value(None, "user_version", |r| r.get(0)).unwrap();
            (quick, version)
        });
        if readonly {
            std::fs::set_permissions(&db, std::fs::Permissions::from_mode(0o444)).unwrap();
        }
        let before = digest(&db);
        let area = data_area::AppDataArea::acquire(&data).unwrap();
        let outcome = store::open(&area);
        if readonly {
            std::fs::set_permissions(&db, std::fs::Permissions::from_mode(0o644)).unwrap();
        }
        let ready = outcome.is_ok();
        let report = durio_protocol::app::StartupReport {
            data_area: data.display().to_string(),
            previous_exit: area.previous_exit().clone(),
            store: outcome.map(|(_, r)| r).unwrap_or_else(|blocked| blocked),
        };
        std::fs::write(root.join(format!("{name}.report.json")), serde_json::to_vec_pretty(&report).unwrap()).unwrap();
        let mut entries: Vec<String> = std::fs::read_dir(&data).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        entries.sort();
        out.insert(name.into(), serde_json::json!({
            "beforeOpen": raw.map(|(q, v)| serde_json::json!({"quickCheck": q, "userVersion": v})),
            "coreDbBefore": before,
            "coreDbAfter": digest(&db),
            "ready": ready,
            "dataAreaEntriesAfter": entries,
            "report": report,
        }));
    }
    let text = serde_json::to_string_pretty(&out).unwrap();
    std::fs::write(root.join("results.json"), &text).unwrap();
    println!("{text}");
}
