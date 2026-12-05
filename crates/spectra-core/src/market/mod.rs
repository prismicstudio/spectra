//! Market data: Listing resolution, prices and FX rates from swappable providers
//! (ADR 0006, `docs/research/market-data-sources.md`).
//!
//! Providers implement [`ListingResolver`], [`PriceProvider`] or
//! [`FxProvider`] and talk to
//! the network only through an injected [`HttpClient`]. A [`Providers`] set
//! holds them in fallback order; the facade is built with one
//! ([`crate::Spectra::with_providers`]) and uses it in
//! [`crate::Spectra::refresh_market_data`]. Everything fetched is cached in
//! SQLite with its source and fetch time. In Offline Mode a refresh calls
//! no provider at all.

mod chain;
mod ecb;
mod exchanges;
pub mod fake;
mod frankfurter;
mod fx;
mod history;
pub mod http;
mod listings;
mod openfigi;
mod rate_limit;
mod refresh;
mod valuation;
mod yahoo;

use std::sync::Arc;
use std::time::Duration;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::{Currency, Decimal};

pub use ecb::Ecb;
pub use frankfurter::Frankfurter;
pub use fx::{FxQuote, FxRates};
pub use history::{HistoryFetch, PriceHistory, PricePoint};
pub use http::{HttpClient, HttpRequest, HttpResponse, Method, TransportError, UreqClient};
pub use listings::{Listing, ListingId};
pub use openfigi::OpenFigi;
pub use refresh::{RefreshFailure, RefreshReport, RefreshRequest};
pub use valuation::{BaseValuation, PriceQuote, Valuation};
pub use yahoo::Yahoo;

use chain::Chain;

/// Why a provider could not answer. The chain falls through to the next
/// provider on every variant.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProviderError {
    #[error("rate limited")]
    RateLimited { retry_after: Option<Duration> },
    #[error("not found")]
    NotFound,
    #[error("authentication failed")]
    Auth,
    #[error("unavailable: {0}")]
    Unavailable(String),
    #[error("unexpected response: {0}")]
    Parse(String),
}

/// Broad kind of an Instrument, from the Listing resolver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AssetType {
    Stock,
    Etf,
    Fund,
    Bond,
    Other,
}

impl AssetType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stock => "stock",
            Self::Etf => "etf",
            Self::Fund => "fund",
            Self::Bond => "bond",
            Self::Other => "other",
        }
    }

    pub(crate) fn parse(s: &str) -> Self {
        match s {
            "stock" => Self::Stock,
            "etf" => Self::Etf,
            "fund" => Self::Fund,
            "bond" => Self::Bond,
            _ => Self::Other,
        }
    }
}

/// A Listing as a resolver reports it, before it is stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListingCandidate {
    /// OpenFIGI exchange code (e.g. `NA` for Euronext Amsterdam).
    pub exchange: String,
    pub ticker: String,
    pub name: Option<String>,
    /// Trading currency, when the venue implies one.
    pub currency: Option<Currency>,
    pub asset_type: AssetType,
}

/// Resolves ISINs to the Listings an Instrument trades on.
pub trait ListingResolver: Send + Sync {
    /// Short name shown as the data source (e.g. `OpenFIGI`).
    fn source(&self) -> &'static str;
    /// One result per ISIN, in order. A whole-batch failure repeats the
    /// error for every ISIN.
    fn resolve(&self, isins: &[String]) -> Vec<Result<Vec<ListingCandidate>, ProviderError>>;
}

/// The exchange and ticker a price provider is asked about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListingRef {
    pub exchange: String,
    pub ticker: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DailyClose {
    pub date: NaiveDate,
    pub close: Decimal,
}

/// Daily closes of one Listing, oldest first, in `currency` (major units:
/// pence are converted to pounds).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PriceSeries {
    pub currency: Currency,
    pub closes: Vec<DailyClose>,
}

/// Supplies daily closing prices for a Listing. Closes before a stock split
/// come divided by its ratio, as of when they were fetched (as Yahoo's do).
pub trait PriceProvider: Send + Sync {
    fn source(&self) -> &'static str;
    /// Closes for the trading days in `from..=to` (exchange-local dates).
    fn daily_closes(
        &self,
        listing: &ListingRef,
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<PriceSeries, ProviderError>;
    /// The most recent close on or before `today`.
    fn latest_close(
        &self,
        listing: &ListingRef,
        today: NaiveDate,
    ) -> Result<(Currency, DailyClose), ProviderError> {
        let series = self.daily_closes(listing, today - chrono::Days::new(14), today)?;
        let last = series.closes.last().ok_or(ProviderError::NotFound)?;
        Ok((series.currency, *last))
    }
}

/// A euro reference rate: units of `currency` per 1 EUR on `date`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FxRate {
    pub date: NaiveDate,
    pub currency: Currency,
    pub rate: Decimal,
}

/// Supplies euro reference rates; any cross rate goes through the euro.
pub trait FxProvider: Send + Sync {
    fn source(&self) -> &'static str;
    /// Rates for `currencies` (the euro itself is skipped) on the
    /// publication days in `from..=to`, oldest first.
    fn euro_rates(
        &self,
        currencies: &[Currency],
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<Vec<FxRate>, ProviderError>;
}

/// The market-data providers the facade uses, each kind in fallback order.
#[derive(Default)]
pub struct Providers {
    pub(crate) resolvers: Chain<dyn ListingResolver>,
    pub(crate) prices: Chain<dyn PriceProvider>,
    pub(crate) fx: Chain<dyn FxProvider>,
    /// The one provider asked for a Listing's history before it was held
    /// (Yahoo; no fallback).
    pub(crate) history: Option<Arc<dyn PriceProvider>>,
}

impl Providers {
    /// No providers: a refresh resolves and prices nothing.
    pub fn none() -> Self {
        Self::default()
    }

    /// The keyless defaults (ADR 0006): OpenFIGI for Listings, Yahoo for
    /// prices and price history, ECB reference rates for FX with Frankfurter
    /// as fallback.
    pub fn keyless(http: Arc<dyn HttpClient>) -> Self {
        let yahoo = Arc::new(Yahoo::new(http.clone()));
        Self::none()
            .with_resolver(Arc::new(OpenFigi::new(http.clone())))
            .with_prices(yahoo.clone())
            .with_history(yahoo)
            .with_fx(Arc::new(Ecb::new(http.clone())))
            .with_fx(Arc::new(Frankfurter::new(http)))
    }

    /// Appends an FX provider, tried after those already added.
    pub fn with_fx(mut self, provider: Arc<dyn FxProvider>) -> Self {
        let source = provider.source();
        self.fx.push(provider, source);
        self
    }

    /// Appends a Listing resolver, tried after those already added.
    pub fn with_resolver(mut self, resolver: Arc<dyn ListingResolver>) -> Self {
        let source = resolver.source();
        self.resolvers.push(resolver, source);
        self
    }

    /// Sets the provider of price history (replacing any set before).
    pub fn with_history(mut self, provider: Arc<dyn PriceProvider>) -> Self {
        self.history = Some(provider);
        self
    }

    /// Appends a price provider, tried after those already added.
    pub fn with_prices(mut self, provider: Arc<dyn PriceProvider>) -> Self {
        let source = provider.source();
        self.prices.push(provider, source);
        self
    }
}

/// Source and time of a cached result.
pub(crate) fn now_utc() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}
