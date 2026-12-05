//! 独立后台作业崩溃脱离运行期文件、`jobs/` 私有凭证与全局活作业登记（票 176）。
//!
//! - `jobs/` 独立于 `core.db` 存在（`0o700`、排除 Time Machine、排除完整备份）；
//! - 明文重连令牌仅存于 `jobs/<16-hex>.token` / `.next.token`（`0o600` + `O_NOFOLLOW` + 目录 `fsync`），
//!   绝不写入 `core.db` 或宿主日志；
//! - `jobs/live-registry.json` 维护全部已 `armed` 脱离监督器的 OS 身份，供 `Host` 与 `BlockedStartup`
//!   在 `core.db` 损坏或不可读时依然执行 fail-closed 的全局活作业恢复拦截。

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{FileTypeExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use durio_platform::{Platform, validate_unix_socket_path};
use durio_protocol::app::{ExecutionBlocker, ExecutionBlockerKind};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::data_area::{AppDataArea, JOBS_DIR};
use crate::shared::{constant_time_eq, unpoisoned};

pub const LIVE_REGISTRY_FILE: &str = "live-registry.json";
const LIVE_REGISTRY_VERSION: u32 = 1;

static REGISTRY_LOCK: Mutex<()> = Mutex::new(());

/// `jobs/live-registry.json` 的磁盘结构（原子替换，0600）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveRegistryFile {
    pub version: u32,
    pub entries: Vec<LiveDetachedJobEntry>,
}

/// 单个已 `armed` 脱离后台作业的 OS 级活作业登记项。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveDetachedJobEntry {
    pub job_id: String,
    pub instance_id: String,
    pub session_id: String,
    pub workspace_id: String,
    pub workspace_root: String,
    pub command: String,
    pub detached_socket: String,
    pub supervisor_pid: u32,
    pub supervisor_started_micros: u64,
    pub boot_id: String,
    pub armed_at: i64,
}

/// 启动重连时从本地 `.token` / `.next.token` 匹配到的明文凭据。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchedReattachToken {
    pub token: String,
    pub matched_pending: bool,
    /// 命中的明文是否来自 `.next.token`：只要来自 `.next.token`（含 DB 已推进 current 但 rename 未完成），
    /// 写入新 `.next.token` 前必须先原子镜像到 `.token`，避免抹掉磁盘上唯一有效令牌。
    pub from_next_file: bool,
}

/// 铸造 256-bit 随机十六进制重连令牌（不落库，只写 `jobs/<16-hex>.token`）。
pub fn mint_reattach_token() -> String {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).expect("OS CSPRNG 可用");
    hex_lower(&bytes)
}

/// 铸造 `jobs/<16-hex>.sock` 相对路径。
pub fn mint_detached_socket_rel() -> String {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).expect("OS CSPRNG 可用");
    format!("{JOBS_DIR}/{}.sock", hex_lower(&bytes))
}

/// 计算字节切片的 64 位小写十六进制 SHA-256 摘要。
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex_lower(&Sha256::digest(bytes))
}

/// 校验并提取 `jobs/<16-hex>.sock` 的 16 位十六进制茎名，拒绝任何目录穿越或非法文件名。
pub fn validate_detached_socket_rel(rel: &str) -> Result<&str, String> {
    let Some(rest) = rel.strip_prefix("jobs/") else {
        return Err(format!("脱离 socket 相对路径必须位于 jobs/ 下：{rel}"));
    };
    let Some(stem) = rest.strip_suffix(".sock") else {
        return Err(format!("脱离 socket 必须以 .sock 结尾：{rel}"));
    };
    if stem.len() != 16 || !stem.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return Err(format!("脱离 socket 名称必须为 16 位小写十六进制：{rel}"));
    }
    Ok(stem)
}

/// 解析脱离 socket 的绝对路径并严格校核 `sun_path` 原始字节（含 `\0` 严格 `< 104` 字节）。
pub fn resolve_detached_socket_path(area: &AppDataArea, rel: &str) -> Result<PathBuf, String> {
    let stem = validate_detached_socket_rel(rel)?;
    let path = area.jobs_dir().join(format!("{stem}.sock"));
    validate_unix_socket_path(&path).map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn token_path_for_socket(area: &AppDataArea, rel: &str) -> Result<PathBuf, String> {
    let stem = validate_detached_socket_rel(rel)?;
    Ok(area.jobs_dir().join(format!("{stem}.token")))
}

pub fn next_token_path_for_socket(area: &AppDataArea, rel: &str) -> Result<PathBuf, String> {
    let stem = validate_detached_socket_rel(rel)?;
    Ok(area.jobs_dir().join(format!("{stem}.next.token")))
}

pub fn live_registry_path(area: &AppDataArea) -> PathBuf {
    area.jobs_dir().join(LIVE_REGISTRY_FILE)
}

/// 以 `0o600` + `O_NOFOLLOW` + 临时文件 `fsync` + 原子 `rename` + 目录 `fsync` 写出私有文件。
pub fn write_private_atomic(path: &Path, content: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| format!("私有文件缺少上级目录：{}", path.display()))?;
    let parent_meta = std::fs::symlink_metadata(parent)
        .map_err(|e| format!("无法核验私有目录 {}：{e}", parent.display()))?;
    if !parent_meta.file_type().is_dir() {
        return Err(format!(
            "私有目录 {} 不是实体目录（拒绝跟随符号链接）",
            parent.display()
        ));
    }
    if let Ok(meta) = std::fs::symlink_metadata(path)
        && meta.file_type().is_symlink()
    {
        return Err(format!(
            "目标私有文件 {} 是符号链接，拒绝覆盖",
            path.display()
        ));
    }

    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| format!("非法私有文件名：{}", path.display()))?;
    let tmp = parent.join(format!(".{file_name}.tmp-{}", uuid::Uuid::now_v7()));
    let write_res = (|| -> std::io::Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&tmp)?;
        file.write_all(content)?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(e) = write_res {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("写入私有文件 {} 失败：{e}", path.display()));
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("原子发布私有文件 {} 失败：{e}", path.display()));
    }
    sync_dir(parent)
}

/// 以 `O_NOFOLLOW` 读取私有文件并核验其为普通文件且不向同组／其他用户开放权限（`mode & 0o077 == 0`）。
pub fn read_private_file(path: &Path) -> Result<Option<String>, String> {
    let mut file = match OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
    {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => {
            return Err(format!(
                "无法安全读取私有文件 {}（拒绝符号链接或无权访问）：{e}",
                path.display()
            ));
        }
    };
    let meta = file
        .metadata()
        .map_err(|e| format!("无法核验私有文件元数据 {}：{e}", path.display()))?;
    if !meta.file_type().is_file() {
        return Err(format!("私有路径 {} 不是普通文件", path.display()));
    }
    if (meta.permissions().mode() & 0o077) != 0 {
        return Err(format!(
            "私有文件 {} 权限过宽（{:04o}），拒绝信任",
            path.display(),
            meta.permissions().mode() & 0o7777
        ));
    }
    let mut buf = String::new();
    file.read_to_string(&mut buf)
        .map_err(|e| format!("读取私有文件 {} 失败：{e}", path.display()))?;
    Ok(Some(buf.trim().to_owned()))
}

/// 不跟随符号链接安全删除私有文件或 Unix socket。
pub fn remove_private_file_no_follow(path: &Path) {
    if let Ok(meta) = std::fs::symlink_metadata(path) {
        let ft = meta.file_type();
        if ft.is_file() || ft.is_socket() {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// `finalize` 阶段将 `.next.token` 原子晋升为 `.token` 并落盘目录。
pub fn promote_next_token(area: &AppDataArea, rel: &str) -> Result<(), String> {
    let cur = token_path_for_socket(area, rel)?;
    let next = next_token_path_for_socket(area, rel)?;
    if let Ok(meta) = std::fs::symlink_metadata(&cur)
        && meta.file_type().is_symlink()
    {
        return Err(format!(
            "目标令牌路径 {} 是符号链接，拒绝晋升",
            cur.display()
        ));
    }
    if let Ok(meta) = std::fs::symlink_metadata(&next) {
        if meta.file_type().is_symlink() {
            return Err(format!(
                "候选令牌路径 {} 是符号链接，拒绝晋升",
                next.display()
            ));
        }
        std::fs::rename(&next, &cur)
            .map_err(|e| format!("无法晋升候选重连令牌 {}：{e}", cur.display()))?;
        sync_dir(&area.jobs_dir())?;
    }
    Ok(())
}

/// 清理单个作业的全部 `jobs/` 运行期文件（`.sock` / `.token` / `.next.token`）。
pub fn cleanup_job_files(area: &AppDataArea, rel: &str) {
    if let Ok(stem) = validate_detached_socket_rel(rel) {
        let dir = area.jobs_dir();
        remove_private_file_no_follow(&dir.join(format!("{stem}.sock")));
        remove_private_file_no_follow(&dir.join(format!("{stem}.token")));
        remove_private_file_no_follow(&dir.join(format!("{stem}.next.token")));
        let _ = sync_dir(&dir);
    }
}

/// 匹配本地 `.token` 与 `.next.token` 文件以支持二次崩溃后的幂等重连。
pub fn match_reattach_token(
    area: &AppDataArea,
    rel: &str,
    current_sha256: &str,
    pending_sha256: Option<&str>,
) -> Result<MatchedReattachToken, String> {
    let cur_path = token_path_for_socket(area, rel)?;
    let next_path = next_token_path_for_socket(area, rel)?;
    let cur = read_private_file(&cur_path)?;
    let next = read_private_file(&next_path)?;

    if let Some(tok) = cur.as_ref()
        && constant_time_eq(
            sha256_hex(tok.as_bytes()).as_bytes(),
            current_sha256.as_bytes(),
        )
    {
        return Ok(MatchedReattachToken {
            token: tok.clone(),
            matched_pending: false,
            from_next_file: false,
        });
    }
    // 二次崩溃发生在 core.db 刚推进 reattach_token_sha256 = next_sha 但 rename(.next.token -> .token) 尚未完成前：
    if let Some(tok) = next.as_ref()
        && constant_time_eq(
            sha256_hex(tok.as_bytes()).as_bytes(),
            current_sha256.as_bytes(),
        )
    {
        return Ok(MatchedReattachToken {
            token: tok.clone(),
            matched_pending: false,
            from_next_file: true,
        });
    }
    if let Some(pending) = pending_sha256 {
        if let Some(tok) = next.as_ref()
            && constant_time_eq(sha256_hex(tok.as_bytes()).as_bytes(), pending.as_bytes())
        {
            return Ok(MatchedReattachToken {
                token: tok.clone(),
                matched_pending: true,
                from_next_file: true,
            });
        }
        if let Some(tok) = cur.as_ref()
            && constant_time_eq(sha256_hex(tok.as_bytes()).as_bytes(), pending.as_bytes())
        {
            return Ok(MatchedReattachToken {
                token: tok.clone(),
                matched_pending: true,
                from_next_file: false,
            });
        }
    }
    Err("本地脱离重连凭据缺失、被篡改或与核心库摘要不匹配".into())
}

/// 原子写入或更新 `jobs/live-registry.json` 中的一条已 `armed` 脱离作业记录。
pub fn upsert_live_registry_entry(
    area: &AppDataArea,
    platform: &impl Platform,
    entry: LiveDetachedJobEntry,
) -> Result<(), String> {
    let _guard = unpoisoned(&REGISTRY_LOCK);
    area.prepare_jobs_dir(platform)
        .map_err(|e| format!("无法准备 jobs/ 私有运行目录：{e}"))?;
    let path = live_registry_path(area);
    let mut reg = load_live_registry_unlocked(&path)?.unwrap_or(LiveRegistryFile {
        version: LIVE_REGISTRY_VERSION,
        entries: Vec::new(),
    });
    reg.entries.retain(|e| e.job_id != entry.job_id);
    reg.entries.push(entry);
    let bytes = serde_json::to_vec_pretty(&reg)
        .map_err(|e| format!("序列化 jobs/live-registry.json 失败：{e}"))?;
    write_private_atomic(&path, &bytes)
}

/// 从 `jobs/live-registry.json` 移除已完成或已撤防的作业；表空时删除该文件确保干净退出零残留。
pub fn remove_live_registry_entry(area: &AppDataArea, job_id: &str) -> Result<(), String> {
    let _guard = unpoisoned(&REGISTRY_LOCK);
    let path = live_registry_path(area);
    let Some(mut reg) = load_live_registry_unlocked(&path)? else {
        return Ok(());
    };
    let before = reg.entries.len();
    reg.entries.retain(|e| e.job_id != job_id);
    if reg.entries.len() == before {
        return Ok(());
    }
    if reg.entries.is_empty() {
        remove_private_file_no_follow(&path);
        let _ = sync_dir(&area.jobs_dir());
        return Ok(());
    }
    let bytes = serde_json::to_vec_pretty(&reg)
        .map_err(|e| format!("序列化 jobs/live-registry.json 失败：{e}"))?;
    write_private_atomic(&path, &bytes)
}

/// 清理 `jobs/` 内全部过期运行期文件（仅在已通过全局活作业拦截确认无活作业后调用，例如恢复核心库或新建空库）。
pub fn clear_all_jobs_dir(area: &AppDataArea) -> Result<(), String> {
    let _guard = unpoisoned(&REGISTRY_LOCK);
    let dir = area.jobs_dir();
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("无法读取 jobs/ 目录 {}：{e}", dir.display())),
    };
    for entry in entries {
        let Ok(entry) = entry else { continue };
        remove_private_file_no_follow(&entry.path());
    }
    sync_dir(&dir)
}

/// 独立于 `core.db` 核查当前数据区是否存在仍在运行的脱离后台作业（fail-closed；票 176）。
/// 同时服务于实时宿主（`Host::restore_from_full_backup`）与受损/受阻启动页（`BlockedStartup`）。
pub fn live_detached_job_blockers(
    area: &AppDataArea,
    platform: &impl Platform,
) -> Result<Vec<ExecutionBlocker>, String> {
    let _guard = unpoisoned(&REGISTRY_LOCK);
    let path = live_registry_path(area);
    let mut blockers = Vec::new();
    let mut seen_sockets = std::collections::HashSet::new();
    collect_registry_blockers(&path, platform, &mut blockers, &mut seen_sockets);
    collect_stray_socket_blockers(area, &seen_sockets, &mut blockers);
    Ok(blockers)
}

fn collect_registry_blockers(
    path: &Path,
    platform: &impl Platform,
    blockers: &mut Vec<ExecutionBlocker>,
    seen_sockets: &mut std::collections::HashSet<String>,
) {
    match load_live_registry_unlocked(path) {
        Ok(Some(reg)) if !reg.entries.is_empty() => match platform.boot_id() {
            Ok(current_boot) => {
                for entry in reg.entries {
                    if let Some(blocker) = probe_live_entry(platform, &current_boot, &entry) {
                        seen_sockets.insert(entry.detached_socket);
                        blockers.push(blocker);
                    }
                }
            }
            Err(err) => blockers.push(fail_closed_blocker(
                "detached-registry-boot",
                format!("无法核验当前开机标识，按保守策略阻止破坏性恢复（{err}）"),
            )),
        },
        Ok(_) => {}
        Err(err) => blockers.push(fail_closed_blocker(
            "detached-registry-corrupt",
            format!(
                "活作业登记文件 jobs/live-registry.json 不可读或已损坏，保守阻止破坏性恢复：{err}"
            ),
        )),
    }
}

fn collect_stray_socket_blockers(
    area: &AppDataArea,
    seen_sockets: &std::collections::HashSet<String>,
    blockers: &mut Vec<ExecutionBlocker>,
) {
    // 兜底核查：即使 live-registry.json 被删除，若 jobs/ 下仍有可连接的活 socket，
    // 或 jobs/ 不可读（PermissionDenied / EIO 等非 NotFound 错误），均按 fail-closed 拦截。
    let entries = match std::fs::read_dir(area.jobs_dir()) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
        Err(e) => {
            blockers.push(fail_closed_blocker(
                "detached-jobs-dir-unreadable",
                format!(
                    "无法读取 jobs/ 目录 {}，按保守策略阻止破坏性恢复：{e}",
                    area.jobs_dir().display()
                ),
            ));
            return;
        }
    };
    for entry_res in entries {
        let entry = match entry_res {
            Ok(entry) => entry,
            Err(e) => {
                blockers.push(fail_closed_blocker(
                    "detached-jobs-dir-entry-unreadable",
                    format!("读取 jobs/ 目录项失败，按保守策略阻止破坏性恢复：{e}"),
                ));
                continue;
            }
        };
        let p = entry.path();
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !name.ends_with(".sock") {
            continue;
        }
        let rel = format!("{JOBS_DIR}/{name}");
        if seen_sockets.contains(&rel) {
            continue;
        }
        match std::fs::symlink_metadata(&p) {
            Ok(meta) if meta.file_type().is_socket() => {
                match std::os::unix::net::UnixStream::connect(&p) {
                    Ok(_) => blockers.push(fail_closed_blocker(
                        &rel,
                        format!("检测到仍在监听的脱离后台作业通道 {rel}，必须先停止或重连后再恢复"),
                    )),
                    Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                        blockers.push(fail_closed_blocker(
                            &rel,
                            format!("无权探测脱离后台作业通道 {rel}，按保守策略阻止恢复：{e}"),
                        ));
                    }
                    Err(_) => {}
                }
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => blockers.push(fail_closed_blocker(
                &rel,
                format!("无法核验脱离通道文件 {rel} 元数据，按保守策略阻止恢复：{e}"),
            )),
        }
    }
}

/// 合并核心库阻塞项与 `jobs/live-registry.json` 活作业阻塞项，按 `(kind, id)` 去重。
pub fn merge_execution_blockers(
    mut core_blockers: Vec<ExecutionBlocker>,
    detached_blockers: Vec<ExecutionBlocker>,
) -> Vec<ExecutionBlocker> {
    for b in detached_blockers {
        if !core_blockers
            .iter()
            .any(|existing| existing.kind == b.kind && existing.id == b.id)
        {
            core_blockers.push(b);
        }
    }
    core_blockers
}

/// 将活作业阻塞项格式化为 `BlockedStartup::restore_snapshot` / `create_fresh_store` 的明确拒绝说明。
pub fn format_live_job_block_error(blockers: &[ExecutionBlocker]) -> String {
    let summary: Vec<String> = blockers
        .iter()
        .map(|b| format!("{}（{}）", b.label, b.detail))
        .collect();
    format!(
        "存在仍在运行的脱离后台作业或未核验活作业登记，禁止执行备份／快照恢复或新建空库：{}",
        summary.join("；")
    )
}

fn probe_live_entry(
    platform: &impl Platform,
    current_boot: &str,
    entry: &LiveDetachedJobEntry,
) -> Option<ExecutionBlocker> {
    if entry.boot_id != current_boot {
        return None;
    }
    match platform.running_process(entry.supervisor_pid) {
        Ok(Some(proc)) if proc.identity.started_micros == entry.supervisor_started_micros => {
            Some(ExecutionBlocker {
                kind: ExecutionBlockerKind::BackgroundJob,
                id: entry.job_id.clone(),
                label: format!("后台作业：{}", entry.command),
                workspace_id: entry.workspace_id.clone(),
                workspace_root: entry.workspace_root.clone(),
                detail: format!(
                    "脱离后台作业监督器仍在运行（PID {}），请先停止该后台作业或重启完成重连后再恢复",
                    entry.supervisor_pid
                ),
            })
        }
        Ok(_) => None,
        Err(err) => Some(ExecutionBlocker {
            kind: ExecutionBlockerKind::BackgroundJob,
            id: entry.job_id.clone(),
            label: format!("后台作业：{}", entry.command),
            workspace_id: entry.workspace_id.clone(),
            workspace_root: entry.workspace_root.clone(),
            detail: format!(
                "无法核验脱离后台作业监督器（PID {}）状态，按保守策略阻止恢复：{err}",
                entry.supervisor_pid
            ),
        }),
    }
}

fn fail_closed_blocker(id: &str, detail: String) -> ExecutionBlocker {
    ExecutionBlocker {
        kind: ExecutionBlockerKind::BackgroundJob,
        id: id.to_owned(),
        label: "脱离后台作业全局保护".into(),
        workspace_id: String::new(),
        workspace_root: String::new(),
        detail,
    }
}

fn load_live_registry_unlocked(path: &Path) -> Result<Option<LiveRegistryFile>, String> {
    let Some(raw) = read_private_file(path)? else {
        return Ok(None);
    };
    let parsed: LiveRegistryFile = serde_json::from_str(&raw)
        .map_err(|e| format!("解析 jobs/live-registry.json 失败：{e}"))?;
    if parsed.version != LIVE_REGISTRY_VERSION {
        return Err(format!(
            "不支持的 live-registry.json 版本：{}",
            parsed.version
        ));
    }
    Ok(Some(parsed))
}

fn sync_dir(dir: &Path) -> Result<(), String> {
    File::open(dir)
        .and_then(|d| d.sync_all())
        .map_err(|e| format!("无法落盘目录 {}：{e}", dir.display()))
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use durio_platform::current;

    #[test]
    fn private_token_files_enforce_0600_no_symlink_and_match_across_double_crash() {
        let dir = tempfile::tempdir().unwrap();
        let area = AppDataArea::acquire(dir.path()).unwrap();
        let platform = current();
        area.prepare_jobs_dir(&platform).unwrap();

        let rel = mint_detached_socket_rel();
        let cur_path = token_path_for_socket(&area, &rel).unwrap();
        let next_path = next_token_path_for_socket(&area, &rel).unwrap();

        let t1 = mint_reattach_token();
        let t2 = mint_reattach_token();
        let sha1 = sha256_hex(t1.as_bytes());
        let sha2 = sha256_hex(t2.as_bytes());

        write_private_atomic(&cur_path, t1.as_bytes()).unwrap();
        assert_eq!(
            std::fs::metadata(&cur_path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        // Normal match against current token.
        let m1 = match_reattach_token(&area, &rel, &sha1, None).unwrap();
        assert_eq!(m1.token, t1);
        assert!(!m1.matched_pending);
        assert!(!m1.from_next_file);

        // Crash after DB promoted reattach_token_sha256 = sha2 before rename(.next.token -> .token):
        write_private_atomic(&next_path, t2.as_bytes()).unwrap();
        let m2 = match_reattach_token(&area, &rel, &sha2, None).unwrap();
        assert_eq!(m2.token, t2);
        assert!(!m2.matched_pending);
        assert!(m2.from_next_file);

        // Promote next -> current, then tamper mode to 0o644 -> must fail closed!
        promote_next_token(&area, &rel).unwrap();
        assert!(!next_path.exists());
        std::fs::set_permissions(&cur_path, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(
            match_reattach_token(&area, &rel, &sha2, None).is_err(),
            "world/group readable token file must be rejected"
        );

        // Symlink at token path must be rejected on read & write!
        std::fs::remove_file(&cur_path).unwrap();
        let outside = dir.path().join("outside.txt");
        std::fs::write(&outside, &t2).unwrap();
        std::os::unix::fs::symlink(&outside, &cur_path).unwrap();
        assert!(read_private_file(&cur_path).is_err());
        assert!(write_private_atomic(&cur_path, b"overwrite").is_err());

        // Socket stem validation rejects 16-char non-hex AND valid-hex wrong-length names independently.
        assert!(validate_detached_socket_rel("jobs/0123456789abcdeg.sock").is_err());
        assert!(validate_detached_socket_rel("jobs/0123456789abcdef00.sock").is_err());
        assert!(validate_detached_socket_rel("jobs/../0123456789abcdef.sock").is_err());
    }

    #[test]
    fn live_registry_blocks_live_current_process_and_fails_closed_on_corrupt_registry() {
        let dir = tempfile::tempdir().unwrap();
        let area = AppDataArea::acquire(dir.path()).unwrap();
        let platform = current();
        let me = std::process::id();
        let started = platform
            .running_process(me)
            .unwrap()
            .unwrap()
            .identity
            .started_micros;
        let boot = platform.boot_id().unwrap();

        upsert_live_registry_entry(
            &area,
            &platform,
            LiveDetachedJobEntry {
                job_id: "job-live".into(),
                instance_id: "inst-1".into(),
                session_id: "sess-1".into(),
                workspace_id: "ws-1".into(),
                workspace_root: "/tmp/ws".into(),
                command: "sleep 60".into(),
                detached_socket: "jobs/0123456789abcdef.sock".into(),
                supervisor_pid: me,
                supervisor_started_micros: started,
                boot_id: boot.clone(),
                armed_at: 1000,
            },
        )
        .unwrap();

        let blockers = live_detached_job_blockers(&area, &platform).unwrap();
        assert_eq!(blockers.len(), 1);
        assert_eq!(blockers[0].id, "job-live");

        // Stale boot_id does not falsely block.
        upsert_live_registry_entry(
            &area,
            &platform,
            LiveDetachedJobEntry {
                job_id: "job-live".into(),
                instance_id: "inst-1".into(),
                session_id: "sess-1".into(),
                workspace_id: "ws-1".into(),
                workspace_root: "/tmp/ws".into(),
                command: "sleep 60".into(),
                detached_socket: "jobs/0123456789abcdef.sock".into(),
                supervisor_pid: me,
                supervisor_started_micros: started,
                boot_id: "different-boot-id".into(),
                armed_at: 1000,
            },
        )
        .unwrap();
        assert!(
            live_detached_job_blockers(&area, &platform)
                .unwrap()
                .is_empty()
        );

        // Corrupt JSON fails closed with a blocker!
        write_private_atomic(&live_registry_path(&area), b"{corrupt").unwrap();
        let corrupt = live_detached_job_blockers(&area, &platform).unwrap();
        assert_eq!(corrupt.len(), 1);
        assert!(corrupt[0].detail.contains("live-registry.json"));

        // Removing all entries deletes live-registry.json cleanly.
        std::fs::remove_file(live_registry_path(&area)).unwrap();
        upsert_live_registry_entry(
            &area,
            &platform,
            LiveDetachedJobEntry {
                job_id: "job-x".into(),
                instance_id: "inst-x".into(),
                session_id: "sess-x".into(),
                workspace_id: "ws-1".into(),
                workspace_root: "/tmp/ws".into(),
                command: "sleep 60".into(),
                detached_socket: "jobs/abcdef0123456789.sock".into(),
                supervisor_pid: me,
                supervisor_started_micros: started,
                boot_id: boot,
                armed_at: 1000,
            },
        )
        .unwrap();
        remove_live_registry_entry(&area, "job-x").unwrap();
        assert!(!live_registry_path(&area).exists());
    }

    #[test]
    fn stray_socket_scan_fails_closed_when_jobs_dir_is_unreadable() {
        let dir = tempfile::tempdir().unwrap();
        let area = AppDataArea::acquire(dir.path()).unwrap();
        let platform = current();
        area.prepare_jobs_dir(&platform).unwrap();
        let jobs_dir = area.jobs_dir();

        struct RestorePerm(PathBuf);
        impl Drop for RestorePerm {
            fn drop(&mut self) {
                let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o700));
            }
        }
        let _restore = RestorePerm(jobs_dir.clone());
        std::fs::set_permissions(&jobs_dir, std::fs::Permissions::from_mode(0o000)).unwrap();

        let blockers = live_detached_job_blockers(&area, &platform).unwrap();
        assert!(
            !blockers.is_empty(),
            "unreadable jobs/ directory must fail closed with a blocker instead of returning empty"
        );
        assert!(
            blockers
                .iter()
                .any(|b| b.id == "detached-jobs-dir-unreadable"
                    || b.id == "detached-registry-corrupt"),
            "unexpected blockers: {blockers:?}"
        );
    }
}
