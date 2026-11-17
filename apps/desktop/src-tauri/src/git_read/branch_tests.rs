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
