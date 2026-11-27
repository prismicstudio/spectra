//! Sector tags: free text the user puts on an Instrument (keyed by ISIN),
//! never touched by a market-data refresh.

use rusqlite::{OptionalExtension, params};

use crate::{Result, Spectra};

impl Spectra {
    /// Tags the Instrument with a sector; `None` or blank text removes the tag.
    pub fn set_sector(&self, isin: &str, sector: Option<&str>) -> Result<()> {
        match sector.map(str::trim).filter(|s| !s.is_empty()) {
            Some(sector) => self.conn.execute(
                "INSERT INTO instrument_tags (isin, sector) VALUES (?1, ?2)
                 ON CONFLICT (isin) DO UPDATE SET sector = excluded.sector",
                params![isin, sector],
            )?,
            None => self
                .conn
                .execute("DELETE FROM instrument_tags WHERE isin = ?1", [isin])?,
        };
        Ok(())
    }

    /// Every sector tag in use, alphabetically: suggestions for a new tag.
    pub fn sectors(&self) -> Result<Vec<String>> {
        let mut statement = self.conn.prepare(
            "SELECT DISTINCT sector FROM instrument_tags ORDER BY sector COLLATE NOCASE, sector",
        )?;
        let sectors = statement
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<Vec<String>>>()?;
        Ok(sectors)
    }

    /// The sector tag of the first of `isins` that has one (a Holding's
    /// current ISIN, then the ISINs it had before).
    pub(crate) fn sector_of(&self, isins: &[&str]) -> Result<Option<String>> {
        let mut statement = self
            .conn
            .prepare_cached("SELECT sector FROM instrument_tags WHERE isin = ?1")?;
        for isin in isins {
            if let Some(sector) = statement.query_row([isin], |r| r.get(0)).optional()? {
                return Ok(Some(sector));
            }
        }
        Ok(None)
    }
}
