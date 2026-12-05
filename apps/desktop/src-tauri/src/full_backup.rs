//! 完整备份、检验与从完整备份恢复（票 151；票 19 Q12／Q22）。
//!
//! - 备份创建：在用户选择的外部目录中建立 `.partial/` 暂存，持 `BlobStore::export_hold()` 冻结维护回收，
//!   以独立只读连接 `VACUUM INTO` 生成一致 `core.db` 快照，经 `blob_reference_columns_on()` 枚举全部此刻
//!   被引用的 Blob 并逐份 `get_verified()` 校验落盘（缺失或损坏的 Blob 如实记入 `missingBlobs`，绝不复制坏字节），
//!   写出 `manifest.json` 落盘后原子改名。绝不含钥匙串凭证、`providers.noindex/`、`index.noindex/`、
//!   `copies/`、`ledger/`、`backups/`、`replaced/`、`logs/`。
//! - 备份检验：纯只读校验目录边界、非符号链接、清单版本、相对路径防逃逸、`core.db` 文件头与 schema 版本防降级、
//!   SHA-256、`PRAGMA quick_check` 及全部声明 Blob 完整性，并结合钥匙串实时核查命名凭证引用（绝不暴露秘密明文）。
//! - 备份恢复：复用 `snapshot_restore::replace_core_from_partial` 原子移旁原 `core.db`（含 `-wal`/`-shm`/`-journal`）
//!   及 `providers.noindex/` 至 `replaced/core-<ms>[-corrupt]/`、写下 `RULES_PENDING` 标记，由重启自动完成迁移、
//!   全类账本重放（内容清理、彻底清除、项目清除、批准撤销、规则删除、模型服务撤权／删除）并停用剩余保存规则。

use std::collections::{BTreeSet, HashSet};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use durio_protocol::app::{
    BackupBlobGap, BackupCredentialRef, FullBackupCreated, FullBackupInspection,
    FullBackupRestoreOutcome, FullBackupRestoreRefusal, ModelServiceState, NotOpenedReason,
    SnapshotSchema,
};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::blob_store::{BlobStore, hex};
use crate::data_area::AppDataArea;
use crate::model_service::{ModelSources, credential_problem};
use crate::snapshot_restore::{copy_partial, header_version, replace_core_from_partial};
use crate::storage_gate::{StorageErrorKind, StorageFullGate, classify_io_error};
use crate::store::{
    ObservedReadOnlyConn, StoreCorruptionGate, blob_reference_columns_on, run_quick_check_on,
    service_state,
};
use crate::workspace::ProtectedDirs;

const FORMAT_VERSION: u32 = 1;
const MANIFEST_FILE: &str = "manifest.json";
const CORE_DB_FILE: &str = "core.db";

const EXCLUDED_ITEMS: [&str; 9] = [
    "登录钥匙串凭证（仅保留设置中的命名引用）",
    "providers.noindex/（Provider 私有状态，可丢弃）",
    "index.noindex/（可重建索引目录）",
    "copies/（受管临时副本）",
    "ledger/（撤销与清除账本，保留在应用数据区并在恢复后自动重放）",
    "backups/（迁移前快照）",
    "replaced/（历史恢复移旁目录）",
    "logs/（应用运行日志）",
    "jobs/（独立后台作业运行期脱离 socket、重连令牌与活作业登记）",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BackupManifest {
    format_version: u32,
    app_version: String,
    schema_version: u32,
    created_at: i64,
    core_db: ManifestCoreDb,
    blobs: Vec<ManifestBlob>,
    #[serde(default)]
    missing_blobs: Vec<BackupBlobGap>,
    #[serde(default)]
    excluded: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ManifestCoreDb {
    path: String,
    bytes: u64,
    sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ManifestBlob {
    id: String,
    path: String,
    bytes: u64,
}

struct ValidatedBackup {
    real_dir: PathBuf,
    core_db_path: PathBuf,
    manifest: BackupManifest,
    inspection: FullBackupInspection,
}

/// 已落盘的 `core.db.partial` 与补齐／修复后的 Blob 统计；交给原子移旁替换阶段使用。
pub(crate) struct PreparedRestore {
    backup_dir: String,
    partial: PathBuf,
    restored_blobs: u64,
    kept_blobs: u64,
    missing_blobs: Vec<BackupBlobGap>,
    credentials: Vec<BackupCredentialRef>,
}

impl PreparedRestore {
    /// 若在原子替换前因 Q6 拦截等原因取消恢复，清理已生成的 `core.db.partial`。
    pub(crate) fn discard(self) {
        let _ = std::fs::remove_file(&self.partial);
    }
}

/// 在用户选择的外部父目录 `parent_dir` 下创建一份带清单与 SHA-256 校验的完整备份。
#[cfg(test)]
pub fn create_backup(
    area: &AppDataArea,
    blobs: &BlobStore,
    protected: &ProtectedDirs,
    parent_dir: &Path,
    app_version: &str,
) -> Result<FullBackupCreated, String> {
    create_backup_observed(
        area,
        blobs,
        protected,
        parent_dir,
        app_version,
        None,
        None,
        None,
    )
}

/// 测试辅助：带 `ModelSources`（已知秘密防线 ③）创建完整备份。
#[cfg(test)]
pub fn create_backup_with_sources(
    area: &AppDataArea,
    blobs: &BlobStore,
    protected: &ProtectedDirs,
    parent_dir: &Path,
    app_version: &str,
    sources: &ModelSources,
) -> Result<FullBackupCreated, String> {
    create_backup_observed(
        area,
        blobs,
        protected,
        parent_dir,
        app_version,
        Some(sources),
        None,
        None,
    )
}

/// 测试辅助：带自定义 `StorageFullGate` 创建完整备份，验证多卷预检与外部卷真实 `ENOSPC`（票 171）。
#[cfg(test)]
pub fn create_backup_with_storage_gate(
    area: &AppDataArea,
    blobs: &BlobStore,
    protected: &ProtectedDirs,
    parent_dir: &Path,
    app_version: &str,
    storage_full: Arc<StorageFullGate>,
) -> Result<FullBackupCreated, String> {
    create_backup_observed(
        area,
        blobs,
        protected,
        parent_dir,
        app_version,
        None,
        None,
        Some(storage_full),
    )
}

fn preflight_backup_volumes(
    storage_full: Option<&StorageFullGate>,
    app_data: &Path,
    real_parent: &Path,
) -> Result<(), String> {
    let Some(gate) = storage_full else {
        return Ok(());
    };
    gate.preflight(&[
        (app_data, durio_protocol::app::StorageVolumeRole::AppData),
        (
            real_parent,
            durio_protocol::app::StorageVolumeRole::ExternalBackup,
        ),
    ])
}

fn map_backup_io_err(
    storage_full: Option<&StorageFullGate>,
    real_parent: &Path,
    err: std::io::Error,
    context: &str,
) -> String {
    if let Some(gate) = storage_full {
        gate.observe_io_error(
            &err,
            real_parent,
            durio_protocol::app::StorageVolumeRole::ExternalBackup,
            context,
        );
    } else if classify_io_error(&err) == StorageErrorKind::DiskFull {
        return format!("{context}（目标卷空间耗尽）：{err}");
    }
    format!("{context}：{err}")
}

/// 在用户选择的外部父目录 `parent_dir` 下创建完整备份，并将全部只读核心库读取接入统一的
/// `StoreCorruptionGate`（命中 `SQLITE_CORRUPT`／`SQLITE_NOTADB` 或快照 `quick_check` 异常时立即触发运行中停写），
/// 并在生成与校验快照前后核查已保存全局指令不含当前已知秘密（票 155 防线 ③），同时按应用数据区卷与外部备份目标父目录卷
/// 执行多卷 `statfs` 预检与动作点复检（票 171）。
#[allow(clippy::too_many_arguments)]
pub(crate) fn create_backup_observed(
    area: &AppDataArea,
    blobs: &BlobStore,
    protected: &ProtectedDirs,
    parent_dir: &Path,
    app_version: &str,
    sources: Option<&ModelSources>,
    corruption: Option<Arc<StoreCorruptionGate>>,
    storage_full: Option<Arc<StorageFullGate>>,
) -> Result<FullBackupCreated, String> {
    let real_parent = validate_backup_parent(area, protected, parent_dir)?;
    preflight_backup_volumes(storage_full.as_deref(), area.root(), &real_parent)?;
    let _hold = blobs.export_hold();

    if let Some(sources) = sources {
        let core_src = area.core_db();
        let src_conn = ObservedReadOnlyConn::open(&core_src, corruption.clone())
            .map_err(|e| format!("无法以只读方式打开核心库 {}：{e}", core_src.display()))?;
        crate::instructions::verify_global_instructions_for_backup(&src_conn, sources)?;
    }

    // 动作点复检：创建暂存目录前再次核验目标卷空间（票 171）。
    preflight_backup_volumes(storage_full.as_deref(), area.root(), &real_parent)?;
    let created_at = crate::shared::now_millis();
    let stamp = format_utc_stamp(created_at);
    // UUIDv7 前 12 位是毫秒时间戳（前 8 位约 65 秒才变化一次）；取末尾 8 位 rand_b 随机位保证同秒连续备份不碰撞。
    let (staging, target) = (0..8)
        .find_map(|_| {
            let raw = uuid::Uuid::now_v7().simple().to_string();
            let short_id = &raw[raw.len() - 8..];
            let dir_name = format!("durio-backup-{stamp}-{short_id}");
            let staging = real_parent.join(format!("{dir_name}.partial"));
            let target = real_parent.join(&dir_name);
            if target.symlink_metadata().is_ok() {
                return None;
            }
            match std::fs::create_dir(&staging) {
                Ok(()) => Some(Ok((staging, target))),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => None,
                Err(e) => Some(Err(map_backup_io_err(
                    storage_full.as_deref(),
                    &real_parent,
                    e,
                    &format!("无法建立完整备份暂存目录 {}", staging.display()),
                ))),
            }
        })
        .transpose()?
        .ok_or_else(|| {
            format!(
                "无法在 {} 下分配唯一的备份目录名（已存在同名目录，未覆盖）",
                real_parent.display()
            )
        })?;

    let built = build_backup_in_staging(
        area,
        blobs,
        &staging,
        &target,
        &real_parent,
        app_version,
        created_at,
        sources,
        corruption,
        storage_full,
    );
    if built.is_err() {
        let _ = std::fs::remove_dir_all(&staging);
    }
    built
}

#[allow(clippy::too_many_arguments)]
fn build_backup_in_staging(
    area: &AppDataArea,
    blobs: &BlobStore,
    staging: &Path,
    target: &Path,
    real_parent: &Path,
    app_version: &str,
    created_at: i64,
    sources: Option<&ModelSources>,
    corruption: Option<Arc<StoreCorruptionGate>>,
    storage_full: Option<Arc<StorageFullGate>>,
) -> Result<FullBackupCreated, String> {
    // 1. 动作点复检后，经共享的 `ObservedReadOnlyConn` 对核心库执行 VACUUM INTO 落盘一致快照。
    preflight_backup_volumes(storage_full.as_deref(), area.root(), real_parent)?;
    let core_src = area.core_db();
    let staged_db = staging.join(CORE_DB_FILE);
    let staged_db_str = staged_db
        .to_str()
        .ok_or_else(|| format!("备份路径不是有效的 UTF-8：{}", staged_db.display()))?;
    {
        let src_conn = ObservedReadOnlyConn::open(&core_src, corruption.clone())
            .map_err(|e| format!("无法以只读方式打开核心库 {}：{e}", core_src.display()))?;
        src_conn
            .observe(src_conn.execute("VACUUM INTO ?1", [staged_db_str]))
            .map_err(|e| {
                if let Some(gate) = storage_full.as_deref() {
                    gate.observe_sqlite_error_on(
                        Some(&src_conn),
                        &e,
                        real_parent,
                        durio_protocol::app::StorageVolumeRole::ExternalBackup,
                        "生成核心库一致快照失败（VACUUM INTO）",
                    );
                }
                format!("生成核心库一致快照失败（VACUUM INTO）：{e}")
            })?;
    }
    // 票 176：导出前剥离快照中的后台作业运行期脱离字段，不留 WAL 伴随文件，再计算最终 SHA-256。
    strip_detached_runtime_in_standalone_db(&staged_db)
        .map_err(|e| format!("剥离备份快照中的后台作业运行期脱离字段失败：{e}"))?;
    File::open(&staged_db)
        .and_then(|f| f.sync_all())
        .map_err(|e| {
            map_backup_io_err(
                storage_full.as_deref(),
                real_parent,
                e,
                "核心库快照落盘失败",
            )
        })?;

    // 2. 复核快照 quick_check、读取 schema_version 与 SHA-256（同样接入损坏观测）。
    let snap_conn = ObservedReadOnlyConn::open(&staged_db, corruption)
        .map_err(|e| format!("无法复核备份核心库快照：{e}"))?;
    let findings = snap_conn
        .observe(run_quick_check_on(&snap_conn))
        .map_err(|e| format!("复核备份核心库完整性失败：{e}"))?;
    if findings != ["ok"] {
        let reported = if findings.is_empty() {
            vec!["PRAGMA quick_check 未返回任何结果".into()]
        } else {
            findings
        };
        snap_conn.report_findings(reported.clone());
        return Err(format!(
            "生成的备份核心库快照未通过完整性核对：{}",
            reported.join("；")
        ));
    }
    let schema_version: u32 = snap_conn
        .observe(snap_conn.pragma_query_value(None, "user_version", |r| r.get(0)))
        .map_err(|e| format!("无法读取备份核心库 schema 版本：{e}"))?;
    if let Some(sources) = sources {
        crate::instructions::verify_global_instructions_for_backup(&snap_conn, sources)?;
    }
    let (core_db_bytes, core_db_sha256) = hash_file(&staged_db)?;

    // 3. 经唯一来源 `blob_reference_columns_on` 枚举此刻快照引用的全部去重 Blob。
    let referenced = collect_referenced_blobs(&snap_conn)?;
    drop(snap_conn);

    let mut manifest_blobs = Vec::new();
    let mut missing_blobs = Vec::new();
    let mut blob_bytes = 0u64;
    let mut synced_buckets = BTreeSet::new();
    let blobs_root = staging.join("blobs");

    for id in referenced {
        match blobs.get_verified(&id) {
            Ok(bytes) => {
                let bucket = &id[..2];
                let bucket_dir = blobs_root.join(bucket);
                std::fs::create_dir_all(&bucket_dir).map_err(|e| {
                    map_backup_io_err(
                        storage_full.as_deref(),
                        real_parent,
                        e,
                        &format!("无法建立备份 Blob 目录 {}", bucket_dir.display()),
                    )
                })?;
                let dest = bucket_dir.join(&id);
                let mut file = File::create(&dest).map_err(|e| {
                    map_backup_io_err(
                        storage_full.as_deref(),
                        real_parent,
                        e,
                        &format!("无法写入备份 Blob {}", dest.display()),
                    )
                })?;
                file.write_all(&bytes)
                    .and_then(|()| file.sync_all())
                    .map_err(|e| {
                        map_backup_io_err(
                            storage_full.as_deref(),
                            real_parent,
                            e,
                            &format!("备份 Blob {} 落盘失败", dest.display()),
                        )
                    })?;
                let len = bytes.len() as u64;
                blob_bytes = blob_bytes.saturating_add(len);
                synced_buckets.insert(bucket_dir);
                manifest_blobs.push(ManifestBlob {
                    path: format!("blobs/{bucket}/{id}"),
                    id,
                    bytes: len,
                });
            }
            Err(err) => {
                missing_blobs.push(BackupBlobGap {
                    id,
                    reason: blob_read_gap(&err),
                });
            }
        }
    }
    for dir in synced_buckets {
        sync_dir(storage_full.as_deref(), real_parent, &dir)?;
    }
    if blobs_root.exists() {
        sync_dir(storage_full.as_deref(), real_parent, &blobs_root)?;
    }

    // 4. 写出 manifest.json 并落盘，最后原子改名发布。
    let excluded: Vec<String> = EXCLUDED_ITEMS.into_iter().map(str::to_owned).collect();
    let manifest = BackupManifest {
        format_version: FORMAT_VERSION,
        app_version: app_version.to_owned(),
        schema_version,
        created_at,
        core_db: ManifestCoreDb {
            path: CORE_DB_FILE.to_owned(),
            bytes: core_db_bytes,
            sha256: core_db_sha256.clone(),
        },
        blobs: manifest_blobs,
        missing_blobs: missing_blobs.clone(),
        excluded: excluded.clone(),
    };
    let manifest_bytes =
        serde_json::to_vec_pretty(&manifest).map_err(|e| format!("序列化备份清单失败：{e}"))?;
    let manifest_path = staging.join(MANIFEST_FILE);
    {
        let mut file = File::create(&manifest_path).map_err(|e| {
            map_backup_io_err(
                storage_full.as_deref(),
                real_parent,
                e,
                &format!("无法建立备份清单 {}", manifest_path.display()),
            )
        })?;
        file.write_all(&manifest_bytes)
            .and_then(|()| file.sync_all())
            .map_err(|e| {
                map_backup_io_err(storage_full.as_deref(), real_parent, e, "备份清单落盘失败")
            })?;
    }
    sync_dir(storage_full.as_deref(), real_parent, staging)?;

    if target.symlink_metadata().is_ok() {
        return Err(format!(
            "目标备份目录 {} 已存在，没有覆盖",
            target.display()
        ));
    }
    std::fs::rename(staging, target).map_err(|e| {
        map_backup_io_err(
            storage_full.as_deref(),
            real_parent,
            e,
            &format!(
                "无法发布完整备份目录 {} → {}",
                staging.display(),
                target.display()
            ),
        )
    })?;
    sync_dir(storage_full.as_deref(), real_parent, real_parent)?;

    let blob_count = manifest.blobs.len() as u64;
    let total_bytes = core_db_bytes
        .saturating_add(blob_bytes)
        .saturating_add(manifest_bytes.len() as u64);
    Ok(FullBackupCreated {
        directory: target.display().to_string(),
        created_at,
        schema_version,
        core_db_bytes,
        core_db_sha256,
        blob_count,
        blob_bytes,
        total_bytes,
        missing_blobs,
        excluded,
    })
}

/// 纯只读检验完整备份目录，不改动任何文件。任一校验不通过均返回 `valid: false` 与明确 `refusal`。
pub fn inspect_backup(
    backup_dir: &Path,
    area: &AppDataArea,
    supported_schema: u32,
    model_sources: &ModelSources,
) -> Result<FullBackupInspection, String> {
    match validate_backup(backup_dir, area, supported_schema, model_sources) {
        Ok(valid) => Ok(valid.inspection),
        Err(invalid) => Ok(*invalid),
    }
}

/// 离线／已停宿主路径从完整备份恢复（供 `BlockedStartup` 与模块集成测试使用）。
/// 实时宿主请经 `Host::restore_from_full_backup` 先做全局 Q6 拦截并停机关闭 `CoreStore`。
pub fn restore_backup(
    area: &AppDataArea,
    blobs: &BlobStore,
    backup_dir: &Path,
    supported_schema: u32,
    model_sources: &ModelSources,
    corrupt_suffix: bool,
) -> Result<FullBackupRestoreOutcome, String> {
    let prepared = match prepare_restore(area, blobs, backup_dir, supported_schema, model_sources)?
    {
        Ok(prepared) => prepared,
        Err(reason) => return Ok(FullBackupRestoreOutcome::Refused { reason }),
    };
    commit_prepared_restore(area, prepared, corrupt_suffix)
}

/// 恢复阶段 ①（不触碰当前 `core.db`）：复核备份完整性 → 复制 `core.db.partial` 并校验 SHA-256 →
/// 逐份核对目标 `blobs/`，缺失或磁盘已损坏时以备份已校验字节经 `BlobStore::put_replacing` 原子补齐／修复。
pub(crate) fn prepare_restore(
    area: &AppDataArea,
    blobs: &BlobStore,
    backup_dir: &Path,
    supported_schema: u32,
    model_sources: &ModelSources,
) -> Result<Result<PreparedRestore, FullBackupRestoreRefusal>, String> {
    let validated = match validate_backup(backup_dir, area, supported_schema, model_sources) {
        Ok(v) => v,
        Err(invalid) => {
            let detail = invalid
                .refusal
                .unwrap_or_else(|| "备份校验未通过".to_owned());
            return Ok(Err(FullBackupRestoreRefusal::InvalidBackup { detail }));
        }
    };

    let _hold = blobs.export_hold();
    let partial = copy_partial(area, &validated.core_db_path)
        .map_err(|e| format!("准备恢复核心库副本失败：{e}"))?;
    let (_, partial_sha) = match hash_file(&partial) {
        Ok(res) => res,
        Err(e) => {
            let _ = std::fs::remove_file(&partial);
            return Err(e);
        }
    };
    if partial_sha != validated.manifest.core_db.sha256 {
        let _ = std::fs::remove_file(&partial);
        return Err("复制出的核心库暂存文件校验和不符，恢复已中止且原核心库未改动".into());
    }
    // 票 176：在 SHA-256 校验通过后剥离外部备份可能携带的运行期脱离字段（绝不在 core.db.partial 旁产生 WAL 伴随文件）。
    if let Err(e) = strip_detached_runtime_in_standalone_db(&partial) {
        let _ = std::fs::remove_file(&partial);
        return Err(format!("剥离恢复核心库中的后台作业运行期脱离字段失败：{e}"));
    }

    let mut restored_blobs = 0u64;
    let mut kept_blobs = 0u64;
    for entry in &validated.manifest.blobs {
        if blobs.get_verified(&entry.id).is_ok() {
            kept_blobs += 1;
            continue;
        }
        let src = match safe_relative_file(&validated.real_dir, &entry.path) {
            Ok(path) => path,
            Err(e) => {
                let _ = std::fs::remove_file(&partial);
                return Err(format!("读取备份 Blob {} 失败：{e}", entry.id));
            }
        };
        let bytes = match std::fs::read(&src) {
            Ok(bytes) => bytes,
            Err(e) => {
                let _ = std::fs::remove_file(&partial);
                return Err(format!("读取备份 Blob {} 失败：{e}", entry.id));
            }
        };
        if hex(&Sha256::digest(&bytes)) != entry.id {
            let _ = std::fs::remove_file(&partial);
            return Err(format!(
                "备份 Blob {} 在复制时校验和不符，恢复已中止且原核心库未改动",
                entry.id
            ));
        }
        if let Err(e) = blobs.put_replacing(&bytes, "application/octet-stream") {
            let _ = std::fs::remove_file(&partial);
            return Err(format!("写入或修复 Blob {} 失败：{e}", entry.id));
        }
        restored_blobs += 1;
    }

    Ok(Ok(PreparedRestore {
        backup_dir: validated.real_dir.display().to_string(),
        partial,
        restored_blobs,
        kept_blobs,
        missing_blobs: validated.inspection.missing_blobs,
        credentials: validated.inspection.credentials,
    }))
}

/// 恢复阶段 ②（调用方须已关闭对当前 `core.db` 的全部句柄）：
/// 经共享原语移旁当前 `core.db`（含 `-wal`/`-shm`/`-journal`）与 `providers.noindex/` 至
/// `replaced/core-<ms>[-corrupt]/`，写下 `RULES_PENDING` 标记并原子安装新 `core.db`，追加宿主日志。
pub(crate) fn commit_prepared_restore(
    area: &AppDataArea,
    prepared: PreparedRestore,
    corrupt_suffix: bool,
) -> Result<FullBackupRestoreOutcome, String> {
    let marker_payload = format!("full-backup:{}", prepared.backup_dir);
    let replaced = replace_core_from_partial(
        area,
        &prepared.partial,
        &marker_payload,
        corrupt_suffix,
        true,
    )
    .map_err(|e| format!("完整备份恢复失败：{e}"));

    let mut log_record = serde_json::json!({
        "at": crate::shared::now_millis(),
        "event": "full-backup-restore",
        "backup": prepared.backup_dir,
        "restoredBlobs": prepared.restored_blobs,
        "keptBlobs": prepared.kept_blobs,
        "corruptSuffix": corrupt_suffix,
    });
    match &replaced {
        Ok(dir) => {
            log_record["replaced"] = serde_json::json!(dir.display().to_string());
        }
        Err(detail) => {
            log_record["failed"] = serde_json::json!(detail);
        }
    }
    if let Err(problem) = crate::host::append_host_log(area, log_record) {
        eprintln!("[durio] {problem}");
    }

    let replaced = replaced?;
    // 票 176：已通过全局活作业拦截确认无活作业，清理旧数据区残留的过期 jobs/ 文件。
    if let Err(problem) = crate::detached_jobs::clear_all_jobs_dir(area) {
        eprintln!("[durio] {problem}");
    }
    Ok(FullBackupRestoreOutcome::Restored {
        backup: prepared.backup_dir,
        replaced: replaced.display().to_string(),
        restored_blobs: prepared.restored_blobs,
        kept_blobs: prepared.kept_blobs,
        missing_blobs: prepared.missing_blobs,
        credentials: prepared.credentials,
    })
}

/// 在独立核心库副本（备份暂存或 `core.db.partial`）上剥离 `background_job` 运行期脱离字段；
/// 显式使用 rollback journal 模式并同步落盘，确保绝不在文件旁留下 `-wal`/`-shm`/`-journal`。
fn strip_detached_runtime_in_standalone_db(db_path: &Path) -> Result<(), String> {
    let conn = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_WRITE)
        .map_err(|e| format!("无法打开独立核心库 {}：{e}", db_path.display()))?;
    conn.execute_batch("PRAGMA journal_mode = DELETE; PRAGMA synchronous = FULL;")
        .map_err(|e| format!("配置独立核心库日志模式失败：{e}"))?;
    let has_column: bool = conn
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM pragma_table_info('background_job') WHERE name = 'detach_stage')",
            [],
            |r| r.get(0),
        )
        .map_err(|e| format!("核查 background_job 列失败：{e}"))?;
    if has_column {
        crate::store::strip_detached_runtime_fields_on_conn(&conn)
            .map_err(|e| format!("清空运行期脱离字段失败：{e}"))?;
    }
    drop(conn);
    File::open(db_path)
        .and_then(|f| f.sync_all())
        .map_err(|e| format!("同步独立核心库 {} 失败：{e}", db_path.display()))?;
    Ok(())
}

fn validate_backup(
    backup_dir: &Path,
    area: &AppDataArea,
    supported_schema: u32,
    model_sources: &ModelSources,
) -> Result<ValidatedBackup, Box<FullBackupInspection>> {
    let shown = backup_dir.display().to_string();
    let fail =
        |refusal: String| Box::new(invalid_inspection(&shown, supported_schema, refusal, None));

    let meta = std::fs::symlink_metadata(backup_dir)
        .map_err(|e| fail(format!("无法访问备份目录：{e}")))?;
    if meta.file_type().is_symlink() {
        return Err(fail("所选备份目录不能是符号链接，请选择真实目录".into()));
    }
    if !meta.is_dir() {
        return Err(fail("所选路径不是目录".into()));
    }
    let real_dir = backup_dir
        .canonicalize()
        .map_err(|e| fail(format!("无法解析备份目录真实路径：{e}")))?;
    let area_real = canonical_or_given(area.root());
    if paths_overlap(&real_dir, &area_real) {
        return Err(fail(
            "所选备份目录与应用数据区重叠，不能从此位置恢复".into(),
        ));
    }

    let manifest_path = safe_relative_file(&real_dir, MANIFEST_FILE)
        .map_err(|e| fail(format!("备份缺少有效的 {MANIFEST_FILE}：{e}")))?;
    let manifest_raw = std::fs::read(&manifest_path)
        .map_err(|e| fail(format!("无法读取 {MANIFEST_FILE}：{e}")))?;
    let manifest: BackupManifest = serde_json::from_slice(&manifest_raw)
        .map_err(|e| fail(format!("备份清单 {MANIFEST_FILE} 格式无效：{e}")))?;

    let fail_with_manifest = |refusal: String| {
        Box::new(invalid_inspection(
            &real_dir.display().to_string(),
            supported_schema,
            refusal,
            Some(&manifest),
        ))
    };

    if manifest.format_version != FORMAT_VERSION {
        return Err(fail_with_manifest(format!(
            "不支持的备份格式版本 v{}（本构建仅支持 v{FORMAT_VERSION}）",
            manifest.format_version
        )));
    }
    if manifest.schema_version > supported_schema {
        return Err(fail_with_manifest(format!(
            "备份核心库版本为 v{}，高于本构建支持的 v{supported_schema}，拒绝降级恢复",
            manifest.schema_version
        )));
    }

    let core_db_path = safe_relative_file(&real_dir, &manifest.core_db.path)
        .map_err(|e| fail_with_manifest(format!("备份核心库路径无效：{e}")))?;
    if !is_sha256_hex(&manifest.core_db.sha256) {
        return Err(fail_with_manifest(
            "备份清单中的 core.db 校验和格式无效".into(),
        ));
    }
    let (actual_db_bytes, actual_db_sha) = hash_file(&core_db_path)
        .map_err(|e| fail_with_manifest(format!("无法读取备份核心库：{e}")))?;
    if actual_db_bytes != manifest.core_db.bytes || actual_db_sha != manifest.core_db.sha256 {
        return Err(fail_with_manifest(
            "核心库 core.db 大小或 SHA-256 校验和不符，备份可能已被篡改或损坏".into(),
        ));
    }

    match header_version(&core_db_path) {
        SnapshotSchema::Version { version } if version > supported_schema => {
            return Err(fail_with_manifest(format!(
                "备份核心库文件头版本为 v{version}，高于本构建支持的 v{supported_schema}，拒绝降级恢复"
            )));
        }
        SnapshotSchema::Version { version } if version != manifest.schema_version => {
            return Err(fail_with_manifest(format!(
                "备份清单声明的 schema 版本（v{}）与 core.db 文件头（v{version}）不一致",
                manifest.schema_version
            )));
        }
        SnapshotSchema::Unreadable { detail } => {
            return Err(fail_with_manifest(format!(
                "备份核心库不是有效的 SQLite 文件：{detail}"
            )));
        }
        SnapshotSchema::Version { .. } => {}
    }
    reject_wal_and_sidecars(&core_db_path).map_err(fail_with_manifest)?;

    let snap_conn = Connection::open_with_flags(&core_db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| fail_with_manifest(format!("无法以只读方式打开备份核心库：{e}")))?;
    let findings = run_quick_check_on(&snap_conn)
        .map_err(|e| fail_with_manifest(format!("备份核心库完整性核对失败：{e}")))?;
    if findings != ["ok"] {
        return Err(fail_with_manifest(format!(
            "备份核心库完整性核对未通过：{}",
            findings.join("；")
        )));
    }
    let actual_version: u32 = snap_conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .map_err(|e| fail_with_manifest(format!("无法读取备份核心库版本：{e}")))?;
    if actual_version != manifest.schema_version {
        return Err(fail_with_manifest(format!(
            "备份核心库版本（v{actual_version}）与清单（v{}）不一致",
            manifest.schema_version
        )));
    }

    let mut present_ids = HashSet::with_capacity(manifest.blobs.len());
    let mut blob_bytes = 0u64;
    for entry in &manifest.blobs {
        if !is_sha256_hex(&entry.id) {
            return Err(fail_with_manifest(format!(
                "备份清单含非法 Blob 标识：{}",
                entry.id
            )));
        }
        if !present_ids.insert(entry.id.clone()) {
            return Err(fail_with_manifest(format!(
                "备份清单包含重复的 Blob 条目：{}",
                entry.id
            )));
        }
        let blob_path = safe_relative_file(&real_dir, &entry.path).map_err(|e| {
            fail_with_manifest(format!("备份 Blob {} 路径无效或缺失：{e}", entry.id))
        })?;
        let (actual_bytes, actual_sha) = hash_file(&blob_path)
            .map_err(|e| fail_with_manifest(format!("无法读取备份 Blob {}：{e}", entry.id)))?;
        if actual_bytes != entry.bytes || actual_sha != entry.id {
            return Err(fail_with_manifest(format!(
                "备份 Blob {} 大小或 SHA-256 校验和不符，内容已被篡改或损坏",
                entry.id
            )));
        }
        blob_bytes = blob_bytes.saturating_add(actual_bytes);
    }

    let mut missing_ids = HashSet::with_capacity(manifest.missing_blobs.len());
    for gap in &manifest.missing_blobs {
        if gap.id.is_empty() {
            return Err(fail_with_manifest("备份清单中的缺失 Blob 标识为空".into()));
        }
        missing_ids.insert(gap.id.clone());
    }
    let referenced = collect_referenced_blobs(&snap_conn)
        .map_err(|e| fail_with_manifest(format!("核对备份核心库 Blob 引用失败：{e}")))?;
    for id in referenced {
        if !present_ids.contains(&id) && !missing_ids.contains(&id) {
            return Err(fail_with_manifest(format!(
                "备份清单遗漏了核心库引用的 Blob {id}，备份不完整或已被篡改"
            )));
        }
    }

    let (project_count, workspace_count, run_count) = read_backup_counts(&snap_conn)
        .map_err(|e| fail_with_manifest(format!("读取备份统计信息失败：{e}")))?;
    let credentials = inspect_backup_credentials(&snap_conn, model_sources)
        .map_err(|e| fail_with_manifest(format!("读取备份模型服务凭证引用失败：{e}")))?;
    drop(snap_conn);

    let inspection = FullBackupInspection {
        directory: real_dir.display().to_string(),
        valid: true,
        refusal: None,
        format_version: Some(manifest.format_version),
        app_version: Some(manifest.app_version.clone()),
        schema_version: Some(manifest.schema_version),
        supported_schema,
        created_at: Some(manifest.created_at),
        core_db_bytes: manifest.core_db.bytes,
        blob_count: manifest.blobs.len() as u64,
        blob_bytes,
        project_count,
        workspace_count,
        run_count,
        missing_blobs: manifest.missing_blobs.clone(),
        credentials,
        excluded: manifest.excluded.clone(),
    };
    Ok(ValidatedBackup {
        real_dir,
        core_db_path,
        manifest,
        inspection,
    })
}

fn invalid_inspection(
    directory: &str,
    supported_schema: u32,
    refusal: String,
    manifest: Option<&BackupManifest>,
) -> FullBackupInspection {
    FullBackupInspection {
        directory: directory.to_owned(),
        valid: false,
        refusal: Some(refusal),
        format_version: manifest.map(|m| m.format_version),
        app_version: manifest.map(|m| m.app_version.clone()),
        schema_version: manifest.map(|m| m.schema_version),
        supported_schema,
        created_at: manifest.map(|m| m.created_at),
        core_db_bytes: manifest.map_or(0, |m| m.core_db.bytes),
        blob_count: manifest.map_or(0, |m| m.blobs.len() as u64),
        blob_bytes: manifest.map_or(0, |m| m.blobs.iter().map(|b| b.bytes).sum()),
        project_count: 0,
        workspace_count: 0,
        run_count: 0,
        missing_blobs: manifest.map_or_else(Vec::new, |m| m.missing_blobs.clone()),
        credentials: Vec::new(),
        excluded: manifest.map_or_else(Vec::new, |m| m.excluded.clone()),
    }
}

fn validate_backup_parent(
    area: &AppDataArea,
    protected: &ProtectedDirs,
    parent_dir: &Path,
) -> Result<PathBuf, String> {
    if !parent_dir.is_absolute() {
        return Err("备份目标目录必须是绝对路径".into());
    }
    let meta = std::fs::symlink_metadata(parent_dir)
        .map_err(|e| format!("无法访问所选备份目录 {}：{e}", parent_dir.display()))?;
    let real_parent = parent_dir
        .canonicalize()
        .map_err(|e| format!("无法解析所选备份目录 {}：{e}", parent_dir.display()))?;
    if let Some(reason) = protected.refusal(&real_parent) {
        return Err(protected_refusal_message(reason).into());
    }
    let area_real = canonical_or_given(area.root());
    if paths_overlap(&real_parent, &area_real) {
        return Err(
            "所选目录位于或包含应用数据区，完整备份不能放在这里；请选择应用数据区以外的位置".into(),
        );
    }
    if meta.file_type().is_symlink() {
        return Err("所选备份目录不能是符号链接，请选择真实目录".into());
    }
    if !real_parent.is_dir() {
        return Err("所选路径不是目录".into());
    }
    Ok(real_parent)
}

fn protected_refusal_message(reason: NotOpenedReason) -> &'static str {
    match reason {
        NotOpenedReason::RootVolume => "不能将完整备份直接放在根卷目录，请选择独立子目录",
        NotOpenedReason::SystemDirectory => "所选目录位于系统目录禁区，不能在此创建完整备份",
        NotOpenedReason::HomeDirectory => {
            "不能将完整备份直接放在用户主目录或其上级，请选择主目录下的独立子目录"
        }
        NotOpenedReason::ControlData => {
            "所选目录位于或包含应用数据区或系统凭证库，完整备份不能放在这里；请选择应用数据区以外的位置"
        }
        _ => "所选目录不在允许的备份位置",
    }
}

fn canonical_or_given(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

fn paths_overlap(a: &Path, b: &Path) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

/// 校验备份清单内的相对路径：禁止空路径、绝对路径、反斜杠、`.`/`..` 与任意层级符号链接，且最终须为普通文件。
fn safe_relative_file(base: &Path, rel: &str) -> Result<PathBuf, String> {
    if rel.is_empty() || rel.contains('\0') || rel.contains('\\') || rel.starts_with('/') {
        return Err(format!("路径 {rel:?} 不合法或越界"));
    }
    let mut cur = base.to_path_buf();
    let mut count = 0usize;
    for component in Path::new(rel).components() {
        match component {
            Component::Normal(seg) => {
                cur.push(seg);
                count += 1;
                let meta =
                    std::fs::symlink_metadata(&cur).map_err(|e| format!("无法访问 {rel}：{e}"))?;
                if meta.file_type().is_symlink() {
                    return Err(format!("路径 {rel} 包含符号链接，已拒绝"));
                }
            }
            _ => return Err(format!("路径 {rel:?} 包含不允许的穿越段")),
        }
    }
    if count == 0 {
        return Err("路径为空".into());
    }
    let final_meta = std::fs::symlink_metadata(&cur).map_err(|e| format!("无法访问 {rel}：{e}"))?;
    if !final_meta.is_file() {
        return Err(format!("路径 {rel} 不是普通文件"));
    }
    Ok(cur)
}

fn reject_wal_and_sidecars(core_db_path: &Path) -> Result<(), String> {
    for suffix in ["-wal", "-shm", "-journal"] {
        let mut raw = core_db_path.as_os_str().to_os_string();
        raw.push(suffix);
        let sidecar = PathBuf::from(raw);
        if sidecar.symlink_metadata().is_ok() {
            let name = sidecar
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| format!("core.db{suffix}"));
            return Err(format!(
                "备份目录包含未受清单保护的 SQLite 附属文件 {name}，无法确认核心库自包含完整"
            ));
        }
    }
    let mut header = [0u8; 20];
    let mut file =
        File::open(core_db_path).map_err(|e| format!("无法读取备份核心库文件头：{e}"))?;
    file.read_exact(&mut header)
        .map_err(|e| format!("无法读取备份核心库文件头：{e}"))?;
    // SQLite 文件头字节 18（写版本）与 19（读版本）：1 = rollback journal，2 = WAL。
    // `VACUUM INTO` 生成的自包含快照必为非 WAL；含 WAL 标记的文件在只读打开或单文件复制时可能与附属日志分歧。
    if header[18] == 2 || header[19] == 2 {
        return Err("备份核心库处于 WAL 日志模式（非自包含快照），已拒绝恢复".into());
    }
    Ok(())
}

fn collect_referenced_blobs(conn: &Connection) -> Result<BTreeSet<String>, String> {
    let columns =
        blob_reference_columns_on(conn).map_err(|e| format!("枚举核心库 Blob 引用列失败：{e}"))?;
    let mut ids = BTreeSet::new();
    for (table, column) in columns {
        let sql =
            format!("SELECT DISTINCT \"{column}\" FROM \"{table}\" WHERE \"{column}\" IS NOT NULL");
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| format!("读取 {table}.{column} 失败：{e}"))?;
        let mut rows = stmt
            .query([])
            .map_err(|e| format!("查询 {table}.{column} 失败：{e}"))?;
        while let Some(row) = rows
            .next()
            .map_err(|e| format!("遍历 {table}.{column} 失败：{e}"))?
        {
            let id: String = row
                .get(0)
                .map_err(|e| format!("读取 {table}.{column} 值失败：{e}"))?;
            ids.insert(id);
        }
    }
    Ok(ids)
}

fn read_backup_counts(conn: &Connection) -> rusqlite::Result<(u64, u64, u64)> {
    let count = |table: &str| -> rusqlite::Result<u64> {
        if !table_exists(conn, table)? {
            return Ok(0);
        }
        let n: i64 = conn.query_row(&format!("SELECT count(*) FROM \"{table}\""), [], |r| {
            r.get(0)
        })?;
        Ok(u64::try_from(n).unwrap_or(0))
    };
    Ok((count("project")?, count("workspace")?, count("run")?))
}

fn inspect_backup_credentials(
    conn: &Connection,
    model_sources: &ModelSources,
) -> rusqlite::Result<Vec<BackupCredentialRef>> {
    if !table_exists(conn, "model_settings")? {
        return Ok(Vec::new());
    }
    let has_service_id = column_exists(conn, "model_settings", "service_id")?;
    let has_changes = table_exists(conn, "model_service_change")?;

    let mut refs = Vec::new();
    let mut seen = HashSet::new();

    if has_service_id {
        let mut stmt = conn.prepare(
            "SELECT m.service_id, m.label, m.credential_name
             FROM model_settings m
             WHERE m.revision = (
                 SELECT max(m2.revision)
                 FROM model_settings m2
                 WHERE m2.service_id IS m.service_id
             )
             ORDER BY m.revision DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, Option<i64>>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        for (service_id, label, credential_name) in rows {
            let service_state = match (service_id, has_changes) {
                (Some(id), true) => service_state(conn, id)?,
                _ => ModelServiceState::Enabled,
            };
            if service_state == ModelServiceState::Deleted {
                continue;
            }
            if !seen.insert(credential_name.clone()) {
                continue;
            }
            let problem = model_sources
                .with_named(&credential_name, |named| named.read())
                .err()
                .map(credential_problem);
            refs.push(BackupCredentialRef {
                credential_name,
                label,
                service_state,
                problem,
            });
        }
    } else if let Some((label, credential_name)) = conn
        .query_row(
            "SELECT label, credential_name FROM model_settings ORDER BY revision DESC LIMIT 1",
            [],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()?
    {
        let problem = model_sources
            .with_named(&credential_name, |named| named.read())
            .err()
            .map(credential_problem);
        refs.push(BackupCredentialRef {
            credential_name,
            label,
            service_state: ModelServiceState::Enabled,
            problem,
        });
    }

    Ok(refs)
}

fn table_exists(conn: &Connection, name: &str) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = ?1)",
        [name],
        |r| r.get(0),
    )
}

fn column_exists(conn: &Connection, table: &str, column: &str) -> rusqlite::Result<bool> {
    conn.query_row(
        &format!("SELECT EXISTS (SELECT 1 FROM pragma_table_info('{table}') WHERE name = ?1)"),
        [column],
        |r| r.get(0),
    )
}

fn hash_file(path: &Path) -> Result<(u64, String), String> {
    let mut file = File::open(path).map_err(|e| format!("无法打开 {}：{e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("无法读取 {}：{e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        total = total.saturating_add(n as u64);
    }
    Ok((total, hex(&hasher.finalize())))
}

fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn blob_read_gap(err: &std::io::Error) -> String {
    match err.kind() {
        std::io::ErrorKind::NotFound => "内容缺失".into(),
        std::io::ErrorKind::InvalidData => "内容损坏：内容与标识不符".into(),
        _ => format!("读取失败：{err}"),
    }
}

fn sync_dir(
    storage_full: Option<&StorageFullGate>,
    real_parent: &Path,
    dir: &Path,
) -> Result<(), String> {
    File::open(dir).and_then(|d| d.sync_all()).map_err(|e| {
        map_backup_io_err(
            storage_full,
            real_parent,
            e,
            &format!("无法落盘目录 {}", dir.display()),
        )
    })
}

/// 将 UTC 毫秒格式化为 `YYYYMMDD-HHMMSS`（Hinnant civil_from_days 算法，无外部时区依赖）。
fn format_utc_stamp(ms: i64) -> String {
    let secs = ms.div_euclid(1_000);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;
    let second = rem % 60;
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}{month:02}{day:02}-{hour:02}{minute:02}{second:02}")
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year, m as u32, d as u32)
}

#[cfg(test)]
mod tests;
