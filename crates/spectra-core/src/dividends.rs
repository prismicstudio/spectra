//! Dividend reporting: totals per period and per Instrument, read from the
//! derived Dividend Transactions. Amounts stay in the currency the Dividend
//! was paid in (one entry per currency), and are also summed in the Base
//! Currency, each Dividend converted at the reference rate of its date.

use std::collections::BTreeMap;

use chrono::{Datelike, NaiveDate};
use rust_decimal::RoundingStrategy;
use serde::{Deserialize, Serialize};

use crate::holdings::ToBase;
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

/// Gross Dividend, Withholding Tax and Net Dividend in the Base Currency
/// (cents).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BaseDividendAmounts {
    pub gross: Money,
    pub withholding_tax: Money,
    pub net: Money,
}

/// Dividends in one month (`2024-03`) or year (`2024`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DividendPeriod {
    pub period: String,
    pub amounts: Vec<DividendAmounts>,
    /// `None` while a Dividend's rate is missing.
    pub base: Option<BaseDividendAmounts>,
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
    pub base: Option<BaseDividendAmounts>,
}

/// Every list of amounts holds one entry per original currency, by code;
/// periods are oldest first, Instruments by name. Each `*_base` total is in
/// the Base Currency, `None` while a Dividend in it has no rate yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DividendSummary {
    pub base_currency: Currency,
    pub this_year: Vec<DividendAmounts>,
    pub this_year_base: Option<BaseDividendAmounts>,
    pub last_year: Vec<DividendAmounts>,
    pub last_year_base: Option<BaseDividendAmounts>,
    pub all_time: Vec<DividendAmounts>,
    pub all_time_base: Option<BaseDividendAmounts>,
    pub by_month: Vec<DividendPeriod>,
    pub by_year: Vec<DividendPeriod>,
    pub by_instrument: Vec<InstrumentDividends>,
}

impl Spectra {
    /// Dividend totals for this year, last year and all time, and per month,
    /// year and Instrument.
    pub fn dividend_summary(&self, query: &DividendQuery) -> Result<DividendSummary> {
        let rates = self.fx_rates()?;
        let to_base = ToBase {
            currency: self.base_currency()?,
            rates: &rates,
        };
        let base = to_base.currency;
        let mut dividends = self.dividends(query.account)?;
        for d in &mut dividends {
            d.base = dividend_in_base(&d.details, d.date, &to_base);
        }
        let year = query.today.year();
        let totals =
            |keep: &dyn Fn(&PaidDividend) -> bool| Totals::of(dividends.iter().filter(|d| keep(d)));
        let (this_year, last_year, all_time) = (
            totals(&|d| d.date.year() == year),
            totals(&|d| d.date.year() == year - 1),
            totals(&|_| true),
        );
        let mut months: BTreeMap<String, Totals> = BTreeMap::new();
        let mut years: BTreeMap<String, Totals> = BTreeMap::new();
        let mut instruments: BTreeMap<(String, String), (NaiveDate, usize, Totals)> =
            BTreeMap::new();
        for dividend in &dividends {
            months
                .entry(dividend.date.format("%Y-%m").to_string())
                .or_default()
                .add(&dividend.details, dividend.base.as_ref());
            years
                .entry(dividend.date.year().to_string())
                .or_default()
                .add(&dividend.details, dividend.base.as_ref());
            if let Some(instrument) = &dividend.instrument {
                let entry = instruments
                    .entry((instrument.name.clone(), instrument.isin.clone()))
                    .or_insert((dividend.date, 0, Totals::default()));
                entry.0 = entry.0.max(dividend.date);
                entry.1 += 1;
                entry.2.add(&dividend.details, dividend.base.as_ref());
            }
        }
        let periods = |map: BTreeMap<String, Totals>| {
            map.into_iter()
                .map(|(period, totals)| DividendPeriod {
                    period,
                    amounts: totals.amounts(),
                    base: totals.base_amounts(base),
                })
                .collect()
        };
        Ok(DividendSummary {
            base_currency: base,
            this_year: this_year.amounts(),
            this_year_base: this_year.base_amounts(base),
            last_year: last_year.amounts(),
            last_year_base: last_year.base_amounts(base),
            all_time: all_time.amounts(),
            all_time_base: all_time.base_amounts(base),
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
                        base: totals.base_amounts(base),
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
                base: None,
            })
        })
        .collect()
    }
}

struct PaidDividend {
    date: NaiveDate,
    instrument: Option<InstrumentRef>,
    details: Dividend,
    base: Option<BaseDividendAmounts>,
}

/// A Dividend in the Base Currency at the reference rate of `date`,
/// unrounded; `None` without a rate. The one place Dividends are converted.
pub(crate) fn dividend_in_base(
    dividend: &Dividend,
    date: NaiveDate,
    to_base: &ToBase<'_>,
) -> Option<BaseDividendAmounts> {
    Some(BaseDividendAmounts {
        gross: to_base.convert(dividend.gross, date)?,
        withholding_tax: to_base.convert(dividend.withholding_tax, date)?,
        net: to_base.convert(dividend.net, date)?,
    })
}

/// Running sums per original currency and in the Base Currency.
#[derive(Default)]
pub(crate) struct Totals {
    by_currency: BTreeMap<Currency, Sums>,
    /// Gross, Withholding Tax, Net.
    base: [Decimal; 3],
    /// A Dividend without a Base Currency amount was added.
    base_missing: bool,
}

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
            totals.add(&dividend.details, dividend.base.as_ref());
        }
        totals
    }

    pub(crate) fn add(&mut self, dividend: &Dividend, base: Option<&BaseDividendAmounts>) {
        match base {
            Some(b) => {
                self.base[0] += b.gross.amount;
                self.base[1] += b.withholding_tax.amount;
                self.base[2] += b.net.amount;
            }
            None => self.base_missing = true,
        }
        let sums = self.by_currency.entry(dividend.gross.currency).or_default();
        sums.gross += dividend.gross.amount;
        sums.withholding_tax += dividend.withholding_tax.amount;
        sums.net += dividend.net.amount;
        if let Some(settled) = dividend.settled {
            *sums.settled.entry(settled.currency).or_default() += settled.amount;
        }
    }

    pub(crate) fn amounts(&self) -> Vec<DividendAmounts> {
        self.by_currency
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

    /// The Base Currency sums (cents); `None` if a Dividend had no rate.
    pub(crate) fn base_amounts(&self, base: Currency) -> Option<BaseDividendAmounts> {
        if self.base_missing {
            return None;
        }
        let money = |amount: Decimal| {
            Money::new(
                amount
                    .round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
                    .normalize(),
                base,
            )
        };
        Some(BaseDividendAmounts {
            gross: money(self.base[0]),
            withholding_tax: money(self.base[1]),
            net: money(self.base[2]),
        })
    }
}
