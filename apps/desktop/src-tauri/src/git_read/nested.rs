use super::{has_marker, read_error, repository_root};
use git2::{Error, Repository, RepositoryOpenFlags};
use std::path::Path;

/// 不跟随链接，不进入任何 .git 或已发现的嵌套 Repository。
pub(super) fn repositories(workspace: &Path) -> Result<Vec<String>, Error> {
    let mut found = Vec::new();
    let mut walk = walkdir::WalkDir::new(workspace)
        .min_depth(1)
        .follow_links(false)
        .into_iter()
        .filter_entry(|entry| entry.file_name() != ".git");
    while let Some(entry) = walk.next() {
        let entry = entry.map_err(read_error)?;
        if is_repository(&entry)? {
            found.push(relative(workspace, entry.path())?);
            walk.skip_current_dir();
        }
    }
    found.sort();
    Ok(found)
}

/// 未初始化的 submodule 没有 .git；index 中的 gitlink 仍标明它是嵌套 Repository。
pub(super) fn with_gitlinks(
    mut found: Vec<String>,
    repo: &Repository,
    workspace: &Path,
) -> Result<Vec<String>, Error> {
    let root = repository_root(repo)?;
    for entry in super::read_index(repo)?
        .iter()
        .filter(|entry| entry.mode == 0o160000)
    {
        if let Some(path) = gitlink_path(&entry.path, &root, workspace)? {
            found.push(path);
        }
    }
    found.sort();
    found.dedup();
    Ok(found)
}

fn gitlink_path(path: &[u8], root: &Path, workspace: &Path) -> Result<Option<String>, Error> {
    let absolute = root.join(std::str::from_utf8(path).map_err(read_error)?);
    let Ok(path) = absolute.strip_prefix(workspace) else {
        return Ok(None);
    };
    let path = path
        .to_str()
        .ok_or_else(|| Error::from_str("submodule 路径不是有效 UTF-8"))?;
    Ok((!path.is_empty()).then(|| path.to_owned()))
}

fn is_repository(entry: &walkdir::DirEntry) -> Result<bool, Error> {
    if !entry.file_type().is_dir() || !has_marker(entry.path())? {
        return Ok(false);
    }
    Repository::open_ext(entry.path(), RepositoryOpenFlags::NO_SEARCH, &[] as &[&str])?;
    Ok(true)
}

fn relative(workspace: &Path, path: &Path) -> Result<String, Error> {
    path.strip_prefix(workspace)
        .map_err(read_error)?
        .to_str()
        .map(str::to_owned)
        .ok_or_else(|| Error::from_str("嵌套 Repository 路径不是有效 UTF-8"))
}
