//! Overrides: the user's Transaction Type for Raw Rows, which wins over
//! Classification Rules (ADR 0002). Stored per Account by Fingerprint, never
//! on a Transaction; every change re-derives the Account's Transactions.

use rusqlite::params;

use crate::{AccountId, Error, RawRow, RawRowId, Result, Spectra, TransactionType};

impl Spectra {
    /// Sets `transaction_type` as the Override of the Account's rows with
    /// these Fingerprints and re-derives the Account. A Fingerprint need not
    /// be stored yet: an Override set during an Import's preview applies once
    /// the row is committed.
    pub fn set_override(
        &self,
        account: AccountId,
        fingerprints: &[String],
        transaction_type: TransactionType,
    ) -> Result<()> {
        if transaction_type == TransactionType::Unclassified {
            return Err(Error::Invalid(
                "an Override must be a Transaction Type other than Unclassified; clear it instead"
                    .into(),
            ));
        }
        self.write_overrides(account, fingerprints, Some(transaction_type))
    }

    /// Removes the Override of the Account's rows with these Fingerprints, so
    /// Classification Rules apply again, and re-derives the Account.
    pub fn clear_override(&self, account: AccountId, fingerprints: &[String]) -> Result<()> {
        self.write_overrides(account, fingerprints, None)
    }

    /// The review list: Raw Rows of Unclassified Transactions, of one Account
    /// or all, ascending by id.
    pub fn review_list(&self, account: Option<AccountId>) -> Result<Vec<RawRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT tr.raw_row_id FROM transaction_rows tr
             JOIN transactions t ON t.id = tr.transaction_id
             WHERE t.type = ?1 AND (?2 IS NULL OR t.account_id = ?2)",
        )?;
        let ids = stmt
            .query_map(
                params![TransactionType::Unclassified.as_str(), account.map(|a| a.0)],
                |row| Ok(RawRowId(row.get(0)?)),
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        self.raw_rows(&ids)
    }

    fn write_overrides(
        &self,
        account: AccountId,
        fingerprints: &[String],
        transaction_type: Option<TransactionType>,
    ) -> Result<()> {
        let exists: bool = self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM accounts WHERE id = ?1)",
            [account.0],
            |row| row.get(0),
        )?;
        if !exists {
            return Err(Error::NotFound("Account"));
        }
        let tx = self.conn.unchecked_transaction()?;
        {
            let mut upsert = tx.prepare(
                "INSERT INTO overrides (account_id, fingerprint, transaction_type) VALUES (?1, ?2, ?3)
                 ON CONFLICT (account_id, fingerprint) DO UPDATE SET transaction_type = excluded.transaction_type",
            )?;
            let mut delete =
                tx.prepare("DELETE FROM overrides WHERE account_id = ?1 AND fingerprint = ?2")?;
            for fingerprint in fingerprints {
                match transaction_type {
                    Some(t) => upsert.execute(params![account.0, fingerprint, t.as_str()])?,
                    None => delete.execute(params![account.0, fingerprint])?,
                };
            }
        }
        self.rederive_account(&tx, account)?;
        tx.commit()?;
        Ok(())
    }
}
