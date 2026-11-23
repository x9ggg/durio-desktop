use super::{discover, read_error, real_path, repository_root, status::workspace_path};
use durio_protocol::git::{GitConflict, GitConflictKind};
use durio_protocol::git_effects::GitOperation;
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

/// 整个 Repository 的进行中操作与未解决冲突；不按 Workspace 子路径过滤（票 95：子目录的空列表不代表全仓库已解决）。
pub(crate) struct InProgress {
    pub(crate) operation: Option<GitOperation>,
    /// 子目录 Workspace 时引导打开仓库根（[`super::writes_unavailable`]）。
    pub(crate) writes_unavailable: Option<String>,
    pub(crate) unresolved: usize,
    pub(crate) merge_message: Option<String>,
}

pub(crate) fn in_progress(workspace: &Path) -> Result<InProgress, Error> {
    let workspace = real_path(workspace)?;
    let repo = discover(&workspace)?.ok_or_else(|| Error::from_str("不是 Git 仓库"))?;
    let operation = super::observation::operation(&repo)?;
    Ok(InProgress {
        operation,
        writes_unavailable: super::writes_unavailable(&repository_root(&repo)?, &workspace),
        unresolved: unresolved(&repo)?,
        merge_message: merge_message(&repo, operation)?,
    })
}

/// 整个 Repository 尚未解决的未合并条目数；继续与提交的门控共用这一处，不按 Workspace 过滤（票 95）。
pub(super) fn unresolved(repo: &Repository) -> Result<usize, Error> {
    Ok(super::read_index(repo)?.conflicts()?.count())
}

/// git 为 merge 准备好的信息，去掉注释行（`# Conflicts:` 等），与经编辑器提交时 git 的默认清理一致。
fn merge_message(
    repo: &Repository,
    operation: Option<GitOperation>,
) -> Result<Option<String>, Error> {
    if operation != Some(GitOperation::Merge) {
        return Ok(None);
    }
    Ok(Some(git2::message_prettify(repo.message()?, Some(b'#'))?))
}
