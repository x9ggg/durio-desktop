use durio_protocol::git::{GitFileStatus, GitTreeEntry};
use durio_protocol::git_history::{
    GitCommitDetails, GitCommitDiff, GitCommitSummary, GitHistoryCursor, GitHistoryPage,
    GitHistoryRead, GitHistoryRequest,
};
use git2::{Error, ErrorCode, Repository, Sort};
use std::path::{Path, PathBuf};

const PAGE_SIZE: usize = 50;

pub fn workspace_history(
    workbench: &crate::workspace::Workbench,
    workspace_id: &str,
    request: GitHistoryRequest,
) -> Result<GitHistoryRead, String> {
    let root = super::current_root(workbench, workspace_id)?;
    let repo = super::discover(&root)
        .map_err(|error| error.to_string())?
        .ok_or("不是 git 仓库")?;
    match request {
        GitHistoryRequest::Page { cursor } => {
            page(&repo, cursor).map(|page| GitHistoryRead::Page { page })
        }
        GitHistoryRequest::Commit { sha } => {
            details(&repo, &root, &sha).map(|details| GitHistoryRead::Commit { details })
        }
        GitHistoryRequest::Diff { sha, path } => {
            diff(&repo, &root, &sha, &path).map(|diff| GitHistoryRead::Diff { diff })
        }
    }
    .map_err(|error| error.to_string())
}

fn details(repo: &Repository, workspace: &Path, sha: &str) -> Result<GitCommitDetails, Error> {
    let commit = repo.find_commit(git2::Oid::from_str(sha)?)?;
    let files = scoped_changes(repo, workspace, &commit)?
        .into_iter()
        .map(|change| change.entry)
        .collect();
    Ok(GitCommitDetails {
        commit: summary(&commit),
        first_parent: first_parent(&commit),
        files,
    })
}

fn diff(
    repo: &Repository,
    workspace: &Path,
    sha: &str,
    path: &str,
) -> Result<GitCommitDiff, Error> {
    let commit = repo.find_commit(git2::Oid::from_str(sha)?)?;
    let change = scoped_changes(repo, workspace, &commit)?
        .into_iter()
        .find(|change| change.entry.path == path)
        .ok_or_else(|| Error::from_str("此提交没有该文件改动"))?;
    Ok(GitCommitDiff {
        sha: commit.id().to_string(),
        first_parent: first_parent(&commit),
        path: path.into(),
        baseline: diff_side(repo, change.old)?,
        current: diff_side(repo, change.new)?,
    })
}

fn first_parent(commit: &git2::Commit<'_>) -> Option<String> {
    commit.parent_ids().next().map(|id| id.to_string())
}

fn changes<'a>(repo: &'a Repository, commit: &git2::Commit<'_>) -> Result<git2::Diff<'a>, Error> {
    let parent = commit
        .parent_ids()
        .next()
        .map(|id| repo.find_commit(id)?.tree())
        .transpose()?;
    let tree = commit.tree()?;
    let mut options = git2::DiffOptions::new();
    options.include_typechange(true);
    let mut diff = repo.diff_tree_to_tree(parent.as_ref(), Some(&tree), Some(&mut options))?;
    diff.find_similar(Some(git2::DiffFindOptions::new().renames(true)))?;
    Ok(diff)
}

fn file_status(status: git2::Delta) -> GitFileStatus {
    match status {
        git2::Delta::Renamed => GitFileStatus::Renamed,
        _ => GitFileStatus::Modified,
    }
}

type Blob = (git2::Oid, u32);

fn diff_side(
    repo: &Repository,
    file: Option<Blob>,
) -> Result<durio_protocol::app::DiffSide, Error> {
    match file {
        None => Ok(super::diff::absent()),
        Some((id, mode)) => super::diff::blob(repo, id, mode),
    }
}

struct Scope {
    prefix: PathBuf,
    nested: Vec<String>,
}

impl Scope {
    fn new(repo: &Repository, workspace: &Path) -> Result<Self, Error> {
        let prefix = workspace
            .strip_prefix(super::repository_root(repo)?)
            .map_err(super::read_error)?
            .to_owned();
        let nested =
            super::nested::with_gitlinks(super::nested::repositories(workspace)?, repo, workspace)?;
        Ok(Self { prefix, nested })
    }

    fn path(&self, file: git2::DiffFile<'_>) -> Result<Option<String>, Error> {
        if file.id().is_zero() {
            return Ok(None);
        }
        let path = file
            .path()
            .ok_or_else(|| Error::from_str("提交文件缺少路径"))?;
        let Ok(path) = path.strip_prefix(&self.prefix) else {
            return Ok(None);
        };
        if self.nested.iter().any(|root| path.starts_with(root)) {
            return Ok(None);
        }
        path.to_str()
            .map(|path| Some(path.to_owned()))
            .ok_or_else(|| Error::from_str("提交文件路径不是有效 UTF-8"))
    }
}

struct Change {
    entry: GitTreeEntry,
    old: Option<Blob>,
    new: Option<Blob>,
}

fn scoped_changes(
    repo: &Repository,
    workspace: &Path,
    commit: &git2::Commit<'_>,
) -> Result<Vec<Change>, Error> {
    let scope = Scope::new(repo, workspace)?;
    let changes = changes(repo, commit)?;
    let mut selected = Vec::new();
    for delta in changes.deltas() {
        if let Some(change) = scoped_change(&scope, delta)? {
            selected.push(change);
        }
    }
    selected.sort_by(|a, b| a.entry.path.cmp(&b.entry.path));
    Ok(selected)
}

fn scoped_change(scope: &Scope, delta: git2::DiffDelta<'_>) -> Result<Option<Change>, Error> {
    if [delta.old_file(), delta.new_file()]
        .iter()
        .any(|file| file.mode() == git2::FileMode::Commit)
    {
        return Ok(None);
    }
    let old = scope.path(delta.old_file())?;
    let new = scope.path(delta.new_file())?;
    let Some(path) = new.as_ref().or(old.as_ref()) else {
        return Ok(None);
    };
    let status = scoped_status(&old, &new, delta.status());
    Ok(Some(Change {
        entry: GitTreeEntry {
            path: path.clone(),
            status,
        },
        old: old.map(|_| (delta.old_file().id(), delta.old_file().mode().into())),
        new: new.map(|_| (delta.new_file().id(), delta.new_file().mode().into())),
    }))
}

fn scoped_status(old: &Option<String>, new: &Option<String>, status: git2::Delta) -> GitFileStatus {
    match (old, new) {
        (None, Some(_)) => GitFileStatus::Added,
        (Some(_), None) => GitFileStatus::Deleted,
        _ => file_status(status),
    }
}

fn page(repo: &Repository, cursor: Option<GitHistoryCursor>) -> Result<GitHistoryPage, Error> {
    let Some(head) = head_id(repo)? else {
        return empty_page(cursor);
    };
    let offset = page_offset(head, cursor)?;
    paged(repo, head, offset)
}

fn head_id(repo: &Repository) -> Result<Option<git2::Oid>, Error> {
    match repo.head() {
        Ok(head) => head.peel_to_commit().map(|commit| Some(commit.id())),
        Err(error) if error.code() == ErrorCode::UnbornBranch => Ok(None),
        Err(error) => Err(error),
    }
}

fn empty_page(cursor: Option<GitHistoryCursor>) -> Result<GitHistoryPage, Error> {
    if cursor.is_some() {
        return Err(Error::from_str("HEAD 已改变，请刷新提交历史"));
    }
    Ok(GitHistoryPage {
        commits: Vec::new(),
        next: None,
    })
}

fn paged(repo: &Repository, head: git2::Oid, offset: usize) -> Result<GitHistoryPage, Error> {
    let ids = page_ids(&mut walk(repo, head)?, offset)?;
    let next = if ids.len() > PAGE_SIZE {
        Some(GitHistoryCursor {
            head: head.to_string(),
            offset: offset + PAGE_SIZE,
        })
    } else {
        None
    };
    let commits = ids
        .into_iter()
        .take(PAGE_SIZE)
        .map(|id| repo.find_commit(id).map(|commit| summary(&commit)))
        .collect::<Result<_, _>>()?;
    Ok(GitHistoryPage { commits, next })
}

fn walk(repo: &Repository, head: git2::Oid) -> Result<git2::Revwalk<'_>, Error> {
    let mut walk = repo.revwalk()?;
    walk.set_sorting(Sort::TOPOLOGICAL | Sort::TIME)?;
    walk.push(head)?;
    Ok(walk)
}

fn page_offset(head: git2::Oid, cursor: Option<GitHistoryCursor>) -> Result<usize, Error> {
    let Some(cursor) = cursor else { return Ok(0) };
    if cursor.head != head.to_string() {
        return Err(Error::from_str("HEAD 已改变，请刷新提交历史"));
    }
    cursor
        .offset
        .checked_add(PAGE_SIZE)
        .ok_or_else(|| Error::from_str("提交历史分页偏移无效"))?;
    Ok(cursor.offset)
}

fn page_ids(walk: &mut git2::Revwalk<'_>, offset: usize) -> Result<Vec<git2::Oid>, Error> {
    for skipped in walk.by_ref().take(offset) {
        skipped?;
    }
    walk.take(PAGE_SIZE + 1).collect()
}

fn summary(commit: &git2::Commit<'_>) -> GitCommitSummary {
    GitCommitSummary {
        sha: commit.id().to_string(),
        title: String::from_utf8_lossy(commit.summary_bytes().unwrap_or_default()).into_owned(),
        author: String::from_utf8_lossy(commit.author().name_bytes()).into_owned(),
        time: commit.time().seconds(),
        merge: commit.parent_count() > 1,
    }
}
