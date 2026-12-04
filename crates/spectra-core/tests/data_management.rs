//! Data management: backup, restore and deletion.

mod common;

use common::*;
use spectra_core::{Error, ImportId, Spectra, TransactionQuery, TransactionType};

const PFW_CREDIT: &str =
    "19-06-2024,21:40,20-06-2024,,,Processed Flatex Withdrawal,,EUR,\"200,00\",EUR,\"639,70\",";
const TERUGSTORTING: &str =
    "19-06-2024,21:40,20-06-2024,,,flatex terugstorting,,EUR,\"-200,00\",EUR,\"439,70\",";
const PFW_DEBIT: &str =
    "19-06-2024,11:02,19-06-2024,,,Processed Flatex Withdrawal,,EUR,\"-200,00\",EUR,\"639,70\",";
const FEE: &str =
    "01-03-2024,08:00,01-03-2024,,,DEGIRO Aansluitingskosten,,EUR,\"-2,50\",EUR,\"97,50\",";

fn types(spectra: &Spectra) -> Vec<TransactionType> {
    let mut types: Vec<_> = spectra
        .list_transactions(&every_type())
        .unwrap()
        .into_iter()
        .map(|t| t.transaction_type)
        .collect();
    types.sort();
    types
}

fn import_id(report: spectra_core::ImportReport) -> ImportId {
    report.import_id.unwrap()
}

#[test]
fn deleting_an_import_removes_its_raw_rows_and_rederives_the_account() {
    let (spectra, account) = workspace();
    spectra
        .commit_import(account.id, &nl_export(&[PFW_CREDIT, TERUGSTORTING]))
        .unwrap();
    let second = import_id(
        spectra
            .commit_import(account.id, &nl_export(&[PFW_DEBIT]))
            .unwrap(),
    );
    assert_eq!(
        types(&spectra),
        vec![TransactionType::Withdrawal, TransactionType::Internal]
    );

    spectra.delete_import(second).unwrap();

    // Without the debit, the credit is unpaired: the Account is derived as if
    // the second Import never happened.
    assert_eq!(
        types(&spectra),
        vec![TransactionType::Withdrawal, TransactionType::Unclassified]
    );
    assert_eq!(spectra.list_imports().unwrap().len(), 1);
    let transactions = spectra
        .list_transactions(&TransactionQuery::default())
        .unwrap();
    let row_ids: Vec<_> = transactions
        .iter()
        .flat_map(|t| t.raw_row_ids.clone())
        .collect();
    assert_eq!(spectra.raw_rows(&row_ids).unwrap().len(), 2);
}

#[test]
fn deleting_an_import_removes_the_overrides_on_its_raw_rows() {
    let (spectra, account) = workspace();
    let report = spectra
        .commit_import(account.id, &nl_export(&[FEE]))
        .unwrap();
    let fee = spectra
        .list_transactions(&TransactionQuery::default())
        .unwrap()
        .remove(0);
    let fingerprint = spectra.raw_rows(&fee.raw_row_ids).unwrap()[0]
        .fingerprint
        .clone();
    spectra
        .set_override(
            account.id,
            std::slice::from_ref(&fingerprint),
            TransactionType::Interest,
        )
        .unwrap();
    assert_eq!(types(&spectra), vec![TransactionType::Interest]);

    spectra.delete_import(report.import_id.unwrap()).unwrap();
    spectra
        .commit_import(account.id, &nl_export(&[FEE]))
        .unwrap();

    assert_eq!(
        types(&spectra),
        vec![TransactionType::Fee],
        "the Override went with its Import"
    );
}

#[test]
fn deleting_an_unknown_import_is_not_found() {
    let (spectra, _) = workspace();
    assert!(matches!(
        spectra.delete_import(ImportId(42)),
        Err(Error::NotFound("Import"))
    ));
}

#[test]
fn deleting_an_account_removes_its_imports_and_transactions_only() {
    let (spectra, doomed) = workspace();
    let kept = spectra.create_account("Other broker").unwrap();
    spectra
        .commit_import(doomed.id, &nl_export(&[FEE]))
        .unwrap();
    spectra.commit_import(kept.id, &nl_export(&[FEE])).unwrap();

    spectra.delete_account(doomed.id).unwrap();

    let accounts = spectra.list_accounts().unwrap();
    assert_eq!(
        accounts.iter().map(|a| a.id).collect::<Vec<_>>(),
        vec![kept.id]
    );
    let imports = spectra.list_imports().unwrap();
    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].account_id, kept.id);
    let transactions = spectra
        .list_transactions(&TransactionQuery::default())
        .unwrap();
    assert_eq!(transactions.len(), 1);
    assert_eq!(transactions[0].account_id, kept.id);
}

#[test]
fn deleting_an_unknown_account_is_not_found() {
    let (spectra, _) = workspace();
    assert!(matches!(
        spectra.delete_account(spectra_core::AccountId(42)),
        Err(Error::NotFound("Account"))
    ));
}

#[test]
fn deleting_all_data_leaves_an_empty_working_database() {
    let (mut spectra, account) = workspace();
    spectra
        .commit_import(account.id, &nl_export(&[FEE]))
        .unwrap();

    spectra.delete_all_data().unwrap();

    assert!(spectra.list_accounts().unwrap().is_empty());
    assert!(spectra.list_imports().unwrap().is_empty());
    assert!(types(&spectra).is_empty());
    // The schema survives: the app keeps working.
    let account = spectra.create_account("DEGIRO").unwrap();
    spectra
        .commit_import(account.id, &nl_export(&[FEE]))
        .unwrap();
    assert_eq!(types(&spectra), vec![TransactionType::Fee]);
}

/// A file-backed workspace with one Import, plus a scratch directory.
fn file_workspace() -> (tempfile::TempDir, Spectra, spectra_core::Account) {
    let dir = tempfile::tempdir().unwrap();
    let spectra = Spectra::open(dir.path().join("spectra.db")).unwrap();
    let account = spectra.create_account("DEGIRO").unwrap();
    spectra
        .commit_import(
            account.id,
            &nl_export(&[PFW_CREDIT, TERUGSTORTING, PFW_DEBIT]),
        )
        .unwrap();
    (dir, spectra, account)
}

fn snapshot(spectra: &Spectra) -> String {
    format!(
        "{:?}\n{:?}\n{:?}",
        spectra.list_accounts().unwrap(),
        spectra.list_imports().unwrap(),
        spectra
            .list_transactions(&TransactionQuery::default())
            .unwrap()
    )
}

#[test]
fn the_database_path_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("spectra.db");
    assert_eq!(Spectra::open(&path).unwrap().database_path(), Some(path));
    assert_eq!(Spectra::open_in_memory().unwrap().database_path(), None);
}

#[test]
fn a_backup_taken_while_open_restores_the_data() {
    let (dir, mut spectra, _) = file_workspace();
    let before = snapshot(&spectra);
    let backup = dir.path().join("backup.spectra");

    spectra.backup_to(&backup).unwrap();
    spectra.delete_all_data().unwrap();
    assert_ne!(snapshot(&spectra), before);

    spectra.restore_from(&backup).unwrap();
    assert_eq!(snapshot(&spectra), before);
    // The backup is a standalone database too.
    assert_eq!(snapshot(&Spectra::open(&backup).unwrap()), before);
}

#[test]
fn a_backup_replaces_an_existing_file() {
    let (dir, spectra, _) = file_workspace();
    let backup = dir.path().join("backup.spectra");
    std::fs::write(&backup, "not a database").unwrap();

    spectra.backup_to(&backup).unwrap();

    assert_eq!(
        snapshot(&Spectra::open(&backup).unwrap()),
        snapshot(&spectra)
    );
}

#[test]
fn an_in_memory_database_can_be_backed_up() {
    let (spectra, account) = workspace();
    spectra
        .commit_import(account.id, &nl_export(&[FEE]))
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let backup = dir.path().join("backup.spectra");

    spectra.backup_to(&backup).unwrap();

    assert_eq!(
        snapshot(&Spectra::open(&backup).unwrap()),
        snapshot(&spectra)
    );
}

#[test]
fn restoring_an_older_backup_migrates_it() {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("old.spectra");
    {
        // A database from a version of Spectra that only knew Accounts.
        let mut conn = rusqlite::Connection::open(&old).unwrap();
        let first = &spectra_core::migrations::CORE[..1];
        spectra_core::migrations::apply(&mut conn, spectra_core::migrations::CORE_NAMESPACE, first)
            .unwrap();
        conn.execute("INSERT INTO accounts (name) VALUES ('Old account')", [])
            .unwrap();
    }
    let (_dir, mut spectra, _) = file_workspace();

    spectra.restore_from(&old).unwrap();

    let accounts = spectra.list_accounts().unwrap();
    assert_eq!(accounts.len(), 1);
    assert_eq!(accounts[0].name, "Old account");
    assert!(spectra.list_imports().unwrap().is_empty());
    spectra
        .commit_import(accounts[0].id, &nl_export(&[FEE]))
        .unwrap();
    assert_eq!(types(&spectra), vec![TransactionType::Fee]);
}

fn assert_restore_rejected(spectra: &mut Spectra, path: &std::path::Path, reason: &str) {
    let before = snapshot(spectra);
    match spectra.restore_from(path) {
        Err(Error::Invalid(message)) => assert!(
            message.contains(reason),
            "expected {reason:?} in {message:?}"
        ),
        other => panic!("expected Invalid, got {other:?}"),
    }
    assert_eq!(snapshot(spectra), before, "current data is untouched");
}

#[test]
fn restoring_something_that_is_not_a_spectra_backup_is_rejected() {
    let (dir, mut spectra, _) = file_workspace();

    let missing = dir.path().join("missing.spectra");
    assert_restore_rejected(&mut spectra, &missing, "cannot read");

    let text = dir.path().join("notes.txt");
    std::fs::write(&text, "hello").unwrap();
    assert_restore_rejected(&mut spectra, &text, "not a Spectra backup");

    let foreign = dir.path().join("other.sqlite");
    rusqlite::Connection::open(&foreign)
        .unwrap()
        .execute_batch("CREATE TABLE things (id INTEGER PRIMARY KEY);")
        .unwrap();
    assert_restore_rejected(&mut spectra, &foreign, "not a Spectra backup");
}

#[test]
fn restoring_a_backup_from_a_newer_spectra_is_rejected() {
    let (dir, mut spectra, _) = file_workspace();
    let newer = dir.path().join("newer.spectra");
    Spectra::open(&newer).unwrap();
    rusqlite::Connection::open(&newer)
        .unwrap()
        .execute(
            "INSERT INTO schema_migrations (namespace, version, name) VALUES ('core', 9999, 'future')",
            [],
        )
        .unwrap();

    assert_restore_rejected(&mut spectra, &newer, "newer version of Spectra");
}

/// Makes the database at `path` look written by a Spectra whose
/// Classification Rules differed: Transactions that today's rules would
/// not derive, and no record of which rules derived them.
fn derive_with_older_rules(path: &std::path::Path) {
    let conn = rusqlite::Connection::open(path).unwrap();
    conn.execute_batch(
        "UPDATE transactions SET type = 'unclassified';
         DELETE FROM settings;",
    )
    .unwrap();
}

#[test]
fn opening_a_database_derived_by_other_rules_rederives_every_account() {
    let (dir, spectra, _) = file_workspace();
    let before = snapshot(&spectra);
    drop(spectra);
    let path = dir.path().join("spectra.db");
    derive_with_older_rules(&path);

    let spectra = Spectra::open(&path).unwrap();

    assert_eq!(snapshot(&spectra), before);
}

#[test]
fn restoring_a_backup_derived_by_other_rules_rederives_every_account() {
    let (dir, mut spectra, _) = file_workspace();
    let before = snapshot(&spectra);
    let backup = dir.path().join("backup.spectra");
    spectra.backup_to(&backup).unwrap();
    derive_with_older_rules(&backup);
    spectra.delete_all_data().unwrap();

    spectra.restore_from(&backup).unwrap();

    assert_eq!(snapshot(&spectra), before);
}
