//! 宿主进程的组装：在已取得的应用数据区上打开核心库与 Blob 库、拉起 Gateway、启动 Run 编排与模型中继。
//! Tauri 的 `setup` 只负责取得数据区并把结果交给 UI。

use std::sync::{Arc, Mutex};

use durio_protocol::app::GatewayStatusUpdate;
use tokio::sync::watch;

use crate::blob_store::BlobStore;
use crate::data_area::AppDataArea;
use crate::gateway::{Gateway, GatewayLaunch};
use crate::model_service::ModelService;
use crate::run_manager::{RunDeps, RunManager, UiEvent};
use crate::store::CoreStore;

pub struct Host {
    pub store: Arc<Mutex<CoreStore>>,
    pub runs: Arc<RunManager>,
    pub gateway_status: watch::Receiver<GatewayStatusUpdate>,
    /// 本实例拉起的 Gateway；退出时取出并收束。
    pub gateway: Mutex<Option<Gateway>>,
}

impl Host {
    /// 在当前 Tokio 运行时上启动宿主的各部分。
    pub async fn start(
        area: Arc<AppDataArea>,
        launch: fn(Arc<AppDataArea>) -> GatewayLaunch,
        model: Result<Option<ModelService>, String>,
        notify: Box<dyn Fn(UiEvent) + Send + Sync>,
    ) -> Result<Self, String> {
        let store = Arc::new(Mutex::new(CoreStore::open(area.clone())?));
        let gateway = Gateway::start(launch(area.clone()));
        let frames = gateway
            .take_frames()
            .expect("刚拉起的 Gateway 尚未交出帧通道");
        let runs = RunManager::start(RunDeps {
            store: store.clone(),
            blobs: Arc::new(BlobStore::new(area)),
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
