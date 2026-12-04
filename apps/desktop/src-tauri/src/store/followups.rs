//! 同 Run 在途追加 Turn（`run_followup`，票 173）。
//!
//! - 每次追加均在核心库中登记为独立 `Turn`（连同 `prompt_blob`、`turn_context` 附件/规则快照、`buffer_decision` 绑定与 `command_receipt`），
//!   并通过 `run_followup(run_id, turn_id, seq_in_run)` 关联到在途 Run。
//! - 显式跟踪状态演进：`queued → accepted_waiting_boundary → adopted | unconsumed | cancelled | unsupported`。
//! - 遵循单源内容清理：`run.content_cleared_at IS NOT NULL` 时视图层输入展示为清空（前端按 `CLEARED` 渲染）。

use durio_protocol::app::{FollowUpState, RunFollowUpView};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use super::CoreStore;
use super::events::{CommandReceipt, insert_receipt};
use super::runs::{AcceptError, insert_blob};
use super::turns::{self, TurnInput};
use crate::blob_store::BlobRef;
use crate::shared::now_millis;

/// 追加提交的写入载荷。
pub struct NewFollowUp<'a> {
    pub followup_id: &'a str,
    pub run_id: &'a str,
    pub input: &'a str,
}

/// 写入新追加时的拒绝原因。
#[derive(Debug, PartialEq, Eq)]
pub enum FollowUpStoreError {
    /// 目标 Run 不存在。
    UnknownRun,
    /// 目标 Run 已到达终态，不再接受在途追加。
    RunEnded,
    /// 幂等键已被占用。
    KeyTaken,
    /// 发送前未保存门控决定无效或已使用。
    GateDecision,
    Store(String),
}

impl From<AcceptError> for FollowUpStoreError {
    fn from(err: AcceptError) -> Self {
        match err {
            AcceptError::KeyTaken => Self::KeyTaken,
            AcceptError::GateDecision => Self::GateDecision,
            other => Self::Store(format!("{other:?}")),
        }
    }
}

impl CoreStore {
    /// 在单个事务内为进行中的 Run 登记一条独立追加 `Turn`、`turn_context`、`run_followup` 与 `command_receipt`，
    /// 并同步写入 FTS5 `turnInput`。
    pub fn record_followup_once(
        &mut self,
        new: NewFollowUp<'_>,
        turn: &TurnInput<'_>,
        receipt: &CommandReceipt<'_>,
    ) -> Result<RunFollowUpView, FollowUpStoreError> {
        let tx = self
            .conn
            .transaction()
            .map_err(|e| FollowUpStoreError::Store(e.to_string()))?;
        let view = insert_followup_in(&tx, &new, turn, receipt)?;
        tx.commit()
            .map_err(|e| FollowUpStoreError::Store(e.to_string()))?;
        Ok(view)
    }

    /// 读取一条追加记录视图。
    pub fn followup_view(&self, followup_id: &str) -> rusqlite::Result<Option<RunFollowUpView>> {
        followup_view_on(&self.conn, followup_id)
    }

    /// Gateway 确认已接受该追加并排入串行队列（`queued → accepted_waiting_boundary`）。
    pub fn mark_followup_waiting_boundary(&mut self, followup_id: &str) -> rusqlite::Result<bool> {
        let changed = self.conn.execute(
            "UPDATE run_followup SET state = 'accepted_waiting_boundary', updated_at = ?2
             WHERE id = ?1 AND state = 'queued'",
            params![followup_id, now_millis()],
        )?;
        Ok(changed == 1)
    }

    /// Gateway 确认该追加已在安全边界进入模型上下文（`queued|accepted_waiting_boundary → adopted`），
    /// 并记录触发事件序号 `adopted_at_event_seq`。幂等：已 `adopted` 时不报错且不覆盖。
    pub fn mark_followup_adopted(
        &mut self,
        followup_id: &str,
        event_seq: u64,
    ) -> rusqlite::Result<bool> {
        let seq = i64::try_from(event_seq.max(1)).unwrap_or(i64::MAX);
        let changed = self.conn.execute(
            "UPDATE run_followup
             SET state = 'adopted', adopted_at_event_seq = ?2, reason = NULL, updated_at = ?3
             WHERE id = ?1 AND state IN ('queued', 'accepted_waiting_boundary')",
            params![followup_id, seq, now_millis()],
        )?;
        Ok(changed == 1)
    }

    /// 标记未消费的追加（Run 结束、中止或失败前未能进入模型上下文）。
    pub fn mark_followup_unconsumed(
        &mut self,
        followup_id: &str,
        reason: &str,
    ) -> rusqlite::Result<bool> {
        self.mark_followup_terminal(followup_id, "unconsumed", reason)
    }

    /// 标记 Provider 不支持在途追加。
    pub fn mark_followup_unsupported(
        &mut self,
        followup_id: &str,
        reason: &str,
    ) -> rusqlite::Result<bool> {
        self.mark_followup_terminal(followup_id, "unsupported", reason)
    }

    /// Run 结束或异常终止时，将尚未进入终态的追加一律收束为 `unconsumed`（幂等）。
    pub fn finish_pending_followups_for_run(
        &mut self,
        run_id: &str,
        reason: &str,
    ) -> rusqlite::Result<usize> {
        self.conn.execute(
            "UPDATE run_followup
             SET state = 'unconsumed', reason = ?2, updated_at = ?3
             WHERE run_id = ?1 AND state IN ('queued', 'accepted_waiting_boundary')",
            params![run_id, reason, now_millis()],
        )
    }

    /// 崩溃重启在 `reconcile_last_run` 同事务中收束残留的未采用追加。
    pub(super) fn reconcile_followups_in_tx(
        tx: &Transaction<'_>,
        now: i64,
        reason: &str,
    ) -> rusqlite::Result<()> {
        tx.execute(
            "UPDATE run_followup
             SET state = 'unconsumed', reason = ?1, updated_at = ?2
             WHERE state IN ('queued', 'accepted_waiting_boundary')",
            params![reason, now],
        )?;
        Ok(())
    }

    fn mark_followup_terminal(
        &mut self,
        followup_id: &str,
        state: &str,
        reason: &str,
    ) -> rusqlite::Result<bool> {
        let changed = self.conn.execute(
            "UPDATE run_followup
             SET state = ?2, reason = ?3, updated_at = ?4
             WHERE id = ?1 AND state IN ('queued', 'accepted_waiting_boundary')",
            params![followup_id, state, reason, now_millis()],
        )?;
        Ok(changed == 1)
    }
}

struct RunTargetRow {
    project_id: String,
    workspace_id: String,
    task_id: String,
    session_id: String,
    status: String,
}

fn load_live_run_target(
    tx: &Transaction<'_>,
    run_id: &str,
) -> Result<RunTargetRow, FollowUpStoreError> {
    let target = tx
        .query_row(
            "SELECT r.project_id, r.workspace_id, r.task_id, t.session_id, r.status
             FROM run r
             JOIN turn t ON t.id = r.turn_id
             WHERE r.id = ?1",
            [run_id],
            |r| {
                Ok(RunTargetRow {
                    project_id: r.get(0)?,
                    workspace_id: r.get(1)?,
                    task_id: r.get(2)?,
                    session_id: r.get(3)?,
                    status: r.get(4)?,
                })
            },
        )
        .optional()
        .map_err(|e| FollowUpStoreError::Store(e.to_string()))?;
    let Some(target) = target else {
        return Err(FollowUpStoreError::UnknownRun);
    };
    if target.status != "accepted" && target.status != "running" {
        return Err(FollowUpStoreError::RunEnded);
    }
    Ok(target)
}

fn write_followup_turn_and_row(
    tx: &Transaction<'_>,
    new: &NewFollowUp<'_>,
    target: &RunTargetRow,
    turn: &TurnInput<'_>,
    now: i64,
) -> Result<String, FollowUpStoreError> {
    let turn_id = uuid::Uuid::now_v7().to_string();
    let map = |e: rusqlite::Error| FollowUpStoreError::Store(e.to_string());
    if let Some(prompt) = turn.prompt {
        insert_blob(tx, prompt, now).map_err(map)?;
    }
    tx.execute(
        "INSERT INTO turn (id, session_id, input, accepted_at, prompt_blob) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![turn_id, target.session_id, new.input, now, turn.prompt.map(BlobRef::id)],
    )
    .map_err(map)?;
    turns::record_turn(tx, &turn_id, &target.workspace_id, turn)?;
    let seq_in_run: i64 = tx
        .query_row(
            "SELECT coalesce(max(seq_in_run), 0) + 1 FROM run_followup WHERE run_id = ?1",
            [new.run_id],
            |r| r.get(0),
        )
        .map_err(map)?;
    tx.execute(
        "INSERT INTO run_followup (
             id, run_id, turn_id, seq_in_run, state, adopted_at_event_seq, reason, created_at, updated_at
         )
         VALUES (?1, ?2, ?3, ?4, 'queued', NULL, NULL, ?5, ?5)",
        params![new.followup_id, new.run_id, turn_id, seq_in_run, now],
    )
    .map_err(map)?;
    Ok(turn_id)
}

fn insert_followup_in(
    tx: &Transaction<'_>,
    new: &NewFollowUp<'_>,
    turn: &TurnInput<'_>,
    receipt: &CommandReceipt<'_>,
) -> Result<RunFollowUpView, FollowUpStoreError> {
    if !insert_receipt(tx, receipt, new.followup_id)
        .map_err(|e| FollowUpStoreError::Store(e.to_string()))?
    {
        return Err(FollowUpStoreError::KeyTaken);
    }
    let target = load_live_run_target(tx, new.run_id)?;
    let now = now_millis();
    let turn_id = write_followup_turn_and_row(tx, new, &target, turn, now)?;
    super::fts::upsert_turn_input(
        tx,
        &turn_id,
        &target.project_id,
        &target.workspace_id,
        &target.task_id,
        new.input,
        now,
    )
    .map_err(|e| FollowUpStoreError::Store(e.to_string()))?;
    followup_view_on(tx, new.followup_id)
        .map_err(|e| FollowUpStoreError::Store(e.to_string()))?
        .ok_or_else(|| FollowUpStoreError::Store("刚写入的追加记录不可读".into()))
}

const FOLLOWUP_SELECT: &str = "SELECT f.id, f.run_id, f.turn_id, f.seq_in_run, t.input, f.state,
    f.adopted_at_event_seq, f.reason, f.created_at, f.updated_at
    FROM run_followup f
    JOIN turn t ON t.id = f.turn_id";

pub(super) fn run_followups_on(
    conn: &Connection,
    run_id: &str,
) -> rusqlite::Result<Vec<RunFollowUpView>> {
    let raw: Vec<FollowUpRaw> = conn
        .prepare(&format!(
            "{FOLLOWUP_SELECT} WHERE f.run_id = ?1 ORDER BY f.seq_in_run ASC"
        ))?
        .query_map([run_id], followup_raw_row)?
        .collect::<rusqlite::Result<_>>()?;
    raw.into_iter()
        .map(|row| hydrate_followup(conn, row))
        .collect()
}

fn followup_view_on(
    conn: &Connection,
    followup_id: &str,
) -> rusqlite::Result<Option<RunFollowUpView>> {
    let raw = conn
        .query_row(
            &format!("{FOLLOWUP_SELECT} WHERE f.id = ?1"),
            [followup_id],
            followup_raw_row,
        )
        .optional()?;
    raw.map(|row| hydrate_followup(conn, row)).transpose()
}

struct FollowUpRaw {
    id: String,
    run_id: String,
    turn_id: String,
    seq_in_run: i64,
    input: String,
    state: FollowUpState,
    adopted_at_event_seq: Option<i64>,
    reason: Option<String>,
    created_at: i64,
    updated_at: i64,
}

fn followup_raw_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<FollowUpRaw> {
    let state_raw: String = r.get(5)?;
    Ok(FollowUpRaw {
        id: r.get(0)?,
        run_id: r.get(1)?,
        turn_id: r.get(2)?,
        seq_in_run: r.get(3)?,
        input: r.get(4)?,
        state: parse_followup_state(&state_raw)?,
        adopted_at_event_seq: r.get(6)?,
        reason: r.get(7)?,
        created_at: r.get(8)?,
        updated_at: r.get(9)?,
    })
}

fn hydrate_followup(conn: &Connection, raw: FollowUpRaw) -> rusqlite::Result<RunFollowUpView> {
    let turn = turns::turn_view_for_turn_id(conn, &raw.turn_id)?;
    Ok(RunFollowUpView {
        id: raw.id,
        run_id: raw.run_id,
        turn_id: raw.turn_id,
        seq_in_run: raw.seq_in_run,
        input: raw.input,
        state: raw.state,
        adopted_at_event_seq: raw.adopted_at_event_seq,
        reason: raw.reason,
        created_at: raw.created_at,
        updated_at: raw.updated_at,
        turn,
    })
}

fn parse_followup_state(raw: &str) -> rusqlite::Result<FollowUpState> {
    match raw {
        "queued" => Ok(FollowUpState::Queued),
        "accepted_waiting_boundary" => Ok(FollowUpState::AcceptedWaitingBoundary),
        "adopted" => Ok(FollowUpState::Adopted),
        "unconsumed" => Ok(FollowUpState::Unconsumed),
        "cancelled" => Ok(FollowUpState::Cancelled),
        "unsupported" => Ok(FollowUpState::Unsupported),
        other => Err(rusqlite::Error::FromSqlConversionFailure(
            5,
            rusqlite::types::Type::Text,
            format!("未知追加状态：{other}").into(),
        )),
    }
}

#[cfg(test)]
mod tests;
