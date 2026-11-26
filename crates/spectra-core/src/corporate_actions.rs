//! Corporate Actions: the broker-independent details of an issuer-driven
//! change to a Holding's quantity or Instrument (stock split, reverse split,
//! ISIN change). Total cost is preserved and no cash moves.

use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};

use crate::{Decimal, InstrumentRef};

/// One side of a Corporate Action: units of an Instrument.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CorporateActionLeg {
    pub instrument: InstrumentRef,
    /// Always positive.
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
}

/// `from` units go out, `to` units (possibly of another Instrument) come in.
/// Carried as [`crate::TransactionDetails::CorporateAction`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CorporateAction {
    pub from: CorporateActionLeg,
    pub to: CorporateActionLeg,
    /// `false` when the broker's rows did not say which side went out (a
    /// split pair with neither Buy/Sell word nor amounts); Holdings then
    /// take as `from` the side that matches the quantity held.
    pub direction_known: bool,
    /// When the broker booked it (local time); orders it among Trades.
    pub effective_at: NaiveDateTime,
}
