//! Spectra's domain core.
//!
//! Everything goes through the [`Spectra`] facade: open it on a SQLite file (or in
//! memory for tests) and call its operations, which return serialisable view
//! models. This crate has no Tauri dependency (ADR 0001).

mod accounts;
pub mod adapter;
mod allocation;
mod brokers;
mod corporate_actions;
mod data;
mod dividends;
mod error;
pub mod extension;
mod holding_detail;
mod holdings;
mod import;
pub mod market;
pub mod migrations;
mod money;
mod overrides;
mod portfolio;
mod sectors;
mod settings;
mod trades;
mod transactions;

use std::path::Path;

use rusqlite::Connection;

pub use accounts::{Account, AccountId};
pub use allocation::{Allocation, AllocationDimension, AllocationQuery, AllocationSlice};
/// The test-only Broker Adapter, for the core's own integration tests.
#[cfg(feature = "test-broker")]
#[doc(hidden)]
pub use brokers::test_broker;
pub use chrono::NaiveDate;
pub use corporate_actions::{CorporateAction, CorporateActionLeg};
pub use dividends::{
    BaseDividendAmounts, DividendAmounts, DividendPeriod, DividendQuery, DividendSummary,
    InstrumentDividends, YieldOnCost,
};
pub use error::{Error, Result};
pub use extension::Extension;
pub use holding_detail::{HoldingDetail, HoldingDetailQuery, HoldingDividend};
pub use holdings::{Holding, HoldingCost, HoldingQuery};
pub use import::{
    ImportFile, ImportId, ImportReport, ImportSummary, ImportTarget, RawRow, ReportRow,
    ReportTransaction, TypeCount,
};
pub use money::{Currency, Money};
pub use portfolio::{
    CashBalance, PortfolioQuery, PortfolioSummary, TotalReturn, ValueHistory, ValuePoint,
};
pub use rusqlite;
pub use rust_decimal::Decimal;
pub use settings::Settings;
pub use trades::{Trade, TradeSide};
pub use transactions::{
    DerivedTransaction, Dividend, FxConversion, InstrumentRef, RawRowId, Transaction,
    TransactionDetails, TransactionId, TransactionQuery, TransactionType,
};

/// The core facade: the single entry point for every domain operation.
pub struct Spectra {
    conn: Connection,
    providers: std::sync::Arc<market::Providers>,
    /// What [`Spectra::configure_providers`] builds providers on; `None`
    /// keeps the providers as given (tests).
    http: Option<std::sync::Arc<dyn market::HttpClient>>,
    extensions: Vec<Box<dyn Extension>>,
}

impl Spectra {
    /// Opens (creating if needed) the database file at `path` and migrates it.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::open_with(path, Vec::new())
    }

    /// Opens a fresh, private in-memory database. Used by tests.
    pub fn open_in_memory() -> Result<Self> {
        Self::open_in_memory_with(Vec::new())
    }

    /// [`Spectra::open`] with `extensions` registered: their migrations are
    /// applied after the core's (ADR 0005).
    pub fn open_with(path: impl AsRef<Path>, extensions: Vec<Box<dyn Extension>>) -> Result<Self> {
        extension::validate(&extensions)?;
        Self::from_connection(Connection::open(path)?, extensions)
    }

    /// [`Spectra::open_in_memory`] with `extensions` registered.
    pub fn open_in_memory_with(extensions: Vec<Box<dyn Extension>>) -> Result<Self> {
        extension::validate(&extensions)?;
        Self::from_connection(Connection::open_in_memory()?, extensions)
    }

    fn from_connection(mut conn: Connection, extensions: Vec<Box<dyn Extension>>) -> Result<Self> {
        conn.pragma_update(None, "foreign_keys", true)?;
        migrations::apply(&mut conn, migrations::CORE_NAMESPACE, migrations::CORE)?;
        extension::migrate(&mut conn, &extensions)?;
        overrides::drop_pending_overrides(&conn, None)?;
        let spectra = Self {
            conn,
            providers: Default::default(),
            http: None,
            extensions,
        };
        spectra.rederive_if_rules_changed()?;
        Ok(spectra)
    }
}
