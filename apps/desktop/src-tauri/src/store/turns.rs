//! 同一 Task 的多个 Turn 与每个 Turn 的上下文记录（票 60；票 03 身份、票 11「附件与外部引用」、票 22「说明文件」）。
//!
//! - 继续已有 Task 的输入沿用其 Session、Task 与同一 Provider 的 AgentInstance，另建 Turn 与 Run。该 Task 属于
//!   另一 Workspace、仍有未结束的 Run，或在准备上下文期间又有了新的 Turn（[`Continuation::last_turn`]），都不受理。
//! - 上下文记录与 Turn、Run 在同一事务里提交；交给模型的内容只引用已落盘的 Blob（ADR 0001）。
//! - 发送前未保存门控的决定（票 51）在受理时绑定到它放行的 Turn，只能绑定一次。

use durio_protocol::app::{
    ContextItem, ContextRole, ContextState, FileVersion, LineRange, TurnView,
};
use rusqlite::{OptionalExtension, params};

use super::CoreStore;
use super::queue::ACTIVE_QUEUE_STATES_SQL;
use super::runs::{AcceptError, enum_text, insert_blob, parse_enum, store_error};
use crate::blob_store::BlobRef;
use crate::shared::now_millis;

/// 单一事实来源（票 173）：某条 Run 关联的全部 Turn ID（初始 `run.turn_id` ∪ 全部 `run_followup.turn_id`）。
/// 供内容清理、FTS5、彻底清除与 Trace 导出共用；SQL 参数 `?1` 为 `run_id`。
pub(super) const RUN_TURNS_SQL: &str = "SELECT turn_id FROM run WHERE id = ?1
     UNION
     SELECT turn_id FROM run_followup WHERE run_id = ?1";

/// 读出指定 Run 关联的全部 Turn ID（初始 Turn 在前，其余按 `seq_in_run` 递增）。
#[allow(dead_code)]
pub(super) fn run_turn_ids(
    conn: &rusqlite::Connection,
    run_id: &str,
) -> rusqlite::Result<Vec<String>> {
    conn.prepare(
        "SELECT turn_id FROM (
             SELECT turn_id, 0 AS seq FROM run WHERE id = ?1
             UNION ALL
             SELECT turn_id, seq_in_run AS seq FROM run_followup WHERE run_id = ?1
         ) ORDER BY seq ASC",
    )?
    .query_map([run_id], |r| r.get(0))?
    .collect()
}

/// 一次输入除 Run 之外的 Turn 事实。默认值是新目标、不带上下文记录的 Turn（测试与早于票 60 的形状）。
#[derive(Default)]
pub struct TurnInput<'a> {
    /// 继续的 Task；None 表示新目标，建立新的 Session／Task。
    pub task: Option<Continuation<'a>>,
    /// 实际交给 Provider 的用户消息（已落盘）。
    pub prompt: Option<&'a BlobRef>,
    /// 按准备顺序的上下文记录。
    pub context: &'a [ContextRecord],
    /// 发送前未保存门控的决定。
    pub gate_decision: Option<&'a str>,
}

/// 继续一个 Task：它的身份，以及准备历史时读到的最后一个 Turn。
#[derive(Clone, Copy)]
pub struct Continuation<'a> {
    pub task_id: &'a str,
    pub last_turn: &'a str,
}

/// 准备好的一项上下文（[`ContextItem`] 的写入形式）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextRecord {
    pub role: ContextRole,
    /// 本项上下文的来源 Workspace ID（票 148）；项目事实、全局指令或未区分来源的旧记录可为 None。
    pub workspace_id: Option<String>,
    pub path: Option<String>,
    pub lines: Option<LineRange>,
    pub version: Option<FileVersion>,
    pub outcome: ContextOutcome,
    /// 按路径触发本项上下文的工作目录相对路径（票 155 建表预留）；非路径触发项为 None。
    pub trigger_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContextOutcome {
    /// 交给了模型的内容（已落盘）及是否按注入上限截断。
    Sent {
        snapshot: BlobRef,
        truncated: bool,
    },
    Read,
    NotLoaded(String),
    Absent,
    Missing(String),
}

/// 同一 Task 中已受理的一个 Turn：交给 Provider 的用户消息（Blob；早于票 60 的 Turn 没有，交出的是输入本身）
/// 与其 Run 记录的回复。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PriorTurnRecord {
    pub turn_id: String,
    pub input: String,
    pub prompt_blob: Option<String>,
    pub reply: Option<String>,
}

struct TaskRunRow {
    run_id: String,
    turn_id: String,
    input: String,
    prompt_blob: Option<String>,
    output: Option<String>,
}

impl CoreStore {
    /// 某个 Task 已受理并实际采纳的 Turn，按受理与采纳顺序（初始 Turn 在前，随后为同一 Run 已 `adopted` 的追问 Turn，
    /// Run 的最终回复挂在该 Run 的最后一条已采纳 Turn 上）；没有这个 Task 时为空。
    pub fn task_turns(&self, task_id: &str) -> rusqlite::Result<Vec<PriorTurnRecord>> {
        let runs: Vec<TaskRunRow> = self
            .conn
            .prepare(
                "SELECT r.id, t.id, t.input, t.prompt_blob, r.output
                 FROM run r
                 JOIN turn t ON t.id = r.turn_id
                 WHERE r.task_id = ?1
                 ORDER BY r.rowid ASC",
            )?
            .query_map([task_id], |r| {
                Ok(TaskRunRow {
                    run_id: r.get(0)?,
                    turn_id: r.get(1)?,
                    input: r.get(2)?,
                    prompt_blob: r.get(3)?,
                    output: r.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut followups_stmt = self.conn.prepare(
            "SELECT t.id, t.input, t.prompt_blob
             FROM run_followup f
             JOIN turn t ON t.id = f.turn_id
             WHERE f.run_id = ?1 AND f.state = 'adopted'
             ORDER BY f.seq_in_run ASC",
        )?;
        let mut out = Vec::new();
        for TaskRunRow {
            run_id,
            turn_id,
            input,
            prompt_blob,
            output,
        } in runs
        {
            let adopted: Vec<(String, String, Option<String>)> = followups_stmt
                .query_map([&run_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<rusqlite::Result<_>>()?;
            if adopted.is_empty() {
                out.push(PriorTurnRecord {
                    turn_id,
                    input,
                    prompt_blob,
                    reply: output,
                });
                continue;
            }
            out.push(PriorTurnRecord {
                turn_id,
                input,
                prompt_blob,
                reply: None,
            });
            let last_idx = adopted.len() - 1;
            for (idx, (ft_id, ft_input, ft_prompt_blob)) in adopted.into_iter().enumerate() {
                out.push(PriorTurnRecord {
                    turn_id: ft_id,
                    input: ft_input,
                    prompt_blob: ft_prompt_blob,
                    reply: if idx == last_idx {
                        output.clone()
                    } else {
                        None
                    },
                });
            }
        }
        Ok(out)
    }

    /// 在单个事务内向指定 Run 当前活动 Turn（最新已采纳追问 Turn，若无则为初始 `run.turn_id`）的 `turn_context`
    /// 动态追加规则文件记录（票 156、票 173）：
    /// - 原子核验 Run 尚未清理内容、按 `COALESCE(MAX(ordinal), 0) + 1` 分配顺序号；
    /// - 原子核验同 Run 全部 Turn 去重：同一 `path` 的 `ruleFile` 已存在 `sent` 行时不重复写入 `sent`，
    ///   已存在 `sent`/`notLoaded`/`missing` 行时不重复写入未加载／缺口行。
    ///
    /// 返回本次实际写入的条数。
    pub fn append_run_rule_context(
        &mut self,
        run_id: &str,
        records: &[ContextRecord],
    ) -> rusqlite::Result<usize> {
        if records.is_empty() {
            return Ok(0);
        }
        let tx = self.conn.transaction()?;
        let row: Option<(String, Option<i64>)> = tx
            .query_row(
                "SELECT turn_id, content_cleared_at FROM run WHERE id = ?1",
                [run_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((initial_turn_id, None)) = row else {
            return Ok(0);
        };
        let active_turn_id: String = tx
            .query_row(
                "SELECT turn_id FROM run_followup
                 WHERE run_id = ?1 AND state = 'adopted'
                 ORDER BY seq_in_run DESC LIMIT 1",
                [run_id],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(initial_turn_id);
        let inserted = append_rule_context_in_tx(&tx, run_id, &active_turn_id, records)?;
        tx.commit()?;
        Ok(inserted)
    }

    /// 向指定 Run 内的明确 `turn_id`（例如已采纳的追问 Turn）追加动态命中的规则记录（票 173）。
    pub fn append_turn_rule_context(
        &mut self,
        run_id: &str,
        turn_id: &str,
        records: &[ContextRecord],
    ) -> rusqlite::Result<usize> {
        if records.is_empty() {
            return Ok(0);
        }
        let tx = self.conn.transaction()?;
        let cleared: Option<Option<i64>> = tx
            .query_row(
                "SELECT content_cleared_at FROM run WHERE id = ?1",
                [run_id],
                |r| r.get(0),
            )
            .optional()?;
        let Some(None) = cleared else {
            return Ok(0);
        };
        let inserted = append_rule_context_in_tx(&tx, run_id, turn_id, records)?;
        tx.commit()?;
        Ok(inserted)
    }
}

fn append_rule_context_in_tx(
    tx: &rusqlite::Transaction<'_>,
    run_id: &str,
    turn_id: &str,
    records: &[ContextRecord],
) -> rusqlite::Result<usize> {
    let mut next_ordinal: i64 = tx.query_row(
        "SELECT COALESCE(MAX(ordinal), 0) + 1 FROM turn_context WHERE turn_id = ?1",
        [turn_id],
        |r| r.get(0),
    )?;
    let mut inserted = 0usize;
    let sent_sql = format!(
        "SELECT EXISTS (
             SELECT 1 FROM turn_context
             WHERE turn_id IN ({RUN_TURNS_SQL}) AND role = 'ruleFile' AND path = ?2 AND state = 'sent'
         )"
    );
    let any_sql = format!(
        "SELECT EXISTS (
             SELECT 1 FROM turn_context
             WHERE turn_id IN ({RUN_TURNS_SQL}) AND role = 'ruleFile' AND path = ?2
               AND state IN ('sent', 'notLoaded', 'missing')
         )"
    );
    for record in records {
        if let Some(path) = record.path.as_deref() {
            let duplicate: bool = match &record.outcome {
                ContextOutcome::Sent { .. } => {
                    tx.query_row(&sent_sql, params![run_id, path], |r| r.get(0))?
                }
                _ => tx.query_row(&any_sql, params![run_id, path], |r| r.get(0))?,
            };
            if duplicate {
                continue;
            }
        }
        insert_context(tx, turn_id, next_ordinal, record)?;
        next_ordinal += 1;
        inserted += 1;
    }
    Ok(inserted)
}

/// 一次输入落到的 Session、Task 与 AgentInstance。
pub(super) struct Chain {
    pub session: String,
    pub task: String,
    pub agent: String,
}

/// 继续 `continuation` 所指的 Task（见模块说明）：沿用它的 Session 与同一 Provider 的 AgentInstance
/// （该 Provider 还没有参与过时为它新建一个）。支持同 Project 内跨未移除 Workspace 续作（票 148）；
/// 跨 Project 仍返回 [`AcceptError::TaskElsewhere`]。
pub(super) fn continued_chain(
    tx: &rusqlite::Transaction<'_>,
    continuation: Continuation<'_>,
    target_project_id: &str,
    provider: &str,
) -> Result<Chain, AcceptError> {
    let task = continuation.task_id;
    let session = task_session(tx, task, target_project_id)?;
    can_take_next_turn(tx, continuation).map_err(|refused| match refused {
        Refused::Store(e) => store_error(e),
        Refused::Why(why) => why,
    })?;
    let agent = agent_for(tx, task, provider).map_err(store_error)?;
    Ok(Chain {
        session,
        task: task.to_owned(),
        agent,
    })
}

/// Task 的 Session；Task 不存在或属于另一 Project 时不受理（票 148：允许同 Project 跨 Workspace 续作）。
fn task_session(
    tx: &rusqlite::Transaction<'_>,
    task: &str,
    target_project_id: &str,
) -> Result<String, AcceptError> {
    let (session, owner_project): (String, String) = tx
        .query_row(
            "SELECT session_id, project_id FROM task WHERE id = ?1",
            [task],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(store_error)?
        .ok_or(AcceptError::UnknownTask)?;
    if owner_project != target_project_id {
        return Err(AcceptError::TaskElsewhere);
    }
    Ok(session)
}

enum Refused {
    Store(rusqlite::Error),
    Why(AcceptError),
}

impl From<rusqlite::Error> for Refused {
    fn from(e: rusqlite::Error) -> Self {
        Refused::Store(e)
    }
}

/// Task 没有未结束的 Run 或活跃排队项，且最后一个已采纳 Turn 仍是准备历史时读到的那个。
fn can_take_next_turn(
    tx: &rusqlite::Transaction<'_>,
    continuation: Continuation<'_>,
) -> Result<(), Refused> {
    let task = continuation.task_id;
    let unfinished: Option<String> = tx
        .query_row(
            "SELECT id FROM run WHERE task_id = ?1 AND status IN ('accepted', 'running')",
            [task],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(run) = unfinished {
        return Err(Refused::Why(AcceptError::TaskBusy(run)));
    }
    let queued: Option<String> = tx
        .query_row(
            &format!(
                "SELECT id FROM run_queue WHERE task_id = ?1 AND {ACTIVE_QUEUE_STATES_SQL} LIMIT 1"
            ),
            [task],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(queue_id) = queued {
        return Err(Refused::Why(AcceptError::TaskBusy(queue_id)));
    }
    let latest_run: Option<(String, String)> = tx
        .query_row(
            "SELECT id, turn_id FROM run WHERE task_id = ?1 ORDER BY rowid DESC LIMIT 1",
            [task],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let last: Option<String> = match latest_run {
        Some((run_id, initial_turn_id)) => {
            let adopted: Option<String> = tx
                .query_row(
                    "SELECT turn_id FROM run_followup
                     WHERE run_id = ?1 AND state = 'adopted'
                     ORDER BY seq_in_run DESC LIMIT 1",
                    [&run_id],
                    |r| r.get(0),
                )
                .optional()?;
            Some(adopted.unwrap_or(initial_turn_id))
        }
        None => None,
    };
    match last.as_deref() == Some(continuation.last_turn) {
        true => Ok(()),
        false => Err(Refused::Why(AcceptError::TaskMoved)),
    }
}

/// Task 中该 Provider 的 AgentInstance；还没有时新建。
pub(super) fn agent_for(
    tx: &rusqlite::Transaction<'_>,
    task: &str,
    provider: &str,
) -> rusqlite::Result<String> {
    let found: Option<String> = tx
        .query_row(
            "SELECT id FROM agent_instance WHERE task_id = ?1 AND agent_provider = ?2
             ORDER BY rowid DESC LIMIT 1",
            [task, provider],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(agent) = found {
        return Ok(agent);
    }
    let agent = uuid::Uuid::now_v7().to_string();
    tx.execute(
        "INSERT INTO agent_instance (id, task_id, agent_provider, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![agent, task, provider, now_millis()],
    )?;
    Ok(agent)
}

/// 写下 Turn 的上下文记录，并把门控决定绑定到它。
pub(super) fn record_turn(
    tx: &rusqlite::Transaction<'_>,
    turn_id: &str,
    workspace_id: &str,
    turn: &TurnInput<'_>,
) -> Result<(), AcceptError> {
    for (ordinal, record) in (1..).zip(turn.context) {
        insert_context(tx, turn_id, ordinal, record).map_err(store_error)?;
    }
    if let Some(decision) = turn.gate_decision {
        let bound = tx
            .execute(
                "UPDATE buffer_decision SET turn_id = ?1
                 WHERE id = ?2 AND workspace_id = ?3 AND occasion = 'sendTask'
                   AND choice IN ('save', 'diskOnly') AND turn_id IS NULL AND turn_erased_at IS NULL",
                params![turn_id, decision, workspace_id],
            )
            .map_err(store_error)?;
        if bound == 0 {
            return Err(AcceptError::GateDecision);
        }
    }
    Ok(())
}

fn insert_context(
    tx: &rusqlite::Transaction<'_>,
    turn_id: &str,
    ordinal: i64,
    record: &ContextRecord,
) -> rusqlite::Result<()> {
    let (state, snapshot, truncated, detail) = outcome_columns(&record.outcome);
    if let Some(blob) = snapshot {
        insert_blob(tx, blob, now_millis())?;
    }
    let version = record.version.as_ref();
    let lines = record.lines.as_ref();
    tx.execute(
        "INSERT INTO turn_context (turn_id, ordinal, role, workspace_id, path, start_line, end_line, sha256, size,
             state, snapshot_blob, truncated, detail, trigger_path)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        params![
            turn_id,
            ordinal,
            enum_text(&record.role),
            record.workspace_id,
            record.path,
            lines.map(|l| l.start),
            lines.map(|l| l.end),
            version.map(|v| &v.sha256),
            version.map(|v| v.size),
            state,
            snapshot.map(BlobRef::id),
            truncated,
            detail,
            record.trigger_path
        ],
    )?;
    Ok(())
}

/// 结果与列：状态、快照、是否截断、原因。
fn outcome_columns(
    outcome: &ContextOutcome,
) -> (&'static str, Option<&BlobRef>, Option<bool>, Option<&str>) {
    match outcome {
        ContextOutcome::Sent {
            snapshot,
            truncated,
        } => ("sent", Some(snapshot), Some(*truncated), None),
        ContextOutcome::Read => ("read", None, None, None),
        ContextOutcome::NotLoaded(reason) => ("notLoaded", None, None, Some(reason)),
        ContextOutcome::Absent => ("absent", None, None, None),
        ContextOutcome::Missing(reason) => ("missing", None, None, Some(reason)),
    }
}

/// 核对继续某 Task 的基本前置（Task 属于目标 Project、无未结束 Run 或活跃队列项、最新 Turn 匹配），返回 `session_id`。
pub(super) fn validate_task_for_next_turn(
    tx: &rusqlite::Transaction<'_>,
    continuation: Continuation<'_>,
    target_project_id: &str,
) -> Result<String, AcceptError> {
    let session = task_session(tx, continuation.task_id, target_project_id)?;
    can_take_next_turn(tx, continuation).map_err(|refused| match refused {
        Refused::Store(e) => store_error(e),
        Refused::Why(why) => why,
    })?;
    Ok(session)
}

/// 按 `turn_id` 读取 Turn 视图及其上下文记录（供主 Turn 与追加 Turn 共用，票 173）。
pub(super) fn turn_view_for_turn_id(
    conn: &rusqlite::Connection,
    turn_id: &str,
) -> rusqlite::Result<TurnView> {
    let (id, prompt, choice): (String, Option<String>, Option<String>) = conn.query_row(
        "SELECT t.id, t.prompt_blob, (SELECT choice FROM buffer_decision d WHERE d.turn_id = t.id)
             FROM turn t WHERE t.id = ?1",
        [turn_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let context = match prompt {
        Some(_) => Some(context_items(conn, &id)?),
        None => None,
    };
    Ok(TurnView {
        gate_choice: choice.map(|c| parse_enum(&c)).transpose()?,
        id,
        context,
    })
}

/// 触发 `run_id` 的 Turn 及其上下文记录。没有交给 Provider 的用户消息记录的 Turn 早于票 60：上下文未记录。
pub(super) fn turn_view(conn: &rusqlite::Connection, run_id: &str) -> rusqlite::Result<TurnView> {
    let turn_id: String =
        conn.query_row("SELECT turn_id FROM run WHERE id = ?1", [run_id], |r| {
            r.get(0)
        })?;
    turn_view_for_turn_id(conn, &turn_id)
}

fn context_items(conn: &rusqlite::Connection, turn_id: &str) -> rusqlite::Result<Vec<ContextItem>> {
    conn.prepare(
        "SELECT c.ordinal, c.role, c.path, c.start_line, c.end_line, c.sha256, c.size, c.state,
             c.snapshot_blob, b.byte_len, c.truncated, c.detail, c.workspace_id, w.root_path,
             c.trigger_path
         FROM turn_context c
         LEFT JOIN blob b ON b.id = c.snapshot_blob
         LEFT JOIN workspace w ON w.id = c.workspace_id
         WHERE c.turn_id = ?1 ORDER BY c.ordinal",
    )?
    .query_map([turn_id], context_row)?
    .collect()
}

fn context_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<ContextItem> {
    let workspace_id: Option<String> = r.get(12)?;
    let workspace_root: Option<String> = r.get(13)?;
    Ok(ContextItem {
        ordinal: r.get(0)?,
        role: parse_enum(&r.get::<_, String>(1)?)?,
        workspace_id,
        workspace_label: workspace_root.map(|root| super::terminals::workspace_label(&root)),
        path: r.get(2)?,
        lines: paired(r, 3, |start, end| LineRange { start, end })?,
        version: paired(r, 5, |sha256, size| FileVersion { sha256, size })?,
        state: state_columns(r)?,
        trigger_path: r.get(14)?,
    })
}

/// 成对的两列（从第 `at` 列起）：都有值时组成一项，都为空时为 None（表的 CHECK 保证二者同为空或同有值）。
fn paired<A: rusqlite::types::FromSql, B: rusqlite::types::FromSql, T>(
    r: &rusqlite::Row<'_>,
    at: usize,
    make: impl FnOnce(A, B) -> T,
) -> rusqlite::Result<Option<T>> {
    let first: Option<A> = r.get(at)?;
    let second: Option<B> = r.get(at + 1)?;
    Ok(first.zip(second).map(|(a, b)| make(a, b)))
}

/// 第 8–12 列：状态与快照、截断、原因。
fn state_columns(r: &rusqlite::Row<'_>) -> rusqlite::Result<ContextState> {
    let state: String = r.get(7)?;
    match state.as_str() {
        "sent" => sent_columns(r),
        "read" => Ok(ContextState::Read),
        "absent" => Ok(ContextState::Absent),
        other => reason_columns(r, other),
    }
}

/// 第 12 列：没有加载或读取失败的原因。
fn reason_columns(r: &rusqlite::Row<'_>, state: &str) -> rusqlite::Result<ContextState> {
    let reason = r.get(11)?;
    Ok(match state {
        "notLoaded" => ContextState::NotLoaded { reason },
        _ => ContextState::Missing { reason },
    })
}

/// 第 9–11 列：交给模型的快照、字节数与是否截断。
fn sent_columns(r: &rusqlite::Row<'_>) -> rusqlite::Result<ContextState> {
    Ok(ContextState::Sent {
        snapshot: r.get(8)?,
        bytes: r.get(9)?,
        truncated: r.get(10)?,
    })
}

#[cfg(test)]
mod tests;
