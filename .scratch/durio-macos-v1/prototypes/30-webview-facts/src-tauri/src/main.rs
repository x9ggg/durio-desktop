// Throwaway host for durio ticket 30. Every observation is appended to ../out/report.jsonl so
// the facts are read from a file, not from screenshots. ../out/plan.json steers automatic probes.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::Instant,
};

use serde::Serialize;
use tauri::Manager;
use tauri_plugin_fs::FsExt;

struct PersistedScopeRegistered(bool);

fn out_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("out")
}

fn read_plan() -> serde_json::Value {
    fs::read_to_string(out_dir().join("plan.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| serde_json::json!({}))
}

#[derive(Serialize)]
struct HostErr {
    kind: String,
    raw_os_error: Option<i32>,
    message: String,
}

impl From<std::io::Error> for HostErr {
    fn from(e: std::io::Error) -> Self {
        HostErr {
            kind: format!("{:?}", e.kind()),
            raw_os_error: e.raw_os_error(),
            message: e.to_string(),
        }
    }
}

#[tauri::command]
fn report(entry: serde_json::Value) -> Result<(), String> {
    let dir = out_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut f = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("report.jsonl"))
        .map_err(|e| e.to_string())?;
    writeln!(f, "{}", entry).map_err(|e| e.to_string())
}

#[tauri::command]
fn plan() -> serde_json::Value {
    read_plan()
}

/// Reads a directory from the host side with std::fs so the raw errno is visible (TCC denial).
#[tauri::command]
fn host_read_dir(path: String) -> Result<serde_json::Value, HostErr> {
    let t = Instant::now();
    let mut entries = 0usize;
    for entry in fs::read_dir(&path)? {
        entry?;
        entries += 1;
    }
    Ok(serde_json::json!({ "entries": entries, "ms": t.elapsed().as_millis() as u64 }))
}

/// Extends the fs scope exactly the way the dialog plugin does, without a dialog.
#[tauri::command]
fn host_allow_dir(app: tauri::AppHandle, path: String, recursive: bool) -> Result<(), String> {
    app.fs_scope()
        .allow_directory(&path, recursive)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn host_scope(app: tauri::AppHandle) -> serde_json::Value {
    let scope = app.fs_scope();
    serde_json::json!({ "allowed_patterns": format!("{:?}", scope.allowed_patterns()), "forbidden_patterns": format!("{:?}", scope.forbidden_patterns()) })
}

#[tauri::command]
fn host_info(app: tauri::AppHandle, registered: tauri::State<PersistedScopeRegistered>) -> serde_json::Value {
    let app_data = app.path().app_data_dir().ok();
    let scope_file = app_data.as_ref().map(|d| d.join(".persisted-scope"));
    serde_json::json!({
        "exe": std::env::current_exe().ok(),
        "pid": std::process::id(),
        "tauri": tauri::VERSION,
        "webview_version": tauri::webview_version().ok(),
        "app_data_dir": app_data,
        "persisted_scope_registered": registered.0,
        "persisted_scope_file": scope_file,
        "persisted_scope_file_exists": scope_file.as_ref().map(|p| p.exists()),
        "persisted_scope_file_bytes": scope_file.as_ref().and_then(|p| fs::read(p).ok()).map(|b| b.len()),
        "out_dir": out_dir().canonicalize().ok(),
        "debug_assertions": cfg!(debug_assertions),
    })
}

fn main() {
    let startup_plan = read_plan();
    let use_persisted = startup_plan
        .get("persistedScope")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let mut builder = tauri::Builder::default()
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init());
    if use_persisted {
        builder = builder.plugin(tauri_plugin_persisted_scope::init());
    }
    builder
        .manage(PersistedScopeRegistered(use_persisted))
        .invoke_handler(tauri::generate_handler![
            report,
            plan,
            host_read_dir,
            host_allow_dir,
            host_scope,
            host_info
        ])
        .run(tauri::generate_context!())
        .expect("error while running the sample");
}
