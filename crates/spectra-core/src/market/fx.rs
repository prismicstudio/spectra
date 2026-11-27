//! FX: cached euro reference rates and conversion between any two
//! currencies through the euro. A day without a published rate (weekend,
//! holiday, not yet published) uses the last earlier one.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use rusqlite::{Transaction as SqlTransaction, params};

use super::FxRate;
use crate::{Currency, Decimal, Money, Result, Spectra};

/// How far before the first Transaction the history seed starts, so a
/// Transaction on a closed day has an earlier rate.
const SEED_LEAD_DAYS: u64 = 7;

/// A stored euro reference rate: units of the currency per 1 EUR.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FxQuote {
    /// Publication day.
    pub date: NaiveDate,
    pub rate: Decimal,
    pub source: String,
    /// RFC 3339 UTC.
    pub fetched_at: String,
}

/// Every cached rate, for conversions. Load with [`Spectra::fx_rates`].
#[derive(Debug, Clone, Default)]
pub struct FxRates {
    rates: BTreeMap<Currency, BTreeMap<NaiveDate, FxQuote>>,
}

fn euro() -> Currency {
    Currency::new("EUR").expect("EUR")
}

impl FxRates {
    /// The euro rate of `currency` in effect on `on`: the last one
    /// published on or before it. `None` for the euro itself.
    pub fn quote(&self, currency: Currency, on: NaiveDate) -> Option<&FxQuote> {
        self.rates
            .get(&currency)?
            .range(..=on)
            .next_back()
            .map(|(_, q)| q)
    }

    /// Units of `to` per 1 `from` on `on`.
    pub fn rate(&self, from: Currency, to: Currency, on: NaiveDate) -> Option<Decimal> {
        if from == to {
            return Some(Decimal::ONE);
        }
        let per_euro = |c: Currency| {
            if c == euro() {
                Some(Decimal::ONE)
            } else {
                self.quote(c, on).map(|q| q.rate)
            }
        };
        let (from, to) = (per_euro(from)?, per_euro(to)?);
        if from.is_zero() {
            return None;
        }
        Some(to / from)
    }

    /// `money` in `to` at the rate of `on`, unrounded. `None` without a rate.
    pub fn convert(&self, money: Money, to: Currency, on: NaiveDate) -> Option<Money> {
        let rate = self.rate(money.currency, to, on)?;
        Some(Money::new((money.amount * rate).normalize(), to))
    }

    /// `money` in `to` at the latest known rate.
    pub fn convert_latest(&self, money: Money, to: Currency) -> Option<Money> {
        self.convert(money, to, NaiveDate::MAX)
    }
}

/// What an FX refresh asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FxPlan {
    pub currencies: Vec<Currency>,
    pub from: NaiveDate,
}

impl Spectra {
    /// Every cached euro reference rate.
    pub fn fx_rates(&self) -> Result<FxRates> {
        let mut statement = self
            .conn
            .prepare_cached("SELECT currency, date, rate, source, fetched_at FROM fx_rates")?;
        let rows = statement.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
            ))
        })?;
        let mut rates = FxRates::default();
        for row in rows {
            let (currency, date, rate, source, fetched_at) = row?;
            let (Ok(currency), Ok(date), Ok(rate)) = (
                Currency::new(&currency),
                date.parse::<NaiveDate>(),
                rate.parse::<Decimal>(),
            ) else {
                continue;
            };
            rates.rates.entry(currency).or_default().insert(
                date,
                FxQuote {
                    date,
                    rate,
                    source,
                    fetched_at,
                },
            );
        }
        Ok(rates)
    }

    /// The currencies in use (Transactions, Listings, the Base Currency)
    /// other than the euro, and the first day any of them lacks a rate: the
    /// day after its last rate, or a week before the first Transaction.
    pub(crate) fn plan_fx(&self, today: NaiveDate) -> Result<Option<FxPlan>> {
        let first: Option<String> =
            self.conn
                .query_row("SELECT MIN(date) FROM transactions", [], |r| r.get(0))?;
        let Some(first) = first.and_then(|d| d.parse::<NaiveDate>().ok()) else {
            return Ok(None);
        };
        let seed = first - chrono::Days::new(SEED_LEAD_DAYS);
        let mut statement = self.conn.prepare_cached(
            "SELECT currency FROM transactions WHERE currency IS NOT NULL
             UNION SELECT json_extract(details, '$.gross.currency') FROM transactions
             UNION SELECT json_extract(details, '$.settled.currency') FROM transactions
             UNION SELECT json_extract(details, '$.sold.currency') FROM transactions
             UNION SELECT json_extract(details, '$.bought.currency') FROM transactions
             UNION SELECT currency FROM listings WHERE currency IS NOT NULL",
        )?;
        let mut currencies: Vec<Currency> = statement
            .query_map([], |r| r.get::<_, Option<String>>(0))?
            .filter_map(|c| c.ok().flatten())
            .filter_map(|c| Currency::new(&c).ok())
            .collect();
        currencies.push(self.base_currency()?);
        currencies.retain(|c| *c != euro());
        currencies.sort();
        currencies.dedup();
        let mut from: Option<NaiveDate> = None;
        for currency in &currencies {
            let last: Option<String> = self.conn.query_row(
                "SELECT MAX(date) FROM fx_rates WHERE currency = ?1",
                [currency.as_str()],
                |r| r.get(0),
            )?;
            let start = last
                .and_then(|d| d.parse::<NaiveDate>().ok())
                .map_or(seed, |d| d + chrono::Days::new(1));
            from = Some(from.map_or(start, |f| f.min(start)));
        }
        Ok(match from {
            Some(from) if from <= today => Some(FxPlan { currencies, from }),
            _ => None,
        })
    }
}

/// Appends rates (existing days are kept). Returns how many were added.
pub(crate) fn store_rates(
    tx: &SqlTransaction<'_>,
    rates: &[FxRate],
    source: &str,
    fetched_at: &str,
) -> Result<usize> {
    let mut added = 0;
    for r in rates {
        added += tx.execute(
            "INSERT OR IGNORE INTO fx_rates (currency, date, rate, source, fetched_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                r.currency.as_str(),
                r.date.to_string(),
                r.rate.to_string(),
                source,
                fetched_at
            ],
        )?;
    }
    Ok(added)
}
