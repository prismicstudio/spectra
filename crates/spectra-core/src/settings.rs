//! User settings: the Base Currency and Offline Mode, stored as key/value
//! rows in `settings` (shared with the market-data settings); a missing key
//! means the default.

use serde::Serialize;

use crate::{Currency, Error, Result, Spectra};

const BASE_CURRENCY: &str = "base_currency";
const OFFLINE_MODE: &str = "offline_mode";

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
}
