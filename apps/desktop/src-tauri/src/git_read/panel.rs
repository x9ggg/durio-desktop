//! 面板按文件操作所需的只读路径关系；不执行 Git。
use super::{diff, discover, read_error, real_path, repository_root, status};
use crate::{review, workspace_files::RegisteredRoot};
use durio_protocol::app::{DiskObject, ObjectVersion};
use durio_protocol::git_effects::GitOperation;
use durio_protocol::git_panel::{GitDiscardEffect, GitDiscardPreview};
use git2::Error;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
pub(crate) enum IndexChange {
    Stage,
    Unstage,
}

/// 重命名的整文件暂存动作包含旧/新两条路径；两者都必须属于当前 Workspace。
pub(crate) fn staging_targets(
    workspace: &Path,
    path: &str,
    change: IndexChange,
) -> Result<Vec<String>, Error> {
    let workspace = real_path(workspace)?;
    let repo = discover(&workspace)?.ok_or_else(|| Error::from_str("不是 Git 仓库"))?;
    let relative = diff::scoped_path(&repo, &workspace, path)?;
    let source = original_path(&repo, &relative, change)?;
    let mut paths = Vec::new();
    if source != relative {
        paths.push(rename_source_in_workspace(&repo, &workspace, &source)?);
    }
    paths.push(path.to_owned());
    Ok(paths)
}

fn original_path(
    repo: &git2::Repository,
    relative: &Path,
    change: IndexChange,
) -> Result<PathBuf, Error> {
    let statuses = status::statuses(repo)?;
    let deltas = statuses.iter().filter_map(|entry| match change {
        IndexChange::Stage => entry.index_to_workdir(),
        IndexChange::Unstage => entry.head_to_index(),
    });
    Ok(diff::rename_source(deltas, relative))
}

fn rename_source_in_workspace(
    repo: &git2::Repository,
    workspace: &Path,
    source: &Path,
) -> Result<String, Error> {
    let root = repository_root(repo)?;
    let absolute = root.join(source);
    let path = absolute
        .strip_prefix(workspace)
        .map_err(|_| Error::from_str("重命名来源不在当前 Workspace；请改为打开仓库根后操作"))?;
    let path = path
        .to_str()
        .ok_or_else(|| Error::from_str("重命名来源不是有效 UTF-8"))?;
    diff::scoped_path(repo, workspace, path)?;
    Ok(path.to_owned())
}

/// CommitBox 此刻能否提交（票 96）：随状态下发，派发前预检取同一结论。提交原样提交整个 index（票 96 A1），
/// 已暂存内容与冲突都在当前 Workspace 内才从这里提交，否则引导打开仓库根；整个仓库的未解决冲突先要标记为已解决
/// （票 95）；没有已暂存改动时只有合并能提交（解决结果可以与 HEAD 相同，提交仍是完成合并的唯一方式）；动作自身的
/// 原因都满足后才说仓库根在上级（[`super::writes_unavailable`]）。
pub(super) fn commit_unavailable(
    repo: &git2::Repository,
    snapshot: &status::Snapshot,
    operation: Option<GitOperation>,
    writes_unavailable: &Option<String>,
) -> Result<Option<String>, Error> {
    if snapshot.index_outside {
        return Ok(Some(
            "Index 含当前 Workspace 以外的已暂存内容或冲突；请改为打开仓库根后提交".into(),
        ));
    }
    if super::conflicts::unresolved(repo)? > 0 {
        return Ok(Some("请先处理并标记合并冲突为已解决".into()));
    }
    if snapshot.changes.staged.is_empty() && operation != Some(GitOperation::Merge) {
        return Ok(Some("没有已暂存的改动".into()));
    }
    Ok(writes_unavailable.clone())
}

/// index 里是否有已暂存内容或冲突落在所选 Workspace 之外。
pub(super) fn index_outside(statuses: &git2::Statuses<'_>, root: &Path, workspace: &Path) -> bool {
    statuses
        .iter()
        .any(|entry| index_paths(&entry).any(|path| !root.join(path).starts_with(workspace)))
}

/// 提交身份预检：读取边界内 git 将用的同一份生成账户配置及仓库配置；缺项时不派发。
pub(crate) fn commit_identity(workspace: &Path, global: &Path) -> Result<(), Error> {
    let repo = discover(&real_path(workspace)?)?.ok_or_else(|| Error::from_str("不是 Git 仓库"))?;
    let mut config = git2::Config::new()?;
    config.add_file(global, git2::ConfigLevel::Global, false)?;
    config.add_file(
        &repo.commondir().join("config"),
        git2::ConfigLevel::Local,
        false,
    )?;
    let missing: Vec<_> = ["user.name", "user.email"]
        .into_iter()
        .filter(|key| {
            !config
                .get_string(key)
                .is_ok_and(|value| !value.trim().is_empty())
        })
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    Err(Error::from_str(&format!(
        "缺少提交者身份（{}）；请在账户 Git 配置（~/.gitconfig）或仓库配置中设置后重试，未提交",
        missing.join("、")
    )))
}

/// libgit2 也为冲突条目给出 head_to_index（CONFLICTED），冲突路径因此同样核对范围。
fn index_paths<'a>(entry: &'a git2::StatusEntry<'_>) -> impl Iterator<Item = &'a Path> {
    entry
        .head_to_index()
        .map(|delta| [delta.old_file().path(), delta.new_file().path()])
        .into_iter()
        .flatten()
        .flatten()
}

struct SelectedFile {
    repo: git2::Repository,
    workspace: PathBuf,
    relative: PathBuf,
    observed: review::Observed,
}

fn selected_file(registered: &RegisteredRoot, path: &str) -> Result<SelectedFile, Error> {
    let opened = registered.open().map_err(read_error)?;
    let workspace = real_path(Path::new(&registered.path))?;
    let repo = discover(&workspace)?.ok_or_else(|| Error::from_str("不是 Git 仓库"))?;
    let relative = diff::scoped_path(&repo, &workspace, path)?;
    let observed = review::observe(&Ok(opened), path);
    Ok(SelectedFile {
        repo,
        workspace,
        relative,
        observed,
    })
}

pub(super) fn discard_preview(
    registered: &RegisteredRoot,
    path: &str,
) -> Result<GitDiscardPreview, Error> {
    let file = selected_file(registered, path)?;
    let index = index_version(&file.repo, &file.relative)?;
    let effect = discard_effect(&file, path, index.is_some())?;
    let confirmation = confirmation(&file, path, &index)?;
    Ok(GitDiscardPreview {
        path: path.to_owned(),
        effect,
        confirmation,
    })
}

fn index_version(repo: &git2::Repository, path: &Path) -> Result<Option<(String, u32)>, Error> {
    let index = repo.index()?;
    if index.conflict_get(path).is_ok() {
        return Err(Error::from_str("文件仍有合并冲突，请先处理合并冲突"));
    }
    Ok(index
        .get_path(path, 0)
        .map(|entry| (entry.id.to_string(), entry.mode)))
}

fn discard_effect(
    file: &SelectedFile,
    path: &str,
    indexed: bool,
) -> Result<GitDiscardEffect, Error> {
    if indexed {
        return Ok(GitDiscardEffect::RestoreIndex);
    }
    let paths = staging_targets(&file.workspace, path, IndexChange::Stage)?;
    let renamed_from = paths.into_iter().find(|candidate| candidate != path);
    Ok(GitDiscardEffect::DeleteFile { renamed_from })
}

fn confirmation(
    file: &SelectedFile,
    path: &str,
    index: &Option<(String, u32)>,
) -> Result<String, Error> {
    let version = file_version(&file.observed.disk)?;
    let fingerprint = serde_json::to_vec(&(
        file.workspace.display().to_string(),
        path,
        index,
        version,
        file.observed.identity(),
        file.observed.stat.as_ref().map(|stat| stat.st_mode),
    ))
    .expect("文件版本可序列化");
    Ok(crate::blob_store::hex(&Sha256::digest(fingerprint)))
}

fn file_version(disk: &DiskObject) -> Result<&ObjectVersion, Error> {
    match disk {
        DiskObject::Read {
            version: ObjectVersion::Directory,
        } => Err(Error::from_str("目录不提供文件级放弃更改")),
        DiskObject::Read { version } => Ok(version),
        DiskObject::Unreadable { detail } => Err(Error::from_str(detail)),
    }
}
