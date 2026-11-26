//! OpenFIGI mapping API: ISIN → Listings (exchange, ticker) and asset type.
//! Keyless limits: 25 requests per minute, 10 jobs per request. Only ISINs
//! are sent. Results carry no currency; see [`super::exchanges`].

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;

use super::exchanges;
use super::http::{self, HttpClient, HttpRequest};
use super::rate_limit::RateLimiter;
use super::{AssetType, ListingCandidate, ListingResolver, ProviderError};

const URL: &str = "https://api.openfigi.com/v3/mapping";
const JOBS_PER_REQUEST: usize = 10;

pub struct OpenFigi {
    http: Arc<dyn HttpClient>,
    limiter: Option<RateLimiter>,
}

impl OpenFigi {
    pub fn new(http: Arc<dyn HttpClient>) -> Self {
        Self {
            http,
            limiter: Some(RateLimiter::new(25, Duration::from_secs(60))),
        }
    }

    /// For tests replaying recorded responses.
    pub fn without_rate_limit(mut self) -> Self {
        self.limiter = None;
        self
    }

    fn batch(&self, isins: &[String]) -> Vec<Result<Vec<ListingCandidate>, ProviderError>> {
        match self.request(isins) {
            Ok(results) if results.len() == isins.len() => {
                results.into_iter().map(job_result).collect()
            }
            Ok(results) => {
                let error = ProviderError::Parse(format!(
                    "{} results for {} jobs",
                    results.len(),
                    isins.len()
                ));
                vec![Err(error); isins.len()]
            }
            Err(error) => vec![Err(error); isins.len()],
        }
    }

    fn request(&self, isins: &[String]) -> Result<Vec<JobResult>, ProviderError> {
        let jobs: Vec<_> = isins
            .iter()
            .map(|isin| serde_json::json!({"idType": "ID_ISIN", "idValue": isin}))
            .collect();
        let body = serde_json::to_vec(&jobs).expect("jobs serialise");
        if let Some(limiter) = &self.limiter {
            limiter.acquire();
        }
        let response = http::send(&*self.http, HttpRequest::post_json(URL, body))?;
        let response = match response.status {
            // A malformed request is our fault, not the ISIN's.
            400 => return Err(ProviderError::Unavailable("HTTP 400".into())),
            _ => response.check()?,
        };
        serde_json::from_slice(&response.body).map_err(|e| ProviderError::Parse(e.to_string()))
    }
}

impl ListingResolver for OpenFigi {
    fn source(&self) -> &'static str {
        "OpenFIGI"
    }

    fn resolve(&self, isins: &[String]) -> Vec<Result<Vec<ListingCandidate>, ProviderError>> {
        isins
            .chunks(JOBS_PER_REQUEST)
            .flat_map(|chunk| self.batch(chunk))
            .collect()
    }
}

#[derive(Deserialize)]
struct JobResult {
    data: Option<Vec<Figi>>,
    warning: Option<String>,
    error: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Figi {
    name: Option<String>,
    ticker: Option<String>,
    exch_code: Option<String>,
    security_type: Option<String>,
    market_sector: Option<String>,
}

fn job_result(result: JobResult) -> Result<Vec<ListingCandidate>, ProviderError> {
    let Some(data) = result.data else {
        // `warning: "No identifier found."` or a rejected job (`error`).
        if let Some(message) = result.warning.or(result.error) {
            log::debug!("OpenFIGI: {message}");
        }
        return Err(ProviderError::NotFound);
    };
    let mut seen = BTreeSet::new();
    let listings: Vec<ListingCandidate> = data
        .into_iter()
        .filter_map(|figi| {
            let exchange = figi.exch_code?;
            let ticker = figi.ticker?;
            exchanges::exchange(&exchange)?;
            if !seen.insert((exchange.clone(), ticker.clone())) {
                return None;
            }
            Some(ListingCandidate {
                currency: exchanges::home_currency(&exchange),
                asset_type: asset_type(
                    figi.security_type.as_deref(),
                    figi.market_sector.as_deref(),
                ),
                exchange,
                ticker,
                name: figi.name,
            })
        })
        .collect();
    if listings.is_empty() {
        return Err(ProviderError::NotFound);
    }
    Ok(listings)
}

fn asset_type(security_type: Option<&str>, market_sector: Option<&str>) -> AssetType {
    match (
        security_type.unwrap_or_default(),
        market_sector.unwrap_or_default(),
    ) {
        ("ETP", _) => AssetType::Etf,
        ("Common Stock" | "ADR" | "REIT" | "Depositary Receipt" | "Preference", _) => {
            AssetType::Stock
        }
        ("Open-End Fund" | "Closed-End Fund" | "Mutual Fund" | "Unit", _) => AssetType::Fund,
        (_, "Govt" | "Corp" | "Muni" | "Mtge") => AssetType::Bond,
        _ => AssetType::Other,
    }
}
