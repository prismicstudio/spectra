//! Tauri commands. Each one is a one-line delegation to the [`Spectra`] facade;
//! no domain logic lives here (ADR 0001).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use spectra_core::market::{
    ListingId, MarketSettings, PriceProviderOrder, RefreshReport, RefreshRequest, UreqClient,
};
use spectra_core::{
    Account, AccountId, Allocation, AllocationQuery, Currency, DividendQuery, DividendSummary,
    Holding, HoldingDetail, HoldingDetailQuery, HoldingQuery, ImportFile, ImportId, ImportReport,
    ImportSummary, PortfolioQuery, PortfolioSummary, RawRow, RawRowId, Settings, Spectra,
    Transaction, TransactionQuery, TransactionType, ValueHistory,
};
use tauri::State;

/// The facade, shared between commands. rusqlite connections are not `Sync`,
/// so access is serialised through a mutex.
pub struct Core(Mutex<Spectra>);

impl Core {
    pub fn new(spectra: Spectra) -> Self {
        Self(Mutex::new(spectra))
    }

    /// Runs `f` on the facade. Extension commands use this too.
    pub fn with<T>(&self, f: impl FnOnce(&Spectra) -> spectra_core::Result<T>) -> CommandResult<T> {
        self.with_mut(|s| f(s))
    }

    /// [`Core::with`] for operations that need `&mut Spectra`.
    pub fn with_mut<T>(
        &self,
        f: impl FnOnce(&mut Spectra) -> spectra_core::Result<T>,
    ) -> CommandResult<T> {
        let mut spectra = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        f(&mut spectra).map_err(CommandError::from)
    }
}

/// Error shape every command rejects with; mirrored by `CommandError` in `src/lib/ipc.ts`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    kind: &'static str,
    message: String,
    /// Set for a Broker mismatch: the Account's and the export's Broker.
    #[serde(skip_serializing_if = "Option::is_none")]
    brokers: Option<MismatchedBrokers>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MismatchedBrokers {
    account: String,
    file: String,
}

impl From<spectra_core::Error> for CommandError {
    fn from(error: spectra_core::Error) -> Self {
        use spectra_core::Error::*;
        let kind = match &error {
            Invalid(_) => "invalid",
            NotFound(_) => "notFound",
            Conflict(_) => "conflict",
            BrokerMismatch { .. } => "brokerMismatch",
            Database(_) => "internal",
        };
        if kind == "internal" {
            log::error!("{error}");
        }
        let brokers = match &error {
            BrokerMismatch {
                account_broker,
                file_broker,
            } => Some(MismatchedBrokers {
                account: account_broker.clone(),
                file: file_broker.clone(),
            }),
            _ => None,
        };
        Self {
            kind,
            message: error.to_string(),
            brokers,
        }
    }
}

pub type CommandResult<T> = Result<T, CommandError>;

/// The core's own commands, registered like any Extension's.
pub(crate) fn core_commands<R: tauri::Runtime>() -> crate::CommandSet<R> {
    crate::command_set![
        list_accounts,
        create_account,
        rename_account,
        preview_import,
        commit_import,
        cancel_import_preview,
        list_imports,
        list_transactions,
        database_path,
        backup_database,
        restore_database,
        delete_all_data,
        delete_import,
        delete_account,
        raw_rows,
        review_list,
        set_override,
        clear_override,
        dividend_summary,
        list_holdings,
        allocation,
        portfolio_summary,
        value_history,
        refresh_market_data,
        holding_detail,
        set_listing_override,
        set_sector,
        list_sectors,
        market_settings,
        set_eodhd_key,
        set_price_provider_order,
        settings,
        set_base_currency,
        set_offline_mode,
    ]
}

/// Builds the market-data providers on the real HTTP client, once on open;
/// the facade rebuilds them whenever their settings change.
pub fn configure_providers(spectra: &mut Spectra) -> spectra_core::Result<()> {
    spectra.configure_providers(Arc::new(UreqClient::default()))
}

#[tauri::command]
pub fn list_accounts(core: State<'_, Core>) -> CommandResult<Vec<Account>> {
    core.with(|s| s.list_accounts())
}

#[tauri::command]
pub fn create_account(core: State<'_, Core>, name: String) -> CommandResult<Account> {
    core.with(|s| s.create_account(&name))
}

#[tauri::command]
pub fn rename_account(
    core: State<'_, Core>,
    id: AccountId,
    name: String,
) -> CommandResult<Account> {
    core.with(|s| s.rename_account(id, &name))
}

#[tauri::command]
pub fn preview_import(
    core: State<'_, Core>,
    account_id: AccountId,
    path: PathBuf,
) -> CommandResult<ImportReport> {
    core.with(|s| s.preview_import(account_id, &ImportFile::read(&path)?))
}

#[tauri::command]
pub fn commit_import(
    core: State<'_, Core>,
    account_id: AccountId,
    path: PathBuf,
) -> CommandResult<ImportReport> {
    core.with(|s| s.commit_import(account_id, &ImportFile::read(&path)?))
}

#[tauri::command]
pub fn cancel_import_preview(core: State<'_, Core>, account_id: AccountId) -> CommandResult<()> {
    core.with(|s| s.cancel_import_preview(account_id))
}

#[tauri::command]
pub fn list_imports(core: State<'_, Core>) -> CommandResult<Vec<ImportSummary>> {
    core.with(|s| s.list_imports())
}

#[tauri::command]
pub fn list_transactions(
    core: State<'_, Core>,
    query: TransactionQuery,
) -> CommandResult<Vec<Transaction>> {
    core.with(|s| s.list_transactions(&query))
}

#[tauri::command]
pub fn database_path(core: State<'_, Core>) -> CommandResult<Option<PathBuf>> {
    core.with(|s| Ok(s.database_path()))
}

#[tauri::command]
pub fn backup_database(core: State<'_, Core>, path: PathBuf) -> CommandResult<()> {
    core.with(|s| s.backup_to(&path))
}

#[tauri::command]
pub fn restore_database(core: State<'_, Core>, path: PathBuf) -> CommandResult<()> {
    core.with_mut(|s| s.restore_from(&path))
}

#[tauri::command]
pub fn delete_all_data(core: State<'_, Core>) -> CommandResult<()> {
    core.with_mut(|s| s.delete_all_data())
}

#[tauri::command]
pub fn delete_import(core: State<'_, Core>, id: ImportId) -> CommandResult<()> {
    core.with(|s| s.delete_import(id))
}

#[tauri::command]
pub fn delete_account(core: State<'_, Core>, id: AccountId) -> CommandResult<()> {
    core.with(|s| s.delete_account(id))
}

#[tauri::command]
pub fn raw_rows(core: State<'_, Core>, ids: Vec<RawRowId>) -> CommandResult<Vec<RawRow>> {
    core.with(|s| s.raw_rows(&ids))
}

#[tauri::command]
pub fn review_list(
    core: State<'_, Core>,
    account_id: Option<AccountId>,
) -> CommandResult<Vec<RawRow>> {
    core.with(|s| s.review_list(account_id))
}

#[tauri::command]
pub fn set_override(
    core: State<'_, Core>,
    account_id: AccountId,
    fingerprints: Vec<String>,
    transaction_type: TransactionType,
) -> CommandResult<()> {
    core.with(|s| s.set_override(account_id, &fingerprints, transaction_type))
}

#[tauri::command]
pub fn clear_override(
    core: State<'_, Core>,
    account_id: AccountId,
    fingerprints: Vec<String>,
) -> CommandResult<()> {
    core.with(|s| s.clear_override(account_id, &fingerprints))
}

#[tauri::command]
pub fn dividend_summary(
    core: State<'_, Core>,
    query: DividendQuery,
) -> CommandResult<DividendSummary> {
    core.with(|s| s.dividend_summary(&query))
}

#[tauri::command]
pub fn list_holdings(core: State<'_, Core>, query: HoldingQuery) -> CommandResult<Vec<Holding>> {
    core.with(|s| s.list_holdings(&query))
}

#[tauri::command]
pub fn portfolio_summary(
    core: State<'_, Core>,
    query: PortfolioQuery,
) -> CommandResult<PortfolioSummary> {
    core.with(|s| s.portfolio_summary(&query))
}

#[tauri::command]
pub fn value_history(core: State<'_, Core>, query: PortfolioQuery) -> CommandResult<ValueHistory> {
    core.with(|s| s.value_history(&query))
}

#[tauri::command]
pub fn allocation(core: State<'_, Core>, query: AllocationQuery) -> CommandResult<Allocation> {
    core.with(|s| s.allocation(&query))
}

#[tauri::command]
pub fn holding_detail(
    core: State<'_, Core>,
    account: Option<AccountId>,
    isin: String,
) -> CommandResult<HoldingDetail> {
    core.with(|s| s.holding_detail(&HoldingDetailQuery::now(account, isin)))
}

/// Sets (or with `None` clears) the Listing override, then refreshes so the
/// new Listing's prices are fetched. Runs off the main thread.
#[tauri::command(async)]
pub fn set_listing_override(
    core: State<'_, Core>,
    isin: String,
    listing: Option<ListingId>,
) -> CommandResult<RefreshReport> {
    Spectra::set_listing_override_shared(&core.0, &isin, listing, &RefreshRequest::now(true))
        .map_err(CommandError::from)
}

#[tauri::command]
pub fn set_sector(
    core: State<'_, Core>,
    isin: String,
    sector: Option<String>,
) -> CommandResult<()> {
    core.with(|s| s.set_sector(&isin, sector.as_deref()))
}

#[tauri::command]
pub fn list_sectors(core: State<'_, Core>) -> CommandResult<Vec<String>> {
    core.with(|s| s.sectors())
}

/// Runs off the main thread; the database lock is released while fetching.
#[tauri::command(async)]
pub fn refresh_market_data(core: State<'_, Core>, force: bool) -> CommandResult<RefreshReport> {
    Spectra::refresh_shared(&core.0, &RefreshRequest::now(force)).map_err(CommandError::from)
}

#[tauri::command]
pub fn market_settings(core: State<'_, Core>) -> CommandResult<MarketSettings> {
    core.with(|s| s.market_settings())
}

/// Stores or clears the user's EODHD key; never logged or returned.
#[tauri::command]
pub fn set_eodhd_key(core: State<'_, Core>, key: Option<String>) -> CommandResult<()> {
    core.with_mut(|s| s.set_eodhd_key(key.as_deref()))
}

#[tauri::command]
pub fn set_price_provider_order(
    core: State<'_, Core>,
    order: PriceProviderOrder,
) -> CommandResult<()> {
    core.with_mut(|s| s.set_price_provider_order(order))
}

#[tauri::command]
pub fn settings(core: State<'_, Core>) -> CommandResult<Settings> {
    core.with(|s| s.settings())
}

#[tauri::command]
pub fn set_base_currency(core: State<'_, Core>, currency: Currency) -> CommandResult<()> {
    core.with(|s| s.set_base_currency(currency))
}

#[tauri::command]
pub fn set_offline_mode(core: State<'_, Core>, offline: bool) -> CommandResult<()> {
    core.with(|s| s.set_offline_mode(offline))
}
