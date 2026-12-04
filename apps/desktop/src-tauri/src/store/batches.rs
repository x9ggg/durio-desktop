//! Change Batch 与写入前基线的记录（票 09、票 19 Q3／Q10、票 53）。
//!
//! - 两段式：先登记批次（`capturing`，此时已持有写入归属、尚未写入），捕获完成后在一个事务里写入代码检查点
//!   （条目、排除、缺口）并改为 `open`（基线完整）或 `blocked`（不完整）。进程在捕获中退出时批次停在
//!   `capturing`，不补造基线。
//! - 检查点的文件内容只按内容标识引用已落盘的 Blob（[`BlobRef`] 只能由 Blob 库产生）。
//! - 写入者收束时批次改为 `released`；先于基线落库收束的批次仍补记它已捕获的基线，但不再打开。

use durio_protocol::app::{
    BaselineView, ChangeBatchState, ChangeBatchView, ProtectionExclusion, ProtectionGap,
};
use rusqlite::{OptionalExtension, Transaction, params};

use super::CoreStore;
use super::runs::{enum_text, insert_blob, parse_enum};
use crate::baseline::{Capture, Entry, EntryKind};
use crate::shared::now_millis;
use crate::workspace_files::ObjectIdentity;

/// 从核心库读回的基线条目（62 审阅、63 恢复据此取内容与元数据）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaselineEntry {
    pub mode: u32,
    pub modified_ns: i64,
    pub object: BaselineObject,
    pub(crate) identity: Option<ObjectIdentity>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BaselineObject {
    /// 内容在 Blob 库，以 SHA-256 标识。
    File {
        blob_id: String,
        byte_len: i64,
    },
    Directory,
    Symlink {
        target: String,
    },
}

impl CoreStore {
    /// 检查点捕获时的 Git 位置；旧记录与非 Git 捕获返回 None。
    pub fn checkpoint_git_capture(
        &self,
        checkpoint_id: &str,
    ) -> rusqlite::Result<Option<durio_protocol::git::GitCapture>> {
        checkpoint_git_capture(&self.conn, checkpoint_id)
    }

    /// 第一段：为 Run 登记一个正在捕获基线的批次，返回批次身份。
    pub fn begin_change_batch(&mut self, run_id: &str) -> rusqlite::Result<String> {
        let id = uuid::Uuid::now_v7().to_string();
        self.conn.execute(
            "INSERT INTO change_batch (id, run_id, seq, workspace_id, state, opened_at)
             SELECT ?1, r.id,
                    (SELECT coalesce(max(seq), 0) + 1 FROM change_batch WHERE run_id = r.id),
                    r.workspace_id, 'capturing', ?3
             FROM run r WHERE r.id = ?2",
            params![id, run_id, now_millis()],
        )?;
        if self.conn.changes() == 0 {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        Ok(id)
    }

    /// 第二段：写入批次的基线（代码检查点），批次按基线是否完整改为 open／blocked。返回检查点身份。
    pub fn record_baseline(
        &mut self,
        batch_id: &str,
        root_path: &str,
        capture: &Capture,
    ) -> rusqlite::Result<String> {
        self.seal_baseline(batch_id, root_path, capture, None)
    }

    /// 新文件写入的基线与交出记录一同提交；任何一项失败都不能留下已打开的空批次。
    pub(crate) fn record_baseline_for_handoff(
        &mut self,
        batch_id: &str,
        root_path: &str,
        capture: &Capture,
        tool_call_id: &str,
    ) -> rusqlite::Result<()> {
        self.seal_baseline(batch_id, root_path, capture, Some(tool_call_id))
            .map(drop)
    }

    fn seal_baseline(
        &mut self,
        batch_id: &str,
        root_path: &str,
        capture: &Capture,
        handoff: Option<&str>,
    ) -> rusqlite::Result<String> {
        let tx = self.conn.transaction()?;
        let checkpoint_id = insert_checkpoint(&tx, batch_id, root_path, capture)?;
        settle_batch(&tx, batch_id, &checkpoint_id, capture.complete())?;
        if let Some(tool_call_id) = handoff
            && super::tools::mark_tool_handoff(&tx, tool_call_id, true)? != 1
        {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        tx.commit()?;
        Ok(checkpoint_id)
    }

    /// 只结束这一次还未封存基线的准备；已有写入批次及其结果不受影响。
    pub(crate) fn release_unsealed_capture(&mut self, batch_id: &str) -> rusqlite::Result<()> {
        self.release_matching(batch_id, "id = ?1 AND state = 'capturing'")
    }

    /// 写入者已收束：释放指定批次的写入归属（票 172 暂停按指定批次封存结算用）。
    #[allow(dead_code)]
    pub fn release_change_batch(&mut self, batch_id: &str) -> rusqlite::Result<()> {
        self.release_matching(batch_id, "id = ?1 AND state IN ('capturing', 'open')")
    }

    /// 写入者已收束：Run 仍在捕获或已打开的批次释放写入归属。
    pub fn release_change_batches(&mut self, run_id: &str) -> rusqlite::Result<()> {
        self.release_matching(run_id, "run_id = ?1 AND state IN ('capturing', 'open')")
    }

    fn release_matching(&mut self, id: &str, fixed_filter: &'static str) -> rusqlite::Result<()> {
        self.conn
            .execute(
                &format!(
                    "UPDATE change_batch SET state = 'released', ended_at = ?2 WHERE {fixed_filter}"
                ),
                params![id, now_millis()],
            )
            .map(drop)
    }

    /// 检查点中某一路径的记录；不在其中时为 None。
    pub fn baseline_entry(
        &self,
        checkpoint_id: &str,
        path: &str,
    ) -> rusqlite::Result<Option<BaselineEntry>> {
        self.conn
            .query_row(
                "SELECT kind, mode, modified_ns, content_blob, byte_len, link_target, object_identity
                 FROM checkpoint_entry WHERE checkpoint_id = ?1 AND path = ?2",
                params![checkpoint_id, path],
                entry_row,
            )
            .optional()
    }

    /// 测试用：检查点中的全部路径（按路径排序）。
    #[cfg(test)]
    pub fn baseline_paths(&self, checkpoint_id: &str) -> rusqlite::Result<Vec<String>> {
        self.conn
            .prepare("SELECT path FROM checkpoint_entry WHERE checkpoint_id = ?1 ORDER BY path")?
            .query_map([checkpoint_id], |r| r.get(0))?
            .collect()
    }
}

/// 检查点及其全部条目、排除与缺口。
pub(super) fn insert_checkpoint(
    tx: &Transaction<'_>,
    batch_id: &str,
    root_path: &str,
    capture: &Capture,
) -> rusqlite::Result<String> {
    let now = now_millis();
    let checkpoint_id = uuid::Uuid::now_v7().to_string();
    tx.execute(
        "INSERT INTO code_checkpoint (id, workspace_id, root_path, captured_at, git_capture)
         SELECT ?1, workspace_id, ?2, ?3, ?5 FROM change_batch WHERE id = ?4",
        params![
            checkpoint_id,
            root_path,
            now,
            batch_id,
            capture
                .git_capture
                .as_ref()
                .map(|git| serde_json::to_string(git).expect("Git 位置可序列化"))
        ],
    )?;
    for entry in &capture.entries {
        insert_entry(tx, &checkpoint_id, entry, now)?;
    }
    insert_scope(tx, &checkpoint_id, capture)?;
    Ok(checkpoint_id)
}

/// 批次引用它的基线；仍在捕获的批次按基线是否完整打开或阻止，已收束的批次保持收束。每个批次只有一个基线。
fn settle_batch(
    tx: &Transaction<'_>,
    batch_id: &str,
    checkpoint_id: &str,
    complete: bool,
) -> rusqlite::Result<()> {
    let state = if complete {
        ChangeBatchState::Open
    } else {
        ChangeBatchState::Blocked
    };
    let updated = tx.execute(
        "UPDATE change_batch SET baseline_id = ?2,
             ended_at = CASE WHEN state = 'capturing' AND ?3 = 'blocked' THEN ?4 ELSE ended_at END,
             state = CASE state WHEN 'capturing' THEN ?3 ELSE state END
         WHERE id = ?1 AND baseline_id IS NULL",
        params![batch_id, checkpoint_id, enum_text(&state), now_millis()],
    )?;
    if updated != 1 {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    }
    Ok(())
}

fn insert_entry(
    tx: &Transaction<'_>,
    checkpoint_id: &str,
    entry: &Entry,
    now: i64,
) -> rusqlite::Result<()> {
    let (kind, blob, target) = match &entry.kind {
        EntryKind::File(blob) => {
            insert_blob(tx, blob, now)?;
            ("file", Some(blob), None)
        }
        EntryKind::Directory => ("directory", None, None),
        EntryKind::Symlink(target) => ("symlink", None, Some(target)),
    };
    tx.execute(
        "INSERT INTO checkpoint_entry
             (checkpoint_id, path, kind, mode, modified_ns, content_blob, byte_len, link_target, object_identity)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            checkpoint_id,
            entry.path,
            kind,
            entry.mode,
            entry.modified_ns,
            blob.map(|b| b.id()),
            blob.map(|b| b.byte_len()),
            target,
            serde_json::to_string(&entry.identity).expect("文件对象身份可序列化")
        ],
    )?;
    Ok(())
}

/// 保护范围的两部分：按规则排除的路径与范围内没能保护的缺口。
fn insert_scope(
    tx: &Transaction<'_>,
    checkpoint_id: &str,
    capture: &Capture,
) -> rusqlite::Result<()> {
    for exclusion in &capture.exclusions {
        tx.execute(
            "INSERT INTO checkpoint_exclusion (checkpoint_id, path, rule) VALUES (?1, ?2, ?3)",
            params![checkpoint_id, exclusion.path, enum_text(&exclusion.rule)],
        )?;
    }
    for gap in &capture.gaps {
        let reason = serde_json::to_string(&gap.reason).expect("缺口原因可序列化");
        tx.execute(
            "INSERT INTO checkpoint_gap (checkpoint_id, path, reason) VALUES (?1, ?2, ?3)",
            params![checkpoint_id, gap.path, reason],
        )?;
    }
    Ok(())
}

pub(super) fn entry_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<BaselineEntry> {
    Ok(BaselineEntry {
        mode: r.get(1)?,
        modified_ns: r.get(2)?,
        object: entry_object(r)?,
        identity: r
            .get::<_, Option<String>>(6)?
            .as_deref()
            .map(parse_json)
            .transpose()?,
    })
}

fn entry_object(r: &rusqlite::Row<'_>) -> rusqlite::Result<BaselineObject> {
    let kind: String = r.get(0)?;
    Ok(match kind.as_str() {
        "file" => BaselineObject::File {
            blob_id: r.get(3)?,
            byte_len: r.get(4)?,
        },
        "symlink" => BaselineObject::Symlink { target: r.get(5)? },
        _ => BaselineObject::Directory,
    })
}

/// Run 的批次，按建立顺序，连同各自的基线。
pub(super) fn change_batches(
    conn: &rusqlite::Connection,
    run_id: &str,
) -> rusqlite::Result<Vec<ChangeBatchView>> {
    let rows: Vec<(ChangeBatchView, Option<String>)> = conn
        .prepare(
            "SELECT id, seq, workspace_id, state, opened_at, ended_at, baseline_id,
                    pinned_at IS NOT NULL, checkpoint_cleared_at
             FROM change_batch WHERE run_id = ?1 ORDER BY seq",
        )?
        .query_map([run_id], batch_row)?
        .collect::<rusqlite::Result<_>>()?;
    rows.into_iter()
        .map(|(mut batch, baseline)| {
            batch.baseline = baseline.map(|id| baseline_view(conn, &id)).transpose()?;
            Ok(batch)
        })
        .collect()
}

/// 批次一行与它的基线身份（基线另行读取）。
fn batch_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<(ChangeBatchView, Option<String>)> {
    let batch = ChangeBatchView {
        id: r.get(0)?,
        seq: r.get(1)?,
        workspace_id: r.get(2)?,
        state: parse_enum(&r.get::<_, String>(3)?)?,
        opened_at: r.get(4)?,
        ended_at: r.get(5)?,
        baseline: None,
        pinned: r.get(7)?,
        checkpoint_cleared_at: r.get(8)?,
    };
    Ok((batch, r.get(6)?))
}

fn baseline_view(
    conn: &rusqlite::Connection,
    checkpoint_id: &str,
) -> rusqlite::Result<BaselineView> {
    let (root_path, captured_at) = conn.query_row(
        "SELECT root_path, captured_at FROM code_checkpoint WHERE id = ?1",
        [checkpoint_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let [files, directories, symlinks, bytes] = conn.query_row(
        "SELECT count(*) FILTER (WHERE kind = 'file'), count(*) FILTER (WHERE kind = 'directory'),
                count(*) FILTER (WHERE kind = 'symlink'), coalesce(sum(byte_len), 0)
         FROM checkpoint_entry WHERE checkpoint_id = ?1",
        [checkpoint_id],
        counts_row,
    )?;
    Ok(BaselineView {
        checkpoint_id: checkpoint_id.to_owned(),
        root_path,
        captured_at,
        git_capture: checkpoint_git_capture(conn, checkpoint_id)?,
        files,
        directories,
        symlinks,
        bytes,
        exclusions: exclusions(conn, checkpoint_id)?,
        gaps: gaps(conn, checkpoint_id)?,
    })
}

fn checkpoint_git_capture(
    conn: &rusqlite::Connection,
    checkpoint_id: &str,
) -> rusqlite::Result<Option<durio_protocol::git::GitCapture>> {
    let json: Option<String> = conn.query_row(
        "SELECT git_capture FROM code_checkpoint WHERE id = ?1",
        [checkpoint_id],
        |row| row.get(0),
    )?;
    json.as_deref().map(parse_json).transpose()
}

fn counts_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<[i64; 4]> {
    Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?])
}

fn exclusions(
    conn: &rusqlite::Connection,
    checkpoint_id: &str,
) -> rusqlite::Result<Vec<ProtectionExclusion>> {
    conn.prepare(
        "SELECT path, rule FROM checkpoint_exclusion WHERE checkpoint_id = ?1 ORDER BY path",
    )?
    .query_map([checkpoint_id], |r| {
        Ok(ProtectionExclusion {
            path: r.get(0)?,
            rule: parse_enum(&r.get::<_, String>(1)?)?,
        })
    })?
    .collect()
}

pub(super) fn gaps(
    conn: &rusqlite::Connection,
    checkpoint_id: &str,
) -> rusqlite::Result<Vec<ProtectionGap>> {
    conn.prepare("SELECT path, reason FROM checkpoint_gap WHERE checkpoint_id = ?1 ORDER BY path")?
        .query_map([checkpoint_id], |r| {
            Ok(ProtectionGap {
                path: r.get(0)?,
                reason: parse_json(&r.get::<_, String>(1)?)?,
            })
        })?
        .collect()
}

/// 以 JSON 存在第 1 列的值（缺口原因、接受的版本）。
pub(super) fn parse_json<T: serde::de::DeserializeOwned>(text: &str) -> rusqlite::Result<T> {
    serde_json::from_str(text).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(1, rusqlite::types::Type::Text, Box::new(e))
    })
}

#[cfg(test)]
mod tests;
