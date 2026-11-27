//! Contract tests against the live keyless providers. Ignored by default
//! (network, third-party availability); run with
//! `cargo test -p spectra-core --test market_live -- --ignored`.
//! Only public, well-known identifiers are sent.

use std::sync::Arc;

use spectra_core::Currency;
use spectra_core::NaiveDate;
use spectra_core::market::{
    Ecb, Frankfurter, FxProvider, ListingRef, ListingResolver, OpenFigi, PriceProvider, UreqClient,
    Yahoo,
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

#[test]
#[ignore = "network"]
fn ecb_and_frankfurter_publish_dollar_rates() {
    let today = chrono_today();
    let usd = [Currency::new("USD").unwrap()];
    let from = today - chrono::Days::new(10);
    for provider in [
        &Ecb::new(Arc::new(UreqClient::default())) as &dyn FxProvider,
        &Frankfurter::new(Arc::new(UreqClient::default())),
    ] {
        let rates = provider.euro_rates(&usd, from, today).unwrap();
        assert!(!rates.is_empty(), "{}", provider.source());
        assert!(rates.iter().all(|r| r.currency == usd[0]));
    }
}

fn chrono_today() -> NaiveDate {
    spectra_core::market::RefreshRequest::now(false).today
}
