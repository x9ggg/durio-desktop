//! Git 效果和 ToolCall 结局同事务保存；终端与面板 Git 操作按完整观察时段核对，而非只看结束时仍活跃的实例。
use durio_protocol::git_effects::ToolGitEffects;
use rusqlite::{Connection, params};

pub(super) fn record(
    conn: &Connection,
    tool_call_id: &str,
    effects: Option<&ToolGitEffects>,
) -> rusqlite::Result<Option<String>> {
    let Some(mut effects) = effects.cloned() else {
        return Ok(None);
    };
    if let ToolGitEffects::Changed {
        attribution_uncertain,
        started_at,
        ended_at,
        ..
    } = &mut effects
    {
        *attribution_uncertain |= user_overlap(conn, tool_call_id, *started_at, *ended_at)?;
    }
    Ok(Some(
        serde_json::to_string(&effects).expect("Git 效果可序列化"),
    ))
}

/// 观察时段内该 Workspace 有终端实例或用户在面板发起的 Git 操作；结果没能记下的面板操作在发起它的那次应用运行
/// 里视作仍在进行，宿主重启核对后以核对时刻为它的最晚结束（[`super::CoreStore::reconcile_last_run`]）。
/// 面板意图在记下 Git 效果之前登记才会被看到，所以只需核对它在观察开始之后才结束（或尚未结束）。
fn user_overlap(
    conn: &Connection,
    tool_call_id: &str,
    from: i64,
    until: i64,
) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS (
            SELECT 1 FROM tool_call t JOIN run r ON r.id = t.run_id
            JOIN terminal_session s ON s.workspace_id = r.workspace_id
            JOIN terminal_instance i ON i.session_id = s.id
            WHERE t.id = ?1 AND i.started_at <= ?3 AND (i.ended_at IS NULL OR i.ended_at >= ?2)
                AND i.end_state IS NOT 'startFailed'
        ) OR EXISTS (
            SELECT 1 FROM tool_call t JOIN run r ON r.id = t.run_id
            JOIN git_panel_operation g ON g.workspace_id = r.workspace_id
            WHERE t.id = ?1 AND coalesce(g.ended_at, g.reconciled_at, ?2) >= ?2
        )",
        params![tool_call_id, from, until],
        |row| row.get(0),
    )
}

/// 某次 ToolCall 上已记录的 Git 效果，及它所在的 Run。
pub(crate) struct RecordedGitEffect {
    pub run_id: String,
    pub tool_call_id: String,
    pub tool: String,
    pub at: i64,
    pub observation: ToolGitEffects,
}

impl super::CoreStore {
    /// 该 Workspace 各 Run 的 ToolCall 上记下的 Git 效果，按 ToolCall 登记时刻。
    pub(crate) fn workspace_git_effects(
        &self,
        workspace_id: &str,
    ) -> rusqlite::Result<Vec<RecordedGitEffect>> {
        self.conn
            .prepare(
                "SELECT t.run_id, t.id, t.tool, t.requested_at, t.git_effects
                 FROM tool_call t JOIN run r ON r.id = t.run_id
                 WHERE r.workspace_id = ?1 AND t.git_effects IS NOT NULL
                 ORDER BY t.requested_at, t.id",
            )?
            .query_map([workspace_id], |row| {
                Ok(RecordedGitEffect {
                    run_id: row.get(0)?,
                    tool_call_id: row.get(1)?,
                    tool: row.get(2)?,
                    at: row.get(3)?,
                    observation: super::batches::parse_json(&row.get::<_, String>(4)?)?,
                })
            })?
            .collect()
    }
}
