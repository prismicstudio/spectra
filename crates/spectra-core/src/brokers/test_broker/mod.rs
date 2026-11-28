//! A minimal Broker Adapter for the core's integration tests only, so that
//! rules involving more than one Broker (e.g. Broker mismatch) can be tested.
//! Compiled only with the `test-broker` feature, which nothing but the
//! core's own tests enables.
//!
//! Its export is a text file whose first line is [`MARKER`], followed by one
//! `YYYY-MM-DD,description` line per row. Every row derives one Unclassified
//! Transaction.

use std::sync::atomic::{AtomicBool, Ordering};

use chrono::NaiveDate;

use crate::adapter::{AdapterRow, BrokerAdapter, Detection, ParsedFile, ParsedRow};
use crate::import::ImportFile;
use crate::{DerivedTransaction, Error, Result, TransactionDetails, TransactionType};

const MARKER: &str = "SPECTRA TEST BROKER";

pub struct TestBroker;

static REGISTERED: AtomicBool = AtomicBool::new(false);

/// Adds the Test Broker to the adapters in use, for the rest of the process.
pub fn register() {
    REGISTERED.store(true, Ordering::Relaxed);
}

/// The Test Broker, once [`register`]ed.
pub(crate) fn registered() -> Option<&'static dyn BrokerAdapter> {
    REGISTERED
        .load(Ordering::Relaxed)
        .then_some(&TestBroker as &dyn BrokerAdapter)
}

impl BrokerAdapter for TestBroker {
    fn id(&self) -> &'static str {
        "test-broker"
    }

    fn broker(&self) -> &'static str {
        "Test Broker"
    }

    fn rules_version(&self) -> u32 {
        1
    }

    fn columns(&self) -> &'static [&'static str] {
        &["Date", "Description"]
    }

    fn detect(&self, file: &ImportFile) -> Detection {
        match std::str::from_utf8(&file.bytes) {
            Ok(text) if text.lines().next().map(str::trim) == Some(MARKER) => Detection::Accepted {
                export_kind: "Test export",
            },
            _ => Detection::NotMine,
        }
    }

    fn parse(&self, file: &ImportFile) -> Result<ParsedFile> {
        let text = std::str::from_utf8(&file.bytes)
            .map_err(|e| Error::Invalid(format!("not UTF-8: {e}")))?;
        let rows = text
            .lines()
            .skip(1)
            .filter(|line| !line.trim().is_empty())
            .map(|line| {
                let (date, description) = line
                    .split_once(',')
                    .ok_or_else(|| Error::Invalid(format!("malformed row \"{line}\"")))?;
                let booked_on = NaiveDate::parse_from_str(date, "%Y-%m-%d")
                    .map_err(|e| Error::Invalid(format!("bad date \"{date}\": {e}")))?;
                Ok(ParsedRow {
                    cells: vec![date.to_owned(), description.to_owned()],
                    booked_on,
                })
            })
            .collect::<Result<_>>()?;
        Ok(ParsedFile {
            export_kind: "Test export",
            rows,
            warnings: Vec::new(),
        })
    }

    fn derive(&self, rows: &[AdapterRow<'_>]) -> Result<Vec<DerivedTransaction>> {
        rows.iter()
            .enumerate()
            .map(|(i, row)| {
                Ok(DerivedTransaction {
                    date: NaiveDate::parse_from_str(&row.cells[0], "%Y-%m-%d")
                        .map_err(|e| Error::Invalid(e.to_string()))?,
                    transaction_type: row.override_type.unwrap_or(TransactionType::Unclassified),
                    instrument: None,
                    amount: None,
                    description: row.cells[1].clone(),
                    details: TransactionDetails::None,
                    rows: vec![i],
                })
            })
            .collect()
    }
}
