//! 接缝 ①：临时数据区与真实核心库、Blob 库上直接调用导出（票 131）。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use durio_protocol::app::{
    AttemptState, AttemptUsage, ModelSettings, PriceRule, ProviderBinding, ReportedUsage,
    RunSelection,
};
use serde_json::{Value, json};

use super::{
    Application, BEFORE_SCAN, ExportRequest, clear_staging, copy_published, export, publish_with,
};
use crate::blob_store::BlobStore;
use crate::data_area::AppDataArea;
use crate::redact::Redactor;
use crate::store::{AttemptEnd, CoreStore, NewRun};

struct Fx {
    _data: tempfile::TempDir,
    _project: tempfile::TempDir,
    area: Arc<AppDataArea>,
    store: CoreStore,
    blobs: BlobStore,
    workspace_id: String,
    service_id: i64,
    out: tempfile::TempDir,
}

const PROTOCOL: &str = "openai-responses";

fn fx() -> Fx {
    let data = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let mut store = CoreStore::open(area.clone()).unwrap().0;
    let workspace_id = store
        .register_workspace(project.path().to_str().unwrap())
        .unwrap()
        .id;
    let service_id = store
        .save_model_settings(&ModelSettings {
            label: "svc".into(),
            base_url: "http://127.0.0.1:1/v1".into(),
            model_id: "m".into(),
            credential_name: "c".into(),
        })
        .unwrap()
        .service_id;
    // 每百万 token：输入 2、缓存输入 0.5、输出 8 美元。
    store
        .append_price_rule(&PriceRule {
            service_id: Some(service_id),
            model_service: "svc".into(),
            model_id: "m".into(),
            protocol: PROTOCOL.into(),
            version: 0,
            currency: "USD".into(),
            input_per_mtok: "2".into(),
            cached_input_per_mtok: "0.5".into(),
            output_per_mtok: "8".into(),
            effective_at: 0,
            note: String::new(),
            saved_at: 0,
            price_book_revision: None,
        })
        .unwrap();
    Fx {
        _data: data,
        _project: project,
        area: area.clone(),
        store,
        blobs: BlobStore::new(area),
        workspace_id,
        service_id,
        out: tempfile::tempdir().unwrap(),
    }
}

fn accept(fx: &mut Fx, run_id: &str, input: &str) {
    let binding = ProviderBinding {
        service_id: Some(fx.service_id),
        agent_provider: "pi-sdk".into(),
        sdk_package: "pkg".into(),
        sdk_version: "1.4.0".into(),
        adapter_version: "0.1.0".into(),
        model_service: "svc".into(),
        model_id: "m".into(),
        protocol: PROTOCOL.into(),
        upstream_base_url: "http://127.0.0.1:1/v1".into(),
        relay_endpoint: format!("http://127.0.0.1:2/runs/{run_id}/v1"),
        credential_source: Some("钥匙串 c".into()),
        model_source: None,
        parameters: None,
    };
    let workspace_id = fx.workspace_id.clone();
    fx.store
        .accept_run(NewRun {
            run_id,
            workspace_id: &workspace_id,
            input,
            binding: &binding,
        })
        .unwrap();
}

fn reported(source: &str, counts: [Option<i64>; 5]) -> ReportedUsage {
    let [
        input_tokens,
        cached_input_tokens,
        output_tokens,
        reasoning_tokens,
        total_tokens,
    ] = counts;
    ReportedUsage {
        raw: format!("{{\"source\":\"{source}\"}}"),
        source: source.into(),
        input_tokens,
        cached_input_tokens,
        output_tokens,
        reasoning_tokens,
        total_tokens,
    }
}

/// 结束一次已发送的 Attempt，返回响应 Blob 标识。
fn finish(
    fx: &mut Fx,
    attempt_id: &str,
    state: AttemptState,
    usage: &AttemptUsage,
    response: &[u8],
) -> String {
    fx.store.mark_attempt_sent(attempt_id, "v1").unwrap();
    let response = fx.blobs.put(response, "application/json").unwrap();
    fx.store
        .finish_attempt(
            attempt_id,
            &AttemptEnd {
                state,
                http_status: Some(if state == AttemptState::Completed {
                    200
                } else {
                    500
                }),
                usage,
                error: (state != AttemptState::Completed).then_some("upstream 500"),
                response: Some(&response),
                proposed_calls: &[],
            },
        )
        .unwrap();
    response.id().to_owned()
}

/// run-a：一次模型调用，第 1 次 Attempt 失败（没有 usage），重试成功（最终报告与累计快照），两次请求原文相同；
/// run-b：一次成功但服务商没有返回 usage；run-c 不在选择里。
struct Recorded {
    a: [String; 2],
    b: String,
    request: String,
    failed_response: String,
    completed_response: String,
}

const REQUEST: &[u8] = br#"{"input":"explain the parser"}"#;

fn recorded(fx: &mut Fx) -> Recorded {
    accept(fx, "run-a", "explain the parser");
    let request = fx.blobs.put(REQUEST, "application/json").unwrap();
    let first = fx
        .store
        .begin_attempt("run-a", "POST", "/responses", &request, &[])
        .unwrap();
    let failed_response = finish(
        fx,
        &first.attempt_id,
        AttemptState::HttpError,
        &AttemptUsage::default(),
        br#"{"error":"busy"}"#,
    );
    let retry = fx
        .store
        .retry_attempt(&first.model_request_id, "/responses", &request)
        .unwrap();
    let usage = AttemptUsage {
        final_report: Some(reported(
            "response.completed",
            [Some(1000), Some(200), Some(50), Some(0), None],
        )),
        snapshot: Some(reported(
            "response.in_progress",
            [Some(1000), None, Some(20), None, None],
        )),
        late: None,
    };
    let completed_response = finish(
        fx,
        &retry.attempt_id,
        AttemptState::Completed,
        &usage,
        b"event: response.completed",
    );
    accept(fx, "run-b", "second question");
    let request_b = fx
        .blobs
        .put(br#"{"input":"second question"}"#, "application/json")
        .unwrap();
    let b = fx
        .store
        .begin_attempt("run-b", "POST", "/responses", &request_b, &[])
        .unwrap();
    finish(
        fx,
        &b.attempt_id,
        AttemptState::Completed,
        &AttemptUsage::default(),
        b"event: done",
    );
    accept(fx, "run-c", "not picked");
    Recorded {
        a: [first.attempt_id, retry.attempt_id],
        b: b.attempt_id,
        request: request.id().to_owned(),
        failed_response,
        completed_response,
    }
}

fn picked(ids: &[&str]) -> RunSelection {
    RunSelection::Runs {
        run_ids: ids.iter().map(|id| id.to_string()).collect(),
    }
}

fn app() -> Application {
    Application {
        identifier: "dev.durio.test".into(),
        version: "0.9.1".into(),
    }
}

fn run_export(
    fx: &Fx,
    selection: &RunSelection,
    redactor: &Redactor,
) -> Result<durio_protocol::app::TraceExport, String> {
    let snapshot = fx.store.trace_snapshot().unwrap();
    export(
        &snapshot,
        &fx.blobs,
        redactor,
        ExportRequest {
            area: &fx.area,
            scanned: "测试：合成凭证",
            scope: crate::store::RunScope::Workspace(&fx.workspace_id),
            selection,
            destination: fx.out.path(),
            application: &app(),
        },
    )
}

fn entries(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect()
}

fn jsonl(dir: &Path, file: &str) -> Vec<Value> {
    std::fs::read_to_string(dir.join(file))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn field<'a>(records: &'a [Value], key: &str) -> Vec<&'a Value> {
    records.iter().map(|r| &r[key]).collect()
}

fn manifest(dir: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(dir.join("manifest.json")).unwrap()).unwrap()
}

/// 目录下全部文件的内容拼接。
fn every_byte(dir: &Path) -> Vec<u8> {
    let mut all = Vec::new();
    for path in entries(dir) {
        if path.is_dir() {
            all.extend(every_byte(&path));
        } else {
            all.extend(std::fs::read(&path).unwrap());
        }
    }
    all
}

fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|w| w == needle.as_bytes())
}

#[test]
fn exporting_picked_runs_makes_one_directory_whose_records_and_attachments_match_the_store() {
    let mut fx = fx();
    let rec = recorded(&mut fx);

    let done = run_export(&fx, &picked(&["run-a", "run-b"]), &Redactor::default()).unwrap();

    let [dir] = entries(fx.out.path())
        .try_into()
        .expect("one export directory");
    assert_eq!(Path::new(&done.directory), dir);
    assert!(
        dir.file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("durio-trace-export-")
    );
    assert_eq!((done.runs, done.gaps), (2, 0));
    let m = manifest(&dir);
    assert_eq!(m["formatVersion"], 1);
    assert_eq!(
        m["application"],
        json!({ "identifier": "dev.durio.test", "version": "0.9.1" })
    );
    assert_eq!(m["scope"]["workspaceId"], fx.workspace_id);
    assert_eq!(
        m["scope"]["selection"],
        json!({ "kind": "runs", "runIds": ["run-a", "run-b"] })
    );
    assert_eq!(m["scope"]["runs"], json!(["run-b", "run-a"]));
    assert!(m["exportedAt"].as_i64().unwrap() > 0);
    assert!(m["redaction"].as_str().unwrap().contains("已知凭证"), "{m}");
    assert_eq!(m["gaps"], json!([]));
    assert_eq!(m["contentCleared"], json!([]));

    let runs = jsonl(&dir, "runs.jsonl");
    assert_eq!(field(&runs, "id"), [&json!("run-a"), &json!("run-b")]);
    assert_eq!(runs[0]["model_id"], "m");
    let turns = jsonl(&dir, "turns.jsonl");
    assert_eq!(
        field(&turns, "input"),
        [&json!("explain the parser"), &json!("second question")]
    );
    assert_eq!(
        runs[0]["turn_id"], turns[0]["id"],
        "references between entities are kept"
    );
    assert_eq!(jsonl(&dir, "tasks.jsonl").len(), 2);
    assert_eq!(jsonl(&dir, "sessions.jsonl").len(), 2);
    assert_eq!(jsonl(&dir, "model_requests.jsonl").len(), 2);
    let attempts = jsonl(&dir, "attempts.jsonl");
    assert_eq!(
        field(&attempts, "id"),
        [&json!(rec.a[0]), &json!(rec.a[1]), &json!(rec.b)]
    );
    assert_eq!(attempts[1]["input_tokens"], 1000);
    assert_eq!(
        attempts[1]["total_tokens"],
        Value::Null,
        "an unreported count is not 0"
    );
    assert_eq!(jsonl(&dir, "price_rules.jsonl").len(), 1);

    let mapping = jsonl(&dir, "attachments.jsonl");
    let shared: Vec<&Value> = mapping
        .iter()
        .filter(|m| m["blob"] == rec.request.as_str())
        .collect();
    let [shared] = shared.as_slice() else {
        panic!("the shared request is saved once: {mapping:?}");
    };
    assert_eq!(shared["file"], format!("attachments/{}", rec.request));
    assert_eq!(shared["mediaType"], "application/json");
    assert_eq!(
        shared["referencedBy"],
        json!([
            { "entity": "attempts", "key": { "id": rec.a[0] }, "field": "request_blob" },
            { "entity": "attempts", "key": { "id": rec.a[1] }, "field": "request_blob" },
        ])
    );
    assert_eq!(
        std::fs::read(dir.join("attachments").join(&rec.request)).unwrap(),
        REQUEST
    );
    let named: BTreeSet<String> = entries(&dir.join("attachments"))
        .iter()
        .map(|p| p.file_name().unwrap().to_str().unwrap().to_owned())
        .collect();
    let mapped: BTreeSet<String> = field(&mapping, "blob")
        .iter()
        .map(|b| b.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        named, mapped,
        "every attachment is mapped and every mapping has its file"
    );
    assert!(mapped.contains(&rec.failed_response) && mapped.contains(&rec.completed_response));
    assert!(
        !contains(&every_byte(&dir), "not picked"),
        "run-c is not exported"
    );
}

#[test]
fn usage_csv_has_a_row_per_measurement_and_subtotals_by_run_and_currency_with_gaps_left_empty() {
    let mut fx = fx();
    let rec = recorded(&mut fx);

    let done = run_export(&fx, &picked(&["run-a", "run-b"]), &Redactor::default()).unwrap();

    let csv = std::fs::read_to_string(Path::new(&done.directory).join("usage.csv")).unwrap();
    let q = |run: &str| {
        let requests = jsonl(Path::new(&done.directory), "model_requests.jsonl");
        requests.iter().find(|r| r["run_id"] == run).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let (qa, qb) = (q("run-a"), q("run-b"));
    let expected = [
        "row,run_id,model_request_id,request_seq,attempt_id,attempt_no,attempt_state,measurement,source,input_tokens,cached_input_tokens,output_tokens,reasoning_tokens,total_tokens,value_note,currency,reference_cost,price_rule_version,cost_note,coverage".to_owned(),
        format!("attempt,run-a,{qa},1,{},1,httpError,none,,,,,,,未上报（服务商没有返回 usage）,,,,无法计价：最终 usage 未知（不计为 0）,", rec.a[0]),
        format!("attempt,run-a,{qa},1,{},2,completed,final,response.completed,1000,200,50,0,,reasoning_tokens 真实为 0；total_tokens 未上报,USD,0.0021,1,估算（参考费用，非实际扣款）,", rec.a[1]),
        format!("attempt,run-a,{qa},1,{},2,completed,snapshot,response.in_progress,1000,,20,,,累计快照的部分值，不计入小计；cached_input_tokens 未上报；reasoning_tokens 未上报；total_tokens 未上报,,,,不计价,", rec.a[1]),
        "run,run-a,,,,,,final,,1000,200,50,0,,input_tokens 已知小计，另有 1 次 Attempt 未上报；cached_input_tokens 已知小计，另有 1 次 Attempt 未上报；output_tokens 已知小计，另有 1 次 Attempt 未上报；reasoning_tokens 已知小计，另有 1 次 Attempt 未上报；total_tokens 未上报,USD,0.0021,,估算（参考费用，非实际扣款）；另有 1 次 Attempt 无法计价（不计为 0）,2 次 Attempt 中 1 次有最终 usage 报告".to_owned(),
        format!("attempt,run-b,{qb},1,{},1,completed,none,,,,,,,未上报（服务商没有返回 usage）,,,,无法计价：最终 usage 未知（不计为 0）,", rec.b),
        "run,run-b,,,,,,final,,,,,,,input_tokens 未上报；cached_input_tokens 未上报；output_tokens 未上报；reasoning_tokens 未上报；total_tokens 未上报,,,,无法计价：1 次 Attempt 均无法计价（不计为 0）,1 次 Attempt 中 0 次有最终 usage 报告".to_owned(),
        "currency,,,,,,,,,,,,,,,USD,0.0021,,估算（参考费用，非实际扣款）；另有 2 次 Attempt 无法计价（不计为 0）,3 次 Attempt 中 1 次计价".to_owned(),
    ];
    assert_eq!(csv.lines().collect::<Vec<_>>(), expected);
}

#[test]
fn the_export_reads_one_snapshot_and_misses_what_is_written_after_it_began() {
    let mut fx = fx();
    recorded(&mut fx);
    let snapshot = fx.store.trace_snapshot().unwrap();
    accept(&mut fx, "run-late", "after the snapshot");
    let late = fx.blobs.put(b"{}", "application/json").unwrap();
    fx.store
        .begin_attempt("run-a", "POST", "/responses", &late, &[])
        .unwrap();

    let done = export(
        &snapshot,
        &fx.blobs,
        &Redactor::default(),
        ExportRequest {
            area: &fx.area,
            scanned: "测试：合成凭证",
            scope: crate::store::RunScope::Workspace(&fx.workspace_id),
            selection: &RunSelection::Before { before: i64::MAX },
            destination: fx.out.path(),
            application: &app(),
        },
    )
    .unwrap();

    let dir = Path::new(&done.directory);
    assert_eq!(done.runs, 3);
    assert_eq!(
        field(&jsonl(dir, "runs.jsonl"), "id"),
        [&json!("run-a"), &json!("run-b"), &json!("run-c")]
    );
    assert_eq!(
        jsonl(dir, "model_requests.jsonl").len(),
        2,
        "the request begun later is not included"
    );
}

#[test]
fn a_missing_or_corrupt_attachment_is_listed_as_a_gap_and_not_exported_as_complete() {
    let mut fx = fx();
    let rec = recorded(&mut fx);
    std::fs::remove_file(fx.blobs.path_for_test(&rec.failed_response)).unwrap();
    std::fs::write(fx.blobs.path_for_test(&rec.completed_response), b"tampered").unwrap();

    let done = run_export(&fx, &picked(&["run-a"]), &Redactor::default()).unwrap();

    let dir = Path::new(&done.directory);
    assert_eq!(done.gaps, 2);
    assert_eq!(
        manifest(dir)["gaps"],
        json!([
            { "kind": "attachment", "blob": rec.failed_response, "reason": "内容缺失" },
            { "kind": "attachment", "blob": rec.completed_response, "reason": "内容损坏" },
        ])
    );
    let mapping = jsonl(dir, "attachments.jsonl");
    let missing = mapping
        .iter()
        .find(|m| m["blob"] == rec.failed_response.as_str())
        .unwrap();
    assert_eq!(
        (&missing["file"], &missing["gap"]),
        (&Value::Null, &json!("内容缺失"))
    );
    assert!(!dir.join("attachments").join(&rec.failed_response).exists());
    assert!(
        !dir.join("attachments")
            .join(&rec.completed_response)
            .exists()
    );
    assert!(dir.join("attachments").join(&rec.request).exists());
}

#[test]
fn a_run_whose_content_was_cleared_exports_only_its_skeleton_marked_as_cleared() {
    let mut fx = fx();
    let rec = recorded(&mut fx);

    // 票 129：run-a 结束后经真实的内容清理标记它。
    fx.store
        .finish_run("run-a", &durio_protocol::app::RunStatus::Completed, None)
        .unwrap();
    let empty = fx.blobs.put(b"", "application/octet-stream").unwrap();
    let cleaned = fx
        .store
        .clean_run_content(
            &["run-a".to_string()],
            &empty,
            9,
            crate::store::Cleaning::Clean { whole: true },
            |_| Ok(()),
        )
        .unwrap();
    assert_eq!(cleaned.cleared, vec!["run-a".to_string()]);
    let done = run_export(&fx, &picked(&["run-a", "run-b"]), &Redactor::default()).unwrap();

    let dir = Path::new(&done.directory);
    assert_eq!(manifest(dir)["contentCleared"], json!(["run-a"]));
    let runs = jsonl(dir, "runs.jsonl");
    assert_eq!(runs[0]["contentCleared"], true);
    assert_eq!(runs[0]["model_id"], "m", "the skeleton keeps the binding");
    assert_eq!(runs[1].get("contentCleared"), None);
    let turns = jsonl(dir, "turns.jsonl");
    assert_eq!(
        (&turns[0]["input"], &turns[0]["contentCleared"]),
        (&Value::Null, &json!(true))
    );
    assert_eq!(turns[1]["input"], "second question");
    let attempts = jsonl(dir, "attempts.jsonl");
    assert_eq!(attempts[1]["request_blob"], Value::Null);
    assert_eq!(attempts[1]["response_blob"], Value::Null);
    assert_eq!(
        attempts[1]["input_tokens"], 1000,
        "usage stays in the skeleton"
    );
    let mapping = jsonl(dir, "attachments.jsonl");
    let mapped: Vec<&Value> = field(&mapping, "blob");
    for blob in [&rec.request, &rec.failed_response, &rec.completed_response] {
        assert!(
            !mapped.contains(&&json!(blob)),
            "{blob} is not fetched again"
        );
        assert!(!dir.join("attachments").join(blob).exists());
    }
    let all = every_byte(dir);
    assert!(
        !contains(&all, "explain the parser"),
        "no fragment of the cleared prompt"
    );
    let csv = std::fs::read_to_string(dir.join("usage.csv")).unwrap();
    assert!(
        csv.contains(&format!(
            "{},2,completed,final,response.completed,1000,200,50,0",
            rec.a[1]
        )),
        "{csv}"
    );
}

/// 票 130：彻底清除写下的历史缺口行出现在导出的缺口清单里，只有范围与时间。
/// 已定 T5（票 130／131）：manifest 的历史缺口按所选范围。逐个勾选现存 Run 时不列；按日期导出时，用受理时间对照
/// 截止点：完整落入的照列，完全在外的不列，跨界的只写一句「所选日期范围内有 Run 已彻底清除，历史不完整」，不附 Task
/// 或截止点之后的受理时间。
#[test]
fn an_erasure_s_history_gaps_are_listed_as_far_as_the_selection_reaches() {
    let mut fx = fx();
    for (run, at) in [
        ("run-e", 50),
        ("run-a", 100),
        ("run-b", 200),
        ("run-c", 300),
        ("run-d", 400),
    ] {
        accept(&mut fx, run, "SYNTHETIC_ASK");
        fx.store
            .finish_run(run, &durio_protocol::app::RunStatus::Completed, None)
            .unwrap();
        fx.store.inject_failure_for_test(&format!(
            "UPDATE run SET accepted_at = {at} WHERE id = '{run}';
             UPDATE turn SET accepted_at = {at} WHERE id = (SELECT turn_id FROM run WHERE id = '{run}');"
        ));
    }
    let task_of = |fx: &Fx, run: &str| fx.store.run_detail(run).unwrap().unwrap().run.task_id;
    let task_a = task_of(&fx, "run-a");
    for erased in [&["run-a"][..], &["run-c", "run-d"]] {
        fx.store
            .erase_runs(
                &erased.iter().map(|r| r.to_string()).collect::<Vec<_>>(),
                &std::collections::HashMap::new(),
                9,
                crate::store::Erasing::Erase { whole: true },
                |_| Ok(()),
            )
            .unwrap();
    }
    let history = |selection: &RunSelection| -> Vec<Value> {
        let done = run_export(&fx, selection, &Redactor::default()).unwrap();
        let listed = manifest(Path::new(&done.directory))["gaps"].clone();
        assert_eq!(done.gaps, listed.as_array().unwrap().len());
        listed
            .as_array()
            .unwrap()
            .iter()
            .filter(|g| g["kind"] == "historyGap")
            .cloned()
            .collect()
    };
    let whole_a = json!({
        "kind": "historyGap",
        "workspaceId": fx.workspace_id,
        "taskIds": [task_a],
        "from": 100,
        "to": 100,
        "erasedAt": 9,
    });
    let straddling = json!({
        "kind": "historyGap",
        "detail": "所选日期范围内有 Run 已彻底清除，历史不完整",
    });

    assert_eq!(
        history(&picked(&["run-b"])),
        Vec::<Value>::new(),
        "a pick of existing runs"
    );
    assert_eq!(
        history(&RunSelection::Before { before: 350 }),
        [whole_a.clone(), straddling],
        "the first gap falls inside, the second straddles the cut"
    );
    assert_eq!(history(&RunSelection::Before { before: 150 }), [whole_a]);
    assert_eq!(
        history(&RunSelection::Before { before: 99 }),
        Vec::<Value>::new()
    );
}

#[test]
fn a_known_credential_in_the_export_fails_it_and_leaves_no_directory_behind() {
    let mut fx = fx();
    recorded(&mut fx);
    accept(&mut fx, "run-key", "my key is sk-live-0123456789");
    let redactor = Redactor::new(["sk-live-0123456789".to_owned()]);

    let refused = run_export(&fx, &picked(&["run-a", "run-key"]), &redactor).unwrap_err();

    assert!(refused.contains("已知凭证"), "{refused}");
    assert!(
        !refused.contains("sk-live"),
        "the reason does not repeat the credential: {refused}"
    );
    assert_eq!(
        entries(fx.out.path()),
        Vec::<PathBuf>::new(),
        "no partial directory is left"
    );

    let done = run_export(&fx, &picked(&["run-a"]), &redactor).unwrap();
    assert!(!contains(
        &every_byte(Path::new(&done.directory)),
        "sk-live-0123456789"
    ));
}

/// 在 `base` 上逐字段覆盖。
fn overlaid(base: &Value, over: Option<&Value>) -> Value {
    let mut merged = base.clone();
    if let (Value::Object(fields), Some(Value::Object(over))) = (&mut merged, over) {
        fields.extend(over.clone());
    }
    merged
}

/// 用例表里的 usage：`"USAGE"` 指默认 usage，对象在它上面覆盖。
fn report_of(defaults: &Value, value: &Value) -> Value {
    match value {
        Value::Null => Value::Null,
        Value::String(_) => defaults["usage"].clone(),
        over => overlaid(&defaults["usage"], Some(over)),
    }
}

#[test]
fn the_reference_cost_follows_the_case_table_shared_with_the_interface() {
    let table: Value =
        serde_json::from_str(include_str!("../../../src/fixtures/attemptCost.cases.json")).unwrap();
    let defaults = &table["defaults"];
    let mut differing = Vec::new();
    for case in table["cases"].as_array().unwrap() {
        let mut attempt = overlaid(&defaults["attempt"], case.get("attempt"));
        let usage = overlaid(&defaults["attempt"]["usage"], case["attempt"].get("usage"));
        attempt["usage"] = json!({
            "finalReport": report_of(defaults, &usage["finalReport"]),
            "snapshot": report_of(defaults, &usage["snapshot"]),
            "late": report_of(defaults, &usage["late"]),
        });
        let scope = overlaid(&defaults["scope"], case.get("scope"));
        let binding = ProviderBinding {
            service_id: scope["serviceId"].as_i64(),
            agent_provider: "pi-sdk".into(),
            sdk_package: "pkg".into(),
            sdk_version: "1".into(),
            adapter_version: "1".into(),
            model_service: scope["modelService"].as_str().unwrap().into(),
            model_id: scope["modelId"].as_str().unwrap().into(),
            protocol: scope["protocol"].as_str().unwrap().into(),
            upstream_base_url: String::new(),
            relay_endpoint: String::new(),
            credential_source: None,
            model_source: None,
            parameters: None,
        };
        let rules: Vec<PriceRule> = case["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| serde_json::from_value(overlaid(&defaults["rule"], Some(r))).unwrap())
            .collect();
        let book = durio_protocol::app::PriceBook {
            rules,
            rates: vec![],
        };
        let seen = match super::attempt_cost(
            &serde_json::from_value(attempt).unwrap(),
            &binding,
            &book,
        ) {
            super::Cost::Priced {
                currency,
                amount,
                version,
            } => {
                json!({ "kind": "priced", "currency": currency, "amount": super::money(amount), "version": version })
            }
            super::Cost::Unknown(reason) => json!({ "kind": "unknown", "reason": reason }),
        };
        if seen != case["expect"] {
            differing.push(format!("{}: {seen} ≠ {}", case["name"], case["expect"]));
        }
    }
    assert_eq!(differing, Vec::<String>::new());
}

// —— 评审修复 P-9／D-5：在应用私有位置生成并扫完，才在用户选择的位置出现 ——

/// 扫描之前用户选择的位置里什么都没有（同步目录不会先看到未扫描的原文）；扫描失败也不在那里留下任何东西。
#[test]
fn nothing_appears_in_the_chosen_directory_before_the_package_is_scanned() {
    let mut fx = fx();
    recorded(&mut fx);
    let out = fx.out.path().to_path_buf();
    let seen = std::rc::Rc::new(std::cell::RefCell::new(None));
    let saw = seen.clone();
    BEFORE_SCAN.with(|seam| {
        *seam.borrow_mut() = Some(Box::new(move || {
            *saw.borrow_mut() = Some(entries(&out));
        }))
    });
    let done = run_export(&fx, &picked(&["run-a"]), &Redactor::default());
    BEFORE_SCAN.with(|seam| *seam.borrow_mut() = None);
    let done = done.unwrap();
    assert_eq!(seen.borrow().as_deref(), Some(&[][..]), "before the scan");
    assert_eq!(entries(fx.out.path()), [PathBuf::from(&done.directory)]);
    assert!(manifest(Path::new(&done.directory)).is_object());
    assert_eq!(
        entries(&fx.area.export_staging_dir()),
        Vec::<PathBuf>::new()
    );
}

/// 下次启动清掉本应用中断留下的暂存，只认自己的命名；暂存目录里别的东西不动。
#[test]
fn the_next_start_clears_staging_left_by_an_interrupted_export_and_nothing_else() {
    let fx = fx();
    let staging = fx.area.export_staging_dir();
    let ours = staging.join("durio-trace-export-1795800000000.partial");
    std::fs::create_dir_all(ours.join("attachments")).unwrap();
    std::fs::write(ours.join("runs.jsonl"), b"SYNTHETIC_UNSCANNED").unwrap();
    let other = staging.join("notes.partial");
    std::fs::create_dir_all(&other).unwrap();

    clear_staging(&fx.area);

    assert!(!ours.exists());
    assert!(other.exists(), "not a name this app gives");
}

/// 跨卷发布：只复制已扫描的字节，复制完整之后才出现正式目录；不覆盖已有目标。
#[test]
fn publishing_by_copy_shows_the_package_only_once_complete_and_never_overwrites() {
    let fx = fx();
    let staging = fx
        .area
        .export_staging_dir()
        .join("durio-trace-export-7.partial");
    std::fs::create_dir_all(staging.join("attachments")).unwrap();
    std::fs::write(staging.join("manifest.json"), b"{}").unwrap();
    std::fs::write(staging.join("attachments").join("ab"), b"scanned").unwrap();
    let target = fx.out.path().join("durio-trace-export-7");

    copy_published(&staging, &target).unwrap();
    assert_eq!(
        std::fs::read(target.join("attachments").join("ab")).unwrap(),
        b"scanned"
    );
    assert_eq!(std::fs::read(target.join("manifest.json")).unwrap(), b"{}");
    assert_eq!(
        entries(fx.out.path()),
        std::slice::from_ref(&target),
        "no partial copy is left beside it"
    );

    std::fs::write(staging.join("manifest.json"), b"{\"again\":1}").unwrap();
    assert!(copy_published(&staging, &target).is_err());
    assert_eq!(
        std::fs::read(target.join("manifest.json")).unwrap(),
        b"{}",
        "not overwritten"
    );
}

/// 已定 T2（票 131）：所选目录在应用数据区内（含经别名指向）时拒绝并说明，什么都不写。
#[test]
fn an_export_into_the_app_data_area_is_refused_and_says_why() {
    let mut fx = fx();
    recorded(&mut fx);
    let inside = fx.area.root().join("blobs");
    let alias = fx.out.path().join("alias");
    std::os::unix::fs::symlink(fx.area.root(), &alias).unwrap();
    for destination in [fx.area.root().to_path_buf(), inside.clone(), alias] {
        let snapshot = fx.store.trace_snapshot().unwrap();
        let refused = export(
            &snapshot,
            &fx.blobs,
            &Redactor::default(),
            ExportRequest {
                area: &fx.area,
                scanned: "测试：合成凭证",
                scope: crate::store::RunScope::Workspace(&fx.workspace_id),
                selection: &picked(&["run-a"]),
                destination: &destination,
                application: &app(),
            },
        )
        .unwrap_err();
        assert!(refused.contains("请选择应用数据区以外的位置"), "{refused}");
    }
    assert!(!std::fs::read_dir(&inside).unwrap().any(|e| {
        e.unwrap()
            .file_name()
            .to_string_lossy()
            .contains("trace-export")
    }));
}

/// 评审修复 P-12：CSV 里来自上游的文本字段按字面文本写入（以 = + - @ 起头的不会被表格软件当作公式）；JSONL 保留原文，
/// 金额与 token 数仍是数值。
#[test]
fn usage_csv_writes_untrusted_text_as_literal_text_and_keeps_numbers_numeric() {
    let mut fx = fx();
    accept(&mut fx, "run-f", "SYNTHETIC_ASK");
    let request = fx.blobs.put(b"{}", "application/json").unwrap();
    let ids = fx
        .store
        .begin_attempt("run-f", "POST", "/responses", &request, &[])
        .unwrap();
    let formula = "=HYPERLINK(\"http://x\",\"y\")";
    let usage = AttemptUsage {
        final_report: Some(reported(formula, [Some(5), None, Some(3), None, Some(8)])),
        snapshot: Some(reported("@SUM(1)", [Some(5), None, Some(3), None, Some(8)])),
        late: None,
    };
    finish(
        &mut fx,
        &ids.attempt_id,
        AttemptState::Completed,
        &usage,
        b"{}",
    );

    let done = run_export(&fx, &picked(&["run-f"]), &Redactor::default()).unwrap();
    let csv = std::fs::read_to_string(Path::new(&done.directory).join("usage.csv")).unwrap();
    for line in csv.lines().skip(1) {
        for cell in line.split(',') {
            let bare = cell.trim_start_matches('"');
            assert!(
                !bare.starts_with(['=', '+', '@'])
                    && !(bare.starts_with('-') && bare.parse::<f64>().is_err()),
                "{cell} in {line}"
            );
        }
    }
    assert!(
        csv.contains("'=HYPERLINK") && csv.contains("'@SUM(1)"),
        "{csv}"
    );
    assert!(csv.contains(",5,") && csv.contains(",8"), "{csv}");
    let attempts = jsonl(Path::new(&done.directory), "attempts.jsonl");
    assert!(
        attempts.iter().any(|a| a["usage_source"] == formula),
        "{attempts:?}"
    );
}

/// 评审修复 P-11：导出取快照之后，某个 Run 被彻底清除、维护作业随即回收它的 Blob：导出在途时回收这一轮不删，附件照样
/// 读出，不会被误记为缺失；导出结束后才回收。
#[test]
fn an_attachment_erased_during_an_export_is_read_before_the_collector_removes_it() {
    let mut fx = fx();
    let ids = recorded(&mut fx);
    for run in ["run-a", "run-b"] {
        fx.store
            .finish_run(run, &durio_protocol::app::RunStatus::Completed, None)
            .unwrap();
    }
    let hold = fx.blobs.export_hold();
    let snapshot = fx.store.trace_snapshot().unwrap();
    fx.store
        .erase_runs(
            &["run-a".to_string()],
            &std::collections::HashMap::new(),
            9,
            crate::store::Erasing::Erase { whole: true },
            |_| Ok(()),
        )
        .unwrap();
    let columns = fx.store.blob_reference_columns().unwrap();
    let response = ids.completed_response.clone();
    let store = &mut fx.store;
    let verdict = fx
        .blobs
        .collect(&response, i64::MAX, || {
            store
                .release_blob(&response, &columns, i64::MAX)
                .map_err(|e| e.to_string())
        })
        .unwrap();
    assert_eq!(verdict, crate::blob_store::Collect::Exporting);

    let done = export(
        &snapshot,
        &fx.blobs,
        &Redactor::default(),
        ExportRequest {
            area: &fx.area,
            scanned: "测试：合成凭证",
            scope: crate::store::RunScope::Workspace(&fx.workspace_id),
            selection: &picked(&["run-a"]),
            destination: fx.out.path(),
            application: &app(),
        },
    )
    .unwrap();
    assert_eq!(
        done.gaps,
        0,
        "{:?}",
        manifest(Path::new(&done.directory))["gaps"]
    );
    drop(hold);
    let store = &mut fx.store;
    let verdict = fx
        .blobs
        .collect(&response, i64::MAX, || {
            store
                .release_blob(&response, &columns, i64::MAX)
                .map_err(|e| e.to_string())
        })
        .unwrap();
    assert_eq!(verdict, crate::blob_store::Collect::Removed);
}

/// P-9 的跨卷分支：改名报 EXDEV（跨设备）时改为复制已扫描的字节，复制完整才出现正式目录，暂存仍在由调用方删除。
#[test]
fn publishing_across_volumes_falls_back_to_copying_the_scanned_package() {
    let fx = fx();
    let staging = fx
        .area
        .export_staging_dir()
        .join("durio-trace-export-8.partial");
    std::fs::create_dir_all(&staging).unwrap();
    std::fs::write(staging.join("manifest.json"), b"{\"scanned\":true}").unwrap();
    let target = fx.out.path().join("durio-trace-export-8");
    let cross_device = |_: &Path, _: &Path| Err(std::io::Error::from_raw_os_error(libc::EXDEV));

    publish_with(&staging, &target, cross_device).unwrap();
    assert_eq!(
        std::fs::read(target.join("manifest.json")).unwrap(),
        b"{\"scanned\":true}"
    );
    assert_eq!(entries(fx.out.path()), std::slice::from_ref(&target));
    assert!(
        staging.exists(),
        "the copy leaves the staging for the caller to remove"
    );
}
