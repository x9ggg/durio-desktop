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
        cache_dir: Result<PathBuf, String>,
        model: Result<Option<ModelService>, String>,
        notify: Box<dyn Fn(UiEvent) + Send + Sync>,
    ) -> Result<Self, String> {
        let area = data_dir
            .and_then(|dir| AppDataArea::acquire(&dir))
            .unwrap_or_else(|e| {
                eprintln!("[durio] {e}；本实例退出");
                std::process::exit(1);
            });
        // 执行侧数据区（票 25）：`~/Library/Caches/<identifier>/exec/`，与应用数据区分离。
        let exec_area = cache_dir
            .map(|dir| dir.join("exec"))
            .map_err(|e| format!("无法确定执行侧数据区：{e}"))?;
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
        let tool_reads = gateway
            .take_tool_reads()
            .expect("刚拉起的 Gateway 尚未交出读取通道");
        let supervisors = SupervisorHub::start(area.clone(), supervisor)
            .map_err(|e| format!("无法建立执行监督器控制 socket：{e}"))?;
        let runs = RunManager::start(RunDeps {
            store: store.clone(),
            blobs: Arc::new(BlobStore::new(area)),
            supervisors,
            model,
            gateway: gateway.link(),
            frames,
            tool_reads,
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

impl Host {
    /// 应用退出：收束 Gateway，关闭执行监督器的控制 socket。
    pub async fn shutdown(&self) {
        let gateway = self.gateway.lock().ok().and_then(|mut g| g.take());
        if let Some(gateway) = gateway {
            gateway.shutdown().await;
        }
        self.runs.close_supervisors();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn without_an_execution_area_the_host_does_not_start() {
        let data = tempfile::tempdir().unwrap();

        let launched = Host::launch(
            Ok(data.path().to_path_buf()),
            Err("no cache directory".into()),
            Ok(None),
            Box::new(|_| {}),
        )
        .await;

        let Err(reason) = launched else {
            panic!("the host must not start without an execution area");
        };
        assert!(reason.contains("无法确定执行侧数据区：no cache directory"));
    }

    #[tokio::test]
    async fn a_launched_host_reports_the_missing_model_service_and_keeps_the_gateway() {
        let data = tempfile::tempdir().unwrap();

        let host = Host::launch(
            Ok(data.path().to_path_buf()),
            Ok(data.path().join("cache")),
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
        assert!(data.path().join("run/supervisor.sock").exists());
        host.shutdown().await;
        assert!(host.gateway.lock().unwrap().is_none());
        assert!(
            !data.path().join("run/supervisor.sock").exists(),
            "no control socket is left behind after exit"
        );
    }
}
