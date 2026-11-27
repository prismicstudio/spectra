//! ECB euro foreign exchange reference rates: static XML files, keyless,
//! published around 16:00 CET on TARGET working days. Nothing is sent
//! but the file request.

use std::sync::Arc;

use chrono::NaiveDate;
use regex::Regex;

use super::http::{self, HttpClient, HttpRequest};
use super::{FxProvider, FxRate, ProviderError};
use crate::{Currency, Decimal};

const BASE: &str = "https://www.ecb.europa.eu/stats/eurofxref/";
/// The 90-day file covers gaps shorter than this; longer ones need the full
/// history (≈8 MB).
const RECENT_DAYS: u64 = 85;

pub struct Ecb {
    http: Arc<dyn HttpClient>,
}

impl Ecb {
    pub fn new(http: Arc<dyn HttpClient>) -> Self {
        Self { http }
    }
}

impl FxProvider for Ecb {
    fn source(&self) -> &'static str {
        "ECB"
    }

    /// Picks the smallest file covering `from..=to`, assuming `to` is
    /// today: the latest day, the last 90 days or the full history.
    fn euro_rates(
        &self,
        currencies: &[Currency],
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<Vec<FxRate>, ProviderError> {
        let wanted = foreign(currencies);
        if wanted.is_empty() || from > to {
            return Ok(Vec::new());
        }
        let file = if from == to {
            "eurofxref-daily.xml"
        } else if from + chrono::Days::new(RECENT_DAYS) >= to {
            "eurofxref-hist-90d.xml"
        } else {
            "eurofxref-hist.xml"
        };
        let response =
            http::send(&*self.http, HttpRequest::get(format!("{BASE}{file}")))?.check()?;
        let body = String::from_utf8(response.body)
            .map_err(|_| ProviderError::Parse("not UTF-8".into()))?;
        let mut rates = parse(&body)?;
        rates.retain(|r| (from..=to).contains(&r.date) && wanted.contains(&r.currency));
        rates.sort_by_key(|r| (r.date, r.currency));
        Ok(rates)
    }
}

/// The requested currencies other than the euro.
pub(super) fn foreign(currencies: &[Currency]) -> Vec<Currency> {
    let euro = Currency::new("EUR").expect("EUR");
    let mut out: Vec<Currency> = currencies.iter().copied().filter(|c| *c != euro).collect();
    out.sort();
    out.dedup();
    out
}

/// Reads `<Cube time="…">` days and their `<Cube currency="…" rate="…"/>`
/// entries (the daily file quotes with `'`, the history with `"`).
fn parse(xml: &str) -> Result<Vec<FxRate>, ProviderError> {
    let cube = Regex::new(
        r#"<Cube\s+(?:time=['"](?P<time>[^'"]+)['"]|currency=['"](?P<ccy>[A-Z]{3})['"]\s+rate=['"](?P<rate>[^'"]+)['"])"#,
    )
    .expect("valid regex");
    let mut day: Option<NaiveDate> = None;
    let mut rates = Vec::new();
    for c in cube.captures_iter(xml) {
        if let Some(time) = c.name("time") {
            day = Some(
                time.as_str()
                    .parse()
                    .map_err(|_| ProviderError::Parse(format!("bad date {}", time.as_str())))?,
            );
            continue;
        }
        let (Some(date), Some(code), Some(rate)) = (day, c.name("ccy"), c.name("rate")) else {
            return Err(ProviderError::Parse("rate outside a day".into()));
        };
        let rate: Decimal = rate
            .as_str()
            .parse()
            .map_err(|_| ProviderError::Parse(format!("bad rate {}", rate.as_str())))?;
        rates.push(FxRate {
            date,
            currency: Currency::new(code.as_str())
                .map_err(|e| ProviderError::Parse(e.to_string()))?,
            rate: rate.normalize(),
        });
    }
    if day.is_none() {
        return Err(ProviderError::Parse("no reference rates".into()));
    }
    Ok(rates)
}
