//! Dividend reporting: totals per period and per Instrument, read from the
//! derived Dividend Transactions. Amounts stay in the currency the Dividend
//! was paid in (one entry per currency); Base Currency valuation comes later.

use std::collections::BTreeMap;

use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::transactions::parse_iso_date;
use crate::{
    AccountId, Currency, Decimal, Dividend, Error, InstrumentRef, Money, Result, Spectra,
    TransactionDetails, TransactionType,
};

/// Filter for [`Spectra::dividend_summary`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DividendQuery {
    pub account: Option<AccountId>,
    /// The day "this year" and "last year" are relative to.
    pub today: NaiveDate,
}

/// Gross Dividend, Withholding Tax and Net Dividend in one currency.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DividendAmounts {
    pub gross: Money,
    pub withholding_tax: Money,
    pub net: Money,
    /// What the settled part of `net` became after automatic conversion,
    /// per settlement currency.
    pub settled: Vec<Money>,
}

/// Dividends in one month (`2024-03`) or year (`2024`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DividendPeriod {
    pub period: String,
    pub amounts: Vec<DividendAmounts>,
}

/// All Dividends of one Instrument.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstrumentDividends {
    pub instrument: InstrumentRef,
    /// How many Dividends were paid.
    pub dividends: usize,
    pub last_paid: NaiveDate,
    pub amounts: Vec<DividendAmounts>,
}

/// Every list of amounts holds one entry per original currency, by code;
/// periods are oldest first, Instruments by name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DividendSummary {
    pub this_year: Vec<DividendAmounts>,
    pub last_year: Vec<DividendAmounts>,
    pub all_time: Vec<DividendAmounts>,
    pub by_month: Vec<DividendPeriod>,
    pub by_year: Vec<DividendPeriod>,
    pub by_instrument: Vec<InstrumentDividends>,
}

impl Spectra {
    /// Dividend totals for this year, last year and all time, and per month,
    /// year and Instrument.
    pub fn dividend_summary(&self, query: &DividendQuery) -> Result<DividendSummary> {
        let dividends = self.dividends(query.account)?;
        let year = query.today.year();
        let totals = |keep: &dyn Fn(&PaidDividend) -> bool| {
            Totals::of(dividends.iter().filter(|d| keep(d))).amounts()
        };
        let mut months: BTreeMap<String, Totals> = BTreeMap::new();
        let mut years: BTreeMap<String, Totals> = BTreeMap::new();
        let mut instruments: BTreeMap<(String, String), (NaiveDate, usize, Totals)> =
            BTreeMap::new();
        for dividend in &dividends {
            months
                .entry(dividend.date.format("%Y-%m").to_string())
                .or_default()
                .add(&dividend.details);
            years
                .entry(dividend.date.year().to_string())
                .or_default()
                .add(&dividend.details);
            if let Some(instrument) = &dividend.instrument {
                let entry = instruments
                    .entry((instrument.name.clone(), instrument.isin.clone()))
                    .or_insert((dividend.date, 0, Totals::default()));
                entry.0 = entry.0.max(dividend.date);
                entry.1 += 1;
                entry.2.add(&dividend.details);
            }
        }
        let periods = |map: BTreeMap<String, Totals>| {
            map.into_iter()
                .map(|(period, totals)| DividendPeriod {
                    period,
                    amounts: totals.amounts(),
                })
                .collect()
        };
        Ok(DividendSummary {
            this_year: totals(&|d| d.date.year() == year),
            last_year: totals(&|d| d.date.year() == year - 1),
            all_time: totals(&|_| true),
            by_month: periods(months),
            by_year: periods(years),
            by_instrument: instruments
                .into_iter()
                .map(
                    |((name, isin), (last_paid, dividends, totals))| InstrumentDividends {
                        instrument: InstrumentRef { isin, name },
                        dividends,
                        last_paid,
                        amounts: totals.amounts(),
                    },
                )
                .collect(),
        })
    }

    fn dividends(&self, account: Option<AccountId>) -> Result<Vec<PaidDividend>> {
        let mut stmt = self.conn.prepare(
            "SELECT date, isin, instrument_name, details FROM transactions
             WHERE type = ?1 AND (?2 IS NULL OR account_id = ?2)
             ORDER BY date, id",
        )?;
        stmt.query_map(
            rusqlite::params![TransactionType::Dividend.as_str(), account.map(|a| a.0)],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, String>(3)?,
                ))
            },
        )?
        .map(|row| {
            let (date, isin, name, details) = row?;
            let details = match serde_json::from_str(&details) {
                Ok(TransactionDetails::Dividend(dividend)) => dividend,
                _ => {
                    return Err(Error::Invalid(
                        "stored data is corrupt: Dividend without Dividend details".into(),
                    ));
                }
            };
            Ok(PaidDividend {
                date: parse_iso_date(&date)?,
                instrument: isin.map(|isin| InstrumentRef {
                    isin,
                    name: name.unwrap_or_default(),
                }),
                details,
            })
        })
        .collect()
    }
}

struct PaidDividend {
    date: NaiveDate,
    instrument: Option<InstrumentRef>,
    details: Dividend,
}

/// Running sums per original currency.
#[derive(Default)]
pub(crate) struct Totals(BTreeMap<Currency, Sums>);

#[derive(Default)]
struct Sums {
    gross: Decimal,
    withholding_tax: Decimal,
    net: Decimal,
    settled: BTreeMap<Currency, Decimal>,
}

impl Totals {
    fn of<'a>(dividends: impl Iterator<Item = &'a PaidDividend>) -> Self {
        let mut totals = Self::default();
        for dividend in dividends {
            totals.add(&dividend.details);
        }
        totals
    }

    pub(crate) fn add(&mut self, dividend: &Dividend) {
        let sums = self.0.entry(dividend.gross.currency).or_default();
        sums.gross += dividend.gross.amount;
        sums.withholding_tax += dividend.withholding_tax.amount;
        sums.net += dividend.net.amount;
        if let Some(settled) = dividend.settled {
            *sums.settled.entry(settled.currency).or_default() += settled.amount;
        }
    }

    pub(crate) fn amounts(&self) -> Vec<DividendAmounts> {
        self.0
            .iter()
            .map(|(&currency, sums)| DividendAmounts {
                gross: Money::new(sums.gross, currency),
                withholding_tax: Money::new(sums.withholding_tax, currency),
                net: Money::new(sums.net, currency),
                settled: sums
                    .settled
                    .iter()
                    .map(|(&c, &amount)| Money::new(amount, c))
                    .collect(),
            })
            .collect()
    }
}
