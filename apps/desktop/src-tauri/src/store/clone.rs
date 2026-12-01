//! 系统 `git clone` 两段式耐久记录的核心库存储（票 159；Schema v57 → v58，票 19 Q10 & ADR 0001）。
//!
//! - 派生 `git clone` 子进程前先提交意图记录（`pending`）；
//! - 阶段推进更新为 `cloning` → `published` → `registered`（或 `cancelled` / `failed` / `unknown`）；
//! - 崩溃重启时对未收束（`ended_at IS NULL`）的记录核对磁盘暂存目录并标为 `unknown`（绝不自动盲删）。

use durio_platform::DirectoryIdentity;
use durio_protocol::clone::{CloneOperationView, ClonePlacement, CloneStatus};
use rusqlite::{OptionalExtension, Row, params};

use super::runs::{enum_text, parse_enum};
use super::{CoreStore, identity_columns, recorded_identity};

/// Phase 1 登记克隆意图的输入。
#[derive(Debug, Clone)]
pub struct NewCloneOperation<'a> {
    pub id: &'a str,
    pub source_url: &'a str,
    pub parent_path: &'a str,
    pub parent_identity: DirectoryIdentity,
    pub folder_name: &'a str,
    pub staging_path: &'a str,
    pub staging_identity: DirectoryIdentity,
    pub target_path: &'a str,
    pub placement: &'a ClonePlacement,
    pub started_at: i64,
}

/// 从核心库读出的完整 `clone_operation` 记录（含目录对象身份）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredCloneOperation {
    pub id: String,
    pub source_url: String,
    pub parent_path: String,
    pub parent_identity: DirectoryIdentity,
    pub folder_name: String,
    pub staging_path: String,
    pub staging_identity: DirectoryIdentity,
    pub target_path: String,
    pub target_identity: Option<DirectoryIdentity>,
    pub placement: ClonePlacement,
    pub project_id: Option<String>,
    pub workspace_id: Option<String>,
    pub status: CloneStatus,
    pub staging_retained: bool,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub detail: Option<String>,
}

impl StoredCloneOperation {
    pub fn view(&self) -> CloneOperationView {
        CloneOperationView {
            id: self.id.clone(),
            source_url: self.source_url.clone(),
            parent_dir: self.parent_path.clone(),
            folder_name: self.folder_name.clone(),
            staging_dir: self.staging_path.clone(),
            target_path: self.target_path.clone(),
            placement: self.placement.clone(),
            status: self.status,
            started_at: self.started_at,
            ended_at: self.ended_at,
            detail: self.detail.clone(),
            staging_retained: self.staging_retained,
            project_id: self.project_id.clone(),
            workspace_id: self.workspace_id.clone(),
        }
    }
}

const SELECT_CLONE_COLUMNS: &str = "
    id, source_url,
    parent_path, parent_volume, parent_object,
    folder_name,
    staging_path, staging_volume, staging_object,
    target_path, target_volume, target_object,
    placement_mode, project_id, workspace_id,
    status, staging_retained, started_at, ended_at, detail
";

impl CoreStore {
    /// Phase 1：在派生 `git clone` 子进程前原子提交克隆意图（`status = 'pending'`）。
    pub fn begin_clone_operation(
        &mut self,
        op: &NewCloneOperation<'_>,
    ) -> rusqlite::Result<StoredCloneOperation> {
        let (parent_vol, parent_obj) = identity_columns(op.parent_identity);
        let (staging_vol, staging_obj) = identity_columns(op.staging_identity);
        let (placement_mode, project_id) = placement_columns(op.placement);
        self.conn.execute(
            "INSERT INTO clone_operation (
                 id, source_url,
                 parent_path, parent_volume, parent_object,
                 folder_name,
                 staging_path, staging_volume, staging_object,
                 target_path,
                 placement_mode, project_id,
                 status, staging_retained, started_at
             ) VALUES (
                 ?1, ?2,
                 ?3, ?4, ?5,
                 ?6,
                 ?7, ?8, ?9,
                 ?10,
                 ?11, ?12,
                 'pending', 0, ?13
             )",
            params![
                op.id,
                op.source_url,
                op.parent_path,
                parent_vol,
                parent_obj,
                op.folder_name,
                op.staging_path,
                staging_vol,
                staging_obj,
                op.target_path,
                placement_mode,
                project_id,
                op.started_at,
            ],
        )?;
        self.clone_operation(op.id)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)
    }

    /// 推进阶段：`pending` → `cloning`（子进程已启动）。
    pub fn mark_clone_cloning(&mut self, id: &str) -> rusqlite::Result<()> {
        let updated = self.conn.execute(
            "UPDATE clone_operation SET status = 'cloning' WHERE id = ?1 AND status = 'pending'",
            [id],
        )?;
        if updated != 1 {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        Ok(())
    }

    /// 推进阶段：原子无覆盖发布成功，记录最终目标目录对象身份。
    pub fn mark_clone_published(
        &mut self,
        id: &str,
        target_identity: DirectoryIdentity,
        ended_at: Option<i64>,
        detail: Option<&str>,
    ) -> rusqlite::Result<()> {
        let (vol, obj) = identity_columns(target_identity);
        let updated = self.conn.execute(
            "UPDATE clone_operation
             SET status = 'published',
                 target_volume = ?2,
                 target_object = ?3,
                 staging_retained = 0,
                 ended_at = ?4,
                 detail = ?5
             WHERE id = ?1",
            params![id, vol, obj, ended_at, detail],
        )?;
        if updated != 1 {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        Ok(())
    }

    /// 登记阶段失败（仓库已发布并完整保留在磁盘）：保持 `published` 并落盘失败原因与结束时刻，供仅重试登记。
    pub fn record_clone_registration_failure(
        &mut self,
        id: &str,
        ended_at: i64,
        detail: &str,
    ) -> rusqlite::Result<()> {
        let updated = self.conn.execute(
            "UPDATE clone_operation
             SET status = 'published',
                 ended_at = ?2,
                 detail = ?3
             WHERE id = ?1 AND status = 'published'",
            params![id, ended_at, detail],
        )?;
        if updated != 1 {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        Ok(())
    }

    /// 登记阶段成功：推进至 `registered` 并绑定实际项目与工作目录。
    pub fn mark_clone_registered(
        &mut self,
        id: &str,
        placement: &ClonePlacement,
        project_id: &str,
        workspace_id: &str,
        ended_at: i64,
        detail: Option<&str>,
    ) -> rusqlite::Result<()> {
        let placement_mode = match placement {
            ClonePlacement::NewProject => "newProject",
            ClonePlacement::AddToProject { .. } => "addToProject",
        };
        let updated = self.conn.execute(
            "UPDATE clone_operation
             SET status = 'registered',
                 placement_mode = ?2,
                 project_id = ?3,
                 workspace_id = ?4,
                 staging_retained = 0,
                 ended_at = ?5,
                 detail = ?6
             WHERE id = ?1 AND status = 'published'",
            params![
                id,
                placement_mode,
                project_id,
                workspace_id,
                ended_at,
                detail
            ],
        )?;
        if updated != 1 {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        Ok(())
    }

    /// 终止态（`cancelled` / `failed` / `unknown`）：如实记下结局明细与暂存目录是否仍保留在磁盘。
    pub fn finish_clone_terminal(
        &mut self,
        id: &str,
        status: CloneStatus,
        staging_retained: bool,
        ended_at: i64,
        detail: Option<&str>,
    ) -> rusqlite::Result<()> {
        let updated = self.conn.execute(
            "UPDATE clone_operation
             SET status = ?2,
                 staging_retained = ?3,
                 ended_at = ?4,
                 detail = ?5
             WHERE id = ?1",
            params![
                id,
                enum_text(&status),
                staging_retained as i64,
                ended_at,
                detail,
            ],
        )?;
        if updated != 1 {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        Ok(())
    }

    /// 崩溃恢复时将未收束的 `clone_operation` 标记为 `unknown`（绝不覆写已收束记录）。
    pub fn reconcile_clone_unknown(
        &mut self,
        id: &str,
        staging_retained: bool,
        ended_at: i64,
        detail: &str,
    ) -> rusqlite::Result<bool> {
        let updated = self.conn.execute(
            "UPDATE clone_operation
             SET status = 'unknown',
                 staging_retained = ?2,
                 ended_at = ?3,
                 detail = ?4
             WHERE id = ?1 AND ended_at IS NULL",
            params![id, staging_retained as i64, ended_at, detail],
        )?;
        Ok(updated == 1)
    }

    /// 按 ID 读取一条克隆记录。
    pub fn clone_operation(&self, id: &str) -> rusqlite::Result<Option<StoredCloneOperation>> {
        self.conn
            .query_row(
                &format!("SELECT {SELECT_CLONE_COLUMNS} FROM clone_operation WHERE id = ?1"),
                [id],
                clone_operation_row,
            )
            .optional()
    }

    /// 按开始时间倒序列出最近的克隆记录。
    pub fn list_clone_operations(
        &self,
        limit: usize,
    ) -> rusqlite::Result<Vec<StoredCloneOperation>> {
        self.conn
            .prepare(&format!(
                "SELECT {SELECT_CLONE_COLUMNS}
                 FROM clone_operation
                 ORDER BY started_at DESC, rowid DESC
                 LIMIT ?1"
            ))?
            .query_map([limit as i64], clone_operation_row)?
            .collect()
    }

    /// 列出所有上次进程未收束（`ended_at IS NULL`）的克隆操作，供启动崩溃恢复核对。
    pub fn unfinished_clone_operations(&self) -> rusqlite::Result<Vec<StoredCloneOperation>> {
        self.conn
            .prepare(&format!(
                "SELECT {SELECT_CLONE_COLUMNS}
                 FROM clone_operation
                 WHERE ended_at IS NULL
                 ORDER BY started_at ASC, rowid ASC"
            ))?
            .query_map([], clone_operation_row)?
            .collect()
    }
}

fn placement_columns(placement: &ClonePlacement) -> (&'static str, Option<&str>) {
    match placement {
        ClonePlacement::NewProject => ("newProject", None),
        ClonePlacement::AddToProject { project_id } => ("addToProject", Some(project_id.as_str())),
    }
}

fn clone_operation_row(r: &Row<'_>) -> rusqlite::Result<StoredCloneOperation> {
    let (id, source_url, parent_path, parent_identity, folder_name) = row_head(r)?;
    let (staging_path, staging_identity, target_path, target_identity) = row_paths(r)?;
    let (
        placement,
        project_id,
        workspace_id,
        status,
        staging_retained,
        started_at,
        ended_at,
        detail,
    ) = row_tail(r)?;
    Ok(StoredCloneOperation {
        id,
        source_url,
        parent_path,
        parent_identity,
        folder_name,
        staging_path,
        staging_identity,
        target_path,
        target_identity,
        placement,
        project_id,
        workspace_id,
        status,
        staging_retained,
        started_at,
        ended_at,
        detail,
    })
}

fn row_head(r: &Row<'_>) -> rusqlite::Result<(String, String, String, DirectoryIdentity, String)> {
    let parent_identity = recorded_identity(r, 3)?.ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            3,
            rusqlite::types::Type::Null,
            "clone_operation.parent_volume/object 缺失".into(),
        )
    })?;
    Ok((r.get(0)?, r.get(1)?, r.get(2)?, parent_identity, r.get(5)?))
}

fn row_paths(
    r: &Row<'_>,
) -> rusqlite::Result<(String, DirectoryIdentity, String, Option<DirectoryIdentity>)> {
    let staging_identity = recorded_identity(r, 7)?.ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            7,
            rusqlite::types::Type::Null,
            "clone_operation.staging_volume/object 缺失".into(),
        )
    })?;
    let target_identity = recorded_identity(r, 10)?;
    Ok((r.get(6)?, staging_identity, r.get(9)?, target_identity))
}

type CloneRowTail = (
    ClonePlacement,
    Option<String>,
    Option<String>,
    CloneStatus,
    bool,
    i64,
    Option<i64>,
    Option<String>,
);

fn row_tail(r: &Row<'_>) -> rusqlite::Result<CloneRowTail> {
    let placement_mode: String = r.get(12)?;
    let project_id: Option<String> = r.get(13)?;
    let workspace_id: Option<String> = r.get(14)?;
    let placement = match placement_mode.as_str() {
        "newProject" => ClonePlacement::NewProject,
        "addToProject" => ClonePlacement::AddToProject {
            project_id: project_id.clone().ok_or_else(|| {
                rusqlite::Error::FromSqlConversionFailure(
                    13,
                    rusqlite::types::Type::Null,
                    "addToProject 缺少 project_id".into(),
                )
            })?,
        },
        other => {
            return Err(rusqlite::Error::FromSqlConversionFailure(
                12,
                rusqlite::types::Type::Text,
                format!("未知 placement_mode: {other}").into(),
            ));
        }
    };
    let status: CloneStatus = parse_enum(&r.get::<_, String>(15)?)?;
    let staging_retained: bool = r.get(16)?;
    Ok((
        placement,
        project_id,
        workspace_id,
        status,
        staging_retained,
        r.get(17)?,
        r.get(18)?,
        r.get(19)?,
    ))
}
