#![allow(dead_code)]
mod workspace;
mod store;
mod data_area;
mod blob_store;
mod shared;
use std::sync::{Arc,Mutex};
use std::os::macos::fs::MetadataExt;
use durio_protocol::app::{OpenWorkspace, DirectoryState};
#[tokio::main]
async fn main() {
 let tmp=tempfile::tempdir_in("/tmp").unwrap();
 let root=tmp.path().canonicalize().unwrap();
 let home=root.join("synthetic-home"); let data=root.join("data"); let project=root.join("project");
 std::fs::create_dir(&home).unwrap(); std::fs::create_dir(&project).unwrap();
 let held=std::fs::File::open(&project).unwrap();
 let area=Arc::new(data_area::AppDataArea::acquire(&data).unwrap());
 let (core, _)=store::CoreStore::open(area).unwrap();
 let core=Arc::new(Mutex::new(core));
 let bench=workspace::Workbench::new(core.clone(),workspace::ProtectedDirs::new(&home,&data));
 let before=bench.open(async {Ok(Some(project.clone()))}).await;
 let metadata_before=held.metadata().unwrap();
 // An ordinary metadata-only operation: backdate modification/access time; no unlink/rename/copy.
 let status=std::process::Command::new("/usr/bin/touch").args(["-t","202001010000"]).arg(&project).status().unwrap();
 assert!(status.success());
 let metadata_after=held.metadata().unwrap();
 let path_after=std::fs::metadata(&project).unwrap();
 assert_eq!(metadata_before.st_ino(),metadata_after.st_ino());
 assert_eq!(metadata_after.st_ino(),path_after.st_ino());
 assert_eq!(metadata_before.st_dev(),metadata_after.st_dev());
 let current=bench.current().unwrap().unwrap();
 let reopened=bench.open(async {Ok(Some(project.clone()))}).await;
 let (old_id,new_id,reused)=match (&before,&reopened) {
 (OpenWorkspace::Opened{view:a,..},OpenWorkspace::Opened{view:b,reused})=>(&a.workspace.id,&b.workspace.id,*reused),
 other=>panic!("unexpected outcomes: {other:?}")
 };
 println!("{}",serde_json::to_string_pretty(&serde_json::json!({"before":before,"afterMetadataChange":current,"reopened":reopened,"inodeBefore":metadata_before.st_ino(),"inodeAfterHeldFd":metadata_after.st_ino(),"inodeAfterPath":path_after.st_ino(),"deviceBefore":metadata_before.st_dev(),"deviceAfter":metadata_after.st_dev(),"birthtimeBefore":[metadata_before.st_birthtime(),metadata_before.st_birthtime_nsec()],"birthtimeAfter":[metadata_after.st_birthtime(),metadata_after.st_birthtime_nsec()],"sameWorkspace":old_id==new_id,"reused":reused,"registrations":bench.registrations().unwrap()})).unwrap());
 assert!(matches!(current.directory,DirectoryState::Available{..}),"SPEC AC2: changing timestamps on the same directory must not make it a replacement");
 assert_eq!(old_id,new_id,"SPEC AC2: opening the same registered directory must reuse its identity");
}
