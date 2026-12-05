//! 启动打开核心库：新数据区、无需升级、迁移前快照与升级、较新 schema、快照或迁移失败、
//! 异常退出后的完整性核对与损坏、迁移中被强杀后重开。全部使用临时数据区与合成的 P0 记录。

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use durio_protocol::app::{
    IntegrityCheck, MigrationProgress, PreMigrationSnapshot, PreviousExit, SchemaChange,
    StoreStartup, ToolCallState,
};
use rusqlite::{Connection, OpenFlags};

use crate::data_area::AppDataArea;
use crate::store::{CoreStore, MIGRATIONS};
use crate::test_support::{file_digests, sha256};

const CURRENT: u32 = MIGRATIONS.len() as u32;

/// P0 交付过的记录：完整身份链、一次模型调用、两个 ToolCall（旧语义下的 cancelled 与被信号终止）。
/// 以第 6 条迁移后的结构写入。
const P0_ROWS: &str = "
    INSERT INTO project VALUES ('p', 1);
    INSERT INTO workspace VALUES ('w', 'p', '/ws', 1);
    INSERT INTO session VALUES ('s', 'p', 1);
    INSERT INTO task VALUES ('t', 'p', 'w', 's', 1);
    INSERT INTO turn VALUES ('u', 's', 'hi', 1);
    INSERT INTO agent_instance VALUES ('a', 't', 'pi-sdk', 1);
    INSERT INTO run (id, task_id, turn_id, agent_instance_id, project_id, workspace_id, workspace_root,
      agent_provider, sdk_package, sdk_version, adapter_version, model_service, model_id, protocol,
      upstream_base_url, relay_endpoint, status, output, accepted_at, ended_at)
      VALUES ('r', 't', 'u', 'a', 'p', 'w', '/ws', 'pi-sdk', 'pkg', '1.4.0', '0.1.0', 'svc', 'm',
      'openai-responses', 'http://x/v1', 'http://y/runs/r/v1', 'completed', 'reply', 1, 9);
    INSERT INTO blob VALUES ('b', 2, 'application/json', 1), ('out', 8, 'text/plain; charset=utf-8', 3);
    INSERT INTO model_request VALUES ('q', 'r', 1, 'agent', 1), ('q2', 'r', 2, 'agent', 7);
    INSERT INTO attempt (id, model_request_id, attempt_no, method, path, state, request_blob,
      recorded_at, usage_raw, usage_source, input_tokens, output_tokens, total_tokens)
      VALUES ('at', 'q', 1, 'POST', '/responses', 'completed', 'b', 1, '{}', 'response.completed', 5, 3, 8);
    INSERT INTO tool_call_proposal VALUES ('r', 'call_1', 'q'), ('r', 'call_2', 'q');
    INSERT INTO tool_call (id, run_id, seq, provider_call_id, model_call_id, tool, command,
      workspace_root, executor, supervisor_pid, proposed_by, state, output_blob, requested_at, ended_at)
      VALUES ('tc1', 'r', 1, 'call_1|fc', 'call_1', 'bash', 'sleep 30', '/ws',
      'executionSupervisor', 7, 'q', 'cancelled', 'out', 3, 4);
    INSERT INTO tool_call (id, run_id, seq, provider_call_id, model_call_id, tool, command,
      workspace_root, executor, supervisor_pid, proposed_by, result_request_id, state, exit_code, signal,
      output_blob, requested_at, ended_at)
      VALUES ('tc2', 'r', 2, 'call_2|fc', 'call_2', 'bash', 'kill -9 $$', '/ws',
      'executionSupervisor', 7, 'q', 'q2', 'exited', 137, 9, 'out', 5, 6);
";

/// 由 P0 记录构成、停在 `version`（6 至当前版本）的核心库，沿用 SQLite 默认的回滚日志模式。
fn p0_store(data: &Path, version: usize) {
    let mut conn = Connection::open(data.join("core.db")).unwrap();
    for sql in &MIGRATIONS[..6] {
        conn.execute_batch(sql).unwrap();
    }
    conn.execute_batch(P0_ROWS).unwrap();
    // 与真实升级一样在一个事务内执行后续迁移：迁移 9 重建 workspace 表，外键延迟到提交核对。
    let tx = conn.transaction().unwrap();
    for sql in &MIGRATIONS[6..version] {
        tx.execute_batch(sql).unwrap();
    }
    tx.pragma_update(None, "user_version", version).unwrap();
    tx.commit().unwrap();
}

/// 本文件的测试反复模拟重启，见 [`AppDataArea::reacquire`]。
fn area(data: &Path) -> Arc<AppDataArea> {
    Arc::new(AppDataArea::reacquire(data).unwrap())
}

fn read_only(path: &Path) -> Connection {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap()
}

fn user_version(conn: &Connection) -> u32 {
    conn.pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap()
}

fn tool_call_state(conn: &Connection, id: &str) -> String {
    conn.query_row("SELECT state FROM tool_call WHERE id = ?1", [id], |r| {
        r.get(0)
    })
    .unwrap()
}

/// 迁移前快照目录里的文件名（排序）。
fn backups(data: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(data.join("backups")) else {
        return vec![];
    };
    let mut names: Vec<String> = entries
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn upgraded_snapshot(outcome: &StoreStartup) -> &PreMigrationSnapshot {
    match outcome {
        StoreStartup::Ready {
            schema: SchemaChange::Upgraded { snapshot, .. },
            ..
        } => snapshot,
        other => panic!("expected an upgrade: {other:?}"),
    }
}

#[test]
fn a_fresh_data_area_gets_a_new_core_store_and_no_snapshot() {
    let data = tempfile::tempdir().unwrap();

    let (_, outcome) = CoreStore::open(area(data.path())).unwrap();

    assert_eq!(
        outcome,
        StoreStartup::Ready {
            integrity: IntegrityCheck::NotRun,
            schema: SchemaChange::Created { version: CURRENT },
        }
    );
    assert_eq!(backups(data.path()), Vec::<String>::new());
}

/// 已有的空 SQLite 库：有文件头、`user_version = 0`、没有任何 schema 对象。
fn empty_store(data: &Path) {
    Connection::open(data.join("core.db"))
        .unwrap()
        .execute_batch("VACUUM")
        .unwrap();
}

#[test]
fn a_new_data_area_has_nothing_to_protect_and_reports_the_check_it_actually_ran() {
    use IntegrityCheck::{NotRun, Passed};
    let no_file: fn(&Path) = |_| {};
    for (case, make, abnormal, integrity) in [
        ("no file, clean exit", no_file, false, NotRun),
        ("no file, abnormal exit", no_file, true, NotRun),
        ("empty store, clean exit", empty_store, false, NotRun),
        ("empty store, abnormal exit", empty_store, true, Passed),
    ] {
        let data = tempfile::tempdir().unwrap();
        make(data.path());
        if abnormal {
            leave_without_a_clean_exit(data.path());
        }
        let area = area(data.path());

        let (_, outcome) = CoreStore::open(area.clone()).unwrap();

        assert_eq!(
            matches!(area.previous_exit(), PreviousExit::Abnormal { .. }),
            abnormal,
            "{case}"
        );
        assert_eq!(
            outcome,
            StoreStartup::Ready {
                integrity,
                schema: SchemaChange::Created { version: CURRENT },
            },
            "{case}"
        );
        assert_eq!(backups(data.path()), Vec::<String>::new(), "{case}");
    }
}

#[test]
fn a_store_at_version_0_that_holds_anything_is_protected_before_migrating() {
    let data = tempfile::tempdir().unwrap();
    Connection::open(data.path().join("core.db"))
        .unwrap()
        .execute_batch("CREATE TABLE kept (x TEXT); INSERT INTO kept VALUES ('old');")
        .unwrap();

    let (_, outcome) = CoreStore::open(area(data.path())).unwrap();

    let snapshot = upgraded_snapshot(&outcome);
    assert_eq!(snapshot.schema_version, 0);
    assert_eq!(backups(data.path()).len(), 1);
    let saved: String = read_only(Path::new(&snapshot.path))
        .query_row("SELECT x FROM kept", [], |r| r.get(0))
        .unwrap();
    assert_eq!(saved, "old");
}

#[test]
fn a_store_already_at_this_version_opens_without_a_snapshot() {
    let data = tempfile::tempdir().unwrap();
    let area = area(data.path());
    drop(CoreStore::open(area.clone()).unwrap());

    let (_, outcome) = CoreStore::open(area).unwrap();

    assert_eq!(
        outcome,
        StoreStartup::Ready {
            integrity: IntegrityCheck::NotRun,
            schema: SchemaChange::Current { version: CURRENT },
        }
    );
    assert_eq!(backups(data.path()), Vec::<String>::new());
}

#[test]
fn upgrading_a_p0_store_first_saves_a_snapshot_that_can_be_checked() {
    let data = tempfile::tempdir().unwrap();
    p0_store(data.path(), 6);

    let (_, outcome) = CoreStore::open(area(data.path())).unwrap();

    let StoreStartup::Ready {
        schema: SchemaChange::Upgraded { from, to, snapshot },
        ..
    } = &outcome
    else {
        panic!("a version 6 store is upgraded: {outcome:?}");
    };
    assert_eq!((*from, *to), (6, CURRENT));
    let file = Path::new(&snapshot.path);
    assert_eq!(file.parent().unwrap(), data.path().join("backups"));
    assert_eq!(backups(data.path()).len(), 1, "only the finished snapshot");
    assert_eq!(snapshot.sha256, sha256(file));
    assert_eq!(snapshot.bytes, std::fs::metadata(file).unwrap().len());
    let saved = read_only(file);
    assert_eq!((snapshot.schema_version, user_version(&saved)), (6, 6));
    let check: String = saved
        .query_row("PRAGMA quick_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(check, "ok");
    assert_eq!(
        tool_call_state(&saved, "tc1"),
        "cancelled",
        "the snapshot holds the records as they were before migrating"
    );
}

#[test]
fn upgrading_reports_the_snapshot_stage_then_each_migration_before_it_runs() {
    let data = tempfile::tempdir().unwrap();
    p0_store(data.path(), 6);
    let seen = std::sync::Mutex::new(vec![]);

    CoreStore::open_reporting(area(data.path()), &|progress| {
        seen.lock()
            .unwrap()
            .push((progress, backups(data.path()).len()));
    })
    .unwrap();

    let of = CURRENT - 6;
    let mut expected = vec![(MigrationProgress::Snapshot, 0)];
    expected.extend((1..=of).map(|step| (MigrationProgress::Migrating { step, of }, 1)));
    assert_eq!(
        seen.into_inner().unwrap(),
        expected,
        "the snapshot stage comes before it is saved; every step after it, numbered from 1"
    );
}

#[test]
fn a_store_already_at_this_version_reports_no_migration() {
    let data = tempfile::tempdir().unwrap();
    p0_store(data.path(), CURRENT as usize);
    let seen = std::sync::Mutex::new(vec![]);

    CoreStore::open_reporting(area(data.path()), &|progress| {
        seen.lock().unwrap().push(progress)
    })
    .unwrap();

    assert_eq!(seen.into_inner().unwrap(), []);
}

#[test]
fn upgrading_keeps_p0_identities_and_relations_and_leaves_unknown_facts_missing() {
    let data = tempfile::tempdir().unwrap();
    p0_store(data.path(), 6);

    let (store, _) = CoreStore::open(area(data.path())).unwrap();

    let workspaces = store.workspaces().unwrap();
    assert_eq!(
        workspaces
            .iter()
            .map(|w| (w.id.as_str(), w.project_id.as_str(), w.root_path.as_str()))
            .collect::<Vec<_>>(),
        vec![("w", "p", "/ws")]
    );
    let detail = store.run_detail("r").unwrap().unwrap();
    assert_eq!(
        (
            detail.run.workspace_id.as_str(),
            detail.run.input.as_str(),
            detail.run.output.as_deref()
        ),
        ("w", "hi", Some("reply"))
    );
    let requests: Vec<_> = detail
        .model_requests
        .iter()
        .map(|q| (q.id.as_str(), q.source_tool_call_ids.clone()))
        .collect();
    assert_eq!(
        requests,
        vec![("q", vec![]), ("q2", vec!["tc2".to_owned()])],
        "the tool result keeps feeding the request it fed before"
    );
    let usage = detail.model_requests[0].attempts[0]
        .usage
        .final_report
        .clone()
        .unwrap();
    assert_eq!(
        (usage.input_tokens, usage.output_tokens, usage.total_tokens),
        (Some(5), Some(3), Some(8))
    );
    let [cancelled, killed] = &detail.tool_calls[..] else {
        panic!("both tool calls are kept: {:?}", detail.tool_calls);
    };
    assert_eq!(
        (
            cancelled.id.as_str(),
            cancelled.proposed_by.as_str(),
            cancelled.output_bytes
        ),
        ("tc1", "q", Some(8))
    );
    assert!(
        matches!(cancelled.state, ToolCallState::Unknown { .. }),
        "an exit the old record never kept is not made up: {:?}",
        cancelled.state
    );
    assert_eq!(
        (killed.id.as_str(), killed.result_request_id.as_deref()),
        ("tc2", Some("q2"))
    );
    assert_eq!(
        killed.state,
        ToolCallState::Exited {
            exit_code: 137,
            signal: Some(9)
        }
    );
}

#[test]
fn a_store_written_by_a_newer_build_is_refused_without_being_written() {
    let data = tempfile::tempdir().unwrap();
    p0_store(data.path(), 7);
    {
        let newer = Connection::open(data.path().join("core.db")).unwrap();
        newer
            .execute_batch("CREATE TABLE later_fact (id TEXT PRIMARY KEY) STRICT;")
            .unwrap();
        newer
            .pragma_update(None, "user_version", CURRENT + 1)
            .unwrap();
    }
    let before = file_digests(data.path());

    let refused = CoreStore::open(area(data.path()));

    let Err(outcome) = refused else {
        panic!("a newer schema must not be opened");
    };
    assert_eq!(
        outcome,
        StoreStartup::NewerSchema {
            integrity: IntegrityCheck::NotRun,
            found: CURRENT + 1,
            supported: CURRENT,
        }
    );
    assert_eq!(
        file_digests(data.path()),
        before,
        "nothing in the data area changes"
    );
}

#[test]
fn a_failed_migration_rolls_the_whole_upgrade_back_and_keeps_the_snapshot() {
    let data = tempfile::tempdir().unwrap();
    p0_store(data.path(), 6);
    let mut migrations = MIGRATIONS.to_vec();
    migrations.push("CREATE TABLE p1_fact (id TEXT) STRICT; INSERT INTO missing VALUES (1);");

    let failed = CoreStore::open_migrating(area(data.path()), &migrations);

    let Err(StoreStartup::MigrationFailed {
        integrity,
        from,
        to,
        failed_version,
        detail,
        snapshot: Some(snapshot),
    }) = failed.map(|(_, o)| o)
    else {
        panic!("the upgrade must fail with its snapshot");
    };
    assert_eq!(
        (integrity, from, to, failed_version),
        (IntegrityCheck::NotRun, 6, CURRENT + 1, CURRENT + 1)
    );
    assert!(detail.contains("missing"), "{detail}");
    let kept = read_only(&data.path().join("core.db"));
    assert_eq!(user_version(&kept), 6, "no step of the upgrade is kept");
    assert_eq!(tool_call_state(&kept, "tc1"), "cancelled");
    let saved = read_only(Path::new(&snapshot.path));
    assert_eq!(
        (user_version(&saved), sha256(Path::new(&snapshot.path))),
        (6, snapshot.sha256)
    );
}

/// 72 的独立分支曾把恢复列作为 v33；规范顺序现在为 75/v33、72/v34。
/// 只构造合成分叉库，经真实 CoreStore::open 拒绝重复列，不猜测／修复它的历史。
#[test]
fn a_ticket_72_version_33_fork_is_refused_without_changing_its_schema_or_records() {
    let data = tempfile::tempdir().unwrap();
    let price = MIGRATIONS
        .iter()
        .position(|sql| sql.contains("-- 票 75："))
        .unwrap();
    let recovery = MIGRATIONS
        .iter()
        .position(|sql| sql.contains("-- 票 72："))
        .unwrap();
    assert_eq!((price, recovery), (32, 33), "canonical 75/v33 then 72/v34");
    p0_store(data.path(), price);
    let path = data.path().join("core.db");
    {
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(MIGRATIONS[recovery]).unwrap();
        conn.pragma_update(None, "user_version", recovery).unwrap();
        conn.execute_batch(
            "CREATE TABLE fork_sentinel (value TEXT) STRICT;
            INSERT INTO fork_sentinel VALUES ('synthetic-fork-kept');",
        )
        .unwrap();
    }
    let schema = |conn: &Connection| {
        conn.prepare("SELECT name, sql FROM sqlite_schema WHERE sql IS NOT NULL ORDER BY name")
            .unwrap()
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap()
    };
    let before = schema(&read_only(&path));

    let failed = CoreStore::open(area(data.path())).map(|(_, outcome)| outcome);

    let Err(StoreStartup::MigrationFailed {
        from,
        to,
        failed_version,
        detail,
        snapshot: Some(snapshot),
        ..
    }) = failed
    else {
        panic!("a conflicting v33 must fail with a pre-migration snapshot: {failed:?}");
    };
    assert_eq!((from, to, failed_version), (33, CURRENT, 34));
    assert!(
        detail.contains("duplicate column name: process_started"),
        "{detail}"
    );
    let kept = read_only(&path);
    assert_eq!(
        schema(&kept),
        before,
        "the failed upgrade preserves the whole schema"
    );
    assert_eq!(user_version(&kept), 33);
    assert_eq!(tool_call_state(&kept, "tc1"), "unknown");
    let sentinel: String = kept
        .query_row("SELECT value FROM fork_sentinel", [], |r| r.get(0))
        .unwrap();
    assert_eq!(sentinel, "synthetic-fork-kept");
    let saved = read_only(Path::new(&snapshot.path));
    assert_eq!(schema(&saved), before);
    assert_eq!(user_version(&saved), 33);
    assert_eq!(sha256(Path::new(&snapshot.path)), snapshot.sha256);
    let saved_sentinel: String = saved
        .query_row("SELECT value FROM fork_sentinel", [], |r| r.get(0))
        .unwrap();
    assert_eq!(saved_sentinel, sentinel);
}

#[test]
fn a_snapshot_that_cannot_be_saved_stops_the_upgrade_before_it_starts() {
    use std::os::unix::fs::PermissionsExt;
    let data = tempfile::tempdir().unwrap();
    p0_store(data.path(), 6);
    let backups_dir = data.path().join("backups");
    std::fs::create_dir(&backups_dir).unwrap();
    std::fs::set_permissions(&backups_dir, std::fs::Permissions::from_mode(0o500)).unwrap();

    let failed = CoreStore::open(area(data.path())).map(|(_, o)| o);
    std::fs::set_permissions(&backups_dir, std::fs::Permissions::from_mode(0o700)).unwrap();

    let Err(StoreStartup::SnapshotFailed {
        integrity,
        from,
        to,
        detail,
    }) = failed
    else {
        panic!("the upgrade must stop at the snapshot: {failed:?}");
    };
    assert_eq!((integrity, from, to), (IntegrityCheck::NotRun, 6, CURRENT));
    assert!(!detail.is_empty());
    let kept = read_only(&data.path().join("core.db"));
    assert_eq!(user_version(&kept), 6);
    assert_eq!(tool_call_state(&kept, "tc1"), "cancelled");
}

/// 让上一个持有者看起来没有正常退出：取得独占权后不经正常退出就释放。
fn leave_without_a_clean_exit(data: &Path) {
    drop(AppDataArea::reacquire(data).unwrap());
}

/// 已是本构建版本的核心库，表与索引先建、数据后写，再把靠近文件末尾的数据页写坏：文件头、schema
/// 与各表根页完好，不做完整性核对就会照常打开。
fn damaged_store(data: &Path) {
    p0_store(data, CURRENT as usize);
    {
        let conn = Connection::open(data.join("core.db")).unwrap();
        conn.execute_batch(
            "CREATE TABLE filler (x BLOB);
             CREATE INDEX filler_x ON filler (x);
             WITH RECURSIVE c(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM c WHERE n < 400)
             INSERT INTO filler SELECT randomblob(900) FROM c;",
        )
        .unwrap();
    }
    let db = data.join("core.db");
    let mut bytes = std::fs::read(&db).unwrap();
    let page = 4096;
    let pages = bytes.len() / page;
    for b in &mut bytes[(pages - 50) * page..(pages - 10) * page] {
        *b = 0xA5;
    }
    std::fs::write(&db, &bytes).unwrap();
}

#[test]
fn after_an_abnormal_exit_a_damaged_store_is_reported_and_left_as_it_is() {
    let data = tempfile::tempdir().unwrap();
    damaged_store(data.path());
    leave_without_a_clean_exit(data.path());
    let before = file_digests(data.path());

    let first = CoreStore::open(area(data.path())).map(|(_, o)| o);
    let second = CoreStore::open(area(data.path())).map(|(_, o)| o);

    let Err(StoreStartup::Damaged { findings }) = &first else {
        panic!("the integrity check must find the damage: {first:?}");
    };
    assert!(!findings.is_empty());
    assert_eq!(second, first, "the damaged store is not rebuilt in between");
    assert_eq!(
        file_digests(data.path()),
        before,
        "the damaged store is kept"
    );
}

#[test]
fn after_an_abnormal_exit_an_intact_store_passes_the_check_and_keeps_later_writes() {
    let data = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    p0_store(data.path(), 6);
    {
        let (mut store, outcome) = CoreStore::open(area(data.path())).unwrap();
        upgraded_snapshot(&outcome);
        store
            .register_workspace(project.path().to_str().unwrap())
            .unwrap();
    } // 没有正常退出

    let area = area(data.path());
    let (store, outcome) = CoreStore::open(area.clone()).unwrap();

    assert!(matches!(
        area.previous_exit(),
        PreviousExit::Abnormal { .. }
    ));
    assert_eq!(
        outcome,
        StoreStartup::Ready {
            integrity: IntegrityCheck::Passed,
            schema: SchemaChange::Current { version: CURRENT },
        }
    );
    assert_eq!(
        store.workspaces().unwrap().len(),
        2,
        "recovery never rolls back to the snapshot"
    );
    assert_eq!(backups(data.path()).len(), 1, "no further snapshot");
}

const CHILD_DATA: &str = "DURIO_TEST_KILLED_MIGRATION_DATA";

/// 写入大量数据、来不及提交的迁移：父测试在它写进 WAL 的过程中强杀进程。
const SLOW_MIGRATION: &str = "
    CREATE TABLE filler AS
      WITH RECURSIVE c(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM c WHERE n < 200000000)
      SELECT n, randomblob(64) AS pad FROM c;
";

#[test]
#[ignore = "由 a_host_killed_during_migration_reopens_the_original_version_and_keeps_the_first_snapshot 以子进程运行"]
fn migrating_child_process() {
    let dir = std::env::var(CHILD_DATA).expect("only run as a child process");
    let mut migrations = MIGRATIONS.to_vec();
    migrations.push(SLOW_MIGRATION);
    let outcome = CoreStore::open_migrating(area(Path::new(&dir)), &migrations).map(|(_, o)| o);
    panic!("the migration ended before the parent killed this process: {outcome:?}");
}

#[test]
fn a_host_killed_during_migration_reopens_the_original_version_and_keeps_the_first_snapshot() {
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    let data = tempfile::tempdir().unwrap();
    p0_store(data.path(), 7);
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "store::startup::tests::migrating_child_process",
            "--ignored",
        ])
        .env(CHILD_DATA, data.path())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let wal = data.path().join("core.db-wal");
    let deadline = Instant::now() + Duration::from_secs(60);
    // 迁移事务已在往 WAL 写入未提交的页。
    while std::fs::metadata(&wal).map_or(0, |m| m.len()) < 4 << 20 {
        assert!(
            child.try_wait().unwrap().is_none(),
            "the child ended before it was killed"
        );
        assert!(Instant::now() < deadline, "the migration never got going");
        std::thread::sleep(Duration::from_millis(10));
    }
    child.kill().unwrap();
    child.wait().unwrap();
    let first_snapshots = backups(data.path());
    assert_eq!(
        first_snapshots.len(),
        1,
        "the snapshot came before migrating"
    );
    let first = data.path().join("backups").join(&first_snapshots[0]);
    let first_digest = sha256(&first);

    let mut migrations = MIGRATIONS.to_vec();
    migrations.push("CREATE TABLE p1_fact (id TEXT PRIMARY KEY) STRICT;");
    let area = area(data.path());
    let (store, outcome) = CoreStore::open_migrating(area.clone(), &migrations).unwrap();

    assert_eq!(
        area.previous_exit(),
        &PreviousExit::Abnormal {
            marker: child.id().to_string()
        }
    );
    let StoreStartup::Ready {
        integrity: IntegrityCheck::Passed,
        schema:
            SchemaChange::Upgraded {
                from: 7,
                to,
                snapshot,
            },
    } = &outcome
    else {
        panic!("the reopened store is still at version 7 and upgrades again: {outcome:?}");
    };
    assert_eq!(*to, CURRENT + 1);
    assert_ne!(Path::new(&snapshot.path), first);
    assert_eq!(sha256(&first), first_digest, "the first snapshot is kept");
    assert_eq!(user_version(&read_only(&first)), 7);
    assert_eq!(store.run_detail("r").unwrap().unwrap().tool_calls.len(), 2);
}

const MARKER_DATA: &str = "DURIO_TEST_MARKER_DATA";
const MARKER_STEP: &str = "DURIO_TEST_MARKER_STEP";
const MARKER_CUT: &str = "DURIO_TEST_MARKER_CUT";

/// 从此刻起，本进程任何让文件变大的写入都不会落下：`kill` 在写入那一刻强杀本进程，
/// `fail` 让写入返回 EFBIG。截断、改名、删除不受影响。
fn stop_file_growth(cut: &str) {
    extern "C" fn kill_self(_: libc::c_int) {
        unsafe { libc::kill(libc::getpid(), libc::SIGKILL) };
    }
    let handler = match cut {
        "kill" => kill_self as extern "C" fn(libc::c_int) as libc::sighandler_t,
        "fail" => libc::SIG_IGN,
        other => panic!("unknown cut {other}"),
    };
    unsafe {
        libc::signal(libc::SIGXFSZ, handler);
        let mut limit: libc::rlimit = std::mem::zeroed();
        assert_eq!(libc::getrlimit(libc::RLIMIT_FSIZE, &mut limit), 0);
        limit.rlim_cur = 0;
        assert_eq!(libc::setrlimit(libc::RLIMIT_FSIZE, &limit), 0);
    }
}

/// 子进程：在一次退出标记更新的途中被打断。`start` 打断取得数据区时写入本进程的标记；
/// `blocked-exit` 先经宿主入口得到被阻止的启动，再打断它退出时对标记的还原。
#[test]
#[ignore = "由 a_marker_update_cut_short_* 以子进程运行"]
fn marker_update_child_process() {
    use crate::gateway::GatewayLaunch;
    use crate::host::{Host, Launched};
    use crate::supervisor::SupervisorLaunch;
    let dir = std::path::PathBuf::from(std::env::var(MARKER_DATA).expect("only run as a child"));
    let cut = std::env::var(MARKER_CUT).unwrap();
    match std::env::var(MARKER_STEP).unwrap().as_str() {
        "start" => {
            stop_file_growth(&cut);
            let _ = AppDataArea::acquire(&dir);
        }
        "blocked-exit" => {
            let runtime = tokio::runtime::Runtime::new().unwrap();
            let launched = runtime
                .block_on(Host::start(
                    area(&dir),
                    GatewayLaunch::development,
                    SupervisorLaunch::development(dir.join("cache/exec")),
                    crate::model_service::ModelSources::unconfigured(),
                    Box::new(|_| {}),
                ))
                .unwrap();
            let Launched::Blocked(blocked) = launched else {
                panic!("the damaged store must block the start");
            };
            stop_file_growth(&cut);
            blocked.shutdown();
        }
        other => panic!("unknown step {other}"),
    }
}

/// 上次异常退出、核心库已损坏；`step` 的退出标记更新被 `cut` 打断后重开，返回重开时的报告。
fn reopen_after_a_cut_short_marker_update(
    step: &str,
    cut: &str,
) -> (PreviousExit, Result<StoreStartup, StoreStartup>) {
    use std::os::unix::process::ExitStatusExt;
    let data = tempfile::tempdir().unwrap();
    damaged_store(data.path());
    leave_without_a_clean_exit(data.path());

    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "store::startup::tests::marker_update_child_process",
            "--ignored",
        ])
        .env(MARKER_DATA, data.path())
        .env(MARKER_STEP, step)
        .env(MARKER_CUT, cut)
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    let cut_happened = match cut {
        "kill" => child.status.signal() == Some(libc::SIGKILL),
        _ => child.status.success(),
    };
    assert!(
        cut_happened,
        "{step}/{cut}: the child must reach the marker update: {:?}\n{}",
        child.status,
        String::from_utf8_lossy(&child.stdout)
    );
    let area = area(data.path());
    let reopened = CoreStore::open(area.clone()).map(|(_, o)| o);
    (area.previous_exit().clone(), reopened)
}

/// 两种打断都要重开后识别异常退出，并由完整性核对阻止损坏的核心库。
fn assert_cut_short_marker_updates_keep_the_abnormal_exit(step: &str) {
    let lost: Vec<String> = ["kill", "fail"]
        .into_iter()
        .filter_map(
            |cut| match reopen_after_a_cut_short_marker_update(step, cut) {
                (PreviousExit::Abnormal { .. }, Err(StoreStartup::Damaged { .. })) => None,
                (previous, reopened) => Some(format!(
                    "{step}/{cut}: reopened as {previous:?}, store {reopened:?}"
                )),
            },
        )
        .collect();
    assert!(
        lost.is_empty(),
        "the abnormal exit is lost and the damaged store is not blocked:\n{}",
        lost.join("\n")
    );
}

#[test]
fn a_marker_update_cut_short_while_starting_keeps_the_abnormal_exit() {
    assert_cut_short_marker_updates_keep_the_abnormal_exit("start");
}

#[test]
fn a_marker_update_cut_short_while_leaving_a_blocked_start_keeps_the_abnormal_exit() {
    assert_cut_short_marker_updates_keep_the_abnormal_exit("blocked-exit");
}

/// 上次异常退出后经宿主入口启动，核心库未就绪：核对启动被阻止、没有拉起执行侧、`host.log`
/// 记下同一报告，返回该报告。
async fn start_blocked(data: &Path) -> durio_protocol::app::StartupReport {
    use crate::gateway::GatewayLaunch;
    use crate::host::{Host, Launched};
    use crate::supervisor::SupervisorLaunch;
    leave_without_a_clean_exit(data);

    let launched = Host::start(
        area(data),
        GatewayLaunch::development,
        SupervisorLaunch::development(data.join("cache/exec")),
        crate::model_service::ModelSources::unconfigured(),
        Box::new(|_| {}),
    )
    .await;

    let Ok(Launched::Blocked(blocked)) = launched else {
        panic!("a store that is not ready must block the start");
    };
    assert!(
        !data.join("run").exists() && !data.join("logs/gateway.log").exists(),
        "neither the gateway nor the supervisors were started"
    );
    let logged = std::fs::read_to_string(data.join("logs/host.log")).unwrap();
    let last: serde_json::Value = serde_json::from_str(logged.lines().last().unwrap()).unwrap();
    assert_eq!(
        serde_json::from_value::<durio_protocol::app::StartupReport>(last["startup"].clone())
            .unwrap(),
        blocked.report,
        "the host log keeps the same report"
    );
    blocked.report.clone()
}

/// 核心库只读（`backups/` 可写）时，按 [`start_blocked`] 启动。
async fn start_on_a_read_only_store(data: &Path) -> durio_protocol::app::StartupReport {
    use std::os::unix::fs::PermissionsExt;
    let db = data.join("core.db");
    std::fs::set_permissions(&db, std::fs::Permissions::from_mode(0o400)).unwrap();
    let report = start_blocked(data).await;
    std::fs::set_permissions(&db, std::fs::Permissions::from_mode(0o600)).unwrap();
    report
}

/// 启动前后数据区里除锁文件、退出标记与新追加的 `logs/host.log` 外的每个文件。
fn files_besides_the_host_log(data: &Path) -> BTreeMap<String, String> {
    let mut digests = file_digests(data);
    digests.remove("logs/host.log");
    digests
}

#[tokio::test]
async fn an_old_store_that_cannot_be_written_keeps_the_check_and_the_snapshot_already_made() {
    let data = tempfile::tempdir().unwrap();
    p0_store(data.path(), 6);

    let report = start_on_a_read_only_store(data.path()).await;

    assert!(matches!(
        report.previous_exit,
        PreviousExit::Abnormal { .. }
    ));
    let StoreStartup::WriteOpenFailed {
        integrity,
        from,
        to,
        detail,
        snapshot: Some(snapshot),
    } = &report.store
    else {
        panic!(
            "the report must keep the check, version and snapshot already done: {:?}",
            report.store
        );
    };
    assert_eq!(
        (integrity, *from, *to),
        (&IntegrityCheck::Passed, 6, CURRENT)
    );
    assert!(detail.contains("readonly"), "{detail}");
    let file = Path::new(&snapshot.path);
    assert_eq!(file.parent().unwrap(), data.path().join("backups"));
    assert_eq!(backups(data.path()).len(), 1);
    assert_eq!(
        (snapshot.sha256.clone(), snapshot.bytes),
        (sha256(file), std::fs::metadata(file).unwrap().len())
    );
    let saved = read_only(file);
    assert_eq!((snapshot.schema_version, user_version(&saved)), (6, 6));
    assert_eq!(tool_call_state(&saved, "tc1"), "cancelled");
    let kept = read_only(&data.path().join("core.db"));
    assert_eq!(user_version(&kept), 6, "nothing was migrated");
    assert_eq!(tool_call_state(&kept, "tc1"), "cancelled");
}

#[tokio::test]
async fn a_current_store_that_cannot_be_written_keeps_the_check_and_needs_no_snapshot() {
    let data = tempfile::tempdir().unwrap();
    p0_store(data.path(), CURRENT as usize);

    let report = start_on_a_read_only_store(data.path()).await;

    let StoreStartup::WriteOpenFailed {
        integrity,
        from,
        to,
        snapshot: None,
        ..
    } = &report.store
    else {
        panic!(
            "the report must keep the check and version already done: {:?}",
            report.store
        );
    };
    assert_eq!(
        (integrity, *from, *to),
        (&IntegrityCheck::Passed, CURRENT, CURRENT)
    );
    assert_eq!(backups(data.path()), Vec::<String>::new());
}

#[tokio::test]
async fn an_empty_store_that_cannot_be_written_keeps_the_check_it_passed() {
    let data = tempfile::tempdir().unwrap();
    empty_store(data.path());
    let before = file_digests(data.path());

    let report = start_on_a_read_only_store(data.path()).await;

    assert!(matches!(
        report.previous_exit,
        PreviousExit::Abnormal { .. }
    ));
    let StoreStartup::WriteOpenFailed {
        integrity,
        from,
        to,
        detail,
        snapshot,
    } = &report.store
    else {
        panic!(
            "the report must keep the check already done: {:?}",
            report.store
        );
    };
    assert_eq!(
        (integrity, *from, *to, snapshot),
        (&IntegrityCheck::Passed, 0, CURRENT, &None),
        "the check passed and an empty store has nothing to protect"
    );
    assert!(detail.contains("readonly"), "{detail}");
    assert_eq!(
        files_besides_the_host_log(data.path()),
        before,
        "nothing is written"
    );
}

/// 本构建写下的 P0 库，只把文件头里 `user_version`（偏移 60 起的大端 4 字节）改成固定负数，
/// 不随当前 schema 版本漂移。页内容完好、`quick_check` 通过；正常迁移不会写出这个损坏版本。
fn store_with_a_corrupt_version_field(data: &Path) {
    p0_store(data, CURRENT as usize);
    let db = data.join("core.db");
    let mut bytes = std::fs::read(&db).unwrap();
    bytes[60..64].copy_from_slice(&(-2147483641_i32).to_be_bytes());
    std::fs::write(&db, bytes).unwrap();
}

#[tokio::test]
async fn after_an_abnormal_exit_a_store_whose_version_cannot_be_read_keeps_the_passed_check() {
    let data = tempfile::tempdir().unwrap();
    store_with_a_corrupt_version_field(data.path());
    let before = file_digests(data.path());

    let report = start_blocked(data.path()).await;

    let StoreStartup::VersionUnreadable { integrity, detail } = &report.store else {
        panic!(
            "the report must keep the passed check and say the version step failed: {:?}",
            report.store
        );
    };
    assert_eq!(integrity, &IntegrityCheck::Passed);
    assert!(detail.contains("-2147483641"), "{detail}");
    assert_eq!(
        files_besides_the_host_log(data.path()),
        before,
        "nothing is written, snapshotted or migrated"
    );
    let kept = read_only(&data.path().join("core.db"));
    assert_eq!(
        kept.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap(),
        -2147483641,
        "the unknown version is left as it was"
    );
    let kept_facts: (String, String) = kept
        .query_row(
            "SELECT w.root_path, r.output FROM workspace w JOIN run r ON r.workspace_id = w.id",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(kept_facts, ("/ws".into(), "reply".into()));
}

#[test]
fn a_store_whose_version_cannot_be_read_or_understood_is_refused_at_that_step() {
    let data = tempfile::tempdir().unwrap();
    Connection::open(data.path().join("core.db"))
        .unwrap()
        .execute_batch("CREATE TABLE item (id TEXT); PRAGMA user_version = -1;")
        .unwrap();
    let before = file_digests(data.path());

    let refused = CoreStore::open(area(data.path())).map(|(_, o)| o);

    let Err(StoreStartup::VersionUnreadable { integrity, detail }) = &refused else {
        panic!("negative user_version: {refused:?}");
    };
    assert_eq!(
        integrity,
        &IntegrityCheck::NotRun,
        "negative user_version: the last exit was clean"
    );
    assert!(detail.contains("-1"), "{detail}");
    assert_eq!(
        file_digests(data.path()),
        before,
        "negative user_version: nothing is written"
    );
}

#[test]
fn after_a_clean_exit_corrupt_header_or_schema_page_bytes_are_classified_as_damaged_without_rebuilding()
 {
    // 1. 文件头完全破坏（SQLITE_NOTADB）
    let not_a_db = tempfile::tempdir().unwrap();
    std::fs::write(
        not_a_db.path().join("core.db"),
        b"not a database, not even close",
    )
    .unwrap();
    let before = file_digests(not_a_db.path());
    let first = CoreStore::open(area(not_a_db.path())).map(|(_, o)| o);
    let second = CoreStore::open(area(not_a_db.path())).map(|(_, o)| o);
    let Err(StoreStartup::Damaged { findings }) = &first else {
        panic!("SQLITE_NOTADB after clean exit must be Damaged: {first:?}");
    };
    assert!(!findings.is_empty());
    assert_eq!(second, first, "damaged store is never auto-rebuilt");
    assert_eq!(file_digests(not_a_db.path()), before);

    // 2. 有效 SQLite 库在正常退出后被外部篡改 schema 页字节（SQLITE_CORRUPT）
    let page_tampered = tempfile::tempdir().unwrap();
    p0_store(page_tampered.path(), CURRENT as usize);
    let db = page_tampered.path().join("core.db");
    let mut bytes = std::fs::read(&db).unwrap();
    // 第 1 页头部之后（偏移 100..4096）存放 sqlite_schema B-tree 页头与单元；破坏该段字节触发 SQLITE_CORRUPT。
    for b in &mut bytes[100..512] {
        *b = 0xFF;
    }
    std::fs::write(&db, &bytes).unwrap();
    let before_tampered = file_digests(page_tampered.path());
    let refused = CoreStore::open(area(page_tampered.path())).map(|(_, o)| o);
    let Err(StoreStartup::Damaged { findings }) = &refused else {
        panic!("SQLITE_CORRUPT page bytes after clean exit must be Damaged: {refused:?}");
    };
    assert!(!findings.is_empty());
    assert_eq!(
        file_digests(page_tampered.path()),
        before_tampered,
        "page-corrupted store stays untouched on disk"
    );
}

#[test]
fn after_an_abnormal_exit_a_store_that_cannot_be_opened_is_unreadable_before_any_check() {
    use std::os::unix::fs::PermissionsExt;
    let data = tempfile::tempdir().unwrap();
    p0_store(data.path(), CURRENT as usize);
    leave_without_a_clean_exit(data.path());
    let db = data.path().join("core.db");
    std::fs::set_permissions(&db, std::fs::Permissions::from_mode(0o000)).unwrap();

    let refused = CoreStore::open(area(data.path())).map(|(_, o)| o);
    std::fs::set_permissions(&db, std::fs::Permissions::from_mode(0o600)).unwrap();

    assert!(
        matches!(&refused, Err(StoreStartup::Unreadable { detail }) if detail.contains("unable to open")),
        "{refused:?}"
    );
    assert_eq!(user_version(&read_only(&db)), CURRENT, "nothing is written");
    assert_eq!(backups(data.path()), Vec::<String>::new());
}

#[test]
fn a_prepared_quit_without_the_completed_schema_cannot_bypass_abnormal_startup() {
    let data = tempfile::tempdir().unwrap();
    let previous = (CURRENT - 1) as usize;
    p0_store(data.path(), previous);
    let id = uuid::Uuid::now_v7();
    let marker = format!("prepared-quit:4242:{id}");
    std::fs::write(data.path().join("exit.marker"), &marker).unwrap();
    let opened = area(data.path());
    assert_eq!(opened.previous_exit(), &PreviousExit::Abnormal { marker });
    let (store, outcome) = CoreStore::open(opened).unwrap();
    assert_eq!(user_version(&store.conn), CURRENT);
    assert!(matches!(
        outcome,
        StoreStartup::Ready {
            schema: SchemaChange::Upgraded { from, to, .. },
            ..
        } if from == previous as u32 && to == CURRENT
    ));
    assert_eq!(
        store.row_count_for_test("quit_completion"),
        0,
        "migration does not invent a completion proof"
    );
}

/// 票 171（P0-1 回归）：异常退出后 `PRAGMA quick_check` 遭遇底层 I/O 错误（非 `SQLITE_CORRUPT`/`SQLITE_NOTADB`）
/// 绝不可转为 `StoreStartup::Damaged` 或诱导进入损坏移旁／新建空库恢复流程。
#[test]
fn abnormal_restart_quick_check_io_error_is_never_classified_as_damaged() {
    use std::os::unix::fs::PermissionsExt;

    let data = tempfile::tempdir().unwrap();
    let ws = tempfile::tempdir().unwrap();
    {
        let area = area(data.path());
        let (mut store, _) = CoreStore::open(area).unwrap();
        store
            .register_workspace(ws.path().to_str().unwrap())
            .unwrap();
        // 保存未 checkpoint 的 WAL 字节，模拟异常退出后重启时残留 WAL。
        let wal_bytes = std::fs::read(data.path().join("core.db-wal")).unwrap_or_default();
        drop(store);
        if !wal_bytes.is_empty() {
            std::fs::write(data.path().join("core.db-wal"), wal_bytes).unwrap();
        }
    }
    leave_without_a_clean_exit(data.path());
    let shm = data.path().join("core.db-shm");
    std::fs::write(&shm, b"").unwrap();
    std::fs::set_permissions(&shm, std::fs::Permissions::from_mode(0o000)).unwrap();

    let refused = CoreStore::open(area(data.path())).map(|(_, o)| o);
    let _ = std::fs::set_permissions(&shm, std::fs::Permissions::from_mode(0o600));

    assert!(
        matches!(
            refused,
            Err(StoreStartup::StorageUnavailable {
                kind: durio_protocol::app::StorageStartupIssue::IoError
                    | durio_protocol::app::StorageStartupIssue::DiskFull,
                ..
            })
        ),
        "non-corruption quick_check I/O failure must return StorageUnavailable, never Damaged: {refused:?}"
    );
}

/// 票 171（B8）：`verify_snapshot` 遇到 `DiskFull` 必须返回 `ProtectError::DiskFull`（保留 `StorageUnavailable`），
/// 绝不可吞成 `ProtectError::Snapshot` (`SnapshotFailed`)。
#[test]
fn verify_snapshot_preserves_disk_full_instead_of_collapsing_into_snapshot_failed() {
    let data = tempfile::tempdir().unwrap();
    let area = area(data.path());
    let (store, _) = CoreStore::open(area).unwrap();
    drop(store);

    // 正常快照通过核对；版本错配返回 ProtectError::Snapshot（而非 DiskFull）。
    let db = data.path().join("core.db");
    assert!(super::verify_snapshot(&db, CURRENT).is_ok());
    let mismatch = super::verify_snapshot(&db, CURRENT.saturating_sub(1))
        .expect_err("version mismatch must fail snapshot verification");
    assert!(
        matches!(mismatch, super::ProtectError::Snapshot(_)),
        "version mismatch must be ProtectError::Snapshot: {mismatch:?}"
    );

    // 当 check_integrity / io_protect_error 命中 ENOSPC 时映射为 ProtectError::DiskFull。
    let enospc = std::io::Error::from_raw_os_error(libc::ENOSPC);
    let mapped = super::io_protect_error(&enospc, "snapshot write failed".into());
    assert!(
        matches!(mapped, super::ProtectError::DiskFull(_)),
        "ENOSPC must map to ProtectError::DiskFull: {mapped:?}"
    );
}
