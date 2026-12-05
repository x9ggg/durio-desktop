//! 快照恢复（票 115；票 21 启动步骤 ②、票 19 迁移条目）：新 schema 被拒或迁移失败时，用户选一份
//! 迁移前快照替换当前核心库。被替换的核心库连同 WAL、共享内存与回滚日志移到数据区里一个带时间戳的
//! 目录保留；快照文件与 Blob 库不动。之后重新走启动流程。

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use durio_protocol::app::{
    FreshStoreCreated, SnapshotChoice, SnapshotRestoreOptions, SnapshotRestored, SnapshotSchema,
};

use crate::data_area::AppDataArea;

/// 快照恢复的待处理标记（票 116）：在数据区根目录、核心库之外，因为快照恢复替换的正是核心库。它在时，
/// 下一次启动在迁移之后按撤销与清除账本重放（票 129）、停用恢复出的全部保存规则，再清除它。
const RULES_PENDING: &str = "snapshot-restore-rules-pending";

/// 核心库及其伴随文件：一起移走，回滚时一起移回。
const CORE_FILES: [&str; 4] = ["", "-wal", "-shm", "-journal"];

/// 迁移前快照（`backups/core-v<版本>-<UUIDv7>.db`）或保存失败材料（`.db.partial`）的解析结果（票 136）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParsedSnapshot {
    pub id: uuid::Uuid,
    pub saved_at_ms: u64,
    pub partial: bool,
}

/// 解析 `backups/` 中的迁移前快照文件名（含保存失败留下的 `.db.partial`）；保存时刻取自 UUIDv7。
/// 快照恢复、快照保留（票 128）与追踪清理／彻底清除（票 129／130）共用这一处规则（票 136）。
pub fn parse_snapshot_file(path: &Path) -> Option<ParsedSnapshot> {
    let name = path.file_name()?.to_str()?.strip_prefix("core-v")?;
    let (stem, partial) = match name.strip_suffix(".db.partial") {
        Some(stem) => (stem, true),
        None => (name.strip_suffix(".db")?, false),
    };
    let (_, id) = stem.split_once('-')?;
    let id = uuid::Uuid::parse_str(id).ok()?;
    let (seconds, nanos) = id.get_timestamp()?.to_unix();
    let saved_at_ms = seconds * 1000 + u64::from(nanos / 1_000_000);
    Some(ParsedSnapshot {
        id,
        saved_at_ms,
        partial,
    })
}

/// 快照恢复保留被替换核心库的目录（`<data_area>/replaced`）（票 136）。
pub fn replaced_dir(area: &AppDataArea) -> PathBuf {
    area.root().join("replaced")
}

/// 一次快照恢复或完整备份恢复保留被替换核心库的子目录（`<data_area>/replaced/core-<毫秒>`，
/// 损坏移旁时带 `-corrupt` 后缀）（票 136／151／152）。
#[cfg(test)]
pub fn replaced_store_dir(area: &AppDataArea, at_ms: i64) -> PathBuf {
    replaced_store_dir_with_suffix(area, at_ms, false)
}

pub(crate) fn replaced_store_dir_with_suffix(
    area: &AppDataArea,
    at_ms: i64,
    corrupt_suffix: bool,
) -> PathBuf {
    let name = match corrupt_suffix {
        true => format!("core-{at_ms}-corrupt"),
        false => format!("core-{at_ms}"),
    };
    replaced_dir(area).join(name)
}

/// 解析 `replaced/core-<毫秒>`（含可选 `-corrupt` 后缀）目录名中的保存时刻（毫秒）（票 136／151／152）。
pub fn parse_replaced_dir(path: &Path) -> Option<i64> {
    let rest = path.file_name()?.to_str()?.strip_prefix("core-")?;
    let ms = rest.strip_suffix("-corrupt").unwrap_or(rest);
    if ms.is_empty() || !ms.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    ms.parse().ok()
}

/// 列出 `backups/` 里的全部迁移前快照。只读取文件头字节，不以 SQLite 打开，快照文件不会被改动。
pub fn options(area: &AppDataArea, supported: u32) -> Result<SnapshotRestoreOptions, String> {
    let dir = area.backups_dir();
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries.collect::<Result<Vec<_>, _>>(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e),
    }
    .map_err(|e| format!("无法读取迁移前快照目录 {}：{e}", dir.display()))?;
    let mut found: Vec<(uuid::Uuid, SnapshotChoice)> = entries
        .iter()
        .filter_map(|entry| choice(&entry.path(), supported))
        .collect();
    // UUIDv7 按生成先后排序，同一毫秒内也是。
    found.sort_by_key(|(id, _)| std::cmp::Reverse(*id));
    Ok(SnapshotRestoreOptions {
        data_area: area.root().display().to_string(),
        supported,
        snapshots: found.into_iter().map(|(_, choice)| choice).collect(),
    })
}

/// 名为 `core-v<版本>-<UUIDv7>.db` 的文件是一份快照（见 `store::startup::save_snapshot`）；
/// 保存时间取自 UUIDv7，版本取自文件头。保存失败留下的 `.db.partial` 不是可恢复的快照。
fn choice(path: &Path, supported: u32) -> Option<(uuid::Uuid, SnapshotChoice)> {
    let parsed = parse_snapshot_file(path)?;
    if parsed.partial {
        return None;
    }
    let name = path.file_name()?.to_str()?;
    let schema = header_version(path);
    Some((
        parsed.id,
        SnapshotChoice {
            name: name.to_owned(),
            path: path.display().to_string(),
            saved_at: parsed.saved_at_ms,
            refusal: refusal(&schema, supported),
            schema,
        },
    ))
}

/// 本构建不能恢复的快照：版本高于本构建，或读不出版本。
fn refusal(schema: &SnapshotSchema, supported: u32) -> Option<String> {
    match schema {
        SnapshotSchema::Version { version } if *version <= supported => None,
        SnapshotSchema::Version { version } => Some(format!(
            "v{version} 高于本构建支持的 v{supported}，不能恢复"
        )),
        SnapshotSchema::Unreadable { detail } => {
            Some(format!("无法读取版本（{detail}），不能恢复"))
        }
    }
}

/// SQLite 文件头：前 16 字节是格式标识，偏移 60 起 4 字节（大端）是 `user_version`。
pub(crate) fn header_version(path: &Path) -> SnapshotSchema {
    let mut header = [0u8; 64];
    if let Err(e) = File::open(path).and_then(|mut f| f.read_exact(&mut header)) {
        return SnapshotSchema::Unreadable {
            detail: format!("无法读取文件头：{e}"),
        };
    }
    if &header[..16] != b"SQLite format 3\0" {
        return SnapshotSchema::Unreadable {
            detail: "不是 SQLite 数据库文件".into(),
        };
    }
    let raw = i32::from_be_bytes([header[60], header[61], header[62], header[63]]);
    match u32::try_from(raw) {
        Ok(version) => SnapshotSchema::Version { version },
        Err(_) => SnapshotSchema::Unreadable {
            detail: format!("版本字段 {raw} 不是有效的 schema 版本"),
        },
    }
}

/// 用名为 `name` 的快照替换当前核心库。任一步失败时核心库回到恢复前的状态。
#[cfg(test)]
pub fn restore(area: &AppDataArea, name: &str, supported: u32) -> Result<SnapshotRestored, String> {
    restore_with_suffix(area, name, supported, false)
}

/// 用名为 `name` 的快照替换当前核心库；`corrupt_suffix` 为真时被替换核心库移旁至 `replaced/core-<ms>-corrupt/`（票 152）。
pub(crate) fn restore_with_suffix(
    area: &AppDataArea,
    name: &str,
    supported: u32,
    corrupt_suffix: bool,
) -> Result<SnapshotRestored, String> {
    let listed = options(area, supported)?;
    let chosen = listed
        .snapshots
        .into_iter()
        .find(|s| s.name == name)
        .ok_or_else(|| format!("没有这份迁移前快照：{name}"))?;
    if let Some(refusal) = chosen.refusal {
        return Err(refusal);
    }
    // 先把快照完整复制到 core.db.partial 并落盘，当前核心库此时还在原处；之后的替换只剩几次改名。
    let snapshot = PathBuf::from(&chosen.path);
    let partial = copy_partial(area, &snapshot).map_err(|e| format!("快照恢复失败：{e}"))?;
    let replaced = replace_core_from_partial(area, &partial, name, corrupt_suffix, false)
        .map_err(|e| format!("快照恢复失败：{e}"))?;
    if let Err(problem) = crate::detached_jobs::clear_all_jobs_dir(area) {
        eprintln!("[durio] {problem}");
    }
    Ok(SnapshotRestored {
        snapshot: chosen.path,
        replaced: replaced.display().to_string(),
    })
}

/// 启动恢复门禁「新建空库（历史不可用）」（票 152、票 19 Q13）：
/// 复用同一 `move_aside()` 原语将受损 `core.db`（含 `-wal`/`-shm`/`-journal`）移旁至
/// `replaced/core-<ms>-corrupt/`（若存在），不触碰 `blobs/`、`backups/`、`ledger/`，
/// 清理可能残留的恢复暂存与待处理标记并清除 `exit.marker`，以便下次干净建立空库。
pub fn sideline_for_fresh_store(area: &AppDataArea) -> Result<FreshStoreCreated, String> {
    let core = area.core_db();
    let has_core_files = CORE_FILES.iter().any(|suffix| {
        PathBuf::from(format!("{}{suffix}", core.display()))
            .symlink_metadata()
            .is_ok()
    });
    let replaced = if has_core_files {
        let target = next_replaced_store_dir(area, true);
        let mut moved = vec![];
        let result = std::fs::create_dir_all(target.parent().expect("replaced 目录有上级"))
            .and_then(|()| std::fs::create_dir(&target))
            .map_err(|e| format!("无法建立 {}：{e}", target.display()))
            .and_then(|()| {
                before_replacing();
                move_aside(area, &target, false, &mut moved)
            })
            .and_then(|()| area.exit_cleanly());
        if let Err(problem) = result {
            let detail = put_back(&target, &moved, problem);
            return Err(format!("移旁受损核心库失败：{detail}"));
        }
        Some(target.display().to_string())
    } else {
        area.exit_cleanly()
            .map_err(|e| format!("新建空库清除退出标记失败：{e}"))?;
        None
    };

    // 清理可能由更早中断的恢复留下的暂存文件与待处理标记（不动 ledger/、blobs/、backups/）。
    let partial = core.with_extension("db.partial");
    if let Err(e) = std::fs::remove_file(&partial)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        eprintln!("[durio] 清理残留暂存文件 {} 失败：{e}", partial.display());
    }
    let pending = area.root().join(RULES_PENDING);
    if let Err(e) = std::fs::remove_file(&pending)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        eprintln!("[durio] 清理残留待处理标记 {} 失败：{e}", pending.display());
    }
    if let Err(problem) = crate::detached_jobs::clear_all_jobs_dir(area) {
        eprintln!("[durio] {problem}");
    }
    sync_dir(area.root())?;
    Ok(FreshStoreCreated { replaced })
}

/// 共享核心库替换原语（票 115／151／152）：
/// 将已落盘的 `partial`（`core.db.partial`）原子安装为新的 `core.db`，同时把当前核心库（含
/// `-wal`/`-shm`/`-journal`）与可选 `providers.noindex/` 移旁保留至 `replaced/core-<ms>[-corrupt]/`，
/// 并在替换前写下 `RULES_PENDING` 标记以便下次启动自动重放账本与停用保存规则。
/// 任一步失败时自动将所有已移旁项移回原位、清理 `partial` 与本次写下的标记（保留更早尚未消费的标记）。
pub(crate) fn replace_core_from_partial(
    area: &AppDataArea,
    partial: &Path,
    marker_payload: &str,
    corrupt_suffix: bool,
    sideline_providers: bool,
) -> Result<PathBuf, String> {
    let replaced = next_replaced_store_dir(area, corrupt_suffix);
    let mut moved = vec![];
    // 标记先于替换落盘：之后任一时刻退出，下一次启动都会重放账本并停用规则。恢复失败只撤掉本次写下的标记；
    // 上一次恢复留下、尚未被启动消费的标记保留。
    let marker = area.root().join(RULES_PENDING);
    let earlier_marker = marker.exists();
    let result = std::fs::create_dir_all(replaced.parent().expect("replaced 目录有上级"))
        .and_then(|()| std::fs::create_dir(&replaced))
        .map_err(|e| format!("无法建立 {}：{e}", replaced.display()))
        .and_then(|()| {
            std::fs::write(&marker, marker_payload.as_bytes())
                .and_then(|()| File::open(&marker)?.sync_all())
                .map_err(|e| format!("无法写下待处理标记 {}：{e}", marker.display()))
        })
        .and_then(|()| {
            before_replacing();
            move_aside(area, &replaced, sideline_providers, &mut moved)
        })
        .and_then(|()| install(area, partial));
    if let Err(problem) = result {
        let _ = std::fs::remove_file(partial);
        let mut detail = put_back(&replaced, &moved, problem);
        if !earlier_marker
            && let Err(e) = std::fs::remove_file(&marker)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            detail.push_str(&format!("；待处理标记 {} 未能清除：{e}", marker.display()));
        }
        return Err(detail);
    }
    Ok(replaced)
}

fn next_replaced_store_dir(area: &AppDataArea, corrupt_suffix: bool) -> PathBuf {
    let mut at_ms = crate::shared::now_millis();
    loop {
        let candidate = replaced_store_dir_with_suffix(area, at_ms, corrupt_suffix);
        if candidate.symlink_metadata().is_err() {
            return candidate;
        }
        at_ms = at_ms.saturating_add(1);
    }
}

fn move_aside(
    area: &AppDataArea,
    to: &Path,
    sideline_providers: bool,
    moved: &mut Vec<(PathBuf, PathBuf)>,
) -> Result<(), String> {
    let core = area.core_db();
    for suffix in CORE_FILES {
        let from = PathBuf::from(format!("{}{suffix}", core.display()));
        if from.symlink_metadata().is_err() {
            continue;
        }
        let kept = to.join(from.file_name().expect("核心库文件有文件名"));
        std::fs::rename(&from, &kept)
            .map_err(|e| format!("无法把 {} 移到 {}：{e}", from.display(), to.display()))?;
        moved.push((from, kept));
    }
    if sideline_providers {
        let providers = area.providers_dir();
        if providers.symlink_metadata().is_ok() {
            let kept = to.join(providers.file_name().expect("providers 目录有目录名"));
            std::fs::rename(&providers, &kept).map_err(|e| {
                format!("无法把 {} 移到 {}：{e}", providers.display(), to.display())
            })?;
            moved.push((providers, kept));
        }
    }
    sync_dir(to).and_then(|()| sync_dir(area.root()))
}

/// 把来源库文件复制到 `core.db.partial` 并落盘；来源只被读取。上一次恢复中途退出留下的 `.partial` 被覆盖。
pub(crate) fn copy_partial(area: &AppDataArea, source: &Path) -> Result<PathBuf, String> {
    let partial = area.core_db().with_extension("db.partial");
    let mut target =
        File::create(&partial).map_err(|e| format!("无法建立 {}：{e}", partial.display()))?;
    let copied = File::open(source)
        .and_then(|mut src| std::io::copy(&mut src, &mut target))
        .and_then(|_| target.sync_all());
    if let Err(e) = copied {
        let _ = std::fs::remove_file(&partial);
        return Err(format!("无法把 {} 复制为核心库：{e}", source.display()));
    }
    Ok(partial)
}

/// 把落盘的副本改名为 `core.db`。
fn install(area: &AppDataArea, partial: &Path) -> Result<(), String> {
    std::fs::rename(partial, area.core_db())
        .map_err(|e| format!("无法把 {} 改名为核心库：{e}", partial.display()))?;
    sync_dir(area.root())
}

#[cfg(test)]
thread_local! {
    /// 测试在快照副本与待处理标记都已落盘、当前核心库尚未移走时观察或布置数据区。
    pub(super) static BEFORE_REPLACING: std::cell::RefCell<Option<Box<dyn FnOnce()>>> =
        Default::default();
}

fn before_replacing() {
    #[cfg(test)]
    if let Some(probe) = BEFORE_REPLACING.with_borrow_mut(Option::take) {
        probe();
    }
}

/// 失败时把移走的文件移回原处；移回也失败时，原因里写明文件现在在哪里。
fn put_back(replaced: &Path, moved: &[(PathBuf, PathBuf)], problem: String) -> String {
    let mut detail = problem;
    for (original, kept) in moved {
        if let Err(e) = std::fs::rename(kept, original) {
            detail.push_str(&format!(
                "；{} 未能移回，仍在 {}：{e}",
                original.display(),
                kept.display()
            ));
        }
    }
    let _ = std::fs::remove_dir(replaced);
    detail
}

/// 启动流程在迁移之后、进入主界面之前调用（票 116）：快照恢复留下的待处理标记还在时，停用恢复出的库里
/// 全部保存规则，再清除标记。
/// 停用在一个事务里完成，提交之后才清除标记；提交后、清除前退出时，下一次启动再做一遍也只是保持全部停用
/// （用户此时还没有进入主界面，不可能已经重新启用）。
pub fn disable_rules_after_restore(
    area: &AppDataArea,
    store: &mut crate::store::CoreStore,
) -> Result<(), String> {
    let marker = area.root().join(RULES_PENDING);
    if !marker.exists() {
        return Ok(());
    }
    store
        .disable_rules_after_snapshot_restore()
        .map_err(|e| format!("快照恢复后停用保存的审批规则失败，未进入主界面：{e}"))?;
    // 票 176：无论来自迁移前快照还是完整备份，恢复后的首次启动都须清空后台作业运行期脱离字段。
    store
        .strip_detached_runtime_fields()
        .map_err(|e| format!("恢复后剥离后台作业运行期脱离字段失败，未进入主界面：{e}"))?;
    std::fs::remove_file(&marker)
        .map_err(|e| format!("无法清除待处理标记 {}：{e}", marker.display()))?;
    sync_dir(area.root())
}

/// 快照恢复后的第一次启动（票 116 的待处理标记还在）：按撤销与清除账本重放，返回起了作用的条数；不是这样的启动
/// 为 None。重放之后、标记清除之前退出时，下一次启动再重放一遍也没有额外效果。
pub fn replay_ledger_after_restore(
    area: &AppDataArea,
    store: &mut crate::store::CoreStore,
    blobs: &crate::blob_store::BlobStore,
) -> Result<Option<u32>, String> {
    if !area.root().join(RULES_PENDING).exists() {
        return Ok(None);
    }
    crate::ledger::replay(&crate::ledger::Ledger::new(area), store, blobs)
        .map(Some)
        .map_err(|e| format!("快照恢复后按撤销与清除账本重放失败，未进入主界面：{e}"))
}

fn sync_dir(dir: &Path) -> Result<(), String> {
    File::open(dir)
        .and_then(|d| d.sync_all())
        .map_err(|e| format!("无法落盘目录 {}：{e}", dir.display()))
}

#[cfg(test)]
mod tests;
