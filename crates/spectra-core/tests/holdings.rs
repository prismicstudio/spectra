//! Holdings with Average Cost in the trading currency and the Base Currency.

mod common;

use common::*;
use spectra_core::{AccountId, Currency, Decimal, Holding, HoldingQuery, Money, Spectra};

fn money(amount: &str, currency: &str) -> Money {
    Money::new(amount.parse().unwrap(), Currency::new(currency).unwrap())
}

fn dec(text: &str) -> Decimal {
    text.parse().unwrap()
}

const ACME: &str = "ACME HOLDING NV,NL0000000016";
const GLOBEX: &str = "GLOBEX CORP,US0000000028";

/// An EUR order: trade row plus fee row. `amount` is the trade row's signed cash.
fn eur_order(date: &str, order: u32, description: &str, amount: &str, fee: &str) -> Vec<String> {
    let id = format!("00000000-0000-4000-8000-{order:012}");
    vec![
        format!(
            "{date},10:00,{date},{ACME},DEGIRO Transactiekosten en/of kosten van derden,,EUR,\"-{fee}\",EUR,\"0,00\",{id}"
        ),
        format!("{date},10:00,{date},{ACME},\"{description}\",,EUR,\"{amount}\",EUR,\"0,00\",{id}"),
    ]
}

/// A USD order settled in EUR: FX pair, EUR fee and the USD trade row.
fn usd_order(
    date: &str,
    order: u32,
    description: &str,
    usd: &str,
    eur: &str,
    fx: &str,
    fee: &str,
) -> Vec<String> {
    let id = format!("00000000-0000-4000-8000-{order:012}");
    let neg = |s: &str| s.strip_prefix('-').map_or(format!("-{s}"), str::to_owned);
    vec![
        format!(
            "{date},16:00,{date},{GLOBEX},Valuta X,\"{fx}\",USD,\"{}\",USD,\"0,00\",{id}",
            neg(usd)
        )
        .replace(
            "Valuta X",
            if usd.starts_with('-') {
                "Valuta Creditering"
            } else {
                "Valuta Debitering"
            },
        ),
        format!(
            "{date},16:00,{date},{GLOBEX},{},,EUR,\"{eur}\",EUR,\"0,00\",{id}",
            if eur.starts_with('-') {
                "Valuta Debitering"
            } else {
                "Valuta Creditering"
            }
        ),
        format!(
            "{date},16:00,{date},{GLOBEX},DEGIRO Transactiekosten en/of kosten van derden,,EUR,\"-{fee}\",EUR,\"0,00\",{id}"
        ),
        format!("{date},16:00,{date},{GLOBEX},\"{description}\",,USD,\"{usd}\",USD,\"0,00\",{id}"),
    ]
}

fn import(spectra: &Spectra, account: AccountId, orders: &[Vec<String>]) {
    let rows: Vec<&str> = orders.iter().rev().flatten().map(String::as_str).collect();
    spectra.commit_import(account, &nl_export(&rows)).unwrap();
}

fn holdings(spectra: &Spectra, account: Option<AccountId>, include_closed: bool) -> Vec<Holding> {
    spectra
        .list_holdings(&HoldingQuery {
            account,
            include_closed,
        })
        .unwrap()
}

fn only(holdings: Vec<Holding>) -> Holding {
    assert_eq!(holdings.len(), 1, "{holdings:#?}");
    holdings.into_iter().next().unwrap()
}

/// (quantity, Average Cost, cost value, Realized P/L) in one currency.
fn figures(h: &Holding, base: bool) -> (Decimal, Money, Money, Money) {
    let basis = if base { &h.base } else { &h.trading };
    let basis = basis.as_ref().expect("cost basis");
    (
        h.quantity,
        basis.average_cost,
        basis.cost_value,
        basis.realized_pl,
    )
}

#[test]
fn an_eur_buy_opens_a_holding_at_cost_including_fees() {
    let (spectra, account) = workspace();
    import(
        &spectra,
        account.id,
        &[eur_order(
            "10-01-2024",
            1,
            "Koop 10 @ 45,5 EUR",
            "-455,00",
            "2,00",
        )],
    );

    let holding = only(holdings(&spectra, Some(account.id), false));
    assert_eq!(holding.instrument.isin, "NL0000000016");
    assert_eq!(holding.instrument.name, "ACME HOLDING NV");
    assert_eq!(holding.account_id, Some(account.id));
    assert!(!holding.closed);
    let expected = (
        dec("10"),
        money("45.7", "EUR"),
        money("457.00", "EUR"),
        money("0", "EUR"),
    );
    assert_eq!(figures(&holding, true), expected);
    assert_eq!(figures(&holding, false), expected);
}

#[test]
fn eur_buy_partial_sell_full_sell_and_rebuy() {
    let (spectra, account) = workspace();
    let buy = eur_order("10-01-2024", 1, "Koop 10 @ 45,5 EUR", "-455,00", "2,00");
    let partial = eur_order("01-02-2024", 2, "Verkoop 4 @ 50 EUR", "200,00", "2,00");
    let add = eur_order("01-03-2024", 3, "Koop 4 @ 40 EUR", "-160,00", "1,00");
    let full = eur_order("01-04-2024", 4, "Verkoop 10 @ 42 EUR", "420,00", "2,00");
    let rebuy = eur_order("01-05-2024", 5, "Koop 5 @ 30 EUR", "-150,00", "1,00");

    import(&spectra, account.id, &[buy, partial]);
    let after_partial = only(holdings(&spectra, Some(account.id), false));
    assert_eq!(
        figures(&after_partial, true),
        (
            dec("6"),
            money("45.7", "EUR"),
            money("274.20", "EUR"),
            money("15.20", "EUR")
        ),
        "Average Cost is unchanged by a Sell; P/L = 198.00 − 4 × 45.70"
    );

    import(&spectra, account.id, &[add]);
    let after_add = only(holdings(&spectra, Some(account.id), false));
    assert_eq!(
        figures(&after_add, true),
        (
            dec("10"),
            money("43.52", "EUR"),
            money("435.20", "EUR"),
            money("15.20", "EUR")
        )
    );

    import(&spectra, account.id, &[full]);
    assert!(
        holdings(&spectra, Some(account.id), false).is_empty(),
        "closed Holdings are hidden by default"
    );
    let closed = only(holdings(&spectra, Some(account.id), true));
    assert!(closed.closed);
    assert_eq!(
        figures(&closed, true),
        (
            dec("0"),
            money("0", "EUR"),
            money("0", "EUR"),
            money("-2.00", "EUR")
        ),
        "418.00 − 435.20 = −17.20 added to 15.20"
    );

    import(&spectra, account.id, &[rebuy]);
    let reopened = only(holdings(&spectra, Some(account.id), false));
    assert!(!reopened.closed);
    assert_eq!(
        figures(&reopened, true),
        (
            dec("5"),
            money("30.2", "EUR"),
            money("151.00", "EUR"),
            money("-2.00", "EUR")
        ),
        "a re-buy starts from a fresh Average Cost and keeps Realized P/L"
    );
}

#[test]
fn usd_holding_tracks_cost_in_usd_and_settled_eur() {
    let (spectra, account) = workspace();
    let buy = usd_order(
        "10-01-2024",
        1,
        "Koop 5 @ 120 USD",
        "-600,00",
        "-547,95",
        "1,0950",
        "2,00",
    );
    let partial = usd_order(
        "01-03-2024",
        2,
        "Verkoop 2 @ 130 USD",
        "260,00",
        "242,72",
        "1,0712",
        "2,00",
    );
    let full = usd_order(
        "01-05-2024",
        3,
        "Verkoop 3 @ 110 USD",
        "330,00",
        "300,00",
        "1,1000",
        "2,00",
    );
    let rebuy = usd_order(
        "01-06-2024",
        4,
        "Koop 1 @ 100 USD",
        "-100,00",
        "-92,59",
        "1,0800",
        "1,00",
    );

    import(&spectra, account.id, &[buy]);
    let opened = only(holdings(&spectra, Some(account.id), false));
    assert_eq!(
        figures(&opened, true),
        (
            dec("5"),
            money("109.99", "EUR"),
            money("549.95", "EUR"),
            money("0", "EUR")
        ),
        "Base Currency cost is what was actually settled: 547.95 + 2.00 fee"
    );
    assert_eq!(
        figures(&opened, false),
        (
            dec("5"),
            money("120.438", "USD"),
            money("602.19", "USD"),
            money("0", "USD")
        ),
        "trading-currency cost: 600 + 2.00 EUR fee × 1.0950"
    );

    import(&spectra, account.id, &[partial]);
    let after_partial = only(holdings(&spectra, Some(account.id), false));
    assert_eq!(
        figures(&after_partial, true),
        (
            dec("3"),
            money("109.99", "EUR"),
            money("329.97", "EUR"),
            money("20.74", "EUR")
        )
    );
    assert_eq!(
        figures(&after_partial, false),
        (
            dec("3"),
            money("120.438", "USD"),
            money("361.31", "USD"),
            money("16.98", "USD")
        ),
        "260 − 2.00 × 1.0712 − 2 × 120.438"
    );

    import(&spectra, account.id, &[full]);
    let closed = only(holdings(&spectra, Some(account.id), true));
    assert!(closed.closed);
    assert_eq!(figures(&closed, true).3, money("-11.23", "EUR"));
    assert_eq!(figures(&closed, false).3, money("-16.53", "USD"));

    import(&spectra, account.id, &[rebuy]);
    let reopened = only(holdings(&spectra, Some(account.id), false));
    assert_eq!(
        figures(&reopened, true),
        (
            dec("1"),
            money("93.59", "EUR"),
            money("93.59", "EUR"),
            money("-11.23", "EUR")
        )
    );
    assert_eq!(
        figures(&reopened, false),
        (
            dec("1"),
            money("101.08", "USD"),
            money("101.08", "USD"),
            money("-16.53", "USD")
        )
    );
}

#[test]
fn portfolio_holdings_combine_accounts() {
    let spectra = Spectra::open_in_memory().unwrap();
    let first = spectra.create_account("DEGIRO").unwrap();
    let second = spectra.create_account("DEGIRO 2").unwrap();
    import(
        &spectra,
        first.id,
        &[eur_order(
            "10-01-2024",
            1,
            "Koop 10 @ 45,5 EUR",
            "-455,00",
            "2,00",
        )],
    );
    import(
        &spectra,
        second.id,
        &[
            eur_order("10-01-2024", 1, "Koop 10 @ 40 EUR", "-400,00", "3,00"),
            eur_order("01-02-2024", 2, "Verkoop 5 @ 50 EUR", "250,00", "2,00"),
        ],
    );

    assert_eq!(
        holdings(&spectra, Some(second.id), false)[0].quantity,
        dec("5")
    );
    let portfolio = only(holdings(&spectra, None, false));
    assert_eq!(portfolio.account_id, None);
    assert_eq!(
        figures(&portfolio, true),
        (
            dec("15"),
            money("43.9", "EUR"),
            money("658.50", "EUR"),
            money("46.50", "EUR")
        ),
        "457.00 + 5 × 40.30; P/L 248.00 − 201.50"
    );
}

#[test]
fn the_sample_export_holdings() {
    let (spectra, account) = workspace();
    spectra
        .commit_import(account.id, &file("Account.csv", NL_EXPORT))
        .unwrap();

    let open: Vec<_> = holdings(&spectra, Some(account.id), false)
        .into_iter()
        .map(|h| (h.instrument.isin, h.quantity))
        .collect();
    assert_eq!(
        open,
        vec![
            ("NL0000000016".to_owned(), dec("4")),
            ("US0000000069".to_owned(), dec("2")),
            ("IE0000000038".to_owned(), dec("3")),
        ],
        "ordered by Instrument name; GLOBEX is sold out"
    );
    assert_eq!(holdings(&spectra, Some(account.id), true).len(), 4);
}
