//! Run 的暂停与控制请求（票 58、票 10）。
//!
//! - 暂停经幂等键受理：暂停、它的回执与这次请求的控制记录在同一事务里写入；每个 Run 同时至多一个未结束的暂停。
//! - 暂停到达可继续边界只记一次；之后由用户继续、Run 结束或宿主重启结束，结束方式分别记录，不改写。
//! - 每次暂停／继续请求及其结果另记一行（重复、迟到与未生效的也记下），按请求顺序回读。

use durio_protocol::app::{RunControlKind, RunControlOutcome, RunControlView, RunPause};

use rusqlite::{OptionalExtension, params};

use super::CoreStore;
use super::events::{CommandReceipt, insert_receipt};
use super::runs::{enum_text, parse_enum};
use crate::shared::now_millis;

/// 暂停的结束方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PauseEnd {
    /// 用户明确继续。
    Resumed,
    /// Run 已结束（正常结束、失败或中止）。
    RunEnded,
    /// 宿主重新启动：原执行已不在。
    HostRestarted,
    /// 用户停止了该 Run（票 59）：与停止请求同一事务写入。
    Stopped,
}

/// 一次暂停的归属、派发代次、写入归属结果与结束方式（尚未结束为 None）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PauseRecord {
    pub run_id: String,
    pub dispatch_epoch: u64,
    pub paused_at: Option<i64>,
    pub lease_released_at: Option<i64>,
    pub lease_hold_reason: Option<String>,
    pub end: Option<PauseEnd>,
}

impl CoreStore {
    /// 受理一次暂停（默认代次 1，供测试与兼容入口使用）。
    #[cfg(test)]
    pub fn begin_pause(
        &mut self,
        run_id: &str,
        receipt: &CommandReceipt<'_>,
    ) -> rusqlite::Result<String> {
        self.begin_pause_with_epoch(run_id, 1, receipt)
    }

    /// 受理一次暂停并记录冻结的 `dispatch_epoch`（票 172）：暂停、它的回执与这次请求的控制记录（已生效）在同一事务里写入。
    /// 该 Run 已有未结束的暂停、或幂等键已被占用时失败，什么都不写入。
    pub fn begin_pause_with_epoch(
        &mut self,
        run_id: &str,
        dispatch_epoch: u64,
        receipt: &CommandReceipt<'_>,
    ) -> rusqlite::Result<String> {
        let id = uuid::Uuid::now_v7().to_string();
        let epoch = i64::try_from(dispatch_epoch).unwrap_or(i64::MAX);
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO run_pause (id, run_id, requested_at, dispatch_epoch) VALUES (?1, ?2, ?3, ?4)",
            params![id, run_id, now_millis(), epoch],
        )?;
        if !insert_receipt(&tx, receipt, &id)? {
            return Err(rusqlite::Error::StatementChangedRows(0));
        }
        insert_control(
            &tx,
            run_id,
            RunControlKind::Pause,
            Some(&id),
            &RunControlOutcome::Applied,
        )?;
        tx.commit()?;
        Ok(id)
    }

    /// 该 Run 尚未结束的暂停。
    pub fn open_pause(&self, run_id: &str) -> rusqlite::Result<Option<String>> {
        self.conn
            .query_row(
                "SELECT id FROM run_pause WHERE run_id = ?1 AND ended_at IS NULL",
                [run_id],
                |r| r.get(0),
            )
            .optional()
    }

    /// 暂停的归属、派发代次、写入归属结果与结束方式；没有这次暂停时为 None。
    pub fn pause_record(&self, pause_id: &str) -> rusqlite::Result<Option<PauseRecord>> {
        type PauseRow = (
            String,
            i64,
            Option<i64>,
            Option<i64>,
            Option<String>,
            Option<String>,
        );
        let row: Option<PauseRow> = self
            .conn
                .query_row(
                    "SELECT run_id, dispatch_epoch, paused_at, lease_released_at, lease_hold_reason, end_kind
                     FROM run_pause WHERE id = ?1",
                    [pause_id],
                    |r| {
                        Ok((
                            r.get(0)?,
                            r.get(1)?,
                            r.get(2)?,
                            r.get(3)?,
                            r.get(4)?,
                            r.get(5)?,
                        ))
                    },
                )
                .optional()?;
        row.map(
            |(run_id, epoch, paused_at, lease_released_at, lease_hold_reason, end)| {
                Ok(PauseRecord {
                    run_id,
                    dispatch_epoch: u64::try_from(epoch.max(1)).unwrap_or(1),
                    paused_at,
                    lease_released_at,
                    lease_hold_reason,
                    end: end.as_deref().map(parse_enum).transpose()?,
                })
            },
        )
        .transpose()
    }

    /// 暂停到达可继续边界（不附带写入归属释放或保留说明，供测试使用）。
    #[cfg(test)]
    pub fn mark_paused(&mut self, pause_id: &str) -> rusqlite::Result<()> {
        self.mark_paused_with_lease(pause_id, None, None)
    }

    /// 暂停到达可继续边界并记录写入归属释放时刻或保留原因（票 172）：只记第一次，已结束的暂停不再改写。
    pub fn mark_paused_with_lease(
        &mut self,
        pause_id: &str,
        lease_released_at: Option<i64>,
        lease_hold_reason: Option<&str>,
    ) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE run_pause
             SET paused_at = ?2, lease_released_at = ?3, lease_hold_reason = ?4
             WHERE id = ?1 AND paused_at IS NULL AND ended_at IS NULL",
            params![pause_id, now_millis(), lease_released_at, lease_hold_reason],
        )?;
        Ok(())
    }

    /// 已到达暂停边界但此前因未封存写入准备暂未释锁的暂停，在准备步骤回滚释锁后补记释放时刻（票 172）。
    pub fn update_paused_lease_released(
        &mut self,
        pause_id: &str,
        lease_released_at: i64,
    ) -> rusqlite::Result<bool> {
        let updated = self.conn.execute(
            "UPDATE run_pause
             SET lease_released_at = ?2, lease_hold_reason = NULL
             WHERE id = ?1 AND paused_at IS NOT NULL AND ended_at IS NULL",
            params![pause_id, lease_released_at],
        )?;
        Ok(updated > 0)
    }

    /// 用户继续：结束暂停并记下这次继续（已生效），同一事务。暂停已结束时什么都不写入，返回 false。
    pub fn resume_pause(&mut self, pause_id: &str) -> rusqlite::Result<bool> {
        let tx = self.conn.transaction()?;
        let run_id: Option<String> = tx
            .query_row(
                "UPDATE run_pause SET ended_at = ?2, end_kind = 'resumed'
                 WHERE id = ?1 AND ended_at IS NULL RETURNING run_id",
                params![pause_id, now_millis()],
                |r| r.get(0),
            )
            .optional()?;
        let Some(run_id) = run_id else {
            return Ok(false);
        };
        let applied = RunControlOutcome::Applied;
        insert_control(
            &tx,
            &run_id,
            RunControlKind::Resume,
            Some(pause_id),
            &applied,
        )?;
        tx.commit()?;
        Ok(true)
    }

    /// Run 结束：它尚未结束的暂停随之结束。
    pub fn end_open_pause(&mut self, run_id: &str) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE run_pause SET ended_at = ?2, end_kind = ?3 WHERE run_id = ?1 AND ended_at IS NULL",
            params![run_id, now_millis(), enum_text(&PauseEnd::RunEnded)],
        )?;
        Ok(())
    }

    /// 测试接缝：该 Run 各次暂停的结束方式（原文），按受理顺序；未结束为 None。
    #[cfg(test)]
    pub fn pause_ends_for_test(&self, run_id: &str) -> Vec<Option<String>> {
        self.conn
            .prepare(
                "SELECT end_kind FROM run_pause WHERE run_id = ?1 ORDER BY requested_at, rowid",
            )
            .unwrap()
            .query_map([run_id], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    /// 宿主启动时：上次运行留下的未结束暂停一律结束（原执行已不在，不能从这里继续）。
    pub fn end_pauses_left_by_last_run(&mut self) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE run_pause SET ended_at = ?1, end_kind = ?2 WHERE ended_at IS NULL",
            params![now_millis(), enum_text(&PauseEnd::HostRestarted)],
        )?;
        Ok(())
    }

    /// 记下一次控制请求及其结果（重复、迟到与未生效的请求）。
    pub fn record_control(
        &mut self,
        run_id: &str,
        kind: RunControlKind,
        pause_id: Option<&str>,
        outcome: &RunControlOutcome,
    ) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        insert_control(&tx, run_id, kind, pause_id, outcome)?;
        tx.commit()
    }
}

fn insert_control(
    tx: &rusqlite::Transaction<'_>,
    run_id: &str,
    kind: RunControlKind,
    pause_id: Option<&str>,
    outcome: &RunControlOutcome,
) -> rusqlite::Result<()> {
    let outcome = serde_json::to_string(outcome).expect("控制结果可序列化");
    tx.execute(
        "INSERT INTO run_control (run_id, kind, pause_id, requested_at, outcome)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![run_id, enum_text(&kind), pause_id, now_millis(), outcome],
    )?;
    Ok(())
}

/// Run 摘要里从第 `at` 列起的未结束暂停（身份、受理时间、到达边界的时间），
/// 以及第 `lease_at` 列起的写入归属释放时刻与保留原因（票 172）；没有时为 None。
pub(super) fn pause_columns(
    r: &rusqlite::Row<'_>,
    at: usize,
    lease_at: usize,
) -> rusqlite::Result<Option<Box<RunPause>>> {
    let Some(pause_id) = r.get::<_, Option<String>>(at)? else {
        return Ok(None);
    };
    let requested_at = r.get(at + 1)?;
    let paused_at: Option<i64> = r.get(at + 2)?;
    let lease_released_at: Option<i64> = r.get(lease_at)?;
    let lease_hold_reason: Option<String> = r.get(lease_at + 1)?;
    Ok(Some(Box::new(match paused_at {
        None => RunPause::Pausing {
            pause_id,
            requested_at,
        },
        Some(paused_at) => RunPause::Paused {
            pause_id,
            requested_at,
            paused_at,
            lease_released_at,
            lease_hold_reason,
            resuming: false,
        },
    })))
}

/// 该 Run 的控制请求，按请求顺序。
pub(super) fn run_controls(
    conn: &rusqlite::Connection,
    run_id: &str,
) -> rusqlite::Result<Vec<RunControlView>> {
    conn.prepare(
        "SELECT kind, pause_id, requested_at, outcome FROM run_control WHERE run_id = ?1 ORDER BY id",
    )?
    .query_map([run_id], |r| {
        let outcome: String = r.get(3)?;
        Ok(RunControlView {
            kind: parse_enum(&r.get::<_, String>(0)?)?,
            pause_id: r.get(1)?,
            requested_at: r.get(2)?,
            outcome: serde_json::from_str(&outcome).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(3, rusqlite::types::Type::Text, Box::new(e))
            })?,
        })
    })?
    .collect()
}

#[cfg(test)]
mod tests;
