//! Tauri commands. Each one is a one-line delegation to the [`Spectra`] facade;
//! no domain logic lives here (ADR 0001).

use std::sync::Mutex;

use serde::Serialize;
use spectra_core::{Account, AccountId, Spectra};
use tauri::State;

/// The facade, shared between commands. rusqlite connections are not `Sync`,
/// so access is serialised through a mutex.
pub struct Core(Mutex<Spectra>);

impl Core {
    pub fn new(spectra: Spectra) -> Self {
        Self(Mutex::new(spectra))
    }

    fn with<T>(&self, f: impl FnOnce(&Spectra) -> spectra_core::Result<T>) -> CommandResult<T> {
        let spectra = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        f(&spectra).map_err(CommandError::from)
    }
}

/// Error shape every command rejects with; mirrored by `CommandError` in `src/lib/ipc.ts`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    kind: &'static str,
    message: String,
}

impl From<spectra_core::Error> for CommandError {
    fn from(error: spectra_core::Error) -> Self {
        use spectra_core::Error::*;
        let kind = match &error {
            Invalid(_) => "invalid",
            NotFound(_) => "notFound",
            Conflict(_) => "conflict",
            Database(_) => "internal",
        };
        if kind == "internal" {
            log::error!("{error}");
        }
        Self {
            kind,
            message: error.to_string(),
        }
    }
}

pub type CommandResult<T> = Result<T, CommandError>;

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
