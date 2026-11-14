//! Git 效果和 ToolCall 结局同事务保存；终端按完整观察时段核对，而非只看结束时仍活跃的实例。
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
        *attribution_uncertain |= terminal_overlap(conn, tool_call_id, *started_at, *ended_at)?;
    }
    Ok(Some(
        serde_json::to_string(&effects).expect("Git 效果可序列化"),
    ))
}

fn terminal_overlap(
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
        )",
        params![tool_call_id, from, until],
        |row| row.get(0),
    )
}
