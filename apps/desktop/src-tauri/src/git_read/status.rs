use super::repository_root;
use durio_protocol::git::{GitFileStatus, GitTreeEntry};
use git2::{
    Delta, DiffFindOptions, DiffOptions, Error, ErrorCode, Repository, Status, StatusEntry,
    StatusOptions,
};
use std::path::{Path, PathBuf};

pub(super) fn entries(
    repo: &Repository,
    workspace: &Path,
    nested: &[String],
) -> Result<Vec<GitTreeEntry>, Error> {
    let root = repository_root(repo)?;
    let mut options = StatusOptions::new();
    options
        .include_untracked(true)
        .recurse_untracked_dirs(true)
        .include_ignored(false)
        .exclude_submodules(true)
        .renames_head_to_index(true)
        .renames_index_to_workdir(true)
        .update_index(false);
    let statuses = repo.statuses(Some(&mut options))?;
    let mut entries = statuses
        .iter()
        .map(|entry| project(&entry, &root, workspace, nested))
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    mark_copies(repo, &root, workspace, &mut entries)?;
    entries.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(entries)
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
    let absolute = root.join(destination(entry)?);
    let Ok(relative) = absolute.strip_prefix(workspace) else {
        return Ok(None);
    };
    if nested.iter().any(|path| relative.starts_with(path)) {
        return Ok(None);
    }
    let path = relative
        .to_str()
        .ok_or_else(|| Error::from_str("Git 文件路径不是有效 UTF-8"))?;
    Ok(Some(GitTreeEntry {
        path: path.to_owned(),
        status: letter(entry.status()),
    }))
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
