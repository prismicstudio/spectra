//! The DEGIRO Broker Adapter: reads the Account statement CSV (`Account.csv`)
//! in any header language.

mod derive;
mod format;
mod rules;

use crate::adapter::{AdapterRow, BrokerAdapter, Detection, ParsedFile, ParsedRow};
use crate::import::ImportFile;
use crate::{DerivedTransaction, Error, Result};

use format::{COLUMNS, HeaderMap, Row};

pub(crate) const EXPORT_HELP: &str = "In DEGIRO, open Inbox → Account statement (Rekeningoverzicht), \
choose a start date before your first deposit and today as end date, and export as CSV.";

const ACCOUNT_EXPORT: &str = "Account";

pub struct Degiro;

/// Display names of the canonical columns (see `format::CANONICAL`).
const COLUMN_NAMES: [&str; COLUMNS] = [
    "Date",
    "Time",
    "Value date",
    "Product",
    "ISIN",
    "Description",
    "FX",
    "Currency",
    "Amount",
    "Balance currency",
    "Balance",
    "Order Id",
];

/// Header cells that only DEGIRO's Portfolio export has.
const PORTFOLIO_HEADERS: &[&str] = &["Symbool/ISIN", "Symbol/ISIN", "Slotkoers", "Closing"];
/// Header cells that only DEGIRO's Transactions export has.
const TRANSACTIONS_HEADERS: &[&str] = &[
    "Aantal",
    "Quantity",
    "Koers",
    "Price",
    "Wisselkoers",
    "Exchange rate",
    "Uitvoeringsplaats",
    "Venue",
    "Beurs",
    "Reference exchange",
];

impl BrokerAdapter for Degiro {
    fn id(&self) -> &'static str {
        "degiro"
    }

    fn broker(&self) -> &'static str {
        "DEGIRO"
    }

    fn rules_version(&self) -> u32 {
        2
    }

    fn columns(&self) -> &'static [&'static str] {
        &COLUMN_NAMES
    }

    fn detect(&self, file: &ImportFile) -> Detection {
        let Ok(records) = records(file) else {
            return Detection::NotMine;
        };
        let Some(header) = records.first() else {
            return Detection::NotMine;
        };
        let has = |names: &[&str]| {
            header
                .iter()
                .any(|cell| names.iter().any(|n| n.eq_ignore_ascii_case(cell.trim())))
        };
        if has(PORTFOLIO_HEADERS) {
            return Detection::Rejected(format!(
                "This is DEGIRO's Portfolio export, which only lists current positions. \
                 Spectra needs the Account statement. {EXPORT_HELP}"
            ));
        }
        if has(TRANSACTIONS_HEADERS) {
            return Detection::Rejected(format!(
                "This is DEGIRO's Transactions export, which lacks dividends, deposits and fees. \
                 Spectra needs the Account statement. {EXPORT_HELP}"
            ));
        }
        match HeaderMap::from_header(header) {
            Some(HeaderMap::Named { .. }) => Detection::Accepted {
                export_kind: ACCOUNT_EXPORT,
            },
            // Unknown header language: accept only if the data looks like an Account statement.
            Some(HeaderMap::Positional) if looks_like_account_rows(&records[1..]) => {
                Detection::Accepted {
                    export_kind: ACCOUNT_EXPORT,
                }
            }
            _ if format::names_any_column(header) => Detection::Rejected(format!(
                "This looks like a DEGIRO export, but not the Account statement Spectra reads. \
                 {EXPORT_HELP}"
            )),
            _ => Detection::NotMine,
        }
    }

    fn parse(&self, file: &ImportFile) -> Result<ParsedFile> {
        let records = records(file)?;
        let (header, data) = records
            .split_first()
            .ok_or_else(|| Error::Invalid("the file is empty".into()))?;
        let map = HeaderMap::from_header(header).ok_or_else(|| {
            Error::Invalid("the header row is not a DEGIRO Account statement header".into())
        })?;
        let mut warnings = Vec::new();
        if matches!(map, HeaderMap::Positional) {
            warnings.push(
                "The column headers are in a language Spectra does not know; columns were read by \
                 position. Please check the result."
                    .to_owned(),
            );
        }
        let rows = data
            .iter()
            .enumerate()
            .map(|(i, record)| {
                let line = i + 2;
                if record.len() != COLUMNS {
                    return Err(Error::Invalid(format!(
                        "line {line}: expected {COLUMNS} columns, found {}",
                        record.len()
                    )));
                }
                let cells = map.canonical(record);
                let row =
                    Row::parse(&cells).map_err(|e| Error::Invalid(format!("line {line}: {e}")))?;
                Ok(ParsedRow {
                    cells,
                    booked_on: row.booked_on,
                })
            })
            .collect::<Result<_>>()?;
        Ok(ParsedFile {
            export_kind: ACCOUNT_EXPORT,
            rows,
            warnings,
        })
    }

    fn derive(&self, rows: &[AdapterRow<'_>]) -> Result<Vec<DerivedTransaction>> {
        derive::derive(rows)
    }
}

/// All non-blank CSV records of the file (header first).
fn records(file: &ImportFile) -> Result<Vec<Vec<String>>> {
    let text = std::str::from_utf8(&file.bytes)
        .map_err(|_| Error::Invalid("the file is not UTF-8 text".into()))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(text.as_bytes());
    let mut records = Vec::new();
    for record in reader.records() {
        let record = record.map_err(|e| Error::Invalid(format!("not a valid CSV file: {e}")))?;
        if record.iter().all(|cell| cell.trim().is_empty()) {
            continue;
        }
        records.push(record.iter().map(str::to_owned).collect());
    }
    Ok(records)
}

fn looks_like_account_rows(rows: &[Vec<String>]) -> bool {
    rows.first().is_some_and(|row| {
        row.len() == COLUMNS
            && format::parse_date(&row[0]).is_some()
            && format::is_time(&row[1])
            && format::parse_date(&row[2]).is_some()
    })
}
