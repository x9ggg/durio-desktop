use super::repository_root;
use durio_protocol::git::{GitChange, GitChanges, GitFileStatus, GitTreeEntry};
use git2::{
    Delta, DiffFindOptions, DiffOptions, Error, ErrorCode, Repository, Status, StatusEntry,
    StatusOptions,
};
use std::path::{Path, PathBuf};

pub(super) struct Snapshot {
    pub tree: Vec<GitTreeEntry>,
    pub changes: GitChanges,
    /// index 里有已暂存内容或冲突落在所选 Workspace 之外（[`super::panel::commit_unavailable`]）。
    pub index_outside: bool,
}

pub(super) fn read(
    repo: &Repository,
    workspace: &Path,
    nested: &[String],
) -> Result<Snapshot, Error> {
    let root = repository_root(repo)?;
    let statuses = statuses(repo)?;
    let mut entries = statuses
        .iter()
        .map(|entry| project(&entry, &root, workspace, nested))
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    mark_copies(repo, &root, workspace, &mut entries)?;
    entries.sort_by(|left, right| left.path.cmp(&right.path));
    let mut changes = groups(&statuses, &root, workspace, nested)?;
    changes.conflicts = super::conflicts::read(repo, workspace, nested)?;
    mark_staged_copies(&mut changes.staged, &entries);
    Ok(Snapshot {
        tree: entries,
        changes,
        index_outside: super::panel::index_outside(&statuses, &root, workspace),
    })
}

fn mark_staged_copies(staged: &mut [GitChange], tree: &[GitTreeEntry]) {
    for change in staged {
        if tree
            .iter()
            .any(|entry| entry.path == change.path && entry.status == GitFileStatus::Copied)
        {
            change.status = GitFileStatus::Copied;
        }
    }
}

pub(super) fn statuses(repo: &Repository) -> Result<git2::Statuses<'_>, Error> {
    let mut options = StatusOptions::new();
    options
        .include_untracked(true)
        .recurse_untracked_dirs(true)
        .include_ignored(false)
        .exclude_submodules(true)
        .renames_head_to_index(true)
        .renames_index_to_workdir(true)
        .update_index(false);
    repo.statuses(Some(&mut options))
}

fn groups(
    statuses: &git2::Statuses<'_>,
    root: &Path,
    workspace: &Path,
    nested: &[String],
) -> Result<GitChanges, Error> {
    let mut groups = GitChanges::default();
    for entry in statuses
        .iter()
        .filter(|entry| !entry.status().is_conflicted())
    {
        let staged = entry.head_to_index();
        let unstaged = entry.index_to_workdir();
        let partial = staged.is_some() && unstaged.is_some();
        append_change(&mut groups.staged, staged, partial, root, workspace, nested)?;
        let target = if entry.status().is_wt_new() {
            &mut groups.untracked
        } else {
            &mut groups.unstaged
        };
        append_change(target, unstaged, partial, root, workspace, nested)?;
    }
    Ok(groups)
}

fn append_change(
    target: &mut Vec<GitChange>,
    delta: Option<git2::DiffDelta<'_>>,
    partially_staged: bool,
    root: &Path,
    workspace: &Path,
    nested: &[String],
) -> Result<(), Error> {
    let Some(delta) = delta else { return Ok(()) };
    let path = delta
        .new_file()
        .path()
        .ok_or_else(|| Error::from_str("Git 改动缺少路径"))?;
    if let Some(path) = workspace_path(path, root, workspace, nested)? {
        target.push(GitChange {
            path,
            status: delta_status(delta.status()),
            partially_staged,
        });
    }
    Ok(())
}

/// git 改动类型到文件状态的唯一映射（状态分组与提交历史共用）；复制与类型变化都按修改呈现，复制另由
/// `mark_copies` 按 index 对 HEAD 的复制检测标出。
pub(super) fn delta_status(delta: Delta) -> GitFileStatus {
    match delta {
        Delta::Added => GitFileStatus::Added,
        Delta::Deleted => GitFileStatus::Deleted,
        Delta::Renamed => GitFileStatus::Renamed,
        Delta::Untracked => GitFileStatus::Untracked,
        _ => GitFileStatus::Modified,
    }
}

fn mark_copies(
    repo: &Repository,
    root: &Path,
    workspace: &Path,
    entries: &mut [GitTreeEntry],
) -> Result<(), Error> {
    let head = match repo.head() {
        Ok(head) => head.peel_to_tree()?,
        Err(error) if error.code() == ErrorCode::UnbornBranch => return Ok(()),
        Err(error) => return Err(error),
    };
    let mut options = DiffOptions::new();
    options.include_unmodified(true);
    let mut diff = repo.diff_tree_to_index(Some(&head), None, Some(&mut options))?;
    // 该标志包含 FIND_COPIES；重命名已由 status 判定，这里只补充仍为 Added 的复制条目。
    diff.find_similar(Some(DiffFindOptions::new().copies_from_unmodified(true)))?;
    for delta in diff
        .deltas()
        .filter(|delta| delta.status() == Delta::Copied)
    {
        mark_copy(entries, &delta, root, workspace);
    }
    Ok(())
}

fn mark_copy(
    entries: &mut [GitTreeEntry],
    delta: &git2::DiffDelta<'_>,
    root: &Path,
    workspace: &Path,
) {
    let Some(path) = delta.new_file().path() else {
        return;
    };
    let absolute = root.join(path);
    let Ok(relative) = absolute.strip_prefix(workspace) else {
        return;
    };
    if let Some(entry) = entries
        .iter_mut()
        .find(|entry| Path::new(&entry.path) == relative && entry.status == GitFileStatus::Added)
    {
        entry.status = GitFileStatus::Copied;
    }
}

fn project(
    entry: &StatusEntry<'_>,
    root: &Path,
    workspace: &Path,
    nested: &[String],
) -> Result<Option<GitTreeEntry>, Error> {
    Ok(
        workspace_path(&destination(entry)?, root, workspace, nested)?.map(|path| GitTreeEntry {
            path,
            status: letter(entry.status()),
        }),
    )
}

pub(super) fn workspace_path(
    path: &Path,
    root: &Path,
    workspace: &Path,
    nested: &[String],
) -> Result<Option<String>, Error> {
    let absolute = root.join(path);
    let Ok(relative) = absolute.strip_prefix(workspace) else {
        return Ok(None);
    };
    if nested.iter().any(|path| relative.starts_with(path)) {
        return Ok(None);
    }
    let path = relative
        .to_str()
        .ok_or_else(|| Error::from_str("Git 文件路径不是有效 UTF-8"))?;
    Ok(Some(path.to_owned()))
}

fn destination(entry: &StatusEntry<'_>) -> Result<PathBuf, Error> {
    let delta = entry.index_to_workdir().or_else(|| entry.head_to_index());
    if let Some(path) = delta.and_then(|delta| delta.new_file().path().map(Path::to_path_buf)) {
        return Ok(path);
    }
    entry.path().map(PathBuf::from)
}

fn letter(status: Status) -> GitFileStatus {
    [
        (Status::CONFLICTED, GitFileStatus::Conflict),
        (
            Status::WT_DELETED | Status::INDEX_DELETED,
            GitFileStatus::Deleted,
        ),
        (
            Status::WT_RENAMED | Status::INDEX_RENAMED,
            GitFileStatus::Renamed,
        ),
        (Status::INDEX_NEW, GitFileStatus::Added),
        (Status::WT_NEW, GitFileStatus::Untracked),
    ]
    .into_iter()
    .find_map(|(flags, letter)| status.intersects(flags).then_some(letter))
    .unwrap_or(GitFileStatus::Modified)
}
