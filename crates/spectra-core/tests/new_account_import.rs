//! Importing into a new Account: named in the preview, created only by the
//! commit, together with its first Import.

mod common;

use common::*;
use spectra_core::{Error, ImportTarget, Spectra};

fn new_account(name: &str) -> ImportTarget {
    ImportTarget::New {
        name: Some(name.into()),
    }
}

/// A new Account the user has not named yet, as previewed before naming.
fn unnamed_new_account() -> ImportTarget {
    ImportTarget::New { name: None }
}

#[test]
fn previewing_into_a_new_account_writes_nothing() {
    let spectra = Spectra::open_in_memory().unwrap();

    let preview = spectra
        .preview_import(new_account("DEGIRO"), &file("Account.csv", NL_EXPORT))
        .unwrap();

    assert_eq!(preview.broker, "DEGIRO");
    assert_eq!(preview.new_rows, 39);
    assert_eq!(preview.account_id, None);
    assert!(spectra.list_accounts().unwrap().is_empty());
    assert!(spectra.list_imports().unwrap().is_empty());
}

#[test]
fn previewing_into_a_new_account_rejects_a_blank_name() {
    let spectra = Spectra::open_in_memory().unwrap();

    assert!(matches!(
        spectra.preview_import(new_account("  "), &file("Account.csv", NL_EXPORT)),
        Err(Error::Invalid(_))
    ));
}

#[test]
fn previewing_into_a_new_account_rejects_a_taken_name_ignoring_case() {
    let (spectra, _) = workspace();

    assert!(matches!(
        spectra.preview_import(new_account("degiro"), &file("Account.csv", NL_EXPORT)),
        Err(Error::Conflict(_))
    ));
    assert_eq!(spectra.list_accounts().unwrap().len(), 1);
}

#[test]
fn committing_into_a_new_account_creates_it_with_its_broker_and_import() {
    let spectra = Spectra::open_in_memory().unwrap();

    let report = spectra
        .commit_import(new_account(" My DEGIRO "), &file("Account.csv", NL_EXPORT))
        .unwrap();

    let accounts = spectra.list_accounts().unwrap();
    assert_eq!(accounts.len(), 1);
    assert_eq!(accounts[0].name, "My DEGIRO");
    assert_eq!(accounts[0].broker.as_deref(), Some("DEGIRO"));
    let imports = spectra.list_imports().unwrap();
    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].account_id, accounts[0].id);
    assert_eq!(imports[0].new_rows, 39);
    assert_eq!(report.import_id, Some(imports[0].id));
    assert!(!spectra.list_transactions(&every_type()).unwrap().is_empty());
}

#[test]
fn the_commit_report_names_the_account_the_import_landed_in() {
    let spectra = Spectra::open_in_memory().unwrap();
    spectra.create_account("Other").unwrap();

    let report = spectra
        .commit_import(new_account("DEGIRO"), &file("Account.csv", NL_EXPORT))
        .unwrap();

    let degiro = spectra
        .list_accounts()
        .unwrap()
        .into_iter()
        .find(|a| a.name == "DEGIRO")
        .unwrap();
    assert_eq!(report.account_id, Some(degiro.id));
    assert_eq!(
        report.import_id,
        Some(spectra.list_imports().unwrap()[0].id)
    );
}

#[test]
fn reports_into_an_existing_account_name_it() {
    let (spectra, account) = workspace();

    let preview = spectra
        .preview_import(account.id, &file("Account.csv", NL_EXPORT))
        .unwrap();
    let committed = spectra
        .commit_import(account.id, &file("Account.csv", NL_EXPORT))
        .unwrap();

    assert_eq!(preview.account_id, Some(account.id));
    assert_eq!(committed.account_id, Some(account.id));
}

#[test]
fn a_failing_commit_into_a_new_account_leaves_no_account_behind() {
    let spectra = Spectra::open_in_memory().unwrap();

    let result = spectra.commit_import(
        new_account("DEGIRO"),
        &nl_export(&[
            "09-01-2024,01:05,08-01-2024,,,iDEAL Deposit,,EUR,\"1000,00\",EUR,\"1000,00\",",
            "2024-01-08,10:12,08-01-2024,,,Reservation iDEAL,,EUR,\"1000,00\",EUR,\"1000,00\",",
        ]),
    );

    assert!(matches!(result, Err(Error::Invalid(_))));
    assert!(spectra.list_accounts().unwrap().is_empty());
    assert!(spectra.list_imports().unwrap().is_empty());
}

#[test]
fn an_unsupported_file_into_a_new_account_leaves_no_account_behind() {
    let spectra = Spectra::open_in_memory().unwrap();

    let result = spectra.commit_import(new_account("DEGIRO"), &file("notes.txt", b"hello"));

    assert!(matches!(result, Err(Error::Invalid(_))));
    assert!(spectra.list_accounts().unwrap().is_empty());
}

#[test]
fn committing_into_a_new_account_with_a_taken_name_is_a_conflict() {
    let (spectra, _) = workspace();

    assert!(matches!(
        spectra.commit_import(new_account("DEGIRO"), &file("Account.csv", NL_EXPORT)),
        Err(Error::Conflict(_))
    ));
    assert_eq!(spectra.list_accounts().unwrap().len(), 1);
    assert!(spectra.list_imports().unwrap().is_empty());
}

#[test]
fn a_new_account_takes_the_broker_of_its_first_export() {
    let spectra = Spectra::open_in_memory().unwrap();

    let report = spectra
        .commit_import(new_account("Test"), &test_broker_export())
        .unwrap();

    assert_eq!(report.broker, "Test Broker");
    assert_eq!(
        spectra.list_accounts().unwrap()[0].broker.as_deref(),
        Some("Test Broker")
    );
}

#[test]
fn cancelling_a_preview_into_a_new_account_does_nothing() {
    let (spectra, account) = workspace();
    spectra
        .commit_import(account.id, &file("Account.csv", NL_EXPORT))
        .unwrap();
    let before = spectra.list_transactions(&every_type()).unwrap();

    spectra.cancel_import_preview(new_account("New")).unwrap();

    assert_eq!(spectra.list_transactions(&every_type()).unwrap(), before);
    assert_eq!(spectra.list_accounts().unwrap().len(), 1);
}

#[test]
fn import_targets_are_read_from_the_shape_the_ui_sends() {
    let existing: ImportTarget =
        serde_json::from_str(r#"{"kind":"existing","accountId":7}"#).unwrap();
    let new: ImportTarget = serde_json::from_str(r#"{"kind":"new","name":"DEGIRO"}"#).unwrap();

    assert_eq!(existing, ImportTarget::from(spectra_core::AccountId(7)));
    assert_eq!(new, new_account("DEGIRO"));
    let unnamed: ImportTarget = serde_json::from_str(r#"{"kind":"new"}"#).unwrap();
    assert_eq!(unnamed, unnamed_new_account());
}

#[test]
fn previewing_into_a_new_account_suggests_the_brokers_name() {
    let spectra = Spectra::open_in_memory().unwrap();

    let preview = spectra
        .preview_import(unnamed_new_account(), &file("Account.csv", NL_EXPORT))
        .unwrap();

    assert_eq!(preview.suggested_account_name.as_deref(), Some("DEGIRO"));
}

#[test]
fn the_suggested_name_is_numbered_past_taken_names_ignoring_case() {
    let spectra = Spectra::open_in_memory().unwrap();
    spectra.create_account("DEGIRO").unwrap();
    spectra.create_account("degiro 2").unwrap();

    let preview = spectra
        .preview_import(unnamed_new_account(), &file("Account.csv", NL_EXPORT))
        .unwrap();

    assert_eq!(preview.suggested_account_name.as_deref(), Some("DEGIRO 3"));
}

#[test]
fn the_suggested_name_follows_the_detected_broker() {
    let spectra = Spectra::open_in_memory().unwrap();

    let preview = spectra
        .preview_import(unnamed_new_account(), &test_broker_export())
        .unwrap();

    assert_eq!(
        preview.suggested_account_name.as_deref(),
        Some("Test Broker")
    );
}

#[test]
fn previewing_into_an_existing_account_suggests_no_name() {
    let (spectra, account) = workspace();

    let preview = spectra
        .preview_import(account.id, &file("Account.csv", NL_EXPORT))
        .unwrap();

    assert_eq!(preview.suggested_account_name, None);
}

#[test]
fn committing_into_an_unnamed_new_account_is_invalid() {
    let spectra = Spectra::open_in_memory().unwrap();

    assert!(matches!(
        spectra.commit_import(unnamed_new_account(), &file("Account.csv", NL_EXPORT)),
        Err(Error::Invalid(_))
    ));
    assert!(spectra.list_accounts().unwrap().is_empty());
}

#[test]
fn a_new_account_name_is_checked_without_writing() {
    let (spectra, _) = workspace();

    assert!(spectra.check_account_name("Savings").is_ok());
    assert!(matches!(
        spectra.check_account_name("   "),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        spectra.check_account_name(" degiro "),
        Err(Error::Conflict(_))
    ));
    assert_eq!(spectra.list_accounts().unwrap().len(), 1);
}
