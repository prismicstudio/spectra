//! Derivation: DEGIRO Raw Rows to Transactions.
//!
//! Every row is parsed and classified (see `rules`), then put in a [`Pool`].
//! Each grouping rule in [`GROUPING_RULES`] runs in turn and takes the rows it
//! recognises out of the pool as Transactions. Whatever is left becomes one
//! single-row Transaction per row (`single_row`), so every row ends up in
//! exactly one Transaction.
//!
//! To add a grouping (Trades, Dividends, Corporate Actions, ...): write a
//! module here with `pub(super) fn group(pool: &mut Pool)` and add it to
//! [`GROUPING_RULES`] at the right position. Earlier rules get first pick.

mod corporate_action;
mod delisting;
mod dividend;
mod fx_conversion;
mod internal;
mod ipo;
mod overridden;
mod reversal;
mod single_row;
mod trade;
mod withdrawal;

use chrono::NaiveDate;

use super::format::Row;
use super::rules::{self, RowKind};
use crate::adapter::AdapterRow;
use crate::{
    DerivedTransaction, Error, InstrumentRef, Money, Result, TransactionDetails, TransactionType,
};

/// A grouping rule: takes the rows it recognises out of the pool.
type GroupingRule = fn(&mut Pool);

/// Grouping rules, in the order they get to claim rows.
const GROUPING_RULES: &[GroupingRule] = &[
    // Overrides win over every Classification Rule.
    overridden::group,
    withdrawal::group,
    internal::group,
    // IPO allocations take their product change before Corporate Actions
    // could pair its legs.
    ipo::group,
    corporate_action::group,
    // Delistings take their cash settlements before reversals could pair a
    // settlement with its own reversal.
    delisting::group,
    reversal::group,
    // Trades take FX pairs with an Order Id, so they run before Dividends
    // (which take the automatic ones that settle them); the rest are FX Conversions.
    trade::group,
    dividend::group,
    fx_conversion::group,
];

pub(super) fn derive(rows: &[AdapterRow<'_>]) -> Result<Vec<DerivedTransaction>> {
    let mut pool = Pool::new(rows)?;
    for rule in GROUPING_RULES {
        rule(&mut pool);
    }
    single_row::group(&mut pool);
    debug_assert!(
        pool.taken.iter().all(|t| *t),
        "every row is in a Transaction"
    );
    Ok(pool.transactions)
}

/// A parsed, classified row in the pool.
#[derive(Debug, Clone)]
pub(super) struct PoolRow {
    /// Index into the rows handed to the adapter; what Transactions refer to.
    pub index: usize,
    pub row: Row,
    pub kind: RowKind,
    pub override_type: Option<TransactionType>,
}

/// The rows not yet in a Transaction, and the Transactions made so far.
pub(super) struct Pool {
    rows: Vec<PoolRow>,
    taken: Vec<bool>,
    transactions: Vec<DerivedTransaction>,
}

impl Pool {
    fn new(rows: &[AdapterRow<'_>]) -> Result<Self> {
        let rows = rows
            .iter()
            .enumerate()
            .map(|(index, adapter_row)| {
                let row = Row::parse(adapter_row.cells)
                    .map_err(|e| Error::Invalid(format!("DEGIRO row {}: {e}", index + 1)))?;
                Ok(PoolRow {
                    index,
                    kind: rules::classify(&row.description),
                    row,
                    override_type: adapter_row.override_type,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            taken: vec![false; rows.len()],
            rows,
            transactions: Vec::new(),
        })
    }

    /// Rows not yet in a Transaction, in input order.
    pub fn open(&self) -> impl Iterator<Item = &PoolRow> {
        self.rows.iter().filter(|r| !self.taken[r.index])
    }

    /// Open rows of one kind, in input order.
    pub fn open_of(&self, kind: RowKind) -> Vec<PoolRow> {
        self.open().filter(|r| r.kind == kind).cloned().collect()
    }

    pub fn is_open(&self, index: usize) -> bool {
        !self.taken[index]
    }

    /// Takes `rows` out of the pool as one Transaction of `transaction_type`,
    /// with the defaults of [`Draft::new`]. The first row is the primary one.
    pub fn group(&mut self, transaction_type: TransactionType, rows: &[usize]) {
        let draft = Draft::new(self, transaction_type, rows);
        self.emit(draft);
    }

    /// Takes the draft's rows out of the pool as one Transaction.
    pub fn emit(&mut self, draft: Draft) {
        for &index in &draft.rows {
            assert!(
                !self.taken[index],
                "row {index} is already in a Transaction"
            );
            self.taken[index] = true;
        }
        self.transactions.push(DerivedTransaction {
            date: draft.date,
            transaction_type: draft.transaction_type,
            instrument: draft.instrument,
            amount: draft.amount,
            description: draft.description,
            details: draft.details,
            rows: draft.rows,
        });
    }

    pub fn row(&self, index: usize) -> &PoolRow {
        &self.rows[index]
    }
}

/// A Transaction about to be emitted; grouping rules adjust the defaults.
#[derive(Debug, Clone)]
pub(super) struct Draft {
    pub transaction_type: TransactionType,
    pub date: NaiveDate,
    pub instrument: Option<InstrumentRef>,
    pub amount: Option<Money>,
    pub description: String,
    pub details: TransactionDetails,
    pub rows: Vec<usize>,
}

impl Draft {
    /// Defaults: the primary (first) row's value date; the first real
    /// Instrument among the rows; the summed amount if all rows with an
    /// amount share one currency; the distinct descriptions.
    pub fn new(pool: &Pool, transaction_type: TransactionType, rows: &[usize]) -> Self {
        let rows_ref: Vec<&Row> = rows.iter().map(|&i| &pool.row(i).row).collect();
        let instrument = rows_ref
            .iter()
            .find(|r| is_isin(&r.isin))
            .map(|r| InstrumentRef {
                isin: r.isin.clone(),
                name: r.product.clone(),
            });
        let amounts: Vec<Money> = rows_ref.iter().filter_map(|r| r.amount).collect();
        let amount = match amounts.first() {
            Some(first) if amounts.iter().all(|m| m.currency == first.currency) => Some(
                Money::new(amounts.iter().map(|m| m.amount).sum(), first.currency),
            ),
            _ => None,
        };
        let mut descriptions: Vec<&str> = Vec::new();
        for row in &rows_ref {
            if !descriptions.contains(&row.description.as_str()) {
                descriptions.push(&row.description);
            }
        }
        Self {
            transaction_type,
            date: rows_ref[0].value_date,
            instrument,
            amount,
            description: descriptions.join(" · "),
            details: TransactionDetails::None,
            rows: rows.to_vec(),
        }
    }
}

/// Whether `text` is shaped like an ISIN (DEGIRO also puts pseudo-codes such
/// as `NLFLATEXACNT` in that column).
pub(super) fn is_isin(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 12
        && bytes[..2].iter().all(u8::is_ascii_uppercase)
        && bytes[2..11].iter().all(u8::is_ascii_alphanumeric)
        && bytes[11].is_ascii_digit()
}
