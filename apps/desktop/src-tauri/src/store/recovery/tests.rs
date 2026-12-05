//! 重启核对的持久部分：停止意图先落实、上次的 Run 结束且只结束一次、命令按交出事实分为未执行与结局未知、遗留的
//! 实例记为丢失、需要核对进程与记下结果的事项，以及已结束的记录不被改写。

use durio_protocol::app::{RunDetail, RunFailureStage, RunStatus, ToolCallState};
use durio_protocol::terminal::TerminalState;

use durio_protocol::supervisor::ProcessCollection;

use super::*;
use crate::store::runs::tests::{Fx, accept, fx};
use crate::store::{NewInstance, NewJob, NewSession, NewToolCall, NewToolStep};

const LOST: &str = "宿主已重新启动，实例的结局未知";

fn detail(fx: &Fx, run_id: &str) -> RunDetail {
    fx.store.run_detail(run_id).unwrap().unwrap()
}

/// 为 Run 登记一个 ToolCall（先记下提出它的响应）。
fn call(fx: &mut Fx, run_id: &str, call: &str) -> String {
    fx.store.inject_failure_for_test(&format!(
        "INSERT OR IGNORE INTO model_request VALUES ('q-{run_id}', '{run_id}', 1, 'agent', 1);
         INSERT INTO tool_call_proposal VALUES ('{run_id}', '{call}', 'q-{run_id}');"
    ));
    fx.store
        .register_tool_call(&NewToolCall {
            run_id,
            provider_call_id: &format!("{call}|fc"),
            model_call_id: call,
            tool: "bash",
            command: "sleep 30",
            workspace_root: "/w",
            executor: "executionSupervisor",
            proposed_by: &format!("q-{run_id}"),
        })
        .unwrap()
}

fn state(fx: &Fx, run_id: &str, tool_call_id: &str) -> (ToolCallState, Option<ProcessCollection>) {
    let call = detail(fx, run_id)
        .tool_calls
        .into_iter()
        .find(|c| c.id == tool_call_id)
        .unwrap();
    (call.state, call.collection)
}

fn pending(detail: &str) -> Option<ProcessCollection> {
    Some(ProcessCollection::Pending {
        running: vec![],
        detail: detail.into(),
    })
}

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

fn terminal(fx: &mut Fx, session: &str, instance: &str, run_id: Option<&str>) {
    let workspace_id = fx.workspace_id.clone();
    fx.store
        .begin_terminal(
            &NewSession {
                id: session,
                workspace_id: &workspace_id,
                command: "pnpm dev",
                pty: false,
                service_port: None,
            },
            &NewInstance {
                id: instance,
                session_id: session,
                grant: &grant(),
                access: &[],
                run_id,
            },
        )
        .unwrap();
}

/// Run 的一个基线完整的批次（`open`）；`released` 时随即释放（来源 Run 已结束、写入者尚未收束）。
fn batch(fx: &mut Fx, run_id: &str, released: bool) -> String {
    let id = fx.store.begin_change_batch(run_id).unwrap();
    let capture = crate::baseline::Capture::default();
    fx.store.record_baseline(&id, "/w-root", &capture).unwrap();
    if released {
        fx.store.release_change_batches(run_id).unwrap();
    }
    id
}

fn batch_state(fx: &Fx, batch_id: &str) -> String {
    fx.store
        .conn
        .query_row(
            "SELECT state FROM change_batch WHERE id = ?1",
            [batch_id],
            |r| r.get(0),
        )
        .unwrap()
}

#[test]
fn unfinished_runs_end_on_restart_a_recorded_stop_first_and_ended_runs_keep_their_outcome() {
    let mut fx = fx();
    accept(&mut fx, "r1");
    accept(&mut fx, "r2");
    accept(&mut fx, "r3");
    fx.store.mark_run_running("r1").unwrap();
    assert!(fx.store.request_run_stop("r2", "用户请求停止").unwrap());
    fx.store
        .finish_run("r3", &RunStatus::Completed, Some("done"))
        .unwrap();

    let left = fx.store.reconcile_last_run(LOST).unwrap();

    assert_eq!(left.runs, ["r1", "r2"]);
    let r1 = detail(&fx, "r1").run;
    assert_eq!(
        r1.status,
        RunStatus::Failed {
            stage: RunFailureStage::Gateway,
            detail: RUN_INTERRUPTED.into()
        }
    );
    assert!(r1.ended_at.is_some());
    assert!(r1.reconciled_at.is_some());
    let RunStatus::Aborted { detail: why } = detail(&fx, "r2").run.status else {
        panic!("a recorded stop ends the run as stopped");
    };
    assert!(why.contains("用户请求停止"), "{why}");
    let r3 = detail(&fx, "r3").run;
    assert_eq!(r3.status, RunStatus::Completed);
    assert_eq!(r3.reconciled_at, None, "an ended run is not reconciled");

    assert_eq!(
        fx.store.reconcile_last_run(LOST).unwrap(),
        Leftovers::default(),
        "the next start finds nothing left"
    );
    assert_eq!(detail(&fx, "r1").run.ended_at, r1.ended_at);
}

#[test]
fn a_call_that_was_never_handed_over_did_not_run_and_one_handed_over_is_unknown_with_its_process_to_check()
 {
    let mut fx = fx();
    accept(&mut fx, "r1");
    let waiting = call(&mut fx, "r1", "c1");
    let paused = call(&mut fx, "r1", "c2");
    let unidentified = call(&mut fx, "r1", "c3");
    let started = call(&mut fx, "r1", "c4");
    fx.store.mark_tool_handed_over(&paused, true).unwrap();
    fx.store.mark_tool_handed_over(&paused, false).unwrap();
    fx.store.mark_tool_handed_over(&unidentified, true).unwrap();
    fx.store.mark_tool_handed_over(&started, true).unwrap();
    fx.store
        .set_tool_call_process(&started, 4242, Some(77))
        .unwrap();
    fx.store
        .begin_tool_step(&NewToolStep {
            tool_call_id: &started,
            step: 0,
            op: "write",
            target: Some("/w/a.txt"),
        })
        .unwrap();

    let left = fx.store.reconcile_last_run(LOST).unwrap();

    for never in [&waiting, &paused] {
        assert_eq!(
            state(&fx, "r1", never),
            (
                ToolCallState::NotStarted {
                    detail: CALL_NEVER_HANDED_OVER.into()
                },
                None
            )
        );
    }
    let unknown = ToolCallState::Unknown {
        detail: OUTCOME_UNKNOWN.into(),
    };
    assert_eq!(
        state(&fx, "r1", &unidentified),
        (unknown.clone(), pending(IDENTITY_UNKNOWN))
    );
    assert_eq!(
        state(&fx, "r1", &started),
        (unknown, pending(COLLECTION_CHECKING))
    );
    let step: (String, Option<String>) = fx
        .store
        .conn
        .query_row(
            "SELECT state, detail FROM tool_step WHERE tool_call_id = ?1",
            [&started],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(step, ("unknown".into(), Some(OUTCOME_UNKNOWN.into())));
    assert_eq!(
        left.processes,
        [
            LeftProcess {
                holder: Holder::ToolCall(unidentified.clone()),
                run_id: Some("r1".into()),
                needs_recovery_hold: true,
                process: None,
            },
            LeftProcess {
                holder: Holder::ToolCall(started.clone()),
                run_id: Some("r1".into()),
                needs_recovery_hold: true,
                process: Some((4242, Some(77))),
            },
        ]
    );
}

#[test]
fn instances_left_unended_are_lost_with_their_process_to_check_and_only_run_or_job_ones_hold_writes()
 {
    let mut fx = fx();
    accept(&mut fx, "r0");
    accept(&mut fx, "r1");
    fx.store
        .finish_run("r0", &RunStatus::Completed, Some("done"))
        .unwrap();
    terminal(&mut fx, "s-user", "i-user", None);
    terminal(&mut fx, "s-run", "i-run", Some("r1"));
    terminal(&mut fx, "s-job", "i-job", Some("r0"));
    let ws_id = fx.workspace_id.clone();
    fx.store
        .hand_over_instance(&NewJob {
            id: "j1",
            grant_id: "grant-j1",
            instance_id: "i-job",
            source_run_id: Some("r0"),
            workspace_id: &ws_id,
            command_json: r#"{"kind":"shell","script":"sleep 10"}"#,
            cwd: "/w",
            grant: &grant(),
            access: &[],
            write_scope_json: "{}",
            read_only_verified: false,
            grant_expires_at: None,
        })
        .unwrap();
    fx.store
        .set_terminal_process("i-user", 11, Some(5))
        .unwrap();
    fx.store.set_terminal_process("i-job", 12, None).unwrap();

    let left = fx.store.reconcile_last_run(LOST).unwrap();

    for session in ["s-user", "s-run", "s-job"] {
        let view = fx.store.terminal(session).unwrap().unwrap().view;
        assert_eq!(
            view.instance.state,
            TerminalState::Lost {
                detail: LOST.into()
            },
            "{session}"
        );
    }
    assert_eq!(
        fx.store
            .terminal("s-user")
            .unwrap()
            .unwrap()
            .view
            .instance
            .collection,
        pending(COLLECTION_CHECKING)
    );
    assert_eq!(
        fx.store
            .terminal("s-run")
            .unwrap()
            .unwrap()
            .view
            .instance
            .collection,
        pending(IDENTITY_UNKNOWN)
    );
    let mut processes = left.processes.clone();
    processes.sort_by_key(|p| format!("{:?}", p.holder));
    assert_eq!(
        processes,
        [
            LeftProcess {
                holder: Holder::Instance {
                    instance: "i-job".into(),
                    session: "s-job".into(),
                },
                run_id: Some("r0".into()),
                needs_recovery_hold: true,
                process: Some((12, None)),
            },
            LeftProcess {
                holder: Holder::Instance {
                    instance: "i-run".into(),
                    session: "s-run".into(),
                },
                run_id: Some("r1".into()),
                needs_recovery_hold: true,
                process: None,
            },
            LeftProcess {
                holder: Holder::Instance {
                    instance: "i-user".into(),
                    session: "s-user".into(),
                },
                run_id: None,
                needs_recovery_hold: false,
                process: Some((11, Some(5))),
            },
        ]
    );
    assert_eq!(
        fx.store.reconcile_last_run(LOST).unwrap().processes,
        left.processes,
        "lost instances remain pending on every restart, including jobs and user terminals"
    );
}

#[test]
fn batches_without_a_result_whose_writers_were_left_running_are_released_and_kept_for_their_result()
{
    let mut fx = fx();
    accept(&mut fx, "r0");
    accept(&mut fx, "r1");
    accept(&mut fx, "r2");
    // r0：已结束，它的开发服务器被接管为作业、仍未结束；批次已释放、尚无结果。
    let job_batch = batch(&mut fx, "r0", true);
    fx.store
        .finish_run("r0", &RunStatus::Completed, Some("done"))
        .unwrap();
    terminal(&mut fx, "s-job", "i-job", Some("r0"));
    let ws_id = fx.workspace_id.clone();
    fx.store
        .hand_over_instance(&NewJob {
            id: "j1",
            grant_id: "grant-j1",
            instance_id: "i-job",
            source_run_id: Some("r0"),
            workspace_id: &ws_id,
            command_json: r#"{"kind":"shell","script":"sleep 10"}"#,
            cwd: "/w",
            grant: &grant(),
            access: &[],
            write_scope_json: "{}",
            read_only_verified: false,
            grant_expires_at: None,
        })
        .unwrap();
    // r1：执行中，一个打开的批次与一个仍在捕获基线的批次。
    let open = batch(&mut fx, "r1", false);
    let capturing = fx.store.begin_change_batch("r1").unwrap();
    // r2：已结束、批次已有结果，与遗留无关。
    let done = batch(&mut fx, "r2", true);
    fx.store
        .record_batch_result(&done, "/w-root", &crate::baseline::Capture::default())
        .unwrap();
    fx.store
        .finish_run("r2", &RunStatus::Completed, Some("done"))
        .unwrap();

    let left = fx.store.reconcile_last_run(LOST).unwrap();

    let workspace_id = fx.workspace_id.clone();
    let kept = |batch_id: &str, run_id: &str| LeftBatch {
        batch_id: batch_id.into(),
        run_id: run_id.into(),
        workspace_id: workspace_id.clone(),
        root: "/w-root".into(),
    };
    assert_eq!(left.batches, [kept(&job_batch, "r0"), kept(&open, "r1")]);
    assert_eq!(batch_state(&fx, &open), "released");
    assert_eq!(batch_state(&fx, &capturing), "released");
    assert_eq!(batch_state(&fx, &job_batch), "released");
    assert_eq!(
        fx.store.reconcile_last_run(LOST).unwrap().batches,
        [kept(&job_batch, "r0")],
        "the lost job still owns its source Run's batch"
    );
}

#[test]
fn an_exited_instance_keeps_its_outcome_while_pending_collection_is_rechecked_until_recorded_settled()
 {
    let mut fx = fx();
    accept(&mut fx, "r1");
    let batch = batch(&mut fx, "r1", true);
    fx.store
        .finish_run("r1", &RunStatus::Completed, None)
        .unwrap();
    terminal(&mut fx, "s", "i", Some("r1"));
    let pending = ProcessCollection::Pending {
        running: vec![42],
        detail: "synthetic collection fault".into(),
    };
    fx.store.set_terminal_process("i", 42, Some(77)).unwrap();
    fx.store
        .end_terminal_instance(
            "i",
            &crate::store::TerminalEnd::Exited(Some(durio_protocol::supervisor::ExecExit::Code {
                code: 5,
            })),
            Some(&pending),
        )
        .unwrap();
    let original = fx.store.terminal("s").unwrap().unwrap().view.instance;

    for _ in 0..3 {
        let left = fx.store.reconcile_last_run(LOST).unwrap();
        assert_eq!(left.processes.len(), 1, "an exit does not prove collection");
        assert_eq!(left.processes[0].process, Some((42, Some(77))));
        assert_eq!(left.batches[0].batch_id, batch);
        assert_eq!(
            fx.store.terminal("s").unwrap().unwrap().view.instance,
            original
        );
    }
    fx.store
        .settle_terminal_collection("i", &ProcessCollection::Collected { forced: false })
        .unwrap();
    assert_eq!(
        fx.store.reconcile_last_run(LOST).unwrap(),
        Leftovers::default()
    );
    let settled = fx.store.terminal("s").unwrap().unwrap().view.instance;
    assert_eq!(settled.state, original.state);
    assert_eq!(settled.ended_at, original.ended_at);
}

/// 旧版本可能在运行时退出析构 HeldBatch 时提前写过结果；它不是进程收束证据。
#[test]
fn an_existing_batch_result_does_not_release_a_still_pending_writer_on_restart() {
    let mut fx = fx();
    accept(&mut fx, "r1");
    let batch = batch(&mut fx, "r1", true);
    fx.store
        .record_batch_result(&batch, "/w-root", &crate::baseline::Capture::default())
        .unwrap();
    fx.store
        .finish_run("r1", &RunStatus::Completed, None)
        .unwrap();
    terminal(&mut fx, "s", "i", Some("r1"));

    for _ in 0..3 {
        let left = fx.store.reconcile_last_run(LOST).unwrap();
        assert_eq!(left.processes.len(), 1);
        assert_eq!(
            left.batches.len(),
            1,
            "a batch snapshot cannot override Pending collection"
        );
        assert_eq!(left.batches[0].batch_id, batch);
    }
}

/// 升级前仍在执行的 ToolCall 没有交出记录：不能断定没有执行，重开后读作结局未知、身份不明（不读作未执行）。
#[test]
fn a_call_still_running_in_a_store_from_before_this_ticket_reads_as_unknown_not_as_never_run() {
    let previous = crate::store::MIGRATIONS
        .iter()
        .position(|sql| sql.contains("-- 票 72："))
        .unwrap();
    let mut old = fx();
    accept(&mut old, "r1");
    let id = call(&mut old, "r1", "c1");
    old.store.revert_service_price_identity_for_test();
    old.store.inject_failure_for_test(&format!(
        "ALTER TABLE tool_call DROP COLUMN process_started; ALTER TABLE tool_call DROP COLUMN handed_over_at;
         ALTER TABLE terminal_instance DROP COLUMN process_started; ALTER TABLE run DROP COLUMN reconciled_at;
         PRAGMA user_version = {previous};"
    ));
    let Fx {
        _data: data,
        _project: project,
        store,
        blobs,
        workspace_id,
    } = old;
    drop((store, blobs));
    let area = std::sync::Arc::new(crate::data_area::AppDataArea::reacquire(data.path()).unwrap());
    let (store, _) = CoreStore::open(area.clone()).unwrap();
    let mut fx = Fx {
        _data: data,
        _project: project,
        store,
        blobs: crate::blob_store::BlobStore::new(area),
        workspace_id,
    };

    let left = fx.store.reconcile_last_run(LOST).unwrap();

    assert_eq!(
        state(&fx, "r1", &id),
        (
            ToolCallState::Unknown {
                detail: OUTCOME_UNKNOWN.into()
            },
            pending(IDENTITY_UNKNOWN)
        )
    );
    assert_eq!(left.processes[0].process, None);
}
