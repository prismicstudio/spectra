//! The ledger: Transactions derived from Raw Rows (ADR 0002).
//!
//! Transactions are disposable. [`Spectra::rederive`] rebuilds an Account's
//! Transactions from its Raw Rows with the Broker Adapter that imported them;
//! nothing here is ever edited by the user.

use std::collections::HashMap;
use std::fmt;
use std::str::FromStr;

use chrono::NaiveDate;
use rusqlite::{Transaction as SqlTransaction, params};
use serde::{Deserialize, Serialize};

use crate::{AccountId, Currency, Decimal, Error, Money, Result, Spectra};

/// Identifier of a [`Transaction`]. Not stable across re-derivation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TransactionId(pub i64);

/// Identifier of a stored Raw Row. Stable for the life of its Import.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RawRowId(pub i64);

/// The kind of a Transaction (see GLOSSARY.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TransactionType {
    Buy,
    Sell,
    Dividend,
    DividendTax,
    Fee,
    Deposit,
    Withdrawal,
    Interest,
    FxConversion,
    CorporateAction,
    Internal,
    Unclassified,
}

impl TransactionType {
    /// Every type, in display order.
    pub const ALL: [Self; 12] = [
        Self::Buy,
        Self::Sell,
        Self::Dividend,
        Self::DividendTax,
        Self::Fee,
        Self::Deposit,
        Self::Withdrawal,
        Self::Interest,
        Self::FxConversion,
        Self::CorporateAction,
        Self::Internal,
        Self::Unclassified,
    ];

    /// The persisted (and serialised) name, e.g. `fxConversion`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Buy => "buy",
            Self::Sell => "sell",
            Self::Dividend => "dividend",
            Self::DividendTax => "dividendTax",
            Self::Fee => "fee",
            Self::Deposit => "deposit",
            Self::Withdrawal => "withdrawal",
            Self::Interest => "interest",
            Self::FxConversion => "fxConversion",
            Self::CorporateAction => "corporateAction",
            Self::Internal => "internal",
            Self::Unclassified => "unclassified",
        }
    }
}

impl fmt::Display for TransactionType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for TransactionType {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|t| t.as_str() == s)
            .ok_or_else(|| Error::Invalid(format!("unknown Transaction Type \"{s}\"")))
    }
}

/// The Instrument a Transaction concerns, as named by the broker.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstrumentRef {
    pub isin: String,
    pub name: String,
}

/// Typed fields per Transaction Type. Grouping rules that produce richer
/// Transactions (Trades, Dividends, Corporate Actions) add a variant here,
/// holding a struct defined next to the rule that builds it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TransactionDetails {
    /// Nothing beyond date, amount and Instrument.
    #[default]
    None,
    Dividend(Dividend),
    FxConversion(FxConversion),
    /// A Buy or Sell.
    Trade(crate::Trade),
    /// A split, reverse split or ISIN change.
    CorporateAction(crate::CorporateAction),
}

/// An exchange of one currency for another outside any Trade or Dividend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FxConversion {
    /// What left the Account; positive.
    pub sold: Money,
    pub bought: Money,
    /// As the broker quotes it: units of the foreign currency per base unit.
    #[serde(with = "crate::money::optional_decimal")]
    pub rate: Option<Decimal>,
}

/// A Dividend: Gross Dividend, Withholding Tax and Net Dividend in the
/// currency it was paid in, plus the Net Dividend as settled into another
/// currency when the broker converted it automatically.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Dividend {
    pub gross: Money,
    /// Withheld at source; positive, in the dividend's currency.
    pub withholding_tax: Money,
    pub net: Money,
    /// The Net Dividend after automatic conversion (e.g. USD to EUR).
    pub settled: Option<Money>,
}

/// View model of a Transaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Transaction {
    pub id: TransactionId,
    pub account_id: AccountId,
    /// Value date where the broker gives one, else booking date.
    pub date: NaiveDate,
    pub transaction_type: TransactionType,
    pub instrument: Option<InstrumentRef>,
    /// Net cash effect, when it is in a single currency.
    pub amount: Option<Money>,
    /// The broker's own description(s), for display and review.
    pub description: String,
    pub details: TransactionDetails,
    /// The Raw Rows this Transaction was derived from, ascending.
    pub raw_row_ids: Vec<RawRowId>,
}

/// Filter for [`Spectra::list_transactions`]. Empty means the whole ledger,
/// which leaves out Internal Transactions unless they are asked for by type.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TransactionQuery {
    pub account: Option<AccountId>,
    /// Earliest date, inclusive.
    pub from: Option<NaiveDate>,
    /// Latest date, inclusive.
    pub to: Option<NaiveDate>,
    /// Only these Transaction Types; empty means every type but Internal.
    pub types: Vec<TransactionType>,
    /// Only Transactions of the Instrument with this ISIN.
    pub isin: Option<String>,
}

/// A Transaction as a Broker Adapter derives it, before it is stored.
/// `rows` index into the slice of rows the adapter was given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DerivedTransaction {
    pub date: NaiveDate,
    pub transaction_type: TransactionType,
    pub instrument: Option<InstrumentRef>,
    pub amount: Option<Money>,
    pub description: String,
    pub details: TransactionDetails,
    pub rows: Vec<usize>,
}

impl Spectra {
    /// Transactions matching `query`, newest first. Internal Transactions
    /// (the broker moving money between its own accounts) are not part of
    /// the ledger and only listed when `query.types` names them.
    pub fn list_transactions(&self, query: &TransactionQuery) -> Result<Vec<Transaction>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, account_id, date, type, isin, instrument_name, amount, currency,
                    description, details
             FROM transactions
             WHERE (?1 IS NULL OR account_id = ?1)
               AND (?2 IS NULL OR date >= ?2)
               AND (?3 IS NULL OR date <= ?3)
               AND (?4 IS NULL OR isin = ?4)
               AND (?5 IS NULL AND type <> 'internal'
                    OR type IN (SELECT value FROM json_each(?5)))
             ORDER BY date DESC, id DESC",
        )?;
        let types = (!query.types.is_empty())
            .then(|| serde_json::to_string(&query.types))
            .transpose()
            .map_err(corrupt)?;
        let filter = params![
            query.account.map(|a| a.0),
            query.from.map(|d| d.to_string()),
            query.to.map(|d| d.to_string()),
            query.isin,
            types,
        ];
        let mut transactions = stmt
            .query_map(filter, |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Option<String>>(4)?,
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, Option<String>>(6)?,
                    row.get::<_, Option<String>>(7)?,
                    row.get::<_, String>(8)?,
                    row.get::<_, String>(9)?,
                ))
            })?
            .map(|row| {
                let (id, account, date, kind, isin, name, amount, currency, description, details) =
                    row?;
                Ok(Transaction {
                    id: TransactionId(id),
                    account_id: AccountId(account),
                    date: parse_iso_date(&date)?,
                    transaction_type: kind.parse()?,
                    instrument: isin.map(|isin| InstrumentRef {
                        isin,
                        name: name.unwrap_or_default(),
                    }),
                    amount: match (amount, currency) {
                        (Some(amount), Some(currency)) => Some(Money::new(
                            Decimal::from_str(&amount).map_err(corrupt)?,
                            Currency::new(&currency)?,
                        )),
                        _ => None,
                    },
                    description,
                    details: serde_json::from_str(&details).map_err(corrupt)?,
                    raw_row_ids: Vec::new(),
                })
            })
            .collect::<Result<Vec<_>>>()?;

        let mut rows: HashMap<i64, Vec<RawRowId>> = HashMap::new();
        let mut stmt = self.conn.prepare(
            "SELECT tr.transaction_id, tr.raw_row_id FROM transaction_rows tr
             JOIN transactions t ON t.id = tr.transaction_id
             WHERE ?1 IS NULL OR t.account_id = ?1
             ORDER BY tr.raw_row_id",
        )?;
        let pairs = stmt.query_map([query.account.map(|a| a.0)], |row| {
            Ok((row.get::<_, i64>(0)?, RawRowId(row.get(1)?)))
        })?;
        for pair in pairs {
            let (transaction, raw_row) = pair?;
            rows.entry(transaction).or_default().push(raw_row);
        }
        for transaction in &mut transactions {
            transaction.raw_row_ids = rows.remove(&transaction.id.0).unwrap_or_default();
        }
        Ok(transactions)
    }
}

/// Replaces every Transaction of `account` with `derived`, whose `rows`
/// are resolved through `row_ids`.
pub(crate) fn replace_transactions(
    tx: &SqlTransaction<'_>,
    account: AccountId,
    derived: &[(DerivedTransaction, Vec<RawRowId>)],
) -> Result<()> {
    tx.execute(
        "DELETE FROM transactions WHERE account_id = ?1",
        [account.0],
    )?;
    let mut insert = tx.prepare(
        "INSERT INTO transactions
            (account_id, date, type, isin, instrument_name, amount, currency, description, details)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
    )?;
    let mut link =
        tx.prepare("INSERT INTO transaction_rows (transaction_id, raw_row_id) VALUES (?1, ?2)")?;
    for (transaction, raw_rows) in derived {
        insert.execute(params![
            account.0,
            transaction.date.to_string(),
            transaction.transaction_type.as_str(),
            transaction.instrument.as_ref().map(|i| &i.isin),
            transaction.instrument.as_ref().map(|i| &i.name),
            transaction.amount.map(|m| m.amount.to_string()),
            transaction.amount.map(|m| m.currency.to_string()),
            transaction.description,
            serde_json::to_string(&transaction.details).map_err(corrupt)?,
        ])?;
        let id = tx.last_insert_rowid();
        for raw_row in raw_rows {
            link.execute(params![id, raw_row.0])?;
        }
    }
    Ok(())
}

pub(crate) fn parse_iso_date(date: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(date, "%Y-%m-%d").map_err(corrupt)
}

fn corrupt(error: impl fmt::Display) -> Error {
    Error::Invalid(format!("stored data is corrupt: {error}"))
}
