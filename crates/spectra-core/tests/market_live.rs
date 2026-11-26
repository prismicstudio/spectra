//! Contract tests against the live keyless providers. Ignored by default
//! (network, third-party availability); run with
//! `cargo test -p spectra-core --test market_live -- --ignored`.
//! Only public, well-known identifiers are sent.

use std::sync::Arc;

use spectra_core::NaiveDate;
use spectra_core::market::{
    ListingRef, ListingResolver, OpenFigi, PriceProvider, UreqClient, Yahoo,
};

#[test]
#[ignore = "network"]
fn openfigi_resolves_apple() {
    let figi = OpenFigi::new(Arc::new(UreqClient::default()));
    let listings = figi.resolve(&["US0378331005".into()]).remove(0).unwrap();
    assert!(
        listings
            .iter()
            .any(|l| l.exchange == "US" && l.ticker == "AAPL")
    );
}

#[test]
#[ignore = "network"]
fn yahoo_prices_apple() {
    let yahoo = Yahoo::new(Arc::new(UreqClient::default()));
    let today = chrono_today();
    let (currency, close) = yahoo
        .latest_close(
            &ListingRef {
                exchange: "US".into(),
                ticker: "AAPL".into(),
            },
            today,
        )
        .unwrap();
    assert_eq!(currency.as_str(), "USD");
    assert!(close.date <= today);
}

fn chrono_today() -> NaiveDate {
    spectra_core::market::RefreshRequest::now(false).today
}
