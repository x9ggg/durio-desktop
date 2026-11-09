//! 本机诊断日志（票 21、74）。一个进程类别共用一把锁，轮转与写入使用同一条路径。

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Seek, SeekFrom, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use durio_platform::Platform;
use serde_json::Value;

use crate::data_area::AppDataArea;
use crate::redact::{KnownSecrets, REDACTED, Redactor};
use crate::shared::{now_millis, unpoisoned};

mod export;
pub(crate) use export::{BundleContext, BundleSource, export_bundle};

const MAX_LOG_BYTES: u64 = 10 * 1024 * 1024;
const MAX_ARCHIVES: usize = 9;
const RETENTION: Duration = Duration::from_secs(7 * 86_400);
const RETENTION_CHECK_INTERVAL: Duration = Duration::from_secs(3_600);

/// 数据区持有者（就绪宿主或持锁受阻的启动）进入时先清理一次，之后每小时清理，不因低日志量而等待轮转。
/// 周期只持弱引用：数据区释放后不再触碰日志。
pub(crate) fn maintain_retention(area: &Arc<AppDataArea>) {
    area.logs().retain_recent();
    let area = Arc::downgrade(area);
    let mut interval = tokio::time::interval_at(
        tokio::time::Instant::now() + RETENTION_CHECK_INTERVAL,
        RETENTION_CHECK_INTERVAL,
    );
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    tokio::spawn(async move {
        loop {
            interval.tick().await;
            let Some(area) = area.upgrade() else {
                break;
            };
            area.logs().retain_recent();
        }
    });
}

pub(crate) struct Logs {
    pub host: Arc<RollingLog>,
    pub gateway: Arc<RollingLog>,
    pub supervisor: Arc<RollingLog>,
    pub secrets: KnownSecrets,
}

impl Logs {
    pub fn new(root: &Path) -> Self {
        let path = root.join("logs");
        let secrets = KnownSecrets::default();
        let log = |name| {
            Arc::new(RollingLog {
                path: path.join(name),
                writing: Mutex::new(()),
                secrets: secrets.clone(),
            })
        };
        Self {
            host: log("host.log"),
            gateway: log("gateway.log"),
            supervisor: log("supervisor.log"),
            secrets,
        }
    }

    fn retain_recent(&self) {
        let now = SystemTime::now();
        for log in [&self.host, &self.gateway, &self.supervisor] {
            if let Err(error) = log.prune(now) {
                eprintln!("[durio] 无法清理过期日志 {}：{error}", log.path().display());
            }
        }
    }
}

pub(crate) struct RollingLog {
    path: PathBuf,
    writing: Mutex<()>,
    secrets: KnownSecrets,
}

impl RollingLog {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn prepare(&self) -> io::Result<()> {
        let _writing = unpoisoned(&self.writing);
        let dir = self
            .path
            .parent()
            .expect("diagnostic logs have a directory");
        ensure_directory(dir)?;
        durio_platform::current().create_private_dir(dir)?;
        self.open().map(drop)
    }

    pub fn append(&self, mut record: Value, durable: bool) -> io::Result<()> {
        sanitize(&mut record, &self.secrets.redactor());
        let bytes = record_line(&record);
        let _writing = unpoisoned(&self.writing);
        self.write(&bytes, durable)
    }

    pub fn child_line(&self, line: &str, control: &Redactor) -> String {
        child_line(line, &self.secrets.redactor().with_all(control))
    }

    pub fn install_panic_hook(self: &Arc<Self>) {
        // 正常退出前，数据区原有的持有者标记就是异常终止的依据。panic 只补充一条无 payload 的日志。
        let log = self.clone();
        let _ = log.prepare();
        std::panic::set_hook(Box::new(move |info| {
            let site = info.location().map(ToString::to_string);
            let record = serde_json::json!({"at": now_millis(), "event": "panic", "site": site});
            // 同一线程可能在日志写入期间 panic，钩子不能再次等待那把锁。
            if let Ok(_writing) = log.writing.try_lock() {
                let _ = log.write(&record_line(&record), true);
            }
            let _ = writeln!(
                io::stderr(),
                "[durio] 宿主 panic：{}",
                site.as_deref().unwrap_or("位置未知")
            );
        }));
    }

    fn write(&self, bytes: &[u8], durable: bool) -> io::Result<()> {
        let mut file = self.open_with_room(bytes.len() as u64)?;
        file.write_all(bytes)?;
        if durable {
            self.sync(&file)?;
        }
        Ok(())
    }

    /// 打开当前日志；再写 `adding` 字节会超过大小上限时先轮转。
    fn open_with_room(&self, adding: u64) -> io::Result<File> {
        let file = self.open()?;
        if file.metadata()?.len().saturating_add(adding) <= MAX_LOG_BYTES {
            return Ok(file);
        }
        drop(file);
        self.rotate()?;
        self.open()
    }

    /// 文件与所在目录都落盘。
    fn sync(&self, file: &File) -> io::Result<()> {
        file.sync_all()?;
        File::open(
            self.path
                .parent()
                .expect("diagnostic logs have a directory"),
        )?
        .sync_all()
    }

    fn open(&self) -> io::Result<File> {
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&self.path)?;
        regular_file(file)
    }

    fn archive(&self, index: usize) -> PathBuf {
        if index == 0 {
            self.path.clone()
        } else {
            self.path.with_extension(format!("log.{index}"))
        }
    }

    fn prune(&self, now: SystemTime) -> io::Result<()> {
        let _writing = unpoisoned(&self.writing);
        ensure_directory(
            self.path
                .parent()
                .expect("diagnostic logs have a directory"),
        )?;
        // 一个文件清理不了（不跟随、不替换）时记下，继续清理其余归档，最后报告第一个失败。
        let mut failed = None;
        for index in 0..=MAX_ARCHIVES {
            let path = self.archive(index);
            if let Err(error) = prune_file(&path, now) {
                eprintln!("[durio] 无法清理过期日志 {}：{error}", path.display());
                failed.get_or_insert(error);
            }
        }
        failed.map_or(Ok(()), Err)
    }

    fn rotate(&self) -> io::Result<()> {
        ignore_missing(fs::remove_file(self.archive(MAX_ARCHIVES)))?;
        for index in (0..MAX_ARCHIVES).rev() {
            ignore_missing(fs::rename(self.archive(index), self.archive(index + 1)))?;
        }
        Ok(())
    }
}

/// 按记录时间保留：读得出 `at`／`ts` 的行按其时间判断；读不出时间的行只能以文件修改时间为上限，
/// 文件仍在七天内就保留。只有内容变化时才以私有临时文件整体替换，并保留原修改时间作为这个上限。
fn prune_file(path: &Path, now: SystemTime) -> io::Result<()> {
    let mut staging = path.as_os_str().to_owned();
    staging.push(".retain");
    let staging = PathBuf::from(staging);
    // 同一数据区只有一个持有者，日志锁内只有这一次清理；崩溃留下的旧暂存文件先移除。
    ignore_missing(fs::remove_file(&staging))?;
    match ignore_missing(open_read(path))? {
        Some(file) => prune_open(regular_file(file)?, path, &staging, now),
        None => Ok(()),
    }
}

fn prune_open(file: File, path: &Path, staging: &Path, now: SystemTime) -> io::Result<()> {
    let modified = file.metadata()?.modified()?;
    if now
        .duration_since(modified)
        .is_ok_and(|age| age > RETENTION)
    {
        return ignore_missing(fs::remove_file(path)).map(drop);
    }
    let cutoff = now
        .checked_sub(RETENTION)
        .and_then(|at| at.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map_or(0, |since| since.as_millis() as i64);
    let expired = |line: &[u8]| export::timed_record(line).is_some_and(|(at, _)| at < cutoff);
    let mut reader = BufReader::new(file);
    if scan_lines(&mut reader, |line| Ok(expired(line)))? {
        reader.seek(SeekFrom::Start(0))?;
        stage_recent(&mut reader, staging, modified, expired)?;
        fs::rename(staging, path)?;
    }
    Ok(())
}

fn stage_recent(
    reader: &mut BufReader<File>,
    staging: &Path,
    modified: SystemTime,
    expired: impl Fn(&[u8]) -> bool,
) -> io::Result<()> {
    let mut kept = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(staging)?;
    scan_lines(reader, |line| {
        if !expired(line) {
            kept.write_all(line)?;
        }
        Ok(false)
    })?;
    kept.set_modified(modified)?;
    kept.sync_all()
}

/// 逐行读取直到 `visit` 返回 true；返回是否提前停下。
fn scan_lines(
    reader: &mut BufReader<File>,
    mut visit: impl FnMut(&[u8]) -> io::Result<bool>,
) -> io::Result<bool> {
    let mut line = Vec::new();
    while reader.read_until(b'\n', &mut line)? != 0 {
        if visit(&line)? {
            return Ok(true);
        }
        line.clear();
    }
    Ok(false)
}

fn open_read(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
}

fn ensure_directory(path: &Path) -> io::Result<()> {
    if ignore_missing(fs::symlink_metadata(path))?.is_some_and(|metadata| !metadata.is_dir()) {
        return Err(io::Error::other("诊断日志目录不是实际目录"));
    }
    Ok(())
}

fn regular_file(file: File) -> io::Result<File> {
    if file.metadata()?.is_file() {
        Ok(file)
    } else {
        Err(io::Error::other("诊断日志路径不是普通文件"))
    }
}

fn ignore_missing<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn record_line(record: &Value) -> Vec<u8> {
    let mut bytes = serde_json::to_vec(record).expect("JSON Value serializes");
    if bytes.len() as u64 >= MAX_LOG_BYTES {
        bytes = format!(
            r#"{{"at":{},"event":"oversized-log-record"}}"#,
            now_millis()
        )
        .into_bytes();
    }
    bytes.push(b'\n');
    bytes
}

/// 子进程文本可能是 JSON，也可能是带凭证头的普通 stderr。
fn child_line(line: &str, redactor: &Redactor) -> String {
    match serde_json::from_str::<Value>(line) {
        Ok(mut value @ (Value::Object(_) | Value::Array(_))) => {
            sanitize(&mut value, redactor);
            value.to_string()
        }
        _ => redact_text(line, redactor),
    }
}

fn redact_text(text: &str, redactor: &Redactor) -> String {
    let lower = text.to_ascii_lowercase();
    if lower.contains("authorization:") || lower.contains("x-api-key:") {
        REDACTED.into()
    } else {
        redactor.redact(text)
    }
}

fn sanitize(value: &mut Value, redactor: &Redactor) {
    match value {
        Value::Object(fields) => {
            for (key, mut value) in std::mem::take(fields) {
                if is_secret_field(&key) {
                    value = Value::String(REDACTED.into());
                } else {
                    sanitize(&mut value, redactor);
                }
                fields.insert(redactor.redact(&key), value);
            }
        }
        Value::Array(items) => sanitize_array(items, redactor),
        Value::String(text) => *text = redact_text(text, redactor),
        _ => {}
    }
}

fn sanitize_array(items: &mut [Value], redactor: &Redactor) {
    match items {
        [Value::String(name), value] if is_secret_field(name) => {
            *name = redactor.redact(name);
            *value = Value::String(REDACTED.into());
        }
        _ => items.iter_mut().for_each(|item| sanitize(item, redactor)),
    }
}

fn is_secret_field(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().replace(['-', '_'], "").as_str(),
        "authorization"
            | "proxyauthorization"
            | "xapikey"
            | "apikey"
            | "token"
            | "accesstoken"
            | "refreshtoken"
            | "relaytoken"
            | "tooloutputtoken"
            | "readtoken"
            | "password"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    const DAY: Duration = Duration::from_secs(86_400);

    fn record(at: SystemTime, event: &str) -> String {
        let at = at
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        format!("{}\n", serde_json::json!({ "at": at, "event": event }))
    }

    fn staging(path: &Path) -> PathBuf {
        PathBuf::from(format!("{}.retain", path.display()))
    }

    #[test]
    fn pruning_rewrites_only_changed_files_privately_and_keeps_their_age_bound() {
        let data = tempfile::tempdir().unwrap();
        let logs = Logs::new(data.path());
        logs.host.prepare().unwrap();
        // 毫秒整点：恰好七天的记录仍在保留期内。
        let now = SystemTime::UNIX_EPOCH + Duration::from_millis(now_millis() as u64);
        let changed = logs.host.archive(1);
        let recent = record(now - RETENTION, "boundary") + "undated\n";
        fs::write(&changed, record(now - 8 * DAY, "old") + &recent).unwrap();
        let written = now - 2 * DAY;
        File::options()
            .write(true)
            .open(&changed)
            .unwrap()
            .set_modified(written)
            .unwrap();
        fs::write(staging(&changed), b"interrupted rewrite").unwrap();
        let unchanged = logs.host.archive(2);
        fs::write(&unchanged, record(now - 2 * DAY, "kept")).unwrap();
        let unchanged_inode = fs::metadata(&unchanged).unwrap().ino();

        logs.host.prune(now).unwrap();

        let metadata = fs::metadata(&changed).unwrap();
        assert_eq!(fs::read_to_string(&changed).unwrap(), recent);
        assert_eq!(
            metadata.permissions().mode() & 0o777,
            0o600,
            "a rewritten log stays private"
        );
        assert_eq!(
            metadata.modified().unwrap(),
            written,
            "undated rows keep the original write time as their age bound"
        );
        assert!(!staging(&changed).exists());
        assert_eq!(
            fs::metadata(&unchanged).unwrap().ino(),
            unchanged_inode,
            "a log without expired records is not rewritten"
        );
    }

    #[test]
    fn pruning_neither_follows_a_special_archive_nor_replaces_a_log_it_cannot_stage() {
        let data = tempfile::tempdir().unwrap();
        let logs = Logs::new(data.path());
        logs.host.prepare().unwrap();
        let now = SystemTime::now();
        let expired = record(now - 8 * DAY, "old") + &record(now, "new");
        let outside = data.path().join("outside.log");
        fs::write(&outside, &expired).unwrap();
        std::os::unix::fs::symlink(&outside, logs.host.archive(1)).unwrap();
        let active = logs.gateway.path();
        fs::write(active, &expired).unwrap();
        fs::create_dir(staging(active)).unwrap();

        assert!(logs.host.prune(now).is_err());
        assert!(logs.gateway.prune(now).is_err());

        assert_eq!(fs::read_to_string(&outside).unwrap(), expired);
        assert!(
            fs::symlink_metadata(logs.host.archive(1))
                .unwrap()
                .is_symlink()
        );
        assert_eq!(fs::read_to_string(active).unwrap(), expired);
    }

    #[test]
    fn a_record_that_would_overflow_the_log_rotates_it_first() {
        let data = tempfile::tempdir().unwrap();
        let logs = Logs::new(data.path());
        logs.host.prepare().unwrap();
        File::options()
            .write(true)
            .open(logs.host.path())
            .unwrap()
            .set_len(MAX_LOG_BYTES)
            .unwrap();

        logs.host
            .append(serde_json::json!({ "at": 1, "event": "next" }), true)
            .unwrap();

        assert_eq!(
            fs::metadata(logs.host.archive(1)).unwrap().len(),
            MAX_LOG_BYTES
        );
        assert_eq!(
            fs::read_to_string(logs.host.path()).unwrap(),
            "{\"at\":1,\"event\":\"next\"}\n"
        );
    }

    /// 一个文件清理不了（不跟随、不替换）不能让同一日志的其余归档也不再清理。
    #[test]
    fn a_file_pruning_cannot_handle_does_not_stop_the_other_archives() {
        let data = tempfile::tempdir().unwrap();
        let logs = Logs::new(data.path());
        logs.host.prepare().unwrap();
        let now = SystemTime::now();
        let outside = data.path().join("outside.log");
        fs::write(&outside, record(now - 8 * DAY, "old")).unwrap();
        std::os::unix::fs::symlink(&outside, logs.host.archive(1)).unwrap();
        let later = logs.host.archive(3);
        fs::write(&later, record(now - 8 * DAY, "old") + &record(now, "new")).unwrap();

        assert!(
            logs.host.prune(now).is_err(),
            "the failure is still reported"
        );

        assert_eq!(
            fs::read_to_string(&later).unwrap(),
            record(now, "new"),
            "archives after the one that failed were left unpruned"
        );
        assert!(
            fs::symlink_metadata(logs.host.archive(1))
                .unwrap()
                .is_symlink()
        );
    }
}
