use super::{discover, real_path};
use durio_protocol::git::GitCapture;
use git2::Error;
use std::path::Path;

/// 只读 HEAD，不扫描工作文件或 index，也不运行仓库程序。
pub fn capture_head(workspace: &Path) -> Result<Option<GitCapture>, Error> {
    discover(&real_path(workspace)?)?
        .map(|repo| repository_capture(&repo))
        .transpose()
}

fn repository_capture(repo: &git2::Repository) -> Result<GitCapture, Error> {
    match repo.head() {
        Ok(reference) => resolved_capture(&reference),
        Err(error) if error.code() == git2::ErrorCode::UnbornBranch => unborn_capture(repo),
        Err(error) => Err(error),
    }
}

fn unborn_capture(repo: &git2::Repository) -> Result<GitCapture, Error> {
    let reference = repo.find_reference("HEAD")?;
    capture_position(reference.symbolic_target()?, None)
}

fn resolved_capture(reference: &git2::Reference<'_>) -> Result<GitCapture, Error> {
    let head = reference.peel_to_commit()?.id().to_string();
    capture_position(Some(reference.name()?), Some(head))
}

fn capture_position(name: Option<&str>, head: Option<String>) -> Result<GitCapture, Error> {
    let name = name.ok_or_else(|| Error::from_str("HEAD 没有引用名称"))?;
    let branch = match name {
        "HEAD" => None,
        name => Some(
            name.strip_prefix("refs/heads/")
                .ok_or_else(|| Error::from_str("HEAD 不是分支引用"))?
                .to_owned(),
        ),
    };
    Ok(GitCapture { branch, head })
}
