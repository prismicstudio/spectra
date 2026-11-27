//! Seam A: the Holding detail query — one position's Transactions,
//! Dividends, P/L and Yield on Cost — plus the Instrument's sector tag.

mod common;

use std::sync::Arc;

use common::*;
use spectra_core::market::fake::{FakeFx, FakePrices, FakeResolver};
use spectra_core::market::{AssetType, ListingCandidate, Providers, RefreshRequest};
use spectra_core::{
    AccountId, Currency, Decimal, DividendQuery, HoldingDetail, HoldingDetailQuery, Money,
    NaiveDate, Spectra, TransactionType,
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

/// An EUR order of ACME: trade row plus fee row.
fn eur_order(date: &str, order: u32, description: &str, amount: &str, fee: &str) -> Vec<String> {
    let id = format!("00000000-0000-4000-8000-{order:012}");
    vec![
        format!(
            "{date},10:00,{date},{ACME_PRODUCT},DEGIRO Transactiekosten en/of kosten van derden,,EUR,\"-{fee}\",EUR,\"0,00\",{id}"
        ),
        format!(
            "{date},10:00,{date},{ACME_PRODUCT},\"{description}\",,EUR,\"{amount}\",EUR,\"0,00\",{id}"
        ),
    ]
}

/// An EUR Dividend of ACME with Dividendbelasting.
fn eur_dividend(date: &str, gross: &str, tax: &str) -> Vec<String> {
    vec![
        format!(
            "{date},07:00,{date},{ACME_PRODUCT},Dividendbelasting,,EUR,\"-{tax}\",EUR,\"0,00\","
        ),
        format!("{date},07:00,{date},{ACME_PRODUCT},Dividend,,EUR,\"{gross}\",EUR,\"0,00\","),
    ]
}

/// A USD Buy of GLOBEX settled in EUR: FX pair, EUR fee and the USD trade row.
fn usd_buy(
    date: &str,
    order: u32,
    description: &str,
    usd: &str,
    eur: &str,
    fx: &str,
) -> Vec<String> {
    let id = format!("00000000-0000-4000-8000-{order:012}");
    vec![
        format!(
            "{date},16:00,{date},{GLOBEX_PRODUCT},Valuta Creditering,\"{fx}\",USD,\"{usd}\",USD,\"0,00\",{id}"
        ),
        format!(
            "{date},16:00,{date},{GLOBEX_PRODUCT},Valuta Debitering,,EUR,\"-{eur}\",EUR,\"0,00\",{id}"
        ),
        format!(
            "{date},16:00,{date},{GLOBEX_PRODUCT},DEGIRO Transactiekosten en/of kosten van derden,,EUR,\"-2,00\",EUR,\"0,00\",{id}"
        ),
        format!(
            "{date},16:00,{date},{GLOBEX_PRODUCT},\"{description}\",,USD,\"-{usd}\",USD,\"0,00\",{id}"
        ),
    ]
}

/// A USD Dividend of GLOBEX with USD tax.
fn usd_dividend(date: &str, gross: &str, tax: &str) -> Vec<String> {
    vec![
        format!(
            "{date},07:30,{date},{GLOBEX_PRODUCT},Dividendbelasting,,USD,\"-{tax}\",USD,\"0,00\","
        ),
        format!("{date},07:30,{date},{GLOBEX_PRODUCT},Dividend,,USD,\"{gross}\",USD,\"0,00\","),
    ]
}

/// The automatic FX pair converting open USD Dividends into EUR.
fn dividend_fx(date: &str, usd: &str, eur: &str) -> Vec<String> {
    vec![
        format!("{date},06:15,{date},,,Valuta Debitering,\"1,0900\",USD,\"-{usd}\",USD,\"0,00\","),
        format!("{date},06:15,{date},,,Valuta Creditering,,EUR,\"{eur}\",EUR,\"0,00\","),
    ]
}

fn import(spectra: &Spectra, account: AccountId, groups: &[Vec<String>]) {
    let rows: Vec<&str> = groups.iter().rev().flatten().map(String::as_str).collect();
    spectra.commit_import(account, &nl_export(&rows)).unwrap();
}

fn detail(spectra: &Spectra, account: Option<AccountId>, isin: &str, today: &str) -> HoldingDetail {
    spectra
        .holding_detail(&HoldingDetailQuery {
            account,
            isin: isin.into(),
            today: date(today),
        })
        .unwrap()
}

/// 10 ACME bought for 400 + 1 fee, 4 sold for 200 − 1 fee, two Dividends.
fn acme_world() -> (Spectra, AccountId) {
    let (spectra, account) = workspace();
    import(
        &spectra,
        account.id,
        &[
            eur_order("02-01-2025", 1, "Koop 10 @ 40 EUR", "-400,00", "1,00"),
            eur_dividend("15-03-2025", "5,00", "0,75"),
            eur_order("01-06-2025", 2, "Verkoop 4 @ 50 EUR", "200,00", "1,00"),
            eur_dividend("15-03-2026", "6,00", "0,90"),
        ],
    );
    (spectra, account.id)
}

#[test]
fn the_detail_lists_the_holdings_transactions_and_dividends_newest_first() {
    let (spectra, account) = acme_world();

    let d = detail(&spectra, Some(account), ACME, "2026-11-26");

    assert_eq!(d.holding.instrument.isin, ACME);
    assert_eq!(d.holding.quantity, dec("6"));
    let types: Vec<TransactionType> = d.transactions.iter().map(|t| t.transaction_type).collect();
    assert_eq!(
        types,
        [
            TransactionType::Dividend,
            TransactionType::Sell,
            TransactionType::Dividend,
            TransactionType::Buy,
        ]
    );
    let paid: Vec<(NaiveDate, Money)> = d.dividends.iter().map(|p| (p.date, p.gross)).collect();
    assert_eq!(
        paid,
        [
            (date("2026-03-15"), money("6", "EUR")),
            (date("2025-03-15"), money("5", "EUR")),
        ]
    );
    assert_eq!(d.dividend_totals.len(), 1);
    assert_eq!(d.dividend_totals[0].gross, money("11", "EUR"));
    assert_eq!(d.dividend_totals[0].withholding_tax, money("1.65", "EUR"));
    assert_eq!(d.dividend_totals[0].net, money("9.35", "EUR"));
}

#[test]
fn yield_on_cost_is_trailing_twelve_months_gross_dividends_over_cost() {
    let (spectra, account) = acme_world();

    // Six left at an Average Cost of 40.10 (401 incl. fee / 10) = 240.60.
    // Only the 2026-03-15 Dividend falls in the trailing twelve months:
    // 6.00 / 240.60 = 2.49%.
    let d = detail(&spectra, Some(account), ACME, "2026-11-26");
    let yoc = d.yield_on_cost.expect("yield on cost");
    assert_eq!(yoc.trailing_gross, money("6", "EUR"));
    assert_eq!(yoc.percent, dec("2.49"));

    // On 2026-03-14 the window holds the 2025-03-15 Dividend: 5 / 240.60.
    let d = detail(&spectra, Some(account), ACME, "2026-03-14");
    let yoc = d.yield_on_cost.unwrap();
    assert_eq!(yoc.trailing_gross, money("5", "EUR"));
    assert_eq!(yoc.percent, dec("2.08"));

    // Nothing paid in the window: zero, not unknown.
    let d = detail(&spectra, Some(account), ACME, "2027-06-01");
    assert_eq!(d.yield_on_cost.unwrap().percent, dec("0"));
}

#[test]
fn the_dividend_summary_shows_each_holdings_yield_on_cost() {
    let (spectra, account) = acme_world();

    let summary = spectra
        .dividend_summary(&DividendQuery {
            account: Some(account),
            today: date("2026-11-26"),
        })
        .unwrap();

    // As on the detail page: 6.00 / 240.60.
    let acme = &summary.by_instrument[0];
    assert_eq!(acme.instrument.isin, ACME);
    let yoc = acme.yield_on_cost.as_ref().expect("yield on cost");
    assert_eq!(yoc.trailing_gross, money("6", "EUR"));
    assert_eq!(yoc.percent, dec("2.49"));
}

#[test]
fn a_foreign_dividend_counts_at_the_reference_rate_of_its_date_in_the_base_currency() {
    let fx = Arc::new(FakeFx::new("FakeECB"));
    fx.rate("USD", date("2026-01-01"), "1.25");
    let spectra = Spectra::open_in_memory()
        .unwrap()
        .with_providers(Providers::none().with_fx(fx));
    let account = spectra.create_account("DEGIRO").unwrap();
    import(
        &spectra,
        account.id,
        &[
            usd_buy(
                "02-01-2026",
                1,
                "Koop 10 @ 100 USD",
                "1000,00",
                "920,00",
                "1,0870",
            ),
            usd_dividend("14-03-2026", "10,00", "1,50"),
            dividend_fx("16-03-2026", "8,50", "7,80"),
        ],
    );
    refresh(&spectra, "2026-11-26");

    // Gross 10 USD at the ECB rate 1.25 = 8.00 EUR (not the broker's
    // settlement rate), over a Base Currency cost of 922.00 (920 + 2 fee).
    let d = detail(&spectra, None, GLOBEX, "2026-11-26");
    let yoc = d.yield_on_cost.expect("yield on cost");
    assert_eq!(yoc.trailing_gross, money("8", "EUR"));
    assert_eq!(yoc.percent, dec("0.87"));
    assert_eq!(
        d.dividends[0].base.as_ref().unwrap().net,
        money("6.8", "EUR")
    );
    assert_eq!(d.dividend_totals_base.unwrap().gross, money("8", "EUR"));

    // In US dollars: 10 USD over 922 EUR × 1.25 = 1152.50 USD.
    spectra
        .set_base_currency(Currency::new("USD").unwrap())
        .unwrap();
    let d = detail(&spectra, None, GLOBEX, "2026-11-26");
    let yoc = d.yield_on_cost.expect("yield on cost");
    assert_eq!(yoc.trailing_gross, money("10", "USD"));
    assert_eq!(yoc.percent, dec("0.87"));
    assert_eq!(d.dividend_totals_base.unwrap().gross, money("10", "USD"));
}

#[test]
fn a_foreign_dividend_without_a_reference_rate_leaves_yield_on_cost_unknown() {
    let (spectra, account) = workspace();
    import(
        &spectra,
        account.id,
        &[
            usd_buy(
                "02-01-2026",
                1,
                "Koop 10 @ 100 USD",
                "1000,00",
                "920,00",
                "1,0870",
            ),
            usd_dividend("14-03-2026", "10,00", "1,50"),
        ],
    );

    let d = detail(&spectra, None, GLOBEX, "2026-11-26");
    assert_eq!(d.yield_on_cost, None);
    assert_eq!(d.dividend_totals[0].gross, money("10", "USD"));
}

#[test]
fn a_converted_foreign_dividend_without_a_reference_rate_counts_at_the_brokers_rate() {
    let (spectra, account) = workspace();
    import(
        &spectra,
        account.id,
        &[
            usd_buy(
                "02-01-2026",
                1,
                "Koop 10 @ 100 USD",
                "1000,00",
                "920,00",
                "1,0870",
            ),
            usd_dividend("14-03-2026", "10,00", "1,50"),
            dividend_fx("16-03-2026", "8,50", "7,65"),
        ],
    );

    // No ECB rate, but the broker settled the 8.50 USD net as 7.65 EUR:
    // 0.90 EUR per USD, so the 10 USD gross is 9.00 EUR over 922.00.
    let d = detail(&spectra, None, GLOBEX, "2026-11-26");
    let base = d.dividends[0]
        .base
        .as_ref()
        .expect("broker-implied amounts");
    assert_eq!(base.gross, money("9", "EUR"));
    assert_eq!(base.net, money("7.65", "EUR"));
    let yoc = d.yield_on_cost.expect("yield on cost");
    assert_eq!(yoc.trailing_gross, money("9", "EUR"));
    assert_eq!(yoc.percent, dec("0.98"));
}

#[test]
fn a_closed_holding_has_no_yield_on_cost() {
    let (spectra, account) = workspace();
    import(
        &spectra,
        account.id,
        &[
            eur_order("02-01-2026", 1, "Koop 10 @ 40 EUR", "-400,00", "1,00"),
            eur_dividend("15-03-2026", "5,00", "0,75"),
            eur_order("01-06-2026", 2, "Verkoop 10 @ 50 EUR", "500,00", "1,00"),
        ],
    );

    let d = detail(&spectra, Some(account.id), ACME, "2026-11-26");
    assert!(d.holding.closed);
    assert_eq!(d.yield_on_cost, None);
    // Realized P/L: 500 − 1 − 401 = 98.
    assert_eq!(d.holding.base.unwrap().realized_pl, money("98", "EUR"));
}

#[test]
fn after_an_isin_change_the_detail_keeps_the_history_of_the_previous_isin() {
    const NEWCO: &str = "NL0000000057";
    let (spectra, account) = workspace();
    let change = |product: &str, description: &str, amount: &str| {
        format!(
            "01-06-2026,07:30,01-06-2026,{product},\"{description}\",,EUR,\"{amount}\",EUR,\"0,00\","
        )
    };
    import(
        &spectra,
        account.id,
        &[
            eur_order("02-01-2026", 1, "Koop 10 @ 40 EUR", "-400,00", "1,00"),
            eur_dividend("15-03-2026", "5,00", "0,75"),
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

    let d = detail(&spectra, Some(account.id), NEWCO, "2026-11-26");
    assert_eq!(d.holding.previous_isins, [ACME]);
    let types: Vec<TransactionType> = d.transactions.iter().map(|t| t.transaction_type).collect();
    assert_eq!(
        types,
        [
            TransactionType::CorporateAction,
            TransactionType::Dividend,
            TransactionType::Buy,
        ]
    );
    assert_eq!(d.dividends.len(), 1);
    // 5.00 over the moved cost of 401.00.
    assert_eq!(d.yield_on_cost.unwrap().percent, dec("1.25"));
}

#[test]
fn an_unknown_holding_is_not_found() {
    let (spectra, account) = acme_world();
    let result = spectra.holding_detail(&HoldingDetailQuery {
        account: Some(account),
        isin: "XX0000000000".into(),
        today: date("2026-11-26"),
    });
    assert!(matches!(result, Err(spectra_core::Error::NotFound(_))));
}

#[test]
fn the_detail_warns_like_the_holdings_row_when_a_row_is_unclassified() {
    let (spectra, account) = workspace();
    import(
        &spectra,
        account.id,
        &[
            eur_order("02-01-2026", 1, "Koop 10 @ 40 EUR", "-400,00", "1,00"),
            vec![format!(
                "03-02-2026,07:30,03-02-2026,{ACME_PRODUCT},\"Iets onbekends\",,EUR,\"1,00\",EUR,\"0,00\","
            )],
        ],
    );
    let d = detail(&spectra, Some(account.id), ACME, "2026-11-26");
    assert!(d.holding.quantity_warning, "{:#?}", d.transactions);
}

fn listing(exchange: &str, ticker: &str) -> ListingCandidate {
    ListingCandidate {
        exchange: exchange.into(),
        ticker: ticker.into(),
        name: None,
        currency: Some(Currency::new("EUR").unwrap()),
        asset_type: AssetType::Stock,
    }
}

/// ACME bought on 2026-01-02, listed in Amsterdam (chosen) and on Xetra.
fn priced_world() -> (Spectra, AccountId, Arc<FakePrices>) {
    let resolver = Arc::new(
        FakeResolver::new("FakeFIGI").with(ACME, vec![listing("NA", "ACME"), listing("GY", "AC1")]),
    );
    let prices = Arc::new(FakePrices::new("FakeQuotes"));
    prices.close("NA", "ACME", "EUR", date("2026-11-25"), "50");
    prices.close("GY", "AC1", "EUR", date("2026-01-02"), "40");
    prices.close("GY", "AC1", "EUR", date("2026-11-25"), "49.5");
    let spectra = Spectra::open_in_memory().unwrap().with_providers(
        Providers::none()
            .with_resolver(resolver)
            .with_prices(prices.clone()),
    );
    let account = spectra.create_account("DEGIRO").unwrap().id;
    import(
        &spectra,
        account,
        &[eur_order(
            "02-01-2026",
            1,
            "Koop 10 @ 40 EUR",
            "-400,00",
            "1,00",
        )],
    );
    refresh(&spectra, "2026-11-26");
    (spectra, account, prices)
}

fn refresh(spectra: &Spectra, today: &str) {
    spectra
        .refresh_market_data(&RefreshRequest {
            today: date(today),
            force: true,
        })
        .unwrap();
}

#[test]
fn the_detail_shows_the_listing_candidates_and_unrealized_pl() {
    let (spectra, _, _) = priced_world();

    let d = detail(&spectra, None, ACME, "2026-11-26");
    let listings: Vec<(&str, bool)> = d
        .listings
        .iter()
        .map(|l| (l.exchange.as_str(), l.chosen))
        .collect();
    assert_eq!(listings, [("GY", false), ("NA", true)]);
    // 10 × 50 − 401 = 99.
    let v = d.holding.valuation.unwrap();
    assert_eq!(v.unrealized_pl, Some(money("99", "EUR")));
}

#[test]
fn overriding_the_listing_refetches_its_prices_from_the_first_trade_and_survives_refresh() {
    let (spectra, _, prices) = priced_world();
    let xetra = detail(&spectra, None, ACME, "2026-11-26")
        .listings
        .into_iter()
        .find(|l| l.exchange == "GY")
        .unwrap();

    spectra.set_listing_override(ACME, Some(xetra.id)).unwrap();
    refresh(&spectra, "2026-11-26");

    let (asked, from, _) = prices.calls().last().unwrap().clone();
    assert_eq!((asked.ticker.as_str(), from), ("AC1", date("2026-01-02")));
    let d = detail(&spectra, None, ACME, "2026-11-26");
    let v = d.holding.valuation.unwrap();
    assert_eq!(
        (v.ticker.as_str(), v.price.close),
        ("AC1", money("49.5", "EUR"))
    );
    assert!(
        d.listings
            .iter()
            .any(|l| l.ticker == "AC1" && l.chosen && l.overridden)
    );

    refresh(&spectra, "2026-11-27");
    let d = detail(&spectra, None, ACME, "2026-11-27");
    assert_eq!(d.holding.valuation.unwrap().ticker, "AC1");
}

#[test]
fn a_sector_tag_is_kept_per_instrument_and_survives_refresh() {
    let (spectra, account, _) = priced_world();
    assert_eq!(
        detail(&spectra, Some(account), ACME, "2026-11-26").sector,
        None
    );

    spectra.set_sector(ACME, Some("  Industrials ")).unwrap();
    refresh(&spectra, "2026-11-27");

    assert_eq!(
        detail(&spectra, Some(account), ACME, "2026-11-27")
            .sector
            .as_deref(),
        Some("Industrials")
    );
    assert_eq!(
        detail(&spectra, None, ACME, "2026-11-27").sector.as_deref(),
        Some("Industrials")
    );
}

#[test]
fn sector_suggestions_are_the_distinct_tags_in_use() {
    let (spectra, _) = acme_world();
    spectra.set_sector(ACME, Some("Technology")).unwrap();
    spectra.set_sector(GLOBEX, Some("Energy")).unwrap();
    spectra
        .set_sector("IE0000000003", Some("Technology"))
        .unwrap();
    assert_eq!(spectra.sectors().unwrap(), ["Energy", "Technology"]);

    // Clearing (or blanking) a tag removes it from the suggestions.
    spectra.set_sector(GLOBEX, None).unwrap();
    spectra.set_sector("IE0000000003", Some("  ")).unwrap();
    assert_eq!(spectra.sectors().unwrap(), ["Technology"]);
}

#[test]
fn a_sector_tag_survives_reimport_and_deleting_all_data_clears_it() {
    let (mut spectra, account) = acme_world();
    spectra.set_sector(ACME, Some("Industrials")).unwrap();
    spectra.rederive(account).unwrap();
    assert_eq!(
        detail(&spectra, Some(account), ACME, "2026-11-26")
            .sector
            .as_deref(),
        Some("Industrials")
    );

    spectra.delete_all_data().unwrap();
    assert!(spectra.sectors().unwrap().is_empty());
}
