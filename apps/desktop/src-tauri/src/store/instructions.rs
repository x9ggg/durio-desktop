//! 全局指令与 Workspace 按文件说明开关覆盖（票 155，Schema v56）。
//!
//! - `global_instructions` 是应用级单行表（`id = 1`），随完整备份快照导出，
//!   绝不受项目彻底清除或 Workspace 移除影响。
//! - `workspace_instruction_override` 记录某 Workspace 下单个说明文件（或后续规则文件）相对路径的
//!   启停覆盖；缺失行表示沿用默认启用（`true`），纳入项目彻底清除删除链。

use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension, params};

use super::CoreStore;
use crate::shared::now_millis;

/// 持久化在核心库中的应用顶层全局指令记录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredGlobalInstructions {
    pub content: String,
    pub enabled: bool,
    pub updated_at: Option<i64>,
}

impl Default for StoredGlobalInstructions {
    fn default() -> Self {
        Self {
            content: String::new(),
            enabled: true,
            updated_at: None,
        }
    }
}

/// 在任意 SQLite 连接上读取全局指令记录（尚未保存过时返回默认空内容且启用）。
pub(crate) fn global_instructions_on(
    conn: &Connection,
) -> rusqlite::Result<StoredGlobalInstructions> {
    let row = conn
        .query_row(
            "SELECT content, enabled, updated_at FROM global_instructions WHERE id = 1",
            [],
            |r| {
                let content: String = r.get(0)?;
                let enabled: i64 = r.get(1)?;
                let updated_at: i64 = r.get(2)?;
                Ok(StoredGlobalInstructions {
                    content,
                    enabled: enabled != 0,
                    updated_at: Some(updated_at),
                })
            },
        )
        .optional()?;
    Ok(row.unwrap_or_default())
}

impl CoreStore {
    /// 读取应用顶层全局指令。尚未保存过时返回空内容与默认启用态。
    pub fn global_instructions(&self) -> rusqlite::Result<StoredGlobalInstructions> {
        global_instructions_on(&self.conn)
    }

    /// 持久化应用顶层全局指令（单行 upsert）。调用方须在宿主边界先完成 UTF-8 长度与已知秘密校验。
    pub fn save_global_instructions(
        &mut self,
        content: &str,
        enabled: bool,
    ) -> rusqlite::Result<StoredGlobalInstructions> {
        let now = now_millis();
        self.conn.execute(
            "INSERT INTO global_instructions (id, content, enabled, updated_at)
             VALUES (1, ?1, ?2, ?3)
             ON CONFLICT(id) DO UPDATE SET
                 content = excluded.content,
                 enabled = excluded.enabled,
                 updated_at = excluded.updated_at",
            params![content, i64::from(enabled), now],
        )?;
        Ok(StoredGlobalInstructions {
            content: content.to_owned(),
            enabled,
            updated_at: Some(now),
        })
    }

    /// 读取某个 Workspace 下全部按文件启停覆盖记录（键为相对路径，值为是否启用）。
    pub fn workspace_instruction_overrides(
        &self,
        workspace_id: &str,
    ) -> rusqlite::Result<BTreeMap<String, bool>> {
        let mut stmt = self.conn.prepare(
            "SELECT rel_path, enabled FROM workspace_instruction_override
             WHERE workspace_id = ?1 ORDER BY rel_path",
        )?;
        let rows = stmt.query_map([workspace_id], |r| {
            let rel_path: String = r.get(0)?;
            let enabled: i64 = r.get(1)?;
            Ok((rel_path, enabled != 0))
        })?;
        rows.collect()
    }

    /// 持久化某个未移除 Workspace 下指定说明文件的按文件启停覆盖。
    pub fn set_workspace_instruction_override(
        &mut self,
        workspace_id: &str,
        rel_path: &str,
        enabled: bool,
    ) -> Result<(), String> {
        let removed: Option<Option<i64>> = self
            .conn
            .query_row(
                "SELECT removed_at FROM workspace WHERE id = ?1",
                [workspace_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| format!("读取工作目录失败：{e}"))?;
        match removed {
            None => return Err("找不到对应的工作目录".to_owned()),
            Some(Some(_)) => {
                return Err("该工作目录已从项目移除，不能修改说明文件开关".to_owned());
            }
            Some(None) => {}
        }
        self.conn
            .execute(
                "INSERT INTO workspace_instruction_override (workspace_id, rel_path, enabled, updated_at)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(workspace_id, rel_path) DO UPDATE SET
                     enabled = excluded.enabled,
                     updated_at = excluded.updated_at",
                params![workspace_id, rel_path, i64::from(enabled), now_millis()],
            )
            .map_err(|e| format!("保存说明文件开关失败：{e}"))?;
        Ok(())
    }
}
