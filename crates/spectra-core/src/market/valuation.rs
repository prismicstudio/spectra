//! Holding valuation in the trading currency: quantity × latest close of
//! the chosen Listing, with Unrealized P/L against the trading-currency cost
//! and the weight in the listed Holdings.

use rusqlite::OptionalExtension;
use rust_decimal::RoundingStrategy;
use serde::Serialize;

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
    /// Share of the listed Holdings' market value, in percent (2 decimals);
    /// `None` while their prices are in several currencies (needs FX).
    #[serde(with = "rust_decimal::serde::str_option")]
    pub weight: Option<Decimal>,
}

fn round(amount: Decimal, dp: u32) -> Decimal {
    amount
        .round_dp_with_strategy(dp, RoundingStrategy::MidpointAwayFromZero)
        .normalize()
}

impl Spectra {
    /// Fills in [`Holding::valuation`] for open Holdings with a known price.
    pub(crate) fn value_holdings(&self, holdings: &mut [Holding]) -> Result<()> {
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
            let market_value = Money::new(round(holding.quantity * close, 2), currency);
            let cost = holding
                .trading
                .as_ref()
                .map(|t| t.cost_value)
                .filter(|c| c.currency == currency);
            let unrealized = cost.map(|c| market_value.amount - c.amount);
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
                unrealized_pl: unrealized.map(|u| Money::new(round(u, 2), currency)),
                unrealized_pl_pct: cost
                    .zip(unrealized)
                    .filter(|(c, _)| !c.amount.is_zero())
                    .map(|(c, u)| round(u / c.amount * Decimal::ONE_HUNDRED, 2)),
                weight: None,
            });
        }

        let values: Vec<Money> = holdings
            .iter()
            .filter_map(|h| Some(h.valuation.as_ref()?.market_value))
            .collect();
        let single_currency = values.windows(2).all(|w| w[0].currency == w[1].currency);
        let total: Decimal = values.iter().map(|m| m.amount).sum();
        if single_currency && !total.is_zero() {
            for v in holdings.iter_mut().filter_map(|h| h.valuation.as_mut()) {
                v.weight = Some(round(
                    v.market_value.amount / total * Decimal::ONE_HUNDRED,
                    2,
                ));
            }
        }
        Ok(())
    }
}
