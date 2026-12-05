//! 用户终端与 Git 面板共用当前工具链、Workspace 身份及已重验的权限规则。
use std::sync::{Arc, Mutex};

use durio_protocol::app::{AccessSource, DirectoryState, ExecutionBasis, GrantedAccess};

use crate::{
    approvals,
    store::CoreStore,
    supervisor::{Authorized, SupervisorHub},
    toolchain::Toolchain,
};

pub(crate) struct Prepared {
    pub workspace_id: String,
    pub root: String,
    pub authorized: Authorized,
    pub access: Vec<GrantedAccess>,
}

pub(crate) fn rule_ids(access: &[GrantedAccess]) -> Vec<i64> {
    access
        .iter()
        .filter_map(|access| match access.source {
            AccessSource::Rule { rule_id, .. } => Some(rule_id),
            AccessSource::Approval { .. } | AccessSource::Job { .. } => None,
        })
        .collect()
}

pub(crate) fn prepare(
    store: &Arc<Mutex<CoreStore>>,
    supervisors: &SupervisorHub,
    toolchain: &Toolchain,
    workspace_id: &str,
    instance_id: &str,
) -> Result<Prepared, String> {
    prepare_with_mode(
        store,
        supervisors,
        toolchain,
        workspace_id,
        instance_id,
        false,
    )
}

pub(crate) fn prepare_with_mode(
    store: &Arc<Mutex<CoreStore>>,
    supervisors: &SupervisorHub,
    toolchain: &Toolchain,
    workspace_id: &str,
    instance_id: &str,
    workspace_read_only: bool,
) -> Result<Prepared, String> {
    let root = registered_root(store, workspace_id)?;
    let basis = basis(toolchain)?;
    let mut authorized =
        supervisors.authorize_with_mode(instance_id, &root, &basis, workspace_read_only)?;
    let mut access = rules(store, workspace_id, &authorized.grant.denied)?;
    if workspace_read_only {
        access.retain(|extra| extra.action != durio_protocol::control::AccessAction::Write);
    }
    for extra in &access {
        approvals::extend(&mut authorized.grant, &extra.path, extra.action);
    }
    Ok(Prepared {
        workspace_id: workspace_id.to_owned(),
        root,
        authorized,
        access,
    })
}

/// 登记的项目工具链此刻的执行依据；未登记或与登记不一致时为原因。
pub(crate) fn basis(toolchain: &Toolchain) -> Result<ExecutionBasis, String> {
    toolchain
        .view()?
        .execution
        .ok_or_else(|| "项目工具链未登记或与登记不一致，未启动".into())
}

fn rules(
    store: &Arc<Mutex<CoreStore>>,
    workspace_id: &str,
    denied: &[String],
) -> Result<Vec<GrantedAccess>, String> {
    let (version, rules) = CoreStore::lock(store)?
        .workspace_rules(workspace_id)
        .map_err(|e| format!("读取 Workspace 规则失败：{e}"))?;
    Ok(rules
        .into_iter()
        .filter(|rule| approvals::rule_problem(&rule.path, denied).is_none())
        .map(|rule| GrantedAccess {
            path: rule.path,
            action: rule.action,
            source: AccessSource::Rule {
                rule_id: rule.id,
                rule_version: version,
            },
        })
        .collect())
}

pub(crate) fn registered_root(
    store: &Arc<Mutex<CoreStore>>,
    workspace_id: &str,
) -> Result<String, String> {
    let (root, identity) = CoreStore::lock(store)?
        .workspace_root(workspace_id)
        .map_err(|e| format!("读取 Workspace 登记失败：{e}"))?
        .ok_or("Workspace 未登记，未启动")?;
    match crate::workspace::directory_state(&root, identity) {
        DirectoryState::Available { .. } => Ok(root),
        DirectoryState::Unavailable { problem } => {
            Err(format!("Workspace 不可用（{problem:?}），未启动"))
        }
    }
}
