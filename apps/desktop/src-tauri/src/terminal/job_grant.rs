//! 独立后台作业授权事实源、只读核实与按授权重启复算（票 174 P0-7）。
//!
//! - 严格区分运行期 `ExecutionGrant`（Seatbelt profile 参数）与持久化独立作业授权记录；
//! - `read_only_verified` 仅在真实启动 Seatbelt profile 明确证明对目标 Workspace、`.git` 及共享 Git
//!   元数据根均无写权限（且 `DirectoryIdentity` 核对一致）时才为 `true`；任何无法核实一律 fail-closed 判为可写；
//! - 接管与按授权重启均逐项复核禁区、Workspace 规则、批准有效性与过期时间，绝不静默提权。

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use durio_platform::{DirectoryIdentity, Identified, Platform};
use durio_protocol::app::{AccessSource, DirectoryState, GrantedAccess};
use durio_protocol::control::AccessAction;
use durio_protocol::supervisor::ExecutionGrant;
use serde::{Deserialize, Serialize};

use crate::approvals;
use crate::shared::now_millis;
use crate::store::{CoreStore, StoredBackgroundJob};
use crate::supervisor::SupervisorHub;
use crate::toolchain::Toolchain;
use crate::workspace_execution::{self, Prepared};
use crate::write_lease::WriteScope;

/// 持久化在 `background_job_grant.write_scope_json` 中的写入范围与保留批准绑定。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersistedWriteScope {
    pub workspace_id: String,
    pub root_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root_volume_hex: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root_object: Option<u64>,
    #[serde(default)]
    pub extra_writable_paths: Vec<String>,
    #[serde(default)]
    pub git_metadata_paths: Vec<String>,
    /// `dev_server keep` 经用户审批保留时绑定的审批 ID；撤销该审批后禁止按作业授权重启。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_approval_id: Option<String>,
}

/// 持久化在 `background_job.command_json` 中的受管命令规格。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PersistedCommandSpec<'a> {
    kind: &'a str,
    script: &'a str,
    pty: bool,
    service_port: Option<u16>,
}

pub fn command_spec_json(command: &str, pty: bool, service_port: Option<u16>) -> String {
    serde_json::to_string(&PersistedCommandSpec {
        kind: "shell",
        script: command,
        pty,
        service_port,
    })
    .expect("PersistedCommandSpec serializes")
}

/// 从目标 Workspace、目录身份与补充授权构造持久化写入范围快照。
pub fn build_write_scope(
    workspace_id: &str,
    root_path: &str,
    identity: Option<DirectoryIdentity>,
    access: &[GrantedAccess],
    keep_approval_id: Option<&str>,
) -> PersistedWriteScope {
    let extra_writable_paths = access
        .iter()
        .filter(|a| a.action == AccessAction::Write)
        .map(|a| canonical_string(Path::new(&a.path)))
        .collect();
    let git_metadata_paths = crate::git_read::metadata_paths(Path::new(root_path))
        .unwrap_or_default()
        .into_iter()
        .map(|p| p.display().to_string())
        .collect();
    PersistedWriteScope {
        workspace_id: workspace_id.to_owned(),
        root_path: canonical_string(Path::new(root_path)),
        root_volume_hex: identity.map(|id| crate::blob_store::hex(&id.volume)),
        root_object: identity.map(|id| id.object),
        extra_writable_paths,
        git_metadata_paths,
        keep_approval_id: keep_approval_id.map(str::to_owned),
    }
}

/// 将持久化写入范围展开为全部需原子获取的 [`WriteScope`]（含 Workspace 根、额外可写路径与共享 Git 元数据根）。
pub fn write_scopes_for(scope: &PersistedWriteScope) -> Vec<WriteScope> {
    let primary_id = decode_identity(scope.root_volume_hex.as_deref(), scope.root_object);
    let mut scopes = vec![WriteScope::new(&scope.root_path, primary_id)];
    for extra in scope
        .extra_writable_paths
        .iter()
        .chain(scope.git_metadata_paths.iter())
    {
        let extra_scope = WriteScope::new(extra, current_identity(Path::new(extra)));
        if !scopes.iter().any(|existing| existing == &extra_scope) {
            scopes.push(extra_scope);
        }
    }
    scopes
}

/// 供启动预锁统一解析写入范围（票 176）：优先使用持久化 `write_scope_json`，缺失或历史空对象 `{}` 时回退 Workspace 根。
pub fn parse_write_scopes_fallback(
    workspace_root: &str,
    root_identity: Option<DirectoryIdentity>,
    write_scope_json: Option<&str>,
) -> Vec<WriteScope> {
    if let Some(raw) = write_scope_json
        && let Ok(persisted) = serde_json::from_str::<PersistedWriteScope>(raw)
        && !persisted.root_path.is_empty()
    {
        return write_scopes_for(&persisted);
    }
    vec![WriteScope::new(workspace_root, root_identity)]
}

/// 严格按实际启动 Seatbelt profile（`ExecutionGrant`）核实该实例对目标 Workspace 及共享 Git 资源是否只读。
/// 绝不从命令名（如 `dev server`）或暂无输出推断只读；任何路径无法核实或目录身份漂移一律 fail-closed 返回 `false`。
pub fn verify_read_only_against_workspace(
    grant: &ExecutionGrant,
    workspace_root: &str,
    recorded_identity: Option<DirectoryIdentity>,
) -> bool {
    let Ok(canonical_ws) = std::fs::canonicalize(workspace_root) else {
        return false;
    };
    let current_ws_id = current_identity(&canonical_ws);
    if recorded_identity.is_some() && current_ws_id != recorded_identity {
        return false;
    }
    let Ok(git_meta) = crate::git_read::metadata_paths(&canonical_ws) else {
        return false;
    };
    let mut protected = vec![canonical_ws.clone()];
    let dot_git = canonical_ws.join(".git");
    if dot_git.exists() {
        protected.push(std::fs::canonicalize(&dot_git).unwrap_or(dot_git));
    }
    protected.extend(git_meta);

    let denied: Vec<PathBuf> = grant
        .denied
        .iter()
        .map(|d| std::fs::canonicalize(d).unwrap_or_else(|_| PathBuf::from(d)))
        .collect();

    for rw in &grant.read_write {
        let rw_path = std::fs::canonicalize(rw).unwrap_or_else(|_| PathBuf::from(rw));
        if rw_overlaps_protected(&rw_path, &protected, &denied, current_ws_id) {
            return false;
        }
    }
    true
}

fn rw_overlaps_protected(
    rw_path: &Path,
    protected: &[PathBuf],
    denied: &[PathBuf],
    ws_identity: Option<DirectoryIdentity>,
) -> bool {
    if let Some(ws_id) = ws_identity
        && current_identity(rw_path) == Some(ws_id)
    {
        return true;
    }
    protected.iter().any(|root| {
        let overlaps = rw_path.starts_with(root) || root.starts_with(rw_path);
        let fully_denied = denied.iter().any(|zone| root.starts_with(zone));
        overlaps && !fully_denied
    })
}

/// 接管或提升前核对运行中实例的实际 Seatbelt 授权仍与当前有效策略等价、未依赖已删除规则或已撤销批准，且禁区未缩小。
pub fn verify_handover_eligibility(
    store: &CoreStore,
    supervisors: &SupervisorHub,
    workspace_id: &str,
    workspace_root: &str,
    recorded_grant: &ExecutionGrant,
    recorded_access: &[GrantedAccess],
    active_run_id: Option<&str>,
) -> Result<(), String> {
    let current_denied = supervisors.denied();
    if current_denied
        .iter()
        .any(|zone| !recorded_grant.denied.contains(zone))
    {
        return Err(
            "运行中实例的 Seatbelt 禁区已落后于当前安全策略，不能接管或转为后台作业".into(),
        );
    }
    let (_, rules) = store
        .workspace_rules(workspace_id)
        .map_err(|e| format!("读取 Workspace 规则失败：{e}"))?;
    let active_approvals = match active_run_id {
        Some(run_id) => Some(
            store
                .approved_resources(run_id)
                .map_err(|e| format!("读取 Run 批准记录失败：{e}"))?,
        ),
        None => None,
    };
    let root = Path::new(workspace_root);
    for access in recorded_access {
        verify_access_entry(
            access,
            &rules,
            active_approvals.as_deref(),
            root,
            &current_denied,
        )?;
    }
    Ok(())
}

fn verify_access_entry(
    access: &GrantedAccess,
    rules: &[crate::store::SavedRule],
    active_approvals: Option<&[(String, Vec<approvals::Resource>)]>,
    workspace_root: &Path,
    denied: &[String],
) -> Result<(), String> {
    match &access.source {
        AccessSource::Rule { rule_id, .. } => {
            let still_active = rules
                .iter()
                .any(|r| r.id == *rule_id && r.path == access.path && r.action == access.action);
            if !still_active {
                return Err(format!(
                    "所依赖的 Workspace 规则 #{rule_id} 已失效或移除，不能转为后台作业"
                ));
            }
            if access.action != AccessAction::Listen
                && approvals::rule_problem(&access.path, denied).is_some()
            {
                return Err(format!(
                    "规则路径 {} 现已不可用或与禁区重叠，不能转为后台作业",
                    access.path
                ));
            }
        }
        AccessSource::Approval { approval_id } => {
            let Some(approved) = active_approvals else {
                return Err(format!(
                    "临时批准 {approval_id} 不适用于无来源 Run 的后台作业"
                ));
            };
            let matched = approved.iter().find(|(id, _)| id == approval_id);
            let Some((_, resources)) = matched else {
                return Err(format!(
                    "所依赖的批准 {approval_id} 已撤销或不可用，不能接管"
                ));
            };
            let ok = resources.iter().any(|res| {
                res.resolved == access.path
                    && res.action == access.action
                    && approvals::still_same(res, workspace_root)
            });
            if !ok {
                return Err(format!(
                    "已批准资源 {} 已发生变化，不能接管为后台作业",
                    access.path
                ));
            }
        }
        AccessSource::Job { .. } => {}
    }
    Ok(())
}

fn check_job_grant_status(job: &StoredBackgroundJob) -> Result<PersistedWriteScope, String> {
    if job.revoked_at.is_some() {
        return Err(match &job.revoke_reason {
            Some(reason) => format!("独立作业授权已撤销（{reason}），禁止重启"),
            None => "独立作业授权已撤销，禁止重启".into(),
        });
    }
    if let Some(expires_at) = job.grant_expires_at
        && expires_at <= now_millis()
    {
        return Err("独立作业授权已过期，禁止重启".into());
    }
    serde_json::from_str(&job.write_scope_json)
        .map_err(|e| format!("独立作业写入范围记录损坏，禁止重启：{e}"))
}

fn verify_job_workspace(
    job: &StoredBackgroundJob,
    persisted_scope: &PersistedWriteScope,
    store: &Arc<Mutex<CoreStore>>,
) -> Result<(String, Option<DirectoryIdentity>), String> {
    let s = CoreStore::lock(store)?;
    if let Some(approval_id) = persisted_scope.keep_approval_id.as_deref()
        && !s
            .is_approval_active(approval_id)
            .map_err(|e| format!("核验保留批准状态失败：{e}"))?
    {
        return Err(format!(
            "该后台作业依赖的保留批准 {approval_id} 已撤销，禁止重启"
        ));
    }
    let (root, identity) = s
        .workspace_root(&job.workspace_id)
        .map_err(|e| format!("读取 Workspace 登记失败：{e}"))?
        .ok_or("目标 Workspace 未登记或已移除，禁止重启后台作业")?;
    let expected = decode_identity(
        persisted_scope.root_volume_hex.as_deref(),
        persisted_scope.root_object,
    );
    if expected.is_some() && identity.is_some() && identity != expected {
        return Err("目标 Workspace 目录身份已变化，禁止按旧作业授权重启".into());
    }
    match crate::workspace::directory_state(&root, identity) {
        DirectoryState::Available { .. } => Ok((root, identity)),
        DirectoryState::Unavailable { problem } => Err(format!(
            "目标 Workspace 目录不可用（{problem:?}），禁止重启后台作业"
        )),
    }
}

/// 在拉起新监督器之前快速预检作业授权撤销、过期、保留批准与 Workspace 目录有效性（避免无谓拉起进程）。
pub fn preflight_restart(
    job: &StoredBackgroundJob,
    store: &Arc<Mutex<CoreStore>>,
) -> Result<(), String> {
    let persisted_scope = check_job_grant_status(job)?;
    verify_job_workspace(job, &persisted_scope, store).map(|_| ())
}

/// 票 176 崩溃重启重连核验：综合核查撤销、到期、`#171` 满盘撤权隔离（含 `keep_approval_id`）、
/// Workspace 有效性及依赖规则；任一项失效则返回原因，调用方通过已验真监督器执行 `stop_only: true` 收束。
pub fn check_reattach_grant_valid(
    job: &StoredBackgroundJob,
    store: &Arc<Mutex<CoreStore>>,
    quarantine: &crate::storage_gate::RevocationQuarantine,
    supervisors: &SupervisorHub,
) -> Result<PersistedWriteScope, String> {
    if let Some(reason) = quarantine.blocks_job_access(&job.access) {
        return Err(reason);
    }
    let persisted_scope = check_job_grant_status(job)?;
    if let Some(approval_id) = persisted_scope.keep_approval_id.as_deref()
        && quarantine.is_approval_revoked(approval_id)
    {
        return Err(format!(
            "后台作业依赖的保留批准 {approval_id} 已在本地撤权隔离列表中封禁"
        ));
    }
    let _ = verify_job_workspace(job, &persisted_scope, store)?;
    let denied = supervisors.denied();
    let s = CoreStore::lock(store)?;
    let (_, rules) = s
        .workspace_rules(&job.workspace_id)
        .map_err(|e| format!("读取 Workspace 规则失败：{e}"))?;
    for access in &job.access {
        verify_restart_access(access, &rules, &denied, job.read_only_verified)?;
    }
    Ok(persisted_scope)
}

/// 按持久化独立作业授权重验目录身份、规则、审批、过期时间与工具链，为新实例构造不可静默提权的启动配置。
pub struct RestartPlan {
    pub prepared: Prepared,
    pub write_scopes: Vec<WriteScope>,
    pub keep_approval_id: Option<String>,
}

pub fn build_restart_plan(
    job: &StoredBackgroundJob,
    store: &Arc<Mutex<CoreStore>>,
    supervisors: &SupervisorHub,
    toolchain: &Toolchain,
    new_instance_id: &str,
) -> Result<RestartPlan, String> {
    let persisted_scope = check_job_grant_status(job)?;
    let (root, identity) = verify_job_workspace(job, &persisted_scope, store)?;
    let basis = workspace_execution::basis(toolchain)?;
    let mut authorized =
        supervisors.authorize_with_mode(new_instance_id, &root, &basis, job.read_only_verified)?;
    apply_verified_restart_access(job, store, &mut authorized.grant)?;
    apply_verified_listen_and_readonly(job, &root, identity, &mut authorized.grant)?;

    let refreshed_scope = build_write_scope(
        &job.workspace_id,
        &root,
        identity,
        &job.access,
        persisted_scope.keep_approval_id.as_deref(),
    );
    let write_scopes = if job.read_only_verified {
        Vec::new()
    } else {
        write_scopes_for(&refreshed_scope)
    };
    Ok(RestartPlan {
        prepared: Prepared {
            workspace_id: job.workspace_id.clone(),
            root,
            authorized,
            access: job.access.clone(),
        },
        write_scopes,
        keep_approval_id: persisted_scope.keep_approval_id,
    })
}

fn apply_verified_restart_access(
    job: &StoredBackgroundJob,
    store: &Arc<Mutex<CoreStore>>,
    grant: &mut ExecutionGrant,
) -> Result<(), String> {
    let denied = grant.denied.clone();
    let s = CoreStore::lock(store)?;
    let (_, rules) = s
        .workspace_rules(&job.workspace_id)
        .map_err(|e| format!("读取 Workspace 规则失败：{e}"))?;
    for access in &job.access {
        verify_restart_access(access, &rules, &denied, job.read_only_verified)?;
        if access.action != AccessAction::Listen {
            approvals::extend(grant, &access.path, access.action);
        }
    }
    Ok(())
}

fn apply_verified_listen_and_readonly(
    job: &StoredBackgroundJob,
    root: &str,
    identity: Option<DirectoryIdentity>,
    grant: &mut ExecutionGrant,
) -> Result<(), String> {
    if let Some(port) = job.service_port {
        if !job.grant.listen.contains(&port) {
            return Err(format!(
                "端口 {port} 不在原独立作业授权监听范围内，禁止重启"
            ));
        }
        grant.listen = vec![port];
    }
    if job.read_only_verified && !verify_read_only_against_workspace(grant, root, identity) {
        return Err(
            "当前工具链或授权配置无法继续证明目标 Workspace 只读，禁止重启只读后台作业".into(),
        );
    }
    Ok(())
}

fn verify_restart_access(
    access: &GrantedAccess,
    rules: &[crate::store::SavedRule],
    denied: &[String],
    read_only_verified: bool,
) -> Result<(), String> {
    if read_only_verified && access.action == AccessAction::Write {
        return Err("只读后台作业不允许携带写权限项，禁止重启".into());
    }
    match &access.source {
        AccessSource::Rule { rule_id, .. } => {
            let active = rules
                .iter()
                .any(|r| r.id == *rule_id && r.path == access.path && r.action == access.action);
            if !active {
                return Err(format!(
                    "独立作业依赖的 Workspace 规则 #{rule_id} 已失效，禁止重启"
                ));
            }
            if access.action != AccessAction::Listen
                && approvals::rule_problem(&access.path, denied).is_some()
            {
                return Err(format!(
                    "规则路径 {} 已不可用或与禁区重叠，禁止重启",
                    access.path
                ));
            }
        }
        AccessSource::Job { .. } => {
            if access.action == AccessAction::Listen {
                if approvals::listen_port(&access.path).is_none() {
                    return Err(format!("无效监听例外 {}，禁止重启", access.path));
                }
            } else if approvals::rule_problem(&access.path, denied).is_some() {
                return Err(format!(
                    "独立作业路径 {} 已不可用或与禁区重叠，禁止重启",
                    access.path
                ));
            }
        }
        AccessSource::Approval { approval_id } => {
            return Err(format!(
                "独立作业包含未迁移的 Run 临时批准 {approval_id}，禁止重启"
            ));
        }
    }
    Ok(())
}

fn canonical_string(path: &Path) -> String {
    std::fs::canonicalize(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .display()
        .to_string()
}

fn current_identity(path: &Path) -> Option<DirectoryIdentity> {
    let meta = std::fs::metadata(path).ok()?;
    match durio_platform::current()
        .directory_identity(path, &meta)
        .ok()?
    {
        Identified::Directory(id) => Some(id),
        Identified::Unidentifiable { .. } => None,
    }
}

fn decode_identity(volume_hex: Option<&str>, object: Option<u64>) -> Option<DirectoryIdentity> {
    let hex = volume_hex?;
    let object = object?;
    if hex.len() != 32 {
        return None;
    }
    let mut volume = [0u8; 16];
    for (i, byte) in volume.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(DirectoryIdentity { volume, object })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grant_with(
        read_write: Vec<String>,
        read_only: Vec<String>,
        denied: Vec<String>,
    ) -> ExecutionGrant {
        ExecutionGrant {
            read_write,
            read_only,
            home: "/Users/synthetic".into(),
            denied,
            mach_services: vec![],
            listen: vec![],
        }
    }

    #[test]
    fn verify_read_only_requires_actual_profile_proof_and_fails_closed_on_overlap_or_drift() {
        let dir = tempfile::tempdir().unwrap();
        let ws = dir.path().join("ws");
        let tmp = dir.path().join("tmp-only");
        std::fs::create_dir_all(&ws).unwrap();
        std::fs::create_dir_all(&tmp).unwrap();
        let ws_real = canonical_string(&ws);
        let tmp_real = canonical_string(&tmp);
        let ws_id = current_identity(&ws).expect("tempdir has identity");

        // 1. Disjoint read_write + workspace in read_only -> verified read-only.
        let ro_grant = grant_with(vec![tmp_real.clone()], vec![ws_real.clone()], vec![]);
        assert!(verify_read_only_against_workspace(
            &ro_grant,
            &ws_real,
            Some(ws_id)
        ));

        // 2. Workspace itself in read_write -> NOT read-only.
        let rw_grant = grant_with(vec![ws_real.clone(), tmp_real.clone()], vec![], vec![]);
        assert!(!verify_read_only_against_workspace(
            &rw_grant,
            &ws_real,
            Some(ws_id)
        ));

        // 3. Parent directory of workspace in read_write -> NOT read-only.
        let parent_grant = grant_with(
            vec![canonical_string(dir.path())],
            vec![ws_real.clone()],
            vec![],
        );
        assert!(!verify_read_only_against_workspace(
            &parent_grant,
            &ws_real,
            Some(ws_id)
        ));

        // 4. Child directory inside workspace in read_write -> NOT read-only.
        let child = ws.join("dist");
        std::fs::create_dir_all(&child).unwrap();
        let child_grant = grant_with(
            vec![canonical_string(&child)],
            vec![ws_real.clone()],
            vec![],
        );
        assert!(!verify_read_only_against_workspace(
            &child_grant,
            &ws_real,
            Some(ws_id)
        ));

        // 5. DirectoryIdentity mismatch -> fail-closed false.
        let wrong_id = DirectoryIdentity {
            volume: [0xAB; 16],
            object: ws_id.object.wrapping_add(1),
        };
        assert!(!verify_read_only_against_workspace(
            &ro_grant,
            &ws_real,
            Some(wrong_id)
        ));

        // 6. Missing directory -> fail-closed false.
        assert!(!verify_read_only_against_workspace(
            &ro_grant,
            &dir.path().join("nonexistent").display().to_string(),
            None
        ));
    }

    #[test]
    fn verify_read_only_detects_writable_linked_git_metadata_outside_workspace() {
        let dir = tempfile::tempdir().unwrap();
        let main_repo = dir.path().join("main");
        let worktree = dir.path().join("linked");
        std::fs::create_dir_all(&main_repo).unwrap();
        let repo = git2::Repository::init(&main_repo).unwrap();
        let sig = git2::Signature::now("t", "t@example.com").unwrap();
        let tree_id = repo.index().unwrap().write_tree().unwrap();
        let tree = repo.find_tree(tree_id).unwrap();
        repo.commit(Some("HEAD"), &sig, &sig, "init", &tree, &[])
            .unwrap();
        repo.worktree("linked", &worktree, None).unwrap();

        let ws_real = canonical_string(&worktree);
        let main_git = canonical_string(&main_repo.join(".git"));
        let tmp = dir.path().join("tmp");
        std::fs::create_dir_all(&tmp).unwrap();

        let ro_safe = grant_with(vec![canonical_string(&tmp)], vec![ws_real.clone()], vec![]);
        assert!(verify_read_only_against_workspace(&ro_safe, &ws_real, None));

        // Granting write access to shared parent .git metadata must fail read-only verification!
        let git_writable = grant_with(
            vec![canonical_string(&tmp), main_git],
            vec![ws_real.clone()],
            vec![],
        );
        assert!(
            !verify_read_only_against_workspace(&git_writable, &ws_real, None),
            "writable shared git metadata root must disqualify read_only_verified"
        );
    }
}
