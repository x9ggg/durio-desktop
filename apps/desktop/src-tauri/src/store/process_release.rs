//! 72-A：身份不足的宿主遗留 writer 的用户裁定。原执行结局与 OS 收束记录保持不变。
//! 恢复身份只能由启动核对登记；确认与最后一个 writer 的批次结果在同一事务提交。

use durio_protocol::recovery::{
    ConfirmProcessRelease, ProcessRecovery, RecoveryTarget, UserProcessRelease,
};
use durio_protocol::supervisor::ProcessCollection;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::Deserialize;

use super::batches::parse_json;
use super::recovery::UNSETTLED_WRITERS;
use super::{CoreStore, checkpoint_root};
use crate::baseline::Capture;
use crate::shared::now_millis;
use crate::workspace_files::RegisteredRoot;

/// 快照也保留 SQL binding 内的交出/结局时刻；这里只投影 UI 所需部分，不从缺失字段推造事实。
#[derive(Deserialize)]
struct Binding {
    run_id: Option<String>,
    session_id: Option<String>,
    command: String,
    workspace_root: String,
    process_leader: Option<u32>,
    process_started: Option<i64>,
    collection: String,
}

/// 只在 reconcile 事务结束前为仍符合条件的原宿主遗留对象创建不可变快照；重复启动不换身份。
pub(super) fn register_unknown(tx: &Transaction<'_>, now: i64) -> rusqlite::Result<()> {
    let rows = tx.prepare(
        "SELECT c.kind, c.holder_id, c.binding FROM recovery_process_current c
         WHERE c.eligible AND NOT EXISTS (SELECT 1 FROM process_recovery p WHERE p.kind = c.kind AND p.holder_id = c.holder_id)",
    )?.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (kind, holder, binding) in rows {
        tx.execute(
            "INSERT INTO process_recovery (id, kind, holder_id, binding, recorded_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![uuid::Uuid::now_v7().to_string(), kind, holder, binding, now],
        )?;
    }
    Ok(())
}

const SELECT: &str =
    "SELECT p.id, p.kind, p.holder_id, p.binding, p.recorded_at, p.confirmed_at, p.note,
       coalesce(c.eligible AND c.binding = p.binding, 0),
       bji.job_id
    FROM process_recovery p
    LEFT JOIN recovery_process_current c ON c.kind = p.kind AND c.holder_id = p.holder_id
    LEFT JOIN background_job_instance bji ON p.kind = 'instance' AND bji.instance_id = p.holder_id";

impl CoreStore {
    pub fn process_recoveries(&self, run_id: &str) -> rusqlite::Result<Vec<ProcessRecovery>> {
        self.rows(
            &format!("{SELECT} WHERE json_extract(p.binding, '$.run_id') = ?1 ORDER BY p.rowid"),
            run_id,
            recovery_row,
        )
    }

    /// 按终端实例 ID 查询逐实例人工释放记录（支持 `source_run_id = NULL` 的独立后台作业与 PID 复用不可核实实例；票 176）。
    pub fn instance_process_recovery(
        &self,
        instance_id: &str,
    ) -> rusqlite::Result<Option<ProcessRecovery>> {
        self.conn
            .query_row(
                &format!("{SELECT} WHERE p.kind = 'instance' AND p.holder_id = ?1"),
                [instance_id],
                recovery_row,
            )
            .optional()
    }

    /// 按恢复记录 ID 查询单条宿主遗留进程记录（票 176）。
    pub fn process_recovery_by_id(&self, id: &str) -> rusqlite::Result<Option<ProcessRecovery>> {
        by_id(&self.conn, id)
    }

    /// 没有可靠提交就没有解除：结果捕获或任何 SQL 失败使整个用户裁定事务回滚。
    /// capture 在仍持有实际 Workspace lease 和本库写锁时调用，不会启动命令或向进程发信号。
    pub fn confirm_process_release(
        &mut self,
        request: &ConfirmProcessRelease,
        capture: impl Fn(&RegisteredRoot) -> Result<Capture, String>,
    ) -> Result<ProcessRecovery, String> {
        let note = explanation(request)?;
        let tx = self.conn.transaction().map_err(unrecorded)?;
        let confirmed = record_confirmation(&tx, request, note, &capture)?;
        tx.commit().map_err(unrecorded)?;
        Ok(confirmed)
    }
}

fn record_confirmation(
    tx: &Transaction<'_>,
    request: &ConfirmProcessRelease,
    note: &str,
    capture: &impl Fn(&RegisteredRoot) -> Result<Capture, String>,
) -> Result<ProcessRecovery, String> {
    let item = required(tx, &request.recovery_id)?;
    validate(&item, request, note)?;
    if item.release.is_some() {
        return Ok(item);
    }
    tx.execute("UPDATE process_recovery SET confirmed_at = ?2, note = ?3 WHERE id = ?1 AND confirmed_at IS NULL",
        params![item.id, now_millis(), note]).map_err(unrecorded)?;
    if let Some(run_id) = item.run_id.as_deref() {
        settle_results(tx, run_id, capture)?;
    }
    required(tx, &item.id)
}

fn required(conn: &Connection, id: &str) -> Result<ProcessRecovery, String> {
    by_id(conn, id)
        .map_err(unrecorded)?
        .ok_or("此宿主遗留对象不存在".into())
}

fn explanation(request: &ConfirmProcessRelease) -> Result<&str, String> {
    if !request.processes_stopped {
        return Err("必须明确确认此对象的相关进程已经停止".into());
    }
    let note = request.note.trim();
    if note.is_empty() || note.chars().count() > 1000 {
        return Err("请填写 1–1000 字的确认说明".into());
    }
    Ok(note)
}

fn validate(
    item: &ProcessRecovery,
    request: &ConfirmProcessRelease,
    note: &str,
) -> Result<(), String> {
    if item.run_id != request.run_id || item.target != request.target {
        return Err("确认必须绑定展示的原 Run 和 ToolCall/实例".into());
    }
    if let Some(release) = &item.release {
        if release.applies && release.note == note {
            return Ok(());
        }
        return Err("旧确认内容或对象已变化，请重新查询原记录".into());
    }
    if !item.can_confirm {
        return Err("对象状态已变化、已核对或不再符合身份不明条件，不能解除".into());
    }
    Ok(())
}

fn settle_results(
    tx: &Transaction<'_>,
    run_id: &str,
    capture: &impl Fn(&RegisteredRoot) -> Result<Capture, String>,
) -> Result<(), String> {
    if pending_writers(tx, run_id)? {
        return Ok(());
    }
    for (id, root) in missing_results(tx, run_id)? {
        let captured = capture(&root)?;
        super::review::insert_result(tx, &id, &root.path, &captured).map_err(unrecorded)?;
    }
    Ok(())
}

fn pending_writers(tx: &Transaction<'_>, run_id: &str) -> Result<bool, String> {
    tx.query_row(&format!("WITH writer(run_id) AS ({UNSETTLED_WRITERS}) SELECT EXISTS (SELECT 1 FROM writer WHERE run_id = ?1)"), [run_id], |r| r.get(0)).map_err(unrecorded)
}

fn missing_results(
    tx: &Transaction<'_>,
    run_id: &str,
) -> Result<Vec<(String, RegisteredRoot)>, String> {
    let batches = tx.prepare("SELECT b.id, k.root_path, w.root_volume, w.root_object
        FROM change_batch b JOIN code_checkpoint k ON k.id = b.baseline_id
        LEFT JOIN workspace w ON w.id = b.workspace_id AND w.root_path = k.root_path
        WHERE b.run_id = ?1 AND b.state IN ('open', 'released')
          AND NOT EXISTS (SELECT 1 FROM checkpoint_gap g WHERE g.checkpoint_id = b.baseline_id)
          AND NOT EXISTS (SELECT 1 FROM change_batch_result r WHERE r.batch_id = b.id) ORDER BY b.rowid")
        .map_err(unrecorded)?.query_map([run_id], |r| Ok((r.get(0)?, checkpoint_root(r, 1, 2)?)))
        .map_err(unrecorded)?.collect::<rusqlite::Result<Vec<_>>>().map_err(unrecorded)?;
    Ok(batches)
}

fn by_id(conn: &Connection, id: &str) -> rusqlite::Result<Option<ProcessRecovery>> {
    conn.query_row(&format!("{SELECT} WHERE p.id = ?1"), [id], recovery_row)
        .optional()
}

fn recovery_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ProcessRecovery> {
    let (id, binding, target, recorded_at) = identity(row)?;
    let current = row.get(7)?;
    let job_id: Option<String> = row.get(8)?;
    let release = release(row, current)?;
    Ok(ProcessRecovery {
        id,
        target,
        run_id: binding.run_id,
        job_id,
        command: binding.command,
        workspace_root: binding.workspace_root,
        process_leader: binding.process_leader,
        process_started: binding.process_started,
        collection: parse_json::<ProcessCollection>(&binding.collection)?,
        recorded_at,
        can_confirm: current && release.is_none(),
        release,
    })
}

fn identity(row: &rusqlite::Row<'_>) -> rusqlite::Result<(String, Binding, RecoveryTarget, i64)> {
    let binding: Binding = parse_json(&row.get::<_, String>(3)?)?;
    let target = target(row, &binding)?;
    Ok((row.get(0)?, binding, target, row.get(4)?))
}

fn target(row: &rusqlite::Row<'_>, binding: &Binding) -> rusqlite::Result<RecoveryTarget> {
    let kind: String = row.get(1)?;
    Ok(if kind == "toolCall" {
        RecoveryTarget::ToolCall {
            tool_call_id: row.get(2)?,
        }
    } else {
        RecoveryTarget::Instance {
            session_id: binding.session_id.clone().unwrap_or_default(),
            instance_id: row.get(2)?,
        }
    })
}

fn release(row: &rusqlite::Row<'_>, applies: bool) -> rusqlite::Result<Option<UserProcessRelease>> {
    let confirmed_at: Option<i64> = row.get(5)?;
    confirmed_at
        .map(|confirmed_at| {
            Ok(UserProcessRelease {
                confirmed_at,
                note: row.get(6)?,
                applies,
            })
        })
        .transpose()
}

fn unrecorded(error: rusqlite::Error) -> String {
    format!("用户确认与批次结果没有提交，占用保持：{error}")
}

#[cfg(test)]
mod tests;
