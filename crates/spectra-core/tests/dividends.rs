mod common;

use common::*;
use spectra_core::{
    Currency, Money, Spectra, Transaction, TransactionDetails, TransactionQuery, TransactionType,
};

fn money(amount: &str, currency: &str) -> Money {
    Money::new(amount.parse().unwrap(), Currency::new(currency).unwrap())
}

fn transactions(spectra: &Spectra) -> Vec<Transaction> {
    spectra
        .list_transactions(&TransactionQuery::default())
        .unwrap()
}

fn of_type(spectra: &Spectra, transaction_type: TransactionType) -> Vec<Transaction> {
    transactions(spectra)
        .into_iter()
        .filter(|t| t.transaction_type == transaction_type)
        .collect()
}

fn dividend_details(transaction: &Transaction) -> &spectra_core::Dividend {
    match &transaction.details {
        TransactionDetails::Dividend(dividend) => dividend,
        other => panic!("expected Dividend details, got {other:?}"),
    }
}

#[test]
fn a_eur_dividend_and_its_tax_derive_one_dividend() {
    let (spectra, account) = workspace();

    spectra
        .commit_import(
            account.id,
            &nl_export(&[
                "27-03-2024,07:12,26-03-2024,ACME HOLDING NV,NL0000000016,Dividend,,EUR,\"3,00\",EUR,\"843,20\",",
                "27-03-2024,07:12,26-03-2024,ACME HOLDING NV,NL0000000016,Dividendbelasting,,EUR,\"-0,45\",EUR,\"840,20\",",
            ]),
        )
        .unwrap();

    let all = transactions(&spectra);
    assert_eq!(all.len(), 1);
    let dividend = &all[0];
    assert_eq!(dividend.transaction_type, TransactionType::Dividend);
    assert_eq!(dividend.date.to_string(), "2024-03-26");
    assert_eq!(dividend.instrument.as_ref().unwrap().isin, "NL0000000016");
    assert_eq!(dividend.amount, Some(money("2.55", "EUR")));
    assert_eq!(dividend.raw_row_ids.len(), 2);
    let details = dividend_details(dividend);
    assert_eq!(details.gross, money("3.00", "EUR"));
    assert_eq!(details.withholding_tax, money("0.45", "EUR"));
    assert_eq!(details.net, money("2.55", "EUR"));
    assert_eq!(details.settled, None);
}

/// Two USD dividends (one with USD Withholding Tax) settled into EUR by one
/// later automatic FX pair, newest first like DEGIRO writes them.
const USD_DIVIDENDS_SETTLED_LATER: &[&str] = &[
    "20-03-2024,06:15,19-03-2024,,,Valuta Creditering,,EUR,\"9,63\",EUR,\"851,63\",",
    "20-03-2024,06:15,19-03-2024,,,Valuta Debitering,\"1,0900\",USD,\"-10,50\",USD,\"0,00\",",
    "18-03-2024,08:02,17-03-2024,INITECH INC,US0000000069,Dividend,,USD,\"2,00\",USD,\"10,50\",",
    "15-03-2024,07:30,14-03-2024,GLOBEX CORP,US0000000028,Dividendbelasting,,USD,\"-1,50\",USD,\"8,50\",",
    "15-03-2024,07:30,14-03-2024,GLOBEX CORP,US0000000028,Dividend,,USD,\"10,00\",USD,\"10,00\",",
];

#[test]
fn a_later_automatic_fx_pair_settles_the_foreign_dividends_it_covers() {
    let (spectra, account) = workspace();

    spectra
        .commit_import(account.id, &nl_export(USD_DIVIDENDS_SETTLED_LATER))
        .unwrap();

    let all = transactions(&spectra);
    assert_eq!(all.len(), 2, "the FX pair is part of the Dividends");
    let initech = &all[0];
    let globex = &all[1];
    assert!(
        all.iter()
            .all(|t| t.transaction_type == TransactionType::Dividend)
    );

    let details = dividend_details(globex);
    assert_eq!(globex.date.to_string(), "2024-03-14");
    assert_eq!(details.gross, money("10.00", "USD"));
    assert_eq!(details.withholding_tax, money("1.50", "USD"));
    assert_eq!(details.net, money("8.50", "USD"));
    assert_eq!(
        details.settled,
        Some(money("7.80", "EUR")),
        "9.63 EUR × 8.50 / 10.50, rounded to cents"
    );
    assert_eq!(globex.amount, Some(money("7.80", "EUR")));

    let details = dividend_details(initech);
    assert_eq!(details.net, money("2.00", "USD"));
    assert_eq!(
        details.settled,
        Some(money("1.83", "EUR")),
        "the newest Dividend takes the remainder"
    );
    assert_eq!(initech.amount, Some(money("1.83", "EUR")));

    let rows: usize = all.iter().map(|t| t.raw_row_ids.len()).sum();
    assert_eq!(rows, 5);
}

#[test]
fn an_fx_pair_matching_no_dividends_is_an_fx_conversion() {
    let (spectra, account) = workspace();

    spectra
        .commit_import(
            account.id,
            &nl_export(&[
                "02-04-2024,10:00,01-04-2024,,,Valuta Creditering,,EUR,\"2,94\",EUR,\"854,57\",",
                "02-04-2024,10:00,01-04-2024,,,Valuta Debitering,\"1,0800\",USD,\"-3,17\",USD,\"0,00\",",
                "18-03-2024,08:02,17-03-2024,INITECH INC,US0000000069,Dividend,,USD,\"2,00\",USD,\"3,17\",",
            ]),
        )
        .unwrap();

    let conversions = of_type(&spectra, TransactionType::FxConversion);
    assert_eq!(conversions.len(), 1);
    assert_eq!(conversions[0].raw_row_ids.len(), 2);
    assert_eq!(conversions[0].date.to_string(), "2024-04-01");
    let dividends = of_type(&spectra, TransactionType::Dividend);
    assert_eq!(dividends.len(), 1);
    assert_eq!(dividend_details(&dividends[0]).settled, None);
    assert_eq!(dividends[0].amount, Some(money("2.00", "USD")));
}

#[test]
fn dividend_tax_without_its_dividend_stays_dividend_tax() {
    let (spectra, account) = workspace();

    spectra
        .commit_import(
            account.id,
            &nl_export(&[
                "12-04-2024,09:00,11-04-2024,ACME HOLDING NV,NL0000000016,Dividendbelasting,,EUR,\"-0,30\",EUR,\"840,00\",",
                "27-03-2024,07:12,26-03-2024,ACME HOLDING NV,NL0000000016,Dividend,,EUR,\"3,00\",EUR,\"843,20\",",
            ]),
        )
        .unwrap();

    let taxes = of_type(&spectra, TransactionType::DividendTax);
    assert_eq!(taxes.len(), 1);
    assert_eq!(taxes[0].amount, Some(money("-0.30", "EUR")));
    let dividends = of_type(&spectra, TransactionType::Dividend);
    assert_eq!(dividends.len(), 1);
    assert_eq!(
        dividend_details(&dividends[0]).withholding_tax,
        money("0", "EUR")
    );
}

#[test]
fn a_dividend_booked_after_an_fx_pair_is_not_settled_by_it() {
    let (spectra, account) = workspace();

    spectra
        .commit_import(
            account.id,
            &nl_export(&[
                "21-03-2024,08:02,20-03-2024,INITECH INC,US0000000069,Dividend,,USD,\"2,00\",USD,\"2,00\",",
                "20-03-2024,06:15,19-03-2024,,,Valuta Creditering,,EUR,\"1,83\",EUR,\"851,63\",",
                "20-03-2024,06:15,19-03-2024,,,Valuta Debitering,\"1,0900\",USD,\"-2,00\",USD,\"0,00\",",
            ]),
        )
        .unwrap();

    assert_eq!(of_type(&spectra, TransactionType::FxConversion).len(), 1);
    let dividends = of_type(&spectra, TransactionType::Dividend);
    assert_eq!(dividend_details(&dividends[0]).settled, None);
}

#[test]
fn fx_pairs_with_an_order_id_are_left_to_trades() {
    let (spectra, account) = workspace();

    spectra
        .commit_import(
            account.id,
            &nl_export(&[
                "10-01-2024,15:40,10-01-2024,GLOBEX CORP,US0000000028,Valuta Creditering,\"1,0950\",USD,\"600,00\",USD,\"0,00\",00000000-0000-4000-8000-000000000002",
                "10-01-2024,15:40,10-01-2024,GLOBEX CORP,US0000000028,Valuta Debitering,,EUR,\"-547,95\",EUR,\"993,05\",00000000-0000-4000-8000-000000000002",
            ]),
        )
        .unwrap();

    assert!(of_type(&spectra, TransactionType::FxConversion).is_empty());
}

#[test]
fn an_fx_conversion_records_what_was_sold_and_bought() {
    let (spectra, account) = workspace();

    spectra
        .commit_import(
            account.id,
            &nl_export(&[
                "02-04-2024,10:00,01-04-2024,,,Valuta Creditering,,EUR,\"2,94\",EUR,\"854,57\",",
                "02-04-2024,10:00,01-04-2024,,,Valuta Debitering,\"1,0800\",USD,\"-3,17\",USD,\"0,00\",",
            ]),
        )
        .unwrap();

    let conversion = &of_type(&spectra, TransactionType::FxConversion)[0];
    match &conversion.details {
        TransactionDetails::FxConversion(fx) => {
            assert_eq!(fx.sold, money("3.17", "USD"));
            assert_eq!(fx.bought, money("2.94", "EUR"));
            assert_eq!(fx.rate, Some("1.08".parse().unwrap()));
        }
        other => panic!("expected FX Conversion details, got {other:?}"),
    }
    assert_eq!(
        conversion.amount, None,
        "two currencies, no single net amount"
    );
}
