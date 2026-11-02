//! 宿主进程的组装：在已取得的应用数据区上打开核心库与 Blob 库、拉起 Gateway、启动 Run 编排与模型中继。
//! Tauri 的 `setup` 只负责取得数据区并把结果交给 UI。

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use durio_protocol::app::GatewayStatusUpdate;
use tokio::sync::watch;

use crate::blob_store::BlobStore;
use crate::data_area::AppDataArea;
use crate::gateway::{Gateway, GatewayLaunch};
use crate::model_service::ModelService;
use crate::run_manager::{RunDeps, RunManager, UiEvent};
use crate::store::CoreStore;
use crate::supervisor::{SupervisorHub, SupervisorLaunch};

pub struct Host {
    pub store: Arc<Mutex<CoreStore>>,
    pub runs: Arc<RunManager>,
    pub gateway_status: watch::Receiver<GatewayStatusUpdate>,
    /// 本实例拉起的 Gateway；退出时取出并收束。
    pub gateway: Mutex<Option<Gateway>>,
}

impl Host {
    /// 取得应用数据区独占权并启动宿主。另一个实例占用数据区时，本实例尚未打开核心库或拉起 Gateway，
    /// 打印原因后以退出码 1 退出（Tauri 会把 setup 返回的错误变成 abort，所以不经错误返回）。
    pub async fn launch(
        data_dir: Result<PathBuf, String>,
        exec_area: PathBuf,
        model: Result<Option<ModelService>, String>,
        notify: Box<dyn Fn(UiEvent) + Send + Sync>,
    ) -> Result<Self, String> {
        let area = data_dir
            .and_then(|dir| AppDataArea::acquire(&dir))
            .unwrap_or_else(|e| {
                eprintln!("[durio] {e}；本实例退出");
                std::process::exit(1);
            });
        Self::start(
            Arc::new(area),
            GatewayLaunch::development,
            SupervisorLaunch::development(exec_area),
            model,
            notify,
        )
        .await
    }

    /// 在当前 Tokio 运行时上启动宿主的各部分。
    pub async fn start(
        area: Arc<AppDataArea>,
        launch: fn(Arc<AppDataArea>) -> GatewayLaunch,
        supervisor: SupervisorLaunch,
        model: Result<Option<ModelService>, String>,
        notify: Box<dyn Fn(UiEvent) + Send + Sync>,
    ) -> Result<Self, String> {
        let store = Arc::new(Mutex::new(CoreStore::open(area.clone())?));
        let gateway = Gateway::start(launch(area.clone()));
        let frames = gateway
            .take_frames()
            .expect("刚拉起的 Gateway 尚未交出帧通道");
        let supervisors = SupervisorHub::start(area.clone(), supervisor)
            .map_err(|e| format!("无法建立执行监督器控制 socket：{e}"))?;
        let runs = RunManager::start(RunDeps {
            store: store.clone(),
            blobs: Arc::new(BlobStore::new(area)),
            supervisors,
            model,
            gateway: gateway.link(),
            frames,
            notify,
        })
        .await
        .map_err(|e| format!("无法启动模型中继：{e}"))?;
        Ok(Self {
            store,
            runs,
            gateway_status: gateway.status(),
            gateway: Mutex::new(Some(gateway)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_launched_host_reports_the_missing_model_service_and_keeps_the_gateway() {
        let data = tempfile::tempdir().unwrap();

        let host = Host::launch(
            Ok(data.path().to_path_buf()),
            data.path().join("exec"),
            Ok(None),
            Box::new(|_| {}),
        )
        .await
        .unwrap();

        assert!(
            host.runs
                .readiness()
                .blocked
                .unwrap()
                .contains("未配置模型服务")
        );
        assert!(data.path().join("core.db").exists());
        let gateway = host.gateway.lock().unwrap().take().unwrap();
        gateway.shutdown().await;
    }
}
