//! 暂停与控制请求的持久记录：受理与回执同一事务、两态回读、只记一次的边界、结束方式、每 Run 至多一个未结束的暂停、
//! 启动时结束、控制请求按序回读与写失败不留半截。

use durio_protocol::app::{RunControlKind, RunControlOutcome, RunDetail, RunPause, RunStatus};

use super::*;
use crate::store::events::Receipted;
use crate::store::runs::tests::{Fx, accept, fx};

const SCOPE: &str = "pauseRun";

fn receipt<'a>(key: &'a str, content: &'a str) -> CommandReceipt<'a> {
    CommandReceipt {
        scope: SCOPE,
        key,
        content_sha256: content,
    }
}

fn detail(fx: &Fx, run_id: &str) -> RunDetail {
    fx.store.run_detail(run_id).unwrap().unwrap()
}

fn begin(fx: &mut Fx, run_id: &str, key: &str) -> String {
    fx.store.begin_pause(run_id, &receipt(key, run_id)).unwrap()
}

fn outcomes(fx: &Fx, run_id: &str) -> Vec<(RunControlKind, Option<String>, RunControlOutcome)> {
    detail(fx, run_id)
        .controls
        .into_iter()
        .map(|c| (c.kind, c.pause_id, c.outcome))
        .collect()
}

#[test]
fn a_pause_reads_back_as_pausing_then_paused_and_is_gone_once_resumed() {
    let mut fx = fx();
    accept(&mut fx, "r1");

    let id = begin(&mut fx, "r1", "k1");
    let Some(RunPause::Pausing {
        pause_id,
        requested_at,
    }) = detail(&fx, "r1").run.pause.map(|p| *p)
    else {
        panic!("pausing: {:?}", detail(&fx, "r1").run.pause);
    };
    assert_eq!(pause_id, id);
    assert_eq!(fx.store.open_pause("r1").unwrap().as_deref(), Some(&*id));
    assert_eq!(
        fx.store.receipted(&receipt("k1", "r1")).unwrap(),
        Some(Receipted::Same(id.clone())),
        "the pause is the operation its idempotency key names"
    );

    fx.store.mark_paused(&id).unwrap();
    let Some(RunPause::Paused { paused_at, .. }) = detail(&fx, "r1").run.pause.map(|p| *p) else {
        panic!("paused");
    };
    assert!(paused_at >= requested_at);
    std::thread::sleep(std::time::Duration::from_millis(5));
    fx.store.mark_paused(&id).unwrap();
    assert!(
        matches!(detail(&fx, "r1").run.pause.as_deref(), Some(RunPause::Paused { paused_at: again, .. }) if *again == paused_at),
        "the boundary is recorded once"
    );
    assert_eq!(detail(&fx, "r1").run.status, RunStatus::Accepted);

    assert!(fx.store.resume_pause(&id).unwrap());
    assert_eq!(detail(&fx, "r1").run.pause, None);
    assert_eq!(fx.store.open_pause("r1").unwrap(), None);
    assert!(!fx.store.resume_pause(&id).unwrap(), "resumed only once");
    let record = fx.store.pause_record(&id).unwrap().unwrap();
    assert_eq!(record.run_id, "r1");
    assert_eq!(record.dispatch_epoch, 1);
    assert_eq!(record.paused_at, Some(paused_at));
    assert_eq!(record.lease_released_at, None);
    assert_eq!(record.lease_hold_reason, None);
    assert_eq!(record.end, Some(PauseEnd::Resumed));
    assert_eq!(
        outcomes(&fx, "r1"),
        [
            (
                RunControlKind::Pause,
                Some(id.clone()),
                RunControlOutcome::Applied
            ),
            (RunControlKind::Resume, Some(id), RunControlOutcome::Applied),
        ]
    );
    assert_eq!(fx.store.pause_record("missing").unwrap(), None);
}

#[test]
fn a_run_has_at_most_one_open_pause_and_its_end_closes_it() {
    let mut fx = fx();
    accept(&mut fx, "r1");
    accept(&mut fx, "r2");
    let first = begin(&mut fx, "r1", "k1");

    let second = fx.store.begin_pause("r1", &receipt("k2", "r1"));

    assert!(second.is_err(), "{second:?}");
    assert_eq!(fx.store.receipted(&receipt("k2", "r1")).unwrap(), None);
    assert_eq!(
        outcomes(&fx, "r1").len(),
        1,
        "nothing of the refused pause is kept"
    );
    let taken = fx.store.begin_pause("r2", &receipt("k1", "r2"));
    assert!(
        taken.is_err(),
        "a key already used names no other pause: {taken:?}"
    );
    assert_eq!(fx.store.open_pause("r2").unwrap(), None);
    let other = begin(&mut fx, "r2", "k3");
    assert_ne!(other, first, "another run pauses on its own");

    fx.store
        .finish_run("r1", &RunStatus::Completed, Some("done"))
        .unwrap();
    fx.store.end_open_pause("r1").unwrap();

    assert_eq!(detail(&fx, "r1").run.pause, None);
    assert_eq!(
        fx.store.pause_record(&first).unwrap().unwrap().end,
        Some(PauseEnd::RunEnded)
    );
    assert!(!fx.store.resume_pause(&first).unwrap());
    fx.store.mark_paused(&first).unwrap();
    assert_eq!(
        detail(&fx, "r1").run.pause,
        None,
        "an ended pause stays ended"
    );
    assert!(matches!(
        detail(&fx, "r2").run.pause.as_deref(),
        Some(RunPause::Pausing { .. })
    ));
    let again = begin(&mut fx, "r1", "k4");
    assert_ne!(again, first);
}

#[test]
fn pauses_left_by_the_last_run_of_the_host_end_when_it_starts_again() {
    let mut fx = fx();
    accept(&mut fx, "r1");
    let id = begin(&mut fx, "r1", "k1");
    fx.store.mark_paused(&id).unwrap();

    fx.store.end_pauses_left_by_last_run().unwrap();

    assert_eq!(detail(&fx, "r1").run.pause, None);
    assert_eq!(
        fx.store.pause_record(&id).unwrap().unwrap().end,
        Some(PauseEnd::HostRestarted)
    );
}

#[test]
fn every_control_request_is_kept_in_order_with_its_outcome() {
    let mut fx = fx();
    accept(&mut fx, "r1");
    let id = begin(&mut fx, "r1", "k1");
    let refused = RunControlOutcome::Refused {
        detail: "项目工具链与登记不一致".into(),
    };
    let rebuild = RunControlOutcome::NeedsRebuild {
        detail: "Run 已结束".into(),
    };

    for (kind, pause, outcome) in [
        (
            RunControlKind::Pause,
            Some(&*id),
            &RunControlOutcome::Repeated,
        ),
        (RunControlKind::Resume, Some(&*id), &refused),
        (RunControlKind::Pause, None, &rebuild),
    ] {
        fx.store.record_control("r1", kind, pause, outcome).unwrap();
    }

    let controls = detail(&fx, "r1").controls;
    assert_eq!(
        controls
            .iter()
            .map(|c| (c.kind, c.pause_id.clone(), c.outcome.clone()))
            .collect::<Vec<_>>(),
        [
            (
                RunControlKind::Pause,
                Some(id.clone()),
                RunControlOutcome::Applied
            ),
            (
                RunControlKind::Pause,
                Some(id.clone()),
                RunControlOutcome::Repeated
            ),
            (RunControlKind::Resume, Some(id), refused),
            (RunControlKind::Pause, None, rebuild),
        ]
    );
    assert!(
        controls
            .windows(2)
            .all(|w| w[0].requested_at <= w[1].requested_at)
    );
    assert!(
        detail(&fx, "r1").run.pause.is_some(),
        "a refused resume ends nothing"
    );
}

#[test]
fn a_pause_that_cannot_be_fully_written_leaves_nothing_behind() {
    let mut fx = fx();
    accept(&mut fx, "r1");
    fx.store.inject_failure_for_test(
        "CREATE TRIGGER no_controls BEFORE INSERT ON run_control
         BEGIN SELECT RAISE(ABORT, 'synthetic control write failure'); END;",
    );

    let failed = fx.store.begin_pause("r1", &receipt("k1", "r1"));

    assert!(failed.is_err());
    assert_eq!(fx.store.open_pause("r1").unwrap(), None);
    assert_eq!(fx.store.receipted(&receipt("k1", "r1")).unwrap(), None);
    assert_eq!(fx.store.row_count_for_test("run_pause"), 0);
}

#[test]
fn a_damaged_control_record_is_reported_rather_than_read_as_some_outcome() {
    let mut fx = fx();
    accept(&mut fx, "r1");
    fx.store
        .conn
        .execute(
            "INSERT INTO run_control (run_id, kind, requested_at, outcome)
             VALUES ('r1', 'resume', 1, '{\"kind\":\"approvedSomehow\"}')",
            [],
        )
        .unwrap();

    assert!(fx.store.run_detail("r1").is_err());
}

/// 票 59：停止请求与它所结束的暂停在同一事务里写入（结束方式 stopped）：两者不会出现「已请求停止、暂停仍未结束」
/// 的持久状态；停止请求写不进去时暂停也不结束。
#[test]
fn a_stop_request_ends_the_open_pause_in_the_same_transaction() {
    let mut fx = fx();
    accept(&mut fx, "r1");
    accept(&mut fx, "r2");
    fx.store.mark_run_running("r1").unwrap();
    fx.store.mark_run_running("r2").unwrap();
    begin(&mut fx, "r1", "k1");
    let kept = begin(&mut fx, "r2", "k2");

    assert!(fx.store.request_run_stop("r1", "用户请求停止").unwrap());
    fx.store.inject_failure_for_test(
        "CREATE TRIGGER fail_stop BEFORE UPDATE OF stop_requested_at ON run
         BEGIN SELECT RAISE(ABORT, 'injected stop record failure'); END",
    );
    let failed = fx.store.request_run_stop("r2", "用户请求停止");

    let stopped = detail(&fx, "r1").run;
    assert_eq!(stopped.pause, None, "a stopped run is no longer paused");
    assert!(stopped.stop_request.is_some());
    let end: String = fx
        .store
        .conn
        .query_row(
            "SELECT end_kind FROM run_pause WHERE run_id = 'r1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(end, "stopped");
    assert!(failed.is_err());
    let unstopped = detail(&fx, "r2").run;
    assert_eq!(unstopped.stop_request, None);
    assert!(
        matches!(unstopped.pause.as_deref(), Some(p) if format!("{p:?}").contains(&kept)),
        "nothing was written: the pause is still open"
    );
}

type PauseRow = (
    String,
    String,
    i64,
    Option<i64>,
    Option<i64>,
    Option<String>,
);
type ControlRow = (i64, String, String, Option<String>, i64, String);

fn pause_and_control_rows(fx: &Fx) -> (Vec<PauseRow>, Vec<ControlRow>) {
    let conn = &fx.store.conn;
    let pauses = conn
        .prepare("SELECT id, run_id, requested_at, paused_at, ended_at, end_kind FROM run_pause ORDER BY id")
        .unwrap()
        .query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))
        })
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    let controls = conn
        .prepare(
            "SELECT id, run_id, kind, pause_id, requested_at, outcome FROM run_control ORDER BY id",
        )
        .unwrap()
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
            ))
        })
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    (pauses, controls)
}

/// 上一版本（票 60 之后、票 59 之前）的库里已有的暂停与控制记录：升级重建 `run_pause`／`run_control` 时原样搬过去，
/// 控制记录仍引用暂停，每个 Run 至多一个未结束的暂停照旧生效；升级后停止可以以 stopped 结束旧库留下的暂停。
/// 上一版本的库由当前库撤掉票 59 的迁移得到：去掉它新增的列，并把两张表按票 58 的原结构重建；其后票 61 的
/// `tool_step` 表与票 67 的 `verification_plan`／`verification_check` 表与票 68 的 `verification_confirmation`／`verification_gap_acceptance`／`repair_grant` 表一并去掉，升级时重做。
#[test]
fn upgrading_keeps_pause_and_control_records_and_the_one_open_pause_per_run_rule() {
    let previous = crate::store::MIGRATIONS
        .iter()
        .position(|sql| sql.contains("-- 票 59："))
        .unwrap();
    let mut old = fx();
    accept(&mut old, "r1");
    accept(&mut old, "r2");
    old.store.mark_run_running("r1").unwrap();
    let resumed = begin(&mut old, "r1", "k1");
    old.store.mark_paused(&resumed).unwrap();
    assert!(old.store.resume_pause(&resumed).unwrap());
    let open = begin(&mut old, "r1", "k2");
    old.store.mark_paused(&open).unwrap();
    old.store
        .finish_run("r2", &RunStatus::Completed, Some("done"))
        .unwrap();
    let ended = begin(&mut old, "r2", "k3");
    old.store.end_open_pause("r2").unwrap();
    old.store
        .record_control(
            "r2",
            RunControlKind::Resume,
            Some(&ended),
            &RunControlOutcome::NeedsRebuild {
                detail: "Run 已结束".into(),
            },
        )
        .unwrap();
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
         CREATE TABLE run_pause_58 (
             id TEXT PRIMARY KEY,
             run_id TEXT NOT NULL REFERENCES run(id),
             requested_at INTEGER NOT NULL,
             paused_at INTEGER,
             ended_at INTEGER,
             end_kind TEXT CHECK (end_kind IN ('resumed', 'runEnded', 'hostRestarted')),
             CHECK ((ended_at IS NULL) = (end_kind IS NULL))
         ) STRICT;
         INSERT INTO run_pause_58 (id, run_id, requested_at, paused_at, ended_at, end_kind)
         SELECT id, run_id, requested_at, paused_at, ended_at, end_kind FROM run_pause;
         CREATE TABLE run_control_58 (
             id INTEGER PRIMARY KEY,
             run_id TEXT NOT NULL REFERENCES run(id),
             kind TEXT NOT NULL CHECK (kind IN ('pause', 'resume')),
             pause_id TEXT REFERENCES run_pause_58(id),
             requested_at INTEGER NOT NULL,
             outcome TEXT NOT NULL
         ) STRICT;
         INSERT INTO run_control_58 SELECT * FROM run_control;
         DROP TABLE run_control; DROP TABLE run_pause;
         ALTER TABLE run_pause_58 RENAME TO run_pause; ALTER TABLE run_control_58 RENAME TO run_control;
         CREATE UNIQUE INDEX run_pause_open ON run_pause (run_id) WHERE ended_at IS NULL;
         PRAGMA user_version = {previous};"
    ));
    let before = pause_and_control_rows(&old);
    assert_eq!((before.0.len(), before.1.len()), (3, 5));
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

    assert_eq!(pause_and_control_rows(&fx), before);
    let version: usize = fx
        .store
        .conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(version, crate::store::MIGRATIONS.len());
    let references: Vec<String> = fx
        .store
        .conn
        .prepare("SELECT \"table\" FROM pragma_foreign_key_list('run_control') ORDER BY \"table\"")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(references, ["run", "run_pause"]);
    assert!(
        fx.store.begin_pause("r1", &receipt("k4", "r1")).is_err(),
        "the run still has its open pause"
    );
    assert_eq!(
        pause_and_control_rows(&fx),
        before,
        "the refused pause left nothing"
    );
    assert!(fx.store.request_run_stop("r1", "用户请求停止").unwrap());
    assert_eq!(detail(&fx, "r1").run.pause, None);
    let end: String = fx
        .store
        .conn
        .query_row(
            "SELECT end_kind FROM run_pause WHERE id = ?1",
            [&open],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(end, "stopped");
    begin(&mut fx, "r1", "k5");
}

/// 票 172：非空 v58 核心库前向迁移到 v59：历史 `run_pause` 行完整可读（`lease_released_at`、`lease_hold_reason` 为 NULL，
/// `dispatch_epoch` 默认 1），外键检查零异常；升级后可记录带 `dispatch_epoch`、释放时刻与保留原因的新暂停。
#[test]
fn non_empty_v58_core_store_upgrades_cleanly_to_v59_preserving_pause_rows_and_foreign_keys() {
    let mut old = fx();
    accept(&mut old, "r1");
    accept(&mut old, "r2");
    old.store.mark_run_running("r1").unwrap();
    old.store.mark_run_running("r2").unwrap();
    let resumed_id = begin(&mut old, "r1", "k-v58-resumed");
    old.store.mark_paused(&resumed_id).unwrap();
    assert!(old.store.resume_pause(&resumed_id).unwrap());
    let open_id = begin(&mut old, "r2", "k-v58-open");
    old.store.mark_paused(&open_id).unwrap();

    // 撤去 v59 新增列并将 user_version 置为 58，构造真实非空 v58 库。
    old.store.revert_pause_boundary_columns_for_test();
    old.store
        .inject_failure_for_test("PRAGMA user_version = 58;");
    let Fx {
        _data: data,
        _project: project,
        store,
        blobs,
        workspace_id,
    } = old;
    drop((store, blobs));

    let area = std::sync::Arc::new(crate::data_area::AppDataArea::reacquire(data.path()).unwrap());
    let (mut reopened, startup) = CoreStore::open(area.clone()).unwrap();
    const { assert!(crate::store::SCHEMA_VERSION >= 59) };
    assert_eq!(
        reopened.schema_version_for_test(),
        crate::store::SCHEMA_VERSION
    );
    assert!(
        matches!(
            startup,
            durio_protocol::app::StoreStartup::Ready {
                schema: durio_protocol::app::SchemaChange::Upgraded { from: 58, to, .. },
                ..
            } if to == crate::store::SCHEMA_VERSION
        ),
        "expected v58->v59 upgrade: {startup:?}"
    );
    assert_eq!(
        reopened.foreign_key_violations_for_test(),
        Vec::<String>::new(),
        "PRAGMA foreign_key_check must return 0 violations after v58 -> v59 migration"
    );

    let r1_pause = reopened.pause_record(&resumed_id).unwrap().unwrap();
    assert_eq!(r1_pause.run_id, "r1");
    assert_eq!(r1_pause.dispatch_epoch, 1);
    assert_eq!(r1_pause.lease_released_at, None);
    assert_eq!(r1_pause.lease_hold_reason, None);
    assert_eq!(r1_pause.end, Some(PauseEnd::Resumed));

    let r2_pause = reopened.pause_record(&open_id).unwrap().unwrap();
    assert_eq!(r2_pause.run_id, "r2");
    assert_eq!(r2_pause.dispatch_epoch, 1);
    assert_eq!(r2_pause.lease_released_at, None);
    assert_eq!(r2_pause.lease_hold_reason, None);
    assert_eq!(r2_pause.end, None);

    // 验证升级后新列可正常写入与经 SUMMARY_SELECT 回读（不偏移 rowid 分页列）。
    let next_id = reopened
        .begin_pause_with_epoch("r1", 3, &receipt("k-v59-next", "r1"))
        .unwrap();
    reopened
        .mark_paused_with_lease(&next_id, None, Some("存在活跃开发服务器"))
        .unwrap();
    let rec = reopened.pause_record(&next_id).unwrap().unwrap();
    assert_eq!(rec.dispatch_epoch, 3);
    assert_eq!(rec.lease_released_at, None);
    assert_eq!(rec.lease_hold_reason.as_deref(), Some("存在活跃开发服务器"));
    let summary = reopened.run_detail("r1").unwrap().unwrap().run;
    assert!(
        matches!(
            summary.pause.as_deref(),
            Some(RunPause::Paused {
                pause_id,
                lease_released_at: None,
                lease_hold_reason: Some(reason),
                resuming: false,
                ..
            }) if pause_id == &next_id && reason == "存在活跃开发服务器"
        ),
        "{:?}",
        summary.pause
    );
    let page = reopened.run_page(&workspace_id, None).unwrap();
    assert_eq!(
        page.runs.len(),
        2,
        "SUMMARY_SELECT pagination rowid stays intact"
    );
    drop((reopened, project));
}
