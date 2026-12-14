//! User settings: the Base Currency, Offline Mode and automatic update
//! checks, stored as key/value
//! rows in `settings` (also used for internal state such as the derivation
//! rules version); a missing key means the default.

use rusqlite::{OptionalExtension, params};
use serde::Serialize;

use crate::{Currency, Error, Result, Spectra};

const BASE_CURRENCY: &str = "base_currency";
const OFFLINE_MODE: &str = "offline_mode";
const UPDATE_CHECKS: &str = "update_checks";

/// View model of the settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// The currency the Portfolio is reported in (default EUR).
    pub base_currency: Currency,
    /// Whether the user has chosen the Base Currency (otherwise it is the
    /// default), so a first-launch flow can propose one instead.
    pub base_currency_chosen: bool,
    /// No network requests at all; work from stored data only.
    pub offline_mode: bool,
    /// Whether the app checks for a new version on launch (default on).
    /// Never under Offline Mode.
    pub update_checks: bool,
}

impl Settings {
    /// Currencies with ECB reference rates, so anything can be converted
    /// into them.
    pub const BASE_CURRENCIES: &[&str] = &[
        "EUR", "AUD", "BRL", "CAD", "CHF", "CNY", "CZK", "DKK", "GBP", "HKD", "HUF", "IDR", "ILS",
        "INR", "ISK", "JPY", "KRW", "MXN", "MYR", "NOK", "NZD", "PHP", "PLN", "RON", "SEK", "SGD",
        "THB", "TRY", "USD", "ZAR",
    ];
}

impl Spectra {
    pub fn settings(&self) -> Result<Settings> {
        Ok(Settings {
            base_currency: self.base_currency()?,
            base_currency_chosen: self.setting(BASE_CURRENCY)?.is_some(),
            offline_mode: self.setting(OFFLINE_MODE)?.as_deref() == Some("true"),
            update_checks: self.setting(UPDATE_CHECKS)?.as_deref() != Some("false"),
        })
    }

    /// The Base Currency every view converts to.
    pub fn base_currency(&self) -> Result<Currency> {
        Ok(self
            .setting(BASE_CURRENCY)?
            .and_then(|c| Currency::new(&c).ok())
            .unwrap_or_else(|| Currency::new("EUR").expect("EUR")))
    }

    /// Changes the Base Currency; only currencies with reference rates.
    pub fn set_base_currency(&self, currency: Currency) -> Result<()> {
        if !Settings::BASE_CURRENCIES.contains(&currency.as_str()) {
            return Err(Error::Invalid(format!(
                "{currency} has no ECB reference rate and cannot be the Base Currency"
            )));
        }
        self.set_setting(BASE_CURRENCY, Some(currency.as_str()))
    }

    /// Turns Offline Mode on or off.
    pub fn set_offline_mode(&self, offline: bool) -> Result<()> {
        self.set_setting(OFFLINE_MODE, Some(if offline { "true" } else { "false" }))
    }

    /// Turns the automatic update check on launch on or off.
    pub fn set_update_checks(&self, enabled: bool) -> Result<()> {
        self.set_setting(UPDATE_CHECKS, Some(if enabled { "true" } else { "false" }))
    }

    pub(crate) fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?)
    }

    pub(crate) fn set_setting(&self, key: &str, value: Option<&str>) -> Result<()> {
        match value {
            Some(value) => self.conn.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )?,
            None => self
                .conn
                .execute("DELETE FROM settings WHERE key = ?1", [key])?,
        };
        Ok(())
    }
}
