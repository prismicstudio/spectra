//! Seam A: a Listing's price history for the Holding price chart, fetched
//! once from the history provider, through the facade with fakes.

mod common;

use std::sync::{Arc, Mutex};

use common::*;
use spectra_core::market::fake::{FakePrices, FakeResolver};
use spectra_core::market::{AssetType, ListingCandidate, Providers, RefreshRequest};
use spectra_core::{AccountId, Currency, NaiveDate, Spectra};

const ACME: &str = "NL0000000016";

fn date(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

fn ccy(code: &str) -> Currency {
    Currency::new(code).unwrap()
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

/// One single-currency order: trade row plus a 1.00 fee row.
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

fn acme() -> String {
    format!("ACME HOLDING NV,{ACME}")
}

/// Imports rows given oldest first.
fn import(spectra: &Spectra, account: AccountId, rows: &[Vec<String>]) {
    let rows: Vec<&str> = rows.iter().rev().flatten().map(String::as_str).collect();
    spectra.commit_import(account, &nl_export(&rows)).unwrap();
}

struct World {
    spectra: Spectra,
    account: AccountId,
    prices: Arc<FakePrices>,
    history: Arc<FakePrices>,
}

fn world() -> World {
    let resolver =
        Arc::new(FakeResolver::new("FakeFIGI").with(ACME, vec![listing("NA", "ACME", "EUR")]));
    let prices = Arc::new(FakePrices::new("FakeQuotes"));
    let history = Arc::new(FakePrices::new("FakeHistory"));
    let spectra = Spectra::open_in_memory().unwrap().with_providers(
        Providers::none()
            .with_resolver(resolver)
            .with_prices(prices.clone())
            .with_history(history.clone()),
    );
    let account = spectra.create_account("DEGIRO").unwrap().id;
    World {
        spectra,
        account,
        prices,
        history,
    }
}

fn refresh(spectra: &Spectra, today: &str) {
    spectra
        .refresh_market_data(&RefreshRequest {
            today: date(today),
            force: true,
        })
        .unwrap();
}

fn fetch(spectra: Spectra, today: &str) -> (Mutex<Spectra>, spectra_core::market::HistoryFetch) {
    let shared = Mutex::new(spectra);
    let report = Spectra::fetch_price_history_shared(&shared, ACME, date(today)).unwrap();
    (shared, report)
}

fn bought(w: &World) {
    import(
        &w.spectra,
        w.account,
        &[order(
            "03-11-2026",
            1,
            &acme(),
            "Koop 10 @ 45,5 EUR",
            "EUR",
            "-455,00",
        )],
    );
    w.prices
        .close("NA", "ACME", "EUR", date("2026-11-03"), "46");
    refresh(&w.spectra, "2026-11-06");
}

#[test]
fn history_before_the_holding_is_fetched_once_from_the_history_provider() {
    let w = world();
    bought(&w);
    w.history
        .close("NA", "ACME", "EUR", date("2020-01-02"), "20");
    w.history
        .close("NA", "ACME", "EUR", date("2026-11-03"), "46");
    w.history
        .close("NA", "ACME", "EUR", date("2026-11-05"), "47");

    let history = w.history.clone();
    let prices_calls = w.prices.calls().len();
    let (shared, report) = fetch(w.spectra, "2026-11-06");
    assert_eq!(report.failure, None);
    assert_eq!(report.added, 2);
    let calls = history.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(
        (calls[0].1, calls[0].2),
        (date("1900-01-01"), date("2026-11-06"))
    );

    let s = shared.lock().unwrap();
    let chart = s.price_history(ACME, date("2026-11-06")).unwrap();
    assert!(chart.complete);
    assert_eq!(chart.currency, Some(ccy("EUR")));
    assert_eq!(chart.exchange.as_deref(), Some("NA"));
    let closes: Vec<_> = chart
        .closes
        .iter()
        .map(|p| (p.date.to_string(), p.close.to_string()))
        .collect();
    assert_eq!(
        closes,
        [
            ("2020-01-02", "20"),
            ("2026-11-03", "46"),
            ("2026-11-05", "47")
        ]
        .map(|(d, c)| (d.to_string(), c.to_string()))
    );
    drop(s);

    // Complete and up to date: nothing more to ask.
    let report = Spectra::fetch_price_history_shared(&shared, ACME, date("2026-11-06")).unwrap();
    assert_eq!(report.added, 0);
    assert_eq!(history.calls().len(), 1);
    // The refresh does not fetch the history again either.
    shared
        .lock()
        .unwrap()
        .refresh_market_data(&RefreshRequest {
            today: date("2026-11-06"),
            force: true,
        })
        .unwrap();
    let (_, from, _) = w.prices.calls()[prices_calls].clone();
    assert_eq!(from, date("2026-11-05"));
}

#[test]
fn a_failing_history_provider_is_reported_and_keeps_the_stored_closes() {
    let w = world();
    bought(&w);
    w.history
        .fail_with(Some(spectra_core::market::ProviderError::RateLimited {
            retry_after: None,
        }));
    let (shared, report) = fetch(w.spectra, "2026-11-06");
    assert_eq!(report.failure.as_deref(), Some("FakeHistory: rate limited"));
    let chart = shared
        .lock()
        .unwrap()
        .price_history(ACME, date("2026-11-06"))
        .unwrap();
    assert!(!chart.complete);
    assert_eq!(chart.closes.len(), 1);
}

#[test]
fn offline_mode_asks_nothing() {
    let w = world();
    bought(&w);
    w.spectra.set_offline_mode(true).unwrap();
    let history = w.history.clone();
    let (_, report) = fetch(w.spectra, "2026-11-06");
    assert!(report.offline);
    assert!(history.calls().is_empty());
}

#[test]
fn a_closed_holding_gets_the_days_after_its_sale_once_the_history_is_complete() {
    let w = world();
    bought(&w);
    w.history
        .close("NA", "ACME", "EUR", date("2026-11-03"), "46");
    let history = w.history.clone();
    let (shared, _) = fetch(w.spectra, "2026-11-06");
    // Weeks later, with no refresh in between.
    let report = Spectra::fetch_price_history_shared(&shared, ACME, date("2026-11-27")).unwrap();
    assert_eq!(report.failure, None);
    let calls = history.calls();
    assert_eq!(calls.len(), 2);
    assert_eq!(
        (calls[1].1, calls[1].2),
        (date("2026-11-03"), date("2026-11-27"))
    );
}

#[test]
fn closes_fetched_before_a_later_split_are_shown_split_adjusted() {
    let w = world();
    // Bought now, split 2:1 far in the future: today's fetch predates it.
    import(
        &w.spectra,
        w.account,
        &[
            order(
                "03-11-2026",
                1,
                &acme(),
                "Koop 10 @ 45,5 EUR",
                "EUR",
                "-455,00",
            ),
            vec![
                format!(
                    "10-11-2099,07:30,10-11-2099,{},\"SPLIT AANPASSING: 20 ACME HOLDING NV @ 22,75 EUR ({ACME})\",,EUR,\"-455,00\",EUR,\"0,00\",",
                    acme()
                ),
                format!(
                    "10-11-2099,07:30,10-11-2099,{},\"SPLIT AANPASSING: 10 ACME HOLDING NV @ 45,5 EUR ({ACME})\",,EUR,\"455,00\",EUR,\"0,00\",",
                    acme()
                ),
            ],
        ],
    );
    w.prices
        .close("NA", "ACME", "EUR", date("2026-11-03"), "46");
    refresh(&w.spectra, "2026-11-06");

    let before = w.spectra.price_history(ACME, date("2099-11-09")).unwrap();
    assert_eq!(before.closes[0].close.to_string(), "46");
    let after = w.spectra.price_history(ACME, date("2099-11-11")).unwrap();
    assert_eq!(after.closes[0].close.to_string(), "23");
}
