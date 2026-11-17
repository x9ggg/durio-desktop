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
