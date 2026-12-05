//! The Holding detail: everything about one Holding — its Transactions,
//! Dividends received, Realized and Unrealized P/L and Yield on Cost.
//! A Holding that changed ISIN keeps the history of its previous ISINs.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::dividends::{Totals, YieldOnCost, dividend_in_base, yield_on_cost};
use crate::holdings::ToBase;
use crate::market::Listing;
use crate::period::{PeriodReturn, period_returns};
use crate::{
    AccountId, BaseDividendAmounts, DividendAmounts, Error, Holding, HoldingQuery, Money, Result,
    Spectra, Transaction, TransactionDetails, TransactionQuery,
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
    /// The day the trailing twelve months of Yield on Cost and the Period
    /// Returns end on.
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
    /// In the Base Currency at the reference rate of `date` (unrounded);
    /// `None` without a rate.
    pub base: Option<BaseDividendAmounts>,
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
    /// All Dividends in the Base Currency; `None` while a rate is missing.
    pub dividend_totals_base: Option<BaseDividendAmounts>,
    /// `None` when closed, without a single Base Currency cost, or when a
    /// Dividend in the window has no Base Currency amount yet.
    pub yield_on_cost: Option<YieldOnCost>,
    /// Candidate Listings for pricing, the chosen one flagged.
    pub listings: Vec<Listing>,
    /// The user's sector tag on the Instrument (or a previous ISIN of it).
    pub sector: Option<String>,
    /// The Holding's Period Return over every range, in the Base Currency:
    /// change in market value minus purchases, plus sales proceeds and Net
    /// Dividends. A range reaching back before the first Trade is measured
    /// from the first Trade (`clamped`).
    pub returns: Vec<PeriodReturn>,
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
        let rates = self.fx_rates()?;
        let to_base = ToBase {
            currency: self.base_currency()?,
            rates: &rates,
        };
        let mut totals = Totals::default();
        let dividends: Vec<HoldingDividend> = transactions
            .iter()
            .filter_map(|t| match &t.details {
                TransactionDetails::Dividend(d) => {
                    let base = dividend_in_base(d, t.date, &to_base);
                    totals.add(d, base.as_ref());
                    Some(HoldingDividend {
                        base,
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

        let yield_on_cost = yield_on_cost(
            &holding,
            dividends
                .iter()
                .map(|d| (d.date, d.base.as_ref().map(|b| b.gross))),
            query.today,
        );
        let series =
            self.holding_series(query.account, &isins, &transactions, query.today, &to_base)?;
        let returns = period_returns(&series, to_base.currency);
        Ok(HoldingDetail {
            returns,
            holding,
            transactions,
            dividends,
            dividend_totals: totals.amounts(),
            dividend_totals_base: totals.base_amounts(to_base.currency),
            yield_on_cost,
            listings,
            sector,
        })
    }
}
