//! Seam A: Period Returns of the Portfolio and of a Holding, through the
//! facade, with fake in-memory providers.

mod common;

use std::sync::Arc;

use common::*;
use spectra_core::market::fake::{FakePrices, FakeResolver};
use spectra_core::market::{AssetType, ListingCandidate, Providers, RefreshRequest};
use spectra_core::{
    AccountId, Currency, HoldingDetailQuery, Money, NaiveDate, PeriodRange, PeriodReturn,
    PortfolioQuery, Spectra,
};

const ACME: &str = "NL0000000016";

fn date(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

fn ccy(code: &str) -> Currency {
    Currency::new(code).unwrap()
}

fn eur(amount: &str) -> Money {
    Money::new(amount.parse().unwrap(), ccy("EUR"))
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

/// Imports rows given oldest first.
fn import(spectra: &Spectra, account: AccountId, rows: &[Vec<String>]) {
    let rows: Vec<&str> = rows.iter().rev().flatten().map(String::as_str).collect();
    spectra.commit_import(account, &nl_export(&rows)).unwrap();
}

struct World {
    spectra: Spectra,
    account: AccountId,
    prices: Arc<FakePrices>,
}

fn world() -> World {
    let resolver =
        Arc::new(FakeResolver::new("FakeFIGI").with(ACME, vec![listing("NA", "ACME", "EUR")]));
    let prices = Arc::new(FakePrices::new("FakeQuotes"));
    let spectra = Spectra::open_in_memory().unwrap().with_providers(
        Providers::none()
            .with_resolver(resolver)
            .with_prices(prices.clone()),
    );
    let account = spectra.create_account("DEGIRO").unwrap().id;
    World {
        spectra,
        account,
        prices,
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

fn of(returns: &[PeriodReturn], range: PeriodRange) -> PeriodReturn {
    returns.iter().find(|r| r.range == range).unwrap().clone()
}

/// Deposit 1000; buy 10 ACME (456.00 with fee), a 5.00 Dividend, sell 5
/// (274.00 after fee). ACME closes 50, 55, 55.
fn trade_acme(w: &World) {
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
            dividend("04-11-2026", &acme(), "5,00", None),
            order(
                "05-11-2026",
                2,
                &acme(),
                "Verkoop 5 @ 55 EUR",
                "EUR",
                "275,00",
            ),
        ],
    );
    for (day, close) in [("03", "50"), ("04", "55"), ("05", "55")] {
        w.prices
            .close("NA", "ACME", "EUR", date(&format!("2026-11-{day}")), close);
    }
    refresh(&w.spectra, "2026-11-06");
}

fn holding_returns(w: &World) -> Vec<PeriodReturn> {
    w.spectra
        .holding_detail(&HoldingDetailQuery {
            account: None,
            isin: ACME.into(),
            today: date("2026-11-06"),
        })
        .unwrap()
        .returns
}

#[test]
fn a_holdings_return_counts_market_value_sales_and_dividends_against_purchases() {
    let w = world();
    trade_acme(&w);
    let all = of(&holding_returns(&w), PeriodRange::All);
    // 5 × 55 held − 456 paid + 274 received + 5 Dividend.
    assert_eq!(all.gain, Some(eur("98")));
    // The buy day 456 → 500, then 500 → 550 plus the Dividend (+11%), then
    // the sale day 549 / 550.
    assert_eq!(all.twr_pct, Some("21.49".parse().unwrap()));
    assert_eq!(all.from, date("2026-11-02"));
}

#[test]
fn a_holdings_range_before_its_first_trade_is_measured_from_it() {
    let w = world();
    trade_acme(&w);
    let year = of(&holding_returns(&w), PeriodRange::Year);
    assert!(year.clamped);
    assert_eq!(year.gain, Some(eur("98")));
}

#[test]
fn a_holdings_latest_move_is_the_sale_day() {
    let w = world();
    trade_acme(&w);
    let day = of(&holding_returns(&w), PeriodRange::Day);
    assert_eq!((day.from, day.to), (date("2026-11-04"), date("2026-11-05")));
    // 275 sold at the close they were held at, less the 1.00 fee.
    assert_eq!(day.gain, Some(eur("-1")));
    assert!(!day.clamped);
}

#[test]
fn the_portfolios_return_is_value_minus_net_invested_and_ranges_beyond_it_are_clamped() {
    let w = world();
    trade_acme(&w);
    let query = PortfolioQuery {
        account: None,
        today: date("2026-11-06"),
    };
    let returns = w.spectra.portfolio_returns(&query).unwrap();
    assert_eq!(returns.base_currency, ccy("EUR"));
    assert_eq!(returns.returns.len(), PeriodRange::ALL.len());
    // Cash 1000 − 456 + 5 + 274 = 823, plus 5 × 55: 1098 against 1000.
    let all = of(&returns.returns, PeriodRange::All);
    assert_eq!(all.gain, Some(eur("98")));
    assert!(!all.clamped);
    assert!(of(&returns.returns, PeriodRange::Month).clamped);
    assert!(!of(&returns.returns, PeriodRange::Day).clamped);
}
