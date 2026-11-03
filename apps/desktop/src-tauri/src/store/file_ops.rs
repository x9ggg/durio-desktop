//! 用户文件操作的记录（票 52；票 22「用户文件操作」）：先登记意图，操作后补记实际结果。结果没有记下时为空，
//! 读者应当作「未知」，不当作已完成。

use durio_protocol::app::{FileOperation, FileOperationOutcome};
use rusqlite::params;

use super::CoreStore;
use crate::shared::now_millis;

impl CoreStore {
    /// 第一段：登记 Workspace `workspace_id` 中一次操作的意图，返回记录的序号。
    pub fn begin_file_operation(
        &mut self,
        workspace_id: &str,
        operation: &FileOperation,
    ) -> rusqlite::Result<i64> {
        let operation = serde_json::to_string(operation).expect("文件操作可序列化");
        self.conn.execute(
            "INSERT INTO file_operation (workspace_id, operation, requested_at) VALUES (?1, ?2, ?3)",
            params![workspace_id, operation, now_millis()],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// 第二段：记录实际结果；已记录过的不改写。
    pub fn end_file_operation(
        &mut self,
        id: i64,
        outcome: &FileOperationOutcome,
    ) -> rusqlite::Result<()> {
        let outcome = serde_json::to_string(outcome).expect("文件操作结果可序列化");
        self.conn.execute(
            "UPDATE file_operation SET outcome = ?2, ended_at = ?3 WHERE id = ?1 AND outcome IS NULL",
            params![id, outcome, now_millis()],
        )?;
        Ok(())
    }
}

/// 测试用的记录读取：每次操作的 Workspace、操作与结果，按登记顺序。
#[cfg(test)]
impl CoreStore {
    pub fn file_operations_for_test(
        &self,
    ) -> Vec<(String, FileOperation, Option<FileOperationOutcome>)> {
        self.conn
            .prepare("SELECT workspace_id, operation, outcome FROM file_operation ORDER BY id")
            .unwrap()
            .query_map([], |row| {
                let outcome: Option<String> = row.get(2)?;
                Ok((
                    row.get(0)?,
                    serde_json::from_str(&row.get::<_, String>(1)?).unwrap(),
                    outcome.map(|o| serde_json::from_str(&o).unwrap()),
                ))
            })
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }
}
