//! 诊断包是带首尾记录的 JSON Lines。先写同目录临时文件，再发布完整内容。

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use durio_protocol::app::StartupProgress;
use serde_json::{Value, json};

use super::{
    Logs, MAX_ARCHIVES, MAX_LOG_BYTES, RollingLog, child_line, ensure_directory, ignore_missing,
    regular_file, sanitize,
};
use crate::redact::Redactor;
use crate::shared::{now_millis, unpoisoned};

const MAX_BUNDLE_BYTES: usize = 20 * 1024 * 1024;
const RECENT_MS: i64 = 3 * 86_400 * 1_000;

pub(crate) struct BundleContext {
    pub identifier: String,
    pub version: String,
    pub startup: StartupProgress,
}

pub(crate) enum BundleSource<'a> {
    Owned(&'a Logs),
    WithoutDataArea { directory: Option<&'a Path> },
}

pub(crate) fn export_bundle(
    source: BundleSource<'_>,
    context: BundleContext,
    destination: &Path,
) -> io::Result<()> {
    let (logs, destination) = match source {
        BundleSource::Owned(logs) => (Some(logs), destination.to_path_buf()),
        BundleSource::WithoutDataArea { directory } => {
            (None, outside_data_directory(destination, directory)?)
        }
    };
    let now = now_millis();
    let redactor = logs.map_or_else(Redactor::default, |logs| logs.secrets.redactor());
    let mut header = header(context, now, logs.is_some());
    sanitize(&mut header, &redactor);
    let header = json_line(&header)?;
    // 为实际写出的统计记录预留上限，包括数字位数。
    let summary_bytes = json_line(&summary(true, u64::MAX))?.len();
    let budget = MAX_BUNDLE_BYTES
        .checked_sub(header.len() + summary_bytes)
        .ok_or_else(|| io::Error::other("启动诊断超出导出容量"))?;
    let mut recent = Recent::new(budget, now);
    if let Some(logs) = logs {
        recent.read_logs(logs, &redactor)?;
    }
    recent.save(&destination, &header)
}

fn outside_data_directory(destination: &Path, directory: Option<&Path>) -> io::Result<PathBuf> {
    let Some(directory) = directory else {
        return Ok(destination.to_path_buf());
    };
    let refused = || {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            "请选择应用数据区以外的位置",
        )
    };
    if destination.starts_with(directory) {
        return Err(refused());
    }
    let parent = destination
        .parent()
        .ok_or_else(|| io::Error::other("诊断包没有目标目录"))?
        .canonicalize()?;
    // 只解析目录名以拒绝别名指向的目标，不打开其中的文件。
    let actual_data = directory
        .canonicalize()
        .unwrap_or_else(|_| directory.to_path_buf());
    if parent.starts_with(actual_data) {
        return Err(refused());
    }
    let file = destination
        .file_name()
        .ok_or_else(|| io::Error::other("诊断包没有文件名"))?;
    Ok(parent.join(file))
}

fn header(context: BundleContext, now: i64, logs_available: bool) -> Value {
    let version = durio_platform::macos_version();
    // 范围与已验证证据取自 docs/acceptance/support-matrix.md。
    let platform = match (std::env::consts::ARCH, version.as_deref()) {
        ("aarch64", Ok(version)) if version == "27.2" || version.starts_with("27.2.") => {
            "已验证（原型）"
        }
        ("aarch64", Ok(version)) if version.starts_with("27.") => "未验证",
        ("aarch64", Err(_)) => "无法核对系统版本",
        _ => "不支持",
    };
    json!({
        "type": "metadata",
        "formatVersion": 1,
        "exportedAt": now,
        "application": { "identifier": context.identifier, "version": context.version },
        "system": { "architecture": std::env::consts::ARCH, "macOS": version.ok() },
        "supportMatrix": { "platform": platform, "tierA": "待具体构建验收" },
        "gatewayProtocolVersion": durio_protocol::PROTOCOL_VERSION,
        "startup": context.startup,
        "logsAvailable": logs_available,
    })
}

impl RollingLog {
    // 轮转改名不影响已打开的描述符。长度固定，导出只读到这次快照的结束位置。
    fn snapshot(&self) -> io::Result<Vec<(File, u64)>> {
        let _writing = unpoisoned(&self.writing);
        ensure_directory(
            self.path()
                .parent()
                .expect("diagnostic logs have a directory"),
        )?;
        (0..=MAX_ARCHIVES)
            .filter_map(|index| self.snapshot_file(index).transpose())
            .collect()
    }

    fn snapshot_file(&self, index: usize) -> io::Result<Option<(File, u64)>> {
        let path = self.archive(index);
        let opened = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path);
        let Some(file) = ignore_missing(opened)? else {
            return Ok(None);
        };
        let file = regular_file(file)?;
        let len = file.metadata()?.len();
        Ok(Some((file, len)))
    }
}

struct Recent {
    first: i64,
    now: i64,
    budget: usize,
    used: usize,
    records: BinaryHeap<Reverse<(i64, Vec<u8>)>>,
    truncated: bool,
    invalid: u64,
}

impl Recent {
    fn new(budget: usize, now: i64) -> Self {
        Self {
            first: now.saturating_sub(RECENT_MS),
            now,
            budget,
            used: 0,
            records: BinaryHeap::new(),
            truncated: false,
            invalid: 0,
        }
    }

    fn read_logs(&mut self, logs: &Logs, redactor: &Redactor) -> io::Result<()> {
        for (source, log) in [
            ("host", &logs.host),
            ("gateway", &logs.gateway),
            ("supervisor", &logs.supervisor),
        ] {
            for file in log.snapshot()? {
                self.read(source, file, redactor)?;
            }
        }
        Ok(())
    }

    fn read(
        &mut self,
        source: &str,
        (mut file, len): (File, u64),
        redactor: &Redactor,
    ) -> io::Result<()> {
        // 旧版本未轮转，单个文件可能很大。最多读尾部一轮日志，跳过首个不完整的记录。
        let start = len.saturating_sub(MAX_LOG_BYTES);
        file.seek(SeekFrom::Start(start))?;
        let mut reader = BufReader::new(file.take(len - start));
        if start > 0 {
            self.truncated = true;
            reader.skip_until(b'\n')?;
        }
        let mut line = Vec::new();
        while reader.read_until(b'\n', &mut line)? != 0 {
            self.record(source, &line, redactor)?;
            line.clear();
        }
        Ok(())
    }

    fn record(&mut self, source: &str, line: &[u8], redactor: &Redactor) -> io::Result<()> {
        let Some((at, mut record)) = timed_record(line) else {
            self.invalid = self.invalid.saturating_add(1);
            return Ok(());
        };
        if !(self.first..=self.now).contains(&at) {
            return Ok(());
        }
        // 旧 child 日志中的 line 仍可能带结构化凭证头，不能只替换已知值。
        if let Some(line) = record.get_mut("line")
            && let Some(text) = line.as_str()
        {
            *line = Value::String(child_line(text, redactor));
        }
        sanitize(&mut record, redactor);
        self.add(
            at,
            json_line(&json!({ "type": "log", "source": source, "record": record }))?,
        );
        Ok(())
    }

    fn add(&mut self, at: i64, record: Vec<u8>) {
        if record.len() > self.budget {
            self.truncated = true;
            return;
        }
        self.used += record.len();
        self.records.push(Reverse((at, record)));
        while self.used > self.budget {
            let Reverse((_, discarded)) = self.records.pop().expect("used includes queued bytes");
            self.used -= discarded.len();
            self.truncated = true;
        }
    }

    fn save(self, destination: &Path, header: &[u8]) -> io::Result<()> {
        let parent = destination
            .parent()
            .ok_or_else(|| io::Error::other("诊断包没有目标目录"))?;
        let mut output = tempfile::NamedTempFile::new_in(parent)?;
        output.write_all(header)?;
        for Reverse((_, line)) in self.records.into_sorted_vec() {
            output.write_all(&line)?;
        }
        output.write_all(&json_line(&summary(self.truncated, self.invalid))?)?;
        output.as_file().sync_all()?;
        output.persist_noclobber(destination)?;
        Ok(())
    }
}

fn timed_record(line: &[u8]) -> Option<(i64, Value)> {
    let record: Value = serde_json::from_slice(line).ok()?;
    let at = record.get("at").or_else(|| record.get("ts"))?.as_i64()?;
    Some((at, record))
}

fn json_line(record: &Value) -> io::Result<Vec<u8>> {
    let mut line = serde_json::to_vec(record)?;
    line.push(b'\n');
    Ok(line)
}

fn summary(truncated: bool, invalid: u64) -> Value {
    json!({ "type": "summary", "logsTruncated": truncated, "invalidLogRecords": invalid })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> BundleContext {
        BundleContext {
            identifier: "app.durio.synthetic".into(),
            version: "0.1.2".into(),
            startup: StartupProgress::Failed {
                detail: "fixture startup".into(),
            },
        }
    }

    fn contents(path: &Path) -> Vec<Value> {
        std::fs::read_to_string(path)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    #[test]
    fn the_failure_before_data_lock_exports_only_its_own_metadata() {
        let work = tempfile::tempdir().unwrap();
        let data = work.path().join("data-is-a-file");
        std::fs::write(&data, b"existing object").unwrap();
        let Err(detail) = crate::instance::claim(&data, &[]) else {
            panic!("data path occupied by a file must refuse startup");
        };
        let startup = StartupProgress::Failed {
            detail: detail.clone(),
        };
        let destination = work.path().join("startup-failure.jsonl");

        export_bundle(
            BundleSource::WithoutDataArea {
                directory: Some(&data),
            },
            BundleContext {
                startup,
                ..context()
            },
            &destination,
        )
        .unwrap();

        let saved = contents(&destination);
        assert_eq!(saved.len(), 2);
        assert_eq!(saved[0]["application"]["version"], "0.1.2");
        assert_eq!(saved[0]["startup"]["state"], "failed");
        assert_eq!(saved[0]["startup"]["detail"], detail);
        assert_eq!(saved[0]["logsAvailable"], false);
        assert_eq!(saved[1]["type"], "summary");
        assert_eq!(std::fs::read(data).unwrap(), b"existing object");
    }

    #[test]
    fn a_blocked_export_refuses_the_data_directory_even_through_an_alias() {
        let work = tempfile::tempdir().unwrap();
        let data = work.path().join("held-data");
        let alias = work.path().join("alias");
        std::fs::create_dir(&data).unwrap();
        std::os::unix::fs::symlink(&data, &alias).unwrap();

        for parent in [&data, &alias] {
            let refused = export_bundle(
                BundleSource::WithoutDataArea {
                    directory: Some(&data),
                },
                context(),
                &parent.join("not-created.jsonl"),
            )
            .unwrap_err();
            assert_eq!(refused.kind(), io::ErrorKind::PermissionDenied);
        }
        assert!(std::fs::read_dir(&data).unwrap().next().is_none());
    }

    #[test]
    fn the_export_redacts_legacy_records_and_includes_only_three_days() {
        let data = tempfile::tempdir().unwrap();
        let destination = data.path().join("chosen.jsonl");
        let logs = Logs::new(data.path());
        logs.gateway.prepare().unwrap();
        logs.secrets.learn("synthetic-observed-secret");
        let now = now_millis();
        let stale = json!({"at": now - RECENT_MS - 1, "event": "stale fixture"});
        let recent = json!({
            "ts": now - 20,
            "line": json!({
                "event": "recent fixture",
                "headers": [["Authorization", "secret-unknown-in-legacy"]],
                "text": "prefix synthetic-observed-secret suffix",
            }).to_string()
        });
        let path = logs.gateway.archive(1);
        std::fs::write(&path, format!("{stale}\n{recent}\ninvalid log\n")).unwrap();

        export_bundle(BundleSource::Owned(&logs), context(), &destination).unwrap();

        let saved = contents(&destination);
        assert_eq!(saved.len(), 3);
        assert_eq!(saved[0]["application"]["version"], "0.1.2");
        assert_eq!(saved[0]["startup"]["detail"], "fixture startup");
        assert_eq!(saved[0]["logsAvailable"], true);
        assert_eq!(saved[1]["source"], "gateway");
        let nested: Value =
            serde_json::from_str(saved[1]["record"]["line"].as_str().unwrap()).unwrap();
        assert_eq!(nested["event"], "recent fixture");
        assert_eq!(nested["headers"][0][1], "[REDACTED]");
        assert_eq!(nested["text"], "prefix [REDACTED] suffix");
        assert_eq!(saved[2]["invalidLogRecords"], 1);
        assert_eq!(saved[2]["logsTruncated"], false);
        assert!(export_bundle(BundleSource::Owned(&logs), context(), &destination).is_err());
        assert_eq!(
            contents(&destination),
            saved,
            "a colliding destination keeps its original bytes"
        );
    }

    #[test]
    fn the_export_size_includes_metadata_and_keeps_the_newest_complete_records() {
        let data = tempfile::tempdir().unwrap();
        let destination = data.path().join("chosen.jsonl");
        let logs = Logs::new(data.path());
        let now = now_millis();
        for (log, at) in [
            (&logs.host, now - 100),
            (&logs.gateway, now - 200),
            (&logs.supervisor, now - 300),
        ] {
            log.prepare().unwrap();
            log.append(
                json!({ "at": at, "line": "a".repeat(8 * 1024 * 1024) }),
                false,
            )
            .unwrap();
        }

        export_bundle(BundleSource::Owned(&logs), context(), &destination).unwrap();

        assert!(std::fs::metadata(&destination).unwrap().len() <= 20 * 1024 * 1024);
        let saved = contents(&destination);
        assert_eq!(saved.len(), 4);
        assert_eq!(saved[1]["source"], "host");
        assert_eq!(saved[2]["source"], "gateway");
        assert_eq!(saved[3]["logsTruncated"], true);
    }

    #[test]
    fn a_nonregular_log_is_rejected_before_the_destination_exists() {
        let data = tempfile::tempdir().unwrap();
        let destination = data.path().join("chosen.jsonl");
        let logs = Logs::new(data.path());
        logs.host.prepare().unwrap();
        std::fs::create_dir(logs.host.archive(1)).unwrap();

        assert!(export_bundle(BundleSource::Owned(&logs), context(), &destination).is_err());
        assert!(!destination.exists());
    }
}
