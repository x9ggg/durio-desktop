#![allow(dead_code)]
mod workspace;
mod store;
mod data_area;
mod blob_store;
mod shared;
use std::sync::{Arc,Mutex,mpsc};
use std::os::unix::fs::PermissionsExt;
use std::task::{Context,Poll,Wake,Waker};
use std::time::Duration;
use durio_protocol::app::OpenWorkspace;
use durio_platform::Platform;
fn open_between(bench:&workspace::Workbench,dir:&std::path::Path,between:impl FnOnce())->OpenWorkspace {
 struct Notify(mpsc::Sender<()>);
 impl Wake for Notify {fn wake(self:Arc<Self>){let _=self.0.send(());}}
 let rt=tokio::runtime::Builder::new_current_thread().max_blocking_threads(1).build().unwrap();
 let entered=rt.enter();
 let (release,held)=mpsc::channel::<()>(); let (started,running)=mpsc::channel();
 let blocker=rt.spawn_blocking(move||{started.send(()).unwrap();held.recv().unwrap();});
 running.recv_timeout(Duration::from_secs(10)).unwrap();
 let chosen=dir.to_path_buf();let mut opening=Box::pin(bench.open(async move {Ok(Some(chosen))}));
 let (notify,woken)=mpsc::channel();let waker=Waker::from(Arc::new(Notify(notify)));let mut cx=Context::from_waker(&waker);
 assert!(opening.as_mut().poll(&mut cx).is_pending());release.send(()).unwrap();
 woken.recv_timeout(Duration::from_secs(10)).expect("real check completed");between();
 let Poll::Ready(outcome)=opening.as_mut().poll(&mut cx) else {panic!("check already complete")};
 drop(opening);drop(entered);rt.block_on(blocker).unwrap();outcome
}
fn main(){
 let tmp=tempfile::tempdir_in("/tmp").unwrap();let root=tmp.path().canonicalize().unwrap();
 let home=root.join("synthetic-home");let data=root.join("synthetic-data");let kept=root.join("kept");let selected=root.join("selected");
 for dir in [&home,&kept,&selected]{std::fs::create_dir(dir).unwrap();}
 let area=Arc::new(data_area::AppDataArea::acquire(&data).unwrap());let(core,_)=store::CoreStore::open(area).unwrap();
 let core=Arc::new(Mutex::new(core));let bench=workspace::Workbench::new(core,workspace::ProtectedDirs::new(&home,&data));
 let before=open_between(&bench,&kept,||{});let id_before=durio_platform::current().directory_identity(&std::fs::metadata(&selected).unwrap());
 let outcome=open_between(&bench,&selected,||{std::fs::set_permissions(&selected,std::fs::Permissions::from_mode(0)).unwrap();assert!(std::fs::read_dir(&selected).is_err(),"probe must actually deny read_dir");});
 let id_after=durio_platform::current().directory_identity(&std::fs::metadata(&selected).unwrap());let current=bench.current().unwrap();let registrations=bench.registrations().unwrap();
 std::fs::set_permissions(&selected,std::fs::Permissions::from_mode(0o700)).unwrap();
 println!("{}",serde_json::to_string_pretty(&serde_json::json!({"before":before,"opening":outcome,"current":current,"registrations":registrations,"identityUnchanged":id_before==id_after})).unwrap());
 assert!(matches!(outcome,OpenWorkspace::NotOpened{..}),"directory unreadable before save must not be accepted as Opened/Available");
 assert_eq!(registrations.len(),1,"failed open must not register or replace current");
}
