#![allow(dead_code)]
include!("/tmp/durio48-standards2-_s8ys_wn/fixture.rs");
#[path = "/tmp/durio48-standards2-_s8ys_wn/apps/desktop/src-tauri/src/data_area.rs"]
mod data_area;
mod store {
 #[path = "/tmp/durio48-standards2-_s8ys_wn/apps/desktop/src-tauri/src/store/startup.rs"] pub mod startup;
 pub fn open(area: &crate::data_area::AppDataArea) -> Result<(rusqlite::Connection, durio_protocol::app::StoreStartup), durio_protocol::app::StoreStartup> { startup::open(area,crate::MIGRATIONS) }
}
fn main() {
 let root=std::path::PathBuf::from("/tmp/durio48-standards2-_s8ys_wn"); let data=root.join("p0-header-high-bit"); std::fs::create_dir(&data).unwrap(); let db=data.join("core.db");
 {
  let conn=rusqlite::Connection::open(&db).unwrap();
  for sql in &MIGRATIONS[..6] {conn.execute_batch(sql).unwrap();}
  conn.execute_batch(P0_ROWS).unwrap();
  for sql in &MIGRATIONS[6..] {conn.execute_batch(sql).unwrap();}
  conn.pragma_update(None,"user_version",MIGRATIONS.len()).unwrap();
  let quick:String=conn.pragma_query_value(None,"quick_check",|r|r.get(0)).unwrap(); assert_eq!(quick,"ok");
 }
 let healthy=std::fs::read(&db).unwrap(); assert_eq!(&healthy[60..64],&[0,0,0,7]);
 let mut corrupt=healthy.clone(); corrupt[60] ^= 0x80; std::fs::write(&db,&corrupt).unwrap();
 drop(data_area::AppDataArea::acquire(&data).unwrap()); let area=data_area::AppDataArea::acquire(&data).unwrap();
 let outcome=store::open(&area); let report=durio_protocol::app::StartupReport{data_area:data.display().to_string(),previous_exit:area.previous_exit().clone(),store:outcome.map(|(_,r)|r).unwrap_or_else(|r|r)};
 let conn=rusqlite::Connection::open_with_flags(&db,rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
 let quick:String=conn.pragma_query_value(None,"quick_check",|r|r.get(0)).unwrap(); let version:i64=conn.pragma_query_value(None,"user_version",|r|r.get(0)).unwrap();
 let ws:String=conn.query_row("SELECT root_path FROM workspace WHERE id='w'",[],|r|r.get(0)).unwrap(); let output:String=conn.query_row("SELECT output FROM run WHERE id='r'",[],|r|r.get(0)).unwrap();
 let raw=serde_json::json!({"fixture":"frozen candidate MIGRATIONS and P0_ROWS; v7 then flip one header bit at byte 60","changed_byte_count":healthy.iter().zip(corrupt.iter()).filter(|(a,b)|a!=b).count(),"quick_check":quick,"user_version":version,"workspace":ws,"output":output,"db_unchanged_by_startup":corrupt==std::fs::read(&db).unwrap(),"report":report});
 std::fs::write(root.join("p0-report.json"),serde_json::to_vec_pretty(&report).unwrap()).unwrap(); std::fs::write(root.join("p0-readback.json"),serde_json::to_vec_pretty(&raw).unwrap()).unwrap(); println!("{raw}");
}
