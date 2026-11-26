//! Seam B: the EODHD price provider (user's own key) against HTTP response
//! fixtures.
//!
//! No key was available to record real responses, so the fixtures are
//! hand-written from the shapes documented at eodhd.com (retrieved
//! 2026-11-26): `/api/eod` JSON rows, 401 `Unauthenticated`, 402 daily
//! limit, 403 `Forbidden` (token not entitled to the symbol), 404
//! `Ticker Not Found.`, 429 per-minute limit with `Retry-After`.

use std::sync::Arc;
use std::time::Duration;

use spectra_core::market::fake::RecordedHttp;
use spectra_core::market::{Eodhd, ListingRef, PriceProvider, ProviderError};
use spectra_core::{Currency, NaiveDate};

const IWDA_AS: &str = include_str!("fixtures/market/eodhd/eod-iwda-as.json");
const UNAUTHENTICATED: &str = include_str!("fixtures/market/eodhd/eod-401.txt");
const DAILY_LIMIT: &str = include_str!("fixtures/market/eodhd/eod-402.txt");
const FORBIDDEN: &str = include_str!("fixtures/market/eodhd/eod-403.txt");
const NOT_FOUND: &str = include_str!("fixtures/market/eodhd/eod-404.txt");
const TOO_MANY: &str = include_str!("fixtures/market/eodhd/eod-429.txt");

const KEY: &str = "user-key-123";

fn date(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

fn listing(exchange: &str, ticker: &str) -> ListingRef {
    ListingRef {
        exchange: exchange.into(),
        ticker: ticker.into(),
    }
}

fn eodhd(http: &Arc<RecordedHttp>) -> Eodhd {
    Eodhd::new(http.clone(), KEY).without_rate_limit()
}

#[test]
fn daily_closes_map_the_exchange_and_send_the_key_only_to_eodhd() {
    let http = Arc::new(RecordedHttp::new().respond(200, IWDA_AS));
    let series = eodhd(&http)
        .daily_closes(
            &listing("NA", "IWDA"),
            date("2026-11-23"),
            date("2026-11-25"),
        )
        .unwrap();

    let request = &http.requests()[0];
    assert_eq!(
        request.url,
        "https://eodhd.com/api/eod/IWDA.AS?api_token=user-key-123&fmt=json&period=d&from=2026-11-23&to=2026-11-25"
    );
    assert!(request.body.is_none());
    assert!(request.headers.is_empty());

    assert_eq!(series.currency, Currency::new("EUR").unwrap());
    let closes: Vec<(String, String)> = series
        .closes
        .iter()
        .map(|c| (c.date.to_string(), c.close.to_string()))
        .collect();
    assert_eq!(
        closes,
        [
            ("2026-11-23", "126.76"),
            ("2026-11-24", "124.58"),
            ("2026-11-25", "122.34"),
        ]
        .map(|(d, c)| (d.to_string(), c.to_string()))
    );
}

#[test]
fn exchange_codes_follow_eodhd() {
    let cases = [
        ("US", "AAPL", "AAPL.US", "USD"),
        ("GY", "SAP", "SAP.XETRA", "EUR"),
        ("FP", "AIR", "AIR.PA", "EUR"),
        ("US", "BRK/B", "BRK-B.US", "USD"),
    ];
    for (exchange, ticker, symbol, currency) in cases {
        let http = Arc::new(RecordedHttp::new().respond(200, "[]"));
        let series = eodhd(&http)
            .daily_closes(
                &listing(exchange, ticker),
                date("2026-11-23"),
                date("2026-11-25"),
            )
            .unwrap();
        assert!(
            http.requests()[0]
                .url
                .starts_with(&format!("https://eodhd.com/api/eod/{symbol}?")),
            "{exchange} {ticker}: {}",
            http.requests()[0].url
        );
        assert_eq!(series.currency, Currency::new(currency).unwrap());
        assert!(series.closes.is_empty());
    }
}

#[test]
fn latest_close_is_the_most_recent_trading_day() {
    let http = Arc::new(RecordedHttp::new().respond(200, IWDA_AS));
    let (currency, close) = eodhd(&http)
        .latest_close(&listing("NA", "IWDA"), date("2026-11-26"))
        .unwrap();
    assert_eq!(currency, Currency::new("EUR").unwrap());
    assert_eq!(close.date, date("2026-11-25"));
    assert_eq!(close.close.to_string(), "122.34");
}

#[test]
fn venues_quoting_several_currencies_are_left_to_other_providers() {
    // The EOD rows carry no currency, and London/SIX quote one Instrument
    // in pence, pounds or dollars: never guess, and spend no API call.
    for exchange in ["LN", "SW", "XH"] {
        let http = Arc::new(RecordedHttp::new().respond(200, IWDA_AS));
        let result = eodhd(&http).daily_closes(
            &listing(exchange, "SWDA"),
            date("2026-11-23"),
            date("2026-11-25"),
        );
        assert_eq!(result, Err(ProviderError::NotFound), "{exchange}");
        assert!(http.requests().is_empty(), "{exchange}");
    }
}

#[test]
fn maps_failures_to_provider_errors() {
    type Expect = fn(&ProviderError) -> bool;
    let cases: [(u16, &str, Expect); 7] = [
        (401, UNAUTHENTICATED, |e| *e == ProviderError::Auth),
        (402, DAILY_LIMIT, |e| {
            *e == ProviderError::RateLimited { retry_after: None }
        }),
        // A valid key not entitled to this symbol: try another provider,
        // keep EODHD for the others.
        (403, FORBIDDEN, |e| *e == ProviderError::NotFound),
        (404, NOT_FOUND, |e| *e == ProviderError::NotFound),
        (502, "Bad Gateway", |e| {
            matches!(e, ProviderError::Unavailable(_))
        }),
        (200, "<html>maintenance</html>", |e| {
            matches!(e, ProviderError::Parse(_))
        }),
        (200, r#"[{"date":"2026-11-25"}]"#, |e| {
            matches!(e, ProviderError::Parse(_))
        }),
    ];
    for (status, body, expected) in cases {
        let http = Arc::new(RecordedHttp::new().respond(status, body));
        let error = eodhd(&http)
            .daily_closes(
                &listing("NA", "IWDA"),
                date("2026-11-23"),
                date("2026-11-25"),
            )
            .unwrap_err();
        assert!(expected(&error), "HTTP {status}: {error:?}");
    }
}

#[test]
fn the_per_minute_limit_carries_retry_after() {
    let http =
        Arc::new(RecordedHttp::new().respond_with_headers(429, &[("Retry-After", "7")], TOO_MANY));
    let error = eodhd(&http)
        .daily_closes(
            &listing("NA", "IWDA"),
            date("2026-11-23"),
            date("2026-11-25"),
        )
        .unwrap_err();
    assert_eq!(
        error,
        ProviderError::RateLimited {
            retry_after: Some(Duration::from_secs(7))
        }
    );
}

#[test]
fn transport_errors_never_reveal_the_key() {
    let http = Arc::new(
        RecordedHttp::new()
            .fail("connection reset for https://eodhd.com/api/eod/IWDA.AS?api_token=user-key-123"),
    );
    let error = eodhd(&http)
        .daily_closes(
            &listing("NA", "IWDA"),
            date("2026-11-23"),
            date("2026-11-25"),
        )
        .unwrap_err();
    let ProviderError::Unavailable(message) = &error else {
        panic!("{error:?}")
    };
    assert!(!message.contains(KEY), "{message}");
    assert!(!format!("{error:?}").contains(KEY));
}
