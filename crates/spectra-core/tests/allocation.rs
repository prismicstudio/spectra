//! Seam A: the allocation query — the Portfolio's (or an Account's) market
//! value in the Base Currency split by Holding, currency, asset type,
//! domicile and sector tag.

mod common;

use std::sync::Arc;

use common::*;
use spectra_core::market::fake::{FakeFx, FakePrices, FakeResolver};
use spectra_core::market::{AssetType, ListingCandidate, Providers, RefreshRequest};
use spectra_core::{
    AccountId, Allocation, AllocationDimension, AllocationQuery, Currency, Decimal, Money,
    NaiveDate, Spectra,
};

const ACME: &str = "NL0000000016";
const ACME_PRODUCT: &str = "ACME HOLDING NV,NL0000000016";
const GLOBEX: &str = "US0000000028";
const GLOBEX_PRODUCT: &str = "GLOBEX CORP,US0000000028";

fn money(amount: &str, currency: &str) -> Money {
    Money::new(amount.parse().unwrap(), Currency::new(currency).unwrap())
}

fn dec(text: &str) -> Decimal {
    text.parse().unwrap()
}

fn date(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

/// An EUR Buy of ACME: trade row plus fee row.
fn acme_buy(date: &str, order: u32, quantity: u32, amount: &str) -> Vec<String> {
    let id = format!("00000000-0000-4000-8000-{order:012}");
    vec![
        format!(
            "{date},10:00,{date},{ACME_PRODUCT},DEGIRO Transactiekosten en/of kosten van derden,,EUR,\"-1,00\",EUR,\"0,00\",{id}"
        ),
        format!(
            "{date},10:00,{date},{ACME_PRODUCT},\"Koop {quantity} @ 40 EUR\",,EUR,\"-{amount}\",EUR,\"0,00\",{id}"
        ),
    ]
}

/// A USD Buy of 10 GLOBEX settled in EUR.
fn globex_buy(date: &str, order: u32) -> Vec<String> {
    let id = format!("00000000-0000-4000-8000-{order:012}");
    vec![
        format!(
            "{date},16:00,{date},{GLOBEX_PRODUCT},Valuta Creditering,\"1,0870\",USD,\"1000,00\",USD,\"0,00\",{id}"
        ),
        format!(
            "{date},16:00,{date},{GLOBEX_PRODUCT},Valuta Debitering,,EUR,\"-920,00\",EUR,\"0,00\",{id}"
        ),
        format!(
            "{date},16:00,{date},{GLOBEX_PRODUCT},DEGIRO Transactiekosten en/of kosten van derden,,EUR,\"-2,00\",EUR,\"0,00\",{id}"
        ),
        format!(
            "{date},16:00,{date},{GLOBEX_PRODUCT},\"Koop 10 @ 100 USD\",,USD,\"-1000,00\",USD,\"0,00\",{id}"
        ),
    ]
}

fn import(spectra: &Spectra, account: AccountId, groups: &[Vec<String>]) {
    let rows: Vec<&str> = groups.iter().rev().flatten().map(String::as_str).collect();
    spectra.commit_import(account, &nl_export(&rows)).unwrap();
}

fn listing(
    exchange: &str,
    ticker: &str,
    currency: &str,
    asset_type: AssetType,
) -> ListingCandidate {
    ListingCandidate {
        exchange: exchange.into(),
        ticker: ticker.into(),
        name: None,
        currency: Some(Currency::new(currency).unwrap()),
        asset_type,
    }
}

/// 10 ACME (a stock closing at 50 EUR = 500 EUR) and 10 GLOBEX (an ETF
/// closing at 150 USD; 1.25 USD per EUR = 1200 EUR) in one Account.
fn world() -> Spectra {
    let resolver = Arc::new(
        FakeResolver::new("FakeFIGI")
            .with(ACME, vec![listing("NA", "ACME", "EUR", AssetType::Stock)])
            .with(GLOBEX, vec![listing("US", "GLBX", "USD", AssetType::Etf)]),
    );
    let prices = Arc::new(FakePrices::new("FakeQuotes"));
    prices.close("NA", "ACME", "EUR", date("2026-11-25"), "50");
    prices.close("US", "GLBX", "USD", date("2026-11-25"), "150");
    let fx = Arc::new(FakeFx::new("FakeECB"));
    fx.rate("USD", date("2026-01-01"), "1.25");
    let spectra = Spectra::open_in_memory().unwrap().with_providers(
        Providers::none()
            .with_resolver(resolver)
            .with_prices(prices)
            .with_fx(fx),
    );
    let account = spectra.create_account("DEGIRO").unwrap().id;
    import(
        &spectra,
        account,
        &[
            acme_buy("02-01-2026", 1, 10, "400,00"),
            globex_buy("05-01-2026", 2),
        ],
    );
    refresh(&spectra);
    spectra
}

fn refresh(spectra: &Spectra) {
    spectra
        .refresh_market_data(&RefreshRequest {
            today: date("2026-11-26"),
            force: true,
        })
        .unwrap();
}

fn allocation(spectra: &Spectra, dimension: AllocationDimension) -> Allocation {
    spectra
        .allocation(&AllocationQuery {
            account: None,
            dimension,
        })
        .unwrap()
}

/// (key, label, value, percent) of every slice, largest first.
fn slices(allocation: &Allocation) -> Vec<(Option<String>, String, Money, Decimal)> {
    allocation
        .slices
        .iter()
        .map(|s| (s.key.clone(), s.label.clone(), s.value, s.percent))
        .collect()
}

fn slice(
    key: Option<&str>,
    label: &str,
    value: &str,
    percent: &str,
) -> (Option<String>, String, Money, Decimal) {
    (
        key.map(Into::into),
        label.into(),
        money(value, "EUR"),
        dec(percent),
    )
}

#[test]
fn by_holding_splits_the_market_value_in_the_base_currency_largest_first() {
    let spectra = world();

    let a = allocation(&spectra, AllocationDimension::Holding);

    assert_eq!(a.total, Some(money("1700", "EUR")));
    assert_eq!(
        slices(&a),
        [
            slice(Some(GLOBEX), "GLOBEX CORP", "1200", "70.59"),
            slice(Some(ACME), "ACME HOLDING NV", "500", "29.41"),
        ]
    );
    assert!(a.unvalued.is_empty());
}

#[test]
fn by_currency_groups_on_the_trading_currency_of_the_price() {
    let spectra = world();

    let a = allocation(&spectra, AllocationDimension::Currency);

    assert_eq!(
        slices(&a),
        [
            slice(Some("USD"), "USD", "1200", "70.59"),
            slice(Some("EUR"), "EUR", "500", "29.41"),
        ]
    );
}

#[test]
fn by_asset_type_uses_the_type_the_listing_resolver_reported() {
    let spectra = world();

    let a = allocation(&spectra, AllocationDimension::AssetType);

    assert_eq!(
        slices(&a),
        [
            slice(Some("etf"), "ETF", "1200", "70.59"),
            slice(Some("stock"), "Stock", "500", "29.41"),
        ]
    );
}

#[test]
fn by_domicile_groups_on_the_country_prefix_of_the_isin() {
    let spectra = world();

    let a = allocation(&spectra, AllocationDimension::Domicile);

    assert_eq!(
        slices(&a),
        [
            slice(Some("US"), "US", "1200", "70.59"),
            slice(Some("NL"), "NL", "500", "29.41"),
        ]
    );
}

#[test]
fn by_sector_puts_untagged_instruments_in_one_untagged_bucket() {
    let spectra = world();

    let a = allocation(&spectra, AllocationDimension::Sector);
    assert_eq!(slices(&a), [slice(None, "Untagged", "1700", "100")]);

    spectra.set_sector(ACME, Some("Industrials")).unwrap();
    let a = allocation(&spectra, AllocationDimension::Sector);
    assert_eq!(
        slices(&a),
        [
            slice(None, "Untagged", "1200", "70.59"),
            slice(Some("Industrials"), "Industrials", "500", "29.41"),
        ]
    );
}

#[test]
fn a_sector_tag_on_a_previous_isin_still_counts_after_an_isin_change() {
    const NEWCO: &str = "NL0000000057";
    let resolver = Arc::new(
        FakeResolver::new("FakeFIGI")
            .with(NEWCO, vec![listing("NA", "ACMG", "EUR", AssetType::Stock)]),
    );
    let prices = Arc::new(FakePrices::new("FakeQuotes"));
    prices.close("NA", "ACMG", "EUR", date("2026-11-25"), "50");
    let spectra = Spectra::open_in_memory().unwrap().with_providers(
        Providers::none()
            .with_resolver(resolver)
            .with_prices(prices),
    );
    let account = spectra.create_account("DEGIRO").unwrap();
    let change = |product: &str, description: &str, amount: &str| {
        format!(
            "01-06-2026,07:30,01-06-2026,{product},\"{description}\",,EUR,\"{amount}\",EUR,\"0,00\","
        )
    };
    import(
        &spectra,
        account.id,
        &[
            acme_buy("02-01-2026", 1, 10, "400,00"),
            vec![
                change(
                    ACME_PRODUCT,
                    "ISIN CHANGE: Sell 10 ACME HOLDING NV@40 EUR",
                    "400,00",
                ),
                change(
                    &format!("ACME GROUP NV,{NEWCO}"),
                    "ISIN CHANGE: Buy 10 ACME GROUP NV@40 EUR",
                    "-400,00",
                ),
            ],
        ],
    );
    spectra.set_sector(ACME, Some("Industrials")).unwrap();
    refresh(&spectra);

    let a = allocation(&spectra, AllocationDimension::Sector);
    assert_eq!(
        slices(&a),
        [slice(Some("Industrials"), "Industrials", "500", "100")]
    );
}

#[test]
fn a_holding_without_a_reference_rate_is_unvalued_not_zero() {
    let resolver = Arc::new(
        FakeResolver::new("FakeFIGI")
            .with(ACME, vec![listing("NA", "ACME", "EUR", AssetType::Stock)])
            .with(GLOBEX, vec![listing("US", "GLBX", "USD", AssetType::Etf)]),
    );
    let prices = Arc::new(FakePrices::new("FakeQuotes"));
    prices.close("NA", "ACME", "EUR", date("2026-11-25"), "50");
    prices.close("US", "GLBX", "USD", date("2026-11-25"), "150");
    let spectra = Spectra::open_in_memory().unwrap().with_providers(
        Providers::none()
            .with_resolver(resolver)
            .with_prices(prices),
    );
    let account = spectra.create_account("DEGIRO").unwrap().id;
    import(
        &spectra,
        account,
        &[
            acme_buy("02-01-2026", 1, 10, "400,00"),
            globex_buy("05-01-2026", 2),
        ],
    );
    refresh(&spectra);

    let a = allocation(&spectra, AllocationDimension::Holding);

    assert_eq!(a.total, Some(money("500", "EUR")));
    assert_eq!(
        slices(&a),
        [slice(Some(ACME), "ACME HOLDING NV", "500", "100")]
    );
    let unvalued: Vec<&str> = a.unvalued.iter().map(|i| i.isin.as_str()).collect();
    assert_eq!(unvalued, [GLOBEX]);
}

#[test]
fn an_account_allocation_counts_only_that_accounts_holdings() {
    let spectra = world();
    let other = spectra.create_account("Second").unwrap().id;
    import(&spectra, other, &[acme_buy("03-01-2026", 3, 10, "400,00")]);

    let portfolio = allocation(&spectra, AllocationDimension::Holding);
    assert_eq!(portfolio.total, Some(money("2200", "EUR")));

    let a = spectra
        .allocation(&AllocationQuery {
            account: Some(other),
            dimension: AllocationDimension::Holding,
        })
        .unwrap();
    assert_eq!(
        slices(&a),
        [slice(Some(ACME), "ACME HOLDING NV", "500", "100")]
    );
}

#[test]
fn the_allocation_follows_the_base_currency() {
    let spectra = world();
    spectra
        .set_base_currency(Currency::new("USD").unwrap())
        .unwrap();

    let a = allocation(&spectra, AllocationDimension::Holding);

    // 500 EUR × 1.25 = 625 USD; 1500 USD as is.
    assert_eq!(a.base_currency, Currency::new("USD").unwrap());
    assert_eq!(a.total, Some(money("2125", "USD")));
    assert_eq!(a.slices[1].value, money("625", "USD"));
}
