//! Import: one export file into one Account, through a Broker Adapter.
//!
//! Preview and commit share one plan: detect the adapter, parse Raw Rows,
//! Fingerprint them, set aside rows the Account already has, and derive the
//! Account's Transactions from its stored plus new rows. Preview reports the
//! plan; commit writes it in one SQLite transaction (ADR 0002).

mod fingerprint;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use chrono::NaiveDate;
use rusqlite::{Transaction as SqlTransaction, params};
use serde::{Deserialize, Serialize};

use crate::accounts::{broker_name, check_new_account_name, free_account_name, insert_account};
use crate::adapter::{self, AdapterRow, BrokerAdapter, Detection, ParsedRow};
use crate::transactions;
use crate::{
    AccountId, DerivedTransaction, Error, InstrumentRef, Money, RawRowId, Result, Spectra,
    TransactionType,
};

/// An export file picked by the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportFile {
    /// File name without directories; stored with the Import.
    pub name: String,
    pub bytes: Vec<u8>,
}

impl ImportFile {
    pub fn new(name: impl Into<String>, bytes: Vec<u8>) -> Self {
        Self {
            name: name.into(),
            bytes,
        }
    }

    /// Reads the file at `path`.
    pub fn read(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let bytes = std::fs::read(path)
            .map_err(|e| Error::Invalid(format!("cannot read {}: {e}", path.display())))?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        Ok(Self { name, bytes })
    }
}

/// Where an Import goes: an existing Account, or a new Account that the
/// commit creates together with its first Import.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ImportTarget {
    Existing {
        account_id: AccountId,
    },
    /// Named by the user: `None` until then, which a preview allows (it
    /// suggests a name) but a commit refuses. A given name is checked by
    /// the preview too (non-blank, not taken).
    New {
        #[serde(default)]
        name: Option<String>,
    },
}

impl From<AccountId> for ImportTarget {
    fn from(account_id: AccountId) -> Self {
        Self::Existing { account_id }
    }
}

impl ImportTarget {
    /// The existing Account, if the target is one.
    pub fn account(&self) -> Option<AccountId> {
        match self {
            Self::Existing { account_id } => Some(*account_id),
            Self::New { .. } => None,
        }
    }
}

/// Identifier of an Import.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ImportId(pub i64);

/// What an Import did (commit) or would do (preview). Accounts for every row
/// of the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    /// Set once committed.
    pub import_id: Option<ImportId>,
    /// The Account the Import lands in; `None` while previewing into a new
    /// Account, which only the commit creates.
    pub account_id: Option<AccountId>,
    /// Previewing into a new Account: a free name for it, after the detected
    /// Broker (e.g. "DEGIRO", or "DEGIRO 2" when that is taken).
    pub suggested_account_name: Option<String>,
    pub broker: String,
    pub export_kind: String,
    pub file_name: String,
    /// Display names of the columns of [`ReportRow::cells`].
    pub columns: Vec<String>,
    pub total_rows: usize,
    pub new_rows: usize,
    /// Rows the Account already had from an earlier Import.
    pub duplicate_rows: usize,
    /// Booking-date range of the file's rows.
    pub first_date: Option<NaiveDate>,
    pub last_date: Option<NaiveDate>,
    /// Rows of the file per Transaction Type of the Transaction they land in;
    /// only non-zero counts, in [`TransactionType::ALL`] order.
    pub rows_by_type: Vec<TypeCount>,
    /// Unclassified Transactions involving rows of this file: the review
    /// list of the Import. An Override set on their rows' Fingerprints before
    /// commit applies to the committed rows.
    pub unclassified: Vec<ReportTransaction>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TypeCount {
    pub transaction_type: TransactionType,
    pub rows: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportTransaction {
    pub date: NaiveDate,
    pub instrument: Option<InstrumentRef>,
    pub amount: Option<Money>,
    pub description: String,
    /// The Transaction's Raw Rows, verbatim.
    pub rows: Vec<ReportRow>,
}

/// A Raw Row in an [`ImportReport`], stored or not yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportRow {
    pub fingerprint: String,
    pub cells: Vec<String>,
    pub override_type: Option<TransactionType>,
}

/// View model of a committed Import.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    pub id: ImportId,
    pub account_id: AccountId,
    pub broker: String,
    pub export_kind: String,
    pub file_name: String,
    /// UTC, `YYYY-MM-DD HH:MM:SS`.
    pub imported_at: String,
    /// Raw Rows this Import added.
    pub new_rows: usize,
}

/// View model of a stored Raw Row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RawRow {
    pub id: RawRowId,
    pub import_id: ImportId,
    pub account_id: AccountId,
    /// Source file name of the Import.
    pub file_name: String,
    /// 1-based position among the file's data rows.
    pub row_number: usize,
    /// Cell values as in the file, in the adapter's canonical column order.
    pub cells: Vec<String>,
    /// Display names of the columns of `cells`, from its Broker Adapter.
    pub columns: Vec<String>,
    pub fingerprint: String,
    /// The user's Transaction Type for this row, if any.
    pub override_type: Option<TransactionType>,
}

/// A Raw Row of the Account: already stored, or new in the file being imported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum RowKey {
    Stored(RawRowId),
    New(usize),
}

struct StoredRow {
    id: RawRowId,
    adapter: String,
    cells: Vec<String>,
    fingerprint: String,
}

struct Plan {
    /// The Account's rows before this Import.
    stored: Vec<StoredRow>,
    /// The Account's Overrides by Fingerprint.
    overrides: HashMap<String, TransactionType>,
    adapter: &'static dyn BrokerAdapter,
    export_kind: &'static str,
    warnings: Vec<String>,
    rows: Vec<ParsedRow>,
    fingerprints: Vec<String>,
    /// Per file row: the stored row it duplicates, if any.
    duplicate_of: Vec<Option<RawRowId>>,
    /// The Account's Transactions after this Import.
    derived: Vec<(DerivedTransaction, Vec<RowKey>)>,
}

/// Settings key of the rules that derived the stored Transactions.
const DERIVATION_RULES: &str = "derivation_rules";

impl Spectra {
    /// Reports what importing `file` into `target` would do. Writes nothing:
    /// a new Account's name, if given, is only checked (non-blank, not
    /// taken), and a free name after the detected Broker is suggested.
    pub fn preview_import(
        &self,
        target: impl Into<ImportTarget>,
        file: &ImportFile,
    ) -> Result<ImportReport> {
        let target = target.into();
        let plan = self.plan_import(&target, file)?;
        let mut report = report(&plan, file, target.account(), None);
        if let ImportTarget::New { .. } = target {
            report.suggested_account_name =
                Some(free_account_name(&self.conn, plan.adapter.broker())?);
        }
        Ok(report)
    }

    /// Imports `file` into `target`: stores its new Raw Rows and re-derives
    /// the Account's Transactions, all or nothing. A new Account is created,
    /// with its Broker, in the same SQLite transaction.
    pub fn commit_import(
        &self,
        target: impl Into<ImportTarget>,
        file: &ImportFile,
    ) -> Result<ImportReport> {
        let target = target.into();
        let plan = self.plan_import(&target, file)?;
        let tx = self.conn.unchecked_transaction()?;
        let account = match &target {
            ImportTarget::Existing { account_id } => *account_id,
            ImportTarget::New { name } => insert_account(&tx, name.as_deref().unwrap_or(""))?,
        };
        tx.execute(
            "INSERT INTO imports (account_id, adapter, export_kind, file_name) VALUES (?1, ?2, ?3, ?4)",
            params![account.0, plan.adapter.id(), plan.export_kind, file.name],
        )?;
        let import = ImportId(tx.last_insert_rowid());
        // The first Import fixes the Account's Broker (ADR 0007).
        tx.execute(
            "UPDATE accounts SET broker = ?1 WHERE id = ?2 AND broker IS NULL",
            params![plan.adapter.id(), account.0],
        )?;

        let mut new_ids = HashMap::new();
        {
            let mut insert = tx.prepare(
                "INSERT INTO raw_rows (import_id, account_id, row_number, booked_on, cells, fingerprint)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for (i, row) in plan.rows.iter().enumerate() {
                if plan.duplicate_of[i].is_some() {
                    continue;
                }
                insert.execute(params![
                    import.0,
                    account.0,
                    (i + 1) as i64,
                    row.booked_on.to_string(),
                    serde_json::to_string(&row.cells).expect("strings serialise"),
                    plan.fingerprints[i],
                ])?;
                new_ids.insert(i, RawRowId(tx.last_insert_rowid()));
            }
        }

        let resolved: Vec<_> = plan
            .derived
            .iter()
            .map(|(transaction, keys)| {
                let ids = keys
                    .iter()
                    .map(|key| match key {
                        RowKey::Stored(id) => *id,
                        RowKey::New(i) => new_ids[i],
                    })
                    .collect();
                (transaction.clone(), ids)
            })
            .collect();
        transactions::replace_transactions(&tx, account, &resolved)?;
        tx.commit()?;
        Ok(report(&plan, file, Some(account), Some(import)))
    }

    /// All Imports, newest first.
    pub fn list_imports(&self) -> Result<Vec<ImportSummary>> {
        let mut stmt = self.conn.prepare(
            "SELECT i.id, i.account_id, i.adapter, i.export_kind, i.file_name, i.imported_at,
                    (SELECT COUNT(*) FROM raw_rows r WHERE r.import_id = i.id)
             FROM imports i ORDER BY i.id DESC",
        )?;
        let imports = stmt
            .query_map([], |row| {
                let adapter: String = row.get(2)?;
                Ok(ImportSummary {
                    id: ImportId(row.get(0)?),
                    account_id: AccountId(row.get(1)?),
                    broker: broker_name(adapter),
                    export_kind: row.get(3)?,
                    file_name: row.get(4)?,
                    imported_at: row.get(5)?,
                    new_rows: row.get::<_, i64>(6)? as usize,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(imports)
    }

    /// The Raw Rows with the given ids (e.g. a Transaction's), ascending by id.
    /// Unknown ids are skipped.
    pub fn raw_rows(&self, ids: &[RawRowId]) -> Result<Vec<RawRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT r.id, r.import_id, r.account_id, i.file_name, r.row_number, r.cells, r.fingerprint,
                    i.adapter, o.transaction_type
             FROM raw_rows r JOIN imports i ON i.id = r.import_id
             LEFT JOIN overrides o ON o.account_id = r.account_id AND o.fingerprint = r.fingerprint
             WHERE r.id = ?1",
        )?;
        let mut ids = ids.to_vec();
        ids.sort();
        ids.dedup();
        let mut rows = Vec::with_capacity(ids.len());
        for id in ids {
            let row = stmt.query_row([id.0], |row| {
                Ok((
                    RawRowId(row.get(0)?),
                    ImportId(row.get(1)?),
                    AccountId(row.get(2)?),
                    row.get::<_, String>(3)?,
                    row.get::<_, i64>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, Option<String>>(8)?,
                ))
            });
            let (
                id,
                import_id,
                account_id,
                file_name,
                row_number,
                cells,
                fingerprint,
                adapter,
                override_type,
            ) = match row {
                Err(rusqlite::Error::QueryReturnedNoRows) => continue,
                row => row?,
            };
            rows.push(RawRow {
                id,
                import_id,
                account_id,
                file_name,
                row_number: row_number as usize,
                cells: parse_cells(&cells)?,
                columns: adapter::by_id(&adapter)
                    .map(|a| a.columns().iter().map(|&c| c.to_owned()).collect())
                    .unwrap_or_default(),
                fingerprint,
                override_type: override_type.map(|t| t.parse()).transpose()?,
            });
        }
        Ok(rows)
    }

    fn plan_import(&self, target: &ImportTarget, file: &ImportFile) -> Result<Plan> {
        // What the target already has: a new Account has nothing yet.
        let (account_broker_id, stored, overrides) = match target {
            ImportTarget::Existing { account_id } => (
                self.account_broker_id(*account_id)?
                    .map(|broker| (*account_id, broker)),
                self.stored_rows(*account_id)?,
                self.overrides(*account_id)?,
            ),
            ImportTarget::New { name } => {
                if let Some(name) = name {
                    check_new_account_name(&self.conn, name)?;
                }
                (None, Vec::new(), HashMap::new())
            }
        };
        let (adapter, _) = detect(file)?;
        if let Some((account_id, broker_id)) = account_broker_id
            && broker_id != adapter.id()
        {
            return Err(Error::BrokerMismatch {
                account: self.account_name(account_id)?,
                account_broker: broker_name(broker_id),
                file_broker: adapter.broker().to_owned(),
            });
        }
        let parsed = adapter.parse(file)?;
        let fingerprints = fingerprint::fingerprints(adapter.id(), &parsed.rows);

        let by_fingerprint: HashMap<&str, RawRowId> = stored
            .iter()
            .map(|row| (row.fingerprint.as_str(), row.id))
            .collect();
        let duplicate_of: Vec<_> = fingerprints
            .iter()
            .map(|f| by_fingerprint.get(f.as_str()).copied())
            .collect();

        let mut rows = account_rows(&stored);
        for (i, row) in parsed.rows.iter().enumerate() {
            if duplicate_of[i].is_none() {
                rows.push(AccountRow {
                    adapter: adapter.id(),
                    key: RowKey::New(i),
                    cells: &row.cells,
                    fingerprint: &fingerprints[i],
                });
            }
        }
        let derived = derive(&rows, &overrides)?;

        Ok(Plan {
            stored,
            overrides,
            adapter,
            export_kind: parsed.export_kind,
            warnings: parsed.warnings,
            rows: parsed.rows,
            fingerprints,
            duplicate_of,
            derived,
        })
    }

    /// Re-derives every Transaction of `account` from its Raw Rows and
    /// Overrides, e.g. after an Override or a Classification Rule changed.
    pub fn rederive(&self, account: AccountId) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        self.rederive_account(&tx, account)?;
        tx.commit()?;
        Ok(())
    }

    /// Re-derives every Account when the Transactions were derived by other
    /// rules than the Broker Adapters' current ones (an older or newer
    /// Spectra, or a database from before rules were versioned), then
    /// records the current rules. Run on open and after a restore.
    pub(crate) fn rederive_if_rules_changed(&self) -> Result<()> {
        let current = adapter::rules_versions();
        if self.setting(DERIVATION_RULES)?.as_deref() == Some(current.as_str()) {
            return Ok(());
        }
        let tx = self.conn.unchecked_transaction()?;
        for account in self.list_accounts()? {
            self.rederive_account(&tx, account.id)?;
        }
        self.set_setting(DERIVATION_RULES, Some(&current))?;
        tx.commit()?;
        Ok(())
    }

    /// [`Self::rederive`] inside the caller's SQLite transaction (which runs
    /// on this connection, so reads see its writes).
    pub(crate) fn rederive_account(
        &self,
        tx: &SqlTransaction<'_>,
        account: AccountId,
    ) -> Result<()> {
        let stored = self.stored_rows(account)?;
        let overrides = self.overrides(account)?;
        let derived = derive(&account_rows(&stored), &overrides)?;
        let resolved: Vec<_> = derived
            .into_iter()
            .map(|(transaction, keys)| {
                let ids = keys
                    .into_iter()
                    .map(|key| match key {
                        RowKey::Stored(id) => id,
                        RowKey::New(_) => unreachable!("no new rows when re-deriving"),
                    })
                    .collect();
                (transaction, ids)
            })
            .collect();
        transactions::replace_transactions(tx, account, &resolved)
    }

    /// The Account's Overrides by Fingerprint.
    fn overrides(&self, account: AccountId) -> Result<HashMap<String, TransactionType>> {
        let mut stmt = self
            .conn
            .prepare("SELECT fingerprint, transaction_type FROM overrides WHERE account_id = ?1")?;
        stmt.query_map([account.0], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .map(|row| {
            let (fingerprint, transaction_type) = row?;
            Ok((fingerprint, transaction_type.parse()?))
        })
        .collect()
    }

    fn stored_rows(&self, account: AccountId) -> Result<Vec<StoredRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT r.id, i.adapter, r.cells, r.fingerprint
             FROM raw_rows r JOIN imports i ON i.id = r.import_id
             WHERE r.account_id = ?1 ORDER BY r.id",
        )?;
        stmt.query_map([account.0], |row| {
            Ok((
                RawRowId(row.get(0)?),
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?
        .map(|row| {
            let (id, adapter, cells, fingerprint) = row?;
            Ok(StoredRow {
                id,
                adapter,
                cells: parse_cells(&cells)?,
                fingerprint,
            })
        })
        .collect()
    }
}

/// A Raw Row of an Account as input to derivation.
struct AccountRow<'a> {
    adapter: &'a str,
    key: RowKey,
    cells: &'a [String],
    fingerprint: &'a str,
}

fn account_rows(stored: &[StoredRow]) -> Vec<AccountRow<'_>> {
    stored
        .iter()
        .map(|row| AccountRow {
            adapter: &row.adapter,
            key: RowKey::Stored(row.id),
            cells: &row.cells,
            fingerprint: &row.fingerprint,
        })
        .collect()
}

/// Derives an Account's Transactions from all its rows, per Broker Adapter,
/// with each row's Override (by Fingerprint) applied. Sorted by date.
fn derive(
    rows: &[AccountRow<'_>],
    overrides: &HashMap<String, TransactionType>,
) -> Result<Vec<(DerivedTransaction, Vec<RowKey>)>> {
    let mut groups: BTreeMap<&str, Vec<&AccountRow<'_>>> = BTreeMap::new();
    for row in rows {
        groups.entry(row.adapter).or_default().push(row);
    }
    let mut derived = Vec::new();
    for (id, rows) in groups {
        let group_adapter = adapter::by_id(id)
            .ok_or_else(|| Error::Invalid(format!("no Broker Adapter \"{id}\"")))?;
        let adapter_rows: Vec<_> = rows
            .iter()
            .map(|row| AdapterRow {
                cells: row.cells,
                override_type: overrides.get(row.fingerprint).copied(),
            })
            .collect();
        for transaction in group_adapter.derive(&adapter_rows)? {
            let keys = transaction.rows.iter().map(|&i| rows[i].key).collect();
            derived.push((transaction, keys));
        }
    }
    derived.sort_by_key(|(t, _)| t.date);
    Ok(derived)
}

fn parse_cells(json: &str) -> Result<Vec<String>> {
    serde_json::from_str(json)
        .map_err(|e| Error::Invalid(format!("stored Raw Row is corrupt: {e}")))
}

/// The adapter that accepts `file`, consulting the registry in order.
fn detect(file: &ImportFile) -> Result<(&'static dyn BrokerAdapter, &'static str)> {
    for adapter in adapter::adapters() {
        match adapter.detect(file) {
            Detection::NotMine => continue,
            Detection::Accepted { export_kind } => return Ok((adapter, export_kind)),
            Detection::Rejected(reason) => return Err(Error::Invalid(reason)),
        }
    }
    Err(Error::Invalid(format!(
        "\"{}\" is not a supported broker export. Spectra imports DEGIRO's Account statement (CSV).",
        file.name
    )))
}

fn report(
    plan: &Plan,
    file: &ImportFile,
    account_id: Option<AccountId>,
    import_id: Option<ImportId>,
) -> ImportReport {
    let duplicated: HashSet<RawRowId> = plan.duplicate_of.iter().flatten().copied().collect();
    let mut type_of = HashMap::new();
    let mut file_transactions = Vec::new();
    for (transaction, keys) in &plan.derived {
        let mut in_file = false;
        for key in keys {
            type_of.insert(*key, transaction.transaction_type);
            in_file |= match key {
                RowKey::New(_) => true,
                RowKey::Stored(id) => duplicated.contains(id),
            };
        }
        if in_file {
            file_transactions.push((transaction, keys));
        }
    }

    let mut counts: BTreeMap<TransactionType, usize> = BTreeMap::new();
    for (i, duplicate) in plan.duplicate_of.iter().enumerate() {
        let key = duplicate.map_or(RowKey::New(i), RowKey::Stored);
        *counts.entry(type_of[&key]).or_default() += 1;
    }
    let dates = plan.rows.iter().map(|r| r.booked_on);
    let duplicate_rows = plan.duplicate_of.iter().filter(|d| d.is_some()).count();

    ImportReport {
        import_id,
        account_id,
        suggested_account_name: None,
        broker: plan.adapter.broker().to_owned(),
        export_kind: plan.export_kind.to_owned(),
        file_name: file.name.clone(),
        columns: plan
            .adapter
            .columns()
            .iter()
            .map(|&c| c.to_owned())
            .collect(),
        total_rows: plan.rows.len(),
        new_rows: plan.rows.len() - duplicate_rows,
        duplicate_rows,
        first_date: dates.clone().min(),
        last_date: dates.max(),
        rows_by_type: counts
            .into_iter()
            .map(|(transaction_type, rows)| TypeCount {
                transaction_type,
                rows,
            })
            .collect(),
        unclassified: file_transactions
            .into_iter()
            .filter(|(t, _)| t.transaction_type == TransactionType::Unclassified)
            .map(|(t, keys)| ReportTransaction {
                date: t.date,
                instrument: t.instrument.clone(),
                amount: t.amount,
                description: t.description.clone(),
                rows: keys.iter().map(|key| report_row(plan, key)).collect(),
            })
            .collect(),
        warnings: plan.warnings.clone(),
    }
}

fn report_row(plan: &Plan, key: &RowKey) -> ReportRow {
    let (cells, fingerprint) = match key {
        RowKey::New(i) => (&plan.rows[*i].cells, &plan.fingerprints[*i]),
        RowKey::Stored(id) => {
            let row = plan
                .stored
                .iter()
                .find(|row| row.id == *id)
                .expect("derived rows come from the plan");
            (&row.cells, &row.fingerprint)
        }
    };
    ReportRow {
        fingerprint: fingerprint.clone(),
        cells: cells.clone(),
        override_type: plan.overrides.get(fingerprint).copied(),
    }
}
