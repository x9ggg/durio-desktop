use super::*;
use crate::store::NewToolCall;
use crate::store::runs::tests::{Fx, accept, fx};

fn prepared() -> Fx {
    let mut fx = fx();
    accept(&mut fx, "r");
    fx.store.inject_failure_for_test("INSERT INTO model_request VALUES ('q', 'r', 1, 'agent', 1); INSERT INTO tool_call_proposal VALUES ('r', 'c', 'q');");
    let root = fx._project.path().to_str().unwrap();
    let tool = fx
        .store
        .register_tool_call(&NewToolCall {
            run_id: "r",
            provider_call_id: "c|fc",
            model_call_id: "c",
            tool: "bash",
            command: "synthetic; never executed",
            workspace_root: root,
            executor: "executionSupervisor",
            proposed_by: "q",
        })
        .unwrap();
    fx.store.mark_tool_handed_over(&tool, true).unwrap();
    let batch = fx.store.begin_change_batch("r").unwrap();
    fx.store
        .record_baseline(&batch, root, &Capture::default())
        .unwrap();
    fx
}

fn request(item: &ProcessRecovery) -> ConfirmProcessRelease {
    ConfirmProcessRelease {
        recovery_id: item.id.clone(),
        run_id: item.run_id.clone(),
        target: item.target.clone(),
        processes_stopped: true,
        note: "合成对象已检查停止".into(),
    }
}

#[test]
fn the_store_transaction_rechecks_run_and_target_and_rolls_back_a_capture_failure() {
    let mut fx = prepared();
    fx.store.reconcile_last_run("synthetic lost").unwrap();
    let item = fx.store.process_recoveries("r").unwrap().remove(0);
    let valid = request(&item);
    let mut wrong_run = valid.clone();
    wrong_run.run_id = Some("another-run".into());
    let mut wrong_target = valid.clone();
    wrong_target.target = RecoveryTarget::ToolCall {
        tool_call_id: "another-tool".into(),
    };
    for wrong in [wrong_run, wrong_target] {
        assert!(
            fx.store
                .confirm_process_release(&wrong, |_| Ok(Capture::default()))
                .unwrap_err()
                .contains("原 Run")
        );
        assert!(
            fx.store.process_recoveries("r").unwrap()[0]
                .release
                .is_none()
        );
    }
    let failed = fx
        .store
        .confirm_process_release(&valid, |_| Err("synthetic capture failure".into()));
    assert_eq!(failed.unwrap_err(), "synthetic capture failure");
    assert!(
        fx.store.process_recoveries("r").unwrap()[0]
            .release
            .is_none()
    );
    assert_eq!(fx.store.row_count_for_test("change_batch_result"), 0);
    let mut maximum = valid;
    maximum.note = "字".repeat(1000);
    assert_eq!(
        fx.store
            .confirm_process_release(&maximum, |_| Ok(Capture::default()))
            .unwrap()
            .release
            .unwrap()
            .note
            .chars()
            .count(),
        1000
    );
}

#[test]
fn a_saved_user_release_is_history_only_when_the_original_object_binding_changes() {
    let mut fx = prepared();
    fx.store.reconcile_last_run("synthetic lost").unwrap();
    let item = fx.store.process_recoveries("r").unwrap().remove(0);
    let valid = request(&item);
    let saved = fx
        .store
        .confirm_process_release(&valid, |_| Ok(Capture::default()))
        .unwrap();
    let batch = fx.store.run_detail("r").unwrap().unwrap().change_batches[0]
        .id
        .clone();
    assert!(!fx.store.batch_has_unsettled_writers(&batch).unwrap());
    fx.store
        .inject_failure_for_test("UPDATE tool_call SET command = 'changed synthetic object';");
    let historical = fx.store.process_recoveries("r").unwrap().remove(0);
    assert!(!historical.release.as_ref().unwrap().applies);
    assert!(
        !fx.store.run_detail("r").unwrap().unwrap().tool_calls[0]
            .user_release
            .as_ref()
            .unwrap()
            .applies,
        "the app view also marks this confirmation as historical"
    );
    assert_eq!(
        historical.release.as_ref().unwrap().confirmed_at,
        saved.release.unwrap().confirmed_at
    );
    assert!(
        fx.store.batch_has_unsettled_writers(&batch).unwrap(),
        "a changed object cannot inherit a prior release"
    );
    assert!(
        fx.store
            .confirm_process_release(&valid, |_| Ok(Capture::default()))
            .is_err()
    );
}

#[test]
fn upgrading_the_actual_previous_schema_preserves_records_and_does_not_invent_a_user_confirmation()
{
    let old = prepared();
    let before = old.store.run_detail("r").unwrap().unwrap();
    let previous = crate::store::MIGRATIONS
        .iter()
        .position(|sql| sql.contains("-- 票 72：用户针对"))
        .unwrap();
    old.store.revert_user_process_recovery_for_test();
    old.store
        .inject_failure_for_test(&format!("PRAGMA user_version = {previous};"));
    let Fx {
        _data,
        _project,
        store,
        blobs,
        workspace_id,
    } = old;
    drop((store, blobs));
    let area = std::sync::Arc::new(crate::data_area::AppDataArea::reacquire(_data.path()).unwrap());
    let (mut store, _) = CoreStore::open(area).unwrap();
    assert_eq!(
        store.run_detail("r").unwrap().unwrap(),
        before,
        "a schema migration does not make lifecycle or user decisions"
    );
    assert!(store.process_recoveries("r").unwrap().is_empty());
    assert_eq!(
        store
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get::<_, usize>(0))
            .unwrap(),
        crate::store::MIGRATIONS.len()
    );
    store.reconcile_last_run("synthetic lost").unwrap();
    let pending = store.process_recoveries("r").unwrap();
    assert_eq!(pending.len(), 1);
    assert!(pending[0].release.is_none());
    assert_eq!(
        pending[0].workspace_root,
        before.tool_calls[0].workspace_root
    );
    assert_eq!(
        store.workspace_root(&workspace_id).unwrap().unwrap().0,
        before.run.workspace_root
    );
}

// —— 评审修复 P-2／P-8（票 129）：内容清理清去原命令，已有解除的适用性不变 ——

fn grant() -> durio_protocol::supervisor::ExecutionGrant {
    durio_protocol::supervisor::ExecutionGrant {
        read_write: vec!["/w".into()],
        read_only: vec![],
        home: "/Users/synthetic".into(),
        denied: vec![],
        mach_services: vec![],
        listen: vec![],
    }
}

/// 一个会话与它的第一个实例；`run_id` 为 None 是用户自己的终端。
fn terminal(fx: &mut Fx, session: &str, command: &str, run_id: Option<&str>) {
    let workspace_id = fx.workspace_id.clone();
    fx.store
        .begin_terminal(
            &crate::store::NewSession {
                id: session,
                workspace_id: &workspace_id,
                command,
                pty: false,
                service_port: Some(5173),
            },
            &crate::store::NewInstance {
                id: &format!("i-{session}"),
                session_id: session,
                grant: &grant(),
                access: &[],
                run_id,
            },
        )
        .unwrap();
}

/// 工具调用与 Agent 经 `dev_server` 启动的实例都在重启后待核对；用户的终端另在。返回两种待核对对象。
fn left_behind(fx: &mut Fx) -> Vec<ProcessRecovery> {
    terminal(fx, "s-run", "SYNTHETIC_DEV_SERVER_CMD", Some("r"));
    terminal(fx, "s-user", "SYNTHETIC_USER_TERMINAL_CMD", None);
    fx.store.reconcile_last_run("synthetic lost").unwrap();
    let items = fx.store.process_recoveries("r").unwrap();
    assert_eq!(items.len(), 2, "{items:?}");
    items
}

fn clean(fx: &mut Fx, cleaning: crate::store::Cleaning) {
    let empty = fx.blobs.put(b"", "application/octet-stream").unwrap();
    fx.store
        .clean_run_content(&["r".to_owned()], &empty, 9, cleaning, |_| Ok(()))
        .unwrap();
}

fn kept_text(fx: &Fx) -> String {
    fx.store
        .conn
        .query_row(
            "SELECT (SELECT group_concat(binding) FROM process_recovery)
                 || (SELECT group_concat(command) FROM terminal_session)
                 || (SELECT group_concat(command) FROM tool_call)",
            [],
            |r| r.get(0),
        )
        .unwrap()
}

#[test]
fn cleaning_a_run_keeps_its_confirmed_releases_applying_for_tool_and_instance_holders() {
    let mut fx = prepared();
    for item in left_behind(&mut fx) {
        fx.store
            .confirm_process_release(&request(&item), |_| Ok(Capture::default()))
            .unwrap();
    }
    let batch = fx.store.run_detail("r").unwrap().unwrap().change_batches[0]
        .id
        .clone();
    assert!(!fx.store.batch_has_unsettled_writers(&batch).unwrap());

    clean(&mut fx, crate::store::Cleaning::Clean { whole: true });
    let after = fx.store.process_recoveries("r").unwrap();
    assert!(
        after.iter().all(|i| i.release.as_ref().unwrap().applies),
        "the same object keeps its release: {after:?}"
    );
    assert!(after.iter().all(|i| i.command.is_empty()), "{after:?}");
    assert!(
        !fx.store.batch_has_unsettled_writers(&batch).unwrap(),
        "the cleaned calls do not hold writes again"
    );
    let kept = kept_text(&fx);
    for gone in ["synthetic; never executed", "SYNTHETIC_DEV_SERVER_CMD"] {
        assert!(!kept.contains(gone), "{gone} stays in {kept}");
    }
    assert!(
        kept.contains("SYNTHETIC_USER_TERMINAL_CMD"),
        "the user's own terminal is not the run's content"
    );
}

#[test]
fn a_release_that_no_longer_applied_does_not_apply_again_once_the_command_is_cleaned() {
    let mut fx = prepared();
    for item in left_behind(&mut fx) {
        fx.store
            .confirm_process_release(&request(&item), |_| Ok(Capture::default()))
            .unwrap();
    }
    fx.store.inject_failure_for_test(
        "UPDATE tool_call SET command = 'changed synthetic object';
         UPDATE terminal_session SET command = 'changed dev server' WHERE id = 's-run';",
    );
    assert!(
        fx.store.process_recoveries("r").unwrap().iter().all(|i| !i
            .release
            .as_ref()
            .unwrap()
            .applies)
    );

    // 失配的解除不放行写入，所以清理只会经账本重放发生。
    clean(&mut fx, crate::store::Cleaning::Replay);
    let after = fx.store.process_recoveries("r").unwrap();
    assert!(
        after.iter().all(|i| !i.release.as_ref().unwrap().applies),
        "{after:?}"
    );
    assert!(!kept_text(&fx).contains("synthetic; never executed"));
}
