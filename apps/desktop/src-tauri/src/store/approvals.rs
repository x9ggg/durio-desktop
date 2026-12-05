//! 越界审批与 Workspace 权限规则（票 08「执行授权与生命周期」、票 20「过时审批」、票 57）。
//!
//! - 审批绑定一个已登记的 ToolCall 与其超出有效授权的实际资源；状态只从 pending 转出一次：批准、拒绝、超时或过时。
//!   转出是带条件的更新，同时到达的答复、超时与停止只有一个生效；之后的答复按已有结局答复，不改写它。
//! - 同一答复重复到达不再生效（[`Decided::Repeated`]）；与已有结局不同的答复不生效（[`Decided::Refused`]）。
//! - 规则只在用户批准时显式选择保存：与批准在同一事务里写入，规则集版本加一。
//! - 宿主重启时仍待批的审批一律过时：原操作已不在等待，恢复后的待审状态不转成批准。

use durio_protocol::app::{
    ApprovalDecision, ApprovalResource, ApprovalState, ApprovalView, RuleDisabled,
};
use durio_protocol::control::AccessAction;
use rusqlite::{OptionalExtension, Transaction, params};

use super::CoreStore;
use crate::approvals::Resource;
use crate::shared::now_millis;

/// 待登记的一次审批。
pub struct NewApproval<'a> {
    pub run_id: &'a str,
    pub tool_call_id: &'a str,
    pub resources: &'a [Resource],
    pub purpose: &'a str,
    pub expires_at: i64,
}

/// 审批对应的操作：所属 Run 与 Provider 调用标识（派发锁按它们核对生命周期）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovalTarget {
    pub run_id: String,
    pub provider_call_id: String,
    /// 批准的是保留为后台作业（票 66 裁定 Q1）：不能保存为规则。
    pub keeps: bool,
}

/// 一次答复的结论。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decided {
    Applied,
    Repeated,
    Refused,
}

/// 审批不经答复而结束的方式。
pub enum ApprovalEnd<'a> {
    Expired,
    Stale(&'a str),
}

/// 一条保存的 Workspace 规则。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedRule {
    pub id: i64,
    pub path: String,
    pub action: AccessAction,
    pub purpose: String,
    /// 来源审批已彻底清除时为 None（票 130）。
    pub approval_id: Option<String>,
    pub saved_at: i64,
    /// 停用时为原因（票 116）。
    pub disabled: Option<RuleDisabled>,
}

const VIEW_SELECT: &str =
    "SELECT a.id, a.run_id, a.tool_call_id, t.command, a.resources, a.purpose,
        a.rule_version, a.requested_at, a.expires_at, a.state, a.saved_as_rule, a.detail, a.ended_at,
        a.revoked_at
     FROM approval a JOIN tool_call t ON t.id = a.tool_call_id";

impl CoreStore {
    /// 登记一次待批的审批，记下此刻该 Run 所属 Workspace 的规则集版本。返回审批身份。
    pub fn request_approval(&mut self, new: &NewApproval<'_>) -> rusqlite::Result<String> {
        let id = uuid::Uuid::now_v7().to_string();
        self.conn.execute(
            "INSERT INTO approval (id, run_id, tool_call_id, resources, purpose, rule_version, requested_at,
                expires_at, state)
             SELECT ?1, r.id, ?3, ?4, ?5, coalesce(s.version, 0), ?6, ?7, 'pending'
             FROM run r LEFT JOIN workspace_rule_set s ON s.workspace_id = r.workspace_id
             WHERE r.id = ?2",
            params![
                id,
                new.run_id,
                new.tool_call_id,
                to_json(new.resources),
                new.purpose,
                now_millis(),
                new.expires_at
            ],
        )?;
        Ok(id)
    }

    /// 查询一条未删除 Workspace 规则所属的 Workspace（只读，供满盘撤权写失败时仍封禁该 Workspace 依赖执行）。
    pub fn active_workspace_rule_workspace(
        &self,
        rule_id: i64,
    ) -> rusqlite::Result<Option<String>> {
        self.conn
            .query_row(
                "SELECT workspace_id FROM workspace_rule WHERE id = ?1 AND removed_at IS NULL",
                [rule_id],
                |r| r.get(0),
            )
            .optional()
    }

    /// 审批对应的操作；没有这次审批时为 None。
    pub fn approval_target(&self, approval_id: &str) -> rusqlite::Result<Option<ApprovalTarget>> {
        self.conn
            .query_row(
                "SELECT a.run_id, t.provider_call_id, a.resources FROM approval a
                 JOIN tool_call t ON t.id = a.tool_call_id WHERE a.id = ?1",
                [approval_id],
                |r| {
                    let resources: Vec<Resource> = from_json(r, 2)?;
                    Ok(ApprovalTarget {
                        run_id: r.get(0)?,
                        provider_call_id: r.get(1)?,
                        keeps: resources.iter().any(|x| x.action == AccessAction::Keep),
                    })
                },
            )
            .optional()
    }

    /// 审批此刻的视图。
    pub fn approval(&self, approval_id: &str) -> rusqlite::Result<Option<ApprovalView>> {
        view(&self.conn, approval_id)
    }

    /// 记下用户的答复：待批时生效（批准且选择保存时同一事务写入规则、规则集版本加一）；同一答复重复为 Repeated；
    /// 其余为 Refused。返回结论与审批此刻的视图；没有这次审批时为 None。
    pub fn decide_approval(
        &mut self,
        approval_id: &str,
        decision: &ApprovalDecision,
    ) -> rusqlite::Result<Option<(Decided, ApprovalView)>> {
        let tx = self.conn.transaction()?;
        let Some(before) = view(&tx, approval_id)? else {
            return Ok(None);
        };
        let decided = if before.state == ApprovalState::Pending {
            let now = now_millis();
            if now >= before.expires_at {
                tx.execute(
                    "UPDATE approval SET state = 'expired', ended_at = ?2 WHERE id = ?1 AND state = 'pending'",
                    params![approval_id, now],
                )?;
                Decided::Refused
            } else {
                record_decision(&tx, &before, decision)?;
                Decided::Applied
            }
        } else {
            repeated_or_refused(&before.state, decision)
        };
        let after = view(&tx, approval_id)?.expect("同一事务里刚读到的审批仍在");
        tx.commit()?;
        Ok(Some((decided, after)))
    }

    /// 仍待批时以超时或过时结束；返回审批此刻的状态（已有结局时不改写）。
    pub fn end_approval(
        &mut self,
        approval_id: &str,
        end: ApprovalEnd<'_>,
    ) -> rusqlite::Result<ApprovalState> {
        let (state, detail) = match end {
            ApprovalEnd::Expired => ("expired", None),
            ApprovalEnd::Stale(detail) => ("stale", Some(detail)),
        };
        self.conn.execute(
            "UPDATE approval SET state = ?2, detail = ?3, ended_at = ?4 WHERE id = ?1 AND state = 'pending'",
            params![approval_id, state, detail, now_millis()],
        )?;
        view(&self.conn, approval_id)?
            .map(|v| v.state)
            .ok_or(rusqlite::Error::QueryReturnedNoRows)
    }

    /// 撤销一次仍有效的批准（票 59）：只对已批准、尚未撤销的生效；已撤销为 Repeated，其余为 Refused。
    /// 返回结论与审批此刻的视图；没有这次审批时为 None。生产路径须经 [`Self::revoke_approval_with`] 落盘账本。
    #[cfg(test)]
    pub fn revoke_approval(
        &mut self,
        approval_id: &str,
    ) -> rusqlite::Result<Option<(Decided, ApprovalView)>> {
        let tx = self.conn.transaction()?;
        let Some((decided, _, after)) = revoke_approval_in_tx(&tx, approval_id)? else {
            return Ok(None);
        };
        tx.commit()?;
        Ok(Some((decided, after)))
    }

    /// 撤销一次仍有效的批准并在提交前落盘账本（票 151）：仅当本次实际从 `approved` 转为撤销时调用
    /// `before_commit(revoked_at)`；账本写入失败则事务回滚、不生效。
    pub fn revoke_approval_with(
        &mut self,
        approval_id: &str,
        before_commit: impl FnOnce(i64) -> Result<(), String>,
    ) -> Result<Option<(Decided, ApprovalView)>, String> {
        let tx = self.conn.transaction().map_err(|e| e.to_string())?;
        let Some((decided, revoked_at, after)) =
            revoke_approval_in_tx(&tx, approval_id).map_err(|e| e.to_string())?
        else {
            return Ok(None);
        };
        if let Some(at) = revoked_at {
            before_commit(at)?;
        }
        tx.commit().map_err(|e| e.to_string())?;
        Ok(Some((decided, after)))
    }

    /// 账本重放批准撤销（票 151）：仅针对 `state = 'approved'` 且尚未撤销的审批幂等写入 `revoked_at`。
    /// 返回本次是否实际生效（重复重放返回 `false`）。
    pub fn replay_approval_revocation(
        &mut self,
        approval_id: &str,
        at: i64,
    ) -> rusqlite::Result<bool> {
        let updated = self.conn.execute(
            "UPDATE approval SET revoked_at = coalesce(revoked_at, ?2)
             WHERE id = ?1 AND state = 'approved' AND revoked_at IS NULL",
            params![approval_id, at],
        )?;
        Ok(updated > 0)
    }

    /// 删除一条仍生效的 Workspace 规则（票 59）：记下删除时刻（记录保留）并使规则集版本加一，同一事务。
    /// 返回规则所属的 Workspace；没有这条规则或已删除时为 None。生产路径须经 [`Self::remove_workspace_rule_with`] 落盘账本。
    #[cfg(test)]
    pub fn remove_workspace_rule(&mut self, rule_id: i64) -> rusqlite::Result<Option<String>> {
        let tx = self.conn.transaction()?;
        let removed = remove_workspace_rule_in_tx(&tx, rule_id)?;
        tx.commit()?;
        Ok(removed.map(|(workspace_id, _)| workspace_id))
    }

    /// 删除一条仍生效的 Workspace 规则并在提交前落盘账本（票 151）：仅当目标规则存在且未删除时调用
    /// `before_commit(workspace_id, removed_at)`；账本写入失败则事务回滚、不生效。
    pub fn remove_workspace_rule_with(
        &mut self,
        rule_id: i64,
        before_commit: impl FnOnce(&str, i64) -> Result<(), String>,
    ) -> Result<Option<String>, String> {
        let tx = self.conn.transaction().map_err(|e| e.to_string())?;
        let removed = remove_workspace_rule_in_tx(&tx, rule_id).map_err(|e| e.to_string())?;
        if let Some((workspace_id, at)) = &removed {
            before_commit(workspace_id, *at)?;
        }
        tx.commit().map_err(|e| e.to_string())?;
        Ok(removed.map(|(workspace_id, _)| workspace_id))
    }

    /// 账本重放 Workspace 权限规则删除（票 151）：匹配 `(id, workspace_id)` 且未删除时幂等写入
    /// `removed_at = at` 并将 `workspace_rule_set.version` 加一。返回本次是否实际生效。
    pub fn replay_workspace_rule_removal(
        &mut self,
        rule_id: i64,
        workspace_id: &str,
        at: i64,
    ) -> rusqlite::Result<bool> {
        let tx = self.conn.transaction()?;
        let updated = tx.execute(
            "UPDATE workspace_rule SET removed_at = ?3
             WHERE id = ?1 AND workspace_id = ?2 AND removed_at IS NULL",
            params![rule_id, workspace_id, at],
        )?;
        if updated > 0 {
            tx.execute(
                "UPDATE workspace_rule_set SET version = version + 1 WHERE workspace_id = ?1",
                [workspace_id],
            )?;
        }
        tx.commit()?;
        Ok(updated > 0)
    }

    /// 快照恢复后（票 116）：所有 Workspace 仍在的启用规则一律停用（不删除），受影响的规则集版本加一，同一事务。
    pub fn disable_rules_after_snapshot_restore(&mut self) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE workspace_rule_set SET version = version + 1 WHERE workspace_id IN (
                 SELECT workspace_id FROM workspace_rule WHERE removed_at IS NULL AND disabled IS NULL)",
            [],
        )?;
        tx.execute(
            "UPDATE workspace_rule SET disabled = 'snapshotRestore'
             WHERE removed_at IS NULL AND disabled IS NULL",
            [],
        )?;
        tx.commit()
    }

    /// 用户重新启用一条停用的规则（票 116）：与删除同一生效路径，规则集版本加一，同一事务。
    /// 返回规则所属的 Workspace；没有这条规则、已删除或并未停用时为 None。
    pub fn enable_workspace_rule(&mut self, rule_id: i64) -> rusqlite::Result<Option<String>> {
        let tx = self.conn.transaction()?;
        let workspace_id: Option<String> = tx
            .query_row(
                "UPDATE workspace_rule SET disabled = NULL
                 WHERE id = ?1 AND removed_at IS NULL AND disabled IS NOT NULL
                 RETURNING workspace_id",
                [rule_id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(workspace_id) = &workspace_id {
            tx.execute(
                "UPDATE workspace_rule_set SET version = version + 1 WHERE workspace_id = ?1",
                [workspace_id],
            )?;
        }
        tx.commit()?;
        Ok(workspace_id)
    }

    /// 测试辅助：改写指定审批的墙钟 `expires_at`（用于复现跨休眠墙钟到期场景，票 175）。
    #[cfg(test)]
    pub fn set_approval_expires_at_for_test(
        &mut self,
        approval_id: &str,
        expires_at: i64,
    ) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE approval SET expires_at = ?1 WHERE id = ?2",
            params![expires_at, approval_id],
        )?;
        Ok(())
    }

    /// 唤醒或墙钟巡检：按绝对墙钟时刻将已到期仍待批的审批转为 `expired`，返回受影响的 Run（票 175）。
    pub fn expire_due_approvals(&mut self) -> rusqlite::Result<Vec<String>> {
        let now = now_millis();
        let tx = self.conn.transaction()?;
        let runs = tx
            .prepare(
                "SELECT DISTINCT run_id FROM approval
                 WHERE state = 'pending' AND expires_at <= ?1
                 ORDER BY run_id",
            )?
            .query_map([now], |r| r.get(0))?
            .collect::<rusqlite::Result<Vec<String>>>()?;
        if !runs.is_empty() {
            tx.execute(
                "UPDATE approval SET state = 'expired', ended_at = ?1
                 WHERE state = 'pending' AND expires_at <= ?1",
                [now],
            )?;
        }
        tx.commit()?;
        Ok(runs)
    }

    /// 宿主启动时：仍待批的审批一律过时。返回受影响的 Run。
    pub fn stale_pending_approvals(&mut self, detail: &str) -> rusqlite::Result<Vec<String>> {
        let tx = self.conn.transaction()?;
        let runs = tx
            .prepare(
                "SELECT DISTINCT run_id FROM approval WHERE state = 'pending' ORDER BY run_id",
            )?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<Vec<String>>>()?;
        tx.execute(
            "UPDATE approval SET state = 'stale', detail = ?1, ended_at = ?2 WHERE state = 'pending'",
            params![detail, now_millis()],
        )?;
        tx.commit()?;
        Ok(runs)
    }

    /// 该 Run 批准过的资源，按批准。内容已清理的 Run 没有可匹配的资源（裁定 T1b：路径已清掉）；
    /// 已进入本地撤权隔离列表的审批立即失效、绝不放行（票 171）。
    pub fn approved_resources(
        &self,
        run_id: &str,
    ) -> rusqlite::Result<Vec<(String, Vec<Resource>)>> {
        let rows: Vec<(String, Vec<Resource>)> = self
            .conn
            .prepare(
                "SELECT id, resources FROM approval
                 WHERE run_id = ?1 AND state = 'approved' AND revoked_at IS NULL
                   AND NOT EXISTS (SELECT 1 FROM run r WHERE r.id = approval.run_id
                                   AND r.content_cleared_at IS NOT NULL)
                 ORDER BY ended_at, rowid",
            )?
            .query_map([run_id], |r| Ok((r.get(0)?, from_json(r, 1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows
            .into_iter()
            .filter(|(id, _)| !self.quarantine.is_approval_revoked(id))
            .collect())
    }

    /// 核对某项批准此刻是否仍然有效（已批准、未撤销且不在本地满盘撤权隔离列表中，票 174）。
    pub fn is_approval_active(&self, approval_id: &str) -> rusqlite::Result<bool> {
        if self.quarantine.is_approval_revoked(approval_id) {
            return Ok(false);
        }
        self.conn.query_row(
            "SELECT EXISTS (
                SELECT 1 FROM approval
                WHERE id = ?1 AND state = 'approved' AND revoked_at IS NULL
             )",
            [approval_id],
            |r| r.get(0),
        )
    }

    /// 票 172：返回某 Run 尚未失效的审批（pending 或有效 approved），连同关联的 `provider_call_id` 与资源列表，
    /// 供暂停恢复后核对磁盘变化并使受影响旧批准失效。
    pub fn run_approvals_for_revalidation(
        &self,
        run_id: &str,
    ) -> rusqlite::Result<Vec<(String, String, Vec<Resource>)>> {
        let rows: Vec<(String, String, Vec<Resource>)> = self
            .conn
            .prepare(
                "SELECT a.id, c.provider_call_id, a.resources
                 FROM approval a
                 JOIN tool_call c ON c.id = a.tool_call_id
                 WHERE a.run_id = ?1
                   AND (a.state = 'pending' OR (a.state = 'approved' AND a.revoked_at IS NULL))
                 ORDER BY a.requested_at, a.rowid",
            )?
            .query_map([run_id], |r| Ok((r.get(0)?, r.get(1)?, from_json(r, 2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows
            .into_iter()
            .filter(|(id, _, _)| !self.quarantine.is_approval_revoked(id))
            .collect())
    }

    /// 票 172：暂停期间磁盘发生变更导致某条旧审批失效：
    /// - `pending` 或未保存为规则的 `approved` 转为 `stale` 并写明原因；
    /// - 已保存为规则的 `approved` 记 `revoked_at`（遵守 `CHECK (saved_as_rule = 0 OR state = 'approved')`）使本次 Run 临时批准不再放行。
    pub fn invalidate_approval_for_disk_change(
        &mut self,
        approval_id: &str,
        detail: &str,
    ) -> rusqlite::Result<bool> {
        let now = now_millis();
        let tx = self.conn.transaction()?;
        let stale_changed = tx.execute(
            "UPDATE approval
             SET state = 'stale', detail = ?2, ended_at = coalesce(ended_at, ?3)
             WHERE id = ?1
               AND (state = 'pending' OR (state = 'approved' AND revoked_at IS NULL AND saved_as_rule = 0))",
            params![approval_id, detail, now],
        )?;
        let revoked_changed = if stale_changed == 0 {
            tx.execute(
                "UPDATE approval
                 SET revoked_at = ?2
                 WHERE id = ?1 AND state = 'approved' AND revoked_at IS NULL AND saved_as_rule = 1",
                params![approval_id, now],
            )?
        } else {
            0
        };
        tx.commit()?;
        Ok(stale_changed + revoked_changed > 0)
    }

    /// 规则列表：该 Workspace 的规则集版本与仍在的规则，含停用的（按保存顺序）。
    pub fn listed_workspace_rules(
        &self,
        workspace_id: &str,
    ) -> rusqlite::Result<(i64, Vec<SavedRule>)> {
        self.rules_where(workspace_id, "")
    }

    /// 该 Workspace 的规则集版本与生效的规则（按保存顺序）：不含停用的，只有它们参与审批匹配。
    pub fn workspace_rules(&self, workspace_id: &str) -> rusqlite::Result<(i64, Vec<SavedRule>)> {
        self.rules_where(workspace_id, "AND disabled IS NULL")
    }

    fn rules_where(
        &self,
        workspace_id: &str,
        condition: &str,
    ) -> rusqlite::Result<(i64, Vec<SavedRule>)> {
        let version = self
            .conn
            .query_row(
                "SELECT version FROM workspace_rule_set WHERE workspace_id = ?1",
                [workspace_id],
                |r| r.get(0),
            )
            .optional()?;
        let rules: Vec<SavedRule> = self
            .conn
            .prepare(&format!(
                "SELECT id, path, action, purpose, approval_id, saved_at, disabled FROM workspace_rule
                 WHERE workspace_id = ?1 AND removed_at IS NULL {condition} ORDER BY id"
            ))?
            .query_map([workspace_id], rule_row)?
            .collect::<rusqlite::Result<_>>()?;
        let rules = rules
            .into_iter()
            .filter(|rule| !self.quarantine.is_rule_revoked(rule.id))
            .collect();
        Ok((version.unwrap_or(0), rules))
    }
}

/// 在事务内撤销已批准审批；返回结论、本次写入的 `revoked_at`（未新撤销时为 None）与变更后视图。
fn revoke_approval_in_tx(
    tx: &Transaction<'_>,
    approval_id: &str,
) -> rusqlite::Result<Option<(Decided, Option<i64>, ApprovalView)>> {
    let Some(before) = view(tx, approval_id)? else {
        return Ok(None);
    };
    let (decided, revoked_at) = match before.state {
        ApprovalState::Approved { .. } => {
            let at = now_millis();
            tx.execute(
                "UPDATE approval SET revoked_at = ?2 WHERE id = ?1 AND revoked_at IS NULL",
                params![approval_id, at],
            )?;
            (Decided::Applied, Some(at))
        }
        ApprovalState::Revoked { .. } => (Decided::Repeated, None),
        _ => (Decided::Refused, None),
    };
    let after = view(tx, approval_id)?.expect("同一事务里刚读到的审批仍在");
    Ok(Some((decided, revoked_at, after)))
}

/// 在事务内软删除一条未删规则并递增对应 Workspace 规则集版本。
fn remove_workspace_rule_in_tx(
    tx: &Transaction<'_>,
    rule_id: i64,
) -> rusqlite::Result<Option<(String, i64)>> {
    let at = now_millis();
    let workspace_id: Option<String> = tx
        .query_row(
            "UPDATE workspace_rule SET removed_at = ?2 WHERE id = ?1 AND removed_at IS NULL
             RETURNING workspace_id",
            params![rule_id, at],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(workspace_id) = &workspace_id {
        tx.execute(
            "UPDATE workspace_rule_set SET version = version + 1 WHERE workspace_id = ?1",
            [workspace_id],
        )?;
    }
    Ok(workspace_id.map(|id| (id, at)))
}

/// 已有结局的审批又收到答复：与结局相同的批准（含是否保存）或拒绝是重复，其余不生效。
fn repeated_or_refused(state: &ApprovalState, decision: &ApprovalDecision) -> Decided {
    match (state, decision) {
        (
            ApprovalState::Approved { saved_as_rule, .. },
            ApprovalDecision::Approve { save_as_rule },
        ) if saved_as_rule == save_as_rule => Decided::Repeated,
        (ApprovalState::Denied { .. }, ApprovalDecision::Deny) => Decided::Repeated,
        _ => Decided::Refused,
    }
}

fn rule_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<SavedRule> {
    let (id, path, purpose, approval_id, saved_at) =
        (r.get(0)?, r.get(1)?, r.get(3)?, r.get(4)?, r.get(5)?);
    Ok(SavedRule {
        id,
        path,
        action: action(r, 2)?,
        purpose,
        approval_id,
        saved_at,
        disabled: disabled(r, 6)?,
    })
}

/// 列的取值由 schema 的 CHECK 限定：非空即快照恢复后停用。
fn disabled(r: &rusqlite::Row<'_>, at: usize) -> rusqlite::Result<Option<RuleDisabled>> {
    Ok(r.get::<_, Option<String>>(at)?
        .map(|_| RuleDisabled::SnapshotRestore))
}

/// 待批的审批记下答复；批准且选择保存时，在同一事务里保存规则并使规则集版本加一。
fn record_decision(
    tx: &Transaction<'_>,
    pending: &ApprovalView,
    decision: &ApprovalDecision,
) -> rusqlite::Result<()> {
    let now = now_millis();
    let (state, save) = match decision {
        ApprovalDecision::Approve { save_as_rule } => ("approved", *save_as_rule),
        ApprovalDecision::Deny => ("denied", false),
    };
    tx.execute(
        "UPDATE approval SET state = ?2, saved_as_rule = ?3, ended_at = ?4 WHERE id = ?1 AND state = 'pending'",
        params![pending.id, state, save, now],
    )?;
    if save {
        save_rules(tx, pending, now)?;
    }
    Ok(())
}

fn save_rules(tx: &Transaction<'_>, approval: &ApprovalView, now: i64) -> rusqlite::Result<()> {
    let workspace_id: String = tx.query_row(
        "SELECT workspace_id FROM run WHERE id = ?1",
        [&approval.run_id],
        |r| r.get(0),
    )?;
    tx.execute(
        "INSERT INTO workspace_rule_set (workspace_id, version) VALUES (?1, 1)
         ON CONFLICT (workspace_id) DO UPDATE SET version = version + 1",
        [&workspace_id],
    )?;
    for resource in &approval.resources {
        tx.execute(
            "INSERT INTO workspace_rule (workspace_id, path, action, purpose, approval_id, saved_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                workspace_id,
                resource.resolved,
                action_text(resource.action),
                approval.purpose,
                approval.id,
                now
            ],
        )?;
    }
    Ok(())
}

/// 该 Run 的审批，按请求顺序。
pub(super) fn approvals(
    conn: &rusqlite::Connection,
    run_id: &str,
) -> rusqlite::Result<Vec<ApprovalView>> {
    conn.prepare(&format!(
        "{VIEW_SELECT} WHERE a.run_id = ?1 ORDER BY a.requested_at, a.rowid"
    ))?
    .query_map([run_id], view_row)?
    .collect()
}

fn view(conn: &rusqlite::Connection, approval_id: &str) -> rusqlite::Result<Option<ApprovalView>> {
    conn.query_row(
        &format!("{VIEW_SELECT} WHERE a.id = ?1"),
        [approval_id],
        view_row,
    )
    .optional()
}

fn view_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<ApprovalView> {
    let [id, run_id, tool_call_id, command, purpose] = texts(r)?;
    let [rule_version, requested_at, expires_at] = numbers(r)?;
    let resources: Vec<Resource> = from_json(r, 4)?;
    Ok(ApprovalView {
        id,
        run_id,
        tool_call_id,
        command,
        resources: resources
            .into_iter()
            .map(|resource| ApprovalResource {
                requested: resource.requested,
                resolved: resource.resolved,
                action: resource.action,
            })
            .collect(),
        purpose,
        rule_version,
        requested_at,
        expires_at,
        state: state(r)?,
    })
}

/// 第 0–3 列与第 5 列：身份、Run、ToolCall、命令、用途。
fn texts(r: &rusqlite::Row<'_>) -> rusqlite::Result<[String; 5]> {
    Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(5)?])
}

/// 第 6–8 列：规则版本、请求时间、期限。
fn numbers(r: &rusqlite::Row<'_>) -> rusqlite::Result<[i64; 3]> {
    Ok([r.get(6)?, r.get(7)?, r.get(8)?])
}

/// 第 9–13 列：状态、是否保存为规则、过时原因、结束时间、撤销时间。
fn state(r: &rusqlite::Row<'_>) -> rusqlite::Result<ApprovalState> {
    let kind: String = r.get(9)?;
    let state = approval_state(&kind, r.get(10)?, r.get(11)?, r.get(12)?);
    Ok(revoked(state, r.get(13)?))
}

/// 已批准且被撤销的审批读作已撤销（纯函数）。
fn revoked(state: ApprovalState, revoked_at: Option<i64>) -> ApprovalState {
    match (state, revoked_at) {
        (ApprovalState::Approved { decided_at, .. }, Some(revoked_at)) => ApprovalState::Revoked {
            decided_at,
            revoked_at,
        },
        (state, _) => state,
    }
}

/// 状态列的含义（schema 保证结束时间只在 pending 之外出现、原因只随 stale 出现）。
fn approval_state(
    kind: &str,
    saved_as_rule: bool,
    detail: Option<String>,
    ended_at: Option<i64>,
) -> ApprovalState {
    match (kind, ended_at) {
        ("approved", Some(decided_at)) => ApprovalState::Approved {
            decided_at,
            saved_as_rule,
        },
        ("denied", Some(decided_at)) => ApprovalState::Denied { decided_at },
        ("expired", Some(ended_at)) => ApprovalState::Expired { ended_at },
        ("stale", Some(ended_at)) => ApprovalState::Stale {
            ended_at,
            detail: detail.unwrap_or_default(),
        },
        _ => ApprovalState::Pending,
    }
}

fn action_text(action: AccessAction) -> &'static str {
    match action {
        AccessAction::Read => "read",
        AccessAction::Write => "write",
        AccessAction::Listen => "listen",
        AccessAction::Keep => "keep",
    }
}

fn action(r: &rusqlite::Row<'_>, at: usize) -> rusqlite::Result<AccessAction> {
    match r.get::<_, String>(at)?.as_str() {
        "read" => Ok(AccessAction::Read),
        "listen" => Ok(AccessAction::Listen),
        _ => Ok(AccessAction::Write),
    }
}

fn to_json(resources: &[Resource]) -> String {
    serde_json::to_string(resources).expect("资源可序列化")
}

fn from_json<T: serde::de::DeserializeOwned>(
    r: &rusqlite::Row<'_>,
    at: usize,
) -> rusqlite::Result<T> {
    let text: String = r.get(at)?;
    serde_json::from_str(&text).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(at, rusqlite::types::Type::Text, Box::new(e))
    })
}

#[cfg(test)]
mod tests;
