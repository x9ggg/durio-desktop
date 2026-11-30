//! 项目 Git 读取的宿主入口；不启动项目程序。
use durio_protocol::git::{GitComparison, GitDiff, GitHead, GitRepository, GitTreeStatus};
use git2::{Error, ErrorClass, ErrorCode, Repository, RepositoryOpenFlags};
use std::path::{Path, PathBuf};

mod branches;
mod capture;
pub use branches::{
    new_branch, switch_blockers, switch_target, tracked_branch, workspace_branches,
};
mod conflicts;
mod diff;
mod history;
pub use history::workspace_history;
mod nested;
mod observation;
mod panel;
mod status;
mod upstream;
pub use capture::capture_head;
pub(crate) use panel::{IndexChange, commit_identity, staging_targets};

pub(crate) use conflicts::{InProgress, in_progress};
pub(crate) use observation::{Snapshot, effects, observe};

pub(crate) fn workspace_in_progress(
    workbench: &crate::workspace::Workbench,
    workspace_id: &str,
) -> Result<InProgress, String> {
    let root = workspace_root(workbench, workspace_id)?;
    in_progress(&root).map_err(|error| error.to_string())
}

/// Workspace 递归监听以外还需要监听的 Git 元数据根。
pub(crate) fn metadata_paths(workspace: &Path) -> Result<Vec<PathBuf>, Error> {
    let workspace = real_path(workspace)?;
    let Some(repo) = discover(&workspace)? else {
        return Ok(Vec::new());
    };
    let mut paths = [repo.path(), repo.commondir()]
        .into_iter()
        .map(real_path)
        .collect::<Result<Vec<_>, _>>()?;
    paths.retain(|path| !path.starts_with(&workspace));
    paths.sort();
    paths.dedup();
    Ok(outermost_paths(paths))
}

fn outermost_paths(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    for path in paths {
        if !roots.iter().any(|root| path.starts_with(root)) {
            roots.push(path);
        }
    }
    roots
}

pub fn workspace_status(
    workbench: &crate::workspace::Workbench,
    workspace_id: &str,
) -> Result<GitTreeStatus, String> {
    let root = workspace_root(workbench, workspace_id)?;
    Ok(tree_status(&root))
}

pub fn workspace_diff(
    workbench: &crate::workspace::Workbench,
    workspace_id: &str,
    path: &str,
    comparison: GitComparison,
) -> Result<GitDiff, String> {
    let root = workspace_registered_root(workbench, workspace_id)?;
    diff::read(&root, path, comparison).map_err(|error| error.to_string())
}

pub(crate) fn workspace_discard_preview(
    workbench: &crate::workspace::Workbench,
    workspace_id: &str,
    path: &str,
) -> Result<durio_protocol::git_panel::GitDiscardPreview, String> {
    let root = workspace_registered_root(workbench, workspace_id)?;
    panel::discard_preview(&root, path).map_err(|error| error.to_string())
}

/// 按显式 `workspace_id` 解析未移除且目录可用的 Workspace 登记根（票 147，不校验单例 `current_workspace`）。
fn workspace_registered_root(
    workbench: &crate::workspace::Workbench,
    workspace_id: &str,
) -> Result<crate::workspace_files::RegisteredRoot, String> {
    let (workspace, identity) = crate::store::CoreStore::lock(workbench.store())?
        .registered_workspace(workspace_id)
        .map_err(|error| error.to_string())?
        .ok_or("Workspace 不存在或已移除")?;
    match crate::workspace::directory_state(&workspace.root_path, identity) {
        durio_protocol::app::DirectoryState::Available { .. } => {
            Ok(crate::workspace_files::RegisteredRoot {
                path: workspace.root_path,
                identity,
            })
        }
        other => Err(format!("Workspace 不可读：{other:?}")),
    }
}

/// 按显式 `workspace_id` 经 `Workbench::root_of` 校验 `removed_at IS NULL` 且 `Available`（票 147）。
pub(super) fn workspace_root(
    workbench: &crate::workspace::Workbench,
    workspace_id: &str,
) -> Result<PathBuf, String> {
    match workbench.root_of(workspace_id)? {
        Ok(path) => Ok(path),
        Err(durio_protocol::app::FileRefusal::NoWorkspace) => {
            Err("Workspace 不存在或已移除".into())
        }
        Err(durio_protocol::app::FileRefusal::WorkspaceUnavailable { problem }) => {
            Err(format!("Workspace 不可读：{problem:?}"))
        }
        Err(other) => Err(format!("Workspace 不可读：{other:?}")),
    }
}

pub fn refresh_workspace(
    workbench: &crate::workspace::Workbench,
    files: &crate::file_watch::FileWatch,
    workspace_id: &str,
) -> Result<GitTreeStatus, String> {
    let status = workspace_status(workbench, workspace_id)?;
    match sync_workspace_git_watch(workbench, files, workspace_id)? {
        Some(durio_protocol::app::WatchState::Unavailable { detail, .. }) => {
            Ok(GitTreeStatus::Failed {
                detail: format!("Git 状态监听不可用：{detail}"),
            })
        }
        _ => Ok(status),
    }
}

/// 仅同步 `workspace_id` 对应的外部 Git 元数据监听，不覆盖同项目其他根的监听（票 147；
/// 与票 146 多根 `FileWatch` 合并时，直接在此处调用按 `workspace_id` 刷新外部 Git 元数据监听的原语）。
fn sync_workspace_git_watch(
    workbench: &crate::workspace::Workbench,
    files: &crate::file_watch::FileWatch,
    workspace_id: &str,
) -> Result<Option<durio_protocol::app::WatchState>, String> {
    let current = workbench.current()?;
    let Some(view) = current
        .as_ref()
        .filter(|view| view.workspace.id == workspace_id)
    else {
        return Ok(None);
    };
    Ok(Some(files.follow(Some(view))))
}

pub fn root_to_open(
    workbench: &crate::workspace::Workbench,
    workspace_id: &str,
) -> Result<PathBuf, String> {
    match workspace_status(workbench, workspace_id)? {
        GitTreeStatus::Ready { repository, .. } => Ok(PathBuf::from(repository.root)),
        other => Err(format!("仓库根不可用：{other:?}")),
    }
}

pub fn tree_status(workspace: &Path) -> GitTreeStatus {
    read_tree(workspace).unwrap_or_else(|error| GitTreeStatus::Failed {
        detail: error.to_string(),
    })
}

fn read_tree(workspace: &Path) -> Result<GitTreeStatus, Error> {
    let workspace = real_path(workspace)?;
    let nested = nested::repositories(&workspace)?;
    let Some(repo) = discover(&workspace)? else {
        return Ok(GitTreeStatus::NotRepository { nested });
    };
    read_repository(&repo, &workspace, nested)
}

fn read_repository(
    repo: &Repository,
    workspace: &Path,
    nested: Vec<String>,
) -> Result<GitTreeStatus, Error> {
    let nested = nested::with_gitlinks(nested, repo, workspace)?;
    let status = status::read(repo, workspace, &nested)?;
    Ok(GitTreeStatus::Ready {
        repository: Box::new(repository_status(repo, workspace, &status)?),
        entries: status.tree,
        changes: Box::new(status.changes),
        nested,
    })
}

/// Git index 的最小长度：12 字节头部加 20 字节 SHA-1 校验和。
const INDEX_MIN_LEN: u64 = 32;

/// 各读取路径第一次打开 index 的地方（状态、diff、放弃预览经 [`nested::with_gitlinks`]，进行中操作经
/// [`conflicts::unresolved`]）都经这里，index 无效时原因因此一致（票 111）；之后同一 Repository 取的是已读入的 index。
fn read_index(repo: &Repository) -> Result<git2::Index, Error> {
    repo.index().map_err(|error| index_error(repo, error))
}

/// libgit2 读 index 时先打开文件并从文件尾取 20 字节校验和；打不开（票 111）或文件短于此（票 106）时，
/// 它都报成「no longer exists」。只按 index 文件的实际情况改写原因，不依赖 libgit2 的报错文本。
fn index_error(repo: &Repository, error: Error) -> Error {
    if error.class() != ErrorClass::Index {
        return error;
    }
    let path = repo.path().join("index");
    let reason = match std::fs::File::open(&path).map(|file| file.metadata()) {
        Err(open) if open.kind() == std::io::ErrorKind::PermissionDenied => {
            format!("index 文件无法读取：'{}' 没有读权限", path.display())
        }
        Ok(Ok(metadata)) if metadata.len() < INDEX_MIN_LEN => format!(
            "index 文件内容无效：'{}' 只有 {} 字节，短于 Git index 的最小长度",
            path.display(),
            metadata.len()
        ),
        _ => return error,
    };
    Error::new(error.code(), error.class(), reason)
}

fn repository_status(
    repo: &Repository,
    workspace: &Path,
    status: &status::Snapshot,
) -> Result<GitRepository, Error> {
    let root = repository_root(repo)?;
    let operation = observation::operation(repo)?;
    let writes_unavailable = writes_unavailable(&root, workspace);
    let head = read_head(repo)?;
    // `read_head` 已交回 HEAD 的其他读取错误；这里 HEAD 读不出只剩未出生分支，没有提交。
    let branch_commit = match head {
        GitHead::Branch { .. } => repo.head().ok().and_then(|head| head.target()),
        GitHead::Detached { .. } => None,
    };
    Ok(GitRepository {
        root: root.display().to_string(),
        root_above_workspace: root != workspace,
        commit_unavailable: panel::commit_unavailable(
            repo,
            status,
            operation,
            &writes_unavailable,
        )?,
        writes_unavailable,
        linked_worktree: repo.is_worktree(),
        head,
        branch_commit: branch_commit.map(|commit| commit.to_string()),
        upstream: upstream::read(repo)?,
        operation,
        index_locked: repo
            .path()
            .join("index.lock")
            .try_exists()
            .map_err(read_error)?,
    })
}

/// 面板写操作能否从所选 Workspace 执行：子目录 Workspace 的执行边界够不到上级的仓库元数据（票 93／96／99 实测，
/// git 在边界内读不到当前目录），所以引导打开仓库根。文件动作、CommitBox、BranchPicker、继续与中止和派发前预检都取这一处。
fn writes_unavailable(root: &Path, workspace: &Path) -> Option<String> {
    (root != workspace)
        .then(|| "仓库根在上级，执行边界够不到仓库元数据；请改为打开仓库根后操作".to_owned())
}

fn real_path(path: &Path) -> Result<PathBuf, Error> {
    path.canonicalize().map_err(read_error)
}

fn read_error(error: impl std::fmt::Display) -> Error {
    Error::from_str(&error.to_string())
}

fn has_marker(path: &Path) -> Result<bool, Error> {
    match std::fs::symlink_metadata(path.join(".git")) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(read_error(error)),
    }
}

/// 不接受环境变量的仓库路由；遇到损坏的 .git 必须报错，不能悄悄继续发现上级仓库。
pub(crate) fn discover(workspace: &Path) -> Result<Option<Repository>, Error> {
    for parent in workspace.ancestors() {
        if has_marker(parent)? {
            return open_repository(parent, workspace).map(Some);
        }
    }
    Ok(None)
}

fn open_repository(at: &Path, workspace: &Path) -> Result<Repository, Error> {
    let repo = Repository::open_ext(at, RepositoryOpenFlags::NO_SEARCH, &[] as &[&str])?;
    if !workspace.starts_with(repository_root(&repo)?) {
        return Err(Error::from_str("Repository 的工作目录不包含所选 Workspace"));
    }
    Ok(repo)
}

fn repository_root(repo: &Repository) -> Result<PathBuf, Error> {
    real_path(
        repo.workdir()
            .ok_or_else(|| Error::from_str("Repository 没有工作目录"))?,
    )
}

fn read_head(repo: &Repository) -> Result<GitHead, Error> {
    match repo.head() {
        Ok(head) => resolved_head(repo, &head),
        Err(error) if error.code() == ErrorCode::UnbornBranch => unborn_head(repo),
        Err(error) => Err(error),
    }
}

fn resolved_head(repo: &Repository, head: &git2::Reference<'_>) -> Result<GitHead, Error> {
    if repo.head_detached()? {
        let sha = head
            .target()
            .ok_or_else(|| Error::from_str("HEAD 没有提交"))?
            .to_string();
        Ok(GitHead::Detached { sha })
    } else {
        branch_head(Some(head.name()?))
    }
}

fn unborn_head(repo: &Repository) -> Result<GitHead, Error> {
    branch_head(repo.find_reference("HEAD")?.symbolic_target()?)
}

fn branch_head(name: Option<&str>) -> Result<GitHead, Error> {
    let name = name
        .and_then(|name| name.strip_prefix("refs/heads/"))
        .ok_or_else(|| Error::from_str("HEAD 分支名不是有效 UTF-8 分支引用"))?;
    Ok(GitHead::Branch {
        name: name.to_owned(),
    })
}

#[cfg(test)]
mod branch_tests;
#[cfg(test)]
mod conflict_tests;
#[cfg(test)]
mod diff_tests;
#[cfg(test)]
mod history_tests;
#[cfg(test)]
mod linked_worktree_tests;
#[cfg(test)]
mod tests;
