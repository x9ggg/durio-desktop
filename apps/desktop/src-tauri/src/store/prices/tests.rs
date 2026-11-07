//! 票 75：升级只采用持久的精确修订证据；同名、重命名和未知来源都不猜配。

use std::sync::{Arc, Mutex};

use durio_protocol::app::{
    ModelServiceChange, ModelSettings, ModelSource, NewExchangeRate, NewPriceRule,
};

use super::*;
use crate::data_area::AppDataArea;
use crate::prices::Prices;
use crate::store::MIGRATIONS;
use crate::store::runs::tests::{accept, fx};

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
        legacy.price_book_revision, None,
        "migration cannot recover an old save order"
    );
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
    assert!(
        store.conn.execute(
            "INSERT INTO price_rule (service_id, model_service, model_id, protocol, version, currency,
                input_per_mtok, cached_input_per_mtok, output_per_mtok, effective_at, note, saved_at)
             SELECT service_id, model_service, model_id, protocol, version, currency,
                input_per_mtok, cached_input_per_mtok, output_per_mtok, effective_at, note, saved_at
             FROM price_rule WHERE service_id = ?1 AND version = 1",
            [a.service_id],
        ).is_err(),
        "the database rejects duplicate versions of the same stable scope"
    );
}

#[test]
fn an_attempt_keeps_the_price_book_committed_at_its_final_send() {
    let mut fx = fx();
    accept(&mut fx, "run-1");
    let service = fx.store.save_model_settings(&settings("same")).unwrap();
    let request = fx.blobs.put(b"{}", "application/json").unwrap();
    let area = fx.store._area.clone();
    let store = Arc::new(Mutex::new(fx.store));
    let prices = Prices::new(store.clone());
    let rule = NewPriceRule {
        service_id: service.service_id,
        model_id: "m1".into(),
        protocol: "openai-responses".into(),
        currency: "USD".into(),
        input_per_mtok: "2".into(),
        cached_input_per_mtok: "0.5".into(),
        output_per_mtok: "8".into(),
        effective_at: None,
        note: String::new(),
    };
    let rate = NewExchangeRate {
        from_currency: "USD".into(),
        to_currency: "CNY".into(),
        rate: "7".into(),
        effective_at: None,
        note: "synthetic".into(),
    };
    let begin = || {
        store
            .lock()
            .unwrap()
            .begin_attempt("run-1", "POST", "/responses", &request, &[])
            .unwrap()
            .attempt_id
    };
    let send = |id: &str| store.lock().unwrap().mark_attempt_sent(id, "synthetic");
    let sql = |statements: &str| store.lock().unwrap().inject_failure_for_test(statements);

    prices.save_rule(&rule).unwrap();
    prices.save_rate(&rate).unwrap();
    let before = prices.book().unwrap();
    let early = begin();
    send(&early).unwrap();

    sql(
        "CREATE TEMP TRIGGER fail_rate BEFORE INSERT ON exchange_rate
           BEGIN SELECT RAISE(ABORT, 'rate insert failed'); END;
         CREATE TEMP TRIGGER fail_send BEFORE UPDATE OF sent_at ON attempt
           BEGIN SELECT RAISE(ABORT, 'send update failed'); END;",
    );
    assert!(
        prices
            .save_rate(&rate)
            .unwrap_err()
            .contains("rate insert failed")
    );
    assert_eq!(prices.book().unwrap(), before);
    assert!(
        send(&begin())
            .unwrap_err()
            .to_string()
            .contains("send update failed")
    );
    sql("DROP TRIGGER fail_rate; DROP TRIGGER fail_send;");
    send(&begin()).unwrap();

    let later = begin();
    prices.save_rule(&rule).unwrap();
    prices.save_rate(&rate).unwrap();
    send(&later).unwrap();
    assert!(
        send(&early).is_err(),
        "sending the same Attempt again must not replace its basis"
    );

    drop(prices);
    drop(store);
    let (reopened, _) = CoreStore::open(area).unwrap();
    let book = reopened.price_book().unwrap();
    assert_eq!(
        [&book.rules[0], &book.rules[1]].map(|r| r.price_book_revision),
        [Some(1), Some(3)]
    );
    assert_eq!(
        [&book.rates[0], &book.rates[1]].map(|r| r.price_book_revision),
        [Some(2), Some(4)]
    );
    let run = reopened.run_detail("run-1").unwrap().unwrap();
    let sends: Vec<_> = run.model_requests.iter().map(|r| &r.attempts[0]).collect();
    assert_eq!(
        sends
            .iter()
            .map(|a| a.price_book_revision)
            .collect::<Vec<_>>(),
        [Some(2), None, Some(2), Some(4)],
        "failure contributes no revision and registration does not freeze the basis before sending"
    );
    assert_eq!(
        (sends[1].sent_at, &sends[1].credential_version),
        (None, &None)
    );
}
