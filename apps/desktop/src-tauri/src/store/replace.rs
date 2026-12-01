//! 全局替换、两段式手动代码检查点与撤销替换的核心库持久化（票 157、票 19 Q10）。
//!
//! - 独立于 Agent `change_batch`；
//! - Phase 1：在任何磁盘写入前，将全部待改磁盘文件的原字节 `before_blob` 登记入 `blob` 表，
//!   并在同一 SQLite 事务内提交 `replace_operation` 与全部逐文件 `replace_checkpoint_entry` 意图；
//! - Phase 2：逐文件写盘后立即回写结果；持久化失败立即中止，绝不开启新磁盘写入；
//! - 撤销替换先写 `replace_undo_attempt` 意图与恢复前磁盘依据，按保留策略清理时在清理事务内复核
//!   撤销中与 Held（暂缓）保护，并在同一事务释放 `before_blob` 引用且将操作标记为 `cleared`。

use std::collections::BTreeSet;

use durio_platform::DirectoryIdentity;
use durio_protocol::app::{FileVersion, SearchQuery, SearchScope, TextEncoding};
use durio_protocol::replace::{
    DirtyBufferReplacedItem, ReplaceEntryStatus, ReplaceOperationStatus, ReplaceOperationSummary,
    ReplaceUndoConflictReason, ReplaceUndoMode,
};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use super::batches::parse_json;
use super::runs::{enum_text, insert_blob, parse_enum};
use super::{CoreStore, identity_columns, recorded_identity};
use crate::blob_store::BlobRef;

/// 「替换操作正在写入磁盘中」的唯一 SQL 谓词（供 Q6 活跃执行拦截共用）。
pub(super) fn replace_operation_in_flight(op_alias: &str) -> String {
    format!("({op_alias}.status = 'pending' AND {op_alias}.ended_at IS NULL)")
}

/// 「替换操作正在撤销中」的唯一 SQL 谓词（供保留清理、撤销并发校验与项目彻底清除共用）。
pub(super) fn replace_undo_in_flight(op_alias: &str) -> String {
    format!(
        "EXISTS (SELECT 1 FROM replace_undo_attempt u
          WHERE u.operation_id = {op_alias}.id AND u.ended_at IS NULL AND u.settled_at IS NULL)"
    )
}

/// 「替换操作处于暂缓（Held）冲突保护中」的唯一 SQL 谓词。
pub(super) fn replace_held(op_alias: &str) -> String {
    format!(
        "(EXISTS (SELECT 1 FROM replace_checkpoint_entry e
           WHERE e.operation_id = {op_alias}.id AND e.status = 'held')
          OR EXISTS (
              SELECT 1 FROM replace_undo_attempt u
              WHERE u.operation_id = {op_alias}.id
                AND u.id = (
                    SELECT u2.id FROM replace_undo_attempt u2
                    WHERE u2.operation_id = {op_alias}.id
                    ORDER BY u2.requested_at DESC, u2.rowid DESC LIMIT 1
                )
                AND u.status = 'held'
          ))"
    )
}

/// Phase 1 登记替换操作时的新增条目。
#[derive(Debug, Clone)]
pub struct NewReplaceEntry {
    pub seq: u32,
    pub workspace_id: String,
    pub root_path: String,
    pub root_identity: Option<DirectoryIdentity>,
    pub rel_path: String,
    pub before_blob: Option<BlobRef>,
    pub expected_before: FileVersion,
    pub encoding: TextEncoding,
    pub mixed_eol: bool,
    pub status: ReplaceEntryStatus,
    pub skip_reason: Option<String>,
    pub ended_at: Option<i64>,
}

/// Phase 1 登记替换操作的头部数据。
#[derive(Debug, Clone)]
pub struct NewReplaceOperation<'a> {
    pub id: &'a str,
    pub project_id: &'a str,
    pub query: &'a SearchQuery,
    pub replacement: &'a str,
    pub scope_limited: bool,
    pub dirty_buffers: &'a [DirtyBufferReplacedItem],
    pub created_at: i64,
}

/// 从核心库读出的替换操作头记录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredReplaceOperation {
    pub id: String,
    pub project_id: String,
    pub query_text: String,
    pub replacement: String,
    pub status: ReplaceOperationStatus,
    pub dirty_buffers: Vec<DirtyBufferReplacedItem>,
    pub created_at: i64,
    pub ended_at: Option<i64>,
    pub cleared_at: Option<i64>,
}

/// 从核心库读出的单文件检查点条目。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredReplaceEntry {
    pub id: i64,
    pub operation_id: String,
    pub seq: u32,
    pub workspace_id: String,
    pub root_path: String,
    pub root_identity: Option<DirectoryIdentity>,
    pub rel_path: String,
    pub before_blob: Option<String>,
    pub expected_before: FileVersion,
    pub after_version: Option<FileVersion>,
    pub encoding: TextEncoding,
    pub mixed_eol: bool,
    pub replaced_count: u32,
    pub status: ReplaceEntryStatus,
    pub skip_reason: Option<String>,
    pub requested_at: i64,
    pub ended_at: Option<i64>,
}

/// 撤销替换尝试中的逐项意图与结局（序列化存入 `replace_undo_attempt.items_json`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoAttemptItem {
    pub entry_id: i64,
    pub workspace_id: String,
    pub root_path: String,
    pub rel_path: String,
    /// 恢复前核对到的磁盘版本（作为恢复前依据保留）。
    pub before_disk: Option<FileVersion>,
    pub expected_after: Option<FileVersion>,
    pub outcome: Option<UndoItemOutcome>,
    pub detail: Option<String>,
}

/// 单项撤销结果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum UndoItemOutcome {
    Restored { version: FileVersion },
    AlreadyRestored,
    Held { reason: ReplaceUndoConflictReason },
    Skipped { detail: String },
    Failed { detail: String },
    Unknown { detail: String },
}

/// 测试用撤销尝试记录行。
#[cfg(test)]
pub type ReplaceUndoAttemptRow = (
    String,
    String,
    String,
    Option<i64>,
    Option<i64>,
    Vec<UndoAttemptItem>,
);

/// 登记撤销尝试（`begin_replace_undo` / `record_replace_undo_held`）在事务内复核后的精确结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BeginUndoOutcome {
    Started(String),
    NotFound,
    Cleared,
    Active,
}

/// 替换检查点保留清理的候选事实。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplaceRetentionCandidate {
    pub operation_id: String,
    pub ended_at: i64,
    pub in_flight: bool,
    pub undoing: bool,
    pub held: bool,
}

/// 替换操作检查点保留判定所需的查询辅助。
pub(super) fn replace_candidate_select() -> String {
    format!(
        "SELECT ro.id, coalesce(ro.ended_at, ro.created_at),
                (ro.status = 'pending' OR ro.ended_at IS NULL),
                {}, {}
         FROM replace_operation ro
         WHERE ro.cleared_at IS NULL
           AND ro.status <> 'cleared'
           AND EXISTS (
               SELECT 1 FROM replace_checkpoint_entry e
               WHERE e.operation_id = ro.id AND e.before_blob IS NOT NULL
           )",
        replace_undo_in_flight("ro"),
        replace_held("ro")
    )
}

fn replace_candidate_row(r: &Row<'_>) -> rusqlite::Result<ReplaceRetentionCandidate> {
    Ok(ReplaceRetentionCandidate {
        operation_id: r.get(0)?,
        ended_at: r.get(1)?,
        in_flight: r.get(2)?,
        undoing: r.get(3)?,
        held: r.get(4)?,
    })
}

/// 启动恢复或中途失败时了结未结束的撤销替换尝试，防止永久锁住保留清理。
pub(super) fn settle_replace_undos(
    conn: &Connection,
    attempt_id: Option<&str>,
    now: i64,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE replace_undo_attempt
         SET settled_at = ?2,
             status = CASE WHEN status = 'pending' THEN 'unknown' ELSE status END
         WHERE ended_at IS NULL AND settled_at IS NULL AND (?1 IS NULL OR id = ?1)",
        params![attempt_id, now],
    )?;
    Ok(())
}

impl CoreStore {
    /// Phase 1：在单事务内登记全部 `before_blob`、`replace_operation` 与逐文件 `replace_checkpoint_entry` 意图。
    /// 任一语句失败整事务回滚，调用方绝不开始磁盘写入。
    pub fn begin_replace_operation(
        &mut self,
        op: &NewReplaceOperation<'_>,
        entries: &[NewReplaceEntry],
    ) -> rusqlite::Result<Vec<i64>> {
        let tx = self.conn.transaction()?;
        let mut seen_blobs = BTreeSet::new();
        for entry in entries {
            if let Some(blob) = &entry.before_blob
                && seen_blobs.insert(blob.id().to_owned())
            {
                insert_blob(&tx, blob, op.created_at)?;
            }
        }
        let (scope_kind, workspace_id) = match &op.query.scope {
            Some(SearchScope::WholeProject { .. }) => ("wholeProject", None),
            Some(SearchScope::CurrentWorkspace { workspace_id }) => {
                ("currentWorkspace", Some(workspace_id.as_str()))
            }
            None => (
                "currentWorkspace",
                entries.first().map(|e| e.workspace_id.as_str()),
            ),
        };
        let include_globs =
            serde_json::to_string(&op.query.include).expect("include_globs 可序列化");
        let exclude_globs =
            serde_json::to_string(&op.query.exclude).expect("exclude_globs 可序列化");
        let dirty_buffers =
            serde_json::to_string(op.dirty_buffers).expect("dirty_buffers 可序列化");
        tx.execute(
            "INSERT INTO replace_operation (
                 id, project_id, scope_kind, workspace_id, query_text, replacement,
                 case_sensitive, whole_word, regex, include_globs, exclude_globs,
                 include_ignored, scope_limited, dirty_buffers, status, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, 'pending', ?15)",
            params![
                op.id,
                op.project_id,
                scope_kind,
                workspace_id,
                op.query.text,
                op.replacement,
                op.query.case_sensitive as i64,
                op.query.whole_word as i64,
                op.query.regex as i64,
                include_globs,
                exclude_globs,
                op.query.include_ignored as i64,
                op.scope_limited as i64,
                dirty_buffers,
                op.created_at,
            ],
        )?;
        let mut ids = Vec::with_capacity(entries.len());
        for entry in entries {
            let (vol, obj) = match entry.root_identity {
                Some(identity) => {
                    let (v, o) = identity_columns(identity);
                    (Some(v), Some(o))
                }
                None => (None, None),
            };
            tx.execute(
                "INSERT INTO replace_checkpoint_entry (
                     operation_id, seq, workspace_id, root_path, root_volume, root_object,
                     rel_path, before_blob, expected_before_sha256, expected_before_size,
                     encoding, mixed_eol, replaced_count, status, skip_reason, requested_at, ended_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 0, ?13, ?14, ?15, ?16)",
                params![
                    op.id,
                    entry.seq as i64,
                    entry.workspace_id,
                    entry.root_path,
                    vol,
                    obj,
                    entry.rel_path,
                    entry.before_blob.as_ref().map(BlobRef::id),
                    entry.expected_before.sha256,
                    entry.expected_before.size as i64,
                    enum_text(&entry.encoding),
                    entry.mixed_eol as i64,
                    enum_text(&entry.status),
                    entry.skip_reason,
                    op.created_at,
                    entry.ended_at,
                ],
            )?;
            ids.push(tx.last_insert_rowid());
        }
        tx.commit()?;
        Ok(ids)
    }

    /// Phase 2：回写单文件替换结果。
    pub fn record_replace_entry_outcome(
        &mut self,
        entry_id: i64,
        status: ReplaceEntryStatus,
        after: Option<&FileVersion>,
        replaced_count: u32,
        skip_reason: Option<&str>,
        ended_at: i64,
    ) -> rusqlite::Result<()> {
        let updated = self.conn.execute(
            "UPDATE replace_checkpoint_entry
             SET status = ?2,
                 after_sha256 = ?3,
                 after_size = ?4,
                 replaced_count = ?5,
                 skip_reason = ?6,
                 ended_at = ?7
             WHERE id = ?1",
            params![
                entry_id,
                enum_text(&status),
                after.map(|v| v.sha256.as_str()),
                after.map(|v| v.size as i64),
                replaced_count as i64,
                skip_reason,
                ended_at,
            ],
        )?;
        if updated != 1 {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        Ok(())
    }

    /// 结束替换操作并写下最终状态与结束时间。
    pub fn finish_replace_operation(
        &mut self,
        operation_id: &str,
        status: ReplaceOperationStatus,
        ended_at: i64,
    ) -> rusqlite::Result<()> {
        let updated = self.conn.execute(
            "UPDATE replace_operation SET status = ?2, ended_at = ?3 WHERE id = ?1",
            params![operation_id, enum_text(&status), ended_at],
        )?;
        if updated != 1 {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        Ok(())
    }

    /// 中途持久化失败时当场了结未结束的替换操作，避免永久阻塞 Q6 活跃执行拦截与保留清理。
    pub fn settle_replace_operation(
        &mut self,
        operation_id: &str,
        now: i64,
    ) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE replace_operation
             SET ended_at = ?2,
                 status = CASE WHEN status = 'pending' THEN 'unknown' ELSE status END
             WHERE id = ?1 AND ended_at IS NULL",
            params![operation_id, now],
        )?;
        Ok(())
    }

    /// 列出所有悬停在 `pending` 状态（未正常结束）的替换操作，供启动崩溃恢复核对。
    pub fn pending_replace_operations(&self) -> rusqlite::Result<Vec<StoredReplaceOperation>> {
        self.conn
            .prepare(
                "SELECT id, project_id, query_text, replacement, status, dirty_buffers,
                        created_at, ended_at, cleared_at
                 FROM replace_operation
                 WHERE status = 'pending' OR ended_at IS NULL
                 ORDER BY created_at ASC, rowid ASC",
            )?
            .query_map([], replace_operation_row)?
            .collect()
    }

    /// 读取单次替换操作。
    pub fn replace_operation(
        &self,
        operation_id: &str,
    ) -> rusqlite::Result<Option<StoredReplaceOperation>> {
        self.conn
            .query_row(
                "SELECT id, project_id, query_text, replacement, status, dirty_buffers,
                        created_at, ended_at, cleared_at
                 FROM replace_operation
                 WHERE id = ?1",
                [operation_id],
                replace_operation_row,
            )
            .optional()
    }

    /// 读取单次替换操作的全部逐文件检查点条目（按 seq 排序）。
    pub fn replace_entries(&self, operation_id: &str) -> rusqlite::Result<Vec<StoredReplaceEntry>> {
        self.conn
            .prepare(
                "SELECT id, operation_id, seq, workspace_id, root_path, root_volume, root_object,
                        rel_path, before_blob, expected_before_sha256, expected_before_size,
                        after_sha256, after_size, encoding, mixed_eol, replaced_count,
                        status, skip_reason, requested_at, ended_at
                 FROM replace_checkpoint_entry
                 WHERE operation_id = ?1
                 ORDER BY seq ASC",
            )?
            .query_map([operation_id], replace_entry_row)?
            .collect()
    }

    /// 列出项目最近的替换操作摘要（最新在前），供界面展示「撤销替换」入口。
    pub fn recent_replace_operations(
        &self,
        project_id: &str,
        limit: usize,
    ) -> rusqlite::Result<Vec<ReplaceOperationSummary>> {
        let ops: Vec<StoredReplaceOperation> = self
            .conn
            .prepare(
                "SELECT id, project_id, query_text, replacement, status, dirty_buffers,
                        created_at, ended_at, cleared_at
                 FROM replace_operation
                 WHERE project_id = ?1
                 ORDER BY created_at DESC, rowid DESC
                 LIMIT ?2",
            )?
            .query_map(params![project_id, limit as i64], replace_operation_row)?
            .collect::<rusqlite::Result<_>>()?;
        let mut out = Vec::with_capacity(ops.len());
        for op in ops {
            let entries = self.replace_entries(&op.id)?;
            out.push(summarize_operation(op, &entries));
        }
        Ok(out)
    }

    /// 该替换操作是否存在正在进行的撤销尝试。
    pub fn replace_undo_active(&self, operation_id: &str) -> rusqlite::Result<bool> {
        self.conn.query_row(
            &format!(
                "SELECT EXISTS (SELECT 1 FROM replace_operation ro WHERE ro.id = ?1 AND {})",
                replace_undo_in_flight("ro")
            ),
            [operation_id],
            |r| r.get(0),
        )
    }

    /// Phase 1（撤销）：在同一事务内核查检查点存在、未被保留清理且无并发撤销，登记 `replace_undo_attempt`。
    pub fn begin_replace_undo(
        &mut self,
        operation_id: &str,
        mode: ReplaceUndoMode,
        items: &[UndoAttemptItem],
        now: i64,
    ) -> rusqlite::Result<BeginUndoOutcome> {
        let id = uuid::Uuid::now_v7().to_string();
        let tx = self.conn.transaction()?;
        let state: Option<(Option<i64>, bool)> = tx
            .query_row(
                &format!(
                    "SELECT ro.cleared_at, {} FROM replace_operation ro WHERE ro.id = ?1",
                    replace_undo_in_flight("ro")
                ),
                [operation_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((cleared_at, active)) = state else {
            return Ok(BeginUndoOutcome::NotFound);
        };
        if cleared_at.is_some() {
            return Ok(BeginUndoOutcome::Cleared);
        }
        if active {
            return Ok(BeginUndoOutcome::Active);
        }
        let items_json = serde_json::to_string(items).expect("撤销项可序列化");
        tx.execute(
            "INSERT INTO replace_undo_attempt (id, operation_id, mode, status, requested_at, items_json)
             VALUES (?1, ?2, ?3, 'pending', ?4, ?5)",
            params![id, operation_id, enum_text(&mode), now, items_json],
        )?;
        tx.commit()?;
        Ok(BeginUndoOutcome::Started(id))
    }

    /// 整批暂缓（零磁盘写入）：在单事务内同时复核检查点未被清理且无并发在途撤销，记下暂缓尝试与真实模式、
    /// 保留恢复前依据，并将冲突条目标为 `held` 以便保留清理感知暂缓保护。
    pub fn record_replace_undo_held(
        &mut self,
        operation_id: &str,
        mode: ReplaceUndoMode,
        items: &[UndoAttemptItem],
        held_entry_ids: &[i64],
        now: i64,
    ) -> rusqlite::Result<BeginUndoOutcome> {
        let id = uuid::Uuid::now_v7().to_string();
        let tx = self.conn.transaction()?;
        let state: Option<(Option<i64>, bool)> = tx
            .query_row(
                &format!(
                    "SELECT ro.cleared_at, {} FROM replace_operation ro WHERE ro.id = ?1",
                    replace_undo_in_flight("ro")
                ),
                [operation_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((cleared_at, active)) = state else {
            return Ok(BeginUndoOutcome::NotFound);
        };
        if cleared_at.is_some() {
            return Ok(BeginUndoOutcome::Cleared);
        }
        if active {
            return Ok(BeginUndoOutcome::Active);
        }
        let items_json = serde_json::to_string(items).expect("撤销项可序列化");
        tx.execute(
            "INSERT INTO replace_undo_attempt (id, operation_id, mode, status, requested_at, ended_at, items_json)
             VALUES (?1, ?2, ?3, 'held', ?4, ?4, ?5)",
            params![id, operation_id, enum_text(&mode), now, items_json],
        )?;
        for &entry_id in held_entry_ids {
            tx.execute(
                "UPDATE replace_checkpoint_entry SET status = 'held'
                 WHERE id = ?1 AND operation_id = ?2 AND status IN ('applied', 'held')",
                params![entry_id, operation_id],
            )?;
        }
        tx.commit()?;
        Ok(BeginUndoOutcome::Started(id))
    }

    /// Phase 2（撤销）：记录单项恢复结果（同步更新条目状态与撤销尝试明细）。
    pub fn record_replace_undo_item(
        &mut self,
        attempt_id: &str,
        entry_id: i64,
        entry_status: ReplaceEntryStatus,
        items: &[UndoAttemptItem],
    ) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE replace_checkpoint_entry SET status = ?2 WHERE id = ?1",
            params![entry_id, enum_text(&entry_status)],
        )?;
        let items_json = serde_json::to_string(items).expect("撤销项可序列化");
        let updated = tx.execute(
            "UPDATE replace_undo_attempt SET items_json = ?2 WHERE id = ?1",
            params![attempt_id, items_json],
        )?;
        if updated != 1 {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        tx.commit()
    }

    /// 结束一次撤销尝试并更新 `replace_operation` 状态。
    pub fn finish_replace_undo(
        &mut self,
        attempt_id: &str,
        operation_id: &str,
        attempt_status: &str,
        op_status: ReplaceOperationStatus,
        items: &[UndoAttemptItem],
        now: i64,
    ) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        let items_json = serde_json::to_string(items).expect("撤销项可序列化");
        tx.execute(
            "UPDATE replace_undo_attempt
             SET status = ?2, ended_at = ?3, items_json = ?4
             WHERE id = ?1",
            params![attempt_id, attempt_status, now, items_json],
        )?;
        tx.execute(
            "UPDATE replace_operation
             SET status = ?2
             WHERE id = ?1 AND cleared_at IS NULL",
            params![operation_id, enum_text(&op_status)],
        )?;
        tx.commit()
    }

    /// 中途持久化失败时当场了结未完成的撤销尝试。
    pub fn settle_replace_undo(&mut self, attempt_id: &str, now: i64) -> rusqlite::Result<()> {
        settle_replace_undos(&self.conn, Some(attempt_id), now)
    }

    /// 读取某次替换操作的全部撤销尝试（按时间先后；供测试与核对使用）。
    #[cfg(test)]
    pub fn replace_undo_attempts(
        &self,
        operation_id: &str,
    ) -> rusqlite::Result<Vec<ReplaceUndoAttemptRow>> {
        self.conn
            .prepare(
                "SELECT id, mode, status, ended_at, settled_at, items_json
                 FROM replace_undo_attempt
                 WHERE operation_id = ?1
                 ORDER BY requested_at ASC, rowid ASC",
            )?
            .query_map([operation_id], |r| {
                let raw_items: String = r.get(5)?;
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    parse_json(&raw_items)?,
                ))
            })?
            .collect()
    }

    /// 供保留清理读取所有检查点尚未清理的替换操作，最早结束在前。
    pub fn replace_retention_candidates(
        &self,
        after: Option<&(i64, String)>,
    ) -> rusqlite::Result<Vec<ReplaceRetentionCandidate>> {
        let (at, id) = after.map_or((i64::MIN, ""), |(at, id)| (*at, id.as_str()));
        self.conn
            .prepare(&format!(
                "{} AND (coalesce(ro.ended_at, ro.created_at), ro.id) > (?1, ?2)
                 ORDER BY coalesce(ro.ended_at, ro.created_at) ASC, ro.id ASC",
                replace_candidate_select()
            ))?
            .query_map(params![at, id], replace_candidate_row)?
            .collect()
    }

    /// 读取单个替换操作的保留事实。
    pub fn replace_retention_candidate(
        &self,
        operation_id: &str,
    ) -> rusqlite::Result<Option<ReplaceRetentionCandidate>> {
        self.conn
            .query_row(
                &format!("{} AND ro.id = ?1", replace_candidate_select()),
                [operation_id],
                replace_candidate_row,
            )
            .optional()
    }

    /// 清理一次替换操作的检查点：同一事务内重查非进行中、无活跃撤销、无 Held（暂缓）保护，
    /// 原子释放全部 `before_blob` 引用并将 `replace_operation` 标记为 `cleared`（不可恢复）。
    /// 受保护或已清理时零变更并返回 `Ok(false)`。
    pub fn clear_replace_checkpoints(
        &mut self,
        operation_id: &str,
        at: i64,
    ) -> rusqlite::Result<bool> {
        let tx = self.conn.transaction()?;
        let marked = tx.execute(
            &format!(
                "UPDATE replace_operation
                 SET status = 'cleared', cleared_at = ?2
                 WHERE id = ?1
                   AND cleared_at IS NULL
                   AND status <> 'pending'
                   AND ended_at IS NOT NULL
                   AND NOT {}
                   AND NOT {}",
                replace_undo_in_flight("replace_operation"),
                replace_held("replace_operation")
            ),
            params![operation_id, at],
        )?;
        if marked == 1 {
            tx.execute(
                "UPDATE replace_checkpoint_entry
                 SET before_blob = NULL,
                     status = CASE
                         WHEN status IN ('applied', 'held', 'unknown', 'pending') THEN 'cleared'
                         ELSE status
                     END
                 WHERE operation_id = ?1",
                [operation_id],
            )?;
        }
        tx.commit()?;
        Ok(marked == 1)
    }
}

fn replace_operation_row(r: &Row<'_>) -> rusqlite::Result<StoredReplaceOperation> {
    let status_text: String = r.get(4)?;
    let dirty_raw: String = r.get(5)?;
    Ok(StoredReplaceOperation {
        id: r.get(0)?,
        project_id: r.get(1)?,
        query_text: r.get(2)?,
        replacement: r.get(3)?,
        status: parse_enum(&status_text)?,
        dirty_buffers: parse_json(&dirty_raw)?,
        created_at: r.get(6)?,
        ended_at: r.get(7)?,
        cleared_at: r.get(8)?,
    })
}

fn replace_entry_row(r: &Row<'_>) -> rusqlite::Result<StoredReplaceEntry> {
    let (id, operation_id, seq, workspace_id, root_path) = entry_head(r)?;
    let root_identity = recorded_identity(r, 5)?;
    let (rel_path, before_blob, expected_before, after_version) = entry_versions(r)?;
    let (encoding, mixed_eol, replaced_count, status, skip_reason, requested_at, ended_at) =
        entry_tail(r)?;
    Ok(StoredReplaceEntry {
        id,
        operation_id,
        seq,
        workspace_id,
        root_path,
        root_identity,
        rel_path,
        before_blob,
        expected_before,
        after_version,
        encoding,
        mixed_eol,
        replaced_count,
        status,
        skip_reason,
        requested_at,
        ended_at,
    })
}

fn entry_head(r: &Row<'_>) -> rusqlite::Result<(i64, String, u32, String, String)> {
    Ok((
        r.get(0)?,
        r.get(1)?,
        r.get::<_, i64>(2)? as u32,
        r.get(3)?,
        r.get(4)?,
    ))
}

fn entry_versions(
    r: &Row<'_>,
) -> rusqlite::Result<(String, Option<String>, FileVersion, Option<FileVersion>)> {
    let rel_path: String = r.get(7)?;
    let before_blob: Option<String> = r.get(8)?;
    let expected_before = FileVersion {
        sha256: r.get(9)?,
        size: r.get::<_, i64>(10)? as u64,
    };
    let after_sha: Option<String> = r.get(11)?;
    let after_size: Option<i64> = r.get(12)?;
    let after_version = after_sha.zip(after_size).map(|(sha256, size)| FileVersion {
        sha256,
        size: size as u64,
    });
    Ok((rel_path, before_blob, expected_before, after_version))
}

type EntryTail = (
    TextEncoding,
    bool,
    u32,
    ReplaceEntryStatus,
    Option<String>,
    i64,
    Option<i64>,
);

fn entry_tail(r: &Row<'_>) -> rusqlite::Result<EntryTail> {
    let encoding: TextEncoding = parse_enum(&r.get::<_, String>(13)?)?;
    let mixed_eol: bool = r.get(14)?;
    let replaced_count = r.get::<_, i64>(15)? as u32;
    let status: ReplaceEntryStatus = parse_enum(&r.get::<_, String>(16)?)?;
    Ok((
        encoding,
        mixed_eol,
        replaced_count,
        status,
        r.get(17)?,
        r.get(18)?,
        r.get(19)?,
    ))
}

fn summarize_operation(
    op: StoredReplaceOperation,
    entries: &[StoredReplaceEntry],
) -> ReplaceOperationSummary {
    let mut applied_files = 0u32;
    let mut restored_files = 0u32;
    let mut held_files = 0u32;
    let mut skipped_files = 0u32;
    let mut failed_files = 0u32;
    let mut unknown_files = 0u32;
    let mut undoable = false;
    for entry in entries {
        match entry.status {
            ReplaceEntryStatus::Applied => {
                applied_files += 1;
                if entry.before_blob.is_some() {
                    undoable = true;
                }
            }
            ReplaceEntryStatus::Held => {
                held_files += 1;
                if entry.before_blob.is_some() {
                    undoable = true;
                }
            }
            ReplaceEntryStatus::Restored => restored_files += 1,
            ReplaceEntryStatus::Skipped | ReplaceEntryStatus::NotStarted => skipped_files += 1,
            ReplaceEntryStatus::Failed => failed_files += 1,
            ReplaceEntryStatus::Unknown | ReplaceEntryStatus::Pending => unknown_files += 1,
            ReplaceEntryStatus::Cleared => {}
        }
    }
    let can_undo = op.cleared_at.is_none()
        && op.status != ReplaceOperationStatus::Cleared
        && op.status != ReplaceOperationStatus::Pending
        && undoable;
    ReplaceOperationSummary {
        id: op.id,
        project_id: op.project_id,
        query_text: op.query_text,
        replacement: op.replacement,
        status: op.status,
        created_at: op.created_at,
        ended_at: op.ended_at,
        cleared_at: op.cleared_at,
        applied_files,
        restored_files,
        held_files,
        skipped_files,
        failed_files,
        unknown_files,
        dirty_buffers: op.dirty_buffers,
        can_undo,
    }
}
