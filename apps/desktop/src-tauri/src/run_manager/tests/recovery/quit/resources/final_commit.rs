//! Actual commit/cancel ordering and autonomous Host shutdown ownership.
use futures_util::FutureExt;

use super::*;
use durio_protocol::app::{
    BufferDraft, DraftContent, FileContent, LineEnding, OpenFile, TextEncoding,
};
use durio_protocol::lifecycle::{QuitDiscard, QuitPhase};

fn durable_draft(fx: &ResourcesFx, path: &str, text: &str) -> (BufferDraft, QuitDiscard) {
    let OpenFile::Opened { file } = fx.host.editor.open(path, false).unwrap() else {
        panic!("fixture INVALID: the draft file must open");
    };
    let draft = BufferDraft {
        workspace_id: fx.workspace_id.clone(),
        path: file.path,
        target: file.target,
        base: file.version,
        encoding: TextEncoding::Utf8,
        eol: LineEnding::Lf,
        text: text.into(),
    };
    let revision = fx.host.buffers.put_draft(&draft).unwrap();
    let discard = QuitDiscard {
        workspace_id: draft.workspace_id.clone(),
        target: draft.target.clone(),
        revision: Some(revision),
    };
    (draft, discard)
}

fn recovered_text(fx: &ResourcesFx) -> Vec<String> {
    fx.host
        .buffers
        .recover(&fx.workspace_id, &fx.host.editor)
        .unwrap()
        .into_iter()
        .map(|draft| match draft.content {
            DraftContent::Intact { file } => match file.content {
                FileContent::Text { text, .. } => text,
                other => panic!("fixture INVALID: the draft must remain text: {other:?}"),
            },
            other => panic!("fixture INVALID: damaged draft: {other:?}"),
        })
        .collect()
}

async fn ready(fx: &ResourcesFx) -> String {
    let id = fx.host.request_quit().unwrap().id.unwrap();
    let result = fx.host.confirm_quit(&id).await.unwrap();
    assert_eq!(result.id.as_deref(), Some(id.as_str()));
    assert_eq!(
        result.phase,
        QuitPhase::Ready,
        "fixture: actual first stop is Ready"
    );
    id
}

fn captured_gateway_live(fx: &ResourcesFx) -> bool {
    let before = fx.owned[1];
    durio_platform::current()
        .running_process(before.pid)
        .unwrap()
        .is_some_and(|now| now.identity == before)
}

fn marker_kept(fx: &ResourcesFx) -> bool {
    !std::fs::read(fx._data.path().join("exit.marker"))
        .unwrap()
        .is_empty()
}

#[tokio::test]
async fn a_late_final_record_failure_stays_pending_until_an_explicit_force_of_the_same_attempt() {
    let fx = ResourcesFx::new().await;
    let captured = std::panic::AssertUnwindSafe(async {
        let (_, discard) = durable_draft(&fx, "durio-marker.txt", "leave until final exit");
        let id = ready(&fx).await;
        let original = std::fs::read(fx._data.path().join("exit.marker")).unwrap();
        std::fs::create_dir(fx._data.path().join("exit.marker.partial")).unwrap();
        let pending = fx
            .host
            .final_quit(&id, false, std::slice::from_ref(&discard))
            .await
            .unwrap();
        let repeated = fx
            .host
            .final_quit(&id, false, std::slice::from_ref(&discard))
            .await
            .unwrap();
        let stopped_gateway = !captured_gateway_live(&fx)
            && fx
                .host
                .runs
                .readiness()
                .blocked
                .as_deref()
                .is_some_and(|reason| reason.contains("Gateway"));
        let at_pending = std::fs::read(fx._data.path().join("exit.marker")).unwrap();
        assert_eq!(
            recovered_text(&fx),
            ["leave until final exit"],
            "late marker failure must roll back the discard"
        );
        let forced = fx
            .host
            .final_quit(&id, true, std::slice::from_ref(&discard))
            .await
            .unwrap();
        assert!(
            recovered_text(&fx).is_empty(),
            "only the second explicit choice applies the discard"
        );
        let at_force = std::fs::read(fx._data.path().join("exit.marker")).unwrap();
        let repeat_force = fx
            .host
            .final_quit(&id, true, std::slice::from_ref(&discard))
            .await
            .unwrap();
        (
            id,
            original,
            pending,
            repeated,
            stopped_gateway,
            at_pending,
            forced,
            at_force,
            repeat_force,
        )
    })
    .catch_unwind()
    .await;
    let report = fx.cleanup().await;
    let (
        id,
        original,
        pending,
        repeated,
        stopped_gateway,
        at_pending,
        forced,
        at_force,
        repeat_force,
    ) = captured.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    assert!(
        pending.phase == QuitPhase::Pending
            && pending.id.as_deref() == Some(id.as_str())
            && pending
                .problems
                .iter()
                .any(|problem| problem.contains("退出标记") || problem.contains("exit.marker"))
            && repeated == pending
            && stopped_gateway,
        "the real late write failure leaves the app pending with the already stopped Gateway: {pending:?}"
    );
    assert!(
        forced.phase == QuitPhase::Exiting && forced.id == pending.id && forced == repeat_force,
        "only the second explicit choice exits the same pending attempt: {forced:?}"
    );
    assert!(
        report
            .problems
            .iter()
            .any(|problem| pending.problems.contains(problem))
    );
    assert!(!original.is_empty() && at_pending == original && at_force == original);
}

#[tokio::test]
async fn cancel_before_the_commit_gate_does_not_shutdown_the_current_host() {
    let fx = ResourcesFx::new().await;
    let capture = async {
        let (_, discard) = durable_draft(&fx, "durio-marker.txt", "keep after cancel");
        let id = ready(&fx).await;
        // Actual request entered; no Life/memo lock is held at this cfg seam.
        let (reached, release) = fx.host.hold_before_final_commit_for_test();
        let discards = [discard];
        let mut finishing = Box::pin(fx.host.final_quit(&id, false, &discards));
        tokio::select! {
            entered = reached => entered.expect("fixture INVALID: pre-gate observer closed"),
            early = &mut finishing => panic!("fixture INVALID: final entry missed actual pre-gate seam: {early:?}"),
        }
        let before = fx.host.lifecycle.view();
        let canceled = fx.host.cancel_quit(&id);
        let release_accepted = release.send(()).is_ok();
        let stale = finishing.await;
        let after = fx.host.lifecycle.view();
        assert_eq!(
            recovered_text(&fx),
            ["keep after cancel"],
            "the canceled Host command must not apply a stale discard"
        );
        let same_control = fx.host.gateway.lock().unwrap().is_some()
            && captured_gateway_live(&fx)
            && fx.host.runs.readiness().blocked.is_none();
        let new_admission = fx.host.lifecycle.enter().is_ok();
        (
            id,
            before,
            canceled,
            stale,
            after,
            same_control,
            marker_kept(&fx),
            new_admission,
            release_accepted,
        )
    };
    let observed = std::panic::AssertUnwindSafe(capture).catch_unwind().await;
    fx.shutdown().await; // fixture cleanup only; all decision facts above are pre-fallback
    let (id, before, canceled, stale, after, same_control, kept, admission, release_accepted) =
        observed.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    assert!(before.id.as_deref() == Some(id.as_str()) && before.phase == QuitPhase::Ready);
    eprintln!("final_before_gate_release_diagnostic_only: {release_accepted}");
    assert!(
        canceled
            .as_ref()
            .is_ok_and(|view| view.phase == QuitPhase::Idle && view.id.is_none())
            && (stale.is_err()
                || stale
                    .as_ref()
                    .is_ok_and(|view| view.phase == QuitPhase::Idle && view.id.is_none()))
            && after.phase == QuitPhase::Idle
            && after.id.is_none()
            && same_control
            && kept
            && admission,
        "a canceled final request cannot take the same live Gateway or clear its marker: canceled={canceled:?}, stale={stale:?}, after={after:?}, same_control={same_control}, marker_kept={kept}, admission={admission}"
    );
}

#[tokio::test]
async fn a_registered_final_commit_refuses_cancel_and_finishes_without_the_original_waiter() {
    let fx = ResourcesFx::new().await;
    let gateway_pid = fx.owned[1].pid;
    let capture = async {
        let (_, discard) = durable_draft(&fx, "durio-marker.txt", "remove at autonomous exit");
        let id = ready(&fx).await;
        // Inside the real memo-owned task, after registration and before actual Gateway.take.
        let (reached, release) = fx.host.hold_final_before_gateway_take_for_test();
        let discards = [discard];
        let mut finishing = Box::pin(fx.host.final_quit(&id, false, &discards));
        tokio::select! {
            entered = reached => entered.expect("fixture INVALID: owned task observer closed"),
            early = &mut finishing => panic!("fixture INVALID: actual registered work did not reach before-take seam: {early:?}"),
        }
        let committing = fx.host.lifecycle.view();
        let before_take = fx.host.gateway.lock().unwrap().is_some() && captured_gateway_live(&fx);
        let kept = marker_kept(&fx);
        assert_eq!(recovered_text(&fx), ["remove at autonomous exit"]);
        let canceled = fx.host.cancel_quit(&id);
        let after_cancel = fx.host.lifecycle.view();
        let admission_closed = fx.host.lifecycle.enter().is_err();
        drop(finishing); // cancel only the actual original caller future; no child/task abort
        let release_accepted = release.send(()).is_ok();
        // Read/await only the memo already registered by that actual call. Never start new cleanup here.
        let actual = fx.host.wait_registered_shutdown_for_test().await;
        // A repeat finish must not be what publishes the first Exiting state.
        let autonomous = fx.host.lifecycle.view();
        assert!(
            recovered_text(&fx).is_empty(),
            "the Host-owned commit applied the discard without the original caller"
        );
        let clean_after_join = !marker_kept(&fx);
        let gateway_gone_after_join = !captured_gateway_live(&fx);
        let repeated = if actual.is_some() {
            Some(fx.host.final_quit(&id, false, &[]).await)
        } else {
            None
        };
        (
            id,
            committing,
            before_take,
            kept,
            canceled,
            after_cancel,
            admission_closed,
            actual,
            autonomous,
            clean_after_join,
            gateway_gone_after_join,
            repeated,
            release_accepted,
        )
    };
    let observed = std::panic::AssertUnwindSafe(capture).catch_unwind().await;
    fx.shutdown().await;
    let (
        id,
        committing,
        before_take,
        kept,
        canceled,
        after_cancel,
        admission_closed,
        actual,
        autonomous,
        clean_after_join,
        gateway_gone_after_join,
        repeated,
        release_accepted,
    ) = observed.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    assert!(
        before_take,
        "fixture INVALID: the captured live Gateway was still in its real slot"
    );
    eprintln!("final_owned_release_diagnostic_only: {release_accepted}");
    assert!(
        committing.id.as_deref() == Some(id.as_str())
            && committing.phase == QuitPhase::Committing
            && canceled.is_err()
            && after_cancel == committing
            && admission_closed
            && kept,
        "registered commit wins at the actual Host gate before teardown: committing={committing:?}, cancel={canceled:?}, after_cancel={after_cancel:?}, marker_kept={kept}"
    );
    assert!(
        actual
            .as_ref()
            .is_some_and(|report| report.problems.is_empty()
                && report
                    .gateway
                    .outcomes
                    .iter()
                    .any(|outcome| outcome.pid == gateway_pid))
            && autonomous.phase == QuitPhase::Exiting
            && autonomous.id.as_deref() == Some(id.as_str())
            && gateway_gone_after_join
            && clean_after_join
            && repeated
                .as_ref()
                .is_some_and(|result| result.as_ref().is_ok_and(|view| view == &autonomous)),
        "the actual owned result advances phase/marker without the caller or a second finish: actual={actual:?}, autonomous={autonomous:?}, repeated={repeated:?}, gateway_gone={gateway_gone_after_join}, marker_clean={clean_after_join}"
    );
}

#[tokio::test]
async fn a_newer_draft_refuses_the_whole_final_discard_without_marking_exit_clean() {
    let fx = ResourcesFx::new().await;
    let observation = std::panic::AssertUnwindSafe(async {
        std::fs::write(fx.workspace.join("newer.txt"), "disk").unwrap();
        let (_, first) = durable_draft(&fx, "durio-marker.txt", "keep if another was stale");
        let (second, later) = durable_draft(&fx, "newer.txt", "same bytes");
        let id = ready(&fx).await;
        let (reached, release) = fx.host.hold_final_before_gateway_take_for_test();
        let discards = [first, later];
        let mut finishing = Box::pin(fx.host.final_quit(&id, false, &discards));
        tokio::select! {
            entered = reached => entered.expect("fixture INVALID: reached actual commit"),
            early = &mut finishing => panic!("fixture INVALID: final request not held: {early:?}"),
        }
        // 即使前后内容、文件与依据完全相同，删除后重新提交仍是另一份真实持久修订。
        fx.host
            .buffers
            .drop_draft(&second.workspace_id, &second.target)
            .unwrap();
        fx.host.buffers.put_draft(&second).unwrap();
        release.send(()).unwrap();
        let result = finishing.await.unwrap();
        (result, recovered_text(&fx), marker_kept(&fx))
    })
    .catch_unwind()
    .await;
    fx.cleanup().await;
    let (result, recovered, marker) =
        observation.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    assert_eq!(result.phase, QuitPhase::Pending);
    assert!(
        result
            .problems
            .iter()
            .any(|problem| problem.contains("草稿已变化")),
        "{result:?}"
    );
    assert_eq!(
        recovered,
        ["keep if another was stale", "same bytes"],
        "all discard rows stay recoverable"
    );
    assert!(marker, "a stale discard does not mark an actual clean exit");
}

/// 真正的 SQLite 延迟外键错误只发生在 COMMIT；此时已写准备标记，重写标记路径被阻止。
#[tokio::test]
async fn a_late_sqlite_commit_failure_remains_abnormal_even_if_the_marker_cannot_be_rewritten() {
    for force in [false, true] {
        failed_commit_reopened(force).await;
    }
}

async fn failed_commit_reopened(force: bool) {
    let mut fx = ResourcesFx::new().await;
    let workspace_id = fx.workspace_id.clone();
    let actual = std::panic::AssertUnwindSafe(async {
        let (_, discard) = durable_draft(&fx, "durio-marker.txt", "keep after failed commit");
        let marker = fx._data.path().join("exit.marker");
        let blocked = marker.with_extension("marker.partial");
        CoreStore::lock(fx.host.workbench.store())
            .unwrap()
            .inject_failure_for_test(
                "CREATE TABLE test_quit_parent (id TEXT PRIMARY KEY);
                 CREATE TABLE test_quit_child (
                     parent TEXT REFERENCES test_quit_parent(id) DEFERRABLE INITIALLY DEFERRED
                 );
                 CREATE TRIGGER test_quit_reject_commit AFTER DELETE ON buffer_draft
                 BEGIN INSERT INTO test_quit_child VALUES ('no-parent'); END;",
            );
        let id = ready(&fx).await;
        let before = std::fs::read(&marker).unwrap();
        assert!(
            !before.is_empty(),
            "fixture INVALID: started with an active marker"
        );
        let block_rewrite = blocked.clone();
        let prepared = format!("prepared-quit:{}:{id}", std::process::id());
        fx.host.after_final_marker_for_test(move || {
            assert_eq!(
                std::fs::read_to_string(marker).unwrap(), prepared,
                "fixture INVALID: the real marker was written before COMMIT",
            );
            std::fs::create_dir(block_rewrite).unwrap();
        });
        let view = fx.host.final_quit(&id, false, std::slice::from_ref(&discard)).await.unwrap();
        assert_eq!(view.phase, QuitPhase::Pending);
        assert!(
            view.problems
                .iter()
                .any(|p| p.contains("FOREIGN KEY constraint failed")),
            "fixture INVALID: no real deferred SQLite commit failure: {view:?}",
        );
        assert!(
            std::fs::File::create(&blocked).is_err(),
            "fixture INVALID: replacing the old marker is genuinely blocked",
        );
        assert_eq!(recovered_text(&fx), ["keep after failed commit"]);
        if force {
            let forced = fx.host.final_quit(&id, true, &[discard]).await.unwrap();
            assert_eq!(forced.phase, QuitPhase::Exiting, "an explicit force still ends even if the draft transaction fails");
            assert_eq!(recovered_text(&fx), ["keep after failed commit"]);
            let log = std::fs::read_to_string(fx._data.path().join("logs/host.log")).unwrap();
            let entry: serde_json::Value = serde_json::from_str(log.lines().last().unwrap()).unwrap();
            assert_eq!(entry["forced"], true);
            assert!(entry["problems"].to_string().contains("未成功丢弃退出草稿"), "{entry:?}");
        } else {
            fx.host.cancel_quit(&id).unwrap();
        }
        eprintln!("deferred COMMIT refused after preparing the marker, real rewrite blocked; force={force}, result={view:?}");
        blocked
    })
    .catch_unwind()
    .await;
    let data = std::mem::replace(&mut fx._data, tempfile::tempdir().unwrap());
    fx.cleanup().await;
    let blocked = actual.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    // 下次启动时路径恢复可写；这不会修改退出标记或核心库的实际事务结果。
    std::fs::remove_dir(blocked).unwrap();
    let area = StdArc::new(AppDataArea::reacquire(data.path()).unwrap());
    assert!(
        matches!(
            area.previous_exit(),
            durio_protocol::app::PreviousExit::Abnormal { .. }
        ),
        "a failed discard COMMIT followed by a failed marker rewrite must remain abnormal on reopen",
    );
    let (store, _) = CoreStore::open(area).unwrap();
    assert_eq!(store.drafts(&workspace_id).unwrap().len(), 1);
}

#[tokio::test]
async fn a_committed_discard_proves_clean_exit_even_without_a_final_marker_rewrite() {
    let mut fx = ResourcesFx::new().await;
    let observed = std::panic::AssertUnwindSafe(async {
        let (_, discard) = durable_draft(&fx, "durio-marker.txt", "discard with proof");
        let id = ready(&fx).await;
        let marker = fx._data.path().join("exit.marker");
        let blocked = marker.with_extension("marker.partial");
        let block_rewrite = blocked.clone();
        fx.host
            .after_final_marker_for_test(move || std::fs::create_dir(block_rewrite).unwrap());
        let view = fx.host.final_quit(&id, false, &[discard]).await.unwrap();
        let raw_marker = std::fs::read_to_string(marker).unwrap();
        assert_eq!(view.phase, QuitPhase::Exiting);
        assert!(recovered_text(&fx).is_empty());
        assert_eq!(
            raw_marker,
            format!("prepared-quit:{}:{id}", std::process::id())
        );
        blocked
    })
    .catch_unwind()
    .await;
    let data = std::mem::replace(&mut fx._data, tempfile::tempdir().unwrap());
    fx.shutdown().await;
    let blocked = observed.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    std::fs::remove_dir(blocked).unwrap();
    let area = AppDataArea::reacquire(data.path()).unwrap();
    assert_eq!(
        area.previous_exit(),
        &durio_protocol::app::PreviousExit::Clean
    );
    drop(area);

    // 同一个库含成功证明，但另一轮的有效 UUID 不能借它通过。
    let another = uuid::Uuid::now_v7();
    std::fs::write(
        data.path().join("exit.marker"),
        format!("prepared-quit:42:{another}"),
    )
    .unwrap();
    let area = AppDataArea::reacquire(data.path()).unwrap();
    assert!(matches!(
        area.previous_exit(),
        durio_protocol::app::PreviousExit::Abnormal { .. }
    ));
}
