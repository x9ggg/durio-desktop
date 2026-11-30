//! 拒绝改动＝恢复的记录（票 09「恢复、冲突与跨批次行为」、票 63）。
//!
//! - 两段式：先在一个事务里记下恢复与每一项的目标版本、恢复前此刻的对象，再逐项记下实际结局，最后记下结束。
//!   进程中断时没有结局的项保持未记下（效果未知），不补造。
//! - 恢复只追加，不删改批次、检查点或改动接受；整体状态按各项结局读出时得出。
//! - 恢复写入的版本供审阅标示来源（「已恢复」）与判断旧接受、Provider 上下文是否仍适用。

use durio_protocol::app::{
    AcceptScope, ChangeKind, ConflictChoice, DiskObject, ObjectVersion, RestoreItem,
    RestoreItemOutcome, RestoreRecord, RestoreState,
};
use rusqlite::{OptionalExtension, params};

use super::CoreStore;
use super::batches::parse_json;
use super::runs::{enum_text, parse_enum};
use crate::shared::now_millis;

/// 开始恢复时登记的一项。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewRestoreItem {
    pub path: String,
    pub change: ChangeKind,
    pub target: ObjectVersion,
    pub before: DiskObject,
}

/// 一次已恢复的写入：恢复把 `version` 写到了某个路径上，记下结局的时间。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoredWrite {
    pub version: ObjectVersion,
    pub ended_at: i64,
}

/// 「恢复中」：恢复开始后既没有记下结束，也没有了结（评审修复 D-1）。`alias` 是 `checkpoint_restore` 的别名。
/// 检查点清理、彻底清除与固定都以它为准。
pub(super) fn restoring(alias: &str) -> String {
    format!("{alias}.ended_at IS NULL AND {alias}.settled_at IS NULL")
}

/// 了结中断的恢复：`restore_id` 为 None 时是全部（启动核对时，上次的宿主已终止）。可以重复执行。
pub(super) fn settle_restores(
    conn: &rusqlite::Connection,
    restore_id: Option<&str>,
    now: i64,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE checkpoint_restore SET settled_at = ?2
         WHERE ended_at IS NULL AND settled_at IS NULL AND (?1 IS NULL OR id = ?1)",
        params![restore_id, now],
    )?;
    Ok(())
}

fn json<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).expect("恢复记录可序列化")
}

impl CoreStore {
    /// 批次所在的 Workspace；批次不存在时为 None。
    pub fn batch_workspace(&self, batch_id: &str) -> rusqlite::Result<Option<String>> {
        self.one_text(
            "SELECT workspace_id FROM change_batch WHERE id = ?1",
            batch_id,
        )
    }

    /// Workspace 中进程收束尚未确认的命令所属的一个 Run（票 59：它仍持有写入归属）。
    pub fn unsettled_run(&self, workspace_id: &str) -> rusqlite::Result<Option<String>> {
        self.one_text(
            "SELECT r.id FROM tool_call c JOIN run r ON r.id = c.run_id
             WHERE r.workspace_id = ?1 AND json_extract(c.collection, '$.state') = 'pending'
               AND NOT EXISTS (SELECT 1 FROM recovery_process_release p WHERE p.kind = 'toolCall' AND p.holder_id = c.id)
             ORDER BY r.accepted_at LIMIT 1",
            workspace_id,
        )
    }

    /// 按一个参数查一个文本值；没有行时为 None。
    fn one_text(&self, sql: &str, key: &str) -> rusqlite::Result<Option<String>> {
        self.conn.query_row(sql, [key], |r| r.get(0)).optional()
    }

    /// 第一段：在一个事务里登记恢复与全部项，返回恢复身份。批次的检查点此刻已按保留规则清理时什么都不登记，返回
    /// None（评审修复 P-14：预检与等编辑器答复都在登记之前，期间清理可能先提交）；登记之后清理会看到这次恢复。
    pub fn begin_restore(
        &mut self,
        batch_id: &str,
        (scope, on_conflict): (AcceptScope, ConflictChoice),
        basis_checkpoint: &str,
        items: &[NewRestoreItem],
    ) -> rusqlite::Result<Option<String>> {
        let id = uuid::Uuid::now_v7().to_string();
        let tx = self.conn.transaction()?;
        let cleared: bool = tx.query_row(
            "SELECT checkpoint_cleared_at IS NOT NULL FROM change_batch WHERE id = ?1",
            [batch_id],
            |r| r.get(0),
        )?;
        if cleared {
            return Ok(None);
        }
        tx.execute(
            "INSERT INTO checkpoint_restore
                 (id, batch_id, scope, on_conflict, basis_checkpoint, requested_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                id,
                batch_id,
                enum_text(&scope),
                enum_text(&on_conflict),
                basis_checkpoint,
                now_millis()
            ],
        )?;
        for (seq, item) in items.iter().enumerate() {
            tx.execute(
                "INSERT INTO restore_item (restore_id, seq, path, change, target, before)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    id,
                    seq as i64,
                    item.path,
                    json(&item.change),
                    json(&item.target),
                    json(&item.before)
                ],
            )?;
        }
        tx.commit()?;
        Ok(Some(id))
    }

    /// 这次执行没能走完一次恢复（记不下结局或结束）：当场了结（评审修复 D-1）。
    pub fn settle_restore(&mut self, restore_id: &str) -> rusqlite::Result<()> {
        settle_restores(&self.conn, Some(restore_id), now_millis())
    }

    /// 第二段：记下一项（按登记顺序的序号）的实际结局。
    pub fn end_restore_item(
        &mut self,
        restore_id: &str,
        seq: usize,
        outcome: &RestoreItemOutcome,
    ) -> rusqlite::Result<()> {
        let updated = self.conn.execute(
            "UPDATE restore_item SET outcome = ?3, ended_at = ?4
             WHERE restore_id = ?1 AND seq = ?2 AND outcome IS NULL",
            params![restore_id, seq as i64, json(outcome), now_millis()],
        )?;
        if updated != 1 {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        Ok(())
    }

    /// 恢复结束（各项结局都已记下）。
    pub fn end_restore(&mut self, restore_id: &str) -> rusqlite::Result<()> {
        self.conn
            .execute(
                "UPDATE checkpoint_restore SET ended_at = ?2 WHERE id = ?1 AND ended_at IS NULL",
                params![restore_id, now_millis()],
            )
            .map(drop)
    }

    /// 批次的全部恢复，按请求先后。
    pub fn restores(&self, batch_id: &str) -> rusqlite::Result<Vec<RestoreRecord>> {
        let heads: Vec<RestoreRecord> = self
            .conn
            .prepare(
                "SELECT id, batch_id, scope, on_conflict, basis_checkpoint, requested_at, ended_at, settled_at
                 FROM checkpoint_restore WHERE batch_id = ?1 ORDER BY requested_at, rowid",
            )?
            .query_map([batch_id], restore_head)?
            .collect::<rusqlite::Result<_>>()?;
        heads
            .into_iter()
            .map(|mut record| {
                record.items = self.restore_items(&record.id)?;
                record.state = state_of(&record);
                Ok(record)
            })
            .collect()
    }

    fn restore_items(&self, restore_id: &str) -> rusqlite::Result<Vec<RestoreItem>> {
        self.conn
            .prepare(
                "SELECT path, change, target, before, outcome FROM restore_item
                 WHERE restore_id = ?1 ORDER BY seq",
            )?
            .query_map([restore_id], restore_item)?
            .collect()
    }

    /// 批次所在 Workspace 中恢复实际写到 `path`（相对根目录）上的版本，按记下结局的先后。重命名的恢复把原路径
    /// 写成基线版本、把新路径变为不存在。
    pub fn restored_writes(
        &self,
        batch_id: &str,
        path: &str,
    ) -> rusqlite::Result<Vec<RestoredWrite>> {
        self.conn
            .prepare(
                "SELECT i.path, i.change, i.target, i.ended_at FROM restore_item i
                 JOIN checkpoint_restore x ON x.id = i.restore_id
                 JOIN change_batch b ON b.id = x.batch_id
                 WHERE b.workspace_id = (SELECT workspace_id FROM change_batch WHERE id = ?1)
                   AND json_extract(i.outcome, '$.outcome') = 'restored'
                   AND (i.path = ?2 OR json_extract(i.change, '$.from') = ?2)
                 ORDER BY i.ended_at, i.rowid",
            )?
            .query_map(params![batch_id, path], |r| restored_write(r, path))?
            .collect()
    }

    /// 某个 Task 最近一次 Turn 受理之后，该 Task 涉及的各 Workspace 中由恢复写入的路径与改动（按记下结局的先后）。
    pub fn restored_since_task(
        &self,
        task_id: &str,
    ) -> rusqlite::Result<Vec<(String, ChangeKind)>> {
        self.conn
            .prepare(
                "SELECT i.path, i.change FROM restore_item i
                 JOIN checkpoint_restore x ON x.id = i.restore_id
                 JOIN change_batch b ON b.id = x.batch_id
                 WHERE json_extract(i.outcome, '$.outcome') = 'restored'
                   AND b.workspace_id IN (SELECT DISTINCT workspace_id FROM run WHERE task_id = ?1)
                   AND i.ended_at >= (SELECT max(accepted_at) FROM run WHERE task_id = ?1)
                 ORDER BY i.ended_at, i.rowid",
            )?
            .query_map([task_id], |r| {
                Ok((r.get(0)?, parse_json(&r.get::<_, String>(1)?)?))
            })?
            .collect()
    }
}

/// 恢复一行（各项与整体状态另行读出）。
fn restore_head(r: &rusqlite::Row<'_>) -> rusqlite::Result<RestoreRecord> {
    Ok(RestoreRecord {
        id: r.get(0)?,
        batch_id: r.get(1)?,
        scope: enum_col(r, 2)?,
        on_conflict: enum_col(r, 3)?,
        basis_checkpoint: r.get(4)?,
        requested_at: r.get(5)?,
        ended_at: r.get(6)?,
        settled_at: r.get(7)?,
        state: RestoreState::Interrupted,
        items: Vec::new(),
    })
}

fn restore_item(r: &rusqlite::Row<'_>) -> rusqlite::Result<RestoreItem> {
    let outcome: Option<String> = r.get(4)?;
    Ok(RestoreItem {
        path: r.get(0)?,
        change: json_col(r, 1)?,
        target: json_col(r, 2)?,
        before: json_col(r, 3)?,
        outcome: outcome.map(|text| parse_json(&text)).transpose()?,
    })
}

/// 第 `i` 列以 JSON 存的值。
fn json_col<T: serde::de::DeserializeOwned>(
    r: &rusqlite::Row<'_>,
    i: usize,
) -> rusqlite::Result<T> {
    parse_json(&r.get::<_, String>(i)?)
}

/// 第 `i` 列以文本存的单元枚举。
fn enum_col<T: serde::de::DeserializeOwned>(
    r: &rusqlite::Row<'_>,
    i: usize,
) -> rusqlite::Result<T> {
    parse_enum(&r.get::<_, String>(i)?)
}

/// 一次恢复写到 `path` 上的版本：重命名的恢复把新路径变为不存在，其余（含原路径）是目标版本。
fn restored_write(r: &rusqlite::Row<'_>, path: &str) -> rusqlite::Result<RestoredWrite> {
    let at: String = r.get(0)?;
    let change: ChangeKind = json_col(r, 1)?;
    let moved_away = at == path && matches!(change, ChangeKind::Renamed { .. });
    let version = match moved_away {
        true => ObjectVersion::Absent,
        false => json_col(r, 2)?,
    };
    Ok(RestoredWrite {
        version,
        ended_at: r.get(3)?,
    })
}

/// 整体状态：没有记下结束是中断；否则按各项结局，部分恢复不算整批成功。保留的范围外改动不在恢复之列，不计入。
fn state_of(record: &RestoreRecord) -> RestoreState {
    let restored =
        |i: &&RestoreItem| matches!(i.outcome, Some(RestoreItemOutcome::Restored { .. }));
    let conflict =
        |i: &&RestoreItem| matches!(i.outcome, Some(RestoreItemOutcome::Conflict { .. }));
    let items: Vec<&RestoreItem> = record
        .items
        .iter()
        .filter(|i| i.outcome != Some(RestoreItemOutcome::OutsideAgentReach))
        .collect();
    if record.ended_at.is_none() {
        RestoreState::Interrupted
    } else if items.iter().all(restored) {
        RestoreState::Restored
    } else if items.iter().any(restored) {
        RestoreState::Partial
    } else if record.on_conflict == ConflictChoice::HoldBatch && items.iter().any(conflict) {
        RestoreState::Held
    } else {
        RestoreState::NothingRestored
    }
}
