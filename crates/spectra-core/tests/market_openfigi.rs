//! Seam B: the OpenFIGI Listing resolver against recorded HTTP responses.

use std::sync::Arc;

use spectra_core::Currency;
use spectra_core::market::fake::RecordedHttp;
use spectra_core::market::{AssetType, ListingResolver, OpenFigi, ProviderError};

const MAPPING: &str = include_str!("fixtures/market/openfigi/mapping-aapl-iwda-invalid.json");
const NOT_FOUND: &str = include_str!("fixtures/market/openfigi/mapping-not-found.json");
const BAD_REQUEST: &str = include_str!("fixtures/market/openfigi/mapping-400.txt");

const APPLE: &str = "US0378331005";
const IWDA: &str = "IE00B4L5Y983";

fn resolver(http: &Arc<RecordedHttp>) -> OpenFigi {
    OpenFigi::new(http.clone()).without_rate_limit()
}

#[test]
fn resolves_isins_to_listings_on_known_exchanges_with_asset_type() {
    let http = Arc::new(RecordedHttp::new().respond(200, MAPPING));
    let results = resolver(&http).resolve(&[APPLE.into(), IWDA.into(), "XS0000000000".into()]);

    let apple = results[0].as_ref().unwrap();
    assert_eq!(apple.len(), 1);
    assert_eq!(apple[0].exchange, "US");
    assert_eq!(apple[0].ticker, "AAPL");
    assert_eq!(apple[0].currency, Some(Currency::new("USD").unwrap()));
    assert_eq!(apple[0].asset_type, AssetType::Stock);
    assert_eq!(apple[0].name.as_deref(), Some("APPLE INC"));

    let iwda = results[1].as_ref().unwrap();
    let pairs: Vec<(&str, &str)> = iwda
        .iter()
        .map(|l| (l.exchange.as_str(), l.ticker.as_str()))
        .collect();
    // Only venues Spectra can price; dozens of OTC/MTF codes are dropped.
    assert!(pairs.contains(&("NA", "IWDA")));
    assert!(pairs.contains(&("LN", "IWDA")));
    assert!(pairs.contains(&("LN", "SWDA")));
    assert!(pairs.contains(&("GR", "EUNL")));
    assert!(!pairs.iter().any(|(exchange, _)| *exchange == "XH"));
    assert!(iwda.iter().all(|l| l.asset_type == AssetType::Etf));
    let amsterdam = iwda.iter().find(|l| l.exchange == "NA").unwrap();
    assert_eq!(amsterdam.currency, Some(Currency::new("EUR").unwrap()));
    // London quotes the same fund in USD and GBP: the currency is unknown
    // until the price provider reports it.
    let london = iwda.iter().find(|l| l.exchange == "LN").unwrap();
    assert_eq!(london.currency, None);

    // OpenFIGI rejects the job ("Invalid idValue format."): nothing to resolve.
    assert!(matches!(results[2], Err(ProviderError::NotFound)));
}

#[test]
fn sends_only_isins_and_batches_ten_jobs_per_request() {
    let http = Arc::new(RecordedHttp::new().respond(200, NOT_FOUND));
    let isins: Vec<String> = (0..12).map(|i| format!("NL{i:010}")).collect();
    let _ = resolver(&http).resolve(&isins);

    let requests = http.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].url, "https://api.openfigi.com/v3/mapping");
    let jobs: serde_json::Value =
        serde_json::from_slice(requests[0].body.as_ref().unwrap()).unwrap();
    assert_eq!(jobs.as_array().unwrap().len(), 10);
    assert_eq!(
        jobs[0],
        serde_json::json!({"idType": "ID_ISIN", "idValue": "NL0000000000"})
    );
    let second: serde_json::Value =
        serde_json::from_slice(requests[1].body.as_ref().unwrap()).unwrap();
    assert_eq!(second.as_array().unwrap().len(), 2);
}

#[test]
fn an_unknown_isin_is_not_found() {
    let http = Arc::new(RecordedHttp::new().respond(200, NOT_FOUND));
    let results = resolver(&http).resolve(&["US0000000002".into()]);
    assert!(matches!(results[0], Err(ProviderError::NotFound)));
}

#[test]
fn maps_http_failures_to_provider_errors() {
    let cases = [
        (429, "Too Many Requests", "rate limited"),
        (401, "Invalid API key.", "auth"),
        (400, BAD_REQUEST, "unavailable"),
        (503, "Service Unavailable", "unavailable"),
        (200, "{\"data\": [", "parse"),
    ];
    for (status, body, expected) in cases {
        let http = Arc::new(RecordedHttp::new().respond(status, body));
        let results = resolver(&http).resolve(&[APPLE.into()]);
        let kind = match &results[0] {
            Err(ProviderError::RateLimited { .. }) => "rate limited",
            Err(ProviderError::Auth) => "auth",
            Err(ProviderError::Unavailable(_)) => "unavailable",
            Err(ProviderError::Parse(_)) => "parse",
            other => panic!("{status}: unexpected {other:?}"),
        };
        assert_eq!(kind, expected, "HTTP {status}");
    }
}

#[test]
fn a_rate_limit_reports_retry_after() {
    let http = Arc::new(RecordedHttp::new().respond_with_headers(
        429,
        &[("Retry-After", "42")],
        "Too Many Requests",
    ));
    let results = resolver(&http).resolve(&[APPLE.into()]);
    match &results[0] {
        Err(ProviderError::RateLimited { retry_after }) => {
            assert_eq!(*retry_after, Some(std::time::Duration::from_secs(42)));
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn a_transport_failure_is_unavailable() {
    let http = Arc::new(RecordedHttp::new().fail("connection refused"));
    let results = resolver(&http).resolve(&[APPLE.into()]);
    assert!(matches!(results[0], Err(ProviderError::Unavailable(_))));
}
