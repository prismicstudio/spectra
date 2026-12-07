//! Corporate Actions (splits, ISIN changes) and the Holding warning.
//!
//! DEGIRO does not document these rows and the reference exports contain
//! none, so every fixture here is synthetic, shaped after the phrasings that
//! open-source DEGIRO parsers report (see spec #1, Further Notes).

mod common;

use common::*;
use spectra_core::{
    AccountId, Currency, Decimal, Holding, HoldingQuery, Money, Spectra, Transaction,
    TransactionDetails, TransactionQuery, TransactionType,
};

fn money(amount: &str, currency: &str) -> Money {
    Money::new(amount.parse().unwrap(), Currency::new(currency).unwrap())
}

fn dec(text: &str) -> Decimal {
    text.parse().unwrap()
}

const ACME: &str = "ACME HOLDING NV,NL0000000016";
const GLOBEX: &str = "GLOBEX CORP,US0000000028";

/// Buy 10 ACME @ 45,5 EUR + 2,00 fee on 10-01-2024: cost 457,00 EUR.
fn acme_buy() -> Vec<String> {
    let id = "00000000-0000-4000-8000-000000000001";
    vec![
        format!(
            "10-01-2024,10:00,10-01-2024,{ACME},DEGIRO Transactiekosten en/of kosten van derden,,EUR,\"-2,00\",EUR,\"0,00\",{id}"
        ),
        format!(
            "10-01-2024,10:00,10-01-2024,{ACME},\"Koop 10 @ 45,5 EUR\",,EUR,\"-455,00\",EUR,\"0,00\",{id}"
        ),
    ]
}

/// Buy 5 GLOBEX @ 120 USD settled in EUR on 10-01-2024: cost 602,19 USD
/// (fee converted at 1,0950) and 549,95 EUR (settled, fee included).
fn globex_buy() -> Vec<String> {
    let id = "00000000-0000-4000-8000-000000000002";
    vec![
        format!(
            "10-01-2024,15:40,10-01-2024,{GLOBEX},Valuta Creditering,\"1,0950\",USD,\"600,00\",USD,\"0,00\",{id}"
        ),
        format!(
            "10-01-2024,15:40,10-01-2024,{GLOBEX},Valuta Debitering,,EUR,\"-547,95\",EUR,\"0,00\",{id}"
        ),
        format!(
            "10-01-2024,15:40,10-01-2024,{GLOBEX},DEGIRO Transactiekosten en/of kosten van derden,,EUR,\"-2,00\",EUR,\"0,00\",{id}"
        ),
        format!(
            "10-01-2024,15:40,10-01-2024,{GLOBEX},Koop 5 @ 120 USD,,USD,\"-600,00\",USD,\"-600,00\",{id}"
        ),
    ]
}

/// A row without Order Id. `product_isin` is `"NAME,ISIN"`; `amount` is
/// `None` for a row without currency and amount.
fn row(date: &str, product_isin: &str, description: &str, amount: Option<(&str, &str)>) -> String {
    let (currency, amount) = amount.map_or((String::new(), String::new()), |(a, c)| {
        (c.to_owned(), format!("\"{a}\""))
    });
    format!(
        "{date},07:30,{date},{product_isin},\"{description}\",,{currency},{amount},{currency},{},",
        if currency.is_empty() { "" } else { "\"0,00\"" }
    )
}

/// Imports the given rows (newest first) into a fresh Account.
fn import(rows: &[Vec<String>]) -> (Spectra, AccountId) {
    let (spectra, account) = workspace();
    let rows: Vec<&str> = rows.iter().flatten().map(String::as_str).collect();
    spectra
        .commit_import(account.id, &nl_export(&rows))
        .unwrap();
    (spectra, account.id)
}

fn holdings(spectra: &Spectra, account: Option<AccountId>) -> Vec<Holding> {
    spectra
        .list_holdings(&HoldingQuery {
            account,
            include_closed: false,
        })
        .unwrap()
}

fn only(holdings: Vec<Holding>) -> Holding {
    assert_eq!(holdings.len(), 1, "{holdings:#?}");
    holdings.into_iter().next().unwrap()
}

fn of_type(spectra: &Spectra, transaction_type: TransactionType) -> Vec<Transaction> {
    spectra
        .list_transactions(&TransactionQuery {
            types: vec![transaction_type],
            ..TransactionQuery::default()
        })
        .unwrap()
}

/// The single Corporate Action, checked to have no cash effect and to
/// consist of exactly two Raw Rows.
fn the_corporate_action(spectra: &Spectra) -> Transaction {
    let actions = of_type(spectra, TransactionType::CorporateAction);
    assert_eq!(actions.len(), 1, "{actions:#?}");
    let action = actions.into_iter().next().unwrap();
    assert_eq!(action.raw_row_ids.len(), 2);
    assert_eq!(action.amount, None, "a Corporate Action moves no cash");
    assert!(
        of_type(spectra, TransactionType::Unclassified).is_empty(),
        "every row is classified"
    );
    action
}

/// (quantity, Average Cost, cost value) in the trading and the Base Currency.
fn costs(h: &Holding) -> (Decimal, Money, Money, Money, Money) {
    let trading = h.trading.as_ref().expect("trading cost");
    let base = h.base.as_ref().expect("base cost");
    (
        h.quantity,
        trading.average_cost,
        trading.cost_value,
        base.average_cost,
        base.cost_value,
    )
}

fn split_of(action: &Transaction) -> (Decimal, &str, Decimal, &str) {
    let TransactionDetails::CorporateAction(details) = &action.details else {
        panic!("not a Corporate Action: {action:#?}");
    };
    (
        details.from.quantity,
        details.from.instrument.isin.as_str(),
        details.to.quantity,
        details.to.instrument.isin.as_str(),
    )
}

#[test]
fn a_forward_stock_split_pair_quadruples_the_quantity_at_unchanged_cost() {
    let (spectra, account) = import(&[
        vec![
            row(
                "01-06-2024",
                ACME,
                "STOCK SPLIT: Buy 40 ACME HOLDING NV@11,375 EUR",
                Some(("-455,00", "EUR")),
            ),
            row(
                "01-06-2024",
                ACME,
                "STOCK SPLIT: Sell 10 ACME HOLDING NV@45,5 EUR",
                Some(("455,00", "EUR")),
            ),
        ],
        acme_buy(),
    ]);

    let action = the_corporate_action(&spectra);
    assert_eq!(
        split_of(&action),
        (dec("10"), "NL0000000016", dec("40"), "NL0000000016")
    );
    assert_eq!(action.instrument.as_ref().unwrap().isin, "NL0000000016");

    let holding = only(holdings(&spectra, Some(account)));
    assert!(!holding.quantity_warning);
    assert_eq!(
        costs(&holding),
        (
            dec("40"),
            money("11.425", "EUR"),
            money("457", "EUR"),
            money("11.425", "EUR"),
            money("457", "EUR"),
        ),
        "457,00 EUR total cost spread over 40 shares"
    );
}

#[test]
fn a_reverse_split_recalculates_average_cost_in_both_currencies() {
    let (spectra, account) = import(&[
        vec![
            row(
                "01-06-2024",
                GLOBEX,
                "STOCK SPLIT: Sell 5 GLOBEX CORP@120 USD",
                Some(("600,00", "USD")),
            ),
            row(
                "01-06-2024",
                GLOBEX,
                "STOCK SPLIT: Buy 1 GLOBEX CORP@600 USD",
                Some(("-600,00", "USD")),
            ),
        ],
        globex_buy(),
    ]);

    let action = the_corporate_action(&spectra);
    assert_eq!(
        split_of(&action),
        (dec("5"), "US0000000028", dec("1"), "US0000000028")
    );
    assert_eq!(
        costs(&only(holdings(&spectra, Some(account)))),
        (
            dec("1"),
            money("602.19", "USD"),
            money("602.19", "USD"),
            money("549.95", "EUR"),
            money("549.95", "EUR"),
        )
    );
}

#[test]
fn a_side_less_split_pair_takes_its_direction_from_the_amounts() {
    // Negative amount = units in (as with `Koop`), positive = units out.
    let (spectra, account) = import(&[
        vec![
            row(
                "01-06-2024",
                ACME,
                "SPLIT AANPASSING: 10 ACME HOLDING NV @ 45,5 EUR (NL0000000016)",
                Some(("455,00", "EUR")),
            ),
            row(
                "01-06-2024",
                ACME,
                "SPLIT AANPASSING: 20 ACME HOLDING NV @ 22,75 EUR (NL0000000016)",
                Some(("-455,00", "EUR")),
            ),
        ],
        acme_buy(),
    ]);

    let action = the_corporate_action(&spectra);
    assert_eq!(
        split_of(&action),
        (dec("10"), "NL0000000016", dec("20"), "NL0000000016")
    );
    assert_eq!(
        costs(&only(holdings(&spectra, Some(account)))),
        (
            dec("20"),
            money("22.85", "EUR"),
            money("457", "EUR"),
            money("22.85", "EUR"),
            money("457", "EUR"),
        )
    );
}

#[test]
fn a_split_pair_without_amounts_pairs_on_instrument_and_date() {
    // No Buy/Sell word and no amount: the side matching the quantity held goes out.
    let (spectra, account) = import(&[
        vec![
            row(
                "01-06-2024",
                ACME,
                "SPLIT AANPASSING: 10 ACME HOLDING NV @ 45,5 EUR (NL0000000016)",
                None,
            ),
            row(
                "01-06-2024",
                ACME,
                "SPLIT AANPASSING: 30 ACME HOLDING NV @ 15,1667 EUR (NL0000000016)",
                None,
            ),
        ],
        acme_buy(),
    ]);

    let action = the_corporate_action(&spectra);
    let TransactionDetails::CorporateAction(details) = &action.details else {
        panic!("not a Corporate Action");
    };
    assert!(!details.direction_known);
    let holding = only(holdings(&spectra, Some(account)));
    assert_eq!(holding.quantity, dec("30"));
    assert_eq!(
        holding.base.as_ref().unwrap().cost_value,
        money("457", "EUR")
    );
    assert_eq!(
        holding.base.as_ref().unwrap().average_cost,
        money("15.2333", "EUR")
    );
}

const NEWCO: &str = "ACME GROUP NV,NL0000000057";

#[test]
fn an_isin_change_moves_the_holding_and_its_history_to_the_new_instrument() {
    let sell_id = "00000000-0000-4000-8000-000000000003";
    let (spectra, account) = import(&[
        // A later Sell of the new Instrument realises against the moved cost.
        vec![
            format!(
                "01-09-2024,10:00,01-09-2024,{NEWCO},DEGIRO Transactiekosten en/of kosten van derden,,EUR,\"-2,00\",EUR,\"0,00\",{sell_id}"
            ),
            format!(
                "01-09-2024,10:00,01-09-2024,{NEWCO},Verkoop 5 @ 50 EUR,,EUR,\"250,00\",EUR,\"0,00\",{sell_id}"
            ),
        ],
        vec![
            row(
                "01-06-2024",
                NEWCO,
                "ISIN CHANGE: Buy 10 ACME GROUP NV@45,5 EUR",
                Some(("-455,00", "EUR")),
            ),
            row(
                "01-06-2024",
                ACME,
                "ISIN CHANGE: Sell 10 ACME HOLDING NV@45,5 EUR",
                Some(("455,00", "EUR")),
            ),
        ],
        acme_buy(),
    ]);

    let action = the_corporate_action(&spectra);
    assert_eq!(
        split_of(&action),
        (dec("10"), "NL0000000016", dec("10"), "NL0000000057")
    );
    assert_eq!(action.instrument.as_ref().unwrap().isin, "NL0000000057");

    let holding = only(holdings(&spectra, Some(account)));
    assert_eq!(holding.instrument.isin, "NL0000000057");
    assert_eq!(holding.instrument.name, "ACME GROUP NV");
    assert_eq!(holding.previous_isins, vec!["NL0000000016".to_owned()]);
    let base = holding.base.as_ref().unwrap();
    assert_eq!(
        (
            holding.quantity,
            base.average_cost,
            base.cost_value,
            base.realized_pl
        ),
        (
            dec("5"),
            money("45.7", "EUR"),
            money("228.5", "EUR"),
            money("19.5", "EUR")
        ),
        "248,00 net proceeds − 228,50 released cost"
    );
}

#[test]
fn a_dutch_isin_change_pair_is_a_corporate_action() {
    let (spectra, account) = import(&[
        vec![
            row(
                "01-06-2024",
                NEWCO,
                "WIJZIGING ISIN: Koop 10 ACME GROUP NV@45,5 EUR",
                Some(("-455,00", "EUR")),
            ),
            row(
                "01-06-2024",
                ACME,
                "WIJZIGING ISIN: Verkoop 10 ACME HOLDING NV@45,5 EUR",
                Some(("455,00", "EUR")),
            ),
        ],
        acme_buy(),
    ]);

    the_corporate_action(&spectra);
    let holding = only(holdings(&spectra, Some(account)));
    assert_eq!(holding.instrument.isin, "NL0000000057");
    assert_eq!(holding.quantity, dec("10"));
}

#[test]
fn a_productwijziging_pair_moves_the_holding_without_cash() {
    let (spectra, account) = import(&[
        vec![
            row(
                "01-06-2024",
                ACME,
                "PRODUCTWIJZIGING: Verkoop 10 ACME HOLDING NV@45,5 EUR",
                Some(("455,00", "EUR")),
            ),
            row(
                "01-06-2024",
                NEWCO,
                "PRODUCTWIJZIGING: Koop 10 ACME GROUP NV@45,5 EUR",
                Some(("-455,00", "EUR")),
            ),
        ],
        acme_buy(),
    ]);

    the_corporate_action(&spectra);
    let holding = only(holdings(&spectra, None));
    assert_eq!(holding.instrument.isin, "NL0000000057");
    assert_eq!(
        costs(&holding),
        (
            dec("10"),
            money("45.7", "EUR"),
            money("457", "EUR"),
            money("45.7", "EUR"),
            money("457", "EUR"),
        )
    );
    assert_eq!(
        only(holdings(&spectra, Some(account))).instrument.isin,
        "NL0000000057"
    );
}

#[test]
fn a_merger_with_cash_stays_unclassified_and_flags_the_holding() {
    let (spectra, account) = import(&[
        vec![row(
            "01-06-2024",
            ACME,
            "FUSIE: Verkoop 10 ACME HOLDING NV@50 EUR",
            Some(("500,00", "EUR")),
        )],
        globex_buy(),
        acme_buy(),
    ]);

    assert_eq!(of_type(&spectra, TransactionType::Unclassified).len(), 1);
    assert!(of_type(&spectra, TransactionType::CorporateAction).is_empty());
    for scope in [Some(account), None] {
        let flagged: Vec<(String, bool)> = holdings(&spectra, scope)
            .into_iter()
            .map(|h| (h.instrument.isin, h.quantity_warning))
            .collect();
        assert_eq!(
            flagged,
            vec![
                ("NL0000000016".to_owned(), true),
                ("US0000000028".to_owned(), false)
            ]
        );
    }
}

#[test]
fn a_lone_split_row_stays_unclassified_and_flags_the_holding() {
    let (spectra, account) = import(&[
        vec![row(
            "01-06-2024",
            ACME,
            "STOCK SPLIT: Buy 40 ACME HOLDING NV@11,375 EUR",
            Some(("-455,00", "EUR")),
        )],
        acme_buy(),
    ]);

    assert!(of_type(&spectra, TransactionType::CorporateAction).is_empty());
    let holding = only(holdings(&spectra, Some(account)));
    assert_eq!(holding.quantity, dec("10"));
    assert!(holding.quantity_warning);
}

#[test]
fn a_warning_on_the_old_isin_follows_the_holding_after_an_isin_change() {
    let (spectra, account) = import(&[
        vec![
            row(
                "01-06-2024",
                NEWCO,
                "ISIN CHANGE: Buy 10 ACME GROUP NV@45,5 EUR",
                Some(("-455,00", "EUR")),
            ),
            row(
                "01-06-2024",
                ACME,
                "ISIN CHANGE: Sell 10 ACME HOLDING NV@45,5 EUR",
                Some(("455,00", "EUR")),
            ),
            row("01-03-2024", ACME, "Onbekende boeking", None),
        ],
        acme_buy(),
    ]);

    let holding = only(holdings(&spectra, Some(account)));
    assert_eq!(holding.instrument.isin, "NL0000000057");
    assert!(holding.quantity_warning);
}

#[test]
fn an_isin_change_pair_without_product_names_is_a_corporate_action() {
    let (spectra, account) = import(&[
        vec![
            row(
                "01-06-2024",
                NEWCO,
                "WIJZIGING ISIN: Koop 10 @ 45,5 EUR",
                Some(("-455,00", "EUR")),
            ),
            row(
                "01-06-2024",
                ACME,
                "WIJZIGING ISIN: Verkoop 10 @ 45,5 EUR",
                Some(("455,00", "EUR")),
            ),
        ],
        acme_buy(),
    ]);

    let action = the_corporate_action(&spectra);
    assert_eq!(
        split_of(&action),
        (dec("10"), "NL0000000016", dec("10"), "NL0000000057")
    );
    let holding = only(holdings(&spectra, Some(account)));
    assert_eq!(holding.instrument.isin, "NL0000000057");
}

#[test]
fn a_reverse_split_into_a_new_isin_of_part_of_the_units_leaves_the_rest_on_the_old_isin() {
    let (spectra, account) = import(&[
        vec![
            row(
                "01-06-2024",
                ACME,
                "DELISTING: Verkoop 2 @ 0 EUR",
                Some(("0,00", "EUR")),
            ),
            row(
                "01-06-2024",
                ACME,
                "Contante Verrekening Aandelen",
                Some(("9,10", "EUR")),
            ),
            row(
                "01-06-2024",
                NEWCO,
                "SPLIT AANPASSING: 2 ACME GROUP NV @ 182 EUR (NL0000000057)",
                Some(("-364,00", "EUR")),
            ),
            row(
                "01-06-2024",
                ACME,
                "SPLIT AANPASSING: 8 ACME HOLDING NV @ 45,5 EUR (NL0000000016)",
                Some(("364,00", "EUR")),
            ),
        ],
        acme_buy(),
    ]);

    let holding = only(holdings(&spectra, Some(account)));
    assert_eq!(holding.instrument.isin, "NL0000000057");
    assert_eq!(
        costs(&holding),
        (
            dec("2"),
            money("182.8", "EUR"),
            money("365.6", "EUR"),
            money("182.8", "EUR"),
            money("365.6", "EUR"),
        ),
        "8 of 10 units moved at 8/10 of the 457,00 cost"
    );
}
