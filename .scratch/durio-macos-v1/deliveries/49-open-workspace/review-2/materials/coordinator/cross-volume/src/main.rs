use durio_platform::Platform;
use std::os::macos::fs::MetadataExt;
fn main(){
 let p=std::env::args().nth(1).unwrap();
 let m=std::fs::metadata(&p).unwrap();
 let i=durio_platform::current().directory_identity(&m);
 println!("{{\"dev\":{},\"inode\":{},\"born_ns\":{}}}",m.st_dev(),i.inode,i.born_ns);
}
