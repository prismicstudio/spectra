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
    #[serde(with = "crate::money::optional_decimal")]
    pub fx_rate: Option<Decimal>,
    /// The net cash effect in the settlement (Base) currency, fees included:
    /// negative for a Buy, positive for a Sell.
    pub settled: Money,
    /// When the broker executed the order (local time).
    pub executed_at: NaiveDateTime,
}
