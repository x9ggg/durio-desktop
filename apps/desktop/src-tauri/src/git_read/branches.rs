use super::*;
use durio_protocol::git_panel::{GitBranch, GitBranchKind, GitBranches};
use std::collections::BTreeMap;

pub fn workspace_branches(
    workbench: &crate::workspace::Workbench,
    workspace_id: &str,
) -> Result<GitBranches, String> {
    let root = workspace_root(workbench, workspace_id)?;
    read(&root).map_err(|error| error.to_string())
}

fn read(root: &Path) -> Result<GitBranches, Error> {
    let repo = discover(root)?.ok_or_else(|| Error::from_str("不是 Git 仓库"))?;
    let head = read_head(&repo)?;
    let branches = choices(&repo, &occupation(&repo)?)?;
    Ok(GitBranches {
        head,
        branches,
        unavailable: writes_unavailable(&repository_root(&repo)?, &real_path(root)?),
    })
}

/// 本地与远端跟踪分支，按名称排序；远端的符号引用（如 `origin/HEAD`）不是可选的分支。
pub(super) fn choices(
    repo: &Repository,
    occupied: &BTreeMap<String, String>,
) -> Result<Vec<GitBranch>, Error> {
    let workdir = repository_root(repo)?;
    let mut branches = Vec::new();
    for item in repo.branches(None)? {
        let (branch, kind) = item?;
        if branch.get().symbolic_target_bytes().is_none() {
            branches.push(choice(repo, &workdir, branch, kind, occupied)?);
        }
    }
    branches.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(branches)
}

fn choice(
    repo: &Repository,
    workdir: &Path,
    branch: git2::Branch<'_>,
    kind: git2::BranchType,
    occupied: &BTreeMap<String, String>,
) -> Result<GitBranch, Error> {
    let name = branch
        .name()?
        .ok_or_else(|| Error::from_str("分支名不是 UTF-8"))?
        .to_owned();
    let current = branch.is_head();
    let occupied_at = occupied
        .get(&name)
        .filter(|path| Path::new(path) != workdir)
        .cloned();
    let (kind, unavailable) = if kind == git2::BranchType::Local {
        let unavailable = local_unavailable(&name, current, occupied_at.as_deref());
        (GitBranchKind::Local, unavailable)
    } else {
        (GitBranchKind::Remote, tracked_local(repo, &name).err())
    };
    Ok(GitBranch {
        name,
        kind,
        current,
        occupied_at,
        unavailable,
    })
}

/// 本地分支名以 `-` 开头时会被 `git switch` 当成命令行选项解释，拒绝切换。
fn unsafe_local_branch(name: &str) -> Option<String> {
    name.starts_with('-')
        .then(|| format!("分支名「{name}」以「-」开头，不能安全切换"))
}

/// 本地分支此刻不能切换的原因：名称以 `-` 开头、已是当前分支，或被其他 worktree 占用（Git 本身的限制）。
fn local_unavailable(name: &str, current: bool, occupied_at: Option<&str>) -> Option<String> {
    if let Some(reason) = unsafe_local_branch(name) {
        return Some(reason);
    }
    if current {
        return Some(format!("「{name}」已是当前分支"));
    }
    occupied_at.map(|path| format!("分支「{name}」已在其他 worktree 打开：{path}"))
}

fn occupation(repo: &Repository) -> Result<BTreeMap<String, String>, Error> {
    let mut occupied = BTreeMap::new();
    if let Ok(main) = Repository::open(repo.commondir())
        && !main.is_bare()
    {
        add_occupation(&main, &mut occupied)?;
    }
    for name in repo.worktrees()?.iter() {
        if let Ok(Some(name)) = name
            && let Ok(worktree) = repo.find_worktree(name)
            && worktree.validate().is_ok()
            && let Ok(linked) = Repository::open(worktree.path())
        {
            let _ = add_occupation(&linked, &mut occupied);
        }
    }
    Ok(occupied)
}

fn add_occupation(repo: &Repository, occupied: &mut BTreeMap<String, String>) -> Result<(), Error> {
    if let GitHead::Branch { name } = read_head(repo)? {
        occupied.insert(name, repository_root(repo)?.display().to_string());
    }
    Ok(())
}

/// 新分支名能否从当前 HEAD 创建：名称合法且本地尚无同名分支；否则为给用户的说明。
pub fn new_branch(root: &Path, name: &str) -> Result<(), String> {
    new_local(&repository(root)?, name)
}

/// 预检读到的 Repository；读不到时为给用户的说明。
fn repository(root: &Path) -> Result<Repository, String> {
    discover(root)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "不是 Git 仓库".to_owned())
}

fn new_local(repo: &Repository, name: &str) -> Result<(), String> {
    if name.starts_with('-')
        || !git2::Branch::name_is_valid(name).map_err(|error| error.to_string())?
    {
        return Err(format!("分支名「{name}」不合法"));
    }
    match repo.find_branch(name, git2::BranchType::Local) {
        Ok(_) => Err(format!("分支「{name}」已存在")),
        Err(error) if error.code() == ErrorCode::NotFound => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

/// 能否切换到本地分支 `name`：名称安全、存在、且分支行没有不可选的原因（[`local_unavailable`]）；否则为给用户的说明。
pub fn switch_target(root: &Path, name: &str) -> Result<(), String> {
    if let Some(reason) = unsafe_local_branch(name) {
        return Err(reason);
    }
    let list = read(root).map_err(|error| error.to_string())?;
    let branch = list
        .branches
        .into_iter()
        .find(|b| b.kind == GitBranchKind::Local && b.name == name)
        .ok_or_else(|| format!("本地分支「{name}」不存在"))?;
    branch.unavailable.map_or(Ok(()), Err)
}

/// 远端跟踪分支 `remote`（如 `origin/topic`）对应要创建的同名本地分支；不存在、不属于已配置的远端或同名
/// 本地分支已存在时为给用户的说明。
pub fn tracked_branch(root: &Path, remote: &str) -> Result<String, String> {
    tracked_local(&repository(root)?, remote)
}

/// 分支行与跟踪预检共用：远端跟踪分支对应的同名本地分支，或不能跟踪的原因。
fn tracked_local(repo: &Repository, remote: &str) -> Result<String, String> {
    if remote.starts_with('-') {
        return Err(format!("远端跟踪分支「{remote}」以「-」开头，不能安全跟踪"));
    }
    let reference = format!("refs/remotes/{remote}");
    if repo.find_reference(&reference).is_err() {
        return Err(format!("远端跟踪分支「{remote}」不存在"));
    }
    let owner = repo
        .branch_remote_name(&reference)
        .map_err(|_| format!("「{remote}」不属于已配置的远端"))?;
    let owner = owner
        .as_str()
        .map_err(|_| format!("「{remote}」的远端名不是 UTF-8"))?;
    if owner.starts_with('-') {
        return Err(format!("远端「{owner}」名称以「-」开头，不能安全跟踪"));
    }
    let prefix = format!("{owner}/");
    let local = remote.strip_prefix(&prefix).unwrap_or(remote);
    new_local(repo, local)?;
    Ok(local.to_owned())
}

/// Git 拒绝切换到 `target` 后：HEAD 与目标提交之间不同、且有未提交内容（index、工作区或未跟踪）的文件，
/// 即切换会覆盖的文件（相对仓库根，排序）。
pub fn switch_blockers(root: &Path, target: &str) -> Result<Vec<String>, Error> {
    let repo = discover(root)?.ok_or_else(|| Error::from_str("不是 Git 仓库"))?;
    let differing = differing_paths(&repo, target)?;
    Ok(uncommitted_paths(&repo)?
        .into_iter()
        .filter(|path| differing.contains(Path::new(path)))
        .collect())
}

/// HEAD 与 `target` 两个提交之间内容不同的路径（含两侧的改名路径）。
fn differing_paths(
    repo: &Repository,
    target: &str,
) -> Result<std::collections::BTreeSet<PathBuf>, Error> {
    let head = repo.head()?.peel_to_tree()?;
    let target = repo.revparse_single(target)?.peel_to_tree()?;
    let diff = repo.diff_tree_to_tree(Some(&head), Some(&target), None)?;
    Ok(diff
        .deltas()
        .flat_map(|delta| [delta.old_file().path(), delta.new_file().path()])
        .flatten()
        .map(Path::to_path_buf)
        .collect())
}

/// index、工作区或未跟踪中有未提交内容的路径（忽略的文件除外）。
fn uncommitted_paths(repo: &Repository) -> Result<std::collections::BTreeSet<String>, Error> {
    let mut options = git2::StatusOptions::new();
    options
        .include_untracked(true)
        .recurse_untracked_dirs(true)
        .update_index(false);
    let statuses = repo.statuses(Some(&mut options))?;
    statuses
        .iter()
        .map(|entry| entry.path().map(str::to_owned))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::git::GitFixture;

    /// 票 124／140 防御纵深：`switch_blockers` 读状态显式禁用 `update_index`，即便干净跟踪文件经原子替换后有新 inode／ctime 也不改写 `.git/index`。
    #[test]
    fn switch_blockers_never_rewrites_git_index_after_atomic_file_replace() {
        let git = GitFixture::new();
        git.write("clean.txt", "same content\n");
        git.write("dirty.txt", "v1\n");
        git.commit();
        git.git(&["branch", "other"]);
        git.write("dirty.txt", "v2\n");
        git.commit();
        git.write("dirty.txt", "working edit\n");

        let root = git.root.canonicalize().unwrap();
        let index_before = std::fs::read(root.join(".git/index")).unwrap();
        // 原子替换为新 inode／ctime，但内容与 index 一致（复现 restore.rs 对干净跟踪文件的写入）。
        let tmp = root.join(".clean.txt.tmp");
        std::fs::write(&tmp, "same content\n").unwrap();
        std::fs::rename(&tmp, root.join("clean.txt")).unwrap();

        let blockers = switch_blockers(&root, "other").unwrap();
        assert_eq!(blockers, ["dirty.txt"]);
        let index_after = std::fs::read(root.join(".git/index")).unwrap();
        assert_eq!(
            index_after, index_before,
            "uncommitted_paths must never rewrite .git/index"
        );
    }
}
