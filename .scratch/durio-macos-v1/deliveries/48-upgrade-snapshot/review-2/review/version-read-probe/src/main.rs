#![allow(dead_code)]
mod data_area;
mod store {
    pub mod startup;
    pub fn inspect(a:&crate::data_area::AppDataArea)->durio_protocol::app::StoreStartup {
        startup::open(a,&["CREATE TABLE item(id TEXT PRIMARY KEY)"])
        .map(|(_,r)|r).unwrap_or_else(|e|e)
    }
}
fn main(){
    let root=std::path::PathBuf::from(std::env::args().nth(1).unwrap());
    std::fs::create_dir(&root).unwrap();
    let db=root.join("core.db");
    let c=rusqlite::Connection::open(&db).unwrap();
    c.execute_batch("CREATE TABLE item(id TEXT PRIMARY KEY); INSERT INTO item VALUES('kept'); PRAGMA user_version=-1;").unwrap();
    let check:String=c.query_row("PRAGMA quick_check",[],|r|r.get(0)).unwrap();
    let version:i64=c.query_row("PRAGMA user_version",[],|r|r.get(0)).unwrap();
    drop(c);
    let before=std::fs::read(&db).unwrap();
    drop(data_area::AppDataArea::acquire(&root).unwrap());
    let area=data_area::AppDataArea::acquire(&root).unwrap();
    let report=durio_protocol::app::StartupReport{data_area:root.display().to_string(),previous_exit:area.previous_exit().clone(),store:store::inspect(&area)};
    let json=serde_json::json!({"independentQuickCheck":check,"userVersion":version,"unchangedDb":before==std::fs::read(&db).unwrap(),"report":report});
    println!("{}",serde_json::to_string_pretty(&json).unwrap());
}
