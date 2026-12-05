//! 核心库 FTS5 全文检索与同事务同步模块（票 153；票 19 Q14／Q16／Q19／Q22、D1 确认默认）。
//!
//! - 基于 `rusqlite` `bundled` 内置 FTS5（`tokenize='trigram'`）与伴生内容表 `fts_document`；
//! - 所有写入均在来源写事务内使用 `INSERT ... ON CONFLICT(entity_kind, entity_id) DO UPDATE` 原子维护
//!   （绝不使用会绕过 `AFTER DELETE` 触发器的 `INSERT OR REPLACE`）；
//! - 每条入索引正文按 UTF-8 字符边界安全截断至 ≤ 64 KiB，只接收已过宿主脱敏边界的文本，绝不索引原始 Blob；
//! - 内容清理、追踪彻底清除、项目彻底清除及账本重放在同一事务内删除对应 `fts_document` 行，由触发器同步清出 `fts_index`；
//! - 检索经只读 WAL 连接执行（不占主写锁）：≥ 3 字走转义短语 FTS5 `MATCH`，1–2 字走转义 `LIKE` 受限回退（上限 50 条）。

use std::path::Path;
use std::sync::Arc;

use durio_protocol::app::{
    HistoryEntityKind, HistorySearchHit, HistorySearchMode, HistorySearchQuery,
    HistorySearchResult, HistorySnippetRange,
};
use durio_protocol::verification::{CheckOutcome, CheckResult, Conclusion};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};

#[cfg(test)]
use super::CoreStore;
use super::queue::ACTIVE_QUEUE_STATES_SQL;
use super::runs::{enum_text, parse_enum};
use super::terminals::workspace_label;
use super::turns::RUN_TURNS_SQL;
use super::{ObservedReadOnlyConn, StoreCorruptionGate};

/// 单条 FTS 索引正文的最大字节数（票 19 默认值：64 KiB）。
pub const MAX_FTS_BODY_BYTES: usize = 64 * 1024;

const DEFAULT_SEARCH_LIMIT: usize = 50;
const MAX_FTS5_LIMIT: usize = 100;
const MAX_SHORT_QUERY_LIMIT: usize = 50;
const MIN_TRIGRAM_CHARS: usize = 3;
const SNIPPET_BEFORE_CHARS: usize = 48;
const SNIPPET_MAX_CHARS: usize = 180;
const MAX_SNIPPET_MATCHES: usize = 20;

/// 按 UTF-8 字符边界安全截断正文，保证结果字节数 ≤ [`MAX_FTS_BODY_BYTES`]。
pub fn truncate_fts_body(text: &str) -> &str {
    if text.len() <= MAX_FTS_BODY_BYTES {
        return text;
    }
    let mut end = MAX_FTS_BODY_BYTES;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// 一条写入 `fts_document` 的记录。
pub(super) struct FtsDoc<'a> {
    pub entity_kind: HistoryEntityKind,
    pub entity_id: &'a str,
    pub project_id: &'a str,
    pub workspace_id: Option<&'a str>,
    pub task_id: Option<&'a str>,
    pub run_id: Option<&'a str>,
    pub turn_id: Option<&'a str>,
    pub recorded_at: i64,
    pub body: &'a str,
}

/// 同事务插入或更新一条 FTS 文档；正文裁剪为空时删除旧文档。
/// 严格使用 `ON CONFLICT(entity_kind, entity_id) DO UPDATE`，确保 `fts_document_au` 触发器正确清理旧词项。
pub(super) fn upsert_fts_document(tx: &Transaction<'_>, doc: &FtsDoc<'_>) -> rusqlite::Result<()> {
    let kind = enum_text(&doc.entity_kind);
    let trimmed = doc.body.trim();
    if trimmed.is_empty() {
        tx.execute(
            "DELETE FROM fts_document WHERE entity_kind = ?1 AND entity_id = ?2",
            params![kind, doc.entity_id],
        )?;
        return Ok(());
    }
    let body = truncate_fts_body(trimmed);
    tx.execute(
        "INSERT INTO fts_document (
             entity_kind, entity_id, project_id, workspace_id, task_id, run_id, turn_id, recorded_at, body
         )
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT(entity_kind, entity_id) DO UPDATE SET
             project_id = excluded.project_id,
             workspace_id = excluded.workspace_id,
             task_id = excluded.task_id,
             run_id = excluded.run_id,
             turn_id = excluded.turn_id,
             recorded_at = excluded.recorded_at,
             body = excluded.body",
        params![
            kind,
            doc.entity_id,
            doc.project_id,
            doc.workspace_id,
            doc.task_id,
            doc.run_id,
            doc.turn_id,
            doc.recorded_at,
            body,
        ],
    )?;
    Ok(())
}

/// 同步项目名称（`projectTitle`）。
pub(super) fn upsert_project_title(
    tx: &Transaction<'_>,
    project_id: &str,
    name: &str,
    recorded_at: i64,
) -> rusqlite::Result<()> {
    upsert_fts_document(
        tx,
        &FtsDoc {
            entity_kind: HistoryEntityKind::ProjectTitle,
            entity_id: project_id,
            project_id,
            workspace_id: None,
            task_id: None,
            run_id: None,
            turn_id: None,
            recorded_at,
            body: name,
        },
    )
}

/// 同步已脱敏的用户输入（`turnInput`；`run_id` 留空以兼容共享 Turn）。
pub(super) fn upsert_turn_input(
    tx: &Transaction<'_>,
    turn_id: &str,
    project_id: &str,
    workspace_id: &str,
    task_id: &str,
    input: &str,
    recorded_at: i64,
) -> rusqlite::Result<()> {
    upsert_fts_document(
        tx,
        &FtsDoc {
            entity_kind: HistoryEntityKind::TurnInput,
            entity_id: turn_id,
            project_id,
            workspace_id: Some(workspace_id),
            task_id: Some(task_id),
            run_id: None,
            turn_id: Some(turn_id),
            recorded_at,
            body: input,
        },
    )
}

/// 从当前事务里的 `run` 行同步模型最终回复（`runOutput`）：已内容清理或输出为空时不入索引并清除旧文档。
pub(super) fn sync_run_output(tx: &Transaction<'_>, run_id: &str) -> rusqlite::Result<()> {
    type RunFtsRow = (
        String,
        String,
        String,
        String,
        Option<String>,
        i64,
        Option<i64>,
    );
    let row: Option<RunFtsRow> = tx
        .query_row(
            "SELECT project_id, workspace_id, task_id, turn_id, output,
                    coalesce(ended_at, accepted_at), content_cleared_at
             FROM run WHERE id = ?1",
            [run_id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            },
        )
        .optional()?;
    let Some((project_id, workspace_id, task_id, turn_id, output, recorded_at, cleared_at)) = row
    else {
        return Ok(());
    };
    let body = if cleared_at.is_some() {
        ""
    } else {
        output.as_deref().unwrap_or("")
    };
    upsert_fts_document(
        tx,
        &FtsDoc {
            entity_kind: HistoryEntityKind::RunOutput,
            entity_id: run_id,
            project_id: &project_id,
            workspace_id: Some(&workspace_id),
            task_id: Some(&task_id),
            run_id: Some(run_id),
            turn_id: Some(&turn_id),
            recorded_at,
            body,
        },
    )
}

/// 同步 Verification 检查结论（`verificationCheck`）；调用方仅在所属 Run 未清理时调用。
pub(super) fn upsert_verification_check(
    tx: &Transaction<'_>,
    tool_call_id: &str,
    item_key: &str,
    result: &CheckResult,
    ended_at: i64,
) -> rusqlite::Result<()> {
    let scope: Option<(String, String, String, String, String)> = tx
        .query_row(
            "SELECT r.project_id, r.workspace_id, r.task_id, r.id, r.turn_id
             FROM tool_call t
             JOIN run r ON r.id = t.run_id
             WHERE t.id = ?1 AND r.content_cleared_at IS NULL",
            [tool_call_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?;
    let Some((project_id, workspace_id, task_id, run_id, turn_id)) = scope else {
        return Ok(());
    };
    let body = format_check_body(item_key, result);
    upsert_fts_document(
        tx,
        &FtsDoc {
            entity_kind: HistoryEntityKind::VerificationCheck,
            entity_id: tool_call_id,
            project_id: &project_id,
            workspace_id: Some(&workspace_id),
            task_id: Some(&task_id),
            run_id: Some(&run_id),
            turn_id: Some(&turn_id),
            recorded_at: ended_at,
            body: &body,
        },
    )
}

/// 同步 Verification 人工需求确认（`verificationConfirmation`）。
pub(super) fn upsert_verification_confirmation(
    tx: &Transaction<'_>,
    confirmation_id: &str,
    task_id: &str,
    note: &str,
    confirmed_at: i64,
) -> rusqlite::Result<()> {
    let Some((project_id, workspace_id)) = task_project_workspace(tx, task_id)? else {
        return Ok(());
    };
    upsert_fts_document(
        tx,
        &FtsDoc {
            entity_kind: HistoryEntityKind::VerificationConfirmation,
            entity_id: confirmation_id,
            project_id: &project_id,
            workspace_id: Some(&workspace_id),
            task_id: Some(task_id),
            run_id: None,
            turn_id: None,
            recorded_at: confirmed_at,
            body: note,
        },
    )
}

/// 同步 Verification 带缺口结束记录（`verificationGap`）。
pub(super) fn upsert_verification_gap(
    tx: &Transaction<'_>,
    gap_id: &str,
    task_id: &str,
    conclusion: Conclusion,
    reason: &str,
    accepted_at: i64,
) -> rusqlite::Result<()> {
    let Some((project_id, workspace_id)) = task_project_workspace(tx, task_id)? else {
        return Ok(());
    };
    let body = format_gap_body(conclusion, reason);
    upsert_fts_document(
        tx,
        &FtsDoc {
            entity_kind: HistoryEntityKind::VerificationGap,
            entity_id: gap_id,
            project_id: &project_id,
            workspace_id: Some(&workspace_id),
            task_id: Some(task_id),
            run_id: None,
            turn_id: None,
            recorded_at: accepted_at,
            body: &body,
        },
    )
}

/// 追踪内容清理同事务删除：移除该 Run 的文档（`runOutput`／`verificationCheck`）以及该 Run 关联全部 Turn
/// （初始 Turn ∪ `run_followup` Turn）已清空的 `turnInput`，绝不误删仍被活跃 `run_queue` 或未清理兄弟 Run 持有的 Turn 文档。
pub(super) fn delete_for_cleaned_run(tx: &Transaction<'_>, run_id: &str) -> rusqlite::Result<()> {
    tx.execute(
        &format!(
            "DELETE FROM fts_document
             WHERE run_id = ?1
                OR (
                    entity_kind = 'turnInput'
                    AND turn_id IN ({RUN_TURNS_SQL})
                    AND NOT EXISTS (
                        SELECT 1 FROM run_queue q
                        WHERE q.turn_id = fts_document.turn_id AND q.{ACTIVE_QUEUE_STATES_SQL}
                    )
                    AND NOT EXISTS (
                        SELECT 1 FROM run r
                        WHERE r.id <> ?1 AND r.content_cleared_at IS NULL
                          AND (
                              r.turn_id = fts_document.turn_id
                              OR EXISTS (
                                  SELECT 1 FROM run_followup rf
                                  WHERE rf.run_id = r.id AND rf.turn_id = fts_document.turn_id
                              )
                          )
                    )
                )"
        ),
        [run_id],
    )?;
    Ok(())
}

/// 追踪彻底清除同事务删除：移除该 Run 的 FTS 行；若相关 Turn（初始 + 追问）不再被其他 Run／排队项共享，
/// 同时移除这些 Turn 的 `turnInput` 行。
pub(super) fn delete_for_erased_run(
    tx: &Transaction<'_>,
    run_id: &str,
    unshared_turn_ids: &[String],
) -> rusqlite::Result<()> {
    tx.execute("DELETE FROM fts_document WHERE run_id = ?1", [run_id])?;
    for turn_id in unshared_turn_ids {
        tx.execute(
            "DELETE FROM fts_document WHERE entity_kind = 'turnInput' AND turn_id = ?1",
            [turn_id],
        )?;
    }
    Ok(())
}

/// 追踪彻底清除删除整个 Task 时的同事务清理（含人工确认与带缺口结束文档）。
pub(super) fn delete_for_erased_task(tx: &Transaction<'_>, task_id: &str) -> rusqlite::Result<()> {
    tx.execute("DELETE FROM fts_document WHERE task_id = ?1", [task_id])?;
    Ok(())
}

/// 项目彻底清除叶到根首步同事务清理：移除归属该项目或其任意子实体的全部 FTS 文档。
pub(super) fn delete_for_erased_project(
    tx: &Transaction<'_>,
    project_id: &str,
    workspaces_json: &str,
    tasks_json: &str,
    runs_json: &str,
    turns_json: &str,
) -> rusqlite::Result<()> {
    tx.execute(
        "DELETE FROM fts_document
         WHERE project_id = ?1
            OR workspace_id IN (SELECT value FROM json_each(?2))
            OR task_id IN (SELECT value FROM json_each(?3))
            OR run_id IN (SELECT value FROM json_each(?4))
            OR turn_id IN (SELECT value FROM json_each(?5))",
        params![
            project_id,
            workspaces_json,
            tasks_json,
            runs_json,
            turns_json
        ],
    )?;
    Ok(())
}

/// 在独立只读 WAL 连接上执行历史全文检索，避免阻塞主写锁（测试直调入口）。
#[cfg(test)]
pub fn search_history_at(
    db_path: &Path,
    query: &HistorySearchQuery,
) -> rusqlite::Result<HistorySearchResult> {
    search_history_observed(db_path, query, None)
}

/// 在受 `StoreCorruptionGate` 观测的独立只读 WAL 连接上执行历史全文检索（票 152／153）。
pub(crate) fn search_history_observed(
    db_path: &Path,
    query: &HistorySearchQuery,
    corruption: Option<Arc<StoreCorruptionGate>>,
) -> rusqlite::Result<HistorySearchResult> {
    let conn = ObservedReadOnlyConn::open(db_path, corruption)?;
    conn.observe(search_history_on_conn(&conn, query))
}

#[cfg(test)]
impl CoreStore {
    /// 在当前核心库连接上执行历史全文检索（产品路径经 [`search_history_at`] 在独立只读 WAL 连接执行）。
    pub fn search_history(
        &self,
        query: &HistorySearchQuery,
    ) -> rusqlite::Result<HistorySearchResult> {
        search_history_on_conn(&self.conn, query)
    }

    /// 测试用：执行 SQLite FTS5 内置 `integrity-check`，核验 `fts_index` 与 `fts_document` 零漂移、零幽灵词项。
    pub fn verify_fts_integrity_for_test(&self) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO fts_index(fts_index) VALUES('integrity-check')",
            [],
        )?;
        Ok(())
    }
}

fn search_history_on_conn(
    conn: &Connection,
    query: &HistorySearchQuery,
) -> rusqlite::Result<HistorySearchResult> {
    let trimmed = query.query.trim();
    if trimmed.is_empty() {
        return Ok(HistorySearchResult {
            query: String::new(),
            mode: HistorySearchMode::Fts5Trigram,
            hits: Vec::new(),
            truncated: false,
        });
    }
    let mode = if trimmed.chars().count() >= MIN_TRIGRAM_CHARS {
        HistorySearchMode::Fts5Trigram
    } else {
        HistorySearchMode::ShortQueryFallback
    };
    if trimmed.contains('\0') {
        return Ok(HistorySearchResult {
            query: trimmed.to_owned(),
            mode,
            hits: Vec::new(),
            truncated: false,
        });
    }
    let project_id = query
        .project_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let kinds_json: Option<String> = query
        .entity_kinds
        .as_ref()
        .filter(|kinds| !kinds.is_empty())
        .map(|kinds| {
            let names: Vec<String> = kinds.iter().map(enum_text).collect();
            serde_json::to_string(&names).expect("实体类型列表可序列化")
        });
    let max_limit = match mode {
        HistorySearchMode::Fts5Trigram => MAX_FTS5_LIMIT,
        HistorySearchMode::ShortQueryFallback => MAX_SHORT_QUERY_LIMIT,
    };
    let limit = query
        .limit
        .map_or(DEFAULT_SEARCH_LIMIT.min(max_limit), |n| {
            (n as usize).clamp(1, max_limit)
        });
    let fetch_limit = i64::try_from(limit + 1).expect("检索上限在有效范围内");

    let (sql, pattern) = match mode {
        HistorySearchMode::Fts5Trigram => (FTS5_SEARCH_SQL, fts5_phrase_query(trimmed)),
        HistorySearchMode::ShortQueryFallback => (SHORT_FALLBACK_SQL, escape_like_literal(trimmed)),
    };
    let mut stmt = conn.prepare(sql)?;
    let mut hits: Vec<HistorySearchHit> = stmt
        .query_map(
            params![pattern, project_id, kinds_json, fetch_limit],
            |row| hit_from_row(row, trimmed),
        )?
        .collect::<rusqlite::Result<_>>()?;
    let truncated = hits.len() > limit;
    hits.truncate(limit);
    Ok(HistorySearchResult {
        query: trimmed.to_owned(),
        mode,
        hits,
        truncated,
    })
}

macro_rules! hit_select_columns {
    () => {
        "d.entity_kind,
         d.entity_id,
         d.project_id,
         p.name,
         p.archived_at IS NOT NULL,
         d.workspace_id,
         w.root_path,
         coalesce(w.removed_at IS NOT NULL, 0),
         d.task_id,
         coalesce(
             d.run_id,
             CASE WHEN d.turn_id IS NOT NULL
                  THEN coalesce(
                      (SELECT r.id FROM run r WHERE r.turn_id = d.turn_id ORDER BY r.rowid DESC LIMIT 1),
                      (SELECT rf.run_id FROM run_followup rf WHERE rf.turn_id = d.turn_id ORDER BY rf.rowid DESC LIMIT 1)
                  )
             END
         ),
         d.turn_id,
         d.recorded_at,
         d.body"
    };
}

const FTS5_SEARCH_SQL: &str = concat!(
    "SELECT ",
    hit_select_columns!(),
    " FROM fts_index
      JOIN fts_document d ON d.id = fts_index.rowid
      JOIN project p ON p.id = d.project_id
      LEFT JOIN workspace w ON w.id = d.workspace_id
      WHERE fts_index MATCH ?1
        AND (?2 IS NULL OR d.project_id = ?2)
        AND (?3 IS NULL OR d.entity_kind IN (SELECT value FROM json_each(?3)))
      ORDER BY d.recorded_at DESC, d.id DESC
      LIMIT ?4"
);

const SHORT_FALLBACK_SQL: &str = concat!(
    "SELECT ",
    hit_select_columns!(),
    " FROM fts_document d
      JOIN project p ON p.id = d.project_id
      LEFT JOIN workspace w ON w.id = d.workspace_id
      WHERE d.body LIKE ?1 ESCAPE '\\'
        AND (?2 IS NULL OR d.project_id = ?2)
        AND (?3 IS NULL OR d.entity_kind IN (SELECT value FROM json_each(?3)))
      ORDER BY d.recorded_at DESC, d.id DESC
      LIMIT ?4"
);

fn hit_from_row(row: &Row<'_>, needle: &str) -> rusqlite::Result<HistorySearchHit> {
    let (entity_kind, entity_id, project_id, project_name, project_archived) =
        row_entity_project(row)?;
    let (workspace_id, workspace_label, workspace_removed) = row_workspace(row)?;
    let (task_id, run_id, turn_id, recorded_at, body) = row_links_body(row)?;
    let (snippet, matches) = build_snippet(&body, needle);
    Ok(HistorySearchHit {
        entity_kind,
        entity_id,
        project_id,
        project_name,
        project_archived,
        workspace_id,
        workspace_label,
        workspace_removed,
        task_id,
        run_id,
        turn_id,
        recorded_at,
        snippet,
        matches,
    })
}

fn row_entity_project(
    row: &Row<'_>,
) -> rusqlite::Result<(HistoryEntityKind, String, String, String, bool)> {
    let kind_raw: String = row.get(0)?;
    let entity_kind: HistoryEntityKind = parse_enum(&kind_raw)?;
    Ok((
        entity_kind,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
    ))
}

fn row_workspace(row: &Row<'_>) -> rusqlite::Result<(Option<String>, Option<String>, bool)> {
    let workspace_id: Option<String> = row.get(5)?;
    let root_path: Option<String> = row.get(6)?;
    let workspace_removed: bool = row.get(7)?;
    let label = root_path.as_deref().map(workspace_label);
    Ok((workspace_id, label, workspace_removed))
}

type LinksBody = (Option<String>, Option<String>, Option<String>, i64, String);

fn row_links_body(row: &Row<'_>) -> rusqlite::Result<LinksBody> {
    Ok((
        row.get(8)?,
        row.get(9)?,
        row.get(10)?,
        row.get(11)?,
        row.get(12)?,
    ))
}

fn task_project_workspace(
    tx: &Transaction<'_>,
    task_id: &str,
) -> rusqlite::Result<Option<(String, String)>> {
    tx.query_row(
        "SELECT project_id, workspace_id FROM task WHERE id = ?1",
        [task_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
}

fn conclusion_text(conclusion: Conclusion) -> &'static str {
    match conclusion {
        Conclusion::Passed => "通过 passed",
        Conclusion::Failed => "失败 failed",
        Conclusion::Unverified => "未验证 unverified",
    }
}

fn format_check_body(item_key: &str, result: &CheckResult) -> String {
    let mut parts: Vec<String> = Vec::new();
    let key = item_key.trim();
    if !key.is_empty() {
        parts.push(key.to_owned());
    }
    parts.push(conclusion_text(result.conclusion).to_owned());
    let detail = match &result.outcome {
        CheckOutcome::AssertionFailed { detail }
        | CheckOutcome::InfrastructureFailed { detail }
        | CheckOutcome::MissingOutput { detail }
        | CheckOutcome::ZeroTests { detail } => Some(detail.as_str()),
        CheckOutcome::Passed { .. } | CheckOutcome::RequiredSkip { .. } => None,
    };
    if let Some(detail) = detail.map(str::trim).filter(|s| !s.is_empty()) {
        parts.push(detail.to_owned());
    }
    for problem in &result.problems {
        let piece = format!("{} {}", problem.path.trim(), problem.message.trim());
        let trimmed = piece.trim();
        if !trimmed.is_empty() {
            parts.push(trimmed.to_owned());
        }
    }
    parts.join(" ")
}

fn format_gap_body(conclusion: Conclusion, reason: &str) -> String {
    let reason = reason.trim();
    if reason.is_empty() {
        conclusion_text(conclusion).to_owned()
    } else {
        format!("{} {reason}", conclusion_text(conclusion))
    }
}

/// 将用户输入转义为 FTS5 字面量短语查询：保留所有标点、操作符与保留词为字面字符，绝不触发 FTS 语法错误。
fn fts5_phrase_query(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\""))
}

/// 将 1–2 字短词转义为 `LIKE ... ESCAPE '\'` 字面量子串模式。
fn escape_like_literal(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('%');
    for ch in text.chars() {
        if matches!(ch, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('%');
    out
}

fn normalize_snippet_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut prev_cr = false;
    for ch in text.chars() {
        if ch == '\n' && prev_cr {
            prev_cr = false;
            continue;
        }
        prev_cr = ch == '\r';
        if matches!(ch, '\r' | '\n' | '\t') {
            out.push(' ');
        } else {
            out.push(ch);
        }
    }
    out
}

fn char_eq_fold(a: char, b: char) -> bool {
    a == b || a.to_lowercase().eq(b.to_lowercase())
}

fn find_char_match(haystack: &[char], needle: &[char], from: usize) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() || from > haystack.len() - needle.len() {
        return None;
    }
    let last = haystack.len() - needle.len();
    for start in from..=last {
        if haystack[start..start + needle.len()]
            .iter()
            .zip(needle.iter())
            .all(|(&a, &b)| char_eq_fold(a, b))
        {
            return Some(start);
        }
    }
    None
}

/// 生成带上下文窗口的安全摘录及按 UTF-16 偏移对齐的高亮区间。
fn build_snippet(body: &str, needle: &str) -> (String, Vec<HistorySnippetRange>) {
    let norm_body = normalize_snippet_text(body);
    let norm_needle = normalize_snippet_text(needle);
    let body_chars: Vec<char> = norm_body.chars().collect();
    let needle_chars: Vec<char> = norm_needle.chars().collect();
    if body_chars.is_empty() {
        return (String::new(), Vec::new());
    }

    let first_match = find_char_match(&body_chars, &needle_chars, 0);
    let (win_start, win_end) = if body_chars.len() <= SNIPPET_MAX_CHARS {
        (0, body_chars.len())
    } else if let Some(pos) = first_match {
        let start = pos.saturating_sub(SNIPPET_BEFORE_CHARS);
        let end = (start + SNIPPET_MAX_CHARS).min(body_chars.len());
        let start = end.saturating_sub(SNIPPET_MAX_CHARS);
        (start, end)
    } else {
        (0, SNIPPET_MAX_CHARS.min(body_chars.len()))
    };

    let mut snippet_chars = Vec::with_capacity((win_end - win_start) + 2);
    if win_start > 0 {
        snippet_chars.push('…');
    }
    snippet_chars.extend_from_slice(&body_chars[win_start..win_end]);
    if win_end < body_chars.len() {
        snippet_chars.push('…');
    }

    let mut utf16_offsets = Vec::with_capacity(snippet_chars.len() + 1);
    let mut acc: u32 = 0;
    utf16_offsets.push(0);
    for &ch in &snippet_chars {
        acc += ch.len_utf16() as u32;
        utf16_offsets.push(acc);
    }

    let mut matches = Vec::new();
    let mut cursor = usize::from(win_start > 0);
    let search_end = snippet_chars.len() - usize::from(win_end < body_chars.len());
    while matches.len() < MAX_SNIPPET_MATCHES {
        let Some(pos) = find_char_match(&snippet_chars[..search_end], &needle_chars, cursor) else {
            break;
        };
        let end = pos + needle_chars.len();
        matches.push(HistorySnippetRange {
            start: utf16_offsets[pos],
            end: utf16_offsets[end],
        });
        cursor = end;
    }

    let snippet: String = snippet_chars.into_iter().collect();
    (snippet, matches)
}

#[cfg(test)]
mod tests;
