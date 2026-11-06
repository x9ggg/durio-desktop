//! 价格规则与汇率的追加、版本与边界校验（临时数据区，合成数据）。

use std::sync::{Arc, Mutex};

use durio_protocol::app::{NewExchangeRate, NewPriceRule, PriceBook, PriceBookAnswer};

use super::Prices;
use crate::data_area::AppDataArea;
use crate::shared::now_millis;
use crate::store::CoreStore;

struct Fx {
    data: tempfile::TempDir,
    prices: Prices,
}

fn fx() -> Fx {
    let data = tempfile::tempdir().unwrap();
    let prices = open(&data);
    Fx { data, prices }
}

fn open(data: &tempfile::TempDir) -> Prices {
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let store = CoreStore::open(area).unwrap().0;
    Prices::new(Arc::new(Mutex::new(store)))
}

fn rule(model_id: &str, input: &str, effective_at: Option<i64>) -> NewPriceRule {
    NewPriceRule {
        model_service: "OpenDesign".into(),
        model_id: model_id.into(),
        protocol: "openai-responses".into(),
        currency: "USD".into(),
        input_per_mtok: input.into(),
        cached_input_per_mtok: "0.1".into(),
        output_per_mtok: "4".into(),
        effective_at,
        note: "  from the pricing page  ".into(),
    }
}

fn rate(rate: &str, effective_at: Option<i64>) -> NewExchangeRate {
    NewExchangeRate {
        from_currency: "USD".into(),
        to_currency: "CNY".into(),
        rate: rate.into(),
        effective_at,
        note: "bank notice".into(),
    }
}

fn saved(answer: PriceBookAnswer) -> PriceBook {
    match answer {
        PriceBookAnswer::Saved { book } => book,
        PriceBookAnswer::Refused { reason } => panic!("refused: {reason}"),
    }
}

fn refused(answer: PriceBookAnswer) -> String {
    match answer {
        PriceBookAnswer::Refused { reason } => reason,
        PriceBookAnswer::Saved { book } => panic!("saved: {book:?}"),
    }
}

#[test]
fn price_rules_are_appended_as_versions_of_their_scope_and_never_rewritten() {
    let f = fx();
    let before = now_millis();
    let first = saved(
        f.prices
            .save_rule(&rule("m1", "1.25", Some(1_000)))
            .unwrap(),
    );
    let v1 = first.rules[0].clone();
    assert_eq!(
        (v1.version, v1.effective_at, v1.input_per_mtok.as_str()),
        (1, 1_000, "1.25"),
        "the first version may take effect in the past: nothing was priced before it"
    );
    assert_eq!(v1.note, "from the pricing page", "{v1:?}");
    assert!(v1.saved_at >= before);

    let second = saved(f.prices.save_rule(&rule("m1", "2", None)).unwrap());
    let v2 = &second.rules[1];
    assert_eq!((v2.version, v2.input_per_mtok.as_str()), (2, "2"));
    assert!(
        v2.effective_at >= before,
        "without a time it takes effect when saved"
    );
    assert_eq!(second.rules[0], v1, "the earlier version is kept as it was");

    let other = saved(f.prices.save_rule(&rule("m2", "3", None)).unwrap());
    assert_eq!(
        other
            .rules
            .iter()
            .map(|r| (r.model_id.as_str(), r.version))
            .collect::<Vec<_>>(),
        [("m1", 1), ("m1", 2), ("m2", 1)],
        "versions count within a scope (service + model ID + protocol)"
    );

    drop(f.prices);
    let reopened = open(&f.data);
    assert_eq!(reopened.book().unwrap(), other, "kept in the core store");
}

#[test]
fn a_later_price_version_cannot_take_effect_before_it_is_saved() {
    let f = fx();
    saved(f.prices.save_rule(&rule("m1", "1", Some(1_000))).unwrap());
    let reason = refused(f.prices.save_rule(&rule("m1", "2", Some(2_000))).unwrap());
    assert!(reason.contains("不能早于保存时刻"), "{reason}");
    let future = now_millis() + 60_000;
    let book = saved(f.prices.save_rule(&rule("m1", "2", Some(future))).unwrap());
    assert_eq!(book.rules[1].effective_at, future);
    assert_eq!(f.prices.book().unwrap().rules.len(), 2);
}

#[test]
fn price_rules_that_do_not_hold_are_refused_and_nothing_is_written() {
    let f = fx();
    let cases: [(NewPriceRule, &str); 7] = [
        (
            NewPriceRule {
                model_id: "  ".into(),
                ..rule("m1", "1", None)
            },
            "model ID",
        ),
        (
            NewPriceRule {
                model_service: "".into(),
                ..rule("m1", "1", None)
            },
            "服务",
        ),
        (
            NewPriceRule {
                protocol: "".into(),
                ..rule("m1", "1", None)
            },
            "协议",
        ),
        (
            NewPriceRule {
                currency: "usd".into(),
                ..rule("m1", "1", None)
            },
            "币种",
        ),
        (rule("m1", "-1", None), "单价"),
        (rule("m1", "1e3", None), "单价"),
        (
            NewPriceRule {
                output_per_mtok: "".into(),
                ..rule("m1", "1", None)
            },
            "单价",
        ),
    ];
    for (bad, part) in cases {
        let reason = refused(f.prices.save_rule(&bad).unwrap());
        assert!(reason.contains(part), "{part}: {reason}");
    }
    assert_eq!(f.prices.book().unwrap(), PriceBook::default());
}

#[test]
fn exchange_rates_are_appended_per_currency_pair_and_checked_at_the_boundary() {
    let f = fx();
    let first = saved(f.prices.save_rate(&rate("7.1", Some(1_000))).unwrap());
    assert_eq!(
        (
            first.rates[0].version,
            first.rates[0].rate.as_str(),
            first.rates[0].effective_at
        ),
        (1, "7.1", 1_000)
    );
    let reason = refused(f.prices.save_rate(&rate("7.2", Some(2_000))).unwrap());
    assert!(reason.contains("不能早于保存时刻"), "{reason}");
    let book = saved(f.prices.save_rate(&rate("7.2", None)).unwrap());
    assert_eq!(book.rates[1].version, 2);
    assert_eq!(book.rates[0], first.rates[0]);
    let eur = NewExchangeRate {
        to_currency: "EUR".into(),
        ..rate("0.9", Some(1_000))
    };
    assert_eq!(saved(f.prices.save_rate(&eur).unwrap()).rates[2].version, 1);

    for (bad, part) in [
        (rate("0", None), "汇率"),
        (rate("x", None), "汇率"),
        (
            NewExchangeRate {
                to_currency: "USD".into(),
                ..rate("1", None)
            },
            "相同",
        ),
        (
            NewExchangeRate {
                from_currency: "US".into(),
                ..rate("1", None)
            },
            "币种",
        ),
    ] {
        let reason = refused(f.prices.save_rate(&bad).unwrap());
        assert!(reason.contains(part), "{part}: {reason}");
    }
    assert_eq!(f.prices.book().unwrap().rates.len(), 3);
}
