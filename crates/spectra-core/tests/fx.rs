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
use spectra_core::{
    AccountId, BaseDividendAmounts, Currency, DividendQuery, DividendSummary, Holding,
    HoldingQuery, Money, NaiveDate, Spectra,
};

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
    // As the app builds them: the configured chain (keyless + FX).
    let mut spectra = Spectra::open_in_memory().unwrap();
    spectra.configure_providers(http.clone()).unwrap();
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

    // Online, the same facade does talk to them, the ECB included.
    spectra.set_offline_mode(false).unwrap();
    refresh(&spectra, "2026-11-26", true);
    assert!(
        http.requests()
            .iter()
            .any(|r| r.url.starts_with("https://www.ecb.europa.eu/"))
    );
}

/// USD at 1.25 per EUR from 2026-11-02, 1.6 from 2026-11-25; closes on
/// 2026-11-25: ACME 50 EUR, GLOBEX 120 USD.
fn priced_world() -> World {
    let w = world();
    w.fx.rate("USD", date("2026-11-02"), "1.25");
    w.fx.rate("USD", date("2026-11-25"), "1.6");
    w.prices
        .close("NA", "ACME", "EUR", date("2026-11-25"), "50");
    w.prices
        .close("US", "GLBX", "USD", date("2026-11-25"), "120");
    refresh(&w.spectra, "2026-11-26", false);
    w
}

#[test]
fn without_a_rate_a_foreign_holding_has_no_base_currency_figures() {
    let w = world();
    assert!(holding(&w.spectra, GLOBEX).base.is_none());
    let acme = holding(&w.spectra, ACME).base.unwrap();
    assert_eq!(acme.cost_value, money("456", "EUR"));
}

#[test]
fn holdings_are_valued_in_the_base_currency_including_currency_effects() {
    let w = priced_world();

    let globex = holding(&w.spectra, GLOBEX);
    // Cost at the Trade date's rate: 201 USD / 1.25 = 160.80 EUR.
    let base = globex.base.as_ref().unwrap();
    assert_eq!(base.cost_value, money("160.8", "EUR"));
    assert_eq!(base.average_cost, money("80.4", "EUR"));
    let v = globex.valuation.unwrap();
    // Trading currency: 240 USD − 201 USD.
    assert_eq!(v.market_value, money("240", "USD"));
    assert_eq!(v.unrealized_pl, Some(money("39", "USD")));
    // Base Currency at the latest rate: 240 / 1.6 = 150 EUR, so the dollar's
    // fall turns a gain into a loss of 10.80 EUR (−6.72 %).
    let b = v.base.unwrap();
    assert_eq!(b.market_value, money("150", "EUR"));
    assert_eq!(b.unrealized_pl, Some(money("-10.8", "EUR")));
    assert_eq!(b.unrealized_pl_pct, Some("-6.72".parse().unwrap()));
    // Weights over the Portfolio in the Base Currency: 500 + 150.
    assert_eq!(v.weight, Some("23.08".parse().unwrap()));

    let acme = holding(&w.spectra, ACME).valuation.unwrap();
    let b = acme.base.unwrap();
    assert_eq!(b.market_value, money("500", "EUR"));
    assert_eq!(b.unrealized_pl, Some(money("44", "EUR")));
    assert_eq!(acme.weight, Some("76.92".parse().unwrap()));
}

#[test]
fn changing_the_base_currency_revalues_holdings() {
    let w = priced_world();
    w.spectra.set_base_currency(ccy("USD")).unwrap();

    let acme = holding(&w.spectra, ACME);
    // 456 EUR × 1.25 at the Trade date.
    assert_eq!(acme.base.unwrap().cost_value, money("570", "USD"));
    let b = acme.valuation.unwrap().base.unwrap();
    // 500 EUR × 1.6.
    assert_eq!(b.market_value, money("800", "USD"));
    assert_eq!(b.unrealized_pl, Some(money("230", "USD")));

    let globex = holding(&w.spectra, GLOBEX);
    assert_eq!(globex.base.unwrap().cost_value, money("201", "USD"));
    assert_eq!(
        globex.valuation.unwrap().base.unwrap().market_value,
        money("240", "USD")
    );
}

#[test]
fn a_base_currency_without_cached_rates_is_fetched_on_the_next_refresh() {
    let w = priced_world();
    w.fx.rate("GBP", date("2026-11-02"), "0.8");
    w.spectra.set_base_currency(ccy("GBP")).unwrap();
    assert!(holding(&w.spectra, ACME).base.is_none());

    refresh(&w.spectra, "2026-11-26", true);
    let (currencies, from, _) = w.fx.calls().last().unwrap().clone();
    assert_eq!(currencies, [ccy("GBP"), ccy("USD")]);
    assert_eq!(from, date("2026-10-26"));
    assert_eq!(
        holding(&w.spectra, ACME).base.unwrap().cost_value,
        money("364.8", "GBP")
    );
}

/// A Dividend with Dividendbelasting, both in `currency` (DEGIRO NL rows).
fn dividend(date: &str, product: &str, currency: &str, gross: &str, tax: &str) -> Vec<String> {
    vec![
        format!(
            "{date},07:00,{date},{product},Dividendbelasting,,{currency},\"-{tax}\",{currency},\"0,00\","
        ),
        format!(
            "{date},07:00,{date},{product},Dividend,,{currency},\"{gross}\",{currency},\"0,00\","
        ),
    ]
}

fn summary(spectra: &Spectra) -> DividendSummary {
    spectra
        .dividend_summary(&DividendQuery {
            account: None,
            today: date("2026-11-26"),
        })
        .unwrap()
}

fn base(gross: &str, tax: &str, net: &str, currency: &str) -> Option<BaseDividendAmounts> {
    Some(BaseDividendAmounts {
        gross: money(gross, currency),
        withholding_tax: money(tax, currency),
        net: money(net, currency),
    })
}

#[test]
fn dividend_totals_are_shown_in_the_base_currency() {
    let w = world();
    let account = w.spectra.list_accounts().unwrap()[0].id;
    import(
        &w.spectra,
        account,
        &[
            dividend(
                "20-11-2026",
                &format!("GLOBEX CORP,{GLOBEX}"),
                "USD",
                "10,00",
                "1,50",
            ),
            dividend(
                "21-11-2026",
                &format!("ACME HOLDING NV,{ACME}"),
                "EUR",
                "5,00",
                "0,75",
            ),
        ],
    );

    // Without a USD rate only the euro Dividend has a Base Currency value.
    let s = summary(&w.spectra);
    assert_eq!(s.base_currency, ccy("EUR"));
    assert_eq!(s.all_time_base, None);
    let acme = s
        .by_instrument
        .iter()
        .find(|i| i.instrument.isin == ACME)
        .unwrap();
    assert_eq!(acme.base, base("5", "0.75", "4.25", "EUR"));

    w.fx.rate("USD", date("2026-11-02"), "1.25");
    refresh(&w.spectra, "2026-11-26", false);
    // 10 / 1.50 / 8.50 USD at 1.25 = 8 / 1.20 / 6.80 EUR.
    let s = summary(&w.spectra);
    assert_eq!(s.all_time_base, base("13", "1.95", "11.05", "EUR"));
    assert_eq!(s.this_year_base, s.all_time_base);
    assert_eq!(s.last_year_base, base("0", "0", "0", "EUR"));
    assert_eq!(s.by_month[0].period, "2026-11");
    assert_eq!(s.by_month[0].base, s.all_time_base);
    assert_eq!(s.by_year[0].base, s.all_time_base);
    let globex = s
        .by_instrument
        .iter()
        .find(|i| i.instrument.isin == GLOBEX)
        .unwrap();
    assert_eq!(globex.base, base("8", "1.2", "6.8", "EUR"));

    // In US dollars: 10 + 5 × 1.25.
    w.spectra.set_base_currency(ccy("USD")).unwrap();
    let s = summary(&w.spectra);
    assert_eq!(s.base_currency, ccy("USD"));
    assert_eq!(s.all_time_base, base("16.25", "2.44", "13.81", "USD"));
}

#[test]
fn a_fee_charged_in_another_currency_than_the_trade_settled_in_is_part_of_its_cost() {
    let w = world();
    let account = w.spectra.list_accounts().unwrap()[0].id;
    // 2 INITECH bought for 300 USD from USD cash (no conversion), with the
    // fee of 2.00 charged in EUR.
    let id = "00000000-0000-4000-8000-000000000009";
    let product = "INITECH INC,US0000000036";
    w.spectra
        .commit_import(
            account,
            &nl_export(&[
                &format!("05-11-2026,10:00,05-11-2026,{product},DEGIRO Transactiekosten en/of kosten van derden,,EUR,\"-2,00\",EUR,\"0,00\",{id}"),
                &format!("05-11-2026,10:00,05-11-2026,{product},\"Koop 2 @ 150 USD\",,USD,\"-300,00\",USD,\"0,00\",{id}"),
            ]),
        )
        .unwrap();
    w.fx.rate("USD", date("2026-11-02"), "1.25");
    refresh(&w.spectra, "2026-11-26", false);

    let initech = holding(&w.spectra, "US0000000036");
    // Trading currency: 300 USD + 2 EUR × 1.25 at the Trade date.
    let trading = initech
        .trading
        .expect("fee converted at the reference rate");
    assert_eq!(trading.cost_value, money("302.5", "USD"));
    // Base Currency: 300 USD / 1.25 + 2 EUR.
    assert_eq!(initech.base.unwrap().cost_value, money("242", "EUR"));
}
