//! 终端会话与进程实例（票 64、票 10）。
//!
//! - 会话与它的第一个实例同一事务写入；重启追加下一个序号的实例，旧实例的记录不改写。
//! - 停止请求（时刻与原因）只记第一次；实际结局另记，也只记一次。两者互不覆盖。
//! - 收束结果随结局记下；未确认的之后核对到已收束时才改写为已收束。
//! - 开发服务器（票 65）：会话记声明的端口；实例只记首次就绪的实际监听地址，之后不改写；Agent 经 `dev_server`
//!   启动的实例记它属于哪个 Run。
//! - Background Job（票 66）：接管另记一行（作业、来源 Run、作业自己的授权），实例的记录不改写；实例的归属据此读作
//!   该作业。

use durio_protocol::app::GrantedAccess;
use durio_protocol::supervisor::{ExecExit, ExecutionGrant, ProcessCollection};
use durio_protocol::terminal::{
    DetachStage, InstanceOwner, TerminalInstanceView, TerminalState, TerminalView,
};

use rusqlite::{OptionalExtension, params};

use super::CoreStore;
use super::recovery::ACTIVE_TERMINAL_INSTANCE;
use crate::shared::now_millis;

/// 从 Workspace 根路径提取可读名称（末级目录名，无法提取时回退路径原文；票 147）。
pub(crate) fn workspace_label(root_path: &str) -> String {
    std::path::Path::new(root_path)
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty() && *name != "." && *name != "..")
        .unwrap_or(if root_path.is_empty() {
            "未命名工作目录"
        } else {
            root_path
        })
        .to_owned()
}

/// 要登记的一个会话。
pub struct NewSession<'a> {
    pub id: &'a str,
    pub workspace_id: &'a str,
    pub command: &'a str,
    pub pty: bool,
    /// 开发服务器的端口；普通终端为 None。
    pub service_port: Option<u16>,
}

/// 要登记的一个进程实例：启动时的有效授权及其中默认范围之外的部分。
pub struct NewInstance<'a> {
    pub id: &'a str,
    pub session_id: &'a str,
    pub grant: &'a ExecutionGrant,
    pub access: &'a [GrantedAccess],
    /// 由哪个 Run 的 Agent 经 `dev_server` 启动（票 65）；用户启动的为 None。
    pub run_id: Option<&'a str>,
}

/// 要登记的一次接管或独立后台作业提升（票 66、票 174）：
/// 同步写入持久化独立作业授权表 `background_job_grant`、`background_job` 与 1:N 映射表 `background_job_instance`。
pub struct NewJob<'a> {
    pub id: &'a str,
    pub grant_id: &'a str,
    pub instance_id: &'a str,
    pub source_run_id: Option<&'a str>,
    pub workspace_id: &'a str,
    pub command_json: &'a str,
    pub cwd: &'a str,
    pub grant: &'a ExecutionGrant,
    pub access: &'a [GrantedAccess],
    pub write_scope_json: &'a str,
    pub read_only_verified: bool,
    pub grant_expires_at: Option<i64>,
}

/// 持久化独立后台作业及其独立授权事实源（供按授权重启、过期核验与恢复使用；票 174）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredBackgroundJob {
    pub job_id: String,
    pub grant_id: String,
    pub current_instance_id: String,
    pub session_id: String,
    pub source_run_id: Option<String>,
    pub workspace_id: String,
    pub command: String,
    pub pty: bool,
    pub service_port: Option<u16>,
    pub command_json: String,
    pub cwd: String,
    pub grant: ExecutionGrant,
    pub access: Vec<GrantedAccess>,
    pub write_scope_json: String,
    pub read_only_verified: bool,
    pub grant_expires_at: Option<i64>,
    pub handed_over_at: i64,
    pub revoked_at: Option<i64>,
    pub revoke_reason: Option<String>,
    pub detach_stage: DetachStage,
    pub detached_socket: Option<String>,
    pub reattach_token_sha256: Option<String>,
    pub pending_token_sha256: Option<String>,
    pub token_generation: u64,
    pub pending_tx_id: Option<String>,
    pub supervisor_pid: Option<u32>,
    pub supervisor_started_micros: Option<u64>,
    pub boot_id: Option<String>,
    pub reattached_at: Option<i64>,
}

/// 关联某 Task 的活跃／挂起／未决后台作业记录（供 `stop_task` 逐项报告；票 174）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskJobRecord {
    pub job_id: String,
    pub instance_id: String,
    pub session_id: String,
    pub command: String,
    pub workspace_label: String,
    pub ended_at: Option<i64>,
    pub suspended_at: Option<i64>,
    pub stop_requested_at: Option<i64>,
    pub read_only_verified: bool,
    pub collection: Option<ProcessCollection>,
}

/// 实例的实际结局。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminalEnd {
    Exited(Option<ExecExit>),
    StartFailed(String),
    Lost(String),
}

/// 一个会话、它最近的实例，以及该实例启动时的有效授权；开发服务器另有记下的端口与就绪地址。
/// `view.service` 由宿主据此与核对结果填写。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalRecord {
    pub view: TerminalView,
    pub grant: ExecutionGrant,
    pub service: Option<StoredService>,
}

/// 开发服务器记下的事实。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredService {
    pub port: u16,
    /// 最近实例首次就绪时的实际监听地址。
    pub ready_address: Option<String>,
}

const SELECT: &str = "SELECT s.id, s.workspace_id, s.command, s.pty, s.created_at,
        i.id, i.seq, i.execution_grant, i.access_sources, i.started_at, i.process_leader,
        i.stop_requested_at, i.stop_reason, i.ended_at, i.end_state, i.exit_code, i.signal,
        i.detail, i.collection, s.service_port, i.service_address, i.run_id,
        j.id, j.source_run_id, j.handed_over_at, j.access_sources, p.fact,
        w.root_path, w.removed_at,
        i.suspended_at, j.read_only_verified, j.grant_expires_at, j.current_instance_id,
        j.detach_stage, j.reattached_at
    FROM terminal_session s
        JOIN workspace w ON w.id = s.workspace_id
        JOIN terminal_instance i ON i.session_id = s.id
        LEFT JOIN background_job_instance bji ON bji.instance_id = i.id
        LEFT JOIN background_job j ON j.id = bji.job_id
        LEFT JOIN recovery_process_release_fact p ON p.kind = 'instance' AND p.holder_id = i.id
    WHERE i.seq = (SELECT MAX(seq) FROM terminal_instance WHERE session_id = s.id)";

impl CoreStore {
    /// 登记一个会话与它的第一个实例（同一事务）。
    pub fn begin_terminal(
        &mut self,
        session: &NewSession<'_>,
        instance: &NewInstance<'_>,
    ) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO terminal_session (id, workspace_id, command, pty, created_at, service_port)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                session.id,
                session.workspace_id,
                session.command,
                session.pty,
                now_millis(),
                session.service_port
            ],
        )?;
        insert_instance(&tx, instance, None)?;
        tx.commit()
    }

    /// 重启只替换请求指向的实例；若同一会话已换过实例，拒绝这次追加。
    pub fn restart_terminal_instance(
        &mut self,
        instance: &NewInstance<'_>,
        previous: &str,
    ) -> rusqlite::Result<bool> {
        insert_instance(&self.conn, instance, Some(previous))
    }

    #[cfg(test)]
    pub fn add_terminal_instance(&mut self, instance: &NewInstance<'_>) -> rusqlite::Result<()> {
        insert_instance(&self.conn, instance, None).map(|_| ())
    }

    /// 命令进程已启动：记下它的组长与组长的启动时刻（微秒；读不到为 None，票 72）。
    pub fn set_terminal_process(
        &mut self,
        instance_id: &str,
        leader: u32,
        started_micros: Option<u64>,
    ) -> rusqlite::Result<()> {
        super::tools::write_process(
            &self.conn,
            "UPDATE terminal_instance SET process_leader = ?2, process_started = ?3 WHERE id = ?1",
            instance_id,
            (leader, started_micros),
        )
    }

    /// 开发服务器的实例首次核对到就绪：记下实际监听地址与时刻；已记过的不改写。
    pub fn set_service_ready(&mut self, instance_id: &str, address: &str) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE terminal_instance SET service_address = ?2, service_ready_at = ?3
             WHERE id = ?1 AND service_address IS NULL",
            params![instance_id, address, now_millis()],
        )?;
        Ok(())
    }

    /// 登记一次接管或独立作业提升（票 66、票 174）：同事务写入 `background_job_grant`、`background_job`
    /// 与 1:N 历史映射 `background_job_instance`。
    pub fn hand_over_instance(&mut self, job: &NewJob<'_>) -> rusqlite::Result<()> {
        let now = now_millis();
        let grant_json = json(job.grant);
        let access_json = json(job.access);
        let ro = i64::from(job.read_only_verified);
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO background_job_grant
                 (id, workspace_id, execution_grant, access_sources, write_scope_json,
                  read_only_verified, grant_expires_at, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                job.grant_id,
                job.workspace_id,
                &grant_json,
                &access_json,
                job.write_scope_json,
                ro,
                job.grant_expires_at,
                now
            ],
        )?;
        tx.execute(
            "INSERT INTO background_job
                 (id, current_instance_id, source_run_id, workspace_id, grant_id,
                  command_json, cwd, execution_grant, access_sources, write_scope_json,
                  read_only_verified, grant_expires_at, handed_over_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                job.id,
                job.instance_id,
                job.source_run_id,
                job.workspace_id,
                job.grant_id,
                job.command_json,
                job.cwd,
                &grant_json,
                &access_json,
                job.write_scope_json,
                ro,
                job.grant_expires_at,
                now
            ],
        )?;
        tx.execute(
            "INSERT INTO background_job_instance (job_id, instance_id, seq, attached_at)
             VALUES (?1, ?2, 1, ?3)",
            params![job.id, job.instance_id, now],
        )?;
        tx.commit()
    }

    /// 按独立作业授权重启后台作业（票 174）：同事务追加新 `terminal_instance`、登记 `background_job_instance`
    /// 下一个序号并推进 `background_job.current_instance_id`；保留全部历史旧实例且旧实例已被替换时拒绝。
    pub fn restart_background_job_instance(
        &mut self,
        job_id: &str,
        previous_instance_id: &str,
        new_instance: &NewInstance<'_>,
    ) -> rusqlite::Result<bool> {
        let tx = self.conn.transaction()?;
        let current: Option<String> = tx
            .query_row(
                "SELECT current_instance_id FROM background_job WHERE id = ?1",
                [job_id],
                |r| r.get(0),
            )
            .optional()?;
        if current.as_deref() != Some(previous_instance_id) {
            return Ok(false);
        }
        if !insert_instance(&tx, new_instance, Some(previous_instance_id))? {
            return Ok(false);
        }
        let now = now_millis();
        tx.execute(
            "INSERT INTO background_job_instance (job_id, instance_id, seq, attached_at)
             SELECT ?1, ?2, COALESCE(MAX(seq), 0) + 1, ?3
             FROM background_job_instance WHERE job_id = ?1",
            params![job_id, new_instance.id, now],
        )?;
        let updated = tx.execute(
            "UPDATE background_job
             SET current_instance_id = ?2,
                 detach_stage = 'none',
                 detached_socket = NULL,
                 reattach_token_sha256 = NULL,
                 pending_token_sha256 = NULL,
                 token_generation = 0,
                 pending_tx_id = NULL,
                 supervisor_pid = NULL,
                 supervisor_started_micros = NULL,
                 boot_id = NULL,
                 reattached_at = NULL
             WHERE id = ?1 AND current_instance_id = ?3",
            params![job_id, new_instance.id, previous_instance_id],
        )?;
        if updated != 1 {
            return Ok(false);
        }
        tx.commit()?;
        Ok(true)
    }

    /// 读取持久化后台作业及其独立授权记录（票 174）。
    pub fn background_job_record(
        &self,
        job_id: &str,
    ) -> rusqlite::Result<Option<StoredBackgroundJob>> {
        self.conn
            .query_row(
                "SELECT j.id, j.grant_id, j.current_instance_id, i.session_id, j.source_run_id,
                        j.workspace_id, s.command, s.pty, s.service_port, j.command_json, j.cwd,
                        g.execution_grant, g.access_sources, g.write_scope_json,
                        g.read_only_verified, g.grant_expires_at, j.handed_over_at,
                        g.revoked_at, g.revoke_reason,
                        j.detach_stage, j.detached_socket, j.reattach_token_sha256,
                        j.pending_token_sha256, j.token_generation, j.pending_tx_id,
                        j.supervisor_pid, j.supervisor_started_micros, j.boot_id, j.reattached_at
                 FROM background_job j
                 JOIN background_job_grant g ON g.id = j.grant_id
                 JOIN terminal_instance i ON i.id = j.current_instance_id
                 JOIN terminal_session s ON s.id = i.session_id
                 WHERE j.id = ?1",
                [job_id],
                stored_background_job_row,
            )
            .optional()
    }

    /// 票 176 阶段 1（`staged`）：提交准备脱离元数据与初始 token 摘要（不存明文）；
    /// 若已进入 `quit_disarmed` 或当前实例已替换则拒绝。
    pub fn stage_job_detach(
        &mut self,
        job_id: &str,
        instance_id: &str,
        detached_socket: &str,
        token_sha256: &str,
        generation: u64,
        boot_id: &str,
    ) -> rusqlite::Result<bool> {
        let changed = self.conn.execute(
            "UPDATE background_job
             SET detach_stage = 'staged',
                 detached_socket = ?3,
                 reattach_token_sha256 = ?4,
                 pending_token_sha256 = NULL,
                 token_generation = ?5,
                 pending_tx_id = NULL,
                 supervisor_pid = NULL,
                 supervisor_started_micros = NULL,
                 boot_id = ?6
             WHERE id = ?1 AND current_instance_id = ?2 AND detach_stage IN ('none', 'staged')",
            params![
                job_id,
                instance_id,
                detached_socket,
                token_sha256,
                generation as i64,
                boot_id,
            ],
        )?;
        Ok(changed == 1)
    }

    /// 票 176 阶段 2（`staged -> armed`）：仅在仍处于 `staged` 且代次与实例未变时固化监督器身份。
    pub fn arm_job_detach(
        &mut self,
        job_id: &str,
        instance_id: &str,
        generation: u64,
        supervisor_pid: u32,
        supervisor_started_micros: u64,
    ) -> rusqlite::Result<bool> {
        let changed = self.conn.execute(
            "UPDATE background_job
             SET detach_stage = 'armed',
                 supervisor_pid = ?4,
                 supervisor_started_micros = ?5
             WHERE id = ?1 AND current_instance_id = ?2
               AND detach_stage = 'staged' AND token_generation = ?3",
            params![
                job_id,
                instance_id,
                generation as i64,
                i64::from(supervisor_pid),
                supervisor_started_micros as i64,
            ],
        )?;
        Ok(changed == 1)
    }

    /// 票 176 正常退出撤防：在发送 `DisableDetachOnCrash` / `Stop` 前先落盘 `quit_disarmed`。
    pub fn disarm_job_detach_for_quit(
        &mut self,
        job_id: &str,
        instance_id: &str,
    ) -> rusqlite::Result<bool> {
        let changed = self.conn.execute(
            "UPDATE background_job
             SET detach_stage = 'quit_disarmed'
             WHERE id = ?1 AND current_instance_id = ?2",
            params![job_id, instance_id],
        )?;
        Ok(changed == 1)
    }

    /// 清除作业的运行期脱离凭据与监督器身份（保留历史 `reattached_at` 供展示；备份/快照恢复另行归零）。
    pub fn clear_job_detach_runtime(
        &mut self,
        job_id: &str,
        expected_instance_id: Option<&str>,
    ) -> rusqlite::Result<()> {
        match expected_instance_id {
            Some(instance_id) => {
                self.conn.execute(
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
                     WHERE id = ?1 AND current_instance_id = ?2",
                    params![job_id, instance_id],
                )?;
            }
            None => {
                self.conn.execute(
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
                     WHERE id = ?1",
                    [job_id],
                )?;
            }
        }
        Ok(())
    }

    /// 票 176 两段式 token 轮换 `prepare`：落盘候选摘要与幂等 `pending_tx_id`。
    pub fn prepare_job_token_rotation(
        &mut self,
        job_id: &str,
        instance_id: &str,
        pending_token_sha256: &str,
        pending_tx_id: &str,
    ) -> rusqlite::Result<bool> {
        let changed = self.conn.execute(
            "UPDATE background_job
             SET pending_token_sha256 = ?3,
                 pending_tx_id = ?4
             WHERE id = ?1 AND current_instance_id = ?2 AND detach_stage = 'armed'",
            params![job_id, instance_id, pending_token_sha256, pending_tx_id],
        )?;
        Ok(changed == 1)
    }

    /// 票 176 两段式 token 轮换 `finalize`（存活重连）：在切换 `.next.token -> .token` 前先提交新摘要、代次与重连状态。
    #[allow(clippy::too_many_arguments)]
    pub fn finalize_job_reattach_live(
        &mut self,
        job_id: &str,
        instance_id: &str,
        next_token_sha256: &str,
        next_generation: u64,
        leader: Option<u32>,
        started_micros: Option<u64>,
        suspended: bool,
    ) -> rusqlite::Result<bool> {
        let now = now_millis();
        let tx = self.conn.transaction()?;
        let changed = tx.execute(
            "UPDATE background_job
             SET detach_stage = 'armed',
                 reattach_token_sha256 = ?3,
                 pending_token_sha256 = NULL,
                 token_generation = ?4,
                 pending_tx_id = NULL,
                 reattached_at = COALESCE(reattached_at, ?5)
             WHERE id = ?1 AND current_instance_id = ?2",
            params![
                job_id,
                instance_id,
                next_token_sha256,
                next_generation as i64,
                now,
            ],
        )?;
        if changed != 1 {
            return Ok(false);
        }
        backfill_instance_process(&tx, instance_id, leader, started_micros)?;
        tx.execute(
            "UPDATE terminal_instance
             SET suspended_at = CASE WHEN ?2 <> 0 THEN COALESCE(suspended_at, ?3) ELSE NULL END
             WHERE id = ?1 AND ended_at IS NULL",
            params![instance_id, i64::from(suspended), now],
        )?;
        tx.commit()?;
        Ok(true)
    }

    /// 票 176 重连核验发现主进程已在宕机期间退出或被 `stop_only` 收束：记下真实退出与收束事实并清空运行期脱离字段。
    pub fn finalize_job_reattach_exited(
        &mut self,
        job_id: &str,
        instance_id: &str,
        end: &TerminalEnd,
        collection: &ProcessCollection,
        leader: Option<u32>,
        started_micros: Option<u64>,
    ) -> rusqlite::Result<()> {
        let now = now_millis();
        let tx = self.conn.transaction()?;
        backfill_instance_process(&tx, instance_id, leader, started_micros)?;
        write_terminal_end(&tx, instance_id, now, end, Some(collection))?;
        clear_job_detach_in_tx(&tx, job_id, instance_id)?;
        if matches!(collection, ProcessCollection::Pending { .. }) {
            super::process_release::register_unknown(&tx, now)?;
        }
        tx.commit()
    }

    /// 票 176 重连验证失败（身份不匹配／PID 复用／token 篡改或缺失／不可达）：
    /// 零信号，标记 `lost` + `Pending` + `recovery_unverified = 1`，清空运行期脱离字段并登记逐实例人工释放。
    pub fn fail_detached_job_verification(
        &mut self,
        job_id: &str,
        instance_id: &str,
        detail: &str,
        collection_detail: &str,
    ) -> rusqlite::Result<()> {
        let now = now_millis();
        let pending = ProcessCollection::Pending {
            running: Vec::new(),
            detail: collection_detail.to_owned(),
        };
        let end = TerminalEnd::Lost(detail.to_owned());
        let tx = self.conn.transaction()?;
        write_terminal_end(&tx, instance_id, now, &end, Some(&pending))?;
        tx.execute(
            "UPDATE terminal_instance SET recovery_unverified = 1
             WHERE id = ?1 AND json_extract(collection, '$.state') = 'pending'",
            [instance_id],
        )?;
        clear_job_detach_in_tx(&tx, job_id, instance_id)?;
        super::process_release::register_unknown(&tx, now)?;
        tx.commit()
    }

    /// 备份导出／恢复与快照恢复时清空全部运行期脱离字段（票 176）。
    pub fn strip_detached_runtime_fields(&mut self) -> rusqlite::Result<usize> {
        strip_detached_runtime_fields_on_conn(&self.conn)
    }

    /// 列出某个后台作业关联的历次实例 ID（按 `seq` 升序，含历史旧实例与当前实例；票 174）。
    #[cfg(test)]
    pub fn job_instance_ids(&self, job_id: &str) -> rusqlite::Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT instance_id FROM background_job_instance WHERE job_id = ?1 ORDER BY seq ASC",
        )?;
        stmt.query_map([job_id], |r| r.get(0))?.collect()
    }

    /// 记录或清除运行中终端实例的进程组挂起时间（票 174）；已结束的实例不改写。
    pub fn set_terminal_suspended(
        &mut self,
        instance_id: &str,
        suspended: bool,
    ) -> rusqlite::Result<bool> {
        let at = suspended.then(now_millis);
        let changed = self.conn.execute(
            "UPDATE terminal_instance SET suspended_at = ?2
             WHERE id = ?1 AND ended_at IS NULL",
            params![instance_id, at],
        )?;
        Ok(changed == 1)
    }

    /// 列出全部仍占终端名额（运行、挂起或收束未决且未经人工解除）的实例 ID（票 174 四态上限）。
    pub fn active_terminal_instance_ids(&self) -> rusqlite::Result<Vec<String>> {
        let sql =
            format!("SELECT i.id FROM terminal_instance i WHERE ({ACTIVE_TERMINAL_INSTANCE})");
        let mut stmt = self.conn.prepare(&sql)?;
        stmt.query_map([], |r| r.get(0))?.collect()
    }

    /// 列出全部仍占后台作业名额（其任一实例处于运行、挂起或收束未决且未经人工解除）的作业 ID（票 174 四态上限）。
    pub fn active_background_job_ids(&self) -> rusqlite::Result<Vec<String>> {
        let sql = format!(
            "SELECT DISTINCT bji.job_id
             FROM background_job_instance bji
             JOIN terminal_instance i ON i.id = bji.instance_id
             WHERE ({ACTIVE_TERMINAL_INSTANCE})"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        stmt.query_map([], |r| r.get(0))?.collect()
    }

    /// 查询与指定 `task_ids` 关联的全部活跃／挂起／未决独立后台作业（供 `stop_task` 逐项报告；票 174）。
    pub fn task_associated_background_jobs(
        &self,
        task_ids: &[String],
    ) -> rusqlite::Result<Vec<TaskJobRecord>> {
        if task_ids.is_empty() {
            return Ok(Vec::new());
        }
        let ids_json = serde_json::to_string(task_ids).expect("task_ids 可序列化");
        let sql = format!(
            "SELECT j.id, i.id, i.session_id, s.command, w.root_path,
                    i.ended_at, i.suspended_at, i.stop_requested_at,
                    j.read_only_verified, i.collection
             FROM background_job j
             JOIN background_job_instance bji ON bji.job_id = j.id
             JOIN terminal_instance i ON i.id = bji.instance_id
             JOIN terminal_session s ON s.id = i.session_id
             JOIN workspace w ON w.id = s.workspace_id
             WHERE j.source_run_id IN (
                 SELECT id FROM run WHERE task_id IN (SELECT value FROM json_each(?1))
             )
               AND ({ACTIVE_TERMINAL_INSTANCE})
             ORDER BY j.handed_over_at ASC, bji.seq ASC"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        stmt.query_map([&ids_json], task_job_row)?.collect()
    }

    /// 检查给定 ID 是否属于普通 Run 一次性命令的 `tool_call`（用于明确拒绝原地转为后台作业；票 174）。
    pub fn is_tool_call_id(&self, id: &str) -> rusqlite::Result<bool> {
        self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM tool_call WHERE id = ?1 OR provider_call_id = ?1)",
            [id],
            |r| r.get(0),
        )
    }

    /// 记下宿主的停止请求；已有停止请求或已结束时不改写，返回 false。
    pub fn request_terminal_stop(
        &mut self,
        instance_id: &str,
        reason: &str,
    ) -> rusqlite::Result<bool> {
        let changed = self.conn.execute(
            "UPDATE terminal_instance SET stop_requested_at = ?2, stop_reason = ?3
             WHERE id = ?1 AND stop_requested_at IS NULL AND ended_at IS NULL",
            params![instance_id, now_millis(), reason],
        )?;
        Ok(changed == 1)
    }

    /// 记下实例的实际结局与收束结果；只记一次。
    pub fn end_terminal_instance(
        &mut self,
        instance_id: &str,
        end: &TerminalEnd,
        collection: Option<&ProcessCollection>,
    ) -> rusqlite::Result<()> {
        write_terminal_end(&self.conn, instance_id, now_millis(), end, collection)
    }

    /// 未确认的收束后来核对到已收束：只改写仍未确认的记录。
    pub fn settle_terminal_collection(
        &mut self,
        instance_id: &str,
        collection: &ProcessCollection,
    ) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE terminal_instance SET collection = ?2
             WHERE id = ?1 AND json_extract(collection, '$.state') = 'pending'",
            params![instance_id, json(collection)],
        )?;
        Ok(())
    }

    /// 该 Workspace 的全部会话（按创建顺序）及各自最近的实例。
    pub fn terminals(&self, workspace_id: &str) -> rusqlite::Result<Vec<TerminalRecord>> {
        let mut statement = self.conn.prepare(&format!(
            "{SELECT} AND s.workspace_id = ?1 ORDER BY s.created_at, s.id"
        ))?;
        statement
            .query_map(params![workspace_id], record)?
            .collect()
    }

    /// 项目内的全部终端会话与后台作业（含已软移除 Workspace 的历史记录，可选按 `workspace_id` 过滤；票 147）。
    pub fn project_terminals(
        &self,
        project_id: &str,
        workspace_id: Option<&str>,
    ) -> rusqlite::Result<Vec<TerminalRecord>> {
        match workspace_id {
            Some(workspace_id) => {
                let mut statement = self.conn.prepare(&format!(
                    "{SELECT} AND w.project_id = ?1 AND s.workspace_id = ?2 ORDER BY s.created_at, s.id"
                ))?;
                statement
                    .query_map(params![project_id, workspace_id], record)?
                    .collect()
            }
            None => {
                let mut statement = self.conn.prepare(&format!(
                    "{SELECT} AND w.project_id = ?1 ORDER BY s.created_at, s.id"
                ))?;
                statement.query_map(params![project_id], record)?.collect()
            }
        }
    }

    /// 跨项目全部仍活跃（运行中、启动中或进程收束未决且未经用户解除）的终端与后台作业（票 147；与恢复／归档共用 `ACTIVE_TERMINAL_INSTANCE`）。
    pub fn active_terminals(&self) -> rusqlite::Result<Vec<TerminalRecord>> {
        let mut statement = self.conn.prepare(&format!(
            "{SELECT} AND ({ACTIVE_TERMINAL_INSTANCE}) ORDER BY s.created_at, s.id"
        ))?;
        statement.query_map([], record)?.collect()
    }

    /// 一个会话及其最近的实例。
    pub fn terminal(&self, session_id: &str) -> rusqlite::Result<Option<TerminalRecord>> {
        self.conn
            .query_row(
                &format!("{SELECT} AND s.id = ?1"),
                params![session_id],
                record,
            )
            .optional()
    }

    /// 按实例读回它与它的会话（不一定是会话最近的实例）。
    pub fn terminal_instance(&self, instance_id: &str) -> rusqlite::Result<Option<TerminalRecord>> {
        let sql = SELECT.replace(
            "i.seq = (SELECT MAX(seq) FROM terminal_instance WHERE session_id = s.id)",
            "i.id = ?1",
        );
        self.conn
            .query_row(&sql, params![instance_id], record)
            .optional()
    }

    /// 测试用：按实例读回它的记录。
    #[cfg(test)]
    pub fn terminal_instance_for_test(&self, instance_id: &str) -> Option<TerminalInstanceView> {
        self.terminal_instance(instance_id)
            .unwrap()
            .map(|r| r.view.instance)
    }

    /// 测试用：仍未记下结局、已有组长的实例的组长。
    #[cfg(test)]
    pub fn unended_terminal_leaders_for_test(&self) -> Vec<u32> {
        let mut statement = self
            .conn
            .prepare(
                "SELECT process_leader FROM terminal_instance
                 WHERE ended_at IS NULL AND process_leader IS NOT NULL",
            )
            .unwrap();
        statement
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    /// 测试用：全部 Background Job 的（作业、当前实例、作业自己的授权）。
    #[cfg(test)]
    pub fn background_jobs_for_test(&self) -> Vec<(String, String, ExecutionGrant)> {
        let mut statement = self
            .conn
            .prepare(
                "SELECT id, current_instance_id, execution_grant FROM background_job ORDER BY id",
            )
            .unwrap();
        statement
            .query_map([], |r| {
                let grant: String = r.get(2)?;
                Ok((r.get(0)?, r.get(1)?, parsed(2, &grant)?))
            })
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }
}

/// 在任意连接（含备份准备、快照恢复与启动挂钩）上清空 `background_job` 的运行期脱离字段（票 176）。
pub(crate) fn strip_detached_runtime_fields_on_conn(
    conn: &rusqlite::Connection,
) -> rusqlite::Result<usize> {
    conn.execute(
        "UPDATE background_job
         SET detach_stage = 'none',
             detached_socket = NULL,
             reattach_token_sha256 = NULL,
             pending_token_sha256 = NULL,
             token_generation = 0,
             pending_tx_id = NULL,
             supervisor_pid = NULL,
             supervisor_started_micros = NULL,
             boot_id = NULL,
             reattached_at = NULL
         WHERE detach_stage <> 'none'
            OR detached_socket IS NOT NULL
            OR reattach_token_sha256 IS NOT NULL
            OR pending_token_sha256 IS NOT NULL
            OR token_generation <> 0
            OR pending_tx_id IS NOT NULL
            OR supervisor_pid IS NOT NULL
            OR supervisor_started_micros IS NOT NULL
            OR boot_id IS NOT NULL
            OR reattached_at IS NOT NULL",
        [],
    )
}

pub(crate) fn parse_detach_stage(col: usize, raw: &str) -> rusqlite::Result<DetachStage> {
    match raw {
        "none" => Ok(DetachStage::None),
        "staged" => Ok(DetachStage::Staged),
        "armed" => Ok(DetachStage::Armed),
        "quit_disarmed" => Ok(DetachStage::QuitDisarmed),
        other => Err(rusqlite::Error::FromSqlConversionFailure(
            col,
            rusqlite::types::Type::Text,
            format!("未知的 detach_stage 值：{other}").into(),
        )),
    }
}

fn backfill_instance_process(
    conn: &rusqlite::Connection,
    instance_id: &str,
    leader: Option<u32>,
    started_micros: Option<u64>,
) -> rusqlite::Result<()> {
    let Some(pid) = leader else {
        return Ok(());
    };
    conn.execute(
        "UPDATE terminal_instance
         SET process_leader = COALESCE(process_leader, ?2),
             process_started = COALESCE(process_started, ?3)
         WHERE id = ?1",
        params![
            instance_id,
            i64::from(pid),
            started_micros.map(|v| v as i64),
        ],
    )?;
    Ok(())
}

fn clear_job_detach_in_tx(
    conn: &rusqlite::Connection,
    job_id: &str,
    instance_id: &str,
) -> rusqlite::Result<()> {
    conn.execute(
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
         WHERE id = ?1 AND current_instance_id = ?2",
        params![job_id, instance_id],
    )?;
    Ok(())
}

fn write_terminal_end(
    conn: &rusqlite::Connection,
    instance_id: &str,
    ended_at: i64,
    end: &TerminalEnd,
    collection: Option<&ProcessCollection>,
) -> rusqlite::Result<()> {
    let (state, code, signal, detail) = match end {
        TerminalEnd::Exited(exit) => {
            let (code, signal) = match exit {
                Some(ExecExit::Code { code }) => (Some(*code), None),
                Some(ExecExit::Signal { signal }) => (None, Some(*signal)),
                None => (None, None),
            };
            ("exited", code, signal, None)
        }
        TerminalEnd::StartFailed(detail) => ("startFailed", None, None, Some(detail)),
        TerminalEnd::Lost(detail) => ("lost", None, None, Some(detail)),
    };
    conn.execute(
        "UPDATE terminal_instance SET ended_at = ?2, end_state = ?3, exit_code = ?4,
             signal = ?5, detail = ?6, collection = ?7, suspended_at = NULL
         WHERE id = ?1 AND ended_at IS NULL",
        params![
            instance_id,
            ended_at,
            state,
            code,
            signal,
            detail,
            collection.map(json)
        ],
    )?;
    Ok(())
}

fn insert_instance(
    conn: &rusqlite::Connection,
    instance: &NewInstance<'_>,
    previous: Option<&str>,
) -> rusqlite::Result<bool> {
    let inserted = conn.execute(
        "INSERT INTO terminal_instance
             (id, session_id, seq, execution_grant, access_sources, started_at, run_id)
         SELECT ?1, ?2,
                 (SELECT COALESCE(MAX(seq), 0) + 1 FROM terminal_instance WHERE session_id = ?2),
                 ?3, ?4, ?5, ?6
         WHERE ?7 IS NULL OR ?7 = (SELECT id FROM terminal_instance WHERE session_id = ?2
                                  ORDER BY seq DESC LIMIT 1)",
        params![
            instance.id,
            instance.session_id,
            json(instance.grant),
            json(&instance.access),
            now_millis(),
            instance.run_id,
            previous,
        ],
    )?;
    Ok(inserted == 1)
}

pub(super) fn json<T: serde::Serialize + ?Sized>(value: &T) -> String {
    serde_json::to_string(value).expect("记录可序列化")
}

pub(super) fn parsed<T: serde::de::DeserializeOwned>(
    column: usize,
    text: &str,
) -> rusqlite::Result<T> {
    serde_json::from_str(text).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(column, rusqlite::types::Type::Text, Box::new(e))
    })
}

fn record(row: &rusqlite::Row<'_>) -> rusqlite::Result<TerminalRecord> {
    let grant: String = row.get(7)?;
    Ok(TerminalRecord {
        view: view(row)?,
        grant: parsed(7, &grant)?,
        service: service(row)?,
    })
}

/// 会话与最近实例；`service` 由宿主填写。
fn view(row: &rusqlite::Row<'_>) -> rusqlite::Result<TerminalView> {
    let root_path: String = row.get(27)?;
    let removed_at: Option<i64> = row.get(28)?;
    Ok(TerminalView {
        session_id: row.get(0)?,
        workspace_id: row.get(1)?,
        workspace_label: workspace_label(&root_path),
        workspace_removed: removed_at.is_some(),
        command: row.get(2)?,
        pty: row.get(3)?,
        created_at: row.get(4)?,
        instance: instance(row)?,
        service: None,
    })
}

fn service(row: &rusqlite::Row<'_>) -> rusqlite::Result<Option<StoredService>> {
    let Some(port) = row.get(19)? else {
        return Ok(None);
    };
    Ok(Some(StoredService {
        port,
        ready_address: row.get(20)?,
    }))
}

fn instance(row: &rusqlite::Row<'_>) -> rusqlite::Result<TerminalInstanceView> {
    let ended = ended(row)?;
    let (instance_id, seq, started_at, leader, suspended_at) = instance_identity_cols(row)?;
    Ok(TerminalInstanceView {
        instance_id,
        seq,
        state: ended.state,
        started_at,
        leader,
        suspended_at,
        stop_requested_at: ended.stop_requested_at,
        stop_reason: ended.stop_reason,
        ended_at: ended.ended_at,
        collection: ended.collection,
        user_release: instance_release(row)?,
        access: instance_access(row)?,
        restart_pending: false,
        owner: owner(row)?,
    })
}

type InstanceIdentityCols = (String, i64, i64, Option<u32>, Option<i64>);

fn instance_identity_cols(row: &rusqlite::Row<'_>) -> rusqlite::Result<InstanceIdentityCols> {
    Ok((
        row.get(5)?,
        row.get(6)?,
        row.get(9)?,
        row.get(10)?,
        row.get(29)?,
    ))
}

fn instance_access(row: &rusqlite::Row<'_>) -> rusqlite::Result<Vec<GrantedAccess>> {
    parsed(8, &row.get::<_, String>(8)?)
}

fn instance_release(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<Option<durio_protocol::recovery::UserProcessRelease>> {
    row.get::<_, Option<String>>(26)?
        .map(|text| parsed(26, &text))
        .transpose()
}

/// 接管为作业的实例归属该作业（票 66、票 174）；否则是启动它的 Run，或用户。
fn owner(row: &rusqlite::Row<'_>) -> rusqlite::Result<InstanceOwner> {
    let Some(job_id) = row.get::<_, Option<String>>(22)? else {
        return Ok(row
            .get::<_, Option<String>>(21)?
            .map_or(InstanceOwner::User, |run_id| InstanceOwner::Run { run_id }));
    };
    let access: String = row.get(25)?;
    let (read_only_verified, grant_expires_at, current_instance) = job_meta_cols(row)?;
    let (detach_stage, reattached_at) = job_detach_view_cols(row)?;
    Ok(InstanceOwner::Job {
        job_id,
        source_run_id: row.get(23)?,
        handed_over_at: row.get(24)?,
        access: parsed(25, &access)?,
        read_only_verified,
        grant_expires_at,
        current_instance,
        detach_stage,
        reattached_at,
    })
}

fn job_detach_view_cols(row: &rusqlite::Row<'_>) -> rusqlite::Result<(DetachStage, Option<i64>)> {
    let stage: Option<String> = row.get(33)?;
    let reattached_at: Option<i64> = row.get(34)?;
    let detach_stage = match stage.as_deref() {
        Some(raw) => parse_detach_stage(33, raw)?,
        None => DetachStage::None,
    };
    Ok((detach_stage, reattached_at))
}

fn job_meta_cols(row: &rusqlite::Row<'_>) -> rusqlite::Result<(bool, Option<i64>, bool)> {
    let ro: i64 = row.get::<_, Option<i64>>(30)?.unwrap_or(0);
    let expires: Option<i64> = row.get(31)?;
    let current_id: Option<String> = row.get(32)?;
    let instance_id: String = row.get(5)?;
    Ok((
        ro != 0,
        expires,
        current_id.as_deref() == Some(instance_id.as_str()),
    ))
}

fn stored_background_job_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredBackgroundJob> {
    let (job_id, grant_id, current_instance_id, session_id, source_run_id, workspace_id) =
        job_ids_cols(row)?;
    let (command, pty, service_port, command_json, cwd) = job_cmd_cols(row)?;
    let (grant, access, write_scope_json, read_only_verified, grant_expires_at) =
        job_grant_cols(row)?;
    let detach = job_detach_record_cols(row)?;
    Ok(StoredBackgroundJob {
        job_id,
        grant_id,
        current_instance_id,
        session_id,
        source_run_id,
        workspace_id,
        command,
        pty,
        service_port,
        command_json,
        cwd,
        grant,
        access,
        write_scope_json,
        read_only_verified,
        grant_expires_at,
        handed_over_at: row.get(16)?,
        revoked_at: row.get(17)?,
        revoke_reason: row.get(18)?,
        detach_stage: detach.stage,
        detached_socket: detach.socket,
        reattach_token_sha256: detach.token_sha256,
        pending_token_sha256: detach.pending_token_sha256,
        token_generation: detach.token_generation,
        pending_tx_id: detach.pending_tx_id,
        supervisor_pid: detach.supervisor_pid,
        supervisor_started_micros: detach.supervisor_started_micros,
        boot_id: detach.boot_id,
        reattached_at: detach.reattached_at,
    })
}

struct JobDetachRecordCols {
    stage: DetachStage,
    socket: Option<String>,
    token_sha256: Option<String>,
    pending_token_sha256: Option<String>,
    token_generation: u64,
    pending_tx_id: Option<String>,
    supervisor_pid: Option<u32>,
    supervisor_started_micros: Option<u64>,
    boot_id: Option<String>,
    reattached_at: Option<i64>,
}

fn job_detach_record_cols(row: &rusqlite::Row<'_>) -> rusqlite::Result<JobDetachRecordCols> {
    let stage: String = row.get(19)?;
    let generation: i64 = row.get(23)?;
    let sup_pid: Option<i64> = row.get(25)?;
    let sup_started: Option<i64> = row.get(26)?;
    Ok(JobDetachRecordCols {
        stage: parse_detach_stage(19, &stage)?,
        socket: row.get(20)?,
        token_sha256: row.get(21)?,
        pending_token_sha256: row.get(22)?,
        token_generation: generation.max(0) as u64,
        pending_tx_id: row.get(24)?,
        supervisor_pid: sup_pid.and_then(|v| u32::try_from(v).ok()),
        supervisor_started_micros: sup_started.and_then(|v| u64::try_from(v).ok()),
        boot_id: row.get(27)?,
        reattached_at: row.get(28)?,
    })
}

type JobIdsCols = (String, String, String, String, Option<String>, String);
fn job_ids_cols(row: &rusqlite::Row<'_>) -> rusqlite::Result<JobIdsCols> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
    ))
}

type JobCmdCols = (String, bool, Option<u16>, String, String);
fn job_cmd_cols(row: &rusqlite::Row<'_>) -> rusqlite::Result<JobCmdCols> {
    Ok((
        row.get(6)?,
        row.get(7)?,
        row.get(8)?,
        row.get(9)?,
        row.get(10)?,
    ))
}

type JobGrantCols = (
    ExecutionGrant,
    Vec<GrantedAccess>,
    String,
    bool,
    Option<i64>,
);
fn job_grant_cols(row: &rusqlite::Row<'_>) -> rusqlite::Result<JobGrantCols> {
    let grant_raw: String = row.get(11)?;
    let access_raw: String = row.get(12)?;
    let ro: i64 = row.get(14)?;
    Ok((
        parsed(11, &grant_raw)?,
        parsed(12, &access_raw)?,
        row.get(13)?,
        ro != 0,
        row.get(15)?,
    ))
}

fn task_job_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<TaskJobRecord> {
    let root_path: String = row.get(4)?;
    let ro: i64 = row.get(8)?;
    let collection: Option<String> = row.get(9)?;
    Ok(TaskJobRecord {
        job_id: row.get(0)?,
        instance_id: row.get(1)?,
        session_id: row.get(2)?,
        command: row.get(3)?,
        workspace_label: workspace_label(&root_path),
        ended_at: row.get(5)?,
        suspended_at: row.get(6)?,
        stop_requested_at: row.get(7)?,
        read_only_verified: ro != 0,
        collection: collection.map(|c| parsed(9, &c)).transpose()?,
    })
}

/// 实例的停止请求、结局与收束结果。
struct Ended {
    state: TerminalState,
    stop_requested_at: Option<i64>,
    stop_reason: Option<String>,
    ended_at: Option<i64>,
    collection: Option<ProcessCollection>,
}

fn ended(row: &rusqlite::Row<'_>) -> rusqlite::Result<Ended> {
    let collection: Option<String> = row.get(18)?;
    Ok(Ended {
        state: state(row)?,
        stop_requested_at: row.get(11)?,
        stop_reason: row.get(12)?,
        ended_at: row.get(13)?,
        collection: collection.map(|c| parsed(18, &c)).transpose()?,
    })
}

fn state(row: &rusqlite::Row<'_>) -> rusqlite::Result<TerminalState> {
    let end: Option<String> = row.get(14)?;
    match end {
        None if row.get::<_, Option<u32>>(10)?.is_some() => Ok(TerminalState::Running),
        None => Ok(TerminalState::Starting),
        Some(end) => end_state(&end, row),
    }
}

fn end_state(end: &str, row: &rusqlite::Row<'_>) -> rusqlite::Result<TerminalState> {
    Ok(match end {
        "startFailed" => TerminalState::StartFailed {
            detail: row.get(17)?,
        },
        "lost" => TerminalState::Lost {
            detail: row.get(17)?,
        },
        _ => TerminalState::Exited {
            exit: exit(row.get(15)?, row.get(16)?),
        },
    })
}

fn exit(code: Option<i32>, signal: Option<i32>) -> Option<ExecExit> {
    match (code, signal) {
        (Some(code), _) => Some(ExecExit::Code { code }),
        (None, Some(signal)) => Some(ExecExit::Signal { signal }),
        (None, None) => None,
    }
}

#[cfg(test)]
mod detach_stage_tests {
    use super::*;

    #[test]
    fn parse_detach_stage_accepts_known_values_and_rejects_unknown_strings() {
        assert_eq!(parse_detach_stage(0, "none").unwrap(), DetachStage::None);
        assert_eq!(
            parse_detach_stage(0, "staged").unwrap(),
            DetachStage::Staged
        );
        assert_eq!(parse_detach_stage(0, "armed").unwrap(), DetachStage::Armed);
        assert_eq!(
            parse_detach_stage(0, "quit_disarmed").unwrap(),
            DetachStage::QuitDisarmed
        );
        let err = parse_detach_stage(19, "unknown_stage").unwrap_err();
        assert!(
            matches!(
                err,
                rusqlite::Error::FromSqlConversionFailure(19, rusqlite::types::Type::Text, _)
            ),
            "unknown detach_stage must fail closed with FromSqlConversionFailure, got {err:?}"
        );
    }
}

#[cfg(test)]
mod tests;
