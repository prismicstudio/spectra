//! Yahoo's unofficial v8 chart endpoint: daily closes per Listing symbol
//! (ticker + exchange suffix). Keyless, no cookie. Only the symbol and the
//! date range are sent. ToS grey area, hence behind [`PriceProvider`].

use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, NaiveDate};
use serde::Deserialize;
use serde_json::value::RawValue;

use super::exchanges;
use super::http::{self, HttpClient, HttpRequest};
use super::rate_limit::RateLimiter;
use super::{DailyClose, ListingRef, PriceProvider, PriceSeries, ProviderError};
use crate::{Currency, Decimal};

const BASE: &str = "https://query1.finance.yahoo.com/v8/finance/chart/";
/// Yahoo rate-limits default client user agents.
const USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Safari/537.36";

pub struct Yahoo {
    http: Arc<dyn HttpClient>,
    limiter: Option<RateLimiter>,
}

impl Yahoo {
    pub fn new(http: Arc<dyn HttpClient>) -> Self {
        Self {
            http,
            // Undocumented limit; stay well below what yfinance users hit.
            limiter: Some(RateLimiter::new(30, Duration::from_secs(60))),
        }
    }

    /// For tests replaying recorded responses.
    pub fn without_rate_limit(mut self) -> Self {
        self.limiter = None;
        self
    }
}

impl PriceProvider for Yahoo {
    fn source(&self) -> &'static str {
        "Yahoo"
    }

    fn daily_closes(
        &self,
        listing: &ListingRef,
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<PriceSeries, ProviderError> {
        // A symbol Yahoo does not know, or knows without a single close over
        // a week (it keeps some only for recent days), falls back to the
        // exchange's next suffix; the empty answer stands if none has more.
        let symbols = exchanges::yahoo_symbols(&listing.exchange, &listing.ticker);
        let mut empty = None;
        for symbol in symbols {
            match self.chart(&symbol, from, to) {
                Err(ProviderError::NotFound) => {}
                Ok(series) if series.closes.is_empty() && (to - from).num_days() >= 7 => {
                    empty.get_or_insert(series);
                }
                result => return result,
            }
        }
        empty.ok_or(ProviderError::NotFound)
    }
}

impl Yahoo {
    /// The closes of one Yahoo symbol; `NotFound` when Yahoo does not know it.
    fn chart(
        &self,
        symbol: &str,
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<PriceSeries, ProviderError> {
        let start = from
            .and_hms_opt(0, 0, 0)
            .expect("midnight")
            .and_utc()
            .timestamp();
        let end = (to + chrono::Days::new(1))
            .and_hms_opt(0, 0, 0)
            .expect("midnight")
            .and_utc()
            .timestamp();
        let url = format!("{BASE}{symbol}?interval=1d&period1={start}&period2={end}");
        if let Some(limiter) = &self.limiter {
            limiter.acquire();
        }
        let response = http::send(
            &*self.http,
            HttpRequest::get(url).header("User-Agent", USER_AGENT),
        )?;
        // A 404 carries the same JSON error as a 200 without result.
        if response.status != 404 {
            response.clone().check()?;
        }
        let chart: ChartResponse = serde_json::from_slice(&response.body)
            .map_err(|e| ProviderError::Parse(e.to_string()))?;
        let result = chart
            .chart
            .result
            .and_then(|r| r.into_iter().next())
            .ok_or(ProviderError::NotFound)?;
        series(result, from, to)
    }
}

#[derive(Deserialize)]
struct ChartResponse {
    chart: Chart,
}

#[derive(Deserialize)]
struct Chart {
    result: Option<Vec<ChartResult>>,
}

#[derive(Deserialize)]
struct ChartResult {
    meta: Meta,
    #[serde(default)]
    timestamp: Vec<i64>,
    indicators: Indicators,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Meta {
    currency: Option<String>,
    #[serde(default)]
    gmtoffset: i64,
}

#[derive(Deserialize)]
struct Indicators {
    quote: Vec<Quote>,
}

#[derive(Deserialize)]
struct Quote {
    /// JSON numbers, kept as their text so they never pass through a float.
    #[serde(default)]
    close: Vec<Option<Box<RawValue>>>,
}

/// A JSON number's text as a decimal (plain or in exponent notation).
fn decimal(raw: &RawValue) -> Result<Decimal, ProviderError> {
    let text = raw.get();
    text.parse::<Decimal>()
        .or_else(|_| Decimal::from_scientific(text))
        .map_err(|e| ProviderError::Parse(format!("close {text}: {e}")))
}

/// Minor-unit currencies Yahoo quotes in, with their major currency.
const MINOR_UNITS: &[(&str, &str)] = &[
    ("GBp", "GBP"),
    ("GBX", "GBP"),
    ("ZAc", "ZAR"),
    ("ILA", "ILS"),
];

fn series(
    result: ChartResult,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<PriceSeries, ProviderError> {
    let code = result
        .meta
        .currency
        .ok_or_else(|| ProviderError::Parse("no currency".into()))?;
    let (code, divisor) = match MINOR_UNITS.iter().find(|(minor, _)| *minor == code) {
        Some((_, major)) => ((*major).to_string(), Decimal::ONE_HUNDRED),
        None => (code, Decimal::ONE),
    };
    let currency = Currency::new(&code).map_err(|e| ProviderError::Parse(e.to_string()))?;
    let closes = result
        .indicators
        .quote
        .into_iter()
        .next()
        .map(|q| q.close)
        .unwrap_or_default();
    let mut out: Vec<DailyClose> = Vec::new();
    for (timestamp, close) in result.timestamp.iter().zip(closes) {
        let Some(close) = close else {
            continue;
        };
        let close = decimal(&close)?;
        let date = DateTime::from_timestamp(timestamp + result.meta.gmtoffset, 0)
            .ok_or_else(|| ProviderError::Parse(format!("bad timestamp {timestamp}")))?
            .date_naive();
        if !(from..=to).contains(&date) {
            continue;
        }
        let close = DailyClose {
            date,
            close: (close.round_dp(4) / divisor).normalize(),
        };
        // A live bar can repeat the last session's date: keep the newest.
        match out.last_mut() {
            Some(last) if last.date == date => *last = close,
            _ => out.push(close),
        }
    }
    Ok(PriceSeries {
        currency,
        closes: out,
    })
}
