use std::sync::Arc;

use durio_protocol::app::{
    ContextItem, ContextRole, ContextState, FileVersion, GateChoice, GateFile, LineRange,
    RunStatus, RunSummary,
};

use super::super::runs::tests::{Fx, accept, binding, fx};
use super::*;
use crate::data_area::AppDataArea;
use crate::store::{CommandReceipt, NewRun, Occasion};

/// 以 `run_id` 为幂等键提交一次输入。
fn submit(
    fx: &mut Fx,
    run_id: &str,
    input: &str,
    turn: &TurnInput<'_>,
) -> Result<RunSummary, AcceptError> {
    let workspace_id = fx.workspace_id.clone();
    fx.store.accept_run_once(
        NewRun {
            run_id,
            workspace_id: &workspace_id,
            input,
            binding: &binding(run_id),
        },
        turn,
        &CommandReceipt {
            scope: "startRun",
            key: run_id,
            content_sha256: run_id,
        },
    )
}

/// 继续 `earlier` 所在 Task 的下一 Turn。
fn follow_up<'a>(earlier: &'a RunSummary) -> TurnInput<'a> {
    TurnInput {
        task: Some(Continuation {
            task_id: &earlier.task_id,
            last_turn: &earlier.turn_id,
        }),
        ..TurnInput::default()
    }
}

fn completed(fx: &mut Fx, run_id: &str, reply: &str) {
    fx.store
        .finish_run(run_id, &RunStatus::Completed, Some(reply))
        .unwrap();
}

/// 核心库中的行数：Run、Turn、回执与上下文记录。
fn counts(fx: &Fx) -> (i64, i64, i64, i64) {
    fx.store
        .conn
        .query_row(
            "SELECT (SELECT count(*) FROM run), (SELECT count(*) FROM turn),
                    (SELECT count(*) FROM command_receipt), (SELECT count(*) FROM turn_context)",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap()
}

fn agent_of(fx: &Fx, run_id: &str) -> String {
    fx.store
        .conn
        .query_row(
            "SELECT agent_instance_id FROM run WHERE id = ?1",
            [run_id],
            |r| r.get(0),
        )
        .unwrap()
}

#[test]
fn a_follow_up_input_continues_the_task_in_its_session_as_a_new_turn_and_run() {
    let mut fx = fx();
    let first = submit(&mut fx, "r1", "build a todo app", &TurnInput::default()).unwrap();
    completed(&mut fx, "r1", "SYNTHETIC_REPLY_1");

    let second = submit(&mut fx, "r2", "now add a delete button", &follow_up(&first)).unwrap();

    assert_eq!(second.task_id, first.task_id, "same goal, same Task");
    assert_eq!(second.session_id, first.session_id, "same conversation");
    assert_ne!(second.turn_id, first.turn_id, "each input is its own Turn");
    assert_ne!(second.id, first.id);
    assert_eq!((first.turn_seq, second.turn_seq), (1, 2));
    assert_eq!(agent_of(&fx, "r2"), agent_of(&fx, "r1"));
    assert_eq!(
        fx.store.task_turns(&first.task_id).unwrap(),
        [
            PriorTurnRecord {
                turn_id: first.turn_id.clone(),
                input: "build a todo app".into(),
                prompt_blob: None,
                reply: Some("SYNTHETIC_REPLY_1".into()),
            },
            PriorTurnRecord {
                turn_id: second.turn_id.clone(),
                input: "now add a delete button".into(),
                prompt_blob: None,
                reply: None,
            },
        ]
    );
    let other = submit(&mut fx, "r3", "an unrelated goal", &TurnInput::default()).unwrap();
    assert_ne!(other.task_id, first.task_id, "a new goal is a new Task");
    assert_ne!(other.session_id, first.session_id);
    assert_eq!(other.turn_seq, 1);
}

#[test]
fn a_task_that_cannot_take_the_next_turn_refuses_it_and_leaves_nothing_behind() {
    let mut fx = fx();
    let first = submit(&mut fx, "r1", "goal", &TurnInput::default()).unwrap();
    let before = counts(&fx);

    assert_eq!(
        submit(&mut fx, "r2", "more", &follow_up(&first)),
        Err(AcceptError::TaskBusy("r1".into())),
        "the task's run has not ended"
    );
    completed(&mut fx, "r1", "done");
    let stale = TurnInput {
        task: Some(Continuation {
            task_id: &first.task_id,
            last_turn: "an-older-turn",
        }),
        ..TurnInput::default()
    };
    assert_eq!(
        submit(&mut fx, "r2", "more", &stale),
        Err(AcceptError::TaskMoved),
        "the history was prepared against another last turn"
    );
    let unknown = TurnInput {
        task: Some(Continuation {
            task_id: "no-such-task",
            last_turn: &first.turn_id,
        }),
        ..TurnInput::default()
    };
    assert_eq!(
        submit(&mut fx, "r2", "more", &unknown),
        Err(AcceptError::UnknownTask)
    );
    let elsewhere = tempfile::tempdir().unwrap();
    let other = fx
        .store
        .register_workspace(elsewhere.path().to_str().unwrap())
        .unwrap();
    let workspace_id = std::mem::replace(&mut fx.workspace_id, other.id);
    assert_eq!(
        submit(&mut fx, "r2", "more", &follow_up(&first)),
        Err(AcceptError::TaskElsewhere),
        "a task continues only in its own workspace"
    );
    fx.workspace_id = workspace_id;
    assert_eq!(counts(&fx), before, "no run, turn, receipt or context row");
}

fn sent(fx: &Fx, text: &str, truncated: bool) -> (ContextOutcome, String) {
    let blob = fx
        .blobs
        .put(text.as_bytes(), "text/plain; charset=utf-8")
        .unwrap();
    let id = blob.id().to_owned();
    (
        ContextOutcome::Sent {
            snapshot: blob,
            truncated,
        },
        id,
    )
}

fn version(sha: &str, size: u64) -> Option<FileVersion> {
    Some(FileVersion {
        sha256: sha.into(),
        size,
    })
}

#[test]
fn the_turn_context_and_its_prompt_read_back_with_versions_after_the_store_is_reopened() {
    let mut fx = fx();
    let (agents, agents_blob) = sent(&fx, "SYNTHETIC_RULES", true);
    let (facts, facts_blob) = sent(&fx, "package manager: pnpm", false);
    let (selection, selection_blob) = sent(&fx, "let x = 1;", false);
    let records = [
        ContextRecord {
            role: ContextRole::InstructionFile,
            workspace_id: None,
            path: Some("AGENTS.md".into()),
            lines: None,
            version: version("a1", 40_000),
            outcome: agents,
            trigger_path: None,
        },
        ContextRecord {
            role: ContextRole::InstructionFile,
            workspace_id: None,
            path: Some("CLAUDE.md".into()),
            lines: None,
            version: version("c1", 3),
            outcome: ContextOutcome::NotLoaded("已有 AGENTS.md".into()),
            trigger_path: None,
        },
        ContextRecord {
            role: ContextRole::ProjectManifest,
            workspace_id: None,
            path: Some("package.json".into()),
            lines: None,
            version: version("p1", 10),
            outcome: ContextOutcome::Read,
            trigger_path: None,
        },
        ContextRecord {
            role: ContextRole::ProjectManifest,
            workspace_id: None,
            path: Some("pnpm-lock.yaml".into()),
            lines: None,
            version: None,
            outcome: ContextOutcome::Missing("macOS 拒绝访问".into()),
            trigger_path: None,
        },
        ContextRecord {
            role: ContextRole::ProjectFacts,
            workspace_id: None,
            path: None,
            lines: None,
            version: None,
            outcome: facts,
            trigger_path: None,
        },
        ContextRecord {
            role: ContextRole::Attachment,
            workspace_id: None,
            path: Some("src/a.ts".into()),
            lines: Some(LineRange { start: 3, end: 4 }),
            version: version("s1", 99),
            outcome: selection,
            trigger_path: None,
        },
        ContextRecord {
            role: ContextRole::InstructionFile,
            workspace_id: None,
            path: Some("README.md".into()),
            lines: None,
            version: None,
            outcome: ContextOutcome::Absent,
            trigger_path: None,
        },
    ];
    let prompt = fx
        .blobs
        .put(b"SYNTHETIC_PROMPT", "text/plain; charset=utf-8")
        .unwrap();
    let turn = TurnInput {
        prompt: Some(&prompt),
        context: &records,
        ..TurnInput::default()
    };
    let run = submit(&mut fx, "r1", "look at a.ts", &turn).unwrap();

    let Fx {
        _data: data,
        _project: project,
        store,
        blobs,
        workspace_id,
    } = fx;
    drop((store, blobs));
    let area = Arc::new(AppDataArea::reacquire(data.path()).unwrap());
    let (store, _) = CoreStore::open(area).unwrap();

    let read_back = store.run_detail("r1").unwrap().unwrap().turn;
    let item = |ordinal, role, path: Option<&str>, lines, version, state| ContextItem {
        ordinal,
        role,
        workspace_id: None,
        workspace_label: None,
        path: path.map(str::to_owned),
        lines,
        version,
        state,
        trigger_path: None,
    };
    let sent_state = |snapshot: &str, bytes, truncated| ContextState::Sent {
        snapshot: snapshot.into(),
        bytes,
        truncated,
    };
    assert_eq!(read_back.id, run.turn_id);
    assert_eq!(
        read_back.context.unwrap(),
        [
            item(
                1,
                ContextRole::InstructionFile,
                Some("AGENTS.md"),
                None,
                version("a1", 40_000),
                sent_state(&agents_blob, 15, true)
            ),
            item(
                2,
                ContextRole::InstructionFile,
                Some("CLAUDE.md"),
                None,
                version("c1", 3),
                ContextState::NotLoaded {
                    reason: "已有 AGENTS.md".into()
                }
            ),
            item(
                3,
                ContextRole::ProjectManifest,
                Some("package.json"),
                None,
                version("p1", 10),
                ContextState::Read
            ),
            item(
                4,
                ContextRole::ProjectManifest,
                Some("pnpm-lock.yaml"),
                None,
                None,
                ContextState::Missing {
                    reason: "macOS 拒绝访问".into()
                }
            ),
            item(
                5,
                ContextRole::ProjectFacts,
                None,
                None,
                None,
                sent_state(&facts_blob, 21, false)
            ),
            item(
                6,
                ContextRole::Attachment,
                Some("src/a.ts"),
                Some(LineRange { start: 3, end: 4 }),
                version("s1", 99),
                sent_state(&selection_blob, 10, false)
            ),
            item(
                7,
                ContextRole::InstructionFile,
                Some("README.md"),
                None,
                None,
                ContextState::Absent
            ),
        ]
    );
    assert_eq!(
        store.task_turns(&run.task_id).unwrap()[0]
            .prompt_blob
            .as_deref(),
        Some(prompt.id())
    );
    drop((project, workspace_id));
}

#[test]
fn a_run_accepted_without_a_context_record_reads_as_unrecorded_not_as_empty() {
    let mut fx = fx();
    accept(&mut fx, "legacy");
    let prompt = fx.blobs.put(b"hi", "text/plain; charset=utf-8").unwrap();
    let turn = TurnInput {
        prompt: Some(&prompt),
        ..TurnInput::default()
    };
    submit(&mut fx, "new", "hi", &turn).unwrap();

    let legacy = fx.store.run_detail("legacy").unwrap().unwrap().turn;
    let recorded = fx.store.run_detail("new").unwrap().unwrap().turn;
    assert_eq!(legacy.context, None, "no record is not an empty context");
    assert_eq!(recorded.context, Some(vec![]));
}

fn decision(fx: &mut Fx, occasion: Occasion, choice: Option<GateChoice>) -> String {
    let workspace_id = fx.workspace_id.clone();
    let files = [GateFile {
        target: "/ws/a.ts".into(),
        base: "b".into(),
    }];
    fx.store
        .record_decision(&workspace_id, occasion, None, &files, choice)
        .unwrap()
}

fn gated(decision: &str) -> TurnInput<'_> {
    TurnInput {
        gate_decision: Some(decision),
        ..TurnInput::default()
    }
}

#[test]
fn a_send_gate_decision_is_bound_to_the_one_turn_it_let_through() {
    let mut fx = fx();
    let save = decision(&mut fx, Occasion::SendTask, Some(GateChoice::Save));
    let run = submit(&mut fx, "r1", "go", &gated(&save)).unwrap();
    assert_eq!(
        fx.store.run_detail("r1").unwrap().unwrap().turn.gate_choice,
        Some(GateChoice::Save)
    );
    let bound: Option<String> = fx
        .store
        .conn
        .query_row(
            "SELECT turn_id FROM buffer_decision WHERE id = ?1",
            [&save],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(bound, Some(run.turn_id));
    let before = counts(&fx);

    let cancel = decision(&mut fx, Occasion::SendTask, Some(GateChoice::Cancel));
    let host_write = decision(&mut fx, Occasion::HostWrite, Some(GateChoice::Discard));
    let undecided = decision(&mut fx, Occasion::SendTask, None);
    for (refused, why) in [
        (&save, "already used by another turn"),
        (&cancel, "a cancelled send"),
        (&host_write, "not a send decision"),
        (&undecided, "not decided"),
        (&"no-such-decision".to_owned(), "unknown"),
    ] {
        assert_eq!(
            submit(&mut fx, "r2", "go", &gated(refused)),
            Err(AcceptError::GateDecision),
            "{why}"
        );
    }
    let elsewhere = tempfile::tempdir().unwrap();
    let other = fx
        .store
        .register_workspace(elsewhere.path().to_str().unwrap())
        .unwrap();
    let disk_only = decision(&mut fx, Occasion::SendTask, Some(GateChoice::DiskOnly));
    fx.workspace_id = other.id;
    assert_eq!(
        submit(&mut fx, "r2", "go", &gated(&disk_only)),
        Err(AcceptError::GateDecision),
        "a decision made in another workspace"
    );
    assert_eq!(counts(&fx), before);
}

/// 上一版本的库（去掉本迁移新增的表与列）里已有的 Run 升级后保留 Session／Task 身份，上下文读作未记录，
/// 不补造；它的 Task 仍可继续，此前的 Turn 交出的就是输入本身。其后票 59 的迁移新增的列一并去掉，升级时重做
/// （它重建的 `run_pause`／`run_control` 原样保留，重做时再按原样重建）；票 61 的 `tool_step` 表、票 67 的 `verification_plan`／`verification_check` 表与票 68 的三张表亦然。
#[test]
fn upgrading_keeps_earlier_runs_as_tasks_with_unrecorded_context_that_can_still_be_continued() {
    let previous = crate::store::MIGRATIONS
        .iter()
        .position(|sql| sql.contains("-- 票 60："))
        .unwrap();
    let mut old = fx();
    let earlier = accept(&mut old, "old-run");
    completed(&mut old, "old-run", "OLD_REPLY");
    old.store.revert_service_price_identity_for_test();
    old.store.inject_failure_for_test(&format!(
        "DROP TABLE exchange_rate; DROP TABLE price_rule;
         ALTER TABLE tool_call DROP COLUMN process_started; ALTER TABLE tool_call DROP COLUMN handed_over_at;
         ALTER TABLE run DROP COLUMN reconciled_at;
         ALTER TABLE attempt DROP COLUMN late_usage; ALTER TABLE attempt DROP COLUMN abandoned_at;
         DROP TABLE model_service_change; DROP TABLE model_service; ALTER TABLE model_settings DROP COLUMN service_id;
         ALTER TABLE run DROP COLUMN model_source; ALTER TABLE run DROP COLUMN model_parameters;
         DROP TABLE repair_grant; DROP TABLE verification_gap_acceptance; DROP TABLE verification_confirmation;
         DROP TABLE verification_check; DROP TABLE verification_plan;
         DROP TABLE tool_step; DROP TABLE background_job; DROP TABLE terminal_instance; DROP TABLE terminal_session;
         DROP TABLE restore_item; DROP TABLE checkpoint_restore;
         ALTER TABLE run DROP COLUMN stop_requested_at; ALTER TABLE run DROP COLUMN stop_reason;
         ALTER TABLE tool_call DROP COLUMN host_stop; ALTER TABLE tool_call DROP COLUMN process_leader;
         ALTER TABLE tool_call DROP COLUMN collection; ALTER TABLE approval DROP COLUMN revoked_at;
         ALTER TABLE workspace_rule DROP COLUMN removed_at;
         DROP TABLE turn_context; ALTER TABLE turn DROP COLUMN prompt_blob;
         ALTER TABLE buffer_decision DROP COLUMN turn_id;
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
    let area = Arc::new(AppDataArea::reacquire(data.path()).unwrap());
    let (store, _) = CoreStore::open(area.clone()).unwrap();
    let mut fx = Fx {
        _data: data,
        _project: project,
        store,
        blobs: crate::blob_store::BlobStore::new(area),
        workspace_id,
    };

    let kept = fx.store.run_detail("old-run").unwrap().unwrap();
    assert_eq!(kept.run.task_id, earlier.task_id);
    assert_eq!(kept.run.turn_seq, 1);
    assert_eq!(kept.turn.context, None);
    let next = submit(&mut fx, "new-run", "continue it", &follow_up(&earlier)).unwrap();
    assert_eq!(next.task_id, earlier.task_id);
    assert_eq!(
        fx.store.task_turns(&earlier.task_id).unwrap()[0],
        PriorTurnRecord {
            turn_id: earlier.turn_id.clone(),
            input: "say hi".into(),
            prompt_blob: None,
            reply: Some("OLD_REPLY".into()),
        }
    );
}

/// 票 59 与票 60 合并后，Run 摘要按序号读取的各组列（Turn 12–15、未结束的暂停 16–18、停止请求 19–20、收束未确认的
/// ToolCall 数 21）各自读回原值：继续 Task 的第 2 个 Turn 先暂停后继续，再次暂停中被停止（结束方式 stopped），
/// 另有一条收束未确认的 ToolCall。
#[test]
fn a_continued_run_reads_back_its_turn_pause_stop_and_unsettled_processes_from_their_own_columns() {
    use durio_protocol::app::{RunPause, RunStopRequest};
    use durio_protocol::supervisor::ProcessCollection;

    let mut fx = fx();
    let first = submit(&mut fx, "r1", "build a todo app", &TurnInput::default()).unwrap();
    completed(&mut fx, "r1", "SYNTHETIC_REPLY_1");
    let second = submit(&mut fx, "r2", "now add a delete button", &follow_up(&first)).unwrap();
    fx.store.mark_run_running("r2").unwrap();
    fx.store
        .conn
        .execute_batch(
            "INSERT INTO model_request VALUES ('r2-q1', 'r2', 1, 'agent', 1);
             INSERT INTO tool_call_proposal VALUES ('r2', 'call_1', 'r2-q1');",
        )
        .unwrap();
    let tool = fx
        .store
        .register_tool_call(&crate::store::tools::NewToolCall {
            run_id: "r2",
            provider_call_id: "call_1|fc",
            model_call_id: "call_1",
            tool: "bash",
            command: "sleep 100",
            workspace_root: "/ws",
            executor: "executionSupervisor",
            proposed_by: "r2-q1",
        })
        .unwrap();
    let pending = ProcessCollection::Pending {
        running: vec![4242],
        detail: "synthetic member still running".into(),
    };
    fx.store
        .conn
        .execute(
            "UPDATE tool_call SET collection = ?2 WHERE id = ?1",
            rusqlite::params![tool, serde_json::to_string(&pending).unwrap()],
        )
        .unwrap();
    let pause = |fx: &mut Fx, key: &str| {
        fx.store
            .begin_pause(
                "r2",
                &CommandReceipt {
                    scope: "pauseRun",
                    key,
                    content_sha256: key,
                },
            )
            .unwrap()
    };
    let resumed = pause(&mut fx, "p1");
    fx.store.mark_paused(&resumed).unwrap();
    assert!(fx.store.resume_pause(&resumed).unwrap());
    let open = pause(&mut fx, "p2");
    fx.store.mark_paused(&open).unwrap();
    let expected = RunSummary {
        status: RunStatus::Running,
        model_request_count: 1,
        unsettled_processes: 1,
        reconciled_at: None,
        ..second.clone()
    };

    let paused = fx.store.run_detail("r2").unwrap().unwrap().run;
    let Some(RunPause::Paused {
        pause_id,
        requested_at,
        paused_at,
        ..
    }) = paused.pause.as_deref().cloned()
    else {
        panic!("paused: {:?}", paused.pause);
    };
    assert_eq!(
        (pause_id.as_str(), paused.stop_request.clone()),
        (&*open, None)
    );
    assert!(second.accepted_at <= requested_at && requested_at <= paused_at);
    assert_eq!(
        RunSummary {
            pause: None,
            ..paused
        },
        expected
    );
    assert!(fx.store.request_run_stop("r2", "用户请求停止").unwrap());
    let stopped = fx.store.run_detail("r2").unwrap().unwrap().run;
    let stop = stopped
        .stop_request
        .clone()
        .expect("the stop request is read back");
    assert!(stop.requested_at >= paused_at);
    assert_eq!(
        stopped,
        RunSummary {
            stop_request: Some(RunStopRequest {
                requested_at: stop.requested_at,
                reason: "用户请求停止".into(),
            }),
            ..expected
        }
    );
    let ends: Vec<(String, String)> = fx
        .store
        .conn
        .prepare(
            "SELECT id, end_kind FROM run_pause WHERE run_id = 'r2' ORDER BY requested_at, rowid",
        )
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(
        ends,
        [
            (resumed, "resumed".to_owned()),
            (open, "stopped".to_owned())
        ]
    );
    let listed = fx.store.runs().unwrap();
    assert_eq!(listed.iter().find(|r| r.id == "r2"), Some(&stopped));
    assert_eq!(listed.iter().find(|r| r.id == "r1").unwrap().turn_seq, 1);
}

/// 票 130（裁定第 4 条）：放行过一个 Turn 的门控决定在那个 Turn 彻底清除后仍是已使用的，不能再放行另一个 Turn。
#[test]
fn a_send_gate_decision_whose_turn_was_erased_stays_used() {
    let mut fx = fx();
    let save = decision(&mut fx, Occasion::SendTask, Some(GateChoice::Save));
    submit(&mut fx, "r1", "go", &gated(&save)).unwrap();
    fx.store
        .finish_run("r1", &durio_protocol::app::RunStatus::Completed, None)
        .unwrap();
    let erased = fx
        .store
        .erase_runs(
            &["r1".to_string()],
            &std::collections::HashMap::new(),
            9,
            crate::store::Erasing::Erase { whole: true },
            |_| Ok(()),
        )
        .unwrap();
    assert_eq!(erased.done.erased, vec!["r1".to_string()]);
    let kept: (Option<String>, Option<String>, Option<i64>) = fx
        .store
        .conn
        .query_row(
            "SELECT choice, turn_id, turn_erased_at FROM buffer_decision WHERE id = ?1",
            [&save],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(
        kept,
        (Some("save".into()), None, Some(9)),
        "the decision stays"
    );
    assert_eq!(
        submit(&mut fx, "r2", "go", &gated(&save)),
        Err(AcceptError::GateDecision),
        "an erased turn does not hand its decision to another"
    );
}

#[test]
fn same_project_cross_workspace_task_continuation_keeps_immutable_roots_and_rejects_removed_or_other_project()
 {
    let mut fx = fx();
    let dir = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let repo_b = dir.path().join("repo-b");
    let repo_other = dir.path().join("repo-other");
    let repo_removed = dir.path().join("repo-removed");
    std::fs::create_dir_all(&repo_b).unwrap();
    std::fs::create_dir_all(&repo_other).unwrap();
    std::fs::create_dir_all(&repo_removed).unwrap();

    let protected = crate::workspace::ProtectedDirs::new(home.path(), fx.store.area().root());
    let project_id = fx
        .store
        .workspaces()
        .unwrap()
        .into_iter()
        .find(|w| w.id == fx.workspace_id)
        .unwrap()
        .project_id;
    let root_b = crate::workspace::check(&repo_b, &protected).unwrap();
    let crate::store::AddWorkspaceStored::Added {
        workspace: ws_b, ..
    } = fx
        .store
        .add_workspace_to_project(&project_id, &root_b)
        .unwrap()
    else {
        panic!("repo B must be added to project");
    };
    let root_removed = crate::workspace::check(&repo_removed, &protected).unwrap();
    let crate::store::AddWorkspaceStored::Added {
        workspace: ws_removed,
        ..
    } = fx
        .store
        .add_workspace_to_project(&project_id, &root_removed)
        .unwrap()
    else {
        panic!("repo removed must be added to project");
    };
    fx.store
        .conn
        .execute(
            "UPDATE workspace SET removed_at = 1000 WHERE id = ?1",
            [&ws_removed.id],
        )
        .unwrap();
    let ws_other = fx
        .store
        .register_workspace(repo_other.to_str().unwrap())
        .unwrap();

    // Turn 1 in Repo A
    let first = submit(&mut fx, "r1", "cross-root task", &TurnInput::default()).unwrap();
    completed(&mut fx, "r1", "done in repo A");

    // Turn 2 in Repo B (same Project) continues the exact same Task & Session
    let second = fx
        .store
        .accept_run_once(
            NewRun {
                run_id: "r2",
                workspace_id: &ws_b.id,
                input: "continue in repo B",
                binding: &binding("r2"),
            },
            &follow_up(&first),
            &CommandReceipt {
                scope: "startRun",
                key: "r2",
                content_sha256: "r2",
            },
        )
        .unwrap();

    assert_eq!(second.task_id, first.task_id);
    assert_eq!(second.session_id, first.session_id);
    assert_eq!(second.project_id, project_id);
    assert_eq!(second.turn_seq, 2);
    assert_eq!(first.workspace_id, fx.workspace_id);
    assert_eq!(second.workspace_id, ws_b.id);
    assert_eq!(second.workspace_root, ws_b.root_path);
    assert_ne!(first.workspace_root, second.workspace_root);

    // Re-reading Run 1 proves its (project_id, workspace_id, workspace_root) remained immutable
    let r1_after = fx.store.run_detail("r1").unwrap().unwrap().run;
    assert_eq!(r1_after.project_id, project_id);
    assert_eq!(r1_after.workspace_id, fx.workspace_id);
    assert_eq!(r1_after.workspace_root, first.workspace_root);
    assert_eq!(agent_of(&fx, "r2"), agent_of(&fx, "r1"));

    // Cross-Project continuation MUST still fail with AcceptError::TaskElsewhere
    let cross_project = fx.store.accept_run_once(
        NewRun {
            run_id: "r-other",
            workspace_id: &ws_other.id,
            input: "wrong project",
            binding: &binding("r-other"),
        },
        &follow_up(&second),
        &CommandReceipt {
            scope: "startRun",
            key: "r-other",
            content_sha256: "r-other",
        },
    );
    assert_eq!(cross_project, Err(AcceptError::TaskElsewhere));

    // Soft-removed Workspace in same Project MUST fail with AcceptError::WorkspaceRemoved
    let removed_target = fx.store.accept_run_once(
        NewRun {
            run_id: "r-removed",
            workspace_id: &ws_removed.id,
            input: "removed workspace",
            binding: &binding("r-removed"),
        },
        &follow_up(&second),
        &CommandReceipt {
            scope: "startRun",
            key: "r-removed",
            content_sha256: "r-removed",
        },
    );
    assert_eq!(removed_target, Err(AcceptError::WorkspaceRemoved));
}

#[test]
fn turn_context_workspace_id_persists_and_upgrades_legacy_rows_without_guessing() {
    let mut fx = fx();
    let dir = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let repo_b = dir.path().join("repo-b");
    std::fs::create_dir_all(&repo_b).unwrap();
    let protected = crate::workspace::ProtectedDirs::new(home.path(), fx.store.area().root());
    let project_id = fx
        .store
        .workspaces()
        .unwrap()
        .into_iter()
        .find(|w| w.id == fx.workspace_id)
        .unwrap()
        .project_id;
    let root_b = crate::workspace::check(&repo_b, &protected).unwrap();
    let crate::store::AddWorkspaceStored::Added {
        workspace: ws_b, ..
    } = fx
        .store
        .add_workspace_to_project(&project_id, &root_b)
        .unwrap()
    else {
        panic!("repo B must be added to project");
    };

    let area = fx.store.area().clone();
    let blobs = crate::blob_store::BlobStore::new(area.clone());
    let prompt_blob = blobs
        .put(b"check context\n", "text/plain; charset=utf-8")
        .unwrap();
    let att_blob = blobs
        .put(b"fn shared() {}\n", "text/plain; charset=utf-8")
        .unwrap();
    let facts_blob = blobs.put(b"facts\n", "text/plain; charset=utf-8").unwrap();

    let records = vec![
        ContextRecord {
            role: ContextRole::InstructionFile,
            workspace_id: Some(fx.workspace_id.clone()),
            path: Some("AGENTS.md".into()),
            lines: None,
            version: None,
            outcome: ContextOutcome::Absent,
            trigger_path: None,
        },
        ContextRecord {
            role: ContextRole::InstructionFile,
            workspace_id: Some(ws_b.id.clone()),
            path: Some("AGENTS.md".into()),
            lines: None,
            version: None,
            outcome: ContextOutcome::NotLoaded("非本次目标工作目录，需要时读取".into()),
            trigger_path: None,
        },
        ContextRecord {
            role: ContextRole::Attachment,
            workspace_id: Some(ws_b.id.clone()),
            path: Some("src/shared.rs".into()),
            lines: Some(LineRange { start: 2, end: 4 }),
            version: Some(FileVersion {
                sha256: "deadbeef".into(),
                size: 15,
            }),
            outcome: ContextOutcome::Sent {
                snapshot: att_blob,
                truncated: false,
            },
            trigger_path: None,
        },
        // Legacy-equivalent row with workspace_id = None
        ContextRecord {
            role: ContextRole::ProjectFacts,
            workspace_id: None,
            path: None,
            lines: None,
            version: None,
            outcome: ContextOutcome::Sent {
                snapshot: facts_blob,
                truncated: false,
            },
            trigger_path: None,
        },
    ];

    submit(
        &mut fx,
        "r-ctx",
        "check context",
        &TurnInput {
            prompt: Some(&prompt_blob),
            context: &records,
            ..TurnInput::default()
        },
    )
    .unwrap();

    let items = fx
        .store
        .run_detail("r-ctx")
        .unwrap()
        .unwrap()
        .turn
        .context
        .unwrap();
    assert_eq!(items.len(), 4);
    assert_eq!(
        items[0].workspace_id.as_deref(),
        Some(fx.workspace_id.as_str())
    );
    assert!(items[0].workspace_label.is_some());
    assert_eq!(items[1].workspace_id.as_deref(), Some(ws_b.id.as_str()));
    assert_eq!(items[1].workspace_label.as_deref(), Some("repo-b"));
    assert_eq!(
        items[1].state,
        ContextState::NotLoaded {
            reason: "非本次目标工作目录，需要时读取".into(),
        }
    );
    assert_eq!(items[2].workspace_id.as_deref(), Some(ws_b.id.as_str()));
    assert_eq!(items[2].workspace_label.as_deref(), Some("repo-b"));
    assert_eq!(items[3].workspace_id, None);
    assert_eq!(items[3].workspace_label, None);

    // Migration v53 -> v54 keeps legacy turn_context rows readable with workspace_id = NULL (no guessing).
    let before = crate::store::MIGRATIONS
        .iter()
        .position(|sql| sql.contains("ALTER TABLE turn_context ADD COLUMN workspace_id"))
        .unwrap();
    fx.store.revert_turn_context_workspace_for_test();
    fx.store
        .conn
        .pragma_update(None, "user_version", before)
        .unwrap();
    drop(fx.store);
    let reopened = crate::store::CoreStore::open(area).unwrap().0;
    let upgraded = reopened
        .run_detail("r-ctx")
        .unwrap()
        .unwrap()
        .turn
        .context
        .unwrap();
    assert_eq!(upgraded.len(), 4);
    assert!(
        upgraded
            .iter()
            .all(|item| item.workspace_id.is_none() && item.workspace_label.is_none()),
        "upgraded legacy rows must keep workspace_id = None instead of guessing: {upgraded:?}"
    );
}
