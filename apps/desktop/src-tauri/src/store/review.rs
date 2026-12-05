//! Change Batch 的结果与改动接受的记录（票 09、票 62）。
//!
//! - 批次结果：写入者收束后捕获的代码检查点，与基线同一保护范围；每个批次至多一个。
//! - 改动接受：对所展示对象及版本的审阅决定，只追加。重命名同时记下原路径的观察，读取方核对两侧。
//! - 用户保存：票 51 的保存记录（意图与实际结果分开），这里只读实际写入了内容的那些。

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use durio_protocol::app::{
    AcceptChanges, Acceptance, ChangeBatchState, FileOperation, FileOperationOutcome,
    ObjectVersion, ProtectionGap, ShownRenameSource,
};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::batches::{BaselineEntry, entry_row, gaps, insert_checkpoint, parse_json};
use super::replace::{UndoAttemptItem, UndoItemOutcome};
use super::runs::{enum_text, parse_enum};
use super::terminals::workspace_label;
use super::{CoreStore, checkpoint_root};
use crate::baseline::Capture;
use crate::file_tools::StepOp;
use crate::project_files::real_dir;
use crate::shared::now_millis;
use crate::workspace_files::RegisteredRoot;

/// 一个可审阅的批次（基线完整、已开始写入）的记录，连同它的结果（若已记下）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewBatch {
    pub id: String,
    pub run_id: String,
    pub workspace_id: String,
    pub workspace_label: String,
    pub workspace_removed: bool,
    /// Q3 裁定：批次捕获后所属 Workspace 曾重新定位到不同目录对象，仅保留只读审阅、禁止写回恢复。
    pub relocation_identity_broken: bool,
    pub seq: i64,
    pub state: ChangeBatchState,
    pub opened_at: i64,
    pub baseline_id: String,
    /// 捕获基线时的 Workspace 根目录（用于比对批次期间记下的工具写入路径与用户保存路径）。
    pub captured_root_path: String,
    /// Workspace 当前登记根目录与目录对象身份（同对象重新定位后解析到新路径与原对象身份）。
    pub(crate) root: RegisteredRoot,
    /// 结果检查点的身份与捕获时间。
    pub result: Option<(String, i64)>,
    /// 检查点按保留规则清理的时间（票 127）。
    pub checkpoint_cleared_at: Option<i64>,
}

/// 一次实际写入了内容的用户保存：写入的内容摘要与记下结果的时间。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenSave {
    pub sha256: String,
    pub ended_at: i64,
}

/// 批次期间可能写入的参与者（票 09、票 53）：Agent 按真实交出记录，用户按保存与文件树记录。完整快照的差异只说明
/// 观察到的改动，不说明写入者。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BatchWriters {
    /// Agent 交出的写入目标（真实绝对路径）；None 是整个根目录：shell、Agent 的开发服务器，或记录说明不了范围。
    pub(crate) agent: Option<Vec<PathBuf>>,
    pub(crate) user: Vec<UserWrite>,
}

/// 批次期间的一次用户写入。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UserWrite {
    /// 写入的真实绝对路径，连同它下面的全部内容（文件树对目录的操作；保存的路径之后被换成目录时同样保守）。
    pub(crate) path: PathBuf,
    /// false：结果没能记下，是否写入、写了什么未知。
    pub(crate) recorded: bool,
}

pub(crate) struct RecordedAcceptance {
    pub(crate) path: String,
    pub(crate) acceptance: Acceptance,
    pub(crate) object_identity: Option<String>,
    pub(crate) rename_source: Option<ShownRenameSource>,
}

/// 原有版本 JSON 的 `kind` 与版本值保持不变。旧记录可能缺对象身份或重命名源。
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AcceptedVersion {
    #[serde(flatten)]
    version: ObjectVersion,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    object_identity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rename_source: Option<ShownRenameSource>,
}

/// 可审阅：基线完整（批次曾 open），写入者持有或已释放归属。不完整的基线批次从未写入。
/// 按 `w.id = b.workspace_id` 连接（不按旧 `base.root_path`），确保同目录对象重新定位后仍解析到当前路径与卷／对象身份（票 147、Q3）。
const REVIEW_BATCH: &str = "
    SELECT b.id, b.run_id, b.seq, b.state, b.opened_at, b.baseline_id, base.root_path,
           res.checkpoint_id, cp.captured_at, w.root_volume, w.root_object, b.checkpoint_cleared_at,
           b.workspace_id, w.root_path, w.removed_at, b.relocation_identity_broken
    FROM change_batch b
    JOIN code_checkpoint base ON base.id = b.baseline_id
    JOIN workspace w ON w.id = b.workspace_id
    LEFT JOIN change_batch_result res ON res.batch_id = b.id
    LEFT JOIN code_checkpoint cp ON cp.id = res.checkpoint_id
    WHERE b.state IN ('open', 'released')
      AND NOT EXISTS (SELECT 1 FROM checkpoint_gap g WHERE g.checkpoint_id = b.baseline_id)";

/// 用户写入记录（保存、文件树操作）与批次窗口 `[?1, ?2]` 重叠：登记不晚于窗口结束，且结束不早于窗口开始。
/// 结果没能记下的记录（`ended_at` 为空）以登记时刻为界：用户磁盘操作在登记前取得发布阶段、记下结果后才退出，
/// 而批次的基线扫描要等重叠的发布阶段全部退出，扫描期间新的发布等它结束（[`crate::write_lease`]）；宿主重启时
/// 操作随进程结束。所以登记早于批次打开的操作在基线扫描前已经结束，它可能的写入都在基线里，不属于这个批次。
/// 不重叠的 Workspace 中的操作不受这一互斥约束，但它们只写在自己的根目录下，到不了这个批次的根目录。
const USER_WRITE_WINDOW: &str = "requested_at <= ?2 AND coalesce(ended_at, requested_at) >= ?1";

impl CoreStore {
    /// 记下批次的结果（一个检查点）。批次已有结果、或不是可审阅的批次时什么都不写，返回 Err。
    pub fn record_batch_result(
        &mut self,
        batch_id: &str,
        root_path: &str,
        capture: &Capture,
    ) -> rusqlite::Result<String> {
        let tx = self.conn.transaction()?;
        let checkpoint_id = insert_result(&tx, batch_id, root_path, capture)?;
        tx.commit()?;
        Ok(checkpoint_id)
    }

    /// 同一事务内记下批次结果并将该指定批次改为 `released`（票 172）：
    /// 供暂停封存结算与批次收束使用，确保结算提交后暂停期 Restore 立即可用；失败时整体回滚。
    pub fn record_batch_result_and_release(
        &mut self,
        batch_id: &str,
        root_path: &str,
        capture: &Capture,
    ) -> rusqlite::Result<String> {
        let tx = self.conn.transaction()?;
        let checkpoint_id = insert_result(&tx, batch_id, root_path, capture)?;
        tx.execute(
            "UPDATE change_batch SET state = 'released', ended_at = coalesce(ended_at, ?2)
             WHERE id = ?1 AND state IN ('capturing', 'open')",
            params![batch_id, now_millis()],
        )?;
        tx.commit()?;
        Ok(checkpoint_id)
    }

    /// Workspace 的可审阅批次，最近建立的在前。
    pub fn review_batches(&self, workspace_id: &str) -> rusqlite::Result<Vec<ReviewBatch>> {
        self.rows(
            &format!(
                "{REVIEW_BATCH} AND b.workspace_id = ?1 ORDER BY b.opened_at DESC, b.rowid DESC"
            ),
            workspace_id,
            review_batch,
        )
    }

    /// 当前 Session 在同 Project 内覆盖全部 Workspace（含已软移除 Workspace）的可审阅批次，最近建立的在前（票 147）。
    pub fn review_batches_for_session(
        &self,
        session_id: &str,
    ) -> rusqlite::Result<Vec<ReviewBatch>> {
        self.rows(
            &format!(
                "{REVIEW_BATCH}
                 AND EXISTS (
                     SELECT 1 FROM run r
                     JOIN task t ON t.id = r.task_id
                     JOIN session s ON s.id = t.session_id
                     WHERE r.id = b.run_id
                       AND t.session_id = ?1
                       AND r.project_id = s.project_id
                       AND w.project_id = s.project_id
                 )
                 ORDER BY b.opened_at DESC, b.rowid DESC"
            ),
            session_id,
            review_batch,
        )
    }

    /// 项目内全部 Workspace（含已软移除 Workspace）的可审阅批次，最近建立的在前（票 147）。
    pub fn review_batches_for_project(
        &self,
        project_id: &str,
    ) -> rusqlite::Result<Vec<ReviewBatch>> {
        self.rows(
            &format!(
                "{REVIEW_BATCH} AND w.project_id = ?1 ORDER BY b.opened_at DESC, b.rowid DESC"
            ),
            project_id,
            review_batch,
        )
    }

    /// 一个可审阅批次；不存在或不可审阅时为 None。
    pub fn review_batch(&self, batch_id: &str) -> rusqlite::Result<Option<ReviewBatch>> {
        self.conn
            .query_row(
                &format!("{REVIEW_BATCH} AND b.id = ?1"),
                [batch_id],
                review_batch,
            )
            .optional()
    }

    /// 检查点的全部对象（按路径）。
    pub fn checkpoint_objects(
        &self,
        checkpoint_id: &str,
    ) -> rusqlite::Result<Vec<(String, BaselineEntry)>> {
        self.conn
            .prepare(
                "SELECT kind, mode, modified_ns, content_blob, byte_len, link_target, object_identity, path
                 FROM checkpoint_entry WHERE checkpoint_id = ?1 ORDER BY path",
            )?
            .query_map([checkpoint_id], |r| Ok((r.get(7)?, entry_row(r)?)))?
            .collect()
    }

    /// 检查点中没能保护的路径。
    pub fn checkpoint_gaps(&self, checkpoint_id: &str) -> rusqlite::Result<Vec<ProtectionGap>> {
        gaps(&self.conn, checkpoint_id)
    }

    /// 与批次 `[opened_at, until]` 重叠的写入者：该 Run 已交出的 ToolCall、Agent 启动的开发服务器，以及用户的
    /// 保存与文件树操作（含结果没能记下的）。
    pub(crate) fn batch_writers(
        &self,
        batch: &ReviewBatch,
        until: i64,
    ) -> rusqlite::Result<BatchWriters> {
        let window = (batch.opened_at, until);
        let mut user = self.user_saves(window)?;
        user.extend(self.user_file_operations(window)?);
        user.extend(self.user_replace_writes(window)?);
        Ok(BatchWriters {
            agent: self.agent_targets(
                &batch.run_id,
                &batch.workspace_id,
                Path::new(&batch.captured_root_path),
                Path::new(&batch.root.path),
                window,
            )?,
            user,
        })
    }

    /// 已交出的写入步目标（见 [`exact_targets`]）。
    fn agent_targets(
        &self,
        run_id: &str,
        workspace_id: &str,
        captured_root: &Path,
        current_root: &Path,
        window: (i64, i64),
    ) -> rusqlite::Result<Option<Vec<PathBuf>>> {
        let steps = self.handed_steps(run_id, window)?;
        let servers = self.agent_servers(window)?;
        if servers.iter().any(|(ws_id, _)| ws_id == workspace_id) {
            return Ok(None);
        }
        let server_roots: Vec<String> = servers.into_iter().map(|(_, root)| root).collect();
        if captured_root != current_root
            && server_roots.iter().any(|other| {
                current_root.starts_with(other) || Path::new(other).starts_with(current_root)
            })
        {
            return Ok(None);
        }
        Ok(exact_targets(captured_root, steps, &server_roots))
    }

    /// 该 Run 与窗口重叠、已交出的 ToolCall 的各步（动作与目标）；没有步骤的调用是一行空值。
    fn handed_steps(
        &self,
        run_id: &str,
        (opened, until): (i64, i64),
    ) -> rusqlite::Result<Vec<(Option<String>, Option<String>)>> {
        self.conn
            .prepare(
                "SELECT s.op, s.target FROM tool_call c LEFT JOIN tool_step s ON s.tool_call_id = c.id
                 WHERE c.run_id = ?1 AND (c.handed_over_at IS NOT NULL OR c.process_leader IS NOT NULL)
                   AND coalesce(c.handed_over_at, c.requested_at) <= ?3
                   AND (c.ended_at IS NULL OR c.ended_at >= ?2)",
            )?
            .query_map(params![run_id, opened, until], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect()
    }

    /// 与窗口重叠、由 Agent 启动（或接管为可写作业）的进程实例所在 Workspace 的 ID 与根目录。
    /// 经启动 Seatbelt profile 核验对目标 Workspace 只读的作业（`read_only_verified = 1`）不扩大 Agent Write Reach（票 174）。
    fn agent_servers(
        &self,
        (opened, until): (i64, i64),
    ) -> rusqlite::Result<Vec<(String, String)>> {
        self.conn
            .prepare(
                "SELECT s.workspace_id, w.root_path FROM terminal_instance i
                 JOIN terminal_session s ON s.id = i.session_id
                 JOIN workspace w ON w.id = s.workspace_id
                 LEFT JOIN background_job_instance bji ON bji.instance_id = i.id
                 LEFT JOIN background_job j ON j.id = bji.job_id
                 WHERE (i.run_id IS NOT NULL OR j.id IS NOT NULL)
                   AND coalesce(j.read_only_verified, 0) = 0
                   AND i.started_at <= ?2 AND (i.ended_at IS NULL OR i.ended_at >= ?1)",
            )?
            .query_map(params![opened, until], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect()
    }

    /// 批次期间写入了内容、结果没能记下或写入失败后磁盘不能证明未变（可能留下部分内容）的保存；后两种是结果
    /// 未知的用户写入。失败后读回的版本仍是依据的版本时，用户没有写入任何字节。
    fn user_saves(&self, (opened, until): (i64, i64)) -> rusqlite::Result<Vec<UserWrite>> {
        self.conn
            .prepare(&format!(
                "SELECT path, written_sha256 IS NOT NULL FROM file_save
                 WHERE {USER_WRITE_WINDOW}
                   AND (written_sha256 IS NOT NULL OR outcome IS NULL
                        OR json_extract(outcome, '$.outcome') = 'writeFailed'
                           AND coalesce(json_extract(outcome, '$.disk.sha256') <> base_sha256, 1))"
            ))?
            .query_map(params![opened, until], |r| {
                Ok(UserWrite {
                    path: PathBuf::from(r.get::<_, String>(0)?),
                    recorded: r.get(1)?,
                })
            })?
            .collect()
    }

    fn user_file_operations(
        &self,
        (opened, until): (i64, i64),
    ) -> rusqlite::Result<Vec<UserWrite>> {
        let rows: Vec<(String, String, Option<String>)> = self
            .conn
            .prepare(&format!(
                "SELECT w.root_path, f.operation, f.outcome FROM file_operation f
                 JOIN workspace w ON w.id = f.workspace_id
                 WHERE {USER_WRITE_WINDOW}"
            ))?
            .query_map(params![opened, until], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut writes = Vec::new();
        for row in rows {
            writes.extend(recorded_file_operation(row)?);
        }
        Ok(writes)
    }

    /// 批次期间重叠的全局替换写盘、悬停／未知替换意图与撤销替换写盘（票 157）：
    /// 复用同一 [`USER_WRITE_WINDOW`] 窗口判定；绝不进入 Agent 批次，但完整计入混合来源归因。
    fn user_replace_writes(&self, (opened, until): (i64, i64)) -> rusqlite::Result<Vec<UserWrite>> {
        let mut writes = Vec::new();
        let entry_rows: Vec<(String, String, String, String, Option<String>)> = self
            .conn
            .prepare(&format!(
                "SELECT e.root_path, w.root_path, e.rel_path, e.status, e.after_sha256
                 FROM replace_checkpoint_entry e
                 JOIN workspace w ON w.id = e.workspace_id
                 WHERE {USER_WRITE_WINDOW}
                   AND e.status NOT IN ('skipped', 'notStarted')"
            ))?
            .query_map(params![opened, until], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        for (recorded_root, current_root, rel_path, status, after_sha) in entry_rows {
            let recorded =
                after_sha.is_some() && !matches!(status.as_str(), "pending" | "unknown" | "failed");
            let first = PathBuf::from(&recorded_root).join(&rel_path);
            writes.push(UserWrite {
                path: first,
                recorded,
            });
            if current_root != recorded_root {
                writes.push(UserWrite {
                    path: PathBuf::from(&current_root).join(&rel_path),
                    recorded,
                });
            }
        }
        // 撤销替换写盘及未收束／未知撤销意图（与批次窗口重叠时同样纳入用户写入集合，
        // 并按 workspace_id 关联当前 workspace.root_path，保持同对象重新定位后的路径匹配一致）。
        let undo_rows: Vec<(String, Option<i64>, String, Option<String>)> = self
            .conn
            .prepare(
                "SELECT u.status, u.ended_at, je.value, w.root_path
                 FROM replace_undo_attempt u
                 JOIN json_each(u.items_json) je
                 LEFT JOIN workspace w ON w.id = json_extract(je.value, '$.workspaceId')
                 WHERE u.requested_at <= ?2
                   AND coalesce(u.ended_at, u.settled_at, u.requested_at) >= ?1",
            )?
            .query_map(params![opened, until], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        for (attempt_status, ended_at, item_json, current_root) in undo_rows {
            let item: UndoAttemptItem = parse_json(&item_json)?;
            let recorded = match &item.outcome {
                Some(UndoItemOutcome::Restored { .. }) => Some(true),
                Some(UndoItemOutcome::Failed { .. } | UndoItemOutcome::Unknown { .. }) => {
                    Some(false)
                }
                None if attempt_status != "held" || ended_at.is_none() => Some(false),
                _ => None,
            };
            if let Some(recorded) = recorded {
                let first = PathBuf::from(&item.root_path).join(&item.rel_path);
                writes.push(UserWrite {
                    path: first,
                    recorded,
                });
                if let Some(current_root) = current_root
                    && current_root != item.root_path
                {
                    writes.push(UserWrite {
                        path: PathBuf::from(&current_root).join(&item.rel_path),
                        recorded,
                    });
                }
            }
        }
        Ok(writes)
    }

    /// 写入了内容的用户保存与全局替换／撤销写盘（`path` 是保存时的绝对路径），按记下结果的时间先后。
    pub fn written_saves(&self, path: &str) -> rusqlite::Result<Vec<WrittenSave>> {
        let mut saves: Vec<WrittenSave> = self
            .conn
            .prepare(
                "SELECT written_sha256, ended_at FROM file_save
                 WHERE path = ?1 AND written_sha256 IS NOT NULL ORDER BY ended_at, id",
            )?
            .query_map([path], |r| {
                Ok(WrittenSave {
                    sha256: r.get(0)?,
                    ended_at: r.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let target = Path::new(path);
        let replace_rows: Vec<(String, String, String, String, i64)> = self
            .conn
            .prepare(
                "SELECT e.root_path, w.root_path, e.rel_path, e.after_sha256, e.ended_at
                 FROM replace_checkpoint_entry e
                 JOIN workspace w ON w.id = e.workspace_id
                 WHERE e.after_sha256 IS NOT NULL AND e.ended_at IS NOT NULL",
            )?
            .query_map([], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        for (rec_root, cur_root, rel, sha256, ended_at) in replace_rows {
            let matches_rec = Path::new(&rec_root).join(&rel) == target;
            let matches_cur = Path::new(&cur_root).join(&rel) == target;
            if matches_rec || matches_cur {
                saves.push(WrittenSave { sha256, ended_at });
            }
        }
        let undo_rows: Vec<(i64, String, Option<String>)> = self
            .conn
            .prepare(
                "SELECT coalesce(u.ended_at, u.settled_at), je.value, w.root_path
                 FROM replace_undo_attempt u
                 JOIN json_each(u.items_json) je
                 LEFT JOIN workspace w ON w.id = json_extract(je.value, '$.workspaceId')
                 WHERE coalesce(u.ended_at, u.settled_at) IS NOT NULL",
            )?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (ended_at, item_json, current_root) in undo_rows {
            let item: UndoAttemptItem = parse_json(&item_json)?;
            if let Some(UndoItemOutcome::Restored { version }) = item.outcome {
                let matches_rec = Path::new(&item.root_path).join(&item.rel_path) == target;
                let matches_cur = current_root
                    .as_deref()
                    .is_some_and(|cur_root| Path::new(cur_root).join(&item.rel_path) == target);
                if matches_rec || matches_cur {
                    saves.push(WrittenSave {
                        sha256: version.sha256,
                        ended_at,
                    });
                }
            }
        }
        saves.sort_by_key(|s| s.ended_at);
        Ok(saves)
    }

    /// 在一个事务里记下已核对的对象与版本，返回接受时间。
    pub(crate) fn record_acceptance(&mut self, request: &AcceptChanges) -> rusqlite::Result<i64> {
        let now = now_millis();
        let tx = self.conn.transaction()?;
        for file in &request.files {
            let version = serde_json::to_string(&AcceptedVersion {
                version: file.version.clone(),
                object_identity: file.object_identity.clone(),
                rename_source: file.rename_source.clone(),
            })
            .expect("版本与对象身份可序列化");
            tx.execute(
                "INSERT INTO change_acceptance (batch_id, path, version, scope, accepted_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    request.batch_id,
                    file.path,
                    version,
                    enum_text(&request.scope),
                    now
                ],
            )?;
        }
        tx.commit()?;
        Ok(now)
    }

    /// 批次的全部接受，按记录先后。
    pub(crate) fn acceptances(&self, batch_id: &str) -> rusqlite::Result<Vec<RecordedAcceptance>> {
        self.conn
            .prepare(
                "SELECT path, version, scope, accepted_at FROM change_acceptance
                 WHERE batch_id = ?1 ORDER BY id",
            )?
            .query_map([batch_id], |r| {
                let version: AcceptedVersion = parse_json(&r.get::<_, String>(1)?)?;
                Ok(RecordedAcceptance {
                    path: r.get(0)?,
                    acceptance: Acceptance {
                        version: version.version,
                        scope: parse_enum(&r.get::<_, String>(2)?)?,
                        accepted_at: r.get(3)?,
                    },
                    object_identity: version.object_identity,
                    rename_source: version.rename_source,
                })
            })?
            .collect()
    }
}

/// 调用方负责事务提交：正常批次结算与用户裁定解除共用同一结果记录。
pub(super) fn insert_result(
    tx: &rusqlite::Transaction<'_>,
    batch_id: &str,
    root_path: &str,
    capture: &Capture,
) -> rusqlite::Result<String> {
    let checkpoint_id = insert_checkpoint(tx, batch_id, root_path, capture)?;
    let changed = tx.execute(
        "INSERT INTO change_batch_result (batch_id, checkpoint_id)
         SELECT id, ?2 FROM change_batch WHERE id = ?1 AND baseline_id IS NOT NULL",
        params![batch_id, checkpoint_id],
    )?;
    if changed != 1 {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    }
    Ok(checkpoint_id)
}

/// 交出记录说明的写入目标。没有步骤的调用（shell、dev_server）、不认得的动作、没有记下或不在根目录下的写入目标、
/// 与根目录重叠的 Agent 进程，以及根本找不到交出记录时，范围都是整个根目录（None）。
fn exact_targets(
    root: &Path,
    steps: Vec<(Option<String>, Option<String>)>,
    servers: &[String],
) -> Option<Vec<PathBuf>> {
    let shared = |other: &String| root.starts_with(other) || Path::new(other).starts_with(root);
    if steps.is_empty() || servers.iter().any(shared) {
        return None;
    }
    let mut targets = Vec::new();
    for (op, target) in steps {
        match (op.as_deref().and_then(StepOp::parse), target) {
            (Some(op), _) if !op.writes() => {}
            (Some(_), Some(target)) if Path::new(&target).starts_with(root) => {
                targets.push(PathBuf::from(target));
            }
            _ => return None,
        }
    }
    Some(targets)
}

fn recorded_file_operation(
    (root, operation, outcome): (String, String, Option<String>),
) -> rusqlite::Result<Vec<UserWrite>> {
    let outcome: Option<FileOperationOutcome> = outcome.as_deref().map(parse_json).transpose()?;
    Ok(file_operation_writes(
        Path::new(&root),
        &parse_json(&operation)?,
        outcome.as_ref(),
    ))
}

/// 一次文件树操作写到的真实路径：结果记下了按实际结果，没能记下按意图（结果未知）；没有改动任何东西的结果不算。
fn file_operation_writes(
    root: &Path,
    operation: &FileOperation,
    outcome: Option<&FileOperationOutcome>,
) -> Vec<UserWrite> {
    let paths = match outcome {
        Some(FileOperationOutcome::Done {
            absolute, previous, ..
        }) => [Some(absolute), previous.as_ref()]
            .into_iter()
            .flatten()
            .map(PathBuf::from)
            .collect(),
        Some(_) => Vec::new(),
        None => intended(root, operation),
    };
    paths
        .into_iter()
        .map(|path| UserWrite {
            path,
            recorded: outcome.is_some(),
        })
        .collect()
}

/// 结果没能记下的操作按意图：所在目录与执行时同样解析（[`real_dir`]）。解析不了时说明不了写到哪里，按整个根目录。
fn intended(root: &Path, operation: &FileOperation) -> Vec<PathBuf> {
    let place = |parent: &Path, name: &OsStr| real_dir(root, parent).ok().map(|dir| dir.join(name));
    let existing = |path: &str| {
        let path = Path::new(path);
        place(path.parent()?, path.file_name()?)
    };
    let paths = match operation {
        FileOperation::CreateFile { parent, name }
        | FileOperation::CreateDirectory { parent, name } => {
            place(Path::new(parent), OsStr::new(name)).map(|at| vec![at])
        }
        FileOperation::Rename { path, name, .. } => existing(path).map(|from| {
            let to = from.with_file_name(name);
            vec![from, to]
        }),
        FileOperation::Move {
            path, target_dir, ..
        } => (|| {
            let from = existing(path)?;
            let name = Path::new(path).file_name()?;
            let to_dir = real_dir(root, Path::new(target_dir)).ok()?;
            if !from.starts_with(root) || !to_dir.starts_with(root) {
                return None;
            }
            Some(vec![from, to_dir.join(name)])
        })(),
        FileOperation::Delete { path, .. } => existing(path).map(|at| vec![at]),
    };
    paths.unwrap_or_else(|| vec![root.to_path_buf()])
}

fn review_batch(r: &rusqlite::Row<'_>) -> rusqlite::Result<ReviewBatch> {
    let (id, run_id, seq, state) = batch_identity(r)?;
    let (workspace_id, root, workspace_removed, relocation_identity_broken) = batch_workspace(r)?;
    let workspace_label = workspace_label(&root.path);
    Ok(ReviewBatch {
        id,
        run_id,
        workspace_id,
        workspace_label,
        workspace_removed,
        relocation_identity_broken,
        seq,
        state,
        opened_at: r.get(4)?,
        baseline_id: r.get(5)?,
        captured_root_path: r.get(6)?,
        root,
        result: batch_result(r)?,
        checkpoint_cleared_at: r.get(11)?,
    })
}

fn batch_workspace(
    r: &rusqlite::Row<'_>,
) -> rusqlite::Result<(String, RegisteredRoot, bool, bool)> {
    let workspace_id: String = r.get(12)?;
    let root = checkpoint_root(r, 13, 9)?;
    let removed_at: Option<i64> = r.get(14)?;
    let broken: i64 = r.get(15)?;
    Ok((workspace_id, root, removed_at.is_some(), broken != 0))
}

fn batch_identity(
    r: &rusqlite::Row<'_>,
) -> rusqlite::Result<(String, String, i64, ChangeBatchState)> {
    Ok((
        r.get(0)?,
        r.get(1)?,
        r.get(2)?,
        parse_enum(&r.get::<_, String>(3)?)?,
    ))
}

/// 结果检查点的身份与捕获时间；还没有结果时为 None。
fn batch_result(r: &rusqlite::Row<'_>) -> rusqlite::Result<Option<(String, i64)>> {
    match r.get::<_, Option<String>>(7)? {
        Some(checkpoint) => Ok(Some((checkpoint, r.get(8)?))),
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(op: Option<&str>, target: Option<&str>) -> (Option<String>, Option<String>) {
        (op.map(str::to_owned), target.map(str::to_owned))
    }

    /// 写入范围只按认得的动作收窄：不认得的动作说明不了写到哪里，按整个根目录。
    #[test]
    fn an_unknown_step_action_reaches_the_whole_root() {
        let root = Path::new("/w");
        assert_eq!(
            exact_targets(
                root,
                vec![
                    step(Some("write"), Some("/w/a")),
                    step(Some("read"), Some("/w/b"))
                ],
                &[]
            ),
            Some(vec![PathBuf::from("/w/a")])
        );
        assert_eq!(
            exact_targets(
                root,
                vec![
                    step(Some("write"), Some("/w/a")),
                    step(Some("move"), Some("/w/b"))
                ],
                &[]
            ),
            None
        );
    }
}
