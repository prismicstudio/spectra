//! Accounts: one investor's account at one Broker.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::{Error, Result, Spectra, adapter};

/// Identifier of an [`Account`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AccountId(pub i64);

/// View model of an Account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: AccountId,
    pub name: String,
    /// Display name of the Account's Broker, set by its first Import and
    /// never changed after (ADR 0007). `None` until the first Import.
    pub broker: Option<String>,
}

impl Spectra {
    /// Creates an Account. Account names are trimmed, must not be blank and are unique ignoring case.
    pub fn create_account(&self, name: &str) -> Result<Account> {
        let id = insert_account(&self.conn, name)?;
        Ok(Account {
            id,
            name: name.trim().to_owned(),
            broker: None,
        })
    }

    /// Renames the Account `id`, following the same name rules as creating.
    pub fn rename_account(&self, id: AccountId, name: &str) -> Result<Account> {
        let name = account_name(name)?;
        let updated = self
            .conn
            .execute(
                "UPDATE accounts SET name = ?1 WHERE id = ?2",
                rusqlite::params![name, id.0],
            )
            .map_err(|e| name_conflict(e, name))?;
        if updated == 0 {
            return Err(Error::NotFound("Account"));
        }
        Ok(Account {
            id,
            name: name.to_owned(),
            broker: self.account_broker(id)?.map(broker_name),
        })
    }

    /// All Accounts, ordered by name.
    pub fn list_accounts(&self) -> Result<Vec<Account>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, broker FROM accounts ORDER BY name COLLATE NOCASE, id")?;
        let accounts = stmt
            .query_map([], |row| {
                Ok(Account {
                    id: AccountId(row.get(0)?),
                    name: row.get(1)?,
                    broker: row.get::<_, Option<String>>(2)?.map(broker_name),
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(accounts)
    }
}

impl Spectra {
    /// The Broker Adapter id stored on the Account `id`, if it has one yet.
    pub(crate) fn account_broker(&self, id: AccountId) -> Result<Option<String>> {
        use rusqlite::OptionalExtension;
        self.conn
            .query_row("SELECT broker FROM accounts WHERE id = ?1", [id.0], |row| {
                row.get(0)
            })
            .optional()?
            .ok_or(Error::NotFound("Account"))
    }
}

/// Display name of the Broker whose adapter id is `id`; the id itself when no
/// shipped adapter has it.
pub(crate) fn broker_name(id: String) -> String {
    adapter::by_id(&id).map_or(id, |a| a.broker().to_owned())
}

/// Inserts an Account named `name` (by the rules of
/// [`Spectra::create_account`]) on `conn`, which may be inside a transaction.
pub(crate) fn insert_account(conn: &Connection, name: &str) -> Result<AccountId> {
    let name = account_name(name)?;
    conn.execute("INSERT INTO accounts (name) VALUES (?1)", [name])
        .map_err(|e| name_conflict(e, name))?;
    Ok(AccountId(conn.last_insert_rowid()))
}

/// Checks, without writing, that an Account named `name` could be created.
pub(crate) fn check_new_account_name(conn: &Connection, name: &str) -> Result<()> {
    let name = account_name(name)?;
    let taken: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM accounts WHERE name = ?1)",
        [name],
        |row| row.get(0),
    )?;
    if taken {
        return Err(taken_name(name));
    }
    Ok(())
}

fn account_name(name: &str) -> Result<&str> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::Invalid("Account name must not be blank".into()));
    }
    Ok(name)
}

fn name_conflict(error: rusqlite::Error, name: &str) -> Error {
    if error.sqlite_error_code() == Some(rusqlite::ErrorCode::ConstraintViolation) {
        taken_name(name)
    } else {
        error.into()
    }
}

fn taken_name(name: &str) -> Error {
    Error::Conflict(format!("an Account named \"{name}\" already exists"))
}
