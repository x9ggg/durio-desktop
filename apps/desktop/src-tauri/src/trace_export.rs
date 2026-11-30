//! 票 131：Trace 导出。用户选中的 Run 从核心库的一个读事务快照导出成一个应用外可读的目录：`manifest.json`、
//! 按实体的 JSONL、`attachments/`（按内容标识命名）与映射 `attachments.jsonl`、`usage.csv`。
//! 先在应用数据区的私有暂存里写完并扫描，通过后才发布到用户选择的位置（同卷改名，跨卷复制已扫描的字节、复制完整
//! 再改名为正式目录）；任何失败都删除暂存，上次中断留下的暂存在下次启动时清掉（评审修复 P-9／D-5）。

use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use durio_protocol::app::{
    AttemptState, AttemptView, ModelRequestView, PriceBook, PriceRule, ProviderBinding,
    ReportedUsage, RunSelection, TraceExport,
};
use serde_json::{Map, Value, json};

use crate::blob_store::BlobStore;
use crate::redact::Redactor;
use crate::shared::now_millis;
use crate::store::{ENTITIES, Entity, ExportRow, RunScope, TraceSnapshot};

const FORMAT_VERSION: u32 = 1;
const REDACTION: &str = "已知凭证在写入核心库与 Blob 库之前已替换为 [REDACTED]；导出前按 redactionCoverage 所说的凭证值扫描导出的每个文件（不含已停用、撤权来源的凭证与已轮换掉的旧凭证），\
命中即导出失败、不留目录。导出不含凭证库、Provider 私有状态（providers/）、索引与代码检查点内容。";
const ESTIMATE: &str = "估算（参考费用，非实际扣款）";

pub struct Application {
    pub identifier: String,
    pub version: String,
}

pub struct ExportRequest<'a> {
    /// 应用数据区：导出包先在它的私有暂存里生成并扫描。
    pub area: &'a crate::data_area::AppDataArea,
    /// 这次扫描覆盖了哪些凭证（评审修复 D-4），如实写进 manifest。
    pub scanned: &'a str,
    pub scope: RunScope<'a>,
    pub selection: &'a RunSelection,
    /// 用户这次选择的目录；导出包是其中新建的一个子目录。
    pub destination: &'a Path,
    pub application: &'a Application,
}

/// 清掉上次中断留下的导出暂存（评审修复 P-9）：只处理暂存目录里本应用命名的 `durio-trace-export-<毫秒>.partial`。
/// 在启动时、上次的宿主已终止之后调用。
pub fn clear_staging(area: &crate::data_area::AppDataArea) {
    let Ok(entries) = std::fs::read_dir(area.export_staging_dir()) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let ours = name
            .to_str()
            .and_then(|n| n.strip_prefix("durio-trace-export-"))
            .and_then(|n| n.strip_suffix(".partial"))
            .is_some_and(|at| !at.is_empty() && at.bytes().all(|b| b.is_ascii_digit()));
        if ours {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// 跨卷发布：把暂存里已扫描的文件复制到 `target` 旁的临时名下，复制完整后改名为 `target`；`target` 已存在时不发布。
fn copy_published(staging: &Path, target: &Path) -> Result<(), Failed> {
    let name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("durio-trace-export");
    let partial = target.with_file_name(format!(".{name}.partial"));
    if target.symlink_metadata().is_ok() || partial.symlink_metadata().is_ok() {
        return Err(Failed(format!("{} 已存在，没有覆盖", target.display())));
    }
    let copied = copy_tree(staging, &partial).and_then(|()| publish_new(&partial, target));
    if copied.is_err() {
        let _ = std::fs::remove_dir_all(&partial);
    }
    copied
}

/// 把 `from` 下的目录与文件原样复制到新建的 `to`。
fn copy_tree(from: &Path, to: &Path) -> Result<(), Failed> {
    std::fs::create_dir(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let path = entry.path();
        let dest = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&path, &dest)?;
        } else {
            std::fs::copy(&path, &dest)?;
            File::open(&dest)?.sync_all()?;
        }
    }
    File::open(to)?.sync_all()?;
    Ok(())
}

/// 把 `from` 改名为尚不存在的 `target`。
fn publish_new(from: &Path, target: &Path) -> Result<(), Failed> {
    renamed_new(from, target, |from, to| std::fs::rename(from, to))
}

fn renamed_new(
    from: &Path,
    target: &Path,
    rename: impl Fn(&Path, &Path) -> std::io::Result<()>,
) -> Result<(), Failed> {
    if target.symlink_metadata().is_ok() {
        return Err(Failed(format!("{} 已存在，没有覆盖", target.display())));
    }
    Ok(rename(from, target)?)
}

/// 发布扫描过的暂存：同卷直接改名，跨卷（改名失败、目标仍不存在）复制已扫描的字节。
fn publish(staging: &Path, target: &Path) -> Result<(), Failed> {
    publish_with(staging, target, |from, to| std::fs::rename(from, to))
}

fn publish_with(
    staging: &Path,
    target: &Path,
    rename: impl Fn(&Path, &Path) -> std::io::Result<()>,
) -> Result<(), Failed> {
    match renamed_new(staging, target, rename) {
        Err(Failed(_)) if target.symlink_metadata().is_err() => copy_published(staging, target),
        done => done,
    }
}

#[cfg(test)]
thread_local! {
    /// 测试接缝：导出包写完、扫描之前调用。
    pub static BEFORE_SCAN: std::cell::RefCell<Option<Box<dyn Fn()>>> = const { std::cell::RefCell::new(None) };
}

/// 导出失败的原因（交给用户）。
#[derive(Debug)]
struct Failed(String);

impl From<std::io::Error> for Failed {
    fn from(e: std::io::Error) -> Self {
        Failed(format!("无法写入导出目录：{e}"))
    }
}

impl From<rusqlite::Error> for Failed {
    fn from(e: rusqlite::Error) -> Self {
        Failed(format!("读取核心库失败：{e}"))
    }
}

impl From<serde_json::Error> for Failed {
    fn from(e: serde_json::Error) -> Self {
        Failed(format!("无法写出导出记录：{e}"))
    }
}

pub fn export(
    snapshot: &TraceSnapshot,
    blobs: &BlobStore,
    redactor: &Redactor,
    request: ExportRequest<'_>,
) -> Result<TraceExport, String> {
    let runs = snapshot
        .selected_runs_in(request.scope, request.selection)
        .map_err(|e| Failed::from(e).0)?;
    if runs.is_empty() {
        return Err("所选范围内没有 Run".into());
    }
    // 已定 T2：导出包不放进应用数据区（含经别名指向的位置）。只解析目录名，不打开其中的文件。
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    if real(request.destination).starts_with(real(request.area.root())) {
        return Err("所选目录在应用数据区内，导出不能放在这里；请选择应用数据区以外的位置".into());
    }
    let at = now_millis();
    let name = format!("durio-trace-export-{at}");
    let target = request.destination.join(&name);
    let staging = request
        .area
        .export_staging_dir()
        .join(format!("{name}.partial"));
    std::fs::create_dir_all(request.area.export_staging_dir())
        .and_then(|()| std::fs::create_dir(&staging))
        .map_err(|e| format!("无法在应用数据区准备导出：{e}"))?;
    let written = write_package(&staging, snapshot, blobs, &runs, &request, at)
        .and_then(|gaps| {
            #[cfg(test)]
            BEFORE_SCAN.with(|seam| seam.borrow().as_ref().map(|f| f()));
            scan(&staging, redactor).map(|()| gaps)
        })
        .and_then(|gaps| publish(&staging, &target).map(|()| gaps));
    let left = std::fs::remove_dir_all(&staging).is_err() && staging.exists();
    match written {
        Ok(gaps) => Ok(TraceExport {
            directory: target.display().to_string(),
            runs: runs.len(),
            gaps,
        }),
        Err(Failed(reason)) => Err(match left {
            false => format!("{reason}；所选位置没有留下任何文件"),
            true => format!(
                "{reason}；所选位置没有留下任何文件，未扫描的材料暂留在应用数据区 {}，下次启动时清理",
                staging.display()
            ),
        }),
    }
}

/// 按日期导出时一条历史缺口的写法：受理时间完整落在截止点之前的照列，完全在之后的不列；跨过截止点的只写一句，
/// 不附无法归入范围的 Task 或截止点之后的受理时间。逐个勾选的是现存 Run，不列历史缺口。
fn gap_in_range(
    gap: &durio_protocol::app::HistoryGap,
    before: i64,
) -> Result<Option<Value>, Failed> {
    Ok(match (gap.to < before, gap.from < before) {
        (true, _) => {
            let mut value = serde_json::to_value(gap)?;
            value["kind"] = "historyGap".into();
            Some(value)
        }
        (false, true) => Some(json!({
            "kind": "historyGap",
            "detail": "所选日期范围内有 Run 已彻底清除，历史不完整",
        })),
        (false, false) => None,
    })
}

/// 写出导出包的全部文件，返回缺口条数。
fn write_package(
    dir: &Path,
    snapshot: &TraceSnapshot,
    blobs: &BlobStore,
    runs: &[String],
    request: &ExportRequest<'_>,
    at: i64,
) -> Result<usize, Failed> {
    let ids = serde_json::to_string(runs)?;
    let cleared = snapshot.content_cleared(&ids)?;
    let mut found = Found::default();
    let mut files = Vec::new();
    for entity in ENTITIES {
        let records = write_entity(dir, snapshot, entity, &ids, &mut found)?;
        files.push(json!({ "file": format!("{}.jsonl", entity.file), "records": records }));
    }
    let mut gaps = save_attachments(dir, snapshot, blobs, found.attachments)?;
    gaps.extend(found.gaps);
    // 彻底清除留下的历史缺口（票 130）：合计因此不完整，只有范围与时间；按所选范围列出（已定 T5）。
    if let RunSelection::Before { before } = request.selection {
        for gap in snapshot.history_gaps_in(request.scope)? {
            if let Some(value) = gap_in_range(&gap, *before)? {
                gaps.push(value);
            }
        }
    }
    write_usage(dir, snapshot, runs)?;
    let scope_json = match request.scope {
        RunScope::Workspace(workspace_id) => json!({
            "workspaceId": workspace_id,
            "selection": request.selection,
            "runs": runs,
        }),
        RunScope::Project(project_id) => json!({
            "projectId": project_id,
            "workspaceId": Value::Null,
            "selection": request.selection,
            "runs": runs,
        }),
        RunScope::ProjectWorkspace {
            project_id,
            workspace_id,
        } => json!({
            "projectId": project_id,
            "workspaceId": workspace_id,
            "selection": request.selection,
            "runs": runs,
        }),
    };
    let manifest = json!({
        "formatVersion": FORMAT_VERSION,
        "exportedAt": at,
        "application": { "identifier": request.application.identifier, "version": request.application.version },
        "scope": scope_json,
        "redaction": REDACTION,
        "redactionCoverage": request.scanned,
        "contentCleared": cleared,
        "gaps": gaps,
        "files": files,
        "attachments": "attachments/ 下的文件按内容标识（SHA-256）命名；attachments.jsonl 记下每个附件被哪些记录的哪一列引用，读不到的附件记为缺口",
        "usage": "usage.csv：每次 Attempt 的每个 usage 测量版本一行，另有按 Run 与按币种的小计行；空格表示未上报，不是 0",
    });
    std::fs::write(
        dir.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest)?,
    )?;
    Ok(gaps.len())
}

/// 写实体记录时收集到的附件引用（按首次出现的顺序）与采集缺口。
#[derive(Default)]
struct Found {
    attachments: Vec<(String, Vec<Value>)>,
    index: HashMap<String, usize>,
    gaps: Vec<Value>,
}

impl Found {
    fn refer(&mut self, blob: &str, referrer: Value) {
        let at = *self.index.entry(blob.to_owned()).or_insert_with(|| {
            self.attachments.push((blob.to_owned(), Vec::new()));
            self.attachments.len() - 1
        });
        self.attachments[at].1.push(referrer);
    }
}

fn write_entity(
    dir: &Path,
    snapshot: &TraceSnapshot,
    entity: &Entity,
    ids: &str,
    found: &mut Found,
) -> Result<usize, Failed> {
    let mut out = BufWriter::new(File::create(dir.join(format!("{}.jsonl", entity.file)))?);
    let mut records = 0;
    snapshot.each_row(entity, ids, |row| -> Result<(), Failed> {
        serde_json::to_writer(&mut out, &record(entity, row, found))?;
        out.write_all(b"\n")?;
        records += 1;
        Ok(())
    })?;
    out.flush()?;
    Ok(records)
}

/// 一行记录：内容已清理的只留骨架；其余记下它引用的附件。
fn record(entity: &Entity, row: ExportRow, found: &mut Found) -> Value {
    let ExportRow {
        mut fields,
        content_cleared,
    } = row;
    if let Some(gap) = gap_of(entity, &fields) {
        found.gaps.push(gap);
    }
    if content_cleared {
        for name in entity.content.iter().chain(entity.blobs) {
            fields.insert((*name).to_owned(), Value::Null);
        }
        fields.insert("contentCleared".into(), true.into());
        return Value::Object(fields);
    }
    let key: Map<String, Value> = entity
        .key
        .iter()
        .map(|name| ((*name).to_owned(), fields[*name].clone()))
        .collect();
    for name in entity.blobs {
        if let Some(Value::String(blob)) = fields.get(*name) {
            found.refer(
                blob,
                json!({ "entity": entity.file, "key": key, "field": name }),
            );
        }
    }
    Value::Object(fields)
}

/// 记录自带的采集缺口：Run 的 Trace 缺口与事件流缺口。
fn gap_of(entity: &Entity, fields: &Map<String, Value>) -> Option<Value> {
    match entity.file {
        "runs" if !fields["trace_gap"].is_null() => Some(json!({
            "kind": "traceGap", "run": fields["id"], "detail": fields["trace_gap"],
        })),
        "run_event_gaps" => Some(json!({
            "kind": "eventGap", "run": fields["run_id"], "fromSeq": fields["from_seq"],
            "toSeq": fields["to_seq"], "detail": fields["detail"],
        })),
        _ => None,
    }
}

/// 按内容标识另存附件并写出映射；读不到或内容与标识不符的记为缺口，不写文件。
fn save_attachments(
    dir: &Path,
    snapshot: &TraceSnapshot,
    blobs: &BlobStore,
    attachments: Vec<(String, Vec<Value>)>,
) -> Result<Vec<Value>, Failed> {
    let folder = dir.join("attachments");
    std::fs::create_dir(&folder)?;
    let mut mapping = BufWriter::new(File::create(dir.join("attachments.jsonl"))?);
    let mut gaps = Vec::new();
    for (blob, referrers) in attachments {
        let (line, gap) = save_attachment(&folder, snapshot, blobs, &blob, referrers)?;
        gaps.extend(gap);
        serde_json::to_writer(&mut mapping, &line)?;
        mapping.write_all(b"\n")?;
    }
    mapping.flush()?;
    Ok(gaps)
}

/// 另存一个附件；返回它的映射记录，以及读不到时的缺口。
fn save_attachment(
    folder: &Path,
    snapshot: &TraceSnapshot,
    blobs: &BlobStore,
    blob: &str,
    referrers: Vec<Value>,
) -> Result<(Value, Option<Value>), Failed> {
    let facts = snapshot.blob(blob)?;
    let (file, gap) = match blobs.get_verified(blob) {
        Ok(bytes) => {
            std::fs::write(folder.join(blob), bytes)?;
            (Some(format!("attachments/{blob}")), None)
        }
        Err(e) => (None, Some(blob_gap(&e))),
    };
    let line = json!({
        "blob": blob,
        "file": file,
        "mediaType": facts.as_ref().map(|f| f.media_type.clone()),
        "byteLen": facts.as_ref().map(|f| f.byte_len),
        "referencedBy": referrers,
        "gap": gap,
    });
    let gap = gap.map(|reason| json!({ "kind": "attachment", "blob": blob, "reason": reason }));
    Ok((line, gap))
}

fn blob_gap(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::NotFound => "内容缺失".into(),
        std::io::ErrorKind::InvalidData => "内容损坏".into(),
        _ => format!("读取失败：{e}"),
    }
}

/// 导出目录里的每个文件都不得含已知凭证的明文。
fn scan(dir: &Path, redactor: &Redactor) -> Result<(), Failed> {
    let mut pending = vec![dir.to_path_buf()];
    while let Some(folder) = pending.pop() {
        for entry in std::fs::read_dir(&folder)? {
            let path = entry?.path();
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            let bytes = std::fs::read(&path)?;
            if redactor.redact_bytes(&bytes) != bytes {
                let file = path.strip_prefix(dir).unwrap_or(&path).display();
                return Err(Failed(format!("导出内容含已知凭证（{file}），已取消导出")));
            }
        }
    }
    Ok(())
}

// —— usage.csv ——

const COUNTS: [&str; 5] = [
    "input_tokens",
    "cached_input_tokens",
    "output_tokens",
    "reasoning_tokens",
    "total_tokens",
];

const HEADER: &str = "row,run_id,model_request_id,request_seq,attempt_id,attempt_no,attempt_state,measurement,source,\
input_tokens,cached_input_tokens,output_tokens,reasoning_tokens,total_tokens,value_note,currency,reference_cost,\
price_rule_version,cost_note,coverage";

/// 一次 Attempt 的参考费用（与界面 `costView.ts` 的 `attemptCost` 同一口径）。
enum Cost {
    Priced {
        currency: String,
        amount: f64,
        version: u32,
    },
    Unknown(&'static str),
}

fn counts(usage: &ReportedUsage) -> [Option<i64>; 5] {
    [
        usage.input_tokens,
        usage.cached_input_tokens,
        usage.output_tokens,
        usage.reasoning_tokens,
        usage.total_tokens,
    ]
}

/// 只按最终报告与发送时刻生效的价格规则版本计价；缺任一计价事实时为未知。
fn attempt_cost(attempt: &AttemptView, binding: &ProviderBinding, book: &PriceBook) -> Cost {
    let Some(report) = &attempt.usage.final_report else {
        return Cost::Unknown("最终 usage 未知");
    };
    let (Some(input), Some(cached), Some(output)) = (
        report.input_tokens,
        report.cached_input_tokens,
        report.output_tokens,
    ) else {
        return Cost::Unknown("usage 缺少计价所需的字段（输入、缓存输入、输出）");
    };
    let Some(sent_at) = attempt.sent_at else {
        return Cost::Unknown("没有发送时刻");
    };
    let Some(service) = binding.service_id else {
        return Cost::Unknown("原调用的服务身份未知，不能按名称匹配价格");
    };
    let rule = book
        .rules
        .iter()
        .filter(|r| {
            r.service_id == Some(service)
                && r.model_id == binding.model_id
                && r.protocol == binding.protocol
                && could_apply(r, sent_at, attempt.price_book_revision)
        })
        .max_by_key(|r| (r.effective_at, r.version));
    match rule {
        None => Cost::Unknown("没有在发送时生效的价格规则"),
        // 旧规则没有修订号，同毫秒保存时无法确认先后。
        Some(r)
            if r.version != 1 && attempt.price_book_revision.is_none() && r.saved_at == sent_at =>
        {
            Cost::Unknown("无法确认发送时适用的价格规则版本")
        }
        Some(r) => {
            let price = |text: &str| text.parse::<f64>().unwrap_or(f64::NAN);
            let amount = ((input - cached) as f64 * price(&r.input_per_mtok)
                + cached as f64 * price(&r.cached_input_per_mtok)
                + output as f64 * price(&r.output_per_mtok))
                / 1e6;
            Cost::Priced {
                currency: r.currency.clone(),
                amount,
                version: r.version,
            }
        }
    }
}

fn could_apply(rule: &PriceRule, sent_at: i64, revision: Option<i64>) -> bool {
    if rule.effective_at > sent_at {
        return false;
    }
    if rule.version == 1 {
        return true; // 首版可填补历史缺口。
    }
    match rule.price_book_revision {
        None => revision.is_some() || rule.saved_at <= sent_at,
        Some(saved) => revision.is_some_and(|sent| saved <= sent),
    }
}

/// 金额至多 8 位小数，去掉末尾的 0。
fn money(amount: f64) -> String {
    let text = format!("{amount:.8}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// 一格 CSV。以 = + - @ 或制表、回车起头的文本（来自上游的事件名等）前加 `'`，表格软件按字面文本读，不当作公式
/// （评审修复 P-12）；数值（金额、token 数）不变。JSONL 保留原文。
fn csv_field(text: &str) -> String {
    let formula =
        text.starts_with(['=', '+', '-', '@', '\t', '\r']) && text.parse::<f64>().is_err();
    let text = match formula {
        true => format!("'{text}"),
        false => text.to_owned(),
    };
    if text.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text
    }
}

fn write_row(out: &mut impl Write, fields: &[String]) -> std::io::Result<()> {
    let line: Vec<String> = fields.iter().map(|f| csv_field(f)).collect();
    writeln!(out, "{}", line.join(","))
}

fn write_usage(dir: &Path, snapshot: &TraceSnapshot, runs: &[String]) -> Result<(), Failed> {
    let book = snapshot.price_book()?;
    let mut out = BufWriter::new(File::create(dir.join("usage.csv"))?);
    writeln!(out, "{HEADER}")?;
    let mut all = Tally::default();
    // 与 runs.jsonl 相同，按受理顺序。
    for run in runs.iter().rev() {
        all.merge(write_run_usage(&mut out, snapshot, &book, run)?);
    }
    for row in all.currency_rows() {
        write_row(&mut out, &row)?;
    }
    out.flush()?;
    Ok(())
}

/// 一个 Run 的测量行与它的小计行；返回它的计数，供按币种的小计合并。
fn write_run_usage(
    out: &mut impl Write,
    snapshot: &TraceSnapshot,
    book: &PriceBook,
    run: &str,
) -> Result<Tally, Failed> {
    let (binding, requests) = snapshot.usage(run)?;
    let mut tally = Tally::default();
    for request in &requests {
        for attempt in &request.attempts {
            let cost = attempt_cost(attempt, &binding, book);
            for row in measurement_rows(run, request, attempt, &cost) {
                write_row(out, &row)?;
            }
            tally.add(attempt, cost);
        }
    }
    write_row(out, &tally.run_row(run))?;
    Ok(tally)
}

fn state_text(state: AttemptState) -> String {
    serde_json::to_value(state)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// 一次 Attempt 的每个测量版本一行；一个都没有时一行说明为何没有。
fn measurement_rows(
    run: &str,
    request: &ModelRequestView,
    attempt: &AttemptView,
    cost: &Cost,
) -> Vec<Vec<String>> {
    let lead = [
        "attempt".to_owned(),
        run.to_owned(),
        request.id.clone(),
        request.seq.to_string(),
        attempt.id.clone(),
        attempt.attempt_no.to_string(),
        state_text(attempt.state),
    ];
    let usage = &attempt.usage;
    let versions = [
        ("final", usage.final_report.as_ref(), None),
        (
            "snapshot",
            usage.snapshot.as_ref(),
            Some("累计快照的部分值，不计入小计"),
        ),
        (
            "late",
            usage.late.as_ref(),
            Some("迟到报告，未采用，不计入小计"),
        ),
    ];
    let mut rows: Vec<Vec<String>> = versions
        .into_iter()
        .filter_map(|(measurement, report, partial)| {
            let report = report?;
            let mut row = lead.to_vec();
            row.extend([measurement.to_owned(), report.source.clone()]);
            row.extend(counts(report).map(|n| n.map(|n| n.to_string()).unwrap_or_default()));
            let notes = partial
                .into_iter()
                .map(str::to_owned)
                .chain(count_notes(report));
            row.push(notes.collect::<Vec<_>>().join("；"));
            row.extend(match partial {
                None => cost_columns(cost),
                Some(_) => ["", "", "", "不计价"].map(str::to_owned),
            });
            row.push(String::new());
            Some(row)
        })
        .collect();
    if rows.is_empty() {
        let mut row = lead.to_vec();
        row.extend(["none".to_owned()]);
        row.extend(std::iter::repeat_n(String::new(), 6));
        row.push(none_note(attempt.state).to_owned());
        row.extend(cost_columns(cost));
        row.push(String::new());
        rows.push(row);
    }
    rows
}

fn count_notes(report: &ReportedUsage) -> Vec<String> {
    COUNTS
        .iter()
        .zip(counts(report))
        .filter_map(|(name, n)| match n {
            None => Some(format!("{name} 未上报")),
            Some(0) => Some(format!("{name} 真实为 0")),
            Some(_) => None,
        })
        .collect()
}

fn none_note(state: AttemptState) -> &'static str {
    match state {
        AttemptState::InFlight => "进行中，尚无 usage",
        AttemptState::Unrecorded => "宿主退出时未记录 usage",
        _ => "未上报（服务商没有返回 usage）",
    }
}

fn cost_columns(cost: &Cost) -> [String; 4] {
    match cost {
        Cost::Priced {
            currency,
            amount,
            version,
        } => [
            currency.clone(),
            money(*amount),
            version.to_string(),
            ESTIMATE.to_owned(),
        ],
        Cost::Unknown(reason) => [
            String::new(),
            String::new(),
            String::new(),
            format!("无法计价：{reason}（不计为 0）"),
        ],
    }
}

/// 一个范围内的 Attempt：最终报告的计数与已计价的金额。
#[derive(Default)]
struct Tally {
    attempts: usize,
    finals: Vec<[Option<i64>; 5]>,
    priced: BTreeMap<String, (f64, usize)>,
    unknown: usize,
}

impl Tally {
    fn add(&mut self, attempt: &AttemptView, cost: Cost) {
        self.attempts += 1;
        if let Some(report) = &attempt.usage.final_report {
            self.finals.push(counts(report));
        }
        match cost {
            Cost::Priced {
                currency, amount, ..
            } => {
                let total = self.priced.entry(currency).or_default();
                total.0 += amount;
                total.1 += 1;
            }
            Cost::Unknown(_) => self.unknown += 1,
        }
    }

    fn merge(&mut self, other: Tally) {
        self.attempts += other.attempts;
        self.finals.extend(other.finals);
        for (currency, (amount, n)) in other.priced {
            let total = self.priced.entry(currency).or_default();
            total.0 += amount;
            total.1 += n;
        }
        self.unknown += other.unknown;
    }

    fn unknown_suffix(&self) -> String {
        if self.unknown == 0 {
            String::new()
        } else {
            format!("；另有 {} 次 Attempt 无法计价（不计为 0）", self.unknown)
        }
    }

    /// 按 Run 的小计：逐字段只累加最终报告；并非每次 Attempt 都报告时是已知小计。
    fn run_row(&self, run: &str) -> Vec<String> {
        let mut row = vec!["run".to_owned(), run.to_owned()];
        row.extend(std::iter::repeat_n(String::new(), 5));
        row.extend(["final".to_owned(), String::new()]);
        let mut notes = Vec::new();
        for (at, name) in COUNTS.iter().enumerate() {
            let known: Vec<i64> = self.finals.iter().filter_map(|f| f[at]).collect();
            let missing = self.attempts - known.len();
            row.push(if known.is_empty() {
                String::new()
            } else {
                known.iter().sum::<i64>().to_string()
            });
            match (known.is_empty(), missing) {
                (true, _) => notes.push(format!("{name} 未上报")),
                (false, 0) if known.iter().sum::<i64>() == 0 => {
                    notes.push(format!("{name} 真实为 0"))
                }
                (false, 0) => {}
                (false, n) => notes.push(format!("{name} 已知小计，另有 {n} 次 Attempt 未上报")),
            }
        }
        row.push(notes.join("；"));
        row.extend(self.run_cost());
        row.push(if self.attempts == 0 {
            "没有模型调用记录".to_owned()
        } else {
            format!(
                "{} 次 Attempt 中 {} 次有最终 usage 报告",
                self.attempts,
                self.finals.len()
            )
        });
        row
    }

    fn run_cost(&self) -> [String; 4] {
        let none = String::new;
        match self.priced.len() {
            _ if self.attempts == 0 => [none(), none(), none(), "没有模型调用记录".to_owned()],
            0 => [
                none(),
                none(),
                none(),
                format!(
                    "无法计价：{} 次 Attempt 均无法计价（不计为 0）",
                    self.unknown
                ),
            ],
            1 => {
                let (currency, (amount, _)) = self.priced.iter().next().expect("one currency");
                [
                    currency.clone(),
                    money(*amount),
                    none(),
                    format!("{ESTIMATE}{}", self.unknown_suffix()),
                ]
            }
            _ => {
                let parts: Vec<String> = self
                    .priced
                    .iter()
                    .map(|(currency, (amount, _))| format!("{currency} {}", money(*amount)))
                    .collect();
                [
                    none(),
                    none(),
                    none(),
                    format!(
                        "{ESTIMATE}，不同币种分列、不相加：{}{}",
                        parts.join("；"),
                        self.unknown_suffix()
                    ),
                ]
            }
        }
    }

    /// 按币种的小计：只有金额；token 计数在按 Run 的小计里，不在这里重复。
    fn currency_rows(&self) -> Vec<Vec<String>> {
        self.priced
            .iter()
            .map(|(currency, (amount, n))| {
                let mut row = vec!["currency".to_owned()];
                row.extend(std::iter::repeat_n(String::new(), 14));
                row.extend([
                    currency.clone(),
                    money(*amount),
                    String::new(),
                    format!("{ESTIMATE}{}", self.unknown_suffix()),
                    format!("{} 次 Attempt 中 {n} 次计价", self.attempts),
                ]);
                row
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
