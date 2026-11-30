//! Run 列表的宿主命令经真实的 Tauri 派发与运行时执行（票 132）。票 123 的教训：只测模块函数发现不了命令占住了
//! 递交它的线程。真实应用里递交命令的是主线程。

use std::sync::Arc;
use std::time::Duration;

use durio_protocol::app::{RunPage, RunSelection};
use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponse};
use tauri::test::{INVOKE_KEY, MockRuntime, mock_builder, mock_context, noop_assets};
use tauri::webview::InvokeRequest;

use super::*;
use crate::data_area::AppDataArea;
use crate::gateway::GatewayLaunch;
use crate::host::Launched;
use crate::model_service::ModelSources;
use crate::store::NewRun;
use crate::supervisor::SupervisorLaunch;

fn binding(run_id: &str) -> durio_protocol::app::ProviderBinding {
    durio_protocol::app::ProviderBinding {
        agent_provider: "pi-sdk".into(),
        sdk_package: "@earendil-works/pi-coding-agent".into(),
        sdk_version: "1.4.0".into(),
        adapter_version: "0.1.0".into(),
        service_id: None,
        model_service: "fake-upstream (test)".into(),
        model_id: "fake-model".into(),
        protocol: "openai-responses".into(),
        upstream_base_url: "http://127.0.0.1:1/v1".into(),
        relay_endpoint: format!("http://127.0.0.1:2/runs/{run_id}/v1"),
        credential_source: None,
        model_source: None,
        parameters: None,
    }
}

struct Fx {
    _data: tempfile::TempDir,
    _cache: tempfile::TempDir,
    _project: tempfile::TempDir,
    app: tauri::App<MockRuntime>,
    webview: tauri::WebviewWindow<MockRuntime>,
    workspace_id: String,
}

fn fx() -> Fx {
    let data = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    let Launched::Ready(host) = tauri::async_runtime::block_on(Host::start(
        Arc::new(AppDataArea::acquire(data.path()).unwrap()),
        GatewayLaunch::development,
        SupervisorLaunch::development(cache.path().join("exec")),
        ModelSources::unconfigured(),
        Box::new(|_| {}),
    ))
    .unwrap() else {
        panic!("a fresh data area starts the host");
    };
    let workspace_id = {
        let mut store = host.workbench.store().lock().unwrap();
        let workspace_id = store
            .register_workspace(project.path().to_str().unwrap())
            .unwrap()
            .id;
        for run_id in ["older", "newer"] {
            store
                .accept_run(NewRun {
                    run_id,
                    workspace_id: &workspace_id,
                    input: "say hi",
                    binding: &binding(run_id),
                })
                .unwrap();
        }
        workspace_id
    };
    let app = mock_builder()
        .manage(*host)
        .invoke_handler(tauri::generate_handler![
            list_runs,
            count_selected_runs,
            task_runs,
            ping
        ])
        .build(mock_context(noop_assets()))
        .unwrap();
    let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    Fx {
        _data: data,
        _cache: cache,
        _project: project,
        app,
        webview,
        workspace_id,
    }
}

impl Drop for Fx {
    fn drop(&mut self) {
        let host = self.app.state::<Host>();
        tauri::async_runtime::block_on(host.shutdown());
    }
}

/// 不碰核心库的异步命令：答复说明运行时还有空闲的工作线程。
#[tauri::command]
async fn ping() -> u8 {
    1
}

fn request(cmd: &str, args: serde_json::Value) -> InvokeRequest {
    InvokeRequest {
        cmd: cmd.into(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: "tauri://localhost".parse().unwrap(),
        body: InvokeBody::Json(args),
        headers: Default::default(),
        invoke_key: INVOKE_KEY.to_string(),
    }
}

/// 在另一条线程（代替主线程）递交命令：返回递交是否在 10 秒内交还了这条线程，以及命令的答复。
/// 核心库在递交期间被占住，递交之后才放开。
fn deliver_while_the_store_is_busy(
    fx: &Fx,
    cmd: &str,
    args: serde_json::Value,
) -> (bool, Result<serde_json::Value, serde_json::Value>) {
    let host = fx.app.state::<Host>();
    let store = host.workbench.store().clone();
    let busy = store.lock().unwrap();
    let request = request(cmd, args);
    let (answer, answered) = std::sync::mpsc::sync_channel(1);
    let (handed_back, returned) = std::sync::mpsc::sync_channel(1);
    let webview = fx.webview.as_ref().clone();
    let delivering = std::thread::spawn(move || {
        webview.on_message(
            request,
            Box::new(move |_, _, response, _, _| answer.send(response).unwrap()),
        );
        handed_back.send(()).unwrap();
    });
    let free = returned.recv_timeout(Duration::from_secs(10)).is_ok();
    drop(busy);
    delivering.join().unwrap();
    let response = match answered.recv_timeout(Duration::from_secs(30)).unwrap() {
        InvokeResponse::Ok(body) => Ok(body.deserialize::<serde_json::Value>().unwrap()),
        InvokeResponse::Err(error) => Err(error.0),
    };
    (free, response)
}

#[test]
fn list_runs_reads_the_store_off_the_thread_that_delivered_the_command() {
    let fx = fx();
    let (free, page) = deliver_while_the_store_is_busy(
        &fx,
        "list_runs",
        serde_json::json!({ "workspaceId": fx.workspace_id, "after": null }),
    );
    assert!(
        free,
        "list_runs held the delivering (main) thread while it waited for the store"
    );
    let page: RunPage = serde_json::from_value(page.unwrap()).unwrap();
    let ids: Vec<&str> = page.runs.iter().map(|run| run.id.as_str()).collect();
    assert_eq!(ids, ["newer", "older"]);
}

#[test]
fn selecting_runs_and_reading_a_task_also_stay_off_the_delivering_thread() {
    let fx = fx();
    let (free, count) = deliver_while_the_store_is_busy(
        &fx,
        "count_selected_runs",
        serde_json::json!({
            "workspaceId": fx.workspace_id,
            "selection": RunSelection::Before { before: i64::MAX },
        }),
    );
    assert!(free, "count_selected_runs held the delivering thread");
    assert_eq!(count.unwrap(), serde_json::json!(2));

    let task_id = fx.app.state::<Host>().runs.runs().unwrap()[0]
        .task_id
        .clone();
    let (free, runs) =
        deliver_while_the_store_is_busy(&fx, "task_runs", serde_json::json!({ "taskId": task_id }));
    assert!(free, "task_runs held the delivering thread");
    let runs = runs.unwrap();
    assert_eq!(runs.as_array().unwrap().len(), 1);
}

#[test]
fn list_runs_waiting_on_a_busy_store_leaves_the_async_runtime_free_for_other_commands() {
    let fx = fx();
    let host = fx.app.state::<Host>();
    let store = host.workbench.store().clone();
    let busy = store.lock().unwrap();
    let workers = std::thread::available_parallelism().unwrap().get() + 1;
    let (answer, answers) = std::sync::mpsc::channel();
    for _ in 0..workers {
        let answer = answer.clone();
        fx.webview.as_ref().clone().on_message(
            request(
                "list_runs",
                serde_json::json!({ "workspaceId": fx.workspace_id, "after": null }),
            ),
            Box::new(move |_, _, response, _, _| {
                let _ = answer.send(matches!(response, InvokeResponse::Ok(_)));
            }),
        );
    }
    let (pong, ponged) = std::sync::mpsc::sync_channel(1);
    fx.webview.as_ref().clone().on_message(
        request("ping", serde_json::json!({})),
        Box::new(move |_, _, _, _, _| {
            let _ = pong.send(());
        }),
    );
    let free = ponged.recv_timeout(Duration::from_secs(10)).is_ok();
    drop(busy);
    let listed = (0..workers)
        .filter(|_| answers.recv_timeout(Duration::from_secs(30)).unwrap())
        .count();
    assert!(
        free,
        "list_runs calls waiting on the store took every runtime worker, another command got no answer"
    );
    assert_eq!(listed, workers);
}

#[test]
fn list_runs_by_project_stays_off_delivering_thread_and_filters_workspaces() {
    let fx = fx();
    let project_id = fx.app.state::<Host>().runs.runs().unwrap()[0]
        .project_id
        .clone();
    let (free, all_page) = deliver_while_the_store_is_busy(
        &fx,
        "list_runs",
        serde_json::json!({ "projectId": project_id, "workspaceId": null, "after": null }),
    );
    assert!(
        free,
        "project list_runs must stay off the delivering thread"
    );
    let all_page: RunPage = serde_json::from_value(all_page.unwrap()).unwrap();
    assert_eq!(all_page.runs.len(), 2);
    assert_eq!(all_page.runs[0].project_id, project_id);

    let (free_filtered, filtered_page) = deliver_while_the_store_is_busy(
        &fx,
        "list_runs",
        serde_json::json!({ "projectId": project_id, "workspaceId": fx.workspace_id, "after": null }),
    );
    assert!(free_filtered);
    let filtered_page: RunPage = serde_json::from_value(filtered_page.unwrap()).unwrap();
    assert_eq!(filtered_page.runs.len(), 2);
}
