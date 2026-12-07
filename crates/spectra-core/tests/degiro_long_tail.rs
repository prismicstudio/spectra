//! The less common DEGIRO rows: interest variants, bond coupons and accrued
//! interest, securities lending, ADR fees, transaction taxes, delistings,
//! spin-offs, reversed bookings and the former money market fund. Shapes
//! follow real exports; names, ISINs and amounts are made up.

mod common;

use common::*;
use spectra_core::{
    Currency, Decimal, HoldingQuery, Money, Spectra, Trade, TradeSide, Transaction,
    TransactionDetails, TransactionQuery, TransactionType,
};

fn money(amount: &str, currency: &str) -> Money {
    Money::new(amount.parse().unwrap(), Currency::new(currency).unwrap())
}

fn dec(text: &str) -> Decimal {
    text.parse().unwrap()
}

fn import(rows: &[&str]) -> Spectra {
    let (spectra, account) = workspace();
    spectra.commit_import(account.id, &nl_export(rows)).unwrap();
    spectra
}

fn ledger(spectra: &Spectra) -> Vec<Transaction> {
    spectra
        .list_transactions(&TransactionQuery {
            types: TransactionType::ALL.to_vec(),
            ..TransactionQuery::default()
        })
        .unwrap()
}

fn types_and_amounts(spectra: &Spectra) -> Vec<(TransactionType, Option<Money>)> {
    ledger(spectra)
        .into_iter()
        .map(|t| (t.transaction_type, t.amount))
        .collect()
}

fn trade(transaction: &Transaction) -> &Trade {
    match &transaction.details {
        TransactionDetails::Trade(trade) => trade,
        other => panic!("expected Trade details, got {other:?}"),
    }
}

const BOND: &str = "RABO CERT,XS0000000013";
const ADR: &str = "ADR ON GLOBEX,US0000000028";
const OLD: &str = "INITECH INC,US0000000036";
const SPUN: &str = "INITECH MOBILITY,US0000000044";

#[test]
fn interest_rows_in_every_known_phrasing_are_interest() {
    let spectra = import(&[
        "03-12-2026,11:46,30-11-2026,,,Rente,,EUR,\"-55,46\",EUR,\"-100,00\",",
        "27-11-2026,07:00,27-11-2026,,,Inkomsten uit Securities Lending - Oktober,,EUR,\"0,02\",EUR,\"-44,54\",",
        "13-07-2025,07:00,13-07-2025,,,DEGIRO Geldmarktfondsen Compensatie,,EUR,\"0,27\",EUR,\"-44,56\",",
        "01-10-2022,07:00,30-09-2022,,,Flatex Interest,,EUR,\"-0,01\",EUR,\"-44,83\",",
    ]);

    assert_eq!(
        types_and_amounts(&spectra),
        vec![
            (TransactionType::Interest, Some(money("-55.46", "EUR"))),
            (TransactionType::Interest, Some(money("0.02", "EUR"))),
            (TransactionType::Interest, Some(money("0.27", "EUR"))),
            (TransactionType::Interest, Some(money("-0.01", "EUR"))),
        ]
    );
}

#[test]
fn a_bond_coupon_is_interest_on_the_bond() {
    let spectra = import(&[&format!(
        "01-07-2025,07:00,30-06-2025,{BOND},Coupon,,EUR,\"16,25\",EUR,\"16,25\","
    )]);

    let all = ledger(&spectra);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].transaction_type, TransactionType::Interest);
    assert_eq!(all[0].instrument.as_ref().unwrap().isin, "XS0000000013");
}

#[test]
fn accrued_interest_on_a_bond_trade_is_interest_beside_the_trade() {
    let id = "00000000-0000-4000-8000-000000000001";
    let spectra = import(&[
        &format!(
            "02-04-2024,10:00,02-04-2024,{BOND},Meegekochte Rente,,EUR,\"-0,90\",EUR,\"0,00\",{id}"
        ),
        &format!(
            "02-04-2024,10:00,02-04-2024,{BOND},\"Koop 1.000 @ 105,9 EUR\",,EUR,\"-1059,00\",EUR,\"0,90\",{id}"
        ),
    ]);

    let all = ledger(&spectra);
    let types: Vec<_> = all.iter().map(|t| t.transaction_type).collect();
    assert!(types.contains(&TransactionType::Buy), "{all:#?}");
    let buy = all
        .iter()
        .find(|t| t.transaction_type == TransactionType::Buy)
        .unwrap();
    assert_eq!(trade(buy).quantity, dec("1000"));
    assert_eq!(buy.amount, Some(money("-1059.00", "EUR")));
    let interest = all
        .iter()
        .find(|t| t.transaction_type == TransactionType::Interest)
        .expect("accrued interest");
    assert_eq!(interest.amount, Some(money("-0.90", "EUR")));
    assert_eq!(all.len(), 2);
}

#[test]
fn an_adr_fee_is_a_fee_and_a_reversed_one_nets_out_as_internal() {
    let spectra = import(&[
        &format!(
            "27-05-2025,07:00,20-05-2025,{ADR},ADR/GDR Externe Kosten,,USD,\"0,01\",USD,\"0,00\","
        ),
        &format!(
            "27-05-2025,07:00,20-05-2025,{ADR},ADR/GDR Externe Kosten,,USD,\"-0,01\",USD,\"-0,01\","
        ),
        &format!(
            "21-05-2025,07:00,20-05-2025,{ADR},ADR/GDR Externe Kosten,,USD,\"-0,01\",USD,\"0,00\","
        ),
    ]);

    assert_eq!(
        types_and_amounts(&spectra),
        vec![
            (TransactionType::Fee, Some(money("-0.01", "USD"))),
            (TransactionType::Internal, Some(money("0.00", "USD"))),
        ]
    );
}

#[test]
fn a_capital_return_and_its_reversal_are_internal() {
    let spectra = import(&[
        &format!(
            "11-07-2025,07:00,10-07-2025,{ADR},Kapitaalsuitkering,,USD,\"-0,95\",USD,\"0,00\","
        ),
        &format!(
            "11-07-2025,07:00,10-07-2025,{ADR},Kapitaalsuitkering,,USD,\"0,95\",USD,\"0,95\","
        ),
    ]);

    assert_eq!(
        types_and_amounts(&spectra),
        vec![(TransactionType::Internal, Some(money("0.00", "USD")))]
    );
}

#[test]
fn a_transaction_tax_with_the_order_id_is_part_of_the_trade_fees() {
    let id = "00000000-0000-4000-8000-000000000002";
    let spectra = import(&[
        &format!(
            "24-02-2025,10:00,24-02-2025,{BOND},Transactiebelasting Italië,,EUR,\"-0,50\",EUR,\"0,00\",{id}"
        ),
        &format!(
            "24-02-2025,10:00,24-02-2025,{BOND},DEGIRO Transactiekosten en/of kosten van derden,,EUR,\"-3,00\",EUR,\"0,50\",{id}"
        ),
        &format!(
            "24-02-2025,10:00,24-02-2025,{BOND},\"Koop 10 @ 5 EUR\",,EUR,\"-50,00\",EUR,\"3,50\",{id}"
        ),
    ]);

    let all = ledger(&spectra);
    assert_eq!(all.len(), 1, "{all:#?}");
    assert_eq!(trade(&all[0]).fees, money("3.50", "EUR"));
    assert_eq!(all[0].amount, Some(money("-53.50", "EUR")));
}

/// Buy 52 INITECH @ 1 USD on 10-01-2024, without fees or FX.
fn initech_buy() -> String {
    format!(
        "10-01-2024,10:00,10-01-2024,{OLD},Koop 52 @ 1 USD,,USD,\"-52,00\",USD,\"0,00\",00000000-0000-4000-8000-000000000003"
    )
}

#[test]
fn a_delisting_with_its_cash_settlement_is_a_sell_and_a_rebooking_nets_out() {
    let spectra = import(&[
        &format!(
            "31-07-2024,15:23,17-06-2024,{OLD},Contante Verrekening Aandelen,,USD,\"6,74\",USD,\"0,00\","
        ),
        &format!(
            "31-07-2024,15:23,17-06-2024,{OLD},DELISTING: Verkoop 52 @ 0 USD,,USD,\"0,00\",USD,\"0,00\","
        ),
        &format!(
            "31-07-2024,15:20,17-06-2024,{OLD},Contante Verrekening Aandelen,,USD,\"-6,74\",USD,\"0,00\","
        ),
        &format!(
            "31-07-2024,15:20,17-06-2024,{OLD},DELISTING: Koop 52 @ 0 USD,,USD,\"0,00\",USD,\"0,00\","
        ),
        &format!(
            "17-06-2024,15:51,17-06-2024,{OLD},Contante Verrekening Aandelen,,USD,\"6,74\",USD,\"0,00\","
        ),
        &format!(
            "17-06-2024,15:51,17-06-2024,{OLD},DELISTING: Verkoop 52 @ 0 USD,,USD,\"0,00\",USD,\"0,00\","
        ),
        &initech_buy(),
    ]);

    let all = ledger(&spectra);
    assert!(
        all.iter()
            .all(|t| t.transaction_type != TransactionType::Unclassified),
        "{all:#?}"
    );
    let sells: Vec<_> = all
        .iter()
        .filter(|t| t.transaction_type == TransactionType::Sell)
        .collect();
    assert_eq!(sells.len(), 2);
    for sell in sells {
        assert_eq!(trade(sell).side, TradeSide::Sell);
        assert_eq!(trade(sell).quantity, dec("52"));
        assert_eq!(sell.amount, Some(money("6.74", "USD")));
    }
    let open = spectra
        .list_holdings(&HoldingQuery {
            account: None,
            include_closed: false,
        })
        .unwrap();
    assert!(open.is_empty(), "the delisted Holding is closed: {open:#?}");
}

#[test]
fn a_delisting_without_cash_is_a_sell_for_nothing() {
    let spectra = import(&[
        &format!(
            "17-06-2024,15:51,17-06-2024,{OLD},DELISTING: Verkoop 52 @ 0 USD,,USD,\"0,00\",USD,\"0,00\","
        ),
        &initech_buy(),
    ]);

    let sell = ledger(&spectra)
        .into_iter()
        .find(|t| t.transaction_type == TransactionType::Sell)
        .expect("a Sell");
    assert_eq!(trade(&sell).gross, money("0", "USD"));
}

#[test]
fn spun_off_units_are_a_buy_at_zero_cost() {
    let spectra = import(&[&format!(
        "01-07-2026,13:59,01-07-2026,{SPUN},SPIN-OFF: Koop 3 @ 0 USD,,USD,\"0,00\",USD,\"0,00\","
    )]);

    let all = ledger(&spectra);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].transaction_type, TransactionType::Buy);
    assert_eq!(trade(&all[0]).quantity, dec("3"));
    let holding = spectra
        .list_holdings(&HoldingQuery {
            account: None,
            include_closed: false,
        })
        .unwrap();
    assert_eq!(holding.len(), 1);
    assert_eq!(holding[0].quantity, dec("3"));
}

#[test]
fn money_market_fund_conversions_are_internal() {
    let spectra = import(&[
        "27-08-2020,07:00,27-08-2020,MORGAN STANLEY EUR LIQUIDITY F,LU0000000051,\"Conversie geldmarktfonds: Koop 0,000552 @ 9.925,7172 EUR\",,,,,,",
    ]);

    let all = ledger(&spectra);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].transaction_type, TransactionType::Internal);
}

#[test]
fn a_withdrawal_processed_a_week_later_is_still_one_withdrawal() {
    let spectra = import(&[
        "17-12-2020,17:20,18-12-2020,,,Processed Flatex Withdrawal,,EUR,\"84,22\",EUR,\"84,22\",",
        "17-12-2020,17:20,18-12-2020,,,flatex terugstorting,,EUR,\"-84,22\",EUR,\"0,00\",",
        "10-12-2020,23:20,10-12-2020,,,Processed Flatex Withdrawal,,EUR,\"-84,22\",EUR,\"0,00\",",
    ]);

    let mut types: Vec<_> = types_and_amounts(&spectra);
    types.sort_by_key(|(t, _)| format!("{t:?}"));
    assert_eq!(
        types,
        vec![
            (TransactionType::Internal, Some(money("0.00", "EUR"))),
            (TransactionType::Withdrawal, Some(money("-84.22", "EUR"))),
        ]
    );
}

#[test]
fn an_fx_pair_with_both_legs_labelled_debit_still_pairs() {
    let spectra = import(&[
        "27-05-2021,09:46,26-05-2021,,,Valuta Debitering,,EUR,\"1,28\",EUR,\"1,28\",",
        "27-05-2021,09:46,26-05-2021,,,Valuta Debitering,\"1,2204\",USD,\"-1,57\",USD,\"0,00\",",
    ]);

    let all = ledger(&spectra);
    assert_eq!(all.len(), 1, "{all:#?}");
    assert_eq!(all[0].transaction_type, TransactionType::FxConversion);
}

#[test]
fn accrued_interest_settled_through_fx_stays_part_of_the_trade() {
    let id = "00000000-0000-4000-8000-000000000004";
    let spectra = import(&[
        &format!(
            "02-04-2024,10:00,02-04-2024,{BOND},Valuta Creditering,\"1,0800\",USD,\"1059,90\",USD,\"0,00\",{id}"
        ),
        &format!(
            "02-04-2024,10:00,02-04-2024,{BOND},Valuta Debitering,,EUR,\"-981,39\",EUR,\"0,00\",{id}"
        ),
        &format!(
            "02-04-2024,10:00,02-04-2024,{BOND},Meegekochte Rente,,USD,\"-0,90\",USD,\"-1059,90\",{id}"
        ),
        &format!(
            "02-04-2024,10:00,02-04-2024,{BOND},\"Koop 1.000 @ 105,9 USD\",,USD,\"-1059,00\",USD,\"-1059,00\",{id}"
        ),
    ]);

    let all = ledger(&spectra);
    assert_eq!(all.len(), 1, "{all:#?}");
    assert_eq!(all[0].transaction_type, TransactionType::Buy);
    assert_eq!(all[0].amount, Some(money("-981.39", "EUR")));
}

const LISTED: &str = "ACME ROCKETS CORP,US0000000051";
const PLACEHOLDER: &str = "ACME - IPO SUBSCRIPTION - NON,US0IPOACMERK";

#[test]
fn an_ipo_allocation_with_its_product_change_is_a_buy_of_the_listed_instrument() {
    let spectra = import(&[
        &format!(
            "12-06-2026,19:10,12-06-2026,{LISTED},\"Verkoop 13 @ 175,92 USD\",,USD,\"2286,96\",USD,\"2286,96\",00000000-0000-4000-8000-000000000005"
        ),
        &format!(
            "12-06-2026,13:04,12-06-2026,{LISTED},PRODUCTWIJZIGING : Koop 13 @ 135 USD,,USD,\"0,00\",USD,\"0,00\","
        ),
        &format!(
            "12-06-2026,13:04,12-06-2026,{PLACEHOLDER},\"PRODUCTWIJZIGING : Verkoop 13 @ 116,6607 EUR\",,EUR,\"0,00\",EUR,\"6192,52\","
        ),
        &format!(
            "12-06-2026,12:44,12-06-2026,{PLACEHOLDER},BEURSGANG: Koop 13 @ 0 EUR,,EUR,\"-1520,35\",EUR,\"6192,52\","
        ),
    ]);

    let all = ledger(&spectra);
    assert_eq!(all.len(), 2, "{all:#?}");
    let buy = all
        .iter()
        .find(|t| t.transaction_type == TransactionType::Buy)
        .expect("a Buy");
    assert_eq!(buy.instrument.as_ref().unwrap().isin, "US0000000051");
    assert_eq!(buy.amount, Some(money("-1520.35", "EUR")));
    let bought = trade(buy);
    assert_eq!(bought.quantity, dec("13"));
    assert_eq!(bought.price, money("135", "USD"));
    assert_eq!(bought.gross, money("1755", "USD"));
    assert_eq!(bought.fees, money("3.76", "EUR"));
    assert_eq!(bought.fx_rate, Some(dec("1.157202")));
    assert_eq!(bought.settled, money("-1520.35", "EUR"));
    assert!(
        all.iter()
            .any(|t| t.transaction_type == TransactionType::Sell),
        "{all:#?}"
    );
    let open = spectra
        .list_holdings(&HoldingQuery {
            account: None,
            include_closed: false,
        })
        .unwrap();
    assert!(open.is_empty(), "the IPO Holding is sold: {open:#?}");
}

#[test]
fn an_ipo_allocation_without_its_product_change_stays_unclassified() {
    let spectra = import(&[&format!(
        "12-06-2026,12:44,12-06-2026,{PLACEHOLDER},BEURSGANG: Koop 13 @ 0 EUR,,EUR,\"-1520,35\",EUR,\"6192,52\","
    )]);

    assert_eq!(
        types_and_amounts(&spectra),
        vec![(
            TransactionType::Unclassified,
            Some(money("-1520.35", "EUR"))
        )]
    );
}
