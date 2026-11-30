//! 完成判断所需的用户决定与读取（票 68）：需求确认、带缺口结束、修复预算的延长，以及判断时要用的 Run、
//! ModelRequest 与恢复事实。只追加，不改写。

use durio_protocol::verification::{GapAcceptance, PlanItem, RepairBudget, RepairGrant};
use rusqlite::{OptionalExtension, params};

use super::super::CoreStore;
use super::super::runs::{enum_text, insert_blob, parse_enum, run_unfinished};
use super::super::terminals::{json, parsed};
use crate::blob_store::BlobRef;
use crate::shared::now_millis;

/// 一次需求确认的记录：条目（当时的）、说明、磁盘清单的 Blob 与时刻。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredConfirmation {
    pub id: String,
    pub item: PlanItem,
    pub note: String,
    pub inputs_blob: String,
    pub confirmed_at: i64,
}

impl CoreStore {
    /// 记下用户对 `plan_id` 中一个需求条目的确认（磁盘清单的 Blob 一并登记）。
    pub fn record_confirmation(
        &mut self,
        task_id: &str,
        plan_id: &str,
        item: &PlanItem,
        note: &str,
        inputs_blob: &BlobRef,
    ) -> rusqlite::Result<StoredConfirmation> {
        let confirmation = StoredConfirmation {
            id: uuid::Uuid::now_v7().to_string(),
            item: item.clone(),
            note: note.to_owned(),
            inputs_blob: inputs_blob.id().to_owned(),
            confirmed_at: now_millis(),
        };
        let tx = self.conn.transaction()?;
        insert_blob(&tx, inputs_blob, confirmation.confirmed_at)?;
        tx.execute(
            "INSERT INTO verification_confirmation (id, task_id, plan_id, item, note, inputs_blob, confirmed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                confirmation.id,
                task_id,
                plan_id,
                json(item),
                note,
                confirmation.inputs_blob,
                confirmation.confirmed_at,
            ],
        )?;
        super::super::fts::upsert_verification_confirmation(
            &tx,
            &confirmation.id,
            task_id,
            note,
            confirmation.confirmed_at,
        )?;
        tx.commit()?;
        Ok(confirmation)
    }

    /// Task 的全部需求确认，按时间。
    pub fn confirmations(&self, task_id: &str) -> rusqlite::Result<Vec<StoredConfirmation>> {
        self.conn
            .prepare(
                "SELECT id, item, note, inputs_blob, confirmed_at FROM verification_confirmation
                 WHERE task_id = ?1 ORDER BY confirmed_at, rowid",
            )?
            .query_map([task_id], |r| {
                Ok(StoredConfirmation {
                    id: r.get(0)?,
                    item: parsed(1, &r.get::<_, String>(1)?)?,
                    note: r.get(2)?,
                    inputs_blob: r.get(3)?,
                    confirmed_at: r.get(4)?,
                })
            })?
            .collect()
    }

    /// 记下用户带缺口结束 Task（针对 `plan_id` 的版本）。结论为通过时 schema 拒绝。
    pub fn record_gap_acceptance(
        &mut self,
        plan_id: &str,
        acceptance: &GapAcceptance,
    ) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        let id = uuid::Uuid::now_v7().to_string();
        tx.execute(
            "INSERT INTO verification_gap_acceptance (id, task_id, plan_id, reason, conclusion, gaps, accepted_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                id,
                acceptance.task_id,
                plan_id,
                acceptance.reason,
                enum_text(&acceptance.conclusion),
                json(&acceptance.gaps),
                acceptance.accepted_at,
            ],
        )?;
        super::super::fts::upsert_verification_gap(
            &tx,
            &id,
            &acceptance.task_id,
            acceptance.conclusion,
            &acceptance.reason,
            acceptance.accepted_at,
        )?;
        tx.commit()
    }

    /// Task 的带缺口结束记录，按时间。
    pub fn gap_acceptances(&self, task_id: &str) -> rusqlite::Result<Vec<GapAcceptance>> {
        self.conn
            .prepare(
                "SELECT a.task_id, p.version, a.reason, a.conclusion, a.gaps, a.accepted_at
                 FROM verification_gap_acceptance a JOIN verification_plan p ON p.id = a.plan_id
                 WHERE a.task_id = ?1 ORDER BY a.accepted_at, a.rowid",
            )?
            .query_map([task_id], acceptance)?
            .collect()
    }

    /// 追加一次修复预算的延长。
    pub fn record_repair_grant(
        &mut self,
        task_id: &str,
        grant: &RepairGrant,
    ) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO repair_grant (id, task_id, reason, rounds, minutes, model_requests, granted_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                uuid::Uuid::now_v7().to_string(),
                task_id,
                grant.reason,
                grant.added.rounds,
                grant.added.minutes,
                grant.added.model_requests,
                grant.granted_at,
            ],
        )?;
        Ok(())
    }

    /// Task 的修复预算延长，按时间。
    pub fn repair_grants(&self, task_id: &str) -> rusqlite::Result<Vec<RepairGrant>> {
        self.conn
            .prepare(
                "SELECT reason, rounds, minutes, model_requests, granted_at FROM repair_grant
                 WHERE task_id = ?1 ORDER BY granted_at, rowid",
            )?
            .query_map([task_id], |r| {
                Ok(RepairGrant {
                    reason: r.get(0)?,
                    added: RepairBudget {
                        rounds: r.get(1)?,
                        minutes: r.get(2)?,
                        model_requests: r.get(3)?,
                    },
                    granted_at: r.get(4)?,
                })
            })?
            .collect()
    }

    /// Task 各 Run 在 `since`（含）之后发起的 ModelRequest 数。
    pub fn model_requests_since(&self, task_id: &str, since: i64) -> rusqlite::Result<u32> {
        self.conn.query_row(
            "SELECT count(*) FROM model_request q JOIN run r ON r.id = q.run_id
             WHERE r.task_id = ?1 AND q.created_at >= ?2",
            params![task_id, since],
            |r| r.get(0),
        )
    }

    /// Workspace 中恢复写入过（或结局未知）的路径及时刻（相对根目录；改名的两端都在内），按路径。没有结局的项
    /// 按恢复请求的时刻。
    pub fn restored_paths(&self, workspace_id: &str) -> rusqlite::Result<Vec<(String, i64)>> {
        self.conn
            .prepare(
                "WITH touched AS (
                     SELECT i.path, json_extract(i.change, '$.from') AS from_path,
                         coalesce(i.ended_at, x.requested_at) AS at
                     FROM restore_item i
                     JOIN checkpoint_restore x ON x.id = i.restore_id
                     JOIN change_batch b ON b.id = x.batch_id
                     WHERE b.workspace_id = ?1
                       AND (i.outcome IS NULL
                            OR json_extract(i.outcome, '$.outcome') IN ('restored', 'unknown')))
                 SELECT path, at FROM touched
                 UNION ALL SELECT from_path, at FROM touched WHERE from_path IS NOT NULL
                 ORDER BY 1, 2",
            )?
            .query_map([workspace_id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect()
    }

    /// Task 所在的 Workspace 与根目录，及它最近一个 Run 是否仍在进行（受理或运行中）。Task 不存在时为 None。
    pub fn task_scope(&self, task_id: &str) -> rusqlite::Result<Option<(String, String, bool)>> {
        self.conn
            .query_row(
                &format!(
                    "SELECT workspace_id, workspace_root, {} FROM run
                     WHERE task_id = ?1 ORDER BY rowid DESC LIMIT 1",
                    run_unfinished("")
                ),
                [task_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
    }
}

fn acceptance(r: &rusqlite::Row<'_>) -> rusqlite::Result<GapAcceptance> {
    let (task_id, plan_version, reason, accepted_at) = (r.get(0)?, r.get(1)?, r.get(2)?, r.get(5)?);
    let mut gaps: Vec<durio_protocol::verification::ItemJudgment> =
        parsed(4, &r.get::<_, String>(4)?)?;
    for gap in &mut gaps {
        // 票 135：兼容此前已落库的旧记录（当时尚未写 `evidenceErased`，只写入了旧文案）。
        if !gap.evidence_erased
            && gap.evidence.is_none()
            && gap
                .stale
                .iter()
                .any(|entry| entry == super::super::erasure::LEGACY_ERASED_EVIDENCE)
        {
            gap.evidence_erased = true;
        }
    }
    Ok(GapAcceptance {
        task_id,
        plan_version,
        reason,
        conclusion: parse_enum(&r.get::<_, String>(3)?)?,
        gaps,
        accepted_at,
    })
}
