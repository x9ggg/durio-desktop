#![allow(dead_code)]
mod data_area;
mod store {
    #[path = "/tmp/durio48-spec2-qxha3yy5/src/startup.rs"] pub mod startup;
    pub fn open(area: &crate::data_area::AppDataArea) -> Result<(rusqlite::Connection, durio_protocol::app::StoreStartup), durio_protocol::app::StoreStartup> {
        startup::open(area, &["CREATE TABLE item(id TEXT PRIMARY KEY)", "CREATE TABLE later(x TEXT)"])
    }
}
use std::os::unix::fs::PermissionsExt;
use rusqlite::{Connection, OpenFlags};
fn main() {
    let root=std::path::PathBuf::from(std::env::args().nth(1).unwrap());
    for mode in ["negative-version", "empty-readonly"] {
        let data=root.join(mode);
        std::fs::create_dir(&data).unwrap();
        let db=data.join("core.db");
        {
            let c=Connection::open(&db).unwrap();
            if mode=="negative-version" {
                c.execute_batch("CREATE TABLE item(id TEXT PRIMARY KEY); INSERT INTO item VALUES ('kept'); PRAGMA user_version=-1;").unwrap();
            } else {
                c.execute_batch("VACUUM;").unwrap();
            }
        }
        drop(data_area::AppDataArea::acquire(&data).unwrap());
        if mode=="empty-readonly" {std::fs::set_permissions(&db,std::fs::Permissions::from_mode(0o444)).unwrap();}
        let before=std::fs::read(&db).unwrap();
        let c=Connection::open_with_flags(&db,OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let quick: String=c.pragma_query_value(None,"quick_check",|r|r.get(0)).unwrap();
        let version: i64=c.pragma_query_value(None,"user_version",|r|r.get(0)).unwrap();
        drop(c);
        let area=data_area::AppDataArea::acquire(&data).unwrap();
        let outcome=store::open(&area);
        let report=durio_protocol::app::StartupReport {
            data_area:data.display().to_string(), previous_exit:area.previous_exit().clone(),
            store: outcome.map(|(_,r)|r).unwrap_or_else(|b|b),
        };
        let output=serde_json::json!({"mode":mode,"quickCheck":quick,"rawVersion":version,"coreUnchanged":before==std::fs::read(&db).unwrap(),"report":report});
        std::fs::write(root.join(format!("{mode}.json")),serde_json::to_vec_pretty(&output).unwrap()).unwrap();
        println!("{output}");
    }
}
