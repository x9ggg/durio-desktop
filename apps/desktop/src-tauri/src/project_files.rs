//! 文件树、用户文件操作、快速打开与全局搜索（票 52、票 146；票 22「文件树」「用户文件操作」「快速打开、搜索」）。
//!
//! 目录列出与用户文件操作显式按 `workspace_id` 经 `Workbench::root_of` 与 `begin_publication_for` 执行；
//! 快速打开与全局搜索支持 `SearchScope::CurrentWorkspace`（默认）与 `SearchScope::WholeProject`，
//! 跨根累加总上限并逐条标注来源 Workspace，不可用 Workspace 记入诚实跳过清单。
//! 遍历按目录现状进行，不建索引；忽略规则是各 Workspace 内的 `.gitignore`／`.ignore` 与
//! `.git/info/exclude`（不要求是 Git 仓库），另有 durio 默认排除 `node_modules`；`.git` 从不列出、遍历或搜索。
//! 链接不跟随。用户文件操作以宿主身份执行：操作前核对路径上仍是列出时的对象、目标不存在才新建或改名（不覆盖），
//! 删除移到废纸篓；先登记意图再记录实际结果，登记失败时不操作。

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use durio_platform::{DirectoryIdentity, Identified, Platform};
use durio_protocol::app::{
    DirectoryState, EntryKind, FileOperation, FileOperationOutcome, FileProblem, FileRefusal,
    ListDirectory, ListFiles, ListedFile, SearchOutcome, SearchQuery, SearchScope,
    SkippedWorkspace, TreeEntry, UnreadablePath,
};
use ignore::{DirEntry, WalkBuilder};

use crate::editor::unreadable;
use crate::store::CoreStore;
use crate::workspace::{Workbench, access_problem};
use crate::write_lease::WriteCoordinator;

mod batch;
pub(crate) mod search;

/// 把一个路径移到废纸篓；产品中是平台接缝，测试中可替换。
pub type Trash = Box<dyn Fn(&Path) -> io::Result<()> + Send + Sync>;

/// 搜索的上限（票 23）。
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub matches: u64,
    pub files: usize,
    pub time: Duration,
}

pub const SEARCH_LIMITS: Limits = Limits {
    matches: 10_000,
    files: 2_000,
    time: Duration::from_secs(30),
};

/// 快速打开的文件清单上限（票 23：树与监听 ≤ 100,000 文件）。
pub const FILE_LIST_LIMIT: usize = 100_000;

/// 文件树每层显示的上限（票 23）。
const TREE_ENTRY_LIMIT: usize = 2_000;

/// durio 默认排除的目录名（「包含忽略文件」时不排除）。
const DEFAULT_EXCLUDED: &str = "node_modules";

pub struct ProjectFiles {
    workbench: Arc<Workbench>,
    writes: Arc<WriteCoordinator>,
    trash: Trash,
}

impl ProjectFiles {
    pub fn new(workbench: Arc<Workbench>, writes: Arc<WriteCoordinator>, trash: Trash) -> Self {
        Self {
            workbench,
            writes,
            trash,
        }
    }

    /// 列出目录 `path`（相对当前活动 Workspace 根目录，空串为根目录）的一层。`Err` 只表示核心库读取失败。
    #[cfg(test)]
    pub fn list_directory(&self, path: &str) -> Result<ListDirectory, String> {
        self.list_directory_in(None, path)
    }

    /// 列出指定 Workspace（缺省时为当前活动 Workspace）下目录 `path` 的一层（票 146、票 158）。
    pub fn list_directory_in(
        &self,
        workspace_id: Option<&str>,
        path: &str,
    ) -> Result<ListDirectory, String> {
        let root = match workspace_id {
            Some(id) => self.workbench.root_of(id)?,
            None => self.workbench.root()?,
        };
        let sub_workspaces = match &root {
            Ok(root) => self.sub_workspaces_under(root)?,
            Err(_) => HashMap::new(),
        };
        let listed = root
            .and_then(|root| list(&root, path, &sub_workspaces))
            .map(|(entries, total, unnamed)| ListDirectory::Listed {
                path: path.to_owned(),
                entries,
                total,
                unnamed,
            });
        Ok(listed.unwrap_or_else(|reason| ListDirectory::NotListed {
            path: path.to_owned(),
            reason,
        }))
    }

    /// 收集严格位于 `root` 之下的已登记（未软移除）子 Workspace 映射：`canonical_root_path -> workspace_id`。
    fn sub_workspaces_under(&self, root: &Path) -> Result<HashMap<PathBuf, String>, String> {
        let active = self.workbench.active_registrations()?;
        let mut map = HashMap::new();
        for ws in active {
            let other = PathBuf::from(&ws.root_path);
            if other != root && other.starts_with(root) {
                map.entry(other).or_insert(ws.id);
            }
        }
        Ok(map)
    }

    /// 快速打开的文件清单（默认当前 Workspace）。
    #[cfg(test)]
    pub fn list_files(&self) -> Result<ListFiles, String> {
        self.list_files_in(None)
    }

    /// 按范围列出快速打开文件清单（票 146）：支持当前 Workspace 或整个项目。
    pub fn list_files_in(&self, scope: Option<&SearchScope>) -> Result<ListFiles, String> {
        self.list_files_in_up_to(scope, FILE_LIST_LIMIT)
    }

    /// 至多 `limit` 个文件的清单（默认当前 Workspace）。
    #[cfg(test)]
    pub fn list_files_up_to(&self, limit: usize) -> Result<ListFiles, String> {
        self.list_files_in_up_to(None, limit)
    }

    /// 按范围列出至多 `limit` 个文件，跨根累计上限并如实列出不可用跳过根（票 146）。
    pub fn list_files_in_up_to(
        &self,
        scope: Option<&SearchScope>,
        limit: usize,
    ) -> Result<ListFiles, String> {
        Ok(match self.resolve_scope(scope)? {
            Ok(resolved) => files_across(&resolved.roots, resolved.skipped, limit),
            Err(reason) => ListFiles::NotListed { reason },
        })
    }

    /// 全局搜索（不含替换；支持单根与整个项目范围）。
    pub fn search(&self, query: &SearchQuery) -> Result<SearchOutcome, String> {
        self.search_within(query, SEARCH_LIMITS)
    }

    /// 按给定上限搜索（上限跨根累加）。
    pub fn search_within(
        &self,
        query: &SearchQuery,
        limits: Limits,
    ) -> Result<SearchOutcome, String> {
        Ok(match self.resolve_scope(query.scope.as_ref())? {
            Ok(resolved) => search::run(
                &resolved.roots,
                resolved.skipped,
                query,
                limits,
                self.workbench.protected(),
            ),
            Err(reason) => SearchOutcome::Refused { reason },
        })
    }

    /// 解析搜索／快速打开／全局替换范围：返回可遍历的根集合与不可用而被诚实跳过的 Workspace 清单。
    pub(crate) fn resolve_scope(
        &self,
        scope: Option<&SearchScope>,
    ) -> Result<Result<ResolvedScope, FileRefusal>, String> {
        match scope {
            None => {
                let Some(view) = self.workbench.current()? else {
                    return Ok(Err(FileRefusal::NoWorkspace));
                };
                match view.directory {
                    DirectoryState::Available { .. } => {
                        let label = self.label_for_workspace(
                            &view.workspace.project_id,
                            &view.workspace.id,
                            &view.workspace.root_path,
                        )?;
                        Ok(Ok(ResolvedScope {
                            roots: vec![ScopedRoot {
                                workspace_id: view.workspace.id,
                                workspace_label: label,
                                root: PathBuf::from(view.workspace.root_path),
                            }],
                            skipped: Vec::new(),
                        }))
                    }
                    DirectoryState::Unavailable { problem } => {
                        Ok(Err(FileRefusal::WorkspaceUnavailable { problem }))
                    }
                }
            }
            Some(SearchScope::CurrentWorkspace { workspace_id }) => {
                let root = match self.workbench.root_of(workspace_id)? {
                    Ok(root) => root,
                    Err(reason) => return Ok(Err(reason)),
                };
                let project_id = CoreStore::lock(self.workbench.store())?
                    .registered_workspace(workspace_id)
                    .map_err(|e| format!("读取 Workspace 失败：{e}"))?
                    .map(|(ws, _)| ws.project_id);
                let root_str = root.to_string_lossy().into_owned();
                let label = match project_id {
                    Some(pid) => self.label_for_workspace(&pid, workspace_id, &root_str)?,
                    None => basename_label(&root_str),
                };
                Ok(Ok(ResolvedScope {
                    roots: vec![ScopedRoot {
                        workspace_id: workspace_id.clone(),
                        workspace_label: label,
                        root,
                    }],
                    skipped: Vec::new(),
                }))
            }
            Some(SearchScope::WholeProject { project_id }) => {
                let workspaces = match self.workbench.list_project_workspaces(project_id) {
                    Ok(items) => items,
                    Err(detail) => {
                        let projects = self.workbench.list_projects(true)?;
                        if !projects.iter().any(|p| p.project.id == *project_id) {
                            return Ok(Err(FileRefusal::NoWorkspace));
                        }
                        return Err(detail);
                    }
                };
                if workspaces.is_empty() {
                    return Ok(Err(FileRefusal::NoWorkspace));
                }
                let labels = workspace_labels(
                    workspaces
                        .iter()
                        .map(|w| (w.workspace.id.as_str(), w.workspace.root_path.as_str())),
                );
                let mut roots = Vec::new();
                let mut skipped = Vec::new();
                for item in workspaces {
                    let workspace_label = labels
                        .get(&item.workspace.id)
                        .cloned()
                        .unwrap_or_else(|| basename_label(&item.workspace.root_path));
                    match item.directory {
                        DirectoryState::Available { .. } => {
                            roots.push(ScopedRoot {
                                workspace_id: item.workspace.id,
                                workspace_label,
                                root: PathBuf::from(item.workspace.root_path),
                            });
                        }
                        DirectoryState::Unavailable { problem } => {
                            skipped.push(SkippedWorkspace {
                                workspace_id: item.workspace.id,
                                workspace_label,
                                root_path: item.workspace.root_path,
                                problem,
                            });
                        }
                    }
                }
                Ok(Ok(ResolvedScope { roots, skipped }))
            }
        }
    }

    fn label_for_workspace(
        &self,
        project_id: &str,
        workspace_id: &str,
        root_path: &str,
    ) -> Result<String, String> {
        let Ok(workspaces) = self.workbench.list_project_workspaces(project_id) else {
            return Ok(basename_label(root_path));
        };
        let labels = workspace_labels(
            workspaces
                .iter()
                .map(|w| (w.workspace.id.as_str(), w.workspace.root_path.as_str())),
        );
        Ok(labels
            .get(workspace_id)
            .cloned()
            .unwrap_or_else(|| basename_label(root_path)))
    }

    /// 执行一次用户文件操作（默认当前 Workspace）。只有返回 `Done` 时磁盘有变化。`Err` 只表示核心库读取失败。
    #[cfg(test)]
    pub fn perform(&self, operation: &FileOperation) -> Result<FileOperationOutcome, String> {
        self.perform_in(None, operation)
    }

    /// 在指定 Workspace（缺省时为当前活动 Workspace）中执行一次用户文件操作（票 146、票 158）。
    pub fn perform_in(
        &self,
        workspace_id: Option<&str>,
        operation: &FileOperation,
    ) -> Result<FileOperationOutcome, String> {
        let publication = match workspace_id {
            Some(id) => self.workbench.begin_publication_for(id, &self.writes)?,
            None => self.workbench.begin_publication(&self.writes)?,
        };
        let (workspace, _publication) = match publication {
            Ok(writable) => writable,
            Err(reason) => return Ok(FileOperationOutcome::Refused { reason }),
        };
        let root = PathBuf::from(&workspace.root_path);
        match self.plan(&workspace.id, &root, operation)? {
            Ok(planned) => {
                Ok(self.recorded(&workspace.id, operation, || self.execute(&root, planned)))
            }
            Err(outcome) => Ok(outcome),
        }
    }

    /// 核对一次操作：路径与名称有效、所在目录的真实路径在 Workspace 内且不在禁区、要改名／移动／删除的仍是
    /// 列出时的对象且不破坏已登记子 Workspace。通过时返回要做的事；否则是不操作的结果。
    fn plan(
        &self,
        workspace_id: &str,
        root: &Path,
        operation: &FileOperation,
    ) -> Result<Result<Planned, FileOperationOutcome>, String> {
        match operation {
            FileOperation::CreateFile { parent, name } => {
                Ok(self.place(root, parent, name).map(Planned::CreateFile))
            }
            FileOperation::CreateDirectory { parent, name } => {
                Ok(self.place(root, parent, name).map(Planned::CreateDirectory))
            }
            FileOperation::Rename { path, object, name } => {
                self.plan_rename(workspace_id, root, path, object, name)
            }
            FileOperation::Move {
                path,
                object,
                target_dir,
            } => self
                .plan_move(workspace_id, root, path, object, target_dir, None, None)
                .map(|res| res.map(|(planned, _)| planned)),
            FileOperation::Delete { path, object } => {
                self.plan_delete(workspace_id, root, path, object)
            }
        }
    }

    /// 同一目录内改名：原位置仍是列出时的对象、不是已登记子 Workspace 根，新名称有效。
    fn plan_rename(
        &self,
        workspace_id: &str,
        root: &Path,
        path: &str,
        object: &str,
        name: &str,
    ) -> Result<Result<Planned, FileOperationOutcome>, String> {
        let (from, is_dir) = match self.existing_with_kind(root, path, object) {
            Ok(found) => found,
            Err(outcome) => return Ok(Err(outcome)),
        };
        if let Some(sub_ws) = self.conflicting_sub_workspace(workspace_id, &from, is_dir)? {
            return Ok(Err(FileOperationOutcome::SubWorkspaceRoot {
                path: path.to_owned(),
                workspace_id: sub_ws,
            }));
        }
        let name = match single_name(name) {
            Ok(name) => name,
            Err(outcome) => return Ok(Err(outcome)),
        };
        let to = from.with_file_name(name);
        Ok(Ok(Planned::Rename { from, to }))
    }

    /// 移到废纸篓：原位置仍是列出时的对象、不是已登记子 Workspace 根。
    fn plan_delete(
        &self,
        workspace_id: &str,
        root: &Path,
        path: &str,
        object: &str,
    ) -> Result<Result<Planned, FileOperationOutcome>, String> {
        let (from, is_dir) = match self.existing_with_kind(root, path, object) {
            Ok(found) => found,
            Err(outcome) => return Ok(Err(outcome)),
        };
        if let Some(sub_ws) = self.conflicting_sub_workspace(workspace_id, &from, is_dir)? {
            return Ok(Err(FileOperationOutcome::SubWorkspaceRoot {
                path: path.to_owned(),
                workspace_id: sub_ws,
            }));
        }
        Ok(Ok(Planned::Delete(from)))
    }

    /// 同一 Workspace 内跨目录移动（票 158）：核对源对象身份（symlink 不跟随）、子 Workspace 保护、
    /// 目标目录路径不经 symlink 逃出根且不在禁区、目标目录身份未变化、拒绝空操作（同父目录）与循环移动。
    #[allow(clippy::too_many_arguments)]
    fn plan_move(
        &self,
        workspace_id: &str,
        root: &Path,
        path: &str,
        object: &str,
        target_dir: &str,
        expected_target_object: Option<&str>,
        expected_target_identity: Option<DirectoryIdentity>,
    ) -> Result<Result<(Planned, VerifiedTargetDir), FileOperationOutcome>, String> {
        let rel_src = match relative(path) {
            Some(rel) => rel,
            None => return Ok(Err(invalid())),
        };
        let (Some(src_parent), Some(src_name)) = (rel_src.parent(), rel_src.file_name()) else {
            return Ok(Err(invalid()));
        };
        let src_parent_real = match self.checked_dir(root, src_parent, src_name) {
            Ok(dir) => dir,
            Err(outcome) => return Ok(Err(outcome)),
        };
        let from = src_parent_real.join(src_name);
        if self.workbench.protected().holds(&from) {
            return Ok(Err(FileOperationOutcome::Refused {
                reason: FileRefusal::ControlData,
            }));
        }
        let src_meta = match std::fs::symlink_metadata(&from) {
            Ok(meta) if object_id(&meta) == object => meta,
            _ => {
                return Ok(Err(FileOperationOutcome::Changed {
                    path: path.to_owned(),
                }));
            }
        };
        // `symlink_metadata().file_type().is_dir()` 对 symlink 为 false：移动源 symlink 只移动链接本身。
        let is_real_dir = src_meta.file_type().is_dir();
        if let Some(sub_ws) = self.conflicting_sub_workspace(workspace_id, &from, is_real_dir)? {
            return Ok(Err(FileOperationOutcome::SubWorkspaceRoot {
                path: path.to_owned(),
                workspace_id: sub_ws,
            }));
        }
        let target = match self.resolve_target_dir(
            root,
            target_dir,
            expected_target_object,
            expected_target_identity,
        ) {
            Ok(target) => target,
            Err(outcome) => return Ok(Err(outcome)),
        };
        if target.real == src_parent_real {
            return Ok(Err(FileOperationOutcome::SameParent {
                path: path.to_owned(),
                target_dir: target_dir.to_owned(),
            }));
        }
        if is_real_dir {
            let from_canon = std::fs::canonicalize(&from).unwrap_or_else(|_| from.clone());
            if target.real == from_canon || target.real.starts_with(&from_canon) {
                return Ok(Err(FileOperationOutcome::IntoSelfOrDescendant {
                    path: path.to_owned(),
                    target_dir: target_dir.to_owned(),
                }));
            }
        }
        let to = target.real.join(src_name);
        if self.workbench.protected().holds(&to) {
            return Ok(Err(FileOperationOutcome::Refused {
                reason: FileRefusal::ControlData,
            }));
        }
        if !to.starts_with(root) {
            return Ok(Err(FileOperationOutcome::OutsideWorkspace {
                path: to.display().to_string(),
            }));
        }
        Ok(Ok((Planned::Move { from, to }, target)))
    }

    /// 核对目标目录：相对路径有效、沿途任意 symlink 均不逃出 Workspace 根且不在禁区、目标是真实目录，
    /// 若提供了预期对象／目录身份则核对未发生变化。
    fn resolve_target_dir(
        &self,
        root: &Path,
        target_dir: &str,
        expected_object: Option<&str>,
        expected_identity: Option<DirectoryIdentity>,
    ) -> Result<VerifiedTargetDir, FileOperationOutcome> {
        let rel = relative(target_dir).ok_or_else(invalid)?;
        let real = self.resolve_target_path(
            root,
            rel,
            target_dir,
            expected_object.is_some() || expected_identity.is_some(),
        )?;
        let meta = std::fs::metadata(&real).map_err(|e| FileOperationOutcome::Refused {
            reason: unreadable(&e),
        })?;
        if !meta.is_dir() {
            return Err(FileOperationOutcome::TargetNotDirectory {
                target_dir: target_dir.to_owned(),
            });
        }
        let current_object = object_id(&meta);
        if let Some(expected) = expected_object
            && current_object != expected
        {
            return Err(FileOperationOutcome::Changed {
                path: target_dir.to_owned(),
            });
        }
        let current_identity = match durio_platform::current().directory_identity(&real, &meta) {
            Ok(Identified::Directory(id)) => Some(id),
            _ => None,
        };
        if let Some(expected_id) = expected_identity
            && current_identity != Some(expected_id)
        {
            return Err(FileOperationOutcome::Changed {
                path: target_dir.to_owned(),
            });
        }
        Ok(VerifiedTargetDir {
            real,
            object: current_object,
            identity: current_identity,
        })
    }

    /// 逐分量解析目标目录路径，确保路径上任一 symlink 均不逃出 `root` 且不进入禁区。
    fn resolve_target_path(
        &self,
        root: &Path,
        rel: &Path,
        target_dir: &str,
        expect_existing: bool,
    ) -> Result<PathBuf, FileOperationOutcome> {
        let mut cursor = root.to_path_buf();
        let mut resolved = root
            .canonicalize()
            .map_err(|e| FileOperationOutcome::Refused {
                reason: unreadable(&e),
            })?;
        for component in rel.components() {
            cursor.push(component);
            resolved = match cursor.canonicalize() {
                Ok(step_real) => {
                    if self.workbench.protected().holds(&step_real) {
                        return Err(FileOperationOutcome::Refused {
                            reason: FileRefusal::ControlData,
                        });
                    }
                    if !step_real.starts_with(root) {
                        return Err(FileOperationOutcome::OutsideWorkspace {
                            path: step_real.display().to_string(),
                        });
                    }
                    step_real
                }
                Err(e) => {
                    if e.kind() == io::ErrorKind::NotFound && expect_existing {
                        return Err(FileOperationOutcome::Changed {
                            path: target_dir.to_owned(),
                        });
                    }
                    return Err(FileOperationOutcome::Refused {
                        reason: unreadable(&e),
                    });
                }
            };
        }
        if self.workbench.protected().holds(&resolved) {
            return Err(FileOperationOutcome::Refused {
                reason: FileRefusal::ControlData,
            });
        }
        if !resolved.starts_with(root) {
            return Err(FileOperationOutcome::OutsideWorkspace {
                path: resolved.display().to_string(),
            });
        }
        Ok(resolved)
    }

    /// 检查真实目录 `from` 是否本身为（或包含）另一个未软移除的已登记 Workspace 根目录。
    fn conflicting_sub_workspace(
        &self,
        current_workspace_id: &str,
        from: &Path,
        is_real_dir: bool,
    ) -> Result<Option<String>, String> {
        if !is_real_dir {
            return Ok(None);
        }
        let from_canon = std::fs::canonicalize(from).unwrap_or_else(|_| from.to_path_buf());
        let active = self.workbench.active_registrations()?;
        for ws in active {
            if ws.id == current_workspace_id {
                continue;
            }
            let other_root = Path::new(&ws.root_path);
            if other_root == from_canon || other_root.starts_with(&from_canon) {
                return Ok(Some(ws.id));
            }
        }
        Ok(None)
    }

    /// 目录 `parent` 中名为 `name` 的新位置。
    fn place(
        &self,
        root: &Path,
        parent: &str,
        name: &str,
    ) -> Result<PathBuf, FileOperationOutcome> {
        let name = single_name(name)?;
        let parent = relative(parent).ok_or_else(invalid)?;
        self.inside(root, parent, name.as_ref())
    }

    /// 列出时看到的那个对象此刻的位置及其是否为真实目录（不跟随链接）。
    fn existing_with_kind(
        &self,
        root: &Path,
        path: &str,
        object: &str,
    ) -> Result<(PathBuf, bool), FileOperationOutcome> {
        let rel = relative(path).ok_or_else(invalid)?;
        let (Some(parent), Some(name)) = (rel.parent(), rel.file_name()) else {
            return Err(invalid());
        };
        let at = self.inside(root, parent, name)?;
        match std::fs::symlink_metadata(&at) {
            Ok(metadata) if object_id(&metadata) == object => {
                Ok((at, metadata.file_type().is_dir()))
            }
            _ => Err(FileOperationOutcome::Changed {
                path: path.to_owned(),
            }),
        }
    }

    /// 根目录下的目录 `parent` 的真实路径：解析链接后在 Workspace 内、不在禁区。
    fn checked_dir(
        &self,
        root: &Path,
        parent: &Path,
        name: &OsStr,
    ) -> Result<PathBuf, FileOperationOutcome> {
        let real = real_dir(root, parent).map_err(|e| FileOperationOutcome::Refused {
            reason: unreadable(&e),
        })?;
        if self.workbench.protected().holds(&real) {
            return Err(FileOperationOutcome::Refused {
                reason: FileRefusal::ControlData,
            });
        }
        if !real.starts_with(root) {
            return Err(FileOperationOutcome::OutsideWorkspace {
                path: real.join(name).display().to_string(),
            });
        }
        Ok(real)
    }

    /// 根目录下的目录 `parent` 中 `name` 的真实位置：目录解析链接后在 Workspace 内、不在禁区。
    fn inside(
        &self,
        root: &Path,
        parent: &Path,
        name: &OsStr,
    ) -> Result<PathBuf, FileOperationOutcome> {
        let real = self.checked_dir(root, parent, name)?;
        Ok(real.join(name))
    }

    /// 登记意图，执行 `act`，再记录结果。登记失败时不执行；结果没能记下只报告（记录里结果未知）。
    fn recorded(
        &self,
        workspace: &str,
        operation: &FileOperation,
        act: impl FnOnce() -> FileOperationOutcome,
    ) -> FileOperationOutcome {
        let store = self.workbench.store();
        let begun = CoreStore::lock(store).and_then(|mut s| {
            s.begin_file_operation(workspace, operation)
                .map_err(|e| e.to_string())
        });
        let id = match begun {
            Ok(id) => id,
            Err(e) => {
                return FileOperationOutcome::Refused {
                    reason: FileRefusal::NotRecorded {
                        detail: format!("没能登记这次文件操作：{e}"),
                    },
                };
            }
        };
        let outcome = act();
        let ended = CoreStore::lock(store).and_then(|mut s| {
            s.end_file_operation(id, &outcome)
                .map_err(|e| e.to_string())
        });
        if let Err(e) = ended {
            eprintln!("[durio] 文件操作记录 {id} 的结果没有记下（结果未知）：{e}");
        }
        outcome
    }

    fn execute(&self, root: &Path, planned: Planned) -> FileOperationOutcome {
        let (result, at, previous) = match planned {
            Planned::CreateFile(at) => (create_file(&at), at, None),
            Planned::CreateDirectory(at) => (std::fs::create_dir(&at), at, None),
            Planned::Rename { from, to } | Planned::Move { from, to } => (
                durio_platform::current().rename_exclusive(&from, &to),
                to,
                Some(from.display().to_string()),
            ),
            Planned::Delete(at) => ((self.trash)(&at), at, None),
        };
        let path = relative_to(root, &at);
        match result {
            Ok(()) => FileOperationOutcome::Done {
                path,
                absolute: at.display().to_string(),
                previous,
            },
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                FileOperationOutcome::Exists { path }
            }
            Err(e) => FileOperationOutcome::Failed {
                problem: access_problem(&e),
            },
        }
    }
}

/// 根目录下目录 `parent` 的真实路径（跟随链接）：文件树操作的对象在它里面，对象本身不跟随。执行与解读结果未知的
/// 操作记录（[`crate::store`]）共用这一解析。
pub(crate) fn real_dir(root: &Path, parent: &Path) -> io::Result<PathBuf> {
    root.join(parent).canonicalize()
}

/// 核对通过的目标目录身份（用于批量移动逐项临发布复核，票 158）。
#[derive(Debug, Clone)]
struct VerifiedTargetDir {
    real: PathBuf,
    object: String,
    identity: Option<DirectoryIdentity>,
}

/// 核对通过、要执行的操作（都是真实路径）。
enum Planned {
    CreateFile(PathBuf),
    CreateDirectory(PathBuf),
    Rename { from: PathBuf, to: PathBuf },
    Move { from: PathBuf, to: PathBuf },
    Delete(PathBuf),
}

fn invalid() -> FileOperationOutcome {
    FileOperationOutcome::Refused {
        reason: FileRefusal::InvalidPath,
    }
}

/// 新建空文件；已存在时失败（`AlreadyExists`），不覆盖。
fn create_file(at: &Path) -> io::Result<()> {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(at)
        .map(drop)
}

/// 一个目录项的名称：非空、不含 `/`、不是 `.` 或 `..`。
fn single_name(name: &str) -> Result<&str, FileOperationOutcome> {
    let mut components = Path::new(name).components();
    match (components.next(), components.next()) {
        (Some(Component::Normal(_)), None) if !name.contains('/') => Ok(name),
        _ => Err(invalid()),
    }
}

/// 相对根目录的路径：只由普通分量组成（空串为根目录本身）；绝对路径、`.`、`..` 都不是。
pub(crate) fn relative(path: &str) -> Option<&Path> {
    let path = Path::new(path);
    path.components()
        .all(|c| matches!(c, Component::Normal(_)))
        .then_some(path)
}

/// 路径上对象的身份：所在设备与卷内编号。原路径上换成另一个对象时不同。
fn object_id(metadata: &std::fs::Metadata) -> String {
    format!("{}:{}", metadata.dev(), metadata.ino())
}

/// `path` 相对 `root` 的 `/` 分隔形式。
pub(crate) fn relative_to(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

/// 列出 `root` 下的目录 `path` 的一层：目录在前、自然排序，至多 [`TREE_ENTRY_LIMIT`] 项。
fn list(
    root: &Path,
    path: &str,
    sub_workspaces: &HashMap<PathBuf, String>,
) -> Result<(Vec<TreeEntry>, u64, u64), FileRefusal> {
    let (rel, real) = folder(root, path)?;
    let shown = visible(root, rel);
    let check_subs = !sub_workspaces.is_empty();
    let (mut entries, mut unnamed) = (Vec::new(), 0);
    for item in std::fs::read_dir(&real).map_err(|e| unreadable(&e))? {
        let item = item.map_err(|e| unreadable(&e))?;
        let name = item.file_name();
        let Some(text) = name.to_str() else {
            unnamed += 1;
            continue;
        };
        if text == ".git" {
            continue;
        }
        let metadata = item.metadata().map_err(|e| unreadable(&e))?;
        let entry_kind = kind(&metadata.file_type());
        let sub_workspace_id = if check_subs && entry_kind == EntryKind::Directory {
            let candidate = real.join(text);
            sub_workspaces.get(&candidate).cloned().or_else(|| {
                candidate
                    .canonicalize()
                    .ok()
                    .and_then(|canon| sub_workspaces.get(&canon).cloned())
            })
        } else {
            None
        };
        entries.push(TreeEntry {
            name: text.to_owned(),
            path: rel.join(text).to_string_lossy().into_owned(),
            kind: entry_kind,
            ignored: !shown.contains(&name),
            object: object_id(&metadata),
            sub_workspace_id,
        });
    }
    entries.sort_by(tree_order);
    let total = entries.len() as u64;
    entries.truncate(TREE_ENTRY_LIMIT);
    Ok((entries, total, unnamed))
}

/// 树能列出的目录：相对路径有效，路径上没有经链接到别处（树不展开链接），且是目录。
fn folder<'a>(root: &Path, path: &'a str) -> Result<(&'a Path, PathBuf), FileRefusal> {
    let rel = relative(path).ok_or(FileRefusal::InvalidPath)?;
    let dir = root.join(rel);
    let real = dir.canonicalize().map_err(|e| unreadable(&e))?;
    if real != dir {
        return Err(FileRefusal::InvalidPath);
    }
    if !real.is_dir() {
        return Err(FileRefusal::NotAFile);
    }
    Ok((rel, real))
}

fn kind(file_type: &std::fs::FileType) -> EntryKind {
    if file_type.is_symlink() {
        EntryKind::Link
    } else if file_type.is_dir() {
        EntryKind::Directory
    } else if file_type.is_file() {
        EntryKind::File
    } else {
        EntryKind::Other
    }
}

/// 目录 `rel` 中没有被忽略规则与默认排除命中的项的名称：从根目录按同一规则只沿这条路径遍历到这一层。
fn visible(root: &Path, rel: &Path) -> HashSet<OsString> {
    let depth = rel.components().count();
    let target = root.join(rel);
    let along = target.clone();
    let mut builder = walker(root, false, move |e| {
        e.depth() > depth || along.starts_with(e.path())
    });
    builder.max_depth(Some(depth + 1));
    builder
        .build()
        .filter_map(Result::ok)
        .filter(|e| e.depth() == depth + 1)
        .map(|e| e.file_name().to_owned())
        .collect()
}

/// 遍历 `root` 的规则：显示点文件；Workspace 内的忽略文件（不要求 Git 仓库，不读全局配置与上级目录）；
/// 不跟随链接；`.git` 从不进入；`include_ignored` 时不按忽略规则与默认排除过滤。按名称排序。
/// `also` 是调用方另加的进入条件。
pub(crate) fn walker(
    root: &Path,
    include_ignored: bool,
    also: impl Fn(&DirEntry) -> bool + Send + Sync + 'static,
) -> WalkBuilder {
    let mut builder = WalkBuilder::new(root);
    builder
        .hidden(false)
        .parents(false)
        .git_global(false)
        .require_git(false)
        .follow_links(false)
        .ignore(!include_ignored)
        .git_ignore(!include_ignored)
        .git_exclude(!include_ignored)
        .sort_by_file_name(|a, b| a.cmp(b))
        .filter_entry(move |e| {
            let name = e.file_name();
            name != ".git" && (include_ignored || name != DEFAULT_EXCLUDED) && also(e)
        });
    builder
}

pub(crate) struct ScopedRoot {
    pub(crate) workspace_id: String,
    pub(crate) workspace_label: String,
    pub(crate) root: PathBuf,
}

pub(crate) struct ResolvedScope {
    pub(crate) roots: Vec<ScopedRoot>,
    pub(crate) skipped: Vec<SkippedWorkspace>,
}

/// 从一组 `(workspace_id, root_path)` 生成可读且无冲突的来源标签：默认取末级目录名，同名时向上补齐父目录段。
fn workspace_labels<'a>(
    workspaces: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> HashMap<String, String> {
    let items: Vec<(&str, &str)> = workspaces.into_iter().collect();
    let mut depths: HashMap<&str, usize> = items.iter().map(|(id, _)| (*id, 1usize)).collect();
    loop {
        let mut groups: HashMap<String, Vec<(&str, &str)>> = HashMap::new();
        for &(id, root) in &items {
            let depth = depths[id];
            groups
                .entry(suffix_label(root, depth))
                .or_default()
                .push((id, root));
        }
        let mut widened = false;
        for group in groups.values() {
            if group.len() <= 1 {
                continue;
            }
            for &(id, root) in group {
                let max_depth = path_segments(root).len().max(1);
                let depth = depths.get_mut(id).expect("depth present");
                if *depth < max_depth {
                    *depth += 1;
                    widened = true;
                }
            }
        }
        if !widened {
            return items
                .into_iter()
                .map(|(id, root)| (id.to_owned(), suffix_label(root, depths[id])))
                .collect();
        }
    }
}

fn path_segments(root: &str) -> Vec<&str> {
    Path::new(root)
        .components()
        .filter_map(|c| match c {
            Component::Normal(part) => part.to_str(),
            _ => None,
        })
        .collect()
}

fn basename_label(root: &str) -> String {
    suffix_label(root, 1)
}

fn suffix_label(root: &str, depth: usize) -> String {
    let parts = path_segments(root);
    if parts.is_empty() {
        return root.to_owned();
    }
    let start = parts.len().saturating_sub(depth.max(1));
    parts[start..].join("/")
}

/// 快速打开的多根清单：跨全部可用根依次遍历普通文件与链接，总上限 `limit` 跨根累加，
/// 不可用 Workspace 诚实列入 `skipped_workspaces`。
fn files_across(
    roots: &[ScopedRoot],
    skipped_workspaces: Vec<SkippedWorkspace>,
    limit: usize,
) -> ListFiles {
    let (mut files, mut unreadable) = (Vec::new(), Vec::new());
    'roots: for scoped in roots {
        for entry in walker(&scoped.root, false, |_| true).build() {
            if files.len() > limit {
                break 'roots;
            }
            match entry {
                Ok(entry) if is_listed_file(&entry) => files.push(ListedFile {
                    workspace_id: scoped.workspace_id.clone(),
                    workspace_label: scoped.workspace_label.clone(),
                    path: relative_to(&scoped.root, entry.path()),
                }),
                Ok(_) => {}
                Err(e) => unreadable.push(walk_failure(scoped, &e)),
            }
        }
    }
    let truncated = files.len() > limit;
    files.truncate(limit);
    ListFiles::Listed {
        files,
        truncated,
        unreadable,
        skipped_workspaces,
    }
}

fn is_listed_file(entry: &DirEntry) -> bool {
    entry
        .file_type()
        .is_some_and(|t| t.is_file() || t.is_symlink())
}

/// 遍历中读不到的项：来源 Workspace、路径（相对根目录）与原因。
pub(crate) fn walk_failure(scoped: &ScopedRoot, error: &ignore::Error) -> UnreadablePath {
    let path = failed_path(error).map_or_else(String::new, |p| relative_to(&scoped.root, p));
    let problem = error.io_error().map(os_error).map_or_else(
        || FileProblem::Other {
            detail: error.to_string(),
        },
        access_problem,
    );
    UnreadablePath {
        workspace_id: scoped.workspace_id.clone(),
        workspace_label: scoped.workspace_label.clone(),
        path,
        problem,
    }
}

/// 遍历库把目录读取失败包成 walkdir 的错误，系统错误码在里面一层。
fn os_error(error: &io::Error) -> &io::Error {
    error
        .get_ref()
        .and_then(|inner| inner.downcast_ref::<walkdir::Error>())
        .and_then(walkdir::Error::io_error)
        .unwrap_or(error)
}

fn failed_path(error: &ignore::Error) -> Option<&Path> {
    match error {
        ignore::Error::WithPath { path, .. } => Some(path),
        ignore::Error::WithDepth { err, .. } | ignore::Error::WithLineNumber { err, .. } => {
            failed_path(err)
        }
        _ => None,
    }
}

/// 树的顺序：目录在前；同类按自然顺序（数字按数值、字母不分大小写），完全相同时按原字节。
fn tree_order(a: &TreeEntry, b: &TreeEntry) -> Ordering {
    let not_folder = |e: &TreeEntry| e.kind != EntryKind::Directory;
    not_folder(a)
        .cmp(&not_folder(b))
        .then_with(|| natural(&a.name, &b.name))
        .then_with(|| a.name.cmp(&b.name))
}

/// 自然顺序：连续数字按数值比较，其余字符不分大小写比较；一方是另一方的前缀时短的在前。
fn natural(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (chunks(a), chunks(b));
    loop {
        let order = match (a.next(), b.next()) {
            (Some(x), Some(y)) => compare_chunk(x, y),
            (x, y) => return x.is_some().cmp(&y.is_some()),
        };
        if order.is_ne() {
            return order;
        }
    }
}

/// 把名称切成连续数字与连续非数字的片段。
fn chunks(name: &str) -> impl Iterator<Item = &str> {
    let mut rest = name;
    std::iter::from_fn(move || {
        let digit = rest.chars().next()?.is_ascii_digit();
        let end = rest
            .find(|c: char| c.is_ascii_digit() != digit)
            .unwrap_or(rest.len());
        let (chunk, tail) = rest.split_at(end);
        rest = tail;
        Some(chunk)
    })
}

fn compare_chunk(x: &str, y: &str) -> Ordering {
    let numeric = |s: &str| s.starts_with(|c: char| c.is_ascii_digit());
    if numeric(x) && numeric(y) {
        let (x, y) = (x.trim_start_matches('0'), y.trim_start_matches('0'));
        return x.len().cmp(&y.len()).then_with(|| x.cmp(y));
    }
    x.to_lowercase().cmp(&y.to_lowercase())
}

#[cfg(test)]
mod tests;
