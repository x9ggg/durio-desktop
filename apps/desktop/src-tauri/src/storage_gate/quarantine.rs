//! 本地不可绕过的撤权隔离状态（票 171、父规格 170 契约 A §1）。
//!
//! 当审批撤销、Workspace 规则删除或模型服务撤权／删除在满盘下无法耐久写入核心库或账本时：
//! 1. 本次进程内立即封住内存授权与派发边界（由 `CoreStore` 读取入口与 `RunManager`／`Relay`／`Terminals` 共用）；
//! 2. 尝试将待复核撤权条目持久化至应用数据区 `revocation-quarantine.json`；
//! 3. 下次启动先读入隔离状态并尝试重放至核心库与账本；即使重启时磁盘仍满、重放仍失败，隔离状态在内存中
//!    继续生效且永不放行（覆盖 `#176` 活后台作业重连核验）。

use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use durio_protocol::app::{AccessSource, GrantedAccess, ModelServiceState};
use serde::{Deserialize, Serialize};

use crate::data_area::AppDataArea;
use crate::ledger::{Entry, Ledger, ModelServiceLedgerAction};
use crate::shared::unpoisoned;
use crate::store::CoreStore;

const QUARANTINE_FILE: &str = "revocation-quarantine.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct QuarantinedRule {
    pub workspace_id: String,
    pub removed_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct QuarantinedModelService {
    pub action: ModelServiceLedgerAction,
    pub changed_at: i64,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct QuarantineState {
    #[serde(default)]
    approvals: BTreeMap<String, i64>,
    #[serde(default)]
    rules: BTreeMap<i64, QuarantinedRule>,
    #[serde(default)]
    model_services: BTreeMap<i64, QuarantinedModelService>,
}

impl QuarantineState {
    fn is_empty(&self) -> bool {
        self.approvals.is_empty() && self.rules.is_empty() && self.model_services.is_empty()
    }
}

struct Inner {
    state: QuarantineState,
    /// 磁盘写入隔离文件自身也曾失败（例如 0 字节满盘）：退出时拒绝清空 `exit.marker`。
    disk_unpersisted: bool,
}

/// 进程内与跨重启共享的单源撤权隔离状态。
pub struct RevocationQuarantine {
    area: Arc<AppDataArea>,
    inner: Mutex<Inner>,
}

impl RevocationQuarantine {
    /// 启动时加载既有隔离状态；文件不存在时为空。
    pub fn load(area: Arc<AppDataArea>) -> Self {
        let path = area.root().join(QUARANTINE_FILE);
        let (state, disk_unpersisted) = match std::fs::read_to_string(&path) {
            Ok(raw) => match serde_json::from_str::<QuarantineState>(&raw) {
                Ok(parsed) => (parsed, false),
                Err(err) => {
                    eprintln!(
                        "[durio] 无法解析本地撤权隔离文件 {}（保留原文件待排查）：{err}",
                        path.display()
                    );
                    (QuarantineState::default(), true)
                }
            },
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                (QuarantineState::default(), false)
            }
            Err(err) => {
                eprintln!("[durio] 无法读取本地撤权隔离文件 {}：{err}", path.display());
                (QuarantineState::default(), true)
            }
        };
        Self {
            area,
            inner: Mutex::new(Inner {
                state,
                disk_unpersisted,
            }),
        }
    }

    pub fn path(&self) -> PathBuf {
        self.area.root().join(QUARANTINE_FILE)
    }

    pub fn has_unpersisted_entries(&self) -> bool {
        let inner = unpoisoned(&self.inner);
        inner.disk_unpersisted || !inner.state.is_empty()
    }

    pub fn is_approval_revoked(&self, approval_id: &str) -> bool {
        unpoisoned(&self.inner)
            .state
            .approvals
            .contains_key(approval_id)
    }

    pub fn is_rule_revoked(&self, rule_id: i64) -> bool {
        unpoisoned(&self.inner).state.rules.contains_key(&rule_id)
    }

    pub fn model_service_state(&self, service_id: i64) -> Option<ModelServiceState> {
        self.model_service_entry(service_id).map(|(state, _)| state)
    }

    /// 返回被隔离模型服务的有效状态及其隔离时间戳（供重启用单调时间戳与耐久落盘核验使用）。
    pub fn model_service_entry(&self, service_id: i64) -> Option<(ModelServiceState, i64)> {
        unpoisoned(&self.inner)
            .state
            .model_services
            .get(&service_id)
            .map(|entry| {
                let state = match entry.action {
                    ModelServiceLedgerAction::Revoke => ModelServiceState::Revoked,
                    ModelServiceLedgerAction::Delete => ModelServiceState::Deleted,
                };
                (state, entry.changed_at)
            })
    }

    /// 供 `#176` 崩溃重启后核验活 Background Job 授权是否已被离线／满盘撤权隔离封禁。
    #[allow(dead_code)]
    pub fn blocks_job_access(&self, access: &[GrantedAccess]) -> Option<String> {
        let inner = unpoisoned(&self.inner);
        for item in access {
            match &item.source {
                AccessSource::Approval { approval_id }
                    if inner.state.approvals.contains_key(approval_id) =>
                {
                    return Some(format!(
                        "审批 {approval_id} 已在本地撤权隔离列表中封禁，拒绝放行后台作业授权"
                    ));
                }
                AccessSource::Rule { rule_id, .. } if inner.state.rules.contains_key(rule_id) => {
                    return Some(format!(
                        "工作目录规则 #{rule_id} 已在本地撤权隔离列表中封禁，拒绝放行后台作业授权"
                    ));
                }
                _ => {}
            }
        }
        None
    }

    /// 立即在内存封禁指定审批，并尝试落盘本地撤权隔离文件。
    pub fn record_approval(&self, approval_id: &str, at: i64) -> io::Result<()> {
        let snapshot = {
            let mut inner = unpoisoned(&self.inner);
            inner.state.approvals.insert(approval_id.to_owned(), at);
            inner.state.clone()
        };
        self.persist_snapshot(&snapshot)
    }

    /// 立即在内存封禁指定 Workspace 规则，并尝试落盘本地撤权隔离文件。
    pub fn record_rule(&self, rule_id: i64, workspace_id: &str, at: i64) -> io::Result<()> {
        let snapshot = {
            let mut inner = unpoisoned(&self.inner);
            inner.state.rules.insert(
                rule_id,
                QuarantinedRule {
                    workspace_id: workspace_id.to_owned(),
                    removed_at: at,
                },
            );
            inner.state.clone()
        };
        self.persist_snapshot(&snapshot)
    }

    /// 立即在内存封禁指定模型服务，并尝试落盘本地撤权隔离文件。
    pub fn record_model_service(
        &self,
        service_id: i64,
        action: ModelServiceLedgerAction,
        at: i64,
    ) -> io::Result<()> {
        let snapshot = {
            let mut inner = unpoisoned(&self.inner);
            let next_action = match inner
                .state
                .model_services
                .get(&service_id)
                .map(|e| e.action)
            {
                Some(ModelServiceLedgerAction::Delete) => ModelServiceLedgerAction::Delete,
                _ => action,
            };
            inner.state.model_services.insert(
                service_id,
                QuarantinedModelService {
                    action: next_action,
                    changed_at: at,
                },
            );
            inner.state.clone()
        };
        self.persist_snapshot(&snapshot)
    }

    pub fn clear_approval(&self, approval_id: &str) {
        let snapshot = {
            let mut inner = unpoisoned(&self.inner);
            if inner.state.approvals.remove(approval_id).is_none() {
                return;
            }
            inner.state.clone()
        };
        let _ = self.persist_snapshot(&snapshot);
    }

    pub fn clear_rule(&self, rule_id: i64) {
        let snapshot = {
            let mut inner = unpoisoned(&self.inner);
            if inner.state.rules.remove(&rule_id).is_none() {
                return;
            }
            inner.state.clone()
        };
        let _ = self.persist_snapshot(&snapshot);
    }

    pub fn clear_model_service(&self, service_id: i64, clear_delete: bool) -> io::Result<()> {
        let snapshot = {
            let mut inner = unpoisoned(&self.inner);
            let should_remove = inner
                .state
                .model_services
                .get(&service_id)
                .is_some_and(|e| clear_delete || e.action != ModelServiceLedgerAction::Delete);
            if !should_remove {
                return Ok(());
            }
            inner.state.model_services.remove(&service_id);
            inner.state.clone()
        };
        self.persist_snapshot(&snapshot)
    }

    /// 仅在本地撤权隔离快照耐久落盘（或删除）成功后，才从内存清除非删除模型服务的撤权隔离项；
    /// 落盘失败时保留内存隔离状态，绝不静默绕过未落盘撤权（票 171、契约 A §1）。
    pub fn try_clear_model_service_durable(&self, service_id: i64) -> io::Result<()> {
        let mut inner = unpoisoned(&self.inner);
        let should_remove = inner
            .state
            .model_services
            .get(&service_id)
            .is_some_and(|e| e.action != ModelServiceLedgerAction::Delete);
        if !should_remove {
            return Ok(());
        }
        let mut candidate = inner.state.clone();
        candidate.model_services.remove(&service_id);
        let path = self.path();
        let result = write_or_remove_snapshot(&path, self.area.root(), &candidate);
        inner.disk_unpersisted = result.is_err();
        if result.is_ok() {
            inner.state = candidate;
        }
        result
    }

    /// 启动时将所有未落盘的撤权隔离项重放至账本与核心库：
    /// 成功的项从隔离列表清除；仍因磁盘满失败的项保留在内存与磁盘隔离列表中继续封禁，绝不绕过。
    pub fn reconcile_into(&self, store: &mut CoreStore) -> u32 {
        let snapshot = unpoisoned(&self.inner).state.clone();
        if snapshot.is_empty() {
            return 0;
        }
        let ledger = Ledger::new(&self.area);
        let mut applied = 0u32;
        for (approval_id, at) in &snapshot.approvals {
            let entry = Entry::ApprovalRevocation {
                at: *at,
                approval_id: approval_id.clone(),
            };
            if replay_one(&ledger, &entry, || {
                store.replay_approval_revocation(approval_id, *at)
            }) {
                self.clear_approval(approval_id);
                applied += 1;
            }
        }
        for (&rule_id, rule) in &snapshot.rules {
            let entry = Entry::WorkspaceRuleRemoval {
                at: rule.removed_at,
                rule_id,
                workspace_id: rule.workspace_id.clone(),
            };
            if replay_one(&ledger, &entry, || {
                store.replay_workspace_rule_removal(rule_id, &rule.workspace_id, rule.removed_at)
            }) {
                self.clear_rule(rule_id);
                applied += 1;
            }
        }
        for (&service_id, svc) in &snapshot.model_services {
            let entry = Entry::ModelServiceRevocation {
                at: svc.changed_at,
                service_id,
                action: svc.action,
            };
            if replay_one(&ledger, &entry, || {
                store.replay_model_service_revocation(service_id, svc.action, svc.changed_at)
            }) {
                let _ = self.clear_model_service(service_id, true);
                applied += 1;
            }
        }
        applied
    }

    fn persist_snapshot(&self, state: &QuarantineState) -> io::Result<()> {
        let path = self.path();
        let result = write_or_remove_snapshot(&path, self.area.root(), state);
        let mut inner = unpoisoned(&self.inner);
        inner.disk_unpersisted = result.is_err();
        result
    }
}

fn write_or_remove_snapshot(
    path: &PathBuf,
    dir: &std::path::Path,
    state: &QuarantineState,
) -> io::Result<()> {
    if state.is_empty() {
        remove_if_exists(path, dir)
    } else {
        let bytes = serde_json::to_vec_pretty(state).expect("隔离状态可序列化");
        write_quarantine_file(path, dir, &bytes)
    }
}

fn replay_one(
    ledger: &Ledger,
    entry: &Entry,
    apply_db: impl FnOnce() -> rusqlite::Result<bool>,
) -> bool {
    if let Err(err) = ledger.append(entry) {
        eprintln!("[durio] 启动重放撤权隔离项至账本失败（继续保持隔离封禁）：{err}");
        return false;
    }
    match apply_db() {
        Ok(_) => true,
        Err(err) => {
            eprintln!("[durio] 启动重放撤权隔离项至核心库失败（继续保持隔离封禁）：{err}");
            false
        }
    }
}

fn remove_if_exists(path: &PathBuf, dir: &std::path::Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => File::open(dir)?.sync_all(),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err),
    }
}

fn write_quarantine_file(path: &PathBuf, dir: &std::path::Path, bytes: &[u8]) -> io::Result<()> {
    let partial = path.with_extension("json.partial");
    let atomic = (|| {
        let mut file = File::create(&partial)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        std::fs::rename(&partial, path)?;
        File::open(dir)?.sync_all()
    })();
    if atomic.is_ok() {
        return Ok(());
    }
    let _ = std::fs::remove_file(&partial);
    // 满盘无法创建临时文件时，尝试原地覆盖已有隔离文件。
    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quarantine_persists_across_restart_blocks_job_access_and_reconciles_cleanly() {
        let data = tempfile::tempdir().unwrap();
        let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
        let first = RevocationQuarantine::load(area.clone());

        first.record_approval("ap-1", 100).unwrap();
        first.record_rule(7, "ws-1", 101).unwrap();
        first
            .record_model_service(3, ModelServiceLedgerAction::Revoke, 102)
            .unwrap();

        assert!(first.is_approval_revoked("ap-1"));
        assert!(first.is_rule_revoked(7));
        assert_eq!(
            first.model_service_state(3),
            Some(ModelServiceState::Revoked)
        );

        // Reload in a fresh instance simulating host restart.
        let reloaded = RevocationQuarantine::load(area);
        assert!(reloaded.is_approval_revoked("ap-1"));
        assert!(reloaded.is_rule_revoked(7));
        assert_eq!(
            reloaded.model_service_state(3),
            Some(ModelServiceState::Revoked)
        );
        assert!(
            reloaded
                .blocks_job_access(&[GrantedAccess {
                    path: "/tmp/out".into(),
                    action: durio_protocol::control::AccessAction::Read,
                    source: AccessSource::Approval {
                        approval_id: "ap-1".into(),
                    },
                }])
                .is_some()
        );
        assert!(
            reloaded
                .blocks_job_access(&[GrantedAccess {
                    path: "/tmp/out".into(),
                    action: durio_protocol::control::AccessAction::Write,
                    source: AccessSource::Rule {
                        rule_id: 7,
                        rule_version: 1,
                    },
                }])
                .is_some()
        );
        assert!(
            reloaded
                .blocks_job_access(&[GrantedAccess {
                    path: "/tmp/out".into(),
                    action: durio_protocol::control::AccessAction::Read,
                    source: AccessSource::Job {
                        job_id: "job-ok".into(),
                    },
                }])
                .is_none()
        );
    }
}
