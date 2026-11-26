//! EODHD end-of-day prices with the user's own API key (ADR 0006: no key
//! ever ships). The key is sent only to eodhd.com as its `api_token`
//! parameter and never appears in an error or log message.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use chrono::NaiveDate;
use serde::Deserialize;

use super::exchanges;
use super::http::{self, HttpClient, HttpRequest};
use super::rate_limit::RateLimiter;
use super::{DailyClose, ListingRef, PriceProvider, PriceSeries, ProviderError};
use crate::Decimal;

const BASE: &str = "https://eodhd.com/api/eod/";

pub struct Eodhd {
    http: Arc<dyn HttpClient>,
    key: String,
    limiter: Option<RateLimiter>,
}

impl fmt::Debug for Eodhd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Eodhd").finish_non_exhaustive()
    }
}

impl Eodhd {
    pub fn new(http: Arc<dyn HttpClient>, key: &str) -> Self {
        Self {
            http,
            key: key.trim().to_string(),
            // Documented: 1,000 requests per minute.
            limiter: Some(RateLimiter::new(1000, Duration::from_secs(60))),
        }
    }

    /// For tests replaying recorded responses.
    pub fn without_rate_limit(mut self) -> Self {
        self.limiter = None;
        self
    }

    /// Removes the key from text that may echo the request URL.
    fn redact(&self, text: String) -> String {
        if self.key.is_empty() {
            text
        } else {
            text.replace(&self.key, "***")
        }
    }
}

impl PriceProvider for Eodhd {
    fn source(&self) -> &'static str {
        "EODHD"
    }

    fn daily_closes(
        &self,
        listing: &ListingRef,
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<PriceSeries, ProviderError> {
        let (symbol, currency) = exchanges::eodhd_symbol(&listing.exchange, &listing.ticker)
            .ok_or(ProviderError::NotFound)?;
        let url = format!(
            "{BASE}{symbol}?api_token={}&fmt=json&period=d&from={from}&to={to}",
            self.key
        );
        if let Some(limiter) = &self.limiter {
            limiter.acquire();
        }
        let response = http::send(&*self.http, HttpRequest::get(url)).map_err(|e| match e {
            ProviderError::Unavailable(message) => ProviderError::Unavailable(self.redact(message)),
            other => other,
        })?;
        let response = match response.status {
            // Over the daily call limit: nothing more today.
            402 => return Err(ProviderError::RateLimited { retry_after: None }),
            // A valid key not entitled to this symbol.
            403 => return Err(ProviderError::NotFound),
            _ => response.check()?,
        };
        let rows: Vec<Row> = serde_json::from_slice(&response.body)
            .map_err(|e| ProviderError::Parse(e.to_string()))?;
        let mut closes = Vec::new();
        for row in rows {
            if !(from..=to).contains(&row.date) {
                continue;
            }
            let close: Decimal = row
                .close
                .to_string()
                .parse()
                .map_err(|e| ProviderError::Parse(format!("close {}: {e}", row.close)))?;
            closes.push(DailyClose {
                date: row.date,
                close: close.normalize(),
            });
        }
        closes.sort_by_key(|c| c.date);
        closes.dedup_by_key(|c| c.date);
        Ok(PriceSeries { currency, closes })
    }
}

#[derive(Deserialize)]
struct Row {
    date: NaiveDate,
    /// JSON number; read via its shortest decimal form, not as a float.
    close: serde_json::Number,
}
