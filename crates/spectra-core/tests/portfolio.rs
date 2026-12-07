//! Seam A: the Portfolio summary and value history behind the Dashboard,
//! through the facade, with fake in-memory providers.

mod common;

use std::sync::Arc;

use common::*;
use spectra_core::market::fake::{FakeFx, FakePrices, FakeResolver};
use spectra_core::market::{AssetType, ListingCandidate, Providers, RefreshRequest};
use spectra_core::{
    AccountId, Currency, EstimateReason, Money, NaiveDate, PortfolioQuery, PortfolioSummary,
    Spectra, ValuePoint,
};

const ACME: &str = "NL0000000016";
const GLOBEX: &str = "US0000000028";

fn date(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

fn ccy(code: &str) -> Currency {
    Currency::new(code).unwrap()
}

fn eur(amount: &str) -> Money {
    Money::new(amount.parse().unwrap(), ccy("EUR"))
}

fn usd(amount: &str) -> Money {
    Money::new(amount.parse().unwrap(), ccy("USD"))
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

/// A cash row without Instrument (DEGIRO NL).
fn cash(date: &str, description: &str, amount: &str) -> Vec<String> {
    vec![format!(
        "{date},09:00,{date},,,{description},,EUR,\"{amount}\",EUR,\"0,00\","
    )]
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

/// A Dividend row, with its Dividend Tax row when `tax` is given.
fn dividend(date: &str, product: &str, gross: &str, tax: Option<&str>) -> Vec<String> {
    let mut rows = Vec::new();
    if let Some(tax) = tax {
        rows.push(format!(
            "{date},07:30,{date},{product},Dividendbelasting,,EUR,\"{tax}\",EUR,\"0,00\","
        ));
    }
    rows.push(format!(
        "{date},07:30,{date},{product},Dividend,,EUR,\"{gross}\",EUR,\"0,00\","
    ));
    rows
}

fn acme() -> String {
    format!("ACME HOLDING NV,{ACME}")
}

fn globex() -> String {
    format!("GLOBEX CORP,{GLOBEX}")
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
    fx: Arc<FakeFx>,
}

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
            .with_resolver(resolver)
            .with_prices(prices.clone())
            .with_fx(fx.clone()),
    );
    let account = spectra.create_account("DEGIRO").unwrap().id;
    World {
        spectra,
        account,
        prices,
        fx,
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

fn query(today: &str) -> PortfolioQuery {
    PortfolioQuery {
        account: None,
        today: date(today),
    }
}

/// A year of activity: Deposit 1000 EUR, 10 ACME for 456 EUR, 2 GLOBEX
/// for 201 USD (paid from USD cash), Interest, a standalone Fee, 5 ACME
/// sold for 249 EUR net, Dividends (one last year), a Withdrawal of 100
/// EUR and an Internal cash sweep.
fn active_year(w: &World) {
    import(
        &w.spectra,
        w.account,
        &[
            dividend("15-12-2025", &acme(), "2,00", None),
            cash("05-01-2026", "iDEAL Deposit", "1000,00"),
            order(
                "06-01-2026",
                1,
                &acme(),
                "Koop 10 @ 45,5 EUR",
                "EUR",
                "-455,00",
            ),
            order(
                "07-01-2026",
                2,
                &globex(),
                "Koop 2 @ 100 USD",
                "USD",
                "-200,00",
            ),
            cash("02-02-2026", "Flatex Interest Income", "0,12"),
            cash(
                "03-02-2026",
                "DEGIRO Aansluitingskosten 2026 (New York Stock Exchange - NSY)",
                "-2,50",
            ),
            order(
                "02-03-2026",
                3,
                &acme(),
                "Verkoop 5 @ 50 EUR",
                "EUR",
                "250,00",
            ),
            dividend("15-04-2026", &acme(), "5,00", Some("-0,75")),
            cash("01-06-2026", "Processed Flatex Withdrawal", "-100,00"),
            cash("01-07-2026", "Degiro Cash Sweep Transfer", "-4,37"),
        ],
    );
}

fn summary(w: &World, today: &str) -> PortfolioSummary {
    w.spectra.portfolio_summary(&query(today)).unwrap()
}

#[test]
fn the_summary_values_holdings_and_cash_and_breaks_down_total_return() {
    let w = world();
    active_year(&w);
    w.fx.rate("USD", date("2026-01-02"), "1.1");
    w.fx.rate("USD", date("2026-11-25"), "1.25");
    w.prices
        .close("NA", "ACME", "EUR", date("2026-11-25"), "50");
    w.prices
        .close("US", "GLBX", "USD", date("2026-11-25"), "110");
    refresh(&w.spectra, "2026-11-27");

    let s = summary(&w, "2026-11-27");
    assert_eq!(s.base_currency, ccy("EUR"));
    // 5 ACME × 50 + 2 GLOBEX × 110 USD / 1.25.
    assert_eq!(s.holdings_value, Some(eur("426")));
    assert!(s.unpriced.is_empty());
    // Every non-Internal Transaction's cash, per currency.
    let balances: Vec<(Money, Option<Money>)> =
        s.cash.iter().map(|c| (c.balance, c.base)).collect();
    assert_eq!(
        balances,
        [
            (eur("696.87"), Some(eur("696.87"))),
            (usd("-201"), Some(eur("-160.8"))),
        ]
    );
    assert_eq!(s.cash_value, Some(eur("536.07")));
    assert_eq!(s.value, Some(eur("962.07")));
    assert_eq!(s.known_value, s.value, "nothing left out");
    assert_eq!(s.net_invested, Some(eur("900")));
    assert_eq!(s.net_dividends_this_year, Some(eur("4.25")));

    let r = &s.total_return;
    // ACME 250 − 228; GLOBEX 176 − 182.73 (cost at the Trade-date rate).
    assert_eq!(r.unrealized_pl, Some(eur("15.27")));
    // 249 − 5 × 45.60.
    assert_eq!(r.realized_pl, Some(eur("21")));
    assert_eq!(r.net_dividends, Some(eur("6.25")));
    assert_eq!(r.interest, Some(eur("0.12")));
    assert_eq!(r.fees, Some(eur("2.5")));
    assert_eq!(r.total, Some(eur("40.14")));
    // Of net invested capital.
    assert_eq!(r.total_pct, Some("4.46".parse().unwrap()));
}

#[test]
fn missing_prices_and_rates_leave_figures_unknown_not_zero() {
    let w = world();
    active_year(&w);
    // No prices and no USD rates at all.

    let s = summary(&w, "2026-11-27");
    assert_eq!(s.holdings_value, None);
    assert_eq!(s.value, None);
    let unpriced: Vec<&str> = s.unpriced.iter().map(|i| i.isin.as_str()).collect();
    assert_eq!(unpriced, [ACME, GLOBEX]);
    assert_eq!(s.cash[1].balance, usd("-201"));
    assert_eq!(s.cash[1].base, None);
    assert_eq!(s.cash_value, None);
    // EUR-only flows are still known; GLOBEX's Base-Currency cost is not.
    assert_eq!(s.net_invested, Some(eur("900")));
    assert_eq!(s.total_return.interest, Some(eur("0.12")));
    assert_eq!(s.total_return.realized_pl, None);
    // Named, so the Dashboard can say why Realized P/L is unknown.
    let uncosted: Vec<&str> = s.uncosted.iter().map(|i| i.isin.as_str()).collect();
    assert_eq!(uncosted, [GLOBEX]);
    assert_eq!(s.total_return.unrealized_pl, None);
    assert_eq!(s.total_return.total, None);
    assert_eq!(s.total_return.total_pct, None);
}

#[test]
fn an_empty_portfolio_has_zero_value_and_no_history() {
    let w = world();
    let s = summary(&w, "2026-11-27");
    assert_eq!(s.value, Some(eur("0")));
    assert!(s.cash.is_empty());
    assert_eq!(s.net_invested, Some(eur("0")));
    assert_eq!(s.total_return.total, Some(eur("0")));
    assert_eq!(s.total_return.total_pct, None);
    let history = w.spectra.value_history(&query("2026-11-27")).unwrap();
    assert!(history.points.is_empty());
}

fn point(p: &ValuePoint) -> (String, Option<Money>, Option<Money>) {
    (p.date.to_string(), p.value, p.net_invested)
}

#[test]
fn value_history_reconstructs_each_day_with_carried_closes_and_daily_rates() {
    let w = world();
    import(
        &w.spectra,
        w.account,
        &[
            cash("02-11-2026", "iDEAL Deposit", "1000,00"),
            order(
                "03-11-2026",
                1,
                &acme(),
                "Koop 10 @ 45,5 EUR",
                "EUR",
                "-455,00",
            ),
            order(
                "05-11-2026",
                2,
                &globex(),
                "Koop 2 @ 100 USD",
                "USD",
                "-200,00",
            ),
            cash("09-11-2026", "Processed Flatex Withdrawal", "-100,00"),
            vec![
                format!(
                    "10-11-2026,07:30,10-11-2026,{},\"SPLIT AANPASSING: 20 ACME HOLDING NV @ 22,75 EUR ({ACME})\",,EUR,\"-455,00\",EUR,\"0,00\",",
                    acme()
                ),
                format!(
                    "10-11-2026,07:30,10-11-2026,{},\"SPLIT AANPASSING: 10 ACME HOLDING NV @ 45,5 EUR ({ACME})\",,EUR,\"455,00\",EUR,\"0,00\",",
                    acme()
                ),
            ],
        ],
    );
    // ACME has no close on its purchase day (a gap) and none on the 5th.
    // Closes before its 2:1 split come halved, as providers split-adjust.
    for (day, close) in [("04", "23.5"), ("06", "24"), ("10", "24"), ("11", "25")] {
        w.prices
            .close("NA", "ACME", "EUR", date(&format!("2026-11-{day}")), close);
    }
    for (day, close) in [("05", "100"), ("06", "105"), ("11", "110")] {
        w.prices
            .close("US", "GLBX", "USD", date(&format!("2026-11-{day}")), close);
    }
    w.fx.rate("USD", date("2026-11-02"), "1.25");
    w.fx.rate("USD", date("2026-11-09"), "1");
    refresh(&w.spectra, "2026-11-11");

    let history = w.spectra.value_history(&query("2026-11-11")).unwrap();
    assert_eq!(history.base_currency, ccy("EUR"));
    let points: Vec<_> = history.points.iter().map(point).collect();
    let row =
        |d: &str, v: Option<&str>, n: &str| (format!("2026-11-{d}"), v.map(eur), Some(eur(n)));
    assert_eq!(
        points,
        [
            // Cash only.
            row("02", Some("1000"), "1000"),
            // ACME held but not yet priced: a gap, not zero.
            row("03", None, "1000"),
            // 10 × 47 + 544 EUR cash.
            row("04", Some("1014"), "1000"),
            // ACME carried at 47; 200 USD of GLOBEX and −201 USD cash at 1.25.
            row("05", Some("1013.2"), "1000"),
            row("06", Some("1031.2"), "1000"),
            // The weekend carries Friday's closes.
            row("07", Some("1031.2"), "1000"),
            row("08", Some("1031.2"), "1000"),
            // New rate; 100 EUR withdrawn.
            row("09", Some("933"), "900"),
            // Split: 20 × 24.
            row("10", Some("933"), "900"),
            row("11", Some("963"), "900"),
        ]
    );
}

#[test]
fn a_since_sold_holding_is_valued_on_every_day_it_was_held() {
    let w = world();
    import(
        &w.spectra,
        w.account,
        &[
            cash("02-11-2026", "iDEAL Deposit", "1000,00"),
            order(
                "03-11-2026",
                1,
                &acme(),
                "Koop 10 @ 45,5 EUR",
                "EUR",
                "-455,00",
            ),
            order(
                "06-11-2026",
                2,
                &acme(),
                "Verkoop 10 @ 47 EUR",
                "EUR",
                "470,00",
            ),
        ],
    );
    for (day, close) in [("03", "45"), ("04", "46"), ("06", "47"), ("09", "50")] {
        w.prices
            .close("NA", "ACME", "EUR", date(&format!("2026-11-{day}")), close);
    }
    refresh(&w.spectra, "2026-11-09");

    let history = w.spectra.value_history(&query("2026-11-09")).unwrap();
    let values: Vec<_> = history
        .points
        .iter()
        .map(|p| (p.date.to_string(), p.value))
        .collect();
    let row = |d: &str, v: &str| (format!("2026-11-{d}"), Some(eur(v)));
    assert_eq!(
        values,
        [
            row("02", "1000"),
            // 544 EUR cash + 10 ACME.
            row("03", "994"),
            row("04", "1004"),
            // Carried over the day without a close.
            row("05", "1004"),
            // Sold: cash only.
            row("06", "1013"),
            row("07", "1013"),
            row("08", "1013"),
            row("09", "1013"),
        ]
    );
}

#[test]
fn an_import_older_than_the_stored_closes_leaves_no_gap_in_the_value_history() {
    let w = world();
    import(
        &w.spectra,
        w.account,
        &[
            cash("05-11-2026", "iDEAL Deposit", "1000,00"),
            order(
                "05-11-2026",
                1,
                &acme(),
                "Koop 10 @ 45,5 EUR",
                "EUR",
                "-455,00",
            ),
        ],
    );
    w.prices
        .close("NA", "ACME", "EUR", date("2026-11-05"), "46");
    refresh(&w.spectra, "2026-11-06");
    // Another Account held ACME before the stored closes.
    let other = w.spectra.create_account("DEGIRO 2").unwrap().id;
    import(
        &w.spectra,
        other,
        &[
            cash("02-11-2026", "iDEAL Deposit", "500,00"),
            order(
                "02-11-2026",
                2,
                &acme(),
                "Koop 5 @ 40 EUR",
                "EUR",
                "-200,00",
            ),
        ],
    );
    for (day, close) in [("02", "40"), ("03", "41")] {
        w.prices
            .close("NA", "ACME", "EUR", date(&format!("2026-11-{day}")), close);
    }
    refresh(&w.spectra, "2026-11-06");

    let history = w.spectra.value_history(&query("2026-11-06")).unwrap();
    let values: Vec<_> = history
        .points
        .iter()
        .map(|p| (p.date.to_string(), p.value))
        .collect();
    let row = |d: &str, v: &str| (format!("2026-11-{d}"), Some(eur(v)));
    assert_eq!(
        values,
        [
            // 299 EUR cash + 5 ACME.
            row("02", "499"),
            row("03", "504"),
            row("04", "504"),
            // 843 EUR cash + 15 ACME.
            row("05", "1533"),
            row("06", "1533"),
        ]
    );
}

#[test]
fn before_an_isin_change_the_holding_is_valued_at_its_new_instruments_closes() {
    const NEWCO: &str = "NL0000000057";
    let w = world();
    let newco = format!("ACME GROUP NV,{NEWCO}");
    let isin_change = |product: &str, description: &str, amount: &str| {
        format!(
            "04-11-2026,07:30,04-11-2026,{product},\"{description}\",,EUR,\"{amount}\",EUR,\"0,00\","
        )
    };
    import(
        &w.spectra,
        w.account,
        &[
            order(
                "02-11-2026",
                1,
                &acme(),
                "Koop 10 @ 45,5 EUR",
                "EUR",
                "-455,00",
            ),
            vec![
                isin_change(
                    &newco,
                    "ISIN CHANGE: Buy 10 ACME GROUP NV@45,5 EUR",
                    "-455,00",
                ),
                isin_change(
                    &acme(),
                    "ISIN CHANGE: Sell 10 ACME HOLDING NV@45,5 EUR",
                    "455,00",
                ),
            ],
        ],
    );
    // Only the new ISIN resolves, priced from the first Trade of the old one.
    let resolver =
        Arc::new(FakeResolver::new("FakeFIGI").with(NEWCO, vec![listing("NA", "ACMG", "EUR")]));
    let spectra = w.spectra.with_providers(
        Providers::none()
            .with_resolver(resolver)
            .with_prices(w.prices.clone()),
    );
    w.prices
        .close("NA", "ACMG", "EUR", date("2026-11-02"), "46");
    w.prices
        .close("NA", "ACMG", "EUR", date("2026-11-04"), "48");
    refresh(&spectra, "2026-11-04");

    let history = spectra.value_history(&query("2026-11-04")).unwrap();
    let values: Vec<_> = history.points.iter().map(|p| p.value).collect();
    // Cash −456 EUR plus 10 units.
    assert_eq!(values, [Some(eur("4")), Some(eur("4")), Some(eur("24"))]);
}

#[test]
fn dividend_tax_booked_apart_from_any_dividend_reduces_total_return() {
    let w = world();
    import(
        &w.spectra,
        w.account,
        &[
            dividend("15-04-2026", &acme(), "5,00", Some("-0,75")),
            // Withheld later, without a Dividend to pair with.
            vec![format!(
                "20-05-2026,07:30,20-05-2026,{},Dividendbelasting,,EUR,\"-0,30\",EUR,\"0,00\",",
                acme()
            )],
        ],
    );

    let s = summary(&w, "2026-11-27");
    // 5.00 − 0.75 − 0.30.
    assert_eq!(s.total_return.net_dividends, Some(eur("3.95")));
    assert_eq!(s.total_return.total, Some(eur("3.95")));
}

#[test]
fn closes_before_a_split_are_scaled_back_to_the_quantity_then_held() {
    let resolver =
        Arc::new(FakeResolver::new("FakeFIGI").with(ACME, vec![listing("NA", "ACME", "EUR")]));
    // Like Yahoo: closes before a split come divided by its ratio.
    let prices = Arc::new(FakePrices::new("FakeQuotes"));
    let spectra = Spectra::open_in_memory().unwrap().with_providers(
        Providers::none()
            .with_resolver(resolver)
            .with_prices(prices.clone()),
    );
    let account = spectra.create_account("DEGIRO").unwrap().id;
    import(
        &spectra,
        account,
        &[
            cash("02-11-2026", "iDEAL Deposit", "1000,00"),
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
                    "10-11-2026,07:30,10-11-2026,{},\"SPLIT AANPASSING: 20 ACME HOLDING NV @ 22,75 EUR ({ACME})\",,EUR,\"-455,00\",EUR,\"0,00\",",
                    acme()
                ),
                format!(
                    "10-11-2026,07:30,10-11-2026,{},\"SPLIT AANPASSING: 10 ACME HOLDING NV @ 45,5 EUR ({ACME})\",,EUR,\"455,00\",EUR,\"0,00\",",
                    acme()
                ),
            ],
        ],
    );
    for (day, close) in [("04", "23.5"), ("10", "24"), ("11", "25")] {
        prices.close("NA", "ACME", "EUR", date(&format!("2026-11-{day}")), close);
    }
    refresh(&spectra, "2026-11-11");

    let history = spectra.value_history(&query("2026-11-11")).unwrap();
    let value_on = |d: &str| {
        history
            .points
            .iter()
            .find(|p| p.date == date(&format!("2026-11-{d}")))
            .unwrap()
            .value
    };
    // 10 held × (23.50 × 2) + 544 cash, not 10 × 23.50.
    assert_eq!(value_on("04"), Some(eur("1014")));
    // After the split: 20 × 24 and 20 × 25.
    assert_eq!(value_on("10"), Some(eur("1024")));
    assert_eq!(value_on("11"), Some(eur("1044")));
}

#[test]
fn the_known_value_leaves_out_unpriced_holdings_while_the_value_stays_unknown() {
    let w = world();
    active_year(&w);
    w.fx.rate("USD", date("2026-01-02"), "1.1");
    w.fx.rate("USD", date("2026-11-25"), "1.25");
    w.prices
        .close("NA", "ACME", "EUR", date("2026-11-25"), "50");
    // No GLOBEX close.
    refresh(&w.spectra, "2026-11-27");

    let s = summary(&w, "2026-11-27");
    assert_eq!(s.value, None);
    let unpriced: Vec<&str> = s.unpriced.iter().map(|i| i.isin.as_str()).collect();
    assert_eq!(unpriced, [GLOBEX]);
    // 5 ACME × 50 + cash 536.07.
    assert_eq!(s.known_value, Some(eur("786.07")));

    let history = w.spectra.value_history(&query("2026-11-27")).unwrap();
    let last = history.points.last().unwrap();
    assert_eq!(last.value, None);
    assert_eq!(last.known_value, Some(eur("786.07")));

    // Named with the days it left without a value, for the Dashboard.
    let spans: Vec<_> = history
        .estimated
        .iter()
        .map(|s| (s.instrument.isin.as_str(), s.to, s.reason))
        .collect();
    // ACME's only close is of 2026-11-25; GLOBEX has none.
    assert_eq!(
        spans,
        [
            (ACME, date("2026-11-24"), EstimateReason::NoPrice),
            (GLOBEX, date("2026-11-27"), EstimateReason::NoPrice)
        ]
    );
    assert!(history.estimated[0].days > 0);
}

#[test]
fn a_closed_holding_without_any_close_is_valued_at_its_trade_prices() {
    let w = world();
    // A bond no price source knows: bought, then sold a week later.
    let bond = format!("RABO CERT,{}", "XS0000000013");
    import(
        &w.spectra,
        w.account,
        &[
            cash("01-11-2026", "iDEAL Deposit", "2000,00"),
            order(
                "02-11-2026",
                1,
                &bond,
                "Koop 10 @ 100 EUR",
                "EUR",
                "-1000,00",
            ),
            order(
                "09-11-2026",
                2,
                &bond,
                "Verkoop 10 @ 110 EUR",
                "EUR",
                "1100,00",
            ),
        ],
    );
    refresh(&w.spectra, "2026-11-12");

    let history = w.spectra.value_history(&query("2026-11-12")).unwrap();
    let on = |day: &str| {
        history
            .points
            .iter()
            .find(|p| p.date == date(day))
            .unwrap()
            .value
    };
    // Cash 999 + 10 × 100 while held at the buy price; no gap.
    assert_eq!(on("2026-11-05"), Some(eur("1999")));
    assert_eq!(on("2026-11-10"), Some(eur("2098")));
    // Marked as estimated, on the days and in the returns over them.
    let held = history
        .points
        .iter()
        .find(|p| p.date == date("2026-11-05"))
        .unwrap();
    assert!(held.estimated);
    assert!(!history.points.last().unwrap().estimated);
    let spans: Vec<_> = history
        .estimated
        .iter()
        .map(|s| (s.instrument.isin.as_str(), s.from, s.to, s.reason))
        .collect();
    assert_eq!(
        spans,
        [(
            "XS0000000013",
            date("2026-11-02"),
            date("2026-11-08"),
            EstimateReason::TradePrice
        )]
    );
    let returns = w.spectra.portfolio_returns(&query("2026-11-12")).unwrap();
    let all = returns.returns.last().unwrap();
    assert!(all.estimated, "{all:?}");
}

#[test]
fn an_open_holding_without_any_close_stays_a_gap() {
    let w = world();
    let bond = format!("RABO CERT,{}", "XS0000000013");
    import(
        &w.spectra,
        w.account,
        &[
            cash("01-11-2026", "iDEAL Deposit", "2000,00"),
            order(
                "02-11-2026",
                1,
                &bond,
                "Koop 10 @ 100 EUR",
                "EUR",
                "-1000,00",
            ),
        ],
    );
    refresh(&w.spectra, "2026-11-12");

    let history = w.spectra.value_history(&query("2026-11-12")).unwrap();
    assert_eq!(history.points.last().unwrap().value, None);
    assert_eq!(history.estimated.len(), 1);
}

#[test]
fn a_bond_quoted_in_percent_is_valued_at_what_was_paid_per_unit() {
    let w = world();
    // 1.000 nominal at 105,9 % costs 1.059,00, not 105.900,00.
    let bond = format!("RABO CERT,{}", "XS0000000013");
    import(
        &w.spectra,
        w.account,
        &[
            cash("01-11-2026", "iDEAL Deposit", "2000,00"),
            order(
                "02-11-2026",
                1,
                &bond,
                "Koop 1.000 @ 105,9 EUR",
                "EUR",
                "-1059,00",
            ),
            order(
                "09-11-2026",
                2,
                &bond,
                "Verkoop 1.000 @ 115,44 EUR",
                "EUR",
                "1154,40",
            ),
        ],
    );
    refresh(&w.spectra, "2026-11-12");

    let history = w.spectra.value_history(&query("2026-11-12")).unwrap();
    let held = history
        .points
        .iter()
        .find(|p| p.date == date("2026-11-05"))
        .unwrap();
    // Cash 2000 − 1060 + 1.000 × 1,059.
    assert_eq!(held.value, Some(eur("1999")));
}

#[test]
fn after_an_isin_change_without_market_data_the_old_trade_prices_value_the_new_units() {
    let w = world();
    let old = "XS0000000021";
    let new = "XS0000000039";
    let split = |date: &str, isin: &str, name: &str, quantity: &str, price: &str, amount: &str| {
        vec![format!(
            "{date},07:30,{date},{name},{isin},\"SPLIT AANPASSING: {quantity} {name} @ {price} EUR ({isin})\",,EUR,\"{amount}\",EUR,\"0,00\","
        )]
    };
    import(
        &w.spectra,
        w.account,
        &[
            cash("01-11-2026", "iDEAL Deposit", "200,00"),
            order(
                "02-11-2026",
                1,
                &format!("OLD CO,{old}"),
                "Koop 100 @ 1 EUR",
                "EUR",
                "-100,00",
            ),
            // 1:10 reverse split into a new ISIN.
            split("05-11-2026", new, "NEW CO", "10", "10", "-100,00"),
            split("05-11-2026", old, "OLD CO", "100", "1", "100,00"),
            vec![format!(
                "10-11-2026,15:00,10-11-2026,NEW CO,{new},DELISTING: Verkoop 10 @ 0 EUR,,EUR,\"0,00\",EUR,\"0,00\","
            )],
        ],
    );
    refresh(&w.spectra, "2026-11-12");

    let history = w.spectra.value_history(&query("2026-11-12")).unwrap();
    let on = |day: &str| {
        history
            .points
            .iter()
            .find(|p| p.date == date(day))
            .unwrap()
            .clone()
    };
    // Cash 99 + 10 new units at 1 / 0,1 = 10.
    let after_split = on("2026-11-07");
    assert_eq!(after_split.value, Some(eur("199")));
    assert!(after_split.estimated);
}
