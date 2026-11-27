mod common;

use common::*;
use spectra_core::{AccountId, Error, ImportFile, Spectra, Transaction, TransactionType};

/// A row no Classification Rule will ever match.
const ODD_ROW: &str =
    "03-02-2024,09:00,03-02-2024,,,Mysterieuze correctie,,EUR,\"-1,50\",EUR,\"998,50\",";
const DEPOSIT_ROW: &str =
    "09-01-2024,01:05,08-01-2024,,,iDEAL Deposit,,EUR,\"1000,00\",EUR,\"1000,00\",";

fn transactions(spectra: &Spectra) -> Vec<Transaction> {
    spectra.list_transactions(&every_type()).unwrap()
}

fn type_of_row(spectra: &Spectra, description: &str) -> TransactionType {
    transactions(spectra)
        .into_iter()
        .find(|t| t.description.contains(description))
        .unwrap_or_else(|| panic!("no Transaction for {description}"))
        .transaction_type
}

#[test]
fn an_override_reclassifies_the_row_and_rederives_the_ledger() {
    let (spectra, account) = workspace();
    spectra
        .commit_import(account.id, &nl_export(&[ODD_ROW, DEPOSIT_ROW]))
        .unwrap();
    assert_eq!(
        type_of_row(&spectra, "Mysterieuze"),
        TransactionType::Unclassified
    );

    let review = spectra.review_list(Some(account.id)).unwrap();
    assert_eq!(review.len(), 1);
    spectra
        .set_override(
            account.id,
            &[review[0].fingerprint.clone()],
            TransactionType::Fee,
        )
        .unwrap();

    assert_eq!(type_of_row(&spectra, "Mysterieuze"), TransactionType::Fee);
    assert_eq!(type_of_row(&spectra, "iDEAL"), TransactionType::Deposit);
    assert!(spectra.review_list(Some(account.id)).unwrap().is_empty());
}

#[test]
fn the_review_list_shows_unclassified_rows_verbatim_with_column_names() {
    let (spectra, account) = workspace();
    spectra
        .commit_import(account.id, &nl_export(&[ODD_ROW, DEPOSIT_ROW]))
        .unwrap();

    let review = spectra.review_list(None).unwrap();

    assert_eq!(review.len(), 1);
    let row = &review[0];
    assert_eq!(row.account_id, account.id);
    assert_eq!(row.cells[5], "Mysterieuze correctie");
    assert_eq!(row.cells[8], "-1,50");
    assert_eq!(row.columns[5], "Description");
    assert_eq!(row.columns.len(), row.cells.len());
    assert_eq!(row.override_type, None);
}

#[test]
fn overrides_survive_reimporting_the_same_and_an_overlapping_export() {
    let (spectra, account) = workspace();
    spectra
        .commit_import(account.id, &nl_export(&[ODD_ROW, DEPOSIT_ROW]))
        .unwrap();
    let fingerprint = spectra.review_list(None).unwrap()[0].fingerprint.clone();
    spectra
        .set_override(account.id, &[fingerprint], TransactionType::Interest)
        .unwrap();

    let again = spectra
        .commit_import(account.id, &nl_export(&[ODD_ROW, DEPOSIT_ROW]))
        .unwrap();
    assert!(again.unclassified.is_empty());
    assert_eq!(
        type_of_row(&spectra, "Mysterieuze"),
        TransactionType::Interest
    );

    let later =
        "05-02-2024,09:00,05-02-2024,,,Flatex Interest Income,,EUR,\"0,10\",EUR,\"998,60\",";
    spectra
        .commit_import(account.id, &nl_export(&[later, ODD_ROW, DEPOSIT_ROW]))
        .unwrap();
    assert_eq!(
        type_of_row(&spectra, "Mysterieuze"),
        TransactionType::Interest
    );
    assert_eq!(transactions(&spectra).len(), 3);
}

#[test]
fn an_override_on_a_classified_row_changes_its_type_and_clearing_restores_it() {
    let (spectra, account) = workspace();
    spectra
        .commit_import(account.id, &nl_export(&[DEPOSIT_ROW]))
        .unwrap();
    let deposit = transactions(&spectra).remove(0);
    let rows = spectra.raw_rows(&deposit.raw_row_ids).unwrap();
    let fingerprints: Vec<_> = rows.iter().map(|r| r.fingerprint.clone()).collect();

    spectra
        .set_override(account.id, &fingerprints, TransactionType::Internal)
        .unwrap();
    assert_eq!(type_of_row(&spectra, "iDEAL"), TransactionType::Internal);
    let rows = spectra
        .raw_rows(&transactions(&spectra)[0].raw_row_ids)
        .unwrap();
    assert_eq!(rows[0].override_type, Some(TransactionType::Internal));

    spectra.clear_override(account.id, &fingerprints).unwrap();
    assert_eq!(type_of_row(&spectra, "iDEAL"), TransactionType::Deposit);
    let rows = spectra
        .raw_rows(&transactions(&spectra)[0].raw_row_ids)
        .unwrap();
    assert_eq!(rows[0].override_type, None);
}

#[test]
fn an_override_set_during_preview_applies_when_the_import_is_committed() {
    let (spectra, account) = workspace();
    let export = nl_export(&[ODD_ROW, DEPOSIT_ROW]);

    let preview = spectra.preview_import(account.id, &export).unwrap();
    assert_eq!(preview.unclassified.len(), 1);
    assert_eq!(preview.columns[5], "Description");
    let row = &preview.unclassified[0].rows[0];
    assert_eq!(row.cells[5], "Mysterieuze correctie");
    spectra
        .set_override(
            account.id,
            std::slice::from_ref(&row.fingerprint),
            TransactionType::Fee,
        )
        .unwrap();

    let preview = spectra.preview_import(account.id, &export).unwrap();
    assert!(preview.unclassified.is_empty());
    spectra.commit_import(account.id, &export).unwrap();
    assert_eq!(type_of_row(&spectra, "Mysterieuze"), TransactionType::Fee);
}

fn override_in_preview(spectra: &Spectra, account: AccountId, export: &ImportFile) {
    let preview = spectra.preview_import(account, export).unwrap();
    let row = &preview.unclassified[0].rows[0];
    spectra
        .set_override(
            account,
            std::slice::from_ref(&row.fingerprint),
            TransactionType::Fee,
        )
        .unwrap();
}

#[test]
fn an_override_from_a_cancelled_preview_does_not_apply_to_a_later_import() {
    let (spectra, account) = workspace();
    let export = nl_export(&[ODD_ROW, DEPOSIT_ROW]);
    override_in_preview(&spectra, account.id, &export);

    spectra.cancel_import_preview(account.id).unwrap();

    spectra.commit_import(account.id, &export).unwrap();
    assert_eq!(
        type_of_row(&spectra, "Mysterieuze"),
        TransactionType::Unclassified
    );
}

#[test]
fn a_preview_left_open_when_the_app_closed_leaves_no_override_behind() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("spectra.db");
    let export = nl_export(&[ODD_ROW, DEPOSIT_ROW]);
    let account = {
        let spectra = Spectra::open(&path).unwrap();
        let account = spectra.create_account("DEGIRO").unwrap().id;
        override_in_preview(&spectra, account, &export);
        account
    };

    let spectra = Spectra::open(&path).unwrap();
    spectra.commit_import(account, &export).unwrap();
    assert_eq!(
        type_of_row(&spectra, "Mysterieuze"),
        TransactionType::Unclassified
    );
}

#[test]
fn committing_with_unclassified_rows_is_allowed() {
    let (spectra, account) = workspace();
    let report = spectra
        .commit_import(account.id, &nl_export(&[ODD_ROW]))
        .unwrap();
    assert!(report.import_id.is_some());
    assert_eq!(report.unclassified.len(), 1);
}

#[test]
fn overrides_are_per_account() {
    let (spectra, first) = workspace();
    let second = spectra.create_account("Other").unwrap();
    for account in [&first, &second] {
        spectra
            .commit_import(account.id, &nl_export(&[ODD_ROW]))
            .unwrap();
    }
    let fingerprint = spectra.review_list(Some(first.id)).unwrap()[0]
        .fingerprint
        .clone();

    spectra
        .set_override(first.id, &[fingerprint], TransactionType::Fee)
        .unwrap();

    assert!(spectra.review_list(Some(first.id)).unwrap().is_empty());
    assert_eq!(spectra.review_list(Some(second.id)).unwrap().len(), 1);
}

#[test]
fn an_override_must_name_a_real_type_and_account() {
    let (spectra, account) = workspace();
    assert!(matches!(
        spectra.set_override(account.id, &["x".into()], TransactionType::Unclassified),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        spectra.set_override(AccountId(999), &["x".into()], TransactionType::Fee),
        Err(Error::NotFound(_))
    ));
}
