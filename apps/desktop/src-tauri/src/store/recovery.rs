//! 重开后启动时核对上次进程留下的事实（票 72；票 10「继续、重连、重建和重试」与「窗口、退出、休眠和故障」第 5 条）。
//!
//! 先恢复记录：已记下的停止意图先落实；上次的执行随宿主结束，不能重连，也不在这里重放或重启；结局没有记下的
//! 命令与实例保持未知；它们的进程是否仍在由宿主另行核对（[`Leftovers`]），核对确认之前依赖它们的写入归属保持占用。

use durio_protocol::supervisor::ProcessCollection;
use rusqlite::{Transaction, params};

use super::CoreStore;
use crate::shared::now_millis;

/// 宿主重新启动时结束的未结束 Run（没有停止请求时）的原因。
pub const RUN_INTERRUPTED: &str = "宿主已重新启动：上次的执行已随之结束，不会自动重放；\
     需要继续时在该任务中发送，宿主会创建新 Run";
/// 重启前没有交给执行监督器的命令。
pub const CALL_NEVER_HANDED_OVER: &str = "宿主重新启动前命令没有交给执行监督器，未执行";
/// 重启前已交出、没有收到结局的命令或实例。
pub const OUTCOME_UNKNOWN: &str = "宿主已重新启动，没有收到结局，实际结果未知";
/// 重启后尚未核对进程组。
pub const COLLECTION_CHECKING: &str = "宿主重新启动后核对其进程组中";
/// 没有记下组长（或它的启动时刻）：无法核对，也不发信号。
pub const IDENTITY_UNKNOWN: &str = "命令进程的身份不明，无法核对它的进程组";

macro_rules! active_terminal_instance_sql {
    () => {
        "(i.ended_at IS NULL OR json_extract(i.collection, '$.state') = 'pending')
         AND NOT EXISTS (SELECT 1 FROM recovery_process_release p WHERE p.kind = 'instance' AND p.holder_id = i.id)"
    };
}

macro_rules! unsettled_tool_call_sql {
    () => {
        "(json_extract(c.collection, '$.state') = 'pending'
          OR (c.state = 'running'
              AND (c.handed_over_at IS NOT NULL OR c.process_leader IS NOT NULL)
              AND (NOT EXISTS (SELECT 1 FROM tool_step s WHERE s.tool_call_id = c.id)
                   OR EXISTS (SELECT 1 FROM tool_step s WHERE s.tool_call_id = c.id AND s.state = 'running'))))
         AND NOT EXISTS (SELECT 1 FROM recovery_process_release p WHERE p.kind = 'toolCall' AND p.holder_id = c.id)"
    };
}

/// 终端实例仍运行中或进程收束未决且未经用户解除的唯一 SQL 谓词（供恢复与项目归档共用）。
pub(super) const ACTIVE_TERMINAL_INSTANCE: &str = active_terminal_instance_sql!();

/// 命令仍交出运行中或进程收束未决且未经用户解除的唯一 SQL 谓词（供恢复、项目清除与工作目录移除共用）。
pub(super) const UNSETTLED_TOOL_CALL: &str = unsettled_tool_call_sql!();

/// 仍可写入或收束未决的写入者；结局、进程收束与批次快照是独立事实。
/// 经启动 Seatbelt profile 核验对目标 Workspace 只读的后台作业（`read_only_verified = 1`）不占用写入归属（票 174）。
pub(super) const UNSETTLED_WRITERS: &str = concat!(
    "SELECT run_id FROM tool_call c WHERE ",
    unsettled_tool_call_sql!(),
    " UNION SELECT coalesce(j.source_run_id, i.run_id) FROM terminal_instance i
       LEFT JOIN background_job_instance bji ON bji.instance_id = i.id
       LEFT JOIN background_job j ON j.id = bji.job_id
       WHERE coalesce(j.read_only_verified, 0) = 0 AND ",
    active_terminal_instance_sql!()
);

/// 上次进程留下、需要核对实际进程的一项。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftProcess {
    pub holder: Holder,
    /// 它占用写入归属所属的 Run（终端用户自己的实例不占用，为 None）。
    pub run_id: Option<String>,
    /// 记下的组长 pid 与它的启动时刻（微秒）；没有记下组长时为 None。
    pub process: Option<(u32, Option<u64>)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Holder {
    ToolCall(String),
    /// 终端实例与它的会话。
    Instance {
        instance: String,
        session: String,
    },
}

/// 需要恢复写入归属的完整基线批次；尚无结果，或写入者仍未收束（已有快照不证明进程收束）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftBatch {
    pub batch_id: String,
    pub run_id: String,
    pub workspace_id: String,
    /// 基线捕获时的根目录。
    pub root: String,
}

/// 核对的持久部分得出的、需要宿主继续处理的事实。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Leftovers {
    /// 本次结束的 Run（按受理顺序）。
    pub runs: Vec<String>,
    pub processes: Vec<LeftProcess>,
    pub batches: Vec<LeftBatch>,
}

impl CoreStore {
    /// 全部 Workspace 的实际执行资源仍在运行或收束未决；适用的逐对象用户解除单列保留，不冒充 OS 收束。
    pub fn has_unsettled_processes(&self) -> rusqlite::Result<bool> {
        self.conn.query_row(
            &format!("SELECT EXISTS (SELECT 1 FROM ({UNSETTLED_WRITERS}))"),
            [],
            |row| row.get(0),
        )
    }

    /// 指定 Run（或来源于它的作业）此刻是否仍有未收束的写入者（票 172 暂停释锁核验）。
    pub fn run_has_unsettled_writers(&self, run_id: &str) -> rusqlite::Result<bool> {
        self.conn.query_row(
            &format!(
                "WITH unsettled_writer(run_id) AS ({UNSETTLED_WRITERS})
                 SELECT EXISTS (SELECT 1 FROM unsettled_writer WHERE run_id = ?1)"
            ),
            [run_id],
            |r| r.get(0),
        )
    }

    /// 批次的 Run（或来源于它的作业）仍有未收束的写入者：不能把退出／析构当成最终结果捕获的依据。
    pub fn batch_has_unsettled_writers(&self, batch_id: &str) -> rusqlite::Result<bool> {
        self.conn.query_row(
            &format!(
                "WITH unsettled_writer(run_id) AS ({UNSETTLED_WRITERS})
                 SELECT EXISTS (SELECT 1 FROM change_batch b JOIN unsettled_writer p ON p.run_id = b.run_id
                   WHERE b.id = ?1)"
            ),
            [batch_id],
            |r| r.get(0),
        )
    }

    /// 一个事务：结束上次进程留下的未结束 Run（有停止请求的按停止结束）并释放它们的批次，按交出事实结束执行中的
    /// ToolCall 与其步骤，把未结束的终端实例记为丢失，给结果未记下的面板 Git 操作记下核对时刻；每次都返回全部收束未确认的进程，已记录的结局不改写。
    /// `instance_lost` 是实例丢失的原因。
    pub fn reconcile_last_run(&mut self, instance_lost: &str) -> rusqlite::Result<Leftovers> {
        let tx = self.conn.transaction()?;
        let now = now_millis();
        let runs = texts(
            &tx,
            "SELECT id FROM run WHERE status IN ('accepted', 'running') ORDER BY rowid",
        )?;
        // 先于结束 Run 与实例取出：写入者在上次退出时可能仍在写的批次。
        let batches = unsettled_batches(&tx)?;
        end_runs(&tx, now)?;
        for run_id in &runs {
            super::fts::sync_run_output(&tx, run_id)?;
        }
        let mut processes = end_calls(&tx, now)?;
        processes.extend(end_instances(&tx, now, instance_lost)?);
        super::process_release::register_unknown(&tx, now)?;
        // 上次的宿主已终止（数据区只由一个进程持有），它没走完的恢复在开放维护与清除之前了结（评审修复 D-1）。
        super::restore::settle_restores(&tx, None, now)?;
        super::replace::settle_replace_undos(&tx, None, now)?;
        // 票 173：崩溃重启后未交出的 queued 项保留待用户确认启动/取消（绝不自动启动），
        // claiming/starting 项标为 reconcile_needed，中断 Run 的未消化追问标为 unconsumed。
        CoreStore::reconcile_queue_in_tx(&tx, now)?;
        CoreStore::reconcile_followups_in_tx(&tx, now, RUN_INTERRUPTED)?;
        tx.commit()?;
        Ok(Leftovers {
            runs,
            processes,
            batches,
        })
    }
}

fn texts(tx: &Transaction<'_>, sql: &str) -> rusqlite::Result<Vec<String>> {
    tx.prepare(sql)?.query_map([], |r| r.get(0))?.collect()
}

/// 基线完整、属于未结束 Run 或仍有未收束写入者的批次，按建立顺序；已有结果不能覆盖未决占用。
fn unsettled_batches(tx: &Transaction<'_>) -> rusqlite::Result<Vec<LeftBatch>> {
    tx.prepare(&format!(
        "WITH unsettled_writer(run_id) AS ({UNSETTLED_WRITERS})
         SELECT b.id, b.run_id, b.workspace_id, k.root_path FROM change_batch b
         JOIN code_checkpoint k ON k.id = b.baseline_id
         WHERE b.state IN ('open', 'released')
           AND (NOT EXISTS (SELECT 1 FROM change_batch_result x WHERE x.batch_id = b.id)
                OR b.run_id IN (SELECT run_id FROM unsettled_writer))
           AND NOT EXISTS (SELECT 1 FROM checkpoint_gap g WHERE g.checkpoint_id = b.baseline_id)
           AND b.run_id IN (
             SELECT id FROM run WHERE status IN ('accepted', 'running')
             UNION SELECT run_id FROM unsettled_writer)
         ORDER BY b.rowid",
    ))?
    .query_map([], |r| {
        Ok(LeftBatch {
            batch_id: r.get(0)?,
            run_id: r.get(1)?,
            workspace_id: r.get(2)?,
            root: r.get(3)?,
        })
    })?
    .collect()
}

/// 停止意图先落实：已请求停止的按停止结束，其余按宿主重启结束；它们仍在捕获或已打开的批次释放（结果等写入者收束
/// 后记下）；结果没记下的面板 Git 操作同样随上次运行结束。
fn end_runs(tx: &Transaction<'_>, now: i64) -> rusqlite::Result<()> {
    tx.execute(
        "UPDATE run SET status = 'aborted', ended_at = ?1, reconciled_at = ?1,
             status_detail = '上次退出前已请求停止（' || coalesce(stop_reason, '') ||
               '）；宿主重新启动后按停止结束，原执行已不在'
         WHERE status IN ('accepted', 'running') AND stop_requested_at IS NOT NULL",
        [now],
    )?;
    tx.execute(
        "UPDATE run SET status = 'failed', failure_stage = 'gateway', status_detail = ?2,
             ended_at = ?1, reconciled_at = ?1
         WHERE status IN ('accepted', 'running')",
        params![now, RUN_INTERRUPTED],
    )?;
    tx.execute(
        "UPDATE change_batch SET state = 'released', ended_at = ?1 WHERE state IN ('capturing', 'open')",
        [now],
    )?;
    end_panel_operations(tx, now)
}

/// 执行中的 ToolCall：没有交出事实（交出时刻或组长）的未执行；其余结局未知、收束未确认。
/// 它们执行中的步骤随之结束；再返回全部未决进程，包括已记下实际退出或前次核对后仍未知的调用。
fn end_calls(tx: &Transaction<'_>, now: i64) -> rusqlite::Result<Vec<LeftProcess>> {
    tx.execute(
        "UPDATE tool_call SET state = 'unknown', detail = ?2, ended_at = ?1,
             collection = CASE WHEN process_leader IS NULL OR process_started IS NULL THEN ?4 ELSE ?3 END
         WHERE state = 'running' AND (handed_over_at IS NOT NULL OR process_leader IS NOT NULL)",
        params![now, OUTCOME_UNKNOWN, checking(), unidentified()],
    )?;
    tx.execute(
        "UPDATE tool_call SET state = 'notStarted', detail = ?2, ended_at = ?1 WHERE state = 'running'",
        params![now, CALL_NEVER_HANDED_OVER],
    )?;
    tx.execute(
        "UPDATE tool_step SET ended_at = ?1,
             state = (SELECT c.state FROM tool_call c WHERE c.id = tool_step.tool_call_id),
             detail = (SELECT c.detail FROM tool_call c WHERE c.id = tool_step.tool_call_id)
         WHERE state = 'running'",
        [now],
    )?;
    left_processes(
        tx,
        "SELECT id, NULL, run_id, process_leader, process_started FROM tool_call
         WHERE json_extract(collection, '$.state') = 'pending'
           AND NOT EXISTS (SELECT 1 FROM recovery_process_release p WHERE p.kind = 'toolCall' AND p.holder_id = tool_call.id)
         ORDER BY rowid",
        |id, _| Holder::ToolCall(id),
    )
}

/// 未结束的终端实例记为丢失、收束未确认；返回全部未决进程，不依赖实例是否已结束。开发服务器的实例占用它所属 Run 的写入归属，被接管的
/// 实例占用来源 Run 的（作业持有它）；用户自己的终端不占用。
fn end_instances(
    tx: &Transaction<'_>,
    now: i64,
    detail: &str,
) -> rusqlite::Result<Vec<LeftProcess>> {
    tx.execute(
        "UPDATE terminal_instance SET ended_at = ?1, end_state = 'lost', detail = ?2,
             suspended_at = NULL,
             collection = CASE WHEN process_leader IS NULL OR process_started IS NULL THEN ?4 ELSE ?3 END
         WHERE ended_at IS NULL",
        params![now, detail, checking(), unidentified()],
    )?;
    left_processes(
        tx,
        "SELECT i.id, i.session_id, coalesce(j.source_run_id, i.run_id), i.process_leader,
                i.process_started
         FROM terminal_instance i
         LEFT JOIN background_job_instance bji ON bji.instance_id = i.id
         LEFT JOIN background_job j ON j.id = bji.job_id
         WHERE json_extract(i.collection, '$.state') = 'pending'
           AND NOT EXISTS (SELECT 1 FROM recovery_process_release p WHERE p.kind = 'instance' AND p.holder_id = i.id)
         ORDER BY i.rowid",
        |instance, session| Holder::Instance {
            instance,
            session: session.unwrap_or_default(),
        },
    )
}

/// 结果没能记下的面板 Git 操作随上次应用运行结束（监督器在控制通道结束时强制终止命令）：记下核对时刻作为它的
/// 最晚结束，结果仍是未记下，不补造成功或失败。
fn end_panel_operations(tx: &Transaction<'_>, now: i64) -> rusqlite::Result<()> {
    tx.execute(
        "UPDATE git_panel_operation SET reconciled_at = ?1
         WHERE ended_at IS NULL AND reconciled_at IS NULL",
        [now],
    )?;
    Ok(())
}

/// 按 `sql` 读出遗留的进程：第 0 列身份、第 1 列（可为 NULL）附带的身份、第 2 列占用写入归属的 Run、第 3–4 列
/// 组长与它的启动时刻。
fn left_processes(
    tx: &Transaction<'_>,
    sql: &str,
    holder: impl Fn(String, Option<String>) -> Holder,
) -> rusqlite::Result<Vec<LeftProcess>> {
    tx.prepare(sql)?
        .query_map([], |r| {
            Ok(LeftProcess {
                holder: holder(r.get(0)?, r.get(1)?),
                run_id: r.get(2)?,
                process: process(r.get(3)?, r.get(4)?),
            })
        })?
        .collect()
}

fn process(leader: Option<u32>, started: Option<i64>) -> Option<(u32, Option<u64>)> {
    leader.map(|leader| (leader, started.map(|s| s as u64)))
}

fn pending(detail: &str) -> String {
    let collection = ProcessCollection::Pending {
        running: Vec::new(),
        detail: detail.to_owned(),
    };
    serde_json::to_string(&collection).expect("收束结果可序列化")
}

fn checking() -> String {
    pending(COLLECTION_CHECKING)
}

fn unidentified() -> String {
    pending(IDENTITY_UNKNOWN)
}

#[cfg(test)]
mod tests;
