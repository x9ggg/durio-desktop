//! 票 131：Trace 导出读取的一致快照。另开只读连接并保持一个读事务（WAL），导出期间不占用宿主的核心库连接，
//! 导出开始后写入的记录也不会混进来。

use durio_protocol::app::{ModelRequestView, PriceBook, ProviderBinding, RunSelection};
use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags};
use serde_json::{Map, Value};

use super::CoreStore;

/// 一类导出实体：写入 `<file>.jsonl`。查询的 `?1` 是所选 Run 身份的 JSON 数组；最后一列 `content_cleared` 表示这一行
/// 属于内容已清理的 Run（票 129 的 `run.content_cleared_at`），不写进记录本身。
pub struct Entity {
    pub file: &'static str,
    sql: &'static str,
    /// 标识一行的列，附件映射用它指回引用者。
    pub key: &'static [&'static str],
    /// 引用 Blob 的列：附件按内容标识另存。
    pub blobs: &'static [&'static str],
    /// 内容列：内容已清理的 Run 不导出。
    pub content: &'static [&'static str],
}

const RUNS: &str = "SELECT value FROM json_each(?1)";
const CLEARED: &str = "SELECT id FROM run WHERE content_cleared_at IS NOT NULL";

pub const ENTITIES: &[Entity] = &[
    Entity {
        file: "runs",
        sql: "SELECT r.*, r.content_cleared_at IS NOT NULL AS content_cleared FROM run r
              WHERE r.id IN (SELECT value FROM json_each(?1)) ORDER BY r.rowid",
        key: &["id"],
        blobs: &[],
        content: &["output", "status_detail"],
    },
    Entity {
        file: "tasks",
        sql: "SELECT t.*, 0 AS content_cleared FROM task t
              WHERE t.id IN (SELECT task_id FROM run WHERE id IN (RUNS)) ORDER BY t.rowid",
        key: &["id"],
        blobs: &[],
        content: &[],
    },
    Entity {
        file: "sessions",
        sql: "SELECT s.*, 0 AS content_cleared FROM session s WHERE s.id IN
              (SELECT session_id FROM task WHERE id IN (SELECT task_id FROM run WHERE id IN (RUNS)))
              ORDER BY s.rowid",
        key: &["id"],
        blobs: &[],
        content: &[],
    },
    Entity {
        file: "turns",
        sql: "SELECT t.*, EXISTS (SELECT 1 FROM run WHERE turn_id = t.id AND id IN (CLEARED)) AS content_cleared
              FROM turn t WHERE t.id IN (SELECT turn_id FROM run WHERE id IN (RUNS)) ORDER BY t.rowid",
        key: &["id"],
        blobs: &["prompt_blob"],
        content: &["input"],
    },
    Entity {
        file: "turn_contexts",
        sql: "SELECT c.*, EXISTS (SELECT 1 FROM run WHERE turn_id = c.turn_id AND id IN (CLEARED)) AS content_cleared
              FROM turn_context c WHERE c.turn_id IN (SELECT turn_id FROM run WHERE id IN (RUNS))
              ORDER BY c.rowid",
        key: &["turn_id", "ordinal"],
        blobs: &["snapshot_blob"],
        content: &["detail"],
    },
    Entity {
        file: "model_requests",
        sql: "SELECT q.*, q.run_id IN (CLEARED) AS content_cleared FROM model_request q
              WHERE q.run_id IN (RUNS) ORDER BY q.rowid",
        key: &["id"],
        blobs: &[],
        content: &[],
    },
    Entity {
        file: "attempts",
        sql: "SELECT a.*, q.run_id IN (CLEARED) AS content_cleared FROM attempt a
              JOIN model_request q ON q.id = a.model_request_id WHERE q.run_id IN (RUNS) ORDER BY a.rowid",
        key: &["id"],
        blobs: &["request_blob", "response_blob"],
        content: &["error"],
    },
    Entity {
        file: "tool_calls",
        sql: "SELECT c.*, c.run_id IN (CLEARED) AS content_cleared FROM tool_call c
              WHERE c.run_id IN (RUNS) ORDER BY c.rowid",
        key: &["id"],
        blobs: &["output_blob"],
        content: &["command", "detail", "git_effects"],
    },
    Entity {
        file: "tool_steps",
        sql: "SELECT s.*, c.run_id IN (CLEARED) AS content_cleared FROM tool_step s
              JOIN tool_call c ON c.id = s.tool_call_id WHERE c.run_id IN (RUNS) ORDER BY s.rowid",
        key: &["tool_call_id", "step"],
        blobs: &["output_blob"],
        content: &["target", "detail"],
    },
    Entity {
        file: "approvals",
        sql: "SELECT p.*, p.run_id IN (CLEARED) AS content_cleared FROM approval p
              WHERE p.run_id IN (RUNS) ORDER BY p.rowid",
        key: &["id"],
        blobs: &[],
        content: &["resources", "purpose", "detail"],
    },
    Entity {
        file: "run_events",
        sql: "SELECT e.*, 0 AS content_cleared FROM run_event e WHERE e.run_id IN (RUNS)
              ORDER BY e.run_id, e.seq",
        key: &["run_id", "seq"],
        blobs: &[],
        content: &[],
    },
    Entity {
        file: "run_event_gaps",
        sql: "SELECT g.*, 0 AS content_cleared FROM run_event_gap g WHERE g.run_id IN (RUNS)
              ORDER BY g.run_id, g.from_seq",
        key: &["run_id", "from_seq"],
        blobs: &[],
        content: &[],
    },
    Entity {
        file: "price_rules",
        sql: "SELECT p.*, 0 AS content_cleared FROM price_rule p
              WHERE p.service_id IN (SELECT model_service_id FROM run WHERE id IN (RUNS)) ORDER BY p.seq",
        key: &["seq"],
        blobs: &[],
        content: &[],
    },
];

/// 一行导出记录：核心库列按原名与原值，另附它是否属于内容已清理的 Run。
pub struct ExportRow {
    pub fields: Map<String, Value>,
    pub content_cleared: bool,
}

/// Blob 的登记事实。
pub struct BlobFacts {
    pub byte_len: i64,
    pub media_type: String,
}

/// 只读一致快照：创建时开始的读事务一直保持到它被丢弃。
pub struct TraceSnapshot {
    conn: Connection,
    corruption: std::sync::Arc<super::StoreCorruptionGate>,
}

impl Drop for TraceSnapshot {
    fn drop(&mut self) {
        if let Some(msg) = super::read_corruption_err(&self.conn) {
            self.corruption.trip(
                vec![msg],
                durio_protocol::app::StoreCorruptionSource::Runtime,
            );
        }
    }
}

impl CoreStore {
    pub fn trace_snapshot(&self) -> rusqlite::Result<TraceSnapshot> {
        let path = self.conn.path().ok_or(rusqlite::Error::InvalidQuery)?;
        let observe = |err: rusqlite::Error| {
            if CoreStore::is_corruption_error(&err) {
                self.enter_read_only_halt();
                self.corruption.trip(
                    vec![err.to_string()],
                    durio_protocol::app::StoreCorruptionSource::Runtime,
                );
            }
            err
        };
        let conn =
            Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(observe)?;
        conn.execute_batch("BEGIN").map_err(observe)?;
        // 读事务在第一次读取时取定快照。
        conn.query_row("SELECT count(*) FROM run", [], |r| r.get::<_, i64>(0))
            .map_err(observe)?;
        Ok(TraceSnapshot {
            conn,
            corruption: self.corruption.clone(),
        })
    }
}

impl TraceSnapshot {
    pub fn selected_runs_in(
        &self,
        scope: super::runs::RunScope<'_>,
        selection: &RunSelection,
    ) -> rusqlite::Result<Vec<String>> {
        super::runs::selected_runs_in(&self.conn, scope, selection)
    }

    /// 逐行交出一类实体的记录。
    pub fn each_row<E: From<rusqlite::Error>>(
        &self,
        entity: &Entity,
        runs: &str,
        mut row: impl FnMut(ExportRow) -> Result<(), E>,
    ) -> Result<(), E> {
        let sql = entity.sql.replace("RUNS", RUNS).replace("CLEARED", CLEARED);
        let mut statement = self.conn.prepare(&sql)?;
        let names: Vec<String> = statement
            .column_names()
            .into_iter()
            .map(str::to_owned)
            .collect();
        let mut rows = statement.query([runs])?;
        while let Some(found) = rows.next()? {
            let mut fields = Map::new();
            for (at, name) in names.iter().enumerate() {
                fields.insert(name.clone(), json_value(found.get_ref(at)?));
            }
            let content_cleared = fields.remove("content_cleared") == Some(Value::from(1));
            row(ExportRow {
                fields,
                content_cleared,
            })?;
        }
        Ok(())
    }

    /// `runs`（JSON 数组）里内容已清理的 Run。
    pub fn content_cleared(&self, runs: &str) -> rusqlite::Result<Vec<String>> {
        self.conn
            .prepare(
                "SELECT id FROM run WHERE id IN (SELECT value FROM json_each(?1))
                 AND content_cleared_at IS NOT NULL ORDER BY rowid",
            )?
            .query_map([runs], |r| r.get(0))?
            .collect()
    }

    pub fn blob(&self, id: &str) -> rusqlite::Result<Option<BlobFacts>> {
        use rusqlite::OptionalExtension;
        self.conn
            .query_row(
                "SELECT byte_len, media_type FROM blob WHERE id = ?1",
                [id],
                |r| {
                    Ok(BlobFacts {
                        byte_len: r.get(0)?,
                        media_type: r.get(1)?,
                    })
                },
            )
            .optional()
    }

    /// 计价与 usage 统计所需：Run 的 Binding 与模型调用。
    pub fn usage(
        &self,
        run_id: &str,
    ) -> rusqlite::Result<(ProviderBinding, Vec<ModelRequestView>)> {
        Ok((
            super::runs::binding(&self.conn, run_id)?,
            super::runs::model_requests(&self.conn, run_id)?,
        ))
    }

    pub fn price_book(&self) -> rusqlite::Result<PriceBook> {
        super::prices::price_book(&self.conn)
    }

    /// 指定作用域的历史缺口（票 130／148）：彻底清除过的范围与时间。
    pub fn history_gaps_in(
        &self,
        scope: super::runs::RunScope<'_>,
    ) -> rusqlite::Result<Vec<durio_protocol::app::HistoryGap>> {
        match scope {
            super::runs::RunScope::Workspace(workspace_id) => {
                super::erasure::gaps(&self.conn, "WHERE workspace_id = ?1", workspace_id)
            }
            super::runs::RunScope::Project(project_id) => {
                super::erasure::gaps(&self.conn, "WHERE project_id = ?1", project_id)
            }
            super::runs::RunScope::ProjectWorkspace {
                project_id,
                workspace_id,
            } => super::erasure::gaps_for_project_workspace(&self.conn, project_id, workspace_id),
        }
    }
}

fn json_value(value: ValueRef<'_>) -> Value {
    match value {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(n) => Value::from(n),
        ValueRef::Real(x) => Value::from(x),
        ValueRef::Text(text) => Value::from(String::from_utf8_lossy(text).into_owned()),
        ValueRef::Blob(bytes) => Value::from(crate::blob_store::hex(bytes)),
    }
}
