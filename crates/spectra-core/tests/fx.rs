//! Seam A: FX reference rates, Base Currency valuation and Offline Mode
//! through the facade, with fake in-memory providers.

mod common;

use std::sync::Arc;

use common::*;
use spectra_core::market::fake::{FakeFx, FakePrices, FakeResolver, RecordedHttp};
use spectra_core::market::{
    AssetType, ListingCandidate, ProviderError, Providers, RefreshFailure, RefreshReport,
    RefreshRequest,
};
use spectra_core::{AccountId, Currency, Holding, HoldingQuery, Money, NaiveDate, Spectra};

const ACME: &str = "NL0000000016";
const GLOBEX: &str = "US0000000028";

fn date(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

fn ccy(code: &str) -> Currency {
    Currency::new(code).unwrap()
}

fn money(amount: &str, currency: &str) -> Money {
    Money::new(amount.parse().unwrap(), ccy(currency))
}

fn listing(exchange: &str, ticker: &str, currency: &str) -> ListingCandidate {
    ListingCandidate {
        exchange: exchange.into(),
        ticker: ticker.into(),
        name: None,
        currency: Some(ccy(currency)),
        asset_type: AssetType::Stock,
    }
}

/// One single-currency order: trade row plus a 1.00 fee row (DEGIRO NL).
fn order(
    date: &str,
    id: u32,
    product: &str,
    description: &str,
    currency: &str,
    amount: &str,
) -> Vec<String> {
    let id = format!("00000000-0000-4000-8000-{id:012}");
    vec![
        format!(
            "{date},10:00,{date},{product},DEGIRO Transactiekosten en/of kosten van derden,,{currency},\"-1,00\",{currency},\"0,00\",{id}"
        ),
        format!(
            "{date},10:00,{date},{product},\"{description}\",,{currency},\"{amount}\",{currency},\"0,00\",{id}"
        ),
    ]
}

fn import(spectra: &Spectra, account: AccountId, orders: &[Vec<String>]) {
    let rows: Vec<&str> = orders.iter().rev().flatten().map(String::as_str).collect();
    spectra.commit_import(account, &nl_export(&rows)).unwrap();
}

struct World {
    spectra: Spectra,
    account: AccountId,
    resolver: Arc<FakeResolver>,
    prices: Arc<FakePrices>,
    fx: Arc<FakeFx>,
}

/// 10 ACME bought 2026-11-02 for 455 EUR + 1 EUR fee, and 2 GLOBEX bought
/// 2026-11-04 for 200 USD + 1 USD fee. Base Currency EUR.
fn world() -> World {
    let resolver = Arc::new(
        FakeResolver::new("FakeFIGI")
            .with(ACME, vec![listing("NA", "ACME", "EUR")])
            .with(GLOBEX, vec![listing("US", "GLBX", "USD")]),
    );
    let prices = Arc::new(FakePrices::new("FakeQuotes"));
    let fx = Arc::new(FakeFx::new("FakeECB"));
    let spectra = Spectra::open_in_memory().unwrap().with_providers(
        Providers::none()
            .with_resolver(resolver.clone())
            .with_prices(prices.clone())
            .with_fx(fx.clone()),
    );
    let account = spectra.create_account("DEGIRO").unwrap().id;
    import(
        &spectra,
        account,
        &[
            order(
                "02-11-2026",
                1,
                &format!("ACME HOLDING NV,{ACME}"),
                "Koop 10 @ 45,5 EUR",
                "EUR",
                "-455,00",
            ),
            order(
                "04-11-2026",
                2,
                &format!("GLOBEX CORP,{GLOBEX}"),
                "Koop 2 @ 100 USD",
                "USD",
                "-200,00",
            ),
        ],
    );
    World {
        spectra,
        account,
        resolver,
        prices,
        fx,
    }
}

fn refresh(spectra: &Spectra, today: &str, force: bool) -> RefreshReport {
    spectra
        .refresh_market_data(&RefreshRequest {
            today: date(today),
            force,
        })
        .unwrap()
}

fn fx_failures(report: &RefreshReport) -> Vec<&RefreshFailure> {
    report
        .failures
        .iter()
        .filter(|f| f.subject == "FX rates")
        .collect()
}

fn holding(spectra: &Spectra, isin: &str) -> Holding {
    spectra
        .list_holdings(&HoldingQuery::default())
        .unwrap()
        .into_iter()
        .find(|h| h.instrument.isin == isin)
        .unwrap()
}

#[test]
fn refresh_seeds_reference_rates_from_a_week_before_the_first_transaction() {
    let w = world();
    w.fx.rate("USD", date("2026-11-03"), "1.1");
    w.fx.rate("USD", date("2026-11-25"), "1.2");

    let report = refresh(&w.spectra, "2026-11-26", false);
    assert_eq!(report.rates_added, 2);
    assert!(fx_failures(&report).is_empty(), "{report:#?}");
    // The Base Currency (EUR) needs no rate; USD from Trades and Listings.
    assert_eq!(
        w.fx.calls(),
        [(vec![ccy("USD")], date("2026-10-26"), date("2026-11-26"))]
    );

    // Then only what is missing, from the day after the last rate.
    refresh(&w.spectra, "2026-11-30", false);
    assert_eq!(
        w.fx.calls()[1],
        (vec![ccy("USD")], date("2026-11-26"), date("2026-11-30"))
    );
}

#[test]
fn rates_are_cached_with_source_and_fetch_time_and_carried_over_closed_days() {
    let w = world();
    w.fx.rate("USD", date("2026-11-06"), "1.25"); // a Friday
    refresh(&w.spectra, "2026-11-26", false);

    let rates = w.spectra.fx_rates().unwrap();
    let quote = rates.quote(ccy("USD"), date("2026-11-08")).unwrap();
    assert_eq!(quote.date, date("2026-11-06"));
    assert_eq!(quote.rate, "1.25".parse().unwrap());
    assert_eq!(quote.source, "FakeECB");
    assert!(!quote.fetched_at.is_empty());
    assert!(rates.quote(ccy("USD"), date("2026-11-05")).is_none());

    // 10 USD = 8 EUR; EUR→USD the other way; cross rates through the euro.
    assert_eq!(
        rates.convert(money("10", "USD"), ccy("EUR"), date("2026-11-09")),
        Some(money("8", "EUR"))
    );
    assert_eq!(
        rates.convert(money("8", "EUR"), ccy("USD"), date("2026-11-09")),
        Some(money("10", "USD"))
    );
    assert_eq!(
        rates.convert(money("10", "USD"), ccy("GBP"), date("2026-11-09")),
        None
    );
    assert_eq!(
        rates.convert(money("3", "GBP"), ccy("GBP"), date("2000-01-01")),
        Some(money("3", "GBP"))
    );
}

#[test]
fn fx_falls_back_to_the_next_provider_and_reports_when_all_fail() {
    let w = world();
    w.fx.fail_with(Some(ProviderError::Unavailable("HTTP 503".into())));
    let fallback = Arc::new(FakeFx::new("FakeFrankfurter"));
    fallback.rate("USD", date("2026-11-25"), "1.2");
    let spectra = w.spectra.with_providers(
        Providers::none()
            .with_resolver(w.resolver.clone())
            .with_prices(w.prices.clone())
            .with_fx(w.fx.clone())
            .with_fx(fallback.clone()),
    );

    let report = refresh(&spectra, "2026-11-26", false);
    assert_eq!(report.rates_added, 1);
    assert!(fx_failures(&report).is_empty(), "{report:#?}");
    let rates = spectra.fx_rates().unwrap();
    assert_eq!(
        rates.quote(ccy("USD"), date("2026-11-26")).unwrap().source,
        "FakeFrankfurter"
    );

    fallback.fail_with(Some(ProviderError::NotFound));
    let report = refresh(&spectra, "2026-11-27", true);
    let failures = fx_failures(&report);
    assert_eq!(failures.len(), 1, "{report:#?}");
    assert_eq!(failures[0].source, "FakeECB, FakeFrankfurter");
}

#[test]
fn offline_mode_calls_no_provider_and_keeps_cached_data_usable() {
    let w = world();
    w.prices
        .close("NA", "ACME", "EUR", date("2026-11-25"), "50");
    w.fx.rate("USD", date("2026-11-25"), "1.25");
    refresh(&w.spectra, "2026-11-26", false);
    let calls = (
        w.resolver.calls().len(),
        w.prices.calls().len(),
        w.fx.calls().len(),
    );

    w.spectra.set_offline_mode(true).unwrap();
    let report = refresh(&w.spectra, "2026-11-27", true);
    assert!(report.offline && report.skipped, "{report:#?}");
    assert_eq!(
        (
            w.resolver.calls().len(),
            w.prices.calls().len(),
            w.fx.calls().len()
        ),
        calls
    );
    let v = holding(&w.spectra, ACME).valuation.unwrap();
    assert_eq!(v.market_value, money("500", "EUR"));

    w.spectra.set_offline_mode(false).unwrap();
    let report = refresh(&w.spectra, "2026-11-27", true);
    assert!(!report.offline && !report.skipped);
    assert!(w.fx.calls().len() > calls.2);
}

#[test]
fn offline_mode_sends_no_request_with_the_keyless_providers() {
    let http = Arc::new(RecordedHttp::new().respond(200, "{}"));
    let spectra = Spectra::open_in_memory()
        .unwrap()
        .with_providers(Providers::keyless(http.clone()));
    let account = spectra.create_account("DEGIRO").unwrap().id;
    import(
        &spectra,
        account,
        &[order(
            "04-11-2026",
            2,
            &format!("GLOBEX CORP,{GLOBEX}"),
            "Koop 2 @ 100 USD",
            "USD",
            "-200,00",
        )],
    );
    spectra.set_offline_mode(true).unwrap();

    refresh(&spectra, "2026-11-26", true);
    spectra.list_holdings(&HoldingQuery::default()).unwrap();
    assert!(http.requests().is_empty(), "{:#?}", http.requests());

    // Online, the same facade does talk to them.
    spectra.set_offline_mode(false).unwrap();
    refresh(&spectra, "2026-11-26", true);
    assert!(!http.requests().is_empty());
}
