//! Data management: the user owns their database file. Back it up, restore
//! it, and delete Imports, Accounts or everything.

use std::path::{Path, PathBuf};

use rusqlite::backup::{Backup, StepResult};
use rusqlite::{Connection, MAIN_DB, OptionalExtension};

use crate::migrations::{self, CORE, CORE_NAMESPACE};
use crate::{AccountId, Error, ImportId, Result, Spectra};

impl Spectra {
    /// The database file, or `None` for an in-memory database.
    pub fn database_path(&self) -> Option<PathBuf> {
        self.conn
            .path()
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
    }

    /// Writes a consistent copy of the database to `path`, replacing any file
    /// there. Safe while the database is open and in use.
    pub fn backup_to(&self, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        let cannot_write = |e: &dyn std::fmt::Display| {
            Error::Invalid(format!("cannot write {}: {e}", path.display()))
        };
        // VACUUM INTO refuses to overwrite, and a half-written backup must never
        // replace a good one: write next to the target, then rename over it.
        let file_name = path
            .file_name()
            .ok_or_else(|| cannot_write(&"not a file path"))?;
        let staging = path.with_file_name(format!(".{}.partial", file_name.to_string_lossy()));
        let _ = std::fs::remove_file(&staging);
        let written = self
            .conn
            .execute("VACUUM INTO ?1", [staging.to_string_lossy()])
            .map_err(|e| cannot_write(&e))
            .and_then(|_| std::fs::rename(&staging, path).map_err(|e| cannot_write(&e)));
        if written.is_err() {
            let _ = std::fs::remove_file(&staging);
        }
        written
    }

    /// Replaces all current data with the backup at `path`, after checking it
    /// is an intact Spectra database no newer than this version, and migrating
    /// it if it is older. On any error the current data is left untouched.
    pub fn restore_from(&mut self, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        if !path.is_file() {
            return Err(Error::Invalid(format!("cannot read {}", path.display())));
        }
        let not_a_backup = |detail: &dyn std::fmt::Display| {
            Error::Invalid(format!(
                "{} is not a Spectra backup ({detail})",
                path.display()
            ))
        };

        // Stage the backup in memory, so validating and migrating never touch
        // the file the user picked or the current data.
        let mut staging = Connection::open_in_memory()?;
        staging
            .restore(MAIN_DB, path, None::<fn(rusqlite::backup::Progress)>)
            .map_err(|e| not_a_backup(&e))?;
        let integrity: String = staging
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .map_err(|e| not_a_backup(&e))?;
        if integrity != "ok" {
            return Err(not_a_backup(&integrity));
        }
        let version: Option<u32> = staging
            .query_row(
                "SELECT MAX(version) FROM schema_migrations WHERE namespace = ?1",
                [CORE_NAMESPACE],
                |row| row.get(0),
            )
            .map_err(|e| not_a_backup(&e))?;
        let version = version.ok_or_else(|| not_a_backup(&"it has no Spectra schema"))?;
        let latest = CORE.last().map_or(0, |m| m.version);
        if version > latest {
            return Err(Error::Invalid(format!(
                "{} was made by a newer version of Spectra; update Spectra to restore it",
                path.display()
            )));
        }
        staging.pragma_update(None, "foreign_keys", true)?;
        migrations::apply(&mut staging, CORE_NAMESPACE, CORE)?;
        crate::extension::migrate(&mut staging, &self.extensions)?;

        // One step copies every page in a single write transaction.
        match Backup::new(&staging, &mut self.conn)?.step(-1)? {
            StepResult::Done => {}
            _ => {
                return Err(Error::Conflict(
                    "the database is busy; try restoring again".into(),
                ));
            }
        }
        crate::overrides::drop_pending_overrides(&self.conn, None)?;
        self.rederive_if_rules_changed()?;
        self.rebuild_providers()
    }

    /// Deletes the Import `id` with its Raw Rows, and re-derives its Account's
    /// Transactions from the Raw Rows that remain.
    ///
    /// Transaction links go with the deleted Raw Rows via `ON DELETE CASCADE`;
    /// their Overrides (keyed by Fingerprint) are deleted explicitly.
    pub fn delete_import(&self, id: ImportId) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        let account: Option<i64> = tx
            .query_row(
                "SELECT account_id FROM imports WHERE id = ?1",
                [id.0],
                |row| row.get(0),
            )
            .optional()?;
        let account = AccountId(account.ok_or(Error::NotFound("Import"))?);
        // Overrides are keyed by Fingerprint (no foreign key), so remove the
        // ones on this Import's Raw Rows explicitly.
        tx.execute(
            "DELETE FROM overrides WHERE account_id = ?1
               AND fingerprint IN (SELECT fingerprint FROM raw_rows WHERE import_id = ?2)",
            [account.0, id.0],
        )?;
        tx.execute("DELETE FROM raw_rows WHERE import_id = ?1", [id.0])?;
        tx.execute("DELETE FROM imports WHERE id = ?1", [id.0])?;
        self.rederive_account(&tx, account)?;
        tx.commit()?;
        Ok(())
    }

    /// Deletes the Account `id` with everything in it: Imports, Raw Rows,
    /// Transactions (and whatever cascades from those).
    pub fn delete_account(&self, id: AccountId) -> Result<()> {
        let deleted = self
            .conn
            .execute("DELETE FROM accounts WHERE id = ?1", [id.0])?;
        if deleted == 0 {
            return Err(Error::NotFound("Account"));
        }
        Ok(())
    }

    /// Empties every table, keeping the schema, so the app starts over as on
    /// first launch (market-data settings included, so providers are rebuilt).
    pub fn delete_all_data(&mut self) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        // Foreign keys are checked at commit, when every table is empty.
        tx.pragma_update(None, "defer_foreign_keys", true)?;
        let tables = tx
            .prepare(
                "SELECT name FROM sqlite_schema
                 WHERE type = 'table' AND name NOT LIKE 'sqlite_%' AND name <> 'schema_migrations'",
            )?
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for table in tables {
            tx.execute(
                &format!("DELETE FROM \"{}\"", table.replace('"', "\"\"")),
                [],
            )?;
        }
        tx.commit()?;
        self.rebuild_providers()
    }
}
