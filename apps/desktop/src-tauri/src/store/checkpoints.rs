//! 检查点保留的记录（票 127、票 09）：批次的固定、检查点的占用与清理。判断与顺序在 [`crate::checkpoint_retention`]。

use rusqlite::{OptionalExtension, params};

use super::CoreStore;
use super::runs::run_unfinished;

/// 「批次已固定」的唯一 SQL 谓词（票 137）：保留规则、检查点清理事务核对与彻底清除事务核对共用。
pub(super) fn batch_pinned(alias: &str) -> String {
    format!("{alias}.pinned_at IS NOT NULL")
}

/// 「批次恢复中」的唯一 SQL 谓词（票 137）：复用 [`super::restore::restoring`]，
/// 保留规则、检查点清理事务核对与彻底清除事务核对共用。
pub(super) fn batch_restoring(batch_alias: &str) -> String {
    format!(
        "EXISTS (SELECT 1 FROM checkpoint_restore cr WHERE cr.batch_id = {batch_alias}.id AND {})",
        super::restore::restoring("cr")
    )
}

/// 一个已收束、检查点仍完好的批次，连同保留判断所需的核心库事实。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetentionCandidate {
    pub batch_id: String,
    /// 收束（不再持有写入归属）的时间。
    pub ended_at: i64,
    pub pinned: bool,
    /// 所属 Run 尚未结束。
    pub run_in_flight: bool,
    /// 该批次有尚未结束且尚未了结的恢复（票 137）。
    pub restoring: bool,
}

fn candidate_select() -> String {
    format!(
        "SELECT b.id, b.ended_at, {}, {}, {}
         FROM change_batch b JOIN run r ON r.id = b.run_id
         WHERE b.ended_at IS NOT NULL AND b.baseline_id IS NOT NULL AND b.checkpoint_cleared_at IS NULL",
        batch_pinned("b"),
        run_unfinished("r"),
        batch_restoring("b")
    )
}

fn candidate(r: &rusqlite::Row<'_>) -> rusqlite::Result<RetentionCandidate> {
    Ok(RetentionCandidate {
        batch_id: r.get(0)?,
        ended_at: r.get(1)?,
        pinned: r.get(2)?,
        run_in_flight: r.get(3)?,
        restoring: r.get(4)?,
    })
}

impl CoreStore {
    /// 检查点完好的已收束批次，最早收束的在前；`after` 是断点（收束时间与批次身份），只列它之后的。
    pub fn retention_candidates(
        &self,
        after: Option<&(i64, String)>,
    ) -> rusqlite::Result<Vec<RetentionCandidate>> {
        let (at, id) = after.map_or((i64::MIN, ""), |(at, id)| (*at, id.as_str()));
        self.conn
            .prepare(&format!(
                "{} AND (b.ended_at, b.id) > (?1, ?2) ORDER BY b.ended_at, b.id",
                candidate_select()
            ))?
            .query_map(params![at, id], candidate)?
            .collect()
    }

    /// 一个批次的保留事实；未收束、没有基线或检查点已清理时为 None。
    pub fn retention_candidate(
        &self,
        batch_id: &str,
    ) -> rusqlite::Result<Option<RetentionCandidate>> {
        self.conn
            .query_row(
                &format!("{} AND b.id = ?1", candidate_select()),
                [batch_id],
                candidate,
            )
            .optional()
    }

    /// 检查点占用：Agent 批次检查点与全局替换手动检查点引用的全部不同 Blob 的字节数之和（按 Blob ID 去重；票 157）。
    pub fn checkpoint_bytes(&self) -> rusqlite::Result<i64> {
        self.conn.query_row(
            "SELECT coalesce(sum(byte_len), 0) FROM blob
             WHERE id IN (
                 SELECT content_blob FROM checkpoint_entry WHERE content_blob IS NOT NULL
                 UNION
                 SELECT before_blob FROM replace_checkpoint_entry WHERE before_blob IS NOT NULL
             )",
            [],
            |r| r.get(0),
        )
    }

    /// 清理一个批次的检查点：删去基线与结果检查点的条目，记下清理时间。同一事务里核对此刻仍未固定、所属 Run
    /// 已结束、没有未结束的恢复；不满足或已清理时什么都不改，返回 false。
    pub fn clear_batch_checkpoints(&mut self, batch_id: &str, at: i64) -> rusqlite::Result<bool> {
        let tx = self.conn.transaction()?;
        let marked = tx.execute(
            &format!(
                "UPDATE change_batch SET checkpoint_cleared_at = ?2
             WHERE id = ?1 AND checkpoint_cleared_at IS NULL AND NOT ({}) AND ended_at IS NOT NULL
               AND NOT EXISTS (SELECT 1 FROM run r WHERE r.id = change_batch.run_id AND {})
               AND NOT {}",
                batch_pinned("change_batch"),
                run_unfinished("r"),
                batch_restoring("change_batch")
            ),
            params![batch_id, at],
        )?;
        if marked == 1 {
            tx.execute(
                "DELETE FROM checkpoint_entry WHERE checkpoint_id IN (
                     SELECT baseline_id FROM change_batch WHERE id = ?1
                     UNION SELECT checkpoint_id FROM change_batch_result WHERE batch_id = ?1)",
                [batch_id],
            )?;
        }
        tx.commit()?;
        Ok(marked == 1)
    }

    /// 固定或取消固定一个批次；批次不存在、或要固定的批次检查点已清理时什么都不改，返回 false（评审修复 P-13：
    /// 同一条语句里核对，取消固定总是允许）。
    pub fn set_batch_pinned(
        &mut self,
        batch_id: &str,
        pinned: bool,
        at: i64,
    ) -> rusqlite::Result<bool> {
        let changed = self.conn.execute(
            "UPDATE change_batch SET pinned_at = CASE WHEN ?2 THEN coalesce(pinned_at, ?3) END
             WHERE id = ?1 AND (NOT ?2 OR checkpoint_cleared_at IS NULL)",
            params![batch_id, pinned, at],
        )?;
        Ok(changed == 1)
    }

    /// 批次的检查点是否已按保留规则清理；批次不存在时为 None。
    pub fn batch_checkpoint_cleared(&self, batch_id: &str) -> rusqlite::Result<Option<bool>> {
        self.conn
            .query_row(
                "SELECT checkpoint_cleared_at IS NOT NULL FROM change_batch WHERE id = ?1",
                [batch_id],
                |r| r.get(0),
            )
            .optional()
    }

    /// Workspace 里最早一个检查点完好、可以恢复（未移除、未因 Q3 重定位断链、已有结果、基线完整）的批次的基线捕获时间。
    pub fn earliest_restorable_at(&self, workspace_id: &str) -> rusqlite::Result<Option<i64>> {
        self.conn.query_row(
            "SELECT min(base.captured_at) FROM change_batch b
             JOIN workspace w ON w.id = b.workspace_id
             JOIN code_checkpoint base ON base.id = b.baseline_id
             JOIN change_batch_result res ON res.batch_id = b.id
             WHERE b.workspace_id = ?1
               AND w.removed_at IS NULL
               AND b.relocation_identity_broken = 0
               AND b.checkpoint_cleared_at IS NULL
               AND NOT EXISTS (SELECT 1 FROM checkpoint_gap g WHERE g.checkpoint_id = b.baseline_id)",
            [workspace_id],
            |r| r.get(0),
        )
    }
}
