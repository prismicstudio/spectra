//! Shared helpers for facade-level tests.
#![allow(dead_code)]

use spectra_core::{Account, ImportFile, Spectra};

pub const NL_EXPORT: &[u8] = include_bytes!("../fixtures/degiro/account-nl.csv");
/// Synthetic dividends over 2024–2026: EUR with tax, USD with USD tax, one
/// automatic FX pair settling two of three open USD Dividends, one that
/// settles none.
pub const DIVIDENDS_EXPORT: &[u8] = include_bytes!("../fixtures/degiro/dividends-nl.csv");
pub const EN_EXPORT: &[u8] = include_bytes!("../fixtures/degiro/account-en.csv");

pub const NL_HEADER: &str =
    "Datum,Tijd,Valutadatum,Product,ISIN,Omschrijving,FX,Mutatie,,Saldo,,Order Id";
pub const EN_HEADER: &str =
    "Date,Time,Value date,Product,ISIN,Description,FX,Change,,Balance,,Order Id";

pub fn workspace() -> (Spectra, Account) {
    let spectra = Spectra::open_in_memory().unwrap();
    let account = spectra.create_account("DEGIRO").unwrap();
    (spectra, account)
}

/// An export of the test-only Broker Adapter ("Test Broker"), registered
/// first: the `test-broker` feature (which only the core's own tests enable)
/// compiles the adapter in, but only registering it makes imports detect it.
pub fn test_broker_export() -> ImportFile {
    spectra_core::test_broker::register();
    file(
        "export.txt",
        include_bytes!("../fixtures/test-broker/export.txt"),
    )
}

pub fn file(name: &str, bytes: &[u8]) -> ImportFile {
    ImportFile::new(name, bytes.to_vec())
}

/// An NL-header DEGIRO Account export with the given data rows (newest first).
pub fn nl_export(rows: &[&str]) -> ImportFile {
    export(NL_HEADER, rows)
}

pub fn export(header: &str, rows: &[&str]) -> ImportFile {
    let mut csv = format!("{header}\n");
    for row in rows {
        csv.push_str(row);
        csv.push('\n');
    }
    ImportFile::new("Account.csv", csv.into_bytes())
}

/// Every Transaction, Internal ones included (the default ledger leaves
/// them out).
pub fn every_type() -> spectra_core::TransactionQuery {
    spectra_core::TransactionQuery {
        types: spectra_core::TransactionType::ALL.to_vec(),
        ..Default::default()
    }
}
