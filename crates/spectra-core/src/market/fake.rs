//! Deterministic stand-ins for tests: in-memory providers (Seam A) and an
//! HTTP client that replays recorded responses (Seam B). No network.

use std::collections::BTreeMap;
use std::sync::Mutex;

use chrono::NaiveDate;

use super::http::{HttpClient, HttpRequest, HttpResponse, TransportError};
use super::{
    DailyClose, FxProvider, FxRate, ListingCandidate, ListingRef, ListingResolver, PriceProvider,
    PriceSeries, ProviderError,
};
use crate::{Currency, Decimal};

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// Replays canned responses in order (the last one repeats) and records
/// every request it was sent.
#[derive(Default)]
pub struct RecordedHttp {
    responses: Mutex<Vec<Result<HttpResponse, TransportError>>>,
    requests: Mutex<Vec<HttpRequest>>,
}

impl RecordedHttp {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn respond(self, status: u16, body: impl AsRef<[u8]>) -> Self {
        self.respond_with_headers(status, &[], body)
    }

    pub fn respond_with_headers(
        self,
        status: u16,
        headers: &[(&str, &str)],
        body: impl AsRef<[u8]>,
    ) -> Self {
        lock(&self.responses).push(Ok(HttpResponse {
            status,
            headers: headers
                .iter()
                .map(|(n, v)| (n.to_string(), v.to_string()))
                .collect(),
            body: body.as_ref().to_vec(),
        }));
        self
    }

    /// A transport failure (no response at all).
    pub fn fail(self, message: &str) -> Self {
        lock(&self.responses).push(Err(TransportError(message.into())));
        self
    }

    pub fn requests(&self) -> Vec<HttpRequest> {
        lock(&self.requests).clone()
    }
}

impl HttpClient for RecordedHttp {
    fn send(&self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
        lock(&self.requests).push(request);
        let mut responses = lock(&self.responses);
        match responses.len() {
            0 => Err(TransportError("no recorded response".into())),
            1 => responses[0].clone(),
            _ => responses.remove(0),
        }
    }
}

/// A Listing resolver answering from a fixed table; unknown ISINs are
/// NotFound. Records each batch it is asked.
pub struct FakeResolver {
    source: &'static str,
    listings: Mutex<BTreeMap<String, Result<Vec<ListingCandidate>, ProviderError>>>,
    calls: Mutex<Vec<Vec<String>>>,
}

impl FakeResolver {
    pub fn new(source: &'static str) -> Self {
        Self {
            source,
            listings: Mutex::default(),
            calls: Mutex::default(),
        }
    }

    pub fn with(self, isin: &str, listings: Vec<ListingCandidate>) -> Self {
        self.set(isin, Ok(listings));
        self
    }

    pub fn set(&self, isin: &str, result: Result<Vec<ListingCandidate>, ProviderError>) {
        lock(&self.listings).insert(isin.into(), result);
    }

    pub fn calls(&self) -> Vec<Vec<String>> {
        lock(&self.calls).clone()
    }
}

impl ListingResolver for FakeResolver {
    fn source(&self) -> &'static str {
        self.source
    }

    fn resolve(&self, isins: &[String]) -> Vec<Result<Vec<ListingCandidate>, ProviderError>> {
        lock(&self.calls).push(isins.to_vec());
        let listings = lock(&self.listings);
        isins
            .iter()
            .map(|isin| {
                listings
                    .get(isin)
                    .cloned()
                    .unwrap_or(Err(ProviderError::NotFound))
            })
            .collect()
    }
}

/// Currency and closes of one Listing.
type Series = (Currency, Vec<DailyClose>);

/// A price provider serving fixed closes per `(exchange, ticker)`, or a set
/// error. Records each requested range.
pub struct FakePrices {
    source: &'static str,
    series: Mutex<BTreeMap<(String, String), Series>>,
    failure: Mutex<Option<ProviderError>>,
    calls: Mutex<Vec<(ListingRef, NaiveDate, NaiveDate)>>,
    split_adjusted: bool,
}

impl FakePrices {
    pub fn new(source: &'static str) -> Self {
        Self {
            source,
            series: Mutex::default(),
            failure: Mutex::default(),
            calls: Mutex::default(),
            split_adjusted: false,
        }
    }

    /// Reports its closes as split-adjusted, like Yahoo's (the closes given
    /// are served as they are).
    pub fn split_adjusted(mut self) -> Self {
        self.split_adjusted = true;
        self
    }

    /// Adds a close for a Listing.
    pub fn close(
        &self,
        exchange: &str,
        ticker: &str,
        currency: &str,
        date: NaiveDate,
        close: &str,
    ) {
        let currency = Currency::new(currency).expect("currency");
        let mut series = lock(&self.series);
        let entry = series
            .entry((exchange.into(), ticker.into()))
            .or_insert_with(|| (currency, Vec::new()));
        entry.1.push(DailyClose {
            date,
            close: close.parse().expect("decimal"),
        });
        entry.1.sort_by_key(|c| c.date);
    }

    /// Every later request fails with `error` (`None` to recover).
    pub fn fail_with(&self, error: Option<ProviderError>) {
        *lock(&self.failure) = error;
    }

    pub fn calls(&self) -> Vec<(ListingRef, NaiveDate, NaiveDate)> {
        lock(&self.calls).clone()
    }
}

impl PriceProvider for FakePrices {
    fn source(&self) -> &'static str {
        self.source
    }

    fn split_adjusted(&self) -> bool {
        self.split_adjusted
    }

    fn daily_closes(
        &self,
        listing: &ListingRef,
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<PriceSeries, ProviderError> {
        lock(&self.calls).push((listing.clone(), from, to));
        if let Some(error) = lock(&self.failure).clone() {
            return Err(error);
        }
        let series = lock(&self.series);
        let (currency, closes) = series
            .get(&(listing.exchange.clone(), listing.ticker.clone()))
            .ok_or(ProviderError::NotFound)?;
        Ok(PriceSeries {
            currency: *currency,
            closes: closes
                .iter()
                .filter(|c| (from..=to).contains(&c.date))
                .copied()
                .collect(),
        })
    }
}

/// Arguments of one [`FxProvider::euro_rates`] call.
pub type FxCall = (Vec<Currency>, NaiveDate, NaiveDate);

/// An FX provider serving fixed euro rates, or a set error. Records each
/// request.
pub struct FakeFx {
    source: &'static str,
    rates: Mutex<Vec<FxRate>>,
    failure: Mutex<Option<ProviderError>>,
    calls: Mutex<Vec<FxCall>>,
}

impl FakeFx {
    pub fn new(source: &'static str) -> Self {
        Self {
            source,
            rates: Mutex::default(),
            failure: Mutex::default(),
            calls: Mutex::default(),
        }
    }

    /// Adds a rate: `rate` units of `currency` per 1 EUR on `date`.
    pub fn rate(&self, currency: &str, date: NaiveDate, rate: &str) {
        lock(&self.rates).push(FxRate {
            date,
            currency: Currency::new(currency).expect("currency"),
            rate: rate.parse::<Decimal>().expect("decimal"),
        });
    }

    /// Every later request fails with `error` (`None` to recover).
    pub fn fail_with(&self, error: Option<ProviderError>) {
        *lock(&self.failure) = error;
    }

    pub fn calls(&self) -> Vec<FxCall> {
        lock(&self.calls).clone()
    }
}

impl FxProvider for FakeFx {
    fn source(&self) -> &'static str {
        self.source
    }

    fn euro_rates(
        &self,
        currencies: &[Currency],
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<Vec<FxRate>, ProviderError> {
        lock(&self.calls).push((currencies.to_vec(), from, to));
        if let Some(error) = lock(&self.failure).clone() {
            return Err(error);
        }
        let mut rates: Vec<FxRate> = lock(&self.rates)
            .iter()
            .filter(|r| currencies.contains(&r.currency) && (from..=to).contains(&r.date))
            .copied()
            .collect();
        rates.sort_by_key(|r| (r.date, r.currency));
        Ok(rates)
    }
}
