//! Holding valuation: quantity × latest close of the chosen Listing, with
//! Unrealized P/L against the cost, in the trading currency and in the Base
//! Currency (at the latest reference rate, against the Base-Currency cost,
//! so currency effects are part of the result), and the weight in the
//! listed Holdings.

use rusqlite::OptionalExtension;
use rust_decimal::RoundingStrategy;
use serde::Serialize;

use crate::holdings::ToBase;
use crate::{Currency, Decimal, Holding, Money, NaiveDate, Result, Spectra};

/// The close a Holding is valued at, with where and when it came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PriceQuote {
    pub close: Money,
    /// Trading day of the close.
    pub date: NaiveDate,
    pub source: String,
    /// RFC 3339 UTC.
    pub fetched_at: String,
    /// The last refresh could not update this price.
    pub stale: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Valuation {
    /// The chosen Listing (OpenFIGI exchange code and ticker).
    pub exchange: String,
    pub ticker: String,
    pub price: PriceQuote,
    /// Quantity × close (cents).
    pub market_value: Money,
    /// Market value − cost value in the trading currency; `None` when the
    /// price and cost currencies differ.
    pub unrealized_pl: Option<Money>,
    /// Unrealized P/L as a percentage of cost (2 decimals).
    #[serde(with = "rust_decimal::serde::str_option")]
    pub unrealized_pl_pct: Option<Decimal>,
    /// Share of the listed Holdings' market value in the Base Currency, in
    /// percent (2 decimals). Without Base-Currency values, the share in the
    /// trading currency if all are priced in one; else `None`.
    #[serde(with = "rust_decimal::serde::str_option")]
    pub weight: Option<Decimal>,
    /// The same figures in the Base Currency; `None` without a rate.
    pub base: Option<BaseValuation>,
}

/// Market value and Unrealized P/L in the Base Currency.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BaseValuation {
    /// Quantity × close × latest rate (cents).
    pub market_value: Money,
    /// Market value − Base-Currency cost value; `None` without that cost.
    pub unrealized_pl: Option<Money>,
    /// Unrealized P/L as a percentage of the Base-Currency cost (2 decimals).
    #[serde(with = "rust_decimal::serde::str_option")]
    pub unrealized_pl_pct: Option<Decimal>,
}

fn round(amount: Decimal, dp: u32) -> Decimal {
    amount
        .round_dp_with_strategy(dp, RoundingStrategy::MidpointAwayFromZero)
        .normalize()
}

impl Spectra {
    /// Fills in [`Holding::valuation`] for open Holdings with a known price.
    pub(crate) fn value_holdings(
        &self,
        holdings: &mut [Holding],
        to_base: &ToBase<'_>,
    ) -> Result<()> {
        let mut statement = self.conn.prepare_cached(
            "SELECT l.exchange, l.ticker, l.price_error IS NOT NULL,
                    p.date, p.close, p.currency, p.source, p.fetched_at
             FROM instruments i
             JOIN listings l ON l.id = COALESCE(i.override_listing_id, i.listing_id)
             JOIN prices p ON p.listing_id = l.id
             WHERE i.isin = ?1
             ORDER BY p.date DESC LIMIT 1",
        )?;
        for holding in holdings.iter_mut() {
            holding.valuation = None;
            if holding.closed {
                continue;
            }
            let row = statement
                .query_row([&holding.instrument.isin], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, bool>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, String>(6)?,
                        r.get::<_, String>(7)?,
                    ))
                })
                .optional()?;
            let Some((exchange, ticker, stale, date, close, currency, source, fetched_at)) = row
            else {
                continue;
            };
            let (Ok(date), Ok(close), Ok(currency)) = (
                date.parse::<NaiveDate>(),
                close.parse::<Decimal>(),
                Currency::new(&currency),
            ) else {
                continue;
            };
            let exact = Money::new(holding.quantity * close, currency);
            let (market_value, unrealized_pl, unrealized_pl_pct) =
                figures(exact, holding.trading.as_ref().map(|t| t.cost_value));
            let base = to_base.convert_latest(exact).map(|value| {
                let (market_value, unrealized_pl, unrealized_pl_pct) =
                    figures(value, holding.base.as_ref().map(|b| b.cost_value));
                BaseValuation {
                    market_value,
                    unrealized_pl,
                    unrealized_pl_pct,
                }
            });
            holding.valuation = Some(Valuation {
                exchange,
                ticker,
                price: PriceQuote {
                    close: Money::new(close, currency),
                    date,
                    source,
                    fetched_at,
                    stale,
                },
                market_value,
                unrealized_pl,
                unrealized_pl_pct,
                weight: None,
                base,
            });
        }

        let valuations = || holdings.iter().filter_map(|h| h.valuation.as_ref());
        let in_base: Option<Vec<Decimal>> = valuations()
            .map(|v| Some(v.base.as_ref()?.market_value.amount))
            .collect();
        let trading: Vec<Money> = valuations().map(|v| v.market_value).collect();
        let values = match in_base {
            Some(values) => Some(values),
            None if trading.windows(2).all(|w| w[0].currency == w[1].currency) => {
                Some(trading.iter().map(|m| m.amount).collect())
            }
            None => None,
        };
        let Some(values) = values else {
            return Ok(());
        };
        let total: Decimal = values.iter().sum();
        if total.is_zero() {
            return Ok(());
        }
        for (v, value) in holdings
            .iter_mut()
            .filter_map(|h| h.valuation.as_mut())
            .zip(values)
        {
            v.weight = Some(round(value / total * Decimal::ONE_HUNDRED, 2));
        }
        Ok(())
    }
}

/// Rounded market value, and Unrealized P/L in amount and percent against
/// `cost` when it is in the same currency.
fn figures(exact: Money, cost: Option<Money>) -> (Money, Option<Money>, Option<Decimal>) {
    let market_value = Money::new(round(exact.amount, 2), exact.currency);
    let cost = cost.filter(|c| c.currency == exact.currency);
    let unrealized = cost.map(|c| market_value.amount - c.amount);
    (
        market_value,
        unrealized.map(|u| Money::new(round(u, 2), exact.currency)),
        cost.zip(unrealized)
            .filter(|(c, _)| !c.amount.is_zero())
            .map(|(c, u)| round(u / c.amount * Decimal::ONE_HUNDRED, 2)),
    )
}
