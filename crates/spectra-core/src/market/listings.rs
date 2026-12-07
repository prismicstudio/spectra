//! Stored Listings and the Listing choice: (1) the currency of the
//! Instrument's Trades, (2) the home exchange of the ISIN's country,
//! (3) the preferred exchange (see [`exchanges::EXCHANGES`]), then a stable
//! tiebreak. A user override always wins; when the choice has no prices,
//! the next in [`ranked`] order is tried.

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::{AssetType, exchanges};
use crate::{Currency, Error, Result, Spectra};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ListingId(pub i64);

/// View model of a Listing of an Instrument.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    pub id: ListingId,
    pub isin: String,
    /// OpenFIGI exchange code (e.g. `NA`).
    pub exchange: String,
    pub ticker: String,
    pub name: Option<String>,
    /// Trading currency, once known.
    pub currency: Option<Currency>,
    pub asset_type: AssetType,
    /// The Listing used to price the Instrument.
    pub chosen: bool,
    /// Chosen by the user rather than automatically.
    pub overridden: bool,
}

impl Spectra {
    /// Candidate Listings of an Instrument, ordered by exchange and ticker.
    /// Empty until a refresh resolved the ISIN.
    pub fn listings(&self, isin: &str) -> Result<Vec<Listing>> {
        let mut statement = self.conn.prepare(
            "SELECT l.id, l.exchange, l.ticker, l.name, l.currency, i.asset_type,
                    COALESCE(i.override_listing_id, i.listing_id) = l.id,
                    i.override_listing_id = l.id
             FROM listings l JOIN instruments i ON i.isin = l.isin
             WHERE l.isin = ?1
             ORDER BY l.exchange, l.ticker",
        )?;
        let listings = statement
            .query_map([isin], |row| {
                Ok(Listing {
                    id: ListingId(row.get(0)?),
                    isin: isin.to_string(),
                    exchange: row.get(1)?,
                    ticker: row.get(2)?,
                    name: row.get(3)?,
                    currency: row
                        .get::<_, Option<String>>(4)?
                        .and_then(|c| Currency::new(&c).ok()),
                    asset_type: AssetType::parse(
                        row.get::<_, Option<String>>(5)?
                            .as_deref()
                            .unwrap_or_default(),
                    ),
                    chosen: row.get::<_, Option<bool>>(6)?.unwrap_or(false),
                    overridden: row.get::<_, Option<bool>>(7)?.unwrap_or(false),
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(listings)
    }

    /// Prices the Instrument from `listing` from now on (`None` returns to
    /// the automatic choice). Refreshes never change this.
    pub fn set_listing_override(&self, isin: &str, listing: Option<ListingId>) -> Result<()> {
        if let Some(ListingId(id)) = listing {
            let owner: Option<String> = self
                .conn
                .query_row("SELECT isin FROM listings WHERE id = ?1", [id], |r| {
                    r.get(0)
                })
                .optional()?;
            if owner.as_deref() != Some(isin) {
                return Err(Error::Invalid(format!("not a Listing of {isin}")));
            }
        }
        let updated = self.conn.execute(
            "UPDATE instruments SET override_listing_id = ?2 WHERE isin = ?1",
            params![isin, listing.map(|l| l.0)],
        )?;
        if updated == 0 {
            return Err(Error::NotFound("Instrument"));
        }
        Ok(())
    }
}

/// What the choice needs to know about a candidate.
pub(crate) trait Candidate {
    fn exchange(&self) -> &str;
    fn ticker(&self) -> &str;
    fn currency(&self) -> Option<Currency>;
}

/// Index of the automatically chosen Listing, `None` without candidates.
pub(crate) fn choose<C: Candidate>(
    isin: &str,
    trade_currency: Option<Currency>,
    candidates: &[C],
) -> Option<usize> {
    let all: Vec<usize> = (0..candidates.len()).collect();
    let pick = |keep: &dyn Fn(&C) -> bool| -> Vec<usize> {
        all.iter()
            .copied()
            .filter(|&i| keep(&candidates[i]))
            .collect()
    };
    // (1) Same currency as the Trades; else venues of unknown currency
    // (they may quote it); else any.
    let mut pool = match trade_currency {
        Some(currency) => {
            let same = pick(&|c| c.currency() == Some(currency));
            let unknown = pick(&|c| c.currency().is_none());
            if !same.is_empty() {
                same
            } else if !unknown.is_empty() {
                unknown
            } else {
                all.clone()
            }
        }
        None => all.clone(),
    };
    // (2) Home exchange of the ISIN's country, in preference order.
    if let Some(home) = exchanges::home_exchanges(isin)
        .iter()
        .map(|code| pick(&|c| c.exchange() == *code))
        .map(|home| {
            home.into_iter()
                .filter(|i| pool.contains(i))
                .collect::<Vec<_>>()
        })
        .find(|home| !home.is_empty())
    {
        pool = home;
    }
    // (3) Preferred exchange, then a stable tiebreak.
    pool.into_iter().min_by_key(|&i| tiebreak(&candidates[i]))
}

fn tiebreak<C: Candidate>(c: &C) -> (usize, &str, &str) {
    (
        exchanges::preference(c.exchange()),
        c.exchange(),
        c.ticker(),
    )
}

/// Every candidate, the automatic choice first and the others in the order
/// to fall back to when a Listing turns out to have no prices.
pub(crate) fn ranked<C: Candidate>(
    isin: &str,
    trade_currency: Option<Currency>,
    candidates: &[C],
) -> Vec<usize> {
    let mut rest: Vec<&C> = candidates.iter().collect();
    let mut order = Vec::new();
    while let Some(pick) = choose(isin, trade_currency, &rest) {
        let picked = rest.remove(pick);
        order.push(
            candidates
                .iter()
                .position(|c| std::ptr::eq(c, picked))
                .expect("a candidate"),
        );
    }
    order
}

impl<C: Candidate> Candidate for &C {
    fn exchange(&self) -> &str {
        (*self).exchange()
    }
    fn ticker(&self) -> &str {
        (*self).ticker()
    }
    fn currency(&self) -> Option<Currency> {
        (*self).currency()
    }
}
