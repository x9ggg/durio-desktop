//! 彻底清除的前提与跳过（票 130，接缝 ①）：在临时数据区与真实核心库上建立批次与进程事实，经宿主入口预演、
//! 逐个选中与按日期选择。

use std::sync::Arc;

use durio_protocol::app::{
    AcceptScope, CleanupRefusal, ConflictChoice, RestoreChanges, RunSelection, RunStatus,
    SkippedRun,
};
use durio_protocol::supervisor::{ExecutionGrant, ProcessCollection};

use super::TraceCleanup;
use crate::review::tests::{Fx, fx, shown_file};
use crate::store::{CommandReceipt, NewInstance, NewSession, TerminalEnd};

const CASES: [CleanupRefusal; 8] = [
    CleanupRefusal::Running,
    CleanupRefusal::Paused,
    CleanupRefusal::Pinned,
    CleanupRefusal::PendingReview,
    CleanupRefusal::Conflict,
    CleanupRefusal::Restoring,
    CleanupRefusal::ProcessesRunning,
    CleanupRefusal::ProcessesUnconfirmed,
];

impl Fx {
    fn cleanup(&self) -> TraceCleanup {
        TraceCleanup::new(self.store.clone(), self.blobs.clone(), self.area.clone())
    }

    /// 一个已收束的批次；`accepted` 时改动已全部接受。
    fn batch(&self, accepted: bool) -> String {
        self.write("a.txt", "before\n");
        let batch = self.open_batch();
        self.write("a.txt", "after\n");
        self.settle(&batch);
        if accepted {
            let files = self.reviews()[0].files.clone();
            self.accept(
                &batch,
                AcceptScope::Batch,
                files.iter().map(shown_file).collect(),
            );
        }
        batch
    }

    /// 这个 Run 经 `dev_server` 启动的一个实例；`ended` 时已结束，但进程组收束未确认。
    fn dev_server(&self, ended: bool) {
        let grant = ExecutionGrant {
            read_write: vec![self.ws.display().to_string()],
            read_only: vec![],
            home: "/Users/synthetic".into(),
            denied: vec![],
            mach_services: vec![],
            listen: vec![],
        };
        let mut store = self.store.lock().unwrap();
        store
            .begin_terminal(
                &NewSession {
                    id: "session",
                    workspace_id: &self.workspace_id,
                    command: "npm run dev",
                    pty: false,
                    service_port: Some(5173),
                },
                &NewInstance {
                    id: "instance",
                    session_id: "session",
                    grant: &grant,
                    access: &[],
                    run_id: Some(&self.run_id),
                },
            )
            .unwrap();
        if ended {
            store
                .end_terminal_instance(
                    "instance",
                    &TerminalEnd::Exited(None),
                    Some(&ProcessCollection::Pending {
                        running: vec![],
                        detail: "synthetic".into(),
                    }),
                )
                .unwrap();
        }
    }

    fn finish(&self) {
        self.store
            .lock()
            .unwrap()
            .finish_run(&self.run_id, &RunStatus::Completed, None)
            .unwrap();
    }

    fn exists(&self) -> bool {
        self.store
            .lock()
            .unwrap()
            .run_detail(&self.run_id)
            .unwrap()
            .is_some()
    }
}

/// 让这个 Run 处于 `case` 所说的情形。
async fn arrange(fx: &Fx, case: CleanupRefusal) {
    let accepted = !matches!(
        case,
        CleanupRefusal::PendingReview | CleanupRefusal::Conflict
    );
    let batch = fx.batch(accepted);
    match case {
        CleanupRefusal::Paused => {
            let mut store = fx.store.lock().unwrap();
            store.mark_run_running(&fx.run_id).unwrap();
            let receipt = CommandReceipt {
                scope: "pauseRun",
                key: "k",
                content_sha256: "x",
            };
            let pause = store.begin_pause(&fx.run_id, &receipt).unwrap();
            store.mark_paused(&pause).unwrap();
        }
        CleanupRefusal::Pinned => fx.review.pin(&batch, true).unwrap(),
        CleanupRefusal::Conflict => {
            fx.write("a.txt", "after and mine\n");
            crate::restore::Restore::new(
                fx.store.clone(),
                fx.blobs.clone(),
                crate::buffers::Buffers::new(fx.store.clone(), Arc::new(|_| {})),
                crate::write_lease::WriteCoordinator::new(),
            )
            .restore(&RestoreChanges {
                batch_id: batch.clone(),
                scope: AcceptScope::Batch,
                paths: vec![],
                on_conflict: ConflictChoice::HoldBatch,
            })
            .await
            .unwrap();
        }
        CleanupRefusal::Restoring => {
            let result = fx.reviews()[0].result.clone().unwrap().checkpoint_id;
            fx.store
                .lock()
                .unwrap()
                .begin_restore(
                    &batch,
                    (AcceptScope::Batch, ConflictChoice::HoldBatch),
                    &result,
                    &[],
                )
                .unwrap();
        }
        CleanupRefusal::ProcessesRunning => fx.dev_server(false),
        CleanupRefusal::ProcessesUnconfirmed => fx.dev_server(true),
        _ => {}
    }
    if !matches!(case, CleanupRefusal::Running | CleanupRefusal::Paused) {
        fx.finish();
    }
}

#[tokio::test]
async fn a_run_that_cannot_be_erased_is_refused_when_picked_and_skipped_by_date_with_its_reason() {
    for case in CASES {
        let fx = fx().await;
        arrange(&fx, case).await;
        let skipped = vec![SkippedRun {
            run_id: fx.run_id.clone(),
            reason: case,
        }];
        let picked = RunSelection::Runs {
            run_ids: vec![fx.run_id.clone()],
        };
        let by_date = RunSelection::Before { before: i64::MAX };

        let preview = fx
            .cleanup()
            .preview_erasure(&fx.workspace_id, &picked)
            .unwrap();
        assert_eq!(
            (preview.erased, &preview.skipped),
            (vec![], &skipped),
            "{case:?}"
        );
        let refused = fx
            .cleanup()
            .erase(&fx.workspace_id, &picked, &Default::default());
        assert!(refused.is_err(), "{case:?}: {refused:?}");
        assert!(fx.exists(), "{case:?}: a refused pick erases nothing");
        let dated = fx
            .cleanup()
            .erase(&fx.workspace_id, &by_date, &Default::default())
            .unwrap();
        assert_eq!(
            (dated.erased, dated.skipped),
            (vec![], skipped),
            "{case:?}: by date it is skipped with its reason"
        );
        assert!(fx.exists(), "{case:?}");

        // 快照恢复后的重放落实账本里已获准的清除：旧快照里的运行、固定或待审阅状态不能把 Run 带回列表。
        let ledger = crate::ledger::Ledger::new(&fx.area);
        ledger
            .append(&crate::ledger::Entry::Erasure {
                at: 9,
                run_ids: vec![fx.run_id.clone()],
            })
            .unwrap();
        let replayed =
            crate::ledger::replay(&ledger, &mut fx.store.lock().unwrap(), &fx.blobs).unwrap();
        assert_eq!(replayed, 1, "{case:?}");
        assert!(
            !fx.exists(),
            "{case:?}: the replay erases it whatever its state"
        );
    }
}

/// 对照：接受了改动、没有进程的已结束 Run 可以彻底清除。
#[tokio::test]
async fn a_finished_run_with_accepted_changes_is_erased() {
    let fx = fx().await;
    fx.batch(true);
    // 它启动的开发服务器已结束，进程组已确认收束：随 Run 一起删除，会话也不再有实例。
    fx.dev_server(true);
    fx.store
        .lock()
        .unwrap()
        .settle_terminal_collection("instance", &ProcessCollection::Collected { forced: false })
        .unwrap();
    fx.finish();
    let done = fx
        .cleanup()
        .erase(
            &fx.workspace_id,
            &RunSelection::Before { before: i64::MAX },
            &Default::default(),
        )
        .unwrap();
    assert_eq!(
        (done.erased, done.skipped),
        (vec![fx.run_id.clone()], vec![])
    );
    assert!(!fx.exists());
    for table in [
        "terminal_instance",
        "terminal_session",
        "change_batch",
        "code_checkpoint",
    ] {
        assert_eq!(
            fx.store.lock().unwrap().row_count_for_test(table),
            0,
            "{table}"
        );
    }
}

/// 应用内副本：晚于所选最早一个 Run 的迁移前快照与失败材料、此后被替换的库都列出；勾选「一并删除」才删除，
/// 快照恢复列表随之变化；更早的副本不含这些记录，不列出也不删除。
#[tokio::test]
async fn the_in_app_copies_holding_the_runs_are_listed_and_deleted_only_when_asked() {
    use crate::test_support::snapshot_saved_at;
    use durio_protocol::app::{InAppCopy, InAppCopyKind};
    for delete in [false, true] {
        let fx = fx().await;
        fx.batch(true);
        fx.finish();
        let accepted = fx
            .store
            .lock()
            .unwrap()
            .run_detail(&fx.run_id)
            .unwrap()
            .unwrap()
            .run
            .accepted_at;
        let second = (accepted / 1000) as u64;
        let backups = fx.area.backups_dir();
        let older = snapshot_saved_at(&backups, 1, second - 86_400);
        let newer = snapshot_saved_at(&backups, 1, second + 1);
        let failed = snapshot_saved_at(&backups, 1, second + 2);
        let failed_path = backups.join(format!("{failed}.partial"));
        std::fs::rename(backups.join(&failed), &failed_path).unwrap();
        let replaced = fx.area.root().join("replaced");
        let old_replaced = replaced.join(format!("core-{}", accepted - 86_400_000));
        let new_replaced = replaced.join(format!("core-{}", (second + 3) * 1000));
        for dir in [&old_replaced, &new_replaced] {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join("core.db"), b"synthetic").unwrap();
        }
        let expected = vec![
            InAppCopy {
                kind: InAppCopyKind::Snapshot,
                path: backups.join(&newer).display().to_string(),
                saved_at: ((second + 1) * 1000) as i64,
                outcome: None,
            },
            InAppCopy {
                kind: InAppCopyKind::FailedSnapshot,
                path: failed_path.display().to_string(),
                saved_at: ((second + 2) * 1000) as i64,
                outcome: None,
            },
            InAppCopy {
                kind: InAppCopyKind::Replaced,
                path: new_replaced.display().to_string(),
                saved_at: ((second + 3) * 1000) as i64,
                outcome: None,
            },
        ];
        let picked = RunSelection::Runs {
            run_ids: vec![fx.run_id.clone()],
        };
        let preview = fx
            .cleanup()
            .preview_erasure(&fx.workspace_id, &picked)
            .unwrap();
        assert_eq!(preview.copies, expected);

        let shown: Vec<String> = expected.iter().map(|c| c.path.clone()).collect();
        let choice = durio_protocol::app::CopyChoice {
            delete: if delete { shown.clone() } else { vec![] },
            shown,
        };
        let done = fx
            .cleanup()
            .erase(&fx.workspace_id, &picked, &choice)
            .unwrap();
        let outcome = if delete {
            durio_protocol::app::CopyOutcome::Deleted
        } else {
            durio_protocol::app::CopyOutcome::Kept
        };
        assert_eq!(
            (done.copies, done.copies_unverified),
            (
                expected
                    .iter()
                    .map(|c| InAppCopy {
                        outcome: Some(outcome.clone()),
                        ..c.clone()
                    })
                    .collect::<Vec<_>>(),
                None
            )
        );
        for copy in &expected {
            assert_eq!(
                std::path::Path::new(&copy.path).exists(),
                !delete,
                "{copy:?} with delete = {delete}"
            );
        }
        assert!(backups.join(&older).exists() && old_replaced.exists());
        let listed: Vec<String> =
            crate::snapshot_restore::options(&fx.area, crate::store::SCHEMA_VERSION)
                .unwrap()
                .snapshots
                .into_iter()
                .map(|s| s.name)
                .collect();
        let expected_list = match delete {
            false => vec![newer.clone(), older.clone()],
            true => vec![older.clone()],
        };
        assert_eq!(listed, expected_list, "the snapshot restore list");
    }
}

/// 评审修复 S-1：清除一旦提交，副本出错也照样交回结果。删不掉的一份记为失败并继续处理其余勾选的；确认框里没有的
/// （之后才出现）不删；读不出副本目录时报「未能核实副本」。
#[tokio::test]
async fn after_the_erasure_commits_each_copy_has_its_own_outcome_and_a_failure_does_not_lose_the_result()
 {
    use crate::test_support::snapshot_saved_at;
    use durio_protocol::app::CopyOutcome;
    use std::os::unix::fs::PermissionsExt;
    let fx = fx().await;
    fx.finish();
    let accepted = fx
        .store
        .lock()
        .unwrap()
        .run_detail(&fx.run_id)
        .unwrap()
        .unwrap()
        .run
        .accepted_at;
    let second = (accepted / 1000) as u64;
    let backups = fx.area.backups_dir();
    let stuck = fx
        .area
        .root()
        .join("replaced")
        .join(format!("core-{}", (second + 1) * 1000));
    std::fs::create_dir_all(&stuck).unwrap();
    std::fs::write(stuck.join("core.db"), b"synthetic").unwrap();
    let shown = backups.join(snapshot_saved_at(&backups, 1, second + 2));
    let picked = RunSelection::Runs {
        run_ids: vec![fx.run_id.clone()],
    };
    let preview = fx
        .cleanup()
        .preview_erasure(&fx.workspace_id, &picked)
        .unwrap();
    let confirmed: Vec<String> = preview.copies.iter().map(|c| c.path.clone()).collect();
    assert_eq!(confirmed.len(), 2);
    let later = backups.join(snapshot_saved_at(&backups, 1, second + 3));
    std::fs::set_permissions(&stuck, std::fs::Permissions::from_mode(0o500)).unwrap();

    let choice = durio_protocol::app::CopyChoice {
        shown: confirmed.clone(),
        delete: confirmed,
    };
    let done = fx.cleanup().erase(&fx.workspace_id, &picked, &choice);
    std::fs::set_permissions(&stuck, std::fs::Permissions::from_mode(0o700)).unwrap();
    let done = done.expect("the erasure committed, so its result comes back");
    assert_eq!(done.erased, std::slice::from_ref(&fx.run_id));
    let outcomes: Vec<(String, CopyOutcome)> = done
        .copies
        .iter()
        .map(|c| (c.path.clone(), c.outcome.clone().unwrap()))
        .collect();
    assert_eq!(outcomes.len(), 3, "{outcomes:?}");
    assert!(
        matches!(&outcomes[0], (p, CopyOutcome::Failed { reason }) if *p == stuck.display().to_string() && !reason.is_empty()),
        "{outcomes:?}"
    );
    assert_eq!(
        outcomes[1],
        (shown.display().to_string(), CopyOutcome::Deleted)
    );
    assert_eq!(
        outcomes[2],
        (later.display().to_string(), CopyOutcome::NotConfirmed)
    );
    assert!(stuck.exists() && !shown.exists() && later.exists());
    assert_eq!(done.copies_unverified, None);
    assert!(
        fx.store
            .lock()
            .unwrap()
            .run_detail(&fx.run_id)
            .unwrap()
            .is_none(),
        "the list no longer has the erased run"
    );
}

#[tokio::test]
async fn copies_that_cannot_be_listed_are_reported_unverified_and_the_erasure_still_reports_what_it_did()
 {
    use std::os::unix::fs::PermissionsExt;
    let fx = fx().await;
    fx.finish();
    let replaced = fx.area.root().join("replaced");
    std::fs::create_dir_all(&replaced).unwrap();
    std::fs::set_permissions(&replaced, std::fs::Permissions::from_mode(0o000)).unwrap();
    let picked = RunSelection::Runs {
        run_ids: vec![fx.run_id.clone()],
    };
    let preview = fx.cleanup().preview_erasure(&fx.workspace_id, &picked);
    let done = fx
        .cleanup()
        .erase(&fx.workspace_id, &picked, &Default::default());
    std::fs::set_permissions(&replaced, std::fs::Permissions::from_mode(0o700)).unwrap();
    let preview = preview.unwrap();
    assert!(
        preview
            .copies_unverified
            .as_deref()
            .is_some_and(|r| r.contains("未能核实副本")),
        "{preview:?}"
    );
    let done = done.unwrap();
    assert_eq!(done.erased, std::slice::from_ref(&fx.run_id));
    assert!(done.copies_unverified.is_some(), "{done:?}");
}

/// 评审修复 D-2：内容清理的预演同样列出仍可能含原文的应用内副本（晚于最早一个所选 Run 的快照、失败材料与被替换库），
/// 默认保留；执行时只删除勾选的那几份，逐份记下结局。
#[tokio::test]
async fn content_cleanup_lists_the_in_app_copies_and_deletes_only_the_ticked_ones() {
    use crate::test_support::snapshot_saved_at;
    use durio_protocol::app::{CopyChoice, CopyOutcome};
    let fx = fx().await;
    fx.finish();
    let accepted = fx
        .store
        .lock()
        .unwrap()
        .run_detail(&fx.run_id)
        .unwrap()
        .unwrap()
        .run
        .accepted_at;
    let second = (accepted / 1000) as u64;
    let backups = fx.area.backups_dir();
    let older = backups.join(snapshot_saved_at(&backups, 1, second - 86_400));
    let kept = backups.join(snapshot_saved_at(&backups, 1, second + 1));
    let ticked = backups.join(snapshot_saved_at(&backups, 1, second + 2));
    let picked = RunSelection::Runs {
        run_ids: vec![fx.run_id.clone()],
    };

    let preview = fx.cleanup().preview(&fx.workspace_id, &picked).unwrap();
    let listed: Vec<String> = preview.copies.iter().map(|c| c.path.clone()).collect();
    assert_eq!(
        listed,
        [kept.display().to_string(), ticked.display().to_string()],
        "the older snapshot predates the run"
    );
    assert!(preview.copies.iter().all(|c| c.outcome.is_none()));

    let choice = CopyChoice {
        shown: listed.clone(),
        delete: vec![ticked.display().to_string()],
    };
    let done = fx
        .cleanup()
        .clean(&fx.workspace_id, &picked, &choice)
        .unwrap();
    let outcomes: Vec<Option<CopyOutcome>> =
        done.copies.iter().map(|c| c.outcome.clone()).collect();
    assert_eq!(
        outcomes,
        [Some(CopyOutcome::Kept), Some(CopyOutcome::Deleted)]
    );
    assert!(kept.exists() && !ticked.exists() && older.exists());
}
