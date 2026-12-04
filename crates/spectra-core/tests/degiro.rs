mod common;

use common::*;
use spectra_core::{Money, TransactionQuery, TransactionType};

fn eur(amount: &str) -> Money {
    Money::new(
        amount.parse().unwrap(),
        spectra_core::Currency::new("EUR").unwrap(),
    )
}

#[test]
fn an_ideal_deposit_becomes_a_deposit_transaction() {
    let (spectra, account) = workspace();

    spectra
        .commit_import(
            account.id,
            &nl_export(&[
                "09-01-2024,01:05,08-01-2024,,,iDEAL Deposit,,EUR,\"1000,00\",EUR,\"1000,00\",",
            ]),
        )
        .unwrap();

    let transactions = spectra
        .list_transactions(&TransactionQuery::default())
        .unwrap();
    assert_eq!(transactions.len(), 1);
    let deposit = &transactions[0];
    assert_eq!(deposit.transaction_type, TransactionType::Deposit);
    assert_eq!(deposit.account_id, account.id);
    assert_eq!(deposit.date.to_string(), "2024-01-08", "value date is used");
    assert_eq!(deposit.amount, Some(eur("1000.00")));
    assert_eq!(deposit.instrument, None);
}

fn types_of(spectra: &spectra_core::Spectra) -> Vec<(String, TransactionType, Option<Money>)> {
    spectra
        .list_transactions(&TransactionQuery::default())
        .unwrap()
        .into_iter()
        .map(|t| (t.date.to_string(), t.transaction_type, t.amount))
        .collect()
}

#[test]
fn interest_and_standalone_fees_are_classified() {
    let (spectra, account) = workspace();

    spectra
        .commit_import(
            account.id,
            &nl_export(&[
                "02-05-2024,13:05,30-04-2024,,,DEGIRO Aansluitingskosten 2024 (New York Stock Exchange - NSY),,EUR,\"-2,50\",EUR,\"839,70\",",
                "05-04-2024,03:20,31-03-2024,,,Flatex Interest Income,,EUR,\"0,12\",EUR,\"842,20\",",
            ]),
        )
        .unwrap();

    assert_eq!(
        types_of(&spectra),
        vec![
            (
                "2024-04-30".into(),
                TransactionType::Fee,
                Some(eur("-2.50"))
            ),
            (
                "2024-03-31".into(),
                TransactionType::Interest,
                Some(eur("0.12"))
            ),
        ]
    );
}

#[test]
fn a_withdrawal_sequence_is_one_withdrawal_and_an_internal_pair() {
    let (spectra, account) = workspace();

    spectra
        .commit_import(
            account.id,
            &nl_export(&[
                "19-06-2024,21:40,20-06-2024,,,Processed Flatex Withdrawal,,EUR,\"200,00\",EUR,\"639,70\",",
                "19-06-2024,21:40,20-06-2024,,,flatex terugstorting,,EUR,\"-200,00\",EUR,\"439,70\",",
                "19-06-2024,11:02,19-06-2024,,,Processed Flatex Withdrawal,,EUR,\"-200,00\",EUR,\"639,70\",",
            ]),
        )
        .unwrap();

    let transactions = spectra.list_transactions(&every_type()).unwrap();
    let withdrawals: Vec<_> = transactions
        .iter()
        .filter(|t| t.transaction_type == TransactionType::Withdrawal)
        .collect();
    assert_eq!(withdrawals.len(), 1);
    assert_eq!(withdrawals[0].amount, Some(eur("-200.00")));
    let internal: Vec<_> = transactions
        .iter()
        .filter(|t| t.transaction_type == TransactionType::Internal)
        .collect();
    assert_eq!(internal.len(), 1);
    assert_eq!(internal[0].raw_row_ids.len(), 2);
    assert_eq!(transactions.len(), 2);
}

#[test]
fn an_unpaired_processed_withdrawal_is_classified_by_its_sign() {
    let (spectra, account) = workspace();

    spectra
        .commit_import(
            account.id,
            &nl_export(&[
                "20-06-2024,10:00,20-06-2024,,,Processed Flatex Withdrawal,,EUR,\"50,00\",EUR,\"0,00\",",
                "19-06-2024,11:02,19-06-2024,,,Processed Flatex Withdrawal,,EUR,\"-200,00\",EUR,\"639,70\",",
            ]),
        )
        .unwrap();

    assert_eq!(
        types_of(&spectra),
        vec![
            (
                "2024-06-20".into(),
                TransactionType::Unclassified,
                Some(eur("50.00"))
            ),
            (
                "2024-06-19".into(),
                TransactionType::Withdrawal,
                Some(eur("-200.00"))
            ),
        ]
    );
}

#[test]
fn ideal_reservations_pair_up_as_internal_around_the_deposit() {
    let (spectra, account) = workspace();

    spectra
        .commit_import(
            account.id,
            &nl_export(&[
                "09-01-2024,01:05,08-01-2024,,,iDEAL Deposit,,EUR,\"1000,00\",EUR,\"1000,00\",",
                "09-01-2024,01:05,08-01-2024,,,Reservation iDEAL,,EUR,\"-1000,00\",EUR,\"0,00\",",
                "08-01-2024,10:12,08-01-2024,,,Reservation iDEAL,,EUR,\"1000,00\",EUR,\"1000,00\",",
            ]),
        )
        .unwrap();

    let transactions = spectra.list_transactions(&every_type()).unwrap();
    assert_eq!(transactions.len(), 2);
    let internal = transactions
        .iter()
        .find(|t| t.transaction_type == TransactionType::Internal)
        .unwrap();
    assert_eq!(internal.raw_row_ids.len(), 2);
    assert_eq!(internal.amount, Some(eur("0.00")));
}

#[test]
fn flatex_transfers_and_cash_sweeps_are_internal() {
    let (spectra, account) = workspace();

    spectra
        .commit_import(
            account.id,
            &nl_export(&[
                "01-07-2024,17:52,01-07-2024,,,\"Overboeking naar uw geldrekening bij flatexDEGIRO Bank: 4,37 EUR\",,,,EUR,\"1240,13\",",
                "01-07-2024,17:52,01-07-2024,,,Degiro Cash Sweep Transfer,,EUR,\"-4,37\",EUR,\"1240,13\",",
                "09-01-2024,03:10,09-01-2024,,,\"Overboeking van uw geldrekening bij flatexDEGIRO Bank 1.234,56 EUR\",,,,EUR,\"2000,00\",",
            ]),
        )
        .unwrap();

    let transactions = spectra.list_transactions(&every_type()).unwrap();
    assert!(
        transactions
            .iter()
            .all(|t| t.transaction_type == TransactionType::Internal)
    );
    assert_eq!(
        transactions[0].raw_row_ids.len(),
        2,
        "sweep pairs with its transfer"
    );
    assert_eq!(transactions[0].amount, Some(eur("-4.37")));
    assert_eq!(
        transactions[1].amount,
        Some(eur("1234.56")),
        "an unpaired transfer takes its amount from the description"
    );
    assert_eq!(transactions[0].instrument, None);
}

#[test]
fn rows_no_rule_matches_are_unclassified_not_dropped() {
    let (spectra, account) = workspace();

    let report = spectra
        .commit_import(
            account.id,
            &nl_export(&[
                "03-03-2024,10:00,03-03-2024,ACME HOLDING NV,NL0000000016,FUSIE: something new,,EUR,\"12,00\",EUR,\"12,00\",",
            ]),
        )
        .unwrap();

    let transactions = spectra
        .list_transactions(&TransactionQuery::default())
        .unwrap();
    assert_eq!(transactions.len(), 1);
    assert_eq!(
        transactions[0].transaction_type,
        TransactionType::Unclassified
    );
    assert_eq!(transactions[0].description, "FUSIE: something new");
    assert_eq!(
        transactions[0].instrument.as_ref().map(|i| i.isin.as_str()),
        Some("NL0000000016")
    );
    assert_eq!(report.unclassified.len(), 1);
    assert_eq!(report.unclassified[0].description, "FUSIE: something new");
}

#[test]
fn the_sample_export_accounts_for_every_row() {
    let (spectra, account) = workspace();

    let report = spectra
        .commit_import(account.id, &file("Account.csv", NL_EXPORT))
        .unwrap();

    assert_eq!(report.broker, "DEGIRO");
    assert_eq!(report.export_kind, "Account");
    assert_eq!(report.total_rows, 39);
    assert_eq!(report.new_rows, 39);
    assert_eq!(report.duplicate_rows, 0);
    assert_eq!(report.first_date.unwrap().to_string(), "2024-01-08");
    assert_eq!(report.last_date.unwrap().to_string(), "2024-07-01");
    let counts: Vec<_> = report
        .rows_by_type
        .iter()
        .map(|c| (c.transaction_type, c.rows))
        .collect();
    assert_eq!(
        counts,
        vec![
            (TransactionType::Buy, 12),
            (TransactionType::Sell, 7),
            (TransactionType::Dividend, 6),
            (TransactionType::Fee, 1),
            (TransactionType::Deposit, 1),
            (TransactionType::Withdrawal, 1),
            (TransactionType::Interest, 1),
            (TransactionType::Internal, 10),
        ]
    );
    let transactions = spectra.list_transactions(&every_type()).unwrap();
    let rows: usize = transactions.iter().map(|t| t.raw_row_ids.len()).sum();
    assert_eq!(rows, 39, "every Raw Row is in exactly one Transaction");
}

#[test]
fn a_dutch_ideal_storting_becomes_a_deposit_transaction() {
    let (spectra, account) = workspace();

    spectra
        .commit_import(
            account.id,
            &nl_export(&[
                "19-10-2021,21:53,19-10-2021,,,iDEAL storting,,EUR,\"0,01\",EUR,\"0,01\",",
            ]),
        )
        .unwrap();

    assert_eq!(
        types_of(&spectra),
        vec![(
            "2021-10-19".into(),
            TransactionType::Deposit,
            Some(eur("0.01"))
        )]
    );
}

#[test]
fn english_headers_map_to_the_same_columns() {
    let (spectra, account) = workspace();

    let report = spectra
        .commit_import(
            account.id,
            &export(
                EN_HEADER,
                &["09-01-2024,01:05,08-01-2024,,,iDEAL Deposit,,EUR,\"1000,00\",EUR,\"1000,00\","],
            ),
        )
        .unwrap();

    assert!(report.warnings.is_empty());
    assert_eq!(
        types_of(&spectra),
        vec![(
            "2024-01-08".into(),
            TransactionType::Deposit,
            Some(eur("1000.00"))
        )]
    );
}

#[test]
fn headers_in_an_unknown_language_fall_back_to_column_position_with_a_warning() {
    let (spectra, account) = workspace();

    let report = spectra
        .commit_import(
            account.id,
            &export(
                "Fecha,Hora,Fecha valor,Producto,ISIN,Descripción,Tipo,Variación,,Saldo,,ID Orden",
                &["09-01-2024,01:05,08-01-2024,,,iDEAL Deposit,,EUR,\"1000,00\",EUR,\"1000,00\","],
            ),
        )
        .unwrap();

    assert_eq!(report.warnings.len(), 1);
    assert_eq!(
        types_of(&spectra),
        vec![(
            "2024-01-08".into(),
            TransactionType::Deposit,
            Some(eur("1000.00"))
        )]
    );
}

#[test]
fn a_byte_order_mark_is_ignored() {
    let (spectra, account) = workspace();
    let mut bytes = "\u{feff}".as_bytes().to_vec();
    bytes.extend_from_slice(NL_EXPORT);

    let report = spectra
        .preview_import(account.id, &file("Account.csv", &bytes))
        .unwrap();

    assert!(report.warnings.is_empty());
    assert_eq!(report.total_rows, 39);
}

fn rejection(
    spectra: &spectra_core::Spectra,
    account: spectra_core::AccountId,
    csv: &str,
) -> String {
    match spectra.preview_import(account, &file("export.csv", csv.as_bytes())) {
        Err(spectra_core::Error::Invalid(message)) => message,
        other => panic!("expected the file to be rejected, got {other:?}"),
    }
}

#[test]
fn the_degiro_transactions_export_is_rejected_naming_the_account_statement() {
    let (spectra, account) = workspace();

    for header in [
        "Datum,Tijd,Product,ISIN,Beurs,Uitvoeringsplaats,Aantal,Koers,,Waarde lokaal,,Waarde,,Wisselkoers,Transactiekosten en/of kosten van derden,,Totaal,,Order ID",
        "Date,Time,Product,ISIN,Reference exchange,Venue,Quantity,Price,,Local value,,Value,,Exchange rate,Transaction and/or third,,Total,,Order ID",
    ] {
        let message = rejection(&spectra, account.id, &format!("{header}\n"));
        assert!(message.contains("Transactions export"), "{message}");
        assert!(message.contains("Account statement"), "{message}");
    }
}

#[test]
fn the_degiro_portfolio_export_is_rejected_naming_the_account_statement() {
    let (spectra, account) = workspace();

    for header in [
        "Product,Symbool/ISIN,Aantal,Slotkoers,Lokale waarde,,Waarde in EUR",
        "Product,Symbol/ISIN,Quantity,Closing,Local value,,Value in EUR",
    ] {
        let message = rejection(&spectra, account.id, &format!("{header}\n"));
        assert!(message.contains("Portfolio export"), "{message}");
        assert!(message.contains("Account statement"), "{message}");
    }
}

#[test]
fn a_file_from_no_known_broker_is_rejected() {
    let (spectra, account) = workspace();

    let message = rejection(&spectra, account.id, "name,amount\nfoo,1\n");

    assert!(
        message.contains("not a supported broker export"),
        "{message}"
    );
}

#[test]
fn numbers_use_the_decimal_comma_regardless_of_header_language() {
    let (spectra, account) = workspace();

    spectra
        .commit_import(
            account.id,
            &export(
                EN_HEADER,
                &[
                    "09-01-2024,01:05,08-01-2024,,,iDEAL Deposit,,EUR,\"12345,6\",EUR,\"12345,60\",",
                    "05-04-2024,03:20,31-03-2024,,,Flatex Interest Income,,EUR,\"-0,07\",EUR,\"842,20\",",
                ],
            ),
        )
        .unwrap();

    assert_eq!(
        types_of(&spectra),
        vec![
            (
                "2024-03-31".into(),
                TransactionType::Interest,
                Some(eur("-0.07"))
            ),
            (
                "2024-01-08".into(),
                TransactionType::Deposit,
                Some(eur("12345.6"))
            ),
        ]
    );
}

#[test]
fn the_ledger_leaves_out_internal_transactions_unless_asked_for() {
    let (spectra, account) = workspace();
    spectra
        .commit_import(
            account.id,
            &nl_export(&[
                "19-06-2024,21:40,20-06-2024,,,Processed Flatex Withdrawal,,EUR,\"200,00\",EUR,\"639,70\",",
                "19-06-2024,21:40,20-06-2024,,,flatex terugstorting,,EUR,\"-200,00\",EUR,\"439,70\",",
                "19-06-2024,11:02,19-06-2024,,,Processed Flatex Withdrawal,,EUR,\"-200,00\",EUR,\"639,70\",",
            ]),
        )
        .unwrap();

    let ledger = spectra
        .list_transactions(&TransactionQuery::default())
        .unwrap();
    assert_eq!(
        ledger
            .iter()
            .map(|t| t.transaction_type)
            .collect::<Vec<_>>(),
        vec![TransactionType::Withdrawal]
    );

    let internal = spectra
        .list_transactions(&TransactionQuery {
            types: vec![TransactionType::Internal],
            ..TransactionQuery::default()
        })
        .unwrap();
    assert_eq!(internal.len(), 1);
    assert_eq!(internal[0].raw_row_ids.len(), 2);
}
