//! 票 75：升级只采用持久的精确修订证据；同名、重命名和未知来源都不猜配。

use std::sync::Arc;

use durio_protocol::app::{ModelServiceChange, ModelSettings, ModelSource};

use super::*;
use crate::data_area::AppDataArea;
use crate::store::MIGRATIONS;

fn settings(label: &str) -> ModelSettings {
    ModelSettings {
        label: label.into(),
        base_url: "https://example.invalid/v1".into(),
        model_id: "m1".into(),
        credential_name: "synthetic".into(),
    }
}

fn old_run(conn: &rusqlite::Connection, id: &str, source: Option<ModelSource>) {
    conn.execute(
        "INSERT INTO run (id, task_id, turn_id, agent_instance_id, project_id, workspace_id, workspace_root,
            agent_provider, sdk_package, sdk_version, adapter_version, model_service, model_id, protocol,
            upstream_base_url, relay_endpoint, status, output, accepted_at, ended_at, model_source)
         VALUES (?1, 't', 'u', 'a', 'p', 'w', '/ws', 'pi-sdk', 'pkg', '1.4.0', '0.1.0', 'same', 'm1',
            'openai-responses', 'https://example.invalid/v1', 'http://127.0.0.1:2', 'completed', 'reply', 1, 2, ?2)",
        params![id, source.map(|s| serde_json::to_string(&s).unwrap())],
    ).unwrap();
}

#[test]
fn upgrading_only_recovers_run_service_identity_from_exact_saved_revisions_and_keeps_name_rules_unbound()
 {
    let data = tempfile::tempdir().unwrap();
    let before = MIGRATIONS
        .iter()
        .position(|sql| sql.contains("-- 票 75：参考价格与 Run 绑定"))
        .unwrap();
    let (a, b);
    {
        let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
        let mut old = CoreStore::open_migrating(area, &MIGRATIONS[..before])
            .unwrap()
            .0;
        a = old.save_model_settings(&settings("same")).unwrap();
        old.save_model_settings(&settings("renamed")).unwrap();
        old.change_model_service(ModelServiceChange::Delete)
            .unwrap()
            .unwrap();
        b = old.save_model_settings(&settings("same")).unwrap();
        old.conn.execute_batch(
            "INSERT INTO project VALUES ('p', 1);
             INSERT INTO workspace (id, project_id, root_path, registered_at) VALUES ('w', 'p', '/ws', 1);
             INSERT INTO session VALUES ('s', 'p', 1);
             INSERT INTO task VALUES ('t', 'p', 'w', 's', 1);
             INSERT INTO turn (id, session_id, input, accepted_at) VALUES ('u', 's', 'hi', 1);
             INSERT INTO agent_instance VALUES ('a', 't', 'pi-sdk', 1);
             INSERT INTO price_rule (model_service, model_id, protocol, version, currency, input_per_mtok,
                 cached_input_per_mtok, output_per_mtok, effective_at, note, saved_at)
             VALUES ('same', 'm1', 'openai-responses', 7, 'USD', '01.00', '0', '8.000', 1, 'legacy original', 2);",
        ).unwrap();
        for (id, source) in [
            (
                "a",
                Some(ModelSource::Settings {
                    revision: Some(a.revision),
                }),
            ),
            (
                "b",
                Some(ModelSource::Settings {
                    revision: Some(b.revision),
                }),
            ),
            ("missing", None),
            ("env", Some(ModelSource::Environment)),
            (
                "no-revision",
                Some(ModelSource::Settings { revision: None }),
            ),
            (
                "not-found",
                Some(ModelSource::Settings {
                    revision: Some(999),
                }),
            ),
        ] {
            old_run(&old.conn, id, source);
        }
    }
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let mut store = CoreStore::open(area).unwrap().0;
    let identity = |id: &str| {
        serde_json::to_value(store.run_detail(id).unwrap().unwrap().binding).unwrap()["serviceId"]
            .clone()
    };
    assert_eq!(
        identity("a"),
        serde_json::json!(a.service_id),
        "the old name still belongs to service A"
    );
    assert_eq!(
        identity("b"),
        serde_json::json!(b.service_id),
        "its namesake is service B"
    );
    for id in ["missing", "env", "no-revision", "not-found"] {
        assert!(
            identity(id).is_null(),
            "{id} cannot be inferred from a name"
        );
    }
    let legacy = store.price_book().unwrap().rules.remove(0);
    assert_eq!(
        (
            legacy.service_id,
            legacy.version,
            legacy.effective_at,
            legacy.saved_at
        ),
        (None, 7, 1, 2)
    );
    assert_eq!(
        (
            &*legacy.model_service,
            &*legacy.input_per_mtok,
            &*legacy.output_per_mtok,
            &*legacy.note
        ),
        ("same", "01.00", "8.000", "legacy original")
    );
    let bound_a = PriceRule {
        service_id: Some(a.service_id),
        ..legacy.clone()
    };
    assert_eq!(
        store.append_price_rule(&bound_a).unwrap().version,
        1,
        "unbound legacy version 7 is not a bound version"
    );
    assert_eq!(
        store
            .append_price_rule(&PriceRule {
                model_service: "renamed".into(),
                ..bound_a
            })
            .unwrap()
            .version,
        2
    );
    assert_eq!(
        store
            .append_price_rule(&PriceRule {
                service_id: Some(b.service_id),
                ..legacy
            })
            .unwrap()
            .version,
        1
    );
    assert!(store.conn.execute("INSERT INTO price_rule SELECT NULL, service_id, model_service, model_id, protocol, version, currency, input_per_mtok, cached_input_per_mtok, output_per_mtok, effective_at, note, saved_at FROM price_rule WHERE service_id = ?1 AND version = 1", [a.service_id]).is_err(), "the database rejects duplicate versions of the same stable scope");
}
