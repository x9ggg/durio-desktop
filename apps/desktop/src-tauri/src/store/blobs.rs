//! Blob 的引用与回收（票 126、票 19 Q15）：回收资格按此刻核心库里的实际引用查询，不存计数。

use rusqlite::{Connection, OptionalExtension, params};

use super::CoreStore;
use crate::blob_store::Collect;

/// 引用 Blob 的全部（表，列），按表名、列名排序：外键指向 `blob` 的列，以及名为 `*_blob` 的列。
/// 供核心库与完整备份快照只读连接共用（单源判定，票 126／151）。
pub(crate) fn blob_reference_columns_on(
    conn: &Connection,
) -> rusqlite::Result<Vec<(String, String)>> {
    let mut query = conn.prepare(
        "SELECT DISTINCT m.name, c.name FROM sqlite_schema m
         JOIN pragma_table_info(m.name) c
         LEFT JOIN pragma_foreign_key_list(m.name) f ON f.\"from\" = c.name
         WHERE m.type = 'table' AND (f.\"table\" = 'blob' OR c.name LIKE '%\\_blob' ESCAPE '\\')
         ORDER BY 1, 2",
    )?;
    query
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect()
}

impl CoreStore {
    /// 引用 Blob 的全部（表，列），按表名、列名排序：外键指向 `blob` 的列，以及名为 `*_blob` 的列。
    pub fn blob_reference_columns(&self) -> rusqlite::Result<Vec<(String, String)>> {
        blob_reference_columns_on(&self.conn)
    }

    /// 登记里以 `prefix` 开头的 Blob 标识。
    pub fn blob_ids_with_prefix(&self, prefix: &str) -> rusqlite::Result<Vec<String>> {
        let mut query = self
            .conn
            .prepare("SELECT id FROM blob WHERE substr(id, 1, 2) = ?1")?;
        query.query_map([prefix], |r| r.get(0))?.collect()
    }

    /// 此刻核心库里是否仍有任意 `columns` 引用指定 Blob。
    pub fn is_blob_referenced(
        &self,
        id: &str,
        columns: &[(String, String)],
    ) -> rusqlite::Result<bool> {
        let referenced = referenced_expr(columns);
        self.conn
            .query_row(&format!("SELECT {referenced}"), [id], |r| r.get(0))
    }

    /// 此刻没有任何 `columns` 引用、且登记早于 `cutoff`（或没有登记）时删除登记，返回 [`Collect::Removed`]。
    pub fn release_blob(
        &mut self,
        id: &str,
        columns: &[(String, String)],
        cutoff: i64,
    ) -> rusqlite::Result<Collect> {
        let referenced = referenced_expr(columns);
        let tx = self.conn.transaction()?;
        if tx.query_row(&format!("SELECT {referenced}"), [id], |r| r.get(0))? {
            return Ok(Collect::Referenced);
        }
        let created: Option<i64> = tx
            .query_row("SELECT created_at FROM blob WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .optional()?;
        if created.is_some_and(|at| at >= cutoff) {
            return Ok(Collect::Fresh);
        }
        tx.execute("DELETE FROM blob WHERE id = ?1", params![id])?;
        tx.commit()?;
        Ok(Collect::Removed)
    }

    /// 测试用：在 `table` 里插一行只为引用 `blob_id` 的记录（其余必填列填占位值，暂停外键与 CHECK），
    /// 同时登记这份 Blob（`created_at` 为给定时刻）。
    #[cfg(test)]
    pub fn reference_blob_for_test(
        &self,
        table: &str,
        column: &str,
        blob_id: &str,
        created_at: i64,
    ) {
        self.conn
            .execute(
                "INSERT OR IGNORE INTO blob (id, byte_len, media_type, created_at) VALUES (?1, 0, 'application/octet-stream', ?2)",
                rusqlite::params![blob_id, created_at],
            )
            .unwrap();
        let mut columns = Vec::new();
        let mut values: Vec<rusqlite::types::Value> = Vec::new();
        let mut info = self
            .conn
            .prepare(&format!(
                "SELECT name, type, \"notnull\", dflt_value FROM pragma_table_info('{table}')"
            ))
            .unwrap();
        let rows = info
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, bool>(2)?,
                    r.get::<_, Option<String>>(3)?,
                ))
            })
            .unwrap();
        for row in rows {
            let (name, kind, not_null, default) = row.unwrap();
            use rusqlite::types::Value;
            let value = if name == column {
                Value::Text(blob_id.to_owned())
            } else if not_null && default.is_none() {
                match kind.as_str() {
                    "INTEGER" => Value::Integer(1),
                    "REAL" => Value::Real(1.0),
                    "BLOB" => Value::Blob(Vec::new()),
                    _ => Value::Text(format!("{table}-{name}")),
                }
            } else {
                continue;
            };
            columns.push(name);
            values.push(value);
        }
        let marks = vec!["?"; columns.len()].join(", ");
        self.conn
            .execute_batch("PRAGMA foreign_keys = OFF; PRAGMA ignore_check_constraints = ON;")
            .unwrap();
        self.conn
            .execute(
                &format!(
                    "INSERT INTO {table} ({}) VALUES ({marks})",
                    columns.join(", ")
                ),
                rusqlite::params_from_iter(values),
            )
            .unwrap();
        self.conn
            .execute_batch("PRAGMA foreign_keys = ON; PRAGMA ignore_check_constraints = OFF;")
            .unwrap();
    }
}

fn referenced_expr(columns: &[(String, String)]) -> String {
    columns
        .iter()
        .map(|(table, column)| {
            format!("EXISTS (SELECT 1 FROM \"{table}\" WHERE \"{column}\" = ?1)")
        })
        .collect::<Vec<_>>()
        .join(" OR ")
}
