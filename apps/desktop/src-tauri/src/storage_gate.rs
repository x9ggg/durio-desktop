//! 统一存储错误分类器、多卷 `statfs` 预检与全局 `StorageFullGate`（票 171、父规格 170 契约 A §1）。
//!
//! - 单源分类：`StorageErrorKind::{DiskFull, Corruption, IoOther}` 贯穿启动、核心库、Blob 库、中继、
//!   批次结算、完整备份与控制入口。
//!   - `SQLITE_FULL`（code 13）与具可验证 `ENOSPC`/`StorageFull` OS 根因的 `SQLITE_IOERR_WRITE`
//!     归类为 `DiskFull`（一般 `SQLITE_IOERR_WRITE` 绝不盲目判作满盘）。
//!   - `SQLITE_CORRUPT` / `SQLITE_NOTADB` 归类为 `Corruption`。
//! - 多卷轻量预检：按真实写入目标卷（应用数据区卷、Workspace 卷、外部备份目标父目录卷）核验
//!   可用空间不低于单源常量 [`STORAGE_LOW_FREE_BYTES`]（256 MiB）。
//! - 全局门禁：`StorageFullGate` 维护受影响卷集合、触发来源、`generation` 与触发时间，经叶子锁
//!   发出 `UiEvent::StorageFull`；「重新检测」确认全部受影响卷恢复后才解封，且绝不自动重放旧动作。

use std::error::Error as StdError;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use durio_platform::{SystemVolumeSpace, VolumeSpace, VolumeSpaceProbe};
use durio_protocol::app::{
    AffectedStorageVolume, StorageFullSnapshot, StorageFullSource, StorageFullState,
    StorageVolumeRole,
};

use crate::data_area::AppDataArea;
use crate::shared::{now_millis, unpoisoned};

pub(crate) mod quarantine;
pub(crate) use quarantine::RevocationQuarantine;

/// 宿主唯一低空间预检阈值常量（256 MiB；票 171）。
pub const STORAGE_LOW_FREE_BYTES: u64 = 256 * 1024 * 1024;

/// 存储错误的单源结构化分类（票 171）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageErrorKind {
    DiskFull,
    Corruption,
    IoOther,
}

/// 判断 `std::io::Error` 是否属于空间耗尽（`StorageFull` 或 `ENOSPC`），并沿错误源链核验。
pub fn classify_io_error(err: &io::Error) -> StorageErrorKind {
    if is_io_disk_full(err) {
        StorageErrorKind::DiskFull
    } else {
        StorageErrorKind::IoOther
    }
}

fn is_io_disk_full(err: &io::Error) -> bool {
    if err.kind() == io::ErrorKind::StorageFull || err.raw_os_error() == Some(libc::ENOSPC) {
        return true;
    }
    if let Some(inner) = err.get_ref()
        && error_or_source_is_disk_full(inner)
    {
        return true;
    }
    error_source_is_disk_full(err)
}

fn error_or_source_is_disk_full(err: &(dyn StdError + 'static)) -> bool {
    if let Some(io_err) = err.downcast_ref::<io::Error>()
        && is_io_disk_full(io_err)
    {
        return true;
    }
    error_source_is_disk_full(err)
}

fn error_source_is_disk_full(err: &(dyn StdError + 'static)) -> bool {
    let mut current = err.source();
    while let Some(source) = current {
        if let Some(io_err) = source.downcast_ref::<io::Error>()
            && is_io_disk_full(io_err)
        {
            return true;
        }
        current = source.source();
    }
    false
}

/// 读取活动 SQLite 连接上最近一次 OS errno；为 0 时返回 `None`。
pub fn sqlite_system_errno(conn: &rusqlite::Connection) -> Option<i32> {
    // SAFETY: `conn.handle()` 是有效 `sqlite3*` 连接句柄；`sqlite3_system_errno` 只读查询最近 OS errno。
    let errno = unsafe { rusqlite::ffi::sqlite3_system_errno(conn.handle()) };
    (errno != 0).then_some(errno)
}

/// 仅凭 `rusqlite::Error`（不含活动连接句柄）的统一错误分类。
pub fn classify_sqlite_error(err: &rusqlite::Error) -> StorageErrorKind {
    classify_sqlite_error_with_os(err, None)
}

/// 结合活动连接最近 OS errno 的统一 SQLite 错误分类。
pub fn classify_sqlite_error_on_conn(
    conn: &rusqlite::Connection,
    err: &rusqlite::Error,
) -> StorageErrorKind {
    classify_sqlite_error_with_os(err, sqlite_system_errno(conn))
}

/// 统一 SQLite 错误分类器：
/// - `SQLITE_CORRUPT` / `SQLITE_NOTADB` → `Corruption`
/// - `SQLITE_FULL`（code 13）或带可验证 `ENOSPC`/`StorageFull` OS 根因的 `SQLITE_IOERR_WRITE` → `DiskFull`
/// - 其余（含无 `ENOSPC` 根因的一般 `SQLITE_IOERR_WRITE`）→ `IoOther`
pub fn classify_sqlite_error_with_os(
    err: &rusqlite::Error,
    os_errno: Option<i32>,
) -> StorageErrorKind {
    match err.sqlite_error() {
        Some(ffi_err) if is_corruption_code(ffi_err.code) => StorageErrorKind::Corruption,
        Some(ffi_err) if sqlite_disk_full_source_for_ffi(*ffi_err, err, os_errno).is_some() => {
            StorageErrorKind::DiskFull
        }
        _ if error_source_is_disk_full(err) => StorageErrorKind::DiskFull,
        _ => StorageErrorKind::IoOther,
    }
}

fn is_corruption_code(code: rusqlite::ErrorCode) -> bool {
    matches!(
        code,
        rusqlite::ErrorCode::DatabaseCorrupt | rusqlite::ErrorCode::NotADatabase
    )
}

/// 若 SQLite 错误属于 `DiskFull`，返回精确触发来源（`SqliteFull` 或 `Enospc`）。
pub fn sqlite_disk_full_source(
    err: &rusqlite::Error,
    os_errno: Option<i32>,
) -> Option<StorageFullSource> {
    if let Some(ffi_err) = err.sqlite_error() {
        return sqlite_disk_full_source_for_ffi(*ffi_err, err, os_errno);
    }
    error_source_is_disk_full(err).then_some(StorageFullSource::Enospc)
}

fn sqlite_disk_full_source_for_ffi(
    ffi_err: rusqlite::ffi::Error,
    err: &rusqlite::Error,
    os_errno: Option<i32>,
) -> Option<StorageFullSource> {
    let primary = ffi_err.extended_code & 0xFF;
    if ffi_err.code == rusqlite::ErrorCode::DiskFull || primary == rusqlite::ffi::SQLITE_FULL {
        return Some(StorageFullSource::SqliteFull);
    }
    if ffi_err.extended_code == rusqlite::ffi::SQLITE_IOERR_WRITE
        && (os_errno == Some(libc::ENOSPC) || error_source_is_disk_full(err))
    {
        return Some(StorageFullSource::Enospc);
    }
    None
}

/// 从活动 SQLite 连接读取最近一次错误码，判定是否属于 `DiskFull`（供 `Drop` 兜底观测使用）。
pub fn read_sqlite_disk_full(conn: &rusqlite::Connection) -> Option<(StorageFullSource, String)> {
    // SAFETY: `conn.handle()` 返回当前连接有效的 `sqlite3*` 句柄；只读读取错误码与错误消息并拷贝为 `String`。
    unsafe {
        let handle = conn.handle();
        let extended = rusqlite::ffi::sqlite3_extended_errcode(handle);
        let primary = extended & 0xFF;
        let source = if primary == rusqlite::ffi::SQLITE_FULL {
            Some(StorageFullSource::SqliteFull)
        } else if extended == rusqlite::ffi::SQLITE_IOERR_WRITE
            && rusqlite::ffi::sqlite3_system_errno(handle) == libc::ENOSPC
        {
            Some(StorageFullSource::Enospc)
        } else {
            None
        }?;
        let msg_ptr = rusqlite::ffi::sqlite3_errmsg(handle);
        let msg = if msg_ptr.is_null() {
            format!("SQLite disk full error code {extended}")
        } else {
            std::ffi::CStr::from_ptr(msg_ptr)
                .to_string_lossy()
                .into_owned()
        };
        Some((source, msg))
    }
}

/// 启动阶段读取或核对时，判断是否属于底层存储 I/O 或临时不可访问错误（非结构损坏、非版本值非法）。
pub fn is_sqlite_io_or_busy(err: &rusqlite::Error) -> bool {
    matches!(
        err.sqlite_error().map(|e| e.extended_code & 0xFF),
        Some(
            rusqlite::ffi::SQLITE_IOERR
                | rusqlite::ffi::SQLITE_BUSY
                | rusqlite::ffi::SQLITE_LOCKED
                | rusqlite::ffi::SQLITE_PROTOCOL
                | rusqlite::ffi::SQLITE_NOMEM
        )
    )
}

#[derive(Default)]
struct GateInner {
    generation: u64,
    state: Option<StorageFullState>,
}

/// 全局磁盘空间不足门禁（票 171）：
/// - 叶子锁约定：持 `inner`/`notify` 锁期间绝不回调 `CoreStore`、`Lifecycle`、`DispatchGate` 或外部闭包。
/// - 激活期间阻断新写入与新模型调用；放行停止与撤权控制。
pub struct StorageFullGate {
    area: Arc<AppDataArea>,
    probe: Mutex<Arc<dyn VolumeSpaceProbe>>,
    threshold: u64,
    inner: Mutex<GateInner>,
    notify: Mutex<Option<crate::buffers::Notify>>,
}

impl StorageFullGate {
    pub fn new(area: Arc<AppDataArea>) -> Self {
        Self {
            area,
            probe: Mutex::new(Arc::new(SystemVolumeSpace)),
            threshold: STORAGE_LOW_FREE_BYTES,
            inner: Mutex::default(),
            notify: Mutex::default(),
        }
    }

    #[cfg(test)]
    pub fn with_probe(
        area: Arc<AppDataArea>,
        probe: Arc<dyn VolumeSpaceProbe>,
        threshold: u64,
    ) -> Self {
        Self {
            area,
            probe: Mutex::new(probe),
            threshold,
            inner: Mutex::default(),
            notify: Mutex::default(),
        }
    }

    #[cfg(test)]
    pub fn set_probe_for_test(&self, probe: Arc<dyn VolumeSpaceProbe>) {
        *unpoisoned(&self.probe) = probe;
    }

    pub fn app_data_root(&self) -> &Path {
        self.area.root()
    }

    fn current_probe(&self) -> Arc<dyn VolumeSpaceProbe> {
        unpoisoned(&self.probe).clone()
    }

    /// 便捷预检：仅检查应用数据区卷（并继承已激活门禁状态）。
    pub fn preflight_app_data(&self) -> Result<(), String> {
        self.preflight(&[(self.area.root(), StorageVolumeRole::AppData)])
    }

    /// 若当前已处于磁盘空间不足门禁状态，返回统一阻断文案。
    pub fn blocking_message_if_active(&self) -> Option<String> {
        self.active_state().map(|state| blocking_message(&state))
    }

    /// 挂载前端通知回调；若挂载前启动预检已触发门禁，立即推送当前快照。
    pub fn attach_notify(&self, notify: crate::buffers::Notify) {
        *unpoisoned(&self.notify) = Some(notify.clone());
        let snapshot = self.snapshot();
        if snapshot.state.is_some() {
            notify(crate::run_manager::UiEvent::StorageFull(snapshot));
        }
    }

    pub fn snapshot(&self) -> StorageFullSnapshot {
        let inner = unpoisoned(&self.inner);
        StorageFullSnapshot {
            generation: inner.generation,
            state: inner.state.clone(),
        }
    }

    #[allow(dead_code)]
    pub fn is_active(&self) -> bool {
        unpoisoned(&self.inner).state.is_some()
    }

    pub fn active_state(&self) -> Option<StorageFullState> {
        unpoisoned(&self.inner).state.clone()
    }

    /// 多卷轻量预检：分别核验每个真实目标路径所在卷的可用空间。
    /// 任一卷低于阈值即激活（或追加到）全局 `StorageFullGate` 并拒绝；门禁已激活时同样拒绝，直到用户重新检测通过。
    pub fn preflight(&self, targets: &[(&Path, StorageVolumeRole)]) -> Result<(), String> {
        let low = self.probe_low_volumes(targets);
        if !low.is_empty() {
            let detail = summarize_low_volumes(&low, self.threshold);
            let state = self.trip(StorageFullSource::Preflight, low, detail);
            return Err(blocking_message(&state));
        }
        if let Some(existing) = self.active_state() {
            return Err(blocking_message(&existing));
        }
        Ok(())
    }

    /// 真实写入遭遇 `DiskFull`（`SQLITE_FULL` 或 `ENOSPC`）时触发或更新全局门禁。
    pub fn record_disk_full(
        &self,
        source: StorageFullSource,
        path: &Path,
        role: StorageVolumeRole,
        detail: impl Into<String>,
    ) -> StorageFullState {
        let volume = self.describe_volume(path, role);
        self.trip(source, vec![volume], detail.into())
    }

    /// 观测 `std::io::Error`：命中 `DiskFull` 时自动触发 `StorageFullGate`。
    pub fn observe_io_error(
        &self,
        err: &io::Error,
        path: &Path,
        role: StorageVolumeRole,
        context: &str,
    ) -> StorageErrorKind {
        let kind = classify_io_error(err);
        if kind == StorageErrorKind::DiskFull {
            self.record_disk_full(
                StorageFullSource::Enospc,
                path,
                role,
                format!("{context}：{err}"),
            );
        }
        kind
    }

    /// 观测面向指定目标卷的 SQLite 错误（例如 `VACUUM INTO` 写往外部备份目标卷）。
    pub fn observe_sqlite_error_on(
        &self,
        conn: Option<&rusqlite::Connection>,
        err: &rusqlite::Error,
        path: &Path,
        role: StorageVolumeRole,
        context: &str,
    ) -> StorageErrorKind {
        let os_errno = conn.and_then(sqlite_system_errno);
        self.observe_sqlite_error_on_with_os(os_errno, err, path, role, context)
    }

    /// 结合在回滚／释放前捕获的 `sqlite3_system_errno` 观测核心库 SQLite 错误（票 171）。
    pub fn observe_sqlite_error_with_os(
        &self,
        os_errno: Option<i32>,
        err: &rusqlite::Error,
        context: &str,
    ) -> StorageErrorKind {
        self.observe_sqlite_error_on_with_os(
            os_errno,
            err,
            self.area.root(),
            StorageVolumeRole::AppData,
            context,
        )
    }

    /// 结合已捕获的 `sqlite3_system_errno` 观测面向指定目标卷的 SQLite 错误。
    pub fn observe_sqlite_error_on_with_os(
        &self,
        os_errno: Option<i32>,
        err: &rusqlite::Error,
        path: &Path,
        role: StorageVolumeRole,
        context: &str,
    ) -> StorageErrorKind {
        let kind = classify_sqlite_error_with_os(err, os_errno);
        if kind == StorageErrorKind::DiskFull {
            let source =
                sqlite_disk_full_source(err, os_errno).unwrap_or(StorageFullSource::SqliteFull);
            self.record_disk_full(source, path, role, format!("{context}：{err}"));
        }
        kind
    }

    /// 用户主动重新检测：核验全部受影响卷（并始终包含应用数据区卷）均已恢复安全空间且可写时才解封；
    /// 绝不自动重放此前被拒或失败的任何动作。
    pub fn recheck(&self) -> StorageFullSnapshot {
        let (tracked, prior_source) = {
            let inner = unpoisoned(&self.inner);
            let Some(state) = inner.state.as_ref() else {
                return StorageFullSnapshot {
                    generation: inner.generation,
                    state: None,
                };
            };
            (state.volumes.clone(), state.source)
        };
        let still_affected = self.recheck_volumes(&tracked, prior_source);
        let snapshot = {
            let mut inner = unpoisoned(&self.inner);
            inner.generation = inner.generation.saturating_add(1);
            let generation = inner.generation;
            inner.state = if still_affected.is_empty() {
                None
            } else {
                let detail = summarize_low_volumes(&still_affected, self.threshold);
                Some(StorageFullState {
                    generation,
                    source: prior_source,
                    volumes: still_affected,
                    detail,
                    triggered_at: now_millis(),
                })
            };
            StorageFullSnapshot {
                generation,
                state: inner.state.clone(),
            }
        };
        self.emit(snapshot.clone());
        snapshot
    }

    fn probe_low_volumes(
        &self,
        targets: &[(&Path, StorageVolumeRole)],
    ) -> Vec<AffectedStorageVolume> {
        let probe = self.current_probe();
        let mut low = Vec::new();
        for &(path, role) in targets {
            match probe.volume_space(path) {
                Ok(space) if space.available_bytes < self.threshold => {
                    low.push(affected_from_space(path, role, space, self.threshold));
                }
                Err(err) if classify_io_error(&err) == StorageErrorKind::DiskFull => {
                    low.push(fallback_affected(path, role, self.threshold));
                }
                _ => {}
            }
        }
        low
    }

    fn recheck_volumes(
        &self,
        tracked: &[AffectedStorageVolume],
        prior_source: StorageFullSource,
    ) -> Vec<AffectedStorageVolume> {
        let mut checks: Vec<(PathBuf, StorageVolumeRole)> = tracked
            .iter()
            .map(|v| (PathBuf::from(&v.path), v.role))
            .collect();
        let app_root = self.area.root().to_path_buf();
        if !checks
            .iter()
            .any(|(_, role)| *role == StorageVolumeRole::AppData)
        {
            checks.push((app_root.clone(), StorageVolumeRole::AppData));
        }

        let mut remaining = Vec::new();
        for (path, role) in &checks {
            if let Some(still) = self.recheck_single(path, *role) {
                merge_volume(&mut remaining, still);
            }
        }
        if remaining.is_empty()
            && matches!(
                prior_source,
                StorageFullSource::SqliteFull | StorageFullSource::Enospc
            )
            && let Err(err) = probe_app_data_writable(&app_root)
            && classify_io_error(&err) == StorageErrorKind::DiskFull
        {
            merge_volume(
                &mut remaining,
                self.describe_volume(&app_root, StorageVolumeRole::AppData),
            );
        }
        remaining
    }

    fn recheck_single(
        &self,
        path: &Path,
        role: StorageVolumeRole,
    ) -> Option<AffectedStorageVolume> {
        match self.current_probe().volume_space(path) {
            Ok(space) if space.available_bytes < self.threshold => {
                Some(affected_from_space(path, role, space, self.threshold))
            }
            Ok(_) => None,
            Err(err)
                if role == StorageVolumeRole::ExternalBackup
                    && err.kind() == io::ErrorKind::NotFound =>
            {
                // 外部备份目标卷已安全移除／卸载，不再永久阻断主工作台。
                None
            }
            Err(_) => Some(fallback_affected(path, role, self.threshold)),
        }
    }

    fn describe_volume(&self, path: &Path, role: StorageVolumeRole) -> AffectedStorageVolume {
        match self.current_probe().volume_space(path) {
            Ok(space) => affected_from_space(path, role, space, self.threshold),
            Err(_) => fallback_affected(path, role, self.threshold),
        }
    }

    fn trip(
        &self,
        source: StorageFullSource,
        incoming: Vec<AffectedStorageVolume>,
        detail: String,
    ) -> StorageFullState {
        let snapshot = {
            let mut inner = unpoisoned(&self.inner);
            inner.generation = inner.generation.saturating_add(1);
            let generation = inner.generation;
            let mut volumes = inner
                .state
                .as_ref()
                .map(|existing| existing.volumes.clone())
                .unwrap_or_default();
            for volume in incoming {
                merge_volume(&mut volumes, volume);
            }
            let state = StorageFullState {
                generation,
                source,
                volumes,
                detail,
                triggered_at: now_millis(),
            };
            inner.state = Some(state.clone());
            StorageFullSnapshot {
                generation,
                state: Some(state),
            }
        };
        let state = snapshot.state.clone().expect("刚置位的门禁状态存在");
        self.log_trip(&state);
        self.emit(snapshot);
        state
    }

    fn log_trip(&self, state: &StorageFullState) {
        let record = serde_json::json!({
            "at": state.triggered_at,
            "event": "storage-full-gate",
            "generation": state.generation,
            "source": state.source,
            "volumes": state.volumes,
            "detail": state.detail,
        });
        let _ = crate::host::append_host_log(&self.area, record);
    }

    fn emit(&self, snapshot: StorageFullSnapshot) {
        let notify = unpoisoned(&self.notify).clone();
        if let Some(notify) = notify {
            notify(crate::run_manager::UiEvent::StorageFull(snapshot));
        }
    }
}

fn affected_from_space(
    path: &Path,
    role: StorageVolumeRole,
    space: VolumeSpace,
    threshold: u64,
) -> AffectedStorageVolume {
    AffectedStorageVolume {
        volume_id: space.volume_id,
        mount_point: space.mount_point,
        path: path.display().to_string(),
        role,
        available_bytes: space.available_bytes,
        required_free_bytes: threshold,
    }
}

fn fallback_affected(
    path: &Path,
    role: StorageVolumeRole,
    threshold: u64,
) -> AffectedStorageVolume {
    let display = path.display().to_string();
    AffectedStorageVolume {
        volume_id: format!("path:{display}"),
        mount_point: display.clone(),
        path: display,
        role,
        available_bytes: 0,
        required_free_bytes: threshold,
    }
}

fn merge_volume(volumes: &mut Vec<AffectedStorageVolume>, incoming: AffectedStorageVolume) {
    if let Some(existing) = volumes
        .iter_mut()
        .find(|v| v.role == incoming.role && v.volume_id == incoming.volume_id)
    {
        *existing = incoming;
    } else {
        volumes.push(incoming);
    }
}

fn probe_app_data_writable(dir: &Path) -> io::Result<()> {
    let probe = dir.join(".durio-space-probe.tmp");
    let result = (|| {
        let mut file = std::fs::File::create(&probe)?;
        file.write_all(b"ok")?;
        file.sync_all()
    })();
    let _ = std::fs::remove_file(&probe);
    result
}

fn summarize_low_volumes(volumes: &[AffectedStorageVolume], threshold: u64) -> String {
    let mib = threshold / (1024 * 1024);
    let names: Vec<String> = volumes
        .iter()
        .map(|v| format!("{}（{}）", role_label(v.role), v.mount_point))
        .collect();
    format!("{} 可用空间低于 {mib} MiB 安全阈值", names.join("、"))
}

fn role_label(role: StorageVolumeRole) -> &'static str {
    match role {
        StorageVolumeRole::AppData => "应用数据区卷",
        StorageVolumeRole::Workspace => "工作目录卷",
        StorageVolumeRole::ExternalBackup => "外部备份目标卷",
    }
}

/// 阻断新动作时返回给调用方的统一错误文案。
pub fn blocking_message(state: &StorageFullState) -> String {
    format!(
        "磁盘空间不足，已暂停新写入与新任务（{}）；请释放空间后点击顶部横幅「重新检测」",
        state.detail
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqlite_and_io_error_classification_is_strictly_mutually_exclusive() {
        // 1. SQLITE_FULL (code 13) -> DiskFull
        let sqlite_full = rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error {
                code: rusqlite::ErrorCode::DiskFull,
                extended_code: rusqlite::ffi::SQLITE_FULL,
            },
            Some("database or disk is full".into()),
        );
        assert_eq!(
            classify_sqlite_error(&sqlite_full),
            StorageErrorKind::DiskFull
        );
        assert_eq!(
            sqlite_disk_full_source(&sqlite_full, None),
            Some(StorageFullSource::SqliteFull)
        );

        // 2. SQLITE_IOERR_WRITE with verifiable ENOSPC -> DiskFull (Enospc)
        let ioerr_write = rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error {
                code: rusqlite::ErrorCode::SystemIoFailure,
                extended_code: rusqlite::ffi::SQLITE_IOERR_WRITE,
            },
            Some("disk I/O error".into()),
        );
        assert_eq!(
            classify_sqlite_error_with_os(&ioerr_write, Some(libc::ENOSPC)),
            StorageErrorKind::DiskFull
        );
        assert_eq!(
            sqlite_disk_full_source(&ioerr_write, Some(libc::ENOSPC)),
            Some(StorageFullSource::Enospc)
        );

        // 3. SQLITE_IOERR_WRITE WITHOUT verifiable ENOSPC (EIO or None) -> IoOther (never blindly DiskFull!)
        assert_eq!(
            classify_sqlite_error_with_os(&ioerr_write, None),
            StorageErrorKind::IoOther
        );
        assert_eq!(
            classify_sqlite_error_with_os(&ioerr_write, Some(libc::EIO)),
            StorageErrorKind::IoOther
        );
        assert_eq!(sqlite_disk_full_source(&ioerr_write, Some(libc::EIO)), None);

        // 4. SQLITE_CORRUPT and SQLITE_NOTADB -> Corruption (never DiskFull!)
        let corrupt = rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error {
                code: rusqlite::ErrorCode::DatabaseCorrupt,
                extended_code: rusqlite::ffi::SQLITE_CORRUPT,
            },
            Some("database disk image is malformed".into()),
        );
        let not_a_db = rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error {
                code: rusqlite::ErrorCode::NotADatabase,
                extended_code: rusqlite::ffi::SQLITE_NOTADB,
            },
            Some("file is not a database".into()),
        );
        assert_eq!(
            classify_sqlite_error(&corrupt),
            StorageErrorKind::Corruption
        );
        assert_eq!(
            classify_sqlite_error(&not_a_db),
            StorageErrorKind::Corruption
        );
        assert_eq!(
            classify_sqlite_error_with_os(&corrupt, Some(libc::ENOSPC)),
            StorageErrorKind::Corruption
        );

        // 5. std::io::Error ENOSPC / StorageFull -> DiskFull; EIO / PermissionDenied -> IoOther
        assert_eq!(
            classify_io_error(&io::Error::from_raw_os_error(libc::ENOSPC)),
            StorageErrorKind::DiskFull
        );
        assert_eq!(
            classify_io_error(&io::Error::from(io::ErrorKind::StorageFull)),
            StorageErrorKind::DiskFull
        );
        assert_eq!(
            classify_io_error(&io::Error::other(io::Error::from_raw_os_error(
                libc::ENOSPC
            ))),
            StorageErrorKind::DiskFull
        );
        assert_eq!(
            classify_io_error(&io::Error::from_raw_os_error(libc::EIO)),
            StorageErrorKind::IoOther
        );
        assert_eq!(
            classify_io_error(&io::Error::from(io::ErrorKind::PermissionDenied)),
            StorageErrorKind::IoOther
        );
    }

    #[test]
    fn multi_volume_preflight_tracks_affected_volumes_increments_generation_and_clears_only_when_all_recover()
     {
        use std::sync::atomic::{AtomicU64, Ordering};

        let data = tempfile::tempdir().unwrap();
        let ws = tempfile::tempdir().unwrap();
        let backup = tempfile::tempdir().unwrap();
        let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());

        let app_free = Arc::new(AtomicU64::new(STORAGE_LOW_FREE_BYTES + 1024));
        let ws_free = Arc::new(AtomicU64::new(64 * 1024 * 1024));
        let backup_free = Arc::new(AtomicU64::new(32 * 1024 * 1024));

        let (app_p, ws_p, backup_p) = (
            data.path().to_path_buf(),
            ws.path().to_path_buf(),
            backup.path().to_path_buf(),
        );
        let (a_ref, w_ref, b_ref) = (app_free.clone(), ws_free.clone(), backup_free.clone());
        let probe: Arc<dyn VolumeSpaceProbe> = Arc::new(move |path: &Path| {
            let (vol, mount, avail) = if path.starts_with(&ws_p) {
                ("vol-ws", "/Volumes/Workspace", w_ref.load(Ordering::SeqCst))
            } else if path.starts_with(&backup_p) {
                (
                    "vol-backup",
                    "/Volumes/Backup",
                    b_ref.load(Ordering::SeqCst),
                )
            } else if path.starts_with(&app_p) {
                (
                    "vol-app",
                    "/System/Volumes/Data",
                    a_ref.load(Ordering::SeqCst),
                )
            } else {
                ("vol-other", "/", STORAGE_LOW_FREE_BYTES * 4)
            };
            Ok(VolumeSpace {
                volume_id: vol.into(),
                mount_point: mount.into(),
                available_bytes: avail,
                total_bytes: 10 * 1024 * 1024 * 1024,
            })
        });

        let events = Arc::new(Mutex::new(Vec::<StorageFullSnapshot>::new()));
        let gate = StorageFullGate::with_probe(area, probe, STORAGE_LOW_FREE_BYTES);
        let events_sink = events.clone();
        gate.attach_notify(Arc::new(move |ev| {
            if let crate::run_manager::UiEvent::StorageFull(snap) = ev {
                events_sink.lock().unwrap().push(snap);
            }
        }));

        // AppData alone passes initially.
        assert!(
            gate.preflight(&[(data.path(), StorageVolumeRole::AppData)])
                .is_ok()
        );
        assert!(!gate.is_active());

        // Workspace volume is low -> blocks and activates gate at generation 1.
        let err = gate
            .preflight(&[
                (data.path(), StorageVolumeRole::AppData),
                (ws.path(), StorageVolumeRole::Workspace),
            ])
            .unwrap_err();
        assert!(err.contains("工作目录卷"), "{err}");
        let snap1 = gate.snapshot();
        assert_eq!(snap1.generation, 1);
        assert_eq!(snap1.state.as_ref().unwrap().volumes.len(), 1);
        assert_eq!(
            snap1.state.as_ref().unwrap().volumes[0].role,
            StorageVolumeRole::Workspace
        );

        // External backup volume ALSO low -> merges into multi-volume list and increments generation to 2.
        assert!(
            gate.preflight(&[(backup.path(), StorageVolumeRole::ExternalBackup)])
                .is_err()
        );
        let snap2 = gate.snapshot();
        assert_eq!(snap2.generation, 2);
        assert_eq!(snap2.state.as_ref().unwrap().volumes.len(), 2);

        // Recover only Workspace: recheck must STILL keep gate active because ExternalBackup is still low.
        ws_free.store(STORAGE_LOW_FREE_BYTES * 2, Ordering::SeqCst);
        let snap3 = gate.recheck();
        assert_eq!(snap3.generation, 3);
        let state3 = snap3
            .state
            .as_ref()
            .expect("must stay active until all affected volumes recover");
        assert_eq!(state3.volumes.len(), 1);
        assert_eq!(state3.volumes[0].role, StorageVolumeRole::ExternalBackup);

        // Recover ExternalBackup too: recheck clears gate at generation 4.
        backup_free.store(STORAGE_LOW_FREE_BYTES * 2, Ordering::SeqCst);
        let snap4 = gate.recheck();
        assert_eq!(snap4.generation, 4);
        assert!(snap4.state.is_none());
        assert!(!gate.is_active());

        // UI received strictly monotonic generation snapshots 1, 2, 3, 4.
        let gens: Vec<u64> = events
            .lock()
            .unwrap()
            .iter()
            .map(|s| s.generation)
            .collect();
        assert_eq!(gens, vec![1, 2, 3, 4]);
    }
}
