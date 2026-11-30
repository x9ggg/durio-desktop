//! Verification Plan 的版本与检查证据（票 67；票 12、票 19）。
//!
//! - 计划按 Task 追加版本：发现的条目与最近一个版本相同时不另成版本；用户调整须基于最近的版本（看到的版本已被
//!   取代时不写入）。旧版本不改写。
//! - 检查证据在 ToolCall 结束之后写入，每个 ToolCall 至多一份；读取时与 ToolCall 的命令、执行事实和输出合在一起。
//! - 票 68 的用户决定（需求确认、带缺口结束、修复预算延长）见 [`decisions`]。

use durio_protocol::verification::{
    CheckEnvironment, CheckEvidence, CheckExecution, CheckResult, InputManifest, Necessity,
    PlanItem, PlanOrigin, VerificationPlan,
};
use rusqlite::{Connection, OptionalExtension, params};

use super::runs::{enum_text, insert_blob, parse_enum, run_unfinished};
use super::terminals::{json, parsed};
use super::{CoreStore, checkpoint_root};
use crate::blob_store::BlobRef;
use crate::shared::now_millis;
use crate::workspace_files::RegisteredRoot;

/// 需求来源里第 `position` 个（从 0 起）Turn 的说明。
pub fn turn_label(position: usize) -> String {
    format!("Turn {} 输入", position + 1)
}

/// 按此刻的 Turn 重述草稿的需求来源（见 [`CoreStore::save_drafted_plan`]）：前 `basis.len()` 条依次来自
/// `basis`，之后是这次的输入。去掉来源后按位置重新编号，与此刻起草的结果一致。
fn restated(
    conn: &Connection,
    task_id: &str,
    items: &[PlanItem],
    basis: &[String],
) -> rusqlite::Result<Vec<PlanItem>> {
    let now: std::collections::HashMap<String, bool> = conn
        .prepare(
            "SELECT r.turn_id, r.content_cleared_at IS NOT NULL FROM run r WHERE r.task_id = ?1",
        )?
        .query_map([task_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut items = items.to_vec();
    for item in items.iter_mut().filter(|i| i.key == "requirement") {
        let mut sources = vec![];
        for (i, mut source) in std::mem::take(&mut item.sources).into_iter().enumerate() {
            match basis.get(i).map(|turn| now.get(turn)) {
                Some(None) => continue,
                Some(Some(true)) => source.excerpt = super::CLEARED_INPUT.to_owned(),
                _ => {}
            }
            source.label = turn_label(sources.len());
            sources.push(source);
        }
        item.sources = sources;
    }
    Ok(items)
}

/// 一份检查证据的写入形式。
pub struct NewCheck<'a> {
    pub tool_call_id: &'a str,
    pub plan_id: &'a str,
    pub item_key: &'a str,
    pub necessity: Necessity,
    pub cwd: &'a str,
    pub environment: &'a CheckEnvironment,
    pub inputs_blob: &'a BlobRef,
    pub inputs: &'a InputManifest,
    pub unsaved: &'a [String],
    pub started_at: i64,
    pub ended_at: i64,
    pub result: &'a CheckResult,
}

impl CoreStore {
    /// Task 最近的计划版本。
    pub fn latest_plan(&self, task_id: &str) -> rusqlite::Result<Option<VerificationPlan>> {
        latest(&self.conn, task_id)
    }

    /// Run 所属 Task 最近的计划版本。
    pub fn plan_for_run(&self, run_id: &str) -> rusqlite::Result<Option<VerificationPlan>> {
        let task: Option<String> = self
            .conn
            .query_row("SELECT task_id FROM run WHERE id = ?1", [run_id], |r| {
                r.get(0)
            })
            .optional()?;
        task.map_or(Ok(None), |task| latest(&self.conn, &task))
    }

    /// 受理 `turn_id` 前起草的条目：`basis` 是起草时读到的此前各 Turn（按受理顺序，需求来源的前几条依次来自
    /// 它们）。在写入的事务里按此刻核对：已彻底清除的 Turn 去掉它的来源，内容已清理的换成占位，避免起草之后
    /// 才提交的清理被旧草稿写回（评审修复 P-1 存疑⑤）。其余同 [`Self::save_discovered_plan`]。
    pub fn save_drafted_plan(
        &mut self,
        task_id: &str,
        turn_id: &str,
        items: &[PlanItem],
        basis: &[String],
    ) -> rusqlite::Result<VerificationPlan> {
        let items = restated(&self.conn, task_id, items, basis)?;
        self.save_discovered_plan(task_id, turn_id, &items)
    }

    /// 受理 `turn_id` 时发现的条目：与最近的版本相同时沿用它，否则追加新版本。返回此后最近的版本。
    pub fn save_discovered_plan(
        &mut self,
        task_id: &str,
        turn_id: &str,
        items: &[PlanItem],
    ) -> rusqlite::Result<VerificationPlan> {
        let tx = self.conn.transaction()?;
        let current = latest(&tx, task_id)?;
        if let Some(plan) = current.filter(|plan| plan.items == items) {
            return Ok(plan);
        }
        let origin = PlanOrigin::Discovered {
            turn_id: Some(turn_id.to_owned()),
        };
        let plan = insert(&tx, task_id, origin, items)?;
        tx.commit()?;
        Ok(plan)
    }

    /// 用户调整 `item_key` 后的条目，作为 `based_on` 之后的版本；最近的版本已不是 `based_on` 时不写入（None）。
    pub fn save_adjusted_plan(
        &mut self,
        task_id: &str,
        based_on: u32,
        item_key: &str,
        reason: &str,
        items: &[PlanItem],
    ) -> rusqlite::Result<Option<VerificationPlan>> {
        let tx = self.conn.transaction()?;
        if latest(&tx, task_id)?.map(|p| p.version) != Some(based_on) {
            return Ok(None);
        }
        let origin = PlanOrigin::Adjusted {
            item_key: item_key.to_owned(),
            reason: reason.to_owned(),
        };
        let plan = insert(&tx, task_id, origin, items)?;
        tx.commit()?;
        Ok(Some(plan))
    }

    /// 记下一份检查证据（被测输入清单的 Blob 一并登记）。
    /// 所属 Run 的内容已在 ToolCall 结束之后清理时，问题说明不写回（评审修复 P-3）。
    pub fn record_check(&mut self, check: &NewCheck<'_>) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        insert_blob(&tx, check.inputs_blob, now_millis())?;
        let cleaned: bool = tx
            .query_row(
                "SELECT r.content_cleared_at IS NOT NULL FROM tool_call t JOIN run r ON r.id = t.run_id
                 WHERE t.id = ?1",
                [check.tool_call_id],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(false);
        let mut result = check.result.clone();
        if cleaned {
            super::cleanup::without_problem_text(&mut result);
        }
        tx.execute(
            "INSERT INTO verification_check (tool_call_id, plan_id, item_key, necessity, cwd, environment,
                 inputs_blob, inputs, unsaved, started_at, ended_at, result)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                check.tool_call_id,
                check.plan_id,
                check.item_key,
                enum_text(&check.necessity),
                check.cwd,
                json(check.environment),
                check.inputs_blob.id(),
                json(check.inputs),
                json(check.unsaved),
                check.started_at,
                check.ended_at,
                json(&result),
            ],
        )?;
        if !cleaned {
            super::fts::upsert_verification_check(
                &tx,
                check.tool_call_id,
                check.item_key,
                &result,
                check.ended_at,
            )?;
        }
        tx.commit()
    }

    /// Task 的全部检查证据，按开始时间（含每份证据所在目标 Workspace 归属，票 148）。
    pub fn checks(&self, task_id: &str) -> rusqlite::Result<Vec<CheckEvidence>> {
        self.conn
            .prepare(
                "SELECT c.tool_call_id, t.run_id, p.version, c.item_key, c.necessity, t.command, c.cwd,
                     c.environment, c.inputs, c.unsaved, t.state, t.exit_code, t.signal, t.detail,
                     t.output_blob, c.started_at, c.ended_at, c.result,
                     r.workspace_id, r.workspace_root, w.removed_at
                 FROM verification_check c
                 JOIN verification_plan p ON p.id = c.plan_id
                 JOIN tool_call t ON t.id = c.tool_call_id
                 JOIN run r ON r.id = t.run_id
                 JOIN workspace w ON w.id = r.workspace_id
                 WHERE p.task_id = ?1 ORDER BY c.started_at, c.rowid",
            )?
            .query_map([task_id], evidence)?
            .collect()
    }

    /// Workspace 最近一个 Run：(Task, Run, Workspace 根目录)。
    #[cfg(test)]
    pub fn latest_run_in(
        &self,
        workspace_id: &str,
    ) -> rusqlite::Result<Option<(String, String, String)>> {
        self.conn
            .query_row(
                "SELECT task_id, id, workspace_root FROM run WHERE workspace_id = ?1
                 ORDER BY rowid DESC LIMIT 1",
                [workspace_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
    }

    /// 单个 Workspace 最近一个 Run 的完整范围（票 148）。
    pub fn latest_run_scope_in_workspace(
        &self,
        workspace_id: &str,
    ) -> rusqlite::Result<Option<TaskRunScope>> {
        self.conn
            .query_row(
                "SELECT r.project_id, r.task_id, r.id, r.workspace_id, r.workspace_root, w.removed_at
                 FROM run r JOIN workspace w ON w.id = r.workspace_id
                 WHERE r.workspace_id = ?1 ORDER BY r.rowid DESC LIMIT 1",
                [workspace_id],
                task_run_scope,
            )
            .optional()
    }

    /// 项目下跨 Workspace 最近一个 Run 的完整范围（票 148）。
    pub fn latest_run_scope_in_project(
        &self,
        project_id: &str,
    ) -> rusqlite::Result<Option<TaskRunScope>> {
        self.conn
            .query_row(
                "SELECT r.project_id, r.task_id, r.id, r.workspace_id, r.workspace_root, w.removed_at
                 FROM run r JOIN workspace w ON w.id = r.workspace_id
                 WHERE r.project_id = ?1 ORDER BY r.rowid DESC LIMIT 1",
                [project_id],
                task_run_scope,
            )
            .optional()
    }

    /// 指定 Task 最近一个 Run 的完整范围（票 148）。
    pub fn latest_run_scope_for_task(
        &self,
        task_id: &str,
    ) -> rusqlite::Result<Option<TaskRunScope>> {
        self.conn
            .query_row(
                "SELECT r.project_id, r.task_id, r.id, r.workspace_id, r.workspace_root, w.removed_at
                 FROM run r JOIN workspace w ON w.id = r.workspace_id
                 WHERE r.task_id = ?1 ORDER BY r.rowid DESC LIMIT 1",
                [task_id],
                task_run_scope,
            )
            .optional()
    }

    /// 票 75／票 148：Workspace 相关的全部 Task（含跨 Workspace 续作进入此 Workspace 的 Task），
    /// 按受理时间；每个 Task 的目标 Workspace 与根目录取自其最近一个 Run（无 Run 时回退 `task.workspace_id`）。
    pub fn workspace_tasks(&self, workspace_id: &str) -> rusqlite::Result<Vec<WorkspaceTask>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT t.id, t.created_at,
                    coalesce(lr.workspace_id, t.workspace_id) AS eff_ws_id,
                    coalesce(lr.workspace_root, w.root_path) AS eff_root,
                    count(r.id),
                    coalesce(max({}), 0),
                    w.root_volume, w.root_object
             FROM task t
             LEFT JOIN run lr ON lr.rowid = (
                 SELECT max(r2.rowid) FROM run r2 WHERE r2.task_id = t.id
             )
             JOIN workspace w ON w.id = coalesce(lr.workspace_id, t.workspace_id)
             LEFT JOIN run r ON r.task_id = t.id
             WHERE t.workspace_id = ?1
                OR EXISTS (SELECT 1 FROM run r0 WHERE r0.task_id = t.id AND r0.workspace_id = ?1)
             GROUP BY t.id ORDER BY t.created_at, t.rowid",
            run_unfinished("r")
        ))?;
        let mut tasks = stmt
            .query_map([workspace_id], workspace_task_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        self.populate_task_workspace_labels(&mut tasks)?;
        Ok(tasks)
    }

    /// 票 148：项目下全部 Task（跨 Workspace 汇总，每个 Task 只计一次），按受理时间。
    pub fn project_tasks(&self, project_id: &str) -> rusqlite::Result<Vec<WorkspaceTask>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT t.id, t.created_at,
                    coalesce(lr.workspace_id, t.workspace_id) AS eff_ws_id,
                    coalesce(lr.workspace_root, w.root_path) AS eff_root,
                    count(r.id),
                    coalesce(max({}), 0),
                    w.root_volume, w.root_object
             FROM task t
             LEFT JOIN run lr ON lr.rowid = (
                 SELECT max(r2.rowid) FROM run r2 WHERE r2.task_id = t.id
             )
             JOIN workspace w ON w.id = coalesce(lr.workspace_id, t.workspace_id)
             LEFT JOIN run r ON r.task_id = t.id
             WHERE t.project_id = ?1
             GROUP BY t.id ORDER BY t.created_at, t.rowid",
            run_unfinished("r")
        ))?;
        let mut tasks = stmt
            .query_map([project_id], workspace_task_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        self.populate_task_workspace_labels(&mut tasks)?;
        Ok(tasks)
    }

    fn populate_task_workspace_labels(&self, tasks: &mut [WorkspaceTask]) -> rusqlite::Result<()> {
        let mut stmt = self.conn.prepare(
            "SELECT r.workspace_root FROM run r WHERE r.task_id = ?1 ORDER BY r.rowid ASC",
        )?;
        for task in tasks {
            let roots: Vec<String> = stmt
                .query_map([&task.id], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            let mut labels = Vec::new();
            for root in roots {
                let label = super::terminals::workspace_label(&root);
                if !labels.contains(&label) {
                    labels.push(label);
                }
            }
            task.workspace_labels = labels;
        }
        Ok(())
    }
}

/// 单个 Verification 视图选中的 Task 与其最近一个 Run 的归属范围（票 148）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskRunScope {
    pub project_id: String,
    pub task_id: String,
    pub run_id: String,
    pub workspace_id: String,
    pub workspace_root: String,
    pub workspace_removed: bool,
}

fn task_run_scope(r: &rusqlite::Row<'_>) -> rusqlite::Result<TaskRunScope> {
    Ok(TaskRunScope {
        project_id: r.get(0)?,
        task_id: r.get(1)?,
        run_id: r.get(2)?,
        workspace_id: r.get(3)?,
        workspace_root: r.get(4)?,
        workspace_removed: r.get::<_, Option<i64>>(5)?.is_some(),
    })
}

fn workspace_task_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<WorkspaceTask> {
    Ok(WorkspaceTask {
        id: r.get(0)?,
        created_at: r.get(1)?,
        workspace_id: r.get(2)?,
        root: checkpoint_root(r, 3, 6)?,
        runs: r.get(4)?,
        active: r.get(5)?,
        workspace_labels: Vec::new(),
    })
}

/// [`CoreStore::workspace_tasks`] 与 [`CoreStore::project_tasks`] 的一行。
pub struct WorkspaceTask {
    pub id: String,
    pub created_at: i64,
    pub workspace_id: String,
    pub root: RegisteredRoot,
    pub runs: u32,
    pub active: bool,
    pub workspace_labels: Vec<String>,
}

fn latest(conn: &Connection, task_id: &str) -> rusqlite::Result<Option<VerificationPlan>> {
    conn.query_row(
        "SELECT id, task_id, version, origin, turn_id, item_key, reason, items, created_at
         FROM verification_plan WHERE task_id = ?1 ORDER BY version DESC LIMIT 1",
        [task_id],
        plan,
    )
    .optional()
}

fn insert(
    tx: &rusqlite::Transaction<'_>,
    task_id: &str,
    origin: PlanOrigin,
    items: &[PlanItem],
) -> rusqlite::Result<VerificationPlan> {
    let version = latest(tx, task_id)?.map_or(1, |p| p.version + 1);
    let plan = VerificationPlan {
        plan_id: uuid::Uuid::now_v7().to_string(),
        task_id: task_id.to_owned(),
        version,
        origin,
        created_at: now_millis(),
        items: items.to_vec(),
    };
    let (kind, turn, key, reason) = match &plan.origin {
        PlanOrigin::Discovered { turn_id } => ("discovered", turn_id.as_ref(), None, None),
        PlanOrigin::Adjusted { item_key, reason } => {
            ("adjusted", None, Some(item_key), Some(reason))
        }
    };
    tx.execute(
        "INSERT INTO verification_plan (id, task_id, version, origin, turn_id, item_key, reason, items, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            plan.plan_id,
            plan.task_id,
            plan.version,
            kind,
            turn,
            key,
            reason,
            json(&plan.items),
            plan.created_at,
        ],
    )?;
    Ok(plan)
}

fn plan(row: &rusqlite::Row<'_>) -> rusqlite::Result<VerificationPlan> {
    Ok(VerificationPlan {
        plan_id: row.get(0)?,
        task_id: row.get(1)?,
        version: row.get(2)?,
        origin: origin(row)?,
        created_at: row.get(8)?,
        items: column(row, 7)?,
    })
}

/// 计划版本的来源（列 3–6：来源、Turn、条目、理由）。
fn origin(row: &rusqlite::Row<'_>) -> rusqlite::Result<PlanOrigin> {
    let (kind, turn_id, item_key, reason): (
        String,
        Option<String>,
        Option<String>,
        Option<String>,
    ) = (row.get(3)?, row.get(4)?, row.get(5)?, row.get(6)?);
    Ok(match (kind.as_str(), turn_id, item_key, reason) {
        // 来源 Turn 已彻底清除时 turn_id 为空，仍是自动发现（票 130）。
        ("discovered", turn_id, ..) => PlanOrigin::Discovered { turn_id },
        // schema 的 CHECK 保证调整的条目与理由成对存在。
        (_, _, item_key, reason) => PlanOrigin::Adjusted {
            item_key: item_key.unwrap_or_default(),
            reason: reason.unwrap_or_default(),
        },
    })
}

/// JSON 列。
fn column<T: serde::de::DeserializeOwned>(
    row: &rusqlite::Row<'_>,
    at: usize,
) -> rusqlite::Result<T> {
    parsed(at, &row.get::<_, String>(at)?)
}

fn evidence(row: &rusqlite::Row<'_>) -> rusqlite::Result<CheckEvidence> {
    let (tool_call_id, run_id, plan_version, item_key, command, cwd) = identity(row)?;
    let (necessity, environment, inputs, unsaved, result) = recorded(row)?;
    let (output_blob, started_at, ended_at) = (row.get(14)?, row.get(15)?, row.get(16)?);
    let workspace_id: String = row.get(18)?;
    let workspace_root: String = row.get(19)?;
    let workspace_removed = row.get::<_, Option<i64>>(20)?.is_some();
    Ok(CheckEvidence {
        tool_call_id,
        run_id,
        workspace_id: Some(workspace_id),
        workspace_label: Some(super::terminals::workspace_label(&workspace_root)),
        workspace_removed: Some(workspace_removed),
        plan_version,
        item_key,
        necessity,
        command,
        cwd,
        environment,
        inputs,
        unsaved,
        execution: execution(row)?,
        output_blob,
        started_at,
        ended_at,
        result,
    })
}

type Recorded = (
    Necessity,
    CheckEnvironment,
    InputManifest,
    Vec<String>,
    CheckResult,
);

/// 检查时记下的内容（列 4、7–9、17：必需性、环境、被测输入、未保存缓冲、结果）。
fn recorded(row: &rusqlite::Row<'_>) -> rusqlite::Result<Recorded> {
    Ok((
        parse_enum(&row.get::<_, String>(4)?)?,
        column(row, 7)?,
        column(row, 8)?,
        column(row, 9)?,
        column(row, 17)?,
    ))
}

type Identity = (String, String, u32, String, String, String);

/// 证据的身份与对象（列 0–3、5–6：ToolCall、Run、计划版本、条目、命令、cwd）。
fn identity(row: &rusqlite::Row<'_>) -> rusqlite::Result<Identity> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(5)?,
        row.get(6)?,
    ))
}

/// ToolCall 的执行事实（列 10–13：状态、退出码、信号、说明）；仍在运行的记为未知。
fn execution(row: &rusqlite::Row<'_>) -> rusqlite::Result<CheckExecution> {
    let (state, exit_code, signal, detail): (String, Option<i32>, Option<i32>, Option<String>) =
        (row.get(10)?, row.get(11)?, row.get(12)?, row.get(13)?);
    let detail = detail.unwrap_or_default();
    Ok(match (state.as_str(), exit_code) {
        ("exited", Some(exit_code)) => CheckExecution::Exited { exit_code, signal },
        ("notStarted", _) => CheckExecution::NotStarted { detail },
        _ => CheckExecution::Unknown { detail },
    })
}

mod decisions;

#[cfg(test)]
mod tests;
