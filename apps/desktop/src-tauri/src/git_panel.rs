//! 面板 Git 写入入口：意图先记下，再经真实执行监督器执行一条非交互 Git 命令。
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use durio_protocol::app::{GrantedAccess, IsolationCheck};
use durio_protocol::git::{GitChange, GitChanges, GitRepository, GitTreeStatus};
use durio_protocol::git_effects::{GitOperation, GitOperationLog};
use durio_protocol::git_panel::{
    GitBranches, GitDiscardEffect, GitDiscardPreview, GitInProgress, GitPanelAction,
    GitPanelExecution, GitPanelOutput, GitPanelPosition, GitPanelRecord, GitPanelResult,
};
use durio_protocol::supervisor::{ExecExit, ExecutionGrant};
use futures_util::FutureExt;
use futures_util::future::{BoxFuture, Shared, join_all};
use tokio::sync::mpsc;

use crate::{
    blob_store::BlobStore,
    git_read,
    shared::{now_millis, unpoisoned},
    store::{CoreStore, StoredGitPanel},
    supervisor::{Authorized, ExecOutcome, Interactive, Supervisor, SupervisorHub},
    toolchain::Toolchain,
    workspace::Workbench,
    workspace_execution,
    write_lease::{WriteCoordinator, WriteLease, WriteScope},
};

pub struct GitPanel {
    workbench: Arc<Workbench>,
    supervisors: Arc<SupervisorHub>,
    toolchain: Arc<Toolchain>,
    blobs: Arc<BlobStore>,
    writes: Arc<WriteCoordinator>,
    completion: Mutex<Vec<Completion>>,
    live: Mutex<HashMap<String, Live>>,
}

type Completion = Shared<BoxFuture<'static, Result<GitPanelRecord, String>>>;

struct Live {
    supervisor: Arc<Supervisor>,
    rules: Vec<i64>,
    completion: Completion,
}

struct Dispatched {
    /// 交出命令的监督器；环境前提不满足时没有。
    supervisor: Option<Arc<Supervisor>>,
    record: GitPanelRecord,
    root: String,
    events: mpsc::UnboundedReceiver<Interactive>,
    rules: Vec<i64>,
    /// 切换期间持有的 Workspace 写入归属，随结果收束任务一起释放。
    ownership: Option<WriteLease>,
}

impl GitPanel {
    pub fn new(
        workbench: Arc<Workbench>,
        supervisors: Arc<SupervisorHub>,
        toolchain: Arc<Toolchain>,
        blobs: Arc<BlobStore>,
        writes: Arc<WriteCoordinator>,
    ) -> Arc<Self> {
        Arc::new(Self {
            workbench,
            supervisors,
            toolchain,
            blobs,
            writes,
            completion: Mutex::default(),
            live: Mutex::default(),
        })
    }

    pub async fn perform(
        self: &Arc<Self>,
        workspace_id: &str,
        action: GitPanelAction,
    ) -> Result<GitPanelRecord, String> {
        #[cfg(test)]
        let started = std::time::Instant::now();
        let admission = self.supervisors.lifecycle.enter()?;
        let id = uuid::Uuid::now_v7().to_string();
        // 隔离自检未通过时不拉起监督器，操作照常登记并记为未启动（票 102）。
        let launched = match self.supervisors.spawn_admitted(&id, &admission).await {
            Ok(supervisor) => Ok(Arc::new(supervisor)),
            Err(reason) if self.supervisors.isolation() != IsolationCheck::Passed => Err(reason),
            Err(reason) => return Err(reason),
        };
        #[cfg(test)]
        eprintln!(
            "[git-panel-timing] id={id} action={action:?} spawn_us={}",
            started.elapsed().as_micros()
        );
        let completion = admission.commit(|| {
            let mut live = unpoisoned(&self.live);
            let dispatched = self.dispatch(launched, &id, workspace_id, action)?;
            let completion = self.follow(
                dispatched.supervisor.clone(),
                dispatched.record,
                dispatched.root,
                (dispatched.events, dispatched.ownership),
            );
            if let Some(supervisor) = dispatched.supervisor {
                live.insert(
                    id,
                    Live {
                        supervisor,
                        rules: dispatched.rules,
                        completion: completion.clone(),
                    },
                );
            }
            Ok(completion)
        })?;
        let result = completion.await;
        #[cfg(test)]
        eprintln!(
            "[git-panel-timing] total_us={}",
            started.elapsed().as_micros()
        );
        result
    }

    fn follow(
        self: &Arc<Self>,
        supervisor: Option<Arc<Supervisor>>,
        record: GitPanelRecord,
        root: String,
        (events, ownership): (mpsc::UnboundedReceiver<Interactive>, Option<WriteLease>),
    ) -> Completion {
        let panel = self.clone();
        let id = record.id.clone();
        let completed_id = id.clone();
        let task = tokio::spawn(async move {
            let result = panel.finish(record, root, events).await;
            unpoisoned(&panel.live).remove(&completed_id);
            drop(supervisor);
            drop(ownership);
            result
        });
        let completion = async move {
            task.await
                .map_err(|error| format!("Git 操作 {id} 的结果收束任务未完成：{error}"))?
        }
        .boxed()
        .shared();
        let mut kept = unpoisoned(&self.completion);
        kept.retain(|task| !matches!(task.clone().now_or_never(), Some(Ok(_))));
        kept.push(completion.clone());
        completion
    }

    async fn finish(
        &self,
        mut record: GitPanelRecord,
        root: String,
        events: mpsc::UnboundedReceiver<Interactive>,
    ) -> Result<GitPanelRecord, String> {
        let (execution, output) = collect(events).await;
        let reach = reach(&record.action);
        let (switch_blockers, switch_blockers_unread) = blockers(&reach, &execution, &root);
        let result = GitPanelResult {
            ended_at: now_millis(),
            switch_blockers,
            switch_blockers_unread,
            moved_files: !matches!(reach, Reach::InPlace),
            execution,
            output,
            after: position(&root),
        };
        self.save_result(&record.id, &result)?;
        record.result = Some(result);
        Ok(record)
    }

    pub(crate) async fn wait_completion(&self) -> Vec<String> {
        let pending = unpoisoned(&self.completion).clone();
        join_all(pending)
            .await
            .into_iter()
            .filter_map(Result::err)
            .collect()
    }

    pub async fn revoke_rule<T>(
        &self,
        rule_id: i64,
        remove: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        let (removed, pending) = {
            let live = unpoisoned(&self.live);
            let removed = remove()?;
            let pending: Vec<_> = live
                .values()
                .filter(|operation| operation.rules.contains(&rule_id))
                .map(|operation| {
                    operation
                        .supervisor
                        .close_for("Workspace 规则已删除，Git 操作已停止");
                    operation.completion.clone()
                })
                .collect();
            (removed, pending)
        };
        join_all(pending).await;
        Ok(removed)
    }

    /// BranchPicker 的分支选择；此刻不能切换时带原因。
    pub fn branches(&self, workspace_id: &str) -> Result<GitBranches, String> {
        let mut branches = git_read::workspace_branches(&self.workbench, workspace_id)?;
        if branches.unavailable.is_none() {
            branches.unavailable = self.ownership(workspace_id, "切换分支").err();
        }
        Ok(branches)
    }

    /// 切换与中止执行期间持有写入归属（规格 86 §3）；其余面板操作不取归属。
    fn moving_files(
        &self,
        workspace_id: &str,
        action: &GitPanelAction,
    ) -> Result<Option<WriteLease>, String> {
        let purpose = match reach(action) {
            Reach::Switch { .. } => "切换分支",
            Reach::Abort => "中止",
            Reach::InPlace | Reach::Continue => return Ok(None),
        };
        self.ownership(workspace_id, purpose).map(Some)
    }

    /// 切换要移动工作区文件：此刻就取得该 Workspace 的写入归属，不排队；有停止未决的 Run 或其他受管写入者
    /// （Agent、恢复、另一次切换）持有归属时为原因。
    fn ownership(&self, workspace_id: &str, purpose: &str) -> Result<WriteLease, String> {
        let (root, identity) = {
            let store = CoreStore::lock(self.workbench.store())?;
            let unread = |error: rusqlite::Error| error.to_string();
            if let Some(run_id) = store.unsettled_run(workspace_id).map_err(unread)? {
                return Err(format!(
                    "Run {run_id} 的命令进程收束未确认，写入尚未收束，暂不能{purpose}"
                ));
            }
            let (workspace, identity) = store
                .registered_workspace(workspace_id)
                .map_err(unread)?
                .ok_or("Workspace 不存在或已移除")?;
            (workspace.root_path, identity)
        };
        self.writes
            .acquire(WriteScope::new(root, identity))
            .now_or_never()
            .ok_or_else(|| format!("Agent 或恢复正在写入这个 Workspace，暂不能{purpose}"))
    }

    /// 面板读取的仓库状态（票 88、96）。仓库状态的原因都满足后，缺作者身份也随状态下发给 CommitBox（票 105）：
    /// 与派发前预检同一处判定，读账户配置——边界内生成配置的来源。派发读取的状态不带这一句，过期请求由预检记下。
    pub fn tree_status(
        &self,
        files: &crate::file_watch::FileWatch,
        workspace_id: &str,
    ) -> Result<GitTreeStatus, String> {
        let mut status = git_read::refresh_workspace(&self.workbench, files, workspace_id)?;
        if let GitTreeStatus::Ready { repository, .. } = &mut status
            && repository.commit_unavailable.is_none()
        {
            repository.commit_unavailable = self
                .supervisors
                .account_git_config()
                .and_then(|account| git_read::commit_identity(Path::new(&repository.root), account))
                .err()
                .map(|error| error.message().to_owned());
        }
        Ok(status)
    }

    /// 进行中的 Git 操作与此刻的继续／中止可用性；与派发前的判定是同一处。
    pub fn in_progress(&self, workspace_id: &str) -> Result<GitInProgress, String> {
        let state = git_read::workspace_in_progress(&self.workbench, workspace_id)?;
        let reach = || state.writes_unavailable.clone().map_or(Ok(()), Err);
        let abort_unavailable = subcommand(&state)
            .and_then(|_| reach())
            .and_then(|_| self.ownership(workspace_id, "中止").map(drop))
            .err();
        Ok(GitInProgress {
            operation: state.operation,
            continue_unavailable: continuation(&state).and_then(|_| reach()).err(),
            merge_message: state.merge_message,
            abort_unavailable,
        })
    }

    /// 「操作记录」与提交历史的 durio 标记。
    pub fn operation_log(&self, workspace_id: &str) -> Result<GitOperationLog, String> {
        let effects = CoreStore::lock(self.workbench.store())?
            .workspace_git_effects(workspace_id)
            .map_err(|error| error.to_string())?;
        Ok(log::operation_log(self.records(workspace_id)?, effects))
    }

    pub fn records(&self, workspace_id: &str) -> Result<Vec<GitPanelRecord>, String> {
        let records = CoreStore::lock(self.workbench.store())?
            .git_panel_records(workspace_id)
            .map_err(|error| error.to_string())?;
        records
            .into_iter()
            .map(|stored| self.read_result(stored))
            .collect()
    }

    pub fn preview_discard(
        &self,
        workspace_id: &str,
        path: &str,
    ) -> Result<GitDiscardPreview, String> {
        let status = git_read::workspace_status(&self.workbench, workspace_id)?;
        let changes = repository_changes(status)?;
        read_discard(
            &self.workbench,
            workspace_id,
            path,
            working_changes(changes),
        )
    }

    fn read_result(&self, stored: StoredGitPanel) -> Result<GitPanelRecord, String> {
        let mut record = stored.record;
        if let Some(id) = stored.result_blob {
            let bytes = self
                .blobs
                .get_verified(&id)
                .map_err(|error| format!("Git 操作结果无法读取：{error}"))?;
            record.result =
                Some(serde_json::from_slice(&bytes).map_err(|error| error.to_string())?);
        }
        Ok(record)
    }

    fn save_result(&self, id: &str, result: &GitPanelResult) -> Result<(), String> {
        let bytes = serde_json::to_vec(result).expect("Git 结果可序列化");
        let failed = |error| {
            format!("Git 操作 {id} 已交出，但结果没能记下；请核对仓库，勿自动重试：{error}")
        };
        let blob = self
            .blobs
            .put(&bytes, "application/json")
            .map_err(|e| failed(e.to_string()))?;
        CoreStore::lock(self.workbench.store())?
            .finish_git_panel(id, &blob, result.ended_at)
            .map_err(|e| failed(e.to_string()))
    }

    /// `launched`：拉起的监督器，隔离自检未通过时是原因。
    fn dispatch(
        &self,
        launched: Result<Arc<Supervisor>, String>,
        id: &str,
        workspace_id: &str,
        action: GitPanelAction,
    ) -> Result<Dispatched, String> {
        let ownership = self.moving_files(workspace_id, &action)?;
        let status = git_read::workspace_status(&self.workbench, workspace_id)?;
        let environment = self.environment(launched, workspace_id, id)?;
        let root = environment.root(self.workbench.store(), workspace_id)?;
        let args = arguments(&self.workbench, workspace_id, &action, status, &root)?;
        let program = self.toolchain.git_program()?;
        let record = self.begin(intent(id, workspace_id, action, &root)?, &environment)?;
        let rules = workspace_execution::rule_ids(environment.access());
        let (supervisor, events) = environment.hand_over((&program, args), &record.action);
        Ok(Dispatched {
            supervisor,
            record,
            root,
            events,
            rules,
            ownership,
        })
    }

    /// 环境前提依次核对：隔离自检（拉起监督器时已得出）、项目工具链；都满足才算出授权。
    fn environment(
        &self,
        launched: Result<Arc<Supervisor>, String>,
        workspace_id: &str,
        id: &str,
    ) -> Result<Environment, String> {
        let basis = |supervisor| workspace_execution::basis(&self.toolchain).map(|_| supervisor);
        let supervisor = match launched.and_then(basis) {
            Ok(supervisor) => supervisor,
            Err(reason) => return Ok(Environment::Unmet(reason)),
        };
        let prepared = workspace_execution::prepare(
            self.workbench.store(),
            &self.supervisors,
            &self.toolchain,
            workspace_id,
            id,
        )?;
        Ok(Environment::Met {
            supervisor,
            prepared: Box::new(prepared),
        })
    }

    /// 先登记意图（带授权与权限来源），再交出命令或记下未启动。
    fn begin(
        &self,
        record: GitPanelRecord,
        environment: &Environment,
    ) -> Result<GitPanelRecord, String> {
        let grant = environment.grant();
        CoreStore::lock(self.workbench.store())?
            .begin_git_panel(&record, grant, environment.access())
            .map_err(|error| format!("Git 操作意图没能记下，未执行：{error}"))?;
        Ok(record)
    }
}

/// 面板操作的环境前提（隔离自检、项目工具链）：满足时带可以交出命令的监督器与授权；不满足时只有记下的未启动
/// 原因，没有监督器也没有授权（票 102）。
enum Environment {
    Met {
        supervisor: Arc<Supervisor>,
        prepared: Box<workspace_execution::Prepared>,
    },
    Unmet(String),
}

impl Environment {
    fn root(&self, store: &Arc<Mutex<CoreStore>>, workspace_id: &str) -> Result<String, String> {
        match self {
            Self::Met { prepared, .. } => Ok(prepared.root.clone()),
            Self::Unmet(_) => workspace_execution::registered_root(store, workspace_id),
        }
    }

    fn grant(&self) -> Option<&ExecutionGrant> {
        match self {
            Self::Met { prepared, .. } => Some(&prepared.authorized.grant),
            Self::Unmet(_) => None,
        }
    }

    fn access(&self) -> &[GrantedAccess] {
        match self {
            Self::Met { prepared, .. } => &prepared.access,
            Self::Unmet(_) => &[],
        }
    }

    /// 派发前的拒绝哪些留「操作记录」，宿主只在这里判定（票 102）：用户已发起、因环境前提没能运行的操作——
    /// 隔离自检未通过、项目工具链未登记或不一致（`Unmet`）、提交缺作者身份——意图照常登记，结果记为未启动并带
    /// 原因，git 不运行。输入校验类拒绝（分支名非法或已存在、提交信息为空、目标不存在等）在此之前返回，不留记录。
    /// 缺作者身份见票 41 Q9 场景 6 与规格 86 §3。
    fn hand_over(
        self,
        command: (&str, Vec<String>),
        action: &GitPanelAction,
    ) -> (
        Option<Arc<Supervisor>>,
        mpsc::UnboundedReceiver<Interactive>,
    ) {
        let (supervisor, mut prepared) = match self {
            Self::Met {
                supervisor,
                prepared,
            } => (supervisor, prepared),
            Self::Unmet(reason) => return (None, not_dispatched(reason)),
        };
        let events = match identity_refusal(action, &prepared) {
            Some(detail) => not_dispatched(detail),
            None => {
                noninteractive(&mut prepared.authorized);
                start(&supervisor, command, &prepared, action)
            }
        };
        (Some(supervisor), events)
    }
}

fn arguments(
    workbench: &Workbench,
    workspace_id: &str,
    action: &GitPanelAction,
    status: GitTreeStatus,
    root: &str,
) -> Result<Vec<String>, String> {
    match (action, status) {
        (GitPanelAction::Init, GitTreeStatus::NotRepository { .. }) => {
            Ok(git_command(&["init"], vec![".".into()]))
        }
        (_, GitTreeStatus::Failed { detail }) => Err(format!("Git 状态读取失败，未执行：{detail}")),
        (_, GitTreeStatus::NotRepository { .. }) => Err("不是 Git 仓库，未执行".into()),
        (
            action,
            GitTreeStatus::Ready {
                repository,
                changes,
                ..
            },
        ) => {
            let args = index_arguments(
                workbench,
                workspace_id,
                action,
                (&repository, *changes),
                root,
            )?;
            // 动作自身的原因先说（例如仍有冲突），都满足后才引导打开仓库根。
            repository.writes_unavailable.map_or(Ok(args), Err)
        }
    }
}

fn index_arguments(
    workbench: &Workbench,
    workspace_id: &str,
    action: &GitPanelAction,
    (repository, changes): (&GitRepository, GitChanges),
    root: &str,
) -> Result<Vec<String>, String> {
    match action {
        GitPanelAction::Init => Err("目录已经属于 Git 仓库，未重新初始化".into()),
        GitPanelAction::Stage { path } => file_command(
            git_read::IndexChange::Stage,
            root,
            path,
            working_changes(changes),
        ),
        GitPanelAction::Unstage { path } => file_command(
            git_read::IndexChange::Unstage,
            root,
            path,
            changes.staged.into_iter(),
        ),
        GitPanelAction::Discard { path, confirmation } => discard_command(
            workbench,
            workspace_id,
            path,
            confirmation,
            working_changes(changes),
        ),
        GitPanelAction::Commit { message } => commit_command(repository, message),
        GitPanelAction::MarkResolved { path } => resolve_command(path, &changes),
        repository => repository_command(root, repository),
    }
}

/// 不带文件参数、作用于整个 Repository 的命令：分支的创建、切换与跟踪，进行中操作的继续与中止。
fn repository_command(root: &str, action: &GitPanelAction) -> Result<Vec<String>, String> {
    match action {
        GitPanelAction::CreateBranch { name } => create_command(root, name),
        GitPanelAction::SwitchBranch { name } => switch_command(root, name),
        GitPanelAction::TrackBranch { remote } => track_command(root, remote),
        GitPanelAction::Continue => operation_command(root, continuation, "--continue"),
        GitPanelAction::Abort => operation_command(root, subcommand, "--abort"),
        other => unreachable!("{other:?} 带文件参数，由 index_arguments 处理"),
    }
}

/// 标记为已解决＝暂存该文件；文件已删除时暂存删除。只接受当前 Workspace 里仍未解决的冲突。
fn resolve_command(path: &str, changes: &GitChanges) -> Result<Vec<String>, String> {
    if !changes
        .conflicts
        .iter()
        .any(|conflict| conflict.path == path)
    {
        return Err("文件已不在未解决的合并冲突中，请刷新 Git 状态后重试".into());
    }
    Ok(git_command(&["add"], vec![path.to_owned()]))
}

/// 继续或中止整个 Repository 的进行中操作；这两条 git 子命令不接受 `--` 之后的参数。
fn operation_command(
    root: &str,
    choose: fn(&git_read::InProgress) -> Result<&'static str, String>,
    flag: &str,
) -> Result<Vec<String>, String> {
    let state = git_read::in_progress(Path::new(root)).map_err(|error| error.to_string())?;
    let command = choose(&state)?;
    Ok(["--no-pager", command, flag].map(str::to_owned).to_vec())
}

/// merge 经 CommitBox 提交完成；rebase、cherry-pick、revert 各有继续命令。整个 Repository 仍有未解决冲突时不可继续。
fn continuation(state: &git_read::InProgress) -> Result<&'static str, String> {
    let command = subcommand(state)?;
    if state.unresolved > 0 {
        return Err(format!(
            "整个仓库仍有 {} 个未解决的合并冲突；全部标记为已解决后才能继续",
            state.unresolved
        ));
    }
    if state.operation == Some(GitOperation::Merge) {
        return Err("合并在 CommitBox 提交即完成".into());
    }
    Ok(command)
}

/// 进行中操作对应的 git 子命令；中止对四种操作都适用。
fn subcommand(state: &git_read::InProgress) -> Result<&'static str, String> {
    match state.operation.ok_or("没有进行中的 Git 操作")? {
        GitOperation::Merge => Ok("merge"),
        GitOperation::Rebase => Ok("rebase"),
        GitOperation::CherryPick => Ok("cherry-pick"),
        GitOperation::Revert => Ok("revert"),
    }
}

/// 仓库状态的原因取自派发时读到的状态里下发给 CommitBox 的那一句；空信息在边界再拒绝一次（票 96 A2）。
fn commit_command(repository: &GitRepository, message: &str) -> Result<Vec<String>, String> {
    if let Some(reason) = &repository.commit_unavailable {
        return Err(reason.clone());
    }
    if message.trim().is_empty() {
        return Err("请填写提交信息，未提交".into());
    }
    Ok(git_command(
        &["commit", "--cleanup=verbatim", "-F", "-"],
        vec![],
    ))
}

/// 提交缺作者身份时的未启动原因：按授权里生成的 Git 全局配置与仓库配置判定。
fn identity_refusal(
    action: &GitPanelAction,
    prepared: &workspace_execution::Prepared,
) -> Option<String> {
    let GitPanelAction::Commit { .. } = action else {
        return None;
    };
    let global = Path::new(global_config(&prepared.authorized));
    git2::Config::new()
        .and_then(|mut config| {
            config.add_file(global, git2::ConfigLevel::Global, false)?;
            git_read::commit_identity(Path::new(&prepared.root), config)
        })
        .err()
        .map(|error| format!("{}后重试，未提交", error.message()))
}

/// 要先登记的意图：操作、目标与发起时的 HEAD 和分支。
fn intent(
    id: &str,
    workspace_id: &str,
    action: GitPanelAction,
    root: &str,
) -> Result<GitPanelRecord, String> {
    let before = git_read::capture_head(Path::new(root)).map_err(|e| e.to_string())?;
    Ok(GitPanelRecord {
        id: id.to_owned(),
        workspace_id: workspace_id.to_owned(),
        action,
        started_at: now_millis(),
        before,
        result: None,
    })
}

/// 交出命令。
fn start(
    supervisor: &Supervisor,
    (program, args): (&str, Vec<String>),
    prepared: &workspace_execution::Prepared,
    action: &GitPanelAction,
) -> mpsc::UnboundedReceiver<Interactive> {
    let exec_id = supervisor.next_exec_id();
    let events =
        supervisor.spawn_program(exec_id, program, args, &prepared.root, &prepared.authorized);
    supervisor.input(exec_id, input(action), true);
    events
}

/// 没有派发的操作经同一条结果收束路径记下：通道里只有「未启动」这一结局。
fn not_dispatched(detail: String) -> mpsc::UnboundedReceiver<Interactive> {
    let (sender, events) = mpsc::unbounded_channel();
    sender
        .send(Interactive::Ended(ExecOutcome::StartFailed(detail)))
        .expect("接收端仍在本函数返回值里");
    events
}

fn create_command(root: &str, name: &str) -> Result<Vec<String>, String> {
    if name.starts_with('-') {
        return Err(format!("分支名「{name}」不合法"));
    }
    git_read::new_branch(Path::new(root), name)?;
    Ok(git_command(&["switch", "--no-guess", "-c", name], vec![]))
}

fn switch_command(root: &str, name: &str) -> Result<Vec<String>, String> {
    if name.starts_with('-') {
        return Err(format!("分支名「{name}」以「-」开头，不能安全切换"));
    }
    git_read::switch_target(Path::new(root), name)?;
    Ok(git_command(&["switch", "--no-guess", name], vec![]))
}

fn track_command(root: &str, remote: &str) -> Result<Vec<String>, String> {
    if remote.starts_with('-') {
        return Err(format!("远端跟踪分支「{remote}」以「-」开头，不能安全跟踪"));
    }
    let local = git_read::tracked_branch(Path::new(root), remote)?;
    if local.starts_with('-') {
        return Err(format!("分支名「{local}」不合法"));
    }
    let start_point = format!("refs/remotes/{remote}");
    Ok(git_command(
        &[
            "switch",
            "--no-guess",
            "-c",
            &local,
            "--track",
            &start_point,
        ],
        vec![],
    ))
}

fn repository_changes(status: GitTreeStatus) -> Result<GitChanges, String> {
    match status {
        GitTreeStatus::Ready { changes, .. } => Ok(*changes),
        GitTreeStatus::Failed { detail } => Err(format!("Git 状态读取失败：{detail}")),
        GitTreeStatus::NotRepository { .. } => Err("不是 Git 仓库".into()),
    }
}

fn working_changes(changes: GitChanges) -> impl Iterator<Item = GitChange> {
    changes.unstaged.into_iter().chain(changes.untracked)
}

fn read_discard(
    workbench: &Workbench,
    workspace_id: &str,
    path: &str,
    available: impl Iterator<Item = GitChange>,
) -> Result<GitDiscardPreview, String> {
    require_file(path, available)?;
    git_read::workspace_discard_preview(workbench, workspace_id, path)
}

fn discard_command(
    workbench: &Workbench,
    workspace_id: &str,
    path: &str,
    confirmation: &str,
    available: impl Iterator<Item = GitChange>,
) -> Result<Vec<String>, String> {
    let preview = read_discard(workbench, workspace_id, path, available)?;
    if confirmation != preview.confirmation {
        return Err("文件或暂存内容已变化，未放弃更改；请重新确认".into());
    }
    let command: &[&str] = match preview.effect {
        GitDiscardEffect::RestoreIndex => &["restore", "--worktree"],
        GitDiscardEffect::DeleteFile { .. } => &["clean", "-f"],
    };
    Ok(git_command(command, vec![path.to_owned()]))
}

fn file_command(
    change: git_read::IndexChange,
    root: &str,
    path: &str,
    available: impl Iterator<Item = GitChange>,
) -> Result<Vec<String>, String> {
    require_file(path, available)?;
    let targets = git_read::staging_targets(Path::new(root), path, change)
        .map_err(|error| error.to_string())?;
    let command = match change {
        git_read::IndexChange::Stage => "add",
        git_read::IndexChange::Unstage => "reset",
    };
    Ok(git_command(&[command], targets))
}

fn require_file(path: &str, mut available: impl Iterator<Item = GitChange>) -> Result<(), String> {
    if !available.any(|change| change.path == path) {
        return Err("文件已不在当前可操作的改动中，请刷新 Git 状态后重试".into());
    }
    Ok(())
}

fn git_command(command: &[&str], paths: Vec<String>) -> Vec<String> {
    ["--no-pager", "--literal-pathspecs"]
        .into_iter()
        .chain(command.iter().copied())
        .chain(["--"])
        .map(str::to_owned)
        .chain(paths)
        .collect()
}

/// 边界内 git 读取的生成账户配置（由 `SupervisorHub::authorize` 写入环境）。
fn global_config(authorized: &Authorized) -> &str {
    authorized
        .env
        .iter()
        .find_map(|(key, value)| (key == "GIT_CONFIG_GLOBAL").then_some(value.as_str()))
        .expect("执行授权总带生成的 Git 全局配置")
}

fn input(action: &GitPanelAction) -> Vec<u8> {
    match action {
        GitPanelAction::Commit { message } => message.as_bytes().to_vec(),
        _ => Vec::new(),
    }
}

fn noninteractive(authorized: &mut Authorized) {
    authorized.env.extend(
        [
            ("GIT_TERMINAL_PROMPT", "0"),
            ("GIT_EDITOR", "/usr/bin/true"),
            ("GIT_SEQUENCE_EDITOR", "/usr/bin/true"),
            ("GIT_ASKPASS", "/usr/bin/false"),
            ("SSH_ASKPASS", "/usr/bin/false"),
        ]
        .map(|(key, value)| (key.to_owned(), value.to_owned())),
    );
}

async fn collect(
    mut events: mpsc::UnboundedReceiver<Interactive>,
) -> (GitPanelExecution, Vec<GitPanelOutput>) {
    let mut output = Vec::new();
    while let Some(event) = events.recv().await {
        match event {
            Interactive::Started(_) | Interactive::Suspended | Interactive::Resumed => {}
            Interactive::Output { stream, data } => output.push(GitPanelOutput { stream, data }),
            Interactive::Ended(outcome) => return (execution(outcome), output),
        }
    }
    unreachable!("监督器通道在关闭前必定交付结局")
}

fn execution(outcome: ExecOutcome) -> GitPanelExecution {
    match outcome {
        ExecOutcome::Finished {
            exit, collection, ..
        } => GitPanelExecution::Finished { exit, collection },
        ExecOutcome::StartFailed(detail) => GitPanelExecution::NotStarted { detail },
        ExecOutcome::Lost {
            detail, collection, ..
        } => GitPanelExecution::Uncertain { detail, collection },
    }
}

/// 面板动作对工作区文件版本的影响；写入归属、阻塞文件与结果里的 `moved_files` 都取自这一处。
enum Reach {
    /// 不换工作区文件的版本：按文件的暂存、取消暂存、放弃，提交，创建分支，标记已解决，初始化。
    InPlace,
    /// 切换到 `target` 引用的版本（本地分支或远端跟踪分支）。
    Switch { target: String },
    /// 继续：后续提交可能改写工作区文件；不取写入归属（票 99 A5）。
    Continue,
    /// 中止：工作区与 index 回到操作开始前。
    Abort,
}

fn reach(action: &GitPanelAction) -> Reach {
    match action {
        GitPanelAction::SwitchBranch { name } => Reach::Switch {
            target: format!("refs/heads/{name}"),
        },
        GitPanelAction::TrackBranch { remote } => Reach::Switch {
            target: format!("refs/remotes/{remote}"),
        },
        GitPanelAction::Continue => Reach::Continue,
        GitPanelAction::Abort => Reach::Abort,
        _ => Reach::InPlace,
    }
}

/// 切换（含跟踪）被 Git 以非零退出拒绝时，读取模块得出的阻塞文件；读不出时如实说明原因，原始输出仍在结果里。
fn blockers(
    reach: &Reach,
    execution: &GitPanelExecution,
    root: &str,
) -> (Vec<String>, Option<String>) {
    let Reach::Switch { target } = reach else {
        return (Vec::new(), None);
    };
    let refused = matches!(
        execution,
        GitPanelExecution::Finished { exit: Some(ExecExit::Code { code }), .. } if *code != 0
    );
    if !refused {
        return (Vec::new(), None);
    }
    match git_read::switch_blockers(Path::new(root), target) {
        Ok(files) => (files, None),
        Err(error) => (Vec::new(), Some(format!("阻塞文件未读出：{error}"))),
    }
}

fn position(root: &str) -> GitPanelPosition {
    match git_read::capture_head(Path::new(root)) {
        Ok(position) => GitPanelPosition::Known { position },
        Err(error) => GitPanelPosition::Unavailable {
            detail: error.to_string(),
        },
    }
}

mod log;

#[cfg(test)]
mod commit_tests;
#[cfg(test)]
mod tests;
