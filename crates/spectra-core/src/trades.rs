//! Trades: the broker-independent details of a Buy or Sell Transaction.

use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};

use crate::{Decimal, Money};

/// Whether a Trade acquires or disposes of an Instrument.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TradeSide {
    Buy,
    Sell,
}

/// A Buy or Sell of an Instrument, including its fees and any currency
/// conversion. Carried as [`crate::TransactionDetails::Trade`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Trade {
    pub side: TradeSide,
    /// Units traded; always positive.
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
    /// Price per unit in the trading currency (volume-weighted over partial fills).
    pub price: Money,
    /// Quantity × price in the trading currency; always positive.
    pub gross: Money,
    /// Broker and third-party costs; positive, in the currency they were charged in.
    pub fees: Money,
    /// The broker's conversion rate, in trading-currency units per one unit
    /// of the settlement currency; `None` when no conversion took place.
    #[serde(with = "optional_decimal")]
    pub fx_rate: Option<Decimal>,
    /// The net cash effect in the settlement (Base) currency, fees included:
    /// negative for a Buy, positive for a Sell.
    pub settled: Money,
    /// When the broker executed the order (local time).
    pub executed_at: NaiveDateTime,
}

/// `Option<Decimal>` as a decimal string or `null`. (rust_decimal's own
/// `str_option` cannot read `null` inside an internally tagged enum.)
mod optional_decimal {
    use std::str::FromStr;

    use serde::{Deserialize, Deserializer, Serializer};

    use crate::Decimal;

    pub fn serialize<S: Serializer>(
        value: &Option<Decimal>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match value {
            Some(value) => serializer.serialize_str(&value.to_string()),
            None => serializer.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Decimal>, D::Error> {
        Option::<String>::deserialize(deserializer)?
            .map(|text| Decimal::from_str(&text).map_err(serde::de::Error::custom))
            .transpose()
    }
}
