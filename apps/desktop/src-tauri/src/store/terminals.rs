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
use durio_protocol::terminal::{InstanceOwner, TerminalInstanceView, TerminalState, TerminalView};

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

/// 要登记的一次接管（票 66）：作业自己的授权等于实例启动时的实际边界。
pub struct NewJob<'a> {
    pub id: &'a str,
    pub instance_id: &'a str,
    pub source_run_id: &'a str,
    pub grant: &'a ExecutionGrant,
    pub access: &'a [GrantedAccess],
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
        w.root_path, w.removed_at
    FROM terminal_session s
        JOIN workspace w ON w.id = s.workspace_id
        JOIN terminal_instance i ON i.session_id = s.id
        LEFT JOIN background_job j ON j.instance_id = i.id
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

    /// 登记一次接管：之后该实例读作这个作业的（票 66）。
    pub fn hand_over_instance(&mut self, job: &NewJob<'_>) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO background_job
                 (id, instance_id, source_run_id, execution_grant, access_sources, handed_over_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                job.id,
                job.instance_id,
                job.source_run_id,
                json(job.grant),
                json(job.access),
                now_millis()
            ],
        )?;
        Ok(())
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
        self.conn.execute(
            "UPDATE terminal_instance SET ended_at = ?2, end_state = ?3, exit_code = ?4,
                 signal = ?5, detail = ?6, collection = ?7
             WHERE id = ?1 AND ended_at IS NULL",
            params![
                instance_id,
                now_millis(),
                state,
                code,
                signal,
                detail,
                collection.map(json)
            ],
        )?;
        Ok(())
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

    /// 测试用：全部 Background Job 的（作业、实例、作业自己的授权）。
    #[cfg(test)]
    pub fn background_jobs_for_test(&self) -> Vec<(String, String, ExecutionGrant)> {
        let mut statement = self
            .conn
            .prepare("SELECT id, instance_id, execution_grant FROM background_job ORDER BY id")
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
    Ok(TerminalInstanceView {
        instance_id: row.get(5)?,
        seq: row.get(6)?,
        state: ended.state,
        started_at: row.get(9)?,
        leader: row.get(10)?,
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

/// 接管为作业的实例归属该作业（票 66）；否则是启动它的 Run，或用户。
fn owner(row: &rusqlite::Row<'_>) -> rusqlite::Result<InstanceOwner> {
    let Some(job_id) = row.get::<_, Option<String>>(22)? else {
        return Ok(row
            .get::<_, Option<String>>(21)?
            .map_or(InstanceOwner::User, |run_id| InstanceOwner::Run { run_id }));
    };
    let access: String = row.get(25)?;
    Ok(InstanceOwner::Job {
        job_id,
        source_run_id: row.get(23)?,
        handed_over_at: row.get(24)?,
        access: parsed(25, &access)?,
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
mod tests;
