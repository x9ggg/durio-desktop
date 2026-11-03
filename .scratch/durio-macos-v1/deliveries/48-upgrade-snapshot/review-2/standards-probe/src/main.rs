#![allow(dead_code)]
#[path = "/tmp/durio48-standards2-_s8ys_wn/apps/desktop/src-tauri/src/data_area.rs"]
mod data_area;
mod store {
 #[path = "/tmp/durio48-standards2-_s8ys_wn/apps/desktop/src-tauri/src/store/startup.rs"]
 pub mod startup;
 pub fn open(area: &crate::data_area::AppDataArea) -> Result<(rusqlite::Connection, durio_protocol::app::StoreStartup), durio_protocol::app::StoreStartup> {
  startup::open(area, &["CREATE TABLE item(id TEXT PRIMARY KEY)", "CREATE TABLE later(x TEXT)"])
 }
}
fn main() {
 let root=std::path::PathBuf::from(std::env::args().nth(1).unwrap());
 let data=root.join("negative-version"); std::fs::create_dir(&data).unwrap();
 let db=data.join("core.db");
 {
  let conn=rusqlite::Connection::open(&db).unwrap();
  conn.execute_batch("CREATE TABLE item(id TEXT PRIMARY KEY); INSERT INTO item VALUES('kept'); PRAGMA user_version=-1").unwrap();
 }
 let before=std::fs::read(&db).unwrap();
 drop(data_area::AppDataArea::acquire(&data).unwrap());
 let area=data_area::AppDataArea::acquire(&data).unwrap();
 let outcome=store::open(&area);
 let report=durio_protocol::app::StartupReport {data_area:data.display().to_string(),previous_exit:area.previous_exit().clone(),store:outcome.map(|(_, r)|r).unwrap_or_else(|r|r)};
 let conn=rusqlite::Connection::open_with_flags(&db,rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
 let check:String=conn.pragma_query_value(None,"quick_check",|r|r.get(0)).unwrap();
 let version:i64=conn.pragma_query_value(None,"user_version",|r|r.get(0)).unwrap();
 let kept:String=conn.query_row("SELECT id FROM item",[],|r|r.get(0)).unwrap();
 let raw=serde_json::json!({"quick_check":check,"user_version":version,"record":kept,"db_unchanged":before==std::fs::read(&db).unwrap(),"backups_exist":data.join("backups").exists(),"report":report});
 std::fs::write(root.join("report.json"),serde_json::to_vec_pretty(&report).unwrap()).unwrap();
 std::fs::write(root.join("readback.json"),serde_json::to_vec_pretty(&raw).unwrap()).unwrap();
 println!("{raw}");
}
