#![allow(dead_code)]
mod workspace;
mod store;
mod data_area;
mod blob_store;
mod shared;
use std::sync::{Arc,Mutex};
use std::os::unix::fs::MetadataExt;
use durio_protocol::app::OpenWorkspace;
#[tokio::main]
async fn main() {
 let tmp=tempfile::tempdir_in("/tmp").unwrap();
 let root=tmp.path().canonicalize().unwrap();
 let home=root.join("synthetic-home"); let data=root.join("data"); let project=root.join("project");
 std::fs::create_dir(&home).unwrap(); std::fs::create_dir(&project).unwrap();
 let area=Arc::new(data_area::AppDataArea::acquire(&data).unwrap());
 let (core, _)=store::CoreStore::open(area).unwrap();
 let core=Arc::new(Mutex::new(core));
 let bench=workspace::Workbench::new(core,workspace::ProtectedDirs::new(&home,&data));
 let before=bench.open(async {Ok(Some(project.clone()))}).await;
 let before_ino=std::fs::metadata(&project).unwrap().ino();
 std::fs::rename(&project,root.join("original-project-now-elsewhere")).unwrap();
 let missing=bench.current().unwrap();
 std::fs::create_dir(&project).unwrap();
 let after_ino=std::fs::metadata(&project).unwrap().ino();
 let replaced=bench.current().unwrap();
 let reopened=bench.open(async {Ok(Some(project.clone()))}).await;
 let (old_id,new_id,reused)=match (&before,&reopened) {
 (OpenWorkspace::Opened{view:a,..},OpenWorkspace::Opened{view:b,reused})=>(&a.workspace.id,&b.workspace.id,*reused),
 other=>panic!("unexpected outcomes: {other:?}")
 };
 println!("{}",serde_json::to_string_pretty(&serde_json::json!({"before":before,"afterRename":missing,"afterReplacement":replaced,"reopened":reopened,"inodeBefore":before_ino,"inodeAfter":after_ino,"sameIdentity":old_id==new_id,"reused":reused})).unwrap());
 assert_ne!(before_ino,after_ino,"probe must create a different directory");
 assert_ne!(old_id,new_id,"SPEC: a different directory at the old path must not automatically inherit the old Workspace identity");
}
