//! Seam B: the ECB and Frankfurter FX providers against recorded responses
//! (2026-11-26, headers dropped). The full-history excerpt keeps the
//! recorded file's first three days and 2023-12-28..2024-01-03.

use std::sync::Arc;

use spectra_core::market::fake::RecordedHttp;
use spectra_core::market::{Ecb, Frankfurter, FxProvider, FxRate, ProviderError};
use spectra_core::{Currency, NaiveDate};

const DAILY: &str = include_str!("fixtures/market/ecb/eurofxref-daily.xml");
const HIST_90D: &str = include_str!("fixtures/market/ecb/eurofxref-hist-90d.xml");
const HIST: &str = include_str!("fixtures/market/ecb/eurofxref-hist-excerpt.xml");
const SERIES: &str = include_str!("fixtures/market/frankfurter/series-usd-gbp.json");
const FRANKFURTER_NOT_FOUND: &str = include_str!("fixtures/market/frankfurter/not-found.json");

fn date(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

fn ccy(code: &str) -> Currency {
    Currency::new(code).unwrap()
}

fn rows(rates: &[FxRate]) -> Vec<(String, String, String)> {
    rates
        .iter()
        .map(|r| {
            (
                r.date.to_string(),
                r.currency.to_string(),
                r.rate.to_string(),
            )
        })
        .collect()
}

fn expected(rows: &[(&str, &str, &str)]) -> Vec<(String, String, String)> {
    rows.iter()
        .map(|(d, c, r)| (d.to_string(), c.to_string(), r.to_string()))
        .collect()
}

#[test]
fn ecb_daily_file_answers_a_one_day_request() {
    let http = Arc::new(RecordedHttp::new().respond(200, DAILY));
    let rates = Ecb::new(http.clone())
        .euro_rates(
            &[ccy("USD"), ccy("GBP")],
            date("2026-11-26"),
            date("2026-11-26"),
        )
        .unwrap();

    let request = &http.requests()[0];
    assert_eq!(
        request.url,
        "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml"
    );
    assert!(request.body.is_none());
    assert_eq!(
        rows(&rates),
        expected(&[
            ("2026-11-26", "GBP", "0.83755"),
            ("2026-11-26", "USD", "1.0975"),
        ])
    );
}

#[test]
fn ecb_recent_gaps_use_the_90_day_file() {
    let http = Arc::new(RecordedHttp::new().respond(200, HIST_90D));
    let rates = Ecb::new(http.clone())
        .euro_rates(&[ccy("USD")], date("2026-11-20"), date("2026-11-26"))
        .unwrap();

    assert_eq!(
        http.requests()[0].url,
        "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-hist-90d.xml"
    );
    // Oldest first; weekends are not published.
    assert_eq!(
        rows(&rates),
        expected(&[
            ("2026-11-20", "USD", "1.099"),
            ("2026-11-23", "USD", "1.0939"),
            ("2026-11-24", "USD", "1.0963"),
            ("2026-11-25", "USD", "1.0935"),
            ("2026-11-26", "USD", "1.0975"),
        ])
    );
}

#[test]
fn ecb_seeds_older_history_from_the_full_file() {
    let http = Arc::new(RecordedHttp::new().respond(200, HIST));
    let rates = Ecb::new(http.clone())
        .euro_rates(
            &[ccy("USD"), ccy("EUR")],
            date("2023-12-29"),
            date("2026-11-26"),
        )
        .unwrap();

    assert_eq!(
        http.requests()[0].url,
        "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-hist.xml"
    );
    assert_eq!(
        rows(&rates),
        expected(&[
            ("2023-12-29", "USD", "1.105"),
            ("2024-01-02", "USD", "1.0956"),
            ("2024-01-03", "USD", "1.0919"),
            ("2026-11-24", "USD", "1.0963"),
            ("2026-11-25", "USD", "1.0935"),
            ("2026-11-26", "USD", "1.0975"),
        ])
    );
}

#[test]
fn ecb_maps_failures_to_provider_errors() {
    type Expect = fn(&ProviderError) -> bool;
    let cases: [(u16, &str, Expect); 3] = [
        (503, "Service Unavailable", |e| {
            matches!(e, ProviderError::Unavailable(_))
        }),
        (429, "", |e| matches!(e, ProviderError::RateLimited { .. })),
        (200, "<html>maintenance</html>", |e| {
            matches!(e, ProviderError::Parse(_))
        }),
    ];
    for (status, body, expected) in cases {
        let http = Arc::new(RecordedHttp::new().respond(status, body));
        let error = Ecb::new(http)
            .euro_rates(&[ccy("USD")], date("2026-11-20"), date("2026-11-26"))
            .unwrap_err();
        assert!(expected(&error), "HTTP {status}: {error:?}");
    }
}

#[test]
fn frankfurter_asks_for_the_range_and_currencies_only() {
    let http = Arc::new(RecordedHttp::new().respond(200, SERIES));
    let rates = Frankfurter::new(http.clone())
        .euro_rates(
            &[ccy("USD"), ccy("GBP")],
            date("2026-11-23"),
            date("2026-11-25"),
        )
        .unwrap();

    assert_eq!(
        http.requests()[0].url,
        "https://api.frankfurter.dev/v1/2026-11-23..2026-11-25?base=EUR&symbols=USD,GBP"
    );
    assert_eq!(
        rows(&rates),
        expected(&[
            ("2026-11-23", "GBP", "0.83673"),
            ("2026-11-23", "USD", "1.0939"),
            ("2026-11-24", "GBP", "0.837"),
            ("2026-11-24", "USD", "1.0963"),
            ("2026-11-25", "GBP", "0.8373"),
            ("2026-11-25", "USD", "1.0935"),
        ])
    );
}

#[test]
fn frankfurter_maps_failures_to_provider_errors() {
    type Expect = fn(&ProviderError) -> bool;
    let cases: [(u16, &str, Expect); 3] = [
        (404, FRANKFURTER_NOT_FOUND, |e| {
            *e == ProviderError::NotFound
        }),
        (429, "", |e| matches!(e, ProviderError::RateLimited { .. })),
        (200, "{\"rates\":[1,2]}", |e| {
            matches!(e, ProviderError::Parse(_))
        }),
    ];
    for (status, body, expected) in cases {
        let http = Arc::new(RecordedHttp::new().respond(status, body));
        let error = Frankfurter::new(http)
            .euro_rates(&[ccy("USD")], date("2026-11-20"), date("2026-11-26"))
            .unwrap_err();
        assert!(expected(&error), "HTTP {status}: {error:?}");
    }
}

#[test]
fn only_euro_requested_needs_no_request() {
    let http = Arc::new(RecordedHttp::new().respond(200, DAILY));
    let rates = Ecb::new(http.clone())
        .euro_rates(&[ccy("EUR")], date("2026-11-26"), date("2026-11-26"))
        .unwrap();
    assert!(rates.is_empty());
    assert!(http.requests().is_empty());
}
