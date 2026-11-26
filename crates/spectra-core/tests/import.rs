mod common;

use common::*;
use spectra_core::{AccountId, Error, Spectra, Transaction, TransactionQuery, TransactionType};

fn all_transactions(spectra: &Spectra) -> Vec<Transaction> {
    spectra
        .list_transactions(&TransactionQuery::default())
        .unwrap()
}

/// What identifies a Transaction across re-derivations (ids are not stable).
fn ledger(spectra: &Spectra) -> Vec<String> {
    all_transactions(spectra)
        .into_iter()
        .map(|t| {
            format!(
                "{} {} {:?} {:?} {} {:?}",
                t.date, t.transaction_type, t.amount, t.instrument, t.description, t.raw_row_ids
            )
        })
        .collect()
}

#[test]
fn preview_reports_the_import_without_writing_anything() {
    let (spectra, account) = workspace();

    let preview = spectra
        .preview_import(account.id, &file("Account.csv", NL_EXPORT))
        .unwrap();

    assert_eq!(preview.total_rows, 39);
    assert_eq!(preview.new_rows, 39);
    assert_eq!(preview.import_id, None);
    assert!(all_transactions(&spectra).is_empty());
    assert!(spectra.list_imports().unwrap().is_empty());

    let committed = spectra
        .commit_import(account.id, &file("Account.csv", NL_EXPORT))
        .unwrap();
    assert!(committed.import_id.is_some());
    assert_eq!(
        (committed.rows_by_type, committed.unclassified),
        (preview.rows_by_type, preview.unclassified),
        "preview and commit agree"
    );
}

#[test]
fn committed_imports_are_listed_with_their_file_and_account() {
    let (spectra, account) = workspace();

    let report = spectra
        .commit_import(account.id, &file("Account-NL.csv", NL_EXPORT))
        .unwrap();

    let imports = spectra.list_imports().unwrap();
    assert_eq!(imports.len(), 1);
    assert_eq!(Some(imports[0].id), report.import_id);
    assert_eq!(imports[0].account_id, account.id);
    assert_eq!(imports[0].file_name, "Account-NL.csv");
    assert_eq!(imports[0].broker, "DEGIRO");
    assert_eq!(imports[0].new_rows, 39);
}

#[test]
fn raw_rows_are_stored_verbatim_with_their_import() {
    let (spectra, account) = workspace();
    let report = spectra
        .commit_import(
            account.id,
            &nl_export(&[
                "15-01-2024,11:02,15-01-2024,\"SAMPLE WORLD UCITS ETF, DIST\",IE0000000038,\"Koop 3 @ 100,123 EUR\",,EUR,\"-300,37\",EUR,\"543,65\",00000000-0000-4000-8000-000000000004",
            ]),
        )
        .unwrap();
    let transaction = &all_transactions(&spectra)[0];

    let rows = spectra.raw_rows(&transaction.raw_row_ids).unwrap();

    assert_eq!(rows.len(), 1);
    assert_eq!(Some(rows[0].import_id), report.import_id);
    assert_eq!(rows[0].account_id, account.id);
    assert_eq!(rows[0].file_name, "Account.csv");
    assert_eq!(rows[0].row_number, 1);
    assert_eq!(
        rows[0].cells,
        vec![
            "15-01-2024",
            "11:02",
            "15-01-2024",
            "SAMPLE WORLD UCITS ETF, DIST",
            "IE0000000038",
            "Koop 3 @ 100,123 EUR",
            "",
            "EUR",
            "-300,37",
            "EUR",
            "543,65",
            "00000000-0000-4000-8000-000000000004",
        ]
    );
    assert_eq!(rows[0].fingerprint.len(), 64);
}

#[test]
fn reimporting_the_same_export_adds_nothing() {
    let (spectra, account) = workspace();
    spectra
        .commit_import(account.id, &file("Account.csv", NL_EXPORT))
        .unwrap();
    let before = ledger(&spectra);

    let report = spectra
        .commit_import(account.id, &file("Account.csv", NL_EXPORT))
        .unwrap();

    assert_eq!((report.new_rows, report.duplicate_rows), (0, 39));
    assert_eq!(
        report.rows_by_type.iter().map(|c| c.rows).sum::<usize>(),
        39
    );
    assert_eq!(ledger(&spectra), before);
}

#[test]
fn nl_then_en_export_of_the_same_history_yields_identical_transactions() {
    let (spectra, account) = workspace();
    spectra
        .commit_import(account.id, &file("Account-NL.csv", NL_EXPORT))
        .unwrap();
    let nl_only = ledger(&spectra);

    let report = spectra
        .commit_import(account.id, &file("Account-EN.csv", EN_EXPORT))
        .unwrap();

    assert_eq!((report.new_rows, report.duplicate_rows), (0, 34));
    assert_eq!(ledger(&spectra), nl_only);
}

#[test]
fn en_then_nl_export_adds_only_the_older_rows() {
    let (spectra, account) = workspace();
    let en = spectra
        .commit_import(account.id, &file("Account-EN.csv", EN_EXPORT))
        .unwrap();
    assert_eq!(en.new_rows, 34);

    let nl = spectra
        .commit_import(account.id, &file("Account-NL.csv", NL_EXPORT))
        .unwrap();

    assert_eq!((nl.new_rows, nl.duplicate_rows), (5, 34));
    let fresh = Spectra::open_in_memory().unwrap();
    let other = fresh.create_account("DEGIRO").unwrap();
    fresh
        .commit_import(other.id, &file("Account-NL.csv", NL_EXPORT))
        .unwrap();
    let summary = |s: &Spectra| -> Vec<_> {
        all_transactions(s)
            .into_iter()
            .map(|t| (t.date, t.transaction_type, t.amount, t.description))
            .collect()
    };
    assert_eq!(summary(&spectra), summary(&fresh));
}

#[test]
fn identical_rows_within_one_file_are_all_kept() {
    let (spectra, account) = workspace();
    let fee = "02-05-2024,13:05,30-04-2024,,,DEGIRO Aansluitingskosten 2024 (New York Stock Exchange - NSY),,EUR,\"-2,50\",EUR,\"839,70\",";

    let report = spectra
        .commit_import(account.id, &nl_export(&[fee, fee]))
        .unwrap();
    assert_eq!(report.new_rows, 2);
    assert_eq!(all_transactions(&spectra).len(), 2);

    // A later export holding the same two rows plus a third copy adds just the third.
    let report = spectra
        .commit_import(account.id, &nl_export(&[fee, fee, fee]))
        .unwrap();
    assert_eq!((report.new_rows, report.duplicate_rows), (1, 2));
    assert_eq!(all_transactions(&spectra).len(), 3);
}

#[test]
fn rows_are_deduplicated_per_account() {
    let (spectra, account) = workspace();
    let other = spectra.create_account("Partner").unwrap();
    spectra
        .commit_import(account.id, &file("Account.csv", NL_EXPORT))
        .unwrap();

    let report = spectra
        .commit_import(other.id, &file("Account.csv", NL_EXPORT))
        .unwrap();

    assert_eq!(report.new_rows, 39);
    let mine = spectra
        .list_transactions(&TransactionQuery {
            account: Some(account.id),
            ..TransactionQuery::default()
        })
        .unwrap();
    assert_eq!(mine.len(), all_transactions(&spectra).len() / 2);
}

#[test]
fn a_file_with_a_malformed_row_is_rejected_whole() {
    let (spectra, account) = workspace();

    let result = spectra.commit_import(
        account.id,
        &nl_export(&[
            "09-01-2024,01:05,08-01-2024,,,iDEAL Deposit,,EUR,\"1000,00\",EUR,\"1000,00\",",
            "2024-01-08,10:12,08-01-2024,,,Reservation iDEAL,,EUR,\"1000,00\",EUR,\"1000,00\",",
        ]),
    );

    match result {
        Err(Error::Invalid(message)) => assert!(message.contains("line 3"), "{message}"),
        other => panic!("expected Invalid, got {other:?}"),
    }
    assert!(all_transactions(&spectra).is_empty());
    assert!(spectra.list_imports().unwrap().is_empty());
}

#[test]
fn importing_into_an_unknown_account_is_not_found() {
    let spectra = Spectra::open_in_memory().unwrap();

    assert!(matches!(
        spectra.preview_import(AccountId(7), &file("Account.csv", NL_EXPORT)),
        Err(Error::NotFound("Account"))
    ));
}

#[test]
fn transactions_are_listed_newest_first() {
    let (spectra, account) = workspace();
    spectra
        .commit_import(account.id, &file("Account.csv", NL_EXPORT))
        .unwrap();

    let dates: Vec<_> = all_transactions(&spectra).iter().map(|t| t.date).collect();
    let mut sorted = dates.clone();
    sorted.sort_by(|a, b| b.cmp(a));
    assert_eq!(dates, sorted);
    assert_eq!(dates.first().unwrap().to_string(), "2024-07-01");
    assert!(
        all_transactions(&spectra)
            .iter()
            .any(|t| t.transaction_type == TransactionType::Deposit)
    );
}
