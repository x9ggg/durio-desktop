//! Git 面板操作的意图与结果引用。原始结果先写 Blob；核心库事务只引用已落盘内容。
use durio_protocol::app::GrantedAccess;
use durio_protocol::git_panel::GitPanelRecord;
use durio_protocol::supervisor::ExecutionGrant;
use rusqlite::{Row, params};

use super::{CoreStore, batches::parse_json, runs::insert_blob};
use crate::blob_store::BlobRef;

pub(crate) struct StoredGitPanel {
    pub record: GitPanelRecord,
    pub result_blob: Option<String>,
}

impl CoreStore {
    pub(crate) fn begin_git_panel(
        &mut self,
        record: &GitPanelRecord,
        // 环境前提不满足、没有算出授权时为空（票 102）。
        grant: Option<&ExecutionGrant>,
        access: &[GrantedAccess],
    ) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO git_panel_operation (id, workspace_id, action, before_head, started_at, execution_grant, access_sources)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![record.id, record.workspace_id, json(&record.action), json(&record.before), record.started_at,
                json(&grant), json(access)],
        )?;
        Ok(())
    }

    pub(crate) fn finish_git_panel(
        &mut self,
        id: &str,
        result: &BlobRef,
        ended_at: i64,
    ) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        insert_blob(&tx, result, ended_at)?;
        let updated = tx.execute(
            "UPDATE git_panel_operation SET result_blob = ?2, ended_at = ?3 WHERE id = ?1 AND result_blob IS NULL",
            params![id, result.id(), ended_at],
        )?;
        if updated != 1 {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        tx.commit()
    }

    pub(crate) fn git_panel_records(
        &self,
        workspace_id: &str,
    ) -> rusqlite::Result<Vec<StoredGitPanel>> {
        self.conn
            .prepare(
                "SELECT id, workspace_id, action, before_head, started_at, result_blob
             FROM git_panel_operation WHERE workspace_id = ?1 ORDER BY started_at, id",
            )?
            .query_map([workspace_id], panel_row)?
            .collect()
    }
}

fn panel_row(row: &Row<'_>) -> rusqlite::Result<StoredGitPanel> {
    let (action, before) = panel_request(row)?;
    Ok(StoredGitPanel {
        record: GitPanelRecord {
            id: row.get(0)?,
            workspace_id: row.get(1)?,
            action,
            before,
            started_at: row.get(4)?,
            result: None,
        },
        result_blob: row.get(5)?,
    })
}

fn panel_request(
    row: &Row<'_>,
) -> rusqlite::Result<(
    durio_protocol::git_panel::GitPanelAction,
    Option<durio_protocol::git::GitCapture>,
)> {
    Ok((
        parse_json(&row.get::<_, String>(2)?)?,
        parse_json(&row.get::<_, String>(3)?)?,
    ))
}

fn json(value: &(impl serde::Serialize + ?Sized)) -> String {
    serde_json::to_string(value).expect("Git 面板记录可序列化")
}
