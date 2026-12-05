mod approvals;
mod baseline;
mod blob_store;
mod buffers;
mod checkpoint_retention;
mod clone;
mod data_area;
mod detached_jobs;
mod diagnostics;
mod editor;
mod execution_gate;
mod file_tools;
mod file_watch;
mod full_backup;
mod gateway;
mod git_panel;
mod git_read;
mod host;
mod identification;
mod instance;
mod instructions;
mod ledger;
mod lifecycle;
mod maintenance;
mod model_service;
mod model_settings;
mod native_menu;
#[cfg(target_os = "macos")]
mod native_power;
#[cfg(target_os = "macos")]
mod native_quit;
mod prices;
mod project_erasure;
mod project_files;
mod redact;
mod relay;
mod replace;
mod restore;
mod review;
mod run_manager;
mod shared;
mod snapshot_restore;
mod snapshot_retention;
mod storage_gate;
mod storage_usage;
mod store;
mod supervisor;
mod terminal;
#[cfg(test)]
mod test_support;
mod toolchain;
mod trace_cleanup;
mod trace_export;
mod turn_context;
mod verification;
mod workspace;
mod workspace_execution;
mod workspace_files;
mod write_lease;

use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;

use data_area::AppDataArea;
use diagnostics::{BundleContext, BundleSource, export_bundle};
use durio_protocol::app::{
    AcceptChanges, AcceptOutcome, AddWorkspace, ApprovalAnswer, ApprovalDecision,
    ArchiveProjectOutcome, AttemptRecords, BatchDeleteOutcome, BatchDeleteRequest,
    BatchMoveOutcome, BatchMoveRequest, BatchReview, BufferDraft, CheckFile, ContentCleanup,
    CopyChoice, CoreStoreCorruption, DiskState, EVENT_GATEWAY_STATUS, EditorProbeAnswer,
    EraseProjectOutcome, ExecutionOccupancy, ExecutionSettings, FileDiff, FileOperation,
    FileOperationOutcome, FollowUpAcceptance, FollowUpSubmission, FreshStoreCreated,
    FullBackupCreated, FullBackupInspection, FullBackupRestoreOutcome, GateChoice, GateDecision,
    GatewayStatusUpdate, GlobalInstructionsView, HistoryGap, HistorySearchQuery,
    HistorySearchResult, ListDirectory, ListFiles, ModelServiceChange, ModelServiceChanged,
    ModelSettings, ModelSettingsView, NewExchangeRate, NewPriceRule, OpenFile, OpenWorkspace,
    PriceBook, PriceBookAnswer, ProjectErasurePreview, ProjectTabLayout, ProjectView,
    ProjectWatchState, ProjectWorkspaceView, QueueReorderDirection, QueuedRunView, RecoveredDraft,
    RegisterToolchain, RelocateConfirmation, RelocateWorkspace, RemoveWorkspace, RestoreChanges,
    RestoreOutcome, RunAcceptance, RunControlAnswer, RunDetail, RunPage, RunReadiness,
    RunSelection, RunSummary, SaveAs, SaveAsOutcome, SaveFile, SaveGlobalInstructions,
    SaveGlobalInstructionsOutcome, SaveModelSettings, SaveOutcome, SaveProjectTabs, SearchOutcome,
    SearchQuery, SearchScope, SnapshotRestoreOptions, SnapshotRestored, StartupProgress,
    StartupReport, StopAnswer, StorageFullSnapshot, StorageUsage, StoreIntegrityReport,
    TaskStopReport, ToolCallRecords, ToolCandidate, ToolchainDiscovery, ToolchainView,
    TraceErasure, TraceExport, TurnSubmission, WatchState, Workspace, WorkspaceInstructionsView,
    WorkspaceRules, WorkspaceView,
};
use durio_protocol::clone::{
    CancelCloneOutcome, CloneGitReadiness, CloneOperationView, ClonePlacement, CloneRequest,
    RetryCloneRegistrationOutcome, StartCloneOutcome,
};
use durio_protocol::git_panel::{GitDiscardPreview, GitPanelAction, GitPanelRecord};
use durio_protocol::identification::ProjectIdentification;
use durio_protocol::lifecycle::{EVENT_QUIT_CHANGED, QuitDiscard, QuitPhase, QuitView};
use durio_protocol::recovery::{ConfirmProcessRelease, ProcessRecovery};
use durio_protocol::replace::{
    ApplyReplaceOutcome, ApplyReplaceRequest, ReplaceOperationSummary, ReplacePreviewOutcome,
    ReplacePreviewRequest, UndoReplaceOutcome, UndoReplaceRequest,
};
use durio_protocol::supervisor::TermSize;
use durio_protocol::terminal::{StartTerminal, TerminalAnswer, TerminalOutput, TerminalView};
use durio_protocol::verification::{
    AdjustOutcome, AdjustPlan, ConfirmRequirement, DecisionOutcome, EndWithGaps, ExtendRepair,
    TaskResults, VerificationView,
};
use host::{BlockedStartup, Boot, Host, Register};
use model_service::ModelSources;
use run_manager::UiEvent;
use tauri::{AppHandle, Emitter, Manager, RunEvent, State};
use tokio::sync::{oneshot, watch};

/// 启动被阻止时也保留同一个可取消退出入口；就绪后使用 Host 与所有执行入口共享的状态。
#[tauri::command]
fn quit_view(app: AppHandle) -> QuitView {
    app.state::<std::sync::Arc<lifecycle::Lifecycle>>().view()
}

#[tauri::command]
fn cancel_quit(app: AppHandle, id: String) -> Result<QuitView, String> {
    match app.try_state::<Host>() {
        Some(host) => host.cancel_quit(&id),
        None => app
            .state::<std::sync::Arc<lifecycle::Lifecycle>>()
            .cancel(&id),
    }
}

#[tauri::command]
async fn confirm_quit(app: AppHandle, id: String) -> Result<QuitView, String> {
    if let Some(host) = app.try_state::<Host>() {
        return host.confirm_quit(&id).await;
    }
    let lifecycle = app.state::<std::sync::Arc<lifecycle::Lifecycle>>();
    lifecycle.begin_stop(&id)?;
    Ok(lifecycle.complete_stop(&id, Vec::new(), Vec::new()))
}

#[tauri::command]
async fn finish_quit(
    app: AppHandle,
    id: String,
    discards: Vec<QuitDiscard>,
) -> Result<QuitView, String> {
    if let Some(host) = app.try_state::<Host>() {
        return host.final_quit(&id, false, &discards).await;
    }
    finish_blocked_quit(&app.state::<std::sync::Arc<lifecycle::Lifecycle>>(), &id)
}

fn finish_blocked_quit(lifecycle: &lifecycle::Lifecycle, id: &str) -> Result<QuitView, String> {
    let (view, started) = lifecycle.begin_final(id, false, |_| ())?;
    Ok(if started.is_some() {
        lifecycle.complete_final(id, false, Vec::new())
    } else {
        view
    })
}

#[tauri::command]
async fn force_quit(
    app: AppHandle,
    id: String,
    discards: Vec<QuitDiscard>,
) -> Result<QuitView, String> {
    let host = app.try_state::<Host>().ok_or("当前没有可强退的宿主")?;
    host.final_quit(&id, true, &discards).await
}

fn publish_quit(app: &AppHandle, view: &QuitView) {
    if let Err(error) = app.emit(EVENT_QUIT_CHANGED, view) {
        eprintln!("[durio] 无法发送退出状态：{error}");
    }
    if view.phase == QuitPhase::Exiting {
        let exiting = app.clone();
        if let Err(error) = app.run_on_main_thread(move || exiting.exit(0)) {
            eprintln!("[durio] 无法结束应用事件循环：{error}");
        }
    }
}

fn request_native_quit(app: &AppHandle) {
    let app = app.clone();
    // 等宿主登记之后用同一个退出协调入口。启动过程继续拥有正在创建的资源。
    tauri::async_runtime::spawn(async move {
        app.state::<Boot>().settled().await;
        tauri::async_runtime::spawn_blocking(move || show_quit_request(&app));
    });
}

fn show_quit_request(app: &AppHandle) {
    let view = match app.try_state::<Host>() {
        Some(host) => host.request_quit(),
        None => Ok(app
            .state::<std::sync::Arc<lifecycle::Lifecycle>>()
            .request(Vec::new())),
    };
    if let Err(error) = view {
        eprintln!("[durio] 无法读取退出对象，应用保持打开：{error}");
    }
    show_main_window(app);
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        for result in [window.unminimize(), window.show(), window.set_focus()] {
            if let Err(error) = result {
                eprintln!("[durio] 无法显示原窗口：{error}");
            }
        }
    }
}

/// 同一阶段重复查询等待下一阶段，避免轮询与事件订阅之间漏掉完成信号。
#[tauri::command]
async fn startup_report(app: AppHandle, after: Option<StartupProgress>) -> StartupProgress {
    app.state::<Boot>().after(after).await
}

/// 快照恢复（票 115）：只在核心库未就绪、启动停在新 schema 被拒或迁移失败的页面时可用。
#[tauri::command]
async fn snapshot_restore_options(app: AppHandle) -> Result<SnapshotRestoreOptions, String> {
    let blocked = app
        .try_state::<BlockedStartup>()
        .ok_or("启动未被阻止，没有快照恢复")?;
    blocked.snapshot_restore_options()
}

/// 恢复成功后重新启动应用，重新走启动流程；退出时被阻止启动的收束照常执行。
#[tauri::command]
async fn restore_snapshot(app: AppHandle, name: String) -> Result<SnapshotRestored, String> {
    let blocked = app
        .try_state::<BlockedStartup>()
        .ok_or("启动未被阻止，没有快照恢复")?;
    let restored = blocked.restore_snapshot(&name)?;
    app.request_restart();
    Ok(restored)
}

/// 启动恢复门禁「新建空库（历史不可用）」（票 152、票 19 Q13）：仅 `BlockedStartup` 损坏态允许，
/// 将受损核心库移旁至 `replaced/core-<ms>-corrupt/`，不触碰 `blobs/`、`backups/`、`ledger/`，完成后重启。
#[tauri::command]
async fn create_fresh_store(app: AppHandle) -> Result<FreshStoreCreated, String> {
    let blocked = app
        .try_state::<BlockedStartup>()
        .ok_or("启动未被阻止，不能新建空库")?;
    let created = blocked.create_fresh_store().await?;
    app.request_restart();
    Ok(created)
}

/// 用户主动核对核心库完整性（票 152、票 19 Q13）：阻塞线程执行 `PRAGMA quick_check`，
/// 若发现损坏立刻进入停写保护态并通知界面。
#[tauri::command]
async fn check_store_integrity(host: State<'_, Host>) -> Result<StoreIntegrityReport, String> {
    host.check_store_integrity().await
}

/// 读取当前宿主的核心库损坏停写状态（票 152、D2）。
#[tauri::command]
fn store_corruption_status(host: State<'_, Host>) -> Option<CoreStoreCorruption> {
    host.store_corruption_status()
}

/// 运行中损坏停写态下的安全重启：收束宿主（保留 `corrupt:<pid>` 标记）并重启进入启动恢复门禁（票 152、D2）。
#[tauri::command]
async fn restart_for_recovery(app: AppHandle, host: State<'_, Host>) -> Result<(), String> {
    host.prepare_restart_for_recovery().await?;
    app.request_restart();
    Ok(())
}

/// 读取当前全局磁盘空间不足门禁快照（票 171）。
#[tauri::command]
fn storage_full_status(host: State<'_, Host>) -> StorageFullSnapshot {
    host.storage_full_status()
}

/// 用户点击顶部横幅「重新检测」：核验全部受影响卷是否已恢复安全空间，绝不自动重放旧动作（票 171）。
#[tauri::command]
async fn recheck_storage_full(host: State<'_, Host>) -> Result<StorageFullSnapshot, String> {
    host.recheck_storage_full().await
}

/// 启动受阻于磁盘空间不足或底层存储 I/O 时，用户释放空间后重新尝试启动（绝不移旁或清空核心库；票 171）。
#[tauri::command]
async fn retry_blocked_startup(app: AppHandle) -> Result<(), String> {
    let blocked = app
        .try_state::<BlockedStartup>()
        .ok_or("启动未被阻止，无需重新尝试启动")?;
    blocked.prepare_retry_restart()?;
    app.request_restart();
    Ok(())
}

/// 手动创建完整备份（票 151、票 19 Q12）：未指定目标目录时打开系统目录面板选择父目录，取消返回 `None`。
#[tauri::command]
async fn create_full_backup(
    app: AppHandle,
    host: State<'_, Host>,
    target_dir: Option<String>,
) -> Result<Option<FullBackupCreated>, String> {
    let parent = match target_dir {
        Some(dir) => PathBuf::from(dir),
        None => {
            let Some(picked) = choose_path(
                app.clone(),
                "选择完整备份保存目录",
                rfd::AsyncFileDialog::pick_folder,
            )
            .await?
            else {
                return Ok(None);
            };
            picked
        }
    };
    let app_version = app.package_info().version.to_string();
    host.create_full_backup(&parent, &app_version)
        .await
        .map(Some)
}

/// 纯只读检验完整备份（票 151、票 19 Q12）：同时支持实时 `Host` 与 `BlockedStartup`（预留票 152）；
/// 未指定目录时打开系统目录面板选择备份目录，取消返回 `None`。
#[tauri::command]
async fn inspect_full_backup(
    app: AppHandle,
    backup_dir: Option<String>,
) -> Result<Option<FullBackupInspection>, String> {
    let dir = match backup_dir {
        Some(dir) => PathBuf::from(dir),
        None => {
            let Some(picked) = choose_path(
                app.clone(),
                "选择完整备份目录",
                rfd::AsyncFileDialog::pick_folder,
            )
            .await?
            else {
                return Ok(None);
            };
            picked
        }
    };
    if let Some(host) = app.try_state::<Host>() {
        host.inspect_full_backup(&dir).await.map(Some)
    } else if let Some(blocked) = app.try_state::<BlockedStartup>() {
        blocked.inspect_full_backup(&dir).await.map(Some)
    } else {
        Err("应用尚未取得数据区独占权，无法检验完整备份".into())
    }
}

/// 从完整备份恢复（票 151、票 19 Q12）：支持实时 `Host`（先执行全局 Q6 拦截与停机关闭核心库）
/// 与 `BlockedStartup`（预留票 152）；恢复完成后自动触发应用重启，由启动流程自动重放账本与停用规则。
#[tauri::command]
async fn restore_from_full_backup(
    app: AppHandle,
    backup_dir: String,
) -> Result<FullBackupRestoreOutcome, String> {
    let dir = PathBuf::from(backup_dir);
    let outcome = if let Some(host) = app.try_state::<Host>() {
        host.restore_from_full_backup(&dir).await?
    } else if let Some(blocked) = app.try_state::<BlockedStartup>() {
        blocked.restore_from_full_backup(&dir).await?
    } else {
        return Err("应用尚未取得数据区独占权，无法从完整备份恢复".into());
    };
    if matches!(outcome, FullBackupRestoreOutcome::Restored { .. }) {
        app.request_restart();
    }
    Ok(outcome)
}

#[tauri::command]
async fn export_diagnostics(app: AppHandle) -> Result<Option<String>, String> {
    let startup = app.state::<Boot>().settled().await;
    let Some(destination) = choose_path(app.clone(), "导出诊断包", |panel| {
        panel.set_file_name("durio-diagnostics.jsonl").save_file()
    })
    .await?
    else {
        return Ok(None);
    };
    let context = BundleContext {
        identifier: app.config().identifier.clone(),
        version: app.package_info().version.to_string(),
        startup,
    };
    let area = app
        .try_state::<Arc<AppDataArea>>()
        .map(|area| area.inner().clone());
    let data_directory = app.path().app_data_dir().ok();
    off_main(move || {
        let source = match &area {
            Some(area) => BundleSource::Owned(area.logs()),
            None => BundleSource::WithoutDataArea {
                directory: data_directory.as_deref(),
            },
        };
        export_bundle(source, context, &destination)
            .map(|()| Some(destination.display().to_string()))
            .map_err(|error| format!("无法导出诊断包：{error}"))
    })
    .await?
}

#[tauri::command]
fn gateway_status(host: State<'_, Host>) -> GatewayStatusUpdate {
    host.gateway_status.borrow().clone()
}

/// 「打开文件夹」（票 49）：在主窗口上显示系统目录面板，选择交给宿主核对、登记并设为当前 Workspace。
#[tauri::command]
async fn open_workspace(app: AppHandle, host: State<'_, Host>) -> Result<OpenWorkspace, String> {
    Ok(host.workbench.open(pick_folder(app)).await)
}

/// 检查系统 Git（Command Line Tools `usr/bin/git`）是否可用于克隆（票 159；不依赖 Node 工具链）。
#[tauri::command]
async fn clone_git_readiness(host: State<'_, Host>) -> Result<CloneGitReadiness, String> {
    let clone = host.clone.clone();
    off_main(move || clone.git_readiness()).await
}

/// 打开系统目录面板选择克隆目标父目录（票 159）；取消返回 `None`。
#[tauri::command]
async fn pick_clone_parent_dir(app: AppHandle) -> Result<Option<String>, String> {
    Ok(
        choose_path(app, "选择克隆目标父目录", rfd::AsyncFileDialog::pick_folder)
            .await?
            .map(|p| p.display().to_string()),
    )
}

/// 启动系统 `git clone` 克隆仓库（票 159）：边界校验、独占暂存目录、两段式耐久记录与流式脱敏进度。
#[tauri::command]
async fn start_clone(
    host: State<'_, Host>,
    request: CloneRequest,
) -> Result<StartCloneOutcome, String> {
    Ok(host.clone.start(request).await)
}

/// 取消在途克隆并等待独立进程组确认收束后安全清理独占暂存目录（票 159）。
#[tauri::command]
async fn cancel_clone(
    host: State<'_, Host>,
    operation_id: String,
) -> Result<CancelCloneOutcome, String> {
    Ok(host.clone.cancel(&operation_id).await)
}

/// 发布成功但登记失败后仅重试登记（票 159；绝不重新克隆或删除已克隆目录）。
#[tauri::command]
async fn retry_clone_registration(
    host: State<'_, Host>,
    operation_id: String,
    placement: Option<ClonePlacement>,
) -> Result<RetryCloneRegistrationOutcome, String> {
    Ok(host
        .clone
        .retry_registration(&operation_id, placement)
        .await)
}

/// 读取单条持久化克隆记录（票 159）。
#[tauri::command]
async fn clone_operation(
    host: State<'_, Host>,
    operation_id: String,
) -> Result<Option<CloneOperationView>, String> {
    let clone = host.clone.clone();
    off_main(move || clone.operation(&operation_id)).await?
}

/// 列出近期持久化克隆记录（含崩溃恢复后的 `unknown` 与待重试登记的 `published`；票 159）。
#[tauri::command]
async fn list_clone_operations(
    host: State<'_, Host>,
    limit: Option<usize>,
) -> Result<Vec<CloneOperationView>, String> {
    let clone = host.clone.clone();
    let limit = limit.unwrap_or(20).clamp(1, 100);
    off_main(move || clone.list_operations(limit)).await?
}

const EVENT_OPEN_REQUESTED: &str = "workspace-open-requested";

#[tauri::command]
async fn open_requested_workspace(
    host: State<'_, Host>,
    requests: State<'_, instance::OpenRequests>,
) -> Result<Option<OpenWorkspace>, String> {
    let Some(path) = requests.take() else {
        return Ok(None);
    };
    Ok(Some(host.workbench.open(async { Ok(Some(path)) }).await))
}

fn activate(app: &AppHandle, paths: Vec<PathBuf>) -> bool {
    let has_paths = !paths.is_empty();
    let accepted = app
        .try_state::<instance::OpenRequests>()
        .is_some_and(|queue| queue.push(paths));
    if accepted {
        show_main_window(app);
        if has_paths {
            let _ = app.emit(EVENT_OPEN_REQUESTED, ());
        }
    }
    accepted
}

/// 系统目录面板；`Ok(None)` 表示用户取消。面板只能在主线程上显示。
async fn pick_folder(app: AppHandle) -> Result<Option<PathBuf>, String> {
    choose_path(app, "打开文件夹", rfd::AsyncFileDialog::pick_folder).await
}

/// 向项目添加工作目录的系统目录面板（票 145）。
async fn pick_add_workspace_folder(app: AppHandle) -> Result<Option<PathBuf>, String> {
    choose_path(app, "添加工作目录", rfd::AsyncFileDialog::pick_folder).await
}

/// 重新定位不可用工作目录的系统目录面板（票 145）。
async fn pick_relocate_workspace_folder(app: AppHandle) -> Result<Option<PathBuf>, String> {
    choose_path(app, "重新定位工作目录", rfd::AsyncFileDialog::pick_folder).await
}

/// 系统面板在主线程上显示，在另一线程等用户选择后交回。
async fn choose_path<F>(
    app: AppHandle,
    title: &'static str,
    select: impl FnOnce(rfd::AsyncFileDialog) -> F + Send + 'static,
) -> Result<Option<PathBuf>, String>
where
    F: Future<Output = Option<rfd::FileHandle>> + Send + 'static,
{
    let (chosen, choice) = oneshot::channel();
    let main = app.clone();
    app.run_on_main_thread(move || {
        let mut panel = rfd::AsyncFileDialog::new()
            .set_title(title)
            .set_can_create_directories(true);
        if let Some(window) = main.get_webview_window("main") {
            panel = panel.set_parent(&window);
        }
        let picked = select(panel);
        std::thread::spawn(move || {
            let picked = tauri::async_runtime::block_on(picked);
            let _ = chosen.send(picked.map(|file| file.path().to_path_buf()));
        });
    })
    .map_err(|e| format!("无法显示系统面板：{e}"))?;
    choice.await.map_err(|_| "系统面板没有交回结果".to_owned())
}

/// 在阻塞线程池上做会读写文件系统、核心库或钥匙串的工作，不占主线程。
async fn off_main<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| e.to_string())
}

/// 全部已登记的 Workspace（只读；目录不必可用，也不必是当前项或有 Run）。
#[tauri::command]
fn list_workspaces(host: State<'_, Host>) -> Result<Vec<Workspace>, String> {
    host.workbench.registrations()
}

/// 当前 Workspace 与宿主这次实际读取其目录的结果。
#[tauri::command]
async fn current_workspace(host: State<'_, Host>) -> Result<Option<WorkspaceView>, String> {
    let workbench = host.workbench.clone();
    off_main(move || workbench.current()).await?
}

/// 项目列表（票 142）：默认仅活动项目（置顶优先＋最近打开倒序），`include_archived` 为 true 时附带已归档项目。
#[tauri::command]
async fn list_projects(
    host: State<'_, Host>,
    include_archived: Option<bool>,
) -> Result<Vec<ProjectView>, String> {
    let workbench = host.workbench.clone();
    let include = include_archived.unwrap_or(false);
    off_main(move || workbench.list_projects(include)).await?
}

/// 当前项目及其全部未移除 Workspace 的目录核对结果（票 142）。
#[tauri::command]
async fn current_project(host: State<'_, Host>) -> Result<Option<ProjectView>, String> {
    let workbench = host.workbench.clone();
    off_main(move || workbench.current_project()).await?
}

/// 切换当前项目（票 142）；不中断任何在途执行。
#[tauri::command]
async fn switch_project(host: State<'_, Host>, project_id: String) -> Result<ProjectView, String> {
    let workbench = host.workbench.clone();
    off_main(move || workbench.switch_project(&project_id)).await?
}

/// 切换项目内当前选定的工作目录（票 141 §1.1、票 147）；不中断任何在途执行。
#[tauri::command]
async fn select_workspace(
    host: State<'_, Host>,
    workspace_id: String,
) -> Result<ProjectView, String> {
    let workbench = host.workbench.clone();
    off_main(move || workbench.select_workspace(&workspace_id)).await?
}

/// 重命名项目（票 142）。
#[tauri::command]
async fn rename_project(
    host: State<'_, Host>,
    project_id: String,
    name: String,
) -> Result<ProjectView, String> {
    let workbench = host.workbench.clone();
    off_main(move || workbench.rename_project(&project_id, &name)).await?
}

/// 置顶或取消置顶项目（票 142）。
#[tauri::command]
async fn pin_project(
    host: State<'_, Host>,
    project_id: String,
    pinned: bool,
) -> Result<ProjectView, String> {
    let workbench = host.workbench.clone();
    off_main(move || workbench.pin_project(&project_id, pinned)).await?
}

/// 归档项目（票 142、Q6 裁定）：存在活跃执行且未确认时返回活跃资源清单；确认后归档且不中断在途执行。
#[tauri::command]
async fn archive_project(
    host: State<'_, Host>,
    project_id: String,
    confirmed: Option<bool>,
) -> Result<ArchiveProjectOutcome, String> {
    let workbench = host.workbench.clone();
    let confirmed = confirmed.unwrap_or(false);
    off_main(move || workbench.archive_project(&project_id, confirmed)).await?
}

/// 恢复已归档项目至活动列表（票 142）。
#[tauri::command]
async fn unarchive_project(
    host: State<'_, Host>,
    project_id: String,
) -> Result<ProjectView, String> {
    let workbench = host.workbench.clone();
    off_main(move || workbench.unarchive_project(&project_id)).await?
}

/// 按项目持久化编辑器标签布局（票 142）。
#[tauri::command]
async fn save_project_tabs(
    host: State<'_, Host>,
    layout: SaveProjectTabs,
) -> Result<ProjectTabLayout, String> {
    let workbench = host.workbench.clone();
    off_main(move || workbench.save_project_tabs(&layout)).await?
}

/// 读取一个项目已保存的编辑器标签布局（票 142）。
#[tauri::command]
async fn project_tabs(
    host: State<'_, Host>,
    project_id: String,
) -> Result<Option<ProjectTabLayout>, String> {
    let workbench = host.workbench.clone();
    off_main(move || workbench.project_tabs(&project_id)).await?
}

/// 项目只读识别（票 144）：扫描项目活动 Workspace 的清单、Git 远端与语言占比，绝不执行脚本、不写项目记忆。
#[tauri::command]
async fn identify_project(
    host: State<'_, Host>,
    project_id: String,
) -> Result<ProjectIdentification, String> {
    let workbench = host.workbench.clone();
    off_main(move || identification::identify_project(&workbench, &project_id)).await?
}

/// 向既有项目添加工作目录（票 145）：系统目录面板选目录并经 `workspace::check()` 校验后登记。
#[tauri::command]
async fn add_workspace(
    app: AppHandle,
    host: State<'_, Host>,
    project_id: String,
) -> Result<AddWorkspace, String> {
    Ok(host
        .workbench
        .add_workspace(&project_id, pick_add_workspace_folder(app))
        .await)
}

/// 重新定位不可用工作目录（票 145、Q3 裁定）：`confirm` 为 None 时选择新目录并返回预演信息，
/// 传入预演返回的 `confirm` 后在单事务内原子更新路径与目录对象身份。
#[tauri::command]
async fn relocate_workspace(
    app: AppHandle,
    host: State<'_, Host>,
    workspace_id: String,
    confirm: Option<RelocateConfirmation>,
) -> Result<RelocateWorkspace, String> {
    Ok(match confirm {
        Some(confirmation) => {
            host.workbench
                .confirm_relocate_workspace(&workspace_id, &confirmation)
                .await
        }
        None => {
            host.workbench
                .preview_relocate_workspace(&workspace_id, pick_relocate_workspace_folder(app))
                .await
        }
    })
}

/// 列出指定项目下的全部未移除 Workspace 及其目录状态与重新定位连续性（票 145）。
#[tauri::command]
async fn list_project_workspaces(
    host: State<'_, Host>,
    project_id: String,
) -> Result<Vec<ProjectWorkspaceView>, String> {
    let workbench = host.workbench.clone();
    off_main(move || workbench.list_project_workspaces(&project_id)).await?
}

/// 按 Workspace 切换 `AGENTS.md`/`CLAUDE.md` 说明文件加载开关并持久化（票 148）。
#[tauri::command]
async fn set_workspace_instructions_enabled(
    host: State<'_, Host>,
    workspace_id: String,
    enabled: bool,
) -> Result<ProjectWorkspaceView, String> {
    let workbench = host.workbench.clone();
    off_main(move || workbench.set_workspace_instructions_enabled(&workspace_id, enabled)).await?
}

/// 读取应用顶层全局指令视图与已知秘密核查告警（票 155）。
#[tauri::command]
async fn global_instructions(host: State<'_, Host>) -> Result<GlobalInstructionsView, String> {
    let instructions = host.instructions.clone();
    off_main(move || instructions.global_instructions()).await?
}

/// 保存应用顶层全局指令（票 155 防线 ①：UTF-8 ≤ 32 KiB 校验 + KnownSecrets 校验）。
#[tauri::command]
async fn save_global_instructions(
    host: State<'_, Host>,
    request: SaveGlobalInstructions,
) -> Result<SaveGlobalInstructionsOutcome, String> {
    let instructions = host.instructions.clone();
    off_main(move || instructions.save_global_instructions(request)).await
}

/// 查询目标 Workspace 的说明文件管理只读视图（票 155：单源根说明解析 + 按需说明文件清单）。
#[tauri::command]
async fn workspace_instructions(
    host: State<'_, Host>,
    workspace_id: String,
) -> Result<WorkspaceInstructionsView, String> {
    let instructions = host.instructions.clone();
    off_main(move || instructions.workspace_instructions(&workspace_id)).await?
}

/// 按单个说明文件切换启用/停用覆盖开关（票 155）。
#[tauri::command]
async fn set_workspace_instruction_file_enabled(
    host: State<'_, Host>,
    workspace_id: String,
    rel_path: String,
    enabled: bool,
) -> Result<WorkspaceInstructionsView, String> {
    let instructions = host.instructions.clone();
    off_main(move || instructions.set_instruction_file_enabled(&workspace_id, &rel_path, enabled))
        .await?
}

/// 从项目软移除工作目录（票 149、Q6 裁定）：活跃执行拒绝；空闲移除保留历史、删除草稿与派生目录，绝不动磁盘文件。
#[tauri::command]
async fn remove_workspace(
    host: State<'_, Host>,
    workspace_id: String,
) -> Result<RemoveWorkspace, String> {
    let erasure = host.project_erasure.clone();
    off_main(move || erasure.remove_workspace(&workspace_id)).await?
}

/// 统计项目与全局应用数据区的存储占用（票 149）。
#[tauri::command]
async fn storage_usage(host: State<'_, Host>, project_id: String) -> Result<StorageUsage, String> {
    let erasure = host.project_erasure.clone();
    off_main(move || erasure.storage_usage(&project_id)).await?
}

/// 项目彻底清除的只读预演（票 149、Q4／Q6 裁定）：统计删除范围、共享 Blob、应用内副本与活跃阻塞资源。
#[tauri::command]
async fn preview_project_erasure(
    host: State<'_, Host>,
    project_id: String,
) -> Result<ProjectErasurePreview, String> {
    let erasure = host.project_erasure.clone();
    off_main(move || erasure.preview_project_erasure(&project_id)).await?
}

/// 彻底清除项目应用内数据（票 149、Q4／Q6 裁定）：先写 `ProjectErasure` 账本落盘，再单事务叶到根删除全表记录。
#[tauri::command]
async fn erase_project(
    host: State<'_, Host>,
    project_id: String,
    copies: CopyChoice,
) -> Result<EraseProjectOutcome, String> {
    let erasure = host.project_erasure.clone();
    off_main(move || erasure.erase_project(&project_id, &copies)).await?
}

/// 核心库历史全文检索（票 153、票 19 Q19、D1；票 152 运行期损坏捕获）：经 `Host::search_history`
/// 在阻塞线程用独立只读 WAL 连接执行，命中 `SQLITE_CORRUPT`/`SQLITE_NOTADB` 时自动触发停写保护。
#[tauri::command]
async fn search_history(
    host: State<'_, Host>,
    query: HistorySearchQuery,
) -> Result<HistorySearchResult, String> {
    host.search_history(&query).await
}

#[tauri::command]
async fn git_tree_status(
    host: State<'_, Host>,
    workspace_id: String,
) -> Result<durio_protocol::git::GitTreeStatus, String> {
    let (panel, files) = (host.git_panel.clone(), host.files.clone());
    off_main(move || panel.tree_status(&files, &workspace_id)).await?
}

#[tauri::command]
async fn git_panel_action(
    host: State<'_, Host>,
    workspace_id: String,
    action: GitPanelAction,
) -> Result<GitPanelRecord, String> {
    host.git_panel.perform(&workspace_id, action).await
}

#[tauri::command]
async fn git_branches(
    host: State<'_, Host>,
    workspace_id: String,
) -> Result<durio_protocol::git_panel::GitBranches, String> {
    let panel = host.git_panel.clone();
    off_main(move || panel.branches(&workspace_id)).await?
}

/// 进行中的 Git 操作及此刻能否继续或中止（票 99）。只读取。
#[tauri::command]
async fn git_in_progress(
    host: State<'_, Host>,
    workspace_id: String,
) -> Result<durio_protocol::git_panel::GitInProgress, String> {
    let panel = host.git_panel.clone();
    off_main(move || panel.in_progress(&workspace_id)).await?
}

#[tauri::command]
async fn git_panel_records(
    host: State<'_, Host>,
    workspace_id: String,
) -> Result<Vec<GitPanelRecord>, String> {
    let panel = host.git_panel.clone();
    off_main(move || panel.records(&workspace_id)).await?
}

#[tauri::command]
async fn git_operation_log(
    host: State<'_, Host>,
    workspace_id: String,
) -> Result<durio_protocol::git_effects::GitOperationLog, String> {
    let panel = host.git_panel.clone();
    off_main(move || panel.operation_log(&workspace_id)).await?
}

#[tauri::command]
async fn git_history(
    host: State<'_, Host>,
    workspace_id: String,
    request: durio_protocol::git_history::GitHistoryRequest,
) -> Result<durio_protocol::git_history::GitHistoryRead, String> {
    let workbench = host.workbench.clone();
    off_main(move || git_read::workspace_history(&workbench, &workspace_id, request)).await?
}

#[tauri::command]
async fn git_diff(
    host: State<'_, Host>,
    workspace_id: String,
    path: String,
    comparison: durio_protocol::git::GitComparison,
) -> Result<durio_protocol::git::GitDiff, String> {
    let workbench = host.workbench.clone();
    off_main(move || git_read::workspace_diff(&workbench, &workspace_id, &path, comparison)).await?
}

#[tauri::command]
async fn git_discard_preview(
    host: State<'_, Host>,
    workspace_id: String,
    path: String,
) -> Result<GitDiscardPreview, String> {
    let panel = host.git_panel.clone();
    off_main(move || panel.preview_discard(&workspace_id, &path)).await?
}

#[tauri::command]
async fn open_repository_root(
    app: AppHandle,
    host: State<'_, Host>,
    workspace_id: String,
) -> Result<(), String> {
    let workbench = host.workbench.clone();
    let root = off_main(move || git_read::root_to_open(&workbench, &workspace_id))
        .await
        .and_then(std::convert::identity)?;
    activate(&app, vec![root])
        .then_some(())
        .ok_or_else(|| "打开文件夹请求未被受理".into())
}

/// 编辑器打开文件（票 50、票 146）：显式提供 `workspace_id` 时经 `Workbench::root_of` 解析该根；
/// 省略时相对路径按当前活动 Workspace、绝对路径跨当前 Project 全部活动 Workspace 解析。
#[tauri::command]
async fn open_file(
    host: State<'_, Host>,
    workspace_id: Option<String>,
    path: String,
    as_text: bool,
) -> Result<OpenFile, String> {
    let editor = host.editor.clone();
    off_main(move || editor.open_in(workspace_id.as_deref(), &path, as_text)).await?
}

/// 保存一个编辑缓冲：核对目标与所依据的磁盘版本后写入（票 50、票 146）。
#[tauri::command]
async fn save_file(host: State<'_, Host>, request: SaveFile) -> Result<SaveOutcome, String> {
    let editor = host.editor.clone();
    off_main(move || editor.save(&request)).await?
}

/// 核对打开的文件此刻在磁盘上的状态（票 51），顺序与请求相同。只读取。
#[tauri::command]
async fn check_files(
    host: State<'_, Host>,
    files: Vec<CheckFile>,
) -> Result<Vec<DiskState>, String> {
    let editor = host.editor.clone();
    off_main(move || files.iter().map(|f| editor.check(f)).collect()).await
}

/// 另存为：在目标 Workspace 内新建文件，不覆盖已有文件（票 51、票 146）。
#[tauri::command]
async fn save_file_as(host: State<'_, Host>, request: SaveAs) -> Result<SaveAsOutcome, String> {
    let (editor, buffers) = (host.editor.clone(), host.buffers.clone());
    off_main(move || editor.save_as(&request, &buffers)).await?
}

/// 让文件监听跟随当前 Workspace（票 51）；换了 Workspace 或重新开始时宿主发出「重新同步」。
#[tauri::command]
async fn watch_workspace(host: State<'_, Host>) -> Result<WatchState, String> {
    let (workbench, files) = (host.workbench.clone(), host.files.clone());
    off_main(move || workbench.current().map(|view| files.follow(view.as_ref()))).await?
}

/// 让多根文件监听同时跟随指定项目（缺省为当前项目）下全部可用 Workspace（票 146）。
#[tauri::command]
async fn watch_project(
    host: State<'_, Host>,
    project_id: Option<String>,
) -> Result<ProjectWatchState, String> {
    let (workbench, files) = (host.workbench.clone(), host.files.clone());
    off_main(move || files.watch_project(&workbench, project_id.as_deref())).await?
}

/// 保存（替换）一个未保存缓冲的草稿（票 51）。
#[tauri::command]
fn put_draft(host: State<'_, Host>, draft: BufferDraft) -> Result<i64, String> {
    host.buffers.put_draft(&draft)
}

#[tauri::command]
fn drop_draft(host: State<'_, Host>, workspace_id: String, target: String) -> Result<(), String> {
    host.buffers.drop_draft(&workspace_id, &target)
}

/// 启动后读回某个 Workspace 留下的草稿及此刻的磁盘状态（票 51）。只读，不写磁盘。
#[tauri::command]
async fn recover_drafts(
    host: State<'_, Host>,
    workspace_id: String,
) -> Result<Vec<RecoveredDraft>, String> {
    let (buffers, editor) = (host.buffers.clone(), host.editor.clone());
    off_main(move || buffers.recover(&workspace_id, &editor)).await?
}

/// 记录发送任务时的未保存门控决定，返回决定身份（票 51）。
#[tauri::command]
fn record_gate_decision(host: State<'_, Host>, decision: GateDecision) -> Result<String, String> {
    host.buffers.record_send(&decision)
}

/// 交回已保护目标的编辑器快照。回执表示宿主已不再持有本次交接。
#[tauri::command]
async fn answer_buffer_probe(
    host: State<'_, Host>,
    id: String,
    workspace_id: String,
    answer: EditorProbeAnswer,
) -> Result<(), String> {
    let mut finished = host.buffers.answer_probe(&id, &workspace_id, answer)?;
    let _ = finished.changed().await;
    Ok(())
}

#[tauri::command]
async fn await_editor_writes(host: State<'_, Host>) -> Result<(), String> {
    host.buffers.await_editor_writes().await;
    Ok(())
}

/// 用户对宿主写入门控的选择（票 51）。
#[tauri::command]
fn answer_buffer_gate(host: State<'_, Host>, id: String, choice: GateChoice) -> Result<(), String> {
    host.buffers.answer(&id, choice)
}

/// durio 此刻正在修改的文件（票 52、票 61）：文件树的 busy 点与用户文件操作前的提示。
#[tauri::command]
fn busy_files(host: State<'_, Host>, workspace_id: String) -> durio_protocol::app::BusyFiles {
    durio_protocol::app::BusyFiles {
        paths: host.runs.busy_files(&workspace_id),
        workspace_id,
    }
}

/// 二进制信息卡与只读提示中的「用默认应用打开」「在访达中显示」。
#[tauri::command]
async fn show_file(host: State<'_, Host>, path: String, reveal: bool) -> Result<(), String> {
    let editor = host.editor.clone();
    off_main(move || editor.show(&path, reveal)).await?
}

/// 文件树的一层（票 52、票 146）：相对指定（或当前）Workspace 根目录的目录，空串为根目录。
#[tauri::command]
async fn list_directory(
    host: State<'_, Host>,
    workspace_id: Option<String>,
    path: String,
) -> Result<ListDirectory, String> {
    let project = host.project.clone();
    off_main(move || project.list_directory_in(workspace_id.as_deref(), &path)).await?
}

/// 用户在文件树中的新建、重命名、移动或删除（移到废纸篓）；不覆盖已有内容（票 52、票 146、票 158）。
#[tauri::command]
async fn perform_file_operation(
    host: State<'_, Host>,
    workspace_id: Option<String>,
    operation: FileOperation,
) -> Result<FileOperationOutcome, String> {
    let project = host.project.clone();
    off_main(move || project.perform_in(workspace_id.as_deref(), &operation)).await?
}

/// 同一 Workspace 内的批量移动（票 158）：显式绑定来源与目标 Workspace，拒绝跨工作目录移动。
#[tauri::command]
async fn batch_move_files(
    host: State<'_, Host>,
    request: BatchMoveRequest,
) -> Result<BatchMoveOutcome, String> {
    let project = host.project.clone();
    off_main(move || project.batch_move(&request)).await?
}

/// 批量移到废纸篓（票 158）：按路径分量在同 Workspace 内折叠冗余子项，不永久删除。
#[tauri::command]
async fn batch_delete_files(
    host: State<'_, Host>,
    request: BatchDeleteRequest,
) -> Result<BatchDeleteOutcome, String> {
    let project = host.project.clone();
    off_main(move || project.batch_delete(&request)).await?
}

/// 快速打开的文件清单：此刻遍历当前 Workspace 或整个项目（票 52、票 146）。
#[tauri::command]
async fn list_files(
    host: State<'_, Host>,
    scope: Option<SearchScope>,
) -> Result<ListFiles, String> {
    let project = host.project.clone();
    off_main(move || project.list_files_in(scope.as_ref())).await?
}

/// 全局搜索当前 Workspace 或整个项目（票 52、票 146，不含替换）。
#[tauri::command]
async fn search_project(
    host: State<'_, Host>,
    query: SearchQuery,
) -> Result<SearchOutcome, String> {
    let project = host.project.clone();
    off_main(move || project.search(&query)).await?
}

/// 预览全局替换（票 157）：同源匹配器扫描磁盘与未保存脏缓冲，包含正则捕获组与范围受限标注。
#[tauri::command]
async fn preview_replace(
    host: State<'_, Host>,
    request: ReplacePreviewRequest,
) -> Result<ReplacePreviewOutcome, String> {
    let replace = host.replace.clone();
    off_main(move || replace.preview(&request)).await?
}

/// 执行磁盘全局替换（票 157）：实时 `EditorWrite` 交接 + 两段式手动检查点 + BOM/混合行尾保真写入。
#[tauri::command]
async fn apply_replace(
    host: State<'_, Host>,
    request: ApplyReplaceRequest,
) -> Result<ApplyReplaceOutcome, String> {
    host.replace.apply(&request).await
}

/// 撤销一次全局替换（票 157）：三重预检（磁盘版本、DirectoryIdentity、实时编辑器非脏），默认整批暂缓。
#[tauri::command]
async fn undo_replace(
    host: State<'_, Host>,
    request: UndoReplaceRequest,
) -> Result<UndoReplaceOutcome, String> {
    host.replace.undo(&request).await
}

/// 列出指定项目最近的全局替换操作摘要（票 157）。
#[tauri::command]
async fn recent_replace_operations(
    host: State<'_, Host>,
    project_id: String,
    limit: Option<usize>,
) -> Result<Vec<ReplaceOperationSummary>, String> {
    let replace = host.replace.clone();
    let limit = limit.unwrap_or(10).min(50);
    off_main(move || replace.recent_operations(&project_id, limit)).await?
}

/// 已登记的项目工具链与这次按文件系统现状核对的结果（票 54）。
#[tauri::command]
async fn toolchain_status(host: State<'_, Host>) -> Result<ToolchainView, String> {
    let toolchain = host.toolchain.clone();
    off_main(move || toolchain.view()).await?
}

/// 一次工具链发现：登录 shell 的 PATH 与已知安装根；不登记任何东西。
#[tauri::command]
async fn discover_toolchain(host: State<'_, Host>) -> Result<ToolchainDiscovery, String> {
    let toolchain = host.toolchain.clone();
    Ok(toolchain.discover().await)
}

/// 用户确认登记所选的候选；宿主按此刻读到的重新核对后整体替换登记。
#[tauri::command]
async fn register_toolchain(
    host: State<'_, Host>,
    selection: Vec<ToolCandidate>,
) -> Result<RegisterToolchain, String> {
    let toolchain = host.toolchain.clone();
    off_main(move || toolchain.register(&selection)).await
}

/// 模型服务设置（票 69）：最新修订、其命名凭证此刻在钥匙串中的状态与新 Run 此刻会选用的服务（票 70）。
/// 读钥匙串可能等待系统授权对话框，不在主线程上做。
#[tauri::command]
async fn model_settings(host: State<'_, Host>) -> Result<ModelSettingsView, String> {
    let model = host.model.clone();
    off_main(move || model.view()).await?
}

/// 保存一个设置修订；`credential` 非空时由宿主写入登录钥匙串，之后不再交回界面。之后受理的新 Run 使用它（票 70）。
#[tauri::command]
async fn save_model_settings(
    host: State<'_, Host>,
    settings: ModelSettings,
    credential: Option<String>,
) -> Result<SaveModelSettings, String> {
    let model = host.model.clone();
    off_main(move || model.save(settings, credential)).await
}

/// 停用、启用、撤权或删除模型服务（票 70）：在最终发送边界生效，撤权同时停止依赖它的进行中 Run。读写核心库与
/// 钥匙串，不在主线程上做。
#[tauri::command]
async fn change_model_service(
    host: State<'_, Host>,
    change: ModelServiceChange,
) -> Result<ModelServiceChanged, String> {
    let (runs, model) = (host.runs.clone(), host.model.clone());
    off_main(move || Host::change_model_service(&runs, &model, change)).await?
}

#[tauri::command]
fn run_readiness(host: State<'_, Host>) -> RunReadiness {
    host.runs.readiness()
}

/// 受理一次输入（票 07、票 60）。准备上下文要读 Workspace 文件，不在主线程上做。
#[tauri::command]
async fn start_run(
    host: State<'_, Host>,
    submission: TurnSubmission,
) -> Result<RunAcceptance, String> {
    let runs = host.runs.clone();
    off_main(move || runs.start_run(&submission)).await?
}

#[tauri::command]
fn execution_settings(host: State<'_, Host>) -> Result<ExecutionSettings, String> {
    host.runs.execution_settings()
}

#[tauri::command]
fn execution_occupancy(host: State<'_, Host>) -> Result<ExecutionOccupancy, String> {
    host.runs.execution_occupancy()
}

#[tauri::command]
fn set_max_concurrent_runs(
    host: State<'_, Host>,
    max_concurrent_runs: u8,
) -> Result<ExecutionSettings, String> {
    host.runs.set_max_concurrent_runs(max_concurrent_runs)
}

#[tauri::command]
fn list_queued_runs(
    host: State<'_, Host>,
    project_id: Option<String>,
) -> Result<Vec<QueuedRunView>, String> {
    host.runs.list_queued_runs(project_id.as_deref())
}

#[tauri::command]
fn reorder_queued_run(
    host: State<'_, Host>,
    queue_id: String,
    direction: QueueReorderDirection,
) -> Result<QueuedRunView, String> {
    host.runs.reorder_queued_run(&queue_id, direction)
}

#[tauri::command]
fn cancel_queued_run(host: State<'_, Host>, queue_id: String) -> Result<QueuedRunView, String> {
    host.runs.cancel_queued_run(&queue_id)
}

#[tauri::command]
fn confirm_queued_run(host: State<'_, Host>, queue_id: String) -> Result<QueuedRunView, String> {
    host.runs.confirm_queued_run(&queue_id)
}

#[tauri::command]
async fn submit_followup(
    host: State<'_, Host>,
    submission: FollowUpSubmission,
) -> Result<FollowUpAcceptance, String> {
    let runs = host.runs.clone();
    off_main(move || runs.submit_followup(&submission)).await?
}

/// 当前 Project 或 Workspace 的 Run 列表的一页（票 132、票 148）。百万条 Run 时读库也不占主线程。
#[tauri::command]
async fn list_runs(
    host: State<'_, Host>,
    project_id: Option<String>,
    workspace_id: Option<String>,
    after: Option<i64>,
) -> Result<RunPage, String> {
    let runs = host.runs.clone();
    off_main(move || runs.run_page_for(project_id.as_deref(), workspace_id.as_deref(), after))
        .await?
}

/// 选择对应的 Run 个数（票 132、票 134、票 148）：「某日期之前的全部」由宿主直接 `SELECT count(*)` 求出，不读出身份集合。
/// 支持按单 Workspace 或按整个 Project（跨全部工作目录，含已软移除工作目录的历史 Run）计数。
#[tauri::command]
async fn count_selected_runs(
    host: State<'_, Host>,
    project_id: Option<String>,
    workspace_id: Option<String>,
    selection: RunSelection,
) -> Result<usize, String> {
    let runs = host.runs.clone();
    off_main(move || {
        let scope = store::RunScope::parse(project_id.as_deref(), workspace_id.as_deref())?;
        runs.count_selected_runs_in(scope, &selection)
    })
    .await?
}

/// 追踪内容清理的预演（票 129、票 148）：确认框据此写明范围、跳过的 Run 与仍在本机的附件。
#[tauri::command]
async fn preview_content_cleanup(
    host: State<'_, Host>,
    project_id: Option<String>,
    workspace_id: Option<String>,
    selection: RunSelection,
) -> Result<ContentCleanup, String> {
    let cleanup = host.cleanup.clone();
    off_main(move || {
        let scope = store::RunScope::parse(project_id.as_deref(), workspace_id.as_deref())?;
        cleanup.preview_in(scope, &selection)
    })
    .await?
}

/// 追踪内容清理（票 129、票 148）；`copies` 是用户在确认框里对应用内副本的选择（评审修复 D-2）。
#[tauri::command]
async fn clean_run_content(
    host: State<'_, Host>,
    project_id: Option<String>,
    workspace_id: Option<String>,
    selection: RunSelection,
    copies: durio_protocol::app::CopyChoice,
) -> Result<ContentCleanup, String> {
    let cleanup = host.cleanup.clone();
    off_main(move || {
        let scope = store::RunScope::parse(project_id.as_deref(), workspace_id.as_deref())?;
        cleanup.clean_in(scope, &selection, &copies)
    })
    .await?
}

/// 追踪彻底清除的预演（票 130、票 148）：确认框据此写明范围、跳过的 Run 与原因、仍在本机的附件与应用内副本。
#[tauri::command]
async fn preview_trace_erasure(
    host: State<'_, Host>,
    project_id: Option<String>,
    workspace_id: Option<String>,
    selection: RunSelection,
) -> Result<TraceErasure, String> {
    let cleanup = host.cleanup.clone();
    off_main(move || {
        let scope = store::RunScope::parse(project_id.as_deref(), workspace_id.as_deref())?;
        cleanup.preview_erasure_in(scope, &selection)
    })
    .await?
}

/// 追踪彻底清除（票 130、票 148）；`copies` 是用户在确认框里对应用内副本的选择。
#[tauri::command]
async fn erase_runs(
    host: State<'_, Host>,
    project_id: Option<String>,
    workspace_id: Option<String>,
    selection: RunSelection,
    copies: durio_protocol::app::CopyChoice,
) -> Result<TraceErasure, String> {
    let cleanup = host.cleanup.clone();
    off_main(move || {
        let scope = store::RunScope::parse(project_id.as_deref(), workspace_id.as_deref())?;
        cleanup.erase_in(scope, &selection, &copies)
    })
    .await?
}

/// 一个 Task 涉及的历史缺口（票 130）。
#[tauri::command]
async fn task_history_gaps(
    host: State<'_, Host>,
    task_id: String,
) -> Result<Vec<HistoryGap>, String> {
    let runs = host.runs.clone();
    off_main(move || runs.task_history_gaps(&task_id)).await?
}

/// 「导出…」（票 131、票 148）：每次由用户选择目标目录，取消时为 None；导出在阻塞线程上进行。
#[tauri::command]
async fn export_runs(
    app: AppHandle,
    host: State<'_, Host>,
    area: State<'_, Arc<AppDataArea>>,
    project_id: Option<String>,
    workspace_id: Option<String>,
    selection: RunSelection,
) -> Result<Option<TraceExport>, String> {
    let _ = store::RunScope::parse(project_id.as_deref(), workspace_id.as_deref())?;
    let Some(destination) = choose_path(
        app.clone(),
        "选择导出目录",
        rfd::AsyncFileDialog::pick_folder,
    )
    .await?
    else {
        return Ok(None);
    };
    let application = trace_export::Application {
        identifier: app.config().identifier.clone(),
        version: app.package_info().version.to_string(),
    };
    let (runs, area) = (host.runs.clone(), area.inner().clone());
    off_main(move || {
        let scope = store::RunScope::parse(project_id.as_deref(), workspace_id.as_deref())?;
        runs.export_runs_in(&area, scope, &selection, &destination, &application)
            .map(Some)
    })
    .await?
}

/// 一个 Task 的全部 Run（票 132）：界面不再从全量列表里按 Task 筛选。
#[tauri::command]
async fn task_runs(host: State<'_, Host>, task_id: String) -> Result<Vec<RunSummary>, String> {
    let runs = host.runs.clone();
    off_main(move || runs.task_runs(&task_id)).await?
}

#[tauri::command]
fn run_detail(host: State<'_, Host>, run_id: String) -> Result<Option<RunDetail>, String> {
    host.runs.run_detail(&run_id)
}

#[tauri::command]
fn process_recoveries(
    host: State<'_, Host>,
    run_id: String,
) -> Result<Vec<ProcessRecovery>, String> {
    host.runs.process_recoveries(&run_id)
}

#[tauri::command]
fn instance_process_recovery(
    host: State<'_, Host>,
    instance_id: String,
) -> Result<Option<ProcessRecovery>, String> {
    host.runs.instance_process_recovery(&instance_id)
}

#[tauri::command]
async fn confirm_process_release(
    host: State<'_, Host>,
    request: ConfirmProcessRelease,
) -> Result<ProcessRecovery, String> {
    let runs = host.runs.clone();
    off_main(move || runs.confirm_process_release(&request)).await?
}

/// Run 的 Turn（可选指定追问 `turn_id`）上下文中一项实际交给模型的内容（票 60、票 173）；快照缺失时为 None。
#[tauri::command]
async fn turn_context_content(
    host: State<'_, Host>,
    run_id: String,
    ordinal: i64,
    turn_id: Option<String>,
) -> Result<Option<String>, String> {
    let runs = host.runs.clone();
    off_main(move || runs.context_content_for_turn(&run_id, turn_id.as_deref(), ordinal)).await?
}

#[tauri::command]
fn answer_approval(
    host: State<'_, Host>,
    approval_id: String,
    decision: ApprovalDecision,
) -> Result<ApprovalAnswer, String> {
    host.runs.answer_approval(&approval_id, &decision)
}

#[tauri::command]
fn pause_run(
    host: State<'_, Host>,
    run_id: String,
    idempotency_key: String,
) -> Result<RunControlAnswer, String> {
    host.runs.pause_run(&run_id, &idempotency_key)
}

#[tauri::command]
fn resume_run(
    host: State<'_, Host>,
    run_id: String,
    pause_id: String,
) -> Result<RunControlAnswer, String> {
    host.runs.resume_run(&run_id, &pause_id)
}

#[tauri::command]
fn workspace_rules(host: State<'_, Host>, workspace_id: String) -> Result<WorkspaceRules, String> {
    host.runs.workspace_rules(&workspace_id)
}

/// 票 59：用户停止 Run、撤销批准、删除 Workspace 规则。
#[tauri::command]
fn stop_run(host: State<'_, Host>, run_id: String) -> Result<StopAnswer, String> {
    host.runs.stop_run(&run_id)
}

/// 票 174：任务级停止，逐项停止该 Task 的活跃／暂停 Run 并取消排队项，按需连带停止关联后台作业。
#[tauri::command]
fn stop_task(
    host: State<'_, Host>,
    task_id: String,
    include_background_jobs: bool,
) -> Result<TaskStopReport, String> {
    host.runs.stop_task(&task_id, include_background_jobs)
}

#[tauri::command]
fn revoke_approval(host: State<'_, Host>, approval_id: String) -> Result<ApprovalAnswer, String> {
    host.runs.revoke_approval(&approval_id)
}

/// 删除规则同时停止授权依赖它的终端实例（票 64）。
#[tauri::command]
async fn remove_workspace_rule(
    host: State<'_, Host>,
    rule_id: i64,
) -> Result<WorkspaceRules, String> {
    host.git_panel
        .revoke_rule(rule_id, || host.runs.remove_workspace_rule(rule_id))
        .await
}

/// 票 116：重新启用一条快照恢复后停用的规则。
#[tauri::command]
fn enable_workspace_rule(host: State<'_, Host>, rule_id: i64) -> Result<WorkspaceRules, String> {
    host.runs.enable_workspace_rule(rule_id)
}

/// 票 64：在当前 Workspace 运行一条终端命令、重启、输入、尺寸、停止与读回。
#[tauri::command]
async fn start_terminal(
    host: State<'_, Host>,
    request: StartTerminal,
) -> Result<TerminalView, String> {
    host.terminals.start(&request).await
}

#[tauri::command]
async fn restart_terminal(
    host: State<'_, Host>,
    session_id: String,
    size: Option<TermSize>,
) -> Result<TerminalView, String> {
    host.terminals.restart(&session_id, size).await
}

#[tauri::command]
fn terminal_input(
    host: State<'_, Host>,
    instance_id: String,
    data: String,
    close: bool,
) -> TerminalAnswer {
    host.terminals.input(&instance_id, &data, close)
}

#[tauri::command]
fn resize_terminal(host: State<'_, Host>, instance_id: String, size: TermSize) -> TerminalAnswer {
    host.terminals.resize(&instance_id, size)
}

#[tauri::command]
fn stop_terminal(host: State<'_, Host>, instance_id: String) -> TerminalAnswer {
    host.terminals.stop(&instance_id)
}

/// 挂起当前仍在运行终端／后台作业的已声明进程组（`SIGSTOP`，保持既有资源与写锁，票 174）。
#[tauri::command]
fn suspend_terminal(host: State<'_, Host>, instance_id: String) -> TerminalAnswer {
    host.terminals.suspend(&instance_id)
}

/// 继续已挂起终端／后台作业的进程组（`SIGCONT`，票 174）。
#[tauri::command]
fn resume_terminal(host: State<'_, Host>, instance_id: String) -> TerminalAnswer {
    host.terminals.resume(&instance_id)
}

/// 把用户受管长命令终端原地提升为独立后台作业（`source_run_id = NULL`，票 174）。
#[tauri::command]
fn promote_terminal_to_job(
    host: State<'_, Host>,
    instance_id: String,
    grant_expires_at: Option<i64>,
) -> Result<TerminalView, String> {
    host.terminals
        .promote_to_job(&instance_id, grant_expires_at)
}

/// 按持久化独立作业授权显式重启已收束的后台作业（新建专属监督器与实例，保留历史旧实例，票 174）。
#[tauri::command]
async fn restart_background_job(
    host: State<'_, Host>,
    job_id: String,
    size: Option<TermSize>,
) -> Result<TerminalView, String> {
    host.terminals.restart_background_job(&job_id, size).await
}

/// 把 Run 的开发服务器保留为 Background Job（票 66）：只在来源 Run 仍在执行时成立。
#[tauri::command]
fn keep_service(host: State<'_, Host>, instance_id: String) -> Result<TerminalView, String> {
    host.runs.keep_service(&instance_id)
}

/// 在外部浏览器打开开发服务器实例的实际地址（只对仍在运行且已就绪的实例，票 65）。
#[tauri::command]
fn open_service(host: State<'_, Host>, instance_id: String) -> TerminalAnswer {
    host.terminals.open_service(&instance_id)
}

#[tauri::command]
fn list_terminals(
    host: State<'_, Host>,
    project_id: Option<String>,
    workspace_id: Option<String>,
) -> Result<Vec<TerminalView>, String> {
    host.terminals
        .list_for(project_id.as_deref(), workspace_id.as_deref())
}

/// 跨项目全部活跃的终端与后台作业（票 147）：切换 Project 不丢失运行中终端的可见性与停止入口。
#[tauri::command]
fn list_active_terminals(host: State<'_, Host>) -> Result<Vec<TerminalView>, String> {
    host.terminals.list_active()
}

#[tauri::command]
fn terminal_output(host: State<'_, Host>, instance_id: String) -> TerminalOutput {
    host.terminals.output(&instance_id)
}

#[tauri::command]
fn attempt_records(host: State<'_, Host>, attempt_id: String) -> Result<AttemptRecords, String> {
    host.runs.attempt_records(&attempt_id)
}

/// 当前 Workspace 的可审阅 Change Batch 与各改动此刻的磁盘版本（票 62）。读文件系统，不在主线程上做。
#[tauri::command]
async fn review_batches(
    host: State<'_, Host>,
    workspace_id: String,
) -> Result<Vec<BatchReview>, String> {
    let review = host.review.clone();
    off_main(move || review.batches(&workspace_id)).await?
}

/// 当前 Session 在同 Project 内跨 Workspace 的全部可审阅 Change Batch（票 147）。读文件系统，不在主线程上做。
#[tauri::command]
async fn review_batches_for_session(
    host: State<'_, Host>,
    session_id: String,
) -> Result<Vec<BatchReview>, String> {
    let review = host.review.clone();
    off_main(move || review.batches_for_session(&session_id)).await?
}

/// 同 Project 内跨 Workspace 的全部可审阅 Change Batch（票 147）。读文件系统，不在主线程上做。
#[tauri::command]
async fn review_batches_for_project(
    host: State<'_, Host>,
    project_id: String,
) -> Result<Vec<BatchReview>, String> {
    let review = host.review.clone();
    off_main(move || review.batches_for_project(&project_id)).await?
}

/// 一个改动的 Inline Diff：批次基线对此刻的磁盘内容。
#[tauri::command]
async fn review_diff(
    host: State<'_, Host>,
    batch_id: String,
    path: String,
) -> Result<FileDiff, String> {
    let review = host.review.clone();
    off_main(move || review.diff(&batch_id, &path)).await?
}

#[tauri::command]
async fn review_checkpoint_diff(
    host: State<'_, Host>,
    batch_id: String,
    path: String,
) -> Result<FileDiff, String> {
    let review = host.review.clone();
    off_main(move || review.checkpoint_diff(&batch_id, &path)).await?
}

/// 恢复前读取 Git 位置差异；不写入文件，也不把差异当作恢复拒绝。
#[tauri::command]
async fn restore_precheck(
    host: State<'_, Host>,
    batch_id: String,
) -> Result<durio_protocol::git::RestoreGitCheck, String> {
    let restore = host.restore.clone();
    off_main(move || restore.precheck(&batch_id)).await?
}

/// 拒绝改动：逐文件或整批按检查点恢复（票 63）。宿主先核实写入者已收束并逐项预检；默认有冲突整批暂缓。
#[tauri::command]
async fn restore_changes(
    host: State<'_, Host>,
    request: RestoreChanges,
) -> Result<RestoreOutcome, String> {
    restore_while_open(&host.lifecycle, &host.restore, &request).await
}

async fn restore_while_open(
    lifecycle: &std::sync::Arc<lifecycle::Lifecycle>,
    restore: &restore::Restore,
    request: &RestoreChanges,
) -> Result<RestoreOutcome, String> {
    let admission = lifecycle.enter()?;
    tokio::select! {
        biased;
        () = admission.invalidated() => Err("退出已确认，取消等待中的恢复".into()),
        result = restore.restore(request) => result,
    }
}

/// 逐文件或整批接受展示中的版本；宿主先按此刻的磁盘核对。
#[tauri::command]
async fn accept_changes(
    host: State<'_, Host>,
    request: AcceptChanges,
) -> Result<AcceptOutcome, String> {
    let review = host.review.clone();
    off_main(move || review.accept(&request)).await?
}

/// 固定或取消固定一个 Change Batch（票 127）：固定的批次检查点不参与保留规则。
#[tauri::command]
async fn pin_change_batch(
    host: State<'_, Host>,
    batch_id: String,
    pinned: bool,
) -> Result<(), String> {
    let review = host.review.clone();
    off_main(move || review.pin(&batch_id, pinned)).await?
}

/// Workspace 里最早一个检查点完好、可以恢复的批次的基线时间（票 127）。
#[tauri::command]
async fn earliest_restorable(
    host: State<'_, Host>,
    workspace_id: String,
) -> Result<Option<i64>, String> {
    let review = host.review.clone();
    off_main(move || review.earliest_restorable(&workspace_id)).await?
}

/// 当前项目／指定 Task／当前 Workspace 最近一个 Task 的 Verification（票 67、票 148）。
/// 读文件系统，不在主线程上做。
#[tauri::command]
async fn verification_view(
    host: State<'_, Host>,
    project_id: Option<String>,
    workspace_id: Option<String>,
    task_id: Option<String>,
) -> Result<Option<VerificationView>, String> {
    let verification = host.verification.clone();
    off_main(move || {
        verification.view_for(
            project_id.as_deref(),
            workspace_id.as_deref(),
            task_id.as_deref(),
        )
    })
    .await?
}

/// 当前项目（跨 Workspace）或单 Workspace 全部 Task 按 Verification 的结果归类（票 75、票 148），供结果率使用。
#[tauri::command]
async fn task_results(
    host: State<'_, Host>,
    project_id: Option<String>,
    workspace_id: Option<String>,
) -> Result<TaskResults, String> {
    let verification = host.verification.clone();
    off_main(move || verification.task_results_for(project_id.as_deref(), workspace_id.as_deref()))
        .await?
}

/// 票 75：用户维护的参考价格规则与汇率（全部版本）。
#[tauri::command]
fn price_book(host: State<'_, Host>) -> Result<PriceBook, String> {
    host.prices.book()
}

/// 票 75：追加一条价格规则版本；旧版本不改写。
#[tauri::command]
fn save_price_rule(host: State<'_, Host>, rule: NewPriceRule) -> Result<PriceBookAnswer, String> {
    host.prices.save_rule(&rule)
}

/// 票 75：追加一条汇率版本；不接外部汇率服务。
#[tauri::command]
fn save_exchange_rate(
    host: State<'_, Host>,
    rate: NewExchangeRate,
) -> Result<PriceBookAnswer, String> {
    host.prices.save_rate(&rate)
}

/// 调整计划中的一项，成为新版本（票 67）；不需要审批，也不改变任何授权。
#[tauri::command]
fn adjust_verification(
    host: State<'_, Host>,
    request: AdjustPlan,
) -> Result<AdjustOutcome, String> {
    host.verification.adjust(&request)
}

/// 用户带缺口结束 Task（票 68）：记下缺口，不改写 Verification 结论。确认需求读取磁盘，不在主线程上做。
#[tauri::command]
fn end_with_gaps(host: State<'_, Host>, request: EndWithGaps) -> Result<DecisionOutcome, String> {
    host.verification.end_with_gaps(&request)
}

/// 用户确认需求条目已满足（票 68，人工验收）。
#[tauri::command]
async fn confirm_requirement(
    host: State<'_, Host>,
    request: ConfirmRequirement,
) -> Result<DecisionOutcome, String> {
    let verification = host.verification.clone();
    off_main(move || verification.confirm_requirement(&request)).await?
}

/// 用户延长 Task 的修复预算（票 68）。
#[tauri::command]
fn extend_repair(host: State<'_, Host>, request: ExtendRepair) -> Result<DecisionOutcome, String> {
    host.verification.extend_repair(&request)
}

#[tauri::command]
fn tool_call_records(
    host: State<'_, Host>,
    tool_call_id: String,
) -> Result<ToolCallRecords, String> {
    host.runs.tool_call_records(&tool_call_id)
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    match claim_instance(app) {
        Ok(instance::Instance::Primary(primary)) => {
            let boot = app.state::<Boot>().inner().clone();
            primary.area.logs().host.install_panic_hook();
            app.manage(primary.area.clone());
            setup_window(app, false)?;
            start_application(app.handle().clone(), primary, boot);
        }
        Ok(instance::Instance::Forwarded) => std::process::exit(0),
        Err(detail) => {
            setup_window(app, true)?;
            failed_startup(app.handle(), format!("单实例核对失败（{detail}）"));
        }
    }
    Ok(())
}

fn setup_window(
    app: &tauri::App,
    diagnostics_only: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == "main")
        .ok_or("缺少主窗口配置")?;
    let window = tauri::WebviewWindowBuilder::from_config(app, config)?;
    // 被阻止的实例只显示诊断。使用非持久 WebView，避免与原实例共用网站数据。
    let window = if diagnostics_only {
        window.title("durio · 启动诊断").incognito(true)
    } else {
        window
    };
    window.build()?;
    #[cfg(target_os = "macos")]
    {
        let handle = app.handle().clone();
        native_quit::install(Box::new(move || request_native_quit(&handle)))?;
    }
    Ok(())
}

fn claim_instance(app: &tauri::App) -> Result<instance::Instance, String> {
    let requests = app.state::<instance::OpenRequests>();
    let paths = requested_folders().map_err(|error| format!("无法解析启动打开路径：{error}"))?;
    if !requests.push(paths) {
        return Err("启动时的打开请求无效或超出上限".into());
    }
    let data = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("无法确定应用数据区：{error}"))?;
    instance::claim(&data, &requests.pending())
}

fn requested_folders() -> std::io::Result<Vec<PathBuf>> {
    std::env::args_os()
        .skip(1)
        .filter(|arg| arg != "--" && !arg.as_encoded_bytes().starts_with(b"-psn_"))
        .map(PathBuf::from)
        .map(|path| {
            if path.is_absolute() {
                Ok(path)
            } else {
                Ok(std::env::current_dir()?.join(path))
            }
        })
        .collect()
}

fn start_application(app: AppHandle, primary: instance::Primary, boot: Boot) {
    let listener = app.clone();
    let area = primary.area.clone();
    app.state::<instance::Activation>()
        .serve(primary, move |paths| activate(&listener, paths));
    let notify = app.clone();
    let cache_dir = app
        .path()
        .app_cache_dir()
        .map_err(|error| error.to_string());
    let model = ModelSources::new(
        Box::new(|name| std::env::var(name).ok()),
        Arc::new(durio_platform::login_keychain()),
        format!("{}.model-service", app.config().identifier),
    );
    let launching = tauri::async_runtime::spawn(async move {
        Host::launch_claimed(
            area,
            cache_dir,
            model,
            Box::new(move |event| emit_ui(&notify, event)),
            &boot,
        )
        .await
    });
    tauri::async_runtime::spawn(async move {
        match launching.await {
            Ok(Ok(launched)) => launched.register(&app),
            Ok(Err(detail)) => failed_startup(&app, detail),
            Err(error) => failed_startup(&app, format!("宿主启动任务未完成：{error}")),
        }
    });
}

fn failed_startup(app: &AppHandle, detail: String) {
    eprintln!("[durio] 启动受阻：{detail}");
    if let Some(area) = app.try_state::<Arc<AppDataArea>>() {
        let _ = area.logs().host.append(
            serde_json::json!({"at": shared::now_millis(), "event": "startup-failed", "detail": detail}),
            true,
        );
    }
    register_quit_observer(app, Arc::default());
    app.state::<Boot>().fail(detail);
}

/// 启动结果登记为 Tauri 的托管状态，供命令与退出处理取用；登记哪些由 `Launched::register` 决定。
impl Register for AppHandle {
    fn startup(&self, report: StartupReport) {
        self.state::<Boot>().finish(report);
    }

    fn host(&self, host: Box<Host>) {
        host.buffers.bind_editor();
        let forwarder = tauri::async_runtime::handle()
            .inner()
            .spawn(forward_status(host.gateway_status.clone(), self.clone()));
        host.runs.own_gateway_status_forwarder(forwarder);
        register_quit_observer(self, host.lifecycle.clone());
        self.manage(*host);
        #[cfg(target_os = "macos")]
        install_native_power_observer(self);
    }

    fn blocked(&self, blocked: BlockedStartup) {
        eprintln!(
            "[durio] 核心库未就绪，启动已阻止：{:?}",
            blocked.report.store
        );
        register_quit_observer(self, std::sync::Arc::default());
        self.manage(blocked);
    }
}

fn register_quit_observer(app: &AppHandle, lifecycle: Arc<lifecycle::Lifecycle>) {
    let handle = app.clone();
    lifecycle.observe(Box::new(move |view| publish_quit(&handle, view)));
    app.manage(lifecycle);
}

#[cfg(target_os = "macos")]
fn install_native_power_observer(app: &AppHandle) {
    let dispatch_app = app.clone();
    if let Err(error) = app.run_on_main_thread(move || {
        let target = dispatch_app.clone();
        if let Err(err) = native_power::install(Arc::new(move |event| {
            if let Some(host) = target.try_state::<Host>() {
                host.handle_power_event(event);
            }
        })) {
            eprintln!("[durio] 注册 macOS 休眠／唤醒通知失败：{err}");
        }
    }) {
        eprintln!("[durio] 无法在主线程注册 macOS 休眠／唤醒通知：{error}");
    }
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

/// 普通关窗只隐藏原 WebView；所有应用退出入口都经过同一个可取消状态。
fn on_run_event(app: &AppHandle, event: RunEvent) {
    match event {
        RunEvent::WindowEvent {
            label,
            event: tauri::WindowEvent::CloseRequested { api, .. },
            ..
        } => {
            api.prevent_close();
            hide_window(app, &label);
        }
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => show_main_window(app),
        #[cfg(target_os = "macos")]
        RunEvent::Opened { urls } => {
            let paths = urls
                .into_iter()
                .filter_map(|url| url.to_file_path().ok())
                .collect();
            activate(app, paths);
        }
        // 快照恢复后的重启不经退出确认（Tauri 对重启忽略 prevent_exit）。
        RunEvent::ExitRequested {
            code: Some(tauri::RESTART_EXIT_CODE),
            ..
        } => {}
        RunEvent::ExitRequested { api, .. } => defer_native_exit(app, || api.prevent_exit()),
        RunEvent::Exit => close_exiting_runtime(app),
        _ => {}
    }
}

fn hide_window(app: &AppHandle, label: &str) {
    if let Some(window) = app.get_webview_window(label)
        && let Err(error) = window.hide()
    {
        eprintln!("[durio] 无法隐藏原窗口：{error}");
    }
}

fn defer_native_exit(app: &AppHandle, prevent_exit: impl FnOnce()) {
    if app
        .try_state::<Arc<lifecycle::Lifecycle>>()
        .is_none_or(|lifecycle| lifecycle.view().phase != QuitPhase::Exiting)
    {
        prevent_exit();
        request_native_quit(app);
    }
}

fn close_exiting_runtime(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    {
        native_power::begin_shutdown();
        if let Err(err) = native_power::uninstall() {
            eprintln!("[durio] 注销 macOS 休眠／唤醒通知失败：{err}");
        }
    }
    let shutdown = async {
        if let Some(host) = app.try_state::<Host>() {
            host.shutdown().await;
        } else if let Some(blocked) = app.try_state::<BlockedStartup>() {
            blocked.shutdown();
        } else if let Some(area) = app.try_state::<Arc<AppDataArea>>() {
            area.exit_blocked();
        }
    };
    tauri::async_runtime::block_on(close_exiting(
        shutdown,
        &app.state::<instance::Activation>(),
    ));
}

/// 退出时的收束顺序（票 80）：先完成宿主（或被阻断的启动）的收束，再停二次启动接收，激活 socket 随之移除。
async fn close_exiting<T>(
    shutdown: impl Future<Output = T>,
    activation: &instance::Activation,
) -> T {
    let closed = shutdown.await;
    activation.stop().await;
    closed
}

fn main() {
    tauri::Builder::default()
        .menu(native_menu::build)
        .on_menu_event(native_menu::handle_event)
        .manage(Boot::new())
        .manage(instance::OpenRequests::default())
        .manage(instance::Activation::default())
        .setup(setup)
        .invoke_handler(tauri::generate_handler![
            quit_view,
            cancel_quit,
            confirm_quit,
            finish_quit,
            force_quit,
            startup_report,
            snapshot_restore_options,
            restore_snapshot,
            create_fresh_store,
            check_store_integrity,
            store_corruption_status,
            restart_for_recovery,
            storage_full_status,
            recheck_storage_full,
            retry_blocked_startup,
            create_full_backup,
            inspect_full_backup,
            restore_from_full_backup,
            export_diagnostics,
            gateway_status,
            open_workspace,
            open_requested_workspace,
            clone_git_readiness,
            pick_clone_parent_dir,
            start_clone,
            cancel_clone,
            retry_clone_registration,
            clone_operation,
            list_clone_operations,
            current_workspace,
            list_projects,
            current_project,
            switch_project,
            select_workspace,
            rename_project,
            pin_project,
            archive_project,
            unarchive_project,
            save_project_tabs,
            project_tabs,
            identify_project,
            add_workspace,
            relocate_workspace,
            list_project_workspaces,
            set_workspace_instructions_enabled,
            global_instructions,
            save_global_instructions,
            workspace_instructions,
            set_workspace_instruction_file_enabled,
            remove_workspace,
            storage_usage,
            preview_project_erasure,
            erase_project,
            search_history,
            git_tree_status,
            git_panel_action,
            git_panel_records,
            git_operation_log,
            git_branches,
            git_in_progress,
            git_discard_preview,
            git_diff,
            git_history,
            open_repository_root,
            list_workspaces,
            open_file,
            save_file,
            show_file,
            check_files,
            save_file_as,
            watch_workspace,
            watch_project,
            put_draft,
            drop_draft,
            recover_drafts,
            record_gate_decision,
            answer_buffer_gate,
            answer_buffer_probe,
            await_editor_writes,
            busy_files,
            list_directory,
            perform_file_operation,
            batch_move_files,
            batch_delete_files,
            list_files,
            search_project,
            preview_replace,
            apply_replace,
            undo_replace,
            recent_replace_operations,
            toolchain_status,
            discover_toolchain,
            register_toolchain,
            model_settings,
            save_model_settings,
            change_model_service,
            run_readiness,
            start_run,
            execution_settings,
            execution_occupancy,
            set_max_concurrent_runs,
            list_queued_runs,
            reorder_queued_run,
            cancel_queued_run,
            confirm_queued_run,
            submit_followup,
            list_runs,
            count_selected_runs,
            preview_content_cleanup,
            clean_run_content,
            preview_trace_erasure,
            erase_runs,
            task_history_gaps,
            export_runs,
            task_runs,
            run_detail,
            process_recoveries,
            instance_process_recovery,
            confirm_process_release,
            answer_approval,
            pause_run,
            resume_run,
            workspace_rules,
            stop_run,
            stop_task,
            revoke_approval,
            remove_workspace_rule,
            enable_workspace_rule,
            start_terminal,
            restart_terminal,
            terminal_input,
            resize_terminal,
            stop_terminal,
            suspend_terminal,
            resume_terminal,
            promote_terminal_to_job,
            restart_background_job,
            open_service,
            keep_service,
            list_terminals,
            list_active_terminals,
            terminal_output,
            attempt_records,
            turn_context_content,
            tool_call_records,
            review_batches,
            review_batches_for_session,
            review_batches_for_project,
            verification_view,
            task_results,
            price_book,
            save_price_rule,
            save_exchange_rate,
            adjust_verification,
            end_with_gaps,
            confirm_requirement,
            extend_repair,
            review_diff,
            review_checkpoint_diff,
            accept_changes,
            pin_change_batch,
            earliest_restorable,
            restore_changes,
            restore_precheck
        ])
        .build(tauri::generate_context!())
        .expect("durio 启动失败")
        .run(on_run_event);
}

#[cfg(test)]
mod quit_commands {
    use super::*;

    #[test]
    fn blocked_startup_can_complete_its_confirmed_quit_without_a_host() {
        let lifecycle = lifecycle::Lifecycle::default();
        let id = lifecycle.request(Vec::new()).id.unwrap();
        assert!(
            finish_blocked_quit(&lifecycle, &id).is_err(),
            "the blocked screen still requires confirmation"
        );
        lifecycle.begin_stop(&id).unwrap();
        lifecycle.complete_stop(&id, Vec::new(), Vec::new());
        let finished = finish_blocked_quit(&lifecycle, &id).unwrap();
        assert_eq!(finished.phase, QuitPhase::Exiting);
        assert_eq!(finish_blocked_quit(&lifecycle, &id).unwrap(), finished);
    }
}

#[cfg(test)]
#[path = "run_list_commands.rs"]
mod run_list_commands;
