//! 项目级彻底清除、存储占用核心库统计与 Q6 活跃执行拦截（票 149；规格 141 §2.5、Q4／Q6）。
//!
//! - 活跃执行拦截复用票 130／137／142 同源谓词（`run_unfinished`、`OPEN_RUN_PAUSES`、`ACTIVE_TERMINAL_INSTANCE`、
//!   `recovery_process_release`、`git_panel_operation` 未结束且未核对、`restore::restoring`）；
//! - 项目彻底清除在单 SQLite 事务内按严格外键叶到根顺序删除目标 `project_id` 及其全部 `workspace_id`（含已软移除）
//!   在核心库中的全部记录，提交前经 `before_commit` 追加并落盘 `ledger::Entry::ProjectErasure`；
//! - 共享 Blob 不在删除事务内强删，提交后交给 `CoreStore::release_blob` + `BlobStore::collect` 按实时引用回收。

use std::collections::{BTreeSet, HashMap, HashSet};

use durio_protocol::app::{ExecutionBlocker, ExecutionBlockerKind, Project, ProjectRowCounts};
use durio_protocol::git_panel::GitPanelAction;
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use super::CoreStore;
use super::cleanup::OPEN_RUN_PAUSES;
use super::projects::{
    ProjectRecord, compact_label, current_project_id, current_project_in, load_project,
    switch_after_project_removal,
};
use super::queue::ACTIVE_QUEUE_STATES_SQL;
use super::recovery::{ACTIVE_TERMINAL_INSTANCE, UNSETTLED_TOOL_CALL};
use super::replace::replace_operation_in_flight;
use super::restore::restoring;
use super::runs::run_unfinished;

/// 活跃执行检查的作用范围：单个 Workspace（移除）、整个 Project（彻底清除）或全局全部项目（从完整备份恢复，票 151）。
#[derive(Debug, Clone, Copy)]
pub(super) enum BlockerScope<'a> {
    Workspace(&'a str),
    Project(&'a str),
    All,
}

/// 项目彻底清除的执行方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectErasing {
    /// 正常执行：存在任意活跃执行资源时拒绝并逐项列出，零部分删除。
    Erase,
    /// 快照／备份恢复后按账本重放：忽略快照里遗留的运行中状态，幂等彻底清除。
    Replay,
}

/// 项目内 Blob 占用的独占／共享分解（纯核心库事实）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectBlobStats {
    pub exclusive_bytes: u64,
    pub exclusive_count: u64,
    pub shared_bytes: u64,
    pub shared_count: u64,
    pub shared_paths: Vec<String>,
}

/// 单个项目在核心库中的占用与工作目录清单（供 `storage_usage` 与 `preview_project_erasure` 共用）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectCoreStorage {
    pub project: Project,
    pub all_workspace_ids: Vec<String>,
    pub workspace_paths: Vec<String>,
    pub active_workspace_count: u64,
    pub removed_workspace_count: u64,
    pub row_counts: ProjectRowCounts,
    pub core_db_estimated_bytes: u64,
    pub blobs: ProjectBlobStats,
    pub earliest_record_at: i64,
}

/// 项目彻底清除的只读预演核心库结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectErasurePreviewCore {
    pub storage: ProjectCoreStorage,
    pub blockers: Vec<ExecutionBlocker>,
}

/// 一次项目彻底清除事务的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EraseProjectStored {
    /// 目标项目不存在（在 `Replay` 模式下视为幂等无操作）。
    NotFound,
    /// 存在活跃执行资源，已拒绝且未修改任何数据。
    ActiveExecutions(Vec<ExecutionBlocker>),
    /// 已在单事务内原子清除全部核心库记录并提交。
    Erased {
        project: Box<Project>,
        erased_at: i64,
        earliest_record_at: i64,
        workspace_ids: Vec<String>,
        candidate_blobs: Vec<String>,
        current_project: Option<Box<ProjectRecord>>,
    },
}

/// 一次项目范围内全部子实体的预收集 ID 集合（确保叶到根删除与行数统计口径一致）。
struct ProjectScopeIds {
    workspaces: Vec<String>,
    sessions: Vec<String>,
    tasks: Vec<String>,
    turns: Vec<String>,
    runs: Vec<String>,
    queue_items: Vec<String>,
    followups: Vec<String>,
    calls: Vec<String>,
    batches: Vec<String>,
    checkpoints: Vec<String>,
    plans: Vec<String>,
    term_sessions: Vec<String>,
    term_instances: Vec<String>,
    background_jobs: Vec<String>,
    background_job_grants: Vec<String>,
    decisions: Vec<String>,
    pauses: Vec<String>,
    approvals: Vec<String>,
    model_requests: Vec<String>,
    restores: Vec<String>,
    replace_operations: Vec<String>,
}

impl CoreStore {
    /// 全局 Q6 活跃执行拦截（票 151）：核查核心库中全部项目与 Workspace 的活跃执行资源，
    /// 与 `remove_workspace`、`erase_project` 复用完全同源的谓词。
    pub fn all_execution_blockers(&self) -> rusqlite::Result<Vec<ExecutionBlocker>> {
        execution_blockers(&self.conn, BlockerScope::All)
    }

    /// 单事务彻底清除项目及其全部 Workspace（含已软移除）在核心库中的全部记录（票 149）。
    /// `before_commit` 在提交前写入并落盘 `ledger::Entry::ProjectErasure`；若其失败则事务回滚、零变更。
    pub fn erase_project(
        &mut self,
        project_id: &str,
        now: i64,
        mode: ProjectErasing,
        before_commit: impl FnOnce() -> Result<(), String>,
    ) -> Result<EraseProjectStored, String> {
        let columns = self.blob_reference_columns().map_err(|e| e.to_string())?;
        let tx = self.conn.transaction().map_err(|e| e.to_string())?;
        let Some(project) = load_project(&tx, project_id).map_err(|e| e.to_string())? else {
            return Ok(EraseProjectStored::NotFound);
        };
        if mode == ProjectErasing::Erase {
            let blockers = execution_blockers(&tx, BlockerScope::Project(project_id))
                .map_err(|e| e.to_string())?;
            if !blockers.is_empty() {
                return Ok(EraseProjectStored::ActiveExecutions(blockers));
            }
        }
        let ids = collect_project_scope_ids(&tx, project_id).map_err(|e| e.to_string())?;
        let earliest_record_at = earliest_project_record(&tx, project_id, project.created_at)
            .map_err(|e| e.to_string())?;
        let candidate_blobs =
            collect_project_blobs(&tx, project_id, &columns).map_err(|e| e.to_string())?;

        delete_project_leaf_to_root(&tx, project_id, &ids).map_err(|e| e.to_string())?;
        let current_project = current_project_in(&tx).map_err(|e| e.to_string())?;

        let ledgered = mode == ProjectErasing::Erase;
        before_commit()?;
        tx.commit().map_err(|e| match ledgered {
            true => format!("当前项目清除未完成，意图已记账，恢复后会补做（{e}）"),
            false => e.to_string(),
        })?;
        Ok(EraseProjectStored::Erased {
            project: Box::new(project),
            erased_at: now,
            earliest_record_at,
            workspace_ids: ids.workspaces,
            candidate_blobs: candidate_blobs.into_iter().collect(),
            current_project: current_project.map(Box::new),
        })
    }
}

/// 在只读连接（如 `CleanupSnapshot`）上统计指定项目的核心库占用与 Blob 独占／共享分布。
pub(super) fn project_storage_on_conn(
    conn: &Connection,
    columns: &[(String, String)],
    project_id: &str,
) -> rusqlite::Result<Option<ProjectCoreStorage>> {
    let Some(project) = load_project(conn, project_id)? else {
        return Ok(None);
    };
    let ws_rows: Vec<(String, String, bool)> = conn
        .prepare(
            "SELECT id, root_path, removed_at IS NOT NULL
             FROM workspace
             WHERE project_id = ?1
             ORDER BY rowid ASC",
        )?
        .query_map([project_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let active_workspace_count = ws_rows.iter().filter(|(_, _, removed)| !*removed).count() as u64;
    let removed_workspace_count = ws_rows.iter().filter(|(_, _, removed)| *removed).count() as u64;
    let all_workspace_ids: Vec<String> = ws_rows.iter().map(|(id, _, _)| id.clone()).collect();
    let workspace_paths: Vec<String> = ws_rows.into_iter().map(|(_, path, _)| path).collect();

    let ids = collect_project_scope_ids(conn, project_id)?;
    let row_counts = count_project_rows(conn, project_id, &ids)?;
    let core_db_estimated_bytes = estimate_project_db_bytes(conn, row_counts.total_rows)?;
    let blobs = classify_project_blobs(conn, columns, project_id)?;
    let earliest_record_at = earliest_project_record(conn, project_id, project.created_at)?;

    Ok(Some(ProjectCoreStorage {
        project,
        all_workspace_ids,
        workspace_paths,
        active_workspace_count,
        removed_workspace_count,
        row_counts,
        core_db_estimated_bytes,
        blobs,
        earliest_record_at,
    }))
}

/// 在只读连接上预演项目彻底清除（占用统计 + 阻塞执行资源）。
pub(super) fn preview_project_erasure_on_conn(
    conn: &Connection,
    columns: &[(String, String)],
    project_id: &str,
) -> rusqlite::Result<Option<ProjectErasurePreviewCore>> {
    let Some(storage) = project_storage_on_conn(conn, columns, project_id)? else {
        return Ok(None);
    };
    let blockers = execution_blockers(conn, BlockerScope::Project(project_id))?;
    Ok(Some(ProjectErasurePreviewCore { storage, blockers }))
}

/// Q6 裁定同源活跃执行拦截：核查目标 Workspace 或 Project 下的未结束／暂停 Run、运行中终端或后台作业、
/// 未确认收束进程、在途 Git 面板操作与进行中的检查点恢复。
pub(super) fn execution_blockers(
    conn: &Connection,
    scope: BlockerScope<'_>,
) -> rusqlite::Result<Vec<ExecutionBlocker>> {
    let mut blockers = Vec::new();
    collect_run_blockers(conn, scope, &mut blockers)?;
    collect_queue_blockers(conn, scope, &mut blockers)?;
    collect_terminal_blockers(conn, scope, &mut blockers)?;
    collect_tool_call_blockers(conn, scope, &mut blockers)?;
    collect_git_panel_blockers(conn, scope, &mut blockers)?;
    collect_clone_blockers(conn, scope, &mut blockers)?;
    collect_restore_blockers(conn, scope, &mut blockers)?;
    Ok(blockers)
}

fn collect_run_blockers(
    conn: &Connection,
    scope: BlockerScope<'_>,
    out: &mut Vec<ExecutionBlocker>,
) -> rusqlite::Result<()> {
    let unfinished = run_unfinished("r");
    let (param, where_scope) = match scope {
        BlockerScope::Workspace(ws) => (Some(ws), "r.workspace_id = ?1"),
        BlockerScope::Project(pid) => (
            Some(pid),
            "(r.project_id = ?1 OR r.workspace_id IN (SELECT id FROM workspace WHERE project_id = ?1))",
        ),
        BlockerScope::All => (None, "1 = 1"),
    };
    let sql = format!(
        "WITH paused(run_id) AS ({OPEN_RUN_PAUSES})
         SELECT r.id, r.workspace_id, r.workspace_root, t.input, r.status, p.run_id IS NOT NULL
         FROM run r
         JOIN turn t ON t.id = r.turn_id
         LEFT JOIN paused p ON p.run_id = r.id
         WHERE {where_scope} AND ({unfinished} OR p.run_id IS NOT NULL)
         ORDER BY r.rowid ASC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(rusqlite::params_from_iter(param))?;
    while let Some(row) = rows.next()? {
        let input: String = row.get(3)?;
        let status: String = row.get(4)?;
        let paused: bool = row.get(5)?;
        let (kind, detail) = if paused {
            (
                ExecutionBlockerKind::PausedRun,
                "执行已暂停，请先继续或停止该执行",
            )
        } else if status == "accepted" {
            (
                ExecutionBlockerKind::Run,
                "执行已受理，请先等待或停止该执行",
            )
        } else {
            (
                ExecutionBlockerKind::Run,
                "执行进行中，请先等待或停止该执行",
            )
        };
        out.push(ExecutionBlocker {
            kind,
            id: row.get(0)?,
            workspace_id: row.get(1)?,
            workspace_root: row.get(2)?,
            label: compact_label(&input, "执行任务"),
            detail: detail.to_owned(),
        });
    }
    Ok(())
}

fn collect_queue_blockers(
    conn: &Connection,
    scope: BlockerScope<'_>,
    out: &mut Vec<ExecutionBlocker>,
) -> rusqlite::Result<()> {
    let (param, where_scope) = match scope {
        BlockerScope::Workspace(ws) => (Some(ws), "q.workspace_id = ?1"),
        BlockerScope::Project(pid) => (
            Some(pid),
            "(q.project_id = ?1 OR q.workspace_id IN (SELECT id FROM workspace WHERE project_id = ?1))",
        ),
        BlockerScope::All => (None, "1 = 1"),
    };
    let sql = format!(
        "SELECT q.id, q.workspace_id, q.workspace_root, coalesce(t.input, ''), q.state, q.wait_reason
         FROM run_queue q
         LEFT JOIN turn t ON t.id = q.turn_id
         WHERE {where_scope} AND q.{ACTIVE_QUEUE_STATES_SQL}
         ORDER BY q.position ASC, q.created_at ASC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(rusqlite::params_from_iter(param))?;
    while let Some(row) = rows.next()? {
        let input: String = row.get(3)?;
        let state: String = row.get(4)?;
        let wait_reason: Option<String> = row.get(5)?;
        let detail = match state.as_str() {
            "reconcile_needed" => {
                "上次退出前正在启动该排队项，状态待核对，请先核对或取消".to_owned()
            }
            "claiming" | "starting" => "排队中的 Run 正在认领启动，请先等待或取消".to_owned(),
            _ => wait_reason
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "存在排队中的 Run，请先等待或取消".to_owned()),
        };
        out.push(ExecutionBlocker {
            kind: ExecutionBlockerKind::QueuedRun,
            id: row.get(0)?,
            workspace_id: row.get(1)?,
            workspace_root: row.get(2)?,
            label: compact_label(&input, "排队中的任务"),
            detail,
        });
    }
    Ok(())
}

fn collect_terminal_blockers(
    conn: &Connection,
    scope: BlockerScope<'_>,
    out: &mut Vec<ExecutionBlocker>,
) -> rusqlite::Result<()> {
    let (param, where_scope) = match scope {
        BlockerScope::Workspace(ws) => (
            Some(ws),
            "(s.workspace_id = ?1 OR j.workspace_id = ?1 OR coalesce(j.source_run_id, i.run_id) IN (SELECT id FROM run WHERE workspace_id = ?1))",
        ),
        BlockerScope::Project(pid) => (
            Some(pid),
            "(w.project_id = ?1 OR j.workspace_id IN (SELECT id FROM workspace WHERE project_id = ?1) OR coalesce(j.source_run_id, i.run_id) IN (SELECT id FROM run WHERE project_id = ?1))",
        ),
        BlockerScope::All => (None, "1 = 1"),
    };
    let sql = format!(
        "SELECT i.id, s.workspace_id, w.root_path, s.command, i.ended_at IS NOT NULL, j.id, i.suspended_at IS NOT NULL
         FROM terminal_instance i
         JOIN terminal_session s ON s.id = i.session_id
         JOIN workspace w ON w.id = s.workspace_id
         LEFT JOIN background_job_instance bji ON bji.instance_id = i.id
         LEFT JOIN background_job j ON j.id = bji.job_id
         WHERE {where_scope} AND ({ACTIVE_TERMINAL_INSTANCE})
         ORDER BY s.created_at ASC, s.rowid ASC, i.seq ASC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(rusqlite::params_from_iter(param))?;
    while let Some(row) = rows.next()? {
        let instance_id: String = row.get(0)?;
        let command: String = row.get(3)?;
        let ended: bool = row.get(4)?;
        let job_id: Option<String> = row.get(5)?;
        let suspended: bool = row.get(6)?;
        let (kind, id, label, detail) = match (job_id, ended, suspended) {
            (Some(job_id), true, _) => (
                ExecutionBlockerKind::UnsettledProcess,
                job_id,
                format!("后台作业：{}", compact_label(&command, "后台作业")),
                "后台作业进程是否已停止尚未确认，请先处理进程恢复",
            ),
            (Some(job_id), false, true) => (
                ExecutionBlockerKind::BackgroundJob,
                job_id,
                format!("后台作业：{}", compact_label(&command, "后台作业")),
                "后台作业进程组已挂起，请先停止该作业",
            ),
            (Some(job_id), false, false) => (
                ExecutionBlockerKind::BackgroundJob,
                job_id,
                format!("后台作业：{}", compact_label(&command, "后台作业")),
                "后台作业仍在运行，请先停止该作业",
            ),
            (None, true, _) => (
                ExecutionBlockerKind::UnsettledProcess,
                instance_id,
                format!("终端：{}", compact_label(&command, "终端")),
                "终端进程是否已停止尚未确认，请先处理进程恢复",
            ),
            (None, false, true) => (
                ExecutionBlockerKind::Terminal,
                instance_id,
                format!("终端：{}", compact_label(&command, "终端")),
                "终端进程组已挂起，请先停止该终端",
            ),
            (None, false, false) => (
                ExecutionBlockerKind::Terminal,
                instance_id,
                format!("终端：{}", compact_label(&command, "终端")),
                "终端仍在运行，请先停止该终端",
            ),
        };
        out.push(ExecutionBlocker {
            kind,
            id,
            workspace_id: row.get(1)?,
            workspace_root: row.get(2)?,
            label,
            detail: detail.to_owned(),
        });
    }
    Ok(())
}

fn collect_tool_call_blockers(
    conn: &Connection,
    scope: BlockerScope<'_>,
    out: &mut Vec<ExecutionBlocker>,
) -> rusqlite::Result<()> {
    let unfinished = run_unfinished("r");
    let (param, where_scope) = match scope {
        BlockerScope::Workspace(ws) => (Some(ws), "r.workspace_id = ?1"),
        BlockerScope::Project(pid) => (
            Some(pid),
            "(r.project_id = ?1 OR r.workspace_id IN (SELECT id FROM workspace WHERE project_id = ?1))",
        ),
        BlockerScope::All => (None, "1 = 1"),
    };
    // 直接复用 `store::recovery::UNSETTLED_TOOL_CALL`（与 `UNSETTLED_WRITERS` 同源）：排除已由用户确认解除占用的对象。
    let sql = format!(
        "SELECT c.id, r.workspace_id, r.workspace_root, c.command,
                json_extract(c.collection, '$.state') = 'pending',
                {unfinished}
         FROM tool_call c
         JOIN run r ON r.id = c.run_id
         WHERE {where_scope}
           AND ({UNSETTLED_TOOL_CALL})
         ORDER BY c.rowid ASC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(rusqlite::params_from_iter(param))?;
    while let Some(row) = rows.next()? {
        let pending: bool = row.get(4)?;
        let run_still_active: bool = row.get(5)?;
        if !pending && run_still_active {
            continue;
        }
        let command: String = row.get(3)?;
        let detail = if pending {
            "命令进程是否已停止尚未确认，请先处理进程恢复"
        } else {
            "已结束 Run 启动的命令仍在运行，请先停止或等待其收束"
        };
        out.push(ExecutionBlocker {
            kind: ExecutionBlockerKind::UnsettledProcess,
            id: row.get(0)?,
            workspace_id: row.get(1)?,
            workspace_root: row.get(2)?,
            label: format!("命令：{}", compact_label(&command, "命令")),
            detail: detail.to_owned(),
        });
    }
    Ok(())
}

fn collect_git_panel_blockers(
    conn: &Connection,
    scope: BlockerScope<'_>,
    out: &mut Vec<ExecutionBlocker>,
) -> rusqlite::Result<()> {
    let (param, where_scope) = match scope {
        BlockerScope::Workspace(ws) => (Some(ws), "g.workspace_id = ?1"),
        BlockerScope::Project(pid) => (Some(pid), "w.project_id = ?1"),
        BlockerScope::All => (None, "1 = 1"),
    };
    let sql = format!(
        "SELECT g.id, g.workspace_id, w.root_path, g.action
         FROM git_panel_operation g
         JOIN workspace w ON w.id = g.workspace_id
         WHERE {where_scope} AND g.ended_at IS NULL AND g.reconciled_at IS NULL
         ORDER BY g.started_at ASC, g.id ASC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(rusqlite::params_from_iter(param))?;
    while let Some(row) = rows.next()? {
        let raw_action: String = row.get(3)?;
        let action_name = git_panel_action_label(&raw_action);
        out.push(ExecutionBlocker {
            kind: ExecutionBlockerKind::GitOperation,
            id: row.get(0)?,
            workspace_id: row.get(1)?,
            workspace_root: row.get(2)?,
            label: format!("Git 面板操作（{action_name}）"),
            detail: "在途 Git 面板操作尚未结束，请等待操作完成".to_owned(),
        });
    }
    Ok(())
}

fn collect_clone_blockers(
    conn: &Connection,
    scope: BlockerScope<'_>,
    out: &mut Vec<ExecutionBlocker>,
) -> rusqlite::Result<()> {
    let (param, where_scope) = match scope {
        BlockerScope::Workspace(_) => return Ok(()),
        BlockerScope::Project(pid) => (Some(pid), "c.project_id = ?1"),
        BlockerScope::All => (None, "1 = 1"),
    };
    let sql = format!(
        "SELECT c.id, coalesce(c.workspace_id, ''), c.target_path, c.folder_name
         FROM clone_operation c
         WHERE {where_scope} AND c.status IN ('pending', 'cloning', 'published') AND c.ended_at IS NULL
         ORDER BY c.started_at ASC, c.id ASC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(rusqlite::params_from_iter(param))?;
    while let Some(row) = rows.next()? {
        let folder_name: String = row.get(3)?;
        out.push(ExecutionBlocker {
            kind: ExecutionBlockerKind::GitOperation,
            id: row.get(0)?,
            workspace_id: row.get(1)?,
            workspace_root: row.get(2)?,
            label: format!("仓库克隆（{folder_name}）"),
            detail: "正在克隆仓库，请先等待或取消该克隆操作".to_owned(),
        });
    }
    Ok(())
}

fn collect_restore_blockers(
    conn: &Connection,
    scope: BlockerScope<'_>,
    out: &mut Vec<ExecutionBlocker>,
) -> rusqlite::Result<()> {
    let (param, where_scope) = match scope {
        BlockerScope::Workspace(ws) => (Some(ws), "b.workspace_id = ?1"),
        BlockerScope::Project(pid) => (Some(pid), "w.project_id = ?1"),
        BlockerScope::All => (None, "1 = 1"),
    };
    let restoring_sql = restoring("cr");
    let sql = format!(
        "SELECT cr.id, b.workspace_id, w.root_path
         FROM checkpoint_restore cr
         JOIN change_batch b ON b.id = cr.batch_id
         JOIN workspace w ON w.id = b.workspace_id
         WHERE {where_scope} AND {restoring_sql}
         ORDER BY cr.requested_at ASC, cr.id ASC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(rusqlite::params_from_iter(param))?;
    while let Some(row) = rows.next()? {
        out.push(ExecutionBlocker {
            kind: ExecutionBlockerKind::RestoringBatch,
            id: row.get(0)?,
            workspace_id: row.get(1)?,
            workspace_root: row.get(2)?,
            label: "检查点恢复".to_owned(),
            detail: "改动批次正在恢复中，请等待恢复完成".to_owned(),
        });
    }
    let (replace_param, replace_where) = match scope {
        BlockerScope::Workspace(ws) => (Some(ws), "(ro.workspace_id = ?1 OR e.workspace_id = ?1)"),
        BlockerScope::Project(pid) => (Some(pid), "(ro.project_id = ?1 OR w.project_id = ?1)"),
        BlockerScope::All => (None, "1 = 1"),
    };
    let replace_op_sql = format!(
        "SELECT ro.id,
                coalesce(ro.workspace_id, min(e.workspace_id), ''),
                coalesce(min(w.root_path), min(e.root_path), '')
         FROM replace_operation ro
         LEFT JOIN replace_checkpoint_entry e ON e.operation_id = ro.id
         LEFT JOIN workspace w ON w.id = coalesce(e.workspace_id, ro.workspace_id)
         WHERE {replace_where} AND {}
         GROUP BY ro.id
         ORDER BY min(ro.created_at) ASC, ro.id ASC",
        replace_operation_in_flight("ro")
    );
    let mut stmt = conn.prepare(&replace_op_sql)?;
    let mut rows = stmt.query(rusqlite::params_from_iter(replace_param))?;
    while let Some(row) = rows.next()? {
        out.push(ExecutionBlocker {
            kind: ExecutionBlockerKind::RestoringBatch,
            id: row.get(0)?,
            workspace_id: row.get(1)?,
            workspace_root: row.get(2)?,
            label: "全局替换".to_owned(),
            detail: "全局替换正在写入磁盘，请等待操作完成".to_owned(),
        });
    }
    let replace_undo_sql = format!(
        "SELECT u.id,
                coalesce(min(e.workspace_id), ro.workspace_id, ''),
                coalesce(min(w.root_path), min(e.root_path), '')
         FROM replace_undo_attempt u
         JOIN replace_operation ro ON ro.id = u.operation_id
         LEFT JOIN replace_checkpoint_entry e ON e.operation_id = ro.id
         LEFT JOIN workspace w ON w.id = coalesce(e.workspace_id, ro.workspace_id)
         WHERE {replace_where} AND u.ended_at IS NULL AND u.settled_at IS NULL
         GROUP BY u.id
         ORDER BY min(u.requested_at) ASC, u.id ASC"
    );
    let mut stmt = conn.prepare(&replace_undo_sql)?;
    let mut rows = stmt.query(rusqlite::params_from_iter(replace_param))?;
    while let Some(row) = rows.next()? {
        out.push(ExecutionBlocker {
            kind: ExecutionBlockerKind::RestoringBatch,
            id: row.get(0)?,
            workspace_id: row.get(1)?,
            workspace_root: row.get(2)?,
            label: "撤销全局替换".to_owned(),
            detail: "全局替换检查点正在撤销恢复中，请等待恢复完成".to_owned(),
        });
    }
    Ok(())
}

fn git_panel_action_label(raw: &str) -> &'static str {
    match serde_json::from_str::<GitPanelAction>(raw) {
        Ok(GitPanelAction::Init) => "初始化仓库",
        Ok(GitPanelAction::Stage { .. }) => "暂存改动",
        Ok(GitPanelAction::Unstage { .. }) => "取消暂存",
        Ok(GitPanelAction::Discard { .. }) => "放弃更改",
        Ok(GitPanelAction::Commit { .. }) => "提交",
        Ok(GitPanelAction::CreateBranch { .. }) => "新建分支",
        Ok(GitPanelAction::SwitchBranch { .. }) => "切换分支",
        Ok(GitPanelAction::TrackBranch { .. }) => "跟踪远端分支",
        Ok(GitPanelAction::MarkResolved { .. }) => "标记冲突已解决",
        Ok(GitPanelAction::Continue) => "继续操作",
        Ok(GitPanelAction::Abort) => "中止操作",
        Err(_) => "进行中",
    }
}

fn collect_project_scope_ids(
    conn: &Connection,
    project_id: &str,
) -> rusqlite::Result<ProjectScopeIds> {
    let workspaces = query_ids(
        conn,
        "SELECT id FROM workspace WHERE project_id = ?1",
        [project_id],
    )?;
    let ws_json = json_array(&workspaces);
    let sessions = query_ids(
        conn,
        "SELECT id FROM session WHERE project_id = ?1",
        [project_id],
    )?;
    let session_json = json_array(&sessions);
    let tasks = query_ids(
        conn,
        "SELECT id FROM task
         WHERE project_id = ?1
            OR workspace_id IN (SELECT value FROM json_each(?2))
            OR session_id IN (SELECT value FROM json_each(?3))",
        params![project_id, ws_json, session_json],
    )?;
    let task_json = json_array(&tasks);
    let turns = query_ids(
        conn,
        "SELECT id FROM turn WHERE session_id IN (SELECT value FROM json_each(?1))",
        [&session_json],
    )?;
    let turn_json = json_array(&turns);
    let runs = query_ids(
        conn,
        "SELECT id FROM run
         WHERE project_id = ?1
            OR workspace_id IN (SELECT value FROM json_each(?2))
            OR task_id IN (SELECT value FROM json_each(?3))
            OR turn_id IN (SELECT value FROM json_each(?4))",
        params![project_id, ws_json, task_json, turn_json],
    )?;
    let run_json = json_array(&runs);
    let queue_items = query_ids(
        conn,
        "SELECT id FROM run_queue
         WHERE project_id = ?1
            OR workspace_id IN (SELECT value FROM json_each(?2))
            OR session_id IN (SELECT value FROM json_each(?3))
            OR task_id IN (SELECT value FROM json_each(?4))
            OR turn_id IN (SELECT value FROM json_each(?5))
            OR run_id IN (SELECT value FROM json_each(?6))",
        params![
            project_id,
            ws_json,
            session_json,
            task_json,
            turn_json,
            run_json
        ],
    )?;
    let followups = query_ids(
        conn,
        "SELECT id FROM run_followup
         WHERE run_id IN (SELECT value FROM json_each(?1))
            OR turn_id IN (SELECT value FROM json_each(?2))",
        params![run_json, turn_json],
    )?;
    let calls = query_ids(
        conn,
        "SELECT id FROM tool_call WHERE run_id IN (SELECT value FROM json_each(?1))",
        [&run_json],
    )?;
    let batches = query_ids(
        conn,
        "SELECT id FROM change_batch
         WHERE workspace_id IN (SELECT value FROM json_each(?1))
            OR run_id IN (SELECT value FROM json_each(?2))",
        params![ws_json, run_json],
    )?;
    let batch_json = json_array(&batches);
    let checkpoints = query_ids(
        conn,
        "SELECT id FROM code_checkpoint WHERE workspace_id IN (SELECT value FROM json_each(?1))
         UNION SELECT baseline_id FROM change_batch
               WHERE id IN (SELECT value FROM json_each(?2)) AND baseline_id IS NOT NULL
         UNION SELECT checkpoint_id FROM change_batch_result
               WHERE batch_id IN (SELECT value FROM json_each(?2))",
        params![ws_json, batch_json],
    )?;
    let checkpoint_json = json_array(&checkpoints);
    let plans = query_ids(
        conn,
        "SELECT id FROM verification_plan
         WHERE task_id IN (SELECT value FROM json_each(?1))
            OR turn_id IN (SELECT value FROM json_each(?2))",
        params![task_json, turn_json],
    )?;
    let term_sessions = query_ids(
        conn,
        "SELECT id FROM terminal_session WHERE workspace_id IN (SELECT value FROM json_each(?1))",
        [&ws_json],
    )?;
    let term_session_json = json_array(&term_sessions);
    let initial_term_instances = query_ids(
        conn,
        "SELECT id FROM terminal_instance
         WHERE session_id IN (SELECT value FROM json_each(?1))
            OR run_id IN (SELECT value FROM json_each(?2))",
        params![term_session_json, run_json],
    )?;
    let initial_term_json = json_array(&initial_term_instances);
    let background_jobs = query_ids(
        conn,
        "SELECT id FROM background_job
         WHERE workspace_id IN (SELECT value FROM json_each(?1))
            OR source_run_id IN (SELECT value FROM json_each(?2))
            OR current_instance_id IN (SELECT value FROM json_each(?3))
            OR id IN (SELECT job_id FROM background_job_instance WHERE instance_id IN (SELECT value FROM json_each(?3)))",
        params![ws_json, run_json, initial_term_json],
    )?;
    let bg_job_json = json_array(&background_jobs);
    let term_instances = query_ids(
        conn,
        "SELECT id FROM terminal_instance
         WHERE id IN (SELECT value FROM json_each(?1))
            OR id IN (SELECT instance_id FROM background_job_instance WHERE job_id IN (SELECT value FROM json_each(?2)))",
        params![initial_term_json, bg_job_json],
    )?;
    let background_job_grants = query_ids(
        conn,
        "SELECT id FROM background_job_grant
         WHERE workspace_id IN (SELECT value FROM json_each(?1))
            OR id IN (SELECT grant_id FROM background_job WHERE id IN (SELECT value FROM json_each(?2)))",
        params![ws_json, bg_job_json],
    )?;
    let decisions = query_ids(
        conn,
        "SELECT id FROM buffer_decision
         WHERE workspace_id IN (SELECT value FROM json_each(?1))
            OR run_id IN (SELECT value FROM json_each(?2))
            OR turn_id IN (SELECT value FROM json_each(?3))",
        params![ws_json, run_json, turn_json],
    )?;
    let pauses = query_ids(
        conn,
        "SELECT id FROM run_pause WHERE run_id IN (SELECT value FROM json_each(?1))",
        [&run_json],
    )?;
    let approvals = query_ids(
        conn,
        "SELECT id FROM approval WHERE run_id IN (SELECT value FROM json_each(?1))",
        [&run_json],
    )?;
    let model_requests = query_ids(
        conn,
        "SELECT id FROM model_request WHERE run_id IN (SELECT value FROM json_each(?1))",
        [&run_json],
    )?;
    let restores = query_ids(
        conn,
        "SELECT id FROM checkpoint_restore
         WHERE batch_id IN (SELECT value FROM json_each(?1))
            OR basis_checkpoint IN (SELECT value FROM json_each(?2))",
        params![batch_json, checkpoint_json],
    )?;
    let replace_operations = query_ids(
        conn,
        "SELECT id FROM replace_operation
         WHERE project_id = ?1
            OR workspace_id IN (SELECT value FROM json_each(?2))
            OR id IN (
                SELECT operation_id FROM replace_checkpoint_entry
                WHERE workspace_id IN (SELECT value FROM json_each(?2))
            )",
        params![project_id, ws_json],
    )?;

    Ok(ProjectScopeIds {
        workspaces,
        sessions,
        tasks,
        turns,
        runs,
        queue_items,
        followups,
        calls,
        batches,
        checkpoints,
        plans,
        term_sessions,
        term_instances,
        background_jobs,
        background_job_grants,
        decisions,
        pauses,
        approvals,
        model_requests,
        restores,
        replace_operations,
    })
}

/// 严格按外键叶到根顺序删除目标 Project 及其全部 Workspace（含已软移除）在核心库中的全部行。
fn delete_project_leaf_to_root(
    tx: &Transaction<'_>,
    project_id: &str,
    ids: &ProjectScopeIds,
) -> rusqlite::Result<()> {
    let ws = json_array(&ids.workspaces);
    let sessions = json_array(&ids.sessions);
    let tasks = json_array(&ids.tasks);
    let turns = json_array(&ids.turns);
    let runs = json_array(&ids.runs);
    let queue_items = json_array(&ids.queue_items);
    let followups = json_array(&ids.followups);
    let calls = json_array(&ids.calls);
    let batches = json_array(&ids.batches);
    let checkpoints = json_array(&ids.checkpoints);
    let plans = json_array(&ids.plans);
    let term_sessions = json_array(&ids.term_sessions);
    let term_instances = json_array(&ids.term_instances);
    let background_jobs = json_array(&ids.background_jobs);
    let background_job_grants = json_array(&ids.background_job_grants);
    let decisions = json_array(&ids.decisions);
    let pauses = json_array(&ids.pauses);
    let approvals = json_array(&ids.approvals);
    let model_requests = json_array(&ids.model_requests);
    let restores = json_array(&ids.restores);
    let replace_operations = json_array(&ids.replace_operations);

    // 0. 核心库 FTS5 索引文档（触发器同步清理 fts_index，须先于所有父表删除以满足外键约束；票 153）
    super::fts::delete_for_erased_project(tx, project_id, &ws, &tasks, &runs, &turns)?;

    // 1. 非外键关联表（幂等回执与进程恢复裁定）
    tx.execute(
        "DELETE FROM command_receipt
         WHERE (scope = 'startRun' AND (operation_id IN (SELECT value FROM json_each(?1))
                                     OR operation_id IN (SELECT value FROM json_each(?3))))
            OR (scope = 'pauseRun' AND operation_id IN (SELECT value FROM json_each(?2)))
            OR (scope = 'followUp' AND operation_id IN (SELECT value FROM json_each(?4)))",
        params![runs, pauses, queue_items, followups],
    )?;
    tx.execute(
        "DELETE FROM process_recovery
         WHERE (kind = 'toolCall' AND holder_id IN (SELECT value FROM json_each(?1)))
            OR (kind = 'instance' AND holder_id IN (SELECT value FROM json_each(?2)))",
        params![calls, term_instances],
    )?;

    // 2. 终端与后台作业子树（无环叶到根：background_job_instance → background_job → background_job_grant → terminal_instance → terminal_session）
    tx.execute(
        "DELETE FROM background_job_instance
         WHERE job_id IN (SELECT value FROM json_each(?1))
            OR instance_id IN (SELECT value FROM json_each(?2))",
        params![background_jobs, term_instances],
    )?;
    tx.execute(
        "DELETE FROM background_job WHERE id IN (SELECT value FROM json_each(?1))",
        [&background_jobs],
    )?;
    tx.execute(
        "DELETE FROM background_job_grant WHERE id IN (SELECT value FROM json_each(?1))",
        [&background_job_grants],
    )?;
    tx.execute(
        "DELETE FROM terminal_instance WHERE id IN (SELECT value FROM json_each(?1))",
        [&term_instances],
    )?;
    tx.execute(
        "DELETE FROM terminal_session WHERE id IN (SELECT value FROM json_each(?1))",
        [&term_sessions],
    )?;

    // 3. 验证子树
    tx.execute(
        "DELETE FROM verification_check
         WHERE tool_call_id IN (SELECT value FROM json_each(?1))
            OR plan_id IN (SELECT value FROM json_each(?2))",
        params![calls, plans],
    )?;
    tx.execute(
        "DELETE FROM verification_confirmation
         WHERE task_id IN (SELECT value FROM json_each(?1))
            OR plan_id IN (SELECT value FROM json_each(?2))",
        params![tasks, plans],
    )?;
    tx.execute(
        "DELETE FROM verification_gap_acceptance
         WHERE task_id IN (SELECT value FROM json_each(?1))
            OR plan_id IN (SELECT value FROM json_each(?2))",
        params![tasks, plans],
    )?;
    tx.execute(
        "DELETE FROM verification_plan WHERE id IN (SELECT value FROM json_each(?1))",
        [&plans],
    )?;
    tx.execute(
        "DELETE FROM repair_grant WHERE task_id IN (SELECT value FROM json_each(?1))",
        [&tasks],
    )?;

    // 4. 改动批次与代码检查点子树
    tx.execute(
        "DELETE FROM restore_item WHERE restore_id IN (SELECT value FROM json_each(?1))",
        [&restores],
    )?;
    tx.execute(
        "DELETE FROM checkpoint_restore WHERE id IN (SELECT value FROM json_each(?1))",
        [&restores],
    )?;
    tx.execute(
        "DELETE FROM change_acceptance WHERE batch_id IN (SELECT value FROM json_each(?1))",
        [&batches],
    )?;
    tx.execute(
        "DELETE FROM change_batch_result
         WHERE batch_id IN (SELECT value FROM json_each(?1))
            OR checkpoint_id IN (SELECT value FROM json_each(?2))",
        params![batches, checkpoints],
    )?;
    tx.execute(
        "DELETE FROM change_batch WHERE id IN (SELECT value FROM json_each(?1))",
        [&batches],
    )?;
    for table in ["checkpoint_entry", "checkpoint_exclusion", "checkpoint_gap"] {
        tx.execute(
            &format!(
                "DELETE FROM {table} WHERE checkpoint_id IN (SELECT value FROM json_each(?1))"
            ),
            [&checkpoints],
        )?;
    }
    tx.execute(
        "DELETE FROM code_checkpoint WHERE id IN (SELECT value FROM json_each(?1))",
        [&checkpoints],
    )?;
    // 4b. 全局替换两段式手动检查点子树（票 157）
    tx.execute(
        "DELETE FROM replace_undo_attempt WHERE operation_id IN (SELECT value FROM json_each(?1))",
        [&replace_operations],
    )?;
    tx.execute(
        "DELETE FROM replace_checkpoint_entry
         WHERE operation_id IN (SELECT value FROM json_each(?1))
            OR workspace_id IN (SELECT value FROM json_each(?2))",
        params![replace_operations, ws],
    )?;
    tx.execute(
        "DELETE FROM replace_operation WHERE id IN (SELECT value FROM json_each(?1))",
        [&replace_operations],
    )?;

    // 5. 审批与 Workspace 权限规则子树
    tx.execute(
        "DELETE FROM workspace_rule
         WHERE workspace_id IN (SELECT value FROM json_each(?1))
            OR approval_id IN (SELECT value FROM json_each(?2))",
        params![ws, approvals],
    )?;
    tx.execute(
        "DELETE FROM workspace_rule_set WHERE workspace_id IN (SELECT value FROM json_each(?1))",
        [&ws],
    )?;
    tx.execute(
        "DELETE FROM workspace_instruction_override WHERE workspace_id IN (SELECT value FROM json_each(?1))",
        [&ws],
    )?;
    tx.execute(
        "DELETE FROM approval WHERE id IN (SELECT value FROM json_each(?1))",
        [&approvals],
    )?;

    // 6. 工具调用、模型请求、Run 事件与暂停控制子树
    tx.execute(
        "DELETE FROM tool_step WHERE tool_call_id IN (SELECT value FROM json_each(?1))",
        [&calls],
    )?;
    tx.execute(
        "DELETE FROM tool_call WHERE id IN (SELECT value FROM json_each(?1))",
        [&calls],
    )?;
    tx.execute(
        "DELETE FROM tool_call_proposal WHERE run_id IN (SELECT value FROM json_each(?1))",
        [&runs],
    )?;
    tx.execute(
        "DELETE FROM attempt WHERE model_request_id IN (SELECT value FROM json_each(?1))",
        [&model_requests],
    )?;
    tx.execute(
        "DELETE FROM model_request WHERE id IN (SELECT value FROM json_each(?1))",
        [&model_requests],
    )?;
    tx.execute(
        "DELETE FROM run_event WHERE run_id IN (SELECT value FROM json_each(?1))",
        [&runs],
    )?;
    tx.execute(
        "DELETE FROM run_event_gap WHERE run_id IN (SELECT value FROM json_each(?1))",
        [&runs],
    )?;
    tx.execute(
        "DELETE FROM run_control
         WHERE run_id IN (SELECT value FROM json_each(?1))
            OR pause_id IN (SELECT value FROM json_each(?2))",
        params![runs, pauses],
    )?;
    tx.execute(
        "DELETE FROM run_pause WHERE id IN (SELECT value FROM json_each(?1))",
        [&pauses],
    )?;
    tx.execute(
        "DELETE FROM run_followup WHERE id IN (SELECT value FROM json_each(?1))",
        [&followups],
    )?;
    tx.execute(
        "DELETE FROM run_queue WHERE id IN (SELECT value FROM json_each(?1))",
        [&queue_items],
    )?;

    // 7. 编辑器草稿、门控决定、保存记录、文件操作、Git 面板、历史缺口与项目标签布局
    tx.execute(
        "DELETE FROM file_save
         WHERE workspace_id IN (SELECT value FROM json_each(?1))
            OR decision_id IN (SELECT value FROM json_each(?2))",
        params![ws, decisions],
    )?;
    tx.execute(
        "DELETE FROM buffer_decision WHERE id IN (SELECT value FROM json_each(?1))",
        [&decisions],
    )?;
    tx.execute(
        "DELETE FROM buffer_draft WHERE workspace_id IN (SELECT value FROM json_each(?1))",
        [&ws],
    )?;
    tx.execute(
        "DELETE FROM file_operation WHERE workspace_id IN (SELECT value FROM json_each(?1))",
        [&ws],
    )?;
    tx.execute(
        "DELETE FROM git_panel_operation WHERE workspace_id IN (SELECT value FROM json_each(?1))",
        [&ws],
    )?;
    // 票 159：仅清理指向被清除项目或工作目录的克隆记录，绝不删除磁盘上的仓库目录。
    tx.execute(
        "DELETE FROM clone_operation
         WHERE project_id = ?1
            OR workspace_id IN (SELECT value FROM json_each(?2))",
        params![project_id, ws],
    )?;
    tx.execute(
        "DELETE FROM history_gap
         WHERE project_id = ?1
            OR workspace_id IN (SELECT value FROM json_each(?2))",
        params![project_id, ws],
    )?;
    tx.execute(
        "DELETE FROM project_tab_layout WHERE project_id = ?1",
        [project_id],
    )?;

    // 8. Turn 上下文、Run、Turn、AgentInstance、Task、Session
    tx.execute(
        "DELETE FROM turn_context
         WHERE turn_id IN (SELECT value FROM json_each(?1))
            OR workspace_id IN (SELECT value FROM json_each(?2))",
        params![turns, ws],
    )?;
    tx.execute(
        "DELETE FROM run WHERE id IN (SELECT value FROM json_each(?1))",
        [&runs],
    )?;
    tx.execute(
        "DELETE FROM turn WHERE id IN (SELECT value FROM json_each(?1))",
        [&turns],
    )?;
    tx.execute(
        "DELETE FROM agent_instance WHERE task_id IN (SELECT value FROM json_each(?1))",
        [&tasks],
    )?;
    tx.execute(
        "DELETE FROM task WHERE id IN (SELECT value FROM json_each(?1))",
        [&tasks],
    )?;
    tx.execute(
        "DELETE FROM session WHERE id IN (SELECT value FROM json_each(?1))",
        [&sessions],
    )?;

    // 9. 若清除的是当前项目，先切换或清空 current_project；再解除 project <-> workspace 双向外键并删除根行
    if current_project_id(tx)?.as_deref() == Some(project_id) {
        switch_after_project_removal(tx, project_id)?;
    }
    tx.execute(
        "UPDATE project SET active_workspace_id = NULL WHERE id = ?1",
        [project_id],
    )?;
    tx.execute("DELETE FROM workspace WHERE project_id = ?1", [project_id])?;
    tx.execute("DELETE FROM project WHERE id = ?1", [project_id])?;
    Ok(())
}

/// 统计目标 Project 旗下在核心库中的明细行数与总行数。
fn count_project_rows(
    conn: &Connection,
    project_id: &str,
    ids: &ProjectScopeIds,
) -> rusqlite::Result<ProjectRowCounts> {
    let ws = json_array(&ids.workspaces);
    let runs = json_array(&ids.runs);
    let queue_items = json_array(&ids.queue_items);
    let followups = json_array(&ids.followups);
    let calls = json_array(&ids.calls);
    let batches = json_array(&ids.batches);
    let checkpoints = json_array(&ids.checkpoints);
    let plans = json_array(&ids.plans);
    let tasks = json_array(&ids.tasks);
    let turns = json_array(&ids.turns);
    let term_instances = json_array(&ids.term_instances);
    let decisions = json_array(&ids.decisions);
    let pauses = json_array(&ids.pauses);
    let approvals = json_array(&ids.approvals);
    let model_requests = json_array(&ids.model_requests);
    let restores = json_array(&ids.restores);
    let replace_operations = json_array(&ids.replace_operations);

    let git_operations = count_sql(
        conn,
        "SELECT count(*) FROM git_panel_operation WHERE workspace_id IN (SELECT value FROM json_each(?1))",
        [&ws],
    )?;
    let drafts = count_sql(
        conn,
        "SELECT count(*) FROM buffer_draft WHERE workspace_id IN (SELECT value FROM json_each(?1))",
        [&ws],
    )?;

    let mut total: u64 = 1; // project 行本身
    total += ids.workspaces.len() as u64;
    total += ids.sessions.len() as u64;
    total += ids.tasks.len() as u64;
    total += ids.turns.len() as u64;
    total += ids.runs.len() as u64;
    total += ids.queue_items.len() as u64;
    total += ids.followups.len() as u64;
    total += ids.calls.len() as u64;
    total += ids.batches.len() as u64;
    total += ids.checkpoints.len() as u64;
    total += ids.plans.len() as u64;
    total += ids.term_sessions.len() as u64;
    total += ids.term_instances.len() as u64;
    total += ids.decisions.len() as u64;
    total += ids.pauses.len() as u64;
    total += ids.approvals.len() as u64;
    total += ids.model_requests.len() as u64;
    total += ids.restores.len() as u64;
    total += ids.replace_operations.len() as u64;
    total += git_operations;
    total += drafts;

    // 补充其余附属子表的精确行数
    total += count_sql(
        conn,
        "SELECT count(*) FROM agent_instance WHERE task_id IN (SELECT value FROM json_each(?1))",
        [&tasks],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM attempt WHERE model_request_id IN (SELECT value FROM json_each(?1))",
        [&model_requests],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM tool_call_proposal WHERE run_id IN (SELECT value FROM json_each(?1))",
        [&runs],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM tool_step WHERE tool_call_id IN (SELECT value FROM json_each(?1))",
        [&calls],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM run_event WHERE run_id IN (SELECT value FROM json_each(?1))",
        [&runs],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM run_event_gap WHERE run_id IN (SELECT value FROM json_each(?1))",
        [&runs],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM run_control
         WHERE run_id IN (SELECT value FROM json_each(?1))
            OR pause_id IN (SELECT value FROM json_each(?2))",
        params![runs, pauses],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM turn_context
         WHERE turn_id IN (SELECT value FROM json_each(?1))
            OR workspace_id IN (SELECT value FROM json_each(?2))",
        params![turns, ws],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM checkpoint_entry WHERE checkpoint_id IN (SELECT value FROM json_each(?1))",
        [&checkpoints],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM checkpoint_exclusion WHERE checkpoint_id IN (SELECT value FROM json_each(?1))",
        [&checkpoints],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM checkpoint_gap WHERE checkpoint_id IN (SELECT value FROM json_each(?1))",
        [&checkpoints],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM change_batch_result
         WHERE batch_id IN (SELECT value FROM json_each(?1))
            OR checkpoint_id IN (SELECT value FROM json_each(?2))",
        params![batches, checkpoints],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM change_acceptance WHERE batch_id IN (SELECT value FROM json_each(?1))",
        [&batches],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM restore_item WHERE restore_id IN (SELECT value FROM json_each(?1))",
        [&restores],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM replace_checkpoint_entry
         WHERE operation_id IN (SELECT value FROM json_each(?1))
            OR workspace_id IN (SELECT value FROM json_each(?2))",
        params![replace_operations, ws],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM replace_undo_attempt
         WHERE operation_id IN (SELECT value FROM json_each(?1))",
        [&replace_operations],
    )?;
    let background_jobs = json_array(&ids.background_jobs);
    total += ids.background_jobs.len() as u64;
    total += ids.background_job_grants.len() as u64;
    total += count_sql(
        conn,
        "SELECT count(*) FROM background_job_instance
         WHERE job_id IN (SELECT value FROM json_each(?1))
            OR instance_id IN (SELECT value FROM json_each(?2))",
        params![background_jobs, term_instances],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM workspace_rule_set WHERE workspace_id IN (SELECT value FROM json_each(?1))",
        [&ws],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM workspace_instruction_override WHERE workspace_id IN (SELECT value FROM json_each(?1))",
        [&ws],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM workspace_rule
         WHERE workspace_id IN (SELECT value FROM json_each(?1))
            OR approval_id IN (SELECT value FROM json_each(?2))",
        params![ws, approvals],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM verification_check
         WHERE tool_call_id IN (SELECT value FROM json_each(?1))
            OR plan_id IN (SELECT value FROM json_each(?2))",
        params![calls, plans],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM verification_confirmation
         WHERE task_id IN (SELECT value FROM json_each(?1))
            OR plan_id IN (SELECT value FROM json_each(?2))",
        params![tasks, plans],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM verification_gap_acceptance
         WHERE task_id IN (SELECT value FROM json_each(?1))
            OR plan_id IN (SELECT value FROM json_each(?2))",
        params![tasks, plans],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM repair_grant WHERE task_id IN (SELECT value FROM json_each(?1))",
        [&tasks],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM file_save
         WHERE workspace_id IN (SELECT value FROM json_each(?1))
            OR decision_id IN (SELECT value FROM json_each(?2))",
        params![ws, decisions],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM file_operation WHERE workspace_id IN (SELECT value FROM json_each(?1))",
        [&ws],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM clone_operation
         WHERE project_id = ?1
            OR workspace_id IN (SELECT value FROM json_each(?2))",
        params![project_id, ws],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM history_gap
         WHERE project_id = ?1
            OR workspace_id IN (SELECT value FROM json_each(?2))",
        params![project_id, ws],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM project_tab_layout WHERE project_id = ?1",
        [project_id],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM fts_document WHERE project_id = ?1",
        [project_id],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM process_recovery
         WHERE (kind = 'toolCall' AND holder_id IN (SELECT value FROM json_each(?1)))
            OR (kind = 'instance' AND holder_id IN (SELECT value FROM json_each(?2)))",
        params![calls, term_instances],
    )?;
    total += count_sql(
        conn,
        "SELECT count(*) FROM command_receipt
         WHERE (scope = 'startRun' AND (operation_id IN (SELECT value FROM json_each(?1))
                                     OR operation_id IN (SELECT value FROM json_each(?3))))
            OR (scope = 'pauseRun' AND operation_id IN (SELECT value FROM json_each(?2)))
            OR (scope = 'followUp' AND operation_id IN (SELECT value FROM json_each(?4)))",
        params![runs, pauses, queue_items, followups],
    )?;

    Ok(ProjectRowCounts {
        workspaces: ids.workspaces.len() as u64,
        runs: ids.runs.len() as u64,
        sessions: ids.sessions.len() as u64,
        tasks: ids.tasks.len() as u64,
        change_batches: ids.batches.len() as u64,
        code_checkpoints: ids.checkpoints.len() as u64,
        terminals: ids.term_sessions.len() as u64,
        git_operations,
        drafts,
        total_rows: total,
    })
}

/// 按核心库已使用页字节与全表行数占比估算本项目占用的核心库字节数。
fn estimate_project_db_bytes(conn: &Connection, project_rows: u64) -> rusqlite::Result<u64> {
    if project_rows == 0 {
        return Ok(0);
    }
    let page_count: u64 = conn.pragma_query_value(None, "page_count", |r| r.get(0))?;
    let freelist_count: u64 = conn.pragma_query_value(None, "freelist_count", |r| r.get(0))?;
    let page_size: u64 = conn.pragma_query_value(None, "page_size", |r| r.get(0))?;
    let used_bytes = page_count
        .saturating_sub(freelist_count)
        .saturating_mul(page_size);
    if used_bytes == 0 {
        return Ok(0);
    }
    let tables: Vec<String> = conn
        .prepare(
            "SELECT name FROM sqlite_schema
             WHERE type = 'table'
               AND name NOT LIKE 'sqlite_%'
               AND name <> 'fts_index'
               AND name NOT LIKE 'fts_index\\_%' ESCAPE '\\'",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut total_db_rows: u64 = 0;
    for table in tables {
        let rows: i64 = conn.query_row(&format!("SELECT count(*) FROM \"{table}\""), [], |r| {
            r.get(0)
        })?;
        total_db_rows = total_db_rows.saturating_add(u64::try_from(rows).unwrap_or(0));
    }
    if total_db_rows == 0 {
        return Ok(0);
    }
    let numerator = u128::from(used_bytes).saturating_mul(u128::from(project_rows));
    let share = numerator.div_ceil(u128::from(total_db_rows));
    Ok(u64::try_from(share).unwrap_or(used_bytes).min(used_bytes))
}

/// 收集目标 Project 引用的全部去重 Blob ID（遍历全部 `blob_reference_columns`）。
fn collect_project_blobs(
    conn: &Connection,
    project_id: &str,
    columns: &[(String, String)],
) -> rusqlite::Result<BTreeSet<String>> {
    let mut blobs = BTreeSet::new();
    for (table, column) in columns {
        let Some(sql) = project_blob_select_sql(table, column) else {
            continue;
        };
        let mut stmt = conn.prepare(&sql)?;
        let mut rows = stmt.query([project_id])?;
        while let Some(r) = rows.next()? {
            let id: String = r.get(0)?;
            blobs.insert(id);
        }
    }
    Ok(blobs)
}

/// 将目标 Project 引用的全部 Blob 精确划分为「独占（清除本项目后可回收）」与「与其他项目共享（自动保留）」。
fn classify_project_blobs(
    conn: &Connection,
    columns: &[(String, String)],
    project_id: &str,
) -> rusqlite::Result<ProjectBlobStats> {
    let project_blobs = collect_project_blobs(conn, project_id, columns)?;
    if project_blobs.is_empty() {
        return Ok(ProjectBlobStats::default());
    }
    let blob_list: Vec<String> = project_blobs.iter().cloned().collect();
    let blob_json = json_array(&blob_list);
    let mut sizes: HashMap<String, u64> = HashMap::with_capacity(blob_list.len());
    {
        let mut stmt = conn.prepare(
            "SELECT id, byte_len FROM blob WHERE id IN (SELECT value FROM json_each(?1))",
        )?;
        let mut rows = stmt.query([&blob_json])?;
        while let Some(r) = rows.next()? {
            let id: String = r.get(0)?;
            let len: i64 = r.get(1)?;
            sizes.insert(id, u64::try_from(len).unwrap_or(0));
        }
    }

    let mut stats = ProjectBlobStats::default();
    let mut shared_ids = HashSet::new();
    for blob_id in &project_blobs {
        let len = sizes.get(blob_id).copied().unwrap_or(0);
        if blob_referenced_outside_project(conn, columns, blob_id, project_id)? {
            stats.shared_count += 1;
            stats.shared_bytes = stats.shared_bytes.saturating_add(len);
            shared_ids.insert(blob_id.clone());
        } else {
            stats.exclusive_count += 1;
            stats.exclusive_bytes = stats.exclusive_bytes.saturating_add(len);
        }
    }
    if !shared_ids.is_empty() {
        stats.shared_paths = collect_shared_blob_paths(conn, project_id, &shared_ids)?;
    }
    Ok(stats)
}

fn project_blob_select_sql(table: &str, column: &str) -> Option<String> {
    match (table, column) {
        ("attempt", "request_blob" | "response_blob") => Some(format!(
            "SELECT DISTINCT a.\"{column}\" FROM attempt a
             JOIN model_request m ON m.id = a.model_request_id
             JOIN run r ON r.id = m.run_id
             WHERE a.\"{column}\" IS NOT NULL AND r.project_id = ?1"
        )),
        ("tool_call", "output_blob") => Some(
            "SELECT DISTINCT c.output_blob FROM tool_call c
             JOIN run r ON r.id = c.run_id
             WHERE c.output_blob IS NOT NULL AND r.project_id = ?1"
                .to_owned(),
        ),
        ("tool_step", "output_blob") => Some(
            "SELECT DISTINCT s.output_blob FROM tool_step s
             JOIN tool_call c ON c.id = s.tool_call_id
             JOIN run r ON r.id = c.run_id
             WHERE s.output_blob IS NOT NULL AND r.project_id = ?1"
                .to_owned(),
        ),
        ("turn", "prompt_blob") => Some(
            "SELECT DISTINCT t.prompt_blob FROM turn t
             JOIN session s ON s.id = t.session_id
             WHERE t.prompt_blob IS NOT NULL AND s.project_id = ?1"
                .to_owned(),
        ),
        ("turn_context", "snapshot_blob") => Some(
            "SELECT DISTINCT tc.snapshot_blob FROM turn_context tc
             JOIN turn t ON t.id = tc.turn_id
             JOIN session s ON s.id = t.session_id
             LEFT JOIN workspace w ON w.id = tc.workspace_id
             WHERE tc.snapshot_blob IS NOT NULL AND (s.project_id = ?1 OR w.project_id = ?1)"
                .to_owned(),
        ),
        ("checkpoint_entry", "content_blob") => Some(
            "SELECT DISTINCT ce.content_blob FROM checkpoint_entry ce
             JOIN code_checkpoint ck ON ck.id = ce.checkpoint_id
             JOIN workspace w ON w.id = ck.workspace_id
             WHERE ce.content_blob IS NOT NULL AND w.project_id = ?1"
                .to_owned(),
        ),
        ("verification_check", "inputs_blob") => Some(
            "SELECT DISTINCT vc.inputs_blob FROM verification_check vc
             JOIN tool_call c ON c.id = vc.tool_call_id
             JOIN run r ON r.id = c.run_id
             JOIN verification_plan vp ON vp.id = vc.plan_id
             JOIN task tk ON tk.id = vp.task_id
             WHERE vc.inputs_blob IS NOT NULL AND (r.project_id = ?1 OR tk.project_id = ?1)"
                .to_owned(),
        ),
        ("verification_confirmation", "inputs_blob") => Some(
            "SELECT DISTINCT vc.inputs_blob FROM verification_confirmation vc
             JOIN task tk ON tk.id = vc.task_id
             WHERE vc.inputs_blob IS NOT NULL AND tk.project_id = ?1"
                .to_owned(),
        ),
        ("git_panel_operation", "result_blob") => Some(
            "SELECT DISTINCT g.result_blob FROM git_panel_operation g
             JOIN workspace w ON w.id = g.workspace_id
             WHERE g.result_blob IS NOT NULL AND w.project_id = ?1"
                .to_owned(),
        ),
        ("replace_checkpoint_entry", "before_blob") => Some(
            "SELECT DISTINCT rce.before_blob FROM replace_checkpoint_entry rce
             JOIN replace_operation ro ON ro.id = rce.operation_id
             LEFT JOIN workspace w ON w.id = rce.workspace_id
             WHERE rce.before_blob IS NOT NULL AND (ro.project_id = ?1 OR w.project_id = ?1)"
                .to_owned(),
        ),
        _ => None,
    }
}

fn blob_referenced_outside_project(
    conn: &Connection,
    columns: &[(String, String)],
    blob_id: &str,
    project_id: &str,
) -> rusqlite::Result<bool> {
    for (table, column) in columns {
        let held: bool = match (table.as_str(), column.as_str()) {
            ("attempt", "request_blob" | "response_blob") => conn.query_row(
                &format!(
                    "SELECT EXISTS (
                         SELECT 1 FROM attempt a
                         JOIN model_request m ON m.id = a.model_request_id
                         JOIN run r ON r.id = m.run_id
                         WHERE a.\"{column}\" = ?1 AND r.project_id <> ?2
                     )"
                ),
                params![blob_id, project_id],
                |r| r.get(0),
            )?,
            ("tool_call", "output_blob") => conn.query_row(
                "SELECT EXISTS (
                     SELECT 1 FROM tool_call c
                     JOIN run r ON r.id = c.run_id
                     WHERE c.output_blob = ?1 AND r.project_id <> ?2
                 )",
                params![blob_id, project_id],
                |r| r.get(0),
            )?,
            ("tool_step", "output_blob") => conn.query_row(
                "SELECT EXISTS (
                     SELECT 1 FROM tool_step s
                     JOIN tool_call c ON c.id = s.tool_call_id
                     JOIN run r ON r.id = c.run_id
                     WHERE s.output_blob = ?1 AND r.project_id <> ?2
                 )",
                params![blob_id, project_id],
                |r| r.get(0),
            )?,
            ("turn", "prompt_blob") => conn.query_row(
                "SELECT EXISTS (
                     SELECT 1 FROM turn t
                     JOIN session s ON s.id = t.session_id
                     WHERE t.prompt_blob = ?1 AND s.project_id <> ?2
                 )",
                params![blob_id, project_id],
                |r| r.get(0),
            )?,
            ("turn_context", "snapshot_blob") => conn.query_row(
                "SELECT EXISTS (
                     SELECT 1 FROM turn_context tc
                     JOIN turn t ON t.id = tc.turn_id
                     JOIN session s ON s.id = t.session_id
                     LEFT JOIN workspace w ON w.id = tc.workspace_id
                     WHERE tc.snapshot_blob = ?1
                       AND s.project_id <> ?2
                       AND coalesce(w.project_id, s.project_id) <> ?2
                 )",
                params![blob_id, project_id],
                |r| r.get(0),
            )?,
            ("checkpoint_entry", "content_blob") => conn.query_row(
                "SELECT EXISTS (
                     SELECT 1 FROM checkpoint_entry ce
                     JOIN code_checkpoint ck ON ck.id = ce.checkpoint_id
                     JOIN workspace w ON w.id = ck.workspace_id
                     WHERE ce.content_blob = ?1 AND w.project_id <> ?2
                 )",
                params![blob_id, project_id],
                |r| r.get(0),
            )?,
            ("verification_check", "inputs_blob") => conn.query_row(
                "SELECT EXISTS (
                     SELECT 1 FROM verification_check vc
                     JOIN tool_call c ON c.id = vc.tool_call_id
                     JOIN run r ON r.id = c.run_id
                     JOIN verification_plan vp ON vp.id = vc.plan_id
                     JOIN task tk ON tk.id = vp.task_id
                     WHERE vc.inputs_blob = ?1 AND r.project_id <> ?2 AND tk.project_id <> ?2
                 )",
                params![blob_id, project_id],
                |r| r.get(0),
            )?,
            ("verification_confirmation", "inputs_blob") => conn.query_row(
                "SELECT EXISTS (
                     SELECT 1 FROM verification_confirmation vc
                     JOIN task tk ON tk.id = vc.task_id
                     WHERE vc.inputs_blob = ?1 AND tk.project_id <> ?2
                 )",
                params![blob_id, project_id],
                |r| r.get(0),
            )?,
            ("git_panel_operation", "result_blob") => conn.query_row(
                "SELECT EXISTS (
                     SELECT 1 FROM git_panel_operation g
                     JOIN workspace w ON w.id = g.workspace_id
                     WHERE g.result_blob = ?1 AND w.project_id <> ?2
                 )",
                params![blob_id, project_id],
                |r| r.get(0),
            )?,
            ("replace_checkpoint_entry", "before_blob") => conn.query_row(
                "SELECT EXISTS (
                     SELECT 1 FROM replace_checkpoint_entry rce
                     JOIN replace_operation ro ON ro.id = rce.operation_id
                     LEFT JOIN workspace w ON w.id = rce.workspace_id
                     WHERE rce.before_blob = ?1
                       AND ro.project_id <> ?2
                       AND coalesce(w.project_id, ro.project_id) <> ?2
                 )",
                params![blob_id, project_id],
                |r| r.get(0),
            )?,
            // 未知的新增 Blob 引用列保守视为仍被外部引用。
            _ => conn.query_row(
                &format!("SELECT EXISTS (SELECT 1 FROM \"{table}\" WHERE \"{column}\" = ?1)"),
                [blob_id],
                |r| r.get(0),
            )?,
        };
        if held {
            return Ok(true);
        }
    }
    Ok(false)
}

fn collect_shared_blob_paths(
    conn: &Connection,
    project_id: &str,
    shared_ids: &HashSet<String>,
) -> rusqlite::Result<Vec<String>> {
    let list: Vec<String> = shared_ids.iter().cloned().collect();
    let shared_json = json_array(&list);
    let mut paths = BTreeSet::new();
    {
        let mut stmt = conn.prepare(
            "SELECT DISTINCT tc.path FROM turn_context tc
             JOIN turn t ON t.id = tc.turn_id
             JOIN session s ON s.id = t.session_id
             WHERE s.project_id = ?1
               AND tc.path IS NOT NULL
               AND tc.snapshot_blob IN (SELECT value FROM json_each(?2))",
        )?;
        let mut rows = stmt.query(params![project_id, shared_json])?;
        while let Some(r) = rows.next()? {
            paths.insert(r.get::<_, String>(0)?);
        }
    }
    {
        let mut stmt = conn.prepare(
            "SELECT DISTINCT ce.path FROM checkpoint_entry ce
             JOIN code_checkpoint ck ON ck.id = ce.checkpoint_id
             JOIN workspace w ON w.id = ck.workspace_id
             WHERE w.project_id = ?1
               AND ce.content_blob IN (SELECT value FROM json_each(?2))",
        )?;
        let mut rows = stmt.query(params![project_id, shared_json])?;
        while let Some(r) = rows.next()? {
            paths.insert(r.get::<_, String>(0)?);
        }
    }
    {
        let mut stmt = conn.prepare(
            "SELECT DISTINCT rce.rel_path FROM replace_checkpoint_entry rce
             JOIN replace_operation ro ON ro.id = rce.operation_id
             LEFT JOIN workspace w ON w.id = rce.workspace_id
             WHERE (ro.project_id = ?1 OR w.project_id = ?1)
               AND rce.before_blob IN (SELECT value FROM json_each(?2))",
        )?;
        let mut rows = stmt.query(params![project_id, shared_json])?;
        while let Some(r) = rows.next()? {
            paths.insert(r.get::<_, String>(0)?);
        }
    }
    Ok(paths.into_iter().collect())
}

fn earliest_project_record(
    conn: &Connection,
    project_id: &str,
    fallback: i64,
) -> rusqlite::Result<i64> {
    let min_ts: Option<i64> = conn
        .query_row(
            "SELECT min(ts) FROM (
                 SELECT created_at AS ts FROM project WHERE id = ?1
                 UNION ALL SELECT min(registered_at) FROM workspace WHERE project_id = ?1
                 UNION ALL SELECT min(accepted_at) FROM run WHERE project_id = ?1
                 UNION ALL SELECT min(created_at) FROM run_queue WHERE project_id = ?1
                 UNION ALL SELECT min(created_at) FROM session WHERE project_id = ?1
                 UNION ALL SELECT min(created_at) FROM terminal_session
                           WHERE workspace_id IN (SELECT id FROM workspace WHERE project_id = ?1)
                 UNION ALL SELECT min(started_at) FROM git_panel_operation
                           WHERE workspace_id IN (SELECT id FROM workspace WHERE project_id = ?1)
                 UNION ALL SELECT min(saved_at) FROM buffer_draft
                           WHERE workspace_id IN (SELECT id FROM workspace WHERE project_id = ?1)
                 UNION ALL SELECT min(requested_at) FROM file_operation
                           WHERE workspace_id IN (SELECT id FROM workspace WHERE project_id = ?1)
                 UNION ALL SELECT min(created_at) FROM replace_operation WHERE project_id = ?1
                 UNION ALL SELECT min(started_at) FROM clone_operation
                           WHERE project_id = ?1
                              OR workspace_id IN (SELECT id FROM workspace WHERE project_id = ?1)
             ) WHERE ts IS NOT NULL",
            [project_id],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    Ok(min_ts.unwrap_or(fallback))
}

fn query_ids<P: rusqlite::Params>(
    conn: &Connection,
    sql: &str,
    params: P,
) -> rusqlite::Result<Vec<String>> {
    conn.prepare(sql)?
        .query_map(params, |r| r.get(0))?
        .collect()
}

fn count_sql<P: rusqlite::Params>(
    conn: &Connection,
    sql: &str,
    params: P,
) -> rusqlite::Result<u64> {
    let count: i64 = conn.query_row(sql, params, |r| r.get(0))?;
    Ok(u64::try_from(count).unwrap_or(0))
}

fn json_array(ids: &[String]) -> String {
    serde_json::to_string(ids).expect("ID 列表可以序列化")
}
