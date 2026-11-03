//! 模型服务设置修订（票 69）：每次保存追加一行，读取取最新一行。

use durio_protocol::app::{ModelSettings, SavedModelSettings};

use rusqlite::{OptionalExtension, params};

use super::CoreStore;
use crate::shared::now_millis;

impl CoreStore {
    /// 追加一个设置修订并返回它。
    pub fn save_model_settings(
        &mut self,
        settings: &ModelSettings,
    ) -> rusqlite::Result<SavedModelSettings> {
        let saved_at = now_millis();
        self.conn.execute(
            "INSERT INTO model_settings (label, base_url, model_id, credential_name, saved_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                settings.label,
                settings.base_url,
                settings.model_id,
                settings.credential_name,
                saved_at
            ],
        )?;
        Ok(SavedModelSettings {
            revision: self.conn.last_insert_rowid(),
            saved_at,
            settings: settings.clone(),
        })
    }

    /// 最新的设置修订；从未保存为 `None`。
    pub fn model_settings(&self) -> rusqlite::Result<Option<SavedModelSettings>> {
        self.conn
            .query_row(
                "SELECT revision, saved_at, label, base_url, model_id, credential_name
                 FROM model_settings ORDER BY revision DESC LIMIT 1",
                [],
                |r| {
                    Ok(SavedModelSettings {
                        revision: r.get(0)?,
                        saved_at: r.get(1)?,
                        settings: ModelSettings {
                            label: r.get(2)?,
                            base_url: r.get(3)?,
                            model_id: r.get(4)?,
                            credential_name: r.get(5)?,
                        },
                    })
                },
            )
            .optional()
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;

    use durio_protocol::app::ProviderBinding;
    use rusqlite::Connection;

    use super::*;
    use crate::data_area::AppDataArea;
    use crate::store::{MIGRATIONS, NewRun};

    fn open(dir: &Path) -> CoreStore {
        CoreStore::open(Arc::new(AppDataArea::reacquire(dir).unwrap()))
            .unwrap()
            .0
    }

    fn settings(label: &str, credential_name: &str) -> ModelSettings {
        ModelSettings {
            label: label.into(),
            base_url: "https://api.example.test/v1".into(),
            model_id: "model-a".into(),
            credential_name: credential_name.into(),
        }
    }

    fn binding(credential_source: Option<&str>) -> ProviderBinding {
        ProviderBinding {
            agent_provider: "pi-sdk".into(),
            sdk_package: "@earendil-works/pi-coding-agent".into(),
            sdk_version: "1.4.0".into(),
            adapter_version: "0.1.0".into(),
            model_service: "first".into(),
            model_id: "model-a".into(),
            protocol: "openai-responses".into(),
            upstream_base_url: "https://api.example.test/v1".into(),
            relay_endpoint: "http://127.0.0.1:2/runs/r/v1".into(),
            credential_source: credential_source.map(str::to_owned),
        }
    }

    #[test]
    fn a_store_that_never_saved_settings_has_none() {
        let data = tempfile::tempdir().unwrap();
        assert_eq!(open(data.path()).model_settings().unwrap(), None);
    }

    #[test]
    fn each_save_adds_a_revision_and_the_latest_reads_back_after_reopening() {
        let data = tempfile::tempdir().unwrap();
        let (first, second) = {
            let mut store = open(data.path());
            let first = store
                .save_model_settings(&settings("first", "key-a"))
                .unwrap();
            let second = store
                .save_model_settings(&settings("second", "key-b"))
                .unwrap();
            (first, second)
        };

        let reopened = open(data.path());

        assert!(second.revision > first.revision, "{first:?} {second:?}");
        assert_eq!(first.settings, settings("first", "key-a"));
        assert_eq!(reopened.model_settings().unwrap(), Some(second));
        let kept: (String, String) = reopened
            .conn
            .query_row(
                "SELECT label, credential_name FROM model_settings WHERE revision = ?1",
                [first.revision],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(
            kept,
            ("first".into(), "key-a".into()),
            "an earlier revision is kept as saved"
        );
    }

    #[test]
    fn a_run_keeps_the_credential_source_it_was_accepted_with_when_the_settings_change() {
        let data = tempfile::tempdir().unwrap();
        let project = tempfile::tempdir().unwrap();
        let mut store = open(data.path());
        let workspace = store
            .register_workspace(project.path().to_str().unwrap())
            .unwrap();
        store
            .save_model_settings(&settings("first", "key-a"))
            .unwrap();
        let accepted = binding(Some("登录钥匙串 key-a（设置修订 1）"));
        store
            .accept_run(NewRun {
                run_id: "r",
                workspace_id: &workspace.id,
                input: "hi",
                binding: &accepted,
            })
            .unwrap();

        store
            .save_model_settings(&settings("second", "key-b"))
            .unwrap();

        assert_eq!(store.run_detail("r").unwrap().unwrap().binding, accepted);
    }

    /// 票 69 之前的 Run 没有凭证来源：升级后保持缺失，不按现在的设置补造；也没有设置修订。
    #[test]
    fn upgrading_a_store_from_before_model_settings_keeps_its_runs_without_a_credential_source() {
        let data = tempfile::tempdir().unwrap();
        let before = MIGRATIONS
            .iter()
            .position(|sql| sql.contains("-- 票 69"))
            .unwrap();
        {
            let conn = Connection::open(data.path().join("core.db")).unwrap();
            for sql in &MIGRATIONS[..before] {
                conn.execute_batch(sql).unwrap();
            }
            conn.pragma_update(None, "user_version", before).unwrap();
            conn.execute_batch(
                "INSERT INTO project VALUES ('p', 1);
                 INSERT INTO workspace (id, project_id, root_path, registered_at) VALUES ('w', 'p', '/ws', 1);
                 INSERT INTO session VALUES ('s', 'p', 1);
                 INSERT INTO task VALUES ('t', 'p', 'w', 's', 1);
                 INSERT INTO turn VALUES ('u', 's', 'hi', 1);
                 INSERT INTO agent_instance VALUES ('a', 't', 'pi-sdk', 1);
                 INSERT INTO run (id, task_id, turn_id, agent_instance_id, project_id, workspace_id, workspace_root,
                   agent_provider, sdk_package, sdk_version, adapter_version, model_service, model_id, protocol,
                   upstream_base_url, relay_endpoint, status, output, accepted_at, ended_at)
                   VALUES ('r', 't', 'u', 'a', 'p', 'w', '/ws', 'pi-sdk', 'pkg', '1.4.0', '0.1.0', 'svc', 'm',
                   'openai-responses', 'http://x/v1', 'http://y/runs/r/v1', 'completed', 'reply', 1, 2);",
            )
            .unwrap();
        }

        let store = open(data.path());

        let binding = store.run_detail("r").unwrap().unwrap().binding;
        assert_eq!(
            (binding.model_service.as_str(), binding.credential_source),
            ("svc", None)
        );
        assert_eq!(store.model_settings().unwrap(), None);
    }
}
