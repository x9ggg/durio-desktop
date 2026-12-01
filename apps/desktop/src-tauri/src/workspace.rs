//! 打开目录进入工作台（票 49、票 22「打开、身份与 Git 识别」）：宿主核对系统面板选中的目录，
//! 登记（或沿用同一真实路径上同一个目录的记录）并设为当前 Workspace；查询当前 Workspace 时实际读取其目录。
//! 核对只读，不向目录写入任何东西。

use std::future::Future;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use durio_platform::{AccessFailure, DirectoryIdentity, Identified, Platform, SystemLocation};
use durio_protocol::app::{
    AddWorkspace, AddWorkspaceRefusal, ArchiveProjectOutcome, DirectoryProblem, DirectoryState,
    FileProblem, FileRefusal, NotOpenedReason, OpenWorkspace, ProjectTabLayout, ProjectView,
    ProjectWorkspaceView, RelocateConfirmation, RelocateWorkspace, RelocateWorkspacePreview,
    RelocateWorkspaceRefusal, SaveProjectTabs, Workspace, WorkspaceView,
};

use crate::store::{
    AddWorkspaceStored, ArchiveStored, CoreStore, OpenedWorkspace, ProjectRecord,
    RelocateCommitStored, RelocatePreviewStored, RelocateTarget, StoredProjectWorkspace,
};
use crate::write_lease::{DiskPhaseLease, WriteCoordinator, WriteScope};

/// 不能作为 Workspace 根目录、也不能被 Workspace 包含的位置：用户主目录与宿主控制数据。
/// 都按解析链接后的真实路径保存，才能与被核对的真实路径比较。
pub struct ProtectedDirs {
    home: PathBuf,
    control: Vec<PathBuf>,
}

impl ProtectedDirs {
    /// `home` 是用户主目录；宿主控制数据是 `data_area`（应用数据区，票 19）与该主目录下的凭证库（票 08）。
    pub fn new(home: &Path, data_area: &Path) -> Self {
        let credentials = durio_platform::current().credential_store(home);
        Self {
            home: real_or_given(home),
            control: vec![real_or_given(data_area), real_or_given(&credentials)],
        }
    }

    /// `real` 落在哪种禁区；不在禁区时为 None。
    pub(crate) fn refusal(&self, real: &Path) -> Option<NotOpenedReason> {
        match durio_platform::current().system_location(real) {
            Some(SystemLocation::RootVolume) => return Some(NotOpenedReason::RootVolume),
            Some(SystemLocation::SystemDirectory) => {
                return Some(NotOpenedReason::SystemDirectory);
            }
            None => {}
        }
        if self.home.starts_with(real) {
            return Some(NotOpenedReason::HomeDirectory);
        }
        let overlaps = |dir: &PathBuf| dir.starts_with(real) || real.starts_with(dir);
        self.control
            .iter()
            .any(overlaps)
            .then_some(NotOpenedReason::ControlData)
    }
}

impl ProtectedDirs {
    /// `real`（已解析链接的绝对路径）是否在宿主控制数据之中：编辑器不读取、不显示这里的文件（票 22、票 08）。
    pub fn holds(&self, real: &Path) -> bool {
        self.control.iter().any(|dir| real.starts_with(dir))
    }
}

fn real_or_given(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

/// 核对通过的 Workspace 根目录：解析链接后的真实路径（UTF-8）与当时在那里的目录对象。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceRoot {
    path: String,
    identity: DirectoryIdentity,
}

impl WorkspaceRoot {
    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn identity(&self) -> DirectoryIdentity {
        self.identity
    }
}

/// 没有通过核对：原因，以及能解析时的真实路径。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    pub resolved: Option<String>,
    pub reason: NotOpenedReason,
}

impl Refused {
    fn at(resolved: Option<&str>, reason: NotOpenedReason) -> Self {
        Self {
            resolved: resolved.map(str::to_owned),
            reason,
        }
    }
}

/// 核对 `input` 能否作为 Workspace 根目录：解析链接得到真实路径，先按禁区规则判断（不读取禁区），
/// 再读取目录本身。只读，不写入。
pub fn check(input: &Path, protected: &ProtectedDirs) -> Result<WorkspaceRoot, Refused> {
    if !input.is_absolute() {
        return Err(Refused::at(None, NotOpenedReason::InvalidPath));
    }
    let real = resolve(input).map_err(|problem| Refused::at(None, directory(problem)))?;
    let path = real
        .to_str()
        .ok_or_else(|| Refused::at(None, NotOpenedReason::InvalidPath))?;
    if let Some(reason) = protected.refusal(&real) {
        return Err(Refused::at(Some(path), reason));
    }
    let refused = |problem| Refused::at(Some(path), directory(problem));
    let identity = match identify(&real).map_err(refused)? {
        Identified::Directory(identity) => identity,
        Identified::Unidentifiable { file_system } => {
            return Err(Refused::at(
                Some(path),
                NotOpenedReason::UnidentifiableVolume { file_system },
            ));
        }
    };
    // 读取一次：读不了的目录在这里拒绝。是否为空以写库前最终确认时读到的为准。
    emptiness(&real).map_err(refused)?;
    Ok(WorkspaceRoot {
        path: path.to_owned(),
        identity,
    })
}

/// 已登记的根目录此刻能否使用（见 [`usable`]）。查询当前 Workspace、写库前的最终确认与受理 Run 都按它判断。
/// `recorded` 是登记时保存的目录身份；较早版本的记录没有。
pub fn directory_state(root: &str, recorded: Option<DirectoryIdentity>) -> DirectoryState {
    match usable(root, recorded) {
        Ok(empty) => DirectoryState::Available { empty },
        Err(problem) => DirectoryState::Unavailable { problem },
    }
}

/// 根目录此刻仍是登记时的那个目录（见 [`still_registered`]）且可读取；返回此刻是否为空。
fn usable(root: &str, recorded: Option<DirectoryIdentity>) -> Result<bool, DirectoryProblem> {
    still_registered(root, recorded).and_then(|()| emptiness(Path::new(root)))
}

fn directory(problem: DirectoryProblem) -> NotOpenedReason {
    NotOpenedReason::Directory { problem }
}

/// 登记的根目录此刻是否仍是登记时的那个目录：路径仍解析到它自己（没有被换成指向别处的链接），
/// 且那里的目录对象（卷与卷内编号）与登记时相同；所在卷给不出可靠身份时也不是。没有登记身份时
/// 无法确认，不按此刻的目录补认。
fn still_registered(
    root: &str,
    recorded: Option<DirectoryIdentity>,
) -> Result<(), DirectoryProblem> {
    let real = resolve(Path::new(root))?;
    if real != Path::new(root) {
        return Err(DirectoryProblem::Moved {
            now_at: real.display().to_string(),
        });
    }
    let metadata = std::fs::metadata(&real).map_err(|e| failure(&e))?;
    check_identity(&real, recorded, &metadata)
}

/// Compare the opened object against the registration. Checkpoint callers use metadata from their directory descriptor.
pub(crate) fn check_identity(
    root: &Path,
    recorded: Option<DirectoryIdentity>,
    metadata: &std::fs::Metadata,
) -> Result<(), DirectoryProblem> {
    let now = identify_metadata(root, metadata)?;
    match recorded {
        None => Err(DirectoryProblem::Unverified),
        Some(recorded) if Identified::Directory(recorded) == now => Ok(()),
        Some(_) => Err(DirectoryProblem::Replaced),
    }
}

fn resolve(path: &Path) -> Result<PathBuf, DirectoryProblem> {
    path.canonicalize().map_err(|e| failure(&e))
}

/// `real` 处的目录对象；不是目录时拒绝。
fn identify(real: &Path) -> Result<Identified, DirectoryProblem> {
    let metadata = std::fs::metadata(real).map_err(|e| failure(&e))?;
    identify_metadata(real, &metadata)
}

fn identify_metadata(
    real: &Path,
    metadata: &std::fs::Metadata,
) -> Result<Identified, DirectoryProblem> {
    if !metadata.is_dir() {
        return Err(DirectoryProblem::NotADirectory);
    }
    durio_platform::current()
        .directory_identity(real, metadata)
        .map_err(|e| failure(&e))
}

/// 读取目录：是否没有任何条目。
fn emptiness(real: &Path) -> Result<bool, DirectoryProblem> {
    let mut entries = std::fs::read_dir(real).map_err(|e| failure(&e))?;
    match entries.next() {
        None => Ok(true),
        Some(Ok(_)) => Ok(false),
        Some(Err(e)) => Err(failure(&e)),
    }
}

fn failure(error: &io::Error) -> DirectoryProblem {
    access_problem(error).into()
}

/// 读写文件或目录失败的原因，保留操作系统的原始错误。
pub fn access_problem(error: &io::Error) -> FileProblem {
    let detail = error.to_string();
    match durio_platform::current().access_failure(error) {
        AccessFailure::Missing => FileProblem::Missing { detail },
        AccessFailure::PolicyDenied => FileProblem::OsDenied { detail },
        AccessFailure::PermissionDenied => FileProblem::PermissionDenied { detail },
        AccessFailure::Other => FileProblem::Other { detail },
    }
}

/// 工作台的「打开文件夹」与当前 Workspace。
pub struct Workbench {
    store: Arc<Mutex<CoreStore>>,
    protected: Arc<ProtectedDirs>,
    /// 同一时间只进行一次打开：系统面板未关闭时，再次请求直接返回 Busy。
    opening: tokio::sync::Mutex<()>,
}

impl Workbench {
    pub fn new(store: Arc<Mutex<CoreStore>>, protected: ProtectedDirs) -> Self {
        Self {
            store,
            protected: Arc::new(protected),
            opening: tokio::sync::Mutex::new(()),
        }
    }

    /// 一次「打开文件夹」：等系统面板交回选择（`None` 为取消），核对后登记并设为当前 Workspace。
    /// 只有返回 `Opened` 时核心库与当前 Workspace 才有变化。
    pub async fn open(
        &self,
        panel: impl Future<Output = Result<Option<PathBuf>, String>>,
    ) -> OpenWorkspace {
        let Ok(_one_at_a_time) = self.opening.try_lock() else {
            return not_opened(None, Refused::at(None, NotOpenedReason::Busy));
        };
        let selected = match panel.await {
            Ok(Some(path)) => path,
            Ok(None) => return OpenWorkspace::Cancelled,
            Err(detail) => {
                return not_opened(
                    None,
                    Refused::at(None, NotOpenedReason::PanelFailed { detail }),
                );
            }
        };
        let shown = selected.display().to_string();
        // 读取目录可能停在系统的隐私授权提示上，不占用异步运行时的工作线程。
        let protected = self.protected.clone();
        let checked = tokio::task::spawn_blocking(move || check(&selected, &protected))
            .await
            .expect("核对目录的任务不会 panic");
        let root = match checked {
            Ok(root) => root,
            Err(refused) => return not_opened(Some(shown), refused),
        };
        match self.save(&root) {
            Ok((opened, empty)) => {
                let notice = open_notice(&opened);
                OpenWorkspace::Opened {
                    view: WorkspaceView {
                        workspace: opened.workspace,
                        directory: DirectoryState::Available { empty },
                    },
                    reused: opened.reused,
                    project: opened.project,
                    unarchived: opened.unarchived,
                    notice,
                }
            }
            Err(reason) => not_opened(Some(shown), Refused::at(Some(root.path()), reason)),
        }
    }

    /// 登记核对过的目录并设为当前 Project／Workspace，返回持久结果与此刻是否为空。核对在另一线程完成，
    /// 此后目录可能已被移走、替换或变得不可读：取得核心库后、写入前，按与查询相同的规则（[`usable`]）
    /// 再确认并读取一次，否则不写；结果呈现这次读取到的状态。这只保证到这次确认为止：文件系统与核心库
    /// 没有共同的事务，确认之后、提交之前及之后的变化由下一次读取反映。
    fn save(&self, root: &WorkspaceRoot) -> Result<(OpenedWorkspace, bool), NotOpenedReason> {
        let failed = |detail| NotOpenedReason::Store { detail };
        let mut store = CoreStore::lock(&self.store).map_err(failed)?;
        let empty = usable(root.path(), Some(root.identity)).map_err(directory)?;
        let opened = store
            .open_workspace(root)
            .map_err(|e| failed(e.to_string()))?;
        Ok((opened, empty))
    }

    /// 全部项目（`include_archived` 为 false 时仅活动项目，置顶优先＋最近打开倒序），每个项目附带目录核对结果。
    pub fn list_projects(&self, include_archived: bool) -> Result<Vec<ProjectView>, String> {
        let records = CoreStore::lock(&self.store)?
            .list_projects(include_archived)
            .map_err(|e| format!("读取项目列表失败：{e}"))?;
        Ok(records.into_iter().map(project_view).collect())
    }

    /// 当前打开的 Project 及其未移除 Workspace 的目录核对结果；没有当前项目时为 None。
    pub fn current_project(&self) -> Result<Option<ProjectView>, String> {
        let record = CoreStore::lock(&self.store)?
            .current_project()
            .map_err(|e| format!("读取当前项目失败：{e}"))?;
        Ok(record.map(project_view))
    }

    /// 切换当前项目，不中断任何在途执行。
    pub fn switch_project(&self, project_id: &str) -> Result<ProjectView, String> {
        let record = CoreStore::lock(&self.store)?
            .switch_project(project_id)
            .map_err(|e| e.to_string())?;
        Ok(project_view(record))
    }

    /// 切换项目内当前选定的工作目录（票 141 §1.1、票 147）；不中断在途执行，拒绝未知、已软移除或归属已归档项目的目录。
    pub fn select_workspace(&self, workspace_id: &str) -> Result<ProjectView, String> {
        let record = CoreStore::lock(&self.store)?
            .set_active_workspace(workspace_id)
            .map_err(|e| e.to_string())?;
        Ok(project_view(record))
    }

    /// 重命名项目。
    pub fn rename_project(&self, project_id: &str, name: &str) -> Result<ProjectView, String> {
        let record = CoreStore::lock(&self.store)?
            .rename_project(project_id, name)
            .map_err(|e| e.to_string())?;
        Ok(project_view(record))
    }

    /// 置顶或取消置顶项目。
    pub fn pin_project(&self, project_id: &str, pinned: bool) -> Result<ProjectView, String> {
        let record = CoreStore::lock(&self.store)?
            .pin_project(project_id, pinned)
            .map_err(|e| e.to_string())?;
        Ok(project_view(record))
    }

    /// 归档项目：存在活跃执行且 `confirmed == false` 时先返回活跃资源清单供界面确认；
    /// 确认（或无活跃资源）后写入 `archived_at` 且不中断在途执行，归档当前项目时切至最近活动项目。
    pub fn archive_project(
        &self,
        project_id: &str,
        confirmed: bool,
    ) -> Result<ArchiveProjectOutcome, String> {
        let stored = CoreStore::lock(&self.store)?
            .archive_project(project_id, confirmed)
            .map_err(|e| e.to_string())?;
        Ok(match stored {
            ArchiveStored::NeedsConfirmation {
                project,
                active_resources,
            } => ArchiveProjectOutcome::NeedsConfirmation {
                project,
                active_resources,
            },
            ArchiveStored::Archived {
                project,
                active_resources,
                current_project,
            } => ArchiveProjectOutcome::Archived {
                project,
                active_resources,
                current_project: current_project.map(|record| Box::new(project_view(record))),
            },
        })
    }

    /// 恢复已归档项目至活动列表。
    pub fn unarchive_project(&self, project_id: &str) -> Result<ProjectView, String> {
        let record = CoreStore::lock(&self.store)?
            .unarchive_project(project_id)
            .map_err(|e| e.to_string())?;
        Ok(project_view(record))
    }

    /// 持久化一个项目的编辑器标签布局。
    pub fn save_project_tabs(&self, request: &SaveProjectTabs) -> Result<ProjectTabLayout, String> {
        CoreStore::lock(&self.store)?
            .save_project_tabs(request)
            .map_err(|e| e.to_string())
    }

    /// 读取一个项目的编辑器标签布局；尚未保存时为 None。
    pub fn project_tabs(&self, project_id: &str) -> Result<Option<ProjectTabLayout>, String> {
        CoreStore::lock(&self.store)?
            .project_tabs(project_id)
            .map_err(|e| format!("读取项目标签布局失败：{e}"))
    }

    /// 禁区规则；编辑器按它拒绝控制数据中的文件。
    pub fn protected(&self) -> &ProtectedDirs {
        &self.protected
    }

    pub(crate) fn protected_arc(&self) -> &Arc<ProtectedDirs> {
        &self.protected
    }

    /// 核心库；编辑器在其中登记保存的意图与结果（票 51）。
    pub fn store(&self) -> &Arc<Mutex<CoreStore>> {
        &self.store
    }

    /// 全部已登记的 Workspace（票 49「基础历史登记仍能查询」），最近登记的在前。只读：
    /// 不读取目录、不要求它是当前项或有 Run，也不切换当前项。
    pub fn registrations(&self) -> Result<Vec<Workspace>, String> {
        CoreStore::lock(&self.store)?
            .workspaces()
            .map_err(|e| format!("读取已登记的 Workspace 失败：{e}"))
    }

    /// 全部未软移除的已登记 Workspace（票 158：用于识别与保护嵌套的子 Workspace 根目录）。
    pub(crate) fn active_registrations(&self) -> Result<Vec<Workspace>, String> {
        CoreStore::lock(&self.store)?
            .active_workspaces()
            .map_err(|e| format!("读取活动 Workspace 失败：{e}"))
    }

    /// 向既有活动项目添加工作目录（票 145、规格 141 §2.1）：
    /// - 经 `workspace::check()` 校验真实目录（支持多 Git 仓库与非 Git 目录）；
    /// - 若目录已登记在其他活动或已归档项目，拒绝重复登记并返回所属项目信息；
    /// - 若已在当前项目则聚焦该 Workspace 并返回提示；
    /// - 新加入目录在项目原无活动 Workspace 时自动设为活动 Workspace。
    pub async fn add_workspace(
        &self,
        project_id: &str,
        panel: impl Future<Output = Result<Option<PathBuf>, String>>,
    ) -> AddWorkspace {
        let Ok(_one_at_a_time) = self.opening.try_lock() else {
            return not_added(
                None,
                None,
                AddWorkspaceRefusal::NotOpened {
                    reason: NotOpenedReason::Busy,
                },
            );
        };
        let store = self.store.clone();
        let pid = project_id.to_owned();
        let precheck = tokio::task::spawn_blocking(move || {
            let store = CoreStore::lock(&store)?;
            store
                .check_project_accepts_workspace(&pid)
                .map_err(|e| e.to_string())
        })
        .await
        .expect("核查项目状态的任务不会 panic");
        match precheck {
            Ok(None) => {}
            Ok(Some(AddWorkspaceStored::ProjectNotFound)) => {
                return not_added(
                    None,
                    None,
                    AddWorkspaceRefusal::ProjectNotFound {
                        project_id: project_id.to_owned(),
                    },
                );
            }
            Ok(Some(AddWorkspaceStored::ProjectArchived(project))) => {
                return not_added(None, None, AddWorkspaceRefusal::ProjectArchived { project });
            }
            Ok(Some(_)) => {}
            Err(detail) => {
                return not_added(
                    None,
                    None,
                    AddWorkspaceRefusal::NotOpened {
                        reason: NotOpenedReason::Store { detail },
                    },
                );
            }
        }
        let selected = match panel.await {
            Ok(Some(path)) => path,
            Ok(None) => return AddWorkspace::Cancelled,
            Err(detail) => {
                return not_added(
                    None,
                    None,
                    AddWorkspaceRefusal::NotOpened {
                        reason: NotOpenedReason::PanelFailed { detail },
                    },
                );
            }
        };
        let shown = selected.display().to_string();
        let protected = self.protected.clone();
        let checked = tokio::task::spawn_blocking(move || check(&selected, &protected))
            .await
            .expect("核对目录的任务不会 panic");
        let root = match checked {
            Ok(root) => root,
            Err(refused) => {
                return not_added(
                    Some(shown),
                    refused.resolved,
                    AddWorkspaceRefusal::NotOpened {
                        reason: refused.reason,
                    },
                );
            }
        };
        let store = self.store.clone();
        let pid = project_id.to_owned();
        tokio::task::spawn_blocking(move || add_workspace_checked(&store, &pid, &shown, &root))
            .await
            .expect("添加工作目录的任务不会 panic")
    }

    /// 重新定位不可用工作目录的第一步——选择新目录并返回确认预演信息（票 145、Q3 裁定）：
    /// 仅在原目录处于 `Unavailable` 时可用；原路径上出现新目录（`Replaced`）时绝不自动复用旧身份。
    pub async fn preview_relocate_workspace(
        &self,
        workspace_id: &str,
        panel: impl Future<Output = Result<Option<PathBuf>, String>>,
    ) -> RelocateWorkspace {
        let Ok(_one_at_a_time) = self.opening.try_lock() else {
            return not_relocated(
                None,
                None,
                RelocateWorkspaceRefusal::NotOpened {
                    reason: NotOpenedReason::Busy,
                },
            );
        };
        let store = self.store.clone();
        let ws_id = workspace_id.to_owned();
        let eligible = tokio::task::spawn_blocking(move || check_relocate_target(&store, &ws_id))
            .await
            .expect("核查重新定位资格的任务不会 panic");
        if let Err(refusal) = eligible {
            return not_relocated(None, None, *refusal);
        }
        let selected = match panel.await {
            Ok(Some(path)) => path,
            Ok(None) => return RelocateWorkspace::Cancelled,
            Err(detail) => {
                return not_relocated(
                    None,
                    None,
                    RelocateWorkspaceRefusal::NotOpened {
                        reason: NotOpenedReason::PanelFailed { detail },
                    },
                );
            }
        };
        let shown = selected.display().to_string();
        let protected = self.protected.clone();
        let checked = tokio::task::spawn_blocking(move || check(&selected, &protected))
            .await
            .expect("核对新目录的任务不会 panic");
        let new_root = match checked {
            Ok(root) => root,
            Err(refused) => {
                return not_relocated(
                    Some(shown),
                    refused.resolved,
                    RelocateWorkspaceRefusal::NotOpened {
                        reason: refused.reason,
                    },
                );
            }
        };
        let store = self.store.clone();
        let ws_id = workspace_id.to_owned();
        tokio::task::spawn_blocking(move || {
            preview_relocate_checked(&store, &ws_id, &shown, &new_root)
        })
        .await
        .expect("生成重新定位预演的任务不会 panic")
    }

    /// 重新定位不可用工作目录的第二步——核对预演指纹后在单事务内原子更新路径与目录对象身份（票 145、Q3 裁定）。
    pub async fn confirm_relocate_workspace(
        &self,
        workspace_id: &str,
        confirmation: &RelocateConfirmation,
    ) -> RelocateWorkspace {
        let store = self.store.clone();
        let protected = self.protected.clone();
        let ws_id = workspace_id.to_owned();
        let confirmation = confirmation.clone();
        tokio::task::spawn_blocking(move || {
            confirm_relocate_checked(&store, &protected, &ws_id, &confirmation)
        })
        .await
        .expect("提交重新定位的任务不会 panic")
    }

    /// 列出指定项目下全部未移除的 Workspace 及其目录核对结果、活动状态与重新定位连续性（票 145）。
    pub fn list_project_workspaces(
        &self,
        project_id: &str,
    ) -> Result<Vec<ProjectWorkspaceView>, String> {
        let stored = CoreStore::lock(&self.store)?
            .project_workspaces(project_id)
            .map_err(|e| e.to_string())?;
        Ok(stored.into_iter().map(project_workspace_view).collect())
    }

    /// 切换指定 Workspace 的 `AGENTS.md`/`CLAUDE.md` 说明文件加载开关并持久化（票 148）。
    /// 只影响之后受理的新 Run，不修改已在途的 Run；不存在或已移除的 Workspace 明确拒绝。
    pub fn set_workspace_instructions_enabled(
        &self,
        workspace_id: &str,
        enabled: bool,
    ) -> Result<ProjectWorkspaceView, String> {
        let stored = CoreStore::lock(&self.store)?
            .set_workspace_instructions_enabled(workspace_id, enabled)
            .map_err(|e| e.to_string())?;
        Ok(project_workspace_view(stored))
    }

    /// 将一次用户磁盘操作绑定到指定 Workspace（票 145）。等已有的重叠基线扫描结束，再核对仍是登记的目录。
    pub(crate) fn begin_publication_for(
        &self,
        workspace_id: &str,
        writes: &Arc<WriteCoordinator>,
    ) -> Result<Result<(Workspace, DiskPhaseLease), FileRefusal>, String> {
        let Some((workspace, recorded)) = self.registration_of(workspace_id)? else {
            return Ok(Err(FileRefusal::NoWorkspace));
        };
        Ok(publish_registered(workspace, recorded, writes))
    }

    /// 异步路径绑定到指定 Workspace（票 157）：等待重叠基线扫描结束，核对目录可用并返回实时登记身份与发布租约。
    pub(crate) async fn begin_publication_for_async(
        &self,
        workspace_id: &str,
        writes: &Arc<WriteCoordinator>,
    ) -> Result<Result<(Workspace, Option<DirectoryIdentity>, DiskPhaseLease), FileRefusal>, String>
    {
        let Some((workspace, recorded)) = self.registration_of(workspace_id)? else {
            return Ok(Err(FileRefusal::NoWorkspace));
        };
        let publication = writes
            .publish_async(WriteScope::new(&workspace.root_path, recorded))
            .await;
        Ok(available(workspace_view(workspace, recorded))
            .map(|workspace| (workspace, recorded, publication)))
    }

    /// 将一次用户磁盘操作绑定到当前登记。等已有的基线扫描结束，再核对仍是登记的目录。
    pub(crate) fn begin_publication(
        &self,
        writes: &Arc<WriteCoordinator>,
    ) -> Result<Result<(Workspace, DiskPhaseLease), FileRefusal>, String> {
        let Some((workspace, recorded)) = self.current_registration()? else {
            return Ok(Err(FileRefusal::NoWorkspace));
        };
        Ok(publish_registered(workspace, recorded, writes))
    }

    /// 指定 Workspace 的根目录（票 145 多根解析原语）；不存在、已移除或目录此刻不可用时返回拒绝原因。
    pub fn root_of(&self, workspace_id: &str) -> Result<Result<PathBuf, FileRefusal>, String> {
        Ok(self
            .registration_of(workspace_id)?
            .map(|(workspace, recorded)| workspace_view(workspace, recorded))
            .ok_or(FileRefusal::NoWorkspace)
            .and_then(available)
            .map(|workspace| PathBuf::from(workspace.root_path)))
    }

    /// 当前 Workspace 的根目录；没有当前 Workspace 或其目录此刻不可用时为拒绝原因。
    pub fn root(&self) -> Result<Result<PathBuf, FileRefusal>, String> {
        Ok(self
            .current()?
            .ok_or(FileRefusal::NoWorkspace)
            .and_then(available)
            .map(|workspace| PathBuf::from(workspace.root_path)))
    }

    /// 当前 Workspace，以及这次实际读取其目录的结果。
    pub fn current(&self) -> Result<Option<WorkspaceView>, String> {
        Ok(self
            .current_registration()?
            .map(|(workspace, recorded)| workspace_view(workspace, recorded)))
    }

    fn current_registration(
        &self,
    ) -> Result<Option<(Workspace, Option<DirectoryIdentity>)>, String> {
        CoreStore::lock(&self.store)?
            .current_workspace()
            .map_err(|e| format!("读取当前 Workspace 失败：{e}"))
    }

    pub(crate) fn registration_of(
        &self,
        workspace_id: &str,
    ) -> Result<Option<(Workspace, Option<DirectoryIdentity>)>, String> {
        CoreStore::lock(&self.store)?
            .registered_workspace(workspace_id)
            .map_err(|e| format!("读取 Workspace 失败：{e}"))
    }
}

fn publish_registered(
    workspace: Workspace,
    recorded: Option<DirectoryIdentity>,
    writes: &Arc<WriteCoordinator>,
) -> Result<(Workspace, DiskPhaseLease), FileRefusal> {
    let publication = writes.publish(WriteScope::new(&workspace.root_path, recorded));
    available(workspace_view(workspace, recorded)).map(|workspace| (workspace, publication))
}

fn add_workspace_checked(
    store: &Mutex<CoreStore>,
    project_id: &str,
    shown: &str,
    root: &WorkspaceRoot,
) -> AddWorkspace {
    let failed = |reason| {
        not_added(
            Some(shown.to_owned()),
            Some(root.path().to_owned()),
            AddWorkspaceRefusal::NotOpened { reason },
        )
    };
    let (stored, empty) = {
        let mut store = match CoreStore::lock(store) {
            Ok(store) => store,
            Err(detail) => return failed(NotOpenedReason::Store { detail }),
        };
        let empty = match usable(root.path(), Some(root.identity)) {
            Ok(empty) => empty,
            Err(problem) => return failed(directory(problem)),
        };
        match store.add_workspace_to_project(project_id, root) {
            Ok(stored) => (stored, empty),
            Err(e) => {
                return failed(NotOpenedReason::Store {
                    detail: e.to_string(),
                });
            }
        }
    };
    match stored {
        AddWorkspaceStored::Added {
            workspace,
            project,
            became_active,
        } => {
            let project_name = project.project.name.clone();
            let notice = format!(
                "已将工作目录 {} 加入项目 {}",
                workspace.root_path, project_name
            );
            AddWorkspace::Added {
                view: WorkspaceView {
                    workspace,
                    directory: DirectoryState::Available { empty },
                },
                project: project_view(project),
                became_active,
                notice,
            }
        }
        AddWorkspaceStored::AlreadyInProject { workspace, project } => {
            let notice = format!(
                "工作目录 {} 已在当前项目中，已定位到该目录",
                workspace.root_path
            );
            AddWorkspace::AlreadyInProject {
                view: WorkspaceView {
                    workspace,
                    directory: DirectoryState::Available { empty },
                },
                project: project_view(project),
                notice,
            }
        }
        AddWorkspaceStored::BelongsToOtherProject {
            workspace,
            owner_project,
        } => {
            let owner_archived = owner_project.archived_at.is_some();
            let notice = if owner_archived {
                format!(
                    "该目录已归属已归档项目 {}，请先恢复并切换到该项目，不重复登记",
                    owner_project.name
                )
            } else {
                format!(
                    "该目录已登记在项目 {} 中，不能重复添加到当前项目",
                    owner_project.name
                )
            };
            AddWorkspace::BelongsToOtherProject {
                workspace,
                owner_project,
                owner_archived,
                notice,
            }
        }
        AddWorkspaceStored::ProjectNotFound => not_added(
            Some(shown.to_owned()),
            Some(root.path().to_owned()),
            AddWorkspaceRefusal::ProjectNotFound {
                project_id: project_id.to_owned(),
            },
        ),
        AddWorkspaceStored::ProjectArchived(project) => not_added(
            Some(shown.to_owned()),
            Some(root.path().to_owned()),
            AddWorkspaceRefusal::ProjectArchived { project },
        ),
    }
}

fn check_relocate_target(
    store: &Mutex<CoreStore>,
    workspace_id: &str,
) -> Result<(Workspace, Option<DirectoryIdentity>, DirectoryProblem), Box<RelocateWorkspaceRefusal>>
{
    let target = {
        let store = CoreStore::lock(store).map_err(|detail| {
            Box::new(RelocateWorkspaceRefusal::NotOpened {
                reason: NotOpenedReason::Store { detail },
            })
        })?;
        store.relocate_target(workspace_id).map_err(|e| {
            Box::new(RelocateWorkspaceRefusal::NotOpened {
                reason: NotOpenedReason::Store {
                    detail: e.to_string(),
                },
            })
        })?
    };
    let (workspace, recorded) = match target {
        RelocateTarget::Ready {
            workspace,
            recorded,
        } => (workspace, recorded),
        RelocateTarget::NotFound => {
            return Err(Box::new(RelocateWorkspaceRefusal::WorkspaceNotFound {
                workspace_id: workspace_id.to_owned(),
            }));
        }
        RelocateTarget::Removed => {
            return Err(Box::new(RelocateWorkspaceRefusal::WorkspaceRemoved {
                workspace_id: workspace_id.to_owned(),
            }));
        }
        RelocateTarget::ProjectArchived(project) => {
            return Err(Box::new(RelocateWorkspaceRefusal::ProjectArchived {
                project,
            }));
        }
    };
    match directory_state(&workspace.root_path, recorded) {
        DirectoryState::Available { .. } => Err(Box::new(
            RelocateWorkspaceRefusal::WorkspaceStillAvailable {
                root_path: workspace.root_path,
            },
        )),
        DirectoryState::Unavailable { problem } => Ok((workspace, recorded, problem)),
    }
}

fn preview_relocate_checked(
    store: &Mutex<CoreStore>,
    workspace_id: &str,
    shown: &str,
    new_root: &WorkspaceRoot,
) -> RelocateWorkspace {
    let fail = |reason| {
        not_relocated(
            Some(shown.to_owned()),
            Some(new_root.path().to_owned()),
            reason,
        )
    };
    let preview = {
        let store = match CoreStore::lock(store) {
            Ok(store) => store,
            Err(detail) => {
                return fail(RelocateWorkspaceRefusal::NotOpened {
                    reason: NotOpenedReason::Store { detail },
                });
            }
        };
        if let Err(problem) = usable(new_root.path(), Some(new_root.identity)) {
            return fail(RelocateWorkspaceRefusal::NotOpened {
                reason: directory(problem),
            });
        }
        match store.preview_relocate_workspace(workspace_id, new_root) {
            Ok(preview) => preview,
            Err(e) => {
                return fail(RelocateWorkspaceRefusal::NotOpened {
                    reason: NotOpenedReason::Store {
                        detail: e.to_string(),
                    },
                });
            }
        }
    };
    let (workspace, recorded, historical_batch_count) = match preview {
        RelocatePreviewStored::Ready {
            workspace,
            recorded,
            historical_batch_count,
        } => (workspace, recorded, historical_batch_count),
        RelocatePreviewStored::NotFound => {
            return fail(RelocateWorkspaceRefusal::WorkspaceNotFound {
                workspace_id: workspace_id.to_owned(),
            });
        }
        RelocatePreviewStored::Removed => {
            return fail(RelocateWorkspaceRefusal::WorkspaceRemoved {
                workspace_id: workspace_id.to_owned(),
            });
        }
        RelocatePreviewStored::ProjectArchived(project) => {
            return fail(RelocateWorkspaceRefusal::ProjectArchived { project });
        }
        RelocatePreviewStored::AlreadyRegistered {
            workspace,
            owner_project,
        } => {
            let owner_archived = owner_project.archived_at.is_some();
            return fail(RelocateWorkspaceRefusal::AlreadyRegistered {
                workspace,
                owner_project,
                owner_archived,
            });
        }
    };
    let problem = match directory_state(&workspace.root_path, recorded) {
        DirectoryState::Available { .. } => {
            return fail(RelocateWorkspaceRefusal::WorkspaceStillAvailable {
                root_path: workspace.root_path,
            });
        }
        DirectoryState::Unavailable { problem } => problem,
    };
    let same_directory_object = recorded.is_some_and(|old| old == new_root.identity);
    let old_path = workspace.root_path.clone();
    let new_path = new_root.path().to_owned();
    RelocateWorkspace::NeedsConfirmation {
        preview: RelocateWorkspacePreview {
            workspace,
            problem,
            old_path,
            new_path: new_path.clone(),
            same_directory_object,
            original_identity_known: recorded.is_some(),
            historical_batch_count,
            confirmation: RelocateConfirmation {
                new_path,
                identity_fingerprint: identity_fingerprint(new_root.identity),
            },
        },
    }
}

fn confirm_relocate_checked(
    store: &Mutex<CoreStore>,
    protected: &ProtectedDirs,
    workspace_id: &str,
    confirmation: &RelocateConfirmation,
) -> RelocateWorkspace {
    let checked = match check(Path::new(&confirmation.new_path), protected) {
        Ok(root) => root,
        Err(refused) => {
            return not_relocated(
                Some(confirmation.new_path.clone()),
                refused.resolved,
                RelocateWorkspaceRefusal::NotOpened {
                    reason: refused.reason,
                },
            );
        }
    };
    if checked.path() != confirmation.new_path
        || identity_fingerprint(checked.identity()) != confirmation.identity_fingerprint
    {
        return not_relocated(
            Some(confirmation.new_path.clone()),
            Some(checked.path().to_owned()),
            RelocateWorkspaceRefusal::TargetChanged {
                expected_path: confirmation.new_path.clone(),
            },
        );
    }
    let fail = |reason| {
        not_relocated(
            Some(confirmation.new_path.clone()),
            Some(checked.path().to_owned()),
            reason,
        )
    };
    let (committed, empty) = {
        let mut store = match CoreStore::lock(store) {
            Ok(store) => store,
            Err(detail) => {
                return fail(RelocateWorkspaceRefusal::NotOpened {
                    reason: NotOpenedReason::Store { detail },
                });
            }
        };
        let empty = match usable(checked.path(), Some(checked.identity())) {
            Ok(empty) => empty,
            Err(problem) => {
                return fail(RelocateWorkspaceRefusal::NotOpened {
                    reason: directory(problem),
                });
            }
        };
        let result = store.commit_relocate_workspace(workspace_id, &checked, |ws, recorded| {
            match directory_state(&ws.root_path, recorded) {
                DirectoryState::Unavailable { .. } => Ok(()),
                state @ DirectoryState::Available { .. } => Err(state),
            }
        });
        match result {
            Ok(Ok(committed)) => (committed, empty),
            Ok(Err(_)) => {
                let root_path = store
                    .workspace_root(workspace_id)
                    .ok()
                    .flatten()
                    .map(|(p, _)| p)
                    .unwrap_or_default();
                return fail(RelocateWorkspaceRefusal::WorkspaceStillAvailable { root_path });
            }
            Err(e) => {
                return fail(RelocateWorkspaceRefusal::NotOpened {
                    reason: NotOpenedReason::Store {
                        detail: e.to_string(),
                    },
                });
            }
        }
    };
    match committed {
        RelocateCommitStored::Relocated {
            workspace,
            old_path,
            same_directory_object,
            relocation,
        } => {
            let notice = if same_directory_object {
                format!(
                    "已重新定位工作目录到 {}（同一目录对象，定位前的历史改动批次保持可核对恢复）",
                    workspace.root_path
                )
            } else {
                format!(
                    "已重新定位工作目录到 {}（目录对象已变更，定位前的历史改动批次仅保留只读审阅、禁止自动恢复）",
                    workspace.root_path
                )
            };
            RelocateWorkspace::Relocated {
                view: WorkspaceView {
                    workspace,
                    directory: DirectoryState::Available { empty },
                },
                old_path,
                same_directory_object,
                relocation,
                notice,
            }
        }
        RelocateCommitStored::NotFound => fail(RelocateWorkspaceRefusal::WorkspaceNotFound {
            workspace_id: workspace_id.to_owned(),
        }),
        RelocateCommitStored::Removed => fail(RelocateWorkspaceRefusal::WorkspaceRemoved {
            workspace_id: workspace_id.to_owned(),
        }),
        RelocateCommitStored::ProjectArchived(project) => {
            fail(RelocateWorkspaceRefusal::ProjectArchived { project })
        }
        RelocateCommitStored::AlreadyRegistered {
            workspace,
            owner_project,
        } => {
            let owner_archived = owner_project.archived_at.is_some();
            fail(RelocateWorkspaceRefusal::AlreadyRegistered {
                workspace,
                owner_project,
                owner_archived,
            })
        }
    }
}

fn identity_fingerprint(identity: DirectoryIdentity) -> String {
    let volume: String = identity
        .volume
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("{volume}:{}", identity.object)
}

fn project_workspace_view(stored: StoredProjectWorkspace) -> ProjectWorkspaceView {
    ProjectWorkspaceView {
        directory: directory_state(&stored.workspace.root_path, stored.identity),
        workspace: stored.workspace,
        active: stored.active,
        instructions_disabled: stored.instructions_disabled,
        relocation: stored.relocation,
    }
}

fn not_added(
    selected: Option<String>,
    resolved: Option<String>,
    reason: AddWorkspaceRefusal,
) -> AddWorkspace {
    AddWorkspace::NotAdded {
        selected,
        resolved,
        reason,
    }
}

fn not_relocated(
    selected: Option<String>,
    resolved: Option<String>,
    reason: RelocateWorkspaceRefusal,
) -> RelocateWorkspace {
    RelocateWorkspace::NotRelocated {
        selected,
        resolved,
        reason,
    }
}

fn open_notice(opened: &OpenedWorkspace) -> Option<String> {
    if opened.unarchived {
        Some(format!("已从归档恢复项目 {}", opened.project.name))
    } else if opened.switched_project {
        Some(format!("已切换到所属项目 {}", opened.project.name))
    } else {
        None
    }
}

pub(crate) fn project_view(record: ProjectRecord) -> ProjectView {
    let workspaces: Vec<WorkspaceView> = record
        .workspaces
        .into_iter()
        .map(|(workspace, recorded)| workspace_view(workspace, recorded))
        .collect();
    let active_workspace = record
        .project
        .active_workspace_id
        .as_deref()
        .and_then(|active_id| {
            workspaces
                .iter()
                .find(|view| view.workspace.id == active_id)
                .cloned()
        });
    ProjectView {
        project: record.project,
        workspaces,
        active_workspace,
    }
}

fn workspace_view(workspace: Workspace, recorded: Option<DirectoryIdentity>) -> WorkspaceView {
    WorkspaceView {
        directory: directory_state(&workspace.root_path, recorded),
        workspace,
    }
}

fn available(view: WorkspaceView) -> Result<Workspace, FileRefusal> {
    match view.directory {
        DirectoryState::Available { .. } => Ok(view.workspace),
        DirectoryState::Unavailable { problem } => {
            Err(FileRefusal::WorkspaceUnavailable { problem })
        }
    }
}

fn not_opened(selected: Option<String>, refused: Refused) -> OpenWorkspace {
    OpenWorkspace::NotOpened {
        selected,
        resolved: refused.resolved,
        reason: refused.reason,
    }
}

#[cfg(test)]
mod tests;
