//! The user's own EODHD key and the price-provider order (ADR 0006). The key
//! is stored locally in `settings`, never returned to the UI and sent only
//! to EODHD; without one EODHD is not in the provider chain at all.

use std::sync::Arc;

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::{Ecb, Eodhd, Frankfurter, HttpClient, OpenFigi, Providers, Yahoo};
use crate::{Error, Result, Spectra};

const EODHD_KEY: &str = "eodhd_api_key";
const PRICE_ORDER: &str = "price_provider_order";

/// Which price provider is asked first when an EODHD key is set; the other
/// is the fallback.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PriceProviderOrder {
    #[default]
    EodhdFirst,
    YahooFirst,
}

impl PriceProviderOrder {
    fn as_str(self) -> &'static str {
        match self {
            Self::EodhdFirst => "eodhdFirst",
            Self::YahooFirst => "yahooFirst",
        }
    }

    fn parse(s: &str) -> Self {
        match s {
            "yahooFirst" => Self::YahooFirst,
            _ => Self::EodhdFirst,
        }
    }
}

/// Market-data settings as the UI sees them: whether a key is set, never
/// the key itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketSettings {
    pub has_eodhd_key: bool,
    pub price_order: PriceProviderOrder,
}

impl Providers {
    /// The keyless defaults (FX: ECB, then Frankfurter) plus EODHD when the
    /// user has a key, in `order`.
    pub fn configured(
        http: Arc<dyn HttpClient>,
        eodhd_key: Option<&str>,
        order: PriceProviderOrder,
    ) -> Self {
        let providers = Self::none()
            .with_resolver(Arc::new(OpenFigi::new(http.clone())))
            .with_fx(Arc::new(Ecb::new(http.clone())))
            .with_fx(Arc::new(Frankfurter::new(http.clone())));
        let yahoo = Arc::new(Yahoo::new(http.clone()));
        let Some(key) = eodhd_key else {
            return providers.with_prices(yahoo);
        };
        let eodhd = Arc::new(Eodhd::new(http, key));
        match order {
            PriceProviderOrder::EodhdFirst => providers.with_prices(eodhd).with_prices(yahoo),
            PriceProviderOrder::YahooFirst => providers.with_prices(yahoo).with_prices(eodhd),
        }
    }
}

impl Spectra {
    pub fn market_settings(&self) -> Result<MarketSettings> {
        Ok(MarketSettings {
            has_eodhd_key: self.setting(EODHD_KEY)?.is_some(),
            price_order: self.price_order()?,
        })
    }

    /// Stores (`Some`) or clears (`None`) the user's EODHD key and rebuilds
    /// the configured providers.
    pub fn set_eodhd_key(&mut self, key: Option<&str>) -> Result<()> {
        match key.map(str::trim) {
            Some("") => return Err(Error::Invalid("The EODHD API key is empty".into())),
            Some(key) => self.set_setting(EODHD_KEY, Some(key))?,
            None => self.set_setting(EODHD_KEY, None)?,
        }
        self.rebuild_providers()
    }

    /// Stores which price provider goes first and rebuilds the configured
    /// providers.
    pub fn set_price_provider_order(&mut self, order: PriceProviderOrder) -> Result<()> {
        self.set_setting(PRICE_ORDER, Some(order.as_str()))?;
        self.rebuild_providers()
    }

    /// (Re)builds the market-data providers from the stored settings on
    /// `http`, and again on `http` whenever those settings change (key,
    /// order, restore, deleting all data). Rebuilding re-enables a provider
    /// disabled this session.
    pub fn configure_providers(&mut self, http: Arc<dyn HttpClient>) -> Result<()> {
        self.http = Some(http);
        self.rebuild_providers()
    }

    /// Rebuilds the providers if [`Spectra::configure_providers`] was used.
    pub(crate) fn rebuild_providers(&mut self) -> Result<()> {
        let Some(http) = self.http.clone() else {
            return Ok(());
        };
        let key = self.setting(EODHD_KEY)?;
        let providers = Providers::configured(http, key.as_deref(), self.price_order()?);
        self.providers = Arc::new(providers);
        Ok(())
    }

    fn price_order(&self) -> Result<PriceProviderOrder> {
        Ok(self
            .setting(PRICE_ORDER)?
            .map_or_else(PriceProviderOrder::default, |s| {
                PriceProviderOrder::parse(&s)
            }))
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
