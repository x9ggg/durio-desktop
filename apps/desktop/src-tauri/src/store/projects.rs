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
    DirectoryState, ExecutionBlocker, Project, ProjectActiveResource, ProjectActiveResourceKind,
    ProjectTab, ProjectTabLayout, RelocationBatchContinuity, SaveProjectTabs, Workspace,
    WorkspaceRelocationState,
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

/// Run 受理前读取的目标 Workspace 与同项目活动兄弟 Workspace（票 148）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunTargetWorkspace {
    pub workspace: Workspace,
    pub identity: Option<DirectoryIdentity>,
    pub instructions_disabled: bool,
    pub siblings: Vec<RegisteredWorkspace>,
}

/// 核查 Run 目标 Workspace 在核心库中的资格（票 148）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunTargetLookup {
    Ready(RunTargetWorkspace),
    Removed,
    NotFound,
}

/// 项目内一个未移除 Workspace 的核心库记录（含活动标记、说明文件开关与重新定位连续性，不含磁盘核对；票 145）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredProjectWorkspace {
    pub workspace: Workspace,
    pub identity: Option<DirectoryIdentity>,
    pub active: bool,
    pub instructions_disabled: bool,
    pub relocation: Option<WorkspaceRelocationState>,
}

/// 向既有项目添加工作目录在核心库层的结果（票 145）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddWorkspaceStored {
    Added {
        workspace: Workspace,
        project: ProjectRecord,
        became_active: bool,
    },
    AlreadyInProject {
        workspace: Workspace,
        project: ProjectRecord,
    },
    BelongsToOtherProject {
        workspace: Workspace,
        owner_project: Project,
    },
    ProjectNotFound,
    ProjectArchived(Project),
}

/// 重新定位前从核心库核查目标 Workspace 的资格（票 145）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelocateTarget {
    Ready {
        workspace: Workspace,
        recorded: Option<DirectoryIdentity>,
    },
    NotFound,
    Removed,
    ProjectArchived(Project),
}

/// 重新定位预演在核心库层的核查结果（票 145）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelocatePreviewStored {
    Ready {
        workspace: Workspace,
        recorded: Option<DirectoryIdentity>,
        historical_batch_count: u64,
    },
    NotFound,
    Removed,
    ProjectArchived(Project),
    AlreadyRegistered {
        workspace: Workspace,
        owner_project: Project,
    },
}

/// 重新定位确认在核心库层的提交结果（票 145）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelocateCommitStored {
    Relocated {
        workspace: Workspace,
        old_path: String,
        same_directory_object: bool,
        relocation: WorkspaceRelocationState,
    },
    NotFound,
    Removed,
    ProjectArchived(Project),
    AlreadyRegistered {
        workspace: Workspace,
        owner_project: Project,
    },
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

/// 从项目软移除 Workspace 在核心库层的结果（票 149、Q6 裁定）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoveWorkspaceStored {
    Removed {
        workspace: Workspace,
        removed_at: i64,
        project: Box<ProjectRecord>,
        deleted_drafts: u64,
    },
    WorkspaceNotFound,
    AlreadyRemoved,
    ActiveExecutions(Vec<ExecutionBlocker>),
}

/// 多项目核心库操作的边界错误。
#[derive(Debug)]
pub enum ProjectError {
    NotFound(String),
    Archived(String),
    WorkspaceRemoved(String),
    InvalidName(String),
    InvalidTabs(String),
    Store(rusqlite::Error),
}

impl fmt::Display for ProjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(id) => write!(f, "找不到项目 {id}"),
            Self::Archived(detail)
            | Self::WorkspaceRemoved(detail)
            | Self::InvalidName(detail)
            | Self::InvalidTabs(detail) => f.write_str(detail),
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
        let existing = find_active_workspace_by_identity(&tx, root.path(), &volume, object)?;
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

    /// 切换项目内当前选定的工作目录（`active_workspace_id`；票 141 §1.1、票 147）：
    /// 拒绝未知、已软移除或归属已归档项目的 Workspace，不中断任何在途执行。
    pub fn set_active_workspace(
        &mut self,
        workspace_id: &str,
    ) -> Result<ProjectRecord, ProjectError> {
        let tx = self.conn.transaction()?;
        let found: Option<(String, Option<i64>)> = tx
            .query_row(
                "SELECT project_id, removed_at FROM workspace WHERE id = ?1",
                [workspace_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let project_id = match found {
            None => return Err(ProjectError::NotFound(format!("Workspace {workspace_id}"))),
            Some((_, Some(_))) => {
                return Err(ProjectError::WorkspaceRemoved(
                    "该工作目录已从项目移除，不能设为当前工作目录".into(),
                ));
            }
            Some((project_id, None)) => project_id,
        };
        let project = require_project(&tx, &project_id)?;
        if project.archived_at.is_some() {
            return Err(ProjectError::Archived(
                "该项目已归档，请先恢复后再切换工作目录".into(),
            ));
        }
        tx.execute(
            "UPDATE project SET active_workspace_id = ?2 WHERE id = ?1",
            params![project_id, workspace_id],
        )?;
        let record = require_project_record(&tx, &project_id)?;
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
        super::fts::upsert_project_title(&tx, project_id, &name, now_millis())?;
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

    /// 按显式 `workspace_id` 读取未移除 Workspace 及其登记目录身份（票 145 多根解析原语）。
    pub fn registered_workspace(
        &self,
        workspace_id: &str,
    ) -> rusqlite::Result<Option<RegisteredWorkspace>> {
        self.conn
            .query_row(
                "SELECT id, project_id, root_path, registered_at, root_volume, root_object
                 FROM workspace
                 WHERE id = ?1 AND removed_at IS NULL",
                [workspace_id],
                |row| Ok((workspace_row(row)?, recorded_identity(row, 4)?)),
            )
            .optional()
    }

    /// 按 Workspace 切换 `AGENTS.md`/`CLAUDE.md` 说明文件加载开关（票 148；`enabled == true` 表示加载，
    /// 对应 `instructions_disabled = 0`；`enabled == false` 表示关闭，对应 `instructions_disabled = 1`）。
    /// 不存在或已软移除的 Workspace 明确拒绝，不修改任何记录。
    pub fn set_workspace_instructions_enabled(
        &mut self,
        workspace_id: &str,
        enabled: bool,
    ) -> Result<StoredProjectWorkspace, ProjectError> {
        let tx = self.conn.transaction()?;
        let found: Option<(String, Option<i64>)> = tx
            .query_row(
                "SELECT project_id, removed_at FROM workspace WHERE id = ?1",
                [workspace_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let project_id = match found {
            None => return Err(ProjectError::NotFound(format!("Workspace {workspace_id}"))),
            Some((_, Some(_))) => {
                return Err(ProjectError::WorkspaceRemoved(
                    "该工作目录已从项目移除，不能修改说明文件加载设置".into(),
                ));
            }
            Some((project_id, None)) => project_id,
        };
        let disabled: i64 = if enabled { 0 } else { 1 };
        tx.execute(
            "UPDATE workspace SET instructions_disabled = ?2 WHERE id = ?1 AND removed_at IS NULL",
            params![workspace_id, disabled],
        )?;
        let active_id: Option<String> = tx
            .query_row(
                "SELECT active_workspace_id FROM project WHERE id = ?1",
                [&project_id],
                |row| row.get(0),
            )
            .optional()?
            .flatten();
        let stored = tx.query_row(
            "SELECT w.id, w.project_id, w.root_path, w.registered_at,
                    w.root_volume, w.root_object,
                    w.instructions_disabled, w.relocated_at, w.identity_changed_at,
                    (SELECT count(*) FROM change_batch b
                     WHERE b.workspace_id = w.id AND b.relocation_identity_broken = 1)
             FROM workspace w
             WHERE w.id = ?1 AND w.removed_at IS NULL",
            [workspace_id],
            |row| {
                let workspace = workspace_row(row)?;
                let identity = recorded_identity(row, 4)?;
                let instructions_disabled: bool = row.get(6)?;
                let relocated_at: Option<i64> = row.get(7)?;
                let identity_changed_at: Option<i64> = row.get(8)?;
                let read_only_batch_count: i64 = row.get(9)?;
                let active = active_id.as_deref() == Some(workspace.id.as_str());
                Ok(StoredProjectWorkspace {
                    workspace,
                    identity,
                    active,
                    instructions_disabled,
                    relocation: relocation_state(
                        relocated_at,
                        identity_changed_at,
                        read_only_batch_count,
                    ),
                })
            },
        )?;
        tx.commit()?;
        Ok(stored)
    }

    /// 查询 Run 目标 Workspace 及其同项目其他未移除兄弟 Workspace（票 148）。
    pub fn run_target_workspace(&self, workspace_id: &str) -> rusqlite::Result<RunTargetLookup> {
        let row: Option<(Workspace, Option<DirectoryIdentity>, Option<i64>, bool)> = self
            .conn
            .query_row(
                "SELECT id, project_id, root_path, registered_at, root_volume, root_object,
                        removed_at, instructions_disabled
                 FROM workspace WHERE id = ?1",
                [workspace_id],
                |row| {
                    Ok((
                        workspace_row(row)?,
                        recorded_identity(row, 4)?,
                        row.get(6)?,
                        row.get(7)?,
                    ))
                },
            )
            .optional()?;
        let Some((workspace, identity, removed_at, instructions_disabled)) = row else {
            return Ok(RunTargetLookup::NotFound);
        };
        if removed_at.is_some() {
            return Ok(RunTargetLookup::Removed);
        }
        let siblings = self
            .conn
            .prepare(
                "SELECT id, project_id, root_path, registered_at, root_volume, root_object
                 FROM workspace
                 WHERE project_id = ?1 AND id <> ?2 AND removed_at IS NULL
                 ORDER BY rowid ASC",
            )?
            .query_map(params![workspace.project_id, workspace.id], |row| {
                Ok((workspace_row(row)?, recorded_identity(row, 4)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(RunTargetLookup::Ready(RunTargetWorkspace {
            workspace,
            identity,
            instructions_disabled,
            siblings,
        }))
    }

    /// 列出指定项目下全部未移除的 Workspace 及其活动状态、说明文件开关与重新定位连续性（票 145）。
    pub fn project_workspaces(
        &self,
        project_id: &str,
    ) -> Result<Vec<StoredProjectWorkspace>, ProjectError> {
        let project = require_project(&self.conn, project_id)?;
        let active_id = project.active_workspace_id.as_deref();
        let rows = self
            .conn
            .prepare(
                "SELECT w.id, w.project_id, w.root_path, w.registered_at,
                        w.root_volume, w.root_object,
                        w.instructions_disabled, w.relocated_at, w.identity_changed_at,
                        (SELECT count(*) FROM change_batch b
                         WHERE b.workspace_id = w.id AND b.relocation_identity_broken = 1)
                 FROM workspace w
                 WHERE w.project_id = ?1 AND w.removed_at IS NULL
                 ORDER BY w.rowid ASC",
            )?
            .query_map([project_id], |row| {
                let workspace = workspace_row(row)?;
                let identity = recorded_identity(row, 4)?;
                let instructions_disabled: bool = row.get(6)?;
                let relocated_at: Option<i64> = row.get(7)?;
                let identity_changed_at: Option<i64> = row.get(8)?;
                let read_only_batch_count: i64 = row.get(9)?;
                let active = active_id.is_some_and(|id| id == workspace.id);
                Ok(StoredProjectWorkspace {
                    workspace,
                    identity,
                    active,
                    instructions_disabled,
                    relocation: relocation_state(
                        relocated_at,
                        identity_changed_at,
                        read_only_batch_count,
                    ),
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// 查询指定 Workspace 的重新定位连续性状态（票 145、Q3 裁定）。
    #[cfg(test)]
    pub fn workspace_relocation(
        &self,
        workspace_id: &str,
    ) -> rusqlite::Result<Option<WorkspaceRelocationState>> {
        workspace_relocation_in(&self.conn, workspace_id)
    }

    /// 查询指定 Change Batch 是否因重新定位到不同目录对象而标记为只读审阅、禁止自动写回恢复（票 145、Q3 裁定）。
    /// 批次不存在时返回 `Ok(None)`。
    #[cfg(test)]
    pub fn batch_relocation_identity_broken(
        &self,
        batch_id: &str,
    ) -> rusqlite::Result<Option<bool>> {
        self.conn
            .query_row(
                "SELECT relocation_identity_broken != 0 FROM change_batch WHERE id = ?1",
                [batch_id],
                |row| row.get(0),
            )
            .optional()
    }

    /// 打开系统目录面板前核查目标项目是否存在且未归档（票 145）。
    pub fn check_project_accepts_workspace(
        &self,
        project_id: &str,
    ) -> rusqlite::Result<Option<AddWorkspaceStored>> {
        Ok(match load_project(&self.conn, project_id)? {
            None => Some(AddWorkspaceStored::ProjectNotFound),
            Some(project) if project.archived_at.is_some() => {
                Some(AddWorkspaceStored::ProjectArchived(project))
            }
            Some(_) => None,
        })
    }

    /// 向既有活动项目添加工作目录（票 145、规格 141 §2.1）：
    /// - 命中当前项目未移除 Workspace：聚焦为项目活动项并返回 `AlreadyInProject`；
    /// - 命中其他项目（活动或已归档）未移除 Workspace：拒绝重复登记并返回所属项目信息；
    /// - 未登记：插入新 Workspace，若该项目原无有效 `active_workspace_id` 则自动设为活动项。
    pub fn add_workspace_to_project(
        &mut self,
        project_id: &str,
        root: &WorkspaceRoot,
    ) -> rusqlite::Result<AddWorkspaceStored> {
        let tx = self.conn.transaction()?;
        let Some(project) = load_project(&tx, project_id)? else {
            return Ok(AddWorkspaceStored::ProjectNotFound);
        };
        if project.archived_at.is_some() {
            return Ok(AddWorkspaceStored::ProjectArchived(project));
        }
        let (volume, object) = identity_columns(root.identity());
        let existing = find_active_workspace_by_identity(&tx, root.path(), &volume, object)?;
        if let Some(found) = existing {
            if found.project_id == project_id {
                tx.execute(
                    "UPDATE project SET active_workspace_id = ?2 WHERE id = ?1",
                    params![project_id, found.id],
                )?;
                let record = load_project_record(&tx, project_id)?.expect("目标项目存在");
                tx.commit()?;
                return Ok(AddWorkspaceStored::AlreadyInProject {
                    workspace: found,
                    project: record,
                });
            }
            let owner_project = load_project(&tx, &found.project_id)?
                .expect("workspace.project_id 外键保证所属项目存在");
            return Ok(AddWorkspaceStored::BelongsToOtherProject {
                workspace: found,
                owner_project,
            });
        }
        let now = now_millis();
        let workspace_id = uuid::Uuid::now_v7().to_string();
        tx.execute(
            "INSERT INTO workspace (id, project_id, root_path, registered_at, root_volume, root_object)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![workspace_id, project_id, root.path(), now, volume, object],
        )?;
        let has_active = match project.active_workspace_id.as_deref() {
            Some(active_id) => tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM workspace WHERE id = ?1 AND project_id = ?2 AND removed_at IS NULL)",
                params![active_id, project_id],
                |row| row.get(0),
            )?,
            None => false,
        };
        let became_active = !has_active;
        if became_active {
            tx.execute(
                "UPDATE project SET active_workspace_id = ?2 WHERE id = ?1",
                params![project_id, workspace_id],
            )?;
        }
        let workspace = Workspace {
            id: workspace_id,
            project_id: project_id.to_owned(),
            root_path: root.path().to_owned(),
            registered_at: now,
        };
        let record = load_project_record(&tx, project_id)?.expect("目标项目存在");
        tx.commit()?;
        Ok(AddWorkspaceStored::Added {
            workspace,
            project: record,
            became_active,
        })
    }

    /// 核查待重新定位的 Workspace 在核心库中的资格（存在、未移除、所属项目未归档；票 145）。
    pub fn relocate_target(&self, workspace_id: &str) -> rusqlite::Result<RelocateTarget> {
        load_relocate_target(&self.conn, workspace_id)
    }

    /// 重新定位预演（只读）：核查目标资格、新目录是否冲突于其他未移除 Workspace，以及已有历史 Change Batch 数。
    pub fn preview_relocate_workspace(
        &self,
        workspace_id: &str,
        new_root: &WorkspaceRoot,
    ) -> rusqlite::Result<RelocatePreviewStored> {
        let (workspace, recorded) = match load_relocate_target(&self.conn, workspace_id)? {
            RelocateTarget::Ready {
                workspace,
                recorded,
            } => (workspace, recorded),
            RelocateTarget::NotFound => return Ok(RelocatePreviewStored::NotFound),
            RelocateTarget::Removed => return Ok(RelocatePreviewStored::Removed),
            RelocateTarget::ProjectArchived(project) => {
                return Ok(RelocatePreviewStored::ProjectArchived(project));
            }
        };
        let (volume, object) = identity_columns(new_root.identity());
        if let Some((other, owner_project)) = find_other_active_workspace_by_identity(
            &self.conn,
            workspace_id,
            new_root.path(),
            &volume,
            object,
        )? {
            return Ok(RelocatePreviewStored::AlreadyRegistered {
                workspace: other,
                owner_project,
            });
        }
        let historical_batch_count: i64 = self.conn.query_row(
            "SELECT count(*) FROM change_batch WHERE workspace_id = ?1",
            [workspace_id],
            |row| row.get(0),
        )?;
        Ok(RelocatePreviewStored::Ready {
            workspace,
            recorded,
            historical_batch_count: u64::try_from(historical_batch_count).unwrap_or(0),
        })
    }

    /// 重新定位确认提交（单事务原子更新，票 145、Q3 裁定）：
    /// - 持事务内再次核查目标资格、原目录仍处于不可用（经调用方 `ensure_unavailable`）且新目录不与其他未移除 Workspace 冲突；
    /// - 保留原 `workspace.id` 与全部历史不变，更新 `root_path`、`root_volume`、`root_object` 与 `relocated_at`；
    /// - 若目录对象 `(root_volume, root_object)` 发生变化或原记录无目录身份，在同一事务内写入 `identity_changed_at`
    ///   并将此前捕获的全部 `change_batch` 标记 `relocation_identity_broken = 1`（只读审阅、禁止自动写回恢复）。
    pub fn commit_relocate_workspace(
        &mut self,
        workspace_id: &str,
        new_root: &WorkspaceRoot,
        ensure_unavailable: impl FnOnce(
            &Workspace,
            Option<DirectoryIdentity>,
        ) -> Result<(), DirectoryState>,
    ) -> rusqlite::Result<Result<RelocateCommitStored, DirectoryState>> {
        let tx = self.conn.transaction()?;
        let (workspace, recorded) = match load_relocate_target(&tx, workspace_id)? {
            RelocateTarget::Ready {
                workspace,
                recorded,
            } => (workspace, recorded),
            RelocateTarget::NotFound => return Ok(Ok(RelocateCommitStored::NotFound)),
            RelocateTarget::Removed => return Ok(Ok(RelocateCommitStored::Removed)),
            RelocateTarget::ProjectArchived(project) => {
                return Ok(Ok(RelocateCommitStored::ProjectArchived(project)));
            }
        };
        if let Err(available_state) = ensure_unavailable(&workspace, recorded) {
            return Ok(Err(available_state));
        }
        let (volume, object) = identity_columns(new_root.identity());
        if let Some((other, owner_project)) = find_other_active_workspace_by_identity(
            &tx,
            workspace_id,
            new_root.path(),
            &volume,
            object,
        )? {
            return Ok(Ok(RelocateCommitStored::AlreadyRegistered {
                workspace: other,
                owner_project,
            }));
        }
        let same_directory_object = recorded.is_some_and(|old| old == new_root.identity());
        let prev_relocated: Option<i64> = tx.query_row(
            "SELECT relocated_at FROM workspace WHERE id = ?1",
            [workspace_id],
            |row| row.get(0),
        )?;
        let now = now_millis().max(prev_relocated.unwrap_or(0) + 1);
        let old_path = workspace.root_path.clone();
        if same_directory_object {
            tx.execute(
                "UPDATE workspace
                 SET root_path = ?2, root_volume = ?3, root_object = ?4, relocated_at = ?5
                 WHERE id = ?1 AND removed_at IS NULL",
                params![workspace_id, new_root.path(), volume, object, now],
            )?;
        } else {
            tx.execute(
                "UPDATE workspace
                 SET root_path = ?2, root_volume = ?3, root_object = ?4,
                     relocated_at = ?5, identity_changed_at = ?5
                 WHERE id = ?1 AND removed_at IS NULL",
                params![workspace_id, new_root.path(), volume, object, now],
            )?;
            tx.execute(
                "UPDATE change_batch
                 SET relocation_identity_broken = 1
                 WHERE workspace_id = ?1",
                [workspace_id],
            )?;
        }
        let updated = tx.query_row(
            "SELECT id, project_id, root_path, registered_at FROM workspace WHERE id = ?1",
            [workspace_id],
            workspace_row,
        )?;
        let relocation = workspace_relocation_in(&tx, workspace_id)?
            .expect("刚刚提交重新定位的 Workspace 必有连续性记录");
        tx.commit()?;
        Ok(Ok(RelocateCommitStored::Relocated {
            workspace: updated,
            old_path,
            same_directory_object,
            relocation,
        }))
    }

    /// 从项目软移除一个工作目录（票 149、规格 141 §2.5、Q6 裁定）：
    /// - 在同一写事务内先按 Q6 活跃执行谓词核查阻塞资源；若存在任意阻塞，零变更返回 `ActiveExecutions`；
    /// - 写入 `workspace.removed_at = now`、删除该 Workspace 的 `buffer_draft` 并清理项目标签布局中指向该 Workspace 的标签；
    /// - 若被移除的是所属项目的 `active_workspace_id`，调用 `pick_next_active` 切至下一个可用未移除 Workspace（无则置 `NULL`）；
    /// - 完整保留 `workspace` 行及全部历史 Run／Session／Task／Change Batch／Code Checkpoint／Verification 等记录。
    pub fn remove_workspace(
        &mut self,
        workspace_id: &str,
        pick_next_active: impl FnOnce(&[RegisteredWorkspace]) -> Option<String>,
    ) -> rusqlite::Result<RemoveWorkspaceStored> {
        let tx = self.conn.transaction()?;
        let found: Option<(Workspace, Option<i64>)> = tx
            .query_row(
                "SELECT id, project_id, root_path, registered_at, removed_at
                 FROM workspace WHERE id = ?1",
                [workspace_id],
                |row| Ok((workspace_row(row)?, row.get(4)?)),
            )
            .optional()?;
        let (workspace, removed_at) = match found {
            None => return Ok(RemoveWorkspaceStored::WorkspaceNotFound),
            Some((_, Some(_))) => return Ok(RemoveWorkspaceStored::AlreadyRemoved),
            Some((workspace, None)) => (workspace, now_millis()),
        };
        let blockers = super::project_erasure::execution_blockers(
            &tx,
            super::project_erasure::BlockerScope::Workspace(workspace_id),
        )?;
        if !blockers.is_empty() {
            return Ok(RemoveWorkspaceStored::ActiveExecutions(blockers));
        }

        tx.execute(
            "UPDATE workspace SET removed_at = ?2 WHERE id = ?1 AND removed_at IS NULL",
            params![workspace_id, removed_at],
        )?;
        let deleted_drafts = tx.execute(
            "DELETE FROM buffer_draft WHERE workspace_id = ?1",
            [workspace_id],
        )? as u64;
        prune_removed_workspace_tabs(&tx, &workspace.project_id, workspace_id, removed_at)?;

        let project = load_project(&tx, &workspace.project_id)?
            .expect("workspace.project_id 外键保证所属项目存在");
        if project.active_workspace_id.as_deref() == Some(workspace_id) {
            let remaining = project_active_workspaces(&tx, &workspace.project_id)?;
            let next_active = pick_next_active(&remaining)
                .filter(|chosen| remaining.iter().any(|(w, _)| w.id == *chosen))
                .or_else(|| remaining.first().map(|(w, _)| w.id.clone()));
            tx.execute(
                "UPDATE project SET active_workspace_id = ?2 WHERE id = ?1",
                params![workspace.project_id, next_active],
            )?;
        }
        let record = load_project_record(&tx, &workspace.project_id)?.expect("所属项目存在");
        tx.commit()?;
        Ok(RemoveWorkspaceStored::Removed {
            workspace,
            removed_at,
            project: Box::new(record),
            deleted_drafts,
        })
    }
}

fn prune_removed_workspace_tabs(
    tx: &Transaction<'_>,
    project_id: &str,
    workspace_id: &str,
    now: i64,
) -> rusqlite::Result<()> {
    let existing: Option<(String, Option<String>)> = tx
        .query_row(
            "SELECT tabs_json, active_key FROM project_tab_layout WHERE project_id = ?1",
            [project_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((raw_tabs, active_key)) = existing else {
        return Ok(());
    };
    let tabs: Vec<ProjectTab> = serde_json::from_str(&raw_tabs).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(error))
    })?;
    let kept: Vec<ProjectTab> = tabs
        .into_iter()
        .filter(|tab| tab.workspace_id.as_deref() != Some(workspace_id))
        .collect();
    let next_active = active_key
        .filter(|key| kept.iter().any(|tab| tab.key == *key))
        .or_else(|| kept.first().map(|tab| tab.key.clone()));
    let next_json = serde_json::to_string(&kept).expect("标签布局可序列化");
    tx.execute(
        "UPDATE project_tab_layout
         SET tabs_json = ?2, active_key = ?3, updated_at = ?4
         WHERE project_id = ?1",
        params![project_id, next_json, next_active, now],
    )?;
    Ok(())
}

fn find_active_workspace_by_identity(
    conn: &Connection,
    root_path: &str,
    volume: &[u8; 16],
    object: i64,
) -> rusqlite::Result<Option<Workspace>> {
    conn.query_row(
        "SELECT id, project_id, root_path, registered_at FROM workspace
         WHERE root_path = ?1 AND root_volume = ?2 AND root_object = ?3
           AND removed_at IS NULL",
        params![root_path, volume, object],
        workspace_row,
    )
    .optional()
}

fn find_other_active_workspace_by_identity(
    conn: &Connection,
    excluding_workspace_id: &str,
    root_path: &str,
    volume: &[u8; 16],
    object: i64,
) -> rusqlite::Result<Option<(Workspace, Project)>> {
    let other = conn
        .query_row(
            "SELECT id, project_id, root_path, registered_at FROM workspace
             WHERE id <> ?1 AND root_path = ?2 AND root_volume = ?3 AND root_object = ?4
               AND removed_at IS NULL",
            params![excluding_workspace_id, root_path, volume, object],
            workspace_row,
        )
        .optional()?;
    match other {
        Some(workspace) => {
            let owner = load_project(conn, &workspace.project_id)?
                .expect("workspace.project_id 外键保证所属项目存在");
            Ok(Some((workspace, owner)))
        }
        None => Ok(None),
    }
}

fn load_relocate_target(conn: &Connection, workspace_id: &str) -> rusqlite::Result<RelocateTarget> {
    let row: Option<(Workspace, Option<DirectoryIdentity>, Option<i64>)> = conn
        .query_row(
            "SELECT id, project_id, root_path, registered_at, root_volume, root_object, removed_at
             FROM workspace WHERE id = ?1",
            [workspace_id],
            |r| Ok((workspace_row(r)?, recorded_identity(r, 4)?, r.get(6)?)),
        )
        .optional()?;
    let Some((workspace, recorded, removed_at)) = row else {
        return Ok(RelocateTarget::NotFound);
    };
    if removed_at.is_some() {
        return Ok(RelocateTarget::Removed);
    }
    let project = load_project(conn, &workspace.project_id)?
        .expect("workspace.project_id 外键保证所属项目存在");
    if project.archived_at.is_some() {
        return Ok(RelocateTarget::ProjectArchived(project));
    }
    Ok(RelocateTarget::Ready {
        workspace,
        recorded,
    })
}

fn workspace_relocation_in(
    conn: &Connection,
    workspace_id: &str,
) -> rusqlite::Result<Option<WorkspaceRelocationState>> {
    let row: Option<(Option<i64>, Option<i64>, i64)> = conn
        .query_row(
            "SELECT w.relocated_at, w.identity_changed_at,
                    (SELECT count(*) FROM change_batch b
                     WHERE b.workspace_id = w.id AND b.relocation_identity_broken = 1)
             FROM workspace w
             WHERE w.id = ?1",
            [workspace_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    Ok(row.and_then(|(relocated_at, identity_changed_at, count)| {
        relocation_state(relocated_at, identity_changed_at, count)
    }))
}

fn relocation_state(
    relocated_at: Option<i64>,
    identity_changed_at: Option<i64>,
    read_only_batch_count: i64,
) -> Option<WorkspaceRelocationState> {
    let relocated_at = relocated_at?;
    let batch_restore_continuity = if identity_changed_at.is_some() {
        RelocationBatchContinuity::ReadOnlyBeforeBreak
    } else {
        RelocationBatchContinuity::Preserved
    };
    Some(WorkspaceRelocationState {
        relocated_at,
        identity_changed_at,
        batch_restore_continuity,
        read_only_batch_count: u64::try_from(read_only_batch_count).unwrap_or(0),
    })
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
    super::fts::upsert_project_title(tx, &project_id, &name, now)?;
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
    switch_after_project_removal(tx, "")
}

pub(super) fn switch_after_project_removal(
    tx: &Transaction<'_>,
    excluding_project_id: &str,
) -> rusqlite::Result<()> {
    let next: Option<String> = tx
        .query_row(
            "SELECT id FROM project
             WHERE archived_at IS NULL AND id <> ?1
             ORDER BY last_opened_at DESC, rowid DESC
             LIMIT 1",
            [excluding_project_id],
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

pub(super) fn current_project_id(conn: &Connection) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT project_id FROM current_project WHERE id = 1",
        [],
        |row| row.get(0),
    )
    .optional()
}

pub(super) fn current_project_in(conn: &Connection) -> rusqlite::Result<Option<ProjectRecord>> {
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

pub(super) fn load_project(
    conn: &Connection,
    project_id: &str,
) -> rusqlite::Result<Option<Project>> {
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
        "SELECT i.id, s.workspace_id, w.root_path, s.command, i.ended_at IS NOT NULL, j.id, i.suspended_at IS NOT NULL
         FROM terminal_instance i
         JOIN terminal_session s ON s.id = i.session_id
         JOIN workspace w ON w.id = s.workspace_id
         LEFT JOIN background_job_instance bji ON bji.instance_id = i.id
         LEFT JOIN background_job j ON j.id = bji.job_id
         WHERE w.project_id = ?1 AND ({ACTIVE_TERMINAL_INSTANCE})
         ORDER BY s.created_at ASC, s.rowid ASC, i.seq ASC"
    );
    conn.prepare(&sql)?
        .query_map([project_id], |row| {
            let instance_id: String = row.get(0)?;
            let command: String = row.get(3)?;
            let ended: bool = row.get(4)?;
            let job_id: Option<String> = row.get(5)?;
            let suspended: bool = row.get(6)?;
            let (kind, id, label, detail) = match (job_id, ended, suspended) {
                (Some(job_id), true, _) => (
                    ProjectActiveResourceKind::BackgroundJob,
                    job_id,
                    format!("后台作业：{}", compact_label(&command, "后台作业")),
                    "后台作业进程收束尚未确认，归档不会停止该作业",
                ),
                (Some(job_id), false, true) => (
                    ProjectActiveResourceKind::BackgroundJob,
                    job_id,
                    format!("后台作业：{}", compact_label(&command, "后台作业")),
                    "后台作业进程组已挂起，归档不会停止该作业",
                ),
                (Some(job_id), false, false) => (
                    ProjectActiveResourceKind::BackgroundJob,
                    job_id,
                    format!("后台作业：{}", compact_label(&command, "后台作业")),
                    "后台作业运行中，归档不会停止该作业",
                ),
                (None, true, _) => (
                    ProjectActiveResourceKind::Terminal,
                    instance_id,
                    format!("终端：{}", compact_label(&command, "终端")),
                    "终端进程收束尚未确认，归档不会停止该终端",
                ),
                (None, false, true) => (
                    ProjectActiveResourceKind::Terminal,
                    instance_id,
                    format!("终端：{}", compact_label(&command, "终端")),
                    "终端进程组已挂起，归档不会停止该终端",
                ),
                (None, false, false) => (
                    ProjectActiveResourceKind::Terminal,
                    instance_id,
                    format!("终端：{}", compact_label(&command, "终端")),
                    "终端运行中，归档不会停止该终端",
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

pub(super) fn compact_label(text: &str, fallback: &str) -> String {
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
