//! shell ToolCall 记录（票 03 来源关系、票 11 工具过程、票 19 写入顺序）。
//!
//! - 中继保存响应时登记它提出的工具调用（[`super::runs`] 的 `finish_attempt`）；ToolCall 只能登记已提出的调用，
//!   `proposed_by` 即提出它的 ModelRequest。
//! - 同一 Run 的同一 Provider 调用标识只登记一次：重复的请求被拒绝，命令不会执行第二次。
//! - 结束事实只能写一次；已结束的命令必须引用已落盘的完整输出 Blob。

use durio_protocol::app::{GrantedAccess, ToolCallState, ToolCallView};
use durio_protocol::supervisor::{ExecutionGrant, ProcessCollection};
use rusqlite::{Connection, ErrorCode, OptionalExtension, params};

use super::CoreStore;
use super::runs::insert_blob;
use crate::blob_store::BlobRef;
use crate::shared::now_millis;

/// 待登记的一次 ToolCall。
pub struct NewToolCall<'a> {
    pub run_id: &'a str,
    pub provider_call_id: &'a str,
    pub model_call_id: &'a str,
    pub tool: &'a str,
    pub command: &'a str,
    pub workspace_root: &'a str,
    pub executor: &'a str,
    pub proposed_by: &'a str,
}

#[derive(Debug)]
pub enum RegisterError {
    /// 同一 Run 已登记过这个调用；不再执行。
    Duplicate,
    Store(rusqlite::Error),
}

/// ToolCall 的结束状态（只有结束状态能写入；`running` 只在登记时出现）。Provider 是否请求过停止
/// 另记（[`ToolCallEnd::stop_requested`]），不改变这里的实际结局。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolEnd {
    /// 命令已结束；被信号终止时 `signal` 为信号值，`exit_code` 为 128＋信号值。
    Exited {
        exit_code: i32,
        signal: Option<i32>,
    },
    NotStarted {
        detail: String,
    },
    Unknown {
        detail: String,
    },
}

/// 一次 ToolCall 的结束事实。`output` 必须在 Exited 时给出（schema 强制）。
pub struct ToolCallEnd<'a> {
    pub git_effects: Option<&'a durio_protocol::git_effects::ToolGitEffects>,
    pub state: &'a ToolEnd,
    pub output: Option<&'a BlobRef>,
    /// Provider 是否请求过停止（与实际结局无关）。
    pub stop_requested: bool,
    /// 宿主为何要求停止它（票 59；与实际结局无关）。
    pub host_stop: Option<&'a str>,
    /// 命令进程组的组长与收束结果；命令没有交给监督器时为 None。
    pub process: Option<(Option<u32>, &'a ProcessCollection)>,
}

/// 首个携带 ToolCall 结果的模型调用：它的第一次 Attempt 与请求记录 Blob。
pub struct ResultRequest {
    pub model_request_id: String,
    pub attempt_id: String,
    pub request_blob: String,
}

/// 读取 ToolCall 原始记录所需的引用：完整输出 Blob，以及首个携带结果的请求的第一次 Attempt。
pub struct ToolCallBlobs {
    pub model_call_id: String,
    pub output_blob: Option<String>,
    pub result_request: Option<ResultRequest>,
}

pub(super) fn mark_tool_handoff(
    conn: &Connection,
    tool_call_id: &str,
    handed: bool,
) -> rusqlite::Result<usize> {
    conn.execute(
        "UPDATE tool_call SET handed_over_at = CASE WHEN ?2 THEN ?3 END
         WHERE id = ?1 AND state = 'running'",
        params![tool_call_id, handed, now_millis()],
    )
}

impl CoreStore {
    /// 提出该调用的 ModelRequest；中继尚未保存那次响应时为 None。
    #[cfg(test)]
    pub fn proposal(&self, run_id: &str, model_call_id: &str) -> rusqlite::Result<Option<String>> {
        self.conn
            .query_row(
                "SELECT model_request_id FROM tool_call_proposal WHERE run_id = ?1 AND model_call_id = ?2",
                [run_id, model_call_id],
                |r| r.get(0),
            )
            .optional()
    }

    /// 该 Run 截至目前已登记的最大 `model_request.seq`（尚无模型请求时为 0；票 172 恢复期漂移边界核对用）。
    pub fn latest_model_request_seq(&self, run_id: &str) -> rusqlite::Result<i64> {
        self.conn.query_row(
            "SELECT coalesce(max(seq), 0) FROM model_request WHERE run_id = ?1",
            [run_id],
            |r| r.get(0),
        )
    }

    /// 提出该调用的 ModelRequest 及其单调序号；中继尚未保存那次响应时为 None（票 172）。
    pub fn proposal_with_seq(
        &self,
        run_id: &str,
        model_call_id: &str,
    ) -> rusqlite::Result<Option<(String, i64)>> {
        self.conn
            .query_row(
                "SELECT p.model_request_id, m.seq
                 FROM tool_call_proposal p
                 JOIN model_request m ON m.id = p.model_request_id
                 WHERE p.run_id = ?1 AND p.model_call_id = ?2",
                [run_id, model_call_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
    }

    /// 执行前登记 ToolCall（状态 running）。返回其身份。
    pub fn register_tool_call(&mut self, new: &NewToolCall<'_>) -> Result<String, RegisterError> {
        let tx = self.conn.transaction().map_err(RegisterError::Store)?;
        let seq: i64 = tx
            .query_row(
                "SELECT coalesce(max(seq), 0) + 1 FROM tool_call WHERE run_id = ?1",
                [new.run_id],
                |r| r.get(0),
            )
            .map_err(RegisterError::Store)?;
        let id = uuid::Uuid::now_v7().to_string();
        let inserted = tx.execute(
            "INSERT INTO tool_call (id, run_id, seq, provider_call_id, model_call_id, tool, command,
                workspace_root, executor, proposed_by, state, requested_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'running', ?11)",
            params![
                id,
                new.run_id,
                seq,
                new.provider_call_id,
                new.model_call_id,
                new.tool,
                new.command,
                new.workspace_root,
                new.executor,
                new.proposed_by,
                now_millis()
            ],
        );
        match inserted {
            Err(rusqlite::Error::SqliteFailure(e, _))
                if e.code == ErrorCode::ConstraintViolation
                    && e.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE =>
            {
                return Err(RegisterError::Duplicate);
            }
            other => other.map_err(RegisterError::Store)?,
        };
        tx.commit().map_err(RegisterError::Store)?;
        Ok(id)
    }

    /// 记下执行该命令的执行监督器进程、宿主为它下发的有效授权，以及授权中默认范围之外的部分及其来源（执行身份）。
    pub fn set_tool_call_executor(
        &mut self,
        tool_call_id: &str,
        pid: u32,
        grant: &ExecutionGrant,
        access: &[GrantedAccess],
    ) -> rusqlite::Result<()> {
        let grant = serde_json::to_string(grant).expect("授权可序列化");
        let access = serde_json::to_string(access).expect("补充授权可序列化");
        self.conn.execute(
            "UPDATE tool_call SET supervisor_pid = ?2, execution_grant = ?3, access_sources = ?4
             WHERE id = ?1",
            params![tool_call_id, pid, grant, access],
        )?;
        Ok(())
    }

    /// 票 72：命令交给执行监督器之前记下交出（`handed` 为 false 时清除：暂停而没有交出）；只对执行中的 ToolCall。
    pub fn mark_tool_handed_over(
        &mut self,
        tool_call_id: &str,
        handed: bool,
    ) -> rusqlite::Result<()> {
        mark_tool_handoff(&self.conn, tool_call_id, handed).map(drop)
    }

    /// 票 72：启动回报到达：记下命令进程的组长与它的启动时刻（微秒；读不到为 None）；只对执行中的 ToolCall。
    pub fn set_tool_call_process(
        &mut self,
        tool_call_id: &str,
        leader: u32,
        started_micros: Option<u64>,
    ) -> rusqlite::Result<()> {
        write_process(
            &self.conn,
            "UPDATE tool_call SET process_leader = ?2, process_started = ?3
             WHERE id = ?1 AND state = 'running'",
            tool_call_id,
            (leader, started_micros),
        )
    }

    /// 记录 ToolCall 的结束事实；只对执行中的 ToolCall 生效，未生效时报错（结果不得冒充已记录）。
    pub fn finish_tool_call(
        &mut self,
        tool_call_id: &str,
        end: &ToolCallEnd<'_>,
    ) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        finish_call(&tx, tool_call_id, end, now_millis())?;
        tx.commit()
    }

    /// 收束未确认的 ToolCall 后来核对的结果（票 59）：只改写仍未确认的那一项。
    pub fn settle_tool_collection(
        &mut self,
        tool_call_id: &str,
        collection: &ProcessCollection,
    ) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE tool_call SET collection = ?2
             WHERE id = ?1 AND json_extract(collection, '$.state') = 'pending'",
            params![tool_call_id, collection_json(collection)],
        )?;
        Ok(())
    }

    /// 该 Run 中按 Provider 调用标识找到的 ToolCall 已记录的完整输出 Blob：ToolCall 结束时的输出，以及文件工具各步
    /// 已记录的输出（票 61）。没有这个 ToolCall 时为 None；还没有记录任何输出时为空。
    pub fn recorded_tool_output(
        &self,
        run_id: &str,
        provider_call_id: &str,
    ) -> rusqlite::Result<Option<Vec<String>>> {
        let found: Option<(String, Option<String>)> = self
            .conn
            .query_row(
                "SELECT id, CASE WHEN state = 'running' THEN NULL ELSE output_blob END
                 FROM tool_call WHERE run_id = ?1 AND provider_call_id = ?2",
                [run_id, provider_call_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((tool_call_id, output)) = found else {
            return Ok(None);
        };
        let mut outputs: Vec<String> = self
            .conn
            .prepare(
                "SELECT output_blob FROM tool_step
                 WHERE tool_call_id = ?1 AND state <> 'running' AND output_blob IS NOT NULL",
            )?
            .query_map([&tool_call_id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        outputs.extend(output);
        outputs.sort();
        outputs.dedup();
        Ok(Some(outputs))
    }

    pub fn tool_call_blobs(&self, tool_call_id: &str) -> rusqlite::Result<Option<ToolCallBlobs>> {
        self.conn
            .query_row(
                "SELECT t.model_call_id, t.output_blob, t.result_request_id, a.id, a.request_blob
                 FROM tool_call t
                 LEFT JOIN attempt a ON a.model_request_id = t.result_request_id AND a.attempt_no = 1
                 WHERE t.id = ?1",
                [tool_call_id],
                |r| {
                    let request: Option<String> = r.get(2)?;
                    let attempt: Option<(String, String)> =
                        r.get::<_, Option<String>>(3)?.zip(r.get::<_, Option<String>>(4)?);
                    Ok(ToolCallBlobs {
                        model_call_id: r.get(0)?,
                        output_blob: r.get(1)?,
                        result_request: request.zip(attempt).map(
                            |(model_request_id, (attempt_id, request_blob))| ResultRequest {
                                model_request_id,
                                attempt_id,
                                request_blob,
                            },
                        ),
                    })
                },
            )
            .optional()
    }
}

/// 在事务内记下 ToolCall 的结束事实（完整输出 Blob 一并登记）；只对执行中的 ToolCall 生效，否则报错。
pub(super) fn finish_call(
    tx: &rusqlite::Transaction<'_>,
    tool_call_id: &str,
    end: &ToolCallEnd<'_>,
    now: i64,
) -> rusqlite::Result<()> {
    if let Some(output) = end.output {
        insert_blob(tx, output, now)?;
    }
    let (state, exit_code, signal, detail) = state_columns(end.state);
    let changed = tx.execute(
        "UPDATE tool_call SET state = ?2, exit_code = ?3, signal = ?4, detail = ?5, output_blob = ?6,
            ended_at = ?7, stop_requested = ?8, host_stop = ?9, process_leader = ?10, collection = ?11,
            git_effects = ?12
         WHERE id = ?1 AND state = 'running'",
        params![
            tool_call_id,
            state,
            exit_code,
            signal,
            detail,
            end.output.map(BlobRef::id),
            now,
            end.stop_requested,
            end.host_stop,
            end.process.and_then(|(leader, _)| leader),
            end.process.map(|(_, collection)| collection_json(collection)),
            super::git_effects::record(tx, tool_call_id, end.git_effects)?,
        ],
    )?;
    if changed != 1 {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    }
    Ok(())
}

/// 票 72：按 `sql`（参数：身份、组长、启动时刻）记下命令进程的组长与它的启动时刻（微秒）。
pub(super) fn write_process(
    conn: &rusqlite::Connection,
    sql: &str,
    id: &str,
    (leader, started_micros): (u32, Option<u64>),
) -> rusqlite::Result<()> {
    conn.execute(sql, params![id, leader, started_micros.map(|s| s as i64)])?;
    Ok(())
}

fn collection_json(collection: &ProcessCollection) -> String {
    serde_json::to_string(collection).expect("收束结果可序列化")
}

/// 该 Run 的 ToolCall，按序号。
pub(super) fn tool_calls(
    conn: &rusqlite::Connection,
    run_id: &str,
) -> rusqlite::Result<Vec<ToolCallView>> {
    conn.prepare(
        "SELECT t.id, t.provider_call_id, t.model_call_id, t.tool, t.command, t.workspace_root,
            t.executor, t.proposed_by, t.seq, t.supervisor_pid, t.result_request_id, t.state,
            t.exit_code, t.detail, t.requested_at, t.ended_at, b.byte_len, t.signal, t.stop_requested,
            t.execution_grant, t.access_sources, t.host_stop, t.process_leader, t.collection, p.fact, t.git_effects
         FROM tool_call t LEFT JOIN blob b ON b.id = t.output_blob
         LEFT JOIN recovery_process_release_fact p ON p.kind = 'toolCall' AND p.holder_id = t.id
         WHERE t.run_id = ?1 ORDER BY t.seq",
    )?
    .query_map([run_id], tool_call_row)?
    .collect()
}

fn tool_call_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<ToolCallView> {
    let [id, provider_call_id, model_call_id, tool] = texts(r, 0)?;
    let [command, workspace_root, executor, proposed_by] = texts(r, 4)?;
    let (seq, supervisor_pid, result_request_id) = links(r)?;
    let (requested_at, ended_at, output_bytes) = timing(r)?;
    let (stop_requested, host_stop, process_leader, collection, user_release) = stop_columns(r)?;
    let (grant, access) = authorization_columns(r)?;
    Ok(ToolCallView {
        id,
        seq,
        provider_call_id,
        model_call_id,
        tool,
        command,
        workspace_root,
        executor,
        supervisor_pid,
        grant,
        access,
        proposed_by,
        result_request_id,
        state: state_column(r)?,
        stop_requested,
        host_stop,
        process_leader,
        collection,
        user_release,
        git_effects: json_column(r, 25)?,
        requested_at,
        ended_at,
        output_bytes,
    })
}

fn authorization_columns(
    r: &rusqlite::Row<'_>,
) -> rusqlite::Result<(Option<ExecutionGrant>, Vec<GrantedAccess>)> {
    Ok((
        json_column(r, 19)?,
        json_column::<Vec<GrantedAccess>>(r, 20)?.unwrap_or_default(),
    ))
}

/// 第 18 列与第 21–24 列：Provider 停止、宿主停止、组长、原 OS 收束与独立用户裁定。
type StopColumns = (
    bool,
    Option<String>,
    Option<u32>,
    Option<ProcessCollection>,
    Option<durio_protocol::recovery::UserProcessRelease>,
);

fn stop_columns(r: &rusqlite::Row<'_>) -> rusqlite::Result<StopColumns> {
    Ok((
        r.get(18)?,
        r.get(21)?,
        r.get(22)?,
        json_column(r, 23)?,
        json_column(r, 24)?,
    ))
}

/// 自第 `at` 列起的 4 个文本列。
fn texts(r: &rusqlite::Row<'_>, at: usize) -> rusqlite::Result<[String; 4]> {
    Ok([r.get(at)?, r.get(at + 1)?, r.get(at + 2)?, r.get(at + 3)?])
}

/// 第 8–10 列：序号、执行监督器进程、首个携带结果的模型调用。
fn links(r: &rusqlite::Row<'_>) -> rusqlite::Result<(i64, Option<u32>, Option<String>)> {
    Ok((r.get(8)?, r.get(9)?, r.get(10)?))
}

/// 第 11–13 列与第 17 列：状态、退出码、说明、信号。
fn state_column(r: &rusqlite::Row<'_>) -> rusqlite::Result<ToolCallState> {
    parse_state(r.get(11)?, (r.get(12)?, r.get(17)?), r.get(13)?)
}

/// 第 19 列：执行该命令的有效授权；第 20 列：其中默认范围之外的部分及来源（均为 JSON，没有时为 None）。
fn json_column<T: serde::de::DeserializeOwned>(
    r: &rusqlite::Row<'_>,
    at: usize,
) -> rusqlite::Result<Option<T>> {
    let Some(json) = r.get::<_, Option<String>>(at)? else {
        return Ok(None);
    };
    serde_json::from_str(&json).map(Some).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(at, rusqlite::types::Type::Text, Box::new(e))
    })
}

/// 第 14–16 列：登记与结束时间、完整输出字节数。
fn timing(r: &rusqlite::Row<'_>) -> rusqlite::Result<(i64, Option<i64>, Option<i64>)> {
    Ok((r.get(14)?, r.get(15)?, r.get(16)?))
}

/// 本次请求首次交给模型的 ToolCall 结果。
pub(super) fn source_tool_calls(
    conn: &rusqlite::Connection,
    model_request_id: &str,
) -> rusqlite::Result<Vec<String>> {
    conn.prepare("SELECT id FROM tool_call WHERE result_request_id = ?1 ORDER BY seq")?
        .query_map([model_request_id], |r| r.get(0))?
        .collect()
}

/// 中继登记模型请求时：请求里每个工具结果都必须对应本 Run 已记录结束的 ToolCall；
/// 首次携带的结果记下这次请求。返回未记录结果的调用标识（不得发送该请求）。
pub(super) fn link_tool_results(
    tx: &rusqlite::Transaction<'_>,
    run_id: &str,
    model_request_id: &str,
    model_call_ids: &[String],
) -> rusqlite::Result<Option<String>> {
    for call_id in model_call_ids {
        let recorded: Option<bool> = tx
            .query_row(
                "SELECT state <> 'running' FROM tool_call WHERE run_id = ?1 AND model_call_id = ?2",
                [run_id, call_id],
                |r| r.get(0),
            )
            .optional()?;
        if recorded != Some(true) {
            return Ok(Some(call_id.clone()));
        }
        tx.execute(
            "UPDATE tool_call SET result_request_id = ?3
             WHERE run_id = ?1 AND model_call_id = ?2 AND result_request_id IS NULL",
            params![run_id, call_id, model_request_id],
        )?;
    }
    Ok(None)
}

/// 中继保存响应时登记它提出的工具调用。
pub(super) fn record_proposals(
    tx: &rusqlite::Transaction<'_>,
    attempt_id: &str,
    model_call_ids: &[String],
) -> rusqlite::Result<()> {
    for call_id in model_call_ids {
        tx.execute(
            "INSERT OR IGNORE INTO tool_call_proposal (run_id, model_call_id, model_request_id)
             SELECT m.run_id, ?2, m.id FROM attempt a JOIN model_request m ON m.id = a.model_request_id
             WHERE a.id = ?1",
            params![attempt_id, call_id],
        )?;
    }
    Ok(())
}

/// 结束状态写入核心库的列值：状态、退出码、信号、说明。
pub(super) type EndColumns<'a> = (&'static str, Option<i32>, Option<i32>, Option<&'a str>);
pub(super) fn state_columns(state: &ToolEnd) -> EndColumns<'_> {
    match state {
        ToolEnd::Exited { exit_code, signal } => ("exited", Some(*exit_code), *signal, None),
        ToolEnd::NotStarted { detail } => ("notStarted", None, None, Some(detail)),
        ToolEnd::Unknown { detail } => ("unknown", None, None, Some(detail)),
    }
}

fn parse_state(
    state: String,
    (exit_code, signal): (Option<i32>, Option<i32>),
    detail: Option<String>,
) -> rusqlite::Result<ToolCallState> {
    // schema 的 CHECK 保证退出码、信号与说明按状态成对出现。
    Ok(match (state.as_str(), exit_code, detail) {
        ("running", ..) => ToolCallState::Running,
        ("exited", Some(exit_code), _) => ToolCallState::Exited { exit_code, signal },
        ("notStarted", _, Some(detail)) => ToolCallState::NotStarted { detail },
        ("unknown", _, Some(detail)) => ToolCallState::Unknown { detail },
        _ => {
            return Err(rusqlite::Error::InvalidColumnName(format!(
                "tool_call.state={state}"
            )));
        }
    })
}
