//! 多项目核心库存储（票 142；规格 141 §1.1、§1.2、Q1／Q2／Q6）：
//! - 以 `current_project`＋`project.active_workspace_id` 作为工作台当前状态的唯一事实来源；
//! - 按真实路径＋`(root_volume, root_object)`（仅匹配 `removed_at IS NULL`）复用活动或已归档项目；
//! - 归档前复用 `run_unfinished`、`OPEN_RUN_PAUSES`、`ACTIVE_TERMINAL_INSTANCE` 核查在途执行资源，确认后归档且不中断执行；
//! - 按 `project_id` 持久化与读回编辑器标签布局。

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::Path;

use durio_platform::DirectoryIdentity;
use durio_protocol::app::{
    Project, ProjectActiveResource, ProjectActiveResourceKind, ProjectTab, ProjectTabLayout,
    SaveProjectTabs, Workspace,
};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use super::cleanup::OPEN_RUN_PAUSES;
use super::recovery::ACTIVE_TERMINAL_INSTANCE;
use super::runs::run_unfinished;
use super::{CoreStore, identity_columns, recorded_identity, workspace_row};
use crate::shared::now_millis;
use crate::workspace::WorkspaceRoot;

const DEFAULT_PROJECT_NAME: &str = "未命名项目";
const MAX_PROJECT_NAME_CHARS: usize = 200;
const MAX_RESOURCE_LABEL_CHARS: usize = 80;

/// 一次 `open_workspace` 事务的持久结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenedWorkspace {
    pub workspace: Workspace,
    pub project: Project,
    pub reused: bool,
    /// 打开前当前项目是另一个项目，且本次切换到了本 Workspace 所属项目。
    pub switched_project: bool,
    /// 命中已归档项目并自动取消归档（Q2 裁定）。
    pub unarchived: bool,
}

/// 已登记 Workspace 及其记录的目录身份（旧记录为 None）。
pub type RegisteredWorkspace = (Workspace, Option<DirectoryIdentity>);

/// 项目元数据及其下全部未移除 Workspace 的登记身份（纯核心库事实，不含磁盘核对）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectRecord {
    pub project: Project,
    pub workspaces: Vec<RegisteredWorkspace>,
}

/// 归档项目在核心库层的结果；宿主随后把 `current_project` 附加上目录核对结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveStored {
    NeedsConfirmation {
        project: Project,
        active_resources: Vec<ProjectActiveResource>,
    },
    Archived {
        project: Project,
        active_resources: Vec<ProjectActiveResource>,
        current_project: Option<ProjectRecord>,
    },
}

/// 多项目核心库操作的边界错误。
#[derive(Debug)]
pub enum ProjectError {
    NotFound(String),
    Archived(String),
    InvalidName(String),
    InvalidTabs(String),
    Store(rusqlite::Error),
}

impl fmt::Display for ProjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(id) => write!(f, "找不到项目 {id}"),
            Self::Archived(detail) | Self::InvalidName(detail) | Self::InvalidTabs(detail) => {
                f.write_str(detail)
            }
            Self::Store(error) => write!(f, "核心库读写失败：{error}"),
        }
    }
}

impl std::error::Error for ProjectError {}

impl From<rusqlite::Error> for ProjectError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Store(error)
    }
}

/// 从规范化路径提取默认项目名称（末级目录名，无法提取时回退「未命名项目」）。
pub(crate) fn default_project_name(root_path: &str) -> String {
    Path::new(root_path)
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty() && *name != "." && *name != "..")
        .unwrap_or(DEFAULT_PROJECT_NAME)
        .to_owned()
}

impl CoreStore {
    /// 「打开文件夹」的持久部分（票 49、票 142）：
    /// - 命中活动或已归档项目下的未移除 Workspace（按真实路径＋卷与对象身份）：切换到该项目并选中该 Workspace，
    ///   命中已归档项目时自动取消归档（Q2），不新建项目；
    /// - 未登记、旧记录无目录身份（`Unverified`）、路径被替换（`Replaced`）或原记录已软移除：
    ///   新建 Project＋首个 Workspace（新 `workspace.id`），并设为 `current_project`。
    ///
    /// 全部在一个事务里完成，失败时什么都不留下。
    pub fn open_workspace(&mut self, root: &WorkspaceRoot) -> rusqlite::Result<OpenedWorkspace> {
        let tx = self.conn.transaction()?;
        let previous = current_project_id(&tx)?;
        let (volume, object) = identity_columns(root.identity());
        let existing = tx
            .query_row(
                "SELECT id, project_id, root_path, registered_at FROM workspace
                 WHERE root_path = ?1 AND root_volume = ?2 AND root_object = ?3
                   AND removed_at IS NULL",
                params![root.path(), volume, object],
                workspace_row,
            )
            .optional()?;
        let now = next_opened_at(&tx)?;
        let opened = match existing {
            Some(found) => reuse_workspace(&tx, found, previous.as_deref(), now)?,
            None => create_project_workspace(&tx, root, now)?,
        };
        tx.commit()?;
        Ok(opened)
    }

    /// 当前打开的 Project 及其全部未移除 Workspace；尚未打开或已归档清空时为 None。
    pub fn current_project(&self) -> rusqlite::Result<Option<ProjectRecord>> {
        let Some(project_id) = current_project_id(&self.conn)? else {
            return Ok(None);
        };
        load_project_record(&self.conn, &project_id)
    }

    /// 项目列表：`include_archived` 为 false 时仅返回活动项目（置顶优先按置顶时间，其余按最近打开时间倒序）；
    /// 为 true 时活动项目在前、已归档项目按归档时间倒序排在其后。
    pub fn list_projects(&self, include_archived: bool) -> rusqlite::Result<Vec<ProjectRecord>> {
        let sql = if include_archived {
            "SELECT id, name, created_at, pinned_at, archived_at, last_opened_at, active_workspace_id
             FROM project
             ORDER BY (archived_at IS NOT NULL) ASC,
                      CASE WHEN archived_at IS NULL THEN (pinned_at IS NULL) ELSE 0 END ASC,
                      CASE WHEN archived_at IS NULL THEN pinned_at ELSE NULL END ASC,
                      CASE WHEN archived_at IS NULL THEN last_opened_at ELSE archived_at END DESC,
                      last_opened_at DESC,
                      rowid DESC"
        } else {
            "SELECT id, name, created_at, pinned_at, archived_at, last_opened_at, active_workspace_id
             FROM project
             WHERE archived_at IS NULL
             ORDER BY (pinned_at IS NULL) ASC, pinned_at ASC, last_opened_at DESC, rowid DESC"
        };
        let projects: Vec<Project> = self
            .conn
            .prepare(sql)?
            .query_map([], project_row)?
            .collect::<rusqlite::Result<_>>()?;
        let mut by_project = active_workspaces_by_project(&self.conn)?;
        Ok(projects
            .into_iter()
            .map(|project| {
                let workspaces = by_project.remove(&project.id).unwrap_or_default();
                ProjectRecord {
                    project,
                    workspaces,
                }
            })
            .collect())
    }

    /// 切换当前项目；只允许切换到活动项目（已归档项目须先恢复）。
    pub fn switch_project(&mut self, project_id: &str) -> Result<ProjectRecord, ProjectError> {
        let tx = self.conn.transaction()?;
        let project = require_project(&tx, project_id)?;
        if project.archived_at.is_some() {
            return Err(ProjectError::Archived(
                "该项目已归档，请先恢复后再切换".into(),
            ));
        }
        let now = next_opened_at(&tx)?;
        tx.execute(
            "UPDATE project SET last_opened_at = ?2 WHERE id = ?1",
            params![project_id, now],
        )?;
        set_current_project(&tx, project_id, now)?;
        let record = require_project_record(&tx, project_id)?;
        tx.commit()?;
        Ok(record)
    }

    /// 重命名项目（去除首尾空白；拒绝空名称、控制字符与超长名称）。
    pub fn rename_project(
        &mut self,
        project_id: &str,
        name: &str,
    ) -> Result<ProjectRecord, ProjectError> {
        let name = validate_project_name(name)?;
        let tx = self.conn.transaction()?;
        let changed = tx.execute(
            "UPDATE project SET name = ?2 WHERE id = ?1",
            params![project_id, name],
        )?;
        if changed == 0 {
            return Err(ProjectError::NotFound(project_id.to_owned()));
        }
        let record = require_project_record(&tx, project_id)?;
        tx.commit()?;
        Ok(record)
    }

    /// 置顶或取消置顶项目；已置顶再次置顶保持原置顶时刻，已归档项目不可置顶。
    pub fn pin_project(
        &mut self,
        project_id: &str,
        pinned: bool,
    ) -> Result<ProjectRecord, ProjectError> {
        let tx = self.conn.transaction()?;
        let project = require_project(&tx, project_id)?;
        if pinned {
            if project.archived_at.is_some() {
                return Err(ProjectError::Archived(
                    "已归档的项目不能置顶，请先恢复".into(),
                ));
            }
            if project.pinned_at.is_none() {
                let pinned_at = next_pinned_at(&tx)?;
                tx.execute(
                    "UPDATE project SET pinned_at = ?2 WHERE id = ?1",
                    params![project_id, pinned_at],
                )?;
            }
        } else {
            tx.execute(
                "UPDATE project SET pinned_at = NULL WHERE id = ?1",
                [project_id],
            )?;
        }
        let record = require_project_record(&tx, project_id)?;
        tx.commit()?;
        Ok(record)
    }

    /// 查询项目下此刻仍在活动的执行资源（进行中／暂停 Run、运行中或收束未决的终端与后台作业）。
    #[cfg(test)]
    pub fn project_active_resources(
        &self,
        project_id: &str,
    ) -> rusqlite::Result<Vec<ProjectActiveResource>> {
        active_resources_in(&self.conn, project_id)
    }

    /// 归档项目（Q6 裁定）：
    /// - 在同一事务内核查活跃执行资源；存在活跃资源且 `confirmed == false` 时不写入 `archived_at`，返回确认清单；
    /// - 无活跃资源或 `confirmed == true` 时写入 `archived_at` 且绝不中断在途执行；
    /// - 若归档的是当前项目，自动切至最近活动项目（无则清空 `current_project`）。
    pub fn archive_project(
        &mut self,
        project_id: &str,
        confirmed: bool,
    ) -> Result<ArchiveStored, ProjectError> {
        let tx = self.conn.transaction()?;
        let project = require_project(&tx, project_id)?;
        let active_resources = active_resources_in(&tx, project_id)?;
        if project.archived_at.is_some() {
            let current_project = current_project_in(&tx)?;
            tx.commit()?;
            return Ok(ArchiveStored::Archived {
                project,
                active_resources,
                current_project,
            });
        }
        if !confirmed && !active_resources.is_empty() {
            tx.commit()?;
            return Ok(ArchiveStored::NeedsConfirmation {
                project,
                active_resources,
            });
        }
        let archived_at = next_archived_at(&tx)?;
        tx.execute(
            "UPDATE project SET archived_at = ?2 WHERE id = ?1",
            params![project_id, archived_at],
        )?;
        if current_project_id(&tx)?.as_deref() == Some(project_id) {
            switch_after_archive(&tx)?;
        }
        let updated = require_project(&tx, project_id)?;
        let current_project = current_project_in(&tx)?;
        tx.commit()?;
        Ok(ArchiveStored::Archived {
            project: updated,
            active_resources,
            current_project,
        })
    }

    /// 取消归档，将项目恢复至活动列表（不抢占当前项目）。
    pub fn unarchive_project(&mut self, project_id: &str) -> Result<ProjectRecord, ProjectError> {
        let tx = self.conn.transaction()?;
        require_project(&tx, project_id)?;
        tx.execute(
            "UPDATE project SET archived_at = NULL WHERE id = ?1",
            [project_id],
        )?;
        let record = require_project_record(&tx, project_id)?;
        tx.commit()?;
        Ok(record)
    }

    /// 持久化一个项目的编辑器标签布局（仅路径、所属 Workspace 与激活键；未保存内容由 `buffer_draft` 负责）。
    pub fn save_project_tabs(
        &mut self,
        request: &SaveProjectTabs,
    ) -> Result<ProjectTabLayout, ProjectError> {
        let tx = self.conn.transaction()?;
        require_project(&tx, &request.project_id)?;
        validate_tabs(&tx, request)?;
        let tabs_json = serde_json::to_string(&request.tabs).expect("标签布局可序列化");
        let updated_at = now_millis();
        tx.execute(
            "INSERT INTO project_tab_layout (project_id, tabs_json, active_key, updated_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (project_id) DO UPDATE SET
                 tabs_json = excluded.tabs_json,
                 active_key = excluded.active_key,
                 updated_at = excluded.updated_at",
            params![
                request.project_id,
                tabs_json,
                request.active_key,
                updated_at
            ],
        )?;
        tx.commit()?;
        Ok(ProjectTabLayout {
            project_id: request.project_id.clone(),
            tabs: request.tabs.clone(),
            active_key: request.active_key.clone(),
            updated_at,
        })
    }

    /// 读取一个项目已保存的编辑器标签布局；尚未保存过时为 None。
    pub fn project_tabs(&self, project_id: &str) -> rusqlite::Result<Option<ProjectTabLayout>> {
        self.conn
            .query_row(
                "SELECT project_id, tabs_json, active_key, updated_at
                 FROM project_tab_layout WHERE project_id = ?1",
                [project_id],
                |row| {
                    let raw: String = row.get(1)?;
                    let tabs: Vec<ProjectTab> = serde_json::from_str(&raw).map_err(|error| {
                        rusqlite::Error::FromSqlConversionFailure(
                            1,
                            rusqlite::types::Type::Text,
                            Box::new(error),
                        )
                    })?;
                    Ok(ProjectTabLayout {
                        project_id: row.get(0)?,
                        tabs,
                        active_key: row.get(2)?,
                        updated_at: row.get(3)?,
                    })
                },
            )
            .optional()
    }
}

fn reuse_workspace(
    tx: &Transaction<'_>,
    found: Workspace,
    previous_project: Option<&str>,
    now: i64,
) -> rusqlite::Result<OpenedWorkspace> {
    let before = load_project(tx, &found.project_id)?
        .expect("workspace.project_id 外键保证所属 Project 存在");
    let unarchived = before.archived_at.is_some();
    let switched_project = previous_project.is_some_and(|prev| prev != found.project_id);
    tx.execute(
        "UPDATE project
         SET archived_at = NULL, active_workspace_id = ?2, last_opened_at = ?3
         WHERE id = ?1",
        params![found.project_id, found.id, now],
    )?;
    set_current_project(tx, &found.project_id, now)?;
    let project = load_project(tx, &found.project_id)?.expect("刚刚更新的 Project 存在");
    Ok(OpenedWorkspace {
        workspace: found,
        project,
        reused: true,
        switched_project,
        unarchived,
    })
}

fn create_project_workspace(
    tx: &Transaction<'_>,
    root: &WorkspaceRoot,
    now: i64,
) -> rusqlite::Result<OpenedWorkspace> {
    let project_id = uuid::Uuid::now_v7().to_string();
    let workspace_id = uuid::Uuid::now_v7().to_string();
    let name = default_project_name(root.path());
    let (volume, object) = identity_columns(root.identity());
    tx.execute(
        "INSERT INTO project (id, created_at, name, last_opened_at)
         VALUES (?1, ?2, ?3, ?4)",
        params![project_id, now, name, now],
    )?;
    tx.execute(
        "INSERT INTO workspace (id, project_id, root_path, registered_at, root_volume, root_object)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![workspace_id, project_id, root.path(), now, volume, object],
    )?;
    tx.execute(
        "UPDATE project SET active_workspace_id = ?2 WHERE id = ?1",
        params![project_id, workspace_id],
    )?;
    set_current_project(tx, &project_id, now)?;
    let workspace = Workspace {
        id: workspace_id.clone(),
        project_id: project_id.clone(),
        root_path: root.path().to_owned(),
        registered_at: now,
    };
    let project = Project {
        id: project_id,
        name,
        created_at: now,
        pinned_at: None,
        archived_at: None,
        last_opened_at: now,
        active_workspace_id: Some(workspace_id),
    };
    Ok(OpenedWorkspace {
        workspace,
        project,
        reused: false,
        switched_project: false,
        unarchived: false,
    })
}

fn switch_after_archive(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    let next: Option<String> = tx
        .query_row(
            "SELECT id FROM project
             WHERE archived_at IS NULL
             ORDER BY last_opened_at DESC, rowid DESC
             LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()?;
    match next {
        Some(next_id) => {
            let now = next_opened_at(tx)?;
            tx.execute(
                "UPDATE project SET last_opened_at = ?2 WHERE id = ?1",
                params![next_id, now],
            )?;
            set_current_project(tx, &next_id, now)
        }
        None => {
            tx.execute("DELETE FROM current_project WHERE id = 1", [])?;
            Ok(())
        }
    }
}

fn set_current_project(
    conn: &Connection,
    project_id: &str,
    opened_at: i64,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO current_project (id, project_id, opened_at) VALUES (1, ?1, ?2)
         ON CONFLICT (id) DO UPDATE SET
             project_id = excluded.project_id,
             opened_at = excluded.opened_at",
        params![project_id, opened_at],
    )?;
    Ok(())
}

fn current_project_id(conn: &Connection) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT project_id FROM current_project WHERE id = 1",
        [],
        |row| row.get(0),
    )
    .optional()
}

fn current_project_in(conn: &Connection) -> rusqlite::Result<Option<ProjectRecord>> {
    let Some(project_id) = current_project_id(conn)? else {
        return Ok(None);
    };
    load_project_record(conn, &project_id)
}

fn next_opened_at(conn: &Connection) -> rusqlite::Result<i64> {
    monotonic_timestamp(conn, "SELECT coalesce(max(last_opened_at), 0) FROM project")
}

fn next_pinned_at(conn: &Connection) -> rusqlite::Result<i64> {
    monotonic_timestamp(
        conn,
        "SELECT coalesce(max(pinned_at), 0) FROM project WHERE pinned_at IS NOT NULL",
    )
}

fn next_archived_at(conn: &Connection) -> rusqlite::Result<i64> {
    monotonic_timestamp(
        conn,
        "SELECT coalesce(max(archived_at), 0) FROM project WHERE archived_at IS NOT NULL",
    )
}

fn monotonic_timestamp(conn: &Connection, max_sql: &str) -> rusqlite::Result<i64> {
    let latest: i64 = conn.query_row(max_sql, [], |row| row.get(0))?;
    Ok(now_millis().max(latest + 1))
}

fn project_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Project> {
    Ok(Project {
        id: row.get(0)?,
        name: row.get(1)?,
        created_at: row.get(2)?,
        pinned_at: row.get(3)?,
        archived_at: row.get(4)?,
        last_opened_at: row.get(5)?,
        active_workspace_id: row.get(6)?,
    })
}

fn load_project(conn: &Connection, project_id: &str) -> rusqlite::Result<Option<Project>> {
    conn.query_row(
        "SELECT id, name, created_at, pinned_at, archived_at, last_opened_at, active_workspace_id
         FROM project WHERE id = ?1",
        [project_id],
        project_row,
    )
    .optional()
}

fn require_project(conn: &Connection, project_id: &str) -> Result<Project, ProjectError> {
    load_project(conn, project_id)?.ok_or_else(|| ProjectError::NotFound(project_id.to_owned()))
}

fn load_project_record(
    conn: &Connection,
    project_id: &str,
) -> rusqlite::Result<Option<ProjectRecord>> {
    let Some(project) = load_project(conn, project_id)? else {
        return Ok(None);
    };
    let workspaces = project_active_workspaces(conn, project_id)?;
    Ok(Some(ProjectRecord {
        project,
        workspaces,
    }))
}

fn require_project_record(
    conn: &Connection,
    project_id: &str,
) -> Result<ProjectRecord, ProjectError> {
    load_project_record(conn, project_id)?
        .ok_or_else(|| ProjectError::NotFound(project_id.to_owned()))
}

fn project_active_workspaces(
    conn: &Connection,
    project_id: &str,
) -> rusqlite::Result<Vec<RegisteredWorkspace>> {
    conn.prepare(
        "SELECT id, project_id, root_path, registered_at, root_volume, root_object
         FROM workspace
         WHERE project_id = ?1 AND removed_at IS NULL
         ORDER BY rowid ASC",
    )?
    .query_map([project_id], |row| {
        Ok((workspace_row(row)?, recorded_identity(row, 4)?))
    })?
    .collect()
}

fn active_workspaces_by_project(
    conn: &Connection,
) -> rusqlite::Result<HashMap<String, Vec<RegisteredWorkspace>>> {
    let mut statement = conn.prepare(
        "SELECT id, project_id, root_path, registered_at, root_volume, root_object
         FROM workspace
         WHERE removed_at IS NULL
         ORDER BY rowid ASC",
    )?;
    let mut rows = statement.query([])?;
    let mut grouped: HashMap<String, Vec<RegisteredWorkspace>> = HashMap::new();
    while let Some(row) = rows.next()? {
        let workspace = workspace_row(row)?;
        let identity = recorded_identity(row, 4)?;
        grouped
            .entry(workspace.project_id.clone())
            .or_default()
            .push((workspace, identity));
    }
    Ok(grouped)
}

/// 核查项目下仍在活动的 Run（进行中／暂停）、终端与后台作业，复用既有唯一 SQL 谓词。
fn active_resources_in(
    conn: &Connection,
    project_id: &str,
) -> rusqlite::Result<Vec<ProjectActiveResource>> {
    let mut resources = active_runs_in(conn, project_id)?;
    resources.extend(active_terminals_in(conn, project_id)?);
    Ok(resources)
}

fn active_runs_in(
    conn: &Connection,
    project_id: &str,
) -> rusqlite::Result<Vec<ProjectActiveResource>> {
    let unfinished = run_unfinished("r");
    let sql = format!(
        "WITH paused(run_id) AS ({OPEN_RUN_PAUSES})
         SELECT r.id, r.workspace_id, r.workspace_root, t.input, r.status,
                p.run_id IS NOT NULL AS is_paused
         FROM run r
         JOIN turn t ON t.id = r.turn_id
         LEFT JOIN paused p ON p.run_id = r.id
         WHERE r.project_id = ?1 AND ({unfinished} OR p.run_id IS NOT NULL)
         ORDER BY r.rowid ASC"
    );
    conn.prepare(&sql)?
        .query_map([project_id], |row| {
            let input: String = row.get(3)?;
            let status: String = row.get(4)?;
            let paused: bool = row.get(5)?;
            let (kind, detail) = if paused {
                (
                    ProjectActiveResourceKind::PausedRun,
                    "执行已暂停，归档不会停止该执行",
                )
            } else if status == "accepted" {
                (
                    ProjectActiveResourceKind::Run,
                    "执行已受理，归档不会停止该执行",
                )
            } else {
                (
                    ProjectActiveResourceKind::Run,
                    "执行进行中，归档不会停止该执行",
                )
            };
            Ok(ProjectActiveResource {
                kind,
                id: row.get(0)?,
                workspace_id: row.get(1)?,
                workspace_root: row.get(2)?,
                label: compact_label(&input, "执行任务"),
                detail: detail.to_owned(),
            })
        })?
        .collect()
}

fn active_terminals_in(
    conn: &Connection,
    project_id: &str,
) -> rusqlite::Result<Vec<ProjectActiveResource>> {
    let sql = format!(
        "SELECT i.id, s.workspace_id, w.root_path, s.command, i.ended_at IS NOT NULL, j.id
         FROM terminal_instance i
         JOIN terminal_session s ON s.id = i.session_id
         JOIN workspace w ON w.id = s.workspace_id
         LEFT JOIN background_job j ON j.instance_id = i.id
         WHERE w.project_id = ?1 AND ({ACTIVE_TERMINAL_INSTANCE})
         ORDER BY s.created_at ASC, s.rowid ASC, i.seq ASC"
    );
    conn.prepare(&sql)?
        .query_map([project_id], |row| {
            let instance_id: String = row.get(0)?;
            let command: String = row.get(3)?;
            let ended: bool = row.get(4)?;
            let job_id: Option<String> = row.get(5)?;
            let (kind, id, label, detail) = match job_id {
                Some(job_id) => (
                    ProjectActiveResourceKind::BackgroundJob,
                    job_id,
                    format!("后台作业：{}", compact_label(&command, "后台作业")),
                    if ended {
                        "后台作业进程收束尚未确认，归档不会停止该作业"
                    } else {
                        "后台作业运行中，归档不会停止该作业"
                    },
                ),
                None => (
                    ProjectActiveResourceKind::Terminal,
                    instance_id,
                    format!("终端：{}", compact_label(&command, "终端")),
                    if ended {
                        "终端进程收束尚未确认，归档不会停止该终端"
                    } else {
                        "终端运行中，归档不会停止该终端"
                    },
                ),
            };
            Ok(ProjectActiveResource {
                kind,
                id,
                workspace_id: row.get(1)?,
                workspace_root: row.get(2)?,
                label,
                detail: detail.to_owned(),
            })
        })?
        .collect()
}

fn compact_label(text: &str, fallback: &str) -> String {
    let first_line = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or(fallback);
    let mut chars = first_line.chars();
    let head: String = chars.by_ref().take(MAX_RESOURCE_LABEL_CHARS).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}

fn validate_project_name(raw: &str) -> Result<String, ProjectError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ProjectError::InvalidName("项目名称不能为空".into()));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(ProjectError::InvalidName("项目名称不能包含控制字符".into()));
    }
    if trimmed.chars().count() > MAX_PROJECT_NAME_CHARS {
        return Err(ProjectError::InvalidName(format!(
            "项目名称不能超过 {MAX_PROJECT_NAME_CHARS} 个字符"
        )));
    }
    Ok(trimmed.to_owned())
}

fn validate_tabs(tx: &Transaction<'_>, request: &SaveProjectTabs) -> Result<(), ProjectError> {
    let mut keys = HashSet::with_capacity(request.tabs.len());
    for tab in &request.tabs {
        if tab.key.trim().is_empty() || tab.path.trim().is_empty() {
            return Err(ProjectError::InvalidTabs("标签键与路径不能为空".into()));
        }
        if !keys.insert(tab.key.as_str()) {
            return Err(ProjectError::InvalidTabs(format!(
                "标签列表中存在重复的键：{}",
                tab.key
            )));
        }
        if let Some(workspace_id) = &tab.workspace_id {
            let belongs: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM workspace WHERE id = ?1 AND project_id = ?2)",
                params![workspace_id, request.project_id],
                |row| row.get(0),
            )?;
            if !belongs {
                return Err(ProjectError::InvalidTabs(format!(
                    "标签引用的 Workspace {workspace_id} 不属于项目 {}",
                    request.project_id
                )));
            }
        }
    }
    if let Some(active) = &request.active_key
        && !keys.contains(active.as_str())
    {
        return Err(ProjectError::InvalidTabs(format!(
            "激活标签键 {active} 不在标签列表中"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
