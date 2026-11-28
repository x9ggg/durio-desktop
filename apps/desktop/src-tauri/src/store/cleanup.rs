//! 追踪内容清理（票 129）：就地清空 Run 的内容列，留下骨架、用量与费用。

use durio_protocol::app::{CleanupRefusal, ContentCleanup, SharedAttachment, SkippedRun};
use rusqlite::{OptionalExtension, params};

use durio_protocol::git::GitHead;
use durio_protocol::git_effects::{GitEffect, ToolGitEffects};
use durio_protocol::verification::CheckResult;

use super::CoreStore;
use super::erasure::{parse, process_refusal, refusal_text, scrub_requirement};
use super::runs::insert_blob;
use crate::blob_store::BlobRef;

/// 原内容的位置换上的说明：复制进验证记录的输入摘录与工具输出摘出的问题（评审修复 P-1）。界面另有同一句。
pub const CLEARED_INPUT: &str = "内容已清理";

/// 清理的方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cleaning {
    /// 只求出结果，不改动（确认框用）。
    Preview,
    /// 清理可以清理的 Run；`whole` 为真时，有任何一个不能清理就整次不做。
    Clean { whole: bool },
    /// 快照恢复后按账本重放：不论此刻状态都清理。
    Replay,
}

/// 一个 Run 此刻能否清理。
enum Standing {
    Cleanable,
    Cleared,
    Refused(CleanupRefusal),
}

impl CoreStore {
    /// 清理 `run_ids` 里能清理的 Run（核心库里没有的忽略），在一个事务里完成；`before_commit` 在提交之前
    /// 拿到结果（写账本），失败则整次不做。可空的内容列置空；必填的文本写空串，必填的 Blob 引用改指 `empty`。
    pub fn clean_run_content(
        &mut self,
        run_ids: &[String],
        empty: &BlobRef,
        now: i64,
        cleaning: Cleaning,
        before_commit: impl FnOnce(&ContentCleanup) -> Result<(), String>,
    ) -> Result<ContentCleanup, String> {
        // 裁定 T3b：执行（不是预演或重放）没有完成时写明「内容清理未完成」与原因；只有账本已落盘而提交失败另有说法。
        let failed = |e: String| match cleaning {
            Cleaning::Clean { .. } => format!("内容清理未完成：{e}"),
            _ => e,
        };
        let columns = self
            .blob_reference_columns()
            .map_err(|e| failed(e.to_string()))?;
        let tx = self.conn.transaction().map_err(|e| failed(e.to_string()))?;
        let done = clean_in(&tx, &columns, run_ids, empty, now, cleaning)
            .map_err(|e| failed(e.to_string()))?;
        match cleaning {
            Cleaning::Preview => return Ok(done),
            Cleaning::Clean { whole: true } if !done.skipped.is_empty() => {
                return Err(failed(format!(
                    "有 {} 个 Run 不能清理：{}",
                    done.skipped.len(),
                    done.skipped
                        .iter()
                        .map(|s| format!("{}（{}）", s.run_id, refusal_text(s.reason)))
                        .collect::<Vec<_>>()
                        .join("、")
                )));
            }
            _ => {}
        }
        let ledgered = !done.cleared.is_empty();
        if ledgered {
            before_commit(&done).map_err(failed)?;
        }
        // 已定 T3：账本已落盘而核心库提交失败时，账本里的意图在快照恢复（或下次重放）时补做。
        tx.commit().map_err(|e| match ledgered {
            true => format!("当前清理未完成，意图已记账，恢复后会补做（{e}）"),
            false => failed(e.to_string()),
        })?;
        Ok(done)
    }
}

impl CoreStore {
    /// 这些 Run 中最早的受理时刻；没有时为 None（列出应用内副本用，评审修复 D-2）。
    pub fn earliest_accepted(&self, run_ids: &[String]) -> rusqlite::Result<Option<i64>> {
        self.conn.query_row(
            "SELECT min(accepted_at) FROM run WHERE id IN (SELECT value FROM json_each(?1))",
            [serde_json::to_string(run_ids).expect("Run 身份可以序列化")],
            |r| r.get(0),
        )
    }
}

/// 在事务里逐个归类并清理，最后核对清理后仍被引用的附件。
fn clean_in(
    tx: &rusqlite::Transaction<'_>,
    columns: &[(String, String)],
    run_ids: &[String],
    empty: &BlobRef,
    now: i64,
    cleaning: Cleaning,
) -> rusqlite::Result<ContentCleanup> {
    let mut done = ContentCleanup {
        cleared: vec![],
        already_cleared: vec![],
        skipped: vec![],
        shared_attachments: vec![],
        copies: vec![],
        copies_unverified: None,
    };
    let mut attachments = vec![];
    insert_blob(tx, empty, now)?;
    for run_id in run_ids {
        match (standing(tx, run_id)?, cleaning) {
            (None, _) => {}
            (Some(Standing::Cleared), _) => done.already_cleared.push(run_id.clone()),
            (Some(Standing::Refused(reason)), Cleaning::Preview | Cleaning::Clean { .. }) => {
                done.skipped.push(SkippedRun {
                    run_id: run_id.clone(),
                    reason,
                })
            }
            _ => {
                attachments.extend(sent_attachments(tx, run_id)?);
                clear(tx, run_id, empty.id(), now)?;
                done.cleared.push(run_id.clone());
            }
        }
    }
    for (run_id, path, blob) in attachments {
        if referenced(tx, columns, &blob)? {
            done.shared_attachments
                .push(SharedAttachment { run_id, path });
        }
    }
    Ok(done)
}

fn standing(tx: &rusqlite::Transaction<'_>, run_id: &str) -> rusqlite::Result<Option<Standing>> {
    let found: Option<(bool, bool, bool)> = tx
        .query_row(
            "SELECT r.content_cleared_at IS NOT NULL, r.ended_at IS NULL,
                EXISTS (SELECT 1 FROM run_pause p WHERE p.run_id = r.id AND p.ended_at IS NULL)
             FROM run r WHERE r.id = ?1",
            [run_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let Some(found) = found else {
        return Ok(None);
    };
    Ok(Some(match found {
        (true, _, _) => Standing::Cleared,
        (false, _, true) => Standing::Refused(CleanupRefusal::Paused),
        (false, true, false) => Standing::Refused(CleanupRefusal::Running),
        (false, false, false) => match process_refusal(tx, run_id)? {
            Some(reason) => Standing::Refused(reason),
            None => Standing::Cleanable,
        },
    }))
}

/// 这个 Run 交给模型的附件：路径与内容的 Blob。
pub(super) fn sent_attachments(
    tx: &rusqlite::Transaction<'_>,
    run_id: &str,
) -> rusqlite::Result<Vec<(String, Option<String>, String)>> {
    tx.prepare(
        "SELECT c.path, c.snapshot_blob FROM turn_context c JOIN run r ON r.turn_id = c.turn_id
         WHERE r.id = ?1 AND c.role = 'attachment' AND c.snapshot_blob IS NOT NULL ORDER BY c.ordinal",
    )?
    .query_map([run_id], |r| Ok((run_id.to_owned(), r.get(0)?, r.get(1)?)))?
    .collect()
}

pub(super) fn referenced(
    tx: &rusqlite::Transaction<'_>,
    columns: &[(String, String)],
    blob: &str,
) -> rusqlite::Result<bool> {
    let any = columns
        .iter()
        .map(|(table, column)| {
            format!("EXISTS (SELECT 1 FROM \"{table}\" WHERE \"{column}\" = ?1)")
        })
        .collect::<Vec<_>>()
        .join(" OR ");
    tx.query_row(&format!("SELECT {any}"), [blob], |r| r.get(0))
}

fn clear(
    tx: &rusqlite::Transaction<'_>,
    run_id: &str,
    empty: &str,
    now: i64,
) -> rusqlite::Result<()> {
    let turn = "(SELECT turn_id FROM run WHERE id = ?1)";
    // 用户消息的 Blob 有无表示受理时是否记录了上下文（票 60），所以改指空内容，不置空。
    tx.execute(
        &format!(
            "UPDATE turn SET input = '', prompt_blob = iif(prompt_blob IS NULL, NULL, ?2) WHERE id = {turn}"
        ),
        [run_id, empty],
    )?;
    tx.execute(
        &format!("UPDATE turn_context SET snapshot_blob = ?2 WHERE turn_id = {turn} AND snapshot_blob IS NOT NULL"),
        [run_id, empty],
    )?;
    tx.execute(
        "UPDATE attempt SET request_blob = ?2, response_blob = iif(response_blob IS NULL, NULL, ?2)
         WHERE model_request_id IN (SELECT id FROM model_request WHERE run_id = ?1)",
        [run_id, empty],
    )?;
    clear_commands(tx, run_id)?;
    tx.execute(
        "UPDATE tool_call SET output_blob = iif(output_blob IS NULL, NULL, ?2) WHERE run_id = ?1",
        [run_id, empty],
    )?;
    tx.execute(
        "UPDATE tool_step SET target = NULL, output_blob = iif(output_blob IS NULL, NULL, ?2)
         WHERE tool_call_id IN (SELECT id FROM tool_call WHERE run_id = ?1)",
        [run_id, empty],
    )?;
    tx.execute(
        "UPDATE approval SET purpose = '' WHERE run_id = ?1",
        [run_id],
    )?;
    clear_free_text(tx, run_id)?;
    let task: String = tx.query_row("SELECT task_id FROM run WHERE id = ?1", [run_id], |r| {
        r.get(0)
    })?;
    scrub_requirement(tx, &task, run_id, CLEARED_INPUT)?;
    scrub_check_problems(tx, run_id)?;
    tx.execute(
        "UPDATE run SET output = NULL, content_cleared_at = ?2 WHERE id = ?1",
        params![run_id, now],
    )?;
    Ok(())
}

/// 已定 T1：导出视为内容的自由文本同样清掉（与导出一致）。必填的说明换成 [`CLEARED_INPUT`]，状态、哈希、大小
/// 与时间保留；审批资源只清路径、保留 action；Git 效果保留状态与 SHA，只换掉分支名与未采集的说明。
fn clear_free_text(tx: &rusqlite::Transaction<'_>, run_id: &str) -> rusqlite::Result<()> {
    let calls = "(SELECT id FROM tool_call WHERE run_id = ?1)";
    for sql in [
        "UPDATE run SET status_detail = iif(status_detail IS NULL, NULL, ?2) WHERE id = ?1"
            .to_owned(),
        "UPDATE turn_context SET detail = iif(detail IS NULL, NULL, ?2)
         WHERE turn_id = (SELECT turn_id FROM run WHERE id = ?1)"
            .to_owned(),
        "UPDATE attempt SET error = iif(error IS NULL, NULL, ?2)
         WHERE model_request_id IN (SELECT id FROM model_request WHERE run_id = ?1)"
            .to_owned(),
        "UPDATE tool_call SET detail = iif(detail IS NULL, NULL, ?2) WHERE run_id = ?1".to_owned(),
        format!(
            "UPDATE tool_step SET detail = iif(detail IS NULL, NULL, ?2) WHERE tool_call_id IN {calls}"
        ),
        "UPDATE approval SET detail = iif(detail IS NULL, NULL, ?2) WHERE run_id = ?1".to_owned(),
    ] {
        tx.execute(&sql, [run_id, CLEARED_INPUT])?;
    }
    // 裁定 T1b：资源只清掉路径，action 留作历史（保留作业的授权仍读作保留）；已清理 Run 的批准不参与授权匹配。
    let approvals: Vec<(String, String)> = tx
        .prepare("SELECT id, resources FROM approval WHERE run_id = ?1")?
        .query_map([run_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, text) in approvals {
        let mut resources: Vec<crate::approvals::Resource> = parse(&text)?;
        for resource in &mut resources {
            resource.requested.clear();
            resource.resolved.clear();
        }
        tx.execute(
            "UPDATE approval SET resources = ?2 WHERE id = ?1",
            params![id, serde_json::to_string(&resources).expect("资源可序列化")],
        )?;
    }
    let effects: Vec<(String, String)> = tx
        .prepare(
            "SELECT id, git_effects FROM tool_call WHERE run_id = ?1 AND git_effects IS NOT NULL",
        )?
        .query_map([run_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (call, text) in effects {
        let scrubbed = without_names(parse(&text)?);
        tx.execute(
            "UPDATE tool_call SET git_effects = ?2 WHERE id = ?1",
            params![
                call,
                serde_json::to_string(&scrubbed).expect("Git 效果可以序列化")
            ],
        )?;
    }
    Ok(())
}

/// Git 效果里的分支名与未采集说明换成 [`CLEARED_INPUT`]。
fn without_names(effects: ToolGitEffects) -> ToolGitEffects {
    let name = || CLEARED_INPUT.to_owned();
    let head = |head: GitHead| match head {
        GitHead::Branch { .. } => GitHead::Branch { name: name() },
        detached => detached,
    };
    match effects {
        ToolGitEffects::NotCollected { .. } => ToolGitEffects::NotCollected { detail: name() },
        ToolGitEffects::Changed {
            effects,
            attribution_uncertain,
            started_at,
            ended_at,
        } => ToolGitEffects::Changed {
            effects: effects
                .into_iter()
                .map(|effect| match effect {
                    GitEffect::BranchSwitched { from, to } => GitEffect::BranchSwitched {
                        from: head(from),
                        to: head(to),
                    },
                    GitEffect::BranchCreated { sha, .. } => {
                        GitEffect::BranchCreated { name: name(), sha }
                    }
                    GitEffect::BranchDeleted { sha, .. } => {
                        GitEffect::BranchDeleted { name: name(), sha }
                    }
                    GitEffect::HistoryRewritten { before, after, .. } => {
                        GitEffect::HistoryRewritten {
                            branch: name(),
                            before,
                            after,
                        }
                    }
                    GitEffect::BranchAdvanced { before, after, .. } => GitEffect::BranchAdvanced {
                        branch: name(),
                        before,
                        after,
                    },
                    other => other,
                })
                .collect(),
            attribution_uncertain,
            started_at,
            ended_at,
        },
        unchanged => unchanged,
    }
}

/// 这个 Run 的检查从工具输出里摘出的问题：说明换成 [`CLEARED_INPUT`]，文件与行号保留。
fn scrub_check_problems(tx: &rusqlite::Transaction<'_>, run_id: &str) -> rusqlite::Result<()> {
    let rows: Vec<(String, String)> = tx
        .prepare(
            "SELECT c.tool_call_id, c.result FROM verification_check c
             JOIN tool_call t ON t.id = c.tool_call_id WHERE t.run_id = ?1",
        )?
        .query_map([run_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (call, text) in rows {
        let mut result: CheckResult = parse(&text)?;
        without_problem_text(&mut result);
        tx.execute(
            "UPDATE verification_check SET result = ?2 WHERE tool_call_id = ?1",
            params![
                call,
                serde_json::to_string(&result).expect("检查结果可以序列化")
            ],
        )?;
    }
    Ok(())
}

/// 清去这个 Run 的工具调用命令，以及它经 `dev_server` 启动、只属于它的会话命令（用户自己的终端与别的 Run 的
/// 会话不动）。两者都编进待核对对象的 binding（评审修复 P-2／P-8）：原先适用的解除改记清理后的 binding，
/// 同一对象仍然适用；原先已失配的只抹去命令，另加标记使它保持失配。
fn clear_commands(tx: &rusqlite::Transaction<'_>, run_id: &str) -> rusqlite::Result<()> {
    let current = "SELECT c.binding FROM recovery_process_current c JOIN process_recovery p
         ON c.kind = p.kind AND c.holder_id = p.holder_id WHERE p.id = ?1";
    let before: Vec<(String, String, String)> = tx
        .prepare(
            "SELECT p.id, p.binding, c.binding FROM process_recovery p JOIN recovery_process_current c
             ON c.kind = p.kind AND c.holder_id = p.holder_id WHERE c.run_id = ?1",
        )?
        .query_map([run_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    tx.execute(
        "UPDATE tool_call SET command = '' WHERE run_id = ?1",
        [run_id],
    )?;
    tx.execute(
        "UPDATE terminal_session SET command = '' WHERE id IN (SELECT session_id FROM terminal_instance WHERE run_id = ?1)
         AND NOT EXISTS (SELECT 1 FROM terminal_instance i WHERE i.session_id = terminal_session.id
           AND (i.run_id IS NULL OR i.run_id <> ?1))",
        [run_id],
    )?;
    for (id, stored, was) in before {
        let now: String = tx.query_row(current, [&id], |r| r.get(0))?;
        let rebound = match (now == was, stored == was) {
            (true, _) => continue,
            (false, true) => now,
            (false, false) => tx.query_row(
                "SELECT json_set(?1, '$.command', '', '$.stale_when_cleaned', json('true'))",
                [&stored],
                |r| r.get(0),
            )?,
        };
        tx.execute(
            "UPDATE process_recovery SET binding = ?2 WHERE id = ?1",
            params![id, rebound],
        )?;
    }
    Ok(())
}

/// 检查结果里从工具输出摘出的问题说明换成 [`CLEARED_INPUT`]（文件与行号保留）。
pub(super) fn without_problem_text(result: &mut CheckResult) {
    for problem in &mut result.problems {
        problem.message = CLEARED_INPUT.to_owned();
    }
}
