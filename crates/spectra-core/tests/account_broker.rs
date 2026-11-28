//! An Account's Broker: set by its first Import, never changed after (ADR 0007).

mod common;

use common::*;
use spectra_core::{Error, Spectra};

fn broker_of(spectra: &Spectra, name: &str) -> Option<String> {
    spectra
        .list_accounts()
        .unwrap()
        .into_iter()
        .find(|a| a.name == name)
        .expect("Account is listed")
        .broker
}

#[test]
fn an_account_without_imports_has_no_broker() {
    let (spectra, _) = workspace();

    assert_eq!(broker_of(&spectra, "DEGIRO"), None);
}

#[test]
fn the_first_import_sets_the_accounts_broker() {
    let (spectra, account) = workspace();

    spectra
        .commit_import(account.id, &file("Account.csv", NL_EXPORT))
        .unwrap();

    assert_eq!(broker_of(&spectra, "DEGIRO").as_deref(), Some("DEGIRO"));
}

#[test]
fn previewing_an_import_does_not_set_the_broker() {
    let (spectra, account) = workspace();

    spectra
        .preview_import(account.id, &file("Account.csv", NL_EXPORT))
        .unwrap();

    assert_eq!(broker_of(&spectra, "DEGIRO"), None);
}

#[test]
fn deleting_every_import_keeps_the_broker() {
    let (spectra, account) = workspace();
    spectra
        .commit_import(account.id, &file("Account.csv", NL_EXPORT))
        .unwrap();
    spectra
        .commit_import(account.id, &file("Dividends.csv", DIVIDENDS_EXPORT))
        .unwrap();

    for import in spectra.list_imports().unwrap() {
        spectra.delete_import(import.id).unwrap();
    }

    assert!(spectra.list_imports().unwrap().is_empty());
    assert_eq!(broker_of(&spectra, "DEGIRO").as_deref(), Some("DEGIRO"));
}

#[test]
fn backup_and_restore_keep_each_accounts_broker() {
    let dir = tempfile::tempdir().unwrap();
    let mut spectra = Spectra::open(dir.path().join("spectra.db")).unwrap();
    let degiro = spectra.create_account("DEGIRO").unwrap();
    spectra.create_account("Empty").unwrap();
    spectra
        .commit_import(degiro.id, &file("Account.csv", NL_EXPORT))
        .unwrap();
    let backup = dir.path().join("backup.spectra");
    spectra.backup_to(&backup).unwrap();
    spectra.delete_all_data().unwrap();

    spectra.restore_from(&backup).unwrap();

    assert_eq!(broker_of(&spectra, "DEGIRO").as_deref(), Some("DEGIRO"));
    assert_eq!(broker_of(&spectra, "Empty"), None);
}

fn assert_broker_mismatch(result: spectra_core::Result<spectra_core::ImportReport>) {
    match result {
        Err(Error::BrokerMismatch {
            account_broker,
            file_broker,
            ..
        }) => {
            assert_eq!(account_broker, "DEGIRO");
            assert_eq!(file_broker, "Test Broker");
        }
        other => panic!("expected a Broker mismatch, got {other:?}"),
    }
}

/// A DEGIRO Account with one Import.
fn degiro_account() -> (Spectra, spectra_core::Account) {
    let (spectra, account) = workspace();
    spectra
        .commit_import(account.id, &file("Account.csv", NL_EXPORT))
        .unwrap();
    (spectra, account)
}

#[test]
fn the_test_broker_export_imports_into_an_account_without_a_broker() {
    let (spectra, account) = workspace();

    let report = spectra
        .commit_import(account.id, &test_broker_export())
        .unwrap();

    assert_eq!(report.broker, "Test Broker");
    assert_eq!(report.new_rows, 2);
    assert_eq!(
        broker_of(&spectra, "DEGIRO").as_deref(),
        Some("Test Broker")
    );
}

#[test]
fn previewing_another_brokers_export_is_a_broker_mismatch() {
    let (spectra, account) = degiro_account();

    assert_broker_mismatch(spectra.preview_import(account.id, &test_broker_export()));
}

#[test]
fn committing_another_brokers_export_is_a_broker_mismatch_and_writes_nothing() {
    let (spectra, account) = degiro_account();
    let imports = spectra.list_imports().unwrap();
    let accounts = spectra.list_accounts().unwrap();
    let transactions = spectra.list_transactions(&every_type()).unwrap().len();

    assert_broker_mismatch(spectra.commit_import(account.id, &test_broker_export()));

    assert_eq!(spectra.list_imports().unwrap(), imports);
    assert_eq!(spectra.list_accounts().unwrap(), accounts);
    assert_eq!(
        spectra.list_transactions(&every_type()).unwrap().len(),
        transactions
    );
}

#[test]
fn an_emptied_account_still_refuses_another_brokers_export() {
    let (spectra, account) = degiro_account();
    for import in spectra.list_imports().unwrap() {
        spectra.delete_import(import.id).unwrap();
    }

    assert_broker_mismatch(spectra.commit_import(account.id, &test_broker_export()));
    assert!(spectra.list_imports().unwrap().is_empty());
}

#[test]
fn the_broker_mismatch_message_names_the_account_and_both_brokers() {
    let (spectra, account) = degiro_account();
    spectra.rename_account(account.id, "Main").unwrap();

    let error = spectra
        .preview_import(account.id, &test_broker_export())
        .unwrap_err()
        .to_string();

    assert!(error.contains("DEGIRO"), "{error}");
    assert!(error.contains("Test Broker"), "{error}");
    assert!(error.contains("Main"), "{error}");
}
