//! 多项目核心库迁移与存储契约测试（票 142；接缝 ①）。

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use durio_protocol::app::{
    ProjectActiveResourceKind, ProjectTab, RunStatus, SaveProjectTabs, SchemaChange, StoreStartup,
};
use durio_protocol::supervisor::{ExecutionGrant, ProcessCollection};
use rusqlite::{Connection, OpenFlags};

use super::*;
use crate::data_area::AppDataArea;
use crate::store::{
    CoreStore, Erasing, MIGRATIONS, NewInstance, NewJob, NewRun, NewSession, SCHEMA_VERSION,
    TerminalEnd,
};

fn area(dir: &Path) -> Arc<AppDataArea> {
    Arc::new(AppDataArea::reacquire(dir).unwrap())
}

fn open_fresh(dir: &Path) -> CoreStore {
    CoreStore::open(Arc::new(AppDataArea::acquire(dir).unwrap()))
        .unwrap()
        .0
}

fn build_store_at(dir: &Path, version: usize, seed_sql: &str) {
    let mut conn = Connection::open(dir.join("core.db")).unwrap();
    let tx = conn.transaction().unwrap();
    for sql in &MIGRATIONS[..version] {
        tx.execute_batch(sql).unwrap();
    }
    tx.execute_batch(seed_sql).unwrap();
    tx.pragma_update(None, "user_version", version).unwrap();
    tx.commit().unwrap();
}

fn snapshot_version(outcome: &StoreStartup) -> (u32, u32, u32) {
    match outcome {
        StoreStartup::Ready {
            schema: SchemaChange::Upgraded { from, to, snapshot },
            ..
        } => {
            let saved =
                Connection::open_with_flags(&snapshot.path, OpenFlags::SQLITE_OPEN_READ_ONLY)
                    .unwrap();
            let saved_ver: u32 = saved
                .pragma_query_value(None, "user_version", |r| r.get(0))
                .unwrap();
            assert_eq!(saved_ver, *from);
            (*from, *to, snapshot.schema_version)
        }
        other => panic!("expected an upgraded startup with snapshot: {other:?}"),
    }
}

fn binding(run_id: &str) -> durio_protocol::app::ProviderBinding {
    durio_protocol::app::ProviderBinding {
        agent_provider: "pi-sdk".into(),
        sdk_package: "@earendil-works/pi-coding-agent".into(),
        sdk_version: "1.4.0".into(),
        adapter_version: "0.1.0".into(),
        service_id: None,
        model_service: "fake-upstream".into(),
        model_id: "fake-model".into(),
        protocol: "openai-responses".into(),
        upstream_base_url: "http://127.0.0.1:1/v1".into(),
        relay_endpoint: format!("http://127.0.0.1:2/runs/{run_id}/v1"),
        credential_source: None,
        model_source: None,
        parameters: None,
    }
}

fn empty_grant(root: &str) -> ExecutionGrant {
    ExecutionGrant {
        read_write: vec![root.to_owned()],
        read_only: vec![],
        home: "/Users/synthetic".into(),
        denied: vec![],
        mach_services: vec![],
        listen: vec![],
    }
}

#[test]
fn migrating_v1_backfills_project_metadata_keeps_same_basename_projects_independent_and_invents_no_current()
 {
    let data = tempfile::tempdir().unwrap();
    build_store_at(
        data.path(),
        1,
        "INSERT INTO project (id, created_at) VALUES ('p1', 10), ('p2', 20), ('p3', 30), ('p4', 40);
         INSERT INTO workspace (id, project_id, root_path, registered_at) VALUES
             ('w1', 'p1', '/Users/alice/app', 11),
             ('w2', 'p2', '/Users/bob/app', 21),
             ('w3', 'p3', '/', 31);",
    );

    let (store, outcome) = CoreStore::open(area(data.path())).unwrap();

    assert_eq!(snapshot_version(&outcome), (1, SCHEMA_VERSION, 1));
    assert_eq!(
        store.current_project().unwrap(),
        None,
        "an old store without open state must not invent current_project"
    );
    assert_eq!(store.current_workspace().unwrap(), None);

    let projects = store.list_projects(true).unwrap();
    assert_eq!(
        projects.len(),
        4,
        "Q1: same-basename historical projects stay independent and are never merged"
    );
    let by_id: HashMap<&str, &ProjectRecord> = projects
        .iter()
        .map(|rec| (rec.project.id.as_str(), rec))
        .collect();
    assert_eq!(by_id["p1"].project.name, "app");
    assert_eq!(by_id["p1"].project.last_opened_at, 10);
    assert_eq!(
        by_id["p1"].project.active_workspace_id.as_deref(),
        Some("w1")
    );
    assert_eq!(by_id["p2"].project.name, "app");
    assert_eq!(by_id["p2"].project.last_opened_at, 20);
    assert_eq!(
        by_id["p2"].project.active_workspace_id.as_deref(),
        Some("w2")
    );
    assert_eq!(by_id["p3"].project.name, "未命名项目");
    assert_eq!(
        by_id["p3"].project.active_workspace_id.as_deref(),
        Some("w3")
    );
    assert_eq!(by_id["p4"].project.name, "未命名项目");
    assert_eq!(by_id["p4"].project.active_workspace_id, None);
    for rec in &projects {
        assert_eq!(rec.project.pinned_at, None);
        assert_eq!(rec.project.archived_at, None);
    }
    let flags: Vec<(Option<i64>, i64)> = store
        .conn
        .prepare("SELECT removed_at, instructions_disabled FROM workspace ORDER BY id")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(flags, vec![(None, 0), (None, 0), (None, 0)]);
}

#[test]
fn migrating_v7_preserves_runs_and_creates_run_project_index_without_inventing_current() {
    let data = tempfile::tempdir().unwrap();
    build_store_at(
        data.path(),
        7,
        "INSERT INTO project (id, created_at) VALUES ('p1', 100), ('p2', 200);
         INSERT INTO workspace (id, project_id, root_path, registered_at) VALUES
             ('w1', 'p1', '/work/frontend', 101),
             ('w2', 'p2', '/work/backend', 201);
         INSERT INTO session VALUES ('s1', 'p1', 102);
         INSERT INTO task VALUES ('t1', 'p1', 'w1', 's1', 103);
         INSERT INTO turn VALUES ('u1', 's1', 'hello', 104);
         INSERT INTO agent_instance VALUES ('a1', 't1', 'pi-sdk', 105);
         INSERT INTO run (id, task_id, turn_id, agent_instance_id, project_id, workspace_id,
             workspace_root, agent_provider, sdk_package, sdk_version, adapter_version,
             model_service, model_id, protocol, upstream_base_url, relay_endpoint, status,
             output, accepted_at, ended_at)
             VALUES ('r1', 't1', 'u1', 'a1', 'p1', 'w1', '/work/frontend', 'pi-sdk', 'pkg',
             '1.4.0', '0.1.0', 'svc', 'm', 'openai-responses', 'http://x/v1',
             'http://y/runs/r1/v1', 'completed', 'ok', 106, 107);",
    );

    let (store, outcome) = CoreStore::open(area(data.path())).unwrap();

    assert_eq!(snapshot_version(&outcome), (7, SCHEMA_VERSION, 7));
    assert_eq!(store.current_project().unwrap(), None);
    let detail = store.run_detail("r1").unwrap().unwrap();
    assert_eq!(detail.run.output.as_deref(), Some("ok"));
    let names: Vec<String> = store
        .list_projects(false)
        .unwrap()
        .into_iter()
        .map(|p| p.project.name)
        .collect();
    assert_eq!(names, vec!["backend", "frontend"]);
    let has_index: bool = store
        .conn
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM sqlite_schema WHERE type = 'index' AND name = 'run_project')",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(has_index, "run_project index must exist");
}

#[test]
fn migrating_v9_converges_current_workspace_into_current_project_and_drops_legacy_table() {
    let data = tempfile::tempdir().unwrap();
    build_store_at(
        data.path(),
        9,
        "INSERT INTO project (id, created_at) VALUES ('p1', 10), ('p2', 20);
         INSERT INTO workspace (id, project_id, root_path, registered_at, root_inode, root_born_ns) VALUES
             ('w1', 'p1', '/repos/durio', 11, 1001, 2002),
             ('w2', 'p2', '/repos/other', 21, NULL, NULL);
         INSERT INTO current_workspace (id, workspace_id, opened_at) VALUES (1, 'w1', 555);",
    );

    let (store, outcome) = CoreStore::open(area(data.path())).unwrap();

    assert_eq!(snapshot_version(&outcome), (9, SCHEMA_VERSION, 9));
    let legacy_table: bool = store
        .conn
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'current_workspace')",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(
        !legacy_table,
        "legacy current_workspace table is removed to prevent dual-write drift"
    );

    let current = store.current_project().unwrap().unwrap();
    assert_eq!(current.project.id, "p1");
    assert_eq!(current.project.name, "durio");
    assert_eq!(current.project.last_opened_at, 555);
    assert_eq!(current.project.active_workspace_id.as_deref(), Some("w1"));

    let (compat_ws, compat_id) = store.current_workspace().unwrap().unwrap();
    assert_eq!(compat_ws.id, "w1");
    assert_eq!(
        compat_id, None,
        "v9 unverified identity is never fabricated"
    );
}

#[test]
fn migrating_v51_backfills_history_gap_project_id_preserves_file_save_and_sets_partial_unique_index()
 {
    let data = tempfile::tempdir().unwrap();
    let v51 = 51;
    assert_eq!(v51, 51, "migration baseline before #142 is v51");
    build_store_at(
        data.path(),
        v51,
        "INSERT INTO project (id, created_at) VALUES ('p1', 10), ('p2', 20);
         INSERT INTO workspace (id, project_id, root_path, registered_at, root_volume, root_object) VALUES
             ('w1', 'p1', '/work/alpha', 11, X'0102030405060708090a0b0c0d0e0f10', 101),
             ('w2', 'p2', '/work/beta/', 21, X'0102030405060708090a0b0c0d0e0f10', 202);
         INSERT INTO current_workspace (id, workspace_id, opened_at) VALUES (1, 'w1', 999);
         INSERT INTO file_save (kind, path, base_sha256, requested_at, outcome, ended_at)
             VALUES ('save', '/work/alpha/a.txt', 'abc', 100, '{}', 101);
         INSERT INTO history_gap (workspace_id, task_ids, from_at, to_at, erased_at) VALUES
             ('w1', '[\"t1\"]', 100, 120, 130),
             ('w2', '[\"t2\"]', 200, 220, 230);",
    );

    let (store, outcome) = CoreStore::open(area(data.path())).unwrap();

    assert_eq!(snapshot_version(&outcome), (51, SCHEMA_VERSION, 51));
    let current = store.current_project().unwrap().unwrap();
    assert_eq!(current.project.id, "p1");
    assert_eq!(current.project.name, "alpha");
    assert_eq!(current.project.last_opened_at, 999);

    let listed = store.list_projects(false).unwrap();
    assert_eq!(listed[0].project.name, "alpha");
    assert_eq!(listed[1].project.name, "beta", "trailing slash is stripped");
    assert_eq!(listed[1].project.last_opened_at, 20);

    let [save] = &store.saves_for_test()[..] else {
        panic!("old file_save row kept");
    };
    assert_eq!(
        save.workspace_id, None,
        "pre-migration file_save rows stay NULL instead of guessing"
    );

    let gap_projects: Vec<(String, Option<String>)> = store
        .conn
        .prepare("SELECT workspace_id, project_id FROM history_gap ORDER BY id")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(
        gap_projects,
        vec![
            ("w1".into(), Some("p1".into())),
            ("w2".into(), Some("p2".into())),
        ]
    );

    let index_sql: String = store
        .conn
        .query_row(
            "SELECT sql FROM sqlite_schema WHERE type = 'index' AND name = 'workspace_root_object'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(
        index_sql.contains("WHERE removed_at IS NULL"),
        "expected partial unique index: {index_sql}"
    );

    let bad_json = store.conn.execute(
        "INSERT INTO project_tab_layout (project_id, tabs_json, active_key, updated_at)
         VALUES ('p1', '{not-json', NULL, 1)",
        [],
    );
    assert!(
        bad_json.is_err(),
        "project_tab_layout enforces json_valid(tabs_json)"
    );
}

#[test]
fn erasing_runs_writes_project_id_into_new_history_gaps() {
    let data = tempfile::tempdir().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut store = open_fresh(data.path());
    let ws = store
        .register_workspace(dir.path().to_str().unwrap())
        .unwrap();
    store
        .accept_run(NewRun {
            run_id: "r-erase",
            workspace_id: &ws.id,
            input: "delete me",
            binding: &binding("r-erase"),
        })
        .unwrap();
    store
        .finish_run("r-erase", &RunStatus::Completed, Some("done"))
        .unwrap();

    let erased = store
        .erase_runs(
            &["r-erase".into()],
            &HashMap::new(),
            5000,
            Erasing::Erase { whole: true },
            |_| Ok(()),
        )
        .unwrap();
    assert_eq!(erased.done.erased, vec!["r-erase"]);

    let recorded: Vec<(String, Option<String>)> = store
        .conn
        .prepare("SELECT workspace_id, project_id FROM history_gap")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(recorded, vec![(ws.id, Some(ws.project_id))]);
}

#[test]
fn soft_removed_workspace_can_be_reregistered_with_a_new_workspace_id_without_unique_conflict() {
    let data = tempfile::tempdir().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut store = open_fresh(data.path());
    let first = store
        .register_workspace(dir.path().to_str().unwrap())
        .unwrap();

    // 模拟软移除（由票 149 命令触发）：保留历史行并标记 removed_at。
    store
        .conn
        .execute(
            "UPDATE workspace SET removed_at = 12345 WHERE id = ?1",
            [&first.id],
        )
        .unwrap();

    let root = store
        .check_test_workspace(dir.path().to_str().unwrap())
        .unwrap();
    let reopened = store.open_workspace(&root).unwrap();

    assert!(!reopened.reused, "soft-removed workspace is never reused");
    assert_ne!(reopened.workspace.id, first.id);
    assert_ne!(reopened.project.id, first.project_id);
    assert_eq!(reopened.workspace.root_path, first.root_path);
    assert_eq!(store.row_count_for_test("workspace"), 2);
}

#[test]
fn list_projects_orders_pinned_first_by_pin_time_then_recent_opened_and_switch_updates_recency() {
    let data = tempfile::tempdir().unwrap();
    let (a, b, c) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let mut store = open_fresh(data.path());
    let wa = store
        .register_workspace(a.path().to_str().unwrap())
        .unwrap();
    let wb = store
        .register_workspace(b.path().to_str().unwrap())
        .unwrap();
    let wc = store
        .register_workspace(c.path().to_str().unwrap())
        .unwrap();

    let ids = |s: &CoreStore| -> Vec<String> {
        s.list_projects(false)
            .unwrap()
            .into_iter()
            .map(|r| r.project.id)
            .collect()
    };
    assert_eq!(
        ids(&store),
        vec![
            wc.project_id.clone(),
            wb.project_id.clone(),
            wa.project_id.clone()
        ]
    );

    // 切到 A：A 跃升至未置顶首位，且 current_workspace() 同步收敛。
    store.switch_project(&wa.project_id).unwrap();
    assert_eq!(
        ids(&store),
        vec![
            wa.project_id.clone(),
            wc.project_id.clone(),
            wb.project_id.clone()
        ]
    );
    assert_eq!(store.current_workspace().unwrap().unwrap().0.id, wa.id);

    // 依次置顶 B 与 C：B 在前、C 在后，未置顶的 A 排在其后；重复置顶 B 不改其位置。
    let pinned_b = store.pin_project(&wb.project_id, true).unwrap();
    let b_pin_at = pinned_b.project.pinned_at.unwrap();
    store.pin_project(&wc.project_id, true).unwrap();
    let repinned_b = store.pin_project(&wb.project_id, true).unwrap();
    assert_eq!(repinned_b.project.pinned_at, Some(b_pin_at));
    assert_eq!(
        ids(&store),
        vec![
            wb.project_id.clone(),
            wc.project_id.clone(),
            wa.project_id.clone()
        ]
    );

    // 取消置顶 B：C 留在首位，A（最近打开）在 B 之前。
    store.pin_project(&wb.project_id, false).unwrap();
    assert_eq!(
        ids(&store),
        vec![wc.project_id, wa.project_id, wb.project_id]
    );
}

#[test]
fn rename_project_validates_boundaries_and_updates_stored_name() {
    let data = tempfile::tempdir().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut store = open_fresh(data.path());
    let ws = store
        .register_workspace(dir.path().to_str().unwrap())
        .unwrap();

    let renamed = store
        .rename_project(&ws.project_id, "  核心平台  ")
        .unwrap();
    assert_eq!(renamed.project.name, "核心平台");
    assert_eq!(
        store.current_project().unwrap().unwrap().project.name,
        "核心平台"
    );

    assert!(matches!(
        store.rename_project(&ws.project_id, "   "),
        Err(ProjectError::InvalidName(_))
    ));
    assert!(matches!(
        store.rename_project(&ws.project_id, "line1\nline2"),
        Err(ProjectError::InvalidName(_))
    ));
    assert!(matches!(
        store.rename_project(&ws.project_id, &"a".repeat(201)),
        Err(ProjectError::InvalidName(_))
    ));
    assert!(matches!(
        store.rename_project("missing", "valid"),
        Err(ProjectError::NotFound(_))
    ));
}

#[test]
fn archive_project_checks_all_active_resource_kinds_preserves_running_work_and_switches_on_current()
{
    let data = tempfile::tempdir().unwrap();
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut store = open_fresh(data.path());
    let wa = store
        .register_workspace(a.path().to_str().unwrap())
        .unwrap();
    let wb = store
        .register_workspace(b.path().to_str().unwrap())
        .unwrap();
    // 把 A 切回当前项目，便于验证归档当前项目切回 B。
    store.switch_project(&wa.project_id).unwrap();

    // 在项目 A 下构造：1 个进行中 Run、1 个已暂停 Run、1 个已结束 Run（不应报）、
    // 1 个运行中用户终端、1 个后台作业、1 个已正常结束终端（不应报）、1 个收束未确认终端（应报）。
    store
        .accept_run(NewRun {
            run_id: "r-running",
            workspace_id: &wa.id,
            input: "implement schema",
            binding: &binding("r-running"),
        })
        .unwrap();
    store.mark_run_running("r-running").unwrap();

    store
        .accept_run(NewRun {
            run_id: "r-paused",
            workspace_id: &wa.id,
            input: "paused work",
            binding: &binding("r-paused"),
        })
        .unwrap();
    store.mark_run_running("r-paused").unwrap();
    store
        .conn
        .execute(
            "INSERT INTO run_pause (id, run_id, requested_at, paused_at) VALUES ('pause-1', 'r-paused', 100, 101)",
            [],
        )
        .unwrap();

    store
        .accept_run(NewRun {
            run_id: "r-done",
            workspace_id: &wa.id,
            input: "finished work",
            binding: &binding("r-done"),
        })
        .unwrap();
    store
        .finish_run("r-done", &RunStatus::Completed, Some("ok"))
        .unwrap();

    // 项目 B 的活跃 Run 不应出现在项目 A 的检查里。
    store
        .accept_run(NewRun {
            run_id: "r-other-project",
            workspace_id: &wb.id,
            input: "other project work",
            binding: &binding("r-other-project"),
        })
        .unwrap();

    let grant = empty_grant(&wa.root_path);
    store
        .begin_terminal(
            &NewSession {
                id: "s-live",
                workspace_id: &wa.id,
                command: "pnpm dev",
                pty: true,
                service_port: None,
            },
            &NewInstance {
                id: "i-live",
                session_id: "s-live",
                grant: &grant,
                access: &[],
                run_id: None,
            },
        )
        .unwrap();
    store
        .begin_terminal(
            &NewSession {
                id: "s-job",
                workspace_id: &wa.id,
                command: "node worker.js",
                pty: false,
                service_port: Some(5173),
            },
            &NewInstance {
                id: "i-job",
                session_id: "s-job",
                grant: &grant,
                access: &[],
                run_id: Some("r-done"),
            },
        )
        .unwrap();
    store
        .hand_over_instance(&NewJob {
            id: "job-1",
            grant_id: "grant-job-1",
            instance_id: "i-job",
            source_run_id: Some("r-done"),
            workspace_id: &wa.id,
            command_json: r#"{"kind":"shell","script":"node worker.js"}"#,
            cwd: wa.root_path.as_str(),
            grant: &grant,
            access: &[],
            write_scope_json: "{}",
            read_only_verified: false,
            grant_expires_at: None,
        })
        .unwrap();
    store
        .begin_terminal(
            &NewSession {
                id: "s-ended",
                workspace_id: &wa.id,
                command: "echo ok",
                pty: false,
                service_port: None,
            },
            &NewInstance {
                id: "i-ended",
                session_id: "s-ended",
                grant: &grant,
                access: &[],
                run_id: None,
            },
        )
        .unwrap();
    store
        .end_terminal_instance(
            "i-ended",
            &TerminalEnd::Exited(None),
            Some(&ProcessCollection::Collected { forced: false }),
        )
        .unwrap();
    store
        .begin_terminal(
            &NewSession {
                id: "s-pending",
                workspace_id: &wa.id,
                command: "sleep 99",
                pty: false,
                service_port: None,
            },
            &NewInstance {
                id: "i-pending",
                session_id: "s-pending",
                grant: &grant,
                access: &[],
                run_id: None,
            },
        )
        .unwrap();
    store
        .end_terminal_instance(
            "i-pending",
            &TerminalEnd::Exited(None),
            Some(&ProcessCollection::Pending {
                running: vec![99],
                detail: "still alive".into(),
            }),
        )
        .unwrap();

    let expected = vec![
        (ProjectActiveResourceKind::Run, "r-running".to_owned()),
        (ProjectActiveResourceKind::PausedRun, "r-paused".to_owned()),
        (ProjectActiveResourceKind::Terminal, "i-live".to_owned()),
        (ProjectActiveResourceKind::BackgroundJob, "job-1".to_owned()),
        (ProjectActiveResourceKind::Terminal, "i-pending".to_owned()),
    ];
    let inspected: Vec<_> = store
        .project_active_resources(&wa.project_id)
        .unwrap()
        .into_iter()
        .map(|r| (r.kind, r.id))
        .collect();
    assert_eq!(inspected, expected);

    // 首次归档（confirmed = false）：返回确认清单，不写入 archived_at，不切换当前项目。
    let preview = store.archive_project(&wa.project_id, false).unwrap();
    let ArchiveStored::NeedsConfirmation {
        project,
        active_resources,
    } = preview
    else {
        panic!("expected NeedsConfirmation: {preview:?}");
    };
    assert_eq!(project.archived_at, None);
    assert_eq!(
        active_resources
            .iter()
            .map(|r| (r.kind, r.id.clone()))
            .collect::<Vec<_>>(),
        expected
    );
    assert_eq!(
        store.current_project().unwrap().unwrap().project.id,
        wa.project_id
    );

    // 确认归档（confirmed = true）：写入 archived_at、切至最近活动项目 B、绝不中断 A 的在途执行。
    let confirmed = store.archive_project(&wa.project_id, true).unwrap();
    let ArchiveStored::Archived {
        project,
        active_resources,
        current_project,
    } = confirmed
    else {
        panic!("expected Archived: {confirmed:?}");
    };
    assert!(project.archived_at.is_some());
    assert_eq!(active_resources.len(), expected.len());
    assert_eq!(
        current_project.as_ref().map(|p| p.project.id.as_str()),
        Some(wb.project_id.as_str())
    );
    assert_eq!(
        store.current_workspace().unwrap().unwrap().0.id,
        wb.id,
        "archiving current project switches current_workspace to next active project"
    );
    // 在途执行完好无损。
    assert_eq!(
        store
            .project_active_resources(&wa.project_id)
            .unwrap()
            .len(),
        expected.len(),
        "archiving never stops or alters running work"
    );
    // 活动列表不再包含 A，全量列表仍包含 A；不可直接 switch 到已归档项目。
    assert_eq!(
        store
            .list_projects(false)
            .unwrap()
            .into_iter()
            .map(|p| p.project.id)
            .collect::<Vec<_>>(),
        vec![wb.project_id.clone()]
    );
    assert_eq!(store.list_projects(true).unwrap().len(), 2);
    assert!(matches!(
        store.switch_project(&wa.project_id),
        Err(ProjectError::Archived(_))
    ));
    assert!(matches!(
        store.pin_project(&wa.project_id, true),
        Err(ProjectError::Archived(_))
    ));

    // 恢复 A：回到活动列表，不抢占当前项目 B。
    let restored = store.unarchive_project(&wa.project_id).unwrap();
    assert_eq!(restored.project.archived_at, None);
    assert_eq!(
        store.current_project().unwrap().unwrap().project.id,
        wb.project_id
    );
    assert_eq!(store.list_projects(false).unwrap().len(), 2);

    // 归档全部活动项目：回到空状态。
    store.archive_project(&wa.project_id, true).unwrap();
    let last_archived = store.archive_project(&wb.project_id, true).unwrap();
    let ArchiveStored::Archived {
        current_project, ..
    } = last_archived
    else {
        panic!("expected Archived");
    };
    assert_eq!(current_project, None);
    assert_eq!(store.current_project().unwrap(), None);
    assert_eq!(store.current_workspace().unwrap(), None);
}

#[test]
fn project_tabs_persist_per_project_across_reopen_and_reject_invalid_layouts() {
    let data = tempfile::tempdir().unwrap();
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let area_handle = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let (wa, wb);
    {
        let mut store = CoreStore::open(area_handle.clone()).unwrap().0;
        wa = store
            .register_workspace(a.path().to_str().unwrap())
            .unwrap();
        wb = store
            .register_workspace(b.path().to_str().unwrap())
            .unwrap();
        assert_eq!(store.project_tabs(&wa.project_id).unwrap(), None);

        let saved_a = store
            .save_project_tabs(&SaveProjectTabs {
                project_id: wa.project_id.clone(),
                tabs: vec![
                    ProjectTab {
                        key: format!("{}/src/main.ts", wa.root_path),
                        path: format!("{}/src/main.ts", wa.root_path),
                        workspace_id: Some(wa.id.clone()),
                    },
                    ProjectTab {
                        key: "/outside/readme.md".into(),
                        path: "/outside/readme.md".into(),
                        workspace_id: None,
                    },
                ],
                active_key: Some(format!("{}/src/main.ts", wa.root_path)),
            })
            .unwrap();
        assert_eq!(saved_a.tabs.len(), 2);

        store
            .save_project_tabs(&SaveProjectTabs {
                project_id: wb.project_id.clone(),
                tabs: vec![ProjectTab {
                    key: format!("{}/index.ts", wb.root_path),
                    path: format!("{}/index.ts", wb.root_path),
                    workspace_id: Some(wb.id.clone()),
                }],
                active_key: Some(format!("{}/index.ts", wb.root_path)),
            })
            .unwrap();

        // 边界拒绝：未知项目、空键、重复键、悬空激活键、跨项目 workspace_id。
        assert!(matches!(
            store.save_project_tabs(&SaveProjectTabs {
                project_id: "missing".into(),
                tabs: vec![],
                active_key: None,
            }),
            Err(ProjectError::NotFound(_))
        ));
        assert!(matches!(
            store.save_project_tabs(&SaveProjectTabs {
                project_id: wa.project_id.clone(),
                tabs: vec![ProjectTab {
                    key: " ".into(),
                    path: "/x".into(),
                    workspace_id: None,
                }],
                active_key: None,
            }),
            Err(ProjectError::InvalidTabs(_))
        ));
        assert!(matches!(
            store.save_project_tabs(&SaveProjectTabs {
                project_id: wa.project_id.clone(),
                tabs: vec![
                    ProjectTab {
                        key: "/dup".into(),
                        path: "/dup".into(),
                        workspace_id: None,
                    },
                    ProjectTab {
                        key: "/dup".into(),
                        path: "/dup".into(),
                        workspace_id: None,
                    },
                ],
                active_key: None,
            }),
            Err(ProjectError::InvalidTabs(_))
        ));
        assert!(matches!(
            store.save_project_tabs(&SaveProjectTabs {
                project_id: wa.project_id.clone(),
                tabs: vec![],
                active_key: Some("/missing".into()),
            }),
            Err(ProjectError::InvalidTabs(_))
        ));
        assert!(matches!(
            store.save_project_tabs(&SaveProjectTabs {
                project_id: wa.project_id.clone(),
                tabs: vec![ProjectTab {
                    key: format!("{}/index.ts", wb.root_path),
                    path: format!("{}/index.ts", wb.root_path),
                    workspace_id: Some(wb.id.clone()),
                }],
                active_key: None,
            }),
            Err(ProjectError::InvalidTabs(_))
        ));
    }

    let mut reopened = CoreStore::open(area_handle).unwrap().0;
    let tabs_a = reopened.project_tabs(&wa.project_id).unwrap().unwrap();
    let tabs_b = reopened.project_tabs(&wb.project_id).unwrap().unwrap();
    assert_eq!(tabs_a.tabs.len(), 2);
    assert_eq!(
        tabs_a.active_key.as_deref(),
        Some(format!("{}/src/main.ts", wa.root_path).as_str())
    );
    assert_eq!(tabs_b.tabs.len(), 1);
    assert_eq!(tabs_b.tabs[0].workspace_id.as_deref(), Some(wb.id.as_str()));

    // 清空标签布局后更新为合法空列表。
    reopened
        .save_project_tabs(&SaveProjectTabs {
            project_id: wa.project_id.clone(),
            tabs: vec![],
            active_key: None,
        })
        .unwrap();
    let cleared = reopened.project_tabs(&wa.project_id).unwrap().unwrap();
    assert!(cleared.tabs.is_empty());
    assert_eq!(cleared.active_key, None);
}

#[test]
fn migrating_v52_to_v53_preserves_existing_batches_and_enforces_relocation_continuity_invariants() {
    let data = tempfile::tempdir().unwrap();
    build_store_at(
        data.path(),
        52,
        "INSERT INTO project (id, created_at, name, last_opened_at) VALUES ('p1', 10, 'demo', 10);
         INSERT INTO workspace (id, project_id, root_path, registered_at, root_volume, root_object)
             VALUES ('w1', 'p1', '/work/demo', 11, X'0102030405060708090a0b0c0d0e0f10', 42);
         UPDATE project SET active_workspace_id = 'w1' WHERE id = 'p1';
         INSERT INTO current_project (id, project_id, opened_at) VALUES (1, 'p1', 12);
         INSERT INTO session VALUES ('s1', 'p1', 13);
         INSERT INTO task VALUES ('t1', 'p1', 'w1', 's1', 14);
         INSERT INTO turn VALUES ('u1', 's1', 'edit', 15, NULL);
         INSERT INTO agent_instance VALUES ('a1', 't1', 'pi-sdk', 16);
         INSERT INTO run (id, task_id, turn_id, agent_instance_id, project_id, workspace_id,
             workspace_root, agent_provider, sdk_package, sdk_version, adapter_version,
             model_service, model_id, protocol, upstream_base_url, relay_endpoint, status,
             output, accepted_at, ended_at)
             VALUES ('r1', 't1', 'u1', 'a1', 'p1', 'w1', '/work/demo', 'pi-sdk', 'pkg',
             '1.4.0', '0.1.0', 'svc', 'm', 'openai-responses', 'http://x/v1',
             'http://y/runs/r1/v1', 'completed', 'ok', 17, 18);
         INSERT INTO code_checkpoint (id, workspace_id, root_path, captured_at)
             VALUES ('cp1', 'w1', '/work/demo', 18);
         INSERT INTO change_batch (id, run_id, seq, workspace_id, state, baseline_id, opened_at, ended_at)
             VALUES ('b1', 'r1', 1, 'w1', 'released', 'cp1', 18, 19);",
    );

    let (store, outcome) = CoreStore::open(area(data.path())).unwrap();
    assert_eq!(snapshot_version(&outcome), (52, SCHEMA_VERSION, 52));
    assert_eq!(store.workspace_relocation("w1").unwrap(), None);
    assert_eq!(
        store.batch_relocation_identity_broken("b1").unwrap(),
        Some(false)
    );
    assert_eq!(
        store.batch_relocation_identity_broken("missing").unwrap(),
        None
    );

    // CHECK 约束：没有 relocated_at 不能写入 identity_changed_at，且 identity_changed_at 不能晚于 relocated_at。
    assert!(
        store
            .conn
            .execute(
                "UPDATE workspace SET identity_changed_at = 100 WHERE id = 'w1'",
                [],
            )
            .is_err()
    );
    assert!(
        store
            .conn
            .execute(
                "UPDATE workspace SET relocated_at = 50, identity_changed_at = 100 WHERE id = 'w1'",
                [],
            )
            .is_err()
    );
}

/// 票 148 Seam ①：`set_workspace_instructions_enabled` 持久化 `instructions_disabled`，并拒绝未知或已移除 Workspace。
#[test]
fn set_workspace_instructions_enabled_persists_and_rejects_unknown_or_removed_workspace() {
    let data = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let area_arc = area(data.path());
    let protected = crate::workspace::ProtectedDirs::new(home.path(), area_arc.root());
    let root = crate::workspace::check(repo.path(), &protected).unwrap();

    let (mut store, _) = CoreStore::open(area_arc.clone()).unwrap();
    let opened = store.open_workspace(&root).unwrap();
    let ws_id = opened.workspace.id.clone();

    let disabled = store
        .set_workspace_instructions_enabled(&ws_id, false)
        .unwrap();
    assert!(disabled.instructions_disabled);
    assert_eq!(disabled.workspace.id, ws_id);

    // 重开核心库验证持久化。
    drop(store);
    drop(area_arc);
    let (mut store, _) = CoreStore::open(area(data.path())).unwrap();
    let listed = store.project_workspaces(&opened.project.id).unwrap();
    assert!(listed[0].instructions_disabled);

    let enabled = store
        .set_workspace_instructions_enabled(&ws_id, true)
        .unwrap();
    assert!(!enabled.instructions_disabled);

    // 未知 Workspace 明确拒绝。
    assert!(
        store
            .set_workspace_instructions_enabled("missing-ws", false)
            .is_err()
    );

    // 已软移除 Workspace 明确拒绝（诚实返回 WorkspaceRemoved 而非 InvalidName），且不改写字段。
    store
        .conn
        .execute(
            "UPDATE workspace SET removed_at = 1000 WHERE id = ?1",
            [&ws_id],
        )
        .unwrap();
    assert!(matches!(
        store.set_workspace_instructions_enabled(&ws_id, false),
        Err(ProjectError::WorkspaceRemoved(_))
    ));
}

/// Fix 1：`set_active_workspace` 切换项目内当前选定工作目录，持久化并同步 `current_workspace`，
/// 明确拒绝未知、已软移除及归属已归档项目的 Workspace。
#[test]
fn set_active_workspace_switches_within_project_and_rejects_unknown_removed_or_archived() {
    let data = tempfile::tempdir().unwrap();
    let repo_a = tempfile::tempdir().unwrap();
    let repo_b = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let area_arc = area(data.path());
    let protected = crate::workspace::ProtectedDirs::new(home.path(), area_arc.root());
    let root_a = crate::workspace::check(repo_a.path(), &protected).unwrap();
    let root_b = crate::workspace::check(repo_b.path(), &protected).unwrap();

    let (mut store, _) = CoreStore::open(area_arc).unwrap();
    let opened = store.open_workspace(&root_a).unwrap();
    let project_id = opened.project.id.clone();
    let ws_a = opened.workspace.id.clone();
    let ws_b = match store
        .add_workspace_to_project(&project_id, &root_b)
        .unwrap()
    {
        AddWorkspaceStored::Added { workspace, .. } => workspace.id,
        other => panic!("expected Added, got {other:?}"),
    };
    assert_eq!(
        store.current_workspace().unwrap().map(|(w, _)| w.id),
        Some(ws_a.clone())
    );

    // 切换至兄弟工作目录 ws_b。
    let switched = store.set_active_workspace(&ws_b).unwrap();
    assert_eq!(switched.project.id, project_id);
    assert_eq!(
        switched.project.active_workspace_id.as_deref(),
        Some(ws_b.as_str())
    );
    assert_eq!(
        store.current_workspace().unwrap().map(|(w, _)| w.id),
        Some(ws_b.clone())
    );

    // 重开核心库验证持久化。
    drop(store);
    let (mut store, _) = CoreStore::open(area(data.path())).unwrap();
    assert_eq!(
        store.current_workspace().unwrap().map(|(w, _)| w.id),
        Some(ws_b.clone())
    );

    // 未知 ID 拒绝。
    assert!(matches!(
        store.set_active_workspace("missing-ws"),
        Err(ProjectError::NotFound(_))
    ));

    // 已软移除工作目录拒绝，且不改动当前选定目录。
    let removed = store.remove_workspace(&ws_a, |_| None).unwrap();
    assert!(matches!(removed, RemoveWorkspaceStored::Removed { .. }));
    assert!(matches!(
        store.set_active_workspace(&ws_a),
        Err(ProjectError::WorkspaceRemoved(_))
    ));
    assert_eq!(
        store.current_workspace().unwrap().map(|(w, _)| w.id),
        Some(ws_b.clone())
    );

    // 已归档项目内的工作目录拒绝。
    assert!(matches!(
        store.archive_project(&project_id, true).unwrap(),
        ArchiveStored::Archived { .. }
    ));
    assert!(matches!(
        store.set_active_workspace(&ws_b),
        Err(ProjectError::Archived(_))
    ));
}

/// Fix 7：`prune_removed_workspace_tabs` 遇到损坏的 `tabs_json` 时必须显式报错并回滚整个移除事务，不静默忽略。
#[test]
fn remove_workspace_fails_loudly_on_corrupt_tabs_json_without_partial_mutation() {
    let data = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let area_arc = area(data.path());
    let protected = crate::workspace::ProtectedDirs::new(home.path(), area_arc.root());
    let root = crate::workspace::check(repo.path(), &protected).unwrap();

    let (mut store, _) = CoreStore::open(area_arc).unwrap();
    let opened = store.open_workspace(&root).unwrap();
    let project_id = opened.project.id.clone();
    let ws_id = opened.workspace.id.clone();

    // SQLite CHECK(json_valid(tabs_json)) 放行合法 JSON，但结构与 Vec<ProjectTab> 不匹配时必须在边界显式报错。
    store
        .conn
        .execute(
            "INSERT INTO project_tab_layout (project_id, tabs_json, active_key, updated_at)
             VALUES (?1, '{\"corrupt\":true}', NULL, 100)",
            [&project_id],
        )
        .unwrap();

    let err = store
        .remove_workspace(&ws_id, |_| None)
        .expect_err("corrupt tabs_json must fail loudly instead of silently skipping pruning");
    assert!(
        matches!(err, rusqlite::Error::FromSqlConversionFailure(0, _, _)),
        "expected FromSqlConversionFailure on tabs_json, got {err:?}"
    );

    // 事务回滚：workspace 仍未移除且仍为当前活动目录。
    let still_active: Option<i64> = store
        .conn
        .query_row(
            "SELECT removed_at FROM workspace WHERE id = ?1",
            [&ws_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        still_active, None,
        "rollback must leave removed_at untouched"
    );
    assert_eq!(
        store.current_workspace().unwrap().map(|(w, _)| w.id),
        Some(ws_id)
    );
}
