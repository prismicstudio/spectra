//! Trades: all rows sharing a DEGIRO Order Id become one Buy or Sell.

mod common;

use common::*;
use spectra_core::{
    Currency, Decimal, Money, Trade, TradeSide, Transaction, TransactionDetails, TransactionQuery,
    TransactionType,
};

fn money(amount: &str, currency: &str) -> Money {
    Money::new(amount.parse().unwrap(), Currency::new(currency).unwrap())
}

fn dec(text: &str) -> Decimal {
    text.parse().unwrap()
}

fn transactions(spectra: &spectra_core::Spectra) -> Vec<Transaction> {
    spectra
        .list_transactions(&TransactionQuery::default())
        .unwrap()
}

fn trade(transaction: &Transaction) -> &Trade {
    match &transaction.details {
        TransactionDetails::Trade(trade) => trade,
        other => panic!("expected Trade details, got {other:?}"),
    }
}

#[test]
fn an_eur_buy_with_its_fee_is_one_buy_transaction() {
    let (spectra, account) = workspace();
    spectra
        .commit_import(
            account.id,
            &nl_export(&[
                "10-01-2024,09:15,10-01-2024,ACME HOLDING NV,NL0000000016,DEGIRO Transactiekosten en/of kosten van derden,,EUR,\"-2,00\",EUR,\"1543,00\",00000000-0000-4000-8000-000000000001",
                "10-01-2024,09:15,10-01-2024,ACME HOLDING NV,NL0000000016,\"Koop 10 @ 45,5 EUR\",,EUR,\"-455,00\",EUR,\"1545,00\",00000000-0000-4000-8000-000000000001",
            ]),
        )
        .unwrap();

    let all = transactions(&spectra);
    assert_eq!(all.len(), 1);
    let buy = &all[0];
    assert_eq!(buy.transaction_type, TransactionType::Buy);
    assert_eq!(buy.date.to_string(), "2024-01-10");
    assert_eq!(buy.instrument.as_ref().unwrap().isin, "NL0000000016");
    assert_eq!(buy.amount, Some(money("-457.00", "EUR")));
    assert_eq!(buy.raw_row_ids.len(), 2);
    let trade = trade(buy);
    assert_eq!(trade.side, TradeSide::Buy);
    assert_eq!(trade.quantity, dec("10"));
    assert_eq!(trade.price, money("45.5", "EUR"));
    assert_eq!(trade.gross, money("455.00", "EUR"));
    assert_eq!(trade.fees, money("2.00", "EUR"));
    assert_eq!(trade.fx_rate, None);
    assert_eq!(trade.settled, money("-457.00", "EUR"));
    assert_eq!(trade.executed_at.to_string(), "2024-01-10 09:15:00");
}

#[test]
fn a_usd_buy_with_fee_and_fx_pair_is_one_buy_settled_in_eur() {
    let (spectra, account) = workspace();
    spectra
        .commit_import(
            account.id,
            &nl_export(&[
                "10-01-2024,15:40,10-01-2024,GLOBEX CORP,US0000000028,Valuta Creditering,\"1,0950\",USD,\"600,00\",USD,\"0,00\",00000000-0000-4000-8000-000000000002",
                "10-01-2024,15:40,10-01-2024,GLOBEX CORP,US0000000028,Valuta Debitering,,EUR,\"-547,95\",EUR,\"993,05\",00000000-0000-4000-8000-000000000002",
                "10-01-2024,15:40,10-01-2024,GLOBEX CORP,US0000000028,DEGIRO Transactiekosten en/of kosten van derden,,EUR,\"-2,00\",EUR,\"1541,00\",00000000-0000-4000-8000-000000000002",
                "10-01-2024,15:40,10-01-2024,GLOBEX CORP,US0000000028,Koop 5 @ 120 USD,,USD,\"-600,00\",USD,\"-600,00\",00000000-0000-4000-8000-000000000002",
            ]),
        )
        .unwrap();

    let all = transactions(&spectra);
    assert_eq!(all.len(), 1);
    let buy = &all[0];
    assert_eq!(buy.transaction_type, TransactionType::Buy);
    assert_eq!(buy.raw_row_ids.len(), 4);
    assert_eq!(buy.amount, Some(money("-549.95", "EUR")));
    let trade = trade(buy);
    assert_eq!(trade.side, TradeSide::Buy);
    assert_eq!(trade.quantity, dec("5"));
    assert_eq!(trade.price, money("120", "USD"));
    assert_eq!(trade.gross, money("600.00", "USD"));
    assert_eq!(trade.fees, money("2.00", "EUR"));
    assert_eq!(trade.fx_rate, Some(dec("1.0950")));
    assert_eq!(trade.settled, money("-549.95", "EUR"));
}

#[test]
fn a_usd_sell_settles_the_eur_credit_net_of_fees() {
    let (spectra, account) = workspace();
    spectra
        .commit_import(
            account.id,
            &nl_export(&[
                "01-07-2024,16:05,01-07-2024,GLOBEX CORP,US0000000028,Valuta Debitering,\"1,0712\",USD,\"-650,00\",USD,\"0,00\",00000000-0000-4000-8000-000000000006",
                "01-07-2024,16:05,01-07-2024,GLOBEX CORP,US0000000028,Valuta Creditering,,EUR,\"606,80\",EUR,\"1244,50\",00000000-0000-4000-8000-000000000006",
                "01-07-2024,16:05,01-07-2024,GLOBEX CORP,US0000000028,DEGIRO Transactiekosten en/of kosten van derden,,EUR,\"-2,00\",EUR,\"637,70\",00000000-0000-4000-8000-000000000006",
                "01-07-2024,16:05,01-07-2024,GLOBEX CORP,US0000000028,Verkoop 5 @ 130 USD,,USD,\"650,00\",USD,\"650,00\",00000000-0000-4000-8000-000000000006",
            ]),
        )
        .unwrap();

    let all = transactions(&spectra);
    assert_eq!(all.len(), 1);
    let sell = &all[0];
    assert_eq!(sell.transaction_type, TransactionType::Sell);
    let trade = trade(sell);
    assert_eq!(trade.side, TradeSide::Sell);
    assert_eq!(trade.quantity, dec("5"));
    assert_eq!(trade.gross, money("650.00", "USD"));
    assert_eq!(trade.fx_rate, Some(dec("1.0712")));
    assert_eq!(trade.settled, money("604.80", "EUR"));
    assert_eq!(sell.amount, Some(money("604.80", "EUR")));
}

#[test]
fn partial_fills_of_one_order_are_one_trade() {
    let (spectra, account) = workspace();
    spectra
        .commit_import(
            account.id,
            &nl_export(&[
                "01-02-2024,09:00,01-02-2024,ACME HOLDING NV,NL0000000016,DEGIRO Transactiekosten en/of kosten van derden,,EUR,\"-2,00\",EUR,\"840,65\",00000000-0000-4000-8000-000000000005",
                "01-02-2024,09:00,01-02-2024,ACME HOLDING NV,NL0000000016,Verkoop 2 @ 50 EUR,,EUR,\"100,00\",EUR,\"842,65\",00000000-0000-4000-8000-000000000005",
                "01-02-2024,09:00,01-02-2024,ACME HOLDING NV,NL0000000016,\"Verkoop 4 @ 50,3 EUR\",,EUR,\"201,20\",EUR,\"742,65\",00000000-0000-4000-8000-000000000005",
            ]),
        )
        .unwrap();

    let all = transactions(&spectra);
    assert_eq!(all.len(), 1);
    let trade = trade(&all[0]);
    assert_eq!(all[0].transaction_type, TransactionType::Sell);
    assert_eq!(trade.quantity, dec("6"));
    assert_eq!(trade.gross, money("301.20", "EUR"));
    assert_eq!(trade.price, money("50.2", "EUR"), "volume-weighted price");
    assert_eq!(trade.settled, money("299.20", "EUR"));
}

#[test]
fn the_sample_export_has_no_unclassified_trade_rows() {
    let (spectra, account) = workspace();
    spectra
        .commit_import(account.id, &file("Account.csv", NL_EXPORT))
        .unwrap();

    let all = transactions(&spectra);
    let trades: Vec<_> = all
        .iter()
        .filter(|t| {
            matches!(
                t.transaction_type,
                TransactionType::Buy | TransactionType::Sell
            )
        })
        .collect();
    assert_eq!(trades.len(), 6);
    assert!(
        all.iter()
            .filter(|t| t.transaction_type == TransactionType::Unclassified)
            .all(|t| !matches!(t.details, TransactionDetails::Trade(_)))
    );
}

#[test]
fn transactions_filter_by_date_type_instrument_and_account() {
    let (spectra, account) = workspace();
    let other = spectra.create_account("Other").unwrap();
    spectra
        .commit_import(account.id, &file("Account.csv", NL_EXPORT))
        .unwrap();
    spectra
        .commit_import(other.id, &file("Account.csv", NL_EXPORT))
        .unwrap();

    let query = TransactionQuery {
        account: Some(account.id),
        from: Some("2024-01-10".parse().unwrap()),
        to: Some("2024-02-01".parse().unwrap()),
        types: vec![TransactionType::Buy, TransactionType::Sell],
        isin: Some("NL0000000016".into()),
    };
    let found: Vec<_> = spectra
        .list_transactions(&query)
        .unwrap()
        .into_iter()
        .map(|t| (t.account_id, t.date.to_string(), t.transaction_type))
        .collect();
    assert_eq!(
        found,
        vec![
            (account.id, "2024-02-01".into(), TransactionType::Sell),
            (account.id, "2024-01-10".into(), TransactionType::Buy),
        ]
    );
}

#[test]
fn a_quantity_with_a_thousands_separator_is_a_trade() {
    let (spectra, account) = workspace();
    spectra
        .commit_import(
            account.id,
            &nl_export(&[
                "10-02-2021,09:15,10-02-2021,ACME HOLDING NV,NL0000000016,\"Verkoop 1.187 @ 0,6 EUR\",,EUR,\"712,20\",EUR,\"0,00\",00000000-0000-4000-8000-000000000002",
                "04-02-2021,09:15,04-02-2021,ACME HOLDING NV,NL0000000016,DEGIRO Transactiekosten en/of kosten van derden,,EUR,\"-2,00\",EUR,\"-712,20\",00000000-0000-4000-8000-000000000001",
                "04-02-2021,09:15,04-02-2021,ACME HOLDING NV,NL0000000016,\"Koop 1.187 @ 0,6 EUR\",,EUR,\"-712,20\",EUR,\"-710,20\",00000000-0000-4000-8000-000000000001",
            ]),
        )
        .unwrap();

    let all = transactions(&spectra);
    let types: Vec<_> = all.iter().map(|t| t.transaction_type).collect();
    assert_eq!(types, vec![TransactionType::Sell, TransactionType::Buy]);
    for t in &all {
        assert_eq!(trade(t).quantity, dec("1187"));
    }
}
