//! DEGIRO Account CSV format: columns, header aliases, numbers and dates.
//! Independent of the export's header language.

use std::str::FromStr;

use chrono::NaiveDate;

use crate::{Currency, Decimal, Error, Money, Result};

/// Canonical column order of a DEGIRO Account row (the order DEGIRO writes them).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Col {
    Date,
    Time,
    ValueDate,
    Product,
    Isin,
    Description,
    Fx,
    /// Headed "Mutatie"/"Change" but holds the currency of [`Col::Amount`].
    Currency,
    /// Unnamed column after [`Col::Currency`].
    Amount,
    /// Headed "Saldo"/"Balance" but holds the currency of [`Col::Balance`].
    BalanceCurrency,
    /// Unnamed column after [`Col::BalanceCurrency`].
    Balance,
    OrderId,
}

pub(super) const COLUMNS: usize = 12;

const CANONICAL: [Col; COLUMNS] = [
    Col::Date,
    Col::Time,
    Col::ValueDate,
    Col::Product,
    Col::Isin,
    Col::Description,
    Col::Fx,
    Col::Currency,
    Col::Amount,
    Col::BalanceCurrency,
    Col::Balance,
    Col::OrderId,
];

/// Header names per column, in every known export language (compared
/// case-insensitively). Add a language by adding its names here.
const HEADER_ALIASES: &[(Col, &[&str])] = &[
    (Col::Date, &["Datum", "Date"]),
    (Col::Time, &["Tijd", "Time"]),
    (Col::ValueDate, &["Valutadatum", "Value date"]),
    (Col::Product, &["Product"]),
    (Col::Isin, &["ISIN"]),
    (Col::Description, &["Omschrijving", "Description"]),
    (Col::Fx, &["FX"]),
    (Col::Currency, &["Mutatie", "Change"]),
    (Col::BalanceCurrency, &["Saldo", "Balance"]),
    (Col::OrderId, &["Order Id", "Order ID"]),
];

/// How the file's columns map onto [`CANONICAL`] order.
pub(super) enum HeaderMap {
    /// Every column recognised by name; `positions[c]` is the file column of canonical column `c`.
    Named { positions: [usize; COLUMNS] },
    /// Header language unknown: columns are taken by position.
    Positional,
}

impl HeaderMap {
    /// Maps a header row; `None` if it is not recognisable as DEGIRO Account columns at all.
    pub(super) fn from_header(header: &[String]) -> Option<Self> {
        if let Some(positions) = named_positions(header) {
            return Some(Self::Named { positions });
        }
        (header.len() == COLUMNS).then_some(Self::Positional)
    }

    /// Reorders a file row into canonical order.
    pub(super) fn canonical(&self, record: &[String]) -> Vec<String> {
        match self {
            Self::Named { positions } => positions.iter().map(|&p| record[p].clone()).collect(),
            Self::Positional => record.to_vec(),
        }
    }
}

fn named_positions(header: &[String]) -> Option<[usize; COLUMNS]> {
    let mut found: [Option<usize>; COLUMNS] = [None; COLUMNS];
    let mut previous = None;
    for (position, name) in header.iter().enumerate() {
        let name = name.trim();
        let col = if name.is_empty() {
            match previous {
                Some(Col::Currency) => Some(Col::Amount),
                Some(Col::BalanceCurrency) => Some(Col::Balance),
                _ => None,
            }
        } else {
            HEADER_ALIASES
                .iter()
                .find(|(_, names)| names.iter().any(|n| n.eq_ignore_ascii_case(name)))
                .map(|(col, _)| *col)
        };
        if let Some(col) = col {
            let slot = &mut found[col as usize];
            if slot.is_some() {
                return None;
            }
            *slot = Some(position);
        }
        previous = col;
    }
    let mut positions = [0; COLUMNS];
    for (i, slot) in found.iter().enumerate() {
        positions[i] = (*slot)?;
    }
    Some(positions)
}

/// Whether a header row names any DEGIRO Account column (in a known language).
pub(super) fn names_any_column(header: &[String]) -> bool {
    header.iter().any(|name| {
        HEADER_ALIASES
            .iter()
            .any(|(_, names)| names.iter().any(|n| n.eq_ignore_ascii_case(name.trim())))
    })
}

/// A `dd-mm-yyyy` date.
pub(super) fn parse_date(text: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(text.trim(), "%d-%m-%Y").ok()
}

/// A `HH:MM` time.
pub(super) fn is_time(text: &str) -> bool {
    chrono::NaiveTime::parse_from_str(text.trim(), "%H:%M").is_ok()
}

/// A DEGIRO number: decimal comma, optional dot thousands separators
/// (`-1234,56`, `2.096,13`, `45,5`, `120`).
pub(super) fn parse_number(text: &str) -> Option<Decimal> {
    let text = text.trim();
    if text.is_empty() || text.contains(['e', 'E']) {
        return None;
    }
    let (integer, fraction) = match text.split_once(',') {
        Some((i, f)) => (i, Some(f)),
        None => (text, None),
    };
    let integer = integer.replace('.', "");
    let normalised = match fraction {
        Some(f) => format!("{integer}.{f}"),
        None => integer,
    };
    Decimal::from_str(&normalised).ok()
}

/// One DEGIRO Account row, typed.
#[derive(Debug, Clone)]
pub(super) struct Row {
    pub booked_on: NaiveDate,
    pub time: String,
    pub value_date: NaiveDate,
    pub product: String,
    pub isin: String,
    pub description: String,
    /// FX rate on the foreign leg of a currency conversion.
    #[allow(dead_code)] // read by the Trade and Dividend groupings
    pub fx: Option<Decimal>,
    pub amount: Option<Money>,
    pub order_id: Option<String>,
}

impl Row {
    /// Types canonical cells; the error names what is wrong.
    pub(super) fn parse(cells: &[String]) -> Result<Self> {
        if cells.len() != COLUMNS {
            return Err(Error::Invalid(format!(
                "expected {COLUMNS} columns, found {}",
                cells.len()
            )));
        }
        let cell = |col: Col| cells[CANONICAL.iter().position(|c| *c == col).unwrap()].trim();
        let date = |col: Col| {
            parse_date(cell(col)).ok_or_else(|| {
                Error::Invalid(format!("\"{}\" is not a dd-mm-yyyy date", cell(col)))
            })
        };
        let number = |col: Col| -> Result<Option<Decimal>> {
            match cell(col) {
                "" => Ok(None),
                text => parse_number(text)
                    .map(Some)
                    .ok_or_else(|| Error::Invalid(format!("\"{text}\" is not a number"))),
            }
        };
        let booked_on = date(Col::Date)?;
        let value_date = if cell(Col::ValueDate).is_empty() {
            booked_on
        } else {
            date(Col::ValueDate)?
        };
        let amount = match (cell(Col::Currency), number(Col::Amount)?) {
            ("", None) => None,
            (currency, Some(amount)) if !currency.is_empty() => {
                Some(Money::new(amount, Currency::new(currency)?))
            }
            (currency, _) => {
                return Err(Error::Invalid(format!(
                    "amount \"{}\" and currency \"{currency}\" do not belong together",
                    cell(Col::Amount)
                )));
            }
        };
        let order_id = Some(cell(Col::OrderId).to_owned()).filter(|id| !id.is_empty());
        Ok(Self {
            booked_on,
            time: cell(Col::Time).to_owned(),
            value_date,
            product: cell(Col::Product).to_owned(),
            isin: cell(Col::Isin).to_owned(),
            description: cell(Col::Description).to_owned(),
            fx: number(Col::Fx)?,
            amount,
            order_id,
        })
    }
}
