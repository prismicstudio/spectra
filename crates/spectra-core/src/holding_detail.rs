//! The Holding detail: everything about one position — its Transactions,
//! Dividends received, Realized and Unrealized P/L and Yield on Cost.
//! A Holding that changed ISIN keeps the history of its previous ISINs.

use chrono::{Months, NaiveDate};
use rust_decimal::RoundingStrategy;
use serde::{Deserialize, Serialize};

use crate::dividends::Totals;
use crate::market::Listing;
use crate::{
    AccountId, Currency, Decimal, Dividend, DividendAmounts, Error, Holding, HoldingQuery, Money,
    Result, Spectra, Transaction, TransactionDetails, TransactionQuery,
};

/// Input of [`Spectra::holding_detail`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HoldingDetailQuery {
    /// One Account's Holding, or `None` for the Portfolio Holding.
    #[serde(default)]
    pub account: Option<AccountId>,
    /// The Holding's current ISIN.
    pub isin: String,
    /// The day the trailing twelve months of Yield on Cost end on.
    pub today: NaiveDate,
}

impl HoldingDetailQuery {
    /// A query ending the trailing twelve months on the machine's local date.
    pub fn now(account: Option<AccountId>, isin: String) -> Self {
        Self {
            account,
            isin,
            today: chrono::Local::now().date_naive(),
        }
    }
}

/// One Dividend received on the Holding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HoldingDividend {
    pub account_id: AccountId,
    pub date: NaiveDate,
    pub gross: Money,
    pub withholding_tax: Money,
    pub net: Money,
    /// What the net Dividend became after automatic conversion.
    pub settled: Option<Money>,
}

/// View model of the Holding detail page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HoldingDetail {
    /// Quantity, cost, Realized P/L, valuation (Unrealized P/L) and warning.
    pub holding: Holding,
    /// Every Transaction on the Instrument (or a previous ISIN), newest first.
    pub transactions: Vec<Transaction>,
    /// Dividends received, newest first.
    pub dividends: Vec<HoldingDividend>,
    /// All Dividends summed, one entry per original currency.
    pub dividend_totals: Vec<DividendAmounts>,
    /// `None` when closed, without a single Base Currency cost, or when a
    /// Dividend in the window has no Base Currency amount yet.
    pub yield_on_cost: Option<YieldOnCost>,
    /// Candidate Listings for pricing, the chosen one flagged.
    pub listings: Vec<Listing>,
    /// The user's sector tag on the Instrument (or a previous ISIN of it).
    pub sector: Option<String>,
}

/// Trailing twelve months Gross Dividends ÷ (Average Cost × quantity), in
/// the Base Currency.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YieldOnCost {
    /// Gross Dividends paid in the twelve months up to today (cents).
    pub trailing_gross: Money,
    /// Percent (2 decimals).
    #[serde(with = "rust_decimal::serde::str")]
    pub percent: Decimal,
}

impl Spectra {
    /// One Holding (open or closed) with its history.
    pub fn holding_detail(&self, query: &HoldingDetailQuery) -> Result<HoldingDetail> {
        let holding = self
            .list_holdings(&HoldingQuery {
                account: query.account,
                include_closed: true,
            })?
            .into_iter()
            .find(|h| h.instrument.isin == query.isin)
            .ok_or(Error::NotFound("Holding"))?;
        let isins: Vec<&str> = std::iter::once(holding.instrument.isin.as_str())
            .chain(holding.previous_isins.iter().map(String::as_str))
            .collect();
        let transactions: Vec<Transaction> = self
            .list_transactions(&TransactionQuery {
                account: query.account,
                ..TransactionQuery::default()
            })?
            .into_iter()
            .filter(|t| {
                t.instrument
                    .as_ref()
                    .is_some_and(|i| isins.contains(&i.isin.as_str()))
            })
            .collect();

        let sector = self.sector_of(&isins)?;
        let listings = self.listings(&holding.instrument.isin)?;
        let yield_on_cost = yield_on_cost(&holding, &transactions, query.today);
        let mut totals = Totals::default();
        let dividends: Vec<HoldingDividend> = transactions
            .iter()
            .filter_map(|t| match &t.details {
                TransactionDetails::Dividend(d) => {
                    totals.add(d);
                    Some(HoldingDividend {
                        account_id: t.account_id,
                        date: t.date,
                        gross: d.gross,
                        withholding_tax: d.withholding_tax,
                        net: d.net,
                        settled: d.settled,
                    })
                }
                _ => None,
            })
            .collect();

        Ok(HoldingDetail {
            holding,
            transactions,
            dividends,
            dividend_totals: totals.amounts(),
            yield_on_cost,
            listings,
            sector,
        })
    }
}

fn round(amount: Decimal, dp: u32) -> Decimal {
    amount
        .round_dp_with_strategy(dp, RoundingStrategy::MidpointAwayFromZero)
        .normalize()
}

/// Dividends with a value date in (today − 12 months, today], over the
/// Holding's Base Currency cost value.
fn yield_on_cost(
    holding: &Holding,
    transactions: &[Transaction],
    today: NaiveDate,
) -> Option<YieldOnCost> {
    if holding.closed {
        return None;
    }
    let cost = holding.base.as_ref()?.cost_value;
    if cost.amount <= Decimal::ZERO {
        return None;
    }
    let start = today.checked_sub_months(Months::new(12))?;
    let mut gross = Decimal::ZERO;
    for t in transactions {
        if let TransactionDetails::Dividend(dividend) = &t.details
            && t.date > start
            && t.date <= today
        {
            gross += gross_in_base(dividend, cost.currency)?;
        }
    }
    Some(YieldOnCost {
        trailing_gross: Money::new(round(gross, 2), cost.currency),
        percent: round(gross / cost.amount * Decimal::ONE_HUNDRED, 2),
    })
}

/// A Dividend's gross amount in the Base Currency: as paid, or converted at
/// the rate its automatic FX settlement used (settled ÷ net). `None` until
/// it is settled. The one place Base Currency conversion of a Dividend
/// happens (#9 swaps in stored FX rates here).
fn gross_in_base(dividend: &Dividend, base: Currency) -> Option<Decimal> {
    if dividend.gross.currency == base {
        return Some(dividend.gross.amount);
    }
    let settled = dividend.settled.filter(|s| s.currency == base)?;
    if dividend.net.amount.is_zero() {
        return None;
    }
    Some(dividend.gross.amount * settled.amount / dividend.net.amount)
}
