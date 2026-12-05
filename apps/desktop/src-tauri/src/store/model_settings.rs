//! 模型服务设置修订（票 69）：每次保存追加一行，读取取最新一行。服务身份与使用状态（票 70）：停用、启用、撤权与
//! 删除逐次追加，最新一次即状态；删除之后再保存建立另一个服务。

use durio_protocol::app::{
    ModelServiceChange, ModelServiceState, ModelSettings, SavedModelSettings,
};

use rusqlite::{OptionalExtension, params};

use super::CoreStore;
use crate::shared::now_millis;

impl CoreStore {
    /// 追加一个设置修订并返回它。修订归入当前服务；还没有服务或当前服务已删除时，先建立一个新的服务。
    pub fn save_model_settings(
        &mut self,
        settings: &ModelSettings,
    ) -> rusqlite::Result<SavedModelSettings> {
        let tx = self.conn.transaction()?;
        let saved_at = now_millis();
        let service_id = match current_service(&tx)? {
            Some((id, state))
                if effective_service_state(state, self.quarantine.model_service_state(id))
                    != ModelServiceState::Deleted =>
            {
                id
            }
            _ => {
                tx.execute(
                    "INSERT INTO model_service (created_at) VALUES (?1)",
                    [saved_at],
                )?;
                tx.last_insert_rowid()
            }
        };
        tx.execute(
            "INSERT INTO model_settings (label, base_url, model_id, credential_name, saved_at, service_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                settings.label,
                settings.base_url,
                settings.model_id,
                settings.credential_name,
                saved_at,
                service_id
            ],
        )?;
        let revision = tx.last_insert_rowid();
        let state = service_state(&tx, service_id)?;
        tx.commit()?;
        Ok(SavedModelSettings {
            revision,
            saved_at,
            settings: settings.clone(),
            service_id,
            state,
        })
    }

    /// 最新的设置修订及其服务此刻的使用状态（叠加本地不可绕过撤权隔离态）；从未保存为 `None`。
    pub fn model_settings(&self) -> rusqlite::Result<Option<SavedModelSettings>> {
        let Some(mut saved) = latest(&self.conn)? else {
            return Ok(None);
        };
        saved.state = effective_service_state(
            saved.state,
            self.quarantine.model_service_state(saved.service_id),
        );
        Ok(Some(saved))
    }

    /// 旧格式命名凭证没有用途字段，只沿该引用最近保存的地址使用。包含已删除服务的设置历史。
    pub(crate) fn named_credential_address(&self, name: &str) -> rusqlite::Result<Option<String>> {
        self.conn
            .query_row(
                "SELECT base_url FROM model_settings WHERE credential_name = ?1
                 ORDER BY revision DESC LIMIT 1",
                [name],
                |row| row.get(0),
            )
            .optional()
    }

    /// 对当前服务（最新修订所属的服务）记下一次使用状态变更，返回变更后的最新修订。与此刻状态相同的变更不再记一次。
    /// 生产路径须经 [`Self::change_model_service_with`] 落盘撤权／删除账本。
    #[cfg(test)]
    pub fn change_model_service(
        &mut self,
        change: ModelServiceChange,
    ) -> rusqlite::Result<Result<SavedModelSettings, ServiceUnchanged>> {
        let tx = self.conn.transaction()?;
        let outcome = change_model_service_in_tx(&tx, change, None)?;
        tx.commit()?;
        Ok(outcome.map(|(saved, _)| saved))
    }

    /// 对当前服务记下一次使用状态变更并在提交前落盘账本（票 151、票 171）：仅当本次实际写入状态变更时调用
    /// `before_commit(service_id, change, changed_at)`；若其失败则事务回滚、不生效。
    /// 若该服务处于本地撤权隔离（`Revoked`），重启用须先执行真实耐久写入（且 `changed_at` 严格晚于隔离时间），
    /// 绝不借只读空事务绕过满盘与撤权隔离。
    pub fn change_model_service_with(
        &mut self,
        change: ModelServiceChange,
        before_commit: impl FnOnce(i64, ModelServiceChange, i64) -> Result<(), String>,
    ) -> Result<Result<SavedModelSettings, ServiceUnchanged>, String> {
        let quarantined_entry = self
            .model_settings()
            .map_err(|e| e.to_string())?
            .and_then(|s| {
                self.quarantine
                    .model_service_entry(s.service_id)
                    .map(|(state, at)| (s.service_id, state, at))
            });
        if matches!(quarantined_entry, Some((_, ModelServiceState::Deleted, _))) {
            return Ok(Err(ServiceUnchanged::Deleted));
        }
        let tx = self.conn.transaction().map_err(|e| e.to_string())?;
        let outcome = change_model_service_in_tx(&tx, change, quarantined_entry)
            .map_err(|e| e.to_string())?;
        let Ok((saved, recorded_at)) = outcome else {
            return Ok(Err(outcome.unwrap_err()));
        };
        if let Some(at) = recorded_at {
            before_commit(saved.service_id, change, at)?;
        }
        tx.commit().map_err(|e| e.to_string())?;
        Ok(Ok(saved))
    }

    /// 账本重放模型服务撤权／删除（票 151）：
    /// - `Delete`（不可逆终态）：目标服务存在且当前非 `Deleted` 时写入 `'delete'`；
    /// - `Revoke`（可后续重新启用）：目标服务存在、当前非 `Revoked`/`Deleted`，且 `model_service_change`
    ///   中不存在 `changed_at >= at` 记录时写入 `'revoke'`，避免误撤「撤权 → 重启用 → 新备份」中的有效服务。
    ///
    /// 返回本次是否实际生效（重复重放返回 `false`）。
    pub fn replay_model_service_revocation(
        &mut self,
        service_id: i64,
        action: crate::ledger::ModelServiceLedgerAction,
        at: i64,
    ) -> rusqlite::Result<bool> {
        let tx = self.conn.transaction()?;
        let exists: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM model_service WHERE id = ?1)",
            [service_id],
            |r| r.get(0),
        )?;
        if !exists {
            return Ok(false);
        }
        let state = service_state(&tx, service_id)?;
        let applied = match action {
            crate::ledger::ModelServiceLedgerAction::Delete => {
                if state == ModelServiceState::Deleted {
                    false
                } else {
                    tx.execute(
                        "INSERT INTO model_service_change (service_id, action, changed_at)
                         VALUES (?1, 'delete', ?2)",
                        params![service_id, at],
                    )?;
                    true
                }
            }
            crate::ledger::ModelServiceLedgerAction::Revoke => {
                if matches!(
                    state,
                    ModelServiceState::Revoked | ModelServiceState::Deleted
                ) {
                    false
                } else {
                    let superseded: bool = tx.query_row(
                        "SELECT EXISTS (
                             SELECT 1 FROM model_service_change
                             WHERE service_id = ?1 AND changed_at >= ?2
                         )",
                        params![service_id, at],
                        |r| r.get(0),
                    )?;
                    if superseded {
                        false
                    } else {
                        tx.execute(
                            "INSERT INTO model_service_change (service_id, action, changed_at)
                             VALUES (?1, 'revoke', ?2)",
                            params![service_id, at],
                        )?;
                        true
                    }
                }
            }
        };
        tx.commit()?;
        Ok(applied)
    }

    /// 服务此刻的使用状态（叠加本地不可绕过撤权隔离态）。
    pub fn model_service_state(&self, service_id: i64) -> rusqlite::Result<ModelServiceState> {
        let state = service_state(&self.conn, service_id)?;
        Ok(effective_service_state(
            state,
            self.quarantine.model_service_state(service_id),
        ))
    }
}

fn effective_service_state(
    db: ModelServiceState,
    quarantined: Option<ModelServiceState>,
) -> ModelServiceState {
    match (db, quarantined) {
        (ModelServiceState::Deleted, _) | (_, Some(ModelServiceState::Deleted)) => {
            ModelServiceState::Deleted
        }
        (_, Some(ModelServiceState::Revoked)) => ModelServiceState::Revoked,
        _ => db,
    }
}

/// 在事务内为当前服务写入状态变更；按同一服务的 `max(changed_at)` 单调递增时间戳，
/// 避免同毫秒内的「撤权 → 重启用」或「重启用 → 备份 → 撤权」在重放时产生时刻相等歧义。
/// 若当前服务存在本地撤权隔离态（`quarantined`），以叠加后的有效状态判定是否需真实写库，
/// 确保在满盘撤权未落库时，重启用不会退化为只读空事务而绕过隔离。
fn change_model_service_in_tx(
    tx: &rusqlite::Transaction<'_>,
    change: ModelServiceChange,
    quarantined: Option<(i64, ModelServiceState, i64)>,
) -> rusqlite::Result<Result<(SavedModelSettings, Option<i64>), ServiceUnchanged>> {
    let Some((service_id, db_state)) = current_service(tx)? else {
        return Ok(Err(ServiceUnchanged::NotConfigured));
    };
    let (q_state, q_at) = match quarantined {
        Some((qid, st, at)) if qid == service_id => (Some(st), Some(at)),
        _ => (None, None),
    };
    let effective = effective_service_state(db_state, q_state);
    if effective == ModelServiceState::Deleted {
        return Ok(Err(ServiceUnchanged::Deleted));
    }
    let (action, next) = recorded_as(change);
    let recorded_at = if next != effective || next != db_state {
        let now = now_millis();
        let prev_max: Option<i64> = tx.query_row(
            "SELECT max(changed_at) FROM model_service_change WHERE service_id = ?1",
            [service_id],
            |r| r.get(0),
        )?;
        let floor = match (prev_max, q_at) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        let at = match floor {
            Some(prev) if prev >= now => prev.saturating_add(1),
            _ => now,
        };
        tx.execute(
            "INSERT INTO model_service_change (service_id, action, changed_at) VALUES (?1, ?2, ?3)",
            params![service_id, action, at],
        )?;
        Some(at)
    } else {
        None
    };
    let saved = latest(tx)?.expect("刚核对过有修订");
    Ok(Ok((saved, recorded_at)))
}

/// 一次变更记下的动作与它带来的状态。
fn recorded_as(change: ModelServiceChange) -> (&'static str, ModelServiceState) {
    match change {
        ModelServiceChange::Disable => ("disable", ModelServiceState::Disabled),
        ModelServiceChange::Enable => ("enable", ModelServiceState::Enabled),
        ModelServiceChange::Revoke => ("revoke", ModelServiceState::Revoked),
        ModelServiceChange::Delete => ("delete", ModelServiceState::Deleted),
    }
}

/// 修订行：（修订、保存时刻、服务）与设置。
type RevisionRow = ((i64, i64, i64), ModelSettings);

fn revision_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<RevisionRow> {
    Ok((
        (r.get(0)?, r.get(1)?, r.get(6)?),
        ModelSettings {
            label: r.get(2)?,
            base_url: r.get(3)?,
            model_id: r.get(4)?,
            credential_name: r.get(5)?,
        },
    ))
}

/// 最新修订及其服务的使用状态。
/// 最新一条设置修订及其所属服务此刻的状态；没有任何修订时为 None。
pub(crate) fn latest(conn: &rusqlite::Connection) -> rusqlite::Result<Option<SavedModelSettings>> {
    let found = conn
        .query_row(
            "SELECT revision, saved_at, label, base_url, model_id, credential_name, service_id
             FROM model_settings ORDER BY revision DESC LIMIT 1",
            [],
            revision_row,
        )
        .optional()?;
    found
        .map(|((revision, saved_at, service_id), settings)| {
            Ok(SavedModelSettings {
                revision,
                saved_at,
                settings,
                service_id,
                state: service_state(conn, service_id)?,
            })
        })
        .transpose()
}

/// 当前服务：最新修订所属的服务及其使用状态；从未保存为 `None`。
fn current_service(
    conn: &rusqlite::Connection,
) -> rusqlite::Result<Option<(i64, ModelServiceState)>> {
    Ok(latest(conn)?.map(|saved| (saved.service_id, saved.state)))
}

/// 服务最近一次变更决定的使用状态；从未变更为启用。
pub(crate) fn service_state(
    conn: &rusqlite::Connection,
    service_id: i64,
) -> rusqlite::Result<ModelServiceState> {
    let action: Option<String> = conn
        .query_row(
            "SELECT action FROM model_service_change WHERE service_id = ?1 ORDER BY seq DESC LIMIT 1",
            [service_id],
            |r| r.get(0),
        )
        .optional()?;
    Ok(match action.as_deref() {
        Some("disable") => ModelServiceState::Disabled,
        Some("revoke") => ModelServiceState::Revoked,
        Some("delete") => ModelServiceState::Deleted,
        _ => ModelServiceState::Enabled,
    })
}

/// 使用状态没有变更的原因（票 70）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceUnchanged {
    /// 从未保存过设置：没有可变更的服务。
    NotConfigured,
    /// 服务已删除：不能再启用、停用或撤权；之后保存的是另一个服务。
    Deleted,
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;

    use durio_protocol::app::{
        ModelParameters, ModelServiceChange, ModelServiceState, ModelSource, ParameterSource,
        ProviderBinding,
    };
    use durio_protocol::control::ModelLimits;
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
            service_id: None,
            model_service: "first".into(),
            model_id: "model-a".into(),
            protocol: "openai-responses".into(),
            upstream_base_url: "https://api.example.test/v1".into(),
            relay_endpoint: "http://127.0.0.1:2/runs/r/v1".into(),
            credential_source: credential_source.map(str::to_owned),
            model_source: None,
            parameters: None,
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

    /// 票 70：停用、启用、撤权与删除逐次记下，最新一次即服务的使用状态；重开核心库后不变。重复同一状态不再记一次。
    #[test]
    fn service_changes_are_kept_in_order_and_the_latest_is_the_state() {
        let data = tempfile::tempdir().unwrap();
        let saved = {
            let mut store = open(data.path());
            let saved = store
                .save_model_settings(&settings("first", "key-a"))
                .unwrap();
            assert_eq!(saved.state, ModelServiceState::Enabled);
            for (change, state) in [
                (ModelServiceChange::Disable, ModelServiceState::Disabled),
                (ModelServiceChange::Disable, ModelServiceState::Disabled),
                (ModelServiceChange::Enable, ModelServiceState::Enabled),
                (ModelServiceChange::Revoke, ModelServiceState::Revoked),
            ] {
                let changed = store.change_model_service(change).unwrap().unwrap();
                assert_eq!(
                    (changed.revision, changed.service_id, changed.state),
                    (saved.revision, saved.service_id, state),
                    "{change:?}"
                );
            }
            saved
        };
        let store = open(data.path());

        let now = store.model_settings().unwrap().unwrap();
        assert_eq!(now.state, ModelServiceState::Revoked);
        assert_eq!(
            store.model_service_state(saved.service_id).unwrap(),
            ModelServiceState::Revoked
        );
        let recorded: Vec<String> = store
            .conn
            .prepare("SELECT action FROM model_service_change ORDER BY seq")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(recorded, ["disable", "enable", "revoke"]);
    }

    /// 票 70：删除后服务不能再启用或停用；之后保存的是另一个服务，已删除的那个保持删除，修订都在。
    #[test]
    fn saving_after_a_delete_starts_another_service_and_the_deleted_one_stays_deleted() {
        let data = tempfile::tempdir().unwrap();
        let mut store = open(data.path());
        let first = store
            .save_model_settings(&settings("first", "key-a"))
            .unwrap();
        let deleted = store
            .change_model_service(ModelServiceChange::Delete)
            .unwrap()
            .unwrap();
        assert_eq!(deleted.state, ModelServiceState::Deleted);
        for change in [
            ModelServiceChange::Enable,
            ModelServiceChange::Disable,
            ModelServiceChange::Revoke,
            ModelServiceChange::Delete,
        ] {
            assert_eq!(
                store.change_model_service(change).unwrap(),
                Err(ServiceUnchanged::Deleted),
                "{change:?}"
            );
        }

        let second = store
            .save_model_settings(&settings("second", "key-a"))
            .unwrap();

        assert_ne!(second.service_id, first.service_id);
        assert_eq!(second.state, ModelServiceState::Enabled);
        assert_eq!(
            store.model_service_state(first.service_id).unwrap(),
            ModelServiceState::Deleted
        );
        let third = store
            .save_model_settings(&settings("third", "key-a"))
            .unwrap();
        assert_eq!(
            third.service_id, second.service_id,
            "same service until deleted"
        );
        let revisions: i64 = store
            .conn
            .query_row("SELECT count(*) FROM model_settings", [], |r| r.get(0))
            .unwrap();
        assert_eq!(revisions, 3);
    }

    /// 票 70：停用之后保存新修订不改变服务的使用状态。
    #[test]
    fn a_new_revision_of_a_disabled_service_stays_disabled() {
        let data = tempfile::tempdir().unwrap();
        let mut store = open(data.path());
        store
            .save_model_settings(&settings("first", "key-a"))
            .unwrap();
        store
            .change_model_service(ModelServiceChange::Disable)
            .unwrap()
            .unwrap();

        let saved = store
            .save_model_settings(&settings("second", "key-a"))
            .unwrap();

        assert_eq!(saved.state, ModelServiceState::Disabled);
    }

    #[test]
    fn there_is_no_service_to_change_before_anything_is_saved() {
        let data = tempfile::tempdir().unwrap();
        let mut store = open(data.path());

        assert_eq!(
            store
                .change_model_service(ModelServiceChange::Disable)
                .unwrap(),
            Err(ServiceUnchanged::NotConfigured)
        );
    }

    /// 票 70：Run 记下受理时选用的来源与交给 Provider 的参数（含来源），之后的修订不改写它。
    #[test]
    fn a_run_keeps_the_source_and_parameters_it_was_accepted_with() {
        let data = tempfile::tempdir().unwrap();
        let project = tempfile::tempdir().unwrap();
        let mut store = open(data.path());
        let workspace = store
            .register_workspace(project.path().to_str().unwrap())
            .unwrap();
        let saved = store
            .save_model_settings(&settings("first", "key-a"))
            .unwrap();
        let accepted = ProviderBinding {
            model_source: Some(ModelSource::Settings {
                revision: Some(saved.revision),
            }),
            parameters: Some(ModelParameters {
                limits: ModelLimits {
                    context_window: 128000,
                    max_output_tokens: 16384,
                    reasoning: false,
                },
                source: ParameterSource::AdapterDefault,
                rules_version: None,
            }),
            ..binding(Some("登录钥匙串 key-a（设置修订 1）"))
        };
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

    /// 票 70 之前的库：已保存的修订归入同一个启用中的服务；旧 Run 没有记下来源与参数，保持缺失。
    #[test]
    fn upgrading_a_store_from_before_service_states_puts_its_revisions_in_one_enabled_service() {
        let data = tempfile::tempdir().unwrap();
        let before = MIGRATIONS
            .iter()
            .position(|sql| sql.contains("-- 票 70"))
            .unwrap();
        {
            let conn = Connection::open(data.path().join("core.db")).unwrap();
            for sql in &MIGRATIONS[..before] {
                conn.execute_batch(sql).unwrap();
            }
            conn.pragma_update(None, "user_version", before).unwrap();
            conn.execute_batch(
                "INSERT INTO model_settings (label, base_url, model_id, credential_name, saved_at)
                   VALUES ('first', 'https://a.test/v1', 'm', 'key-a', 1),
                          ('second', 'https://b.test/v1', 'm', 'key-a', 2);
                 INSERT INTO project VALUES ('p', 1);
                 INSERT INTO workspace (id, project_id, root_path, registered_at) VALUES ('w', 'p', '/ws', 1);
                 INSERT INTO session VALUES ('s', 'p', 1);
                 INSERT INTO task VALUES ('t', 'p', 'w', 's', 1);
                 INSERT INTO turn (id, session_id, input, accepted_at) VALUES ('u', 's', 'hi', 1);
                 INSERT INTO agent_instance VALUES ('a', 't', 'pi-sdk', 1);
                 INSERT INTO run (id, task_id, turn_id, agent_instance_id, project_id, workspace_id, workspace_root,
                   agent_provider, sdk_package, sdk_version, adapter_version, model_service, model_id, protocol,
                   upstream_base_url, relay_endpoint, credential_source, status, output, accepted_at, ended_at)
                   VALUES ('r', 't', 'u', 'a', 'p', 'w', '/ws', 'pi-sdk', 'pkg', '1.4.0', '0.1.0', 'svc', 'm',
                   'openai-responses', 'http://x/v1', 'http://y/runs/r/v1', '登录钥匙串 key-a（设置修订 1）',
                   'completed', 'reply', 1, 2);",
            )
            .unwrap();
        }

        let mut store = open(data.path());

        let now = store.model_settings().unwrap().unwrap();
        assert_eq!((now.revision, now.state), (2, ModelServiceState::Enabled));
        let binding = store.run_detail("r").unwrap().unwrap().binding;
        assert_eq!((binding.model_source, binding.parameters), (None, None));
        store
            .change_model_service(ModelServiceChange::Delete)
            .unwrap()
            .unwrap();
        let services: i64 = store
            .conn
            .query_row(
                "SELECT count(DISTINCT service_id) FROM model_settings",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            services, 1,
            "both upgraded revisions belong to the one deleted service"
        );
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
