//! Run 与 Trace 记录（票 03 身份层次、票 11 记录单位、票 19 写入顺序）。
//!
//! 一次已接受的输入在一个事务里登记 Session／Task／Turn／AgentInstance／Run（继续的目标沿用 Session／Task，
//! 见 [`super::turns`]）；事务提交即 Accepted。
//! 每次经中继的模型调用登记一条 ModelRequest 与它的 Attempt；Attempt 只能引用已落盘的 Blob。

use durio_protocol::app::{
    AttemptState, AttemptUsage, AttemptView, ModelParameters, ModelRequestView, ModelSource,
    ProviderBinding, ReportedUsage, RunDetail, RunFailureStage, RunPage, RunSelection, RunStatus,
    RunStopRequest, RunSummary, ToolCallView,
};
use rusqlite::{OptionalExtension, params};

use super::CoreStore;
use super::events::{CommandReceipt, insert_receipt};
use super::tools::{link_tool_results, record_proposals, source_tool_calls, tool_calls};
use super::turns::{self, Chain, TurnInput};
use crate::blob_store::BlobRef;
use crate::shared::now_millis;

/// 退出时仍活动或仍有未了结工具调用／模型尝试的一个 Run（票 138、票 73）。
/// 已完全结束的 Run 不会被逐个展开。
pub struct QuitWorkRun {
    pub run: RunSummary,
    pub tool_calls: Vec<ToolCallView>,
    pub attempts: Vec<(i64, AttemptView)>,
}

/// 属于某 Task 但仍处于收束未决状态（`collection.state = 'pending'` 且未解除登记）的非后台作业进程（票 174）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskUnsettledProcess {
    pub id: String,
    pub label: String,
    pub detail: String,
}

/// 「Run 未结束」的唯一 SQL 谓词（票 137）。
/// `run` 表的 CHECK 约束 `((status IN ('completed', 'failed', 'aborted')) = (ended_at IS NOT NULL))`
/// 保证 `status IN ('accepted', 'running')` 与 `ended_at IS NULL` 在所有合法记录中严格等价。
pub(super) fn run_unfinished(alias: &str) -> String {
    match alias {
        "" => "status IN ('accepted', 'running')".to_owned(),
        _ => format!("{alias}.status IN ('accepted', 'running')"),
    }
}

/// 待接受的一次输入。`run_id` 由调用方铸造，因为中继端点（Binding 的一部分）包含它。
pub struct NewRun<'a> {
    pub run_id: &'a str,
    pub workspace_id: &'a str,
    pub input: &'a str,
    pub binding: &'a ProviderBinding,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttemptIds {
    pub model_request_id: String,
    pub attempt_id: String,
    pub seq: i64,
}

/// 一次 Attempt 的结束事实。
pub struct AttemptEnd<'a> {
    pub state: AttemptState,
    pub http_status: Option<u16>,
    /// 服务商返回的 usage（最终报告与累计快照）。
    pub usage: &'a AttemptUsage,
    pub error: Option<&'a str>,
    /// 响应记录；保存失败或没有可保存内容时为 None。
    pub response: Option<&'a BlobRef>,
    /// 该响应提出的工具调用（模型协议里的 call_id）。只有响应记录已保存时才登记为提议。
    pub proposed_calls: &'a [String],
}

/// 登记模型调用失败的原因。
#[derive(Debug)]
pub enum BeginError {
    /// 请求携带的工具结果没有对应本 Run 已记录结束的 ToolCall：依赖它的请求不得发送。
    UnrecordedToolResult(String),
    Store(rusqlite::Error),
}

impl From<rusqlite::Error> for BeginError {
    fn from(e: rusqlite::Error) -> Self {
        BeginError::Store(e)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum AcceptError {
    UnknownWorkspace,
    /// 目标 Workspace 已从项目软移除（票 148）：拒绝发起或继续 Run。
    WorkspaceRemoved,
    /// 幂等键已被此前受理的命令占用（与之并发的同键提交）：调用方按回执重新核对。
    KeyTaken,
    /// 要继续的 Task 不存在。
    UnknownTask,
    /// 要继续的 Task 属于另一个 Project（票 148）。
    TaskElsewhere,
    /// 要继续的 Task 仍有未结束的 Run。
    TaskBusy(String),
    /// 要继续的 Task 在准备上下文期间又有了新的 Turn：历史已不是最新。
    TaskMoved,
    /// 门控决定不是本 Workspace 放行发送的决定，或已用于另一个 Turn。
    GateDecision,
    Store(String),
}

impl CoreStore {
    /// 在一个事务里登记本次输入的 Session／Task／Turn／AgentInstance／Run；提交返回即 Accepted。
    /// 测试用：产品的受理都带回执（[`Self::accept_run_once`]）。
    #[cfg(test)]
    pub fn accept_run(&mut self, new: NewRun<'_>) -> Result<RunSummary, AcceptError> {
        self.accept(new, &TurnInput::default(), None)
    }

    /// 在一个事务里登记本次输入的 Turn 与 Run（新目标另建 Session／Task／AgentInstance，继续的目标沿用它们，票 60）、
    /// 该 Turn 的上下文记录，并写下这次命令的回执（票 07）：提交返回即 Accepted，回执、Turn 与 Run 同时存在或
    /// 同时不存在。幂等键已被占用时什么都不写（[`AcceptError::KeyTaken`]）。
    pub fn accept_run_once(
        &mut self,
        new: NewRun<'_>,
        turn: &TurnInput<'_>,
        receipt: &CommandReceipt<'_>,
    ) -> Result<RunSummary, AcceptError> {
        self.accept(new, turn, Some(receipt))
    }

    fn accept(
        &mut self,
        new: NewRun<'_>,
        turn: &TurnInput<'_>,
        receipt: Option<&CommandReceipt<'_>>,
    ) -> Result<RunSummary, AcceptError> {
        let tx = self.conn.transaction().map_err(store_error)?;
        let summary = accept_in(&tx, &new, turn, receipt)?;
        tx.commit().map_err(store_error)?;
        Ok(summary)
    }

    /// Provider 开始执行；只从 Accepted 前进。
    pub fn mark_run_running(&mut self, run_id: &str) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE run SET status = 'running' WHERE id = ?1 AND status = 'accepted'",
            [run_id],
        )?;
        Ok(())
    }

    /// 记录 Run 的结束状态；已结束的 Run 保持第一次记录的结果。
    pub fn finish_run(
        &mut self,
        run_id: &str,
        status: &RunStatus,
        output: Option<&str>,
    ) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        let (state, stage, detail) = status_columns(status);
        let unfinished = run_unfinished("");
        let changed = tx.execute(
            &format!(
                "UPDATE run SET status = ?2, failure_stage = ?3, status_detail = ?4, output = ?5, ended_at = ?6
                 WHERE id = ?1 AND {unfinished}"
            ),
            params![run_id, state, stage, detail, output, now_millis()],
        )?;
        if changed == 1 {
            super::fts::sync_run_output(&tx, run_id)?;
        }
        tx.commit()
    }

    /// 记下用户的停止请求（票 59）：只对尚未结束、尚未请求过停止的 Run 生效；它尚未结束的暂停同一事务里以 stopped
    /// 结束。返回是否记下。
    pub fn request_run_stop(&mut self, run_id: &str, reason: &str) -> rusqlite::Result<bool> {
        let tx = self.conn.transaction()?;
        let now = now_millis();
        let unfinished = run_unfinished("");
        let changed = tx.execute(
            &format!(
                "UPDATE run SET stop_requested_at = ?3, stop_reason = ?2
                 WHERE id = ?1 AND stop_requested_at IS NULL AND {unfinished}"
            ),
            params![run_id, reason, now],
        )?;
        // 停止结束暂停（票 58）：同一事务，不留下「已请求停止、暂停仍未结束」的记录。
        if changed == 1 {
            tx.execute(
                "UPDATE run_pause SET ended_at = ?2, end_kind = ?3 WHERE run_id = ?1 AND ended_at IS NULL",
                params![run_id, now, enum_text(&super::PauseEnd::Stopped)],
            )?;
        }
        tx.commit()?;
        Ok(changed == 1)
    }

    /// 记录 Trace 缺口；保留第一次发现的原因。
    pub fn record_trace_gap(&mut self, run_id: &str, detail: &str) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE run SET trace_gap = ?2 WHERE id = ?1 AND trace_gap IS NULL",
            params![run_id, detail],
        )?;
        Ok(())
    }

    /// 把尚未结束的 Run 一并记为失败，返回受影响的 Run。
    pub fn fail_unfinished_runs(
        &mut self,
        stage: RunFailureStage,
        detail: &str,
    ) -> rusqlite::Result<Vec<String>> {
        let tx = self.conn.transaction()?;
        let unfinished = run_unfinished("");
        let ids: Vec<String> = tx
            .prepare(&format!("SELECT id FROM run WHERE {unfinished}"))?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        tx.execute(
            &format!(
                "UPDATE run SET status = 'failed', failure_stage = ?1, status_detail = ?2, ended_at = ?3
                 WHERE {unfinished}"
            ),
            params![enum_text(&stage), detail, now_millis()],
        )?;
        for run_id in &ids {
            super::fts::sync_run_output(&tx, run_id)?;
        }
        tx.commit()?;
        Ok(ids)
    }

    /// 登记一次模型调用及其第一次 Attempt。请求记录必须已落盘（[`BlobRef`]）。`tool_results` 是请求携带的
    /// 工具结果的调用标识：每个都须是本 Run 已记录结束的 ToolCall，否则整个登记不生效。
    pub fn begin_attempt(
        &mut self,
        run_id: &str,
        method: &str,
        path: &str,
        request: &BlobRef,
        tool_results: &[String],
    ) -> Result<AttemptIds, BeginError> {
        let tx = self.conn.transaction()?;
        let now = now_millis();
        insert_blob(&tx, request, now)?;
        let seq: i64 = tx.query_row(
            "SELECT coalesce(max(seq), 0) + 1 FROM model_request WHERE run_id = ?1",
            [run_id],
            |r| r.get(0),
        )?;
        let ids = AttemptIds {
            model_request_id: uuid::Uuid::now_v7().to_string(),
            attempt_id: uuid::Uuid::now_v7().to_string(),
            seq,
        };
        tx.execute(
            "INSERT INTO model_request (id, run_id, seq, purpose, created_at) VALUES (?1, ?2, ?3, 'agent', ?4)",
            params![ids.model_request_id, run_id, seq, now],
        )?;
        tx.execute(
            "INSERT INTO attempt (id, model_request_id, attempt_no, method, path, state, request_blob, recorded_at)
             VALUES (?1, ?2, 1, ?3, ?4, 'inFlight', ?5, ?6)",
            params![ids.attempt_id, ids.model_request_id, method, path, request.id(), now],
        )?;
        if let Some(call_id) = link_tool_results(&tx, run_id, &ids.model_request_id, tool_results)?
        {
            return Err(BeginError::UnrecordedToolResult(call_id));
        }
        tx.commit()?;
        Ok(ids)
    }

    /// 登记同一模型调用的下一次 Attempt。实际请求沿用，新的记录按该次发送已知的凭证脱敏。
    pub fn retry_attempt(
        &mut self,
        model_request_id: &str,
        path: &str,
        request: &BlobRef,
    ) -> Result<AttemptIds, BeginError> {
        let tx = self.conn.transaction()?;
        let now = now_millis();
        insert_blob(&tx, request, now)?;
        let (seq, attempt_no, method) = tx.query_row(
            "SELECT q.seq, a.attempt_no + 1, a.method
             FROM model_request q JOIN attempt a ON a.model_request_id = q.id
             WHERE q.id = ?1 ORDER BY a.attempt_no DESC LIMIT 1",
            [model_request_id],
            next_attempt,
        )?;
        let attempt_id = uuid::Uuid::now_v7().to_string();
        tx.execute(
            "INSERT INTO attempt (id, model_request_id, attempt_no, method, path, state, request_blob, recorded_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 'inFlight', ?6, ?7)",
            params![attempt_id, model_request_id, attempt_no, method, path, request.id(), now],
        )?;
        tx.commit()?;
        Ok(AttemptIds {
            model_request_id: model_request_id.to_owned(),
            attempt_id,
            seq,
        })
    }

    /// 中继已判定交出该 Attempt。发送时刻、非秘密凭证版本和当时的价格簿修订号一起入账。
    pub fn mark_attempt_sent(
        &mut self,
        attempt_id: &str,
        credential_version: &str,
    ) -> rusqlite::Result<()> {
        let marked = self.conn.execute(
            "UPDATE attempt SET sent_at = ?2, credential_version = ?3, price_book_revision = book.revision
             FROM price_book_clock book
             WHERE attempt.id = ?1 AND sent_at IS NULL AND state = 'inFlight' AND abandoned_at IS NULL",
            params![attempt_id, now_millis(), credential_version],
        )?;
        if marked == 1 {
            Ok(())
        } else {
            Err(rusqlite::Error::QueryReturnedNoRows)
        }
    }

    /// 记录 Attempt 的结束事实；只对进行中的 Attempt 生效。所属 Run 的内容已在其间清理时，响应记为与请求一样
    /// 已清空（评审修复 P-3：清理先把请求改指空内容），错误说明也不写回（已定 T1），结局与用量照记。
    pub fn finish_attempt(
        &mut self,
        attempt_id: &str,
        end: &AttemptEnd<'_>,
    ) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        let now = now_millis();
        if let Some(response) = end.response {
            insert_blob(&tx, response, now)?;
        }
        let (last, snap) = (
            usage_params(end.usage.final_report.as_ref()),
            usage_params(end.usage.snapshot.as_ref()),
        );
        tx.execute(
            "UPDATE attempt SET state = ?2, http_status = ?3, ended_at = ?4,
                response_blob = iif(?5 IS NOT NULL AND (SELECT r.content_cleared_at IS NOT NULL FROM run r
                  JOIN model_request m ON m.run_id = r.id WHERE m.id = attempt.model_request_id), request_blob, ?5),
                error = iif(?6 IS NOT NULL AND (SELECT r.content_cleared_at IS NOT NULL FROM run r
                  JOIN model_request m ON m.run_id = r.id WHERE m.id = attempt.model_request_id), ?22, ?6),
                usage_raw = ?7, usage_source = ?8, input_tokens = ?9, cached_input_tokens = ?10,
                output_tokens = ?11, reasoning_tokens = ?12, total_tokens = ?13,
                snapshot_raw = ?14, snapshot_source = ?15, snapshot_input_tokens = ?16,
                snapshot_cached_input_tokens = ?17, snapshot_output_tokens = ?18,
                snapshot_reasoning_tokens = ?19, snapshot_total_tokens = ?20, late_usage = ?21
             WHERE id = ?1 AND state = 'inFlight' AND abandoned_at IS NULL",
            params![
                attempt_id,
                enum_text(&end.state),
                end.http_status,
                now,
                end.response.map(BlobRef::id),
                end.error,
                last.0,
                last.1,
                last.2[0],
                last.2[1],
                last.2[2],
                last.2[3],
                last.2[4],
                snap.0,
                snap.1,
                snap.2[0],
                snap.2[1],
                snap.2[2],
                snap.2[3],
                snap.2[4],
                end.usage.late.as_ref().map(json::<ReportedUsage>),
                super::CLEARED_INPUT
            ],
        )?;
        // 提议以已保存的响应记录为依据：响应没能保存时不登记，ToolCall 不能以它为依据执行。
        if end.response.is_some() {
            record_proposals(&tx, attempt_id, end.proposed_calls)?;
        }
        tx.commit()
    }

    /// 票 71（Q2）：上次进程留下的进行中 Attempt 记为未记录；返回本次记下的 Attempt。
    pub fn abandon_attempts_left_by_last_run(&mut self) -> rusqlite::Result<Vec<String>> {
        let tx = self.conn.transaction()?;
        let ids: Vec<String> = tx
            .prepare("SELECT id FROM attempt WHERE state = 'inFlight' AND abandoned_at IS NULL")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        tx.execute(
            "UPDATE attempt SET abandoned_at = ?1 WHERE state = 'inFlight' AND abandoned_at IS NULL",
            [now_millis()],
        )?;
        tx.commit()?;
        Ok(ids)
    }

    /// 放弃时间只改变未完成尝试的读取投影，仍属实际结果未知。
    pub fn has_unknown_model_attempts(&self) -> rusqlite::Result<bool> {
        self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM attempt WHERE state = 'inFlight')",
            [],
            |row| row.get(0),
        )
    }

    /// 全部 Run，最近接受的在前（测试用：产品路径按页或按目标条件读取，见 [`Self::run_page`] 与 [`Self::quit_work_runs`]）。
    #[cfg(test)]
    pub fn runs(&self) -> rusqlite::Result<Vec<RunSummary>> {
        self.conn
            .prepare(&format!("{SUMMARY_SELECT} ORDER BY r.rowid DESC"))?
            .query_map([], summary_row)?
            .collect()
    }

    /// 一个 Workspace 的 Run 列表的一页（票 132）：新的在前，从 `after` 之后（更早的一侧）接着读。键集翻页：
    /// 翻页期间受理的 Run 排在已读位置之前，不会混进后面的页，也不会挤掉其中的 Run。
    pub fn run_page(&self, workspace_id: &str, after: Option<i64>) -> rusqlite::Result<RunPage> {
        let rows: Vec<(RunSummary, i64)> = self
            .conn
            .prepare(&format!(
                "{SUMMARY_SELECT} WHERE r.workspace_id = ?1 AND r.rowid < ?2 ORDER BY r.rowid DESC LIMIT ?3"
            ))?
            .query_map(
                params![workspace_id, after.unwrap_or(i64::MAX), RUN_PAGE + 1],
                |row| Ok((summary_row(row)?, row.get(24)?)),
            )?
            .collect::<rusqlite::Result<_>>()?;
        Ok(paginate_runs(rows))
    }

    /// 一个 Project 的 Run 列表的一页（票 148）：复用 `run_project` 索引按 `rowid` 倒序键集翻页，
    /// 可按 `workspace_id` 过滤单个 Workspace 或留空查看项目全部 Workspace（含已软移除 Workspace 的历史 Run）。
    pub fn run_page_for_project(
        &self,
        project_id: &str,
        workspace_id: Option<&str>,
        after: Option<i64>,
    ) -> rusqlite::Result<RunPage> {
        let cursor = after.unwrap_or(i64::MAX);
        let rows: Vec<(RunSummary, i64)> = match workspace_id {
            None => self
                .conn
                .prepare(&format!(
                    "{SUMMARY_SELECT} WHERE r.project_id = ?1 AND r.rowid < ?2 ORDER BY r.rowid DESC LIMIT ?3"
                ))?
                .query_map(params![project_id, cursor, RUN_PAGE + 1], |row| {
                    Ok((summary_row(row)?, row.get(24)?))
                })?
                .collect::<rusqlite::Result<_>>()?,
            Some(ws_id) => self
                .conn
                .prepare(&format!(
                    "{SUMMARY_SELECT} WHERE r.project_id = ?1 AND r.workspace_id = ?2 AND r.rowid < ?3 ORDER BY r.rowid DESC LIMIT ?4"
                ))?
                .query_map(params![project_id, ws_id, cursor, RUN_PAGE + 1], |row| {
                    Ok((summary_row(row)?, row.get(24)?))
                })?
                .collect::<rusqlite::Result<_>>()?,
        };
        Ok(paginate_runs(rows))
    }

    /// 选择对应的 Run 集合（票 132），新的在前：选中的若干 Run 只留目标范围内存在的；「某时刻之前的全部」
    /// 按受理时间在核心库里求出。
    #[cfg(test)]
    pub fn selected_runs(
        &self,
        workspace_id: &str,
        selection: &RunSelection,
    ) -> rusqlite::Result<Vec<String>> {
        selected_runs_in(&self.conn, RunScope::Workspace(workspace_id), selection)
    }

    /// 按显式作用域（单 Workspace 或整个 Project 跨工作目录，含已软移除工作目录的历史 Run）求出选中 Run 集合。
    pub fn selected_runs_in(
        &self,
        scope: RunScope<'_>,
        selection: &RunSelection,
    ) -> rusqlite::Result<Vec<String>> {
        selected_runs_in(&self.conn, scope, selection)
    }

    /// 选择对应的 Run 个数（票 134）：由数据库直接 `SELECT count(*)`，不读出身份集合，语义与
    /// [`Self::selected_runs`] 完全一致。
    #[cfg(test)]
    pub fn count_selected_runs(
        &self,
        workspace_id: &str,
        selection: &RunSelection,
    ) -> rusqlite::Result<usize> {
        count_selected_runs_in(&self.conn, RunScope::Workspace(workspace_id), selection)
    }

    /// 按显式作用域求出选中 Run 个数，与 [`Self::selected_runs_in`] 共用唯一 SQL 谓词。
    pub fn count_selected_runs_in(
        &self,
        scope: RunScope<'_>,
        selection: &RunSelection,
    ) -> rusqlite::Result<usize> {
        count_selected_runs_in(&self.conn, scope, selection)
    }

    /// 退出时仍活动或仍有未了结工具调用／模型尝试的 Run（票 138），新的在前；已完全结束的 Run 不会被逐个展开。
    pub fn quit_work_runs(&self) -> rusqlite::Result<Vec<QuitWorkRun>> {
        let unfinished = run_unfinished("");
        let candidate_ids: Vec<String> = self
            .conn
            .prepare(&format!(
                "SELECT id FROM run WHERE id IN (
                     SELECT id FROM run WHERE {unfinished}
                     UNION
                     SELECT c.run_id FROM tool_call c
                     WHERE (c.state = 'running' OR (c.collection IS NOT NULL AND json_extract(c.collection, '$.state') = 'pending'))
                       AND NOT EXISTS (
                           SELECT 1 FROM recovery_process_release p
                           WHERE p.kind = 'toolCall' AND p.holder_id = c.id
                       )
                     UNION
                     SELECT m.run_id FROM attempt a
                     JOIN model_request m ON m.id = a.model_request_id
                     WHERE a.state = 'inFlight' OR a.abandoned_at IS NOT NULL
                 )
                 ORDER BY rowid DESC"
            ))?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        if candidate_ids.is_empty() {
            return Ok(Vec::new());
        }
        let mut pending_attempts = self.conn.prepare(&format!(
            "SELECT {ATTEMPT_COLUMNS}, m.seq
             FROM attempt a
             JOIN model_request m ON m.id = a.model_request_id
             WHERE m.run_id = ?1 AND (a.state = 'inFlight' OR a.abandoned_at IS NOT NULL)
             ORDER BY m.seq, a.attempt_no"
        ))?;
        let mut runs = Vec::with_capacity(candidate_ids.len());
        for run_id in candidate_ids {
            let run = run_summary(&self.conn, &run_id)?;
            let calls = tool_calls(&self.conn, &run_id)?;
            let attempts = pending_attempts
                .query_map([&run_id], |r| Ok((r.get::<_, i64>(29)?, attempt_row(r)?)))?
                .collect::<rusqlite::Result<_>>()?;
            runs.push(QuitWorkRun {
                run,
                tool_calls: calls,
                attempts,
            });
        }
        Ok(runs)
    }

    /// 一个 Task 的全部 Run，新的在前（票 132：取代界面在全量列表里按 Task 筛选）。
    pub fn task_runs(&self, task_id: &str) -> rusqlite::Result<Vec<RunSummary>> {
        self.conn
            .prepare(&format!(
                "{SUMMARY_SELECT} WHERE r.task_id = ?1 ORDER BY r.turn_seq DESC"
            ))?
            .query_map([task_id], summary_row)?
            .collect()
    }

    /// 检查 Task 是否存在（票 174：`stop_task` 入口校验）。
    pub fn task_exists(&self, task_id: &str) -> rusqlite::Result<bool> {
        self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM task WHERE id = ?1)",
            [task_id],
            |r| r.get(0),
        )
    }

    /// 列出给定 Task 集合下所有尚未结束的 Run（`accepted` / `running`，含已暂停的 Run），返回 `(run_id, input)`。
    pub fn task_unfinished_run_ids(
        &self,
        task_ids: &[String],
    ) -> rusqlite::Result<Vec<(String, String)>> {
        if task_ids.is_empty() {
            return Ok(Vec::new());
        }
        let ids_json = serde_json::to_string(task_ids).expect("task ids serialize");
        let unfinished = run_unfinished("r");
        self.conn
            .prepare(&format!(
                "SELECT r.id, coalesce(t.input, '')
                 FROM run r
                 JOIN turn t ON t.id = r.turn_id
                 WHERE r.task_id IN (SELECT value FROM json_each(?1)) AND {unfinished}
                 ORDER BY r.rowid DESC"
            ))?
            .query_map([ids_json], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect()
    }

    /// 列出给定 Task 集合下已结束 Run 中仍处于 `pending` 未决态且未解除登记的非后台作业进程
    /// （`tool_call` 与非 `background_job` 的 `terminal_instance`，票 174）。
    pub fn task_unsettled_non_job_processes(
        &self,
        task_ids: &[String],
    ) -> rusqlite::Result<Vec<TaskUnsettledProcess>> {
        if task_ids.is_empty() {
            return Ok(Vec::new());
        }
        let ids_json = serde_json::to_string(task_ids).expect("task ids serialize");
        let mut out: Vec<TaskUnsettledProcess> = self
            .conn
            .prepare(
                "SELECT c.id, c.command, coalesce(json_extract(c.collection, '$.detail'), '进程组收束未确认')
                 FROM tool_call c
                 JOIN run r ON r.id = c.run_id
                 WHERE r.task_id IN (SELECT value FROM json_each(?1))
                   AND r.ended_at IS NOT NULL
                   AND json_extract(c.collection, '$.state') = 'pending'
                   AND NOT EXISTS (SELECT 1 FROM recovery_process_release x WHERE x.kind = 'toolCall' AND x.holder_id = c.id)
                 ORDER BY c.rowid DESC",
            )?
            .query_map([&ids_json], |r| {
                Ok(TaskUnsettledProcess {
                    id: r.get(0)?,
                    label: r.get(1)?,
                    detail: r.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let instances: Vec<TaskUnsettledProcess> = self
            .conn
            .prepare(
                "SELECT i.id, s.command, coalesce(json_extract(i.collection, '$.detail'), '进程组收束未确认')
                 FROM terminal_instance i
                 JOIN terminal_session s ON s.id = i.session_id
                 JOIN run r ON r.id = i.run_id
                 LEFT JOIN background_job_instance bji ON bji.instance_id = i.id
                 WHERE r.task_id IN (SELECT value FROM json_each(?1))
                   AND bji.job_id IS NULL
                   AND i.ended_at IS NOT NULL
                   AND json_extract(i.collection, '$.state') = 'pending'
                   AND NOT EXISTS (SELECT 1 FROM recovery_process_release x WHERE x.kind = 'instance' AND x.holder_id = i.id)
                 ORDER BY i.rowid DESC",
            )?
            .query_map([&ids_json], |r| {
                Ok(TaskUnsettledProcess {
                    id: r.get(0)?,
                    label: r.get(1)?,
                    detail: r.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        out.extend(instances);
        Ok(out)
    }

    pub fn run_detail(&self, run_id: &str) -> rusqlite::Result<Option<RunDetail>> {
        let Some(run) = run_summary(&self.conn, run_id).optional()? else {
            return Ok(None);
        };
        Ok(Some(RunDetail {
            run,
            binding: binding(&self.conn, run_id)?,
            model_requests: model_requests(&self.conn, run_id)?,
            tool_calls: tool_calls(&self.conn, run_id)?,
            change_batches: super::batches::change_batches(&self.conn, run_id)?,
            turn: turns::turn_view(&self.conn, run_id)?,
            approvals: super::approvals::approvals(&self.conn, run_id)?,
            controls: super::pauses::run_controls(&self.conn, run_id)?,
            followups: super::followups::run_followups_on(&self.conn, run_id)?,
        }))
    }

    /// Attempt 的请求与响应 Blob 标识。
    pub fn attempt_blobs(
        &self,
        attempt_id: &str,
    ) -> rusqlite::Result<Option<(String, Option<String>)>> {
        self.conn
            .query_row(
                "SELECT request_blob, response_blob FROM attempt WHERE id = ?1",
                [attempt_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
    }
}

/// 列按 0 起计：第 12–15 列：Task、Session、Turn 与它在 Task 中的序号（每个 Turn 触发一个 Run，按受理顺序）；
/// 第 16–18 列：未结束的暂停（票 58）；第 19–20 列：停止请求；第 21 列：收束未确认的 ToolCall 数（票 59）；
/// 第 22 列：重开后启动时宿主把它结束的时刻（票 72）；第 23 列：最后一个模型调用的最后一次 Attempt 是否连不上上游；
/// 第 24 列：Run 列表翻页的位置（票 132）；第 25 列：内容清理的时刻（票 129）；
/// 第 26 列：所属 Project ID；第 27 列：目标 Workspace 是否已软移除（票 148）。
/// Run 列表每页的条数（票 132）。
const RUN_PAGE: usize = 100;

fn paginate_runs(mut rows: Vec<(RunSummary, i64)>) -> RunPage {
    let more = rows.len() > RUN_PAGE;
    rows.truncate(RUN_PAGE);
    let next = rows.last().filter(|_| more).map(|(_, position)| *position);
    RunPage {
        runs: rows.into_iter().map(|(run, _)| run).collect(),
        next,
    }
}

const SUMMARY_SELECT: &str =
    "SELECT r.id, r.workspace_id, r.workspace_root, t.input, r.status, r.failure_stage,
    r.status_detail, r.output, r.trace_gap, r.accepted_at, r.ended_at,
    (SELECT count(*) FROM model_request m WHERE m.run_id = r.id),
    r.task_id, t.session_id, r.turn_id,
    r.turn_seq,
    p.id, p.requested_at, p.paused_at, r.stop_requested_at, r.stop_reason,
    (SELECT count(*) FROM tool_call c WHERE c.run_id = r.id
        AND json_extract(c.collection, '$.state') = 'pending'
        AND NOT EXISTS (SELECT 1 FROM recovery_process_release x WHERE x.kind = 'toolCall' AND x.holder_id = c.id)), r.reconciled_at,
    coalesce((SELECT a.state = 'upstreamUnreachable' FROM attempt a JOIN model_request m ON m.id = a.model_request_id
        WHERE m.run_id = r.id ORDER BY m.seq DESC, a.attempt_no DESC LIMIT 1), 0),
    r.rowid, r.content_cleared_at, r.project_id, w.removed_at,
    p.lease_released_at, p.lease_hold_reason,
    (SELECT count(*) FROM run_followup f WHERE f.run_id = r.id),
    (SELECT count(*) FROM run_followup f WHERE f.run_id = r.id AND f.state IN ('queued', 'accepted_waiting_boundary'))
    FROM run r
    JOIN turn t ON t.id = r.turn_id
    JOIN workspace w ON w.id = r.workspace_id
    LEFT JOIN run_pause p ON p.run_id = r.id AND p.ended_at IS NULL";

const ATTEMPT_COLUMNS: &str = "a.id, a.attempt_no, a.method, a.path, a.state, a.recorded_at, a.sent_at, a.http_status,
    a.ended_at, a.usage_raw, a.usage_source, a.input_tokens, a.cached_input_tokens, a.output_tokens, a.reasoning_tokens,
    a.total_tokens, a.error, a.response_blob IS NOT NULL, a.snapshot_raw, a.snapshot_source, a.snapshot_input_tokens,
    a.snapshot_cached_input_tokens, a.snapshot_output_tokens, a.snapshot_reasoning_tokens, a.snapshot_total_tokens,
    a.late_usage, a.abandoned_at IS NOT NULL, a.credential_version, a.price_book_revision";

const ATTEMPT_SELECT: &str = "SELECT a.id, a.attempt_no, a.method, a.path, a.state, a.recorded_at, a.sent_at, a.http_status,
    a.ended_at, a.usage_raw, a.usage_source, a.input_tokens, a.cached_input_tokens, a.output_tokens, a.reasoning_tokens,
    a.total_tokens, a.error, a.response_blob IS NOT NULL, a.snapshot_raw, a.snapshot_source, a.snapshot_input_tokens,
    a.snapshot_cached_input_tokens, a.snapshot_output_tokens, a.snapshot_reasoning_tokens, a.snapshot_total_tokens,
    a.late_usage, a.abandoned_at IS NOT NULL, a.credential_version, a.price_book_revision
    FROM attempt a";

/// Run 选择作用域（票 132／148）：按单个 Workspace，或按整个 Project 跨全部工作目录（含已软移除工作目录的历史 Run）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunScope<'a> {
    Workspace(&'a str),
    Project(&'a str),
    ProjectWorkspace {
        project_id: &'a str,
        workspace_id: &'a str,
    },
}

impl<'a> RunScope<'a> {
    /// 在命令边界解析 `(project_id, workspace_id)`：
    /// - 仅传 `project_id`：覆盖该项目下全部工作目录（含已软移除工作目录的历史 Run）；
    /// - 传 `project_id`＋`workspace_id`：限定该项目下该工作目录；
    /// - 仅传 `workspace_id`：兼容单工作目录调用；
    /// - 两者皆为空或空串时拒绝。
    pub fn parse(
        project_id: Option<&'a str>,
        workspace_id: Option<&'a str>,
    ) -> Result<Self, String> {
        match (
            project_id.filter(|s| !s.is_empty()),
            workspace_id.filter(|s| !s.is_empty()),
        ) {
            (Some(project_id), None) => Ok(Self::Project(project_id)),
            (Some(project_id), Some(workspace_id)) => Ok(Self::ProjectWorkspace {
                project_id,
                workspace_id,
            }),
            (None, Some(workspace_id)) => Ok(Self::Workspace(workspace_id)),
            (None, None) => Err("缺少 projectId 或 workspaceId".into()),
        }
    }
}

/// 选择条件的唯一 SQL 谓词（票 132、票 134、票 148）：集合读取、计数、改动批次查询与预演共用。
pub(super) fn selection_where(
    alias: &str,
    scope: RunScope<'_>,
    selection: &RunSelection,
) -> String {
    let col = |name: &str| match alias {
        "" => name.to_owned(),
        _ => format!("{alias}.{name}"),
    };
    let (scope_clause, next_param) = match scope {
        RunScope::Workspace(_) => (format!("{} = ?1", col("workspace_id")), 2),
        RunScope::Project(_) => (format!("{} = ?1", col("project_id")), 2),
        RunScope::ProjectWorkspace { .. } => (
            format!(
                "{} = ?1 AND {} = ?2",
                col("project_id"),
                col("workspace_id")
            ),
            3,
        ),
    };
    match selection {
        RunSelection::Runs { .. } => format!(
            "{scope_clause} AND {} IN (SELECT value FROM json_each(?{next_param}))",
            col("id")
        ),
        RunSelection::Before { .. } => {
            format!("{scope_clause} AND {} < ?{next_param}", col("accepted_at"))
        }
    }
}

/// 与 [`selection_where`] 严格对齐的参数列表。
pub(super) fn selection_values(
    scope: RunScope<'_>,
    selection: &RunSelection,
) -> Vec<rusqlite::types::Value> {
    let mut values = match scope {
        RunScope::Workspace(id) | RunScope::Project(id) => {
            vec![rusqlite::types::Value::Text(id.to_owned())]
        }
        RunScope::ProjectWorkspace {
            project_id,
            workspace_id,
        } => vec![
            rusqlite::types::Value::Text(project_id.to_owned()),
            rusqlite::types::Value::Text(workspace_id.to_owned()),
        ],
    };
    match selection {
        RunSelection::Runs { run_ids } => {
            values.push(rusqlite::types::Value::Text(json(run_ids)));
        }
        RunSelection::Before { before } => {
            values.push(rusqlite::types::Value::Integer(*before));
        }
    }
    values
}

pub(super) fn selected_runs_in(
    conn: &rusqlite::Connection,
    scope: RunScope<'_>,
    selection: &RunSelection,
) -> rusqlite::Result<Vec<String>> {
    let where_clause = selection_where("", scope, selection);
    let sql = format!("SELECT id FROM run WHERE {where_clause} ORDER BY rowid DESC");
    let values = selection_values(scope, selection);
    conn.prepare(&sql)?
        .query_map(rusqlite::params_from_iter(values), |r| r.get(0))?
        .collect()
}

pub(super) fn count_selected_runs_in(
    conn: &rusqlite::Connection,
    scope: RunScope<'_>,
    selection: &RunSelection,
) -> rusqlite::Result<usize> {
    let where_clause = selection_where("", scope, selection);
    let sql = format!("SELECT count(*) FROM run WHERE {where_clause}");
    let values = selection_values(scope, selection);
    conn.query_row(&sql, rusqlite::params_from_iter(values), |r| r.get(0))
}

fn run_summary(conn: &rusqlite::Connection, run_id: &str) -> rusqlite::Result<RunSummary> {
    conn.query_row(
        &format!("{SUMMARY_SELECT} WHERE r.id = ?1"),
        [run_id],
        summary_row,
    )
}

fn summary_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<RunSummary> {
    let (id, workspace_id, workspace_root, input) = leading_text_columns(r)?;
    let (output, trace_gap, accepted_at, ended_at, model_request_count) = record_columns(r)?;
    let (task_id, session_id, turn_id, turn_seq) = turn_columns(r)?;
    let (reconciled_at, last_attempt_unreachable) = closing_columns(r)?;
    let project_id: String = r.get(26)?;
    let workspace_removed = r.get::<_, Option<i64>>(27)?.is_some();
    let workspace_label = super::terminals::workspace_label(&workspace_root);
    Ok(RunSummary {
        id,
        task_id,
        session_id,
        turn_id,
        turn_seq,
        project_id,
        workspace_id,
        workspace_root,
        workspace_label,
        workspace_removed,
        input,
        status: run_status(r)?,
        output,
        trace_gap,
        accepted_at,
        ended_at,
        model_request_count,
        pause: super::pauses::pause_columns(r, 16, 28)?,
        stop_request: stop_request(r)?,
        unsettled_processes: unsettled(r)?,
        reconciled_at,
        last_attempt_unreachable,
        content_cleared_at: r.get(25)?,
        followup_count: r.get(30)?,
        pending_followup_count: r.get(31)?,
    })
}

/// [`SUMMARY_SELECT`] 的第 22–23 列：重开后启动时宿主把它结束的时刻（票 72），最后一次 Attempt 是否连不上上游。
fn closing_columns(r: &rusqlite::Row<'_>) -> rusqlite::Result<(Option<i64>, bool)> {
    Ok((r.get(22)?, r.get(23)?))
}

/// [`SUMMARY_SELECT`] 的第 7–11 列：输出、Trace 缺口、受理与结束时间、模型调用数。
type RecordColumns = (Option<String>, Option<String>, i64, Option<i64>, i64);

fn record_columns(r: &rusqlite::Row<'_>) -> rusqlite::Result<RecordColumns> {
    Ok((r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?, r.get(11)?))
}

/// [`SUMMARY_SELECT`] 的第 12–15 列：Task、Session、Turn 与它在 Task 中的序号（票 60）。
fn turn_columns(r: &rusqlite::Row<'_>) -> rusqlite::Result<(String, String, String, i64)> {
    Ok((r.get(12)?, r.get(13)?, r.get(14)?, r.get(15)?))
}

/// [`SUMMARY_SELECT`] 的第 21 列：进程收束未确认的 ToolCall 数（票 59）。
fn unsettled(r: &rusqlite::Row<'_>) -> rusqlite::Result<i64> {
    r.get(21)
}

/// [`SUMMARY_SELECT`] 的第 19–20 列：停止请求的时刻与原因（schema 上二者同时写入）。
fn stop_request(r: &rusqlite::Row<'_>) -> rusqlite::Result<Option<RunStopRequest>> {
    let at: Option<i64> = r.get(19)?;
    let reason: Option<String> = r.get(20)?;
    Ok(at.zip(reason).map(|(requested_at, reason)| RunStopRequest {
        requested_at,
        reason,
    }))
}

/// [`SUMMARY_SELECT`] 的第 4–6 列：状态、失败阶段、说明。
fn run_status(r: &rusqlite::Row<'_>) -> rusqlite::Result<RunStatus> {
    parse_status(r.get(4)?, r.get(5)?, r.get(6)?)
}

/// 查询结果的前 4 列（均为文本）；Run 摘要与 Binding 查询都以 4 个文本列开头。
fn leading_text_columns(
    r: &rusqlite::Row<'_>,
) -> rusqlite::Result<(String, String, String, String)> {
    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
}

fn attempt_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<AttemptView> {
    let (id, attempt_no, method, path) = attempt_identity(r)?;
    let (recorded_at, sent_at, http_status, ended_at) = attempt_timing(r)?;
    Ok(AttemptView {
        id,
        attempt_no,
        method,
        path,
        state: attempt_state(r)?,
        recorded_at,
        sent_at,
        credential_version: r.get(27)?,
        price_book_revision: r.get(28)?,
        http_status,
        ended_at,
        usage: attempt_usage(r)?,
        error: r.get(16)?,
        has_response_record: r.get(17)?,
    })
}

/// [`ATTEMPT_SELECT`] 中的最终报告（第 9 列起）、累计快照（第 18 列起）与迟到报告（第 25 列，票 71）。
fn attempt_usage(r: &rusqlite::Row<'_>) -> rusqlite::Result<AttemptUsage> {
    Ok(AttemptUsage {
        final_report: usage_columns(r, 9)?,
        snapshot: usage_columns(r, 18)?,
        late: parsed_json(r.get(25)?)?,
    })
}

/// [`ATTEMPT_SELECT`] 的第 4 列与第 26 列：上次进程留下、重开时记下的进行中 Attempt 读作未记录（票 71）。
fn attempt_state(r: &rusqlite::Row<'_>) -> rusqlite::Result<AttemptState> {
    if r.get(26)? {
        return Ok(AttemptState::Unrecorded);
    }
    parse_enum(&r.get::<_, String>(4)?)
}

/// [`ATTEMPT_SELECT`] 的第 0–3 列。
fn attempt_identity(r: &rusqlite::Row<'_>) -> rusqlite::Result<(String, i64, String, String)> {
    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
}

/// [`ATTEMPT_SELECT`] 的第 5–8 列。
type Timing = (i64, Option<i64>, Option<u16>, Option<i64>);
fn attempt_timing(r: &rusqlite::Row<'_>) -> rusqlite::Result<Timing> {
    Ok((r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?))
}

/// [`ATTEMPT_SELECT`] 中自 `at` 起的 7 列（原值、来源、5 个计数）：最终报告在第 9 列起，累计快照在第 18 列起。
/// 没有原值即没有这份报告（schema 保证各字段随之为空）。
fn usage_columns(r: &rusqlite::Row<'_>, at: usize) -> rusqlite::Result<Option<ReportedUsage>> {
    let (Some(raw), Some(source)) = (r.get(at)?, r.get(at + 1)?) else {
        return Ok(None);
    };
    Ok(Some(ReportedUsage {
        raw,
        source,
        input_tokens: r.get(at + 2)?,
        cached_input_tokens: r.get(at + 3)?,
        output_tokens: r.get(at + 4)?,
        reasoning_tokens: r.get(at + 5)?,
        total_tokens: r.get(at + 6)?,
    }))
}

/// 一份 usage 报告写入核心库的列值：原值、来源、5 个计数。
type UsageParams<'a> = (Option<&'a str>, Option<&'a str>, [Option<i64>; 5]);
fn usage_params(usage: Option<&ReportedUsage>) -> UsageParams<'_> {
    let Some(u) = usage else {
        return (None, None, [None; 5]);
    };
    let counts = [
        u.input_tokens,
        u.cached_input_tokens,
        u.output_tokens,
        u.reasoning_tokens,
        u.total_tokens,
    ];
    (Some(&u.raw), Some(&u.source), counts)
}

pub(super) fn store_error(e: rusqlite::Error) -> AcceptError {
    AcceptError::Store(e.to_string())
}

/// 输入所指 Workspace 的 Project 与根目录；已从项目软移除的 Workspace 不受理新 Run（票 148）。
pub(super) fn workspace_target(
    tx: &rusqlite::Transaction<'_>,
    workspace_id: &str,
) -> Result<(String, String), AcceptError> {
    let found: Option<(String, String, Option<i64>)> = tx
        .query_row(
            "SELECT project_id, root_path, removed_at FROM workspace WHERE id = ?1",
            [workspace_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(store_error)?;
    match found {
        None => Err(AcceptError::UnknownWorkspace),
        Some((_, _, Some(_))) => Err(AcceptError::WorkspaceRemoved),
        Some((project_id, root_path, None)) => Ok((project_id, root_path)),
    }
}

impl CoreStore {
    /// 把处于 `starting` 态的队列项在同一事务内转成正式 `run` 并推进 `run_queue.state = 'dispatched'`（票 173）：
    /// 复用入队时已持久的 `session`/`task`/`turn` 与上下文，更新 `command_receipt.operation_id = run_id` 并写入 FTS5 `turnInput`。
    pub fn dispatch_starting_queue_item(
        &mut self,
        queue_id: &str,
        run_id: &str,
        binding: &ProviderBinding,
    ) -> Result<RunSummary, AcceptError> {
        let tx = self.conn.transaction().map_err(store_error)?;
        let summary = dispatch_queue_item_in(&tx, queue_id, run_id, binding)?;
        tx.commit().map_err(store_error)?;
        Ok(summary)
    }
}

fn dispatch_queue_item_in(
    tx: &rusqlite::Transaction<'_>,
    queue_id: &str,
    run_id: &str,
    b: &ProviderBinding,
) -> Result<RunSummary, AcceptError> {
    type StartingRow = (
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
    );
    let row: Option<StartingRow> = tx
        .query_row(
            "SELECT q.idempotency_key, q.project_id, q.workspace_id, q.workspace_root,
                    q.session_id, q.task_id, q.turn_id, t.input
             FROM run_queue q
             JOIN turn t ON t.id = q.turn_id
             WHERE q.id = ?1 AND q.state = 'starting'",
            [queue_id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                ))
            },
        )
        .optional()
        .map_err(store_error)?;
    let Some((
        idempotency_key,
        project_id,
        workspace_id,
        root,
        _session_id,
        task_id,
        turn_id,
        input,
    )) = row
    else {
        return Err(AcceptError::Store(format!(
            "队列项 {queue_id} 不处于 starting 状态，未能派发"
        )));
    };
    let agent = turns::agent_for(tx, &task_id, &b.agent_provider).map_err(store_error)?;
    let now = now_millis();
    tx.execute(
        "INSERT INTO run (id, task_id, turn_id, agent_instance_id, project_id, workspace_id, workspace_root,
            agent_provider, sdk_package, sdk_version, adapter_version, model_service, model_id, protocol,
            upstream_base_url, relay_endpoint, credential_source, status, accepted_at, model_source,
            model_parameters, model_service_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, 'accepted', ?18,
            ?19, ?20, ?21)",
        params![
            run_id, task_id, turn_id, agent, project_id, workspace_id, root,
            b.agent_provider, b.sdk_package, b.sdk_version, b.adapter_version, b.model_service,
            b.model_id, b.protocol, b.upstream_base_url, b.relay_endpoint, b.credential_source, now,
            b.model_source.as_ref().map(json), b.parameters.as_ref().map(json), b.service_id
        ],
    )
    .map_err(store_error)?;
    tx.execute(
        "UPDATE run_queue
         SET state = 'dispatched', run_id = ?2, wait_reason = NULL, updated_at = ?3
         WHERE id = ?1 AND state = 'starting'",
        params![queue_id, run_id, now],
    )
    .map_err(store_error)?;
    tx.execute(
        "UPDATE command_receipt SET operation_id = ?1 WHERE scope = 'startRun' AND idempotency_key = ?2",
        params![run_id, idempotency_key],
    )
    .map_err(store_error)?;
    super::fts::upsert_turn_input(
        tx,
        &turn_id,
        &project_id,
        &workspace_id,
        &task_id,
        &input,
        now,
    )
    .map_err(store_error)?;
    run_summary(tx, run_id).map_err(store_error)
}

/// 受理事务的内容：回执、身份链、Turn、Run 与上下文记录。
fn accept_in(
    tx: &rusqlite::Transaction<'_>,
    new: &NewRun<'_>,
    turn: &TurnInput<'_>,
    receipt: Option<&CommandReceipt<'_>>,
) -> Result<RunSummary, AcceptError> {
    let (project_id, root) = workspace_target(tx, new.workspace_id)?;
    if let Some(receipt) = receipt {
        claim_key(tx, receipt, new.run_id)?;
    }
    let chain = chain_for(tx, new, turn, &project_id)?;
    let turn_id =
        insert_turn_and_run(tx, new, &chain, turn, &project_id, &root).map_err(store_error)?;
    turns::record_turn(tx, &turn_id, new.workspace_id, turn)?;
    run_summary(tx, new.run_id).map_err(store_error)
}

/// 写下这次命令的回执；幂等键已被占用时不受理。
fn claim_key(
    tx: &rusqlite::Transaction<'_>,
    receipt: &CommandReceipt<'_>,
    run_id: &str,
) -> Result<(), AcceptError> {
    match insert_receipt(tx, receipt, run_id).map_err(store_error)? {
        true => Ok(()),
        false => Err(AcceptError::KeyTaken),
    }
}

/// 本次输入落到的 Session、Task 与 AgentInstance：继续的目标沿用已有的（同 Project 内允许跨 Workspace），新目标另建。
fn chain_for(
    tx: &rusqlite::Transaction<'_>,
    new: &NewRun<'_>,
    turn: &TurnInput<'_>,
    project_id: &str,
) -> Result<Chain, AcceptError> {
    match turn.task {
        Some(continuation) => {
            turns::continued_chain(tx, continuation, project_id, &new.binding.agent_provider)
        }
        None => new_chain(tx, new, project_id).map_err(store_error),
    }
}

/// 新目标的 Session、Task 与 AgentInstance，各有独立身份。
fn new_chain(
    tx: &rusqlite::Transaction<'_>,
    new: &NewRun<'_>,
    project_id: &str,
) -> rusqlite::Result<Chain> {
    let id = || uuid::Uuid::now_v7().to_string();
    let chain = Chain {
        session: id(),
        task: id(),
        agent: id(),
    };
    let now = now_millis();
    tx.execute(
        "INSERT INTO session (id, project_id, created_at) VALUES (?1, ?2, ?3)",
        params![chain.session, project_id, now],
    )?;
    tx.execute(
        "INSERT INTO task (id, project_id, workspace_id, session_id, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![chain.task, project_id, new.workspace_id, chain.session, now],
    )?;
    tx.execute(
        "INSERT INTO agent_instance (id, task_id, agent_provider, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![chain.agent, chain.task, new.binding.agent_provider, now],
    )?;
    Ok(chain)
}

/// 本次输入的 Turn（及其交给 Provider 的用户消息）与 Run，返回 Turn 的身份。
fn insert_turn_and_run(
    tx: &rusqlite::Transaction<'_>,
    new: &NewRun<'_>,
    chain: &Chain,
    turn: &TurnInput<'_>,
    project_id: &str,
    root: &str,
) -> rusqlite::Result<String> {
    let turn_id = uuid::Uuid::now_v7().to_string();
    let now = now_millis();
    let b = new.binding;
    if let Some(prompt) = turn.prompt {
        insert_blob(tx, prompt, now)?;
    }
    tx.execute(
        "INSERT INTO turn (id, session_id, input, accepted_at, prompt_blob) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![turn_id, chain.session, new.input, now, turn.prompt.map(BlobRef::id)],
    )?;
    tx.execute(
        "INSERT INTO run (id, task_id, turn_id, agent_instance_id, project_id, workspace_id, workspace_root,
            agent_provider, sdk_package, sdk_version, adapter_version, model_service, model_id, protocol,
            upstream_base_url, relay_endpoint, credential_source, status, accepted_at, model_source,
            model_parameters, model_service_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, 'accepted', ?18,
            ?19, ?20, ?21)",
        params![
            new.run_id, chain.task, turn_id, chain.agent, project_id, new.workspace_id, root,
            b.agent_provider, b.sdk_package, b.sdk_version, b.adapter_version, b.model_service,
            b.model_id, b.protocol, b.upstream_base_url, b.relay_endpoint, b.credential_source, now,
            b.model_source.as_ref().map(json), b.parameters.as_ref().map(json), b.service_id
        ],
    )?;
    super::fts::upsert_turn_input(
        tx,
        &turn_id,
        project_id,
        new.workspace_id,
        &chain.task,
        new.input,
        now,
    )?;
    Ok(turn_id)
}

pub(super) fn binding(
    conn: &rusqlite::Connection,
    run_id: &str,
) -> rusqlite::Result<ProviderBinding> {
    conn.query_row(
        "SELECT agent_provider, sdk_package, sdk_version, adapter_version, model_service, model_id,
            protocol, upstream_base_url, relay_endpoint, credential_source, model_source, model_parameters,
            model_service_id
         FROM run WHERE id = ?1",
        [run_id],
        binding_row,
    )
}

fn binding_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<ProviderBinding> {
    let (agent_provider, sdk_package, sdk_version, adapter_version) = leading_text_columns(r)?;
    let (model_source, parameters, service_id) = chosen_columns(r)?;
    Ok(ProviderBinding {
        service_id,
        agent_provider,
        sdk_package,
        sdk_version,
        adapter_version,
        model_service: r.get(4)?,
        model_id: r.get(5)?,
        protocol: r.get(6)?,
        upstream_base_url: r.get(7)?,
        relay_endpoint: r.get(8)?,
        credential_source: r.get(9)?,
        model_source,
        parameters,
    })
}

type ChosenColumns = (Option<ModelSource>, Option<ModelParameters>, Option<i64>);

/// Binding 查询的第 11–13 列：受理时选用的来源、参数与稳定服务身份（旧 Run 无依据时为缺失）。
fn chosen_columns(r: &rusqlite::Row<'_>) -> rusqlite::Result<ChosenColumns> {
    Ok((
        parsed_json(r.get(10)?)?,
        parsed_json(r.get(11)?)?,
        r.get(12)?,
    ))
}

/// 该 Run 的模型调用（按序号）及各自的 Attempt。
pub(super) fn model_requests(
    conn: &rusqlite::Connection,
    run_id: &str,
) -> rusqlite::Result<Vec<ModelRequestView>> {
    let mut attempts = conn.prepare(&format!(
        "{ATTEMPT_SELECT} WHERE model_request_id = ?1 ORDER BY attempt_no"
    ))?;
    let requests: Vec<(String, i64)> = conn
        .prepare("SELECT id, seq FROM model_request WHERE run_id = ?1 ORDER BY seq")?
        .query_map([run_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    requests
        .into_iter()
        .map(|(id, seq)| model_request(conn, &mut attempts, id, seq))
        .collect()
}

/// 一次模型调用：它的 Attempt 与它首次交给模型的 ToolCall 结果。
fn model_request(
    conn: &rusqlite::Connection,
    attempts: &mut rusqlite::Statement<'_>,
    id: String,
    seq: i64,
) -> rusqlite::Result<ModelRequestView> {
    let attempts = attempts
        .query_map([&id], attempt_row)?
        .collect::<rusqlite::Result<_>>()?;
    let source_tool_call_ids = source_tool_calls(conn, &id)?;
    Ok(ModelRequestView {
        id,
        seq,
        attempts,
        source_tool_call_ids,
    })
}

pub(super) fn insert_blob(
    tx: &rusqlite::Transaction<'_>,
    blob: &BlobRef,
    now: i64,
) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT OR IGNORE INTO blob (id, byte_len, media_type, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![blob.id(), blob.byte_len(), blob.media_type(), now],
    )?;
    Ok(())
}

/// Run 状态与列的对应：状态、失败阶段、说明。
fn status_columns(status: &RunStatus) -> (&'static str, Option<String>, Option<&str>) {
    match status {
        RunStatus::Accepted => ("accepted", None, None),
        RunStatus::Running => ("running", None, None),
        RunStatus::Completed => ("completed", None, None),
        RunStatus::Failed { stage, detail } => ("failed", Some(enum_text(stage)), Some(detail)),
        RunStatus::Aborted { detail } => ("aborted", None, Some(detail)),
    }
}

fn parse_status(
    state: String,
    stage: Option<String>,
    detail: Option<String>,
) -> rusqlite::Result<RunStatus> {
    // schema 的 CHECK 保证失败阶段与说明按状态成对出现。
    Ok(match (state.as_str(), stage, detail) {
        ("accepted", ..) => RunStatus::Accepted,
        ("running", ..) => RunStatus::Running,
        ("completed", ..) => RunStatus::Completed,
        ("failed", Some(stage), Some(detail)) => RunStatus::Failed {
            stage: parse_enum(&stage)?,
            detail,
        },
        ("aborted", _, Some(detail)) => RunStatus::Aborted { detail },
        _ => {
            return Err(rusqlite::Error::InvalidColumnName(format!(
                "run.status={state}"
            )));
        }
    })
}

/// 列里的枚举文本与协议的 serde 名称一致（camelCase）。
/// 下一次 Attempt 的依据：调用序号、编号与实际请求方法。
fn next_attempt(r: &rusqlite::Row<'_>) -> rusqlite::Result<(i64, i64, String)> {
    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
}

/// 记录里的一个结构化值（JSON 文本）。
fn json<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).expect("协议值可序列化")
}

/// 读回 [`json`] 写下的值；列为 NULL（旧记录没有这项事实）时为 None。
fn parsed_json<T: serde::de::DeserializeOwned>(
    text: Option<String>,
) -> rusqlite::Result<Option<T>> {
    text.map(|text| {
        serde_json::from_str(&text).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
        })
    })
    .transpose()
}

pub(super) fn enum_text<T: serde::Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(text)) => text,
        other => unreachable!("单元枚举序列化为字符串：{other:?}"),
    }
}

pub(super) fn parse_enum<T: serde::de::DeserializeOwned>(text: &str) -> rusqlite::Result<T> {
    serde_json::from_value(serde_json::Value::String(text.to_owned())).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
    })
}

#[cfg(test)]
pub(super) mod tests {
    mod cleanup;
    mod list;

    use std::path::Path;
    use std::sync::Arc;

    use super::*;
    use crate::blob_store::BlobStore;
    use crate::data_area::AppDataArea;
    use crate::store::MIGRATIONS;

    /// 一个已登记 Workspace 的核心库与 Blob 库（[`super::super::batches`] 的测试也用它）。
    pub(in crate::store) struct Fx {
        pub _data: tempfile::TempDir,
        pub _project: tempfile::TempDir,
        pub store: CoreStore,
        pub blobs: BlobStore,
        pub workspace_id: String,
    }

    pub(in crate::store) fn fx() -> Fx {
        fx_with_schema(MIGRATIONS)
    }

    pub(super) fn fx_with_schema(migrations: &[&str]) -> Fx {
        let data = tempfile::tempdir().unwrap();
        let project = tempfile::tempdir().unwrap();
        let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
        let mut store = CoreStore::open_migrating(area.clone(), migrations)
            .unwrap()
            .0;
        let workspace_id = if migrations.len() == MIGRATIONS.len() {
            store.register_workspace(project.path().to_str().unwrap())
        } else {
            store.register_legacy_workspace_for_test(project.path().to_str().unwrap())
        }
        .unwrap()
        .id;
        Fx {
            _data: data,
            _project: project,
            store,
            blobs: BlobStore::new(area),
            workspace_id,
        }
    }

    pub(in crate::store) fn binding(run_id: &str) -> ProviderBinding {
        ProviderBinding {
            agent_provider: "pi-sdk".into(),
            sdk_package: "@earendil-works/pi-coding-agent".into(),
            sdk_version: "1.4.0".into(),
            adapter_version: "0.1.0".into(),
            service_id: None,
            model_service: "fake-upstream (test)".into(),
            model_id: "fake-model".into(),
            protocol: "openai-responses".into(),
            upstream_base_url: "http://127.0.0.1:1/v1".into(),
            relay_endpoint: format!("http://127.0.0.1:2/runs/{run_id}/v1"),
            credential_source: Some("环境变量 DURIO_FAKE_UPSTREAM_KEY".into()),
            model_source: None,
            parameters: None,
        }
    }

    pub(in crate::store) fn accept(fx: &mut Fx, run_id: &str) -> RunSummary {
        let workspace_id = fx.workspace_id.clone();
        fx.store
            .accept_run(NewRun {
                run_id,
                workspace_id: &workspace_id,
                input: "say hi",
                binding: &binding(run_id),
            })
            .unwrap()
    }

    #[test]
    fn upgrading_an_existing_attempt_preserves_the_send_and_leaves_its_credential_version_unknown()
    {
        let before = MIGRATIONS
            .iter()
            .position(|sql| sql.contains("ALTER TABLE attempt ADD COLUMN credential_version"))
            .unwrap();
        assert_eq!(
            before, 38,
            "the credential migration follows the quit proof"
        );
        let mut fx = fx_with_schema(&MIGRATIONS[..before]);
        // 按这一版的结构写入 Run：受理会按当前结构回读 Run（含票 132 的轮次列），不适用于旧结构。
        let project: String = fx
            .store
            .conn
            .query_row(
                "SELECT project_id FROM workspace WHERE id = ?1",
                [&fx.workspace_id],
                |r| r.get(0),
            )
            .unwrap();
        let workspace = fx.workspace_id.clone();
        fx.store
            .conn
            .execute_batch(&format!(
                "INSERT INTO session VALUES ('s', '{project}', 1);
                 INSERT INTO task VALUES ('t', '{project}', '{workspace}', 's', 1);
                 INSERT INTO turn (id, session_id, input, accepted_at) VALUES ('u', 's', 'say hi', 1);
                 INSERT INTO agent_instance VALUES ('a', 't', 'pi-sdk', 1);
                 INSERT INTO run (id, task_id, turn_id, agent_instance_id, project_id, workspace_id,
                   workspace_root, agent_provider, sdk_package, sdk_version, adapter_version, model_service,
                   model_id, protocol, upstream_base_url, relay_endpoint, status, accepted_at)
                   VALUES ('run-1', 't', 'u', 'a', '{project}', '{workspace}', '/ws', 'pi-sdk', 'pkg',
                   '1.4.0', '0.1.0', 'svc', 'm', 'openai-responses', 'http://x/v1', 'http://y/v1',
                   'running', 1);"
            ))
            .unwrap();
        let request = fx.blobs.put(b"{}", "application/json").unwrap();
        let ids = fx
            .store
            .begin_attempt("run-1", "POST", "/responses", &request, &[])
            .unwrap();
        fx.store
            .conn
            .execute(
                "UPDATE attempt SET sent_at = 42 WHERE id = ?1",
                [&ids.attempt_id],
            )
            .unwrap();
        let area = fx.store._area.clone();
        drop(fx.store);

        let (upgraded, _) = CoreStore::open(area).unwrap();

        let run = upgraded.run_detail("run-1").unwrap().unwrap();
        let [model_request] = run.model_requests.as_slice() else {
            panic!("the pre-upgrade ModelRequest must survive");
        };
        let [attempt] = model_request.attempts.as_slice() else {
            panic!("the pre-upgrade Attempt must survive");
        };
        assert_eq!(
            (model_request.id.as_str(), attempt.id.as_str()),
            (ids.model_request_id.as_str(), ids.attempt_id.as_str())
        );
        assert_eq!(attempt.sent_at, Some(42));
        assert_eq!(attempt.credential_version, None);
        assert_eq!(attempt.price_book_revision, None);
    }

    #[test]
    fn an_accepted_input_is_one_run_linked_to_its_own_session_task_turn_and_agent_instance() {
        let mut fx = fx();

        let run = accept(&mut fx, "run-1");

        assert_eq!(run.status, RunStatus::Accepted);
        assert_eq!(run.input, "say hi");
        assert_eq!(run.workspace_id, fx.workspace_id);
        let ids: (String, String, String, String, String) = fx
            .store
            .conn
            .query_row(
                "SELECT r.task_id, r.turn_id, r.agent_instance_id, t.session_id, a.agent_provider
                 FROM run r JOIN task t ON t.id = r.task_id JOIN agent_instance a ON a.id = r.agent_instance_id
                 JOIN turn u ON u.id = r.turn_id AND u.session_id = t.session_id
                 WHERE r.id = 'run-1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .unwrap();
        let (task, turn, agent, session, provider) = ids;
        let distinct: std::collections::HashSet<&str> =
            [task.as_str(), &turn, &agent, &session, "run-1"]
                .into_iter()
                .collect();
        assert_eq!(distinct.len(), 5);
        assert_eq!(provider, "pi-sdk");
        let detail = fx.store.run_detail("run-1").unwrap().unwrap();
        assert_eq!(detail.binding, binding("run-1"));
        assert_eq!(fx.store.runs().unwrap(), vec![run]);
    }

    #[test]
    fn an_input_for_an_unknown_workspace_is_not_accepted_and_leaves_nothing_behind() {
        let mut fx = fx();

        let result = fx.store.accept_run(NewRun {
            run_id: "run-x",
            workspace_id: "missing",
            input: "hi",
            binding: &binding("run-x"),
        });

        assert_eq!(result, Err(AcceptError::UnknownWorkspace));
        let rows: i64 = fx
            .store
            .conn
            .query_row(
                "SELECT (SELECT count(*) FROM session) + (SELECT count(*) FROM run)",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(rows, 0);
    }

    /// 票 70：重试是同一模型调用的下一个 Attempt，编号接续，请求记录沿用第一次的。
    #[test]
    fn a_retry_is_the_next_attempt_of_the_same_model_request() {
        let mut fx = fx();
        accept(&mut fx, "run-1");
        let blob = fx.blobs.put(b"{}", "application/json").unwrap();
        fx.store
            .begin_attempt("run-1", "POST", "/responses", &blob, &[])
            .unwrap();
        let first = fx
            .store
            .begin_attempt("run-1", "POST", "/responses", &blob, &[])
            .unwrap();

        let retry = fx
            .store
            .retry_attempt(&first.model_request_id, "/responses", &blob)
            .unwrap();
        let again = fx
            .store
            .retry_attempt(&first.model_request_id, "/responses", &blob)
            .unwrap();

        assert_eq!(
            (retry.seq, &retry.model_request_id),
            (2, &first.model_request_id)
        );
        assert_eq!(again.seq, 2);
        let detail = fx.store.run_detail("run-1").unwrap().unwrap();
        let numbers: Vec<_> = detail.model_requests[1]
            .attempts
            .iter()
            .map(|a| (a.id.clone(), a.attempt_no))
            .collect();
        assert_eq!(
            numbers,
            [
                (first.attempt_id, 1),
                (retry.attempt_id.clone(), 2),
                (again.attempt_id, 3)
            ]
        );
        let (request, _) = fx.store.attempt_blobs(&retry.attempt_id).unwrap().unwrap();
        assert_eq!(request, blob.id());
    }

    #[test]
    fn model_requests_are_numbered_per_run_and_each_has_its_own_attempt() {
        let mut fx = fx();
        accept(&mut fx, "run-1");
        accept(&mut fx, "run-2");
        let blob = fx.blobs.put(b"{}", "application/json").unwrap();

        let a = fx
            .store
            .begin_attempt("run-1", "POST", "/responses", &blob, &[])
            .unwrap();
        let b = fx
            .store
            .begin_attempt("run-1", "POST", "/responses", &blob, &[])
            .unwrap();
        let c = fx
            .store
            .begin_attempt("run-2", "POST", "/responses", &blob, &[])
            .unwrap();

        assert_eq!((a.seq, b.seq, c.seq), (1, 2, 1));
        assert_ne!(a.model_request_id, a.attempt_id);
        assert_ne!(a.model_request_id, b.model_request_id);
        let detail = fx.store.run_detail("run-1").unwrap().unwrap();
        assert_eq!(detail.run.model_request_count, 2);
        let attempts: Vec<_> = detail
            .model_requests
            .iter()
            .map(|r| {
                (
                    r.seq,
                    r.attempts.len(),
                    r.attempts[0].attempt_no,
                    r.attempts[0].state,
                )
            })
            .collect();
        assert_eq!(
            attempts,
            vec![
                (1, 1, 1, AttemptState::InFlight),
                (2, 1, 1, AttemptState::InFlight)
            ]
        );
        assert_eq!(
            fx.store.attempt_blobs(&a.attempt_id).unwrap(),
            Some((blob.id().to_owned(), None))
        );
    }

    /// 票 71（Q1）：迟到报告与最终报告、快照分开保存并读回。
    #[test]
    fn late_reports_are_saved_apart_from_the_final_report_and_read_back() {
        let mut fx = fx();
        accept(&mut fx, "run-1");
        let blob = fx.blobs.put(b"req", "application/json").unwrap();
        let ids = fx
            .store
            .begin_attempt("run-1", "POST", "/responses", &blob, &[])
            .unwrap();
        let report = |raw: &str, source: &str, output: i64| ReportedUsage {
            raw: raw.into(),
            source: source.into(),
            input_tokens: None,
            cached_input_tokens: None,
            output_tokens: Some(output),
            reasoning_tokens: None,
            total_tokens: None,
        };
        let usage = AttemptUsage {
            final_report: Some(report(r#"{"output_tokens":3}"#, "response.completed", 3)),
            snapshot: None,
            late: Some(report(
                r#"[{"source":"response.completed","usage":{"output_tokens":4}}]"#,
                "response.completed",
                4,
            )),
        };
        fx.store
            .finish_attempt(
                &ids.attempt_id,
                &AttemptEnd {
                    state: AttemptState::Completed,
                    http_status: Some(200),
                    usage: &usage,
                    error: None,
                    response: None,
                    proposed_calls: &[],
                },
            )
            .unwrap();

        let detail = fx.store.run_detail("run-1").unwrap().unwrap();
        assert_eq!(detail.model_requests[0].attempts[0].usage, usage);
    }

    /// R5：只看本 Run 最后一个模型调用的最后一次 Attempt；之前连不上、之后又连上的不算。
    #[test]
    fn the_run_summary_says_whether_its_last_attempt_could_not_reach_the_upstream() {
        let mut fx = fx();
        accept(&mut fx, "run-1");
        accept(&mut fx, "run-2");
        let blob = fx.blobs.put(b"req", "application/json").unwrap();
        let none = AttemptUsage::default();
        let end = |state| AttemptEnd {
            state,
            http_status: None,
            usage: &none,
            error: Some("client error (Connect)"),
            response: None,
            proposed_calls: &[],
        };
        let unreachable = |fx: &Fx| {
            let detail = fx.store.run_detail("run-1").unwrap().unwrap();
            detail.run.last_attempt_unreachable
        };
        assert!(!unreachable(&fx), "no attempt yet");

        let first = fx
            .store
            .begin_attempt("run-1", "POST", "/responses", &blob, &[])
            .unwrap();
        fx.store
            .finish_attempt(&first.attempt_id, &end(AttemptState::UpstreamUnreachable))
            .unwrap();
        assert!(unreachable(&fx));
        let other = fx.store.run_detail("run-2").unwrap().unwrap();
        assert!(!other.run.last_attempt_unreachable, "another run's attempt");

        let retry = fx
            .store
            .retry_attempt(&first.model_request_id, "/responses", &blob)
            .unwrap();
        fx.store
            .finish_attempt(&retry.attempt_id, &end(AttemptState::Completed))
            .unwrap();
        assert!(!unreachable(&fx), "the retry got through");

        let second = fx
            .store
            .begin_attempt("run-1", "POST", "/responses", &blob, &[])
            .unwrap();
        fx.store
            .finish_attempt(&second.attempt_id, &end(AttemptState::UpstreamUnreachable))
            .unwrap();
        assert!(
            unreachable(&fx),
            "the later model request could not connect"
        );

        let third = fx
            .store
            .begin_attempt("run-1", "POST", "/responses", &blob, &[])
            .unwrap();
        assert!(!unreachable(&fx), "the newest call is still in flight");
        fx.store
            .finish_attempt(&third.attempt_id, &end(AttemptState::HttpError))
            .unwrap();
        assert!(!unreachable(&fx));
    }

    /// 票 71（Q2）：上次进程留下的进行中 Attempt 记为未记录（结束事实、响应与 usage 都未知），只记一次；已结束的
    /// 不受影响；之后迟到的结束写入也不再改动它。
    #[test]
    fn attempts_left_in_flight_by_the_last_run_become_unrecorded_once() {
        let mut fx = fx();
        accept(&mut fx, "run-1");
        let blob = fx.blobs.put(b"req", "application/json").unwrap();
        let begin = |fx: &mut Fx| {
            fx.store
                .begin_attempt("run-1", "POST", "/responses", &blob, &[])
                .unwrap()
                .attempt_id
        };
        let (ended, left) = (begin(&mut fx), begin(&mut fx));
        let none = AttemptUsage::default();
        let end = |state| AttemptEnd {
            state,
            http_status: Some(200),
            usage: &none,
            error: None,
            response: None,
            proposed_calls: &[],
        };
        fx.store
            .finish_attempt(&ended, &end(AttemptState::Completed))
            .unwrap();
        fx.store
            .mark_attempt_sent(&left, "synthetic-version")
            .unwrap();

        assert_eq!(
            fx.store.abandon_attempts_left_by_last_run().unwrap(),
            vec![left.clone()]
        );
        assert_eq!(
            fx.store.abandon_attempts_left_by_last_run().unwrap(),
            Vec::<String>::new(),
            "only once"
        );
        fx.store
            .finish_attempt(&left, &end(AttemptState::Completed))
            .unwrap();

        let detail = fx.store.run_detail("run-1").unwrap().unwrap();
        let states: Vec<_> = detail
            .model_requests
            .iter()
            .map(|r| {
                let a = &r.attempts[0];
                (a.id.clone(), a.state, a.ended_at.is_some(), a.usage.clone())
            })
            .collect();
        assert_eq!(states[0].0, ended);
        assert_eq!(states[0].1, AttemptState::Completed);
        assert_eq!(
            (states[1].0.as_str(), states[1].1, states[1].2, &states[1].3),
            (
                left.as_str(),
                AttemptState::Unrecorded,
                false,
                &AttemptUsage::default()
            ),
            "no end, no usage is made up"
        );
    }

    #[test]
    fn a_finished_attempt_keeps_missing_usage_as_missing_and_reported_usage_as_reported() {
        let mut fx = fx();
        accept(&mut fx, "run-1");
        let blob = fx.blobs.put(b"req", "application/json").unwrap();
        let response = fx.blobs.put(b"resp", "application/json").unwrap();
        let first = fx
            .store
            .begin_attempt("run-1", "POST", "/responses", &blob, &[])
            .unwrap();
        let second = fx
            .store
            .begin_attempt("run-1", "POST", "/responses", &blob, &[])
            .unwrap();
        let reported = ReportedUsage {
            raw: r#"{"input_tokens":5,"output_tokens":3,"total_tokens":8}"#.into(),
            source: "response.completed".into(),
            input_tokens: Some(5),
            cached_input_tokens: Some(0),
            output_tokens: Some(3),
            reasoning_tokens: None,
            total_tokens: Some(8),
        };

        let snapshot = ReportedUsage {
            raw: r#"[{"source":"response.in_progress","usage":{"input_tokens":5,"output_tokens":0}}]"#
                .into(),
            source: "response.in_progress".into(),
            input_tokens: Some(5),
            cached_input_tokens: None,
            output_tokens: Some(0),
            reasoning_tokens: None,
            total_tokens: None,
        };

        fx.store
            .mark_attempt_sent(&first.attempt_id, "synthetic-version")
            .unwrap();
        fx.store
            .finish_attempt(
                &first.attempt_id,
                &AttemptEnd {
                    state: AttemptState::Completed,
                    http_status: Some(200),
                    usage: &AttemptUsage {
                        final_report: Some(reported.clone()),
                        snapshot: None,
                        late: None,
                    },
                    error: None,
                    response: Some(&response),
                    proposed_calls: &[],
                },
            )
            .unwrap();
        fx.store
            .finish_attempt(
                &second.attempt_id,
                &AttemptEnd {
                    state: AttemptState::StreamInterrupted,
                    http_status: Some(200),
                    usage: &AttemptUsage {
                        final_report: None,
                        snapshot: Some(snapshot.clone()),
                        late: None,
                    },
                    error: Some("stream ended before a terminal event"),
                    response: None,
                    proposed_calls: &[],
                },
            )
            .unwrap();

        let detail = fx.store.run_detail("run-1").unwrap().unwrap();
        let [one, two] = [
            &detail.model_requests[0].attempts[0],
            &detail.model_requests[1].attempts[0],
        ];
        assert_eq!(one.usage.final_report, Some(reported));
        assert_eq!(one.state, AttemptState::Completed);
        assert!(one.sent_at.is_some() && one.ended_at.is_some() && one.has_response_record);
        assert_eq!(
            two.usage,
            AttemptUsage {
                final_report: None,
                snapshot: Some(snapshot),
                late: None,
            },
            "a partial snapshot reads back as partial, its zero as zero"
        );
        assert_eq!(two.state, AttemptState::StreamInterrupted);
        assert_eq!(two.sent_at, None, "never marked as sent");
        assert_eq!(
            two.error.as_deref(),
            Some("stream ended before a terminal event")
        );
        assert!(!two.has_response_record);
    }

    #[test]
    fn the_first_terminal_status_and_the_first_trace_gap_are_kept() {
        let mut fx = fx();
        accept(&mut fx, "run-1");

        fx.store.mark_run_running("run-1").unwrap();
        fx.store
            .record_trace_gap("run-1", "blob write failed")
            .unwrap();
        fx.store.record_trace_gap("run-1", "later gap").unwrap();
        fx.store
            .finish_run(
                "run-1",
                &RunStatus::Aborted {
                    detail: "trace".into(),
                },
                Some("partial"),
            )
            .unwrap();
        fx.store
            .finish_run("run-1", &RunStatus::Completed, Some("late"))
            .unwrap();
        fx.store.mark_run_running("run-1").unwrap();

        let run = &fx.store.runs().unwrap()[0];
        assert_eq!(
            run.status,
            RunStatus::Aborted {
                detail: "trace".into()
            }
        );
        assert_eq!(run.output.as_deref(), Some("partial"));
        assert_eq!(run.trace_gap.as_deref(), Some("blob write failed"));
        assert!(run.ended_at.is_some());
    }

    /// 票 59：停止请求与 Run 的结局分开保存；第一次请求的时刻与原因保留，Run 结束后的请求不再记下。
    #[test]
    fn a_stop_request_is_kept_apart_from_how_the_run_ended_and_only_the_first_counts() {
        let mut fx = fx();
        accept(&mut fx, "run-1");
        accept(&mut fx, "run-2");
        fx.store.mark_run_running("run-1").unwrap();

        let first = fx.store.request_run_stop("run-1", "用户请求停止").unwrap();
        let again = fx.store.request_run_stop("run-1", "later").unwrap();
        fx.store
            .finish_run("run-2", &RunStatus::Completed, None)
            .unwrap();
        let ended = fx.store.request_run_stop("run-2", "too late").unwrap();

        assert!(first && !again && !ended);
        let run = fx.store.run_detail("run-1").unwrap().unwrap().run;
        let stop = run.stop_request.expect("the request is kept");
        assert_eq!(stop.reason, "用户请求停止");
        assert!(stop.requested_at > 0);
        assert_eq!(run.status, RunStatus::Running, "a request is not an end");
        assert_eq!(
            fx.store
                .run_detail("run-2")
                .unwrap()
                .unwrap()
                .run
                .stop_request,
            None
        );
    }

    #[test]
    fn unfinished_runs_fail_together_when_the_gateway_goes_away() {
        let mut fx = fx();
        accept(&mut fx, "run-1");
        accept(&mut fx, "run-2");
        accept(&mut fx, "run-3");
        fx.store.mark_run_running("run-2").unwrap();
        fx.store
            .finish_run("run-3", &RunStatus::Completed, Some("ok"))
            .unwrap();

        let mut failed = fx
            .store
            .fail_unfinished_runs(RunFailureStage::Gateway, "控制通道已关闭")
            .unwrap();
        failed.sort();

        assert_eq!(failed, vec!["run-1", "run-2"]);
        let statuses: Vec<_> = fx
            .store
            .runs()
            .unwrap()
            .into_iter()
            .map(|r| (r.id, r.status))
            .collect();
        let gateway = RunStatus::Failed {
            stage: RunFailureStage::Gateway,
            detail: "控制通道已关闭".into(),
        };
        assert!(statuses.contains(&("run-1".into(), gateway.clone())));
        assert!(statuses.contains(&("run-2".into(), gateway)));
        assert!(statuses.contains(&("run-3".into(), RunStatus::Completed)));
    }

    #[test]
    fn a_run_record_survives_reopening_the_core_store() {
        let data = tempfile::tempdir().unwrap();
        let project = tempfile::tempdir().unwrap();
        let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
        let accepted = {
            let mut store = CoreStore::open(area.clone()).unwrap().0;
            let ws = store
                .register_workspace(project.path().to_str().unwrap())
                .unwrap();
            store
                .accept_run(NewRun {
                    run_id: "run-1",
                    workspace_id: &ws.id,
                    input: "hi",
                    binding: &binding("run-1"),
                })
                .unwrap()
        };

        let reopened = CoreStore::open(area).unwrap().0.runs().unwrap();

        assert_eq!(reopened, vec![accepted]);
        assert_eq!(
            Path::new(&reopened[0].workspace_root),
            project.path().canonicalize().unwrap()
        );
    }
}
