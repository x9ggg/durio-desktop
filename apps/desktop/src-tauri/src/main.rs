mod data_area;
mod gateway;
mod store;

use std::sync::{Arc, Mutex};

use data_area::AppDataArea;
use durio_protocol::app::{EVENT_GATEWAY_STATUS, GatewayStatusUpdate, Workspace};
use gateway::{Gateway, GatewayLaunch};
use store::CoreStore;
use tauri::{AppHandle, Emitter, Manager, RunEvent, State};
use tokio::sync::watch;

struct Host {
    store: Mutex<CoreStore>,
    gateway_status: watch::Receiver<GatewayStatusUpdate>,
    /// 本实例拉起的 Gateway；退出时取出并收束。
    gateway: Mutex<Option<Gateway>>,
}

#[tauri::command]
fn gateway_status(host: State<'_, Host>) -> GatewayStatusUpdate {
    host.gateway_status.borrow().clone()
}

#[tauri::command]
fn register_workspace(host: State<'_, Host>, path: String) -> Result<Workspace, String> {
    host.store
        .lock()
        .map_err(|e| e.to_string())?
        .register_workspace(&path)
}

#[tauri::command]
fn list_workspaces(host: State<'_, Host>) -> Result<Vec<Workspace>, String> {
    let store = host.store.lock().map_err(|e| e.to_string())?;
    store
        .workspaces()
        .map_err(|e| format!("读取 Workspace 失败：{e}"))
}

/// 启动：先取得应用数据区独占权，再打开核心库、拉起 Gateway，并把宿主观测到的状态转发给 UI。
fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let area = match AppDataArea::acquire(&app.path().app_data_dir()?) {
        Ok(area) => Arc::new(area),
        // 例如另一个实例已占用应用数据区：本实例尚未打开核心库或拉起 Gateway，直接退出。
        // Tauri 会把 setup 返回的错误变成 panic（abort），所以不经错误返回。
        Err(e) => {
            eprintln!("[durio] {e}；本实例退出");
            std::process::exit(1);
        }
    };
    let store = CoreStore::open(area.clone())?;
    let gateway =
        tauri::async_runtime::block_on(async { Gateway::start(GatewayLaunch::development(area)) });
    tauri::async_runtime::spawn(forward_status(gateway.status(), app.handle().clone()));
    app.manage(Host {
        store: Mutex::new(store),
        gateway_status: gateway.status(),
        gateway: Mutex::new(Some(gateway)),
    });
    Ok(())
}

async fn forward_status(mut status: watch::Receiver<GatewayStatusUpdate>, app: AppHandle) {
    loop {
        let current = status.borrow_and_update().clone();
        let _ = app.emit(EVENT_GATEWAY_STATUS, current);
        if status.changed().await.is_err() {
            return;
        }
    }
}

/// 正常退出时收束本实例拉起的 Gateway。
fn on_run_event(app: &AppHandle, event: RunEvent) {
    if !matches!(event, RunEvent::Exit) {
        return;
    }
    let gateway = app
        .state::<Host>()
        .gateway
        .lock()
        .ok()
        .and_then(|mut g| g.take());
    if let Some(gateway) = gateway {
        tauri::async_runtime::block_on(gateway.shutdown());
    }
}

fn main() {
    tauri::Builder::default()
        .setup(setup)
        .invoke_handler(tauri::generate_handler![
            gateway_status,
            register_workspace,
            list_workspaces
        ])
        .build(tauri::generate_context!())
        .expect("durio 启动失败")
        .run(on_run_event);
}
