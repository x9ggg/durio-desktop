//! 维护作业在临时数据区与真实核心库上的行为（接缝 ①）。

use std::sync::{Arc, Mutex};

use super::*;

const HOUR_MS: i64 = 3_600_000;

struct Fx {
    _data: tempfile::TempDir,
    area: Arc<AppDataArea>,
    store: Arc<Mutex<CoreStore>>,
    blobs: Arc<BlobStore>,
}

fn fx() -> Fx {
    let data = tempfile::tempdir().unwrap();
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let (store, _) = CoreStore::open(area.clone()).unwrap();
    Fx {
        _data: data,
        blobs: Arc::new(BlobStore::new(area.clone())),
        store: Arc::new(Mutex::new(store)),
        area,
    }
}

impl Fx {
    /// 时钟停在 `at` 的维护作业。
    fn job_at(&self, at: i64) -> Maintenance {
        Maintenance::new(
            self.store.clone(),
            self.blobs.clone(),
            self.area.clone(),
            Arc::new(move || at),
        )
    }

    fn kept(&self, id: &str) -> bool {
        self.blobs.get(id).is_ok()
    }
}

/// 现有的每一列 Blob 引用（含检查点条目）。新增引用列时，这份清单与核心库对不上，本测试失败。
const REFERENCE_COLUMNS: &[(&str, &str)] = &[
    ("attempt", "request_blob"),
    ("attempt", "response_blob"),
    ("checkpoint_entry", "content_blob"),
    ("git_panel_operation", "result_blob"),
    ("replace_checkpoint_entry", "before_blob"),
    ("tool_call", "output_blob"),
    ("tool_step", "output_blob"),
    ("turn", "prompt_blob"),
    ("turn_context", "snapshot_blob"),
    ("verification_check", "inputs_blob"),
    ("verification_confirmation", "inputs_blob"),
];

#[test]
fn every_kind_of_reference_holds_a_blob_past_the_grace_period() {
    for (table, column) in REFERENCE_COLUMNS {
        let fx = fx();
        let now = crate::shared::now_millis();
        let held = fx
            .blobs
            .put(format!("{table}.{column}").as_bytes(), "text/plain")
            .unwrap();
        let loose = fx
            .blobs
            .put(b"nobody refers to this", "text/plain")
            .unwrap();
        {
            let store = fx.store.lock().unwrap();
            store.reference_blob_for_test(table, column, held.id(), now);
        }

        fx.job_at(now + 25 * HOUR_MS).run_once();

        assert!(fx.kept(held.id()), "{table}.{column} did not hold its blob");
        assert_eq!(
            fx.store.lock().unwrap().row_count_for_test("blob"),
            1,
            "{table}.{column}"
        );
        assert!(
            !fx.kept(loose.id()),
            "the unreferenced control blob was not collected"
        );
        let run = fx.runs().pop().unwrap();
        assert_eq!(
            run["blobs"]["failed"],
            serde_json::json!([]),
            "{table}.{column}: {run}"
        );
    }
    let fx = fx();
    let found = fx.store.lock().unwrap().blob_reference_columns().unwrap();
    let known: Vec<_> = REFERENCE_COLUMNS
        .iter()
        .map(|(t, c)| (t.to_string(), c.to_string()))
        .collect();
    assert_eq!(
        found, known,
        "a blob reference column was added or removed; cover it above"
    );
}

impl Fx {
    /// 宿主日志里的维护记录。
    fn runs(&self) -> Vec<serde_json::Value> {
        maintenance_records(&self.area)
    }

    fn unreference(&self, sql: &str) {
        self.store.lock().unwrap().inject_failure_for_test(sql);
    }
}

fn maintenance_records(area: &AppDataArea) -> Vec<serde_json::Value> {
    std::fs::read_to_string(area.logs().host.path())
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .filter(|record| record["event"] == "maintenance")
        .collect()
}

/// 把文件的修改时间拨回 `ms` 毫秒前。
fn age(path: &std::path::Path, ms: u64) {
    let file = std::fs::File::open(path).unwrap();
    let at = std::time::SystemTime::now() - std::time::Duration::from_millis(ms);
    file.set_modified(at).unwrap();
}

#[test]
fn a_shared_blob_stays_until_its_last_reference_is_gone() {
    let fx = fx();
    let now = crate::shared::now_millis();
    let shared = fx
        .blobs
        .put(b"one prompt, two records", "text/plain")
        .unwrap();
    {
        let store = fx.store.lock().unwrap();
        store.reference_blob_for_test("turn", "prompt_blob", shared.id(), now);
        store.reference_blob_for_test("checkpoint_entry", "content_blob", shared.id(), now);
    }
    let later = now + 25 * HOUR_MS;

    fx.unreference("DELETE FROM turn");
    fx.job_at(later).run_once();
    assert!(
        fx.kept(shared.id()),
        "one reference still holds the shared blob"
    );
    let first = fx.runs().pop().unwrap();
    assert_eq!(first["blobs"]["referenced"], 1, "{first}");
    assert_eq!(first["blobs"]["failed"], serde_json::json!([]), "{first}");

    fx.unreference("DELETE FROM checkpoint_entry");
    fx.job_at(later).run_once();
    assert!(
        !fx.kept(shared.id()),
        "the blob is collected once nothing refers to it"
    );
    assert_eq!(fx.store.lock().unwrap().row_count_for_test("blob"), 0);
    let last = fx.runs().pop().unwrap();
    assert_eq!(last["blobs"]["removed"], 1, "{last}");
    assert_eq!(last["blobs"]["complete"], true, "{last}");
}

#[test]
fn an_orphan_is_deleted_only_after_the_grace_period() {
    let fx = fx();
    let now = crate::shared::now_millis();
    let orphan = fx
        .blobs
        .put(b"written, never referenced", "text/plain")
        .unwrap();

    fx.job_at(now + 23 * HOUR_MS).run_once();
    assert!(
        fx.kept(orphan.id()),
        "an orphan inside the grace period may be an in-flight write"
    );

    fx.job_at(now + 25 * HOUR_MS).run_once();
    assert!(
        !fx.kept(orphan.id()),
        "an orphan past the grace period is deleted"
    );
}

/// 已经过了宽限期的孤儿又被同内容写入一次（引用即将提交）：写入续期，回收不删。
#[test]
fn writing_the_same_content_again_restarts_the_grace_period() {
    let fx = fx();
    let orphan = fx
        .blobs
        .put(b"about to be referenced", "text/plain")
        .unwrap();
    age(&fx.blobs.path_for_test(orphan.id()), 25 * HOUR_MS as u64);

    fx.blobs
        .put(b"about to be referenced", "text/plain")
        .unwrap();
    fx.job_at(crate::shared::now_millis()).run_once();

    assert!(fx.kept(orphan.id()));
}

/// 时钟每读一次走 2 分钟：5 分钟的时间片里处理两份后让出。下次从断点继续，删除前按此刻的引用重新核对；
/// 走完一轮之后再运行没有额外效果。
#[test]
fn a_run_yields_when_its_slice_is_used_and_the_next_resumes_and_rechecks() {
    let fx = fx();
    let start = crate::shared::now_millis() + 25 * HOUR_MS;
    let mut ids: Vec<String> = (0..5)
        .map(|n| {
            fx.blobs
                .put(format!("orphan {n}").as_bytes(), "text/plain")
                .unwrap()
                .id()
                .to_owned()
        })
        .collect();
    ids.sort();
    let ticks = Arc::new(std::sync::atomic::AtomicI64::new(0));
    let clock = ticks.clone();
    let mut job = Maintenance::new(
        fx.store.clone(),
        fx.blobs.clone(),
        fx.area.clone(),
        Arc::new(move || {
            start + clock.fetch_add(1, std::sync::atomic::Ordering::SeqCst) * 2 * 60_000
        }),
    );

    job.run_once();
    let first = fx.runs().pop().unwrap();
    assert_eq!(first["blobs"]["complete"], false, "{first}");
    assert_eq!(first["blobs"]["removed"], 2, "{first}");
    assert_eq!(first["blobs"]["to"], ids[1].as_str(), "{first}");
    assert!(!fx.kept(&ids[0]) && !fx.kept(&ids[1]) && fx.kept(&ids[2]));

    // 上一次扫描时它没有引用；轮到它之前被引用了。
    fx.store
        .lock()
        .unwrap()
        .reference_blob_for_test("tool_step", "output_blob", &ids[3], start);
    while !fx.runs().last().unwrap()["blobs"]["complete"]
        .as_bool()
        .unwrap()
    {
        job.run_once();
    }
    let runs = fx.runs();
    assert_eq!(
        runs[1]["blobs"]["from"],
        ids[1].as_str(),
        "resumes from the break: {}",
        runs[1]
    );
    assert!(
        fx.kept(&ids[3]),
        "eligibility is checked again right before deleting"
    );
    assert!(!fx.kept(&ids[2]) && !fx.kept(&ids[4]));

    job.run_once();
    let again = fx.runs().pop().unwrap();
    assert_eq!(again["blobs"]["complete"], true, "{again}");
    assert_eq!(again["blobs"]["removed"], 0, "{again}");
    assert!(fx.kept(&ids[3]));
}

/// 启动时运行一次，之后每 6 小时一次。
#[tokio::test(start_paused = true)]
async fn the_job_runs_at_start_and_then_every_six_hours() {
    let fx = fx();
    let origin = tokio::time::Instant::now();
    let base = crate::shared::now_millis();
    let job = Maintenance::new(
        fx.store.clone(),
        fx.blobs.clone(),
        fx.area.clone(),
        Arc::new(move || base + origin.elapsed().as_millis() as i64),
    );

    let running = job.start();
    // 模拟时间最多等 13 小时：足够跑三次，没跑够就失败，不无限等。
    for _ in 0..13 * 60 {
        if fx.runs().len() >= 3 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_secs(60)).await;
    }
    running.abort();
    assert!(
        fx.runs().len() >= 3,
        "the job ran {} times in 13 hours",
        fx.runs().len()
    );

    let at: Vec<i64> = fx
        .runs()
        .iter()
        .map(|r| r["at"].as_i64().unwrap() - base)
        .collect();
    assert!(at[0] < 60_000, "the first run is at start: {at:?}");
    assert_eq!(at[1] - at[0], 6 * HOUR_MS, "{at:?}");
    assert_eq!(at[2] - at[1], 6 * HOUR_MS, "{at:?}");
}
