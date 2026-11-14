use super::{discover, nested, read_error, real_path, repository_root, status};
use crate::blob_store::hex;
use crate::review::{current_side, object_side, text_side};
use crate::workspace_files::{Directory, RegisteredRoot};
use durio_protocol::app::{DiffSide, ObjectVersion};
use durio_protocol::git::{GitComparison, GitDiff};
use git2::{Error, ErrorCode, Repository};
use sha2::{Digest, Sha256};
use std::path::{Component, Path, PathBuf};

pub(super) fn read(
    registered: &RegisteredRoot,
    path: &str,
    comparison: GitComparison,
) -> Result<GitDiff, Error> {
    let opened = registered.open().map_err(read_error)?;
    let workspace = real_path(Path::new(&registered.path))?;
    let repo = discover(&workspace)?.ok_or_else(|| Error::from_str("不是 git 仓库"))?;
    let relative = scoped_path(&repo, &workspace, path)?;
    Ok(GitDiff {
        path: path.into(),
        comparison,
        baseline: baseline(&repo, &relative, comparison)?,
        current: current(&repo, &relative, opened, path, comparison)?,
    })
}

pub(super) fn scoped_path(
    repo: &Repository,
    workspace: &Path,
    path: &str,
) -> Result<PathBuf, Error> {
    validate_path(path)?;
    let nested = nested::with_gitlinks(nested::repositories(workspace)?, repo, workspace)?;
    if nested.iter().any(|root| Path::new(path).starts_with(root)) {
        return Err(Error::from_str("嵌套仓库不提供 Git Diff"));
    }
    let root = repository_root(repo)?;
    let relative = workspace.strip_prefix(root).map_err(read_error)?.join(path);
    if repo.status_file(&relative)?.is_ignored() {
        return Err(Error::from_str("忽略的文件不提供 Git Diff"));
    }
    Ok(relative)
}

fn validate_path(path: &str) -> Result<(), Error> {
    if path.is_empty()
        || Path::new(path)
            .components()
            .any(|part| !matches!(part, Component::Normal(name) if name != ".git"))
    {
        return Err(Error::from_str(
            "Git Diff 路径必须是 Workspace 内的普通相对路径",
        ));
    }
    Ok(())
}

fn baseline(repo: &Repository, path: &Path, comparison: GitComparison) -> Result<DiffSide, Error> {
    let path = baseline_path(repo, path, comparison)?;
    match comparison {
        GitComparison::WorktreeToIndex => index(repo, &path),
        GitComparison::IndexToHead | GitComparison::WorktreeToHead => head(repo, &path),
    }
}

fn baseline_path(
    repo: &Repository,
    path: &Path,
    comparison: GitComparison,
) -> Result<PathBuf, Error> {
    let statuses = status::statuses(repo)?;
    let index = if comparison == GitComparison::IndexToHead {
        path.to_owned()
    } else {
        rename_source(
            statuses.iter().filter_map(|entry| entry.index_to_workdir()),
            path,
        )
    };
    if comparison == GitComparison::WorktreeToIndex {
        Ok(index)
    } else {
        Ok(rename_source(
            statuses.iter().filter_map(|entry| entry.head_to_index()),
            &index,
        ))
    }
}

pub(super) fn rename_source<'a>(
    deltas: impl Iterator<Item = git2::DiffDelta<'a>>,
    path: &Path,
) -> PathBuf {
    deltas
        .filter(|delta| delta.status() == git2::Delta::Renamed)
        .find(|delta| delta.new_file().path() == Some(path))
        .and_then(|delta| delta.old_file().path().map(Path::to_owned))
        .unwrap_or_else(|| path.to_owned())
}

fn current(
    repo: &Repository,
    relative: &Path,
    opened: Directory,
    path: &str,
    comparison: GitComparison,
) -> Result<DiffSide, Error> {
    if comparison == GitComparison::IndexToHead {
        return index(repo, relative);
    }
    let (side, _) = current_side(&Ok(opened), path);
    Ok(side)
}

fn head(repo: &Repository, path: &Path) -> Result<DiffSide, Error> {
    let Some(tree) = head_tree(repo)? else {
        return Ok(absent());
    };
    match tree.get_path(path) {
        Ok(entry) => blob(repo, entry.id(), entry.filemode() as u32),
        Err(error) if error.code() == ErrorCode::NotFound => Ok(absent()),
        Err(error) => Err(error),
    }
}

fn head_tree(repo: &Repository) -> Result<Option<git2::Tree<'_>>, Error> {
    match repo.head() {
        Ok(head) => head.peel_to_tree().map(Some),
        Err(error) if error.code() == ErrorCode::UnbornBranch => Ok(None),
        Err(error) => Err(error),
    }
}

fn index(repo: &Repository, path: &Path) -> Result<DiffSide, Error> {
    let index = repo.index()?;
    if index.conflict_get(path).is_ok() {
        return Err(Error::from_str("文件尚有合并冲突，没有单一的 index 版本"));
    }
    match index.get_path(path, 0) {
        Some(entry) => blob(repo, entry.id, entry.mode),
        None => Ok(absent()),
    }
}

pub(super) fn absent() -> DiffSide {
    object_side(ObjectVersion::Absent)
}

pub(super) fn blob(repo: &Repository, id: git2::Oid, mode: u32) -> Result<DiffSide, Error> {
    let blob = repo.find_blob(id)?;
    let bytes = blob.content();
    if mode == 0o120000 {
        let target = std::str::from_utf8(bytes).map_err(read_error)?.to_owned();
        return Ok(object_side(ObjectVersion::Symlink { target }));
    }
    Ok(file_side(bytes))
}

fn file_side(bytes: &[u8]) -> DiffSide {
    let version = ObjectVersion::File {
        sha256: hex(&Sha256::digest(bytes)),
        size: bytes.len() as u64,
    };
    text_side(version, bytes.into())
}
