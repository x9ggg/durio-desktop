use super::{read_error, repository_root, status::workspace_path};
use durio_protocol::git::{GitConflict, GitConflictKind};
use git2::{Error, IndexConflict, Repository};
use std::path::Path;

pub(super) fn read(
    repo: &Repository,
    workspace: &Path,
    nested: &[String],
) -> Result<Vec<GitConflict>, Error> {
    let root = repository_root(repo)?;
    let index = repo.index()?;
    let mut conflicts = Vec::new();
    for entry in index.conflicts()? {
        if let Some(conflict) = project(repo, &entry?, &root, workspace, nested)? {
            conflicts.push(conflict);
        }
    }
    conflicts.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(conflicts)
}

fn project(
    repo: &Repository,
    entry: &IndexConflict,
    root: &Path,
    workspace: &Path,
    nested: &[String],
) -> Result<Option<GitConflict>, Error> {
    let first = entry
        .our
        .as_ref()
        .or(entry.their.as_ref())
        .or(entry.ancestor.as_ref())
        .ok_or_else(|| Error::from_str("Git 未合并条目没有冲突阶段"))?;
    let path = std::str::from_utf8(&first.path).map_err(read_error)?;
    let Some(path) = workspace_path(Path::new(path), root, workspace, nested)? else {
        return Ok(None);
    };
    Ok(Some(GitConflict {
        path,
        kind: kind(entry)?,
        binary: binary(repo, entry)?,
    }))
}

fn kind(entry: &IndexConflict) -> Result<GitConflictKind, Error> {
    use GitConflictKind::*;
    match (&entry.ancestor, &entry.our, &entry.their) {
        (Some(_), Some(_), Some(_)) => Ok(BothModified),
        (None, Some(_), Some(_)) => Ok(BothAdded),
        (Some(_), None, Some(_)) => Ok(DeletedByUs),
        (Some(_), Some(_), None) => Ok(DeletedByThem),
        (Some(_), None, None) => Ok(BothDeleted),
        (None, Some(_), None) => Ok(AddedByUs),
        (None, None, Some(_)) => Ok(AddedByThem),
        (None, None, None) => Err(Error::from_str("Git 未合并条目没有冲突阶段")),
    }
}

fn binary(repo: &Repository, entry: &IndexConflict) -> Result<bool, Error> {
    let mut binary = false;
    for stage in [&entry.ancestor, &entry.our, &entry.their]
        .into_iter()
        .flatten()
    {
        binary |= repo.find_blob(stage.id)?.is_binary();
    }
    Ok(binary)
}
