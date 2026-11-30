//! 缓冲草稿、未保存门控决定与用户保存结果的记录（票 51；票 22「退出与崩溃」「双向同步」、票 09、票 19）。
//!
//! - 草稿：每个 Workspace 的每个真实路径至多一份，随编辑整体替换；内容另存 SHA-256，读回时核对。
//! - 决定：用户在门控里选了什么。宿主写入的门控先登记（choice 为空），用户选择后补记一次，不再改写。
//! - 保存：先登记意图，写入后补记实际结果；结果没有记下时为空，读者应当作「未知」，不当作已保存。

use durio_protocol::app::{
    BufferDraft, FileVersion, GateChoice, GateFile, LineEnding, TextEncoding,
};

use durio_protocol::lifecycle::QuitDiscard;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::atomic::{AtomicI64, Ordering};

use super::runs::{enum_text, parse_enum};
use super::{CoreStore, MIGRATIONS};
use crate::blob_store::hex;
use crate::shared::now_millis;

/// 读回的一份草稿。`content` 为 Err 时材料损坏，内容不可用，值为原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredDraft {
    pub path: String,
    pub target: String,
    pub base: FileVersion,
    pub saved_at: i64,
    pub content: Result<(TextEncoding, LineEnding, String), String>,
}

/// 门控的场合。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Occasion {
    SendTask,
    HostWrite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveKind {
    Save,
    SaveAs,
}

fn draft_revision(
    conn: &Connection,
    workspace_id: &str,
    target: &str,
) -> rusqlite::Result<Option<i64>> {
    conn.query_row(
        "SELECT saved_at FROM buffer_draft WHERE workspace_id = ?1 AND target = ?2",
        params![workspace_id, target],
        |row| row.get(0),
    )
    .optional()
}

/// `saved_at` 同时是已持久草稿的修订。时钟回拨、同毫秒写入、删后重新建立时不重用已见修订。
static DRAFT_REVISION: AtomicI64 = AtomicI64::new(0);

fn next_draft_revision(stored: Option<i64>) -> i64 {
    let now = now_millis().max(stored.unwrap_or(0) + 1);
    let previous = DRAFT_REVISION
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |last| {
            Some(now.max(last + 1))
        })
        .expect("草稿修订总能推进");
    now.max(previous + 1)
}

fn quit_discard_failure(error: rusqlite::Error) -> String {
    format!("无法删除退出时已选择不保存的草稿：{error}")
}

fn discard_current_draft(conn: &Connection, key: &QuitDiscard) -> Result<(), String> {
    let current =
        draft_revision(conn, &key.workspace_id, &key.target).map_err(quit_discard_failure)?;
    if current != key.revision {
        return Err(format!(
            "退出等待期间 {} 的草稿已变化，请重新核对。",
            key.target
        ));
    }
    if current.is_some() {
        conn.execute(
            "DELETE FROM buffer_draft WHERE workspace_id = ?1 AND target = ?2",
            params![key.workspace_id, key.target],
        )
        .map_err(quit_discard_failure)?;
    }
    Ok(())
}

impl CoreStore {
    /// 保存（替换）一份草稿。
    pub fn put_draft(&mut self, draft: &BufferDraft) -> rusqlite::Result<i64> {
        let saved_at = next_draft_revision(draft_revision(
            &self.conn,
            &draft.workspace_id,
            &draft.target,
        )?);
        self.conn.execute(
            "INSERT INTO buffer_draft (workspace_id, target, path, base_sha256, base_size, encoding,
                 eol, content, content_sha256, saved_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT (workspace_id, target) DO UPDATE SET path = excluded.path,
                 base_sha256 = excluded.base_sha256, base_size = excluded.base_size,
                 encoding = excluded.encoding, eol = excluded.eol, content = excluded.content,
                 content_sha256 = excluded.content_sha256, saved_at = excluded.saved_at",
            params![
                draft.workspace_id,
                draft.target,
                draft.path,
                draft.base.sha256,
                draft.base.size as i64,
                enum_text(&draft.encoding),
                enum_text(&draft.eol),
                draft.text,
                digest(draft.text.as_bytes()),
                saved_at,
            ],
        )?;
        Ok(saved_at)
    }

    /// 删除一份草稿；原来没有时也成功。
    pub fn drop_draft(&mut self, workspace_id: &str, target: &str) -> rusqlite::Result<()> {
        if let Some(previous) = draft_revision(&self.conn, workspace_id, target)? {
            DRAFT_REVISION.fetch_max(previous, Ordering::Relaxed);
        }
        self.conn.execute(
            "DELETE FROM buffer_draft WHERE workspace_id = ?1 AND target = ?2",
            params![workspace_id, target],
        )?;
        Ok(())
    }

    /// 仅在持有 AppDataArea 独占权的启动路径使用；无法核实时仍视为异常退出。
    pub fn proves_orderly_quit(database: &Path, id: &str) -> bool {
        let matched = || -> rusqlite::Result<bool> {
            let conn = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            let version: usize = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
            if version != MIGRATIONS.len() {
                return Ok(false);
            }
            conn.query_row(
                "SELECT EXISTS (SELECT 1 FROM quit_completion WHERE singleton = 1 AND quit_id = ?1)",
                [id],
                |row| row.get(0),
            )
        };
        matched().unwrap_or(false)
    }

    /// 完成标记也要成功才提交批量删除；任何一项过时或失败均保留全批草稿。
    pub fn discard_quit_drafts(
        &mut self,
        discards: &[QuitDiscard],
        orderly_quit: Option<&str>,
        prepare_marker: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {
        let tx = self.conn.transaction().map_err(quit_discard_failure)?;
        for key in discards {
            discard_current_draft(&tx, key)?;
        }
        if let Some(id) = orderly_quit {
            tx.execute(
                "INSERT INTO quit_completion (singleton, quit_id) VALUES (1, ?1)
                 ON CONFLICT (singleton) DO UPDATE SET quit_id = excluded.quit_id",
                [id],
            )
            .map_err(quit_discard_failure)?;
        }
        prepare_marker()?;
        tx.commit().map_err(quit_discard_failure)
    }

    /// 某个 Workspace 的全部草稿，按真实路径排序。内容按登记的摘要核对，不符或不可识别时为损坏。
    pub fn drafts(&self, workspace_id: &str) -> rusqlite::Result<Vec<StoredDraft>> {
        self.conn
            .prepare(
                "SELECT path, target, base_sha256, base_size, saved_at, encoding, eol,
                     CAST(content AS BLOB), content_sha256
                 FROM buffer_draft WHERE workspace_id = ?1 ORDER BY target",
            )?
            .query_map([workspace_id], |row| {
                Ok(StoredDraft {
                    path: row.get(0)?,
                    target: row.get(1)?,
                    base: FileVersion {
                        sha256: row.get(2)?,
                        size: row.get::<_, i64>(3)? as u64,
                    },
                    saved_at: row.get(4)?,
                    content: draft_content(row),
                })
            })?
            .collect()
    }

    /// 这些真实路径下已持久的恢复材料及其依据版本；实时编辑另由 WebView 核对。
    pub fn drafted(
        &self,
        workspace_id: &str,
        targets: &[String],
    ) -> rusqlite::Result<Vec<(GateFile, i64)>> {
        let mut statement = self.conn.prepare(
            "SELECT base_sha256, saved_at FROM buffer_draft WHERE workspace_id = ?1 AND target = ?2",
        )?;
        let mut found = vec![];
        for target in targets {
            if let Some((base, revision)) = statement
                .query_row(params![workspace_id, target], |row| {
                    Ok((row.get(0)?, row.get(1)?))
                })
                .optional()?
            {
                found.push((
                    GateFile {
                        target: target.clone(),
                        base,
                    },
                    revision,
                ));
            }
        }
        Ok(found)
    }

    /// 登记一次门控决定；`choice` 为 None 表示正在等待用户选择。返回决定的身份。
    pub fn record_decision(
        &mut self,
        workspace_id: &str,
        occasion: Occasion,
        run_id: Option<&str>,
        files: &[GateFile],
        choice: Option<GateChoice>,
    ) -> rusqlite::Result<String> {
        let id = uuid::Uuid::now_v7().to_string();
        let now = now_millis();
        let occasion = match occasion {
            Occasion::SendTask => "sendTask",
            Occasion::HostWrite => "hostWrite",
        };
        self.conn.execute(
            "INSERT INTO buffer_decision (id, workspace_id, occasion, run_id, files, choice,
                 asked_at, decided_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                id,
                workspace_id,
                occasion,
                run_id,
                serde_json::to_string(files).expect("门控文件可序列化"),
                choice.as_ref().map(enum_text),
                now,
                choice.map(|_| now),
            ],
        )?;
        Ok(id)
    }

    /// 补记等待中的决定；已有选择时不改写，返回 false。
    pub fn decide(&mut self, id: &str, choice: GateChoice) -> rusqlite::Result<bool> {
        let updated = self.conn.execute(
            "UPDATE buffer_decision SET choice = ?2, decided_at = ?3
             WHERE id = ?1 AND choice IS NULL",
            params![id, enum_text(&choice), now_millis()],
        )?;
        Ok(updated > 0)
    }

    /// 第一段：登记一次保存的意图，返回记录的序号（票 142 起记录所属 Workspace）。
    pub fn begin_save(
        &mut self,
        workspace_id: Option<&str>,
        kind: SaveKind,
        path: &str,
        base: Option<&str>,
        decision: Option<&str>,
    ) -> rusqlite::Result<i64> {
        let kind = match kind {
            SaveKind::Save => "save",
            SaveKind::SaveAs => "saveAs",
        };
        self.conn.execute(
            "INSERT INTO file_save (workspace_id, kind, path, base_sha256, decision_id, requested_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![workspace_id, kind, path, base, decision, now_millis()],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// 第二段：记录实际结果（`outcome` 为结果的 JSON）与写入的版本（只有写入了完整内容时）。
    pub fn end_save(
        &mut self,
        id: i64,
        outcome: &str,
        written: Option<&str>,
    ) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE file_save SET outcome = ?2, written_sha256 = ?3, ended_at = ?4
             WHERE id = ?1 AND outcome IS NULL",
            params![id, outcome, written, now_millis()],
        )?;
        Ok(())
    }
}

/// 草稿内容：字节按登记的摘要核对，再按 UTF-8、编码与行尾的名称解读；任何一项不成立即为损坏。
fn draft_content(row: &rusqlite::Row<'_>) -> Result<(TextEncoding, LineEnding, String), String> {
    let column = |i| row.get::<_, String>(i).map_err(|e| e.to_string());
    let bytes: Vec<u8> = row.get(7).map_err(|e| e.to_string())?;
    if digest(&bytes) != column(8)? {
        return Err("恢复内容与登记的摘要不符".to_owned());
    }
    let text = String::from_utf8(bytes).map_err(|_| "恢复内容不是有效的文本".to_owned())?;
    let encoding = parse_enum(&column(5)?).map_err(|_| "登记的编码无法识别".to_owned())?;
    let eol = parse_enum(&column(6)?).map_err(|_| "登记的行尾无法识别".to_owned())?;
    Ok((encoding, eol, text))
}

fn digest(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// 测试用的记录读取：决定与保存结果按登记顺序。
#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecisionRow {
    pub id: String,
    pub occasion: String,
    pub run_id: Option<String>,
    pub files: Vec<GateFile>,
    pub choice: Option<String>,
}

#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveRow {
    pub workspace_id: Option<String>,
    pub kind: String,
    pub path: String,
    pub base: Option<String>,
    pub decision: Option<String>,
    pub outcome: Option<String>,
    pub written: Option<String>,
}

#[cfg(test)]
impl CoreStore {
    pub fn decisions_for_test(&self) -> Vec<DecisionRow> {
        self.conn
            .prepare(
                "SELECT id, occasion, run_id, files, choice FROM buffer_decision ORDER BY rowid",
            )
            .unwrap()
            .query_map([], |row| {
                Ok(DecisionRow {
                    id: row.get(0)?,
                    occasion: row.get(1)?,
                    run_id: row.get(2)?,
                    files: serde_json::from_str(&row.get::<_, String>(3)?).unwrap(),
                    choice: row.get(4)?,
                })
            })
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    pub fn saves_for_test(&self) -> Vec<SaveRow> {
        self.conn
            .prepare(
                "SELECT workspace_id, kind, path, base_sha256, decision_id, outcome, written_sha256
                 FROM file_save ORDER BY id",
            )
            .unwrap()
            .query_map([], |row| {
                Ok(SaveRow {
                    workspace_id: row.get(0)?,
                    kind: row.get(1)?,
                    path: row.get(2)?,
                    base: row.get(3)?,
                    decision: row.get(4)?,
                    outcome: row.get(5)?,
                    written: row.get(6)?,
                })
            })
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::runs::tests::{accept, fx};

    #[test]
    fn a_host_write_decision_names_the_run_that_asked_and_is_decided_only_once() {
        let mut fx = fx();
        let run = accept(&mut fx, "run-1");
        let files = [GateFile {
            target: "/projects/ws/a.md".to_owned(),
            base: "ab".repeat(32),
        }];

        let id = fx
            .store
            .record_decision(
                &fx.workspace_id,
                Occasion::HostWrite,
                Some(&run.id),
                &files,
                None,
            )
            .unwrap();

        assert!(fx.store.decide(&id, GateChoice::WriteFirst).unwrap());
        assert!(
            !fx.store.decide(&id, GateChoice::Discard).unwrap(),
            "a decision is not rewritten"
        );
        let [row] = &fx.store.decisions_for_test()[..] else {
            panic!("one decision");
        };
        assert_eq!(row.id, id);
        assert_eq!(row.run_id.as_deref(), Some("run-1"));
        assert_eq!(row.files, files);
        assert_eq!(row.choice.as_deref(), Some("writeFirst"));
    }
}
