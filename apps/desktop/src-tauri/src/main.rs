mod blob_store;
mod data_area;
mod gateway;
mod host;
mod model_service;
mod redact;
mod relay;
mod run_manager;
mod shared;
mod store;
mod supervisor;
#[cfg(test)]
mod test_support;

use durio_protocol::app::{
    AttemptRecords, EVENT_GATEWAY_STATUS, GatewayStatusUpdate, RunDetail, RunReadiness, RunSummary,
    ToolCallRecords, Workspace,
};
use host::Host;
use model_service::ModelService;
use run_manager::UiEvent;
use tauri::{AppHandle, Emitter, Manager, RunEvent, State};
use tokio::sync::watch;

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

#[tauri::command]
fn run_readiness(host: State<'_, Host>) -> RunReadiness {
    host.runs.readiness()
}

#[tauri::command]
fn start_run(
    host: State<'_, Host>,
    workspace_id: String,
    input: String,
) -> Result<RunSummary, String> {
    host.runs.start_run(&workspace_id, &input)
}

#[tauri::command]
fn list_runs(host: State<'_, Host>) -> Result<Vec<RunSummary>, String> {
    host.runs.runs()
}

#[tauri::command]
fn run_detail(host: State<'_, Host>, run_id: String) -> Result<Option<RunDetail>, String> {
    host.runs.run_detail(&run_id)
}

#[tauri::command]
fn attempt_records(host: State<'_, Host>, attempt_id: String) -> Result<AttemptRecords, String> {
    host.runs.attempt_records(&attempt_id)
}

/// 启动：取得应用数据区独占权并启动宿主各部分，把宿主观测到的状态与 Run 事件转发给 UI。
#[tauri::command]
fn tool_call_records(
    host: State<'_, Host>,
    tool_call_id: String,
) -> Result<ToolCallRecords, String> {
    host.runs.tool_call_records(&tool_call_id)
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    // 执行侧数据区（票 25）：`~/Library/Caches/<identifier>/exec/`，与应用数据区分离。
    let exec_area = app.path().app_cache_dir()?.join("exec");
    let host = tauri::async_runtime::block_on(Host::launch(
        app.path().app_data_dir().map_err(|e| e.to_string()),
        exec_area,
        ModelService::from_env(|name| std::env::var(name).ok()),
        Box::new(move |event| emit_ui(&handle, event)),
    ))?;
    tauri::async_runtime::spawn(forward_status(
        host.gateway_status.clone(),
        app.handle().clone(),
    ));
    app.manage(host);
    Ok(())
}

fn emit_ui(app: &AppHandle, event: UiEvent) {
    let (name, payload) = event.into_event();
    let _ = app.emit(name, payload);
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
            list_workspaces,
            run_readiness,
            start_run,
            list_runs,
            run_detail,
            attempt_records,
            tool_call_records
        ])
        .build(tauri::generate_context!())
        .expect("durio 启动失败")
        .run(on_run_event);
}
