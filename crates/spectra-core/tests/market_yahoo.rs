//! Seam B: the Yahoo chart price provider against HTTP response fixtures.
//!
//! Fixtures are recorded responses (2026-11-16..25, headers dropped); the
//! `null`-close case is inline because no recorded range had one.

use std::sync::Arc;

use spectra_core::market::fake::RecordedHttp;
use spectra_core::market::{ListingRef, PriceProvider, ProviderError, Yahoo};
use spectra_core::{Currency, NaiveDate};

const IWDA_AS: &str = include_str!("fixtures/market/yahoo/chart-iwda-as.json");
const SWDA_L: &str = include_str!("fixtures/market/yahoo/chart-swda-l.json");
const AAPL: &str = include_str!("fixtures/market/yahoo/chart-aapl.json");
const NOT_FOUND: &str = include_str!("fixtures/market/yahoo/chart-not-found.json");
const RATE_LIMITED: &str = include_str!("fixtures/market/yahoo/chart-429.txt");

fn date(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

fn listing(exchange: &str, ticker: &str) -> ListingRef {
    ListingRef {
        exchange: exchange.into(),
        ticker: ticker.into(),
    }
}

fn yahoo(http: &Arc<RecordedHttp>) -> Yahoo {
    Yahoo::new(http.clone()).without_rate_limit()
}

#[test]
fn daily_closes_use_the_exchange_suffix_and_local_dates() {
    let http = Arc::new(RecordedHttp::new().respond(200, IWDA_AS));
    let series = yahoo(&http)
        .daily_closes(
            &listing("NA", "IWDA"),
            date("2026-11-16"),
            date("2026-11-25"),
        )
        .unwrap();

    let request = &http.requests()[0];
    // 2026-11-16T00:00Z .. 2026-11-26T00:00Z; nothing but symbol and dates.
    assert_eq!(
        request.url,
        "https://query1.finance.yahoo.com/v8/finance/chart/IWDA.AS?interval=1d&period1=1794787200&period2=1795651200"
    );
    assert!(request.body.is_none());

    assert_eq!(series.currency, Currency::new("EUR").unwrap());
    let closes: Vec<(String, String)> = series
        .closes
        .iter()
        .map(|c| (c.date.to_string(), c.close.to_string()))
        .collect();
    // Float closes rounded to 4 dp.
    assert_eq!(
        closes,
        [
            ("2026-11-16", "129.99"),
            ("2026-11-17", "127.19"),
            ("2026-11-18", "127.1"),
            ("2026-11-19", "126.73"),
            ("2026-11-20", "122.71"),
            ("2026-11-23", "126.76"),
            ("2026-11-24", "124.58"),
            ("2026-11-25", "122.34"),
        ]
        .map(|(d, c)| (d.to_string(), c.to_string()))
    );
}

#[test]
fn null_closes_are_skipped() {
    let body = r#"{"chart":{"result":[{"meta":{"currency":"EUR","gmtoffset":3600},
        "timestamp":[1794816000,1794902400],
        "indicators":{"quote":[{"close":[null,127.19000244140625]}]}}],"error":null}}"#;
    let http = Arc::new(RecordedHttp::new().respond(200, body));
    let series = yahoo(&http)
        .daily_closes(
            &listing("NA", "IWDA"),
            date("2026-11-16"),
            date("2026-11-25"),
        )
        .unwrap();
    assert_eq!(series.closes.len(), 1);
    assert_eq!(series.closes[0].date, date("2026-11-17"));
}

#[test]
fn us_listings_have_no_suffix_and_dates_follow_new_york() {
    let http = Arc::new(RecordedHttp::new().respond(200, AAPL));
    let series = yahoo(&http)
        .daily_closes(
            &listing("US", "AAPL"),
            date("2026-11-16"),
            date("2026-11-25"),
        )
        .unwrap();
    assert!(http.requests()[0].url.contains("/chart/AAPL?"));
    assert_eq!(series.currency, Currency::new("USD").unwrap());
    assert_eq!(series.closes[0].date, date("2026-11-16"));
    assert_eq!(series.closes[0].close.to_string(), "352.78");
}

#[test]
fn london_pence_are_converted_to_pounds() {
    let http = Arc::new(RecordedHttp::new().respond(200, SWDA_L));
    let series = yahoo(&http)
        .daily_closes(
            &listing("LN", "SWDA"),
            date("2026-11-16"),
            date("2026-11-25"),
        )
        .unwrap();
    assert!(http.requests()[0].url.contains("/chart/SWDA.L?"));
    assert_eq!(series.currency, Currency::new("GBP").unwrap());
    assert_eq!(series.closes[0].close.to_string(), "108.49");
}

#[test]
fn latest_close_is_the_most_recent_trading_day() {
    let http = Arc::new(RecordedHttp::new().respond(200, IWDA_AS));
    let (currency, close) = yahoo(&http)
        .latest_close(&listing("NA", "IWDA"), date("2026-11-26"))
        .unwrap();
    assert_eq!(currency, Currency::new("EUR").unwrap());
    assert_eq!(close.date, date("2026-11-25"));
    assert_eq!(close.close.to_string(), "122.34");
}

#[test]
fn an_unpriceable_exchange_is_not_found_without_a_request() {
    let http = Arc::new(RecordedHttp::new().respond(200, IWDA_AS));
    let result = yahoo(&http).daily_closes(
        &listing("XH", "IWDA"),
        date("2026-11-16"),
        date("2026-11-25"),
    );
    assert_eq!(result, Err(ProviderError::NotFound));
    assert!(http.requests().is_empty());
}

#[test]
fn maps_failures_to_provider_errors() {
    type Expect = fn(&ProviderError) -> bool;
    let cases: [(u16, &str, Expect); 5] = [
        (404, NOT_FOUND, |e| *e == ProviderError::NotFound),
        (200, NOT_FOUND, |e| *e == ProviderError::NotFound),
        (429, RATE_LIMITED, |e| {
            matches!(e, ProviderError::RateLimited { .. })
        }),
        (502, "Bad Gateway", |e| {
            matches!(e, ProviderError::Unavailable(_))
        }),
        (200, "<html>consent</html>", |e| {
            matches!(e, ProviderError::Parse(_))
        }),
    ];
    for (status, body, expected) in cases {
        let http = Arc::new(RecordedHttp::new().respond(status, body));
        let error = yahoo(&http)
            .daily_closes(
                &listing("NA", "IWDA"),
                date("2026-11-16"),
                date("2026-11-25"),
            )
            .unwrap_err();
        assert!(expected(&error), "HTTP {status}: {error:?}");
    }
}

#[test]
fn a_symbol_yahoo_does_not_know_falls_back_to_the_next_suffix_of_the_exchange() {
    let http = Arc::new(
        RecordedHttp::new()
            .respond(404, NOT_FOUND)
            .respond(200, IWDA_AS),
    );
    let series = yahoo(&http)
        .daily_closes(
            &listing("GR", "2KQ"),
            date("2026-11-16"),
            date("2026-11-25"),
        )
        .unwrap();

    let symbols: Vec<String> = http
        .requests()
        .iter()
        .map(|r| {
            r.url
                .split('?')
                .next()
                .unwrap()
                .rsplit('/')
                .next()
                .unwrap()
                .to_owned()
        })
        .collect();
    assert_eq!(symbols, vec!["2KQ.DE", "2KQ.F"]);
    assert!(!series.closes.is_empty());
}

#[test]
fn a_symbol_without_closes_over_a_week_falls_back_to_the_next_suffix() {
    let empty = r#"{"chart":{"result":[{"meta":{"currency":"EUR","gmtoffset":3600},"timestamp":[],"indicators":{"quote":[{"close":[]}]}}],"error":null}}"#;
    let http = Arc::new(
        RecordedHttp::new()
            .respond(200, empty)
            .respond(200, IWDA_AS),
    );
    let series = yahoo(&http)
        .daily_closes(
            &listing("GR", "2KQ"),
            date("2026-11-16"),
            date("2026-11-25"),
        )
        .unwrap();

    assert_eq!(http.requests().len(), 2);
    assert!(!series.closes.is_empty());
}
