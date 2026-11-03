#![allow(dead_code)]
mod workspace;
mod store;
mod data_area;
mod blob_store;
mod shared;
use std::path::PathBuf;
use durio_platform::Platform;
use std::sync::{Arc, Mutex};
use std::os::macos::fs::MetadataExt;

#[tokio::main]
async fn main() -> Result<(), String> {
    let argv: Vec<_> = std::env::args_os().skip(1).collect();
    if argv.len() != 3 {
        return Err("usage: volume_probe PERSISTENT_APP_DATA SYNTHETIC_HOME MOUNT_PATH (absolute paths; HOME and MOUNT_PATH must already exist)".into());
    }
    let data = PathBuf::from(&argv[0]);
    let home = PathBuf::from(&argv[1]);
    let mount = PathBuf::from(&argv[2]);
    if [&data, &home, &mount].iter().any(|p| !p.is_absolute()) {
        return Err("all arguments must be absolute paths".into());
    }
    let home = home.canonicalize().map_err(|e| format!("synthetic home: {e}"))?;
    let mount = mount.canonicalize().map_err(|e| format!("mount path: {e}"))?;
    if !home.is_dir() || !mount.is_dir() {
        return Err("synthetic home and mount path must be directories".into());
    }
    let metadata = std::fs::metadata(&mount).map_err(|e| e.to_string())?;
    let observed = durio_platform::current().directory_identity(&metadata);
    let area = Arc::new(data_area::AppDataArea::acquire(&data)?);
    let data = area.root().canonicalize().map_err(|e| e.to_string())?;
    let (core, startup) = store::CoreStore::open(area.clone()).map_err(|e| format!("startup: {e:?}"))?;
    let core = Arc::new(Mutex::new(core));
    let bench = workspace::Workbench::new(core.clone(), workspace::ProtectedDirs::new(&home, &data));
    let before = bench.current()?;
    let registrations_before = bench.registrations()?;
    let recorded_before = match before.as_ref() {
        Some(view) => core.lock().map_err(|e| e.to_string())?.workspace_root(&view.workspace.id)
            .map_err(|e| e.to_string())?.map(|(root, identity)| serde_json::json!({
                "root": root,
                "identity": identity.map(|i| serde_json::json!({"inode": i.inode, "born_ns": i.born_ns}))
            })),
        None => None,
    };
    let opened = bench.open(async { Ok(Some(mount.clone())) }).await;
    let after = bench.current()?;
    let registrations_after = bench.registrations()?;
    println!("{}", serde_json::to_string_pretty(&serde_json::json!({
        "candidate": "065b043b37c7e63af068e06289a5b0e5f1f55d1c",
        "data": data, "syntheticHome": home, "mountPath": mount,
        "observedDirectoryIdentity": {"inode": observed.inode, "born_ns": observed.born_ns},
        "observedDevice": metadata.st_dev(),
        "startup": startup,
        "currentBefore": before, "recordedBefore": recorded_before,
        "registrationsBefore": registrations_before,
        "opened": opened,
        "currentAfter": after, "registrationsAfter": registrations_after
    })).map_err(|e| e.to_string())?);
    area.exit_cleanly();
    Ok(())
}
