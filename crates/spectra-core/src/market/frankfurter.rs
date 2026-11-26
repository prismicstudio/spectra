//! Frankfurter: a keyless JSON API over the same ECB reference rates, used
//! when the ECB files are unavailable. Sends the date range and currency
//! codes only.

use std::collections::BTreeMap;
use std::sync::Arc;

use chrono::NaiveDate;
use serde::Deserialize;

use super::ecb::foreign;
use super::http::{self, HttpClient, HttpRequest};
use super::{FxProvider, FxRate, ProviderError};
use crate::{Currency, Decimal};

const BASE: &str = "https://api.frankfurter.dev/v1/";

pub struct Frankfurter {
    http: Arc<dyn HttpClient>,
}

impl Frankfurter {
    pub fn new(http: Arc<dyn HttpClient>) -> Self {
        Self { http }
    }
}

#[derive(Deserialize)]
struct Series {
    /// JSON numbers, read through their shortest decimal text.
    rates: BTreeMap<NaiveDate, BTreeMap<String, serde_json::Number>>,
}

impl FxProvider for Frankfurter {
    fn source(&self) -> &'static str {
        "Frankfurter"
    }

    fn euro_rates(
        &self,
        currencies: &[Currency],
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<Vec<FxRate>, ProviderError> {
        // Keep the caller's order in the query.
        let wanted = foreign(currencies);
        if wanted.is_empty() || from > to {
            return Ok(Vec::new());
        }
        let mut symbols: Vec<&str> = Vec::new();
        for c in currencies {
            if wanted.contains(c) && !symbols.contains(&c.as_str()) {
                symbols.push(c.as_str());
            }
        }
        let url = format!("{BASE}{from}..{to}?base=EUR&symbols={}", symbols.join(","));
        let response = http::send(&*self.http, HttpRequest::get(url))?.check()?;
        let series: Series = serde_json::from_slice(&response.body)
            .map_err(|e| ProviderError::Parse(e.to_string()))?;
        let mut rates = Vec::new();
        for (date, day) in series.rates {
            // The series starts at the last publication before `from`.
            if !(from..=to).contains(&date) {
                continue;
            }
            for (code, rate) in day {
                let currency =
                    Currency::new(&code).map_err(|e| ProviderError::Parse(e.to_string()))?;
                let rate: Decimal = rate
                    .to_string()
                    .parse()
                    .map_err(|_| ProviderError::Parse(format!("bad rate {rate}")))?;
                rates.push(FxRate {
                    date,
                    currency,
                    rate: rate.normalize(),
                });
            }
        }
        rates.sort_by_key(|r| (r.date, r.currency));
        Ok(rates)
    }
}
