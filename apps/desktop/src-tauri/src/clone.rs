//! 系统 `git clone` 克隆仓库服务（票 159；规格 154 Track E1）：
//!
//! - 复用 `Toolchain::git_program()` 定位 Command Line Tools `usr/bin/git`（不依赖 Node 或包管理器）；
//! - 以宿主当前用户身份运行，保留 `HOME`、系统凭证助手与 `SSH_AUTH_SOCK`，绝不采集、缓存或记录密码／私钥；
//! - 固定参数顺序 `git -c ... clone --progress --no-recurse-submodules -- <url> <staging_dir>`，所有临时 `-c`
//!   严格位于 `clone` 之前，绝不持久化到目标仓库 `.git/config`；
//! - 两段式耐久意图记录（`clone_operation`），崩溃重启核对未收束记录并标为 `unknown`（绝不自动盲删）；
//! - 独占暂存目录无覆盖发布、独立进程组确认收束（`killpg(pg, 0) == ESRCH`）后按身份校验清理、发布与登记解耦。

use std::collections::{HashMap, HashSet};
use std::io::ErrorKind;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use durio_platform::{
    DirectoryIdentity, GroupStop, Identified, Leader, Platform, StopPlan, confirm_owned_group,
    stop_group,
};
use durio_protocol::app::{AddWorkspace, AddWorkspaceRefusal, NotOpenedReason, OpenWorkspace};
use durio_protocol::clone::{
    CancelCloneOutcome, CloneGitReadiness, CloneOperationView, ClonePlacement, CloneProgressEvent,
    CloneRefusal, CloneRegistration, CloneRequest, CloneStatus, RetryCloneRegistrationOutcome,
    StartCloneOutcome,
};
use futures_util::FutureExt;
use futures_util::future::{BoxFuture, Shared, join_all};
use tokio::io::AsyncReadExt;
use tokio::sync::oneshot;

use crate::buffers::Notify;
use crate::gateway::observe_child_exit;
use crate::lifecycle::Lifecycle;
use crate::redact::{KnownSecrets, StreamRedactor};
use crate::run_manager::UiEvent;
use crate::shared::{now_millis, unpoisoned};
use crate::store::{AddWorkspaceStored, CoreStore, NewCloneOperation, StoredCloneOperation};
use crate::supervisor::{KILL_WAIT, STOP_GRACE};
use crate::toolchain::Toolchain;
use crate::workspace::{Workbench, access_problem};

pub(crate) mod validate;

#[cfg(test)]
mod tests;

/// 单次克隆的整体默认超时（30 分钟），防止异常远端永久挂起。
const DEFAULT_CLONE_TIMEOUT: Duration = Duration::from_secs(30 * 60);
/// 组长回收后等待内核清零进程组（`killpg(pg, 0) == ESRCH`）的确认上限。
const REAP_CONFIRM_WAIT: Duration = Duration::from_millis(500);
const REAP_CONFIRM_POLL: Duration = Duration::from_millis(5);
/// 持久结局明细中保留的脱敏 stderr 尾部字节上限。
const MAX_STDERR_TAIL_BYTES: usize = 8192;
/// 独占暂存目录前缀与后缀（位于已校验目标父目录内）。
const STAGING_PREFIX: &str = ".durio-clone-";
const STAGING_SUFFIX: &str = ".partial";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LivePhase {
    Running,
    CancelRequested(CancelReason),
    Publishing,
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CancelReason {
    User,
    Shutdown,
}

impl CancelReason {
    fn pre_spawn_message(self) -> &'static str {
        match self {
            CancelReason::User => "用户已取消克隆",
            CancelReason::Shutdown => "应用退出前已终止并收束克隆操作",
        }
    }

    fn post_exit_message(self, code_desc: &str) -> String {
        match self {
            CancelReason::User => format!("用户已取消克隆（git {code_desc}）"),
            CancelReason::Shutdown => format!("应用退出已终止克隆（git {code_desc}）"),
        }
    }

    fn pre_publish_message(self) -> &'static str {
        match self {
            CancelReason::User => "用户已取消克隆（发布前中止，未写入目标目录）",
            CancelReason::Shutdown => "应用退出前已终止克隆（发布前中止，未写入目标目录）",
        }
    }
}

struct LiveClone {
    target_path: PathBuf,
    phase: Mutex<LivePhase>,
    cancel_tx: Mutex<Option<oneshot::Sender<CancelReason>>>,
    completion_tx: Mutex<Option<oneshot::Sender<Option<CloneOperationView>>>>,
    completion: Shared<BoxFuture<'static, Option<CloneOperationView>>>,
}

impl LiveClone {
    fn new(target_path: PathBuf, cancel_tx: oneshot::Sender<CancelReason>) -> Self {
        let (completion_tx, completion_rx) = oneshot::channel::<Option<CloneOperationView>>();
        let completion = async move { completion_rx.await.ok().flatten() }
            .boxed()
            .shared();
        Self {
            target_path,
            phase: Mutex::new(LivePhase::Running),
            cancel_tx: Mutex::new(Some(cancel_tx)),
            completion_tx: Mutex::new(Some(completion_tx)),
            completion,
        }
    }

    fn request_cancel(
        &self,
        reason: CancelReason,
    ) -> Shared<BoxFuture<'static, Option<CloneOperationView>>> {
        let mut phase = unpoisoned(&self.phase);
        if *phase == LivePhase::Running {
            *phase = LivePhase::CancelRequested(reason);
            if let Some(tx) = unpoisoned(&self.cancel_tx).take() {
                let _ = tx.send(reason);
            }
        }
        drop(phase);
        self.completion.clone()
    }

    fn try_enter_publishing(&self) -> bool {
        let mut phase = unpoisoned(&self.phase);
        if *phase == LivePhase::Running {
            *phase = LivePhase::Publishing;
            true
        } else {
            false
        }
    }

    fn complete(&self, outcome: Option<CloneOperationView>) {
        *unpoisoned(&self.phase) = LivePhase::Finished;
        unpoisoned(&self.cancel_tx).take();
        if let Some(tx) = unpoisoned(&self.completion_tx).take() {
            let _ = tx.send(outcome);
        }
    }

    fn cancel_reason(&self) -> Option<CancelReason> {
        match *unpoisoned(&self.phase) {
            LivePhase::CancelRequested(reason) => Some(reason),
            _ => None,
        }
    }
}

/// 保证任务异常 panic 时也能移除 `live` 条目并唤醒所有等待 `completion` 的取消／退出方。
struct LiveCompletionGuard {
    id: String,
    service: Arc<CloneService>,
    live: Arc<LiveClone>,
    fallback: Option<CloneOperationView>,
}

impl LiveCompletionGuard {
    fn finish(mut self, outcome: CloneOperationView) {
        self.fallback = None;
        unpoisoned(&self.service.live).remove(&self.id);
        self.live.complete(Some(outcome));
    }
}

impl Drop for LiveCompletionGuard {
    fn drop(&mut self) {
        if let Some(mut failed) = self.fallback.take() {
            failed.status = CloneStatus::Failed;
            failed.ended_at = Some(now_millis());
            failed.detail = Some("克隆执行任务异常中止".into());
            unpoisoned(&self.service.live).remove(&self.id);
            self.live.complete(Some(failed));
        }
    }
}

/// 保证单个 `operation_id` 同一时刻只允许一次 `retry_registration` 执行。
struct RetryGuard<'a> {
    set: &'a Mutex<HashSet<String>>,
    id: String,
}

impl Drop for RetryGuard<'_> {
    fn drop(&mut self) {
        unpoisoned(self.set).remove(&self.id);
    }
}

/// 供 `CloneService` 构造使用的依赖。
pub struct CloneDeps {
    pub store: Arc<Mutex<CoreStore>>,
    pub workbench: Arc<Workbench>,
    pub toolchain: Arc<Toolchain>,
    pub known_secrets: KnownSecrets,
    pub lifecycle: Arc<Lifecycle>,
    pub notify: Notify,
    pub home: PathBuf,
}

#[cfg(test)]
type PathPairHook = Arc<dyn Fn(&Path, &Path) + Send + Sync>;
#[cfg(test)]
type OpIdHook = Arc<dyn Fn(&str) + Send + Sync>;
#[cfg(test)]
type PathHook = Arc<dyn Fn(&Path) + Send + Sync>;

#[cfg(test)]
#[derive(Default)]
struct TestHooks {
    /// 准入 `live.insert` 之后、Phase 1 落盘之前回调（可触发 `shutdown()` 与启动竞态）。
    before_phase1: Option<OpIdHook>,
    /// 进程组确认收束后、进入发布前回调（可触发取消交错、修改预存在空目录或外部替换暂存目录）。
    after_reaped: Option<PathPairHook>,
    /// 进入 `Publishing` 之后、开始改名之前回调（可触发晚到的取消请求）。
    after_entering_publishing: Option<OpIdHook>,
    /// 发布落位后、登记前回调（可模拟克隆期间目标项目被归档）。
    before_registration: Option<PathHook>,
    /// `retry_registration` 获取并发锁之后、进入登记之前回调（可触发并发重试竞态）。
    on_retry_entered: Option<OpIdHook>,
    /// 测试中强行模拟无法确认进程组收束，验证绝不盲删暂存目录。
    force_unconfirmed_reap: bool,
    /// 测试中覆盖 git 可执行程序（仅用于构造慢速/挂起进程组或跨块秘密 stderr 夹具）。
    program_override: Option<PathBuf>,
    /// 测试中设置超时与收束宽限。
    timeout_override: Option<Duration>,
    stop_grace_override: Option<Duration>,
}

/// 系统 `git clone` 编排服务。
pub struct CloneService {
    store: Arc<Mutex<CoreStore>>,
    workbench: Arc<Workbench>,
    toolchain: Arc<Toolchain>,
    known_secrets: KnownSecrets,
    lifecycle: Arc<Lifecycle>,
    notify: Notify,
    home: PathBuf,
    timeout: Duration,
    stop_grace: Duration,
    kill_wait: Duration,
    live: Mutex<HashMap<String, Arc<LiveClone>>>,
    retrying: Mutex<HashSet<String>>,
    #[cfg(test)]
    test_hooks: Mutex<TestHooks>,
}

struct PreparedClone {
    id: String,
    git_program: PathBuf,
    raw_url: String,
    parent_path: PathBuf,
    parent_identity: DirectoryIdentity,
    staging_path: PathBuf,
    staging_identity: DirectoryIdentity,
    target_path: PathBuf,
    preexisting_target_identity: Option<DirectoryIdentity>,
    placement: ClonePlacement,
    operation: StoredCloneOperation,
}

impl CloneService {
    pub fn new(deps: CloneDeps) -> Arc<Self> {
        Arc::new(Self {
            store: deps.store,
            workbench: deps.workbench,
            toolchain: deps.toolchain,
            known_secrets: deps.known_secrets,
            lifecycle: deps.lifecycle,
            notify: deps.notify,
            home: deps.home,
            timeout: DEFAULT_CLONE_TIMEOUT,
            stop_grace: STOP_GRACE,
            kill_wait: KILL_WAIT,
            live: Mutex::new(HashMap::new()),
            retrying: Mutex::new(HashSet::new()),
            #[cfg(test)]
            test_hooks: Mutex::new(TestHooks::default()),
        })
    }

    /// 检查系统 Git（Command Line Tools `usr/bin/git`）是否可用；不依赖 Node 或包管理器登记。
    pub fn git_readiness(&self) -> CloneGitReadiness {
        match self.resolve_git_program() {
            Ok(path) => CloneGitReadiness::Ready {
                git_path: path.display().to_string(),
            },
            Err(detail) => CloneGitReadiness::Missing { detail },
        }
    }

    fn resolve_git_program(&self) -> Result<PathBuf, String> {
        #[cfg(test)]
        if let Some(program) = unpoisoned(&self.test_hooks).program_override.clone() {
            return Ok(program);
        }
        self.toolchain
            .git_program()
            .map(PathBuf::from)
            .map_err(|detail| {
                format!(
                    "{detail}（可在终端运行 `xcode-select --install` 或在「工具链」面板查看状态）"
                )
            })
    }

    fn effective_timeout(&self) -> Duration {
        #[cfg(test)]
        if let Some(timeout) = unpoisoned(&self.test_hooks).timeout_override {
            return timeout;
        }
        self.timeout
    }

    fn effective_stop_grace(&self) -> Duration {
        #[cfg(test)]
        if let Some(grace) = unpoisoned(&self.test_hooks).stop_grace_override {
            return grace;
        }
        self.stop_grace
    }

    /// 列出近期持久化克隆操作记录（最新在前）。
    pub fn list_operations(&self, limit: usize) -> Result<Vec<CloneOperationView>, String> {
        let rows = CoreStore::lock(&self.store)?
            .list_clone_operations(limit)
            .map_err(|e| format!("读取克隆记录失败：{e}"))?;
        Ok(rows.into_iter().map(|row| row.view()).collect())
    }

    /// 读取单条持久化克隆记录。
    pub fn operation(&self, id: &str) -> Result<Option<CloneOperationView>, String> {
        let row = CoreStore::lock(&self.store)?
            .clone_operation(id)
            .map_err(|e| format!("读取克隆记录失败：{e}"))?;
        Ok(row.map(|r| r.view()))
    }

    /// 启动崩溃恢复：核对所有上次进程未收束（`ended_at IS NULL`）的 `clone_operation`，
    /// 逐项标为 `unknown` 并如实披露暂存目录是否仍在磁盘（绝不自动盲删）。
    pub fn reconcile_unfinished(&self) -> Result<Vec<CloneOperationView>, String> {
        let unfinished = CoreStore::lock(&self.store)?
            .unfinished_clone_operations()
            .map_err(|e| format!("读取未收束克隆记录失败：{e}"))?;
        if unfinished.is_empty() {
            return Ok(Vec::new());
        }
        let now = now_millis();
        let mut reconciled = Vec::with_capacity(unfinished.len());
        for op in unfinished {
            let (staging_retained, detail) = inspect_unfinished_on_disk(&op);
            let mut store = CoreStore::lock(&self.store)?;
            let updated = store
                .reconcile_clone_unknown(&op.id, staging_retained, now, &detail)
                .map_err(|e| format!("更新未收束克隆记录 {} 失败：{e}", op.id))?;
            if updated
                && let Some(row) = store
                    .clone_operation(&op.id)
                    .map_err(|e| format!("回读未收束克隆记录 {} 失败：{e}", op.id))?
            {
                reconciled.push(row.view());
            }
        }
        Ok(reconciled)
    }

    /// 发起一次系统 `git clone`：先完成全部边界校验，再在父目录创建独占暂存目录并提交 Phase 1 意图，
    /// 随后异步派生独立进程组执行 `git -c ... clone` 并流式推送脱敏进度。
    pub async fn start(self: &Arc<Self>, request: CloneRequest) -> StartCloneOutcome {
        let admission = match self.lifecycle.enter() {
            Ok(admission) => admission,
            Err(detail) => {
                return StartCloneOutcome::Refused {
                    reason: CloneRefusal::ShuttingDown { detail },
                };
            }
        };

        let git_program = match self.resolve_git_program() {
            Ok(program) => program,
            Err(detail) => {
                return StartCloneOutcome::Refused {
                    reason: CloneRefusal::GitUnavailable { detail },
                };
            }
        };

        let validated_url =
            match validate::validate_clone_url(&request.url, self.workbench.protected()) {
                Ok(url) => url,
                Err(reason) => return StartCloneOutcome::Refused { reason },
            };
        let folder_name = match validate::validate_folder_name(&request.folder_name) {
            Ok(name) => name,
            Err(reason) => return StartCloneOutcome::Refused { reason },
        };

        let parent_input = PathBuf::from(&request.parent_dir);
        let protected = self.workbench.protected_arc().clone();
        let store = self.store.clone();
        let placement = request.placement.clone();
        let folder_for_check = folder_name.clone();
        let precheck = tokio::task::spawn_blocking(move || {
            precheck_paths_and_project(
                &parent_input,
                &folder_for_check,
                &placement,
                &protected,
                &store,
            )
        })
        .await
        .expect("克隆预检任务不会 panic");

        let (parent_root, target_path, preexisting_target_identity) = match precheck {
            Ok(ok) => ok,
            Err(reason) => return StartCloneOutcome::Refused { reason },
        };

        let id = uuid::Uuid::now_v7().to_string();
        let (cancel_tx, cancel_rx) = oneshot::channel();
        let live_entry = Arc::new(LiveClone::new(target_path.clone(), cancel_tx));

        // 在生命周期门禁内预占最终目标路径，防并发克隆撞向同一目录或与退出竞态。
        let admitted = admission.commit(|| {
            let mut live = unpoisoned(&self.live);
            if live.values().any(|item| item.target_path == target_path) {
                return Err(format!(
                    "目标目录 {} 已有进行中的克隆任务",
                    target_path.display()
                ));
            }
            live.insert(id.clone(), live_entry.clone());
            Ok(())
        });
        if let Err(detail) = admitted {
            let reason = if detail.contains("已有进行中的克隆任务") {
                CloneRefusal::TargetAlreadyInFlight {
                    path: target_path.display().to_string(),
                }
            } else {
                CloneRefusal::ShuttingDown { detail }
            };
            return StartCloneOutcome::Refused { reason };
        }

        #[cfg(test)]
        {
            let hook = unpoisoned(&self.test_hooks).before_phase1.clone();
            if let Some(hook) = hook {
                hook(&id);
            }
        }

        // Phase 1：创建独占暂存目录并提交 `clone_operation` 意图记录（先于子进程派生）。
        let parent_path = PathBuf::from(parent_root.path());
        let parent_identity = parent_root.identity();
        let redacted_url = self.known_secrets.redactor().redact(&validated_url.raw);
        let phase1 = {
            let id = id.clone();
            let redacted_url = redacted_url.clone();
            let parent_path = parent_path.clone();
            let folder_name = folder_name.clone();
            let target_path = target_path.clone();
            let placement = request.placement.clone();
            let store = self.store.clone();
            tokio::task::spawn_blocking(move || {
                create_staging_and_commit_intent(
                    &store,
                    &id,
                    &redacted_url,
                    &parent_path,
                    parent_identity,
                    &folder_name,
                    &target_path,
                    &placement,
                )
            })
            .await
            .expect("克隆意图提交任务不会 panic")
        };

        let (staging_path, staging_identity, stored_op) = match phase1 {
            Ok(committed) => committed,
            Err(reason) => {
                unpoisoned(&self.live).remove(&id);
                live_entry.complete(None);
                return StartCloneOutcome::Refused { reason };
            }
        };

        let initial_view = stored_op.view();
        let prepared = PreparedClone {
            id: id.clone(),
            git_program,
            raw_url: validated_url.raw,
            parent_path,
            parent_identity,
            staging_path,
            staging_identity,
            target_path,
            preexisting_target_identity,
            placement: request.placement,
            operation: stored_op,
        };

        let service = self.clone();
        let live_for_task = live_entry.clone();
        let guard = LiveCompletionGuard {
            id: id.clone(),
            service: service.clone(),
            live: live_for_task.clone(),
            fallback: Some(initial_view.clone()),
        };
        tokio::spawn(async move {
            let result = service.run_clone(prepared, live_for_task, cancel_rx).await;
            guard.finish(result);
        });

        StartCloneOutcome::Started {
            operation: Box::new(initial_view),
        }
    }

    /// 取消在途克隆：向独立进程组发 `SIGTERM`（宽限后 `SIGKILL`），等待整个进程组确认收束并按身份校验清理暂存目录。
    /// 若取消与成功交错且发布已开始或已完成，如实返回 `AlreadyFinished`，绝不删除已发布仓库。
    pub async fn cancel(&self, operation_id: &str) -> CancelCloneOutcome {
        let live = unpoisoned(&self.live).get(operation_id).cloned();
        if let Some(live) = live {
            let completion = live.request_cancel(CancelReason::User);
            if let Some(final_op) = completion.await {
                return if final_op.status == CloneStatus::Cancelled {
                    CancelCloneOutcome::Cancelled {
                        operation: Box::new(final_op),
                    }
                } else {
                    CancelCloneOutcome::AlreadyFinished {
                        operation: Box::new(final_op),
                    }
                };
            }
        }
        match self.operation(operation_id) {
            Ok(Some(op)) => CancelCloneOutcome::AlreadyFinished {
                operation: Box::new(op),
            },
            Ok(None) | Err(_) => CancelCloneOutcome::NotFound,
        }
    }

    /// 仅重试发布后登记（绝不重新克隆、绝不删除已克隆完成的磁盘目录）。
    /// 支持沿用原落位模式（例如用户先恢复已归档项目后重试加入），也支持显式改选 `NewProject` 或另一活动项目。
    pub async fn retry_registration(
        &self,
        operation_id: &str,
        placement_override: Option<ClonePlacement>,
    ) -> RetryCloneRegistrationOutcome {
        // 串行化同一 `operation_id` 的并发重试，避免双并发撞入 Workbench 发出自相矛盾的状态事件。
        {
            let mut retrying = unpoisoned(&self.retrying);
            if !retrying.insert(operation_id.to_owned()) {
                return RetryCloneRegistrationOutcome::NotEligible {
                    detail: "该克隆操作已有正在进行的重试登记，请勿重复提交".into(),
                };
            }
        }
        let _retry_guard = RetryGuard {
            set: &self.retrying,
            id: operation_id.to_owned(),
        };

        let op = match CoreStore::lock(&self.store).and_then(|s| {
            s.clone_operation(operation_id)
                .map_err(|e| format!("读取克隆记录失败：{e}"))
        }) {
            Ok(Some(op)) => op,
            Ok(None) => return RetryCloneRegistrationOutcome::NotFound,
            Err(detail) => return RetryCloneRegistrationOutcome::NotEligible { detail },
        };

        if op.status != CloneStatus::Published {
            return RetryCloneRegistrationOutcome::NotEligible {
                detail: format!(
                    "只有已完成克隆发布但尚未登记的记录才可重试登记（当前状态：{:?}）",
                    op.status
                ),
            };
        }

        // 若该克隆仍在初始登记进行中，拒绝并发重试。
        if unpoisoned(&self.live).contains_key(operation_id) {
            return RetryCloneRegistrationOutcome::NotEligible {
                detail: "该克隆操作仍在处理中，请稍候再试".into(),
            };
        }

        #[cfg(test)]
        {
            let hook = unpoisoned(&self.test_hooks).on_retry_entered.clone();
            if let Some(hook) = hook {
                hook(operation_id);
            }
        }

        let target_path = PathBuf::from(&op.target_path);
        let expected_identity = op.target_identity;
        let verify = tokio::task::spawn_blocking(move || {
            verify_published_target_for_retry(&target_path, expected_identity)
        })
        .await
        .expect("校验已发布目录的任务不会 panic");

        if let Err(detail) = verify {
            let now = now_millis();
            let _ = self.record_registration_failure(&op.id, now, &detail);
            let updated = self
                .operation(&op.id)
                .ok()
                .flatten()
                .unwrap_or_else(|| op.view());
            let registration = CloneRegistration::Failed {
                detail: detail.clone(),
            };
            return RetryCloneRegistrationOutcome::Failed {
                operation: Box::new(updated),
                registration,
                detail,
            };
        }

        let placement = placement_override.unwrap_or_else(|| op.placement.clone());
        let (registered, registration, detail) = self
            .register_published_target(&placement, Path::new(&op.target_path))
            .await;
        let now = now_millis();
        match registered {
            Some((project_id, workspace_id)) => {
                if let Err(store_err) = CoreStore::lock(&self.store).and_then(|mut s| {
                    s.mark_clone_registered(
                        &op.id,
                        &placement,
                        &project_id,
                        &workspace_id,
                        now,
                        None,
                    )
                    .map_err(|e| format!("保存克隆登记结果失败：{e}"))
                }) {
                    let detail = format!("工作目录已登记，但更新克隆记录失败：{store_err}");
                    let view = self
                        .operation(&op.id)
                        .ok()
                        .flatten()
                        .unwrap_or_else(|| op.view());
                    return RetryCloneRegistrationOutcome::Failed {
                        operation: Box::new(view),
                        registration,
                        detail,
                    };
                }
                let view = self
                    .operation(&op.id)
                    .ok()
                    .flatten()
                    .unwrap_or_else(|| op.view());
                self.emit_progress(CloneProgressEvent {
                    operation_id: op.id.clone(),
                    status: CloneStatus::Registered,
                    chunk: None,
                    operation: Some(view.clone()),
                    registration: Some(registration.clone()),
                });
                RetryCloneRegistrationOutcome::Registered {
                    operation: Box::new(view),
                    registration,
                }
            }
            None => {
                let err_detail =
                    detail.unwrap_or_else(|| "登记工作目录失败，已克隆仓库仍保留在磁盘".into());
                let _ = self.record_registration_failure(&op.id, now, &err_detail);
                let view = self
                    .operation(&op.id)
                    .ok()
                    .flatten()
                    .unwrap_or_else(|| op.view());
                self.emit_progress(CloneProgressEvent {
                    operation_id: op.id.clone(),
                    status: view.status,
                    chunk: None,
                    operation: Some(view.clone()),
                    registration: Some(registration.clone()),
                });
                RetryCloneRegistrationOutcome::Failed {
                    operation: Box::new(view),
                    registration,
                    detail: err_detail,
                }
            }
        }
    }

    /// 应用退出时监督终止所有在途克隆进程组并等待收束（票 159）。
    pub(crate) async fn shutdown(&self) -> Vec<String> {
        let pending: Vec<Shared<BoxFuture<'static, Option<CloneOperationView>>>> = {
            let live = unpoisoned(&self.live);
            live.values()
                .map(|entry| entry.request_cancel(CancelReason::Shutdown))
                .collect()
        };
        let results = join_all(pending).await;
        results
            .into_iter()
            .flatten()
            .filter_map(|op| {
                if op.staging_retained {
                    Some(format!(
                        "克隆 {} 退出收束后暂存目录仍保留：{}",
                        op.id,
                        op.detail.unwrap_or(op.staging_dir)
                    ))
                } else {
                    None
                }
            })
            .collect()
    }

    /// 测试辅助：等待指定操作到达终态并返回最终持久视图。
    #[cfg(test)]
    pub(crate) async fn wait_for_test(&self, operation_id: &str) -> Option<CloneOperationView> {
        let completion = unpoisoned(&self.live)
            .get(operation_id)
            .map(|entry| entry.completion.clone());
        if let Some(completion) = completion {
            completion.await
        } else {
            self.operation(operation_id).ok().flatten()
        }
    }

    async fn run_clone(
        self: Arc<Self>,
        prepared: PreparedClone,
        live: Arc<LiveClone>,
        cancel_rx: oneshot::Receiver<CancelReason>,
    ) -> CloneOperationView {
        if let Some(reason) = live.cancel_reason() {
            return self
                .finish_after_cancel_or_error(
                    &prepared,
                    CloneStatus::Cancelled,
                    reason.pre_spawn_message(),
                    true,
                )
                .await;
        }

        // 构造宿主用户身份下的 `git -c ... clone` 命令：
        // - 全部 `-c` 护栏位于 `clone` 之前，绝不持久化到目标 `.git/config`；
        // - 清除全部继承的 `GIT_*` 路由/配置/hook/SSH 变量后再显式设置非交互提示屏蔽；
        // - 保留 `HOME`、系统凭证助手与 `SSH_AUTH_SOCK`。
        let mut cmd = tokio::process::Command::new(&prepared.git_program);
        cmd.current_dir(&prepared.parent_path)
            .args(validate::build_git_clone_args(
                &prepared.raw_url,
                &prepared.staging_path,
            ))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        for (key, _) in std::env::vars_os() {
            if key.to_string_lossy().starts_with("GIT_") {
                cmd.env_remove(key);
            }
        }
        cmd.env("HOME", &self.home)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_ASKPASS", "/usr/bin/false")
            .env("SSH_ASKPASS", "/usr/bin/false");
        let platform = durio_platform::current();
        platform.own_process_group(&mut cmd);

        let mut child = match cmd.spawn() {
            Ok(child) => child,
            Err(err) => {
                let msg = format!("无法启动系统 git 进程：{err}");
                return self
                    .finish_after_cancel_or_error(&prepared, CloneStatus::Failed, &msg, true)
                    .await;
            }
        };

        let Some(leader) = child.id() else {
            let msg = "系统 git 进程启动后未取得进程号".to_owned();
            return self
                .finish_after_cancel_or_error(&prepared, CloneStatus::Failed, &msg, true)
                .await;
        };

        // 阶段推进至 `cloning`；核心库持久化失败时立即终止并等待进程组收束，不放任失控子进程。
        if let Err(err) = CoreStore::lock(&self.store).and_then(|mut s| {
            s.mark_clone_cloning(&prepared.id)
                .map_err(|e| format!("更新克隆状态失败：{e}"))
        }) {
            let reaped = self
                .collect_and_reap(&mut child, leader, self.effective_stop_grace())
                .await;
            let msg = format!("记录克隆开始状态失败，已中止：{err}");
            return self
                .finish_after_cancel_or_error(
                    &prepared,
                    CloneStatus::Failed,
                    &msg,
                    reaped.confirmed,
                )
                .await;
        }
        if let Ok(Some(view)) = self.operation(&prepared.id) {
            self.emit_progress(CloneProgressEvent {
                operation_id: prepared.id.clone(),
                status: CloneStatus::Cloning,
                chunk: None,
                operation: Some(view),
                registration: None,
            });
        }

        // 启动流式跨块脱敏 stderr 读取任务。
        let stderr = child.stderr.take().expect("stderr 已设为 piped");
        let stderr_task = tokio::spawn(stream_redacted_stderr(
            stderr,
            self.known_secrets.redactor().stream(),
            prepared.id.clone(),
            self.notify.clone(),
        ));

        // 等待组长退出（仅观察不回收）、用户／退出取消或整体超时。
        enum WaitReason {
            Exited,
            Cancelled(CancelReason),
            TimedOut,
        }
        let timeout = self.effective_timeout();
        let wait_reason = tokio::select! {
            _ = observe_child_exit(&platform, leader) => WaitReason::Exited,
            reason = cancel_rx => WaitReason::Cancelled(reason.unwrap_or(CancelReason::User)),
            _ = tokio::time::sleep(timeout) => WaitReason::TimedOut,
        };

        // 收束整个独立进程组并等待内核确认组已完全消失（`killpg(pg, 0) == ESRCH`）。
        let grace = match wait_reason {
            WaitReason::Exited => Duration::ZERO,
            WaitReason::Cancelled(_) | WaitReason::TimedOut => self.effective_stop_grace(),
        };
        let reaped = self.collect_and_reap(&mut child, leader, grace).await;

        let mut stderr_task = stderr_task;
        let stderr_tail = match tokio::time::timeout(Duration::from_secs(2), &mut stderr_task).await
        {
            Ok(Ok(tail)) => tail,
            Ok(Err(_)) => String::new(),
            Err(_) => {
                stderr_task.abort();
                String::new()
            }
        };

        #[cfg(test)]
        {
            let hook = unpoisoned(&self.test_hooks).after_reaped.clone();
            if let Some(hook) = hook {
                hook(&prepared.staging_path, &prepared.target_path);
            }
        }

        // 若进程组无法确认收束：绝不发布也绝不盲删暂存目录，如实保留并报告。
        if !reaped.confirmed {
            let status = if matches!(wait_reason, WaitReason::Cancelled(_)) {
                CloneStatus::Cancelled
            } else {
                CloneStatus::Failed
            };
            let detail = format!(
                "无法确认克隆进程组已完全收束，已保留暂存目录，未执行删除：{}",
                reaped.detail.as_deref().unwrap_or("进程组状态未明")
            );
            return self
                .finish_after_cancel_or_error(&prepared, status, &detail, false)
                .await;
        }

        match wait_reason {
            WaitReason::Cancelled(reason) => {
                let base = match reason {
                    CancelReason::User => "用户已取消克隆",
                    CancelReason::Shutdown => "应用退出，已终止并取消克隆",
                };
                return self
                    .finish_after_cancel_or_error(&prepared, CloneStatus::Cancelled, base, true)
                    .await;
            }
            WaitReason::TimedOut => {
                let base = format!("克隆超时（超过 {} 秒），已终止进程组", timeout.as_secs());
                return self
                    .finish_after_cancel_or_error(&prepared, CloneStatus::Failed, &base, true)
                    .await;
            }
            WaitReason::Exited => {}
        }

        // 核对真实退出码。
        let exit_ok = reaped.status.is_some_and(|s| s.success());
        if !exit_ok {
            let cancel_reason = live.cancel_reason();
            let status = if cancel_reason.is_some() {
                CloneStatus::Cancelled
            } else {
                CloneStatus::Failed
            };
            let code_desc = match reaped.status {
                Some(s) => match durio_platform::current().exit_cause(s) {
                    durio_platform::ExitCause::Code(c) => format!("退出码 {c}"),
                    durio_platform::ExitCause::Signal(sig) => format!("被信号 {sig} 终止"),
                },
                None => "未能取得退出状态".into(),
            };
            let trimmed_tail = stderr_tail.trim();
            let detail = if let Some(reason) = cancel_reason {
                reason.post_exit_message(&code_desc)
            } else if trimmed_tail.is_empty() {
                format!("git clone 执行失败（{code_desc}）")
            } else {
                format!("git clone 执行失败（{code_desc}）：{trimmed_tail}")
            };
            return self
                .finish_after_cancel_or_error(&prepared, status, &detail, true)
                .await;
        }

        // 退出码 0 且整个进程组已确认收束：原子竞争发布点（取消 vs 发布）。
        if !live.try_enter_publishing() {
            let reason = live.cancel_reason().unwrap_or(CancelReason::User);
            return self
                .finish_after_cancel_or_error(
                    &prepared,
                    CloneStatus::Cancelled,
                    reason.pre_publish_message(),
                    true,
                )
                .await;
        }

        #[cfg(test)]
        {
            let hook = unpoisoned(&self.test_hooks)
                .after_entering_publishing
                .clone();
            if let Some(hook) = hook {
                hook(&prepared.id);
            }
        }

        // 原子无覆盖发布（含预存在空目录身份与空性临发布复核）。
        let publish_result = {
            let parent_path = prepared.parent_path.clone();
            let parent_identity = prepared.parent_identity;
            let staging_path = prepared.staging_path.clone();
            let staging_identity = prepared.staging_identity;
            let target_path = prepared.target_path.clone();
            let preexisting_target_identity = prepared.preexisting_target_identity;
            tokio::task::spawn_blocking(move || {
                publish_verified_staging(
                    &parent_path,
                    parent_identity,
                    &staging_path,
                    staging_identity,
                    &target_path,
                    preexisting_target_identity,
                )
            })
            .await
            .expect("克隆原子发布任务不会 panic")
        };

        let published_identity = match publish_result {
            Ok(identity) => identity,
            Err(PublishError {
                detail,
                allow_staging_cleanup,
            }) => {
                return self
                    .finish_after_cancel_or_error(
                        &prepared,
                        CloneStatus::Failed,
                        &detail,
                        allow_staging_cleanup,
                    )
                    .await;
            }
        };

        // 持久化 `published` 状态（记录目标目录身份；此时仓库已完好落盘，此后任何错误绝不删除它）。
        if let Err(err) = CoreStore::lock(&self.store).and_then(|mut s| {
            s.mark_clone_published(&prepared.id, published_identity, None, None)
                .map_err(|e| format!("保存克隆发布状态失败：{e}"))
        }) {
            let mut view = prepared.operation.view();
            view.status = CloneStatus::Published;
            view.detail = Some(format!(
                "仓库已克隆至 {}，但核心库更新发布状态失败：{err}",
                prepared.target_path.display()
            ));
            self.emit_progress(CloneProgressEvent {
                operation_id: prepared.id.clone(),
                status: CloneStatus::Published,
                chunk: None,
                operation: Some(view.clone()),
                registration: None,
            });
            return view;
        }
        if let Ok(Some(view)) = self.operation(&prepared.id) {
            self.emit_progress(CloneProgressEvent {
                operation_id: prepared.id.clone(),
                status: CloneStatus::Published,
                chunk: None,
                operation: Some(view),
                registration: None,
            });
        }

        #[cfg(test)]
        {
            let hook = unpoisoned(&self.test_hooks).before_registration.clone();
            if let Some(hook) = hook {
                hook(&prepared.target_path);
            }
        }

        // 解耦登记阶段：调用 `Workbench::open` 或 `Workbench::add_workspace`；失败绝不删除已克隆目录。
        let (registered, registration, reg_detail) = self
            .register_published_target(&prepared.placement, &prepared.target_path)
            .await;
        let now = now_millis();
        match registered {
            Some((project_id, workspace_id)) => {
                if let Err(err) = CoreStore::lock(&self.store).and_then(|mut s| {
                    s.mark_clone_registered(
                        &prepared.id,
                        &prepared.placement,
                        &project_id,
                        &workspace_id,
                        now,
                        None,
                    )
                    .map_err(|e| format!("保存克隆登记结果失败：{e}"))
                }) {
                    let msg = format!(
                        "仓库已克隆至 {} 且工作目录已登记，但更新克隆记录失败：{err}",
                        prepared.target_path.display()
                    );
                    let _ = self.record_registration_failure(&prepared.id, now, &msg);
                }
                let view = self
                    .operation(&prepared.id)
                    .ok()
                    .flatten()
                    .unwrap_or_else(|| prepared.operation.view());
                self.emit_progress(CloneProgressEvent {
                    operation_id: prepared.id.clone(),
                    status: view.status,
                    chunk: None,
                    operation: Some(view.clone()),
                    registration: Some(registration),
                });
                view
            }
            None => {
                let err_detail = reg_detail.unwrap_or_else(|| {
                    format!(
                        "仓库已克隆完成并保留在 {}，但登记工作目录失败，请重试登记",
                        prepared.target_path.display()
                    )
                });
                let _ = self.record_registration_failure(&prepared.id, now, &err_detail);
                let view = self
                    .operation(&prepared.id)
                    .ok()
                    .flatten()
                    .unwrap_or_else(|| {
                        let mut v = prepared.operation.view();
                        v.status = CloneStatus::Published;
                        v.ended_at = Some(now);
                        v.detail = Some(err_detail);
                        v
                    });
                self.emit_progress(CloneProgressEvent {
                    operation_id: prepared.id.clone(),
                    status: CloneStatus::Published,
                    chunk: None,
                    operation: Some(view.clone()),
                    registration: Some(registration),
                });
                view
            }
        }
    }

    async fn collect_and_reap(
        &self,
        child: &mut tokio::process::Child,
        leader: u32,
        grace: Duration,
    ) -> ReapOutcome {
        let platform = durio_platform::current();
        let plan = StopPlan {
            grace,
            kill_wait: self.kill_wait,
        };
        let stopped = stop_group(&platform, leader, Leader::Owned, plan).await;
        let stopped =
            confirm_owned_group_after_exit(&platform, leader, stopped, self.kill_wait).await;

        #[cfg(test)]
        let forced_unconfirmed = unpoisoned(&self.test_hooks).force_unconfirmed_reap;
        #[cfg(not(test))]
        let forced_unconfirmed = false;

        match stopped {
            GroupStop::Collected { .. } => {
                let status = child.wait().await.ok();
                if forced_unconfirmed {
                    return ReapOutcome {
                        confirmed: false,
                        status,
                        detail: Some("测试注入：进程组收束未确认".into()),
                    };
                }
                // 组长回收后再经 macOS `killpg(pg, 0)` 确认 `ESRCH`（只有 `Ok(false)` 证明进程组已消失）。
                let deadline = tokio::time::Instant::now() + REAP_CONFIRM_WAIT;
                loop {
                    match platform.process_group_alive(leader) {
                        Ok(false) => {
                            return ReapOutcome {
                                confirmed: true,
                                status,
                                detail: None,
                            };
                        }
                        Ok(true) if tokio::time::Instant::now() < deadline => {
                            tokio::time::sleep(REAP_CONFIRM_POLL).await;
                        }
                        Ok(true) => {
                            return ReapOutcome {
                                confirmed: false,
                                status,
                                detail: Some(format!("进程组 {leader} 在回收组长后仍有残留成员")),
                            };
                        }
                        Err(err) if tokio::time::Instant::now() < deadline => {
                            let _ = err;
                            tokio::time::sleep(REAP_CONFIRM_POLL).await;
                        }
                        Err(err) => {
                            return ReapOutcome {
                                confirmed: false,
                                status,
                                detail: Some(format!(
                                    "killpg({leader}, 0) 探测未能确认进程组消失：{err}"
                                )),
                            };
                        }
                    }
                }
            }
            GroupStop::Lingering(pids) => {
                let status = child.try_wait().ok().flatten();
                ReapOutcome {
                    confirmed: false,
                    status,
                    detail: Some(format!("强制终止后仍有进程组残留成员：{pids:?}")),
                }
            }
            GroupStop::Unconfirmed { detail, .. } => {
                let status = child.try_wait().ok().flatten();
                ReapOutcome {
                    confirmed: false,
                    status,
                    detail: Some(detail),
                }
            }
        }
    }

    async fn finish_after_cancel_or_error(
        &self,
        prepared: &PreparedClone,
        status: CloneStatus,
        base_detail: &str,
        allow_staging_cleanup: bool,
    ) -> CloneOperationView {
        let cleanup = if allow_staging_cleanup {
            let parent_path = prepared.parent_path.clone();
            let parent_identity = prepared.parent_identity;
            let staging_path = prepared.staging_path.clone();
            let staging_identity = prepared.staging_identity;
            tokio::task::spawn_blocking(move || {
                cleanup_verified_staging(
                    &parent_path,
                    parent_identity,
                    &staging_path,
                    staging_identity,
                )
            })
            .await
            .expect("暂存目录清理任务不会 panic")
        } else {
            let still_exists = prepared.staging_path.symlink_metadata().is_ok();
            StagingCleanup {
                staging_retained: still_exists,
                note: None,
            }
        };

        let detail = match cleanup.note {
            Some(note) => format!("{base_detail}；{note}"),
            None => base_detail.to_owned(),
        };
        let now = now_millis();
        let _ = CoreStore::lock(&self.store).and_then(|mut s| {
            s.finish_clone_terminal(
                &prepared.id,
                status,
                cleanup.staging_retained,
                now,
                Some(&detail),
            )
            .map_err(|e| format!("保存克隆终态失败：{e}"))
        });
        let view = self
            .operation(&prepared.id)
            .ok()
            .flatten()
            .unwrap_or_else(|| {
                let mut v = prepared.operation.view();
                v.status = status;
                v.staging_retained = cleanup.staging_retained;
                v.ended_at = Some(now);
                v.detail = Some(detail);
                v
            });
        self.emit_progress(CloneProgressEvent {
            operation_id: prepared.id.clone(),
            status: view.status,
            chunk: None,
            operation: Some(view.clone()),
            registration: None,
        });
        view
    }

    async fn register_published_target(
        &self,
        placement: &ClonePlacement,
        target_path: &Path,
    ) -> (Option<(String, String)>, CloneRegistration, Option<String>) {
        let target = target_path.to_path_buf();
        match placement {
            ClonePlacement::NewProject => {
                let outcome = self.workbench.open(async move { Ok(Some(target)) }).await;
                match &outcome {
                    OpenWorkspace::Opened { view, project, .. } => (
                        Some((project.id.clone(), view.workspace.id.clone())),
                        CloneRegistration::OpenedProject {
                            outcome: Box::new(outcome),
                        },
                        None,
                    ),
                    OpenWorkspace::NotOpened { reason, .. } => {
                        let detail = format!(
                            "仓库已克隆完成并保留在 {}，但打开为新项目失败：{}",
                            target_path.display(),
                            not_opened_detail(reason)
                        );
                        (
                            None,
                            CloneRegistration::OpenedProject {
                                outcome: Box::new(outcome),
                            },
                            Some(detail),
                        )
                    }
                    OpenWorkspace::Cancelled => (
                        None,
                        CloneRegistration::OpenedProject {
                            outcome: Box::new(outcome),
                        },
                        Some(format!(
                            "仓库已克隆完成并保留在 {}，但打开新项目被取消",
                            target_path.display()
                        )),
                    ),
                }
            }
            ClonePlacement::AddToProject { project_id } => {
                let outcome = self
                    .workbench
                    .add_workspace(project_id, async move { Ok(Some(target)) })
                    .await;
                match &outcome {
                    AddWorkspace::Added { view, project, .. }
                    | AddWorkspace::AlreadyInProject { view, project, .. } => (
                        Some((project.project.id.clone(), view.workspace.id.clone())),
                        CloneRegistration::AddedWorkspace {
                            outcome: Box::new(outcome),
                        },
                        None,
                    ),
                    AddWorkspace::BelongsToOtherProject {
                        owner_project,
                        notice,
                        ..
                    } => {
                        let detail = format!(
                            "仓库已克隆完成并保留在 {}，但加入项目失败：{notice}（归属项目：{}）",
                            target_path.display(),
                            owner_project.name
                        );
                        (
                            None,
                            CloneRegistration::AddedWorkspace {
                                outcome: Box::new(outcome),
                            },
                            Some(detail),
                        )
                    }
                    AddWorkspace::NotAdded { reason, .. } => {
                        let detail = format!(
                            "仓库已克隆完成并保留在 {}，但加入项目失败：{}",
                            target_path.display(),
                            add_workspace_refusal_detail(reason)
                        );
                        (
                            None,
                            CloneRegistration::AddedWorkspace {
                                outcome: Box::new(outcome),
                            },
                            Some(detail),
                        )
                    }
                    AddWorkspace::Cancelled => (
                        None,
                        CloneRegistration::AddedWorkspace {
                            outcome: Box::new(outcome),
                        },
                        Some(format!(
                            "仓库已克隆完成并保留在 {}，但加入项目被取消",
                            target_path.display()
                        )),
                    ),
                }
            }
        }
    }

    fn record_registration_failure(&self, id: &str, now: i64, detail: &str) -> Result<(), String> {
        CoreStore::lock(&self.store)?
            .record_clone_registration_failure(id, now, detail)
            .map_err(|e| format!("保存克隆登记失败信息失败：{e}"))
    }

    fn emit_progress(&self, event: CloneProgressEvent) {
        (self.notify)(UiEvent::CloneProgress(Box::new(event)));
    }
}

struct ReapOutcome {
    confirmed: bool,
    status: Option<std::process::ExitStatus>,
    detail: Option<String>,
}

struct StagingCleanup {
    staging_retained: bool,
    note: Option<String>,
}

struct PublishError {
    detail: String,
    allow_staging_cleanup: bool,
}

fn precheck_paths_and_project(
    parent_input: &Path,
    folder_name: &str,
    placement: &ClonePlacement,
    protected: &crate::workspace::ProtectedDirs,
    store: &Mutex<CoreStore>,
) -> Result<
    (
        crate::workspace::WorkspaceRoot,
        PathBuf,
        Option<DirectoryIdentity>,
    ),
    CloneRefusal,
> {
    let parent_root = crate::workspace::check(parent_input, protected).map_err(|refused| {
        CloneRefusal::InvalidParentDir {
            reason: refused.reason,
        }
    })?;

    let parent_real = Path::new(parent_root.path());
    let target_path = parent_real.join(folder_name);

    if let Some(reason) = protected.refusal(&target_path) {
        return Err(CloneRefusal::ProtectedTargetPath { reason });
    }

    let preexisting_target_identity = match std::fs::symlink_metadata(&target_path) {
        Err(err) if err.kind() == ErrorKind::NotFound => None,
        Err(err) => {
            return Err(CloneRefusal::ProtectedTargetPath {
                reason: NotOpenedReason::Directory {
                    problem: access_problem(&err).into(),
                },
            });
        }
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.is_dir() {
                return Err(CloneRefusal::TargetNotDirectory {
                    path: target_path.display().to_string(),
                });
            }
            let real_target =
                target_path
                    .canonicalize()
                    .map_err(|err| CloneRefusal::ProtectedTargetPath {
                        reason: NotOpenedReason::Directory {
                            problem: access_problem(&err).into(),
                        },
                    })?;
            if let Some(reason) = protected.refusal(&real_target) {
                return Err(CloneRefusal::ProtectedTargetPath { reason });
            }
            let identity = match durio_platform::current()
                .directory_identity(&real_target, &meta)
                .map_err(|err| CloneRefusal::ProtectedTargetPath {
                    reason: NotOpenedReason::Directory {
                        problem: access_problem(&err).into(),
                    },
                })? {
                Identified::Directory(id) => id,
                Identified::Unidentifiable { file_system } => {
                    return Err(CloneRefusal::ProtectedTargetPath {
                        reason: NotOpenedReason::UnidentifiableVolume { file_system },
                    });
                }
            };
            let is_empty = is_directory_empty(&real_target).map_err(|err| {
                CloneRefusal::ProtectedTargetPath {
                    reason: NotOpenedReason::Directory {
                        problem: access_problem(&err).into(),
                    },
                }
            })?;
            if !is_empty {
                return Err(CloneRefusal::TargetNotEmpty {
                    path: real_target.display().to_string(),
                });
            }
            Some(identity)
        }
    };

    if let ClonePlacement::AddToProject { project_id } = placement {
        let store = CoreStore::lock(store).map_err(|detail| CloneRefusal::Store { detail })?;
        match store
            .check_project_accepts_workspace(project_id)
            .map_err(|e| CloneRefusal::Store {
                detail: e.to_string(),
            })? {
            None => {}
            Some(AddWorkspaceStored::ProjectNotFound) => {
                return Err(CloneRefusal::ProjectNotFound {
                    project_id: project_id.clone(),
                });
            }
            Some(AddWorkspaceStored::ProjectArchived(project)) => {
                return Err(CloneRefusal::ProjectArchived {
                    project_id: project.id,
                    project_name: project.name,
                });
            }
            Some(_) => {}
        }
    }

    Ok((parent_root, target_path, preexisting_target_identity))
}

#[allow(clippy::too_many_arguments)]
fn create_staging_and_commit_intent(
    store: &Mutex<CoreStore>,
    id: &str,
    redacted_url: &str,
    parent_path: &Path,
    parent_identity: DirectoryIdentity,
    folder_name: &str,
    target_path: &Path,
    placement: &ClonePlacement,
) -> Result<(PathBuf, DirectoryIdentity, StoredCloneOperation), CloneRefusal> {
    verify_dir_identity(parent_path, parent_identity).map_err(|detail| CloneRefusal::Store {
        detail: format!("父目录校验失败：{detail}"),
    })?;

    let staging_name = format!("{STAGING_PREFIX}{id}{STAGING_SUFFIX}");
    let staging_path = parent_path.join(staging_name);
    std::fs::create_dir(&staging_path).map_err(|err| CloneRefusal::InvalidParentDir {
        reason: NotOpenedReason::Directory {
            problem: access_problem(&err).into(),
        },
    })?;

    let staging_identity = match std::fs::symlink_metadata(&staging_path).and_then(|meta| {
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(std::io::Error::other("新建暂存目录不是真实目录"));
        }
        durio_platform::current().directory_identity(&staging_path, &meta)
    }) {
        Ok(Identified::Directory(id)) => id,
        Ok(Identified::Unidentifiable { file_system }) => {
            let _ = std::fs::remove_dir(&staging_path);
            return Err(CloneRefusal::InvalidParentDir {
                reason: NotOpenedReason::UnidentifiableVolume { file_system },
            });
        }
        Err(err) => {
            let _ = std::fs::remove_dir(&staging_path);
            return Err(CloneRefusal::InvalidParentDir {
                reason: NotOpenedReason::Directory {
                    problem: access_problem(&err).into(),
                },
            });
        }
    };

    let committed = CoreStore::lock(store).and_then(|mut s| {
        s.begin_clone_operation(&NewCloneOperation {
            id,
            source_url: redacted_url,
            parent_path: &parent_path.display().to_string(),
            parent_identity,
            folder_name,
            staging_path: &staging_path.display().to_string(),
            staging_identity,
            target_path: &target_path.display().to_string(),
            placement,
            started_at: now_millis(),
        })
        .map_err(|e| format!("提交克隆意图失败：{e}"))
    });

    match committed {
        Ok(op) => Ok((staging_path, staging_identity, op)),
        Err(detail) => {
            // Phase 1 失败：仅删除我们刚建且身份核对一致的空暂存目录。
            let _ = cleanup_verified_staging(
                parent_path,
                parent_identity,
                &staging_path,
                staging_identity,
            );
            Err(CloneRefusal::Store { detail })
        }
    }
}

/// 原子无覆盖发布暂存目录至最终目标路径：
/// - 复核父目录与暂存目录对象身份；
/// - 目标原不存在时调用 `renamex_np(..., RENAME_EXCL)` 原子无覆盖改名；
/// - 目标原为预存在空目录时，临发布前复核其 `DirectoryIdentity` 与仍为空再 `remove_dir` + `rename_exclusive`
///   （若期间变为非空或被外部替换则拒绝覆盖并完整保留用户目录）。
fn publish_verified_staging(
    parent_path: &Path,
    parent_identity: DirectoryIdentity,
    staging_path: &Path,
    staging_identity: DirectoryIdentity,
    target_path: &Path,
    preexisting_target_identity: Option<DirectoryIdentity>,
) -> Result<DirectoryIdentity, PublishError> {
    verify_dir_identity(parent_path, parent_identity).map_err(|detail| PublishError {
        detail: format!("父目录在克隆期间发生变化，已中止发布：{detail}"),
        allow_staging_cleanup: false,
    })?;
    verify_dir_identity(staging_path, staging_identity).map_err(|detail| PublishError {
        detail: format!("暂存目录已被外部替换或移除，已中止发布并保留现场：{detail}"),
        allow_staging_cleanup: false,
    })?;

    if let Some(expected_target_id) = preexisting_target_identity {
        match std::fs::symlink_metadata(target_path) {
            Err(err) if err.kind() == ErrorKind::NotFound => {
                // 预存在空目录已被移除，仍走原子无覆盖改名。
            }
            Err(err) => {
                return Err(PublishError {
                    detail: format!(
                        "无法复核预存在目标目录 {}（{err}），已拒绝覆盖并保留原目录",
                        target_path.display()
                    ),
                    allow_staging_cleanup: true,
                });
            }
            Ok(meta) => {
                if meta.file_type().is_symlink() || !meta.is_dir() {
                    return Err(PublishError {
                        detail: format!(
                            "预存在目标目录 {} 已被外部替换为非目录或符号链接，拒绝覆盖并保留原对象",
                            target_path.display()
                        ),
                        allow_staging_cleanup: true,
                    });
                }
                let current_id = durio_platform::current()
                    .directory_identity(target_path, &meta)
                    .map_err(|err| PublishError {
                        detail: format!(
                            "无法核对预存在目标目录 {} 的身份（{err}），拒绝覆盖并保留原目录",
                            target_path.display()
                        ),
                        allow_staging_cleanup: true,
                    })?;
                if current_id != Identified::Directory(expected_target_id) {
                    return Err(PublishError {
                        detail: format!(
                            "预存在目标目录 {} 已被外部替换为另一个目录，拒绝覆盖并保留原目录",
                            target_path.display()
                        ),
                        allow_staging_cleanup: true,
                    });
                }
                let empty = is_directory_empty(target_path).map_err(|err| PublishError {
                    detail: format!(
                        "无法检查目标目录 {} 是否为空（{err}），拒绝覆盖并保留原目录",
                        target_path.display()
                    ),
                    allow_staging_cleanup: true,
                })?;
                if !empty {
                    return Err(PublishError {
                        detail: format!(
                            "目标目录 {} 在克隆期间已变为非空，拒绝覆盖并保留原目录",
                            target_path.display()
                        ),
                        allow_staging_cleanup: true,
                    });
                }
                // `rmdir` 由内核原子保证目录仍为空；若并发写入了新文件会立刻报 ENOTEMPTY/EEXIST。
                std::fs::remove_dir(target_path).map_err(|err| PublishError {
                    detail: format!(
                        "目标目录 {} 无法按空目录安全替换（{err}），已拒绝覆盖并保留原目录",
                        target_path.display()
                    ),
                    allow_staging_cleanup: true,
                })?;
            }
        }
    }

    durio_platform::current()
        .rename_exclusive(staging_path, target_path)
        .map_err(|err| {
            let detail = if err.kind() == ErrorKind::AlreadyExists {
                format!(
                    "目标路径 {} 已存在，拒绝覆盖并保留原目录",
                    target_path.display()
                )
            } else {
                format!("无法将克隆结果原子发布至 {}：{err}", target_path.display())
            };
            PublishError {
                detail,
                allow_staging_cleanup: true,
            }
        })?;

    let meta = std::fs::symlink_metadata(target_path).map_err(|err| PublishError {
        detail: format!("发布后无法核对目标目录 {}：{err}", target_path.display()),
        allow_staging_cleanup: false,
    })?;
    match durio_platform::current().directory_identity(target_path, &meta) {
        Ok(Identified::Directory(id)) => Ok(id),
        _ => Ok(staging_identity),
    }
}

/// 仅在父目录身份、暂存目录身份均核对归属本次操作且无外来内容时，删除该独占暂存目录。
fn cleanup_verified_staging(
    parent_path: &Path,
    parent_identity: DirectoryIdentity,
    staging_path: &Path,
    staging_identity: DirectoryIdentity,
) -> StagingCleanup {
    if let Err(detail) = verify_dir_identity(parent_path, parent_identity) {
        return StagingCleanup {
            staging_retained: staging_path.symlink_metadata().is_ok(),
            note: Some(format!(
                "父目录身份发生变化（{detail}），已保留暂存目录，未执行删除"
            )),
        };
    }

    let meta = match std::fs::symlink_metadata(staging_path) {
        Err(err) if err.kind() == ErrorKind::NotFound => {
            return StagingCleanup {
                staging_retained: false,
                note: None,
            };
        }
        Err(err) => {
            return StagingCleanup {
                staging_retained: true,
                note: Some(format!(
                    "无法核对暂存目录 {} 状态（{err}），已保留现场未删除",
                    staging_path.display()
                )),
            };
        }
        Ok(meta) => meta,
    };

    if meta.file_type().is_symlink() {
        return StagingCleanup {
            staging_retained: true,
            note: Some(format!(
                "暂存路径 {} 已被外部替换为符号链接，已拒绝删除并保留现场",
                staging_path.display()
            )),
        };
    }
    if !meta.is_dir() {
        return StagingCleanup {
            staging_retained: true,
            note: Some(format!(
                "暂存路径 {} 已被外部替换为非目录对象，已拒绝删除并保留现场",
                staging_path.display()
            )),
        };
    }

    match durio_platform::current().directory_identity(staging_path, &meta) {
        Ok(Identified::Directory(id)) if id == staging_identity => {}
        Ok(_) => {
            return StagingCleanup {
                staging_retained: true,
                note: Some(format!(
                    "暂存目录 {} 已被外部替换（目录对象身份不符），已拒绝删除并保留现场",
                    staging_path.display()
                )),
            };
        }
        Err(err) => {
            return StagingCleanup {
                staging_retained: true,
                note: Some(format!(
                    "无法核对暂存目录 {} 身份（{err}），已拒绝删除并保留现场",
                    staging_path.display()
                )),
            };
        }
    }

    // 检查是否出现意外外来内容（不同 uid、跨卷挂载、或非空但缺少 `.git` 目录）。
    if let Err(reason) = verify_staging_contents_owned(staging_path, staging_identity) {
        return StagingCleanup {
            staging_retained: true,
            note: Some(format!(
                "暂存目录 {} 检测到异常外来内容（{reason}），已拒绝删除并保留现场",
                staging_path.display()
            )),
        };
    }

    // 放宽暂存目录内真实子目录写权限（不跟随符号链接），防止检出只读子目录阻塞清理。
    make_owned_subdirs_writable(staging_path);

    // 删除前最后一次复核身份仍一致。
    if verify_dir_identity(staging_path, staging_identity).is_err() {
        return StagingCleanup {
            staging_retained: staging_path.symlink_metadata().is_ok(),
            note: Some(format!(
                "暂存目录 {} 在删除前身份发生变化，已中止删除并保留现场",
                staging_path.display()
            )),
        };
    }

    match std::fs::remove_dir_all(staging_path) {
        Ok(()) => StagingCleanup {
            staging_retained: false,
            note: None,
        },
        Err(err) if err.kind() == ErrorKind::NotFound => StagingCleanup {
            staging_retained: false,
            note: None,
        },
        Err(err) => StagingCleanup {
            staging_retained: staging_path.symlink_metadata().is_ok(),
            note: Some(format!(
                "清理暂存目录 {} 失败（{err}），目录仍保留在磁盘",
                staging_path.display()
            )),
        },
    }
}

fn verify_staging_contents_owned(
    staging_path: &Path,
    staging_identity: DirectoryIdentity,
) -> Result<(), String> {
    let current_uid = durio_platform::current().user_id();
    let entries: Vec<std::fs::DirEntry> = std::fs::read_dir(staging_path)
        .map_err(|e| format!("无法读取暂存目录条目：{e}"))?
        .collect::<Result<_, _>>()
        .map_err(|e| format!("无法遍历暂存目录条目：{e}"))?;

    if entries.is_empty() {
        return Ok(());
    }

    let git_dir = staging_path.join(".git");
    let has_real_git_dir = std::fs::symlink_metadata(&git_dir)
        .is_ok_and(|meta| !meta.file_type().is_symlink() && meta.is_dir());
    if !has_real_git_dir {
        return Err("目录非空但缺少 `.git` 目录，可能包含非本次克隆写入的外来文件".into());
    }

    let mut stack = vec![staging_path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let iter = std::fs::read_dir(&dir)
            .map_err(|e| format!("无法读取子目录 {}：{e}", dir.display()))?;
        for entry in iter {
            let entry = entry.map_err(|e| format!("读取条目失败：{e}"))?;
            let path = entry.path();
            let meta = std::fs::symlink_metadata(&path)
                .map_err(|e| format!("读取 {} 元数据失败：{e}", path.display()))?;
            if meta.uid() != current_uid {
                return Err(format!(
                    "发现其他用户（uid={}）拥有的条目 {}",
                    meta.uid(),
                    path.display()
                ));
            }
            if !meta.file_type().is_symlink() && meta.is_dir() {
                match durio_platform::current().directory_identity(&path, &meta) {
                    Ok(Identified::Directory(sub_id))
                        if sub_id.volume == staging_identity.volume =>
                    {
                        stack.push(path);
                    }
                    Ok(_) => {
                        return Err(format!(
                            "子目录 {} 跨越到其他卷或无法识别卷，疑似外部挂载",
                            path.display()
                        ));
                    }
                    Err(e) => {
                        return Err(format!("无法核对子目录 {} 身份：{e}", path.display()));
                    }
                }
            }
        }
    }
    Ok(())
}

fn make_owned_subdirs_writable(root: &Path) {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if let Ok(meta) = std::fs::symlink_metadata(&dir)
            && !meta.file_type().is_symlink()
            && meta.is_dir()
        {
            let mode = meta.permissions().mode();
            if mode & 0o700 != 0o700 {
                let _ =
                    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode | 0o700));
            }
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if let Ok(m) = std::fs::symlink_metadata(&path)
                        && !m.file_type().is_symlink()
                        && m.is_dir()
                    {
                        stack.push(path);
                    }
                }
            }
        }
    }
}

fn verify_dir_identity(path: &Path, expected: DirectoryIdentity) -> Result<(), String> {
    let meta =
        std::fs::symlink_metadata(path).map_err(|e| format!("无法访问 {}：{e}", path.display()))?;
    if meta.file_type().is_symlink() {
        return Err(format!("{} 已被替换为符号链接", path.display()));
    }
    if !meta.is_dir() {
        return Err(format!("{} 不是目录", path.display()));
    }
    match durio_platform::current()
        .directory_identity(path, &meta)
        .map_err(|e| format!("无法识别 {} 身份：{e}", path.display()))?
    {
        Identified::Directory(id) if id == expected => Ok(()),
        Identified::Directory(_) => Err(format!("{} 的目录对象身份已变化", path.display())),
        Identified::Unidentifiable { file_system } => Err(format!(
            "{} 所在卷（{file_system}）无法识别身份",
            path.display()
        )),
    }
}

fn verify_published_target_for_retry(
    target_path: &Path,
    expected_identity: Option<DirectoryIdentity>,
) -> Result<(), String> {
    let Some(expected) = expected_identity else {
        return Err(format!(
            "缺少发布目录 {} 的身份记录，无法安全重试登记",
            target_path.display()
        ));
    };
    verify_dir_identity(target_path, expected).map_err(|detail| {
        format!(
            "已克隆目录 {} 已不在原位或被替换，无法重试登记（{detail}）",
            target_path.display()
        )
    })
}

fn is_directory_empty(dir: &Path) -> std::io::Result<bool> {
    let mut entries = std::fs::read_dir(dir)?;
    match entries.next() {
        None => Ok(true),
        Some(Ok(_)) => Ok(false),
        Some(Err(err)) => Err(err),
    }
}

/// 崩溃重启时只读检查磁盘暂存目录状态，绝不自动删除。
fn inspect_unfinished_on_disk(op: &StoredCloneOperation) -> (bool, String) {
    let staging = Path::new(&op.staging_path);
    let staging_status = match std::fs::symlink_metadata(staging) {
        Err(err) if err.kind() == ErrorKind::NotFound => (
            false,
            format!("独占暂存目录已不存在（{}）", op.staging_path),
        ),
        Err(err) => (
            true,
            format!(
                "无法核对独占暂存目录 {}（{err}，未自动删除）",
                op.staging_path
            ),
        ),
        Ok(meta) => {
            let same_identity = !meta.file_type().is_symlink()
                && meta.is_dir()
                && durio_platform::current()
                    .directory_identity(staging, &meta)
                    .is_ok_and(|id| id == Identified::Directory(op.staging_identity));
            if same_identity {
                (
                    true,
                    format!("独占暂存目录仍留在磁盘，未自动删除：{}", op.staging_path),
                )
            } else {
                (
                    true,
                    format!(
                        "原暂存路径仍存在但对象身份已变化，未自动删除：{}",
                        op.staging_path
                    ),
                )
            }
        }
    };
    let target_note = if op.status == CloneStatus::Published && Path::new(&op.target_path).exists()
    {
        format!("；目标目录 {} 已存在", op.target_path)
    } else {
        String::new()
    };
    (
        staging_status.0,
        format!(
            "上次运行异常中止，克隆结局未知；{}{target_note}",
            staging_status.1
        ),
    )
}

/// 持续读取 git stderr，经 `StreamRedactor` 在跨块边界对已知秘密脱敏并保证 UTF-8 字符不被切断，
/// 同时推送流式进度事件并保留有界脱敏尾部用于失败诊断。
async fn stream_redacted_stderr(
    mut stderr: tokio::process::ChildStderr,
    mut redactor: StreamRedactor,
    operation_id: String,
    notify: Notify,
) -> String {
    let mut buf = [0u8; 2048];
    let mut utf8_pending = Vec::new();
    let mut tail = String::new();
    loop {
        match stderr.read(&mut buf).await {
            Ok(0) => break,
            Ok(n) => {
                let redacted = redactor.push(&buf[..n]);
                let text = drain_valid_utf8(&mut utf8_pending, &redacted, false);
                if !text.is_empty() {
                    append_bounded_tail(&mut tail, &text);
                    notify(UiEvent::CloneProgress(Box::new(CloneProgressEvent {
                        operation_id: operation_id.clone(),
                        status: CloneStatus::Cloning,
                        chunk: Some(text),
                        operation: None,
                        registration: None,
                    })));
                }
            }
            Err(_) => break,
        }
    }
    let remaining = redactor.finish();
    let text = drain_valid_utf8(&mut utf8_pending, &remaining, true);
    if !text.is_empty() {
        append_bounded_tail(&mut tail, &text);
        notify(UiEvent::CloneProgress(Box::new(CloneProgressEvent {
            operation_id,
            status: CloneStatus::Cloning,
            chunk: Some(text),
            operation: None,
            registration: None,
        })));
    }
    tail
}

/// 从已脱敏字节流中提取完整 UTF-8 前缀；末尾残缺多字节序列留待下一块，`eof` 时有损冲刷。
pub(crate) fn drain_valid_utf8(pending: &mut Vec<u8>, incoming: &[u8], eof: bool) -> String {
    pending.extend_from_slice(incoming);
    if pending.is_empty() {
        return String::new();
    }
    if eof {
        let out = String::from_utf8_lossy(pending).into_owned();
        pending.clear();
        return out;
    }
    let mut out = String::new();
    loop {
        match std::str::from_utf8(pending) {
            Ok(valid) => {
                out.push_str(valid);
                pending.clear();
                break;
            }
            Err(err) => {
                let valid_up_to = err.valid_up_to();
                if valid_up_to > 0 {
                    out.push_str(
                        std::str::from_utf8(&pending[..valid_up_to]).expect("前缀为合法 UTF-8"),
                    );
                }
                match err.error_len() {
                    Some(invalid_len) => {
                        out.push('\u{FFFD}');
                        pending.drain(..valid_up_to + invalid_len);
                    }
                    None => {
                        pending.drain(..valid_up_to);
                        break;
                    }
                }
            }
        }
    }
    out
}

fn append_bounded_tail(tail: &mut String, chunk: &str) {
    tail.push_str(chunk);
    if tail.len() > MAX_STDERR_TAIL_BYTES {
        let mut cut = tail.len() - MAX_STDERR_TAIL_BYTES;
        while !tail.is_char_boundary(cut) {
            cut += 1;
        }
        tail.drain(..cut);
    }
}

fn not_opened_detail(reason: &NotOpenedReason) -> String {
    match reason {
        NotOpenedReason::RootVolume => "根卷不能作为工作目录".into(),
        NotOpenedReason::HomeDirectory => "用户主目录或上级目录不能作为工作目录".into(),
        NotOpenedReason::SystemDirectory => "系统目录不能作为工作目录".into(),
        NotOpenedReason::ControlData => "应用数据区或系统凭证库不能作为工作目录".into(),
        NotOpenedReason::UnidentifiableVolume { file_system } => {
            format!("所在卷（{file_system}）无法可靠识别目录身份")
        }
        NotOpenedReason::InvalidPath => "目录路径无效".into(),
        NotOpenedReason::Directory { problem } => format!("{problem:?}"),
        NotOpenedReason::Busy => "上一次打开文件夹尚未结束".into(),
        NotOpenedReason::Store { detail } => detail.clone(),
        NotOpenedReason::PanelFailed { detail } => detail.clone(),
    }
}

fn add_workspace_refusal_detail(reason: &AddWorkspaceRefusal) -> String {
    match reason {
        AddWorkspaceRefusal::ProjectNotFound { project_id } => {
            format!("目标项目不存在（{project_id}）")
        }
        AddWorkspaceRefusal::ProjectArchived { project } => {
            format!(
                "目标项目「{}」已归档，请先恢复该项目或改为打开为新项目后再重试登记",
                project.name
            )
        }
        AddWorkspaceRefusal::NotOpened { reason } => not_opened_detail(reason),
    }
}

/// 权限拒绝可能发生在 macOS 进程组退出收尾窗口：先限时确认自有组长已退出，再在 `REAP_CONFIRM_WAIT`
/// 内轮询只读复核 `confirm_owned_group`（等待 `git-upload-pack`/`git-index-pack` 等子进程完成退出回收）。
/// 超时仍未证实收束时保持原 `Unconfirmed` 严格失败闭合。
async fn confirm_owned_group_after_exit(
    platform: &impl Platform,
    leader: u32,
    mut stopped: GroupStop,
    kill_wait: Duration,
) -> GroupStop {
    if !matches!(
        stopped,
        GroupStop::Unconfirmed {
            kind: ErrorKind::PermissionDenied,
            ..
        }
    ) {
        return stopped;
    }
    if !matches!(
        tokio::time::timeout(kill_wait, observe_child_exit(platform, leader)).await,
        Ok(Ok(()))
    ) {
        return stopped;
    }
    let deadline = tokio::time::Instant::now() + REAP_CONFIRM_WAIT;
    loop {
        stopped = confirm_owned_group(platform, leader, stopped);
        if matches!(stopped, GroupStop::Collected { .. }) || tokio::time::Instant::now() >= deadline
        {
            return stopped;
        }
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        tokio::time::sleep(REAP_CONFIRM_POLL.min(remaining)).await;
    }
}
