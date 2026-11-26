//! 票 122 经接缝 ①：同一 Repository 的主工作树与 linked worktree 各作为一个 Workspace。
use super::*;
use crate::test_support::git::GitFixture;
use crate::write_lease::{WriteCoordinator, WriteScope};
use durio_protocol::app::OpenWorkspace;
use durio_protocol::git::GitHead;
use durio_protocol::git_history::{GitHistoryRead, GitHistoryRequest};
use futures_util::FutureExt;

async fn open(wb: &crate::workspace::Workbench, root: &Path) -> String {
    let root = root.to_path_buf();
    let OpenWorkspace::Opened { view, .. } = wb.open(async { Ok(Some(root)) }).await else {
        panic!("the worktree opens as a Workspace");
    };
    view.workspace.id
}

#[tokio::test]
async fn the_linked_worktree_panel_shows_shared_branch_changes_made_in_the_main_worktree() {
    let fx = GitFixture::new();
    fx.write("file", "base\n");
    fx.commit();
    let linked = fx.area.path().join("linked");
    fx.git(&["worktree", "add", "-qb", "linked", linked.to_str().unwrap()]);
    let wb = fx.workbench();
    let _main = open(&wb, &fx.root).await;
    let other = open(&wb, &linked).await;
    let before = workspace_branches(&wb, &other).unwrap();
    assert!(!before.branches.iter().any(|b| b.name == "fresh"));

    fx.write("file", "main moved on\n");
    fx.commit();
    let moved = fx.git(&["rev-parse", "HEAD"]);
    fx.git(&["switch", "-qc", "fresh"]);

    let after = workspace_branches(&wb, &other).unwrap();
    let row = |name: &str| after.branches.iter().find(|b| b.name == name).unwrap();
    let main_root = fx.root.canonicalize().unwrap();
    assert_eq!(
        row("fresh").occupied_at.as_deref(),
        main_root.to_str(),
        "a branch the main worktree created and checked out is listed as occupied there"
    );
    assert_eq!(
        row("main").occupied_at,
        None,
        "the branch the main worktree left is free to choose from the linked worktree"
    );
    assert_eq!(row("main").unavailable, None);
    assert!(row("linked").current);
    assert_eq!(
        after.head,
        GitHead::Branch {
            name: "linked".into()
        },
        "the linked worktree's own HEAD did not move"
    );
    let commit = workspace_history(
        &wb,
        &other,
        GitHistoryRequest::Commit { sha: moved.clone() },
    )
    .unwrap();
    assert!(
        matches!(commit, GitHistoryRead::Commit { details } if details.commit.sha == moved),
        "the main worktree's new commit is readable from the linked worktree through the shared objects"
    );
}

#[tokio::test]
async fn a_linked_worktree_inside_the_main_worktree_shares_its_write_ownership() {
    let fx = GitFixture::new();
    fx.write("file", "base\n");
    fx.commit();
    let nested = fx.root.join("nested-linked");
    let apart = fx.area.path().join("apart-linked");
    fx.git(&["worktree", "add", "-qb", "nested", nested.to_str().unwrap()]);
    fx.git(&["worktree", "add", "-qb", "apart", apart.to_str().unwrap()]);
    let wb = fx.workbench();
    let mut scopes = Vec::new();
    for root in [&fx.root, &nested, &apart] {
        let id = open(&wb, root).await;
        let (path, identity) = wb
            .store()
            .lock()
            .unwrap()
            .workspace_root(&id)
            .unwrap()
            .unwrap();
        scopes.push(WriteScope::new(path, identity));
    }
    let writes = WriteCoordinator::new();
    let held = writes
        .acquire(scopes[0].clone())
        .now_or_never()
        .expect("the main worktree's writer gets ownership");
    let mut waiting = Box::pin(writes.acquire(scopes[1].clone()));
    assert!(
        (&mut waiting).now_or_never().is_none(),
        "the nested linked worktree waits for the main worktree's writer"
    );
    assert!(
        writes.acquire(scopes[2].clone()).now_or_never().is_some(),
        "a linked worktree outside the main worktree writes at the same time"
    );
    drop(held);
    assert!(
        waiting.now_or_never().is_some(),
        "the nested linked worktree writes once the main worktree's writer is done"
    );
}
