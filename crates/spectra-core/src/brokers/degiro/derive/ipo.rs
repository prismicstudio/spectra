//! IPO subscriptions. DEGIRO books the allocation on a placeholder product
//! whose code is not an ISIN (`BEURSGANG: Koop 13 @ 0 EUR` on
//! `US0IPOSPACEX`), carrying the whole cost but no price. Once the shares
//! list, a product change swaps the placeholder for the real Instrument: an
//! out leg on the placeholder at the subscription price in the settlement
//! currency (`PRODUCTWIJZIGING : Verkoop 13 @ 116,6607 EUR`) and an in leg on
//! the real ISIN at the IPO price in its trading currency
//! (`PRODUCTWIJZIGING : Koop 13 @ 135 USD`).
//!
//! The three rows are one Buy of the real Instrument at the IPO price,
//! settled for the allocation's cost. What the cost holds beyond quantity ×
//! subscription price is the fee. Without its product change an allocation
//! stays Unclassified: the placeholder is no Instrument to hold.

use std::sync::LazyLock;

use chrono::NaiveTime;
use regex::Regex;

use super::{Draft, Pool, PoolRow, is_isin};
use crate::brokers::degiro::format::parse_number;
use crate::brokers::degiro::rules::RowKind;
use crate::{
    Currency, Decimal, InstrumentRef, Money, Trade, TradeSide, TransactionDetails, TransactionType,
};

pub(super) fn group(pool: &mut Pool) {
    for allocation in pool.open_of(RowKind::IpoAllocation) {
        let Some(units) = leg(&allocation) else {
            continue;
        };
        let Some(cost) = allocation.row.amount.filter(|m| m.amount < Decimal::ZERO) else {
            continue;
        };
        if units.side != TradeSide::Buy || allocation.row.order_id.is_some() {
            continue;
        }
        let changes = pool.open_of(RowKind::CorporateAction);
        let Some((out, out_leg)) = changes.iter().find_map(|row| {
            let l = leg(row)?;
            (row.row.isin == allocation.row.isin
                && row.row.booked_on >= allocation.row.booked_on
                && l.side == TradeSide::Sell
                && l.quantity == units.quantity)
                .then_some((row, l))
        }) else {
            continue;
        };
        let in_legs: Vec<(&PoolRow, Leg)> = changes
            .iter()
            .filter(|row| {
                row.row.booked_on == out.row.booked_on
                    && row.row.isin != allocation.row.isin
                    && is_isin(&row.row.isin)
                    && row.row.amount.is_none_or(|m| m.amount.is_zero())
            })
            .filter_map(|row| Some((row, leg(row)?)))
            .filter(|(_, l)| l.side == TradeSide::Buy && l.quantity == units.quantity)
            .collect();
        // Several candidates on that day: the one booked with the out leg.
        let Some((into, in_leg)) = in_legs
            .iter()
            .find(|(row, _)| row.row.time == out.row.time)
            .or_else(|| (in_legs.len() == 1).then(|| &in_legs[0]))
        else {
            continue;
        };
        emit(pool, &allocation, cost, out, &out_leg, into, in_leg);
    }
}

#[derive(Debug, Clone)]
struct Leg {
    side: TradeSide,
    quantity: Decimal,
    price: Decimal,
    currency: Currency,
}

/// `<LABEL> : Koop 13 @ 135 USD`.
fn leg(row: &PoolRow) -> Option<Leg> {
    static PATTERN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?i)^[^:]+:\s*(Koop|Buy|Verkoop|Sell)\s+([\d.]+(?:,\d+)?)\s*@\s*([\d.]+(?:,\d+)?)\s*([A-Z]{3})\s*$",
        )
        .expect("valid pattern")
    });
    if row.row.order_id.is_some() {
        return None;
    }
    let captures = PATTERN.captures(row.row.description.trim())?;
    let side = match captures[1].to_lowercase().as_str() {
        "koop" | "buy" => TradeSide::Buy,
        _ => TradeSide::Sell,
    };
    Some(Leg {
        side,
        quantity: parse_number(&captures[2]).filter(|q| *q > Decimal::ZERO)?,
        price: parse_number(&captures[3])?,
        currency: Currency::new(&captures[4]).ok()?,
    })
}

fn emit(
    pool: &mut Pool,
    allocation: &PoolRow,
    cost: Money,
    out: &PoolRow,
    out_leg: &Leg,
    into: &PoolRow,
    in_leg: &Leg,
) {
    let settlement = cost.currency;
    let gross = (in_leg.quantity * in_leg.price).normalize();
    // The subscription price is quoted in the settlement currency; when the
    // IPO price is not, the two give the conversion rate.
    let quoted_in_settlement = out_leg.currency == settlement && !out_leg.price.is_zero();
    let fx_rate = (quoted_in_settlement && in_leg.currency != settlement)
        .then(|| (in_leg.price / out_leg.price).round_dp(6).normalize());
    let fees = if quoted_in_settlement {
        let fee = (-cost.amount - out_leg.quantity * out_leg.price).round_dp(2);
        fee.max(Decimal::ZERO).normalize()
    } else {
        Decimal::ZERO
    };
    let time = NaiveTime::parse_from_str(&allocation.row.time, "%H:%M").unwrap_or_default();
    let mut draft = Draft::new(
        pool,
        TransactionType::Buy,
        &[allocation.index, out.index, into.index],
    );
    draft.instrument = Some(InstrumentRef {
        isin: into.row.isin.clone(),
        name: into.row.product.clone(),
    });
    draft.amount = Some(cost);
    draft.details = TransactionDetails::Trade(Trade {
        side: TradeSide::Buy,
        quantity: in_leg.quantity,
        price: Money::new(in_leg.price, in_leg.currency),
        gross: Money::new(gross, in_leg.currency),
        fees: Money::new(fees, settlement),
        fx_rate,
        settled: cost,
        executed_at: allocation.row.booked_on.and_time(time),
    });
    pool.emit(draft);
}
