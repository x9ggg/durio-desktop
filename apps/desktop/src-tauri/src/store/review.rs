//! Change Batch 的结果与改动接受的记录（票 09、票 62）。
//!
//! - 批次结果：写入者收束后捕获的代码检查点，与基线同一保护范围；每个批次至多一个。
//! - 改动接受：对所展示对象及版本的审阅决定，只追加。重命名同时记下原路径的观察，读取方核对两侧。
//! - 用户保存：票 51 的保存记录（意图与实际结果分开），这里只读实际写入了内容的那些。

use durio_protocol::app::{
    AcceptChanges, Acceptance, ChangeBatchState, ObjectVersion, ProtectionGap, ShownRenameSource,
};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::batches::{BaselineEntry, entry_row, gaps, insert_checkpoint, parse_json};
use super::runs::{enum_text, parse_enum};
use super::{CoreStore, checkpoint_root};
use crate::baseline::Capture;
use crate::shared::now_millis;
use crate::workspace_files::RegisteredRoot;

/// 一个可审阅的批次（基线完整、已开始写入）的记录，连同它的结果（若已记下）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewBatch {
    pub id: String,
    pub run_id: String,
    pub seq: i64,
    pub state: ChangeBatchState,
    pub opened_at: i64,
    pub baseline_id: String,
    pub(crate) root: RegisteredRoot,
    /// 结果检查点的身份与捕获时间。
    pub result: Option<(String, i64)>,
}

/// 一次实际写入了内容的用户保存：写入的内容摘要与记下结果的时间。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenSave {
    pub sha256: String,
    pub ended_at: i64,
}

pub(crate) struct RecordedAcceptance {
    pub(crate) path: String,
    pub(crate) acceptance: Acceptance,
    pub(crate) object_identity: Option<String>,
    pub(crate) rename_source: Option<ShownRenameSource>,
}

/// 原有版本 JSON 的 `kind` 与版本值保持不变。旧记录可能缺对象身份或重命名源。
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AcceptedVersion {
    #[serde(flatten)]
    version: ObjectVersion,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    object_identity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rename_source: Option<ShownRenameSource>,
}

/// 可审阅：基线完整（批次曾 open），写入者持有或已释放归属。不完整的基线批次从未写入。
const REVIEW_BATCH: &str = "
    SELECT b.id, b.run_id, b.seq, b.state, b.opened_at, b.baseline_id, base.root_path,
           res.checkpoint_id, cp.captured_at, w.root_volume, w.root_object
    FROM change_batch b
    JOIN code_checkpoint base ON base.id = b.baseline_id
    LEFT JOIN workspace w ON w.id = b.workspace_id AND w.root_path = base.root_path
    LEFT JOIN change_batch_result res ON res.batch_id = b.id
    LEFT JOIN code_checkpoint cp ON cp.id = res.checkpoint_id
    WHERE b.state IN ('open', 'released')
      AND NOT EXISTS (SELECT 1 FROM checkpoint_gap g WHERE g.checkpoint_id = b.baseline_id)";

impl CoreStore {
    /// 记下批次的结果（一个检查点）。批次已有结果、或不是可审阅的批次时什么都不写，返回 Err。
    pub fn record_batch_result(
        &mut self,
        batch_id: &str,
        root_path: &str,
        capture: &Capture,
    ) -> rusqlite::Result<String> {
        let tx = self.conn.transaction()?;
        let checkpoint_id = insert_result(&tx, batch_id, root_path, capture)?;
        tx.commit()?;
        Ok(checkpoint_id)
    }

    /// Workspace 的可审阅批次，最近建立的在前。
    pub fn review_batches(&self, workspace_id: &str) -> rusqlite::Result<Vec<ReviewBatch>> {
        self.rows(
            &format!(
                "{REVIEW_BATCH} AND b.workspace_id = ?1 ORDER BY b.opened_at DESC, b.rowid DESC"
            ),
            workspace_id,
            review_batch,
        )
    }

    /// 一个可审阅批次；不存在或不可审阅时为 None。
    pub fn review_batch(&self, batch_id: &str) -> rusqlite::Result<Option<ReviewBatch>> {
        self.conn
            .query_row(
                &format!("{REVIEW_BATCH} AND b.id = ?1"),
                [batch_id],
                review_batch,
            )
            .optional()
    }

    /// 检查点的全部对象（按路径）。
    pub fn checkpoint_objects(
        &self,
        checkpoint_id: &str,
    ) -> rusqlite::Result<Vec<(String, BaselineEntry)>> {
        self.conn
            .prepare(
                "SELECT kind, mode, modified_ns, content_blob, byte_len, link_target, object_identity, path
                 FROM checkpoint_entry WHERE checkpoint_id = ?1 ORDER BY path",
            )?
            .query_map([checkpoint_id], |r| Ok((r.get(7)?, entry_row(r)?)))?
            .collect()
    }

    /// 检查点中没能保护的路径。
    pub fn checkpoint_gaps(&self, checkpoint_id: &str) -> rusqlite::Result<Vec<ProtectionGap>> {
        gaps(&self.conn, checkpoint_id)
    }

    /// 写入了内容的用户保存（`path` 是保存时的绝对路径），按记下结果的时间先后。
    pub fn written_saves(&self, path: &str) -> rusqlite::Result<Vec<WrittenSave>> {
        self.conn
            .prepare(
                "SELECT written_sha256, ended_at FROM file_save
                 WHERE path = ?1 AND written_sha256 IS NOT NULL ORDER BY ended_at, id",
            )?
            .query_map([path], |r| {
                Ok(WrittenSave {
                    sha256: r.get(0)?,
                    ended_at: r.get(1)?,
                })
            })?
            .collect()
    }

    /// 在一个事务里记下已核对的对象与版本，返回接受时间。
    pub(crate) fn record_acceptance(&mut self, request: &AcceptChanges) -> rusqlite::Result<i64> {
        let now = now_millis();
        let tx = self.conn.transaction()?;
        for file in &request.files {
            let version = serde_json::to_string(&AcceptedVersion {
                version: file.version.clone(),
                object_identity: file.object_identity.clone(),
                rename_source: file.rename_source.clone(),
            })
            .expect("版本与对象身份可序列化");
            tx.execute(
                "INSERT INTO change_acceptance (batch_id, path, version, scope, accepted_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    request.batch_id,
                    file.path,
                    version,
                    enum_text(&request.scope),
                    now
                ],
            )?;
        }
        tx.commit()?;
        Ok(now)
    }

    /// 批次的全部接受，按记录先后。
    pub(crate) fn acceptances(&self, batch_id: &str) -> rusqlite::Result<Vec<RecordedAcceptance>> {
        self.conn
            .prepare(
                "SELECT path, version, scope, accepted_at FROM change_acceptance
                 WHERE batch_id = ?1 ORDER BY id",
            )?
            .query_map([batch_id], |r| {
                let version: AcceptedVersion = parse_json(&r.get::<_, String>(1)?)?;
                Ok(RecordedAcceptance {
                    path: r.get(0)?,
                    acceptance: Acceptance {
                        version: version.version,
                        scope: parse_enum(&r.get::<_, String>(2)?)?,
                        accepted_at: r.get(3)?,
                    },
                    object_identity: version.object_identity,
                    rename_source: version.rename_source,
                })
            })?
            .collect()
    }
}

/// 调用方负责事务提交：正常批次结算与用户裁定解除共用同一结果记录。
pub(super) fn insert_result(
    tx: &rusqlite::Transaction<'_>,
    batch_id: &str,
    root_path: &str,
    capture: &Capture,
) -> rusqlite::Result<String> {
    let checkpoint_id = insert_checkpoint(tx, batch_id, root_path, capture)?;
    let changed = tx.execute(
        "INSERT INTO change_batch_result (batch_id, checkpoint_id)
         SELECT id, ?2 FROM change_batch WHERE id = ?1 AND baseline_id IS NOT NULL",
        params![batch_id, checkpoint_id],
    )?;
    if changed != 1 {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    }
    Ok(checkpoint_id)
}

fn review_batch(r: &rusqlite::Row<'_>) -> rusqlite::Result<ReviewBatch> {
    let (id, run_id, seq, state) = batch_identity(r)?;
    Ok(ReviewBatch {
        id,
        run_id,
        seq,
        state,
        opened_at: r.get(4)?,
        baseline_id: r.get(5)?,
        root: checkpoint_root(r, 6, 9)?,
        result: batch_result(r)?,
    })
}

fn batch_identity(
    r: &rusqlite::Row<'_>,
) -> rusqlite::Result<(String, String, i64, ChangeBatchState)> {
    Ok((
        r.get(0)?,
        r.get(1)?,
        r.get(2)?,
        parse_enum(&r.get::<_, String>(3)?)?,
    ))
}

/// 结果检查点的身份与捕获时间；还没有结果时为 None。
fn batch_result(r: &rusqlite::Row<'_>) -> rusqlite::Result<Option<(String, i64)>> {
    match r.get::<_, Option<String>>(7)? {
        Some(checkpoint) => Ok(Some((checkpoint, r.get(8)?))),
        None => Ok(None),
    }
}
