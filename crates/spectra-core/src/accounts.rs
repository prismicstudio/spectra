//! Accounts: one investor's account at one Broker.

use serde::{Deserialize, Serialize};

use crate::{Error, Result, Spectra};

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
}

impl Spectra {
    /// Creates an Account. Account names are trimmed, must not be blank and are unique ignoring case.
    pub fn create_account(&self, name: &str) -> Result<Account> {
        let name = account_name(name)?;
        self.conn
            .execute("INSERT INTO accounts (name) VALUES (?1)", [name])
            .map_err(|e| name_conflict(e, name))?;
        Ok(Account {
            id: AccountId(self.conn.last_insert_rowid()),
            name: name.to_owned(),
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
        })
    }

    /// All Accounts, ordered by name.
    pub fn list_accounts(&self) -> Result<Vec<Account>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name FROM accounts ORDER BY name COLLATE NOCASE, id")?;
        let accounts = stmt
            .query_map([], |row| {
                Ok(Account {
                    id: AccountId(row.get(0)?),
                    name: row.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(accounts)
    }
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
        Error::Conflict(format!("an Account named \"{name}\" already exists"))
    } else {
        error.into()
    }
}
