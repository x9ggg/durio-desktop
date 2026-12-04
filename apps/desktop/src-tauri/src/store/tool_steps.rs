//! 文件工具 ToolCall 的逐步记录（票 61；票 11 工具过程、票 19 两段式）。
//!
//! - 每一步交出前先登记（运行中：动作与目标），有结局后记下实际结果；结局只能写一次。
//! - 最后一步的结局与 ToolCall 的结局同一事务写入；前面各步（edit 的读取）只记在这里。

use rusqlite::params;

use super::CoreStore;
use super::runs::insert_blob;
use super::tools::{ToolCallEnd, finish_call, state_columns};
use crate::blob_store::BlobRef;
use crate::shared::now_millis;

/// 交出前登记的一步：所属 ToolCall、序号、动作与目标的真实路径（grep／find 是搜索的位置，abandon 没有）。
pub struct NewToolStep<'a> {
    pub tool_call_id: &'a str,
    pub step: u32,
    pub op: &'a str,
    pub target: Option<&'a str>,
}

impl CoreStore {
    /// 登记一步（运行中）。同一 ToolCall 的同一序号只能登记一次。
    pub fn begin_tool_step(&mut self, new: &NewToolStep<'_>) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO tool_step (tool_call_id, step, op, target, state, requested_at)
             VALUES (?1, ?2, ?3, ?4, 'running', ?5)",
            params![new.tool_call_id, new.step, new.op, new.target, now_millis()],
        )?;
        Ok(())
    }

    /// 记下一步的结局；`last` 时同一事务记下 ToolCall 的结局。只对运行中的那一步生效，否则报错。
    pub fn finish_tool_step(
        &mut self,
        tool_call_id: &str,
        step: u32,
        end: &ToolCallEnd<'_>,
        last: bool,
    ) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        let now = now_millis();
        if let Some(output) = end.output {
            insert_blob(&tx, output, now)?;
        }
        let (state, exit_code, signal, detail) = state_columns(end.state);
        let changed = tx.execute(
            "UPDATE tool_step SET state = ?3, exit_code = ?4, signal = ?5, detail = ?6, output_blob = ?7,
                ended_at = ?8
             WHERE tool_call_id = ?1 AND step = ?2 AND state = 'running'",
            params![
                tool_call_id,
                step,
                state,
                exit_code,
                signal,
                detail,
                end.output.map(BlobRef::id),
                now
            ],
        )?;
        if changed != 1 {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        if last {
            finish_call(&tx, tool_call_id, end, now)?;
        } else if let Some((leader, collection)) = end.process {
            if matches!(
                collection,
                durio_protocol::supervisor::ProcessCollection::Pending { .. }
            ) {
                let collection = serde_json::to_string(collection).expect("收束结果可序列化");
                tx.execute(
                    "UPDATE tool_call SET process_leader = coalesce(?2, process_leader), collection = ?3
                     WHERE id = ?1 AND state = 'running'",
                    params![tool_call_id, leader, collection],
                )?;
            } else {
                // 多步文件工具（如 edit）的前序步已干净退出且收束完成：清除在途交出标记，避免暂停结算误判未决 writer（票 172）。
                tx.execute(
                    "UPDATE tool_call SET handed_over_at = NULL, process_leader = NULL, process_started = NULL
                     WHERE id = ?1 AND state = 'running'",
                    [tool_call_id],
                )?;
            }
        } else {
            tx.execute(
                "UPDATE tool_call SET handed_over_at = NULL, process_leader = NULL, process_started = NULL
                 WHERE id = ?1 AND state = 'running'",
                [tool_call_id],
            )?;
        }
        tx.commit()
    }
}

#[cfg(test)]
mod tests;
