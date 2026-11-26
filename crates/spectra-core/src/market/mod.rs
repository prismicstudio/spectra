//! Market data: Listing resolution and prices from swappable providers
//! (ADR 0006, `docs/research/market-data-sources.md`).
//!
//! Providers implement [`ListingResolver`] or [`PriceProvider`] and talk to
//! the network only through an injected [`HttpClient`]. A [`Providers`] set
//! holds them in fallback order; the facade is built with one
//! ([`crate::Spectra::with_providers`]) and uses it in
//! [`crate::Spectra::refresh_market_data`]. Everything fetched is cached in
//! SQLite with its source and fetch time.

mod chain;
mod eodhd;
mod exchanges;
pub mod fake;
pub mod http;
mod listings;
mod openfigi;
mod rate_limit;
mod refresh;
mod settings;
mod valuation;
mod yahoo;

use std::sync::Arc;
use std::time::Duration;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::{Currency, Decimal};

pub use eodhd::Eodhd;
pub use http::{HttpClient, HttpRequest, HttpResponse, Method, TransportError, UreqClient};
pub use listings::{Listing, ListingId};
pub use openfigi::OpenFigi;
pub use refresh::{RefreshFailure, RefreshReport, RefreshRequest};
pub use settings::{MarketSettings, PriceProviderOrder};
pub use valuation::{PriceQuote, Valuation};
pub use yahoo::Yahoo;

use chain::Chain;

/// Why a provider could not answer. The chain falls through to the next
/// provider on every variant; [`ProviderError::Auth`] also disables the
/// provider for the rest of the session.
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

/// Supplies daily closing prices for a Listing.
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

/// The market-data providers the facade uses, each kind in fallback order.
#[derive(Default)]
pub struct Providers {
    pub(crate) resolvers: Chain<dyn ListingResolver>,
    pub(crate) prices: Chain<dyn PriceProvider>,
}

impl Providers {
    /// No providers: a refresh resolves and prices nothing.
    pub fn none() -> Self {
        Self::default()
    }

    /// The keyless defaults (ADR 0006): OpenFIGI for Listings, Yahoo for prices.
    pub fn keyless(http: Arc<dyn HttpClient>) -> Self {
        Self::none()
            .with_resolver(Arc::new(OpenFigi::new(http.clone())))
            .with_prices(Arc::new(Yahoo::new(http)))
    }

    /// Appends a Listing resolver, tried after those already added.
    pub fn with_resolver(mut self, resolver: Arc<dyn ListingResolver>) -> Self {
        let source = resolver.source();
        self.resolvers.push(resolver, source);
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
