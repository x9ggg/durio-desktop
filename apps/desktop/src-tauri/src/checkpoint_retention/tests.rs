//! 检查点保留在临时数据区与真实核心库上的行为（接缝 ①）：批次按宿主的顺序建立（登记、基线、写入、收束、结果），
//! 时钟与阈值注入，不真的等 30 天或写 5 GB。

use std::sync::Arc;

use durio_protocol::app::{AcceptScope, ChangeBatchView, RunStatus};

use super::*;
use crate::review::tests::{Fx, fx, shown_file};

const DAY_MS: i64 = 24 * 3_600_000;

impl Fx {
    /// 一个已收束、改动全部接受、Run 已结束的批次：只剩期限与容量决定它的检查点。
    fn settled_batch(&self, path: &str, before: &str, after: &str) -> String {
        self.write(path, before);
        let batch = self.open_batch();
        self.write(path, after);
        self.settle(&batch);
        let files = self
            .reviews()
            .into_iter()
            .find(|b| b.batch_id == batch)
            .unwrap()
            .files;
        self.accept(
            &batch,
            AcceptScope::Batch,
            files.iter().map(shown_file).collect(),
        );
        self.end_run();
        batch
    }

    fn end_run(&self) {
        self.store
            .lock()
            .unwrap()
            .finish_run(&self.run_id, &RunStatus::Completed, None)
            .unwrap();
    }

    fn batch_view(&self, batch: &str) -> ChangeBatchView {
        let store = self.store.lock().unwrap();
        let detail = store.run_detail(&self.run_id).unwrap().unwrap();
        detail
            .change_batches
            .into_iter()
            .find(|b| b.id == batch)
            .unwrap()
    }

    fn retention(&self, limits: Limits) -> Retention {
        Retention::with_limits(self.store.clone(), self.blobs.clone(), limits)
    }
}

#[tokio::test]
async fn a_checkpoint_expires_thirty_days_after_its_batch_settles_and_the_batch_stays() {
    let fx = fx().await;
    let batch = fx.settled_batch("a.txt", "before\n", "after\n");
    let ended = fx.batch_view(&batch).ended_at.unwrap();
    let captured = fx.batch_view(&batch).baseline.unwrap().captured_at;
    let earliest = || fx.review.earliest_restorable(&fx.workspace_id).unwrap();
    assert_eq!(earliest(), Some(captured));
    let mut retention = fx.retention(LIMITS);

    retention.sweep(&|| ended + 29 * DAY_MS, i64::MAX);
    assert_eq!(fx.batch_view(&batch).checkpoint_cleared_at, None);
    assert_eq!(fx.reviews()[0].files.len(), 1);

    let at = ended + 30 * DAY_MS;
    retention.sweep(&|| at, i64::MAX);
    let view = fx.batch_view(&batch);
    assert_eq!(view.checkpoint_cleared_at, Some(at), "{view:?}");
    let [review] = &fx.reviews()[..] else {
        panic!("the batch record stays: {:?}", fx.reviews());
    };
    assert_eq!(review.checkpoint_cleared_at, Some(at));
    assert!(
        review.files.is_empty(),
        "no reviewable change is left: {review:?}"
    );
    assert_eq!(fx.store.lock().unwrap().checkpoint_bytes().unwrap(), 0);
    assert_eq!(
        earliest(),
        None,
        "a cleared batch is no longer a restore point"
    );
}

/// 每一种保留理由都挡住过期的清理，判断可以单独调用；理由消失后（取消固定）重新参与保留规则。
#[tokio::test]
async fn pinned_pending_conflicted_restoring_and_in_flight_checkpoints_are_kept() {
    for expected in [
        Hold::Pinned,
        Hold::PendingReview,
        Hold::Conflict,
        Hold::Restoring,
        Hold::RunInFlight,
    ] {
        let fx = fx().await;
        fx.write("a.txt", "before\n");
        let batch = fx.open_batch();
        fx.write("a.txt", "after\n");
        fx.settle(&batch);
        if expected != Hold::PendingReview && expected != Hold::Conflict {
            let files = fx.reviews()[0].files.clone();
            fx.accept(
                &batch,
                AcceptScope::Batch,
                files.iter().map(shown_file).collect(),
            );
        }
        match expected {
            Hold::Pinned => fx.review.pin(&batch, true).unwrap(),
            Hold::Conflict => {
                fx.write("a.txt", "after and mine\n");
                let outcome = restore(&fx)
                    .restore(&durio_protocol::app::RestoreChanges {
                        batch_id: batch.clone(),
                        scope: AcceptScope::Batch,
                        paths: vec![],
                        on_conflict: durio_protocol::app::ConflictChoice::HoldBatch,
                    })
                    .await
                    .unwrap();
                assert!(
                    matches!(&outcome, durio_protocol::app::RestoreOutcome::Done { restore }
                        if restore.state == durio_protocol::app::RestoreState::Held),
                    "{outcome:?}"
                );
            }
            Hold::Restoring => {
                let result = fx.reviews()[0].result.clone().unwrap().checkpoint_id;
                fx.store
                    .lock()
                    .unwrap()
                    .begin_restore(
                        &batch,
                        (
                            AcceptScope::Batch,
                            durio_protocol::app::ConflictChoice::HoldBatch,
                        ),
                        &result,
                        &[],
                    )
                    .unwrap();
            }
            _ => {}
        }
        if expected != Hold::RunInFlight {
            fx.end_run();
        }
        let mut retention = fx.retention(LIMITS);

        assert_eq!(retention.hold(&batch).unwrap(), Some(expected));
        assert_eq!(fx.batch_view(&batch).pinned, expected == Hold::Pinned);
        let later = fx.batch_view(&batch).ended_at.unwrap() + 31 * DAY_MS;
        retention.sweep(&|| later, i64::MAX);
        assert_eq!(
            fx.batch_view(&batch).checkpoint_cleared_at,
            None,
            "{expected:?} keeps the checkpoint"
        );
        assert_eq!(fx.reviews()[0].files.len(), 1, "{expected:?}");

        if expected == Hold::Pinned {
            fx.review.pin(&batch, false).unwrap();
            assert_eq!(retention.hold(&batch).unwrap(), None);
            retention.sweep(&|| later, i64::MAX);
            assert_eq!(fx.batch_view(&batch).checkpoint_cleared_at, Some(later));
        }
    }
}

fn restore(fx: &Fx) -> crate::restore::Restore {
    crate::restore::Restore::new(
        fx.store.clone(),
        fx.blobs.clone(),
        crate::buffers::Buffers::new(fx.store.clone(), Arc::new(|_| {})),
        crate::write_lease::WriteCoordinator::new(),
    )
}

/// 容量按检查点引用的不同 Blob 去重计算；超过上限时从最早收束的开始清理，回到上限以内即停。
#[tokio::test]
async fn over_capacity_clears_the_oldest_until_the_deduplicated_bytes_fit() {
    let fx = fx().await;
    let [a, b, c] = ["a", "b", "c"].map(|x| format!("{}\n", x.repeat(99)));
    let first = fx.settled_batch("f.txt", &a, &b);
    let second = fx.settled_batch("f.txt", &b, &c);
    assert_eq!(
        fx.store.lock().unwrap().checkpoint_bytes().unwrap(),
        300,
        "b is in the first result and the second baseline, and counts once"
    );
    let now = fx.batch_view(&second).ended_at.unwrap() + DAY_MS;
    let mut retention = fx.retention(Limits {
        max_bytes: 250,
        ..LIMITS
    });

    retention.sweep(&|| now, i64::MAX);

    assert_eq!(fx.batch_view(&first).checkpoint_cleared_at, Some(now));
    assert_eq!(fx.batch_view(&second).checkpoint_cleared_at, None);
    assert_eq!(fx.store.lock().unwrap().checkpoint_bytes().unwrap(), 200);
}

/// 检查点清理是维护作业的一项工作：同一个时间片里运行，范围与结果写进宿主日志。
#[tokio::test]
async fn the_maintenance_job_clears_expired_checkpoints_and_logs_the_pass() {
    let fx = fx().await;
    let batch = fx.settled_batch("a.txt", "before\n", "after\n");
    let later = fx.batch_view(&batch).ended_at.unwrap() + 31 * DAY_MS;

    crate::maintenance::Maintenance::new(
        fx.store.clone(),
        fx.blobs.clone(),
        fx.area.clone(),
        Arc::new(move || later),
    )
    .run_once();

    assert_eq!(fx.batch_view(&batch).checkpoint_cleared_at, Some(later));
    let log = std::fs::read_to_string(fx.area.logs().host.path()).unwrap();
    let record: serde_json::Value = log
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .rfind(|record| record["event"] == "maintenance")
        .unwrap();
    assert_eq!(record["checkpoints"]["cleared"], 1, "{record}");
    assert_eq!(record["checkpoints"]["complete"], true, "{record}");
}

/// 时钟每读一次走 3 分钟：5 分钟的时间片里判断两个批次后让出。下次从断点继续，不重新判断断点之前保留下来的批次；
/// 走完一轮后断点清空。
#[tokio::test]
async fn a_sweep_yields_when_its_slice_is_used_and_the_next_resumes_from_the_break() {
    let fx = fx().await;
    let batches: Vec<String> = ["a", "b", "c"]
        .iter()
        .map(|name| fx.settled_batch(&format!("{name}.txt"), "before\n", "after\n"))
        .collect();
    fx.store
        .lock()
        .unwrap()
        .set_batch_pinned(&batches[0], true, 1)
        .unwrap();
    let start = fx.batch_view(&batches[2]).ended_at.unwrap() + 31 * DAY_MS;
    let ticks = std::sync::atomic::AtomicI64::new(0);
    let clock = || start + ticks.fetch_add(1, std::sync::atomic::Ordering::SeqCst) * 3 * 60_000;
    let mut retention = fx.retention(LIMITS);

    let first = retention.sweep(&clock, start + 5 * 60_000);
    assert!(!first.complete, "{first:?}");
    assert_eq!((first.held, first.cleared), (1, 1), "{first:?}");
    assert_eq!(first.to.as_ref().map(|to| &to.1), Some(&batches[1]));

    let second = retention.sweep(&clock, clock() + 5 * 60_000);
    assert_eq!(second.from, first.to, "{second:?}");
    assert_eq!((second.held, second.cleared), (0, 1), "{second:?}");
    assert!(second.complete, "{second:?}");
    assert!(fx.batch_view(&batches[2]).checkpoint_cleared_at.is_some());

    let again = retention.sweep(&clock, clock() + 5 * 60_000);
    assert_eq!(
        (&again.from, again.held, again.cleared),
        (&None, 1, 0),
        "{again:?}"
    );
}

/// 已清理的批次不再是恢复点：恢复请求按「检查点已清理」拒绝，什么都不写。
#[tokio::test]
async fn a_cleared_batch_refuses_to_restore() {
    let fx = fx().await;
    let batch = fx.settled_batch("a.txt", "before\n", "after\n");
    let later = fx.batch_view(&batch).ended_at.unwrap() + 31 * DAY_MS;
    fx.retention(LIMITS).sweep(&|| later, i64::MAX);

    let outcome = restore(&fx)
        .restore(&durio_protocol::app::RestoreChanges {
            batch_id: batch,
            scope: AcceptScope::Batch,
            paths: vec![],
            on_conflict: durio_protocol::app::ConflictChoice::HoldBatch,
        })
        .await
        .unwrap();

    assert_eq!(
        outcome,
        durio_protocol::app::RestoreOutcome::Refused {
            reason: durio_protocol::app::RestoreRefusal::CheckpointCleared
        }
    );
    assert_eq!(
        std::fs::read_to_string(fx.ws.join("a.txt")).unwrap(),
        "after\n"
    );
}

/// 写入批次开始前腾出容量：超过上限时先清理可以安全清理的（不看期限），仍超过就拒绝并说明原因与出路。
#[tokio::test]
async fn making_room_clears_what_it_safely_can_and_refuses_when_nothing_can_go() {
    let fx = fx().await;
    let old = fx.settled_batch("a.txt", "a\n", "aa\n");
    let pinned = fx.settled_batch("b.txt", "b\n", "bb\n");
    fx.store
        .lock()
        .unwrap()
        .set_batch_pinned(&pinned, true, 1)
        .unwrap();
    let full = Limits {
        max_bytes: 0,
        ..LIMITS
    };

    let refused = fx.retention(full).make_room().unwrap_err();

    assert!(fx.batch_view(&old).checkpoint_cleared_at.is_some());
    assert_eq!(fx.batch_view(&pinned).checkpoint_cleared_at, None);
    for words in [
        "超过 0 字节",
        "没有可以安全清理",
        &format!("批次 {pinned}：已固定，可以取消固定"),
    ] {
        assert!(refused.contains(words), "{refused}");
    }
    assert_eq!(
        fx.retention(Limits {
            max_bytes: i64::MAX,
            ..LIMITS
        })
        .make_room(),
        Ok(())
    );
}

/// 整批拒绝（恢复回基线）之后没有待审阅的改动：它的检查点照常按期限清理。
#[tokio::test]
async fn a_batch_restored_to_its_baseline_is_no_longer_pending() {
    let fx = fx().await;
    fx.write("a.txt", "before\n");
    let batch = fx.open_batch();
    fx.write("a.txt", "after\n");
    fx.settle(&batch);
    let outcome = restore(&fx)
        .restore(&durio_protocol::app::RestoreChanges {
            batch_id: batch.clone(),
            scope: AcceptScope::Batch,
            paths: vec![],
            on_conflict: durio_protocol::app::ConflictChoice::HoldBatch,
        })
        .await
        .unwrap();
    assert!(
        matches!(&outcome, durio_protocol::app::RestoreOutcome::Done { restore }
            if restore.state == durio_protocol::app::RestoreState::Restored),
        "{outcome:?}"
    );
    fx.end_run();
    let mut retention = fx.retention(LIMITS);

    assert_eq!(retention.hold(&batch).unwrap(), None);
    let later = fx.batch_view(&batch).ended_at.unwrap() + 31 * DAY_MS;
    retention.sweep(&|| later, i64::MAX);
    assert_eq!(fx.batch_view(&batch).checkpoint_cleared_at, Some(later));
}

/// 评审修复 D-1：硬退出留下没有结束的恢复；下次启动核对时了结它（只解除「恢复中」，不填结束、不补结局），
/// 之后批次只按固定、待审阅、冲突等其他事实保留。重复启动不改了结时间。
#[tokio::test]
async fn an_interrupted_restore_is_settled_at_the_next_start_and_then_holds_only_by_its_other_facts()
 {
    for (accepted, after) in [(true, None), (false, Some(Hold::PendingReview))] {
        let fx = fx().await;
        fx.write("a.txt", "before\n");
        let batch = fx.open_batch();
        fx.write("a.txt", "after\n");
        fx.settle(&batch);
        if accepted {
            let files = fx.reviews()[0].files.clone();
            fx.accept(
                &batch,
                AcceptScope::Batch,
                files.iter().map(shown_file).collect(),
            );
        }
        fx.end_run();
        let result = fx.reviews()[0].result.clone().unwrap().checkpoint_id;
        fx.store
            .lock()
            .unwrap()
            .begin_restore(
                &batch,
                (
                    AcceptScope::Batch,
                    durio_protocol::app::ConflictChoice::HoldBatch,
                ),
                &result,
                &[],
            )
            .unwrap();
        let retention = fx.retention(LIMITS);
        assert_eq!(retention.hold(&batch).unwrap(), Some(Hold::Restoring));

        fx.store
            .lock()
            .unwrap()
            .reconcile_last_run("synthetic lost")
            .unwrap();
        let settled = fx.store.lock().unwrap().restores(&batch).unwrap().remove(0);
        assert_eq!(
            (settled.ended_at, settled.state),
            (None, durio_protocol::app::RestoreState::Interrupted),
            "settling does not make it a finished restore"
        );
        let at = settled.settled_at.expect("settled at the next start");
        assert_eq!(
            retention.hold(&batch).unwrap(),
            after,
            "accepted = {accepted}"
        );
        fx.store
            .lock()
            .unwrap()
            .reconcile_last_run("synthetic lost")
            .unwrap();
        assert_eq!(
            fx.store.lock().unwrap().restores(&batch).unwrap()[0].settled_at,
            Some(at)
        );
    }
}

// —— 评审修复 P-5／S-3：腾出容量时并发与单个候选的问题不挡住写入；仍超限时按实际原因给出路 ——

/// 维护作业在写入闸读出候选之后先清掉了最早的批次：它算作跳过，重读去重占用后已在上限内就放行。
#[tokio::test]
async fn making_room_skips_a_batch_the_maintenance_job_already_cleared_and_lets_the_write_in() {
    let fx = fx().await;
    let [a, b, c] = ["a", "b", "c"].map(|x| format!("{}\n", x.repeat(99)));
    let first = fx.settled_batch("f.txt", &a, &b);
    let second = fx.settled_batch("f.txt", &b, &c);
    let retention = fx.retention(Limits {
        max_bytes: 250,
        ..LIMITS
    });
    let store = fx.store.clone();
    let raced = first.clone();
    let _ = retention.before_clear.set(Box::new(move |batch| {
        if batch == raced {
            store
                .lock()
                .unwrap()
                .clear_batch_checkpoints(batch, 5)
                .unwrap();
        }
        Ok(())
    }));

    assert_eq!(retention.make_room(), Ok(()));
    assert_eq!(fx.batch_view(&first).checkpoint_cleared_at, Some(5));
    assert_eq!(fx.batch_view(&second).checkpoint_cleared_at, None);
}

/// 一个候选读不出（无法核实）时保留它、继续清理其他候选；清够了就放行。
#[tokio::test]
async fn making_room_keeps_a_batch_it_cannot_verify_and_clears_the_next_one() {
    let fx = fx().await;
    let [a, b, c] = ["a", "b", "c"].map(|x| format!("{}\n", x.repeat(99)));
    let unreadable = fx.settled_batch("f.txt", &a, &b);
    let next = fx.settled_batch("f.txt", &b, &c);
    let retention = fx.retention(Limits {
        max_bytes: 250,
        ..LIMITS
    });
    let broken = unreadable.clone();
    let _ = retention
        .before_clear
        .set(Box::new(move |batch| match batch == broken {
            true => Err("synthetic unreadable review".into()),
            false => Ok(()),
        }));

    assert_eq!(retention.make_room(), Ok(()));
    assert_eq!(fx.batch_view(&unreadable).checkpoint_cleared_at, None);
    assert!(fx.batch_view(&next).checkpoint_cleared_at.is_some());
}

/// 仍超限时：上限取生效的 Limits；逐个列出挡住的批次与实际原因、对应的出路；核实失败的写明原因与重试。
#[tokio::test]
async fn a_refusal_names_each_blocking_batch_with_its_reason_and_way_out() {
    let fx = fx().await;
    let pinned = fx.settled_batch("a.txt", "a\n", "aa\n");
    fx.store
        .lock()
        .unwrap()
        .set_batch_pinned(&pinned, true, 1)
        .unwrap();
    let broken = fx.settled_batch("b.txt", "b\n", "bb\n");
    let retention = fx.retention(Limits {
        max_bytes: 7,
        ..LIMITS
    });
    let failing = broken.clone();
    let _ = retention
        .before_clear
        .set(Box::new(move |batch| match batch == failing {
            true => Err("synthetic unreadable review".into()),
            false => Ok(()),
        }));

    let refused = retention.make_room().unwrap_err();
    for words in [
        "超过 7 字节",
        &format!("批次 {pinned}：已固定，可以取消固定"),
        &format!("批次 {broken}：无法核实（synthetic unreadable review），可以稍后重试"),
        "未开始写入",
    ] {
        assert!(refused.contains(words), "{words} in {refused}");
    }
    assert!(!refused.contains("5 GB"), "{refused}");
}

/// 读不出总占用时明确报告核对失败，不放行。
#[tokio::test]
async fn making_room_reports_when_the_total_cannot_be_read() {
    let fx = fx().await;
    fx.settled_batch("a.txt", "a\n", "aa\n");
    fx.store
        .lock()
        .unwrap()
        .inject_failure_for_test("ALTER TABLE checkpoint_entry RENAME TO checkpoint_entry_gone;");
    let refused = fx.retention(LIMITS).make_room().unwrap_err();
    assert!(refused.contains("检查点占用核对失败"), "{refused}");
}

/// 维护日志记下保留的批次身份与理由（不记文件内容）。
#[tokio::test]
async fn the_maintenance_log_names_the_batches_it_kept_and_why() {
    let fx = fx().await;
    let batch = fx.settled_batch("a.txt", "before\n", "SYNTHETIC_FILE_TEXT\n");
    fx.store
        .lock()
        .unwrap()
        .set_batch_pinned(&batch, true, 1)
        .unwrap();
    let later = fx.batch_view(&batch).ended_at.unwrap() + 31 * DAY_MS;
    crate::maintenance::Maintenance::new(
        fx.store.clone(),
        fx.blobs.clone(),
        fx.area.clone(),
        Arc::new(move || later),
    )
    .run_once();
    let log = std::fs::read_to_string(fx.area.logs().host.path()).unwrap();
    let record: serde_json::Value = log
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .rfind(|record| record["event"] == "maintenance")
        .unwrap();
    assert_eq!(
        record["checkpoints"]["holds"],
        serde_json::json!([{ "batchId": batch, "hold": "pinned" }]),
        "{record}"
    );
    assert!(!log.contains("SYNTHETIC_FILE_TEXT"));
}

/// 评审修复 P-13：检查点已按保留规则清理的批次，宿主原子地拒绝固定并说明；已有的无效固定可以解除。
#[tokio::test]
async fn a_batch_whose_checkpoint_was_cleared_cannot_be_pinned_but_an_old_pin_can_be_lifted() {
    let fx = fx().await;
    let batch = fx.settled_batch("a.txt", "before\n", "after\n");
    assert!(
        fx.store
            .lock()
            .unwrap()
            .clear_batch_checkpoints(&batch, 7)
            .unwrap()
    );

    let refused = fx.review.pin(&batch, true).unwrap_err();
    assert!(
        refused.contains("检查点已按保留规则清理，无法固定"),
        "{refused}"
    );
    assert!(!fx.batch_view(&batch).pinned);

    fx.store.lock().unwrap().inject_failure_for_test(&format!(
        "UPDATE change_batch SET pinned_at = 1 WHERE id = '{batch}'"
    ));
    assert_eq!(fx.review.pin(&batch, false), Ok(()));
    assert!(!fx.batch_view(&batch).pinned);
    assert!(
        fx.review
            .pin("no-such-batch", true)
            .unwrap_err()
            .contains("批次不存在")
    );
}
