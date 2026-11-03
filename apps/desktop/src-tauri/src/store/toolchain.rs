//! 项目工具链登记（票 54）：用户确认时整体替换；读回时按种类排列。

use durio_platform::DirectoryIdentity;
use rusqlite::params;

use super::CoreStore;
use crate::shared::now_millis;
use crate::toolchain::{FileIdentity, Inspected};

/// 单元枚举在核心库里存为它的 camelCase 名称（与协议一致）。
fn name<T: serde::Serialize>(value: T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .expect("单元枚举序列化为字符串")
}

fn parse<T: serde::de::DeserializeOwned>(column: usize, text: String) -> rusqlite::Result<T> {
    serde_json::from_value(serde_json::Value::String(text)).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(column, rusqlite::types::Type::Text, e.into())
    })
}

impl CoreStore {
    /// 以 `tools` 整体替换登记，在一个事务里；失败时原登记不变。
    pub fn replace_toolchain(&mut self, tools: &[Inspected]) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM toolchain_tool", [])?;
        let now = now_millis();
        for tool in tools {
            let kind = name(tool.kind);
            tx.execute(
                "INSERT INTO toolchain_tool (kind, command_path, real_path, source, file_volume,
                     file_object, file_size, file_modified_ns, registered_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    kind,
                    tool.command,
                    tool.real_path,
                    name(tool.source),
                    tool.file.object.volume,
                    tool.file.object.object as i64,
                    tool.file.size as i64,
                    tool.file.modified_ns,
                    now
                ],
            )?;
            for (position, (path, dir)) in tool.resources.iter().enumerate() {
                tx.execute(
                    "INSERT INTO toolchain_resource (kind, position, path, dir_volume, dir_object)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![kind, position as i64, path, dir.volume, dir.object as i64],
                )?;
            }
        }
        tx.commit()
    }

    /// 已登记的工具与登记时间，按种类（Node、npm、pnpm）。
    pub fn toolchain(&self) -> rusqlite::Result<Vec<(Inspected, i64)>> {
        let mut tools = self
            .conn
            .prepare(
                "SELECT kind, command_path, real_path, source, file_volume, file_object, file_size,
                     file_modified_ns, registered_at
                 FROM toolchain_tool",
            )?
            .query_map([], tool_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        tools.sort_by_key(|(tool, _)| tool.kind);
        for (tool, _) in &mut tools {
            tool.resources = self.toolchain_resources(&name(tool.kind))?;
        }
        Ok(tools)
    }

    fn toolchain_resources(
        &self,
        kind: &str,
    ) -> rusqlite::Result<Vec<(String, DirectoryIdentity)>> {
        self.conn
            .prepare(
                "SELECT path, dir_volume, dir_object FROM toolchain_resource
                 WHERE kind = ?1 ORDER BY position",
            )?
            .query_map([kind], |row| Ok((row.get(0)?, object(row, 1)?)))?
            .collect()
    }
}

/// 从第 `first` 列起的卷 UUID 与对象编号（按位存进有符号整数，读回时原样还原）。
fn object(row: &rusqlite::Row<'_>, first: usize) -> rusqlite::Result<DirectoryIdentity> {
    let object: i64 = row.get(first + 1)?;
    Ok(DirectoryIdentity {
        volume: row.get(first)?,
        object: object as u64,
    })
}

/// 从第 `first` 列起的实际文件身份：卷、对象编号、大小与修改时间。
fn file_identity(row: &rusqlite::Row<'_>, first: usize) -> rusqlite::Result<FileIdentity> {
    let size: i64 = row.get(first + 2)?;
    Ok(FileIdentity {
        object: object(row, first)?,
        size: size as u64,
        modified_ns: row.get(first + 3)?,
    })
}

fn tool_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<(Inspected, i64)> {
    let tool = Inspected {
        kind: parse(0, row.get(0)?)?,
        command: row.get(1)?,
        real_path: row.get(2)?,
        source: parse(3, row.get(3)?)?,
        file: file_identity(row, 4)?,
        resources: vec![],
    };
    Ok((tool, row.get(8)?))
}
