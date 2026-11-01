//! 核心库（票 19、ADR 0001）：只由宿主进程打开，WAL＋synchronous=FULL。本票只建 Project／Workspace。

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use durio_protocol::app::Workspace;

use crate::data_area::AppDataArea;

use rusqlite::{Connection, OptionalExtension, params};

/// 按顺序执行的 schema 迁移；`PRAGMA user_version` 记录已执行到第几条。
const MIGRATIONS: &[&str] = &["
    CREATE TABLE project (
        id TEXT PRIMARY KEY,
        created_at INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE workspace (
        id TEXT PRIMARY KEY,
        project_id TEXT NOT NULL REFERENCES project(id),
        root_path TEXT NOT NULL UNIQUE,
        registered_at INTEGER NOT NULL
    ) STRICT;
"];

/// 已校验的 Workspace 根目录：存在的目录，规范化后的 UTF-8 绝对路径。
struct WorkspaceRoot(String);

impl WorkspaceRoot {
    fn parse(input: &str) -> Result<Self, String> {
        let path = Path::new(input);
        if !path.is_absolute() {
            return Err(format!("需要绝对路径：{input:?}"));
        }
        let canonical: PathBuf = path
            .canonicalize()
            .map_err(|e| format!("目录不存在或无法访问：{input}（{e}）"))?;
        if !canonical.is_dir() {
            return Err(format!("不是目录：{}", canonical.display()));
        }
        canonical
            .into_os_string()
            .into_string()
            .map(Self)
            .map_err(|p| format!("路径不是有效的 UTF-8：{}", p.display()))
    }
}

pub struct CoreStore {
    conn: Connection,
    /// 核心库连接存在期间，本进程一直持有应用数据区独占权（票 19 Q1）。
    _area: Arc<AppDataArea>,
}

impl CoreStore {
    pub fn open(area: Arc<AppDataArea>) -> Result<Self, String> {
        let path = area.core_db();
        let fail = |e: rusqlite::Error| format!("无法打开核心库 {}：{e}", path.display());
        let mut conn = Connection::open(&path).map_err(fail)?;
        conn.pragma_update(None, "journal_mode", "WAL")
            .map_err(fail)?;
        conn.pragma_update(None, "synchronous", "FULL")
            .map_err(fail)?;
        conn.pragma_update(None, "foreign_keys", true)
            .map_err(fail)?;
        let version: usize = conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .map_err(fail)?;
        if version > MIGRATIONS.len() {
            // 旧构建遇到新 schema：拒绝打开，不尝试降级（票 19 Q11）。
            return Err(format!(
                "核心库 schema 版本 {version} 高于本构建支持的 {}，拒绝打开",
                MIGRATIONS.len()
            ));
        }
        migrate(&mut conn, version).map_err(fail)?;
        Ok(Self { conn, _area: area })
    }

    /// 登记用户给出的目录为 Workspace，并为它建立 Project。同一目录（规范化后）再次登记返回原记录。
    pub fn register_workspace(&mut self, input: &str) -> Result<Workspace, String> {
        let root = WorkspaceRoot::parse(input)?;
        self.find_or_insert(&root)
            .map_err(|e| format!("登记 Workspace 失败：{e}"))
    }

    fn find_or_insert(&mut self, root: &WorkspaceRoot) -> rusqlite::Result<Workspace> {
        let tx = self.conn.transaction()?;
        if let Some(existing) = tx
            .query_row(
                "SELECT id, project_id, root_path, registered_at FROM workspace WHERE root_path = ?1",
                [&root.0],
                workspace_row,
            )
            .optional()?
        {
            return Ok(existing);
        }
        let now = now_millis();
        let workspace = Workspace {
            id: uuid::Uuid::now_v7().to_string(),
            project_id: uuid::Uuid::now_v7().to_string(),
            root_path: root.0.clone(),
            registered_at: now,
        };
        tx.execute(
            "INSERT INTO project (id, created_at) VALUES (?1, ?2)",
            params![workspace.project_id, now],
        )?;
        tx.execute(
            "INSERT INTO workspace (id, project_id, root_path, registered_at) VALUES (?1, ?2, ?3, ?4)",
            params![workspace.id, workspace.project_id, workspace.root_path, now],
        )?;
        tx.commit()?;
        Ok(workspace)
    }

    /// 全部已登记 Workspace，最近登记的在前。
    pub fn workspaces(&self) -> rusqlite::Result<Vec<Workspace>> {
        self.conn
            .prepare("SELECT id, project_id, root_path, registered_at FROM workspace ORDER BY rowid DESC")?
            .query_map([], workspace_row)?
            .collect()
    }
}

fn migrate(conn: &mut Connection, version: usize) -> rusqlite::Result<()> {
    for (index, sql) in MIGRATIONS.iter().enumerate().skip(version) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", index + 1)?;
        tx.commit()?;
    }
    Ok(())
}

fn workspace_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Workspace> {
    Ok(Workspace {
        id: row.get(0)?,
        project_id: row.get(1)?,
        root_path: row.get(2)?,
        registered_at: row.get(3)?,
    })
}

fn now_millis() -> i64 {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 取得数据区独占权并打开核心库。每个测试只取一次独占权；跨进程重启见 data_area 测试。
    fn open(dir: &Path) -> CoreStore {
        CoreStore::open(Arc::new(AppDataArea::acquire(dir).unwrap())).unwrap()
    }

    fn path(p: &Path) -> &str {
        p.to_str().unwrap()
    }

    #[test]
    fn registered_workspace_reads_back_after_reopening_the_core_store() {
        let data = tempfile::tempdir().unwrap();
        let project_dir = tempfile::tempdir().unwrap();

        let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());

        let registered = CoreStore::open(area.clone())
            .unwrap()
            .register_workspace(path(project_dir.path()))
            .unwrap(); // 第一个连接在此关闭
        let reopened = CoreStore::open(area).unwrap().workspaces().unwrap();

        assert_eq!(reopened, vec![registered.clone()]);
        assert_eq!(
            Path::new(&registered.root_path),
            project_dir.path().canonicalize().unwrap()
        );
        assert_ne!(registered.id, registered.project_id);
    }

    #[test]
    fn registering_the_same_directory_again_returns_the_original_workspace() {
        let data = tempfile::tempdir().unwrap();
        let project_dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(project_dir.path().join("sub")).unwrap();
        let mut store = open(data.path());

        let first = store.register_workspace(path(project_dir.path())).unwrap();
        let again = store
            .register_workspace(path(&project_dir.path().join("sub/..")))
            .unwrap();

        assert_eq!(again, first);
        assert_eq!(store.workspaces().unwrap(), vec![first]);
    }

    #[test]
    fn different_directories_get_their_own_project() {
        let data = tempfile::tempdir().unwrap();
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let mut store = open(data.path());

        let first = store.register_workspace(path(a.path())).unwrap();
        let second = store.register_workspace(path(b.path())).unwrap();

        assert_ne!(first.project_id, second.project_id);
        let listed: Vec<String> = store
            .workspaces()
            .unwrap()
            .into_iter()
            .map(|w| w.id)
            .collect();
        assert_eq!(listed, vec![second.id, first.id]);
    }

    #[test]
    fn core_store_uses_wal_with_full_sync() {
        let data = tempfile::tempdir().unwrap();
        let store = open(data.path());

        let mode: String = store
            .conn
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap();
        let sync: i64 = store
            .conn
            .query_row("PRAGMA synchronous", [], |r| r.get(0))
            .unwrap();
        assert_eq!((mode.as_str(), sync), ("wal", 2));
    }

    #[test]
    fn a_workspace_cannot_reference_a_missing_project() {
        let data = tempfile::tempdir().unwrap();
        let store = open(data.path());

        let orphan = store.conn.execute(
            "INSERT INTO workspace (id, project_id, root_path, registered_at) VALUES ('w', 'missing', '/x', 0)",
            [],
        );

        assert!(orphan.is_err());
    }

    #[test]
    fn only_an_existing_absolute_directory_can_be_registered() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("file.txt");
        std::fs::write(&file, "x").unwrap();
        let mut store = open(dir.path());

        for bad in [
            "relative/path",
            "",
            path(&dir.path().join("missing")),
            path(&file),
        ] {
            assert!(
                store.register_workspace(bad).is_err(),
                "{bad:?} should be rejected"
            );
        }
        assert_eq!(store.workspaces().unwrap(), vec![]);
    }
}
