//! 应用执行并发设置（1–4，默认 2）与持久化 Run 队列（`run_queue`，票 173）。
//!
//! - `execution_settings` 是全局单行配置表：随完整备份保留，不受项目彻底清除影响，CHECK 约束拒收 0 与 5。
//! - `run_queue` 采用显式原子状态机：`queued → claiming → starting → dispatched | cancelled | reconcile_needed`，
//!   与 `command_receipt` 同事务提交，确保重试幂等、取消/启动竞态单胜者，以及崩溃重启后未交出项不自动启动。

use durio_protocol::app::{
    ExecutionSettings, QueueItemState, QueueReorderDirection, QueuedRunView,
};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use super::CoreStore;
use super::events::{CommandReceipt, insert_receipt};
use super::runs::{AcceptError, insert_blob, store_error, workspace_target};
use super::turns::{self, TurnInput};
use crate::blob_store::BlobRef;
use crate::shared::now_millis;

/// 默认最大同时推进 Run 数（票 23、票 173）。
pub const DEFAULT_MAX_CONCURRENT_RUNS: u8 = 2;
/// 并发执行上限最小值。
pub const MIN_CONCURRENT_RUNS: u8 = 1;
/// 并发执行上限最大值。
pub const MAX_CONCURRENT_RUNS: u8 = 4;

/// 仍处于活跃排队或待核对状态的 `run_queue` 谓词（供 Q6 阻塞、彻底清除与调度器共用）。
pub(super) const ACTIVE_QUEUE_STATES_SQL: &str =
    "state IN ('queued', 'claiming', 'starting', 'reconcile_needed')";

/// 崩溃重启后 `claiming`/`starting` 项的待核对说明（票 173）。
pub const QUEUE_RECONCILE_REASON: &str =
    "上次宿主异常退出前正在启动该排队项，交出状态未知；不会自动重放，请核对后取消或重新发起";

/// 崩溃重启后确认未曾交出的 `queued` 项的说明（票 173、票 10）。
pub const QUEUE_CRASH_CONFIRM_REASON: &str =
    "上次退出前尚未启动，已暂停自动调度；请确认继续排队启动或取消";

/// 入队一条新 Run 请求的持久输入。
pub struct NewQueuedRun<'a> {
    pub queue_id: &'a str,
    pub workspace_id: &'a str,
    pub input: &'a str,
    pub wait_reason: &'a str,
}

/// 已认领待启动的一条 `run_queue` 记录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimedQueueItem {
    pub id: String,
    pub idempotency_key: String,
    pub project_id: String,
    pub workspace_id: String,
    pub workspace_root: String,
    pub session_id: String,
    pub task_id: String,
    pub turn_id: String,
    pub input: String,
    pub prompt_blob: Option<String>,
}

const QUEUE_SELECT: &str = "SELECT q.id, q.project_id, q.workspace_id, q.workspace_root,
    q.session_id, q.task_id, q.turn_id, coalesce(t.input, ''), q.position, q.state,
    q.wait_reason, q.run_id, q.needs_user_confirm, q.created_at, q.updated_at, q.cancelled_at
    FROM run_queue q
    LEFT JOIN turn t ON t.id = q.turn_id";

impl CoreStore {
    /// 读取应用级并发执行上限（1–4，默认 2）。
    pub fn execution_settings(&self) -> rusqlite::Result<ExecutionSettings> {
        let limit: Option<i64> = self
            .conn
            .query_row(
                "SELECT max_concurrent_runs FROM execution_settings WHERE id = 1",
                [],
                |r| r.get(0),
            )
            .optional()?;
        let max_concurrent_runs = limit
            .and_then(|v| u8::try_from(v).ok())
            .filter(|v| (MIN_CONCURRENT_RUNS..=MAX_CONCURRENT_RUNS).contains(v))
            .unwrap_or(DEFAULT_MAX_CONCURRENT_RUNS);
        Ok(ExecutionSettings {
            max_concurrent_runs,
        })
    }

    /// 更新并发执行上限（仅接受 1–4；0 与 5 在边界和数据库 CHECK 双重拒绝）。
    pub fn set_max_concurrent_runs(&mut self, limit: u8) -> Result<ExecutionSettings, String> {
        if !(MIN_CONCURRENT_RUNS..=MAX_CONCURRENT_RUNS).contains(&limit) {
            return Err(format!(
                "并发执行上限必须在 {MIN_CONCURRENT_RUNS}–{MAX_CONCURRENT_RUNS} 之间，收到 {limit}"
            ));
        }
        let now = now_millis();
        self.conn
            .execute(
                "INSERT INTO execution_settings (id, max_concurrent_runs, updated_at)
                 VALUES (1, ?1, ?2)
                 ON CONFLICT(id) DO UPDATE SET
                   max_concurrent_runs = excluded.max_concurrent_runs,
                   updated_at = excluded.updated_at",
                params![i64::from(limit), now],
            )
            .map_err(|e| {
                self.observe_sqlite_error(&e, "保存并发执行上限失败");
                format!("保存并发执行上限失败：{e}")
            })?;
        Ok(ExecutionSettings {
            max_concurrent_runs: limit,
        })
    }

    /// 在单个事务内把一次提交写入 `run_queue`（含 Session/Task/Turn/上下文/门控绑定与 `command_receipt`）。
    /// 不创建 `run` 行、不建 `ChangeBatch`，确保排队期间零 Provider 启动、零恢复点。
    pub fn enqueue_run_once(
        &mut self,
        new: NewQueuedRun<'_>,
        turn: &TurnInput<'_>,
        receipt: &CommandReceipt<'_>,
    ) -> Result<QueuedRunView, AcceptError> {
        let tx = self.conn.transaction().map_err(store_error)?;
        let item = enqueue_in(&tx, &new, turn, receipt)?;
        tx.commit().map_err(store_error)?;
        Ok(item)
    }

    /// 按队列项 ID 读取一条队列视图。
    pub fn queue_item(&self, queue_id: &str) -> rusqlite::Result<Option<QueuedRunView>> {
        self.conn
            .query_row(
                &format!("{QUEUE_SELECT} WHERE q.id = ?1"),
                [queue_id],
                queue_row,
            )
            .optional()
    }

    /// 列出所有未结束（`queued | claiming | starting | reconcile_needed`）的队列项，按 `position ASC, created_at ASC`。
    /// 指定 `project_id` 时仅返回该项目的队列项。
    pub fn list_active_queue(
        &self,
        project_id: Option<&str>,
    ) -> rusqlite::Result<Vec<QueuedRunView>> {
        match project_id {
            Some(pid) => self
                .conn
                .prepare(&format!(
                    "{QUEUE_SELECT} WHERE q.project_id = ?1 AND q.{ACTIVE_QUEUE_STATES_SQL}
                     ORDER BY q.position ASC, q.created_at ASC, q.rowid ASC"
                ))?
                .query_map([pid], queue_row)?
                .collect(),
            None => self
                .conn
                .prepare(&format!(
                    "{QUEUE_SELECT} WHERE q.{ACTIVE_QUEUE_STATES_SQL}
                     ORDER BY q.position ASC, q.created_at ASC, q.rowid ASC"
                ))?
                .query_map([], queue_row)?
                .collect(),
        }
    }

    /// 列出给定 Task 集合的所有未结束排队项（`queued | claiming | starting | reconcile_needed`），
    /// 供 `stop_task` 精准清理该 Task 及其派生子任务的排队项，不影响同 Project 其他 Task 或 Session Fork（票 174）。
    pub fn active_queue_items_for_tasks(
        &self,
        task_ids: &[String],
    ) -> rusqlite::Result<Vec<QueuedRunView>> {
        if task_ids.is_empty() {
            return Ok(Vec::new());
        }
        let ids_json = serde_json::to_string(task_ids).expect("task ids serialize");
        self.conn
            .prepare(&format!(
                "{QUEUE_SELECT} WHERE q.task_id IN (SELECT value FROM json_each(?1)) AND q.{ACTIVE_QUEUE_STATES_SQL}
                 ORDER BY q.position ASC, q.created_at ASC, q.rowid ASC"
            ))?
            .query_map([ids_json], queue_row)?
            .collect()
    }

    /// 列出全部可自动调度的 `queued` 项（`needs_user_confirm = 0`），按 `position ASC`。
    pub fn schedulable_queued_items(&self) -> rusqlite::Result<Vec<QueuedRunView>> {
        self.conn
            .prepare(&format!(
                "{QUEUE_SELECT} WHERE q.state = 'queued' AND q.needs_user_confirm = 0
                 ORDER BY q.position ASC, q.created_at ASC, q.rowid ASC"
            ))?
            .query_map([], queue_row)?
            .collect()
    }

    /// 更新排队项的等待原因（仅当仍处于 `queued` 态时）。
    pub fn update_queue_wait_reason(
        &mut self,
        queue_id: &str,
        wait_reason: &str,
    ) -> rusqlite::Result<bool> {
        let changed = self.conn.execute(
            "UPDATE run_queue SET wait_reason = ?2, updated_at = ?3
             WHERE id = ?1 AND state = 'queued' AND coalesce(wait_reason, '') <> ?2",
            params![queue_id, wait_reason, now_millis()],
        )?;
        Ok(changed == 1)
    }

    /// 原子 CAS：`queued → claiming`（仅对 `needs_user_confirm = 0` 的项生效）。
    /// 成功返回完整认领数据；若该项已被取消、正在启动或需要用户确认则返回 None。
    pub fn cas_claim_queued_run(
        &mut self,
        queue_id: &str,
    ) -> rusqlite::Result<Option<ClaimedQueueItem>> {
        let tx = self.conn.transaction()?;
        let now = now_millis();
        let changed = tx.execute(
            "UPDATE run_queue SET state = 'claiming', updated_at = ?2
             WHERE id = ?1 AND state = 'queued' AND needs_user_confirm = 0",
            params![queue_id, now],
        )?;
        if changed == 0 {
            return Ok(None);
        }
        let item = read_claimed_item(&tx, queue_id)?;
        tx.commit()?;
        Ok(Some(item))
    }

    /// 原子 CAS：`claiming → starting`。
    pub fn cas_mark_queue_starting(&mut self, queue_id: &str) -> rusqlite::Result<bool> {
        let changed = self.conn.execute(
            "UPDATE run_queue SET state = 'starting', updated_at = ?2
             WHERE id = ?1 AND state = 'claiming'",
            params![queue_id, now_millis()],
        )?;
        Ok(changed == 1)
    }

    /// 若在 `claiming` 或尚未写入 `run_id` 的 `starting` 阶段失败（尚未交出 Provider），安全退回 `queued`。
    pub fn revert_unlaunched_to_queued(
        &mut self,
        queue_id: &str,
        wait_reason: &str,
    ) -> rusqlite::Result<bool> {
        let changed = self.conn.execute(
            "UPDATE run_queue SET state = 'queued', wait_reason = ?2, updated_at = ?3
             WHERE id = ?1 AND state IN ('claiming', 'starting') AND run_id IS NULL",
            params![queue_id, wait_reason, now_millis()],
        )?;
        Ok(changed == 1)
    }

    /// 取消一条排队项（仅允许 `queued` 或崩溃后 `reconcile_needed`）：
    /// - 若仍为 `queued` 或 `reconcile_needed`，原子转 `cancelled` 并记录 `cancelled_at` 与原因；
    /// - 若已进入 `claiming`/`starting`/`dispatched`，绝不覆盖，原样返回当前状态供调用方转入 Run stop。
    pub fn cancel_queued_run(
        &mut self,
        queue_id: &str,
        reason: &str,
    ) -> rusqlite::Result<Option<(QueuedRunView, bool)>> {
        let tx = self.conn.transaction()?;
        let now = now_millis();
        let changed = tx.execute(
            "UPDATE run_queue
             SET state = 'cancelled', wait_reason = ?2, cancelled_at = ?3, updated_at = ?3, needs_user_confirm = 0
             WHERE id = ?1 AND state IN ('queued', 'reconcile_needed')",
            params![queue_id, reason, now],
        )?;
        let item = tx
            .query_row(
                &format!("{QUEUE_SELECT} WHERE q.id = ?1"),
                [queue_id],
                queue_row,
            )
            .optional()?;
        tx.commit()?;
        Ok(item.map(|v| (v, changed == 1)))
    }

    /// 在调度协调锁内将尚未进入 `starting` 的 `claiming` 项原子取消（取消/启动竞态中取消胜出，零 Provider 启动）。
    pub fn cancel_claiming_queued_run(
        &mut self,
        queue_id: &str,
        reason: &str,
    ) -> rusqlite::Result<Option<(QueuedRunView, bool)>> {
        let tx = self.conn.transaction()?;
        let now = now_millis();
        let changed = tx.execute(
            "UPDATE run_queue
             SET state = 'cancelled', wait_reason = ?2, cancelled_at = ?3, updated_at = ?3, needs_user_confirm = 0
             WHERE id = ?1 AND state IN ('queued', 'claiming', 'reconcile_needed')",
            params![queue_id, reason, now],
        )?;
        let item = tx
            .query_row(
                &format!("{QUEUE_SELECT} WHERE q.id = ?1"),
                [queue_id],
                queue_row,
            )
            .optional()?;
        tx.commit()?;
        Ok(item.map(|v| (v, changed == 1)))
    }

    /// 取消已确认未创建 `run_id` 的排队项（含 `dispatch_starting_queue_item` 失败后的 `starting` 行，票 173）。
    pub fn cancel_unlaunched_queued_run(
        &mut self,
        queue_id: &str,
        reason: &str,
    ) -> rusqlite::Result<Option<(QueuedRunView, bool)>> {
        let tx = self.conn.transaction()?;
        let now = now_millis();
        let changed = tx.execute(
            "UPDATE run_queue
             SET state = 'cancelled', wait_reason = ?2, cancelled_at = ?3, updated_at = ?3, needs_user_confirm = 0
             WHERE id = ?1 AND state IN ('queued', 'claiming', 'starting', 'reconcile_needed') AND run_id IS NULL",
            params![queue_id, reason, now],
        )?;
        let item = tx
            .query_row(
                &format!("{QUEUE_SELECT} WHERE q.id = ?1"),
                [queue_id],
                queue_row,
            )
            .optional()?;
        tx.commit()?;
        Ok(item.map(|v| (v, changed == 1)))
    }

    /// 退出协调时取消全部未交出的 `queued` 项（绝不触碰 `claiming`/`starting`/`dispatched`）。
    pub fn cancel_all_queued_for_quit(&mut self, reason: &str) -> rusqlite::Result<Vec<String>> {
        let tx = self.conn.transaction()?;
        let now = now_millis();
        let ids: Vec<String> = tx
            .prepare("SELECT id FROM run_queue WHERE state = 'queued' ORDER BY position ASC")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        tx.execute(
            "UPDATE run_queue
             SET state = 'cancelled', wait_reason = ?1, cancelled_at = ?2, updated_at = ?2, needs_user_confirm = 0
             WHERE state = 'queued'",
            params![reason, now],
        )?;
        tx.commit()?;
        Ok(ids)
    }

    /// 用户在崩溃恢复后明确确认启动一条待确认排队项：清除 `needs_user_confirm` 标记并交给调度器。
    pub fn confirm_queued_run(
        &mut self,
        queue_id: &str,
    ) -> rusqlite::Result<Option<QueuedRunView>> {
        let tx = self.conn.transaction()?;
        let now = now_millis();
        tx.execute(
            "UPDATE run_queue
             SET needs_user_confirm = 0, wait_reason = '已确认启动，等待调度', updated_at = ?2
             WHERE id = ?1 AND state = 'queued' AND needs_user_confirm = 1",
            params![queue_id, now],
        )?;
        let item = tx
            .query_row(
                &format!("{QUEUE_SELECT} WHERE q.id = ?1"),
                [queue_id],
                queue_row,
            )
            .optional()?;
        tx.commit()?;
        Ok(item)
    }

    /// 在单事务内调整某条 `queued` 项的排队顺序（与相邻 `queued` 项交换 `position`）。
    pub fn reorder_queued_run(
        &mut self,
        queue_id: &str,
        direction: QueueReorderDirection,
    ) -> rusqlite::Result<Vec<QueuedRunView>> {
        let tx = self.conn.transaction()?;
        swap_queue_position_in(&tx, queue_id, direction)?;
        let result = list_active_queue_in(&tx)?;
        tx.commit()?;
        Ok(result)
    }

    /// 供崩溃恢复在 `reconcile_last_run` 同事务内调用：
    /// - `claiming`/`starting`（交出状态未知）→ `reconcile_needed`；
    /// - `queued`（确认未曾交出）→ 保留 `queued` 并置 `needs_user_confirm = 1`，不自动启动。
    pub(super) fn reconcile_queue_in_tx(tx: &Transaction<'_>, now: i64) -> rusqlite::Result<()> {
        tx.execute(
            "UPDATE run_queue
             SET state = 'reconcile_needed', wait_reason = ?1, updated_at = ?2, needs_user_confirm = 0
             WHERE state IN ('claiming', 'starting')",
            params![QUEUE_RECONCILE_REASON, now],
        )?;
        tx.execute(
            "UPDATE run_queue
             SET needs_user_confirm = 1, wait_reason = ?1, updated_at = ?2
             WHERE state = 'queued' AND needs_user_confirm = 0",
            params![QUEUE_CRASH_CONFIRM_REASON, now],
        )?;
        Ok(())
    }

    /// 列出已入队项对应 Turn 的目标 Workspace 附件相对路径（供派发时复算规则匹配）。
    pub fn turn_attachment_paths(
        &self,
        turn_id: &str,
        target_workspace_id: &str,
    ) -> rusqlite::Result<Vec<String>> {
        self.conn
            .prepare(
                "SELECT path FROM turn_context
                 WHERE turn_id = ?1 AND role = 'attachment' AND path IS NOT NULL
                   AND (workspace_id IS NULL OR workspace_id = ?2)
                 ORDER BY ordinal",
            )?
            .query_map(params![turn_id, target_workspace_id], |r| r.get(0))?
            .collect()
    }
}

fn swap_queue_position_in(
    tx: &Transaction<'_>,
    queue_id: &str,
    direction: QueueReorderDirection,
) -> rusqlite::Result<()> {
    let ordered: Vec<(String, i64)> = tx
        .prepare(
            "SELECT id, position FROM run_queue WHERE state = 'queued'
             ORDER BY position ASC, created_at ASC, rowid ASC",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let Some(idx) = ordered.iter().position(|(id, _)| id == queue_id) else {
        return Ok(());
    };
    let swap_with = match direction {
        QueueReorderDirection::Up if idx > 0 => Some(idx - 1),
        QueueReorderDirection::Down if idx + 1 < ordered.len() => Some(idx + 1),
        _ => None,
    };
    if let Some(other_idx) = swap_with {
        let (id_a, pos_a) = &ordered[idx];
        let (id_b, pos_b) = &ordered[other_idx];
        let now = now_millis();
        tx.execute(
            "UPDATE run_queue SET position = ?2, updated_at = ?3 WHERE id = ?1",
            params![id_a, pos_b, now],
        )?;
        tx.execute(
            "UPDATE run_queue SET position = ?2, updated_at = ?3 WHERE id = ?1",
            params![id_b, pos_a, now],
        )?;
    }
    Ok(())
}

fn list_active_queue_in(tx: &Transaction<'_>) -> rusqlite::Result<Vec<QueuedRunView>> {
    tx.prepare(&format!(
        "{QUEUE_SELECT} WHERE q.{ACTIVE_QUEUE_STATES_SQL}
         ORDER BY q.position ASC, q.created_at ASC, q.rowid ASC"
    ))?
    .query_map([], queue_row)?
    .collect()
}

fn enqueue_in(
    tx: &Transaction<'_>,
    new: &NewQueuedRun<'_>,
    turn: &TurnInput<'_>,
    receipt: &CommandReceipt<'_>,
) -> Result<QueuedRunView, AcceptError> {
    let (project_id, workspace_root) = workspace_target(tx, new.workspace_id)?;
    if !insert_receipt(tx, receipt, new.queue_id).map_err(store_error)? {
        return Err(AcceptError::KeyTaken);
    }
    let (session_id, task_id) = resolve_queue_session_task(tx, new, turn, &project_id)?;
    let turn_id = uuid::Uuid::now_v7().to_string();
    let now = now_millis();
    if let Some(prompt) = turn.prompt {
        insert_blob(tx, prompt, now).map_err(store_error)?;
    }
    tx.execute(
        "INSERT INTO turn (id, session_id, input, accepted_at, prompt_blob) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![turn_id, session_id, new.input, now, turn.prompt.map(BlobRef::id)],
    )
    .map_err(store_error)?;
    turns::record_turn(tx, &turn_id, new.workspace_id, turn)?;
    let position: i64 = tx
        .query_row(
            "SELECT coalesce(max(position), 0) + 1 FROM run_queue",
            [],
            |r| r.get(0),
        )
        .map_err(store_error)?;
    tx.execute(
        "INSERT INTO run_queue (
             id, idempotency_key, project_id, workspace_id, workspace_root,
             session_id, task_id, turn_id, position, state, wait_reason,
             run_id, needs_user_confirm, created_at, updated_at, cancelled_at
         )
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'queued', ?10, NULL, 0, ?11, ?11, NULL)",
        params![
            new.queue_id,
            receipt.key,
            project_id,
            new.workspace_id,
            workspace_root,
            session_id,
            task_id,
            turn_id,
            position,
            new.wait_reason,
            now
        ],
    )
    .map_err(store_error)?;
    tx.query_row(
        &format!("{QUEUE_SELECT} WHERE q.id = ?1"),
        [new.queue_id],
        queue_row,
    )
    .map_err(store_error)
}

fn resolve_queue_session_task(
    tx: &Transaction<'_>,
    new: &NewQueuedRun<'_>,
    turn: &TurnInput<'_>,
    project_id: &str,
) -> Result<(String, String), AcceptError> {
    match turn.task {
        Some(continuation) => {
            let session = turns::validate_task_for_next_turn(tx, continuation, project_id)?;
            Ok((session, continuation.task_id.to_owned()))
        }
        None => {
            let session = uuid::Uuid::now_v7().to_string();
            let task = uuid::Uuid::now_v7().to_string();
            let now = now_millis();
            tx.execute(
                "INSERT INTO session (id, project_id, created_at) VALUES (?1, ?2, ?3)",
                params![session, project_id, now],
            )
            .map_err(store_error)?;
            tx.execute(
                "INSERT INTO task (id, project_id, workspace_id, session_id, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![task, project_id, new.workspace_id, session, now],
            )
            .map_err(store_error)?;
            Ok((session, task))
        }
    }
}

fn read_claimed_item(conn: &Connection, queue_id: &str) -> rusqlite::Result<ClaimedQueueItem> {
    conn.query_row(
        "SELECT q.id, q.idempotency_key, q.project_id, q.workspace_id, q.workspace_root,
                q.session_id, q.task_id, q.turn_id, t.input, t.prompt_blob
         FROM run_queue q
         JOIN turn t ON t.id = q.turn_id
         WHERE q.id = ?1",
        [queue_id],
        |r| {
            Ok(ClaimedQueueItem {
                id: r.get(0)?,
                idempotency_key: r.get(1)?,
                project_id: r.get(2)?,
                workspace_id: r.get(3)?,
                workspace_root: r.get(4)?,
                session_id: r.get(5)?,
                task_id: r.get(6)?,
                turn_id: r.get(7)?,
                input: r.get(8)?,
                prompt_blob: r.get(9)?,
            })
        },
    )
}

struct QueueTurnCols {
    session_id: Option<String>,
    task_id: Option<String>,
    turn_id: Option<String>,
    input: String,
}

fn queue_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<QueuedRunView> {
    let (id, project_id, workspace_id, workspace_root) = queue_identity_cols(r)?;
    let turn = queue_turn_cols(r)?;
    let (position, state, wait_reason, run_id) = queue_state_cols(r)?;
    let (needs_user_confirm, created_at, updated_at, cancelled_at) = queue_time_cols(r)?;
    let workspace_label = super::terminals::workspace_label(&workspace_root);
    Ok(QueuedRunView {
        id,
        project_id,
        workspace_id,
        workspace_root,
        workspace_label,
        session_id: turn.session_id,
        task_id: turn.task_id,
        turn_id: turn.turn_id,
        input: turn.input,
        position,
        state,
        wait_reason,
        run_id,
        needs_user_confirm,
        created_at,
        updated_at,
        cancelled_at,
    })
}

fn queue_identity_cols(
    r: &rusqlite::Row<'_>,
) -> rusqlite::Result<(String, String, String, String)> {
    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
}

fn queue_turn_cols(r: &rusqlite::Row<'_>) -> rusqlite::Result<QueueTurnCols> {
    Ok(QueueTurnCols {
        session_id: r.get(4)?,
        task_id: r.get(5)?,
        turn_id: r.get(6)?,
        input: r.get(7)?,
    })
}

fn queue_state_cols(
    r: &rusqlite::Row<'_>,
) -> rusqlite::Result<(i64, QueueItemState, Option<String>, Option<String>)> {
    let state_raw: String = r.get(9)?;
    let state = parse_queue_state(&state_raw)?;
    Ok((r.get(8)?, state, r.get(10)?, r.get(11)?))
}

fn queue_time_cols(r: &rusqlite::Row<'_>) -> rusqlite::Result<(bool, i64, i64, Option<i64>)> {
    let confirm: i64 = r.get(12)?;
    Ok((confirm != 0, r.get(13)?, r.get(14)?, r.get(15)?))
}

pub(super) fn parse_queue_state(raw: &str) -> rusqlite::Result<QueueItemState> {
    match raw {
        "queued" => Ok(QueueItemState::Queued),
        "claiming" => Ok(QueueItemState::Claiming),
        "starting" => Ok(QueueItemState::Starting),
        "dispatched" => Ok(QueueItemState::Dispatched),
        "cancelled" => Ok(QueueItemState::Cancelled),
        "reconcile_needed" => Ok(QueueItemState::ReconcileNeeded),
        other => Err(rusqlite::Error::FromSqlConversionFailure(
            9,
            rusqlite::types::Type::Text,
            format!("未知队列状态：{other}").into(),
        )),
    }
}
