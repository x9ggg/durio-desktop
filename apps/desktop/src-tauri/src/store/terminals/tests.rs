//! 终端会话与实例的持久记录：会话与首个实例同一事务、重启追加实例、停止请求与结局各只记一次且互不覆盖、
//! 收束结果只从未确认改写、宿主重启时未结束的实例记为丢失。

use durio_protocol::app::{AccessSource, GrantedAccess};
use durio_protocol::control::AccessAction;

use super::*;
use crate::store::runs::tests::{Fx, fx};

fn grant(path: &str) -> ExecutionGrant {
    ExecutionGrant {
        read_write: vec![path.into()],
        read_only: vec![],
        home: "/Users/synthetic".into(),
        denied: vec![],
        mach_services: vec![],
        listen: vec![],
    }
}

fn begin(fx: &mut Fx, session: &str, instance: &str) {
    let workspace_id = fx.workspace_id.clone();
    fx.store
        .begin_terminal(
            &NewSession {
                id: session,
                workspace_id: &workspace_id,
                command: "pnpm test",
                pty: true,
                service_port: None,
            },
            &NewInstance {
                id: instance,
                session_id: session,
                grant: &grant("/w"),
                access: &[],
                run_id: None,
            },
        )
        .unwrap();
}

fn latest(fx: &Fx, session: &str) -> TerminalRecord {
    fx.store.terminal(session).unwrap().unwrap()
}

#[test]
fn a_session_reads_back_with_its_latest_instance_and_a_restart_adds_the_next_one() {
    let mut fx = fx();
    begin(&mut fx, "s1", "i1");
    let first = latest(&fx, "s1");
    assert_eq!(first.view.command, "pnpm test");
    assert!(first.view.pty);
    assert_eq!(first.view.instance.seq, 1);
    assert_eq!(first.view.instance.state, TerminalState::Starting);
    assert_eq!(first.grant, grant("/w"));

    fx.store.set_terminal_process("i1", 4242, None).unwrap();
    assert_eq!(
        latest(&fx, "s1").view.instance.state,
        TerminalState::Running
    );
    let rule = GrantedAccess {
        path: "/extra".into(),
        action: AccessAction::Write,
        source: AccessSource::Rule {
            rule_id: 3,
            rule_version: 2,
        },
    };
    fx.store
        .add_terminal_instance(&NewInstance {
            id: "i2",
            session_id: "s1",
            grant: &grant("/w2"),
            access: std::slice::from_ref(&rule),
            run_id: None,
        })
        .unwrap();

    let second = latest(&fx, "s1");
    assert_eq!(second.view.instance.instance_id, "i2");
    assert_eq!(second.view.instance.seq, 2);
    assert_eq!(second.view.instance.access, vec![rule]);
    assert_eq!(second.grant, grant("/w2"));
    assert_eq!(
        fx.store.terminal_instance_for_test("i1").unwrap().seq,
        1,
        "the earlier instance is kept as it was"
    );
    assert_eq!(
        fx.store.terminals(&fx.workspace_id).unwrap().len(),
        1,
        "one session, listed once with its latest instance"
    );
}

#[test]
fn the_stop_request_and_the_real_end_are_kept_apart_and_each_is_recorded_once() {
    let mut fx = fx();
    begin(&mut fx, "s1", "i1");
    fx.store.set_terminal_process("i1", 4242, None).unwrap();

    assert!(
        fx.store
            .request_terminal_stop("i1", "用户请求停止")
            .unwrap()
    );
    assert!(!fx.store.request_terminal_stop("i1", "授权已撤销").unwrap());
    let pending = ProcessCollection::Pending {
        running: vec![4243],
        detail: "still there".into(),
    };
    let exit = Some(ExecExit::Signal { signal: 15 });
    fx.store
        .end_terminal_instance("i1", &TerminalEnd::Exited(exit), Some(&pending))
        .unwrap();
    fx.store
        .end_terminal_instance("i1", &TerminalEnd::Lost("late".into()), None)
        .unwrap();
    assert!(!fx.store.request_terminal_stop("i1", "too late").unwrap());

    let ended = latest(&fx, "s1").view.instance;
    assert_eq!(ended.stop_reason.as_deref(), Some("用户请求停止"));
    assert!(ended.stop_requested_at.is_some());
    assert_eq!(ended.state, TerminalState::Exited { exit });
    assert_eq!(ended.collection, Some(pending));

    let settled = ProcessCollection::Collected { forced: true };
    fx.store.settle_terminal_collection("i1", &settled).unwrap();
    let again = ProcessCollection::Collected { forced: false };
    fx.store.settle_terminal_collection("i1", &again).unwrap();
    assert_eq!(latest(&fx, "s1").view.instance.collection, Some(settled));
}

#[test]
fn an_exit_code_a_failed_start_and_an_unknown_exit_read_back_as_recorded() {
    let mut fx = fx();
    for (session, instance, end) in [
        (
            "s1",
            "i1",
            TerminalEnd::Exited(Some(ExecExit::Code { code: 3 })),
        ),
        (
            "s2",
            "i2",
            TerminalEnd::StartFailed("无法进入执行边界".into()),
        ),
        ("s3", "i3", TerminalEnd::Exited(None)),
    ] {
        begin(&mut fx, session, instance);
        fx.store
            .end_terminal_instance(instance, &end, None)
            .unwrap();
    }
    let states: Vec<TerminalState> = fx
        .store
        .terminals(&fx.workspace_id)
        .unwrap()
        .into_iter()
        .map(|r| r.view.instance.state)
        .collect();
    assert_eq!(
        states,
        vec![
            TerminalState::Exited {
                exit: Some(ExecExit::Code { code: 3 })
            },
            TerminalState::StartFailed {
                detail: "无法进入执行边界".into()
            },
            TerminalState::Exited { exit: None },
        ]
    );
}

#[test]
fn instances_left_without_an_end_by_the_last_run_are_recorded_as_lost_and_others_are_kept() {
    let mut fx = fx();
    begin(&mut fx, "s1", "i1");
    begin(&mut fx, "s2", "i2");
    let exit = TerminalEnd::Exited(Some(ExecExit::Code { code: 0 }));
    fx.store.end_terminal_instance("i2", &exit, None).unwrap();

    assert_eq!(
        fx.store
            .reconcile_last_run("宿主已重新启动")
            .unwrap()
            .processes
            .len(),
        1
    );

    assert_eq!(
        latest(&fx, "s1").view.instance.state,
        TerminalState::Lost {
            detail: "宿主已重新启动".into()
        }
    );
    assert_eq!(
        latest(&fx, "s2").view.instance.state,
        TerminalState::Exited {
            exit: Some(ExecExit::Code { code: 0 })
        }
    );
}

#[test]
fn a_dev_server_keeps_its_port_and_only_the_first_ready_address_of_each_instance() {
    let mut fx = fx();
    let workspace_id = fx.workspace_id.clone();
    let granted = grant("/w");
    let instance = |id: &'static str| NewInstance {
        id,
        session_id: "s1",
        grant: &granted,
        access: &[],
        run_id: None,
    };
    fx.store
        .begin_terminal(
            &NewSession {
                id: "s1",
                workspace_id: &workspace_id,
                command: "pnpm dev",
                pty: false,
                service_port: Some(5173),
            },
            &instance("i1"),
        )
        .unwrap();
    begin(&mut fx, "plain", "p1");

    fx.store.set_service_ready("i1", "127.0.0.1:5173").unwrap();
    fx.store.set_service_ready("i1", "[::1]:5173").unwrap();
    let ready = latest(&fx, "s1").service;
    fx.store.add_terminal_instance(&instance("i2")).unwrap();

    assert_eq!(
        ready,
        Some(StoredService {
            port: 5173,
            ready_address: Some("127.0.0.1:5173".into())
        })
    );
    assert_eq!(
        latest(&fx, "s1").service,
        Some(StoredService {
            port: 5173,
            ready_address: None
        }),
        "a restarted instance has not been ready yet"
    );
    assert_eq!(latest(&fx, "plain").service, None);
}

/// 票 65：Agent 经 `dev_server` 启动的实例记下它属于哪个 Run，读回为该 Run 的实例；用户启动的属于用户。
#[test]
fn an_instance_started_for_a_run_reads_back_as_owned_by_that_run() {
    use crate::store::runs::tests::accept;
    use durio_protocol::terminal::InstanceOwner;
    let mut fx = fx();
    accept(&mut fx, "r1");
    let workspace_id = fx.workspace_id.clone();
    let granted = grant("/w");
    fx.store
        .begin_terminal(
            &NewSession {
                id: "s1",
                workspace_id: &workspace_id,
                command: "pnpm dev",
                pty: false,
                service_port: Some(5173),
            },
            &NewInstance {
                id: "i1",
                session_id: "s1",
                grant: &granted,
                access: &[],
                run_id: Some("r1"),
            },
        )
        .unwrap();
    begin(&mut fx, "mine", "m1");

    assert_eq!(
        latest(&fx, "s1").view.instance.owner,
        InstanceOwner::Run {
            run_id: "r1".into()
        }
    );
    assert_eq!(latest(&fx, "mine").view.instance.owner, InstanceOwner::User);
    assert_eq!(latest(&fx, "s1").view.workspace_id, workspace_id);
}

/// 票 147：项目级终端列表覆盖同项目全部 Workspace（含已软移除 Workspace 与后台作业）并支持按 Workspace 过滤；
/// 活跃终端查询跨项目返回全部运行中或收束未决实例，不因切换项目丢失。
#[test]
fn project_terminals_lists_all_workspaces_including_removed_and_active_across_projects() {
    use crate::store::AddWorkspaceStored;
    use crate::store::runs::tests::accept;
    use durio_protocol::terminal::InstanceOwner;

    let mut fx = fx();
    let project_id = fx.store.current_project().unwrap().unwrap().project.id;
    let ws_a = fx.workspace_id.clone();

    let extra = tempfile::tempdir().unwrap();
    let dir_b = extra.path().join("backend");
    std::fs::create_dir_all(&dir_b).unwrap();
    let root_b = fx
        .store
        .check_test_workspace(dir_b.to_str().unwrap())
        .unwrap();
    let AddWorkspaceStored::Added { workspace: b, .. } = fx
        .store
        .add_workspace_to_project(&project_id, &root_b)
        .unwrap()
    else {
        panic!("expected backend workspace added to same project");
    };
    let ws_b = b.id;

    let dir_other = extra.path().join("other-project");
    std::fs::create_dir_all(&dir_other).unwrap();
    let other_ws = fx
        .store
        .register_workspace(dir_other.to_str().unwrap())
        .unwrap();

    // Workspace A: an exited collected terminal.
    begin(&mut fx, "s-a", "i-a");
    fx.store
        .end_terminal_instance(
            "i-a",
            &TerminalEnd::Exited(Some(ExecExit::Code { code: 0 })),
            Some(&ProcessCollection::Collected { forced: false }),
        )
        .unwrap();

    // Workspace B: a background job whose Workspace is later soft-removed.
    accept(&mut fx, "r-job");
    let g_b = grant(dir_b.to_str().unwrap());
    fx.store
        .begin_terminal(
            &NewSession {
                id: "s-b",
                workspace_id: &ws_b,
                command: "pnpm dev",
                pty: false,
                service_port: Some(5173),
            },
            &NewInstance {
                id: "i-b",
                session_id: "s-b",
                grant: &g_b,
                access: &[],
                run_id: Some("r-job"),
            },
        )
        .unwrap();
    fx.store
        .hand_over_instance(&NewJob {
            id: "job-b",
            grant_id: "grant-job-b",
            instance_id: "i-b",
            source_run_id: Some("r-job"),
            workspace_id: &ws_b,
            command_json: r#"{"kind":"shell","script":"pnpm dev"}"#,
            cwd: dir_b.to_str().unwrap(),
            grant: &g_b,
            access: &[],
            write_scope_json: "{}",
            read_only_verified: false,
            grant_expires_at: None,
        })
        .unwrap();
    fx.store.inject_failure_for_test(&format!(
        "UPDATE workspace SET removed_at = 12345 WHERE id = '{ws_b}'"
    ));

    // Other project: a running terminal.
    fx.store
        .begin_terminal(
            &NewSession {
                id: "s-other",
                workspace_id: &other_ws.id,
                command: "sleep 30",
                pty: false,
                service_port: None,
            },
            &NewInstance {
                id: "i-other",
                session_id: "s-other",
                grant: &grant(dir_other.to_str().unwrap()),
                access: &[],
                run_id: None,
            },
        )
        .unwrap();
    fx.store
        .set_terminal_process("i-other", 9999, None)
        .unwrap();

    let all_p1 = fx.store.project_terminals(&project_id, None).unwrap();
    assert_eq!(all_p1.len(), 2);
    assert_eq!(all_p1[0].view.session_id, "s-a");
    assert_eq!(all_p1[0].view.workspace_id, ws_a);
    assert!(!all_p1[0].view.workspace_removed);
    assert!(!all_p1[0].view.workspace_label.is_empty());

    assert_eq!(all_p1[1].view.session_id, "s-b");
    assert_eq!(all_p1[1].view.workspace_id, ws_b);
    assert_eq!(all_p1[1].view.workspace_label, "backend");
    assert!(all_p1[1].view.workspace_removed);
    assert!(matches!(
        all_p1[1].view.instance.owner,
        InstanceOwner::Job { ref job_id, .. } if job_id == "job-b"
    ));

    let only_a = fx
        .store
        .project_terminals(&project_id, Some(&ws_a))
        .unwrap();
    assert_eq!(only_a.len(), 1);
    assert_eq!(only_a[0].view.session_id, "s-a");

    let wrong_project_filter = fx
        .store
        .project_terminals(&project_id, Some(&other_ws.id))
        .unwrap();
    assert!(wrong_project_filter.is_empty());

    let active_ids: Vec<String> = fx
        .store
        .active_terminals()
        .unwrap()
        .into_iter()
        .map(|r| r.view.session_id)
        .collect();
    assert_eq!(
        active_ids,
        vec!["s-b".to_owned(), "s-other".to_owned()],
        "active terminals across all projects remain visible while exited collected ones are excluded"
    );
}

#[test]
fn non_empty_v60_database_migrates_to_v61_preserving_jobs_as_writable_with_clean_fks() {
    use crate::store::runs::tests::accept;
    use durio_protocol::app::RunStatus;

    let mut old = fx();
    accept(&mut old, "r-v60");
    old.store
        .finish_run("r-v60", &RunStatus::Completed, Some("ok"))
        .unwrap();
    old.store.revert_managed_jobs_v61_for_test();
    let ws_id = old.workspace_id.clone();
    let g = grant("/w-v60");
    let g_json = serde_json::to_string(&g).unwrap();
    let previous = 60;
    old.store.inject_failure_for_test(&format!(
        "INSERT INTO terminal_session (id, workspace_id, command, pty, service_port, created_at)
           VALUES ('s-v60', '{ws_id}', 'pnpm dev', 0, 5173, 1000);
         INSERT INTO terminal_instance (id, session_id, seq, execution_grant, access_sources, started_at, run_id)
           VALUES ('i-v60', 's-v60', 1, '{g_json}', '[]', 1001, 'r-v60');
         INSERT INTO background_job (id, instance_id, source_run_id, execution_grant, access_sources, handed_over_at)
           VALUES ('job-v60', 'i-v60', 'r-v60', '{g_json}', '[]', 1002);
         PRAGMA user_version = {previous};"
    ));

    let Fx {
        _data: data,
        _project,
        store,
        blobs,
        ..
    } = old;
    drop((store, blobs));

    let area = std::sync::Arc::new(crate::data_area::AppDataArea::reacquire(data.path()).unwrap());
    let (migrated, _) = CoreStore::open(area).unwrap();

    assert!(
        migrated.foreign_key_violations_for_test().is_empty(),
        "v60→v61 migration must leave zero FK violations"
    );
    let job = migrated
        .background_job_record("job-v60")
        .unwrap()
        .expect("v60 job must survive migration");
    assert_eq!(job.current_instance_id, "i-v60");
    assert_eq!(job.source_run_id.as_deref(), Some("r-v60"));
    assert_eq!(job.workspace_id, ws_id);
    assert!(
        !job.read_only_verified,
        "historical v60 background_job must default to read_only_verified = false (writable)"
    );
    assert_eq!(job.grant_expires_at, None);
    assert_eq!(
        migrated.job_instance_ids("job-v60").unwrap(),
        vec!["i-v60".to_owned()]
    );
    let record = migrated.terminal("s-v60").unwrap().unwrap();
    assert_eq!(record.view.instance.suspended_at, None);
    assert!(matches!(
        record.view.instance.owner,
        InstanceOwner::Job {
            ref job_id,
            ref source_run_id,
            read_only_verified: false,
            current_instance: true,
            ..
        } if job_id == "job-v60" && source_run_id.as_deref() == Some("r-v60")
    ));
}

#[test]
fn job_restart_preserves_1n_instance_history_and_run_erasure_cleans_all_instances() {
    use crate::store::Erasing;
    use crate::store::runs::tests::accept;
    use durio_protocol::app::RunStatus;
    use std::collections::HashMap;

    let mut fx = fx();
    accept(&mut fx, "r-src");
    fx.store
        .finish_run("r-src", &RunStatus::Completed, Some("done"))
        .unwrap();
    let ws_id = fx.workspace_id.clone();
    let g = grant("/w-restart");
    fx.store
        .begin_terminal(
            &NewSession {
                id: "s-job",
                workspace_id: &ws_id,
                command: "node dev.js",
                pty: false,
                service_port: Some(4173),
            },
            &NewInstance {
                id: "i-1",
                session_id: "s-job",
                grant: &g,
                access: &[],
                run_id: Some("r-src"),
            },
        )
        .unwrap();
    fx.store
        .hand_over_instance(&NewJob {
            id: "job-1",
            grant_id: "grant-job-1",
            instance_id: "i-1",
            source_run_id: Some("r-src"),
            workspace_id: &ws_id,
            command_json: r#"{"kind":"shell","script":"node dev.js"}"#,
            cwd: "/w-restart",
            grant: &g,
            access: &[],
            write_scope_json: "{}",
            read_only_verified: false,
            grant_expires_at: None,
        })
        .unwrap();
    fx.store
        .end_terminal_instance(
            "i-1",
            &TerminalEnd::Exited(Some(ExecExit::Code { code: 0 })),
            Some(&ProcessCollection::Collected { forced: false }),
        )
        .unwrap();

    // Restart job with new instance i-2 (run_id = None, never creates Agent Run).
    fx.store
        .restart_background_job_instance(
            "job-1",
            "i-1",
            &NewInstance {
                id: "i-2",
                session_id: "s-job",
                grant: &g,
                access: &[],
                run_id: None,
            },
        )
        .unwrap();

    assert_eq!(
        fx.store.job_instance_ids("job-1").unwrap(),
        vec!["i-1".to_owned(), "i-2".to_owned()]
    );
    let old = fx.store.terminal_instance("i-1").unwrap().unwrap();
    assert!(matches!(
        old.view.instance.owner,
        InstanceOwner::Job {
            current_instance: false,
            ..
        }
    ));
    let current = fx.store.terminal("s-job").unwrap().unwrap();
    assert_eq!(current.view.instance.instance_id, "i-2");
    assert!(matches!(
        current.view.instance.owner,
        InstanceOwner::Job {
            current_instance: true,
            ..
        }
    ));

    // Finish i-2 and erase source run r-src: both i-1 and i-2 + job-1 + grant-job-1 must be deleted cleanly.
    fx.store
        .end_terminal_instance(
            "i-2",
            &TerminalEnd::Exited(Some(ExecExit::Code { code: 0 })),
            Some(&ProcessCollection::Collected { forced: false }),
        )
        .unwrap();
    let erased = fx
        .store
        .erase_runs(
            &["r-src".to_owned()],
            &HashMap::new(),
            9_999_999,
            Erasing::Erase { whole: true },
            |_| Ok(()),
        )
        .unwrap();
    assert_eq!(erased.done.erased, vec!["r-src".to_owned()]);
    assert_eq!(fx.store.row_count_for_test("background_job_instance"), 0);
    assert_eq!(fx.store.row_count_for_test("background_job"), 0);
    assert_eq!(fx.store.row_count_for_test("background_job_grant"), 0);
    assert_eq!(fx.store.row_count_for_test("terminal_instance"), 0);
    assert_eq!(fx.store.row_count_for_test("terminal_session"), 0);
    assert!(fx.store.foreign_key_violations_for_test().is_empty());
}

#[test]
fn non_empty_v61_database_migrates_to_v62_with_clean_fks_and_detached_defaults() {
    use durio_protocol::terminal::DetachStage;

    let old = fx();
    let ws_id = old.workspace_id.clone();
    let g = grant("/w-v61");
    let g_json = serde_json::to_string(&g).unwrap();
    old.store.revert_detached_jobs_v62_for_test();
    old.store.inject_failure_for_test(&format!(
        "INSERT INTO terminal_session (id, workspace_id, command, pty, service_port, created_at)
           VALUES ('s-v61', '{ws_id}', 'pnpm dev', 0, 5173, 1000);
         INSERT INTO terminal_instance (id, session_id, seq, execution_grant, access_sources, started_at, run_id)
           VALUES ('i-v61', 's-v61', 1, '{g_json}', '[]', 1001, NULL);
         INSERT INTO background_job_grant
           (id, workspace_id, execution_grant, access_sources, write_scope_json, read_only_verified, created_at)
           VALUES ('grant-v61', '{ws_id}', '{g_json}', '[]', '{{}}', 0, 1002);
         INSERT INTO background_job
           (id, current_instance_id, source_run_id, workspace_id, grant_id, command_json, cwd,
            execution_grant, access_sources, write_scope_json, read_only_verified, handed_over_at)
           VALUES ('job-v61', 'i-v61', NULL, '{ws_id}', 'grant-v61', '{{\"kind\":\"shell\",\"script\":\"pnpm dev\"}}',
                   '/w-v61', '{g_json}', '[]', '{{}}', 0, 1002);
         INSERT INTO background_job_instance (job_id, instance_id, seq, attached_at)
           VALUES ('job-v61', 'i-v61', 1, 1002);
         PRAGMA user_version = 61;"
    ));

    let Fx {
        _data: data,
        _project,
        store,
        blobs,
        ..
    } = old;
    drop((store, blobs));

    let area = std::sync::Arc::new(crate::data_area::AppDataArea::reacquire(data.path()).unwrap());
    let (mut migrated, _) = CoreStore::open(area).unwrap();

    assert!(
        migrated.foreign_key_violations_for_test().is_empty(),
        "v61->v62 migration must leave zero FK violations"
    );
    let job = migrated
        .background_job_record("job-v61")
        .unwrap()
        .expect("v61 standalone job survives migration");
    assert_eq!(job.detach_stage, DetachStage::None);
    assert_eq!(job.detached_socket, None);
    assert_eq!(job.reattach_token_sha256, None);
    assert_eq!(job.pending_token_sha256, None);
    assert_eq!(job.token_generation, 0);
    assert_eq!(job.pending_tx_id, None);
    assert_eq!(job.supervisor_pid, None);
    assert_eq!(job.supervisor_started_micros, None);
    assert_eq!(job.boot_id, None);
    assert_eq!(job.reattached_at, None);

    // Standalone job with source_run_id = NULL that fails verification registers per-instance manual release.
    assert!(
        migrated
            .stage_job_detach(
                "job-v61",
                "i-v61",
                "jobs/deadbeef00112233.sock",
                "sha-a",
                1,
                "boot-1"
            )
            .unwrap()
    );
    assert!(
        migrated
            .arm_job_detach("job-v61", "i-v61", 1, 4242, 99999)
            .unwrap()
    );
    let left = migrated.reconcile_last_run("restarted").unwrap();
    assert_eq!(left.detached_jobs.len(), 1);
    assert_eq!(left.detached_jobs[0].job_id, "job-v61");
    assert!(
        migrated
            .terminal("s-v61")
            .unwrap()
            .unwrap()
            .view
            .instance
            .ended_at
            .is_none(),
        "armed detached job must not be blindly marked lost during reconcile_last_run"
    );
    let claims = migrated.startup_write_claims(&left).unwrap();
    assert_eq!(
        claims.len(),
        1,
        "standalone writable detached job must be pre-locked"
    );

    migrated
        .fail_detached_job_verification("job-v61", "i-v61", "PID 复用", "无法核实监督器身份")
        .unwrap();
    let rec = migrated
        .instance_process_recovery("i-v61")
        .unwrap()
        .expect("standalone PID-reused job must register per-instance process_recovery");
    assert_eq!(rec.run_id, None);
    assert_eq!(rec.job_id.as_deref(), Some("job-v61"));
    assert!(rec.can_confirm);
    let confirmed = migrated
        .confirm_process_release(
            &durio_protocol::recovery::ConfirmProcessRelease {
                recovery_id: rec.id.clone(),
                run_id: None,
                target: rec.target.clone(),
                processes_stopped: true,
                note: "已核实旧进程不存在".into(),
            },
            |_| Ok(crate::baseline::Capture::default()),
        )
        .unwrap();
    assert!(confirmed.release.as_ref().is_some_and(|r| r.applies));
    assert!(!migrated.has_unsettled_processes().unwrap());
    assert!(migrated.foreign_key_violations_for_test().is_empty());
}
