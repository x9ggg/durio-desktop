//! 票 75：用户维护的参考价格规则与汇率（票 15「价格、订阅额度与换算」；HITL Q1–Q3 采用 A）。
//!
//! - 只追加：保存即成为该作用范围的新版本，旧版本不改写。来源是用户配置，不是服务商账单。
//! - 生效时刻：第一个版本可以从过去的某一时刻生效（此前的 Attempt 原本没有价格）；之后的版本只能从保存时刻或
//!   之后生效。发送与保存使用同一价格簿修订序列，区分同毫秒的先后（Q3：不重估）。
//! - 输入只在这里校验（用户输入是系统边界）：币种为三位大写字母，单价与汇率为十进制数。

use std::sync::{Arc, Mutex};

use durio_protocol::app::{
    ExchangeRate, ModelServiceState, NewExchangeRate, NewPriceRule, PriceBook, PriceBookAnswer,
    PriceRule,
};

use crate::shared::now_millis;
use crate::store::CoreStore;

pub struct Prices {
    store: Arc<Mutex<CoreStore>>,
}

impl Prices {
    pub fn new(store: Arc<Mutex<CoreStore>>) -> Self {
        Self { store }
    }

    pub fn book(&self) -> Result<PriceBook, String> {
        CoreStore::lock(&self.store)?.price_book().map_err(unread)
    }

    /// 追加一条价格规则版本；不成立时拒绝，什么都不写。
    pub fn save_rule(&self, new: &NewPriceRule) -> Result<PriceBookAnswer, String> {
        let mut store = CoreStore::lock(&self.store)?;
        let Some(saved) = price_service(&store, new.service_id)? else {
            return refused("所选模型服务已删除或不再是当前服务；请重新选择后保存价格规则");
        };
        let saved_at = now_millis();
        let rule = PriceRule {
            service_id: Some(saved.service_id),
            model_service: saved.settings.label,
            model_id: new.model_id.trim().to_owned(),
            protocol: new.protocol.trim().to_owned(),
            version: 0,
            currency: new.currency.trim().to_owned(),
            input_per_mtok: new.input_per_mtok.trim().to_owned(),
            cached_input_per_mtok: new.cached_input_per_mtok.trim().to_owned(),
            output_per_mtok: new.output_per_mtok.trim().to_owned(),
            effective_at: new.effective_at.unwrap_or(saved_at),
            note: new.note.trim().to_owned(),
            saved_at,
            price_book_revision: None,
        };
        if let Some(reason) = rule_problem(&rule) {
            return refused(reason);
        }
        let earlier = store.price_book().map_err(unread)?.rules.iter().any(|r| {
            (r.service_id, &r.model_id, &r.protocol)
                == (rule.service_id, &rule.model_id, &rule.protocol)
        });
        if earlier && rule.effective_at < saved_at {
            return refused(BACKDATED);
        }
        store.append_price_rule(&rule).map_err(unsaved)?;
        Ok(PriceBookAnswer::Saved {
            book: store.price_book().map_err(unread)?,
        })
    }

    /// 追加一条汇率版本；不成立时拒绝，什么都不写。
    pub fn save_rate(&self, new: &NewExchangeRate) -> Result<PriceBookAnswer, String> {
        let mut store = CoreStore::lock(&self.store)?;
        let saved_at = now_millis();
        let rate = ExchangeRate {
            from_currency: new.from_currency.trim().to_owned(),
            to_currency: new.to_currency.trim().to_owned(),
            version: 0,
            rate: new.rate.trim().to_owned(),
            effective_at: new.effective_at.unwrap_or(saved_at),
            note: new.note.trim().to_owned(),
            saved_at,
            price_book_revision: None,
        };
        if let Some(reason) = rate_problem(&rate) {
            return refused(reason);
        }
        let earlier = store.price_book().map_err(unread)?.rates.iter().any(|r| {
            (&r.from_currency, &r.to_currency) == (&rate.from_currency, &rate.to_currency)
        });
        if earlier && rate.effective_at < saved_at {
            return refused(BACKDATED);
        }
        store.append_exchange_rate(&rate).map_err(unsaved)?;
        Ok(PriceBookAnswer::Saved {
            book: store.price_book().map_err(unread)?,
        })
    }
}

const BACKDATED: &str =
    "已有版本时，新版本的生效时刻不能早于保存时刻：已按旧版本计价的 Attempt 不重估、不改写";

/// 在同一存储锁内核对所选身份，避免删除重建与并发保存把表单绑定到另一个服务。
fn price_service(
    store: &CoreStore,
    id: i64,
) -> Result<Option<durio_protocol::app::SavedModelSettings>, String> {
    Ok(store
        .model_settings()
        .map_err(unread)?
        .filter(|saved| saved.service_id == id && saved.state != ModelServiceState::Deleted))
}

fn rule_problem(rule: &PriceRule) -> Option<&'static str> {
    if rule.model_id.is_empty() {
        return Some("需要实际请求使用的 model ID");
    }
    if rule.protocol.is_empty() {
        return Some("需要协议（如 openai-responses）");
    }
    if !currency(&rule.currency) {
        return Some("币种须为三位大写字母（如 USD）");
    }
    let prices = [
        &rule.input_per_mtok,
        &rule.cached_input_per_mtok,
        &rule.output_per_mtok,
    ];
    if !prices.iter().all(|p| decimal(p)) {
        return Some("单价须为不小于 0 的十进制数（每百万 token）");
    }
    None
}

fn rate_problem(rate: &ExchangeRate) -> Option<&'static str> {
    if !currency(&rate.from_currency) || !currency(&rate.to_currency) {
        return Some("币种须为三位大写字母（如 USD）");
    }
    if rate.from_currency == rate.to_currency {
        return Some("原币种与目标币种相同，无需换算");
    }
    if !decimal(&rate.rate) || rate.rate.parse::<f64>().is_ok_and(|r| r == 0.0) {
        return Some("汇率须为大于 0 的十进制数");
    }
    None
}

fn currency(code: &str) -> bool {
    code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase())
}

/// 不带符号与指数的十进制数：数字，可选一个小数点及其后的数字。
fn decimal(text: &str) -> bool {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, "0"));
    !whole.is_empty()
        && !fraction.is_empty()
        && whole
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit())
}

fn refused(reason: &str) -> Result<PriceBookAnswer, String> {
    Ok(PriceBookAnswer::Refused {
        reason: reason.to_owned(),
    })
}

fn unread(e: rusqlite::Error) -> String {
    format!("读取价格规则失败：{e}")
}

fn unsaved(e: rusqlite::Error) -> String {
    format!("价格规则或汇率没能记下：{e}")
}

#[cfg(test)]
mod tests;
