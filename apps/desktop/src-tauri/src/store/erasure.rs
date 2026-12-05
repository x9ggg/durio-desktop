//! 追踪彻底清除（票 130、票 133）：删除所选 Run 的原始记录与统计贡献、只属于它们的 Turn／Session／Task、
//! 改动批次与检查点，写一条历史缺口。仍属于存活对象的记录只断开指向被删对象的引用（裁定 durio-judge-125b
//! 第 1–7 条）。预演走只读查询，不写 WAL；执行仍在单个写事务内复核保护条件。

use std::collections::{BTreeSet, HashMap, HashSet};

use durio_protocol::app::{
    CleanupRefusal, HistoryGap, RunSelection, SharedAttachment, SkippedRun, TraceErasure,
};
use durio_protocol::verification::{ItemJudgment, PlanItem, PlanSource};
use rusqlite::{Connection, Transaction, params};

use super::CoreStore;
use super::checkpoints::{batch_pinned, batch_restoring};
use super::cleanup::{Target, all_attachments, dedup_ids, process_ctes, referenced};
use super::queue::ACTIVE_QUEUE_STATES_SQL;
use super::runs::{RunScope, run_unfinished, selection_values, selection_where};

/// 需求来源里来自已清除 Turn 的摘录换成这句（裁定第 5 条）。
pub const ERASED_INPUT: &str = "来源输入已彻底清除";
/// 带缺口结束采用的证据（ToolCall）已彻底清除时，在该缺口的失效原因里记下这句（裁定第 5 条）。
pub const ERASED_EVIDENCE: &str = "证据已彻底清除";
/// 票 135 之前已落库记录的兼容文案：仅用于读回不含 `evidenceErased` 字段的旧记录。
pub(super) const LEGACY_ERASED_EVIDENCE: &str = "证据已彻底清除";

/// 彻底清除的方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Erasing {
    /// 只求出结果，不改动（确认框用）。
    Preview,
    /// 清除可以清除的 Run；`whole` 为真时，有任何一个不能清除就整次不做。
    Erase { whole: bool },
    /// 快照恢复后按账本重放：账本里已获准的 Run 不论此刻状态都清除。
    Replay,
}

/// 一次彻底清除的结果，以及被清除的 Run 中最早的受理时刻（列出应用内副本用；没有清除时为 None）。
pub struct Erased {
    pub done: TraceErasure,
    pub earliest: Option<i64>,
}

impl CoreStore {
    /// 选择对应的改动批次（Run、批次），供调用方在事务之外判断批次的保留理由（票 133）。
    pub fn selection_batches_in(
        &self,
        scope: RunScope<'_>,
        selection: &RunSelection,
    ) -> rusqlite::Result<Vec<(String, String)>> {
        selection_batches_in(&self.conn, scope, selection)
    }

    /// 彻底清除 `run_ids` 里能清除的 Run（核心库里没有的忽略），在一个事务里完成。`held` 是事务之外判断出的批次
    /// 保留理由（按 Run）；固定与恢复中在事务里再核对一次。`before_commit` 在提交之前拿到结果（写账本），失败则
    /// 整次不做。
    pub fn erase_runs(
        &mut self,
        run_ids: &[String],
        held: &HashMap<String, CleanupRefusal>,
        now: i64,
        erasing: Erasing,
        before_commit: impl FnOnce(&TraceErasure) -> Result<(), String>,
    ) -> Result<Erased, String> {
        let columns = self.blob_reference_columns().map_err(|e| e.to_string())?;
        let deduped = dedup_ids(run_ids);
        if erasing == Erasing::Preview {
            return preview_erasure_on_conn(&self.conn, &columns, Target::Ids(&deduped), held)
                .map_err(|e| e.to_string());
        }
        let tx = self.conn.transaction().map_err(|e| e.to_string())?;
        let (mut done, doomed) = classify_erasure(&tx, Target::Ids(&deduped), held, erasing)
            .map_err(|e| e.to_string())?;
        if let Erasing::Erase { whole: true } = erasing
            && !done.skipped.is_empty()
        {
            return Err(format!(
                "有 {} 个 Run 不能彻底清除：{}",
                done.skipped.len(),
                done.skipped
                    .iter()
                    .map(|s| format!("{}（{}）", s.run_id, refusal_text(s.reason)))
                    .collect::<Vec<_>>()
                    .join("、")
            ));
        }
        let earliest = doomed.iter().map(|d| d.accepted_at).min();
        if !doomed.is_empty() {
            let attachments = collect_attachments(&tx, &doomed).map_err(|e| e.to_string())?;
            for run in &doomed {
                erase(&tx, run, now).map_err(|e| e.to_string())?;
                done.erased.push(run.run_id.clone());
            }
            if !attachments.is_empty() {
                let mut cache: HashMap<String, bool> = HashMap::new();
                for (run_id, path, blob) in attachments {
                    let still_held = match cache.get(&blob) {
                        Some(&held) => held,
                        None => {
                            let held =
                                referenced(&tx, &columns, &blob).map_err(|e| e.to_string())?;
                            cache.insert(blob, held);
                            held
                        }
                    };
                    if still_held {
                        done.shared_attachments
                            .push(SharedAttachment { run_id, path });
                    }
                }
            }
            record_gaps(&tx, &doomed, now).map_err(|e| e.to_string())?;
        }
        if !done.erased.is_empty() {
            before_commit(&done)?;
        }
        tx.commit().map_err(|e| e.to_string())?;
        Ok(Erased { done, earliest })
    }

    /// 一个 Task 涉及的历史缺口：它的部分 Run 已被彻底清除，合计不再完整。
    pub fn task_history_gaps(&self, task_id: &str) -> rusqlite::Result<Vec<HistoryGap>> {
        gaps(
            &self.conn,
            "WHERE EXISTS (SELECT 1 FROM json_each(task_ids) WHERE value = ?1)",
            task_id,
        )
    }

    /// 一个 Workspace 的全部历史缺口，按写入顺序（导出经 [`super::TraceSnapshot`] 读同一份）。
    #[cfg(test)]
    pub fn workspace_history_gaps(&self, workspace_id: &str) -> rusqlite::Result<Vec<HistoryGap>> {
        gaps(&self.conn, "WHERE workspace_id = ?1", workspace_id)
    }
}

pub(super) fn selection_batches_in(
    conn: &Connection,
    scope: RunScope<'_>,
    selection: &RunSelection,
) -> rusqlite::Result<Vec<(String, String)>> {
    if matches!(selection, RunSelection::Runs { run_ids } if run_ids.is_empty()) {
        return Ok(vec![]);
    }
    let where_clause = selection_where("r", scope, selection);
    let sql = format!(
        "SELECT b.run_id, b.id FROM change_batch b
         JOIN run r ON r.id = b.run_id
         WHERE {where_clause}
         ORDER BY r.rowid DESC, b.seq"
    );
    let values = selection_values(scope, selection);
    conn.prepare(&sql)?
        .query_map(rusqlite::params_from_iter(values), |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?
        .collect()
}

pub(super) fn gaps(
    conn: &Connection,
    condition: &str,
    value: &str,
) -> rusqlite::Result<Vec<HistoryGap>> {
    conn.prepare(&format!(
        "SELECT workspace_id, task_ids, from_at, to_at, erased_at FROM history_gap {condition} ORDER BY id"
    ))?
    .query_map([value], history_gap_row)?
    .collect()
}

pub(super) fn gaps_for_project_workspace(
    conn: &Connection,
    project_id: &str,
    workspace_id: &str,
) -> rusqlite::Result<Vec<HistoryGap>> {
    conn.prepare(
        "SELECT workspace_id, task_ids, from_at, to_at, erased_at
         FROM history_gap
         WHERE project_id = ?1 AND workspace_id = ?2
         ORDER BY id",
    )?
    .query_map(params![project_id, workspace_id], history_gap_row)?
    .collect()
}

fn history_gap_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<HistoryGap> {
    let tasks: String = r.get(1)?;
    Ok(HistoryGap {
        workspace_id: r.get(0)?,
        task_ids: serde_json::from_str(&tasks).unwrap_or_default(),
        from: r.get(2)?,
        to: r.get(3)?,
        erased_at: r.get(4)?,
    })
}

/// 拒绝原因的说明（宿主报错用；界面另有文案）。
pub(super) fn refusal_text(reason: CleanupRefusal) -> &'static str {
    match reason {
        CleanupRefusal::Running => "尚未结束，请先结束",
        CleanupRefusal::Paused => "已暂停，请先结束",
        CleanupRefusal::Pinned => "有已固定的批次",
        CleanupRefusal::PendingReview => "有待审阅的批次",
        CleanupRefusal::Conflict => "有冲突处理中的批次",
        CleanupRefusal::Restoring => "有恢复中的批次",
        CleanupRefusal::ProcessesRunning => "请先停止该 Run 启动的命令、开发服务器或后台作业",
        CleanupRefusal::ProcessesUnconfirmed => "进程是否已停止尚未确认，请先处理进程恢复",
    }
}

/// 被清除的一个 Run 的身份与关系（包含初始 Turn 与全部追问 Turn）。
struct Doomed {
    run_id: String,
    project_id: String,
    workspace_id: String,
    task_id: String,
    turn_id: String,
    followup_turn_ids: Vec<String>,
    accepted_at: i64,
}

impl Doomed {
    fn all_turn_ids(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.turn_id.as_str())
            .chain(self.followup_turn_ids.iter().map(String::as_str))
    }
}

pub(super) fn preview_erasure_on_conn(
    conn: &Connection,
    columns: &[(String, String)],
    target: Target<'_>,
    held: &HashMap<String, CleanupRefusal>,
) -> rusqlite::Result<Erased> {
    let (mut done, doomed) = classify_erasure(conn, target, held, Erasing::Preview)?;
    done.erased = doomed.iter().map(|d| d.run_id.clone()).collect();
    if !doomed.is_empty() {
        let attachments = collect_attachments(conn, &doomed)?;
        done.shared_attachments = shared_after_erasure(conn, columns, attachments, &doomed)?;
    }
    Ok(Erased {
        done,
        earliest: doomed.iter().map(|d| d.accepted_at).min(),
    })
}

/// 单条集合查询归类全部目标 Run（票 133、票 137），复用未结束、固定、恢复中与进程占用的唯一谓词。
fn classify_erasure(
    conn: &Connection,
    target: Target<'_>,
    held: &HashMap<String, CleanupRefusal>,
    erasing: Erasing,
) -> rusqlite::Result<(TraceErasure, Vec<Doomed>)> {
    let mut done = TraceErasure {
        erased: vec![],
        skipped: vec![],
        shared_attachments: vec![],
        copies: vec![],
        copies_unverified: None,
    };
    let mut doomed = vec![];
    let ctes = format!(
        "{},
         pinned(run_id) AS (
             SELECT DISTINCT b.run_id FROM change_batch b WHERE {}
         ),
         restoring(run_id) AS (
             SELECT DISTINCT b.run_id FROM change_batch b WHERE {}
         )",
        process_ctes(),
        batch_pinned("b"),
        batch_restoring("b")
    );
    let unfinished = run_unfinished("r");
    let select = format!(
        "SELECT r.id, r.project_id, r.workspace_id, r.task_id, r.turn_id, t.accepted_at,
                p.run_id IS NOT NULL, {unfinished}, rp.run_id IS NOT NULL,
                u.run_id IS NOT NULL, pin.run_id IS NOT NULL, res.run_id IS NOT NULL"
    );
    let joins = "JOIN turn t ON t.id = r.turn_id
                 LEFT JOIN paused p ON p.run_id = r.id
                 LEFT JOIN running_proc rp ON rp.run_id = r.id
                 LEFT JOIN unsettled u ON u.run_id = r.id
                 LEFT JOIN pinned pin ON pin.run_id = r.id
                 LEFT JOIN restoring res ON res.run_id = r.id";

    let mut visit = |r: &rusqlite::Row<'_>| -> rusqlite::Result<()> {
        let run = Doomed {
            run_id: r.get(0)?,
            project_id: r.get(1)?,
            workspace_id: r.get(2)?,
            task_id: r.get(3)?,
            turn_id: r.get(4)?,
            followup_turn_ids: vec![],
            accepted_at: r.get(5)?,
        };
        let refusal = if erasing == Erasing::Replay {
            None
        } else {
            let paused: bool = r.get(6)?;
            let is_unfinished: bool = r.get(7)?;
            let proc_running: bool = r.get(8)?;
            let proc_unsettled: bool = r.get(9)?;
            let pinned: bool = r.get(10)?;
            let restoring: bool = r.get(11)?;
            match () {
                () if paused => Some(CleanupRefusal::Paused),
                () if is_unfinished => Some(CleanupRefusal::Running),
                () if proc_running => Some(CleanupRefusal::ProcessesRunning),
                () if proc_unsettled => Some(CleanupRefusal::ProcessesUnconfirmed),
                () if pinned => Some(CleanupRefusal::Pinned),
                () if restoring => Some(CleanupRefusal::Restoring),
                () => held.get(&run.run_id).copied(),
            }
        };
        match refusal {
            Some(reason) => done.skipped.push(SkippedRun {
                run_id: run.run_id,
                reason,
            }),
            None => doomed.push(run),
        }
        Ok(())
    };

    match target {
        Target::Ids(ids) => {
            if ids.is_empty() {
                return Ok((done, doomed));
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
                return Ok((done, doomed));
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
    if !doomed.is_empty() {
        let ids_json =
            serde_json::to_string(&doomed.iter().map(|d| d.run_id.as_str()).collect::<Vec<_>>())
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
        for run in &mut doomed {
            if let Some(extra) = by_run.remove(&run.run_id) {
                for tid in extra {
                    if tid != run.turn_id && !run.followup_turn_ids.contains(&tid) {
                        run.followup_turn_ids.push(tid);
                    }
                }
            }
        }
    }
    Ok((done, doomed))
}

fn collect_attachments(
    conn: &Connection,
    doomed: &[Doomed],
) -> rusqlite::Result<Vec<(String, Option<String>, String)>> {
    let by_turn = all_attachments(conn)?;
    if by_turn.is_empty() {
        return Ok(vec![]);
    }
    let mut found = vec![];
    for run in doomed {
        for turn_id in run.all_turn_ids() {
            if let Some(items) = by_turn.get(turn_id) {
                for item in items {
                    found.push((run.run_id.clone(), item.path.clone(), item.blob.clone()));
                }
            }
        }
    }
    Ok(found)
}

fn shared_after_erasure(
    conn: &Connection,
    columns: &[(String, String)],
    attachments: Vec<(String, Option<String>, String)>,
    doomed: &[Doomed],
) -> rusqlite::Result<Vec<SharedAttachment>> {
    if attachments.is_empty() {
        return Ok(vec![]);
    }
    let doomed_runs: HashSet<&str> = doomed.iter().map(|d| d.run_id.as_str()).collect();
    let doomed_turns: HashSet<&str> = doomed.iter().flat_map(Doomed::all_turn_ids).collect();
    let doomed_tasks: HashSet<&str> = doomed.iter().map(|d| d.task_id.as_str()).collect();
    let mut cache: HashMap<String, bool> = HashMap::new();
    let mut shared = vec![];
    for (run_id, path, blob) in attachments {
        let still_held = match cache.get(&blob) {
            Some(&held) => held,
            None => {
                let held = referenced_after_erasure(
                    conn,
                    columns,
                    &blob,
                    &doomed_runs,
                    &doomed_turns,
                    &doomed_tasks,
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

/// 只读预演用：不执行 DELETE，精确判断 `blob` 在删除 `doomed_runs` 后是否仍被其他存活记录引用（票 133）。
fn referenced_after_erasure(
    conn: &Connection,
    columns: &[(String, String)],
    blob: &str,
    doomed_runs: &HashSet<&str>,
    doomed_turns: &HashSet<&str>,
    doomed_tasks: &HashSet<&str>,
) -> rusqlite::Result<bool> {
    for (table, column) in columns {
        let held = match (table.as_str(), column.as_str()) {
            ("attempt", "request_blob" | "response_blob") => any_surviving_run(
                conn,
                &format!(
                    "SELECT m.run_id FROM attempt a
                     JOIN model_request m ON m.id = a.model_request_id
                     WHERE a.\"{column}\" = ?1"
                ),
                blob,
                doomed_runs,
            )?,
            ("tool_call", "output_blob") => any_surviving_run(
                conn,
                "SELECT run_id FROM tool_call WHERE output_blob = ?1",
                blob,
                doomed_runs,
            )?,
            ("tool_step", "output_blob") => any_surviving_run(
                conn,
                "SELECT c.run_id FROM tool_step s
                 JOIN tool_call c ON c.id = s.tool_call_id
                 WHERE s.output_blob = ?1",
                blob,
                doomed_runs,
            )?,
            ("turn", "prompt_blob") => any_surviving_turn(
                conn,
                "SELECT id FROM turn WHERE prompt_blob = ?1",
                blob,
                doomed_turns,
                doomed_runs,
            )?,
            ("turn_context", "snapshot_blob") => any_surviving_turn(
                conn,
                "SELECT DISTINCT turn_id FROM turn_context WHERE snapshot_blob = ?1",
                blob,
                doomed_turns,
                doomed_runs,
            )?,
            ("checkpoint_entry", "content_blob") => {
                let mut stmt = conn.prepare(
                    "SELECT DISTINCT b1.run_id, b2.run_id
                     FROM checkpoint_entry e
                     LEFT JOIN change_batch b1 ON b1.baseline_id = e.checkpoint_id
                     LEFT JOIN change_batch_result res ON res.checkpoint_id = e.checkpoint_id
                     LEFT JOIN change_batch b2 ON b2.id = res.batch_id
                     WHERE e.content_blob = ?1",
                )?;
                let mut rows = stmt.query([blob])?;
                let mut surviving = false;
                while let Some(r) = rows.next()? {
                    let owner: Option<String> = r.get::<_, Option<String>>(0)?.or(r.get(1)?);
                    if owner.is_none_or(|run_id| !doomed_runs.contains(run_id.as_str())) {
                        surviving = true;
                        break;
                    }
                }
                surviving
            }
            ("verification_check", "inputs_blob") => {
                let mut stmt = conn.prepare(
                    "SELECT c.run_id, p.task_id
                     FROM verification_check vc
                     JOIN tool_call c ON c.id = vc.tool_call_id
                     JOIN verification_plan p ON p.id = vc.plan_id
                     WHERE vc.inputs_blob = ?1",
                )?;
                let mut rows = stmt.query([blob])?;
                let mut surviving = false;
                while let Some(r) = rows.next()? {
                    let run_id: String = r.get(0)?;
                    let task_id: String = r.get(1)?;
                    if !doomed_runs.contains(run_id.as_str())
                        && (!doomed_tasks.contains(task_id.as_str())
                            || task_has_surviving_run(conn, &task_id, doomed_runs)?)
                    {
                        surviving = true;
                        break;
                    }
                }
                surviving
            }
            ("verification_confirmation", "inputs_blob") => {
                let mut stmt = conn.prepare(
                    "SELECT DISTINCT task_id FROM verification_confirmation WHERE inputs_blob = ?1",
                )?;
                let mut rows = stmt.query([blob])?;
                let mut surviving = false;
                while let Some(r) = rows.next()? {
                    let task_id: String = r.get(0)?;
                    if !doomed_tasks.contains(task_id.as_str())
                        || task_has_surviving_run(conn, &task_id, doomed_runs)?
                    {
                        surviving = true;
                        break;
                    }
                }
                surviving
            }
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

fn any_surviving_run(
    conn: &Connection,
    sql: &str,
    blob: &str,
    doomed_runs: &HashSet<&str>,
) -> rusqlite::Result<bool> {
    let mut stmt = conn.prepare(sql)?;
    let mut rows = stmt.query([blob])?;
    while let Some(r) = rows.next()? {
        let run_id: String = r.get(0)?;
        if !doomed_runs.contains(run_id.as_str()) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn any_surviving_turn(
    conn: &Connection,
    sql: &str,
    blob: &str,
    doomed_turns: &HashSet<&str>,
    doomed_runs: &HashSet<&str>,
) -> rusqlite::Result<bool> {
    let mut stmt = conn.prepare(sql)?;
    let mut rows = stmt.query([blob])?;
    while let Some(r) = rows.next()? {
        let turn_id: String = r.get(0)?;
        if !doomed_turns.contains(turn_id.as_str())
            || turn_has_surviving_run(conn, &turn_id, doomed_runs)?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn turn_has_surviving_run(
    conn: &Connection,
    turn_id: &str,
    doomed_runs: &HashSet<&str>,
) -> rusqlite::Result<bool> {
    let mut stmt = conn.prepare(
        "SELECT id FROM run WHERE turn_id = ?1
         UNION
         SELECT run_id FROM run_followup WHERE turn_id = ?1",
    )?;
    let mut rows = stmt.query([turn_id])?;
    while let Some(r) = rows.next()? {
        let run_id: String = r.get(0)?;
        if !doomed_runs.contains(run_id.as_str()) {
            return Ok(true);
        }
    }
    let mut q_stmt = conn.prepare("SELECT state, run_id FROM run_queue WHERE turn_id = ?1")?;
    let mut q_rows = q_stmt.query([turn_id])?;
    while let Some(r) = q_rows.next()? {
        let state: String = r.get(0)?;
        let run_id: Option<String> = r.get(1)?;
        let active_queue = matches!(
            state.as_str(),
            "queued" | "claiming" | "starting" | "reconcile_needed"
        );
        if active_queue
            || run_id
                .as_deref()
                .is_some_and(|rid| !doomed_runs.contains(rid))
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn task_has_surviving_run(
    conn: &Connection,
    task_id: &str,
    doomed_runs: &HashSet<&str>,
) -> rusqlite::Result<bool> {
    let mut stmt = conn.prepare("SELECT id FROM run WHERE task_id = ?1")?;
    let mut rows = stmt.query([task_id])?;
    while let Some(r) = rows.next()? {
        let run_id: String = r.get(0)?;
        if !doomed_runs.contains(run_id.as_str()) {
            return Ok(true);
        }
    }
    let active_queued: bool = conn.query_row(
        &format!(
            "SELECT EXISTS (SELECT 1 FROM run_queue WHERE task_id = ?1 AND {ACTIVE_QUEUE_STATES_SQL})"
        ),
        [task_id],
        |r| r.get(0),
    )?;
    Ok(active_queued)
}

/// 删除一个 Run 的全部记录；子记录在前。
fn erase(tx: &Transaction<'_>, run: &Doomed, now: i64) -> rusqlite::Result<()> {
    let id = run.run_id.as_str();
    let calls = "(SELECT id FROM tool_call WHERE run_id = ?1)";
    let batches = "(SELECT id FROM change_batch WHERE run_id = ?1)";
    let instances = "(SELECT i.id FROM terminal_instance i
          LEFT JOIN background_job_instance bji ON bji.instance_id = i.id
          LEFT JOIN background_job j ON j.id = bji.job_id
          WHERE coalesce(j.source_run_id, i.run_id) = ?1)";
    let shared_task: bool = tx.query_row(
        &format!(
            "SELECT EXISTS (SELECT 1 FROM run WHERE task_id = ?1 AND id <> ?2)
                 OR EXISTS (SELECT 1 FROM run_queue WHERE task_id = ?1 AND {ACTIVE_QUEUE_STATES_SQL})"
        ),
        [&run.task_id, &run.run_id],
        |r| r.get(0),
    )?;
    let mut unshared_turns = Vec::new();
    for tid in run.all_turn_ids() {
        let shared_turn: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM run WHERE turn_id = ?1 AND id <> ?2)
                 OR EXISTS (SELECT 1 FROM run_followup WHERE turn_id = ?1 AND run_id <> ?2)
                 OR EXISTS (SELECT 1 FROM run_queue WHERE turn_id = ?1 AND (run_id IS NULL OR run_id <> ?2))",
            [tid, id],
            |r| r.get(0),
        )?;
        if !shared_turn {
            unshared_turns.push(tid.to_owned());
        }
    }
    // 带缺口结束采用的证据在 ToolCall 删除之前改写。
    if shared_task {
        scrub_gap_evidence(tx, run)?;
    }
    // 保存的规则保留，只断开指向被删审批的来源（裁定第 1 条）。
    tx.execute(
        "UPDATE workspace_rule SET approval_id = NULL, approval_erased_at = ?2
         WHERE approval_id IN (SELECT id FROM approval WHERE run_id = ?1)",
        params![id, now],
    )?;
    // 它启动的开发服务器与接管出的后台作业及其历次重启实例（已确认收束，裁定第 2 条、票 174 1:N）。
    let instance_ids: Vec<String> = tx
        .prepare(&format!(
            "SELECT id FROM terminal_instance WHERE id IN {instances}"
        ))?
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let instance_ids_json = serde_json::to_string(&instance_ids).expect("instance_ids 可序列化");
    let job_ids: Vec<String> = tx
        .prepare(
            "SELECT DISTINCT id FROM background_job
             WHERE source_run_id = ?1
                OR current_instance_id IN (SELECT value FROM json_each(?2))",
        )?
        .query_map(params![id, &instance_ids_json], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let job_ids_json = serde_json::to_string(&job_ids).expect("job_ids 可序列化");
    let grant_ids: Vec<String> = tx
        .prepare(
            "SELECT DISTINCT grant_id FROM background_job
             WHERE id IN (SELECT value FROM json_each(?1))",
        )?
        .query_map([&job_ids_json], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let grant_ids_json = serde_json::to_string(&grant_ids).expect("grant_ids 可序列化");
    let sessions: Vec<String> = tx
        .prepare(
            "SELECT DISTINCT session_id FROM terminal_instance
             WHERE id IN (SELECT value FROM json_each(?1))",
        )?
        .query_map([&instance_ids_json], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    tx.execute(
        "DELETE FROM process_recovery
         WHERE kind = 'instance' AND holder_id IN (SELECT value FROM json_each(?1))",
        [&instance_ids_json],
    )?;
    tx.execute(
        &format!("DELETE FROM process_recovery WHERE kind = 'toolCall' AND holder_id IN {calls}"),
        [id],
    )?;
    tx.execute(
        "DELETE FROM background_job_instance
         WHERE job_id IN (SELECT value FROM json_each(?1))
            OR instance_id IN (SELECT value FROM json_each(?2))",
        params![&job_ids_json, &instance_ids_json],
    )?;
    tx.execute(
        "DELETE FROM background_job WHERE id IN (SELECT value FROM json_each(?1))",
        [&job_ids_json],
    )?;
    tx.execute(
        "DELETE FROM background_job_grant WHERE id IN (SELECT value FROM json_each(?1))",
        [&grant_ids_json],
    )?;
    tx.execute(
        "DELETE FROM terminal_instance WHERE id IN (SELECT value FROM json_each(?1))",
        [&instance_ids_json],
    )?;
    for session in sessions {
        tx.execute(
            "DELETE FROM terminal_session WHERE id = ?1
             AND NOT EXISTS (SELECT 1 FROM terminal_instance WHERE session_id = ?1)",
            [session],
        )?;
    }
    // 改动批次与它们的检查点、恢复与接受。
    let checkpoints: Vec<String> = tx
        .prepare(&format!(
            "SELECT baseline_id FROM change_batch WHERE run_id = ?1 AND baseline_id IS NOT NULL
             UNION SELECT checkpoint_id FROM change_batch_result WHERE batch_id IN {batches}"
        ))?
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for sql in [
        format!(
            "DELETE FROM restore_item WHERE restore_id IN
             (SELECT id FROM checkpoint_restore WHERE batch_id IN {batches})"
        ),
        format!("DELETE FROM checkpoint_restore WHERE batch_id IN {batches}"),
        format!("DELETE FROM change_acceptance WHERE batch_id IN {batches}"),
        format!("DELETE FROM change_batch_result WHERE batch_id IN {batches}"),
        "DELETE FROM change_batch WHERE run_id = ?1".to_owned(),
    ] {
        tx.execute(&sql, [id])?;
    }
    for checkpoint in checkpoints {
        for table in ["checkpoint_entry", "checkpoint_exclusion", "checkpoint_gap"] {
            tx.execute(
                &format!("DELETE FROM {table} WHERE checkpoint_id = ?1"),
                [&checkpoint],
            )?;
        }
        tx.execute("DELETE FROM code_checkpoint WHERE id = ?1", [&checkpoint])?;
    }
    // 审批、工具调用、模型请求与 Attempt（含用量测量）、事件、暂停与控制。
    for sql in [
        "DELETE FROM approval WHERE run_id = ?1".to_owned(),
        format!("DELETE FROM verification_check WHERE tool_call_id IN {calls}"),
        format!("DELETE FROM tool_step WHERE tool_call_id IN {calls}"),
        "DELETE FROM tool_call WHERE run_id = ?1".to_owned(),
        "DELETE FROM tool_call_proposal WHERE run_id = ?1".to_owned(),
        "DELETE FROM attempt WHERE model_request_id IN (SELECT id FROM model_request WHERE run_id = ?1)"
            .to_owned(),
        "DELETE FROM model_request WHERE run_id = ?1".to_owned(),
        "DELETE FROM run_event WHERE run_id = ?1".to_owned(),
        "DELETE FROM run_event_gap WHERE run_id = ?1".to_owned(),
        "DELETE FROM run_control WHERE run_id = ?1".to_owned(),
        "DELETE FROM run_pause WHERE run_id = ?1".to_owned(),
        "DELETE FROM run_followup WHERE run_id = ?1".to_owned(),
        "DELETE FROM run_queue WHERE run_id = ?1".to_owned(),
    ] {
        tx.execute(&sql, [id])?;
    }
    // 门控决定保留，只断开被删的 Run 与 Turn；绑定过 Turn 的记为已使用（裁定第 4 条）。
    tx.execute(
        "UPDATE buffer_decision SET run_id = NULL WHERE run_id = ?1",
        [id],
    )?;
    for tid in &unshared_turns {
        tx.execute(
            "UPDATE buffer_decision SET turn_id = NULL, turn_erased_at = ?2 WHERE turn_id = ?1",
            params![tid, now],
        )?;
    }
    let session: String = tx.query_row(
        "SELECT session_id FROM turn WHERE id = ?1",
        [&run.turn_id],
        |r| r.get(0),
    )?;
    let agent: String = tx.query_row(
        "SELECT agent_instance_id FROM run WHERE id = ?1",
        [id],
        |r| r.get(0),
    )?;
    if shared_task {
        scrub_requirement(tx, &run.task_id, id, ERASED_INPUT)?;
    }
    for tid in &unshared_turns {
        tx.execute(
            "UPDATE verification_plan SET turn_id = NULL, turn_erased_at = ?2 WHERE turn_id = ?1",
            params![tid, now],
        )?;
        tx.execute("DELETE FROM turn_context WHERE turn_id = ?1", [tid])?;
    }
    super::fts::delete_for_erased_run(tx, id, &unshared_turns)?;
    tx.execute("DELETE FROM run WHERE id = ?1", [id])?;
    // 共享 Turn 的数据（如压测夹具、迁移数据或仍被活跃 run_queue 引用的 Turn）只在再无引用时删除，避免外键报错（M4、票 173）。
    for tid in run.all_turn_ids() {
        tx.execute(
            "DELETE FROM turn WHERE id = ?1
              AND NOT EXISTS (SELECT 1 FROM run WHERE turn_id = ?1)
              AND NOT EXISTS (SELECT 1 FROM run_followup WHERE turn_id = ?1)
              AND NOT EXISTS (SELECT 1 FROM run_queue WHERE turn_id = ?1)",
            [tid],
        )?;
    }
    // 共享的 AgentInstance 保留；最后才清理没有剩余引用的 Task／Session（裁定第 6 条）。
    tx.execute(
        "DELETE FROM agent_instance WHERE id = ?1 AND NOT EXISTS (SELECT 1 FROM run WHERE agent_instance_id = ?1)",
        [&agent],
    )?;
    if !shared_task {
        erase_task(tx, &run.task_id, now)?;
    }
    tx.execute(
        "DELETE FROM session WHERE id = ?1
         AND NOT EXISTS (SELECT 1 FROM task WHERE session_id = ?1)
         AND NOT EXISTS (SELECT 1 FROM turn WHERE session_id = ?1)
         AND NOT EXISTS (SELECT 1 FROM run_queue WHERE session_id = ?1)",
        [session],
    )?;
    Ok(())
}

/// 最后一个 Run 清除后，Task 的计划、检查、确认、带缺口结束、修复延长与已终结排队项随 Task 删除。
fn erase_task(tx: &Transaction<'_>, task_id: &str, now: i64) -> rusqlite::Result<()> {
    super::fts::delete_for_erased_task(tx, task_id)?;
    let queue_turns: Vec<String> = tx
        .prepare(
            "SELECT DISTINCT turn_id FROM run_queue WHERE task_id = ?1 AND turn_id IS NOT NULL",
        )?
        .query_map([task_id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    tx.execute("DELETE FROM run_queue WHERE task_id = ?1", [task_id])?;
    for tid in queue_turns {
        let still_held: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM run WHERE turn_id = ?1)
                 OR EXISTS (SELECT 1 FROM run_followup WHERE turn_id = ?1)
                 OR EXISTS (SELECT 1 FROM run_queue WHERE turn_id = ?1)",
            [&tid],
            |r| r.get(0),
        )?;
        if !still_held {
            tx.execute(
                "UPDATE buffer_decision SET turn_id = NULL, turn_erased_at = ?2 WHERE turn_id = ?1",
                params![&tid, now],
            )?;
            tx.execute(
                "UPDATE verification_plan SET turn_id = NULL, turn_erased_at = ?2 WHERE turn_id = ?1",
                params![&tid, now],
            )?;
            tx.execute("DELETE FROM turn_context WHERE turn_id = ?1", [&tid])?;
            tx.execute("DELETE FROM turn WHERE id = ?1", [&tid])?;
        }
    }
    let plans = "(SELECT id FROM verification_plan WHERE task_id = ?1)";
    for sql in [
        format!("DELETE FROM verification_check WHERE plan_id IN {plans}"),
        "DELETE FROM verification_confirmation WHERE task_id = ?1".to_owned(),
        "DELETE FROM verification_gap_acceptance WHERE task_id = ?1".to_owned(),
        "DELETE FROM verification_plan WHERE task_id = ?1".to_owned(),
        "DELETE FROM repair_grant WHERE task_id = ?1".to_owned(),
        "DELETE FROM agent_instance WHERE task_id = ?1".to_owned(),
        "DELETE FROM task WHERE id = ?1".to_owned(),
    ] {
        tx.execute(&sql, [task_id])?;
    }
    Ok(())
}

/// 计划版本与用户确认的需求来源中来自 `run_id` 这个 Turn 的输入摘录换成 `placeholder`：彻底清除换成
/// [`ERASED_INPUT`]（裁定第 5 条），内容清理换成 [`super::cleanup::CLEARED_INPUT`]（评审修复 P-1）。
/// 需求来源按受理顺序列出当时 Task 的每个 Turn；之前清除的 Turn 留下占位、更早清除的不在其中，内容已清理的
/// Turn 仍在，所以第 k 个不是清除占位的来源就是此刻仍在的第 k 个 Turn。
pub(super) fn scrub_requirement(
    tx: &Transaction<'_>,
    task_id: &str,
    run_id: &str,
    placeholder: &str,
) -> rusqlite::Result<()> {
    let k: usize = tx.query_row(
        "SELECT count(*) FROM run WHERE task_id = ?1 AND turn_seq < (SELECT turn_seq FROM run WHERE id = ?2)",
        [task_id, run_id],
        |r| r.get(0),
    )?;
    let scrub = |sources: &mut Vec<PlanSource>| {
        let target = sources
            .iter_mut()
            .filter(|s| s.path.is_none() && s.excerpt != ERASED_INPUT)
            .nth(k);
        if let Some(source) = target {
            source.excerpt = placeholder.to_owned();
        }
    };
    for (table, column) in [
        ("verification_plan", "items"),
        ("verification_confirmation", "item"),
    ] {
        let rows: Vec<(i64, String)> = tx
            .prepare(&format!(
                "SELECT rowid, {column} FROM {table} WHERE task_id = ?1"
            ))?
            .query_map([task_id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (rowid, text) in rows {
            let rewritten = match table {
                "verification_plan" => {
                    let mut items: Vec<PlanItem> = parse(&text)?;
                    items
                        .iter_mut()
                        .filter(|i| i.key == "requirement")
                        .for_each(|i| scrub(&mut i.sources));
                    serde_json::to_string(&items)
                }
                _ => {
                    let mut item: PlanItem = parse(&text)?;
                    if item.key == "requirement" {
                        scrub(&mut item.sources);
                    }
                    serde_json::to_string(&item)
                }
            }
            .expect("计划条目可以序列化");
            tx.execute(
                &format!("UPDATE {table} SET {column} = ?2 WHERE rowid = ?1"),
                params![rowid, rewritten],
            )?;
        }
    }
    Ok(())
}

/// 共享 Task 的带缺口结束保留当时的决定；采用的证据是这个 Run 的 ToolCall 时，证据改为空并记下已彻底清除。
fn scrub_gap_evidence(tx: &Transaction<'_>, run: &Doomed) -> rusqlite::Result<()> {
    let calls: Vec<String> = tx
        .prepare("SELECT id FROM tool_call WHERE run_id = ?1")?
        .query_map([&run.run_id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let rows: Vec<(String, String)> = tx
        .prepare("SELECT id, gaps FROM verification_gap_acceptance WHERE task_id = ?1")?
        .query_map([&run.task_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, text) in rows {
        let mut gaps: Vec<ItemJudgment> = parse(&text)?;
        let mut changed = false;
        for gap in &mut gaps {
            if gap.evidence.as_ref().is_some_and(|e| calls.contains(e)) {
                gap.evidence = None;
                gap.evidence_erased = true;
                gap.stale.push(ERASED_EVIDENCE.to_owned());
                changed = true;
            }
        }
        if changed {
            tx.execute(
                "UPDATE verification_gap_acceptance SET gaps = ?2 WHERE id = ?1",
                params![id, serde_json::to_string(&gaps).expect("缺口可以序列化")],
            )?;
        }
    }
    Ok(())
}

pub(super) fn parse<T: serde::de::DeserializeOwned>(text: &str) -> rusqlite::Result<T> {
    serde_json::from_str(text).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
    })
}

/// 每个 Workspace 一行历史缺口：所属 Project、所涉 Task 与受理时间范围（票 142 补齐 `project_id`）。
fn record_gaps(tx: &Transaction<'_>, doomed: &[Doomed], now: i64) -> rusqlite::Result<()> {
    let workspaces: BTreeSet<&str> = doomed.iter().map(|d| d.workspace_id.as_str()).collect();
    for workspace in workspaces {
        let runs: Vec<&Doomed> = doomed
            .iter()
            .filter(|d| d.workspace_id == workspace)
            .collect();
        let project_id = runs
            .first()
            .map(|r| r.project_id.as_str())
            .expect("每个 Workspace 组至少含一条被清除的 Run");
        let tasks: BTreeSet<&str> = runs.iter().map(|d| d.task_id.as_str()).collect();
        let from = runs.iter().map(|d| d.accepted_at).min().unwrap_or(now);
        let to = runs.iter().map(|d| d.accepted_at).max().unwrap_or(now);
        tx.execute(
            "INSERT INTO history_gap (workspace_id, project_id, task_ids, from_at, to_at, erased_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                workspace,
                project_id,
                serde_json::to_string(&tasks).expect("Task 身份可以序列化"),
                from,
                to,
                now
            ],
        )?;
    }
    Ok(())
}
