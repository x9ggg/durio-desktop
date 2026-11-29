use super::*;
use crate::test_support::git::GitFixture;
use durio_protocol::app::OpenWorkspace;
use durio_protocol::git_panel::GitBranchKind;

#[tokio::test]
async fn branch_picker_lists_local_remote_and_other_worktree_occupancy() {
    let fx = GitFixture::new();
    fx.write("file", "base\n");
    fx.commit();
    fx.git(&["branch", "available"]);
    fx.git(&["update-ref", "refs/remotes/origin/topic", "HEAD"]);
    fx.git(&[
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/topic",
    ]);
    let linked = fx.area.path().join("linked");
    fx.git(&[
        "worktree",
        "add",
        "-b",
        "occupied",
        linked.to_str().unwrap(),
    ]);
    let wb = fx.workbench();
    let OpenWorkspace::Opened { view, .. } = wb.open(async { Ok(Some(fx.root.clone())) }).await
    else {
        panic!("fixture Workspace must open");
    };
    let list = workspace_branches(&wb, &view.workspace.id)
        .expect("BranchPicker must provide the real local and remote branch choices");
    assert_eq!(
        list.branches.len(),
        4,
        "remote symbolic HEAD is not a branch choice"
    );
    let main = list.branches.iter().find(|b| b.name == "main").unwrap();
    assert!(main.current);
    assert_eq!(main.occupied_at, None);
    let remote = list
        .branches
        .iter()
        .find(|b| b.name == "origin/topic")
        .unwrap();
    assert_eq!(remote.kind, GitBranchKind::Remote);
    let occupied = list.branches.iter().find(|b| b.name == "occupied").unwrap();
    assert_eq!(
        occupied.occupied_at.as_deref(),
        linked.canonicalize().unwrap().to_str()
    );
    let OpenWorkspace::Opened { view, .. } = wb.open(async { Ok(Some(linked.clone())) }).await
    else {
        panic!("linked Workspace must open");
    };
    let list = workspace_branches(&wb, &view.workspace.id).unwrap();
    let main = list.branches.iter().find(|b| b.name == "main").unwrap();
    assert_eq!(
        main.occupied_at.as_deref(),
        fx.root.canonicalize().unwrap().to_str(),
        "main checkout occupation must be visible from linked worktrees"
    );
    assert!(!main.current);
    assert!(
        list.branches
            .iter()
            .find(|b| b.name == "occupied")
            .unwrap()
            .current
    );
}

#[tokio::test]
async fn branch_rows_say_why_they_cannot_be_chosen_with_the_same_rule_the_switch_precheck_uses() {
    let fx = GitFixture::new();
    fx.write("file", "base\n");
    fx.commit();
    fx.git(&["branch", "feature"]);
    fx.git(&[
        "remote",
        "add",
        "origin",
        "https://example.invalid/repo.git",
    ]);
    fx.git(&["update-ref", "refs/remotes/origin/feature", "HEAD"]);
    fx.git(&["update-ref", "refs/remotes/origin/fresh", "HEAD"]);
    let linked = fx.area.path().join("linked");
    fx.git(&[
        "worktree",
        "add",
        "-b",
        "occupied",
        linked.to_str().unwrap(),
    ]);
    let wb = fx.workbench();
    let OpenWorkspace::Opened { view, .. } = wb.open(async { Ok(Some(fx.root.clone())) }).await
    else {
        panic!("fixture Workspace must open");
    };
    let list = workspace_branches(&wb, &view.workspace.id).unwrap();
    let reason = |name: &str| {
        list.branches
            .iter()
            .find(|b| b.name == name)
            .unwrap()
            .unavailable
            .clone()
    };
    for (name, expected) in [
        ("main", "已是当前分支"),
        ("occupied", "其他 worktree"),
        ("origin/feature", "已存在"),
    ] {
        let why = reason(name);
        assert!(
            why.as_deref().is_some_and(|why| why.contains(expected)),
            "{name} says why it cannot be chosen: {why:?}"
        );
    }
    let root = fx.root.canonicalize().unwrap();
    let refused = tracked_branch(&root, "origin/feature").unwrap_err();
    assert_eq!(
        reason("origin/feature"),
        Some(refused),
        "the row shows the reason the switch precheck gives"
    );
    let refused = switch_target(&root, "occupied").unwrap_err();
    assert_eq!(reason("occupied"), Some(refused));
    assert_eq!(reason("feature"), None);
    assert_eq!(reason("origin/fresh"), None);
}

/// R-H6: 以 `-` 开头的本地分支名与远端名会被标为不可选并在切换／跟踪预检拒绝，防止 Git 选项注入。
#[tokio::test]
async fn dash_prefixed_local_branches_and_remotes_are_marked_unavailable_and_refused() {
    let fx = GitFixture::new();
    fx.write("file", "base\n");
    fx.commit();
    fx.git(&["update-ref", "refs/heads/-f", "HEAD"]);
    fx.git(&["update-ref", "refs/heads/--discard-changes", "HEAD"]);
    fx.git(&[
        "remote",
        "add",
        "--",
        "-f",
        "https://example.invalid/dash-remote.git",
    ]);
    fx.git(&["update-ref", "refs/remotes/-f/topic", "HEAD"]);
    fx.git(&[
        "remote",
        "add",
        "origin",
        "https://example.invalid/origin.git",
    ]);
    fx.git(&["update-ref", "refs/remotes/origin/-evil", "HEAD"]);

    let wb = fx.workbench();
    let OpenWorkspace::Opened { view, .. } = wb.open(async { Ok(Some(fx.root.clone())) }).await
    else {
        panic!("fixture Workspace must open");
    };
    let list = workspace_branches(&wb, &view.workspace.id).unwrap();
    let root = fx.root.canonicalize().unwrap();

    for local in ["-f", "--discard-changes"] {
        let row = list
            .branches
            .iter()
            .find(|b| b.kind == GitBranchKind::Local && b.name == local)
            .unwrap_or_else(|| panic!("expected local branch row for {local}"));
        let refused = switch_target(&root, local)
            .expect_err("dash-prefixed local branch must be refused by switch_target");
        assert_eq!(
            row.unavailable.as_deref(),
            Some(refused.as_str()),
            "BranchPicker row and switch_target must share the same refusal for {local}"
        );
    }

    for remote in ["-f/topic", "origin/-evil"] {
        let row = list
            .branches
            .iter()
            .find(|b| b.kind == GitBranchKind::Remote && b.name == remote)
            .unwrap_or_else(|| panic!("expected remote branch row for {remote}"));
        let refused = tracked_branch(&root, remote)
            .expect_err("dash-prefixed remote or branch must be refused by tracked_branch");
        assert_eq!(
            row.unavailable.as_deref(),
            Some(refused.as_str()),
            "BranchPicker row and tracked_branch must share the same refusal for {remote}"
        );
    }
}

/// M7: 单个失效／目录已删除的 linked worktree 不得中止整个仓库的分支枚举，其余有效 worktree 的占用仍可见。
#[tokio::test]
async fn a_missing_linked_worktree_directory_does_not_abort_branch_listing() {
    let fx = GitFixture::new();
    fx.write("file", "base\n");
    fx.commit();
    let live = fx.area.path().join("live-wt");
    let stale = fx.area.path().join("stale-wt");
    fx.git(&["worktree", "add", "-b", "occupied", live.to_str().unwrap()]);
    fx.git(&["worktree", "add", "-b", "stale", stale.to_str().unwrap()]);
    std::fs::remove_dir_all(&stale).unwrap();

    let wb = fx.workbench();
    let OpenWorkspace::Opened { view, .. } = wb.open(async { Ok(Some(fx.root.clone())) }).await
    else {
        panic!("fixture Workspace must open");
    };
    let list = workspace_branches(&wb, &view.workspace.id)
        .expect("a single missing linked worktree must not abort branch listing");
    assert!(list.branches.iter().any(|b| b.name == "main"));
    assert!(list.branches.iter().any(|b| b.name == "stale"));
    let occupied = list.branches.iter().find(|b| b.name == "occupied").unwrap();
    assert_eq!(
        occupied.occupied_at.as_deref(),
        live.canonicalize().unwrap().to_str(),
        "valid linked worktrees must still report branch occupation"
    );
}

/// M7: bare repository 缺少工作目录时不得在 `repo.workdir().unwrap()` 上 panic，应返回 Err。
#[test]
fn choices_on_a_bare_repository_returns_error_instead_of_panicking() {
    let dir = tempfile::tempdir().unwrap();
    let bare = Repository::init_bare(dir.path()).unwrap();
    let sig = git2::Signature::now("Test", "test@example.invalid").unwrap();
    let tree_id = bare.treebuilder(None).unwrap().write().unwrap();
    let tree = bare.find_tree(tree_id).unwrap();
    bare.commit(Some("refs/heads/main"), &sig, &sig, "init", &tree, &[])
        .unwrap();

    let occupied = std::collections::BTreeMap::from([("main".into(), "/some/worktree".into())]);
    let result = branches::choices(&bare, &occupied);
    assert!(
        result.is_err(),
        "bare repository without workdir must return Err instead of panicking: {result:?}"
    );
}

/// M7: 主仓库是 bare repo 时，其 linked worktree 的分支枚举也应正常工作而不报错。
#[tokio::test]
async fn a_linked_worktree_of_a_bare_repository_lists_branches() {
    let fx = GitFixture::new();
    let bare_dir = fx.area.path().join("bare.git");
    let bare = Repository::init_bare(&bare_dir).unwrap();
    let sig = git2::Signature::now("Test", "test@example.invalid").unwrap();
    let tree_id = bare.treebuilder(None).unwrap().write().unwrap();
    let tree = bare.find_tree(tree_id).unwrap();
    bare.commit(Some("refs/heads/main"), &sig, &sig, "init", &tree, &[])
        .unwrap();
    bare.set_head("refs/heads/main").unwrap();
    drop(tree);
    drop(bare);

    let wt_dir = fx.area.path().join("bare-linked");
    fx.git_at(
        &bare_dir,
        &["worktree", "add", wt_dir.to_str().unwrap(), "main"],
    );

    let wb = fx.workbench();
    let OpenWorkspace::Opened { view, .. } = wb.open(async { Ok(Some(wt_dir.clone())) }).await
    else {
        panic!("linked worktree of bare repo must open");
    };
    let list = workspace_branches(&wb, &view.workspace.id)
        .expect("branch listing from linked worktree of a bare repo must succeed");
    let main = list.branches.iter().find(|b| b.name == "main").unwrap();
    assert!(main.current);
    assert_eq!(main.occupied_at, None);
}
