//! 本机诊断日志（票 21、74）。一个进程类别共用一把锁，轮转与写入使用同一条路径。

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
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

/// 周期清理只在宿主仍持有数据区时发生，不因低日志量而等待轮转。
pub(crate) fn maintain_retention(area: &Arc<AppDataArea>) {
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
            let logs = area.logs();
            let now = SystemTime::now();
            for log in [&logs.host, &logs.gateway, &logs.supervisor] {
                let _writing = unpoisoned(&log.writing);
                if let Err(error) = log.prune(now) {
                    eprintln!("[durio] 无法清理过期日志 {}：{error}", log.path().display());
                }
            }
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
        self.prune(SystemTime::now())?;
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
        let mut file = self.open()?;
        if file.metadata()?.len().saturating_add(bytes.len() as u64) > MAX_LOG_BYTES {
            drop(file);
            self.rotate()?;
            file = self.open()?;
        }
        file.write_all(bytes)?;
        if durable {
            file.sync_all()?;
            File::open(
                self.path
                    .parent()
                    .expect("diagnostic logs have a directory"),
            )?
            .sync_all()?;
        }
        Ok(())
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
        ensure_directory(
            self.path
                .parent()
                .expect("diagnostic logs have a directory"),
        )?;
        for index in 0..=MAX_ARCHIVES {
            let path = self.archive(index);
            let modified = ignore_missing(fs::symlink_metadata(&path))?
                .map(|meta| meta.modified())
                .transpose()?;
            if modified
                .and_then(|at| now.duration_since(at).ok())
                .is_some_and(|age| age > RETENTION)
            {
                ignore_missing(fs::remove_file(path))?;
            }
        }
        Ok(())
    }

    fn rotate(&self) -> io::Result<()> {
        self.prune(SystemTime::now())?;
        ignore_missing(fs::remove_file(self.archive(MAX_ARCHIVES)))?;
        for index in (0..MAX_ARCHIVES).rev() {
            ignore_missing(fs::rename(self.archive(index), self.archive(index + 1)))?;
        }
        Ok(())
    }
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
