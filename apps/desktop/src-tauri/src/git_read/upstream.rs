use durio_protocol::git::GitUpstream;
use git2::{Branch, Error, ErrorCode, Repository};

pub(super) fn read(repo: &Repository) -> Result<Option<GitUpstream>, Error> {
    let head = match repo.head() {
        Ok(head) => head,
        Err(error) if error.code() == ErrorCode::UnbornBranch => return Ok(None),
        Err(error) => return Err(error),
    };
    if !head.is_branch() {
        return Ok(None);
    }
    let branch = Branch::wrap(head);
    let upstream = match branch.upstream() {
        Ok(upstream) => upstream,
        Err(error) if error.code() == ErrorCode::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    if !upstream.get().is_remote() {
        return Ok(None);
    }
    counts(repo, &branch, &upstream).map(Some)
}

fn counts(
    repo: &Repository,
    branch: &Branch<'_>,
    upstream: &Branch<'_>,
) -> Result<GitUpstream, Error> {
    let local = branch.get().peel_to_commit()?.id();
    let remote = upstream.get().peel_to_commit()?.id();
    let (ahead, behind) = repo.graph_ahead_behind(local, remote)?;
    let name = upstream
        .name()?
        .ok_or_else(|| Error::from_str("上游引用名不是有效 UTF-8"))?;
    Ok(GitUpstream {
        name: name.into(),
        ahead,
        behind,
    })
}
