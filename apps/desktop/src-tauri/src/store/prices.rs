//! 票 75：参考价格规则与汇率的版本（HITL Q1、Q2 采用 A）。每次保存追加一行，版本在同一作用范围（价格：服务 + model
//! ID + 协议；汇率：币种对）内递增，旧版本不改写。

use durio_protocol::app::{ExchangeRate, PriceBook, PriceRule};
use rusqlite::{Row, Transaction, params};

use super::CoreStore;

impl CoreStore {
    /// 全部价格规则与汇率版本，按保存顺序。
    pub fn price_book(&self) -> rusqlite::Result<PriceBook> {
        price_book(&self.conn)
    }

    /// 追加一条价格规则（已校验）；版本和价格簿修订号均由核心库分配。返回记下的版本。
    pub fn append_price_rule(&mut self, rule: &PriceRule) -> rusqlite::Result<PriceRule> {
        let tx = self.conn.transaction()?;
        let version: u32 = tx.query_row(
            "SELECT coalesce(max(version), 0) + 1 FROM price_rule
             WHERE service_id = ?1 AND model_id = ?2 AND protocol = ?3",
            params![rule.service_id, rule.model_id, rule.protocol],
            |r| r.get(0),
        )?;
        let price_book_revision = Some(advance_price_book(&tx)?);
        tx.execute(
            "INSERT INTO price_rule (model_service, model_id, protocol, version, currency, input_per_mtok,
                 cached_input_per_mtok, output_per_mtok, effective_at, note, saved_at, service_id, price_book_revision)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                rule.model_service,
                rule.model_id,
                rule.protocol,
                version,
                rule.currency,
                rule.input_per_mtok,
                rule.cached_input_per_mtok,
                rule.output_per_mtok,
                rule.effective_at,
                rule.note,
                rule.saved_at,
                rule.service_id,
                price_book_revision
            ],
        )?;
        tx.commit()?;
        Ok(PriceRule {
            version,
            price_book_revision,
            ..rule.clone()
        })
    }

    /// 追加一条汇率（已校验）；版本取该币种对已有的最大版本加一。返回记下的版本。
    pub fn append_exchange_rate(&mut self, rate: &ExchangeRate) -> rusqlite::Result<ExchangeRate> {
        let tx = self.conn.transaction()?;
        let version: u32 = tx.query_row(
            "SELECT coalesce(max(version), 0) + 1 FROM exchange_rate
             WHERE from_currency = ?1 AND to_currency = ?2",
            params![rate.from_currency, rate.to_currency],
            |r| r.get(0),
        )?;
        let price_book_revision = Some(advance_price_book(&tx)?);
        tx.execute(
            "INSERT INTO exchange_rate (from_currency, to_currency, version, rate, effective_at, note, saved_at, price_book_revision)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                rate.from_currency,
                rate.to_currency,
                version,
                rate.rate,
                rate.effective_at,
                rate.note,
                rate.saved_at,
                price_book_revision
            ],
        )?;
        tx.commit()?;
        Ok(ExchangeRate {
            version,
            price_book_revision,
            ..rate.clone()
        })
    }
}

pub(super) fn price_book(conn: &rusqlite::Connection) -> rusqlite::Result<PriceBook> {
    let rules = conn
        .prepare(
            "SELECT model_service, model_id, protocol, version, currency, input_per_mtok,
                    cached_input_per_mtok, output_per_mtok, effective_at, note, saved_at, service_id,
                    price_book_revision
             FROM price_rule ORDER BY seq",
        )?
        .query_map([], rule_row)?
        .collect::<rusqlite::Result<_>>()?;
    let rates = conn
        .prepare(
            "SELECT from_currency, to_currency, version, rate, effective_at, note, saved_at, price_book_revision
             FROM exchange_rate ORDER BY seq",
        )?
        .query_map([], rate_row)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(PriceBook { rules, rates })
}

fn advance_price_book(tx: &Transaction<'_>) -> rusqlite::Result<i64> {
    tx.query_row(
        "UPDATE price_book_clock SET revision = revision + 1 RETURNING revision",
        [],
        |r| r.get(0),
    )
}

type RuleColumns = (
    String,
    String,
    String,
    u32,
    String,
    String,
    String,
    String,
    i64,
    String,
    i64,
    Option<i64>,
    Option<i64>,
);

/// `price_rule` 的一行（列序同 [`CoreStore::price_book`] 的查询）。
fn rule_row(row: &Row) -> rusqlite::Result<PriceRule> {
    let (
        model_service,
        model_id,
        protocol,
        version,
        currency,
        input,
        cached,
        output,
        effective_at,
        note,
        saved_at,
        service_id,
        price_book_revision,
    ): RuleColumns = row.try_into()?;
    Ok(PriceRule {
        service_id,
        model_service,
        model_id,
        protocol,
        version,
        currency,
        input_per_mtok: input,
        cached_input_per_mtok: cached,
        output_per_mtok: output,
        effective_at,
        note,
        saved_at,
        price_book_revision,
    })
}

/// `exchange_rate` 的一行（列序同 [`CoreStore::price_book`] 的查询）。
fn rate_row(row: &Row) -> rusqlite::Result<ExchangeRate> {
    let (
        from_currency,
        to_currency,
        version,
        rate,
        effective_at,
        note,
        saved_at,
        price_book_revision,
    ) = row.try_into()?;
    Ok(ExchangeRate {
        from_currency,
        to_currency,
        version,
        rate,
        effective_at,
        note,
        saved_at,
        price_book_revision,
    })
}

#[cfg(test)]
mod tests;
