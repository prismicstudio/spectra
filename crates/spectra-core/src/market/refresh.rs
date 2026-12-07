//! Market-data refresh: resolve new ISINs to Listings, choose each
//! Instrument's Listing, fetch the missing daily closes of each Holding
//! over the days it was held (up to today while open) and the missing FX
//! reference rates. Runs in three phases so the network
//! part needs no database: [`Plan`] (read) → [`Plan::fetch`] (providers
//! only) → `apply` (write). [`Plan::fetch`] is the only place providers are
//! called, and Offline Mode yields a plan that fetches nothing.

use std::collections::BTreeMap;
use std::sync::Mutex;

use chrono::NaiveDate;
use rusqlite::{OptionalExtension, Transaction as SqlTransaction, params};
use serde::{Deserialize, Serialize};

use super::fx::{FxPlan, store_rates};
use super::listings::{Candidate, ranked};
use super::{FxRate, ListingCandidate, ListingRef, PriceSeries, ProviderError, Providers, now_utc};
use crate::holdings::{Timeline, ToBase};
use crate::{Currency, HoldingQuery, Result, Spectra, TransactionQuery, TransactionType};

const REFRESHED_ON: &str = "prices_refreshed_on";

/// Input of [`Spectra::refresh_market_data`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefreshRequest {
    /// The local date; prices are fetched up to it, and an automatic
    /// refresh runs at most once per date.
    pub today: NaiveDate,
    /// Manual refresh: run even if one already ran today.
    pub force: bool,
}

impl RefreshRequest {
    /// A request for the machine's local date.
    pub fn now(force: bool) -> Self {
        Self {
            today: chrono::Local::now().date_naive(),
            force,
        }
    }
}

/// What a refresh did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefreshReport {
    /// Nothing done: an automatic refresh already ran today, or Offline Mode.
    pub skipped: bool,
    /// Skipped because Offline Mode is on.
    pub offline: bool,
    /// ISINs resolved to Listings by this refresh.
    pub resolved: Vec<String>,
    /// ISINs no provider knows.
    pub unresolved: Vec<String>,
    /// Daily closes added.
    pub prices_added: usize,
    /// FX reference rates added.
    pub rates_added: usize,
    pub failures: Vec<RefreshFailure>,
}

/// A provider failure; the last known data stays in use.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefreshFailure {
    /// The ISIN, or `TICKER (EXCHANGE)` for a price.
    pub subject: String,
    /// The provider(s) that failed.
    pub source: String,
    pub message: String,
}

impl Spectra {
    /// Builds the facade's market-data providers (default: none).
    pub fn with_providers(mut self, providers: Providers) -> Self {
        self.providers = std::sync::Arc::new(providers);
        self
    }

    /// Uses the keyless providers (ADR 0006) on `http`.
    pub fn configure_providers(&mut self, http: std::sync::Arc<dyn super::HttpClient>) {
        self.providers = std::sync::Arc::new(Providers::keyless(http));
    }

    /// Resolves new ISINs, chooses Listings and fetches missing daily closes
    /// and FX rates. Provider failures are reported, never raised. In
    /// Offline Mode nothing is fetched.
    pub fn refresh_market_data(&self, request: &RefreshRequest) -> Result<RefreshReport> {
        let plan = self.plan_refresh(request)?;
        let fetched = plan.fetch(&self.providers);
        self.apply_refresh(fetched)
    }

    /// [`Spectra::refresh_market_data`] on a shared facade, holding the lock
    /// only while reading and writing the database, not while fetching.
    pub fn refresh_shared(
        spectra: &Mutex<Spectra>,
        request: &RefreshRequest,
    ) -> Result<RefreshReport> {
        let lock = || spectra.lock().unwrap_or_else(|p| p.into_inner());
        let (plan, providers) = {
            let s = lock();
            (s.plan_refresh(request)?, s.providers.clone())
        };
        let fetched = plan.fetch(&providers);
        lock().apply_refresh(fetched)
    }

    /// Sets (or with `None` clears) the Listing override of `isin` on a
    /// shared facade, then refreshes so the chosen Listing's prices are
    /// fetched (see [`Spectra::refresh_shared`]).
    pub fn set_listing_override_shared(
        spectra: &Mutex<Spectra>,
        isin: &str,
        listing: Option<super::ListingId>,
        request: &RefreshRequest,
    ) -> Result<RefreshReport> {
        spectra
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .set_listing_override(isin, listing)?;
        Self::refresh_shared(spectra, request)
    }

    fn plan_refresh(&self, request: &RefreshRequest) -> Result<Plan> {
        if self.settings()?.offline_mode {
            return Ok(Plan {
                today: request.today,
                skipped: true,
                offline: true,
                instruments: Vec::new(),
                fx: None,
            });
        }
        let last: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM market_state WHERE key = ?1",
                [REFRESHED_ON],
                |r| r.get(0),
            )
            .optional()?;
        let skipped = !request.force && last.as_deref() == Some(&request.today.to_string());
        let mut plan = Plan {
            today: request.today,
            skipped,
            offline: false,
            instruments: Vec::new(),
            fx: None,
        };
        if skipped {
            return Ok(plan);
        }

        // First Trade date per ISIN; a Holding's history includes the
        // ISINs it had before ISIN changes.
        let trades = self.list_transactions(&TransactionQuery {
            types: vec![TransactionType::Buy, TransactionType::Sell],
            ..TransactionQuery::default()
        })?;
        let mut first_trades: BTreeMap<String, NaiveDate> = BTreeMap::new();
        for t in trades {
            if let Some(instrument) = &t.instrument {
                let first = first_trades
                    .entry(instrument.isin.clone())
                    .or_insert(t.date);
                *first = (*first).min(t.date);
            }
        }
        let holdings = self.list_holdings(&HoldingQuery {
            account: None,
            include_closed: true,
        })?;
        let rates = self.fx_rates()?;
        let (timeline, _) = self.quantity_timeline(
            None,
            &ToBase {
                currency: self.base_currency()?,
                rates: &rates,
            },
        )?;

        for holding in holdings {
            let isin = holding.instrument.isin;
            let Some(first_trade) = std::iter::once(&isin)
                .chain(&holding.previous_isins)
                .filter_map(|i| first_trades.get(i).copied())
                .min()
            else {
                continue;
            };
            let resolved: Option<Option<i64>> = self
                .conn
                .query_row(
                    "SELECT override_listing_id FROM instruments WHERE isin = ?1",
                    [&isin],
                    |r| r.get(0),
                )
                .optional()?;
            let mut statement = self.conn.prepare_cached(
                "SELECT l.id, l.exchange, l.ticker, l.currency,
                        (SELECT MAX(date) FROM prices p WHERE p.listing_id = l.id),
                        MIN(COALESCE(l.closes_from, '9999-12-31'),
                            COALESCE((SELECT MIN(date) FROM prices p WHERE p.listing_id = l.id),
                                     '9999-12-31')),
                        MAX(COALESCE(l.closes_to, ''),
                            COALESCE((SELECT MAX(date) FROM prices p WHERE p.listing_id = l.id), '')),
                        (SELECT MIN(date) FROM prices p WHERE p.listing_id = l.id),
                        l.price_error
                 FROM listings l WHERE l.isin = ?1",
            )?;
            let listings = statement
                .query_map([&isin], |r| {
                    Ok(Cand {
                        id: Some(r.get(0)?),
                        exchange: r.get(1)?,
                        ticker: r.get(2)?,
                        currency: r
                            .get::<_, Option<String>>(3)?
                            .and_then(|c| Currency::new(&c).ok()),
                        last_price: r.get::<_, Option<String>>(4)?.and_then(|d| d.parse().ok()),
                        covered_from: r.get::<_, String>(5)?.parse().ok(),
                        covered_to: r.get::<_, String>(6)?.parse().ok(),
                        first_price: r.get::<_, Option<String>>(7)?.and_then(|d| d.parse().ok()),
                        unknown: r
                            .get::<_, Option<String>>(8)?
                            .is_some_and(|e| is_not_found(&e)),
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            // A closed Holding needs closes only up to the day it was sold
            // out, for the value history of the days it was held.
            let held_until = holding
                .closed
                .then(|| closed_on(&timeline, &isin).unwrap_or(first_trade));
            plan.instruments.push(Planned {
                held_until,
                isin,
                trade_currency: holding.trading.map(|t| t.average_cost.currency),
                first_trade,
                resolved: resolved.is_some(),
                override_id: resolved.flatten(),
                listings,
            });
        }
        plan.fx = self.plan_fx(request.today)?;
        Ok(plan)
    }

    fn apply_refresh(&self, fetched: Fetched) -> Result<RefreshReport> {
        let mut report = RefreshReport {
            skipped: fetched.skipped,
            offline: fetched.offline,
            failures: fetched.failures,
            ..RefreshReport::default()
        };
        if fetched.skipped {
            return Ok(report);
        }
        let tx = self.conn.unchecked_transaction()?;
        for resolution in &fetched.resolutions {
            store_resolution(&tx, resolution)?;
            report.resolved.push(resolution.isin.clone());
        }
        for (isin, source) in &fetched.not_found {
            tx.execute(
                "INSERT OR IGNORE INTO instruments (isin, source, resolved_at) VALUES (?1, ?2, ?3)",
                params![isin, source, now_utc()],
            )?;
            report.unresolved.push(isin.clone());
        }
        for (isin, exchange, ticker) in &fetched.choices {
            tx.execute(
                "UPDATE instruments SET listing_id =
                   (SELECT id FROM listings WHERE isin = ?1 AND exchange = ?2 AND ticker = ?3)
                 WHERE isin = ?1",
                params![isin, exchange, ticker],
            )?;
        }
        for price in fetched.prices {
            let id: Option<i64> = tx
                .query_row(
                    "SELECT id FROM listings WHERE isin = ?1 AND exchange = ?2 AND ticker = ?3",
                    params![price.isin, price.listing.exchange, price.listing.ticker],
                    |r| r.get(0),
                )
                .optional()?;
            let Some(id) = id else { continue };
            match price.result {
                Ok((series, source)) => {
                    report.prices_added += store_fetched(
                        &tx,
                        id,
                        &series,
                        source,
                        &price.fetched_at,
                        (price.from, price.to),
                        fetched.today,
                    )?;
                }
                Err(message) => {
                    tx.execute(
                        "UPDATE listings SET price_error = ?2 WHERE id = ?1",
                        params![id, message],
                    )?;
                }
            }
        }
        if let Some(rates) = &fetched.rates {
            report.rates_added += store_rates(&tx, &rates.rates, rates.source, &rates.fetched_at)?;
        }
        tx.execute(
            "INSERT INTO market_state (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![REFRESHED_ON, fetched.today.to_string()],
        )?;
        tx.commit()?;
        Ok(report)
    }
}

fn store_resolution(tx: &SqlTransaction<'_>, r: &Resolution) -> Result<()> {
    let asset_type = r.listings.first().map(|l| l.asset_type.as_str());
    tx.execute(
        "INSERT INTO instruments (isin, asset_type, source, resolved_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (isin) DO UPDATE SET asset_type = excluded.asset_type,
           source = excluded.source, resolved_at = excluded.resolved_at",
        params![r.isin, asset_type, r.source, r.fetched_at],
    )?;
    for l in &r.listings {
        tx.execute(
            "INSERT INTO listings (isin, exchange, ticker, name, currency, source, fetched_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT (isin, exchange, ticker) DO UPDATE SET name = excluded.name,
               currency = COALESCE(listings.currency, excluded.currency),
               source = excluded.source, fetched_at = excluded.fetched_at",
            params![
                r.isin,
                l.exchange,
                l.ticker,
                l.name,
                l.currency.map(|c| c.to_string()),
                r.source,
                r.fetched_at
            ],
        )?;
    }
    Ok(())
}

/// Stores the closes a successful fetch of `from..=to` returned and marks
/// the Listing's closes complete over that range (`closes_from`,
/// `closes_to`). Returns the number of dates added.
pub(super) fn store_fetched(
    tx: &SqlTransaction<'_>,
    listing: i64,
    series: &PriceSeries,
    source: &str,
    fetched_at: &str,
    (from, to): (NaiveDate, NaiveDate),
    today: NaiveDate,
) -> Result<usize> {
    let added = store_prices(tx, listing, series, source, fetched_at)?;
    tx.execute(
        "UPDATE listings SET closes_from = MIN(COALESCE(closes_from, ?2), ?2) WHERE id = ?1",
        params![listing, from.to_string()],
    )?;
    // Today's close may not be published yet: count only the days already
    // over as covered.
    let covered_to = to.min(today - chrono::Days::new(1));
    if covered_to >= from {
        tx.execute(
            "UPDATE listings SET closes_to = MAX(COALESCE(closes_to, ?2), ?2) WHERE id = ?1",
            params![listing, covered_to.to_string()],
        )?;
    }
    Ok(added)
}

/// Stores closes and records the Listing's currency as the provider reports
/// it. A close for a date already stored replaces it: a refresh asks again
/// for the latest stored day, whose close may have been a live bar or come
/// from another provider. Returns the number of dates added.
fn store_prices(
    tx: &SqlTransaction<'_>,
    listing: i64,
    series: &PriceSeries,
    source: &str,
    fetched_at: &str,
) -> Result<usize> {
    let currency = series.currency.to_string();
    let mut added = 0;
    for close in &series.closes {
        let row = params![
            listing,
            close.date.to_string(),
            close.close.to_string(),
            currency,
            source,
            fetched_at
        ];
        let replaced = tx.execute(
            "UPDATE prices SET close = ?3, currency = ?4, source = ?5, fetched_at = ?6
             WHERE listing_id = ?1 AND date = ?2",
            row,
        )?;
        if replaced == 0 {
            added += tx.execute(
                "INSERT INTO prices (listing_id, date, close, currency, source, fetched_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                row,
            )?;
        }
    }
    tx.execute(
        "UPDATE listings SET currency = ?2, price_error = NULL WHERE id = ?1",
        params![listing, currency],
    )?;
    Ok(added)
}

/// A stored or newly resolved Listing during the choice.
#[derive(Debug, Clone)]
struct Cand {
    id: Option<i64>,
    exchange: String,
    ticker: String,
    currency: Option<Currency>,
    last_price: Option<NaiveDate>,
    first_price: Option<NaiveDate>,
    /// The last fetch found no closes for it at any source (see
    /// `listings.price_error`); a temporary failure does not count.
    unknown: bool,
    /// The earliest day its stored closes are complete from: the earliest
    /// `from` fetched (see `listings.closes_from`) or stored close.
    covered_from: Option<NaiveDate>,
    /// The latest day its stored closes are complete up to: the latest
    /// past day fetched (see `listings.closes_to`) or stored close.
    covered_to: Option<NaiveDate>,
}

impl Cand {
    /// Whether a stored close may fall within `from..=to`.
    fn has_close_within(&self, from: NaiveDate, to: NaiveDate) -> bool {
        self.first_price
            .zip(self.last_price)
            .is_some_and(|(first, last)| first <= to && last >= from)
    }
}

impl Candidate for Cand {
    fn exchange(&self) -> &str {
        &self.exchange
    }
    fn ticker(&self) -> &str {
        &self.ticker
    }
    fn currency(&self) -> Option<Currency> {
        self.currency
    }
}

struct Planned {
    isin: String,
    trade_currency: Option<Currency>,
    first_trade: NaiveDate,
    /// The day a closed Holding went to zero; `None` while open.
    held_until: Option<NaiveDate>,
    resolved: bool,
    override_id: Option<i64>,
    listings: Vec<Cand>,
}

pub(crate) struct Plan {
    today: NaiveDate,
    skipped: bool,
    offline: bool,
    instruments: Vec<Planned>,
    fx: Option<FxPlan>,
}

struct RatesFetch {
    source: &'static str,
    fetched_at: String,
    rates: Vec<FxRate>,
}

struct Resolution {
    isin: String,
    source: &'static str,
    fetched_at: String,
    listings: Vec<ListingCandidate>,
}

struct PriceFetch {
    /// The first day asked for.
    from: NaiveDate,
    /// The last day asked for.
    to: NaiveDate,
    isin: String,
    listing: ListingRef,
    fetched_at: String,
    /// The closes and their source.
    result: std::result::Result<(PriceSeries, &'static str), String>,
}

pub(crate) struct Fetched {
    today: NaiveDate,
    skipped: bool,
    offline: bool,
    rates: Option<RatesFetch>,
    resolutions: Vec<Resolution>,
    /// (ISIN, sources asked)
    not_found: Vec<(String, String)>,
    /// (ISIN, exchange, ticker) of the automatic choice.
    choices: Vec<(String, String, String)>,
    prices: Vec<PriceFetch>,
    failures: Vec<RefreshFailure>,
}

/// Whether a stored `price_error` (see [`describe`]) says that every source
/// was asked and none knew the Listing.
fn is_not_found(message: &str) -> bool {
    let not_found = format!(": {}", ProviderError::NotFound);
    message.split("; ").all(|part| part.ends_with(&not_found))
}

fn describe(errors: &[(&'static str, ProviderError)]) -> (String, String) {
    let sources = errors
        .iter()
        .map(|(s, _)| *s)
        .collect::<Vec<_>>()
        .join(", ");
    let messages = errors
        .iter()
        .map(|(s, e)| format!("{s}: {e}"))
        .collect::<Vec<_>>()
        .join("; ");
    (sources, messages)
}

impl Plan {
    /// Talks to the providers; touches no database.
    pub(crate) fn fetch(self, providers: &Providers) -> Fetched {
        let mut fetched = Fetched {
            today: self.today,
            skipped: self.skipped,
            offline: self.offline,
            rates: None,
            resolutions: Vec::new(),
            not_found: Vec::new(),
            choices: Vec::new(),
            prices: Vec::new(),
            failures: Vec::new(),
        };
        if self.skipped {
            return fetched;
        }
        let mut new_listings = resolve(&self, providers, &mut fetched);
        if let Some(fx) = &self.fx {
            fetch_rates(fx, self.today, providers, &mut fetched);
        }

        for planned in self.instruments {
            let mut candidates = planned.listings;
            for l in new_listings.remove(&planned.isin).unwrap_or_default() {
                match candidates
                    .iter_mut()
                    .find(|c| c.exchange == l.exchange && c.ticker == l.ticker)
                {
                    Some(c) => c.currency = c.currency.or(l.currency),
                    None => candidates.push(Cand {
                        id: None,
                        exchange: l.exchange,
                        ticker: l.ticker,
                        currency: l.currency,
                        last_price: None,
                        first_price: None,
                        unknown: false,
                        covered_from: None,
                        covered_to: None,
                    }),
                }
            }
            let mut ranking = ranked(&planned.isin, planned.trade_currency, &candidates);
            // Listings no source had closes for go last, so the choice does
            // not flip back to one already known not to have prices.
            ranking.sort_by_key(|&i| candidates[i].unknown);
            let overridden = planned
                .override_id
                .and_then(|id| candidates.iter().position(|c| c.id == Some(id)));
            // An override is priced as chosen; the automatic choice falls
            // back to the next candidate when the provider does not know it.
            let mut attempts = overridden.map_or_else(|| ranking.clone(), |i| vec![i]);
            // A closed Holding's closes will not appear later: once a Listing
            // is known to have none, it is not asked again.
            if planned.held_until.is_some() && overridden.is_none() {
                attempts.retain(|&i| !candidates[i].unknown);
            }
            let mut chosen = ranking.first().copied();
            if !providers.prices.is_empty() {
                let to = planned.held_until.map_or(self.today, |d| d.min(self.today));
                let closed = planned.held_until.is_some();
                for (n, &i) in attempts.iter().enumerate() {
                    let last_attempt = n + 1 == attempts.len();
                    let listing = &candidates[i];
                    let reference = ListingRef {
                        exchange: listing.exchange.clone(),
                        ticker: listing.ticker.clone(),
                    };
                    let mut unknown = false;
                    let proven = listing.has_close_within(planned.first_trade, to);
                    for (from, to) in missing_ranges(listing, planned.first_trade, to, closed) {
                        let result = providers
                            .prices
                            .first(|p| p.daily_closes(&reference, from, to))
                            .and_then(|(series, source)| {
                                // Not a single close over a week held, from a
                                // Listing without closes in that time: the
                                // source has no history for it (Yahoo knows
                                // some symbols for a few recent days only).
                                if !proven
                                    && series.closes.is_empty()
                                    && (to - from).num_days() >= 7
                                {
                                    Err(vec![(source, ProviderError::NotFound)])
                                } else {
                                    Ok((series, source))
                                }
                            })
                            .map_err(|errors| {
                                unknown = errors.iter().all(|(_, e)| *e == ProviderError::NotFound);
                                let (source, message) = describe(&errors);
                                if !unknown || last_attempt {
                                    fetched.failures.push(RefreshFailure {
                                        subject: format!(
                                            "{} ({})",
                                            reference.ticker, reference.exchange
                                        ),
                                        source,
                                        message: message.clone(),
                                    });
                                }
                                message
                            });
                        let failed = result.is_err();
                        fetched.prices.push(PriceFetch {
                            from,
                            to,
                            isin: planned.isin.clone(),
                            listing: reference.clone(),
                            fetched_at: now_utc(),
                            result,
                        });
                        if failed && unknown {
                            break;
                        }
                    }
                    if !unknown {
                        if overridden.is_none() {
                            chosen = Some(i);
                        }
                        break;
                    }
                }
            }
            if let Some(i) = chosen {
                fetched.choices.push((
                    planned.isin.clone(),
                    candidates[i].exchange.clone(),
                    candidates[i].ticker.clone(),
                ));
            }
        }
        fetched
    }
}

/// The date ranges of `listing`'s closes to fetch for a Holding held from
/// `first_trade` up to `to`: after its latest stored close, and before the
/// day its closes are covered from, as an Import may add Trades older than
/// the closes stored so far (e.g. of another Account). A `closed` Holding
/// counts the days fetched without a close (a sale on a holiday) as
/// covered; an open one asks again from its latest stored close on, as the
/// closes of the latest days may not be published yet and the latest one
/// may be a live bar of a session still trading (Yahoo serves one) or a
/// close from a provider no longer asked first.
fn missing_ranges(
    listing: &Cand,
    first_trade: NaiveDate,
    to: NaiveDate,
    closed: bool,
) -> Vec<(NaiveDate, NaiveDate)> {
    // Coverage without a single stored close in the days held (e.g. a full
    // history the source served only a few recent days of) is not trusted.
    let has_close_held = listing.has_close_within(first_trade, to);
    let covered_to = if closed {
        listing.covered_to
    } else {
        listing.last_price.map(|d| d - chrono::Days::new(1))
    };
    let ranges = match (listing.covered_from, covered_to) {
        (Some(covered), Some(last)) if has_close_held => vec![
            (first_trade, to.min(covered - chrono::Days::new(1))),
            (first_trade.max(last + chrono::Days::new(1)), to),
        ],
        _ => vec![(first_trade, to)],
    };
    ranges.into_iter().filter(|(from, to)| from <= to).collect()
}

/// The last day `isin` went from held to not held (Portfolio-wide).
fn closed_on(timeline: &Timeline, isin: &str) -> Option<NaiveDate> {
    let mut held = false;
    let mut closed = None;
    for (day, quantities) in timeline {
        let now = quantities.contains_key(isin);
        if held && !now {
            closed = Some(*day);
        }
        held = now;
    }
    closed
}

/// Resolves the plan's unresolved ISINs through the resolver chain; each
/// provider gets the ISINs the previous ones could not answer.
fn resolve(
    plan: &Plan,
    providers: &Providers,
    fetched: &mut Fetched,
) -> BTreeMap<String, Vec<ListingCandidate>> {
    let mut remaining: Vec<String> = plan
        .instruments
        .iter()
        .filter(|p| !p.resolved)
        .map(|p| p.isin.clone())
        .collect();
    let mut errors: BTreeMap<String, Vec<(&'static str, ProviderError)>> = BTreeMap::new();
    let mut found = BTreeMap::new();
    for slot in providers.resolvers.slots() {
        if remaining.is_empty() {
            break;
        }
        let results = slot.provider.resolve(&remaining);
        let fetched_at = now_utc();
        let mut still = Vec::new();
        for (isin, result) in remaining.into_iter().zip(results) {
            match result {
                Ok(listings) => {
                    found.insert(isin.clone(), listings.clone());
                    fetched.resolutions.push(Resolution {
                        isin,
                        source: slot.source,
                        fetched_at: fetched_at.clone(),
                        listings,
                    });
                }
                Err(error) => {
                    errors
                        .entry(isin.clone())
                        .or_default()
                        .push((slot.source, error));
                    still.push(isin);
                }
            }
        }
        remaining = still;
    }
    for isin in remaining {
        let Some(errors) = errors.remove(&isin) else {
            continue; // no resolver asked
        };
        let (source, message) = describe(&errors);
        if errors.iter().all(|(_, e)| *e == ProviderError::NotFound) {
            fetched.not_found.push((isin, source));
        } else {
            fetched.failures.push(RefreshFailure {
                subject: isin,
                source,
                message,
            });
        }
    }
    found
}

/// Fetches the planned FX rates through the FX chain.
fn fetch_rates(plan: &FxPlan, today: NaiveDate, providers: &Providers, fetched: &mut Fetched) {
    if providers.fx.is_empty() {
        return;
    }
    match providers
        .fx
        .first(|p| p.euro_rates(&plan.currencies, plan.from, today))
    {
        Ok((rates, source)) => {
            fetched.rates = Some(RatesFetch {
                source,
                fetched_at: now_utc(),
                rates,
            });
        }
        Err(errors) => {
            let (source, message) = describe(&errors);
            fetched.failures.push(RefreshFailure {
                subject: "FX rates".into(),
                source,
                message,
            });
        }
    }
}
