//! A Listing's price history for the Holding price chart. Closes from before
//! an Instrument was held are fetched once, from the history provider only
//! (Yahoo, back as far as it goes), when the Holding page asks for them; they
//! are stored with every other close. The chart reads them split-adjusted as
//! of today.

use std::sync::Mutex;

use chrono::{Days, NaiveDate};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;

use super::refresh::store_fetched;
use super::{ListingRef, now_utc};
use crate::holdings::ToBase;
use crate::{Currency, Decimal, Error, HoldingQuery, Result, Spectra};

/// The first day asked for when fetching a Listing's full history, as
/// yfinance does for its maximum period.
const HISTORY_START: NaiveDate = NaiveDate::from_ymd_opt(1900, 1, 1).expect("valid date");

/// One close of [`PriceHistory`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PricePoint {
    pub date: NaiveDate,
    /// Split-adjusted as of today, in the Listing's currency.
    #[serde(with = "rust_decimal::serde::str")]
    pub close: Decimal,
}

/// The stored closes of an Instrument's chosen Listing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PriceHistory {
    /// The chosen Listing (OpenFIGI exchange code and ticker); `None` while
    /// the Instrument has none.
    pub exchange: Option<String>,
    pub ticker: Option<String>,
    pub currency: Option<Currency>,
    /// Oldest first.
    pub closes: Vec<PricePoint>,
    /// Whether the history before the Instrument was held has been fetched.
    pub complete: bool,
}

/// What [`Spectra::fetch_price_history_shared`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryFetch {
    /// Nothing asked: Offline Mode is on.
    pub offline: bool,
    /// Closes added.
    pub added: usize,
    /// Why the history provider could not answer; stored closes stay.
    pub failure: Option<String>,
}

/// The chosen Listing of an ISIN and how far its closes are complete.
struct Chosen {
    id: i64,
    listing: ListingRef,
    closes_from: Option<NaiveDate>,
    closes_to: Option<NaiveDate>,
    last_close: Option<NaiveDate>,
}

impl Spectra {
    fn chosen_listing(&self, isin: &str) -> Result<Option<Chosen>> {
        Ok(self
            .conn
            .query_row(
                "SELECT l.id, l.exchange, l.ticker, l.closes_from, l.closes_to,
                        (SELECT MAX(date) FROM prices p WHERE p.listing_id = l.id)
                 FROM instruments i
                 JOIN listings l ON l.id = COALESCE(i.override_listing_id, i.listing_id)
                 WHERE i.isin = ?1",
                [isin],
                |r| {
                    let date = |text: Option<String>| text.and_then(|t| t.parse().ok());
                    Ok(Chosen {
                        id: r.get(0)?,
                        listing: ListingRef {
                            exchange: r.get(1)?,
                            ticker: r.get(2)?,
                        },
                        closes_from: date(r.get(3)?),
                        closes_to: date(r.get(4)?),
                        last_close: date(r.get(5)?),
                    })
                },
            )
            .optional()?)
    }

    /// The stored closes of `isin`'s chosen Listing, split-adjusted as of
    /// `today`: a close fetched before a later split of the Instrument (as
    /// booked by a Corporate Action) is divided by its ratio.
    pub fn price_history(&self, isin: &str, today: NaiveDate) -> Result<PriceHistory> {
        let Some(chosen) = self.chosen_listing(isin)? else {
            return Ok(PriceHistory {
                exchange: None,
                ticker: None,
                currency: None,
                closes: Vec::new(),
                complete: false,
            });
        };
        let holding = self
            .list_holdings(&HoldingQuery {
                account: None,
                include_closed: true,
            })?
            .into_iter()
            .find(|h| h.instrument.isin == isin);
        let isins: Vec<String> = std::iter::once(isin.to_string())
            .chain(holding.into_iter().flat_map(|h| h.previous_isins))
            .collect();
        let rates = self.fx_rates()?;
        let (_, splits) = self.quantity_timeline(
            None,
            &ToBase {
                currency: self.base_currency()?,
                rates: &rates,
            },
        )?;
        let splits: Vec<_> = splits
            .into_iter()
            .filter(|s| isins.contains(&s.isin) && s.date <= today)
            .collect();

        let mut statement = self.conn.prepare_cached(
            "SELECT date, close, currency, substr(fetched_at, 1, 10)
             FROM prices WHERE listing_id = ?1 ORDER BY date",
        )?;
        let mut currency = None;
        let mut closes = Vec::new();
        let rows = statement.query_map([chosen.id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?;
        for row in rows {
            let (date, close, code, fetched_on) = row?;
            let (Ok(date), Ok(mut close), Ok(fetched_on)) = (
                date.parse::<NaiveDate>(),
                close.parse::<Decimal>(),
                fetched_on.parse::<NaiveDate>(),
            ) else {
                continue;
            };
            for split in &splits {
                if date < split.date && fetched_on < split.date {
                    close /= split.ratio;
                }
            }
            currency = Currency::new(&code).ok().or(currency);
            closes.push(PricePoint {
                date,
                close: close.normalize(),
            });
        }
        Ok(PriceHistory {
            exchange: Some(chosen.listing.exchange),
            ticker: Some(chosen.listing.ticker),
            currency,
            closes,
            complete: chosen.closes_from.is_some_and(|d| d <= HISTORY_START),
        })
    }

    /// Makes `isin`'s chosen Listing's closes complete for its price chart
    /// on a shared facade: once, its whole history from the history
    /// provider; after that, the days missing up to `today` (a closed
    /// Holding is no longer refreshed). Holds the lock only while reading
    /// and writing the database. In Offline Mode nothing is asked.
    pub fn fetch_price_history_shared(
        spectra: &Mutex<Spectra>,
        isin: &str,
        today: NaiveDate,
    ) -> Result<HistoryFetch> {
        let lock = || spectra.lock().unwrap_or_else(|p| p.into_inner());
        let (chosen, provider) = {
            let s = lock();
            if s.settings()?.offline_mode {
                return Ok(HistoryFetch {
                    offline: true,
                    ..HistoryFetch::default()
                });
            }
            let Some(provider) = s.providers.history.clone() else {
                return Ok(HistoryFetch::default());
            };
            let Some(chosen) = s.chosen_listing(isin)? else {
                return Ok(HistoryFetch::default());
            };
            (chosen, provider)
        };
        let yesterday = today - Days::new(1);
        let from = if chosen.closes_from.is_none_or(|d| d > HISTORY_START) {
            HISTORY_START
        } else if chosen.closes_to.is_none_or(|d| d < yesterday)
            && chosen.last_close.is_none_or(|d| d < yesterday)
        {
            chosen.last_close.unwrap_or(HISTORY_START)
        } else {
            return Ok(HistoryFetch::default());
        };

        let result = provider.daily_closes(&chosen.listing, from, today);
        let fetched_at = now_utc();
        match result {
            Ok(series) => {
                let s = lock();
                let tx = s.conn.unchecked_transaction()?;
                // The Listing may have been deleted meanwhile (delete all).
                let exists: bool = tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM listings WHERE id = ?1)",
                    params![chosen.id],
                    |r| r.get(0),
                )?;
                if !exists {
                    return Err(Error::NotFound("Listing"));
                }
                let added = store_fetched(
                    &tx,
                    chosen.id,
                    &series,
                    provider.source(),
                    &fetched_at,
                    (from, today),
                    today,
                )?;
                tx.commit()?;
                Ok(HistoryFetch {
                    added,
                    ..HistoryFetch::default()
                })
            }
            Err(error) => Ok(HistoryFetch {
                failure: Some(format!("{}: {error}", provider.source())),
                ..HistoryFetch::default()
            }),
        }
    }
}
