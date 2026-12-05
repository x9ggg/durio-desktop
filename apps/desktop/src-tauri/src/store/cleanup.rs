//! 追踪内容清理（票 129、票 133）：就地清空 Run 的内容列，留下骨架、用量与费用。
//! 预演走独立只读连接或纯只读查询，不写 WAL、不长时间占住 `Mutex<CoreStore>`；
//! 正式执行仍在单个写事务内复核保护条件，与账本写入一起提交。

use std::collections::{HashMap, HashSet};

use durio_protocol::app::{
    CleanupRefusal, ContentCleanup, RunSelection, SharedAttachment, SkippedRun,
};
use rusqlite::{Connection, params};

use durio_protocol::git::GitHead;
use durio_protocol::git_effects::{GitEffect, ToolGitEffects};
use durio_protocol::verification::CheckResult;

use super::CoreStore;
use super::erasure::{Erased, parse, refusal_text, scrub_requirement};
use super::queue::ACTIVE_QUEUE_STATES_SQL;
use super::recovery::UNSETTLED_WRITERS;
use super::runs::{RunScope, insert_blob, run_unfinished, selection_values, selection_where};
use super::turns::RUN_TURNS_SQL;
use crate::blob_store::BlobRef;

/// 原内容的位置换上的说明：复制进验证记录的输入摘录与工具输出摘出的问题（评审修复 P-1）。界面另有同一句。
pub const CLEARED_INPUT: &str = "内容已清理";

/// 清理的方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cleaning {
    /// 只求出结果，不改动（确认框用）。
    Preview,
    /// 清理可以清理的 Run；`whole` 为真时，有任何一个不能清理就整次不做。
    Clean { whole: bool },
    /// 快照恢复后按账本重放：不论此刻状态都清理。
    Replay,
}

/// 一个 Run 此刻能否清理。
enum Standing {
    Cleanable,
    Cleared,
    Refused(CleanupRefusal),
}

/// 预演与执行共用的目标范围：按已求出的一组 Run 身份，或直接按选择条件（避免为预演先读出 100 万个 ID）。
pub(super) enum Target<'a> {
    Ids(&'a [String]),
    Selection {
        scope: RunScope<'a>,
        selection: &'a RunSelection,
    },
}

/// 准备清理的一条 Run 事实（包含初始 Turn 与全部追问 Turn）。
struct CleanableRun {
    run_id: String,
    turn_ids: Vec<String>,
    accepted_at: i64,
}

/// 追踪清理与彻底清除预演用的只读一致快照（票 133）：独立只读连接 + `busy_timeout` + WAL 读事务。
/// 在短暂持锁内打开并固定快照后即可释放 `Mutex<CoreStore>`，预演期间不阻塞主线程与事件摄取，也不写 WAL。
pub struct CleanupSnapshot {
    conn: super::ObservedReadOnlyConn,
    blob_columns: Vec<(String, String)>,
}

impl CoreStore {
    /// 打开一份用于清理／彻底清除预演的只读一致快照（票 133）。
    pub fn cleanup_snapshot(&self) -> rusqlite::Result<CleanupSnapshot> {
        let blob_columns = self.blob_reference_columns()?;
        let conn = self.open_read_only_snapshot()?;
        Ok(CleanupSnapshot { conn, blob_columns })
    }

    /// 清理 `run_ids` 里能清理的 Run（核心库里没有的忽略），在一个事务里完成；`before_commit` 在提交之前
    /// 拿到结果（写账本），失败则整次不做。可空的内容列置空；必填的文本写空串，必填的 Blob 引用改指 `empty`。
    pub fn clean_run_content(
        &mut self,
        run_ids: &[String],
        empty: &BlobRef,
        now: i64,
        cleaning: Cleaning,
        before_commit: impl FnOnce(&ContentCleanup) -> Result<(), String>,
    ) -> Result<ContentCleanup, String> {
        // 裁定 T3b：执行（不是预演或重放）没有完成时写明「内容清理未完成」与原因；只有账本已落盘而提交失败另有说法。
        let failed = |e: String| match cleaning {
            Cleaning::Clean { .. } => format!("内容清理未完成：{e}"),
            _ => e,
        };
        let columns = self
            .blob_reference_columns()
            .map_err(|e| failed(e.to_string()))?;
        let deduped = dedup_ids(run_ids);
        if cleaning == Cleaning::Preview {
            let (done, _) =
                preview_cleanup_on_conn(&self.conn, &columns, Target::Ids(&deduped), empty.id())
                    .map_err(|e| failed(e.to_string()))?;
            return Ok(done);
        }
        let tx = self.conn.transaction().map_err(|e| failed(e.to_string()))?;
        let (mut done, to_clear) = classify_cleanup(&tx, Target::Ids(&deduped), cleaning)
            .map_err(|e| failed(e.to_string()))?;
        if let Cleaning::Clean { whole: true } = cleaning
            && !done.skipped.is_empty()
        {
            return Err(failed(format!(
                "有 {} 个 Run 不能清理：{}",
                done.skipped.len(),
                done.skipped
                    .iter()
                    .map(|s| format!("{}（{}）", s.run_id, refusal_text(s.reason)))
                    .collect::<Vec<_>>()
                    .join("、")
            )));
        }
        if !to_clear.is_empty() {
            let attachments =
                collect_attachments(&tx, &to_clear).map_err(|e| failed(e.to_string()))?;
            insert_blob(&tx, empty, now).map_err(|e| failed(e.to_string()))?;
            for run in &to_clear {
                clear(&tx, &run.run_id, empty.id(), now).map_err(|e| failed(e.to_string()))?;
                done.cleared.push(run.run_id.clone());
            }
            done.shared_attachments =
                shared_after_cleanup(&tx, &columns, attachments, empty.id(), &to_clear)
                    .map_err(|e| failed(e.to_string()))?;
        }
        let ledgered = !done.cleared.is_empty();
        if ledgered {
            before_commit(&done).map_err(failed)?;
        }
        // 已定 T3：账本已落盘而核心库提交失败时，账本里的意图在快照恢复（或下次重放）时补做。
        tx.commit().map_err(|e| match ledgered {
            true => format!("当前清理未完成，意图已记账，恢复后会补做（{e}）"),
            false => failed(e.to_string()),
        })?;
        Ok(done)
    }

    /// 这些 Run 中最早的受理时刻；没有时为 None（列出应用内副本用，评审修复 D-2）。
    pub fn earliest_accepted(&self, run_ids: &[String]) -> rusqlite::Result<Option<i64>> {
        if run_ids.is_empty() {
            return Ok(None);
        }
        self.conn.query_row(
            "SELECT min(accepted_at) FROM run WHERE id IN (SELECT value FROM json_each(?1))",
            [serde_json::to_string(run_ids).expect("Run 身份可以序列化")],
            |r| r.get(0),
        )
    }
}

impl CleanupSnapshot {
    /// 只读预演追踪内容清理，同时返回将被清理 Run 中最早的受理时刻（票 133）。
    #[cfg(test)]
    pub fn preview_content_cleanup(
        &self,
        workspace_id: &str,
        selection: &RunSelection,
        empty_blob_id: &str,
    ) -> rusqlite::Result<(ContentCleanup, Option<i64>)> {
        self.preview_content_cleanup_in(RunScope::Workspace(workspace_id), selection, empty_blob_id)
    }

    /// 按显式作用域只读预演追踪内容清理（票 133／148）。
    pub fn preview_content_cleanup_in(
        &self,
        scope: RunScope<'_>,
        selection: &RunSelection,
        empty_blob_id: &str,
    ) -> rusqlite::Result<(ContentCleanup, Option<i64>)> {
        preview_cleanup_on_conn(
            &self.conn,
            &self.blob_columns,
            Target::Selection { scope, selection },
            empty_blob_id,
        )
    }

    /// 按显式作用域只读查询选择对应的改动批次（票 133／148），避免按 Run 逐条循环查询。
    pub fn selection_batches_in(
        &self,
        scope: RunScope<'_>,
        selection: &RunSelection,
    ) -> rusqlite::Result<Vec<(String, String)>> {
        super::erasure::selection_batches_in(&self.conn, scope, selection)
    }

    /// 只读预演追踪彻底清除（票 133）。
    #[cfg(test)]
    pub fn preview_trace_erasure(
        &self,
        workspace_id: &str,
        selection: &RunSelection,
        held: &HashMap<String, CleanupRefusal>,
    ) -> rusqlite::Result<Erased> {
        self.preview_trace_erasure_in(RunScope::Workspace(workspace_id), selection, held)
    }

    /// 按显式作用域只读预演追踪彻底清除（票 133／148）。
    pub fn preview_trace_erasure_in(
        &self,
        scope: RunScope<'_>,
        selection: &RunSelection,
        held: &HashMap<String, CleanupRefusal>,
    ) -> rusqlite::Result<Erased> {
        super::erasure::preview_erasure_on_conn(
            &self.conn,
            &self.blob_columns,
            Target::Selection { scope, selection },
            held,
        )
    }

    /// 只读统计指定项目在核心库中的占用、行数与独占／共享 Blob 分布（票 149）。
    pub fn project_storage(
        &self,
        project_id: &str,
    ) -> rusqlite::Result<Option<super::project_erasure::ProjectCoreStorage>> {
        super::project_erasure::project_storage_on_conn(&self.conn, &self.blob_columns, project_id)
    }

    /// 只读预演项目彻底清除：占用统计、共享 Blob 与活跃执行阻塞资源（票 149）。
    pub fn preview_project_erasure(
        &self,
        project_id: &str,
    ) -> rusqlite::Result<Option<super::project_erasure::ProjectErasurePreviewCore>> {
        super::project_erasure::preview_project_erasure_on_conn(
            &self.conn,
            &self.blob_columns,
            project_id,
        )
    }
}

/// 保持首次出现顺序去重 `run_ids`（M4）。
pub(super) fn dedup_ids(run_ids: &[String]) -> Vec<String> {
    let mut seen = HashSet::with_capacity(run_ids.len());
    run_ids
        .iter()
        .filter(|id| seen.insert(id.as_str()))
        .cloned()
        .collect()
}

/// 存在未结束暂停记录的 Run 集合（唯一 SQL 谓词；供内容清理、彻底清除与项目归档共用）。
pub(super) const OPEN_RUN_PAUSES: &str =
    "SELECT DISTINCT run_id FROM run_pause WHERE ended_at IS NULL";

/// 进程占用与暂停的公共 CTE（票 133、票 137）：内容清理与彻底清除的预演、执行共用同一份判断。
pub(super) fn process_ctes() -> String {
    format!(
        "paused(run_id) AS (
             {OPEN_RUN_PAUSES}
         ),
         running_proc(run_id) AS (
             SELECT run_id FROM tool_call WHERE state = 'running'
             UNION
             SELECT coalesce(j.source_run_id, i.run_id)
             FROM terminal_instance i
             LEFT JOIN background_job_instance bji ON bji.instance_id = i.id
             LEFT JOIN background_job j ON j.id = bji.job_id
             WHERE i.ended_at IS NULL AND coalesce(j.source_run_id, i.run_id) IS NOT NULL
         ),
         unsettled(run_id) AS (
             SELECT DISTINCT run_id FROM ({UNSETTLED_WRITERS}) WHERE run_id IS NOT NULL
         )"
    )
}

fn preview_cleanup_on_conn(
    conn: &Connection,
    columns: &[(String, String)],
    target: Target<'_>,
    empty_blob_id: &str,
) -> rusqlite::Result<(ContentCleanup, Option<i64>)> {
    let (mut done, to_clear) = classify_cleanup(conn, target, Cleaning::Preview)?;
    let earliest = to_clear.iter().map(|r| r.accepted_at).min();
    done.cleared = to_clear.iter().map(|r| r.run_id.clone()).collect();
    if !to_clear.is_empty() {
        let attachments = collect_attachments(conn, &to_clear)?;
        done.shared_attachments =
            shared_after_cleanup(conn, columns, attachments, empty_blob_id, &to_clear)?;
    }
    Ok((done, earliest))
}

/// 单条集合查询归类全部目标 Run（票 133、票 137），预演与执行事务内复核共用同一查询与优先级。
fn classify_cleanup(
    conn: &Connection,
    target: Target<'_>,
    cleaning: Cleaning,
) -> rusqlite::Result<(ContentCleanup, Vec<CleanableRun>)> {
    let mut done = ContentCleanup {
        cleared: vec![],
        already_cleared: vec![],
        skipped: vec![],
        shared_attachments: vec![],
        copies: vec![],
        copies_unverified: None,
    };
    let mut to_clear = vec![];
    let ctes = process_ctes();
    let unfinished = run_unfinished("r");
    let select = format!(
        "SELECT r.id, r.turn_id, r.accepted_at, r.content_cleared_at IS NOT NULL,
                p.run_id IS NOT NULL, {unfinished}, rp.run_id IS NOT NULL, u.run_id IS NOT NULL"
    );
    let joins = "LEFT JOIN paused p ON p.run_id = r.id
                 LEFT JOIN running_proc rp ON rp.run_id = r.id
                 LEFT JOIN unsettled u ON u.run_id = r.id";

    let mut visit = |r: &rusqlite::Row<'_>| -> rusqlite::Result<()> {
        let run_id: String = r.get(0)?;
        let turn_id: String = r.get(1)?;
        let accepted_at: i64 = r.get(2)?;
        let already_cleared: bool = r.get(3)?;
        let paused: bool = r.get(4)?;
        let is_unfinished: bool = r.get(5)?;
        let proc_running: bool = r.get(6)?;
        let proc_unsettled: bool = r.get(7)?;
        let standing = match (
            already_cleared,
            paused,
            is_unfinished,
            proc_running,
            proc_unsettled,
        ) {
            (true, _, _, _, _) => Standing::Cleared,
            (false, true, _, _, _) => Standing::Refused(CleanupRefusal::Paused),
            (false, false, true, _, _) => Standing::Refused(CleanupRefusal::Running),
            (false, false, false, true, _) => Standing::Refused(CleanupRefusal::ProcessesRunning),
            (false, false, false, false, true) => {
                Standing::Refused(CleanupRefusal::ProcessesUnconfirmed)
            }
            (false, false, false, false, false) => Standing::Cleanable,
        };
        match (standing, cleaning) {
            (Standing::Cleared, _) => done.already_cleared.push(run_id),
            (Standing::Refused(reason), Cleaning::Preview | Cleaning::Clean { .. }) => {
                done.skipped.push(SkippedRun { run_id, reason });
            }
            _ => to_clear.push(CleanableRun {
                run_id,
                turn_ids: vec![turn_id],
                accepted_at,
            }),
        }
        Ok(())
    };

    match target {
        Target::Ids(ids) => {
            if ids.is_empty() {
                return Ok((done, to_clear));
            }
            let sql = format!(
                "WITH {ctes}
                 {select}
                 FROM json_each(?1) s
                 JOIN run r ON r.id = s.value
                 {joins}
                 ORDER BY s.key"
            );
            let mut stmt = conn.prepare(&sql)?;
            let mut rows = stmt.query([serde_json::to_string(ids).expect("Run 身份可以序列化")])?;
            while let Some(row) = rows.next()? {
                visit(row)?;
            }
        }
        Target::Selection { scope, selection } => {
            if matches!(selection, RunSelection::Runs { run_ids } if run_ids.is_empty()) {
                return Ok((done, to_clear));
            }
            let where_clause = selection_where("r", scope, selection);
            let sql = format!(
                "WITH {ctes}
                 {select}
                 FROM run r
                 {joins}
                 WHERE {where_clause}
                 ORDER BY r.rowid DESC"
            );
            let values = selection_values(scope, selection);
            let mut stmt = conn.prepare(&sql)?;
            let mut rows = stmt.query(rusqlite::params_from_iter(values))?;
            while let Some(row) = rows.next()? {
                visit(row)?;
            }
        }
    }
    if !to_clear.is_empty() {
        let ids_json = serde_json::to_string(
            &to_clear
                .iter()
                .map(|r| r.run_id.as_str())
                .collect::<Vec<_>>(),
        )
        .expect("Run 身份可以序列化");
        let mut by_run: HashMap<String, Vec<String>> = HashMap::new();
        let mut stmt = conn.prepare(
            "SELECT run_id, turn_id FROM run_followup
             WHERE run_id IN (SELECT value FROM json_each(?1))
             ORDER BY seq_in_run ASC",
        )?;
        let mut rows = stmt.query([&ids_json])?;
        while let Some(r) = rows.next()? {
            by_run
                .entry(r.get::<_, String>(0)?)
                .or_default()
                .push(r.get::<_, String>(1)?);
        }
        for run in &mut to_clear {
            if let Some(extra) = by_run.remove(&run.run_id) {
                for tid in extra {
                    if !run.turn_ids.contains(&tid) {
                        run.turn_ids.push(tid);
                    }
                }
            }
        }
    }
    Ok((done, to_clear))
}

/// 一条已发送附件的路径与内容 Blob。
pub(super) struct TurnAttachment {
    pub path: Option<String>,
    pub blob: String,
}

/// 一次读取全部已发送附件（按 turn_id 分组并保持 ordinal 顺序），避免按 Run 逐条查询。
pub(super) fn all_attachments(
    conn: &Connection,
) -> rusqlite::Result<HashMap<String, Vec<TurnAttachment>>> {
    let mut by_turn: HashMap<String, Vec<TurnAttachment>> = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT turn_id, path, snapshot_blob FROM turn_context
         WHERE role = 'attachment' AND snapshot_blob IS NOT NULL
         ORDER BY turn_id, ordinal",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let turn_id: String = r.get(0)?;
        by_turn.entry(turn_id).or_default().push(TurnAttachment {
            path: r.get(1)?,
            blob: r.get(2)?,
        });
    }
    Ok(by_turn)
}

fn collect_attachments(
    conn: &Connection,
    runs: &[CleanableRun],
) -> rusqlite::Result<Vec<(String, Option<String>, String)>> {
    let by_turn = all_attachments(conn)?;
    if by_turn.is_empty() {
        return Ok(vec![]);
    }
    let mut found = vec![];
    for run in runs {
        for turn_id in &run.turn_ids {
            if let Some(items) = by_turn.get(turn_id) {
                for item in items {
                    found.push((run.run_id.clone(), item.path.clone(), item.blob.clone()));
                }
            }
        }
    }
    Ok(found)
}

fn shared_after_cleanup(
    conn: &Connection,
    columns: &[(String, String)],
    attachments: Vec<(String, Option<String>, String)>,
    empty_id: &str,
    to_clear: &[CleanableRun],
) -> rusqlite::Result<Vec<SharedAttachment>> {
    if attachments.is_empty() {
        return Ok(vec![]);
    }
    let cleared_runs: HashSet<&str> = to_clear.iter().map(|r| r.run_id.as_str()).collect();
    let cleared_turns: HashSet<&str> = to_clear
        .iter()
        .flat_map(|r| r.turn_ids.iter().map(String::as_str))
        .collect();
    let mut cache: HashMap<String, bool> = HashMap::new();
    let mut shared = vec![];
    for (run_id, path, blob) in attachments {
        let still_held = match cache.get(&blob) {
            Some(&held) => held,
            None => {
                let held = referenced_after_cleanup(
                    conn,
                    columns,
                    &blob,
                    empty_id,
                    &cleared_runs,
                    &cleared_turns,
                )?;
                cache.insert(blob, held);
                held
            }
        };
        if still_held {
            shared.push(SharedAttachment { run_id, path });
        }
    }
    Ok(shared)
}

/// 判断附件 `blob` 在本次内容清理后是否仍被其他未清理记录引用（票 133、M4）。
/// 清理会把所选 Run 的 6 个内容 Blob 列改为 `empty_id`；排除本次清理集合以及（当 `blob == empty_id`
/// 时）已清理 Run 的占位引用，确保预演与执行 100% 一致且 0 字节附件不会误报为 `SharedAttachment`。
fn referenced_after_cleanup(
    conn: &Connection,
    columns: &[(String, String)],
    blob: &str,
    empty_id: &str,
    cleared_runs: &HashSet<&str>,
    cleared_turns: &HashSet<&str>,
) -> rusqlite::Result<bool> {
    let ignore_cleared_placeholder = blob == empty_id;
    let is_cleared_run = |run_id: &str, cleared_at: Option<i64>| {
        cleared_runs.contains(run_id) || (ignore_cleared_placeholder && cleared_at.is_some())
    };
    for (table, column) in columns {
        let held = match (table.as_str(), column.as_str()) {
            ("attempt", "request_blob" | "response_blob") => {
                let sql = format!(
                    "SELECT r.id, r.content_cleared_at FROM attempt a
                     JOIN model_request m ON m.id = a.model_request_id
                     JOIN run r ON r.id = m.run_id
                     WHERE a.\"{column}\" = ?1"
                );
                any_uncleaned_run(conn, &sql, blob, &is_cleared_run)?
            }
            ("tool_call", "output_blob") => any_uncleaned_run(
                conn,
                "SELECT r.id, r.content_cleared_at FROM tool_call c
                 JOIN run r ON r.id = c.run_id
                 WHERE c.output_blob = ?1",
                blob,
                &is_cleared_run,
            )?,
            ("tool_step", "output_blob") => any_uncleaned_run(
                conn,
                "SELECT r.id, r.content_cleared_at FROM tool_step s
                 JOIN tool_call c ON c.id = s.tool_call_id
                 JOIN run r ON r.id = c.run_id
                 WHERE s.output_blob = ?1",
                blob,
                &is_cleared_run,
            )?,
            ("turn", "prompt_blob") => any_uncleaned_turn(
                conn,
                "SELECT id FROM turn WHERE prompt_blob = ?1",
                blob,
                ignore_cleared_placeholder,
                cleared_turns,
            )?,
            ("turn_context", "snapshot_blob") => any_uncleaned_turn(
                conn,
                "SELECT DISTINCT turn_id FROM turn_context WHERE snapshot_blob = ?1",
                blob,
                ignore_cleared_placeholder,
                cleared_turns,
            )?,
            ("replace_checkpoint_entry", "before_blob") => conn.query_row(
                "SELECT EXISTS (SELECT 1 FROM replace_checkpoint_entry WHERE before_blob = ?1)",
                [blob],
                |r| r.get(0),
            )?,
            _ => conn.query_row(
                &format!("SELECT EXISTS (SELECT 1 FROM \"{table}\" WHERE \"{column}\" = ?1)"),
                [blob],
                |r| r.get(0),
            )?,
        };
        if held {
            return Ok(true);
        }
    }
    Ok(false)
}

fn any_uncleaned_run(
    conn: &Connection,
    sql: &str,
    blob: &str,
    is_cleared: &impl Fn(&str, Option<i64>) -> bool,
) -> rusqlite::Result<bool> {
    let mut stmt = conn.prepare(sql)?;
    let mut rows = stmt.query([blob])?;
    while let Some(r) = rows.next()? {
        let run_id: String = r.get(0)?;
        let cleared_at: Option<i64> = r.get(1)?;
        if !is_cleared(&run_id, cleared_at) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn any_uncleaned_turn(
    conn: &Connection,
    sql: &str,
    blob: &str,
    ignore_cleared_placeholder: bool,
    cleared_turns: &HashSet<&str>,
) -> rusqlite::Result<bool> {
    let mut stmt = conn.prepare(sql)?;
    let mut rows = stmt.query([blob])?;
    while let Some(r) = rows.next()? {
        let turn_id: String = r.get(0)?;
        if cleared_turns.contains(turn_id.as_str()) {
            continue;
        }
        if !ignore_cleared_placeholder {
            return Ok(true);
        }
        let held_by_uncleaned: bool = conn.query_row(
            &format!(
                "SELECT EXISTS (SELECT 1 FROM run WHERE turn_id = ?1 AND content_cleared_at IS NULL)
                     OR EXISTS (
                         SELECT 1 FROM run_followup f
                         JOIN run r ON r.id = f.run_id
                         WHERE f.turn_id = ?1 AND r.content_cleared_at IS NULL
                     )
                     OR EXISTS (
                         SELECT 1 FROM run_queue WHERE turn_id = ?1 AND {ACTIVE_QUEUE_STATES_SQL}
                     )"
            ),
            [&turn_id],
            |row| row.get(0),
        )?;
        if held_by_uncleaned {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(super) fn referenced(
    conn: &Connection,
    columns: &[(String, String)],
    blob: &str,
) -> rusqlite::Result<bool> {
    let any = columns
        .iter()
        .map(|(table, column)| {
            format!("EXISTS (SELECT 1 FROM \"{table}\" WHERE \"{column}\" = ?1)")
        })
        .collect::<Vec<_>>()
        .join(" OR ");
    conn.query_row(&format!("SELECT {any}"), [blob], |r| r.get(0))
}

fn clear(
    tx: &rusqlite::Transaction<'_>,
    run_id: &str,
    empty: &str,
    now: i64,
) -> rusqlite::Result<()> {
    let turns = format!("({RUN_TURNS_SQL})");
    // 用户消息的 Blob 有无表示受理时是否记录了上下文（票 60），所以改指空内容，不置空。
    // 票 173：覆盖该 Run 的初始 Turn 与全部追问 Turn，使用 NOT EXISTS 规避可空 `run_queue.turn_id` 的 SQL 三值逻辑，
    // 且绝不误改仍被活跃排队项或未清理兄弟 Run 持有的 Turn。
    tx.execute(
        &format!(
            "UPDATE turn SET input = '', prompt_blob = iif(prompt_blob IS NULL, NULL, ?2)
             WHERE id IN {turns}
               AND NOT EXISTS (
                   SELECT 1 FROM run_queue q
                   WHERE q.turn_id = turn.id AND q.{ACTIVE_QUEUE_STATES_SQL}
               )
               AND NOT EXISTS (
                   SELECT 1 FROM run r
                   WHERE r.id <> ?1 AND r.content_cleared_at IS NULL
                     AND (
                         r.turn_id = turn.id
                         OR EXISTS (SELECT 1 FROM run_followup rf WHERE rf.run_id = r.id AND rf.turn_id = turn.id)
                     )
               )"
        ),
        [run_id, empty],
    )?;
    tx.execute(
        &format!(
            "UPDATE turn_context SET trigger_path = NULL, snapshot_blob = iif(snapshot_blob IS NULL, NULL, ?2)
             WHERE turn_id IN {turns}
               AND NOT EXISTS (
                   SELECT 1 FROM run_queue q
                   WHERE q.turn_id = turn_context.turn_id AND q.{ACTIVE_QUEUE_STATES_SQL}
               )
               AND NOT EXISTS (
                   SELECT 1 FROM run r
                   WHERE r.id <> ?1 AND r.content_cleared_at IS NULL
                     AND (
                         r.turn_id = turn_context.turn_id
                         OR EXISTS (SELECT 1 FROM run_followup rf WHERE rf.run_id = r.id AND rf.turn_id = turn_context.turn_id)
                     )
               )"
        ),
        [run_id, empty],
    )?;
    tx.execute(
        "UPDATE attempt SET request_blob = ?2, response_blob = iif(response_blob IS NULL, NULL, ?2)
         WHERE model_request_id IN (SELECT id FROM model_request WHERE run_id = ?1)",
        [run_id, empty],
    )?;
    clear_commands(tx, run_id)?;
    tx.execute(
        "UPDATE tool_call SET output_blob = iif(output_blob IS NULL, NULL, ?2) WHERE run_id = ?1",
        [run_id, empty],
    )?;
    tx.execute(
        "UPDATE tool_step SET target = NULL, output_blob = iif(output_blob IS NULL, NULL, ?2)
         WHERE tool_call_id IN (SELECT id FROM tool_call WHERE run_id = ?1)",
        [run_id, empty],
    )?;
    tx.execute(
        "UPDATE approval SET purpose = '' WHERE run_id = ?1",
        [run_id],
    )?;
    clear_free_text(tx, run_id)?;
    let task: String = tx.query_row("SELECT task_id FROM run WHERE id = ?1", [run_id], |r| {
        r.get(0)
    })?;
    scrub_requirement(tx, &task, run_id, CLEARED_INPUT)?;
    scrub_check_problems(tx, run_id)?;
    super::fts::delete_for_cleaned_run(tx, run_id)?;
    tx.execute(
        "UPDATE run SET output = NULL, content_cleared_at = ?2 WHERE id = ?1",
        params![run_id, now],
    )?;
    Ok(())
}

/// 已定 T1：导出视为内容的自由文本同样清掉（与导出一致）。必填的说明换成 [`CLEARED_INPUT`]，状态、哈希、大小
/// 与时间保留；审批资源只清路径、保留 action；Git 效果保留状态与 SHA，只换掉分支名与未采集的说明。
fn clear_free_text(tx: &rusqlite::Transaction<'_>, run_id: &str) -> rusqlite::Result<()> {
    let calls = "(SELECT id FROM tool_call WHERE run_id = ?1)";
    let turns = format!("({RUN_TURNS_SQL})");
    for sql in [
        "UPDATE run SET status_detail = iif(status_detail IS NULL, NULL, ?2) WHERE id = ?1"
            .to_owned(),
        format!(
            "UPDATE turn_context SET detail = iif(detail IS NULL, NULL, ?2)
             WHERE turn_id IN {turns}
               AND NOT EXISTS (
                   SELECT 1 FROM run_queue q
                   WHERE q.turn_id = turn_context.turn_id AND q.{ACTIVE_QUEUE_STATES_SQL}
               )
               AND NOT EXISTS (
                   SELECT 1 FROM run r
                   WHERE r.id <> ?1 AND r.content_cleared_at IS NULL
                     AND (
                         r.turn_id = turn_context.turn_id
                         OR EXISTS (SELECT 1 FROM run_followup rf WHERE rf.run_id = r.id AND rf.turn_id = turn_context.turn_id)
                     )
               )"
        ),
        "UPDATE run_followup SET reason = iif(reason IS NULL, NULL, ?2) WHERE run_id = ?1"
            .to_owned(),
        "UPDATE attempt SET error = iif(error IS NULL, NULL, ?2)
         WHERE model_request_id IN (SELECT id FROM model_request WHERE run_id = ?1)"
            .to_owned(),
        "UPDATE tool_call SET detail = iif(detail IS NULL, NULL, ?2) WHERE run_id = ?1".to_owned(),
        format!(
            "UPDATE tool_step SET detail = iif(detail IS NULL, NULL, ?2) WHERE tool_call_id IN {calls}"
        ),
        "UPDATE approval SET detail = iif(detail IS NULL, NULL, ?2) WHERE run_id = ?1".to_owned(),
    ] {
        tx.execute(&sql, [run_id, CLEARED_INPUT])?;
    }
    // 裁定 T1b：资源只清掉路径，action 留作历史（保留作业的授权仍读作保留）；已清理 Run 的批准不参与授权匹配。
    let approvals: Vec<(String, String)> = tx
        .prepare("SELECT id, resources FROM approval WHERE run_id = ?1")?
        .query_map([run_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, text) in approvals {
        let mut resources: Vec<crate::approvals::Resource> = parse(&text)?;
        for resource in &mut resources {
            resource.requested.clear();
            resource.resolved.clear();
        }
        tx.execute(
            "UPDATE approval SET resources = ?2 WHERE id = ?1",
            params![id, serde_json::to_string(&resources).expect("资源可序列化")],
        )?;
    }
    let effects: Vec<(String, String)> = tx
        .prepare(
            "SELECT id, git_effects FROM tool_call WHERE run_id = ?1 AND git_effects IS NOT NULL",
        )?
        .query_map([run_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (call, text) in effects {
        let scrubbed = without_names(parse(&text)?);
        tx.execute(
            "UPDATE tool_call SET git_effects = ?2 WHERE id = ?1",
            params![
                call,
                serde_json::to_string(&scrubbed).expect("Git 效果可以序列化")
            ],
        )?;
    }
    Ok(())
}

/// Git 效果里的分支名与未采集说明换成 [`CLEARED_INPUT`]。
fn without_names(effects: ToolGitEffects) -> ToolGitEffects {
    let name = || CLEARED_INPUT.to_owned();
    let head = |head: GitHead| match head {
        GitHead::Branch { .. } => GitHead::Branch { name: name() },
        detached => detached,
    };
    match effects {
        ToolGitEffects::NotCollected { .. } => ToolGitEffects::NotCollected { detail: name() },
        ToolGitEffects::Changed {
            effects,
            attribution_uncertain,
            started_at,
            ended_at,
        } => ToolGitEffects::Changed {
            effects: effects
                .into_iter()
                .map(|effect| match effect {
                    GitEffect::BranchSwitched { from, to } => GitEffect::BranchSwitched {
                        from: head(from),
                        to: head(to),
                    },
                    GitEffect::BranchCreated { sha, .. } => {
                        GitEffect::BranchCreated { name: name(), sha }
                    }
                    GitEffect::BranchDeleted { sha, .. } => {
                        GitEffect::BranchDeleted { name: name(), sha }
                    }
                    GitEffect::HistoryRewritten { before, after, .. } => {
                        GitEffect::HistoryRewritten {
                            branch: name(),
                            before,
                            after,
                        }
                    }
                    GitEffect::BranchAdvanced { before, after, .. } => GitEffect::BranchAdvanced {
                        branch: name(),
                        before,
                        after,
                    },
                    other => other,
                })
                .collect(),
            attribution_uncertain,
            started_at,
            ended_at,
        },
        unchanged => unchanged,
    }
}

/// 这个 Run 的检查从工具输出里摘出的问题：说明换成 [`CLEARED_INPUT`]，文件与行号保留。
fn scrub_check_problems(tx: &rusqlite::Transaction<'_>, run_id: &str) -> rusqlite::Result<()> {
    let rows: Vec<(String, String)> = tx
        .prepare(
            "SELECT c.tool_call_id, c.result FROM verification_check c
             JOIN tool_call t ON t.id = c.tool_call_id WHERE t.run_id = ?1",
        )?
        .query_map([run_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (call, text) in rows {
        let mut result: CheckResult = parse(&text)?;
        without_problem_text(&mut result);
        tx.execute(
            "UPDATE verification_check SET result = ?2 WHERE tool_call_id = ?1",
            params![
                call,
                serde_json::to_string(&result).expect("检查结果可以序列化")
            ],
        )?;
    }
    Ok(())
}

/// 清去这个 Run 的工具调用命令，以及它经 `dev_server` 启动、只属于它的会话命令（用户自己的终端与别的 Run 的
/// 会话不动）。两者都编进待核对对象的 binding（评审修复 P-2／P-8）：原先适用的解除改记清理后的 binding，
/// 同一对象仍然适用；原先已失配的只抹去命令，另加标记使它保持失配。
fn clear_commands(tx: &rusqlite::Transaction<'_>, run_id: &str) -> rusqlite::Result<()> {
    let current = "SELECT c.binding FROM recovery_process_current c JOIN process_recovery p
         ON c.kind = p.kind AND c.holder_id = p.holder_id WHERE p.id = ?1";
    let before: Vec<(String, String, String)> = tx
        .prepare(
            "SELECT p.id, p.binding, c.binding FROM process_recovery p JOIN recovery_process_current c
             ON c.kind = p.kind AND c.holder_id = p.holder_id WHERE c.run_id = ?1",
        )?
        .query_map([run_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    tx.execute(
        "UPDATE tool_call SET command = '' WHERE run_id = ?1",
        [run_id],
    )?;
    tx.execute(
        "UPDATE terminal_session SET command = '' WHERE id IN (SELECT session_id FROM terminal_instance WHERE run_id = ?1)
         AND NOT EXISTS (SELECT 1 FROM terminal_instance i WHERE i.session_id = terminal_session.id
           AND (i.run_id IS NULL OR i.run_id <> ?1))",
        [run_id],
    )?;
    for (id, stored, was) in before {
        let now: String = tx.query_row(current, [&id], |r| r.get(0))?;
        let rebound = match (now == was, stored == was) {
            (true, _) => continue,
            (false, true) => now,
            (false, false) => tx.query_row(
                "SELECT json_set(?1, '$.command', '', '$.stale_when_cleaned', json('true'))",
                [&stored],
                |r| r.get(0),
            )?,
        };
        tx.execute(
            "UPDATE process_recovery SET binding = ?2 WHERE id = ?1",
            params![id, rebound],
        )?;
    }
    Ok(())
}

/// 检查结果里从工具输出摘出的问题说明换成 [`CLEARED_INPUT`]（文件与行号保留）。
pub(super) fn without_problem_text(result: &mut CheckResult) {
    for problem in &mut result.problems {
        problem.message = CLEARED_INPUT.to_owned();
    }
}
