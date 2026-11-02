
#![allow(dead_code)]
#[path = "data_area.rs"] mod data_area;
mod store {
 #[path = "/Users/nineofour/Durio-desktop/apps/desktop/src-tauri/src/store/startup.rs"] pub mod startup;
 pub fn open(area: &crate::data_area::AppDataArea) -> Result<(rusqlite::Connection,durio_protocol::app::StoreStartup),durio_protocol::app::StoreStartup> {
  startup::open(area, &["CREATE TABLE item(id TEXT PRIMARY KEY)","CREATE TABLE later(x TEXT)"])
 }
}
use std::{path::Path,os::unix::fs::PermissionsExt};
use rusqlite::Connection;
fn main() {
 let args: Vec<String>=std::env::args().collect();
 let root=Path::new(&args[1]);
 if args.get(2).map(String::as_str)==Some("child") { let _ = data_area::AppDataArea::acquire(root); panic!("injection missed"); }
 let ro=root.join("readonly"); std::fs::create_dir(&ro).unwrap();
 let db=ro.join("core.db");
 { let c=Connection::open(&db).unwrap(); c.execute_batch("CREATE TABLE item(id TEXT PRIMARY KEY); INSERT INTO item VALUES ('kept'); PRAGMA user_version=1").unwrap(); }
 std::fs::write(ro.join("durio.lock"), "4242").unwrap();
 std::fs::set_permissions(&db,std::fs::Permissions::from_mode(0o444)).unwrap();
 let area=data_area::AppDataArea::acquire(&ro).unwrap();
 let outcome=store::open(&area).map(|(_,r)|r);
 println!("readonly_outcome={outcome:?}");
 let report=durio_protocol::app::StartupReport { data_area:ro.display().to_string(),previous_exit:area.previous_exit().clone(),store:outcome.unwrap_err() };
 std::fs::write(root.join("readonly-report.json"),serde_json::to_vec_pretty(&report).unwrap()).unwrap();
 println!("readonly_backups={:?}",std::fs::read_dir(ro.join("backups")).unwrap().map(|e|e.unwrap().file_name()).collect::<Vec<_>>());
 std::fs::set_permissions(&db,std::fs::Permissions::from_mode(0o644)).unwrap();
 drop(area);
 let interrupted=root.join("interrupted");std::fs::create_dir(&interrupted).unwrap();
 let db=interrupted.join("core.db");
 { let c=Connection::open(&db).unwrap();c.execute_batch("CREATE TABLE item(id TEXT PRIMARY KEY); CREATE TABLE later(x TEXT); CREATE TABLE filler(x BLOB); WITH RECURSIVE c(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM c WHERE n<400) INSERT INTO filler SELECT randomblob(900) FROM c; CREATE INDEX filler_x ON filler(x); PRAGMA user_version=2").unwrap(); }
 let mut bytes=std::fs::read(&db).unwrap();for b in &mut bytes[20*4096..60*4096] { *b=0xa5; }std::fs::write(&db,bytes).unwrap();
 { let c=Connection::open(&db).unwrap(); let checks:Vec<String>=c.prepare("PRAGMA quick_check").unwrap().query_map([],|r|r.get(0)).unwrap().map(Result::unwrap).collect();println!("before_interruption_integrity_ok={}",checks==["ok"]); }
 std::fs::write(interrupted.join("durio.lock"),"4242").unwrap();
 let status=std::process::Command::new(std::env::current_exe().unwrap()).arg(&interrupted).arg("child").env("DURIO_REVIEW_STOP_AFTER_TRUNCATE","1").status().unwrap();
 println!("injected_stop_exit={:?}",status.code());println!("marker_after_stop={:?}",std::fs::read_to_string(interrupted.join("durio.lock")).unwrap());
 let reopened=data_area::AppDataArea::acquire(&interrupted).unwrap();println!("previous_exit={:?}",reopened.previous_exit());
 println!("interrupted_reopen={:?}",store::open(&reopened).map(|(_,r)|r));
}
