//! 宿主进程的组装：在已取得的应用数据区上打开核心库与 Blob 库、拉起 Gateway、启动 Run 编排与模型中继。
//! Tauri 的 `setup` 只负责取得数据区并把结果交给 UI。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use durio_platform::Platform;
use durio_protocol::app::{
    CoreStoreCorruption, FreshStoreCreated, FullBackupCreated, FullBackupInspection,
    FullBackupRestoreOutcome, FullBackupRestoreRefusal, GatewayStatusUpdate, ModelServiceChange,
    ModelServiceChanged, SnapshotRestoreOptions, SnapshotRestored, StartupPhase, StartupReport,
    StorageFullSnapshot, StoreCorruptionSource, StoreIntegrityReport, StoreStartup,
    ToolchainStartup,
};
use tokio::sync::watch;

use crate::blob_store::BlobStore;
use crate::buffers::{Buffers, Notify};
use crate::clone::{CloneDeps, CloneService};
use crate::data_area::AppDataArea;
use crate::editor::Editor;
use crate::execution_gate::{ExecutionGate, PowerEvent};
use crate::file_watch::FileWatch;
use crate::gateway::{Gateway, GatewayLaunch, GatewayOptions, GatewayShutdown};
use crate::git_panel::GitPanel;
use crate::instructions::InstructionsService;
use crate::model_service::ModelSources;
use crate::model_settings::ModelConfig;
use crate::prices::Prices;
use crate::project_files::ProjectFiles;
use crate::replace::ReplaceService;
use crate::restore::Restore;
use crate::review::Review;
use crate::run_manager::{RunDeps, RunManager, UiEvent};
use crate::store::{CoreStore, SCHEMA_VERSION};
use crate::supervisor::{SupervisorHub, SupervisorLaunch};
use crate::terminal::{TerminalDeps, Terminals};
use crate::toolchain::{Locations, Toolchain};
use crate::verification::Verification;
use crate::workspace::{ProtectedDirs, Workbench};

mod boot;
mod quit;
mod shutdown;
pub(crate) use boot::Boot;

/// 启动结果：核心库就绪才有宿主；否则只有启动诊断，Gateway 与执行都未开始。
pub enum Launched {
    Ready(Box<Host>),
    Blocked(Box<BlockedStartup>),
}

/// 核心库损坏或无法打开／读取版本（票 152）：被替换的核心库移旁带 `-corrupt` 后缀，且允许「新建空库」。
fn is_corrupt_startup(store: &StoreStartup) -> bool {
    matches!(
        store,
        StoreStartup::Damaged { .. }
            | StoreStartup::Unreadable { .. }
            | StoreStartup::VersionUnreadable { .. }
    )
}

/// 启动页是否提供迁移前快照恢复（票 115／152）；启动报告与恢复命令共用同一判定。
fn offers_snapshot_restore(store: &StoreStartup) -> bool {
    matches!(
        store,
        StoreStartup::NewerSchema { .. } | StoreStartup::MigrationFailed { .. }
    ) || is_corrupt_startup(store)
}

/// 启动页是否提供从完整备份恢复（票 152）；启动报告与恢复命令共用同一判定。
fn offers_full_backup_restore(store: &StoreStartup) -> bool {
    match store {
        StoreStartup::Ready { .. } | StoreStartup::StorageUnavailable { .. } => false,
        StoreStartup::NewerSchema { .. }
        | StoreStartup::MigrationFailed { .. }
        | StoreStartup::Damaged { .. }
        | StoreStartup::Unreadable { .. }
        | StoreStartup::VersionUnreadable { .. }
        | StoreStartup::SnapshotFailed { .. }
        | StoreStartup::WriteOpenFailed { .. } => true,
    }
}

/// 启动页是否提供「新建空库（历史不可用）」（票 152）；仅损坏或无法读取核心库时允许。
fn offers_fresh_store(store: &StoreStartup) -> bool {
    is_corrupt_startup(store)
}

/// 被阻止的启动：仍持有应用数据区，直到应用退出。
pub struct BlockedStartup {
    pub report: StartupReport,
    area: Arc<AppDataArea>,
    model: Arc<ModelSources>,
    /// 序列化快照恢复、完整备份恢复与新建空库，防止并发写入 `core.db.partial` 与移旁竞态（票 151／152）。
    restore_lock: Arc<tokio::sync::Mutex<()>>,
    /// 本次启动受阻页是否已显式完成移旁恢复／新建空库：为真时退出不再把旧损坏异常标记写回覆盖（票 152）。
    recovered: Arc<AtomicBool>,
}

impl BlockedStartup {
    pub fn shutdown(&self) {
        if self.recovered.load(Ordering::SeqCst) {
            if let Err(error) = self.area.exit_cleanly() {
                eprintln!("[durio] {error}");
            }
        } else {
            self.area.exit_blocked();
        }
    }

    /// 磁盘空间不足或底层存储 I/O 受阻时的安全重试重启准备：保持非干净退出标记（不抹除原库或账本），
    /// 供外层调用 `app.request_restart()` 重新走只读核对与启动流程（票 171）。
    pub fn prepare_retry_restart(&self) -> Result<(), String> {
        if !matches!(self.report.store, StoreStartup::StorageUnavailable { .. }) {
            return Err("当前启动受阻状态无需使用存储重试重启入口".into());
        }
        self.area.exit_blocked();
        Ok(())
    }

    fn backup_parts(&self) -> (Arc<AppDataArea>, Arc<ModelSources>, bool) {
        (
            self.area.clone(),
            self.model.clone(),
            is_corrupt_startup(&self.report.store),
        )
    }

    /// 纯只读检验完整备份（票 151，供启动受阻页与票 152 恢复入口共用）。
    pub async fn inspect_full_backup(
        &self,
        backup_dir: &Path,
    ) -> Result<FullBackupInspection, String> {
        let (area, model, _) = self.backup_parts();
        let backup_path = backup_dir.to_path_buf();
        tokio::task::spawn_blocking(move || {
            crate::full_backup::inspect_backup(&backup_path, &area, SCHEMA_VERSION, &model)
        })
        .await
        .map_err(|e| format!("检验完整备份任务未完成：{e}"))?
    }

    /// 从完整备份恢复（票 151／152）：与快照恢复及新建空库共用序列化互斥锁，避免并发写 `core.db.partial`。
    pub async fn restore_from_full_backup(
        &self,
        backup_dir: &Path,
    ) -> Result<FullBackupRestoreOutcome, String> {
        if !offers_full_backup_restore(&self.report.store) {
            return Ok(FullBackupRestoreOutcome::Refused {
                reason: FullBackupRestoreRefusal::Busy {
                    detail: "当前启动状态不提供从完整备份恢复".into(),
                },
            });
        }
        let Ok(guard) = self.restore_lock.clone().try_lock_owned() else {
            return Ok(FullBackupRestoreOutcome::Refused {
                reason: FullBackupRestoreRefusal::Busy {
                    detail: "已有一次恢复操作正在进行，请稍候".into(),
                },
            });
        };
        if self.recovered.load(Ordering::SeqCst) {
            return Ok(FullBackupRestoreOutcome::Refused {
                reason: FullBackupRestoreRefusal::Busy {
                    detail: "恢复已完成，应用正在重启，请勿重复操作".into(),
                },
            });
        }
        let (area, model, corrupt_suffix) = self.backup_parts();
        let recovered = self.recovered.clone();
        let backup_path = backup_dir.to_path_buf();
        let outcome = tokio::task::spawn_blocking(move || {
            let _guard = guard;
            // 票 176：即使 core.db 损坏或不可读，也须经 jobs/live-registry.json 拦截活跃脱离后台作业。
            let detached_blockers = crate::detached_jobs::live_detached_job_blockers(
                &area,
                &durio_platform::current(),
            )?;
            if !detached_blockers.is_empty() {
                return Ok::<_, String>(FullBackupRestoreOutcome::Refused {
                    reason: FullBackupRestoreRefusal::ActiveExecutions {
                        blockers: detached_blockers,
                    },
                });
            }
            let blobs = BlobStore::new(area.clone());
            let outcome = crate::full_backup::restore_backup(
                &area,
                &blobs,
                &backup_path,
                SCHEMA_VERSION,
                &model,
                corrupt_suffix,
            )?;
            if matches!(outcome, FullBackupRestoreOutcome::Restored { .. }) {
                if let Err(error) = area.exit_cleanly() {
                    eprintln!("[durio] {error}");
                }
                recovered.store(true, Ordering::SeqCst);
            }
            Ok::<_, String>(outcome)
        })
        .await
        .map_err(|e| format!("从完整备份恢复任务未完成：{e}"))??;
        Ok(outcome)
    }

    #[cfg(test)]
    pub(crate) fn lock_restore_for_test(&self) -> tokio::sync::OwnedMutexGuard<()> {
        self.restore_lock
            .clone()
            .try_lock_owned()
            .expect("test restore lock should be uncontended")
    }

    fn offers_snapshot_restore(&self) -> Result<(), String> {
        if offers_snapshot_restore(&self.report.store) {
            Ok(())
        } else {
            Err("当前启动受阻状态不提供迁移前快照恢复".into())
        }
    }

    pub fn snapshot_restore_options(&self) -> Result<SnapshotRestoreOptions, String> {
        self.offers_snapshot_restore()?;
        crate::snapshot_restore::options(&self.area, SCHEMA_VERSION)
    }

    /// 恢复的结果追加到宿主日志；之后由调用者重新走启动流程。
    pub fn restore_snapshot(&self, name: &str) -> Result<SnapshotRestored, String> {
        let Ok(_guard) = self.restore_lock.try_lock() else {
            return Err("已有一次恢复操作正在进行，请稍候".into());
        };
        self.offers_snapshot_restore()?;
        if self.recovered.load(Ordering::SeqCst) {
            return Err("恢复已完成，应用正在重启，请勿重复操作".into());
        }
        // 票 176：存在活跃脱离后台作业或受损活作业登记时禁止快照恢复。
        let detached_blockers = crate::detached_jobs::live_detached_job_blockers(
            &self.area,
            &durio_platform::current(),
        )?;
        if !detached_blockers.is_empty() {
            return Err(crate::detached_jobs::format_live_job_block_error(
                &detached_blockers,
            ));
        }
        let corrupt_suffix = is_corrupt_startup(&self.report.store);
        let result = crate::snapshot_restore::restore_with_suffix(
            &self.area,
            name,
            SCHEMA_VERSION,
            corrupt_suffix,
        );
        let mut record = serde_json::json!({
            "at": crate::shared::now_millis(),
            "event": "snapshot-restore",
            "name": name,
            "corruptSuffix": corrupt_suffix,
        });
        match &result {
            Ok(restored) => record["restored"] = serde_json::json!(restored),
            Err(detail) => record["failed"] = serde_json::json!(detail),
        }
        if let Err(problem) = append_host_log(&self.area, record) {
            eprintln!("[durio] {problem}");
        }
        if result.is_ok() {
            if let Err(error) = self.area.exit_cleanly() {
                eprintln!("[durio] {error}");
            }
            self.recovered.store(true, Ordering::SeqCst);
        }
        result
    }

    /// 新建空库（历史不可用）（票 152、票 19 Q13）：仅损坏或无法读取核心库时允许。
    /// 将受损 `core.db`（含附属文件）移旁至 `replaced/core-<ms>-corrupt/`，不触碰 `blobs/`、`backups/`、`ledger/`，
    /// 清除 `exit.marker` 并记宿主日志 `"fresh-store-reset"`，随后由调用方触发应用重启。
    pub async fn create_fresh_store(&self) -> Result<FreshStoreCreated, String> {
        if !offers_fresh_store(&self.report.store) {
            return Err("只有核心库损坏或无法读取时才允许新建空库".into());
        }
        let Ok(guard) = self.restore_lock.clone().try_lock_owned() else {
            return Err("已有一次恢复操作正在进行，请稍候".into());
        };
        if self.recovered.load(Ordering::SeqCst) {
            return Err("恢复已完成，应用正在重启，请勿重复操作".into());
        }
        let area = self.area.clone();
        let recovered = self.recovered.clone();
        let result = tokio::task::spawn_blocking(move || {
            let _guard = guard;
            // 票 176：存在活跃脱离后台作业或受损活作业登记时禁止新建空库。
            let detached_blockers = crate::detached_jobs::live_detached_job_blockers(
                &area,
                &durio_platform::current(),
            )?;
            if !detached_blockers.is_empty() {
                return Err(crate::detached_jobs::format_live_job_block_error(
                    &detached_blockers,
                ));
            }
            let res = crate::snapshot_restore::sideline_for_fresh_store(&area);
            if res.is_ok() {
                recovered.store(true, Ordering::SeqCst);
            }
            res
        })
        .await
        .map_err(|e| format!("新建空库任务未完成：{e}"))?;
        let mut record = serde_json::json!({
            "at": crate::shared::now_millis(),
            "event": "fresh-store-reset",
        });
        match &result {
            Ok(created) => record["created"] = serde_json::json!(created),
            Err(detail) => record["failed"] = serde_json::json!(detail),
        }
        if let Err(problem) = append_host_log(&self.area, record) {
            eprintln!("[durio] {problem}");
        }
        result
    }
}

/// 启动结果交给 UI 的去处（Tauri 的托管状态）。
pub trait Register {
    /// 启动诊断：两种结果都登记，启动被阻止时它是 UI 唯一可读的状态。
    fn startup(&self, report: StartupReport);
    /// 宿主就绪：登记宿主，并转发它观测到的 Gateway 状态。
    fn host(&self, host: Box<Host>);
    /// 启动被阻止：留住数据区直到应用退出，不注册宿主（依赖宿主的命令不可用）。
    fn blocked(&self, blocked: BlockedStartup);
}

impl Launched {
    pub fn register(self, to: &impl Register) {
        match self {
            Launched::Ready(host) => {
                let report = host.startup.clone();
                to.host(host);
                to.startup(report);
            }
            Launched::Blocked(blocked) => {
                let report = blocked.report.clone();
                to.blocked(*blocked);
                to.startup(report);
            }
        }
    }
}

pub struct Host {
    /// 维护作业（票 126）；收束或损坏停写时停下。
    maintenance: tokio::task::AbortHandle,
    /// 核心库运行中损坏停写闸门（票 152、票 19 Q13、D2），与 `CoreStore` 共享单源状态。
    corruption: Arc<crate::store::StoreCorruptionGate>,
    /// 全局磁盘空间不足门禁（票 171），与 `CoreStore`/`BlobStore`/`RunManager`/`Relay`/`Terminals` 共用单源状态。
    storage_full: Arc<crate::storage_gate::StorageFullGate>,
    /// 满盘撤权无法落盘时的本地不可绕过隔离状态（票 171），与 `CoreStore` 共享单源状态。
    quarantine: Arc<crate::storage_gate::RevocationQuarantine>,
    pub(crate) lifecycle: Arc<crate::lifecycle::Lifecycle>,
    /// 本次启动对数据区与核心库做了什么。
    pub startup: StartupReport,
    area: Arc<AppDataArea>,
    /// 与后台维护作业共享的唯一 BlobStore 实例，保证备份与恢复持 `export_hold()` 同源协调（票 151）。
    blobs: Arc<BlobStore>,
    /// 序列化完整备份创建与恢复操作，防止 `VACUUM INTO` 快照、恢复移旁与退出交错（票 151）。
    full_backup_op: Arc<tokio::sync::Mutex<()>>,
    /// 工作台的「打开文件夹」与当前 Workspace（票 49）；核心库经它与 Run 编排访问。
    pub workbench: Arc<Workbench>,
    /// 打开、编辑并保存当前 Workspace 的文件（票 50）。
    pub editor: Arc<Editor>,
    /// 未保存缓冲的草稿与宿主写入前的门控（票 51）。
    pub buffers: Arc<Buffers>,
    /// 当前 Workspace 的文件监听（票 51）。
    pub files: Arc<FileWatch>,
    /// 文件树、用户文件操作、快速打开与全局搜索（票 52）。
    pub project: Arc<ProjectFiles>,
    /// 全局替换、两段式手动代码检查点与撤销替换（票 157）。
    pub replace: Arc<ReplaceService>,
    /// 系统 `git clone` 仓库克隆服务（票 159）。
    pub clone: Arc<CloneService>,
    /// 项目工具链的发现、登记与核对（票 54）；随包 Node 不在其中。
    pub toolchain: Arc<Toolchain>,
    /// 模型服务设置与新 Run 此刻会选用的服务（票 69、票 70）。
    pub model: Arc<ModelConfig>,
    /// 全局指令、Workspace 说明文件统一解析与按文件开关管理（票 155）。
    pub instructions: Arc<InstructionsService>,
    pub runs: Arc<RunManager>,
    /// 用户在工作台运行的终端（票 64）。
    pub terminals: Arc<Terminals>,
    pub git_panel: Arc<GitPanel>,
    /// 按实际版本审阅与接受 Change Batch 的改动（票 62）。
    pub review: Arc<Review>,
    /// 拒绝改动：按检查点恢复（票 63），与 Run 共用写入归属。
    pub restore: Arc<Restore>,
    /// Verification Plan 的查看与调整、检查证据与问题条目（票 67）。
    pub verification: Arc<Verification>,
    /// 用户维护的参考价格规则与汇率（票 75）。
    pub prices: Arc<Prices>,
    /// 追踪内容清理（票 129）。
    pub cleanup: Arc<crate::trace_cleanup::TraceCleanup>,
    /// Workspace 移除、项目存储占用统计与项目彻底清除（票 149）。
    pub project_erasure: Arc<crate::project_erasure::ProjectErasure>,
    pub gateway_status: watch::Receiver<GatewayStatusUpdate>,
    /// 本实例拉起的 Gateway；退出时取出并收束。
    pub gateway: Arc<Mutex<Option<Gateway>>>,
    /// 最终关闭幂等：并发或重复退出共享同一批真实结果，不能在 Gateway 已取走后误报干净。
    shutdown_result: Mutex<Option<shutdown::Completion>>,
    #[cfg(test)]
    shutdown_after_take: Mutex<
        Option<(
            tokio::sync::oneshot::Sender<()>,
            tokio::sync::oneshot::Receiver<()>,
        )>,
    >,
    #[cfg(test)]
    shutdown_before_take: Mutex<Option<shutdown::TestGate>>,
    #[cfg(test)]
    quit_before_commit: Mutex<Option<shutdown::TestGate>>,
    #[cfg(test)]
    quit_after_stop: Mutex<Option<shutdown::TestGate>>,
    #[cfg(test)]
    quit_after_refresh:
        Mutex<Option<shutdown::TestGate<Vec<durio_protocol::lifecycle::QuitResource>>>>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ShutdownReport {
    pub gateway: GatewayShutdown,
    pub supervisors: crate::supervisor::SupervisorReport,
    pub problems: Vec<String>,
}

impl Host {
    /// 变更模型服务的使用状态（票 70）：由 Run 编排在发送边界生效，再读回设置交给界面。
    pub fn change_model_service(
        runs: &Arc<RunManager>,
        model: &ModelConfig,
        change: ModelServiceChange,
    ) -> Result<ModelServiceChanged, String> {
        let affected_runs = runs.change_model_service(change)?;
        Ok(ModelServiceChanged {
            view: model.view()?,
            affected_runs,
        })
    }

    /// 宿主电源事件入口（供 macOS `native_power.rs` 与确定性自动化测试共用，票 175）。
    pub fn handle_power_event(&self, event: PowerEvent) {
        self.runs.handle_power_event(event);
    }

    #[cfg(test)]
    pub(crate) fn area_for_test(&self) -> &Arc<AppDataArea> {
        &self.area
    }

    #[cfg(test)]
    pub async fn launch(
        data_dir: Result<PathBuf, String>,
        cache_dir: Result<PathBuf, String>,
        model: ModelSources,
        notify: Box<dyn Fn(UiEvent) + Send + Sync>,
    ) -> Result<Launched, String> {
        let area = data_dir.and_then(|dir| AppDataArea::acquire(&dir))?;
        Self::launch_claimed(Arc::new(area), cache_dir, model, notify, &Boot::new()).await
    }

    pub async fn launch_claimed(
        area: Arc<AppDataArea>,
        cache_dir: Result<PathBuf, String>,
        model: ModelSources,
        notify: Box<dyn Fn(UiEvent) + Send + Sync>,
        boot: &Boot,
    ) -> Result<Launched, String> {
        // 持有数据区的启动先清理日志，再做之后任何可能失败的准备：失败时诊断窗口仍持有数据区（票 74）。
        crate::diagnostics::maintain_retention(&area);
        // 执行侧数据区（票 25）：`~/Library/Caches/<identifier>/exec/`，与应用数据区分离。
        let exec_area = cache_dir
            .map(|dir| dir.join("exec"))
            .map_err(|e| format!("无法确定执行侧数据区：{e}"))?;
        let executable =
            std::env::current_exe().map_err(|e| format!("无法定位宿主可执行文件：{e}"))?;
        Self::start_in_account(
            area,
            |area| GatewayLaunch::application(area, &executable),
            SupervisorLaunch::alongside_host(exec_area, &executable),
            model,
            notify,
            None,
            boot,
        )
        .await
    }

    /// 在当前 Tokio 运行时上启动宿主的各部分。模型服务在每次受理新 Run 时按已保存的设置（或开发接缝）选用（票 70）。
    #[cfg(test)]
    pub async fn start(
        area: Arc<AppDataArea>,
        launch: impl FnOnce(Arc<AppDataArea>) -> GatewayLaunch,
        supervisor: SupervisorLaunch,
        model: ModelSources,
        notify: Box<dyn Fn(UiEvent) + Send + Sync>,
    ) -> Result<Launched, String> {
        crate::diagnostics::maintain_retention(&area);
        let home = area.root().join("synthetic-account-home");
        std::fs::create_dir_all(&home).map_err(|error| error.to_string())?;
        Self::start_in_account(
            area,
            launch,
            supervisor,
            model,
            notify,
            Some(home),
            &Boot::new(),
        )
        .await
    }

    #[cfg(test)]
    pub(crate) async fn start_with_home(
        area: Arc<AppDataArea>,
        launch: fn(Arc<AppDataArea>) -> GatewayLaunch,
        supervisor: SupervisorLaunch,
        model: ModelSources,
        notify: Box<dyn Fn(UiEvent) + Send + Sync>,
        home: PathBuf,
    ) -> Result<Launched, String> {
        crate::diagnostics::maintain_retention(&area);
        Self::start_in_account(
            area,
            launch,
            supervisor,
            model,
            notify,
            Some(home),
            &Boot::new(),
        )
        .await
    }

    async fn start_in_account(
        area: Arc<AppDataArea>,
        launch: impl FnOnce(Arc<AppDataArea>) -> GatewayLaunch,
        supervisor: SupervisorLaunch,
        model: ModelSources,
        notify: Box<dyn Fn(UiEvent) + Send + Sync>,
        test_home: Option<PathBuf>,
        boot: &Boot,
    ) -> Result<Launched, String> {
        // 迁移可能写库很久：放到阻塞线程上，被进度唤醒的启动页等待者才不会困在这条工作线程上（票 123）。
        let opened = {
            let (area, boot) = (area.clone(), boot.clone());
            tokio::task::spawn_blocking(move || {
                CoreStore::open_reporting(area, &|progress| boot.migration(progress))
            })
            .await
            .expect("打开核心库的任务不会 panic")
        };
        let store_startup = match &opened {
            Ok((_, ready)) => ready.clone(),
            Err(blocked) => blocked.clone(),
        };
        let mut startup = StartupReport {
            data_area: area.root().display().to_string(),
            previous_exit: area.previous_exit().clone(),
            snapshot_restore: offers_snapshot_restore(&store_startup),
            full_backup_restore: offers_full_backup_restore(&store_startup),
            fresh_store_reset: offers_fresh_store(&store_startup),
            store: store_startup,
            ledger_replay: None,
            isolation: None,
            gateway: None,
            toolchain: None,
        };
        let Ok((mut store, _)) = opened else {
            // 核心库未就绪：不拉起 Gateway、监督器或中继（票 21 启动步骤 ② 阻止进入主界面）。
            log_startup(&area, &startup);
            let model = Arc::new(model.with_known_secrets(area.logs().secrets.clone()));
            return Ok(Launched::Blocked(Box::new(BlockedStartup {
                report: startup,
                area,
                model,
                restore_lock: Arc::new(tokio::sync::Mutex::new(())),
                recovered: Arc::new(AtomicBool::new(false)),
            })));
        };
        let storage_full = store.storage_full();
        let quarantine = store.quarantine();
        let blobs = Arc::new(BlobStore::with_storage_full(
            area.clone(),
            storage_full.clone(),
        ));
        // 上次中断的导出留在私有暂存里的材料（评审修复 P-9）：数据区由本进程独占，上次的宿主已终止。
        crate::trace_export::clear_staging(&area);
        // 票 129：快照恢复后的第一次启动，在受理命令之前按撤销与清除账本重放晚于快照的清除；票 116 的标记随后才清除。
        startup.ledger_replay =
            crate::snapshot_restore::replay_ledger_after_restore(&area, &mut store, &blobs)?;
        // 票 116：快照恢复后的第一次启动，迁移完成、进入主界面之前停用恢复出的保存规则，恰好一次。
        crate::snapshot_restore::disable_rules_after_restore(&area, &mut store)?;
        // 票 171：启动时先将上次满盘未落盘的本地撤权隔离条目重放至账本与核心库；若仍因满盘失败则继续保留内存与文件封禁。
        let _ = quarantine.reconcile_into(&mut store);
        // 票 171：启动后对应用数据区卷执行一次轻量 statfs 预检，若空间低于阈值即激活全局门禁。
        let _ = storage_full.preflight_app_data();
        let model = Arc::new(model.with_known_secrets(area.logs().secrets.clone()));
        let corruption = store.corruption();
        let store = Arc::new(Mutex::new(store));
        let model_config = Arc::new(ModelConfig::new(store.clone(), model.clone()));
        let instructions = Arc::new(InstructionsService::new(store.clone(), model.clone()));
        // 禁区按账户记录中的主目录与本数据区核对（票 49），不受 HOME 环境变量影响。
        let home = test_home.map(Ok).unwrap_or_else(|| {
            durio_platform::current()
                .user_home()
                .map_err(|e| format!("无法确定用户主目录：{e}"))
        })?;
        let protected = ProtectedDirs::new(&home, area.root());
        let workbench = Arc::new(Workbench::new(store.clone(), protected));
        let gateway_launch = launch(area.clone());
        let toolchain = Arc::new(Toolchain::new(
            store.clone(),
            Locations::system(
                home.clone(),
                area.root(),
                gateway_launch.program.clone(),
                crate::supervisor::substitute_home(&supervisor.exec_area),
            ),
        ));
        let notify: Notify = Arc::from(notify);
        let buffers = Buffers::new(store.clone(), notify.clone());
        let files = Arc::new(FileWatch::new(notify.clone()));
        boot.step(StartupPhase::Isolation);
        let clone_home = home.clone();
        let execution_gate = Arc::new(ExecutionGate::new());
        let supervisors = Arc::new(SupervisorHub::start_with_gate(
            area.clone(),
            supervisor,
            home,
            execution_gate.clone(),
        ));
        let lifecycle = supervisors.lifecycle.clone();
        // 启动时一次隔离自检（票 25）：未通过时照常进入工作台，只是不开始新 Run、不执行命令。
        startup.isolation = Some(supervisors.self_check().await);
        boot.step(StartupPhase::Gateway);
        let gateway = Gateway::start_with_options(
            gateway_launch,
            GatewayOptions {
                execution_gate,
                require_host_reconcile: true,
                ..GatewayOptions::default()
            },
        );
        startup.gateway = Some(gateway.startup().await);
        boot.step(StartupPhase::Toolchain);
        startup.toolchain = Some(match toolchain.view() {
            Ok(view) => ToolchainStartup::Checked { view },
            Err(detail) => ToolchainStartup::Unavailable { detail },
        });
        log_startup(&area, &startup);
        let frames = gateway
            .take_frames()
            .expect("刚拉起的 Gateway 尚未交出帧通道");
        let tool_reads = gateway
            .take_tool_reads()
            .expect("刚拉起的 Gateway 尚未交出读取通道");
        let review = Arc::new(Review::new(store.clone(), blobs.clone()));
        let verification = Arc::new(Verification::new(
            store.clone(),
            blobs.clone(),
            toolchain.clone(),
        ));
        let prices = Arc::new(Prices::new(store.clone()));
        let writes = crate::write_lease::WriteCoordinator::new();
        let terminals = Terminals::new(TerminalDeps {
            store: store.clone(),
            supervisors: supervisors.clone(),
            toolchain: toolchain.clone(),
            workbench: workbench.clone(),
            writes: writes.clone(),
            notify: notify.clone(),
            open_url: Arc::new(|url| {
                durio_platform::current().open_externally(std::path::Path::new(url), false)
            }),
        });
        let restore_parts = (store.clone(), blobs.clone(), buffers.clone());
        let replace_store = store.clone();
        let panel_parts = (workbench.clone(), blobs.clone());
        let maintenance_parts = (store.clone(), blobs.clone());
        let cleanup = Arc::new(crate::trace_cleanup::TraceCleanup::new(
            store.clone(),
            blobs.clone(),
            area.clone(),
        ));
        let project_erasure = Arc::new(crate::project_erasure::ProjectErasure::new(
            store.clone(),
            blobs.clone(),
            area.clone(),
            files.clone(),
        ));
        let notify_for_corruption = notify.clone();
        let notify_for_storage_full = notify.clone();
        let notify_for_clone = notify.clone();
        let clone_store = store.clone();
        let runs = RunManager::start(RunDeps {
            store,
            blobs: blobs.clone(),
            supervisors: supervisors.clone(),
            toolchain: toolchain.clone(),
            writes: writes.clone(),
            buffers: buffers.clone(),
            terminals: terminals.clone(),
            model,
            retry: crate::relay::RetryPolicy::DEFAULT,
            gateway: gateway.link(),
            frames,
            tool_reads,
            notify: Box::new(move |event| notify(event)),
        })
        .await;
        let runs = match runs {
            Ok(runs) => runs,
            Err(error) => return Err(fail_run_startup(&supervisors, gateway, error).await),
        };
        let project = Arc::new(ProjectFiles::new(
            workbench.clone(),
            writes.clone(),
            Box::new(|path| durio_platform::current().move_to_trash(path)),
        ));
        let replace = {
            let busy_runs = runs.clone();
            Arc::new(ReplaceService::new(
                replace_store,
                blobs.clone(),
                workbench.clone(),
                project.clone(),
                buffers.clone(),
                writes.clone(),
                Arc::new(move |ws_id| busy_runs.busy_files(ws_id)),
            ))
        };
        {
            let replace = replace.clone();
            if let Err(err) = tokio::task::spawn_blocking(move || replace.reconcile_pending())
                .await
                .map_err(|e| format!("核对悬停全局替换任务失败：{e}"))
                .and_then(std::convert::identity)
            {
                eprintln!("[durio] 核对悬停全局替换记录失败：{err}");
            }
        }
        let clone = CloneService::new(CloneDeps {
            store: clone_store,
            workbench: workbench.clone(),
            toolchain: toolchain.clone(),
            known_secrets: area.logs().secrets.clone(),
            lifecycle: lifecycle.clone(),
            notify: notify_for_clone,
            home: clone_home,
        });
        {
            let clone = clone.clone();
            if let Err(err) = tokio::task::spawn_blocking(move || clone.reconcile_unfinished())
                .await
                .map_err(|e| format!("核对未收束仓库克隆任务失败：{e}"))
                .and_then(|res| res.map(|_| ()))
            {
                eprintln!("[durio] 核对未收束仓库克隆记录失败：{err}");
            }
        }
        let git_panel = GitPanel::new(
            panel_parts.0,
            supervisors.clone(),
            toolchain.clone(),
            panel_parts.1,
            writes.clone(),
        );
        // 票 126：核心库已就绪、宿主即将开放时开始维护作业；启动被阻止时不会走到这里。
        let maintenance = crate::maintenance::Maintenance::new(
            maintenance_parts.0,
            maintenance_parts.1,
            area.clone(),
            Arc::new(crate::shared::now_millis),
        )
        .start();
        corruption.attach_runtime(maintenance.clone(), notify_for_corruption);
        storage_full.attach_notify(notify_for_storage_full);
        Ok(Launched::Ready(Box::new(Self {
            maintenance,
            corruption,
            storage_full,
            quarantine,
            lifecycle,
            startup,
            area,
            blobs,
            full_backup_op: Arc::new(tokio::sync::Mutex::new(())),
            editor: Arc::new(Editor::new(workbench.clone(), writes.clone())),
            project,
            replace,
            clone,
            buffers,
            files,
            workbench,
            toolchain,
            model: model_config,
            instructions,
            review,
            verification,
            prices,
            cleanup,
            project_erasure,
            restore: Arc::new(Restore::new(
                restore_parts.0,
                restore_parts.1,
                restore_parts.2,
                writes,
            )),
            runs,
            terminals,
            git_panel,
            gateway_status: gateway.status(),
            gateway: Arc::new(Mutex::new(Some(gateway))),
            shutdown_result: Mutex::new(None),
            #[cfg(test)]
            shutdown_after_take: Mutex::new(None),
            #[cfg(test)]
            shutdown_before_take: Mutex::new(None),
            #[cfg(test)]
            quit_before_commit: Mutex::new(None),
            #[cfg(test)]
            quit_after_stop: Mutex::new(None),
            #[cfg(test)]
            quit_after_refresh: Mutex::new(None),
        })))
    }
}

/// 宿主无法开放时先收回已经启动的子进程，之后才向 UI 发布失败。
async fn fail_run_startup(
    supervisors: &SupervisorHub,
    gateway: Gateway,
    error: std::io::Error,
) -> String {
    supervisors.close();
    let (gateway, supervisor) = tokio::join!(gateway.shutdown(), supervisors.wait_completion());
    let problems = gateway.problems().into_iter().chain(supervisor.problems());
    let mut detail = format!("无法启动执行管理：{error}");
    for problem in problems {
        detail.push('；');
        detail.push_str(&problem);
    }
    detail
}

/// 每次启动的结果追加一行到宿主日志（票 21：JSON Lines），不改写之前的记录。
/// 日志写不了不影响启动：同样内容已在启动诊断里，这里只报告。
fn log_startup(area: &AppDataArea, startup: &StartupReport) {
    let record = serde_json::json!({
        "at": crate::shared::now_millis(),
        "event": "startup",
        "startup": startup,
    });
    if let Err(problem) = append_host_log(area, record) {
        eprintln!("[durio] {problem}");
    }
}

pub(crate) fn append_host_log(area: &AppDataArea, record: serde_json::Value) -> Result<(), String> {
    let log = &area.logs().host;
    log.prepare()
        .and_then(|()| log.append(record, true))
        .map_err(|error| format!("无法写入宿主日志 {}：{error}", log.path().display()))
}

impl Host {
    pub(crate) fn request_quit(&self) -> Result<durio_protocol::lifecycle::QuitView, String> {
        // 票 173：打开退出面板前即冻结队列调度，避免审查期间已有 Run 自然结束时释放槽位并启动排队项。
        self.runs.freeze_queue_for_quit();
        match self.quit_resources() {
            Ok(resources) => {
                let view = self.lifecycle.request(resources);
                if view.phase == durio_protocol::lifecycle::QuitPhase::Idle {
                    self.runs.unfreeze_queue_after_quit();
                }
                Ok(view)
            }
            Err(err) => {
                self.runs.unfreeze_queue_after_quit();
                Err(err)
            }
        }
    }

    #[cfg(test)]
    pub(crate) async fn simulate_crash_for_test(self: Box<Self>) {
        // 先将全部存活后台作业的监督器置为崩溃脱离态，避免通道收束杀死已武装的脱离监督器。
        self.maintenance.abort();
        self.runs.cancel_wake_reconcile();
        self.terminals.simulate_crash_detach_all_jobs_for_test();
        let gateway = crate::shared::unpoisoned(&self.gateway).take();
        if let Some(gateway) = gateway {
            let _ = gateway.shutdown().await;
        }
        self.runs.close_supervisors();
        let _ = self.terminals.force_close();
        let _ = self.runs.supervisor_completion().await;
        let _ = self.git_panel.wait_completion().await;
        let _ = self.clone.shutdown().await;
        let _ = self.runs.relay_completion(true).await;
        let _ = self.runs.wait_drive(true).await;
        let _ = self.runs.finish_background(true).await;
        // 故意不调用 area.exit_cleanly()，使下次启动按异常退出进入崩溃恢复路径。
        drop(self);
        tokio::task::yield_now().await;
    }

    /// 第一次确认先受理原有活动的停止；Gateway 与其余控制面继续呈现真实状态。
    pub(crate) async fn confirm_quit(
        &self,
        id: &str,
    ) -> Result<durio_protocol::lifecycle::QuitView, String> {
        let (view, targets) = self
            .lifecycle
            .begin_stop_with(id, || self.request_quit_stops())?;
        let Some(targets) = targets else {
            return Ok(view);
        };
        #[cfg(test)]
        {
            let seam = crate::shared::unpoisoned(&self.quit_after_stop).take();
            if let Some((entered, release)) = seam {
                let _ = entered.send(());
                let _ = release.await;
            }
        }
        self.wait_quit_resources(id, targets).await
    }

    fn request_quit_stops(&self) -> Result<quit::Targets, String> {
        // 票 173：先冻结队列调度再取消未交出排队项、再停 Run，确保释放槽位绝不启动新排队项。
        self.runs.freeze_queue_for_quit();
        let mut targets = self.quit_targets()?;
        let mut problems = Vec::new();
        if let Err(problem) = self
            .runs
            .cancel_queued_for_quit("应用正在退出，排队中的 Run 已取消")
        {
            problems.push(problem);
        }
        // 捕获所用Store guard已经释放；沿现有派发锁停止Run，不反向重取Lifecycle。
        for run_id in targets.run_ids() {
            if let Err(problem) = self.runs.stop_run(run_id) {
                problems.push(problem);
            }
        }
        for terminal in &targets.terminals {
            if let Err(problem) = self.terminals.request_quit_stop(&terminal.instance_id) {
                problems.push(problem);
            }
        }
        targets.problems.extend(problems);
        Ok(targets)
    }

    async fn wait_quit_resources(
        &self,
        id: &str,
        mut targets: quit::Targets,
    ) -> Result<durio_protocol::lifecycle::QuitView, String> {
        use durio_protocol::lifecycle::QuitPhase;
        use std::time::Duration;
        let deadline = tokio::time::Instant::now()
            + crate::supervisor::STOP_GRACE
            + crate::supervisor::KILL_WAIT
            + Duration::from_secs(1);
        loop {
            let current = self.lifecycle.view();
            if current.id.as_deref() != Some(id) || current.phase != QuitPhase::Stopping {
                return Ok(current);
            }
            if let Err(problem) = self.refresh_quit_targets(&mut targets) {
                targets.problems.push(problem);
                break;
            }
            #[cfg(test)]
            self.observe_quit_refresh_for_test(&targets).await;
            if targets.all_ended() || tokio::time::Instant::now() >= deadline {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let problems = std::mem::take(&mut targets.problems);
        Ok(self
            .lifecycle
            .complete_stop(id, targets.into_resources(), problems))
    }

    fn refresh_quit_targets(&self, targets: &mut quit::Targets) -> Result<(), String> {
        let store = CoreStore::lock(self.workbench.store())?;
        quit::refresh_work(&store, targets)?;
        quit::refresh_terminals(&store, targets)
    }

    #[cfg(test)]
    pub(crate) fn hold_quit_after_stop_for_test(&self) -> shutdown::TestGateControl {
        shutdown::hold_gate(&self.quit_after_stop)
    }

    #[cfg(test)]
    pub(crate) fn hold_quit_after_refresh_for_test(
        &self,
    ) -> shutdown::TestGateControl<Vec<durio_protocol::lifecycle::QuitResource>> {
        shutdown::hold_gate(&self.quit_after_refresh)
    }

    #[cfg(test)]
    async fn observe_quit_refresh_for_test(&self, targets: &quit::Targets) {
        let seam = crate::shared::unpoisoned(&self.quit_after_refresh).take();
        if let Some((entered, release)) = seam {
            let actual = targets.resources().cloned().collect();
            let _ = entered.send(actual);
            let _ = release.await;
        }
    }

    pub(crate) fn cancel_quit(
        &self,
        id: &str,
    ) -> Result<durio_protocol::lifecycle::QuitView, String> {
        let view = self.lifecycle.cancel(id)?;
        if view.phase == durio_protocol::lifecycle::QuitPhase::Idle {
            self.runs.unfreeze_queue_after_quit();
        }
        Ok(view)
    }

    fn quit_resources(&self) -> Result<Vec<durio_protocol::lifecycle::QuitResource>, String> {
        Ok(self.quit_targets()?.into_resources())
    }

    fn quit_targets(&self) -> Result<quit::Targets, String> {
        let store = CoreStore::lock(self.workbench.store())?;
        quit::targets(&store)
    }

    pub(crate) fn backup_parts(
        &self,
    ) -> (
        Arc<AppDataArea>,
        Arc<BlobStore>,
        Arc<ProtectedDirs>,
        Arc<ModelSources>,
    ) {
        (
            self.area.clone(),
            self.blobs.clone(),
            self.workbench.protected_arc().clone(),
            self.model.sources().clone(),
        )
    }

    /// 查询运行中核心库是否已进入损坏停写保护态（票 152）。
    pub fn store_corruption_status(&self) -> Option<CoreStoreCorruption> {
        self.corruption.status()
    }

    /// 触发核心库运行中损坏停写闸门：置停写锁、中止维护作业、写 `corrupt:<pid>`、记日志、通知 UI，
    /// 并将当前核心库连接切至 `PRAGMA query_only = ON`（票 152、D2）。
    pub(crate) fn halt_on_corruption(
        &self,
        findings: Vec<String>,
        source: StoreCorruptionSource,
    ) -> CoreStoreCorruption {
        let corruption = self.corruption.trip(findings, source);
        self.sync_read_only_halt();
        corruption
    }

    /// 读取当前全局磁盘空间不足门禁快照（票 171）。
    pub fn storage_full_status(&self) -> StorageFullSnapshot {
        self.storage_full.snapshot()
    }

    /// 用户点击顶部横幅「重新检测」：核验全部受影响卷是否已恢复可用空间；恢复后才解封，绝不自动重放旧动作（票 171）。
    pub async fn recheck_storage_full(&self) -> Result<StorageFullSnapshot, String> {
        let gate = self.storage_full.clone();
        tokio::task::spawn_blocking(move || gate.recheck())
            .await
            .map_err(|e| format!("重新检测磁盘空间任务未完成：{e}"))
    }

    /// 独立只读连接触发 `StoreCorruptionGate` 后同步将主连接切为 `PRAGMA query_only = ON`。
    fn sync_read_only_halt(&self) {
        if let Ok(store) = CoreStore::lock(self.workbench.store()) {
            store.enter_read_only_halt();
        }
    }

    /// 用户主动核对核心库完整性（票 152、票 19 Q13）：
    /// 在阻塞线程调用共享的 `run_quick_check(&area.core_db())`；若发现损坏立刻触发停写保护。
    pub async fn check_store_integrity(&self) -> Result<StoreIntegrityReport, String> {
        if self.has_shutdown_started() {
            return Err("应用正在退出或重启，无法核对核心库完整性".into());
        }
        let Ok(guard) = self.full_backup_op.clone().try_lock_owned() else {
            return Err("已有完整备份、恢复或完整性核对正在进行，请稍候再试".into());
        };
        let path = self.area.core_db();
        let findings = tokio::task::spawn_blocking(move || {
            let _guard = guard;
            crate::store::run_quick_check(&path)
        })
        .await
        .map_err(|e| format!("核心库完整性核对任务未完成：{e}"))??;
        let checked_at = crate::shared::now_millis();
        let ok = findings.len() == 1 && findings[0] == "ok";
        if !ok {
            self.halt_on_corruption(findings.clone(), StoreCorruptionSource::ManualCheck);
            return Ok(StoreIntegrityReport {
                ok: false,
                findings,
                checked_at,
            });
        }
        if let Some(existing) = self.store_corruption_status() {
            return Ok(StoreIntegrityReport {
                ok: false,
                findings: existing.findings,
                checked_at,
            });
        }
        Ok(StoreIntegrityReport {
            ok: true,
            findings: Vec::new(),
            checked_at,
        })
    }

    /// 运行中损坏停写态下安全重启进入启动恢复门禁前的宿主收束（票 152、D2）：
    /// 封锁新受理并关闭 Gateway／监督器／终端，同时保留 `corrupt:<pid>` 标记不抹除。
    pub async fn prepare_restart_for_recovery(&self) -> Result<(), String> {
        if !self.corruption.is_halted() {
            return Err("当前核心库未处于损坏停写态，无需重启进入恢复页面".into());
        }
        self.lifecycle.seal_for_recovery();
        self.shutdown().await;
        Ok(())
    }

    /// 核心库历史全文检索（票 153、票 19 Q19、D1；票 152 运行期损坏捕获）：
    /// 在阻塞线程经共享 `ObservedReadOnlyConn` 执行，不占主写锁；若命中 `SQLITE_CORRUPT`／`SQLITE_NOTADB`
    /// 由共享观测器立即触发 `StoreCorruptionGate`。
    pub async fn search_history(
        &self,
        query: &durio_protocol::app::HistorySearchQuery,
    ) -> Result<durio_protocol::app::HistorySearchResult, String> {
        let db_path = self.area.core_db();
        let query = query.clone();
        let corruption = self.corruption.clone();
        let result = tokio::task::spawn_blocking(move || {
            crate::store::search_history_observed(&db_path, &query, Some(corruption))
        })
        .await
        .map_err(|e| format!("历史搜索任务未完成：{e}"))?;
        if self.corruption.is_halted() {
            self.sync_read_only_halt();
        }
        result.map_err(|error| format!("历史搜索失败：{error}"))
    }

    /// 创建完整备份（票 151；票 152 运行期损坏捕获）：与 `restore_from_full_backup` 共用序列化锁，
    /// 核查退出／受理状态，并通过共享 `ObservedReadOnlyConn` 接入 `StoreCorruptionGate`。
    pub async fn create_full_backup(
        &self,
        parent_dir: &Path,
        app_version: &str,
    ) -> Result<FullBackupCreated, String> {
        if self.corruption.is_halted() {
            return Err(
                "核心库已检测到损坏并进入停写保护态，无法创建完整备份，请先重启并进入恢复页面"
                    .into(),
            );
        }
        if let Some(blocked) = self.storage_full.blocking_message_if_active() {
            return Err(blocked);
        }
        let Ok(guard) = self.full_backup_op.clone().try_lock_owned() else {
            return Err("已有完整备份创建或恢复正在进行，请稍候再试".into());
        };
        if self.has_shutdown_started() || !self.lifecycle.is_idle_accepting() {
            return Err("应用正在退出或重启，不能创建完整备份".into());
        }
        let (area, blobs, protected, sources) = self.backup_parts();
        let parent = parent_dir.to_path_buf();
        let version = app_version.to_owned();
        let corruption = self.corruption.clone();
        let storage_full = self.storage_full.clone();
        let result = tokio::task::spawn_blocking(move || {
            let _guard = guard;
            crate::full_backup::create_backup_observed(
                &area,
                &blobs,
                &protected,
                &parent,
                &version,
                Some(&sources),
                Some(corruption),
                Some(storage_full),
            )
        })
        .await
        .map_err(|e| format!("创建完整备份任务未完成：{e}"))?;
        if self.corruption.is_halted() {
            self.sync_read_only_halt();
        }
        result
    }

    /// 纯只读检验完整备份（票 151）。
    pub async fn inspect_full_backup(
        &self,
        backup_dir: &Path,
    ) -> Result<FullBackupInspection, String> {
        let (area, _, _, sources) = self.backup_parts();
        let backup_path = backup_dir.to_path_buf();
        tokio::task::spawn_blocking(move || {
            crate::full_backup::inspect_backup(&backup_path, &area, SCHEMA_VERSION, &sources)
        })
        .await
        .map_err(|e| format!("检验完整备份任务未完成：{e}"))?
    }

    #[cfg(test)]
    pub(crate) fn lock_full_backup_op_for_test(&self) -> tokio::sync::OwnedMutexGuard<()> {
        self.full_backup_op
            .clone()
            .try_lock_owned()
            .expect("test full_backup_op lock should be uncontended")
    }

    /// 实时宿主从完整备份恢复（票 151）：
    /// 序列化保护 → 校验备份 → 全局 Q6 活跃执行拦截（零改动）→ 预落盘 `core.db.partial` 与补齐／修复 Blob
    /// → 在 `lifecycle.state` → `CoreStore` 临界区内原子复核全局 Q6 并永久封锁新受理 → 停机收束维护作业／
    /// Gateway／监督器 → 关闭 `CoreStore` 文件句柄 → 原子移旁原库与 `providers.noindex/` 到
    /// `replaced/core-<ms>/` 并安装新核心库，写 `RULES_PENDING` 标记供重启重放账本。
    pub async fn restore_from_full_backup(
        &self,
        backup_dir: &Path,
    ) -> Result<FullBackupRestoreOutcome, String> {
        if self.corruption.is_halted() {
            return Ok(FullBackupRestoreOutcome::Refused {
                reason: FullBackupRestoreRefusal::Busy {
                    detail: "核心库已进入损坏停写保护态，请先点击顶部横幅「重启并进入恢复页面」，在启动恢复门禁中执行恢复".into(),
                },
            });
        }
        let Ok(_guard) = self.full_backup_op.try_lock() else {
            return Ok(FullBackupRestoreOutcome::Refused {
                reason: FullBackupRestoreRefusal::Busy {
                    detail: "已有完整备份创建或恢复正在进行，请稍候".into(),
                },
            });
        };
        if self.has_shutdown_started() || !self.lifecycle.is_idle_accepting() {
            return Ok(FullBackupRestoreOutcome::Refused {
                reason: FullBackupRestoreRefusal::Busy {
                    detail: "应用正在退出或重启，不能开始恢复".into(),
                },
            });
        }

        // 1. 先纯只读检验备份（不改动任何文件）。
        let inspection = self.inspect_full_backup(backup_dir).await?;
        if !inspection.valid {
            return Ok(FullBackupRestoreOutcome::Refused {
                reason: FullBackupRestoreRefusal::InvalidBackup {
                    detail: inspection
                        .refusal
                        .unwrap_or_else(|| "备份校验未通过".to_owned()),
                },
            });
        }

        // 2. 预核查全局 Q6 活跃执行与独立脱离活作业登记（存在任意阻塞项直接拒绝，零文件改动）。
        let blockers = {
            let store = CoreStore::lock(self.workbench.store())?;
            let core_blockers = store
                .all_execution_blockers()
                .map_err(|e| format!("核查活跃执行状态失败：{e}"))?;
            let detached_blockers = crate::detached_jobs::live_detached_job_blockers(
                &self.area,
                &durio_platform::current(),
            )?;
            crate::detached_jobs::merge_execution_blockers(core_blockers, detached_blockers)
        };
        if !blockers.is_empty() {
            return Ok(FullBackupRestoreOutcome::Refused {
                reason: FullBackupRestoreRefusal::ActiveExecutions { blockers },
            });
        }

        // 3. 在停机前于阻塞线程复制 core.db.partial 并补齐／修复缺失或损坏 Blob。
        let (area, blobs, _, model_sources) = self.backup_parts();
        let backup_path = backup_dir.to_path_buf();
        let prepared = tokio::task::spawn_blocking(move || {
            crate::full_backup::prepare_restore(
                &area,
                &blobs,
                &backup_path,
                SCHEMA_VERSION,
                &model_sources,
            )
        })
        .await
        .map_err(|e| format!("准备完整备份恢复任务未完成：{e}"))??;
        let prepared = match prepared {
            Ok(prepared) => prepared,
            Err(reason) => return Ok(FullBackupRestoreOutcome::Refused { reason }),
        };

        // 4. 在与所有执行入口及退出流程共用的 `lifecycle.state` → `CoreStore` 锁序内原子复核全局 Q6
        //    与退出状态；仅在确认空闲且无阻塞项时永久关闭受理并推进 epoch，彻底封闭 Q6 TOCTOU 窗口。
        enum SealReject {
            Busy(String),
            Blockers(Vec<durio_protocol::app::ExecutionBlocker>),
            Error(String),
        }
        let sealed = self.lifecycle.seal_if_idle(|| {
            if self.has_shutdown_started() {
                return Err(SealReject::Busy(
                    "应用正在退出或重启，已取消本次恢复".into(),
                ));
            }
            let store = CoreStore::lock(self.workbench.store()).map_err(SealReject::Error)?;
            let core_blockers = store
                .all_execution_blockers()
                .map_err(|e| SealReject::Error(format!("停机前复核活跃执行状态失败：{e}")))?;
            let detached_blockers = crate::detached_jobs::live_detached_job_blockers(
                &self.area,
                &durio_platform::current(),
            )
            .map_err(SealReject::Error)?;
            let blockers =
                crate::detached_jobs::merge_execution_blockers(core_blockers, detached_blockers);
            if !blockers.is_empty() {
                return Err(SealReject::Blockers(blockers));
            }
            Ok(())
        });
        match sealed {
            Err(detail) | Ok(Err(SealReject::Busy(detail))) => {
                prepared.discard();
                return Ok(FullBackupRestoreOutcome::Refused {
                    reason: FullBackupRestoreRefusal::Busy { detail },
                });
            }
            Ok(Err(SealReject::Blockers(blockers))) => {
                prepared.discard();
                return Ok(FullBackupRestoreOutcome::Refused {
                    reason: FullBackupRestoreRefusal::ActiveExecutions { blockers },
                });
            }
            Ok(Err(SealReject::Error(err))) => {
                prepared.discard();
                return Err(err);
            }
            Ok(Ok(())) => {}
        }

        // 5. 停止维护作业、Gateway、监督器与后台任务，再关闭核心库文件句柄并原子移旁替换。
        self.shutdown().await;
        let area = self.area.clone();
        let store_arc = self.workbench.store().clone();
        tokio::task::spawn_blocking(move || {
            let mut store = CoreStore::lock(&store_arc)?;
            store
                .close_for_replacement()
                .map_err(|e| format!("关闭当前核心库连接失败：{e}"))?;
            crate::full_backup::commit_prepared_restore(&area, prepared, false)
        })
        .await
        .map_err(|e| format!("完成完整备份恢复任务未完成：{e}"))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use durio_protocol::app::{
        MigrationProgress, PreviousExit, RuleDisabled, SchemaChange, StartupProgress,
    };
    use std::path::Path;
    use std::time::{Duration, SystemTime};

    fn expired_archive(logs: &Path, name: &str) -> PathBuf {
        std::fs::create_dir_all(logs).unwrap();
        let path = logs.join(name);
        std::fs::write(&path, b"undated legacy archive\n").unwrap();
        std::fs::File::open(&path)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(8 * 86_400))
            .unwrap();
        path
    }

    async fn wait_for_log_retention(mut cleaned: impl FnMut() -> bool) -> bool {
        // Advance the scheduler, then allow blocking disk work to finish in real time.
        tokio::time::pause();
        tokio::time::advance(Duration::from_secs(2 * 3_600)).await;
        tokio::time::resume();
        tokio::time::timeout(Duration::from_secs(2), async {
            while !cleaned() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .is_ok()
    }

    /// 在数据区里留一份两天前写入、没有任何引用的 Blob，返回它的文件位置。
    fn stale_orphan(data: &Path) -> PathBuf {
        let area = Arc::new(AppDataArea::reacquire(data).unwrap());
        let blobs = BlobStore::new(area.clone());
        let orphan = blobs.put(b"left behind", "text/plain").unwrap();
        let path = blobs.path_for_test(orphan.id());
        std::fs::File::open(&path)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(2 * 86_400))
            .unwrap();
        area.exit_cleanly().unwrap();
        path
    }

    fn maintenance_logged(data: &Path) -> bool {
        std::fs::read_to_string(data.join("logs/host.log"))
            .unwrap_or_default()
            .lines()
            .any(|line| line.contains("\"event\":\"maintenance\""))
    }

    /// 票 126：宿主就绪后维护作业运行一次，回收过了宽限期的孤儿，范围与结果写进宿主日志。
    #[tokio::test]
    async fn a_ready_host_runs_maintenance_and_logs_it() {
        let data = tempfile::tempdir().unwrap();
        let orphan = stale_orphan(data.path());

        let Launched::Ready(host) = start_on(data.path()).await else {
            panic!("a fresh data area starts the host");
        };
        let logged = tokio::time::timeout(Duration::from_secs(10), async {
            while !maintenance_logged(data.path()) {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await;
        host.shutdown().await;

        assert!(logged.is_ok(), "maintenance ran and was logged");
        assert!(!orphan.exists(), "the stale orphan was collected");
    }

    /// 票 126：核心库未就绪（启动阻止页）时不运行维护作业。
    #[tokio::test]
    async fn a_blocked_start_does_not_run_maintenance() {
        let data = tempfile::tempdir().unwrap();
        let orphan = stale_orphan(data.path());
        {
            let conn = rusqlite::Connection::open(data.path().join("core.db")).unwrap();
            conn.pragma_update(None, "user_version", 99).unwrap();
        }

        let Launched::Blocked(blocked) = start_on(data.path()).await else {
            panic!("a newer store blocks the start");
        };
        tokio::time::sleep(Duration::from_millis(500)).await;
        blocked.shutdown();

        assert!(!maintenance_logged(data.path()));
        assert!(orphan.exists(), "nothing was collected on the blocked page");
    }

    /// 在数据区 `backups/` 里放五份保存时间不同的迁移前快照，返回按保存先后排列的文件名。
    fn five_snapshots(data: &Path) -> Vec<String> {
        (0..5)
            .map(|i| {
                crate::test_support::snapshot_saved_at(
                    &data.join("backups"),
                    8 + i,
                    1_700_000_000 + u64::from(i) * 100,
                )
            })
            .collect()
    }

    fn backups(data: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(data.join("backups"))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    /// 票 128：宿主就绪后的维护作业只留最近的三份迁移前快照。
    #[tokio::test]
    async fn a_ready_host_keeps_only_the_three_latest_snapshots() {
        let data = tempfile::tempdir().unwrap();
        let saved = five_snapshots(data.path());

        let Launched::Ready(host) = start_on(data.path()).await else {
            panic!("a fresh data area starts the host");
        };
        let logged = tokio::time::timeout(Duration::from_secs(10), async {
            while !maintenance_logged(data.path()) {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await;
        host.shutdown().await;

        assert!(logged.is_ok(), "maintenance ran and was logged");
        let mut latest = saved[2..].to_vec();
        latest.sort();
        assert_eq!(backups(data.path()), latest);
    }

    /// 票 128：核心库未就绪（启动阻止页、快照恢复页）时一份快照也不删。
    #[tokio::test]
    async fn a_blocked_start_keeps_every_pre_migration_snapshot() {
        let data = tempfile::tempdir().unwrap();
        let mut saved = five_snapshots(data.path());
        {
            let conn = rusqlite::Connection::open(data.path().join("core.db")).unwrap();
            conn.pragma_update(None, "user_version", 99).unwrap();
        }

        let Launched::Blocked(blocked) = start_on(data.path()).await else {
            panic!("a newer store blocks the start");
        };
        assert!(
            blocked.snapshot_restore_options().is_ok(),
            "the restore page is offered"
        );
        tokio::time::sleep(Duration::from_millis(500)).await;
        blocked.shutdown();

        saved.sort();
        assert_eq!(backups(data.path()), saved);
    }

    #[tokio::test]
    async fn without_an_execution_area_the_host_does_not_start() {
        let data = tempfile::tempdir().unwrap();

        let launched = Host::launch(
            Ok(data.path().to_path_buf()),
            Err("no cache directory".into()),
            ModelSources::unconfigured(),
            Box::new(|_| {}),
        )
        .await;

        let Err(reason) = launched.map(|_| ()) else {
            panic!("the host must not start without an execution area");
        };
        assert!(reason.contains("无法确定执行侧数据区：no cache directory"));
    }

    /// 取得数据区之后、核心库打开之前就失败的启动（诊断窗口仍持有数据区）同样先清理过期日志。
    #[tokio::test]
    async fn a_startup_failing_after_it_holds_the_data_area_still_expires_old_logs() {
        let data = tempfile::tempdir().unwrap();
        let expired = expired_archive(&data.path().join("logs"), "host.log.1");

        let launched = Host::launch(
            Ok(data.path().to_path_buf()),
            Err("no cache directory".into()),
            ModelSources::unconfigured(),
            Box::new(|_| {}),
        )
        .await;

        assert!(launched.is_err(), "fixture INVALID: startup must fail");
        assert!(
            !expired.exists(),
            "an owner that failed after claiming the data area left expired logs in place"
        );
    }

    #[tokio::test]
    async fn a_store_from_a_newer_build_blocks_startup_before_anything_runs_and_says_why() {
        let data = tempfile::tempdir().unwrap();
        {
            let conn = rusqlite::Connection::open(data.path().join("core.db")).unwrap();
            conn.pragma_update(None, "user_version", 99).unwrap();
        }
        // 第二次启动紧接在第一次释放数据区之后，见 AppDataArea::reacquire；Host::launch 取不到会退出进程。
        let launch = || async {
            Host::start(
                Arc::new(AppDataArea::reacquire(data.path()).unwrap()),
                GatewayLaunch::development,
                SupervisorLaunch::development(data.path().join("cache/exec")),
                ModelSources::unconfigured(),
                Box::new(|_| {}),
            )
            .await
        };

        let mut reports = vec![];
        for _ in 0..2 {
            let Launched::Blocked(blocked) = launch().await.unwrap() else {
                panic!("the host must not start on a newer store");
            };
            reports.push(blocked.report.clone());
            blocked.shutdown();
        }

        let [first, second] = &reports[..] else {
            unreachable!()
        };
        assert_eq!(first.data_area, data.path().display().to_string());
        assert_eq!(first.previous_exit, PreviousExit::Clean);
        assert!(matches!(
            first.store,
            StoreStartup::NewerSchema { found: 99, .. }
        ));
        assert_eq!(
            second, first,
            "a blocked start does not leave an abnormal exit behind"
        );
        assert!(
            !data.path().join("run").exists() && !data.path().join("logs/gateway.log").exists(),
            "neither the gateway nor the supervisors were started"
        );
        let logged: Vec<StartupReport> = std::fs::read_to_string(data.path().join("logs/host.log"))
            .unwrap()
            .lines()
            .map(|line| {
                let entry: serde_json::Value = serde_json::from_str(line).unwrap();
                serde_json::from_value(entry["startup"].clone()).unwrap()
            })
            .collect();
        assert_eq!(
            logged, reports,
            "every start is appended; the first is kept"
        );
    }

    async fn start_on(data: &Path) -> Launched {
        Host::start(
            Arc::new(AppDataArea::reacquire(data).unwrap()),
            GatewayLaunch::development,
            SupervisorLaunch::development(data.join("cache/exec")),
            ModelSources::unconfigured(),
            Box::new(|_| {}),
        )
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn a_newer_schema_page_restores_a_snapshot_and_the_next_start_migrates_it() {
        let data = tempfile::tempdir().unwrap();
        {
            let area = Arc::new(AppDataArea::reacquire(data.path()).unwrap());
            let conn = rusqlite::Connection::open(area.core_db()).unwrap();
            for sql in &crate::store::MIGRATIONS[..6] {
                conn.execute_batch(sql).unwrap();
            }
            conn.pragma_update(None, "user_version", 6).unwrap();
            drop(CoreStore::open(area.clone()).unwrap());
            conn.pragma_update(None, "user_version", 99).unwrap();
            area.exit_cleanly().unwrap();
        }
        let Launched::Blocked(blocked) = start_on(data.path()).await else {
            panic!("a newer store blocks the start");
        };
        assert!(
            blocked.report.snapshot_restore,
            "the page offers snapshot restore"
        );

        let options = blocked.snapshot_restore_options().unwrap();
        let [choice] = &options.snapshots[..] else {
            panic!("the one snapshot is offered: {options:?}");
        };
        let restored = blocked.restore_snapshot(&choice.name).unwrap();
        blocked.shutdown();
        drop(blocked);

        let logged = std::fs::read_to_string(data.path().join("logs/host.log")).unwrap();
        let entry: serde_json::Value =
            serde_json::from_str(logged.lines().last().unwrap()).unwrap();
        assert_eq!(entry["event"], "snapshot-restore");
        assert_eq!(entry["restored"]["replaced"], restored.replaced);
        let Launched::Ready(host) = start_on(data.path()).await else {
            panic!("the restored store opens");
        };
        assert!(matches!(
            &host.startup.store,
            StoreStartup::Ready {
                schema: SchemaChange::Upgraded { from: 6, snapshot, .. },
                ..
            } if snapshot.path != choice.path
        ));
        host.shutdown().await;
    }

    /// 票 129 的数据区：一个已结束、带输入与回复的 Run，核心库停在本票迁移之前的版本；下一次启动升级它，并留下
    /// 一份含这个 Run 原内容的迁移前快照。返回 Workspace 与 Run 的身份。
    fn a_finished_run_before_the_cleanup_column(data: &Path, project: &Path) -> (String, String) {
        let area = Arc::new(AppDataArea::reacquire(data).unwrap());
        let (mut store, _) = CoreStore::open(area.clone()).unwrap();
        let workspace_id = store
            .register_workspace(project.to_str().unwrap())
            .unwrap()
            .id;
        let binding = durio_protocol::app::ProviderBinding {
            agent_provider: "pi-sdk".into(),
            sdk_package: "@earendil-works/pi-coding-agent".into(),
            sdk_version: "1.4.0".into(),
            adapter_version: "0.1.0".into(),
            service_id: None,
            model_service: "fake-upstream (test)".into(),
            model_id: "fake-model".into(),
            protocol: "openai-responses".into(),
            upstream_base_url: "http://127.0.0.1:1/v1".into(),
            relay_endpoint: "http://127.0.0.1:2/runs/r/v1".into(),
            credential_source: None,
            model_source: None,
            parameters: None,
        };
        let run = store
            .accept_run(crate::store::NewRun {
                run_id: "r-cleaned",
                workspace_id: &workspace_id,
                input: "SYNTHETIC_PROMPT_TEXT",
                binding: &binding,
            })
            .unwrap();
        store
            .finish_run(
                &run.id,
                &durio_protocol::app::RunStatus::Completed,
                Some("SYNTHETIC_REPLY"),
            )
            .unwrap();
        // 票 127、130 与评审修复 D-1 的迁移排在 129 之后：一并撤去，回到 129 之前的版本。
        store.revert_trace_erasure_for_test();
        drop(store);
        let conn = rusqlite::Connection::open(area.core_db()).unwrap();
        conn.execute_batch(
            "ALTER TABLE change_batch DROP COLUMN pinned_at;
             ALTER TABLE change_batch DROP COLUMN checkpoint_cleared_at;
             ALTER TABLE run DROP COLUMN content_cleared_at;",
        )
        .unwrap();
        let before_cleanup = crate::store::MIGRATIONS
            .iter()
            .position(|sql| sql.contains("-- 票 129："))
            .unwrap() as u32;
        conn.pragma_update(None, "user_version", before_cleanup)
            .unwrap();
        area.exit_cleanly().unwrap();
        (workspace_id, run.id)
    }

    #[tokio::test]
    async fn a_snapshot_restore_replays_the_ledger_so_cleaned_content_does_not_come_back() {
        let (data, project) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (workspace_id, run_id) =
            a_finished_run_before_the_cleanup_column(data.path(), project.path());
        let Launched::Ready(host) = start_on(data.path()).await else {
            panic!("the store upgrades and opens");
        };
        assert_eq!(
            host.startup.ledger_replay, None,
            "an ordinary start replays nothing"
        );
        let cleaned = host
            .cleanup
            .clean(
                &workspace_id,
                &durio_protocol::app::RunSelection::Runs {
                    run_ids: vec![run_id.clone()],
                },
                &Default::default(),
            )
            .unwrap();
        assert_eq!(cleaned.cleared, vec![run_id.clone()]);
        let after_cleanup = host.runs.run_detail(&run_id).unwrap().unwrap();
        assert_eq!(after_cleanup.run.input, "");
        let ledger = std::fs::read_to_string(data.path().join("ledger/erasures.jsonl")).unwrap();
        let [entry] = &ledger.lines().collect::<Vec<_>>()[..] else {
            panic!("one entry: {ledger}");
        };
        let entry: serde_json::Value = serde_json::from_str(entry).unwrap();
        assert_eq!(entry["kind"], "contentCleanup");
        assert_eq!(entry["runIds"], serde_json::json!([run_id]));
        assert!(entry["at"].is_i64());
        host.shutdown().await;
        drop(host);

        // 核心库被标成更新构建写过的：启动被阻止，恢复清理之前的那份快照。
        rusqlite::Connection::open(data.path().join("core.db"))
            .unwrap()
            .pragma_update(None, "user_version", 99)
            .unwrap();
        restore_the_only_snapshot(data.path()).await;
        let snapshot = std::fs::read_dir(data.path().join("backups"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p.extension().is_some_and(|x| x == "db"))
            .unwrap();
        let held = rusqlite::Connection::open(&snapshot)
            .unwrap()
            .query_row("SELECT input FROM turn", [], |r| r.get::<_, String>(0))
            .unwrap();
        assert_eq!(
            held, "SYNTHETIC_PROMPT_TEXT",
            "the snapshot still holds the content"
        );

        let Launched::Ready(host) = start_on(data.path()).await else {
            panic!("the restored store opens");
        };
        assert_eq!(host.startup.ledger_replay, Some(1));
        let logged = std::fs::read_to_string(data.path().join("logs/host.log")).unwrap();
        assert!(
            logged.contains("\"ledgerReplay\":1"),
            "the startup diagnostic records it: {logged}"
        );
        assert_eq!(
            host.runs.run_detail(&run_id).unwrap().unwrap(),
            after_cleanup,
            "after the replay the run reads exactly as it did after the cleanup"
        );
        host.shutdown().await;
        drop(host);

        let Launched::Ready(host) = start_on(data.path()).await else {
            panic!("the store opens again");
        };
        assert_eq!(
            host.startup.ledger_replay, None,
            "only the start after a restore replays"
        );
        assert_eq!(
            host.runs.run_detail(&run_id).unwrap().unwrap(),
            after_cleanup
        );
        host.shutdown().await;
        drop(host);

        // 恢复后的那次启动迁移时又存了一份快照：它晚于账本条目，却仍含原内容。恢复它，内容同样不回来。
        rusqlite::Connection::open(data.path().join("core.db"))
            .unwrap()
            .pragma_update(None, "user_version", 99)
            .unwrap();
        let Launched::Blocked(blocked) = start_on(data.path()).await else {
            panic!("a newer store blocks the start");
        };
        let options = blocked.snapshot_restore_options().unwrap();
        assert_eq!(options.snapshots.len(), 2, "{options:?}");
        assert!(options.snapshots[0].saved_at as i64 > entry["at"].as_i64().unwrap());
        blocked
            .restore_snapshot(&options.snapshots[0].name)
            .unwrap();
        blocked.shutdown();
        drop(blocked);
        let Launched::Ready(host) = start_on(data.path()).await else {
            panic!("the newer snapshot opens");
        };
        assert_eq!(host.startup.ledger_replay, Some(1));
        assert_eq!(
            host.runs.run_detail(&run_id).unwrap().unwrap(),
            after_cleanup
        );
        host.shutdown().await;
    }

    /// 票 130：彻底清除写一条账本；从清除前存下的快照恢复后，账本重放，Run 仍不存在，合计仍显示历史不完整。
    #[tokio::test]
    async fn a_snapshot_restore_replays_the_ledger_so_an_erased_run_does_not_come_back() {
        let (data, project) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (workspace_id, run_id) =
            a_finished_run_before_the_cleanup_column(data.path(), project.path());
        let Launched::Ready(host) = start_on(data.path()).await else {
            panic!("the store upgrades and opens");
        };
        let task_id = host.runs.run_detail(&run_id).unwrap().unwrap().run.task_id;
        let erased = host
            .cleanup
            .erase(
                &workspace_id,
                &durio_protocol::app::RunSelection::Runs {
                    run_ids: vec![run_id.clone()],
                },
                &Default::default(),
            )
            .unwrap();
        assert_eq!(erased.erased, vec![run_id.clone()]);
        assert_eq!(
            erased.copies.len(),
            1,
            "the upgrade snapshot holds the run: {erased:?}"
        );
        let gaps = host.runs.task_history_gaps(&task_id).unwrap();
        assert_eq!(gaps.len(), 1);
        let ledger = std::fs::read_to_string(data.path().join("ledger/erasures.jsonl")).unwrap();
        let [entry] = &ledger.lines().collect::<Vec<_>>()[..] else {
            panic!("one entry: {ledger}");
        };
        let entry: serde_json::Value = serde_json::from_str(entry).unwrap();
        assert_eq!(entry["kind"], "erasure");
        assert_eq!(entry["runIds"], serde_json::json!([run_id]));
        host.shutdown().await;
        drop(host);

        rusqlite::Connection::open(data.path().join("core.db"))
            .unwrap()
            .pragma_update(None, "user_version", 99)
            .unwrap();
        restore_the_only_snapshot(data.path()).await;
        let Launched::Ready(host) = start_on(data.path()).await else {
            panic!("the restored store opens");
        };
        assert_eq!(host.startup.ledger_replay, Some(1));
        assert_eq!(
            host.runs.run_detail(&run_id).unwrap(),
            None,
            "the run stays erased"
        );
        assert_eq!(
            host.runs.task_history_gaps(&task_id).unwrap(),
            gaps,
            "the totals still read as incomplete"
        );
        let listed = host.runs.task_runs(&task_id).unwrap();
        assert!(listed.is_empty(), "{listed:?}");
        host.shutdown().await;
    }

    /// 评审修复 P-9：上次导出中断留在私有暂存里的材料，下次启动时清掉；暂存目录里不是本应用命名的不动。
    #[tokio::test]
    async fn the_start_clears_export_staging_left_by_an_interrupted_export() {
        let data = tempfile::tempdir().unwrap();
        let staging = data.path().join("export-staging");
        let ours = staging.join("durio-trace-export-1795800000000.partial");
        std::fs::create_dir_all(&ours).unwrap();
        std::fs::write(ours.join("runs.jsonl"), b"SYNTHETIC_UNSCANNED").unwrap();
        let other = staging.join("keep-me");
        std::fs::create_dir_all(&other).unwrap();
        let Launched::Ready(host) = start_on(data.path()).await else {
            panic!("a fresh data area starts");
        };
        assert!(!ours.exists() && other.exists());
        host.shutdown().await;
    }

    /// 评审修复 P-4：写账本时中断留下没有换行的半条；下一次清除成功后两条意图都还在，从旧快照恢复后照样重放、启动。
    #[tokio::test]
    async fn a_half_written_ledger_line_does_not_swallow_the_next_entry_or_block_a_later_restore() {
        use std::io::Write;
        let (data, project) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (workspace_id, run_id) =
            a_finished_run_before_the_cleanup_column(data.path(), project.path());
        let Launched::Ready(host) = start_on(data.path()).await else {
            panic!("the store upgrades and opens");
        };
        let picked = durio_protocol::app::RunSelection::Runs {
            run_ids: vec![run_id.clone()],
        };
        host.cleanup
            .clean(&workspace_id, &picked, &Default::default())
            .unwrap();
        let path = data.path().join("ledger/erasures.jsonl");
        std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap()
            .write_all(br#"{"kind":"erasure","at":1,"runIds":["#)
            .unwrap();
        host.cleanup
            .erase(&workspace_id, &picked, &Default::default())
            .unwrap();
        let kinds: Vec<String> = crate::ledger::Ledger::new(&host.area)
            .entries()
            .unwrap()
            .iter()
            .map(|e| {
                format!("{e:?}")
                    .split_whitespace()
                    .next()
                    .unwrap()
                    .to_owned()
            })
            .collect();
        assert_eq!(
            kinds,
            ["ContentCleanup", "Erasure"],
            "both intents read back"
        );
        host.shutdown().await;
        drop(host);

        rusqlite::Connection::open(data.path().join("core.db"))
            .unwrap()
            .pragma_update(None, "user_version", 99)
            .unwrap();
        restore_the_only_snapshot(data.path()).await;
        let Launched::Ready(host) = start_on(data.path()).await else {
            panic!("the restored store replays the ledger and opens");
        };
        assert_eq!(host.startup.ledger_replay, Some(2));
        assert_eq!(host.runs.run_detail(&run_id).unwrap(), None);
        host.shutdown().await;
    }

    /// 票 116 的数据区：核心库是停用状态出现之前的版本，两个 Workspace 保存了规则（ws-a 的 #2 已删除），
    /// 升级时留下的迁移前快照含这些规则；之后核心库被标成更新构建写过的，启动被阻止。返回快照的版本。
    fn rules_saved_before_disabling_existed(data: &Path) -> u32 {
        let before = crate::store::MIGRATIONS
            .iter()
            .position(|sql| sql.contains("ADD COLUMN disabled"))
            .unwrap();
        let area = Arc::new(AppDataArea::reacquire(data).unwrap());
        let conn = rusqlite::Connection::open(area.core_db()).unwrap();
        for sql in &crate::store::MIGRATIONS[..before] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", before).unwrap();
        // 规则只需要所属 Workspace；来源审批不在本测试关心的范围内，合成数据不建它。
        conn.pragma_update(None, "foreign_keys", false).unwrap();
        conn.execute_batch(
            "INSERT INTO project VALUES ('p', 1);
             INSERT INTO workspace (id, project_id, root_path, registered_at)
                 VALUES ('ws-a', 'p', '/synthetic/a', 1), ('ws-b', 'p', '/synthetic/b', 1);
             INSERT INTO workspace_rule_set VALUES ('ws-a', 3), ('ws-b', 1);
             INSERT INTO workspace_rule
                 (id, workspace_id, path, action, purpose, approval_id, saved_at, removed_at)
                 VALUES (1, 'ws-a', '/real/a', 'write', 'p', 'ap-1', 1, NULL),
                        (2, 'ws-a', '/real/gone', 'read', 'p', 'ap-1', 1, 5),
                        (3, 'ws-a', '/real/b', 'read', 'p', 'ap-2', 2, NULL),
                        (4, 'ws-b', '/real/c', 'write', 'p', 'ap-3', 3, NULL);",
        )
        .unwrap();
        drop(CoreStore::open(area.clone()).unwrap());
        conn.pragma_update(None, "user_version", 99).unwrap();
        area.exit_cleanly().unwrap();
        before as u32
    }

    /// 在新 schema 被拒的启动页上恢复唯一的那份快照。
    async fn restore_the_only_snapshot(data: &Path) {
        let Launched::Blocked(blocked) = start_on(data).await else {
            panic!("a newer store blocks the start");
        };
        let options = blocked.snapshot_restore_options().unwrap();
        let [choice] = &options.snapshots[..] else {
            panic!("the one snapshot is offered: {options:?}");
        };
        blocked.restore_snapshot(&choice.name).unwrap();
        blocked.shutdown();
    }

    /// 规则列表里的版本与每条仍在的规则是否停用。
    fn listed(host: &Host, workspace_id: &str) -> (i64, Vec<(i64, Option<RuleDisabled>)>) {
        let rules = host.runs.workspace_rules(workspace_id).unwrap();
        let rows = rules.rules.iter().map(|r| (r.id, r.disabled)).collect();
        (rules.version, rows)
    }

    #[tokio::test]
    async fn a_snapshot_restore_disables_every_saved_rule_once_and_a_re_enabled_rule_stays_enabled()
    {
        let data = tempfile::tempdir().unwrap();
        let old = rules_saved_before_disabling_existed(data.path());
        restore_the_only_snapshot(data.path()).await;
        let off = Some(RuleDisabled::SnapshotRestore);

        let Launched::Ready(host) = start_on(data.path()).await else {
            panic!("the restored store opens");
        };
        assert!(
            matches!(
                host.startup.store,
                StoreStartup::Ready { schema: SchemaChange::Upgraded { from, .. }, .. } if from == old
            ),
            "the snapshot predates the disabled state and is migrated first: {:?}",
            host.startup.store
        );
        assert_eq!(
            listed(&host, "ws-a"),
            (4, vec![(1, off), (3, off)]),
            "disabled, not deleted; the removed rule stays removed"
        );
        assert_eq!(listed(&host, "ws-b"), (2, vec![(4, off)]));
        let enabled = host.runs.enable_workspace_rule(1).unwrap();
        assert_eq!(
            (
                enabled.version,
                enabled.rules.iter().map(|r| r.disabled).collect::<Vec<_>>()
            ),
            (5, vec![None, off])
        );
        host.shutdown().await;
        drop(host);

        let Launched::Ready(host) = start_on(data.path()).await else {
            panic!("the store opens again");
        };
        assert_eq!(
            listed(&host, "ws-a"),
            (5, vec![(1, None), (3, off)]),
            "a later start does not disable again"
        );
        assert_eq!(listed(&host, "ws-b"), (2, vec![(4, off)]));
        host.shutdown().await;
    }

    #[tokio::test]
    async fn a_start_that_stops_while_disabling_leaves_every_rule_disabled_after_the_next_start() {
        let data = tempfile::tempdir().unwrap();
        rules_saved_before_disabling_existed(data.path());
        restore_the_only_snapshot(data.path()).await;
        // 停用进行到 ws-b 时失败：这次启动不进入主界面。
        let conn = rusqlite::Connection::open(data.path().join("core.db")).unwrap();
        conn.execute_batch(
            "CREATE TRIGGER interrupt BEFORE UPDATE ON workspace_rule_set WHEN old.workspace_id = 'ws-b'
             BEGIN SELECT RAISE(ABORT, 'synthetic interruption'); END;",
        )
        .unwrap();

        let interrupted = Host::start(
            Arc::new(AppDataArea::reacquire(data.path()).unwrap()),
            GatewayLaunch::development,
            SupervisorLaunch::development(data.path().join("cache/exec")),
            ModelSources::unconfigured(),
            Box::new(|_| {}),
        )
        .await;
        let Err(problem) = &interrupted else {
            panic!("a start whose disabling failed does not reach the main window");
        };
        assert!(problem.contains("synthetic interruption"), "{problem}");
        drop(interrupted);
        conn.execute_batch("DROP TRIGGER interrupt").unwrap();
        drop(conn);

        let Launched::Ready(host) = start_on(data.path()).await else {
            panic!("the next start opens");
        };
        let off = Some(RuleDisabled::SnapshotRestore);
        assert_eq!(listed(&host, "ws-a"), (4, vec![(1, off), (3, off)]));
        assert_eq!(listed(&host, "ws-b"), (2, vec![(4, off)]));
        host.shutdown().await;
    }

    #[tokio::test]
    async fn the_host_publishes_each_migration_step_before_it_starts_anything_else() {
        let data = tempfile::tempdir().unwrap();
        let area = Arc::new(AppDataArea::reacquire(data.path()).unwrap());
        {
            let conn = rusqlite::Connection::open(area.core_db()).unwrap();
            for sql in &crate::store::MIGRATIONS[..6] {
                conn.execute_batch(sql).unwrap();
            }
            conn.pragma_update(None, "user_version", 6).unwrap();
        }
        let boot = Boot::new();

        let Launched::Ready(host) = Host::start_in_account(
            area.clone(),
            GatewayLaunch::development,
            SupervisorLaunch::development(data.path().join("cache/exec")),
            ModelSources::unconfigured(),
            Box::new(|_| {}),
            Some(data.path().to_path_buf()),
            &boot,
        )
        .await
        .unwrap() else {
            panic!("the old store is migrated and the host starts");
        };
        host.shutdown().await;

        let of = SCHEMA_VERSION - 6;
        let data_step = |migration| StartupProgress::Running {
            step: StartupPhase::Data,
            migration,
        };
        let mut expected = vec![data_step(Some(MigrationProgress::Snapshot))];
        expected.extend(
            (1..=of).map(|step| data_step(Some(MigrationProgress::Migrating { step, of }))),
        );
        expected.extend(
            [
                StartupPhase::Isolation,
                StartupPhase::Gateway,
                StartupPhase::Toolchain,
            ]
            .map(|step| StartupProgress::Running {
                step,
                migration: None,
            }),
        );
        assert_eq!(
            boot.published(),
            expected,
            "isolation, Gateway and the rest start only after the last migration"
        );
    }

    /// 票 123：真实应用里宿主启动由 Tauri 的多线程运行时执行，启动页的 `startup_report` 是同一运行时上的另一个等待者。
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn the_start_page_hears_a_migration_step_while_the_store_is_still_migrating() {
        let data = tempfile::tempdir().unwrap();
        let area = Arc::new(AppDataArea::reacquire(data.path()).unwrap());
        {
            let conn = rusqlite::Connection::open(area.core_db()).unwrap();
            for sql in &crate::store::MIGRATIONS[..6] {
                conn.execute_batch(sql).unwrap();
            }
            conn.pragma_update(None, "user_version", 6).unwrap();
        }
        let boot = Boot::new();
        // 启动页：同一运行时上的任务，像 `startup_report` 那样每次等下一个不同的进度。
        let (heard, hearing) = std::sync::mpsc::channel();
        let page = boot.clone();
        tokio::spawn(async move {
            let mut seen = None;
            loop {
                let progress = page.after(seen).await;
                let settled = !matches!(progress, StartupProgress::Running { .. });
                if heard.send(progress.clone()).is_err() || settled {
                    break;
                }
                seen = Some(progress);
            }
        });
        let first = hearing.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(
            first,
            StartupProgress::Running {
                step: StartupPhase::Data,
                migration: None
            }
        );
        // 第 1 步迁移发布后，发布线程像一步耗时的迁移那样不让出，最多等启动页 5 秒。
        let hearing = std::sync::Mutex::new(hearing);
        let (during, held) = std::sync::mpsc::channel();
        boot.after_publish(move |progress| {
            let StartupProgress::Running {
                migration: Some(MigrationProgress::Migrating { step: 1, .. }),
                ..
            } = progress
            else {
                return;
            };
            let deadline = std::time::Instant::now() + Duration::from_secs(5);
            let hearing = crate::shared::unpoisoned(&hearing);
            let heard_a_step = loop {
                match hearing
                    .recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))
                {
                    Ok(StartupProgress::Running {
                        migration: Some(MigrationProgress::Migrating { .. }),
                        ..
                    }) => break true,
                    Ok(_) => continue,
                    Err(_) => break false,
                }
            };
            during.send(heard_a_step).unwrap();
        });

        let starting = boot.clone();
        let home = data.path().to_path_buf();
        let exec = data.path().join("cache/exec");
        let launched = tokio::spawn(async move {
            Host::start_in_account(
                area,
                GatewayLaunch::development,
                SupervisorLaunch::development(exec),
                ModelSources::unconfigured(),
                Box::new(|_| {}),
                Some(home),
                &starting,
            )
            .await
        })
        .await
        .unwrap()
        .unwrap();
        let Launched::Ready(host) = launched else {
            panic!("the old store is migrated and the host starts");
        };
        host.shutdown().await;

        assert_eq!(
            held.try_recv(),
            Ok(true),
            "the start page hears 迁移 · 第 k 步 while the store is still migrating, not only after it"
        );
    }

    #[test]
    fn the_migration_failed_page_offers_snapshot_restore() {
        let data = tempfile::tempdir().unwrap();
        let area = Arc::new(AppDataArea::reacquire(data.path()).unwrap());
        let blocked = BlockedStartup {
            report: StartupReport {
                data_area: data.path().display().to_string(),
                previous_exit: PreviousExit::Clean,
                store: StoreStartup::MigrationFailed {
                    integrity: durio_protocol::app::IntegrityCheck::NotRun,
                    from: 6,
                    to: SCHEMA_VERSION,
                    failed_version: 7,
                    detail: "x".into(),
                    snapshot: None,
                },
                snapshot_restore: true,
                full_backup_restore: true,
                fresh_store_reset: false,
                ledger_replay: None,
                isolation: None,
                gateway: None,
                toolchain: None,
            },
            area,
            model: Arc::new(ModelSources::unconfigured()),
            restore_lock: Arc::new(tokio::sync::Mutex::new(())),
            recovered: Arc::new(AtomicBool::new(false)),
        };

        let options = blocked.snapshot_restore_options().unwrap();

        assert_eq!(
            (options.supported, options.snapshots.len()),
            (SCHEMA_VERSION, 0)
        );
        blocked.shutdown();
    }

    #[tokio::test]
    async fn other_blocked_pages_do_not_offer_snapshot_restore() {
        let data = tempfile::tempdir().unwrap();
        {
            let conn = rusqlite::Connection::open(data.path().join("core.db")).unwrap();
            for sql in &crate::store::MIGRATIONS[..6] {
                conn.execute_batch(sql).unwrap();
            }
            conn.pragma_update(None, "user_version", 6).unwrap();
        }
        // 在 backups 路径放置普通文件阻碍创建迁移前快照目录，稳定触发 SnapshotFailed。
        std::fs::write(data.path().join("backups"), b"not a directory").unwrap();

        let Launched::Blocked(blocked) = start_on(data.path()).await else {
            panic!("failing to create pre-migration snapshot must block with SnapshotFailed");
        };
        assert!(matches!(
            blocked.report.store,
            StoreStartup::SnapshotFailed { .. }
        ));
        assert!(!blocked.report.snapshot_restore);
        assert!(blocked.report.full_backup_restore);
        assert!(!blocked.report.fresh_store_reset);

        let listed = blocked.snapshot_restore_options().unwrap_err();
        let restored = blocked.restore_snapshot("core-v6-x.db").unwrap_err();
        let fresh = blocked.create_fresh_store().await.unwrap_err();

        assert!(listed.contains("不提供迁移前快照恢复"), "{listed}");
        assert_eq!(restored, listed);
        assert!(fresh.contains("新建空库"), "{fresh}");
        blocked.shutdown();
    }

    /// 记下启动结果登记到了哪里，代替 Tauri 的托管状态。
    #[derive(Default)]
    struct Registered {
        startup: Mutex<Vec<StartupReport>>,
        hosts: Mutex<Vec<Host>>,
        blocked: Mutex<Vec<BlockedStartup>>,
    }

    impl Register for Registered {
        fn startup(&self, report: StartupReport) {
            self.startup.lock().unwrap().push(report);
        }
        fn host(&self, host: Box<Host>) {
            self.hosts.lock().unwrap().push(*host);
        }
        fn blocked(&self, blocked: BlockedStartup) {
            self.blocked.lock().unwrap().push(blocked);
        }
    }

    #[tokio::test]
    async fn a_ready_launch_registers_its_startup_report_and_the_host() {
        let data = tempfile::tempdir().unwrap();
        let registered = Registered::default();

        Host::launch(
            Ok(data.path().to_path_buf()),
            Ok(data.path().join("cache")),
            ModelSources::unconfigured(),
            Box::new(|_| {}),
        )
        .await
        .unwrap()
        .register(&registered);

        let hosts = std::mem::take(&mut *registered.hosts.lock().unwrap());
        let [host] = &hosts[..] else {
            panic!("exactly one host is registered, got {}", hosts.len());
        };
        assert_eq!(
            *registered.startup.lock().unwrap(),
            std::slice::from_ref(&host.startup)
        );
        assert!(registered.blocked.lock().unwrap().is_empty());
        host.shutdown().await;
    }

    #[tokio::test]
    async fn a_blocked_launch_registers_its_startup_report_and_keeps_the_data_area_without_a_host()
    {
        let data = tempfile::tempdir().unwrap();
        let logs = data.path().join("logs");
        let initial =
            ["gateway.log.1", "supervisor.log.1"].map(|name| expired_archive(&logs, name));
        {
            let conn = rusqlite::Connection::open(data.path().join("core.db")).unwrap();
            conn.pragma_update(None, "user_version", 99).unwrap();
        }
        let registered = Registered::default();

        Host::launch(
            Ok(data.path().to_path_buf()),
            Ok(data.path().join("cache")),
            ModelSources::unconfigured(),
            Box::new(|_| {}),
        )
        .await
        .unwrap()
        .register(&registered);

        let blocked = std::mem::take(&mut *registered.blocked.lock().unwrap());
        let [blocked] = &blocked[..] else {
            panic!(
                "exactly one blocked start is registered, got {}",
                blocked.len()
            );
        };
        assert!(matches!(
            blocked.report.store,
            StoreStartup::NewerSchema { found: 99, .. }
        ));
        assert_eq!(
            *registered.startup.lock().unwrap(),
            std::slice::from_ref(&blocked.report)
        );
        assert!(registered.hosts.lock().unwrap().is_empty());
        assert!(
            AppDataArea::acquire(data.path()).is_err(),
            "the registered blocked start still holds the data area"
        );
        let initial_cleaned = initial.iter().all(|path| !path.exists());
        let later = ["host.log.2", "gateway.log.2", "supervisor.log.2"]
            .map(|name| expired_archive(&logs, name));
        let periodic_cleaned =
            wait_for_log_retention(|| later.iter().all(|path| !path.exists())).await;
        blocked.shutdown();
        assert_eq!(
            (initial_cleaned, periodic_cleaned),
            (true, true),
            "a schema-blocked owner must expire child archives at startup and all archives while the window stays open"
        );
        assert!(
            !logs.join("gateway.log").exists() && !logs.join("supervisor.log").exists(),
            "retention must not create child log files when the processes never start"
        );
    }

    #[tokio::test]
    async fn a_launched_host_reports_the_missing_model_service_and_keeps_the_gateway() {
        let data = tempfile::tempdir().unwrap();

        let Launched::Ready(host) = Host::launch(
            Ok(data.path().to_path_buf()),
            Ok(data.path().join("cache")),
            ModelSources::unconfigured(),
            Box::new(|_| {}),
        )
        .await
        .unwrap() else {
            panic!("a fresh data area starts the host");
        };

        assert!(
            host.runs
                .readiness()
                .blocked
                .unwrap()
                .contains("未配置模型服务")
        );
        assert!(data.path().join("core.db").exists());
        assert!(data.path().join("run/supervisor.sock").exists());
        assert!(matches!(
            host.startup.store,
            StoreStartup::Ready {
                schema: SchemaChange::Created { .. },
                ..
            }
        ));
        host.shutdown().await;
        assert!(host.gateway.lock().unwrap().is_none());
        assert!(
            !data.path().join("run/supervisor.sock").exists(),
            "no control socket is left behind after exit"
        );
        drop(host);
        assert_eq!(
            AppDataArea::reacquire(data.path()).unwrap().previous_exit(),
            &PreviousExit::Clean,
            "an orderly exit leaves no abnormal-exit marker"
        );
    }

    #[tokio::test]
    async fn an_unavailable_supervisor_socket_keeps_history_and_editing_but_refuses_new_runs() {
        use durio_protocol::app::{
            GatewayStartup, IsolationCheck, LineEnding, ModelSettings, OpenFile, OpenWorkspace,
            ProviderBinding, RunStatus, SaveFile, SaveOutcome, TurnSubmission,
        };

        let data = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        let project = tempfile::tempdir().unwrap();
        let root = project.path().canonicalize().unwrap();
        std::fs::write(root.join("notes.txt"), "before\n").unwrap();
        let settings = ModelSettings {
            label: "Synthetic".into(),
            base_url: "http://127.0.0.1:1/v1".into(),
            model_id: "fixture".into(),
            credential_name: "fixture".into(),
        };
        let workspace = {
            let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
            let (mut store, _) = CoreStore::open(area.clone()).unwrap();
            let workspace = store.register_workspace(root.to_str().unwrap()).unwrap();
            let binding = ProviderBinding {
                agent_provider: "pi-sdk".into(),
                sdk_package: "fixture".into(),
                sdk_version: "1".into(),
                adapter_version: "1".into(),
                service_id: None,
                model_service: settings.label.clone(),
                model_id: settings.model_id.clone(),
                protocol: "openai-responses".into(),
                upstream_base_url: settings.base_url.clone(),
                relay_endpoint: "http://127.0.0.1:2/runs/prior/v1".into(),
                credential_source: None,
                model_source: None,
                parameters: None,
            };
            store
                .accept_run(crate::store::NewRun {
                    run_id: "prior",
                    workspace_id: &workspace.id,
                    input: "existing history",
                    binding: &binding,
                })
                .unwrap();
            store
                .finish_run("prior", &RunStatus::Completed, Some("existing reply"))
                .unwrap();
            store.save_model_settings(&settings).unwrap();
            area.exit_cleanly().unwrap();
            workspace
        };
        let socket = data.path().join("run/supervisor.sock");
        std::fs::create_dir_all(&socket).unwrap();
        let expired = expired_archive(&data.path().join("logs"), "supervisor.log.1");
        let credentials = Arc::new(crate::test_support::FakeCredentials::default());
        credentials.set(KEYCHAIN_SERVICE, &settings.credential_name, Ok(SECRET));
        let registered = Registered::default();
        let crate::instance::Instance::Primary(primary) =
            crate::instance::claim(data.path(), &[]).unwrap()
        else {
            panic!("the only launch owns the data area");
        };
        let area = primary.area.clone();
        let activation = crate::instance::Activation::default();
        activation.serve(primary, |_| true);
        Host::start(
            area,
            GatewayLaunch::development,
            SupervisorLaunch::development(cache.path().join("exec")),
            ModelSources::new(Box::new(|_| None), credentials, KEYCHAIN_SERVICE.into()),
            Box::new(|_| {}),
        )
        .await
        .map_err(|detail| {
            format!("the failed control socket must keep the workbench available: {detail}")
        })
        .unwrap()
        .register(&registered);
        let expired_before_ready = !expired.exists();

        let host = registered
            .hosts
            .into_inner()
            .unwrap()
            .pop()
            .expect("workbench registered");
        let Some(IsolationCheck::Failed { detail }) = &host.startup.isolation else {
            panic!("startup must report failed isolation");
        };
        assert!(detail.contains("执行监督器控制 socket"), "{detail}");
        assert!(matches!(
            host.startup.gateway,
            Some(GatewayStartup::Connected { .. })
        ));
        assert_eq!(
            registered.startup.into_inner().unwrap(),
            std::slice::from_ref(&host.startup)
        );
        assert!(registered.blocked.into_inner().unwrap().is_empty());
        let prior = host.runs.run_detail("prior").unwrap().unwrap();
        assert_eq!(prior.run.status, RunStatus::Completed);
        assert_eq!(prior.run.output.as_deref(), Some("existing reply"));
        let opened = host.workbench.open(async { Ok(Some(root.clone())) }).await;
        assert!(
            matches!(opened, OpenWorkspace::Opened { view, .. } if view.workspace.id == workspace.id)
        );
        let OpenFile::Opened { file } = host.editor.open("notes.txt", false).unwrap() else {
            panic!("the editor must open workspace files in degraded mode");
        };
        let saved = host
            .editor
            .save(&SaveFile {
                workspace_id: Some(workspace.id.clone()),
                path: file.path,
                target: file.target,
                base: file.version.sha256,
                text: "after\n".into(),
                eol: LineEnding::Lf,
                decision: None,
            })
            .unwrap();
        assert!(matches!(saved, SaveOutcome::Saved { .. }), "{saved:?}");
        assert_eq!(
            std::fs::read_to_string(root.join("notes.txt")).unwrap(),
            "after\n"
        );
        let refused = host
            .runs
            .start_run(&TurnSubmission {
                workspace_id: workspace.id,
                task_id: None,
                input: "must remain unaccepted".into(),
                attachments: Vec::new(),
                gate_decision: None,
                idempotency_key: "degraded-launch".into(),
            })
            .unwrap_err();
        assert!(refused.contains("隔离自检未通过"), "{refused}");
        assert_eq!(host.runs.runs().unwrap(), [prior.run]);
        let shutdown = crate::close_exiting(host.shutdown(), &activation).await;
        assert!(shutdown.supervisors.exits.is_empty(), "{shutdown:?}");
        assert!(shutdown.problems.is_empty(), "{shutdown:?}");
        assert!(
            socket.is_dir(),
            "shutdown does not own the obstructing directory"
        );
        let mut run = std::fs::read_dir(data.path().join("run"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect::<Vec<_>>();
        run.sort();
        assert_eq!(
            run,
            ["supervisor.sock"],
            "a degraded exit leaves no socket it created"
        );
        assert!(
            expired_before_ready,
            "a short degraded startup must expire supervisor archives before publishing Ready"
        );
    }

    #[tokio::test]
    async fn a_running_host_expires_old_log_archives_without_waiting_for_rotation() {
        let data = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        let Launched::Ready(host) = Host::start(
            Arc::new(AppDataArea::acquire(data.path()).unwrap()),
            GatewayLaunch::development,
            SupervisorLaunch::development(cache.path().join("exec")),
            ModelSources::unconfigured(),
            Box::new(|_| {}),
        )
        .await
        .unwrap() else {
            panic!("a fresh data area starts the host");
        };
        let logs = data.path().join("logs");
        let expired = ["host.log.1", "gateway.log.1", "supervisor.log.1"]
            .map(|name| expired_archive(&logs, name));
        const DAY_MS: i64 = 86_400_000;
        let now = crate::shared::now_millis();
        let host_log = &host.area.logs().host;
        // 启动时那一次维护作业（票 126）也写宿主日志；等它写完再取基准。
        while !maintenance_logged(data.path()) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let before = std::fs::read_to_string(host_log.path()).unwrap();
        let retained =
            serde_json::json!({ "at": now - 4 * DAY_MS, "event": "retained host record" });
        let old = serde_json::json!({ "at": now - 8 * DAY_MS, "event": "expired host record" });
        let newest = serde_json::json!({ "at": now, "event": "latest host record" });
        for record in [retained.clone(), old, newest.clone()] {
            host_log.append(record, false).unwrap();
        }
        let expected_host = format!("{before}{retained}\n{newest}\n");

        let archive = logs.join("gateway.log.2");
        let old = serde_json::json!({ "ts": now - 8 * DAY_MS, "line": "expired child record" });
        let retained =
            serde_json::json!({ "ts": now - 4 * DAY_MS, "line": "retained child record" });
        let expected_archive = format!("{retained}\nrecent undated archive row\n");
        std::fs::write(&archive, format!("{old}\n{expected_archive}")).unwrap();

        let cleaned = wait_for_log_retention(|| {
            expired.iter().all(|path| !path.exists())
                && std::fs::read_to_string(host_log.path()).as_deref().ok() == Some(&expected_host)
                && std::fs::read_to_string(&archive).as_deref().ok() == Some(&expected_archive)
        })
        .await;
        host.shutdown().await;
        assert!(
            cleaned,
            "the periodic sweep must expire old records from still-active logs and mixed archives, retaining recent and undated rows"
        );
    }

    /// 启动时经真实监督器做一次隔离自检；结果随就绪状态给出，监督器不可用时如实失败而不是悬而未决。
    #[tokio::test]
    async fn the_host_checks_isolation_once_at_startup_through_its_supervisor() {
        use durio_protocol::app::IsolationCheck;
        let data = tempfile::tempdir().unwrap();
        // 执行侧数据区与应用数据区分开（应用数据区是禁区）。
        let cache = tempfile::tempdir().unwrap();
        let start = |program: PathBuf| {
            let data = data.path().to_path_buf();
            let exec_area = cache.path().join("exec");
            async move {
                let launched = Host::start(
                    Arc::new(AppDataArea::reacquire(&data).unwrap()),
                    GatewayLaunch::development,
                    SupervisorLaunch { program, exec_area },
                    ModelSources::unconfigured(),
                    Box::new(|_| {}),
                )
                .await
                .unwrap();
                let Launched::Ready(host) = launched else {
                    panic!("a fresh data area starts the host");
                };
                let isolation = host.runs.readiness().isolation;
                host.shutdown().await;
                isolation
            }
        };

        let passed = start(crate::test_support::supervisor_program()).await;
        let failed = start(data.path().join("no-such-supervisor")).await;

        assert_eq!(passed, IsolationCheck::Passed);
        let IsolationCheck::Failed { detail } = failed else {
            panic!("a missing supervisor fails the startup self-check: {failed:?}");
        };
        assert!(detail.contains("no-such-supervisor"), "{detail}");
    }

    #[tokio::test]
    async fn the_gateway_waits_until_the_isolation_check_finishes_even_when_it_fails() {
        use std::os::unix::fs::PermissionsExt;
        use std::time::Duration;

        let data = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        let supervisor = data.path().join("probe-supervisor");
        let checking = data.path().join("checking-isolation");
        let release = data.path().join("release-isolation");
        let gateway = data.path().join("gateway-spawned");
        std::fs::write(&supervisor, format!(
            "#!/bin/sh\n: > {checking:?}\nwhile [ ! -e {release:?} ]; do /bin/sleep 0.025; done\nexit 17\n"
        )).unwrap();
        std::fs::set_permissions(&supervisor, std::fs::Permissions::from_mode(0o755)).unwrap();
        let starting = tokio::spawn(Host::start(
            Arc::new(AppDataArea::acquire(data.path()).unwrap()),
            |area| {
                GatewayLaunch {
                program: "/bin/sh".into(),
                args: vec!["-c".into(), format!(
                    "if [ -e {release:?} ]; then printf after; else printf before; fi > {gateway:?}",
                    release = area.root().join("release-isolation"),
                    gateway = area.root().join("gateway-spawned"),
                ).into()],
                restart: None,
                    startup_delays: &[],
                ..GatewayLaunch::development(area)
            }
            },
            SupervisorLaunch {
                program: supervisor,
                exec_area: cache.path().join("exec"),
            },
            ModelSources::unconfigured(),
            Box::new(|_| {}),
        ));
        let ready = tokio::time::timeout(Duration::from_secs(3), async {
            while !checking.exists() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await;
        // Let an already scheduled Gateway actually spawn while the supervisor is still in its probe.
        tokio::time::sleep(Duration::from_millis(300)).await;
        std::fs::write(release, "").unwrap();
        let Launched::Ready(host) = starting.await.unwrap().unwrap() else {
            panic!("a failed isolation check must keep the workbench available");
        };
        let mut status = host.gateway_status.clone();
        let _ = tokio::time::timeout(
            Duration::from_secs(3),
            status.wait_for(|update| {
                matches!(
                    update.status,
                    durio_protocol::app::GatewayStatus::Failed { .. }
                )
            }),
        )
        .await
        .expect("Gateway did not attempt startup")
        .unwrap();
        host.shutdown().await;
        ready.expect("supervisor probe did not start");
        assert!(matches!(
            host.runs.readiness().isolation,
            durio_protocol::app::IsolationCheck::Failed { .. }
        ));
        assert_eq!(
            std::fs::read_to_string(gateway).unwrap(),
            "after",
            "Gateway spawned before isolation finished"
        );
    }

    #[tokio::test]
    async fn startup_reports_a_missing_registered_tool_without_discarding_history() {
        use durio_protocol::app::{ToolCheck, ToolKind, ToolProblem, ToolchainStartup};

        let data = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        let workspace = tempfile::tempdir().unwrap();
        let tools = tempfile::tempdir().unwrap();
        let exec_area = cache.path().join("exec");
        let registered = {
            let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
            let mut store = CoreStore::open(area.clone()).unwrap().0;
            let registration = store
                .register_workspace(workspace.path().to_str().unwrap())
                .unwrap();
            let store = Arc::new(Mutex::new(store));
            crate::test_support::registered_toolchain(tools.path(), &area, &exec_area, &store)
                .await;
            area.exit_cleanly().unwrap();
            registration
        };
        std::fs::remove_file(tools.path().join("brew/bin/node")).unwrap();
        let Launched::Ready(host) = Host::start(
            Arc::new(AppDataArea::reacquire(data.path()).unwrap()),
            GatewayLaunch::development,
            SupervisorLaunch {
                program: crate::test_support::supervisor_program(),
                exec_area,
            },
            ModelSources::unconfigured(),
            Box::new(|_| {}),
        )
        .await
        .unwrap() else {
            panic!("a missing tool only degrades startup");
        };
        let toolchain = host.startup.toolchain.clone();
        assert_eq!(host.workbench.registrations().unwrap(), [registered]);
        host.shutdown().await;
        let Some(ToolchainStartup::Checked { view }) = toolchain else {
            panic!("the fifth startup step did not check the registered toolchain");
        };
        assert!(view.execution.is_none());
        assert!(
            view.tools
                .iter()
                .any(|tool| tool.registered.kind == ToolKind::Node
                    && matches!(
                        tool.check,
                        ToolCheck::Problem {
                            problem: ToolProblem::Missing { .. }
                        }
                    ))
        );
    }

    #[tokio::test]
    async fn the_host_workbench_refuses_its_own_data_area_and_the_account_home() {
        use durio_protocol::app::{NotOpenedReason, OpenWorkspace};
        let data = tempfile::tempdir().unwrap();
        let Launched::Ready(host) = Host::launch(
            Ok(data.path().to_path_buf()),
            Ok(data.path().join("cache")),
            ModelSources::unconfigured(),
            Box::new(|_| {}),
        )
        .await
        .unwrap() else {
            panic!("a fresh data area starts the host");
        };
        let reason = |outcome| match outcome {
            OpenWorkspace::NotOpened { reason, .. } => reason,
            other => panic!("expected a refusal: {other:?}"),
        };
        let home = durio_platform::current().user_home().unwrap();
        let control_sockets = data.path().join("run");

        let own_data = host
            .workbench
            .open(async { Ok(Some(control_sockets)) })
            .await;
        let account_home = host.workbench.open(async { Ok(Some(home)) }).await;

        assert_eq!(reason(own_data), NotOpenedReason::ControlData);
        assert_eq!(reason(account_home), NotOpenedReason::HomeDirectory);
        assert_eq!(host.workbench.current().unwrap(), None);
        host.shutdown().await;
    }

    const KEYCHAIN_SERVICE: &str = "app.durio.desktop.test.model-service";
    const SECRET: &str = "sk-synthetic-host-keychain-secret";

    /// 上一次启动保存了设置并正常退出；本次启动用内存凭证库替身（预置 `credential`）经宿主入口启动。
    async fn launch_after_saving(
        data: &std::path::Path,
        credential: Result<&str, durio_platform::CredentialFailure>,
    ) -> Host {
        {
            let area = Arc::new(AppDataArea::acquire(data).unwrap());
            let (mut store, _) = CoreStore::open(area.clone()).unwrap();
            store
                .save_model_settings(&durio_protocol::app::ModelSettings {
                    label: "OpenDesign".into(),
                    base_url: "https://api.example.test/v1".into(),
                    model_id: "model-a".into(),
                    credential_name: "opendesign".into(),
                })
                .unwrap();
            drop(store);
            area.exit_cleanly().unwrap();
        }
        let credentials = Arc::new(crate::test_support::FakeCredentials::default());
        credentials.set(KEYCHAIN_SERVICE, "opendesign", credential);
        let sources = ModelSources::new(Box::new(|_| None), credentials, KEYCHAIN_SERVICE.into());
        let Launched::Ready(host) = Host::start(
            Arc::new(AppDataArea::reacquire(data).unwrap()),
            GatewayLaunch::development,
            SupervisorLaunch::development(data.join("cache/exec")),
            sources,
            Box::new(|_| {}),
        )
        .await
        .unwrap() else {
            panic!("a ready store starts the host");
        };
        *host
    }

    #[tokio::test]
    async fn a_launch_uses_the_saved_settings_with_their_credential_from_the_keychain_seam() {
        use durio_protocol::app::{ActiveModel, CredentialState, ModelSource};
        let data = tempfile::tempdir().unwrap();

        let host = launch_after_saving(data.path(), Ok(SECRET)).await;

        let view = host.model.view().unwrap();
        let ActiveModel::Ready { source, service } = &view.active else {
            panic!("the saved settings are used: {:?}", view.active);
        };
        assert_eq!(source, &ModelSource::Settings { revision: Some(1) });
        assert_eq!(
            service.credential_source,
            "登录钥匙串 opendesign（设置修订 1）"
        );
        assert_eq!(service.model_id, "model-a");
        assert_eq!(view.credential, CredentialState::Available);
        assert_eq!(host.runs.readiness().model_service.as_ref(), Some(service));
        host.shutdown().await;
        for (path, bytes) in crate::test_support::all_file_bytes(data.path()) {
            assert!(
                !crate::test_support::contains(&bytes, SECRET),
                "credential in {}",
                path.display()
            );
        }
    }

    /// 票 70：界面的使用状态变更经宿主入口生效，交回变更后的设置；没有设置时不变更并说明原因。
    #[tokio::test]
    async fn a_service_change_through_the_host_returns_the_settings_it_left() {
        use durio_protocol::app::{ActiveModel, ModelServiceState};
        let data = tempfile::tempdir().unwrap();
        let host = launch_after_saving(data.path(), Ok(SECRET)).await;

        let changed =
            Host::change_model_service(&host.runs, &host.model, ModelServiceChange::Disable)
                .unwrap();

        assert_eq!(changed.affected_runs, Vec::<String>::new());
        assert_eq!(
            changed.view.saved.as_ref().map(|s| s.state),
            Some(ModelServiceState::Disabled)
        );
        assert!(matches!(changed.view.active, ActiveModel::Unusable { .. }));
        Host::change_model_service(&host.runs, &host.model, ModelServiceChange::Delete).unwrap();
        let refused =
            Host::change_model_service(&host.runs, &host.model, ModelServiceChange::Enable)
                .unwrap_err();
        assert!(refused.contains("已删除"), "{refused}");
        host.shutdown().await;
    }

    #[tokio::test]
    async fn a_launch_whose_keychain_credential_is_refused_blocks_runs_and_says_why() {
        use durio_protocol::app::{ActiveModel, ModelSource};
        let data = tempfile::tempdir().unwrap();

        let host = launch_after_saving(
            data.path(),
            Err(durio_platform::CredentialFailure::Denied { code: -128 }),
        )
        .await;

        let blocked = host.runs.readiness().blocked.unwrap();
        assert!(blocked.contains("被拒绝（OSStatus -128）"), "{blocked}");
        assert!(matches!(
            host.model.view().unwrap().active,
            ActiveModel::Unusable {
                source: ModelSource::Settings { revision: Some(1) },
                ..
            }
        ));
        assert_eq!(host.runs.readiness().model_service, None);
        host.shutdown().await;
    }

    /// 上次运行时仍待批的审批（票 57）：宿主重新启动后原操作已不在等待，审批过时，之后的批准不生效。
    #[tokio::test]
    async fn an_approval_still_pending_when_the_app_last_stopped_is_stale_after_a_restart() {
        use durio_protocol::app::{ApprovalAnswer, ApprovalDecision, ApprovalState};
        use durio_protocol::control::AccessAction;
        let data = tempfile::tempdir().unwrap();
        let project = tempfile::tempdir().unwrap();
        let approval = {
            let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
            let (mut store, _) = CoreStore::open(area.clone()).unwrap();
            let workspace = store
                .register_workspace(project.path().to_str().unwrap())
                .unwrap();
            let binding = durio_protocol::app::ProviderBinding {
                agent_provider: "pi-sdk".into(),
                sdk_package: "pkg".into(),
                sdk_version: "1".into(),
                adapter_version: "1".into(),
                service_id: None,
                model_service: "svc".into(),
                model_id: "m".into(),
                protocol: "openai-responses".into(),
                upstream_base_url: "http://127.0.0.1:1/v1".into(),
                relay_endpoint: "http://127.0.0.1:2/runs/r/v1".into(),
                credential_source: None,
                model_source: None,
                parameters: None,
            };
            let new = crate::store::NewRun {
                run_id: "r",
                workspace_id: &workspace.id,
                input: "hi",
                binding: &binding,
            };
            store.accept_run(new).unwrap();
            store.inject_failure_for_test(
                "INSERT INTO model_request VALUES ('q', 'r', 1, 'agent', 1);
                 INSERT INTO tool_call_proposal VALUES ('r', 'call_1', 'q');",
            );
            let tool = store
                .register_tool_call(&crate::store::NewToolCall {
                    run_id: "r",
                    provider_call_id: "call_1|fc",
                    model_call_id: "call_1",
                    tool: "bash",
                    command: "cat ../outside/x",
                    workspace_root: project.path().to_str().unwrap(),
                    executor: "executionSupervisor",
                    proposed_by: "q",
                })
                .unwrap();
            let resources = [crate::approvals::Resource {
                requested: "../outside".into(),
                resolved: "/real/outside".into(),
                action: AccessAction::Read,
                identity: "v:1".into(),
            }];
            let approval = store
                .request_approval(&crate::store::NewApproval {
                    run_id: "r",
                    tool_call_id: &tool,
                    resources: &resources,
                    purpose: "p",
                    expires_at: i64::MAX,
                })
                .unwrap();
            drop(store);
            area.exit_cleanly().unwrap();
            approval
        };

        let Launched::Ready(host) = Host::start(
            Arc::new(AppDataArea::reacquire(data.path()).unwrap()),
            GatewayLaunch::development,
            SupervisorLaunch::development(data.path().join("cache/exec")),
            ModelSources::unconfigured(),
            Box::new(|_| {}),
        )
        .await
        .unwrap() else {
            panic!("a ready store starts the host");
        };

        let detail = host.runs.run_detail("r").unwrap().unwrap();
        assert!(
            matches!(&detail.approvals[0].state, ApprovalState::Stale { detail, .. } if detail.contains("重新启动")),
            "{:?}",
            detail.approvals
        );
        let late = host
            .runs
            .answer_approval(&approval, &ApprovalDecision::Approve { save_as_rule: true })
            .unwrap();
        assert!(matches!(late, ApprovalAnswer::Refused { .. }), "{late:?}");
        host.shutdown().await;
    }

    /// 票 71（Q2）：上次运行时仍在进行的模型调用，中继已随宿主退出：重启后记为未记录，不再显示为进行中。
    #[tokio::test]
    async fn a_model_call_still_in_flight_when_the_app_last_stopped_reads_as_unrecorded_after_a_restart()
     {
        use durio_protocol::app::AttemptState;
        let data = tempfile::tempdir().unwrap();
        let project = tempfile::tempdir().unwrap();
        {
            let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
            let (mut store, _) = CoreStore::open(area.clone()).unwrap();
            let workspace = store
                .register_workspace(project.path().to_str().unwrap())
                .unwrap();
            let binding = durio_protocol::app::ProviderBinding {
                agent_provider: "pi-sdk".into(),
                sdk_package: "pkg".into(),
                sdk_version: "1".into(),
                adapter_version: "1".into(),
                service_id: None,
                model_service: "svc".into(),
                model_id: "m".into(),
                protocol: "openai-responses".into(),
                upstream_base_url: "http://127.0.0.1:1/v1".into(),
                relay_endpoint: "http://127.0.0.1:2/runs/r/v1".into(),
                credential_source: None,
                model_source: None,
                parameters: None,
            };
            store
                .accept_run(crate::store::NewRun {
                    run_id: "r",
                    workspace_id: &workspace.id,
                    input: "hi",
                    binding: &binding,
                })
                .unwrap();
            let request = crate::blob_store::BlobStore::new(area.clone())
                .put(b"{}", "application/json")
                .unwrap();
            let ids = store
                .begin_attempt("r", "POST", "/responses", &request, &[])
                .unwrap();
            store
                .mark_attempt_sent(&ids.attempt_id, "synthetic-version")
                .unwrap();
            drop(store);
            area.exit_cleanly().unwrap();
        }

        let Launched::Ready(host) = Host::start(
            Arc::new(AppDataArea::reacquire(data.path()).unwrap()),
            GatewayLaunch::development,
            SupervisorLaunch::development(data.path().join("cache/exec")),
            ModelSources::unconfigured(),
            Box::new(|_| {}),
        )
        .await
        .unwrap() else {
            panic!("a ready store starts the host");
        };

        let detail = host.runs.run_detail("r").unwrap().unwrap();
        let attempt = &detail.model_requests[0].attempts[0];
        assert_eq!(attempt.state, AttemptState::Unrecorded);
        assert_eq!(attempt.ended_at, None, "no end is made up");
        host.shutdown().await;
    }

    /// 票 58：上次运行时仍未结束的暂停，原执行已随宿主退出：重启后不显示为已暂停，继续答复需要重建、不另建 Run。
    #[tokio::test]
    async fn a_pause_left_open_when_the_app_last_stopped_ends_on_restart_and_asks_for_a_rebuild() {
        use durio_protocol::app::{RunControlKind, RunControlOutcome};
        let data = tempfile::tempdir().unwrap();
        let project = tempfile::tempdir().unwrap();
        let pause = {
            let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
            let (mut store, _) = CoreStore::open(area.clone()).unwrap();
            let workspace = store
                .register_workspace(project.path().to_str().unwrap())
                .unwrap();
            let binding = durio_protocol::app::ProviderBinding {
                agent_provider: "pi-sdk".into(),
                sdk_package: "pkg".into(),
                sdk_version: "1".into(),
                adapter_version: "1".into(),
                service_id: None,
                model_service: "svc".into(),
                model_id: "m".into(),
                protocol: "openai-responses".into(),
                upstream_base_url: "http://127.0.0.1:1/v1".into(),
                relay_endpoint: "http://127.0.0.1:2/runs/r/v1".into(),
                credential_source: None,
                model_source: None,
                parameters: None,
            };
            store
                .accept_run(crate::store::NewRun {
                    run_id: "r",
                    workspace_id: &workspace.id,
                    input: "hi",
                    binding: &binding,
                })
                .unwrap();
            let receipt = crate::store::CommandReceipt {
                scope: "pauseRun",
                key: "k",
                content_sha256: "c",
            };
            let pause = store.begin_pause("r", &receipt).unwrap();
            store.mark_paused(&pause).unwrap();
            drop(store);
            area.exit_cleanly().unwrap();
            pause
        };

        let Launched::Ready(host) = Host::start(
            Arc::new(AppDataArea::reacquire(data.path()).unwrap()),
            GatewayLaunch::development,
            SupervisorLaunch::development(data.path().join("cache/exec")),
            ModelSources::unconfigured(),
            Box::new(|_| {}),
        )
        .await
        .unwrap() else {
            panic!("a ready store starts the host");
        };

        assert_eq!(host.runs.run_detail("r").unwrap().unwrap().run.pause, None);
        let late = host.runs.resume_run("r", &pause).unwrap();
        assert!(
            matches!(&late.outcome, RunControlOutcome::NeedsRebuild { detail } if detail.contains("新 Run")),
            "{late:?}"
        );
        assert_eq!(host.runs.runs().unwrap().len(), 1, "no new run is made up");
        let controls = host.runs.run_detail("r").unwrap().unwrap().controls;
        assert_eq!(
            controls.last().map(|c| c.kind),
            Some(RunControlKind::Resume)
        );
        host.shutdown().await;
    }

    async fn start_on_capturing(data: &Path) -> (Launched, Arc<Mutex<Vec<UiEvent>>>) {
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = events.clone();
        let launched = Host::start(
            Arc::new(AppDataArea::reacquire(data).unwrap()),
            GatewayLaunch::development,
            SupervisorLaunch::development(data.join("cache/exec")),
            ModelSources::unconfigured(),
            Box::new(move |ev| sink.lock().unwrap().push(ev)),
        )
        .await
        .unwrap();
        (launched, events)
    }

    /// 刷平 WAL 后定点破坏指定表的根 B-tree 页（位于页 2 及以后，不动页 1 文件头与 `sqlite_schema`）。
    fn corrupt_table_root_page(core_db: &Path, table: &str) {
        use std::io::{Seek, SeekFrom, Write};
        let (page_size, rootpage): (usize, usize) = {
            let conn = rusqlite::Connection::open(core_db).unwrap();
            conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
                .unwrap();
            let page_size: usize = conn
                .pragma_query_value(None, "page_size", |r| r.get(0))
                .unwrap();
            let rootpage: usize = conn
                .query_row(
                    "SELECT rootpage FROM sqlite_schema WHERE type = 'table' AND name = ?1",
                    [table],
                    |r| r.get(0),
                )
                .unwrap();
            (page_size, rootpage)
        };
        assert!(rootpage >= 2, "table {table} rootpage must be >= 2");
        let offset = ((rootpage - 1) * page_size) as u64;
        let mut file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(core_db)
            .unwrap();
        file.seek(SeekFrom::Start(offset)).unwrap();
        file.write_all(&[0xFFu8; 64]).unwrap();
        file.sync_all().unwrap();
    }

    /// 票 152：统一恢复能力开关单源矩阵（所有 8 种 `StoreStartup` 变体）及非损坏态拒绝新建空库。
    #[tokio::test]
    async fn startup_report_capability_flags_match_single_source_matrix() {
        use durio_protocol::app::IntegrityCheck;
        let cases = [
            (
                StoreStartup::Ready {
                    integrity: IntegrityCheck::NotRun,
                    schema: SchemaChange::Current {
                        version: SCHEMA_VERSION,
                    },
                },
                (false, false, false),
            ),
            (
                StoreStartup::NewerSchema {
                    integrity: IntegrityCheck::NotRun,
                    found: SCHEMA_VERSION + 1,
                    supported: SCHEMA_VERSION,
                },
                (true, true, false),
            ),
            (
                StoreStartup::MigrationFailed {
                    integrity: IntegrityCheck::NotRun,
                    from: 6,
                    to: SCHEMA_VERSION,
                    failed_version: 7,
                    detail: "boom".into(),
                    snapshot: None,
                },
                (true, true, false),
            ),
            (
                StoreStartup::Damaged {
                    findings: vec!["corrupt".into()],
                },
                (true, true, true),
            ),
            (
                StoreStartup::Unreadable {
                    detail: "io".into(),
                },
                (true, true, true),
            ),
            (
                StoreStartup::VersionUnreadable {
                    integrity: IntegrityCheck::NotRun,
                    detail: "bad".into(),
                },
                (true, true, true),
            ),
            (
                StoreStartup::SnapshotFailed {
                    integrity: IntegrityCheck::NotRun,
                    from: 6,
                    to: SCHEMA_VERSION,
                    detail: "disk full".into(),
                },
                (false, true, false),
            ),
            (
                StoreStartup::WriteOpenFailed {
                    integrity: IntegrityCheck::NotRun,
                    from: SCHEMA_VERSION,
                    to: SCHEMA_VERSION,
                    detail: "readonly".into(),
                    snapshot: None,
                },
                (false, true, false),
            ),
            (
                StoreStartup::StorageUnavailable {
                    kind: durio_protocol::app::StorageStartupIssue::DiskFull,
                    integrity: IntegrityCheck::NotRun,
                    detail: "ENOSPC".into(),
                },
                (false, false, false),
            ),
            (
                StoreStartup::StorageUnavailable {
                    kind: durio_protocol::app::StorageStartupIssue::IoError,
                    integrity: IntegrityCheck::NotRun,
                    detail: "EIO".into(),
                },
                (false, false, false),
            ),
        ];
        for (store, expected) in cases {
            let actual = (
                offers_snapshot_restore(&store),
                offers_full_backup_restore(&store),
                offers_fresh_store(&store),
            );
            assert_eq!(actual, expected, "capability mismatch for {store:?}");
        }

        // 端到端：NewerSchema 进入受阻页时允许完整备份与快照恢复，拒绝新建空库。
        let data = tempfile::tempdir().unwrap();
        {
            let conn = rusqlite::Connection::open(data.path().join("core.db")).unwrap();
            conn.pragma_update(None, "user_version", SCHEMA_VERSION + 5)
                .unwrap();
        }
        let Launched::Blocked(blocked) = start_on(data.path()).await else {
            panic!("newer schema must block");
        };
        assert!(blocked.report.snapshot_restore);
        assert!(blocked.report.full_backup_restore);
        assert!(!blocked.report.fresh_store_reset);
        let err = blocked.create_fresh_store().await.unwrap_err();
        assert!(
            err.contains("只有核心库损坏或无法读取时才允许新建空库"),
            "{err}"
        );
        blocked.shutdown();
    }

    /// 票 152：主动 `check_store_integrity` 在完好库通过；命中损坏时立即停写、停维护、写 `corrupt:<pid>`、
    /// 发 `UiEvent::StoreCorruption`、关闭／重启前不抹除标记，且重启必进损坏恢复门禁且原库不被改动。
    #[tokio::test]
    async fn check_store_integrity_ok_on_healthy_db_and_trips_write_halt_on_damaged_db() {
        let data = tempfile::tempdir().unwrap();
        let ws_dir = tempfile::tempdir().unwrap();
        let other_ws = tempfile::tempdir().unwrap();
        let backup_out = tempfile::tempdir().unwrap();
        let (Launched::Ready(host), events) = start_on_capturing(data.path()).await else {
            panic!("fresh data area must start ready");
        };

        // 1. 写入一条真实 Run（确保 turn 表有数据页），完好库主动核对返回 ok: true。
        {
            let mut store = CoreStore::lock(host.workbench.store()).unwrap();
            let ws = store
                .register_workspace(ws_dir.path().to_str().unwrap())
                .unwrap();
            let binding = durio_protocol::app::ProviderBinding {
                agent_provider: "pi-sdk".into(),
                sdk_package: "pkg".into(),
                sdk_version: "1".into(),
                adapter_version: "1".into(),
                service_id: None,
                model_service: "svc".into(),
                model_id: "m".into(),
                protocol: "openai-responses".into(),
                upstream_base_url: "http://127.0.0.1:1/v1".into(),
                relay_endpoint: "http://127.0.0.1:2/runs/r/v1".into(),
                credential_source: None,
                model_source: None,
                parameters: None,
            };
            store
                .accept_run(crate::store::NewRun {
                    run_id: "r-check",
                    workspace_id: &ws.id,
                    input: "hello",
                    binding: &binding,
                })
                .unwrap();
            store
                .finish_run(
                    "r-check",
                    &durio_protocol::app::RunStatus::Completed,
                    Some("ok"),
                )
                .unwrap();
        }
        let ok_report = host.check_store_integrity().await.unwrap();
        assert!(ok_report.ok, "{ok_report:?}");
        assert!(ok_report.findings.is_empty());
        assert_eq!(host.store_corruption_status(), None);
        assert!(host.prepare_restart_for_recovery().await.is_err());

        // 2. 外部篡改 turn 根页，再次运行主动完整性核对。
        corrupt_table_root_page(&data.path().join("core.db"), "turn");
        let bad_report = host.check_store_integrity().await.unwrap();
        assert!(!bad_report.ok, "{bad_report:?}");
        assert!(!bad_report.findings.is_empty());

        let status = host
            .store_corruption_status()
            .expect("corruption status must be set");
        assert_eq!(status.source, StoreCorruptionSource::ManualCheck);
        assert_eq!(status.findings, bad_report.findings);
        assert!(
            events
                .lock()
                .unwrap()
                .iter()
                .any(|e| matches!(e, UiEvent::StoreCorruption(c) if c.source == StoreCorruptionSource::ManualCheck)),
            "UiEvent::StoreCorruption must be emitted"
        );
        let marker = std::fs::read_to_string(data.path().join("exit.marker")).unwrap();
        assert!(
            marker.starts_with("corrupt:"),
            "unexpected marker: {marker}"
        );
        let host_log = std::fs::read_to_string(data.path().join("logs/host.log")).unwrap();
        assert!(
            host_log.contains("\"event\":\"store-corruption-halt\""),
            "halt event must be logged: {host_log}"
        );

        // 3. 停写保护：新写入、启动新 Run、创建／恢复完整备份与维护作业均被阻止。
        let write_err = CoreStore::lock(host.workbench.store())
            .unwrap()
            .register_workspace(other_ws.path().to_str().unwrap())
            .unwrap_err();
        assert!(
            write_err.to_string().contains("停写保护态")
                || write_err.to_string().contains("readonly"),
            "unexpected write error: {write_err}"
        );
        let readiness = host.runs.readiness();
        assert!(
            readiness
                .blocked
                .as_deref()
                .is_some_and(|r| r.contains("核心库已检测到损坏")),
            "{readiness:?}"
        );
        let backup_err = host
            .create_full_backup(backup_out.path(), "0.1.0")
            .await
            .unwrap_err();
        assert!(backup_err.contains("停写保护态"), "{backup_err}");
        let restore_refused = host
            .restore_from_full_backup(backup_out.path())
            .await
            .unwrap();
        assert!(
            matches!(
                restore_refused,
                FullBackupRestoreOutcome::Refused {
                    reason: FullBackupRestoreRefusal::Busy { .. }
                }
            ),
            "{restore_refused:?}"
        );

        // 维护作业应因停写闸门直接早退，不回收过期孤儿 Blob 也不修剪快照。
        let orphan_blob = host
            .blobs
            .put(b"orphan while halted", "text/plain")
            .unwrap();
        let orphan_path = host.blobs.path_for_test(orphan_blob.id());
        std::fs::File::open(&orphan_path)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(2 * 86_400))
            .unwrap();
        let saved_snaps = five_snapshots(data.path());
        crate::maintenance::Maintenance::new(
            host.workbench.store().clone(),
            host.blobs.clone(),
            host.area.clone(),
            Arc::new(crate::shared::now_millis),
        )
        .run_once();
        assert!(
            orphan_path.exists(),
            "halted maintenance must not delete blobs"
        );
        let mut expected_snaps = saved_snaps.clone();
        expected_snaps.sort();
        assert_eq!(
            backups(data.path()),
            expected_snaps,
            "halted maintenance must not prune snapshots"
        );

        // 4. 安全重启收束不抹除 corrupt:<pid> 标记，再次启动必进 BlockedStartup (Damaged) 且原库字节不变。
        host.prepare_restart_for_recovery().await.unwrap();
        drop(host);
        let marker_after = std::fs::read_to_string(data.path().join("exit.marker")).unwrap();
        assert!(
            marker_after.starts_with("corrupt:"),
            "shutdown must preserve corrupt marker: {marker_after}"
        );
        let damaged_sha = crate::test_support::sha256(&data.path().join("core.db"));

        let Launched::Blocked(blocked) = start_on(data.path()).await else {
            panic!("restart after corruption halt must enter BlockedStartup");
        };
        assert!(
            matches!(blocked.report.store, StoreStartup::Damaged { .. }),
            "{:?}",
            blocked.report.store
        );
        assert!(blocked.report.snapshot_restore);
        assert!(blocked.report.full_backup_restore);
        assert!(blocked.report.fresh_store_reset);
        assert_eq!(
            crate::test_support::sha256(&data.path().join("core.db")),
            damaged_sha,
            "damaged core.db must remain byte-for-byte untouched"
        );
        blocked.shutdown();
    }

    /// 票 152：运行中常规数据库操作命中真实 `SQLITE_CORRUPT` 自动触发停写闸门（`source: Runtime`），
    /// 发出通知、拒写、保留 `corrupt:<pid>` 并在重启后强制进入启动恢复门禁。
    #[tokio::test]
    async fn runtime_sqlite_corrupt_automatically_trips_write_halt_and_blocks_next_start() {
        let data = tempfile::tempdir().unwrap();
        let ws_dir = tempfile::tempdir().unwrap();
        let other_ws = tempfile::tempdir().unwrap();

        // 阶段 1：正常启动写入 Workspace 与已结束 Run，然后干净关闭。
        {
            let Launched::Ready(host) = start_on(data.path()).await else {
                panic!("fresh start must succeed");
            };
            {
                let mut store = CoreStore::lock(host.workbench.store()).unwrap();
                let ws = store
                    .register_workspace(ws_dir.path().to_str().unwrap())
                    .unwrap();
                let binding = durio_protocol::app::ProviderBinding {
                    agent_provider: "pi-sdk".into(),
                    sdk_package: "pkg".into(),
                    sdk_version: "1".into(),
                    adapter_version: "1".into(),
                    service_id: None,
                    model_service: "svc".into(),
                    model_id: "m".into(),
                    protocol: "openai-responses".into(),
                    upstream_base_url: "http://127.0.0.1:1/v1".into(),
                    relay_endpoint: "http://127.0.0.1:2/runs/r/v1".into(),
                    credential_source: None,
                    model_source: None,
                    parameters: None,
                };
                store
                    .accept_run(crate::store::NewRun {
                        run_id: "r-rt",
                        workspace_id: &ws.id,
                        input: "prompt text",
                        binding: &binding,
                    })
                    .unwrap();
                store
                    .finish_run(
                        "r-rt",
                        &durio_protocol::app::RunStatus::Completed,
                        Some("reply"),
                    )
                    .unwrap();
            }
            host.shutdown().await;
        }

        // 阶段 2：在干净退出后仅破坏 `turn` 数据表根页（页 1 与 sqlite_schema 保持完好，故重启按 Q13 跳过 quick_check 进入主界面）。
        corrupt_table_root_page(&data.path().join("core.db"), "turn");

        let (Launched::Ready(host), events) = start_on_capturing(data.path()).await else {
            panic!(
                "clean exit with intact header/schema enters Ready until runtime touches corrupt page"
            );
        };
        assert_eq!(host.store_corruption_status(), None);

        // 阶段 3：真实运行期读取 `run_detail("r-rt")` 触及损坏的 `turn` 页，触发真实 SQLITE_CORRUPT。
        let read_err = host.runs.run_detail("r-rt").unwrap_err();
        assert!(
            read_err.contains("malformed") || read_err.contains("corrupt"),
            "expected SQLITE_CORRUPT error: {read_err}"
        );

        let status = host
            .store_corruption_status()
            .expect("runtime SQLITE_CORRUPT must trip StoreCorruptionGate automatically");
        assert_eq!(status.source, StoreCorruptionSource::Runtime);
        assert!(
            events
                .lock()
                .unwrap()
                .iter()
                .any(|e| matches!(e, UiEvent::StoreCorruption(c) if c.source == StoreCorruptionSource::Runtime)),
            "UiEvent::StoreCorruption(Runtime) must be emitted"
        );
        assert!(
            std::fs::read_to_string(data.path().join("exit.marker"))
                .unwrap()
                .starts_with("corrupt:")
        );

        // 后续任意新写入被立即拒绝。
        let write_err = CoreStore::lock(host.workbench.store())
            .unwrap()
            .register_workspace(other_ws.path().to_str().unwrap())
            .unwrap_err();
        assert!(
            write_err.to_string().contains("停写保护态")
                || write_err.to_string().contains("readonly"),
            "subsequent write must be blocked: {write_err}"
        );

        // 普通 shutdown 同样不得抹除 corrupt:<pid>。
        host.shutdown().await;
        drop(host);
        assert!(
            std::fs::read_to_string(data.path().join("exit.marker"))
                .unwrap()
                .starts_with("corrupt:")
        );

        // 重启必进入启动恢复门禁（Damaged）。
        let Launched::Blocked(blocked) = start_on(data.path()).await else {
            panic!("next start after runtime corruption must enter BlockedStartup");
        };
        assert!(matches!(blocked.report.store, StoreStartup::Damaged { .. }));
        assert!(blocked.report.snapshot_restore);
        assert!(blocked.report.full_backup_restore);
        assert!(blocked.report.fresh_store_reset);
        blocked.shutdown();
    }

    /// 票 152：启动恢复门禁三条恢复路径端到端验证（均从 `corrupt:<pid>` 损坏阻断态出发）：
    /// (a) 从完整备份恢复（`-corrupt` 移旁 + 重放账本 + 停用保存规则）；
    /// (b) 从迁移前快照恢复（`-corrupt` 移旁 + 重启迁移 + 重放账本）；
    /// (c) 新建空库（`-corrupt` 移旁 + 锁互斥 + 保留 `blobs/`/`backups/`/`ledger/` + 干净空库就绪）。
    #[tokio::test]
    async fn blocked_startup_all_three_recovery_paths_from_corrupt_state_end_to_end() {
        // --- (a) 从完整备份恢复 ---
        {
            let data = tempfile::tempdir().unwrap();
            let ws_dir = tempfile::tempdir().unwrap();
            let backup_out = tempfile::tempdir().unwrap();
            let Launched::Ready(host) = start_on(data.path()).await else {
                panic!("fresh start");
            };
            let ws_id = {
                let mut store = CoreStore::lock(host.workbench.store()).unwrap();
                let ws = store
                    .register_workspace(ws_dir.path().to_str().unwrap())
                    .unwrap();
                let binding = durio_protocol::app::ProviderBinding {
                    agent_provider: "pi-sdk".into(),
                    sdk_package: "pkg".into(),
                    sdk_version: "1".into(),
                    adapter_version: "1".into(),
                    service_id: None,
                    model_service: "svc".into(),
                    model_id: "m".into(),
                    protocol: "openai-responses".into(),
                    upstream_base_url: "http://127.0.0.1:1/v1".into(),
                    relay_endpoint: "http://127.0.0.1:2/runs/r/v1".into(),
                    credential_source: None,
                    model_source: None,
                    parameters: None,
                };
                store
                    .accept_run(crate::store::NewRun {
                        run_id: "r-full",
                        workspace_id: &ws.id,
                        input: "SECRET_BEFORE_CLEANUP",
                        binding: &binding,
                    })
                    .unwrap();
                store
                    .finish_run(
                        "r-full",
                        &durio_protocol::app::RunStatus::Completed,
                        Some("SECRET_REPLY"),
                    )
                    .unwrap();
                // 种一条保存的工作区规则，验证完整备份恢复重启后自动停用（RuleDisabled::SnapshotRestore）。
                store.inject_failure_for_test(&format!(
                    "PRAGMA foreign_keys = OFF;
                     INSERT INTO workspace_rule_set (workspace_id, version) VALUES ('{}', 1);
                     INSERT INTO workspace_rule
                         (id, workspace_id, path, action, purpose, approval_id, saved_at, removed_at)
                         VALUES (1, '{}', '/synthetic/ext', 'read', 'test', 'ap-1', 1, NULL);",
                    ws.id, ws.id
                ));
                ws.id
            };
            let created = host
                .create_full_backup(backup_out.path(), "0.1.0")
                .await
                .unwrap();
            // 备份之后执行内容清理，写入撤回账本。
            host.cleanup
                .clean(
                    &ws_id,
                    &durio_protocol::app::RunSelection::Runs {
                        run_ids: vec!["r-full".into()],
                    },
                    &Default::default(),
                )
                .unwrap();
            host.shutdown().await;
            drop(host);

            std::fs::write(data.path().join("core.db"), b"CORRUPTED_CORE_DB_A").unwrap();
            std::fs::write(data.path().join("exit.marker"), "corrupt:99991").unwrap();

            let Launched::Blocked(blocked) = start_on(data.path()).await else {
                panic!("corrupt store must block");
            };
            assert!(matches!(blocked.report.store, StoreStartup::Damaged { .. }));
            assert!(
                blocked.report.full_backup_restore
                    && blocked.report.snapshot_restore
                    && blocked.report.fresh_store_reset
            );
            let outcome = blocked
                .restore_from_full_backup(Path::new(&created.directory))
                .await
                .unwrap();
            let FullBackupRestoreOutcome::Restored { replaced, .. } = outcome else {
                panic!("expected Restored, got {outcome:?}");
            };
            assert!(replaced.ends_with("-corrupt"), "{replaced}");
            assert!(
                blocked
                    .create_fresh_store()
                    .await
                    .unwrap_err()
                    .contains("恢复已完成"),
                "duplicate recovery action must be refused"
            );
            blocked.shutdown();
            drop(blocked);

            let Launched::Ready(restarted) = start_on(data.path()).await else {
                panic!("restored full backup must start ready");
            };
            assert_eq!(restarted.startup.ledger_replay, Some(1));
            assert_eq!(
                restarted
                    .runs
                    .run_detail("r-full")
                    .unwrap()
                    .unwrap()
                    .run
                    .input,
                "",
                "cleaned content must stay cleared after ledger replay"
            );
            let rules = restarted.runs.workspace_rules(&ws_id).unwrap();
            assert_eq!(rules.rules.len(), 1);
            assert_eq!(
                rules.rules[0].disabled,
                Some(RuleDisabled::SnapshotRestore),
                "saved workspace rule must be disabled after restore"
            );
            restarted.shutdown().await;
        }

        // --- (b) 从迁移前快照恢复 ---
        {
            let (data, project) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
            let (workspace_id, run_id) =
                a_finished_run_before_the_cleanup_column(data.path(), project.path());
            let Launched::Ready(host) = start_on(data.path()).await else {
                panic!("upgrade start must succeed");
            };
            host.cleanup
                .clean(
                    &workspace_id,
                    &durio_protocol::app::RunSelection::Runs {
                        run_ids: vec![run_id.clone()],
                    },
                    &Default::default(),
                )
                .unwrap();
            host.shutdown().await;
            drop(host);

            std::fs::write(data.path().join("core.db"), b"CORRUPTED_CORE_DB_B").unwrap();
            std::fs::write(data.path().join("exit.marker"), "corrupt:99992").unwrap();

            let Launched::Blocked(blocked) = start_on(data.path()).await else {
                panic!("corrupt store must block");
            };
            assert!(matches!(blocked.report.store, StoreStartup::Damaged { .. }));
            let options = blocked.snapshot_restore_options().unwrap();
            assert_eq!(options.snapshots.len(), 1);
            let restored = blocked
                .restore_snapshot(&options.snapshots[0].name)
                .unwrap();
            assert!(restored.replaced.ends_with("-corrupt"), "{restored:?}");
            blocked.shutdown();
            drop(blocked);

            let Launched::Ready(restarted) = start_on(data.path()).await else {
                panic!("restored snapshot must migrate and open");
            };
            assert!(
                matches!(
                    restarted.startup.store,
                    StoreStartup::Ready {
                        schema: SchemaChange::Upgraded { .. },
                        ..
                    }
                ),
                "{:?}",
                restarted.startup.store
            );
            assert_eq!(restarted.startup.ledger_replay, Some(1));
            assert_eq!(
                restarted
                    .runs
                    .run_detail(&run_id)
                    .unwrap()
                    .unwrap()
                    .run
                    .input,
                ""
            );
            restarted.shutdown().await;
        }

        // --- (c) 新建空库（历史不可用）---
        {
            let data = tempfile::tempdir().unwrap();
            let ws_dir = tempfile::tempdir().unwrap();
            let Launched::Ready(host) = start_on(data.path()).await else {
                panic!("fresh start");
            };
            {
                let mut store = CoreStore::lock(host.workbench.store()).unwrap();
                store
                    .register_workspace(ws_dir.path().to_str().unwrap())
                    .unwrap();
            }
            let blob = host.blobs.put(b"preserve this blob", "text/plain").unwrap();
            let blob_path = host.blobs.path_for_test(blob.id());
            std::fs::create_dir_all(data.path().join("backups")).unwrap();
            let snap_path = data.path().join("backups/core-v55-keep.db");
            std::fs::write(&snap_path, b"keep backup").unwrap();
            std::fs::create_dir_all(data.path().join("ledger")).unwrap();
            let ledger_path = data.path().join("ledger/erasures.jsonl");
            std::fs::write(
                &ledger_path,
                b"{\"kind\":\"erasure\",\"at\":1,\"runIds\":[\"r-old\"]}\n",
            )
            .unwrap();
            host.shutdown().await;
            drop(host);

            std::fs::write(data.path().join("core.db"), b"CORRUPTED_CORE_DB_C").unwrap();
            std::fs::write(data.path().join("core.db-wal"), b"CORRUPTED_WAL_C").unwrap();
            std::fs::write(data.path().join("exit.marker"), "corrupt:99993").unwrap();

            let Launched::Blocked(blocked) = start_on(data.path()).await else {
                panic!("corrupt store must block");
            };
            assert!(matches!(blocked.report.store, StoreStartup::Damaged { .. }));
            assert!(blocked.report.fresh_store_reset);

            // restore_lock 并发互斥保护
            {
                let _held = blocked.lock_restore_for_test();
                let busy = blocked.create_fresh_store().await.unwrap_err();
                assert!(busy.contains("正在进行"), "{busy}");
            }

            let created = blocked.create_fresh_store().await.unwrap();
            let replaced = created.replaced.expect("damaged core.db must be sidelined");
            assert!(replaced.ends_with("-corrupt"), "{replaced}");
            assert_eq!(
                std::fs::read(Path::new(&replaced).join("core.db")).unwrap(),
                b"CORRUPTED_CORE_DB_C"
            );
            assert_eq!(
                std::fs::read(Path::new(&replaced).join("core.db-wal")).unwrap(),
                b"CORRUPTED_WAL_C"
            );
            assert!(blob_path.exists(), "blobs/ must not be deleted");
            assert!(snap_path.exists(), "backups/ must not be deleted");
            assert!(ledger_path.exists(), "ledger/ must not be deleted");
            assert!(
                std::fs::read_to_string(data.path().join("logs/host.log"))
                    .unwrap()
                    .contains("\"event\":\"fresh-store-reset\"")
            );
            assert!(
                blocked
                    .create_fresh_store()
                    .await
                    .unwrap_err()
                    .contains("恢复已完成")
            );
            blocked.shutdown();
            drop(blocked);

            let Launched::Ready(restarted) = start_on(data.path()).await else {
                panic!("fresh store reset must restart cleanly into Ready");
            };
            assert!(
                matches!(
                    restarted.startup.store,
                    StoreStartup::Ready {
                        schema: SchemaChange::Created {
                            version: SCHEMA_VERSION
                        },
                        ..
                    }
                ),
                "{:?}",
                restarted.startup.store
            );
            assert!(restarted.runs.runs().unwrap().is_empty());
            assert!(restarted.workbench.current().unwrap().is_none());
            restarted.shutdown().await;
        }
    }

    /// 票 152：`Host::search_history` 使用独立只读 WAL 连接执行全文检索；若 `fts_document`
    /// 页损坏命中 `SQLITE_CORRUPT`，同样立刻触发 `StoreCorruptionSource::Runtime` 停写闸门。
    #[tokio::test]
    async fn search_history_hitting_corrupt_fts_table_trips_runtime_write_halt() {
        let data = tempfile::tempdir().unwrap();
        let ws_dir = tempfile::tempdir().unwrap();
        let other_ws = tempfile::tempdir().unwrap();

        {
            let Launched::Ready(host) = start_on(data.path()).await else {
                panic!("fresh start must succeed");
            };
            {
                let mut store = CoreStore::lock(host.workbench.store()).unwrap();
                let ws = store
                    .register_workspace(ws_dir.path().to_str().unwrap())
                    .unwrap();
                let binding = durio_protocol::app::ProviderBinding {
                    agent_provider: "pi-sdk".into(),
                    sdk_package: "pkg".into(),
                    sdk_version: "1".into(),
                    adapter_version: "1".into(),
                    service_id: None,
                    model_service: "svc".into(),
                    model_id: "m".into(),
                    protocol: "openai-responses".into(),
                    upstream_base_url: "http://127.0.0.1:1/v1".into(),
                    relay_endpoint: "http://127.0.0.1:2/runs/r/v1".into(),
                    credential_source: None,
                    model_source: None,
                    parameters: None,
                };
                store
                    .accept_run(crate::store::NewRun {
                        run_id: "r-fts",
                        workspace_id: &ws.id,
                        input: "unique_fts_corruption_probe_token",
                        binding: &binding,
                    })
                    .unwrap();
                store
                    .finish_run(
                        "r-fts",
                        &durio_protocol::app::RunStatus::Completed,
                        Some("probe reply"),
                    )
                    .unwrap();
            }
            host.shutdown().await;
        }

        // 干净退出后定点破坏 `fts_document` 根页（不动页 1 与 sqlite_schema）。
        corrupt_table_root_page(&data.path().join("core.db"), "fts_document");

        let (Launched::Ready(host), events) = start_on_capturing(data.path()).await else {
            panic!("clean exit with intact header/schema enters Ready");
        };
        assert_eq!(host.store_corruption_status(), None);

        let err = host
            .search_history(&durio_protocol::app::HistorySearchQuery {
                query: "unique_fts_corruption_probe_token".into(),
                project_id: None,
                entity_kinds: None,
                limit: None,
            })
            .await
            .unwrap_err();
        assert!(
            err.contains("malformed") || err.contains("corrupt"),
            "expected SQLITE_CORRUPT from search_history: {err}"
        );

        let status = host
            .store_corruption_status()
            .expect("search_history SQLITE_CORRUPT must trip StoreCorruptionGate");
        assert_eq!(status.source, StoreCorruptionSource::Runtime);
        assert!(
            events
                .lock()
                .unwrap()
                .iter()
                .any(|e| matches!(e, UiEvent::StoreCorruption(c) if c.source == StoreCorruptionSource::Runtime)),
            "UiEvent::StoreCorruption(Runtime) must be emitted"
        );
        assert!(
            std::fs::read_to_string(data.path().join("exit.marker"))
                .unwrap()
                .starts_with("corrupt:")
        );
        let write_err = CoreStore::lock(host.workbench.store())
            .unwrap()
            .register_workspace(other_ws.path().to_str().unwrap())
            .unwrap_err();
        assert!(
            write_err.to_string().contains("停写保护态")
                || write_err.to_string().contains("readonly"),
            "subsequent write must be refused after search_history halt: {write_err}"
        );

        host.shutdown().await;
        drop(host);
        let Launched::Blocked(blocked) = start_on(data.path()).await else {
            panic!("next start must enter BlockedStartup after search_history corruption halt");
        };
        assert!(matches!(blocked.report.store, StoreStartup::Damaged { .. }));
        blocked.shutdown();
    }

    /// 票 151↔152：`Host::create_full_backup` 经共享 `ObservedReadOnlyConn` 执行 `VACUUM INTO`；
    /// 若命中损坏页（`SQLITE_CORRUPT`），必须立即触发 `StoreCorruptionSource::Runtime` 停写闸门、
    /// 写 `corrupt:<pid>`、发 `UiEvent::StoreCorruption`、拒绝后续写入并在重启后进入启动恢复门禁。
    #[tokio::test]
    async fn create_full_backup_hitting_corrupt_page_trips_runtime_write_halt() {
        let data = tempfile::tempdir().unwrap();
        let ws_dir = tempfile::tempdir().unwrap();
        let other_ws = tempfile::tempdir().unwrap();
        let backup_out = tempfile::tempdir().unwrap();

        {
            let Launched::Ready(host) = start_on(data.path()).await else {
                panic!("fresh start must succeed");
            };
            {
                let mut store = CoreStore::lock(host.workbench.store()).unwrap();
                let ws = store
                    .register_workspace(ws_dir.path().to_str().unwrap())
                    .unwrap();
                let binding = durio_protocol::app::ProviderBinding {
                    agent_provider: "pi-sdk".into(),
                    sdk_package: "pkg".into(),
                    sdk_version: "1".into(),
                    adapter_version: "1".into(),
                    service_id: None,
                    model_service: "svc".into(),
                    model_id: "m".into(),
                    protocol: "openai-responses".into(),
                    upstream_base_url: "http://127.0.0.1:1/v1".into(),
                    relay_endpoint: "http://127.0.0.1:2/runs/r/v1".into(),
                    credential_source: None,
                    model_source: None,
                    parameters: None,
                };
                store
                    .accept_run(crate::store::NewRun {
                        run_id: "r-backup-corrupt",
                        workspace_id: &ws.id,
                        input: "backup corruption probe",
                        binding: &binding,
                    })
                    .unwrap();
                store
                    .finish_run(
                        "r-backup-corrupt",
                        &durio_protocol::app::RunStatus::Completed,
                        Some("probe reply"),
                    )
                    .unwrap();
            }
            host.shutdown().await;
        }

        // 干净退出后定点破坏 `turn` 数据表根页（页 1 与 sqlite_schema 保持完好，故重启进入主界面）。
        corrupt_table_root_page(&data.path().join("core.db"), "turn");

        let (Launched::Ready(host), events) = start_on_capturing(data.path()).await else {
            panic!("clean exit with intact header/schema enters Ready");
        };
        assert_eq!(host.store_corruption_status(), None);

        let err = host
            .create_full_backup(backup_out.path(), "0.1.0")
            .await
            .unwrap_err();
        assert!(
            err.contains("malformed") || err.contains("corrupt"),
            "expected SQLITE_CORRUPT from create_full_backup: {err}"
        );
        assert_eq!(
            std::fs::read_dir(backup_out.path()).unwrap().count(),
            0,
            "failed backup must clean up staging directory and leave no artifact"
        );

        let status = host
            .store_corruption_status()
            .expect("create_full_backup SQLITE_CORRUPT must trip StoreCorruptionGate");
        assert_eq!(status.source, StoreCorruptionSource::Runtime);
        assert!(
            events
                .lock()
                .unwrap()
                .iter()
                .any(|e| matches!(e, UiEvent::StoreCorruption(c) if c.source == StoreCorruptionSource::Runtime)),
            "UiEvent::StoreCorruption(Runtime) must be emitted"
        );
        assert!(
            std::fs::read_to_string(data.path().join("exit.marker"))
                .unwrap()
                .starts_with("corrupt:")
        );
        let write_err = CoreStore::lock(host.workbench.store())
            .unwrap()
            .register_workspace(other_ws.path().to_str().unwrap())
            .unwrap_err();
        assert!(
            write_err.to_string().contains("停写保护态")
                || write_err.to_string().contains("readonly"),
            "subsequent write must be refused after create_full_backup halt: {write_err}"
        );
        let second_backup_err = host
            .create_full_backup(backup_out.path(), "0.1.0")
            .await
            .unwrap_err();
        assert!(
            second_backup_err.contains("停写保护态"),
            "subsequent backup must be refused while halted: {second_backup_err}"
        );

        host.shutdown().await;
        drop(host);
        let Launched::Blocked(blocked) = start_on(data.path()).await else {
            panic!("next start must enter BlockedStartup after create_full_backup corruption halt");
        };
        assert!(matches!(
            blocked.report.previous_exit,
            PreviousExit::CorruptHalt { .. }
        ));
        assert!(matches!(blocked.report.store, StoreStartup::Damaged { .. }));
        blocked.shutdown();
    }
}
