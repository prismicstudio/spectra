//! Update checks against the manifest (`latest.json`) attached to the latest
//! GitHub Release, and installing the update it names. Pre-releases are never
//! offered: GitHub's "latest" release skips them.
//!
//! Only the desktop app registers these commands ([`crate::SpectraApp::run`]),
//! next to the updater plugin they need. Every request goes through here, so
//! Offline Mode is enforced in Rust like for market data.

use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::{CommandError, CommandResult, CommandSet, Core};

/// Where a user downloads the new version by hand when Spectra cannot install it.
const RELEASE_URL: &str = "https://github.com/prismicstudio/spectra/releases/latest";

/// The update found by the last check, kept for [`install_update`].
#[derive(Default)]
pub struct PendingUpdate(Mutex<Option<Update>>);

/// A newer version than the running one.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AvailableUpdate {
    version: String,
    current_version: String,
    /// The release notes, as Markdown.
    notes: Option<String>,
    /// Whether Spectra can install it itself; otherwise the user downloads it
    /// from [`Self::release_url`].
    installable: bool,
    release_url: &'static str,
}

/// The update commands, registered on the desktop app only.
pub(crate) fn commands() -> CommandSet<tauri::Wry> {
    crate::command_set![check_for_update, install_update]
}

/// Asks the latest release's manifest for a newer version. `None` when the
/// running version is the newest.
#[tauri::command]
pub async fn check_for_update(
    app: AppHandle,
    core: State<'_, Core>,
    pending: State<'_, PendingUpdate>,
) -> CommandResult<Option<AvailableUpdate>> {
    if core.with(|s| s.settings())?.offline_mode {
        return Err(CommandError::new(
            "invalid",
            "Spectra is in Offline Mode and does not check for updates.".into(),
        ));
    }
    let update = app
        .updater()
        .map_err(updater_error)?
        .check()
        .await
        .map_err(updater_error)?;
    let available = update.as_ref().map(|update| AvailableUpdate {
        version: update.version.clone(),
        current_version: update.current_version.clone(),
        notes: update.body.clone().filter(|notes| !notes.trim().is_empty()),
        installable: installable(),
        release_url: RELEASE_URL,
    });
    *pending.0.lock().unwrap_or_else(|p| p.into_inner()) = update;
    Ok(available)
}

/// Downloads and installs the update the last check found, then restarts.
/// On Windows the installer takes over and the app exits.
#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    pending: State<'_, PendingUpdate>,
) -> CommandResult<()> {
    if !installable() {
        return Err(CommandError::new(
            "invalid",
            "This copy of Spectra cannot update itself. Download the new version instead.".into(),
        ));
    }
    let update = pending
        .0
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .take()
        .ok_or_else(|| CommandError::new("notFound", "There is no update to install.".into()))?;
    log::info!("installing Spectra {}", update.version);
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(updater_error)?;
    app.restart()
}

fn updater_error(error: tauri_plugin_updater::Error) -> CommandError {
    log::warn!("update failed: {error}");
    CommandError::new("internal", error.to_string())
}

/// Whether this copy can replace itself: an AppImage, a Windows install made
/// by the setup program, or a macOS app outside the disk image. The `.deb`
/// package and the Windows portable executable are updated by hand.
fn installable() -> bool {
    if cfg!(debug_assertions) {
        return false;
    }
    #[cfg(target_os = "linux")]
    {
        std::env::var_os("APPIMAGE").is_some()
    }
    #[cfg(target_os = "windows")]
    {
        std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|dir| dir.join("uninstall.exe").exists()))
            .unwrap_or(false)
    }
    #[cfg(target_os = "macos")]
    {
        std::env::current_exe()
            .map(|exe| !exe.starts_with("/Volumes"))
            .unwrap_or(false)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        false
    }
}
