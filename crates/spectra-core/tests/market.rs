//! Seam A: Listing resolution, prices and Holding valuation through the
//! facade, with fake in-memory providers.

mod common;

use std::sync::Arc;

use common::*;
use spectra_core::market::fake::{FakePrices, FakeResolver};
use spectra_core::market::{
    AssetType, ListingCandidate, ProviderError, Providers, RefreshReport, RefreshRequest,
};
use spectra_core::{AccountId, Currency, Holding, HoldingQuery, Money, NaiveDate, Spectra};

const ACME: &str = "NL0000000016";
const GLOBEX: &str = "US0000000028";
const FUND: &str = "IE0000000003";

fn date(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

fn money(amount: &str, currency: &str) -> Money {
    Money::new(amount.parse().unwrap(), Currency::new(currency).unwrap())
}

fn listing(exchange: &str, ticker: &str, currency: Option<&str>) -> ListingCandidate {
    ListingCandidate {
        exchange: exchange.into(),
        ticker: ticker.into(),
        name: Some(format!("{ticker} on {exchange}")),
        currency: currency.map(|c| Currency::new(c).unwrap()),
        asset_type: AssetType::Stock,
    }
}

/// One single-currency order: trade row plus fee row (DEGIRO NL export).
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
}

/// A workspace holding 10 ACME (EUR, cost 456.00 incl. fee) bought on
/// 2026-11-02, with ACME listed in Amsterdam, Xetra and New York.
fn world() -> World {
    let resolver = Arc::new(FakeResolver::new("FakeFIGI").with(
        ACME,
        vec![
            listing("US", "ACMEY", Some("USD")),
            listing("GY", "AC1", Some("EUR")),
            listing("NA", "ACME", Some("EUR")),
        ],
    ));
    let prices = Arc::new(FakePrices::new("FakeQuotes"));
    let spectra = Spectra::open_in_memory().unwrap().with_providers(
        Providers::none()
            .with_resolver(resolver.clone())
            .with_prices(prices.clone()),
    );
    let account = spectra.create_account("DEGIRO").unwrap().id;
    import(
        &spectra,
        account,
        &[order(
            "02-11-2026",
            1,
            &format!("ACME HOLDING NV,{ACME}"),
            "Koop 10 @ 45,5 EUR",
            "EUR",
            "-455,00",
        )],
    );
    World {
        spectra,
        account,
        resolver,
        prices,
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

fn holdings(spectra: &Spectra) -> Vec<Holding> {
    spectra.list_holdings(&HoldingQuery::default()).unwrap()
}

fn holding(spectra: &Spectra, isin: &str) -> Holding {
    holdings(spectra)
        .into_iter()
        .find(|h| h.instrument.isin == isin)
        .unwrap()
}

fn chosen(spectra: &Spectra, isin: &str) -> (String, String) {
    let listings = spectra.listings(isin).unwrap();
    let chosen: Vec<_> = listings.iter().filter(|l| l.chosen).collect();
    assert_eq!(chosen.len(), 1, "{listings:#?}");
    (chosen[0].exchange.clone(), chosen[0].ticker.clone())
}

fn pair(exchange: &str, ticker: &str) -> (String, String) {
    (exchange.into(), ticker.into())
}

#[test]
fn a_holding_is_valued_at_the_latest_close_of_its_chosen_listing() {
    let w = world();
    w.prices
        .close("NA", "ACME", "EUR", date("2026-11-24"), "48");
    w.prices
        .close("NA", "ACME", "EUR", date("2026-11-25"), "50.16");

    let report = refresh(&w.spectra, "2026-11-26", false);
    assert!(!report.skipped);
    assert_eq!(report.resolved, [ACME]);
    assert_eq!(report.prices_added, 2);
    assert!(report.failures.is_empty(), "{report:#?}");

    let h = holding(&w.spectra, ACME);
    let v = h.valuation.expect("valued");
    assert_eq!((v.exchange.as_str(), v.ticker.as_str()), ("NA", "ACME"));
    assert_eq!(v.price.close, money("50.16", "EUR"));
    assert_eq!(v.price.date, date("2026-11-25"));
    assert_eq!(v.price.source, "FakeQuotes");
    assert!(!v.price.fetched_at.is_empty());
    assert!(!v.price.stale);
    // 10 × 50.16 = 501.60; cost 456.00 (incl. 1.00 fee) → +45.60 = +10%.
    assert_eq!(v.market_value, money("501.6", "EUR"));
    assert_eq!(v.unrealized_pl, Some(money("45.6", "EUR")));
    assert_eq!(v.unrealized_pl_pct, Some("10".parse().unwrap()));
    assert_eq!(v.weight, Some("100".parse().unwrap()));
}

#[test]
fn without_prices_a_holding_has_no_valuation() {
    let w = world();
    assert!(holding(&w.spectra, ACME).valuation.is_none());
    refresh(&w.spectra, "2026-11-26", false);
    assert!(holding(&w.spectra, ACME).valuation.is_none());
}

#[test]
fn listing_choice_prefers_the_trades_currency_then_the_home_exchange() {
    let w = world();
    refresh(&w.spectra, "2026-11-26", false);
    // EUR Trades rule out New York; NL ISIN → Amsterdam over Xetra.
    assert_eq!(chosen(&w.spectra, ACME), pair("NA", "ACME"));
    let listings = w.spectra.listings(ACME).unwrap();
    assert_eq!(listings.len(), 3);
    assert!(listings.iter().all(|l| !l.overridden));
    let ny = listings.iter().find(|l| l.exchange == "US").unwrap();
    assert_eq!(ny.currency, Some(Currency::new("USD").unwrap()));
    assert_eq!(ny.asset_type, AssetType::Stock);
}

#[test]
fn listing_choice_for_a_foreign_currency_trade() {
    let w = world();
    w.resolver.set(
        GLOBEX,
        Ok(vec![
            listing("GY", "GBX1", Some("EUR")),
            listing("NA", "GLOBX", Some("EUR")),
            listing("US", "GLBX", Some("USD")),
        ]),
    );
    import(
        &w.spectra,
        w.account,
        &[order(
            "03-11-2026",
            2,
            &format!("GLOBEX CORP,{GLOBEX}"),
            "Koop 2 @ 100 USD",
            "USD",
            "-200,00",
        )],
    );
    refresh(&w.spectra, "2026-11-26", false);
    assert_eq!(chosen(&w.spectra, GLOBEX), pair("US", "GLBX"));
}

#[test]
fn a_fund_without_home_exchange_prefers_amsterdam_and_unknown_currency_venues_are_a_fallback() {
    let w = world();
    w.resolver.set(
        FUND,
        Ok(vec![
            listing("LN", "FNDL", None),
            listing("IM", "FNDM", Some("EUR")),
            listing("NA", "FNDA", Some("EUR")),
        ]),
    );
    import(
        &w.spectra,
        w.account,
        &[order(
            "03-11-2026",
            2,
            &format!("WORLD FUND,{FUND}"),
            "Koop 2 @ 100 EUR",
            "EUR",
            "-200,00",
        )],
    );
    refresh(&w.spectra, "2026-11-26", false);
    assert_eq!(chosen(&w.spectra, FUND), pair("NA", "FNDA"));
}

#[test]
fn without_home_exchange_the_composite_german_listing_comes_after_primary_venues() {
    // A Jersey ETC: four EUR Listings, no home exchange.
    let jersey = "JE0000000003";
    let w = world();
    w.resolver.set(
        jersey,
        Ok(vec![
            listing("GR", "ETCG", Some("EUR")),
            listing("GY", "ETCY", Some("EUR")),
            listing("IM", "ETCM", Some("EUR")),
            listing("NA", "ETCA", Some("EUR")),
        ]),
    );
    import(
        &w.spectra,
        w.account,
        &[order(
            "03-11-2026",
            2,
            &format!("SILVER ETC,{jersey}"),
            "Koop 1 @ 30 EUR",
            "EUR",
            "-30,00",
        )],
    );
    refresh(&w.spectra, "2026-11-26", false);
    assert_eq!(chosen(&w.spectra, jersey), pair("NA", "ETCA"));
}

#[test]
fn listing_choice_falls_back_to_a_stable_tiebreak() {
    // A Cayman ISIN has no home exchange; no Listing in the Trades' currency.
    let cayman = "KYG000000004";
    let w = world();
    w.resolver.set(
        cayman,
        Ok(vec![
            listing("SS", "CAYS", Some("SEK")),
            listing("LN", "CAYL", None),
            listing("FP", "CAYP", Some("EUR")),
            listing("FP", "CAYA", Some("EUR")),
        ]),
    );
    import(
        &w.spectra,
        w.account,
        &[order(
            "03-11-2026",
            2,
            &format!("CAYMAN CO,{cayman}"),
            "Koop 1 @ 10 CHF",
            "CHF",
            "-10,00",
        )],
    );
    refresh(&w.spectra, "2026-11-26", false);
    // No CHF Listing: the unknown-currency venue is the best match.
    assert_eq!(chosen(&w.spectra, cayman), pair("LN", "CAYL"));

    // With only known, non-matching currencies: the preferred exchange,
    // then the lowest ticker.
    let other = "KYG000000012";
    w.resolver.set(
        other,
        Ok(vec![
            listing("SS", "OTHS", Some("SEK")),
            listing("FP", "OTHP", Some("EUR")),
            listing("FP", "OTHA", Some("EUR")),
        ]),
    );
    import(
        &w.spectra,
        w.account,
        &[order(
            "04-11-2026",
            3,
            &format!("OTHER CO,{other}"),
            "Koop 1 @ 10 CHF",
            "CHF",
            "-10,00",
        )],
    );
    refresh(&w.spectra, "2026-11-27", false);
    assert_eq!(chosen(&w.spectra, other), pair("FP", "OTHA"));
}

#[test]
fn a_listing_override_wins_and_survives_refreshes() {
    let w = world();
    w.prices
        .close("NA", "ACME", "EUR", date("2026-11-25"), "50");
    w.prices
        .close("GY", "AC1", "EUR", date("2026-11-25"), "49.9");
    refresh(&w.spectra, "2026-11-26", false);

    let xetra = w
        .spectra
        .listings(ACME)
        .unwrap()
        .into_iter()
        .find(|l| l.exchange == "GY")
        .unwrap();
    w.spectra
        .set_listing_override(ACME, Some(xetra.id))
        .unwrap();
    assert_eq!(chosen(&w.spectra, ACME), pair("GY", "AC1"));
    assert!(
        w.spectra
            .listings(ACME)
            .unwrap()
            .iter()
            .any(|l| l.chosen && l.overridden)
    );

    refresh(&w.spectra, "2026-11-27", true);
    assert_eq!(chosen(&w.spectra, ACME), pair("GY", "AC1"));
    let v = holding(&w.spectra, ACME).valuation.unwrap();
    assert_eq!(
        (v.exchange.as_str(), v.price.close),
        ("GY", money("49.9", "EUR"))
    );

    w.spectra.set_listing_override(ACME, None).unwrap();
    assert_eq!(chosen(&w.spectra, ACME), pair("NA", "ACME"));
}

#[test]
fn an_override_must_be_a_listing_of_that_instrument() {
    let w = world();
    w.resolver
        .set(GLOBEX, Ok(vec![listing("US", "GLBX", Some("USD"))]));
    import(
        &w.spectra,
        w.account,
        &[order(
            "03-11-2026",
            2,
            &format!("GLOBEX CORP,{GLOBEX}"),
            "Koop 2 @ 100 USD",
            "USD",
            "-200,00",
        )],
    );
    refresh(&w.spectra, "2026-11-26", false);
    let globex = w.spectra.listings(GLOBEX).unwrap()[0].id;
    assert!(w.spectra.set_listing_override(ACME, Some(globex)).is_err());
}

#[test]
fn instruments_are_resolved_once() {
    let w = world();
    refresh(&w.spectra, "2026-11-26", false);
    refresh(&w.spectra, "2026-11-27", false);
    refresh(&w.spectra, "2026-11-28", true);
    assert_eq!(w.resolver.calls(), [vec![ACME.to_string()]]);
}

#[test]
fn an_isin_no_provider_knows_is_reported_and_not_asked_again() {
    let w = world();
    import(
        &w.spectra,
        w.account,
        &[order(
            "03-11-2026",
            2,
            &format!("GLOBEX CORP,{GLOBEX}"),
            "Koop 2 @ 100 USD",
            "USD",
            "-200,00",
        )],
    );
    let report = refresh(&w.spectra, "2026-11-26", false);
    assert_eq!(report.unresolved, [GLOBEX]);
    assert!(w.spectra.listings(GLOBEX).unwrap().is_empty());
    assert!(holding(&w.spectra, GLOBEX).valuation.is_none());

    refresh(&w.spectra, "2026-11-27", false);
    assert_eq!(w.resolver.calls().len(), 1);
}

#[test]
fn a_resolver_outage_is_retried_on_the_next_refresh() {
    let w = world();
    w.resolver
        .set(ACME, Err(ProviderError::Unavailable("timeout".into())));
    let report = refresh(&w.spectra, "2026-11-26", false);
    assert_eq!(report.failures.len(), 1);
    assert_eq!(report.failures[0].subject, ACME);
    assert!(report.resolved.is_empty());

    w.resolver
        .set(ACME, Ok(vec![listing("NA", "ACME", Some("EUR"))]));
    let report = refresh(&w.spectra, "2026-11-27", false);
    assert_eq!(report.resolved, [ACME]);
}

#[test]
fn refresh_fetches_only_missing_days() {
    let w = world();
    w.prices
        .close("NA", "ACME", "EUR", date("2026-11-25"), "50");
    refresh(&w.spectra, "2026-11-26", false);
    // First fetch: from the first Trade.
    assert_eq!(w.prices.calls()[0].1, date("2026-11-02"));
    assert_eq!(w.prices.calls()[0].2, date("2026-11-26"));

    w.prices
        .close("NA", "ACME", "EUR", date("2026-11-27"), "51");
    let report = refresh(&w.spectra, "2026-11-30", false);
    let (listing, from, to) = w.prices.calls()[1].clone();
    assert_eq!(
        (listing.exchange.as_str(), listing.ticker.as_str()),
        ("NA", "ACME")
    );
    // Again from the latest stored close on, which may have been a live bar.
    assert_eq!((from, to), (date("2026-11-25"), date("2026-11-30")));
    assert_eq!(report.prices_added, 1);
    let v = holding(&w.spectra, ACME).valuation.unwrap();
    assert_eq!(
        (v.price.date, v.price.close),
        (date("2026-11-27"), money("51", "EUR"))
    );
}

#[test]
fn the_latest_stored_close_is_replaced_by_the_next_refresh() {
    let w = world();
    // A live bar during the session of 2026-11-26.
    w.prices
        .close("NA", "ACME", "EUR", date("2026-11-26"), "50.10");
    refresh(&w.spectra, "2026-11-26", false);

    // The session's final close, published after the live bar was stored
    // (served after it, so it is the one kept).
    w.prices
        .close("NA", "ACME", "EUR", date("2026-11-26"), "50.25");
    let report = refresh(&w.spectra, "2026-11-27", false);
    assert_eq!(report.prices_added, 0);
    let v = holding(&w.spectra, ACME).valuation.unwrap();
    assert_eq!(
        (v.price.date, v.price.close),
        (date("2026-11-26"), money("50.25", "EUR"))
    );
}

#[test]
fn automatic_refresh_runs_at_most_once_a_day_and_manual_refresh_forces_it() {
    let w = world();
    w.prices
        .close("NA", "ACME", "EUR", date("2026-11-25"), "50");
    refresh(&w.spectra, "2026-11-26", false);
    let calls = w.prices.calls().len();

    let again = refresh(&w.spectra, "2026-11-26", false);
    assert!(again.skipped);
    assert_eq!(w.prices.calls().len(), calls);

    let manual = refresh(&w.spectra, "2026-11-26", true);
    assert!(!manual.skipped);
    assert_eq!(w.prices.calls().len(), calls + 1);

    assert!(!refresh(&w.spectra, "2026-11-27", false).skipped);
}

#[test]
fn a_failing_price_source_keeps_the_last_price_with_a_stale_warning() {
    let w = world();
    w.prices
        .close("NA", "ACME", "EUR", date("2026-11-25"), "50");
    refresh(&w.spectra, "2026-11-26", false);

    w.prices
        .fail_with(Some(ProviderError::RateLimited { retry_after: None }));
    let report = refresh(&w.spectra, "2026-11-27", false);
    assert_eq!(report.failures.len(), 1);
    assert_eq!(report.failures[0].subject, "ACME (NA)");
    assert_eq!(report.failures[0].source, "FakeQuotes");

    let v = holding(&w.spectra, ACME).valuation.unwrap();
    assert_eq!(v.price.close, money("50", "EUR"));
    assert!(v.price.stale);

    w.prices.fail_with(None);
    refresh(&w.spectra, "2026-11-28", false);
    assert!(!holding(&w.spectra, ACME).valuation.unwrap().price.stale);
}

#[test]
fn prices_fall_back_to_the_next_provider() {
    let resolver = Arc::new(
        FakeResolver::new("FakeFIGI").with(ACME, vec![listing("NA", "ACME", Some("EUR"))]),
    );
    let first = Arc::new(FakePrices::new("First"));
    first.fail_with(Some(ProviderError::Unavailable("down".into())));
    let fallback = Arc::new(FakePrices::new("Fallback"));
    fallback.close("NA", "ACME", "EUR", date("2026-11-25"), "50");
    let spectra = Spectra::open_in_memory().unwrap().with_providers(
        Providers::none()
            .with_resolver(resolver)
            .with_prices(first.clone())
            .with_prices(fallback.clone()),
    );
    let account = spectra.create_account("DEGIRO").unwrap().id;
    import(
        &spectra,
        account,
        &[order(
            "02-11-2026",
            1,
            &format!("ACME HOLDING NV,{ACME}"),
            "Koop 10 @ 45,5 EUR",
            "EUR",
            "-455,00",
        )],
    );

    let report = refresh(&spectra, "2026-11-26", false);
    assert!(report.failures.is_empty(), "{report:#?}");
    assert_eq!(
        holding(&spectra, ACME).valuation.unwrap().price.source,
        "Fallback"
    );

    refresh(&spectra, "2026-11-27", false);
    assert_eq!(first.calls().len(), 2, "asked first again");
    assert_eq!(fallback.calls().len(), 2);
}

/// ACME bought on 2026-11-02 and fully sold on 2026-11-10.
fn sell_all_acme(w: &World) {
    import(
        &w.spectra,
        w.account,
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
                "10-11-2026",
                2,
                &format!("ACME HOLDING NV,{ACME}"),
                "Verkoop 10 @ 47 EUR",
                "EUR",
                "470,00",
            ),
        ],
    );
}

#[test]
fn a_closed_holding_is_priced_only_over_the_days_it_was_held() {
    let w = world();
    sell_all_acme(&w);
    for (day, close) in [
        ("2026-11-09", "46"),
        ("2026-11-10", "47"),
        ("2026-11-11", "48"),
    ] {
        w.prices.close("NA", "ACME", "EUR", date(day), close);
    }
    let report = refresh(&w.spectra, "2026-11-26", false);
    let calls = w.prices.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(
        (calls[0].1, calls[0].2),
        (date("2026-11-02"), date("2026-11-10"))
    );
    assert_eq!(report.prices_added, 2);
    let all = w
        .spectra
        .list_holdings(&HoldingQuery {
            account: None,
            include_closed: true,
        })
        .unwrap();
    assert!(all[0].closed && all[0].valuation.is_none());
}

#[test]
fn a_closed_holding_priced_up_to_its_close_is_not_fetched_again() {
    let w = world();
    sell_all_acme(&w);
    w.prices
        .close("NA", "ACME", "EUR", date("2026-11-10"), "47");
    refresh(&w.spectra, "2026-11-26", false);
    refresh(&w.spectra, "2026-11-27", false);
    refresh(&w.spectra, "2026-11-28", true);
    assert_eq!(w.prices.calls().len(), 1);
}

#[test]
fn a_closed_holding_without_a_close_on_its_close_date_is_not_fetched_again() {
    let w = world();
    sell_all_acme(&w);
    w.prices
        .close("NA", "ACME", "EUR", date("2026-11-06"), "46");
    refresh(&w.spectra, "2026-11-26", false);
    refresh(&w.spectra, "2026-11-27", false);
    refresh(&w.spectra, "2026-11-28", true);
    assert_eq!(w.prices.calls().len(), 1);
}

#[test]
fn a_closed_holding_sold_today_is_fetched_again_once_its_close_date_is_over() {
    let w = world();
    sell_all_acme(&w);
    w.prices
        .close("NA", "ACME", "EUR", date("2026-11-05"), "46");
    // Sold out today: today's close may not be published yet.
    refresh(&w.spectra, "2026-11-10", false);
    w.prices
        .close("NA", "ACME", "EUR", date("2026-11-10"), "47");
    refresh(&w.spectra, "2026-11-11", false);
    refresh(&w.spectra, "2026-11-12", false);
    let calls = w.prices.calls();
    assert_eq!(calls.len(), 2);
    assert_eq!(
        (calls[1].1, calls[1].2),
        (date("2026-11-10"), date("2026-11-10"))
    );
}

#[test]
fn a_closed_holding_resumes_after_its_last_close_up_to_its_close_date() {
    let w = world();
    w.prices
        .close("NA", "ACME", "EUR", date("2026-11-05"), "46");
    refresh(&w.spectra, "2026-11-06", false); // still open
    sell_all_acme(&w);
    w.prices
        .close("NA", "ACME", "EUR", date("2026-11-10"), "47");
    refresh(&w.spectra, "2026-11-26", false);
    let calls = w.prices.calls();
    assert_eq!(
        (calls[1].1, calls[1].2),
        (date("2026-11-06"), date("2026-11-10"))
    );
}

#[test]
fn weights_split_the_portfolio_by_market_value() {
    let w = world();
    w.resolver
        .set(FUND, Ok(vec![listing("NA", "FNDA", Some("EUR"))]));
    import(
        &w.spectra,
        w.account,
        &[order(
            "03-11-2026",
            2,
            &format!("WORLD FUND,{FUND}"),
            "Koop 3 @ 100 EUR",
            "EUR",
            "-300,00",
        )],
    );
    w.prices
        .close("NA", "ACME", "EUR", date("2026-11-25"), "50"); // 500
    w.prices
        .close("NA", "FNDA", "EUR", date("2026-11-25"), "500"); // 1500
    refresh(&w.spectra, "2026-11-26", false);
    let weight = |isin| holding(&w.spectra, isin).valuation.unwrap().weight;
    assert_eq!(weight(ACME), Some("25".parse().unwrap()));
    assert_eq!(weight(FUND), Some("75".parse().unwrap()));
}

#[test]
fn without_providers_refresh_changes_nothing() {
    let (spectra, account) = workspace();
    import(
        &spectra,
        account.id,
        &[order(
            "02-11-2026",
            1,
            &format!("ACME HOLDING NV,{ACME}"),
            "Koop 10 @ 45,5 EUR",
            "EUR",
            "-455,00",
        )],
    );
    let report = refresh(&spectra, "2026-11-26", false);
    assert!(report.resolved.is_empty() && report.failures.is_empty());
    assert!(holding(&spectra, ACME).valuation.is_none());
}

#[test]
fn delete_all_data_clears_market_data() {
    let mut w = world();
    w.prices
        .close("NA", "ACME", "EUR", date("2026-11-25"), "50");
    refresh(&w.spectra, "2026-11-26", false);
    w.spectra.delete_all_data().unwrap();
    assert!(w.spectra.listings(ACME).unwrap().is_empty());
}

#[test]
fn after_an_isin_change_the_new_isin_is_resolved_and_priced_from_the_first_trade() {
    const NEWCO: &str = "NL0000000057";
    let w = world();
    w.resolver
        .set(NEWCO, Ok(vec![listing("NA", "ACMG", Some("EUR"))]));
    w.prices
        .close("NA", "ACMG", "EUR", date("2026-11-25"), "60");
    let change = |product: &str, description: &str, amount: &str| {
        format!(
            "05-11-2026,07:30,05-11-2026,{product},\"{description}\",,EUR,\"{amount}\",EUR,\"0,00\","
        )
    };
    import(
        &w.spectra,
        w.account,
        &[vec![
            change(
                &format!("ACME HOLDING NV,{ACME}"),
                "ISIN CHANGE: Sell 10 ACME HOLDING NV@45,5 EUR",
                "455,00",
            ),
            change(
                &format!("ACME GROUP NV,{NEWCO}"),
                "ISIN CHANGE: Buy 10 ACME GROUP NV@45,5 EUR",
                "-455,00",
            ),
        ]],
    );

    refresh(&w.spectra, "2026-11-26", false);
    assert_eq!(w.resolver.calls(), [vec![NEWCO.to_string()]]);
    assert_eq!(w.prices.calls()[0].1, date("2026-11-02"));
    let v = holding(&w.spectra, NEWCO).valuation.unwrap();
    assert_eq!(v.market_value, money("600", "EUR"));
}

/// A second Account that bought 5 ACME on 2026-10-01, before the first
/// Account's first Trade.
fn import_earlier_acme(w: &World) {
    let earlier = w.spectra.create_account("DEGIRO 2").unwrap().id;
    import(
        &w.spectra,
        earlier,
        &[order(
            "01-10-2026",
            7,
            &format!("ACME HOLDING NV,{ACME}"),
            "Koop 5 @ 40 EUR",
            "EUR",
            "-200,00",
        )],
    );
}

#[test]
fn an_import_with_trades_before_the_stored_closes_backfills_the_missing_range() {
    let w = world();
    w.prices
        .close("NA", "ACME", "EUR", date("2026-11-02"), "45");
    refresh(&w.spectra, "2026-11-26", false);
    import_earlier_acme(&w);
    w.prices
        .close("NA", "ACME", "EUR", date("2026-10-01"), "40");
    w.prices
        .close("NA", "ACME", "EUR", date("2026-10-30"), "44");

    let report = refresh(&w.spectra, "2026-11-27", false);
    let ranges: Vec<_> = w.prices.calls()[1..]
        .iter()
        .map(|(_, from, to)| (*from, *to))
        .collect();
    assert_eq!(
        ranges,
        [
            (date("2026-10-01"), date("2026-11-01")),
            (date("2026-11-02"), date("2026-11-27")),
        ]
    );
    assert_eq!(report.prices_added, 2);
}

#[test]
fn a_backfilled_range_is_not_fetched_again_even_without_a_close_on_the_first_trade_day() {
    let w = world();
    w.prices
        .close("NA", "ACME", "EUR", date("2026-11-02"), "45");
    refresh(&w.spectra, "2026-11-26", false);
    import_earlier_acme(&w);
    // No close on 2026-10-01 (as on a holiday): the earliest is a day later.
    w.prices
        .close("NA", "ACME", "EUR", date("2026-10-02"), "40");
    refresh(&w.spectra, "2026-11-27", false);
    let calls = w.prices.calls().len();

    refresh(&w.spectra, "2026-11-28", false);
    refresh(&w.spectra, "2026-11-28", true);
    let later: Vec<_> = w.prices.calls()[calls..]
        .iter()
        .map(|(_, from, to)| (*from, *to))
        .collect();
    assert_eq!(
        later,
        [
            (date("2026-11-02"), date("2026-11-28")),
            (date("2026-11-02"), date("2026-11-28")),
        ]
    );
}

#[test]
fn a_closed_holding_gets_the_days_it_was_held_before_its_stored_closes() {
    let w = world();
    w.resolver
        .set(GLOBEX, Ok(vec![listing("US", "GLBX", Some("USD"))]));
    let globex = format!("GLOBEX CORP,{GLOBEX}");
    import(
        &w.spectra,
        w.account,
        &[order(
            "20-11-2026",
            11,
            &globex,
            "Koop 2 @ 100 USD",
            "USD",
            "-200,00",
        )],
    );
    for (day, close) in [("2026-11-20", "100"), ("2026-11-23", "101")] {
        w.prices.close("US", "GLBX", "USD", date(day), close);
    }
    refresh(&w.spectra, "2026-11-26", false);
    // Later Imports: sold out on 2026-11-25, and another Account's round
    // trip from 2026-11-02 to 2026-11-10, before the stored closes.
    import(
        &w.spectra,
        w.account,
        &[order(
            "25-11-2026",
            12,
            &globex,
            "Verkoop 2 @ 102 USD",
            "USD",
            "204,00",
        )],
    );
    let other = w.spectra.create_account("DEGIRO 2").unwrap().id;
    import(
        &w.spectra,
        other,
        &[
            order(
                "02-11-2026",
                13,
                &globex,
                "Koop 1 @ 90 USD",
                "USD",
                "-90,00",
            ),
            order(
                "10-11-2026",
                14,
                &globex,
                "Verkoop 1 @ 95 USD",
                "USD",
                "95,00",
            ),
        ],
    );
    let before = w.prices.calls().len();

    refresh(&w.spectra, "2026-11-27", false);
    let globex_ranges = |calls: &[(spectra_core::market::ListingRef, NaiveDate, NaiveDate)]| {
        calls
            .iter()
            .filter(|(l, _, _)| l.ticker == "GLBX")
            .map(|(_, from, to)| (*from, *to))
            .collect::<Vec<_>>()
    };
    // Up to 2026-11-25 was already asked on 2026-11-26, without closes on
    // 2026-11-24 and 2026-11-25.
    assert_eq!(
        globex_ranges(&w.prices.calls()[before..]),
        [(date("2026-11-02"), date("2026-11-19"))]
    );
    let after = w.prices.calls().len();
    refresh(&w.spectra, "2026-11-28", true);
    // The backfilled days are not asked again.
    assert!(
        globex_ranges(&w.prices.calls()[after..])
            .iter()
            .all(|(from, _)| *from > date("2026-11-19"))
    );
}

#[test]
fn a_listing_the_price_source_does_not_know_falls_back_to_the_next_one() {
    let w = world();
    w.prices.close("GY", "AC1", "EUR", date("2026-11-25"), "51");

    let report = refresh(&w.spectra, "2026-11-26", false);

    assert!(report.failures.is_empty(), "{:?}", report.failures);
    let v = holding(&w.spectra, ACME).valuation.unwrap();
    assert_eq!((v.exchange.as_str(), v.ticker.as_str()), ("GY", "AC1"));
    assert_eq!(v.price.close, money("51", "EUR"));
}

#[test]
fn a_listing_no_source_knows_is_a_failure_once_every_candidate_was_tried() {
    let w = world();

    let report = refresh(&w.spectra, "2026-11-26", false);

    assert_eq!(report.failures.len(), 1, "{:?}", report.failures);
    assert!(holding(&w.spectra, ACME).valuation.is_none());
}

#[test]
fn a_listing_without_closes_over_the_days_held_falls_back_and_stays_last() {
    let w = world();
    // Amsterdam is known but has nothing for November.
    w.prices
        .close("NA", "ACME", "EUR", date("2026-12-01"), "49");
    w.prices.close("GY", "AC1", "EUR", date("2026-11-25"), "51");

    refresh(&w.spectra, "2026-11-26", false);
    let v = holding(&w.spectra, ACME).valuation.unwrap();
    assert_eq!((v.exchange.as_str(), v.ticker.as_str()), ("GY", "AC1"));

    // The next refresh does not go back to the Listing without closes.
    refresh(&w.spectra, "2026-11-27", false);
    assert_eq!(chosen(&w.spectra, ACME), pair("GY", "AC1"));
}

#[test]
fn a_temporary_failure_does_not_move_the_listing_choice() {
    let w = world();
    w.prices
        .close("NA", "ACME", "EUR", date("2026-11-25"), "50");
    w.prices.close("GY", "AC1", "EUR", date("2026-11-25"), "51");
    refresh(&w.spectra, "2026-11-26", false);

    w.prices
        .fail_with(Some(ProviderError::RateLimited { retry_after: None }));
    refresh(&w.spectra, "2026-11-27", false);
    w.prices.fail_with(None);
    refresh(&w.spectra, "2026-11-28", false);

    assert_eq!(chosen(&w.spectra, ACME), pair("NA", "ACME"));
}

#[test]
fn a_closed_holding_no_listing_has_closes_for_is_not_asked_again() {
    let w = world();
    import(
        &w.spectra,
        w.account,
        &[order(
            "05-11-2026",
            2,
            &format!("ACME HOLDING NV,{ACME}"),
            "Verkoop 10 @ 46 EUR",
            "EUR",
            "460,00",
        )],
    );
    refresh(&w.spectra, "2026-11-26", false);
    let before = w.prices.calls().len();
    assert!(before > 0);

    refresh(&w.spectra, "2026-11-27", false);
    assert_eq!(w.prices.calls().len(), before);
}
