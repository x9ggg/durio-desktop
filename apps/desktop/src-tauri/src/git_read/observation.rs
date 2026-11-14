use super::{discover, read_head, real_path};
use durio_protocol::git::GitHead;
use durio_protocol::git_effects::{GitEffect, GitOperation};
use git2::{BranchType, Error, Oid, Repository, RepositoryState};
use std::collections::BTreeMap;
use std::path::Path;

pub(crate) struct Snapshot {
    head: GitHead,
    branches: BTreeMap<String, Oid>,
    operation: Option<GitOperation>,
}

pub(crate) fn observe(workspace: &Path) -> Result<Option<Snapshot>, Error> {
    discover(&real_path(workspace)?)?
        .as_ref()
        .map(snapshot)
        .transpose()
}

fn snapshot(repo: &Repository) -> Result<Snapshot, Error> {
    Ok(Snapshot {
        head: read_head(repo)?,
        branches: branches(repo)?,
        operation: operation(repo)?,
    })
}

fn branches(repo: &Repository) -> Result<BTreeMap<String, Oid>, Error> {
    repo.branches(Some(BranchType::Local))?
        .map(|item| {
            let (branch, _) = item?;
            let name = branch
                .name()?
                .ok_or_else(|| Error::from_str("本地分支名不是 UTF-8"))?
                .to_owned();
            let sha = branch.get().peel_to_commit()?.id();
            Ok((name, sha))
        })
        .collect()
}

pub(crate) fn effects(workspace: &Path, before: &Snapshot) -> Result<Vec<GitEffect>, Error> {
    let repo =
        discover(&real_path(workspace)?)?.ok_or_else(|| Error::from_str("Repository 已不存在"))?;
    let after = snapshot(&repo)?;
    let mut effects = new_commits(&repo, before, &after)?;
    if before.head != after.head {
        effects.push(GitEffect::BranchSwitched {
            from: before.head.clone(),
            to: after.head.clone(),
        });
    }
    effects.extend(branch_changes(&repo, before, &after)?);
    effects.extend(operation_changes(before.operation, after.operation));
    Ok(effects)
}

fn branch_changes(
    repo: &Repository,
    before: &Snapshot,
    after: &Snapshot,
) -> Result<Vec<GitEffect>, Error> {
    let mut effects = Vec::new();
    for (name, sha) in &after.branches {
        effects.extend(branch_change(repo, name, before.branches.get(name), *sha)?);
    }
    effects.extend(
        before
            .branches
            .iter()
            .filter(|(name, _)| !after.branches.contains_key(*name))
            .map(|(name, sha)| GitEffect::BranchDeleted {
                name: name.clone(),
                sha: sha.to_string(),
            }),
    );
    Ok(effects)
}

fn branch_change(
    repo: &Repository,
    name: &str,
    before: Option<&Oid>,
    after: Oid,
) -> Result<Option<GitEffect>, Error> {
    let Some(before) = before else {
        return Ok(Some(GitEffect::BranchCreated {
            name: name.to_owned(),
            sha: after.to_string(),
        }));
    };
    if *before == after {
        return Ok(None);
    }
    if repo.graph_descendant_of(after, *before)? {
        return Ok(Some(GitEffect::BranchAdvanced {
            branch: name.to_owned(),
            before: before.to_string(),
            after: after.to_string(),
        }));
    }
    Ok(Some(GitEffect::HistoryRewritten {
        branch: name.to_owned(),
        before: before.to_string(),
        after: after.to_string(),
    }))
}

pub(super) fn operation(repo: &Repository) -> Result<Option<GitOperation>, Error> {
    Ok(match repo.state() {
        RepositoryState::Merge => Some(GitOperation::Merge),
        RepositoryState::Rebase
        | RepositoryState::RebaseInteractive
        | RepositoryState::RebaseMerge => Some(GitOperation::Rebase),
        RepositoryState::CherryPick | RepositoryState::CherryPickSequence => {
            Some(GitOperation::CherryPick)
        }
        RepositoryState::Revert | RepositoryState::RevertSequence => Some(GitOperation::Revert),
        RepositoryState::ApplyMailboxOrRebase => {
            return Err(Error::from_str(
                "无法确认进行中的 Git 操作类型：可能为 rebase 或 git am",
            ));
        }
        _ => None,
    })
}

fn operation_changes(before: Option<GitOperation>, after: Option<GitOperation>) -> Vec<GitEffect> {
    if before == after {
        return Vec::new();
    }
    before
        .map(|operation| GitEffect::OperationEnded { operation })
        .into_iter()
        .chain(after.map(|operation| GitEffect::OperationStarted { operation }))
        .collect()
}

fn tips(snapshot: &Snapshot) -> Result<Vec<Oid>, Error> {
    let mut tips: Vec<_> = snapshot.branches.values().copied().collect();
    if let GitHead::Detached { sha } = &snapshot.head {
        tips.push(Oid::from_str(sha)?);
    }
    Ok(tips)
}

fn new_commits(
    repo: &Repository,
    before: &Snapshot,
    after: &Snapshot,
) -> Result<Vec<GitEffect>, Error> {
    let mut walk = repo.revwalk()?;
    walk.set_sorting(git2::Sort::TOPOLOGICAL | git2::Sort::REVERSE)?;
    for tip in tips(after)? {
        walk.push(tip)?;
    }
    for tip in tips(before)? {
        walk.hide(tip)?;
    }
    walk.map(|sha| {
        sha.map(|sha| GitEffect::NewCommit {
            sha: sha.to_string(),
        })
    })
    .collect()
}
