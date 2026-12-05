//! 重开后启动时核对上次进程留下的事实（票 72；票 10「继续、重连、重建和重试」与「窗口、退出、休眠和故障」第 5 条）。
//!
//! 先恢复记录：已记下的停止意图先落实；上次的执行随宿主结束，不能重连，也不在这里重放或重启；结局没有记下的
//! 命令与实例保持未知；它们的进程是否仍在由宿主另行核对（[`Leftovers`]），核对确认之前依赖它们的写入归属保持占用。

use durio_platform::DirectoryIdentity;
use durio_protocol::supervisor::ProcessCollection;
use durio_protocol::terminal::DetachStage;
use rusqlite::{OptionalExtension, Transaction, params};

use super::terminals::parse_detach_stage;
use super::{CoreStore, recorded_identity};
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
    /// 它占用写入归属所属的 Run（终端用户自己的实例与独立后台作业为 None）。
    pub run_id: Option<String>,
    /// 属于独立后台作业或 Run 写入者（身份不明／验证失败时须保留在 `recovered_holds` 供人工释放）。
    pub needs_recovery_hold: bool,
    /// 记下的组长 pid 与它的启动时刻（微秒）；没有记下组长或验证失败（`recovery_unverified`）时为 None。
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

/// 上次崩溃前已 `armed`、待启动时经监督器身份验证与两段式 token 轮换重连的后台作业（票 176）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftDetachedJob {
    pub job_id: String,
    pub grant_id: String,
    pub instance_id: String,
    pub session_id: String,
    pub source_run_id: Option<String>,
    pub workspace_id: String,
    pub workspace_root: String,
    pub write_scope_json: String,
    pub read_only_verified: bool,
    pub grant_expires_at: Option<i64>,
    pub detach_stage: DetachStage,
    pub detached_socket: Option<String>,
    pub reattach_token_sha256: Option<String>,
    pub pending_token_sha256: Option<String>,
    pub token_generation: u64,
    pub pending_tx_id: Option<String>,
    pub supervisor_pid: Option<u32>,
    pub supervisor_started_micros: Option<u64>,
    pub boot_id: Option<String>,
    pub process: Option<(u32, Option<u64>)>,
    pub suspended_at: Option<i64>,
    pub stop_requested_at: Option<i64>,
    pub stop_reason: Option<String>,
    pub service_port: Option<u16>,
    pub service_address: Option<String>,
}

/// 启动预锁的写入占领来源（票 176：在开放任意写入入口前覆盖全部批次、未决进程与可重连作业）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartupClaimant {
    Batch(String),
    Holder(Holder),
    DetachedJob {
        job_id: String,
        instance_id: String,
        session_id: String,
    },
}

/// 单个启动预锁目标的 Workspace 与写范围事实（用于构造 `WriteScope` 并按重叠分量一次性预锁）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupWriteClaim {
    pub claimant: StartupClaimant,
    pub run_id: Option<String>,
    pub workspace_id: String,
    pub workspace_root: String,
    pub root_identity: Option<DirectoryIdentity>,
    pub write_scope_json: Option<String>,
}

/// 核对的持久部分得出的、需要宿主继续处理的事实。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Leftovers {
    /// 本次结束的 Run（按受理顺序）。
    pub runs: Vec<String>,
    pub processes: Vec<LeftProcess>,
    pub batches: Vec<LeftBatch>,
    /// 已 `armed`、待验证并重连的独立后台作业（票 176）。
    pub detached_jobs: Vec<LeftDetachedJob>,
    /// `staged` / `quit_disarmed` 或已结束作业遗留的 `(job_id, detached_socket)`，供宿主启动时清理残留文件与登记（票 176）。
    pub stale_detach_jobs: Vec<(String, Option<String>)>,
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
        // 先于结束 Run 与实例取出：写入者在上次退出时可能仍在写的批次，以及已 armed 的可重连后台作业。
        let batches = unsettled_batches(&tx)?;
        let detached_jobs = armed_detached_jobs(&tx)?;
        let stale_detach_jobs = clear_stale_detached_jobs(&tx)?;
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
            detached_jobs,
            stale_detach_jobs,
        })
    }

    /// 启动阶段收集全部需要预先加锁的写入范围（覆盖所有 `LeftBatch`、可写 `LeftProcess` 与可写 `LeftDetachedJob`，
    /// 包括 `source_run_id = NULL`、无批次作业及同工作区多作业；票 176）。
    pub fn startup_write_claims(
        &self,
        left: &Leftovers,
    ) -> rusqlite::Result<Vec<StartupWriteClaim>> {
        let mut claims = Vec::new();
        for batch in &left.batches {
            let root_identity = workspace_identity(&self.conn, &batch.workspace_id, &batch.root)?;
            claims.push(StartupWriteClaim {
                claimant: StartupClaimant::Batch(batch.batch_id.clone()),
                run_id: Some(batch.run_id.clone()),
                workspace_id: batch.workspace_id.clone(),
                workspace_root: batch.root.clone(),
                root_identity,
                write_scope_json: None,
            });
        }
        for proc_left in &left.processes {
            if let Some(claim) = process_write_claim(&self.conn, proc_left)? {
                claims.push(claim);
            }
        }
        for job in &left.detached_jobs {
            if job.read_only_verified {
                continue;
            }
            let root_identity =
                workspace_identity(&self.conn, &job.workspace_id, &job.workspace_root)?;
            claims.push(StartupWriteClaim {
                claimant: StartupClaimant::DetachedJob {
                    job_id: job.job_id.clone(),
                    instance_id: job.instance_id.clone(),
                    session_id: job.session_id.clone(),
                },
                run_id: job.source_run_id.clone(),
                workspace_id: job.workspace_id.clone(),
                workspace_root: job.workspace_root.clone(),
                root_identity,
                write_scope_json: Some(job.write_scope_json.clone()),
            });
        }
        Ok(claims)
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
        "SELECT id, NULL, run_id, 1, process_leader, process_started FROM tool_call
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
         WHERE ended_at IS NULL
           AND id NOT IN (
               SELECT current_instance_id FROM background_job WHERE detach_stage = 'armed'
           )",
        params![now, detail, checking(), unidentified()],
    )?;
    left_processes(
        tx,
        "SELECT i.id, i.session_id, coalesce(j.source_run_id, i.run_id),
                CASE WHEN coalesce(j.source_run_id, i.run_id) IS NOT NULL OR bji.job_id IS NOT NULL THEN 1 ELSE 0 END,
                CASE WHEN i.recovery_unverified <> 0 THEN NULL ELSE i.process_leader END,
                CASE WHEN i.recovery_unverified <> 0 THEN NULL ELSE i.process_started END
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

fn armed_detached_jobs(tx: &Transaction<'_>) -> rusqlite::Result<Vec<LeftDetachedJob>> {
    let mut stmt = tx.prepare(
        "SELECT j.id, j.grant_id, j.current_instance_id, i.session_id, j.source_run_id,
                j.workspace_id, w.root_path, g.write_scope_json, g.read_only_verified,
                g.grant_expires_at, j.detach_stage, j.detached_socket, j.reattach_token_sha256,
                j.pending_token_sha256, j.token_generation, j.pending_tx_id,
                j.supervisor_pid, j.supervisor_started_micros, j.boot_id,
                i.process_leader, i.process_started, i.suspended_at,
                s.service_port, i.service_address,
                i.stop_requested_at, i.stop_reason
         FROM background_job j
         JOIN background_job_grant g ON g.id = j.grant_id
         JOIN terminal_instance i ON i.id = j.current_instance_id
         JOIN terminal_session s ON s.id = i.session_id
         JOIN workspace w ON w.id = j.workspace_id
         WHERE j.detach_stage = 'armed' AND i.ended_at IS NULL
         ORDER BY j.rowid ASC",
    )?;
    stmt.query_map([], left_detached_job_row)?.collect()
}

fn left_detached_job_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<LeftDetachedJob> {
    let (job_id, grant_id, instance_id, session_id, source_run_id) = left_job_identity_cols(row)?;
    let (workspace_id, workspace_root, write_scope_json, read_only_verified, grant_expires_at) =
        left_job_grant_cols(row)?;
    let detach = left_job_detach_cols(row)?;
    let (process, suspended_at, service_port, service_address) = left_job_runtime_cols(row)?;
    let (stop_requested_at, stop_reason) = left_job_stop_cols(row)?;
    Ok(LeftDetachedJob {
        job_id,
        grant_id,
        instance_id,
        session_id,
        source_run_id,
        workspace_id,
        workspace_root,
        write_scope_json,
        read_only_verified,
        grant_expires_at,
        detach_stage: detach.stage,
        detached_socket: detach.socket,
        reattach_token_sha256: detach.current_sha,
        pending_token_sha256: detach.pending_sha,
        token_generation: detach.generation,
        pending_tx_id: detach.pending_tx_id,
        supervisor_pid: detach.supervisor_pid,
        supervisor_started_micros: detach.supervisor_started_micros,
        boot_id: detach.boot_id,
        process,
        suspended_at,
        stop_requested_at,
        stop_reason,
        service_port,
        service_address,
    })
}

type LeftJobIdentityCols = (String, String, String, String, Option<String>);
type LeftJobGrantCols = (String, String, String, bool, Option<i64>);
type LeftJobRuntimeCols = (
    Option<(u32, Option<u64>)>,
    Option<i64>,
    Option<u16>,
    Option<String>,
);

struct LeftJobDetachCols {
    stage: DetachStage,
    socket: Option<String>,
    current_sha: Option<String>,
    pending_sha: Option<String>,
    generation: u64,
    pending_tx_id: Option<String>,
    supervisor_pid: Option<u32>,
    supervisor_started_micros: Option<u64>,
    boot_id: Option<String>,
}

fn left_job_identity_cols(row: &rusqlite::Row<'_>) -> rusqlite::Result<LeftJobIdentityCols> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
    ))
}

fn left_job_grant_cols(row: &rusqlite::Row<'_>) -> rusqlite::Result<LeftJobGrantCols> {
    let ro: i64 = row.get(8)?;
    Ok((row.get(5)?, row.get(6)?, row.get(7)?, ro != 0, row.get(9)?))
}

fn left_job_detach_cols(row: &rusqlite::Row<'_>) -> rusqlite::Result<LeftJobDetachCols> {
    let stage: String = row.get(10)?;
    let gen_raw: i64 = row.get(14)?;
    let sup_pid: Option<i64> = row.get(16)?;
    let sup_started: Option<i64> = row.get(17)?;
    Ok(LeftJobDetachCols {
        stage: parse_detach_stage(10, &stage)?,
        socket: row.get(11)?,
        current_sha: row.get(12)?,
        pending_sha: row.get(13)?,
        generation: gen_raw.max(0) as u64,
        pending_tx_id: row.get(15)?,
        supervisor_pid: sup_pid.and_then(|v| u32::try_from(v).ok()),
        supervisor_started_micros: sup_started.and_then(|v| u64::try_from(v).ok()),
        boot_id: row.get(18)?,
    })
}

fn left_job_runtime_cols(row: &rusqlite::Row<'_>) -> rusqlite::Result<LeftJobRuntimeCols> {
    Ok((
        process(row.get(19)?, row.get(20)?),
        row.get(21)?,
        row.get(22)?,
        row.get(23)?,
    ))
}

fn left_job_stop_cols(row: &rusqlite::Row<'_>) -> rusqlite::Result<(Option<i64>, Option<String>)> {
    Ok((row.get(24)?, row.get(25)?))
}

/// 清理 `staged`、`quit_disarmed` 或已结束实例上遗留的运行期脱离记录，返回需要清盘的 `(job_id, detached_socket)`。
fn clear_stale_detached_jobs(
    tx: &Transaction<'_>,
) -> rusqlite::Result<Vec<(String, Option<String>)>> {
    let stale: Vec<(String, Option<String>)> = tx
        .prepare(
            "SELECT j.id, j.detached_socket
             FROM background_job j
             JOIN terminal_instance i ON i.id = j.current_instance_id
             WHERE j.detach_stage IN ('staged', 'quit_disarmed')
                OR (j.detach_stage = 'armed' AND i.ended_at IS NOT NULL)",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    tx.execute(
        "UPDATE background_job
         SET detach_stage = 'none',
             detached_socket = NULL,
             reattach_token_sha256 = NULL,
             pending_token_sha256 = NULL,
             token_generation = 0,
             pending_tx_id = NULL,
             supervisor_pid = NULL,
             supervisor_started_micros = NULL,
             boot_id = NULL
         WHERE detach_stage IN ('staged', 'quit_disarmed')
            OR (detach_stage = 'armed'
                AND current_instance_id IN (
                    SELECT id FROM terminal_instance WHERE ended_at IS NOT NULL
                ))",
        [],
    )?;
    Ok(stale)
}

fn workspace_identity(
    conn: &rusqlite::Connection,
    workspace_id: &str,
    root_path: &str,
) -> rusqlite::Result<Option<DirectoryIdentity>> {
    conn.query_row(
        "SELECT root_volume, root_object FROM workspace WHERE id = ?1 AND root_path = ?2",
        params![workspace_id, root_path],
        |r| recorded_identity(r, 0),
    )
    .optional()
    .map(Option::flatten)
}

fn process_write_claim(
    conn: &rusqlite::Connection,
    proc_left: &LeftProcess,
) -> rusqlite::Result<Option<StartupWriteClaim>> {
    match &proc_left.holder {
        Holder::ToolCall(id) => tool_call_write_claim(conn, proc_left, id),
        Holder::Instance { instance, .. } => instance_write_claim(conn, proc_left, instance),
    }
}

fn tool_call_write_claim(
    conn: &rusqlite::Connection,
    proc_left: &LeftProcess,
    id: &str,
) -> rusqlite::Result<Option<StartupWriteClaim>> {
    conn.query_row(
        "SELECT r.workspace_id, c.workspace_root, w.root_volume, w.root_object
         FROM tool_call c
         JOIN run r ON r.id = c.run_id
         LEFT JOIN workspace w ON w.id = r.workspace_id AND w.root_path = c.workspace_root
         WHERE c.id = ?1",
        [id],
        |r| {
            Ok(StartupWriteClaim {
                claimant: StartupClaimant::Holder(proc_left.holder.clone()),
                run_id: proc_left.run_id.clone(),
                workspace_id: r.get(0)?,
                workspace_root: r.get(1)?,
                root_identity: recorded_identity(r, 2)?,
                write_scope_json: None,
            })
        },
    )
    .optional()
}

fn instance_write_claim(
    conn: &rusqlite::Connection,
    proc_left: &LeftProcess,
    instance: &str,
) -> rusqlite::Result<Option<StartupWriteClaim>> {
    conn.query_row(
        "SELECT s.workspace_id, w.root_path, w.root_volume, w.root_object,
                j.id, j.read_only_verified, g.write_scope_json, i.run_id
         FROM terminal_instance i
         JOIN terminal_session s ON s.id = i.session_id
         JOIN workspace w ON w.id = s.workspace_id
         LEFT JOIN background_job_instance bji ON bji.instance_id = i.id
         LEFT JOIN background_job j ON j.id = bji.job_id
         LEFT JOIN background_job_grant g ON g.id = j.grant_id
         WHERE i.id = ?1",
        [instance],
        |r| map_instance_write_claim(r, proc_left),
    )
    .optional()
    .map(Option::flatten)
}

fn map_instance_write_claim(
    r: &rusqlite::Row<'_>,
    proc_left: &LeftProcess,
) -> rusqlite::Result<Option<StartupWriteClaim>> {
    let job_id: Option<String> = r.get(4)?;
    let ro: Option<i64> = r.get(5)?;
    let write_scope_json: Option<String> = r.get(6)?;
    let inst_run_id: Option<String> = r.get(7)?;
    // 普通用户终端不占用写入归属；经核验只读的后台作业不占用写入归属。
    if (job_id.is_none() && inst_run_id.is_none()) || ro.unwrap_or(0) != 0 {
        return Ok(None);
    }
    Ok(Some(StartupWriteClaim {
        claimant: StartupClaimant::Holder(proc_left.holder.clone()),
        run_id: proc_left.run_id.clone(),
        workspace_id: r.get(0)?,
        workspace_root: r.get(1)?,
        root_identity: recorded_identity(r, 2)?,
        write_scope_json,
    }))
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

/// 按 `sql` 读出遗留的进程：第 0 列身份、第 1 列（可为 NULL）附带的身份、第 2 列占用写入归属的 Run、
/// 第 3 列是否须保留恢复持有、第 4–5 列组长与它的启动时刻。
fn left_processes(
    tx: &Transaction<'_>,
    sql: &str,
    holder: impl Fn(String, Option<String>) -> Holder,
) -> rusqlite::Result<Vec<LeftProcess>> {
    tx.prepare(sql)?
        .query_map([], |r| {
            let needs_hold: i64 = r.get(3)?;
            Ok(LeftProcess {
                holder: holder(r.get(0)?, r.get(1)?),
                run_id: r.get(2)?,
                needs_recovery_hold: needs_hold != 0,
                process: process(r.get(4)?, r.get(5)?),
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
