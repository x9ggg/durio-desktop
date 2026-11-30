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

/// M4：多个 Run 共用同一个 Turn 时，彻底清除其中一个不得因 `DELETE FROM turn` 触发
/// `FOREIGN KEY constraint failed`，并保住存活 Run 的 Turn；全部清除后 Turn 随之删除。
#[tokio::test]
async fn erasing_runs_that_share_a_turn_avoids_foreign_key_failure_and_keeps_surviving_turn() {
    let fx = fx().await;
    fx.finish();
    {
        let store = fx.store.lock().unwrap();
        store.inject_failure_for_test(&format!(
            "INSERT INTO run (id, task_id, turn_id, agent_instance_id, project_id, workspace_id, workspace_root,
                 agent_provider, sdk_package, sdk_version, adapter_version, model_service, model_id, protocol,
                 upstream_base_url, relay_endpoint, status, output, accepted_at, ended_at)
             SELECT 'shared-run-2', task_id, turn_id, agent_instance_id, project_id, workspace_id, workspace_root,
                 agent_provider, sdk_package, sdk_version, adapter_version, model_service, model_id, protocol,
                 upstream_base_url, relay_endpoint, 'completed', 'second', accepted_at + 1, ended_at + 1
             FROM run WHERE id = '{}';",
            fx.run_id
        ));
    }

    let first_pick = RunSelection::Runs {
        run_ids: vec![fx.run_id.clone()],
    };
    let preview = fx
        .cleanup()
        .preview_erasure(&fx.workspace_id, &first_pick)
        .unwrap();
    assert_eq!(preview.erased, vec![fx.run_id.clone()]);

    let done = fx
        .cleanup()
        .erase(&fx.workspace_id, &first_pick, &Default::default())
        .unwrap();
    assert_eq!(done.erased, vec![fx.run_id.clone()]);
    assert!(!fx.exists());
    assert!(
        fx.store
            .lock()
            .unwrap()
            .run_detail("shared-run-2")
            .unwrap()
            .is_some(),
        "the surviving run and its shared turn remain intact"
    );
    assert_eq!(fx.store.lock().unwrap().row_count_for_test("turn"), 1);

    let second_pick = RunSelection::Runs {
        run_ids: vec!["shared-run-2".into()],
    };
    let done2 = fx
        .cleanup()
        .erase(&fx.workspace_id, &second_pick, &Default::default())
        .unwrap();
    assert_eq!(done2.erased, vec!["shared-run-2".to_owned()]);
    assert_eq!(fx.store.lock().unwrap().row_count_for_test("turn"), 0);
}

/// M4：账本重放包含重复 `run_ids` 时先去重，不因二次删除同一 Run 触发 `QueryReturnedNoRows`。
#[tokio::test]
async fn replaying_duplicate_run_ids_erases_once_without_error() {
    let fx = fx().await;
    fx.finish();
    let duplicates = vec![fx.run_id.clone(), fx.run_id.clone()];
    let erased = fx
        .store
        .lock()
        .unwrap()
        .erase_runs(
            &duplicates,
            &std::collections::HashMap::new(),
            9,
            crate::store::Erasing::Replay,
            |_| Ok(()),
        )
        .unwrap();
    assert_eq!(erased.done.erased, vec![fx.run_id.clone()]);
    assert!(!fx.exists());
}

/// 票 136 / M4：`trace_cleanup` 经 `CoreStore::lock` 访问核心库，锁已损坏时拒绝操作而不是沿用损坏状态。
#[tokio::test]
async fn trace_cleanup_rejects_a_poisoned_store_lock() {
    let fx = fx().await;
    fx.finish();
    let store = fx.store.clone();
    let _ = std::thread::spawn(move || {
        let _guard = store.lock().unwrap();
        panic!("intentional poison for test");
    })
    .join();
    let pick = RunSelection::Runs {
        run_ids: vec![fx.run_id.clone()],
    };
    let cleanup = fx.cleanup();
    for result in [
        cleanup.preview(&fx.workspace_id, &pick).err(),
        cleanup
            .clean(&fx.workspace_id, &pick, &Default::default())
            .err(),
        cleanup.preview_erasure(&fx.workspace_id, &pick).err(),
        cleanup
            .erase(&fx.workspace_id, &pick, &Default::default())
            .err(),
    ] {
        let err = result.expect("poisoned store must return Err");
        assert!(err.contains("锁已损坏"), "{err}");
    }
}

/// 票 133：彻底清除与内容清理的只读预演都不写 WAL，预演快照打开后不占 `Mutex<CoreStore>`，
/// 且预演的共享附件结论（含检查点被连带删除与跨 Run 共享）与正式执行 100% 一致。
#[tokio::test]
async fn preview_uses_readonly_snapshot_without_growing_wal_or_holding_store_lock_and_matches_erasure()
 {
    let fx = fx().await;
    // 在本 Run 上建一个改动批次（其检查点持有 a.txt）并在 Turn 上附带同一内容的附件：
    // 内容清理保留检查点 -> 应报告共享；彻底清除连同检查点一起删除 -> 不应报告共享。
    fx.batch(true);
    let after_blob = fx.blobs.put(b"after\n", "text/plain").unwrap();
    {
        let store = fx.store.lock().unwrap();
        store.inject_failure_for_test(&format!(
            "INSERT OR IGNORE INTO blob (id, byte_len, media_type, created_at)
                 VALUES ('{}', 6, 'text/plain', 1);
             INSERT INTO turn_context (turn_id, ordinal, role, path, sha256, size, state, snapshot_blob, truncated)
                 VALUES ((SELECT turn_id FROM run WHERE id = '{}'), 1, 'attachment', 'a.txt', '{}', 6, 'sent', '{}', 0);",
            after_blob.id(),
            fx.run_id,
            after_blob.id(),
            after_blob.id()
        ));
    }
    fx.finish();

    let snapshot = fx.store.lock().unwrap().cleanup_snapshot().unwrap();
    // 快照打开后，CoreStore 锁已释放，主线程同步查询与只读预演可同时进行。
    let _concurrent_store_lock = fx.store.lock().unwrap();
    let by_date = RunSelection::Before { before: i64::MAX };
    let (clean_snap, _) = snapshot
        .preview_content_cleanup(&fx.workspace_id, &by_date, "unused-empty-id")
        .unwrap();
    assert_eq!(
        clean_snap.shared_attachments,
        vec![durio_protocol::app::SharedAttachment {
            run_id: fx.run_id.clone(),
            path: Some("a.txt".into()),
        }],
        "content cleanup keeps the checkpoint, so a.txt stays referenced"
    );
    let erase_snap = snapshot
        .preview_trace_erasure(
            &fx.workspace_id,
            &by_date,
            &std::collections::HashMap::new(),
        )
        .unwrap();
    assert_eq!(
        erase_snap.done.shared_attachments,
        vec![],
        "erasure removes the run's own batch and checkpoint, so a.txt is no longer referenced"
    );
    drop(_concurrent_store_lock);
    drop(snapshot);

    // 经 TraceCleanup::preview / preview_erasure 走完整只读路径：零 WAL 增长。
    let wal_path = fx.area.root().join("core.db-wal");
    fx.store
        .lock()
        .unwrap()
        .inject_failure_for_test("PRAGMA wal_checkpoint(TRUNCATE);");
    let wal_before = std::fs::metadata(&wal_path).map(|m| m.len()).unwrap_or(0);
    let cleanup_preview = fx.cleanup().preview(&fx.workspace_id, &by_date).unwrap();
    let erasure_preview = fx
        .cleanup()
        .preview_erasure(&fx.workspace_id, &by_date)
        .unwrap();
    let wal_after = std::fs::metadata(&wal_path).map(|m| m.len()).unwrap_or(0);
    assert_eq!(wal_after, wal_before, "previews must not mutate WAL");
    assert_eq!(
        cleanup_preview.shared_attachments,
        clean_snap.shared_attachments
    );
    assert_eq!(
        erasure_preview.shared_attachments,
        erase_snap.done.shared_attachments
    );

    let executed = fx
        .cleanup()
        .erase(&fx.workspace_id, &by_date, &Default::default())
        .unwrap();
    assert_eq!(executed.erased, erasure_preview.erased);
    assert_eq!(executed.skipped, erasure_preview.skipped);
    assert_eq!(
        executed.shared_attachments,
        erasure_preview.shared_attachments
    );
}

/// Fix 2：「全部工作目录」（`RunScope::Project`）下的内容清理与彻底清除必须包含兄弟工作目录与已软移除工作目录的 Run，
/// 绝不静默丢弃；兄弟工作目录中尚在运行的 Run 必须如实出现在 `skipped` 中。
#[tokio::test]
async fn project_scope_cleanup_and_erasure_include_sibling_and_removed_workspaces_and_report_skips_honestly()
 {
    let fx = fx().await;
    fx.finish(); // run_id on ws A (completed)

    let project_id: String = fx
        .store
        .lock()
        .unwrap()
        .current_project()
        .unwrap()
        .unwrap()
        .project
        .id;
    let dir_b = tempfile::tempdir().unwrap();
    let dir_c = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let protected = crate::workspace::ProtectedDirs::new(home.path(), fx.area.root());
    let root_b = crate::workspace::check(dir_b.path(), &protected).unwrap();
    let root_c = crate::workspace::check(dir_c.path(), &protected).unwrap();

    let (ws_b, ws_c) = {
        let mut store = fx.store.lock().unwrap();
        let ws_b = match store
            .add_workspace_to_project(&project_id, &root_b)
            .unwrap()
        {
            crate::store::AddWorkspaceStored::Added { workspace, .. } => workspace.id,
            other => panic!("expected Added for ws_b, got {other:?}"),
        };
        let ws_c = match store
            .add_workspace_to_project(&project_id, &root_c)
            .unwrap()
        {
            crate::store::AddWorkspaceStored::Added { workspace, .. } => workspace.id,
            other => panic!("expected Added for ws_c, got {other:?}"),
        };
        let binding = durio_protocol::app::ProviderBinding {
            agent_provider: "pi-sdk".into(),
            sdk_package: "@earendil-works/pi-coding-agent".into(),
            sdk_version: "1.4.0".into(),
            adapter_version: "0.1.0".into(),
            service_id: None,
            model_service: "fake".into(),
            model_id: "fake-model".into(),
            protocol: "openai-responses".into(),
            upstream_base_url: "http://127.0.0.1:1/v1".into(),
            relay_endpoint: "http://127.0.0.1:2/runs/x/v1".into(),
            credential_source: None,
            model_source: None,
            parameters: None,
        };
        for (run_id, ws_id, finish) in [
            ("run-b-done", ws_b.as_str(), true),
            ("run-b-live", ws_b.as_str(), false),
            ("run-c-removed", ws_c.as_str(), true),
        ] {
            store
                .accept_run(crate::store::NewRun {
                    run_id,
                    workspace_id: ws_id,
                    input: "secret-sibling",
                    binding: &binding,
                })
                .unwrap();
            if finish {
                store
                    .finish_run(run_id, &RunStatus::Completed, Some("done"))
                    .unwrap();
            }
        }
        // 软移除 ws_c：其历史 Run 仍属于该项目，不应在「全部工作目录」下被静默跳过。
        store.remove_workspace(&ws_c, |_| None).unwrap();
        (ws_b, ws_c)
    };

    let scope = crate::store::RunScope::Project(&project_id);
    let by_date = RunSelection::Before { before: i64::MAX };
    let cleanup = fx.cleanup();

    // 1. 内容清理预演与执行：覆盖 ws A + ws B（completed）+ 已移除 ws C，同时如实把 ws B 上运行中的 run-b-live 列为 skipped。
    let clean_preview = cleanup.preview_in(scope, &by_date).unwrap();
    assert_eq!(
        clean_preview.cleared,
        vec![
            "run-c-removed".to_owned(),
            "run-b-done".to_owned(),
            fx.run_id.clone()
        ]
    );
    assert_eq!(
        clean_preview.skipped,
        vec![SkippedRun {
            run_id: "run-b-live".into(),
            reason: CleanupRefusal::Running,
        }]
    );

    let cleaned = cleanup
        .clean_in(scope, &by_date, &Default::default())
        .unwrap();
    assert_eq!(cleaned.cleared, clean_preview.cleared);
    assert_eq!(cleaned.skipped, clean_preview.skipped);

    // 2. 逐个勾选兄弟工作目录的 Run（含运行中 Run）：整次拒绝并如实报错，绝不静默返回空结果。
    let pick_live_sibling = RunSelection::Runs {
        run_ids: vec!["run-b-done".into(), "run-b-live".into()],
    };
    let refused = cleanup
        .erase_in(scope, &pick_live_sibling, &Default::default())
        .unwrap_err();
    assert!(refused.contains("run-b-live"), "{refused}");

    // 3. 彻底清除预演与执行（按日期）：清除 ws A、ws B completed、已移除 ws C，跳过 run-b-live，且各自落库 history_gap。
    let erase_preview = cleanup.preview_erasure_in(scope, &by_date).unwrap();
    assert_eq!(
        erase_preview.erased,
        vec![
            "run-c-removed".to_owned(),
            "run-b-done".to_owned(),
            fx.run_id.clone()
        ]
    );
    assert_eq!(
        erase_preview.skipped,
        vec![SkippedRun {
            run_id: "run-b-live".into(),
            reason: CleanupRefusal::Running,
        }]
    );

    let erased = cleanup
        .erase_in(scope, &by_date, &Default::default())
        .unwrap();
    assert_eq!(erased.erased, erase_preview.erased);
    assert_eq!(erased.skipped, erase_preview.skipped);
    let store = fx.store.lock().unwrap();
    assert_eq!(
        store
            .workspace_history_gaps(&fx.workspace_id)
            .unwrap()
            .len(),
        1
    );
    assert_eq!(store.workspace_history_gaps(&ws_b).unwrap().len(), 1);
    assert_eq!(store.workspace_history_gaps(&ws_c).unwrap().len(), 1);
}

/// 票 152：`parse_replaced_dir`、`in_app_copies` 与 `storage_usage::measure` 统一识别 `replaced/core-<ms>-corrupt/`。
#[tokio::test]
async fn in_app_copies_and_storage_usage_recognize_corrupt_replaced_dirs() {
    use durio_protocol::app::{InAppCopy, InAppCopyKind};

    let fx = fx().await;
    fx.batch(true);
    fx.finish();
    let (project_id, accepted) = {
        let store = fx.store.lock().unwrap();
        let project_id = store.current_project().unwrap().unwrap().project.id;
        let accepted = store
            .run_detail(&fx.run_id)
            .unwrap()
            .unwrap()
            .run
            .accepted_at;
        (project_id, accepted)
    };
    let replaced = fx.area.root().join("replaced");
    let old_corrupt = replaced.join(format!("core-{}-corrupt", accepted - 86_400_000));
    let normal_replaced = replaced.join(format!("core-{}", accepted + 1_000));
    let corrupt_replaced = replaced.join(format!("core-{}-corrupt", accepted + 2_000));
    for (dir, payload) in [
        (&old_corrupt, b"old-corrupt-bytes".as_slice()),
        (&normal_replaced, b"normal-replaced-bytes".as_slice()),
        (&corrupt_replaced, b"new-corrupt-db-bytes".as_slice()),
    ] {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("core.db"), payload).unwrap();
    }
    std::fs::write(corrupt_replaced.join("core.db-wal"), b"corrupt-wal").unwrap();

    let (copies, unverified) = super::in_app_copies(&fx.area, accepted);
    assert_eq!(unverified, None);
    assert_eq!(
        copies,
        vec![
            InAppCopy {
                kind: InAppCopyKind::Replaced,
                path: normal_replaced.display().to_string(),
                saved_at: accepted + 1_000,
                outcome: None,
            },
            InAppCopy {
                kind: InAppCopyKind::Replaced,
                path: corrupt_replaced.display().to_string(),
                saved_at: accepted + 2_000,
                outcome: None,
            },
        ],
        "both normal and -corrupt replaced dirs after earliest are listed, while older -corrupt dir is excluded"
    );

    let usage = crate::storage_usage::measure(&fx.store, &fx.area, &project_id).unwrap();
    assert_eq!(usage.global.replaced_count, 3);
    let expected_replaced_bytes = b"old-corrupt-bytes".len() as u64
        + b"normal-replaced-bytes".len() as u64
        + b"new-corrupt-db-bytes".len() as u64
        + b"corrupt-wal".len() as u64;
    assert_eq!(usage.global.replaced_bytes, expected_replaced_bytes);
    assert!(usage.global.total_bytes >= expected_replaced_bytes);
}
