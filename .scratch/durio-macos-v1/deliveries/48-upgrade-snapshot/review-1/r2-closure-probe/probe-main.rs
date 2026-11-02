//! 票 48 R2 闭合探针：未改动的 data_area.rs／store/startup.rs，只读旧库（backups 可写、上次异常退出）。
#![allow(dead_code)]
#[path = "/Users/nineofour/Durio-desktop/apps/desktop/src-tauri/src/data_area.rs"]
mod data_area;
mod store {
    #[path = "/Users/nineofour/Durio-desktop/apps/desktop/src-tauri/src/store/startup.rs"]
    pub mod startup;
    pub fn open(
        area: &crate::data_area::AppDataArea,
    ) -> Result<(rusqlite::Connection, durio_protocol::app::StoreStartup), durio_protocol::app::StoreStartup> {
        startup::open(area, &["CREATE TABLE item(id TEXT PRIMARY KEY)", "CREATE TABLE later(x TEXT)"])
    }
}
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

fn main() {
    let root = Path::new(&std::env::args().nth(1).unwrap()).to_path_buf();
    let data = root.join("readonly-old");
    std::fs::create_dir(&data).unwrap();
    let db = data.join("core.db");
    {
        let c = rusqlite::Connection::open(&db).unwrap();
        c.execute_batch("CREATE TABLE item(id TEXT PRIMARY KEY); INSERT INTO item VALUES ('kept'); PRAGMA user_version=1").unwrap();
    }
    // 真实的异常退出：取得数据区后不经正常退出就释放。
    drop(data_area::AppDataArea::acquire(&data).unwrap());
    std::fs::set_permissions(&db, std::fs::Permissions::from_mode(0o444)).unwrap();
    let area = data_area::AppDataArea::acquire(&data).unwrap();
    let outcome = store::open(&area);
    std::fs::set_permissions(&db, std::fs::Permissions::from_mode(0o644)).unwrap();
    let report = durio_protocol::app::StartupReport {
        data_area: data.display().to_string(),
        previous_exit: area.previous_exit().clone(),
        store: outcome.map(|(_, r)| r).unwrap_or_else(|blocked| blocked),
    };
    std::fs::write(root.join("report.json"), serde_json::to_vec_pretty(&report).unwrap()).unwrap();
    println!("{report:?}");
}
