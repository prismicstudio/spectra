//! The broker-independent Broker Adapter interface and its registry.
//!
//! An adapter turns one broker's export file into Raw Rows ([`BrokerAdapter::parse`])
//! and a sequence of Raw Rows into Transactions ([`BrokerAdapter::derive`]).
//! Everything else (Fingerprints, dedupe, persistence, the import report) is
//! done once, in [`crate::import`], for every broker.

use chrono::NaiveDate;

use crate::brokers::degiro::Degiro;
use crate::import::ImportFile;
use crate::{DerivedTransaction, Result, TransactionType};

/// Whether a file belongs to an adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Detection {
    /// Not this broker's file; try the next adapter.
    NotMine,
    /// This broker's file, of a kind the adapter imports.
    Accepted { export_kind: &'static str },
    /// This broker's file, but a kind Spectra does not import. The message
    /// tells the user which export to download instead.
    Rejected(String),
}

/// The result of parsing a file the adapter accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedFile {
    pub export_kind: &'static str,
    /// Data rows in file order.
    pub rows: Vec<ParsedRow>,
    /// Problems worth telling the user that did not stop the import.
    pub warnings: Vec<String>,
}

/// One data row of an export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedRow {
    /// Cell values exactly as in the file, in the adapter's canonical column
    /// order (so the header language never changes them).
    pub cells: Vec<String>,
    /// Booking date, for the import report.
    pub booked_on: NaiveDate,
}

/// A Raw Row as handed to [`BrokerAdapter::derive`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdapterRow<'a> {
    pub cells: &'a [String],
    /// The user's Override for this row, which wins over Classification Rules.
    pub override_type: Option<TransactionType>,
}

pub trait BrokerAdapter: Sync {
    /// Stable identifier stored with each Import, e.g. `degiro`. Never change it.
    fn id(&self) -> &'static str;
    /// Display name of the Broker.
    fn broker(&self) -> &'static str;
    /// Version of the adapter's derivation (its grouping and Classification
    /// Rules). Bump it whenever a change would derive different
    /// Transactions from the same Raw Rows: Accounts are then re-derived the
    /// next time a database is opened or restored.
    fn rules_version(&self) -> u32;
    /// Display names of the columns of [`ParsedRow::cells`], in that order.
    fn columns(&self) -> &'static [&'static str];
    fn detect(&self, file: &ImportFile) -> Detection;
    /// Parses a file for which [`Self::detect`] returned `Accepted`.
    fn parse(&self, file: &ImportFile) -> Result<ParsedFile>;
    /// Derives Transactions from all of an Account's rows of this adapter.
    /// Every row index must appear in exactly one Transaction; row order is
    /// the order rows were stored, which carries no meaning.
    fn derive(&self, rows: &[AdapterRow<'_>]) -> Result<Vec<DerivedTransaction>>;
}

/// Every Broker Adapter Spectra ships, consulted in order on import.
pub static ADAPTERS: &[&dyn BrokerAdapter] = &[&Degiro];

/// The adapters in use: [`ADAPTERS`], plus the test-only adapter once the
/// core's integration tests have registered it.
pub(crate) fn adapters() -> impl Iterator<Item = &'static dyn BrokerAdapter> {
    #[cfg(not(feature = "test-broker"))]
    let registered: Option<&'static dyn BrokerAdapter> = None;
    #[cfg(feature = "test-broker")]
    let registered = crate::brokers::test_broker::registered();
    ADAPTERS.iter().copied().chain(registered)
}

/// The derivation versions of every adapter, as stored with the
/// Transactions they derived, e.g. `degiro:1`.
pub(crate) fn rules_versions() -> String {
    adapters()
        .map(|a| format!("{}:{}", a.id(), a.rules_version()))
        .collect::<Vec<_>>()
        .join(",")
}

pub(crate) fn by_id(id: &str) -> Option<&'static dyn BrokerAdapter> {
    adapters().find(|a| a.id() == id)
}
