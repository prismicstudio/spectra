//! Units leaving or arriving outside the order book, as Trades:
//!
//! - A delisting leg (`DELISTING: Verkoop 12 @ 0 USD`) with the cash
//!   settlement of the same Instrument and day (`Contante Verrekening
//!   Aandelen`, positive for units out, negative for units in) is a Trade at
//!   the settled amount; without one it is a Trade for nothing.
//!   DEGIRO sometimes reverses and rebooks a delisting; each leg pairs with
//!   its own settlement, so the reversal nets out.
//! - Units received for nothing (`SPIN-OFF: Koop 1 @ 0 USD`, `STOCK
//!   DIVIDEND: …`) are a Buy at zero cost: DEGIRO books no cost to carry over.

use std::sync::LazyLock;

use chrono::NaiveTime;
use regex::Regex;

use super::{Draft, Pool, PoolRow, is_isin};
use crate::brokers::degiro::format::parse_number;
use crate::brokers::degiro::rules::RowKind;
use crate::{Currency, Decimal, Money, Trade, TradeSide, TransactionDetails, TransactionType};

pub(super) fn group(pool: &mut Pool) {
    for row in pool.open_of(RowKind::Delisting) {
        let Some(leg) = leg(&row) else { continue };
        let settlement = pool
            .open_of(RowKind::CashSettlement)
            .into_iter()
            .find(|cash| {
                cash.row.isin == row.row.isin
                    && cash.row.booked_on == row.row.booked_on
                    && cash.row.order_id.is_none()
                    && cash.row.amount.is_some_and(|m| {
                        m.currency == leg.currency
                            && match leg.side {
                                TradeSide::Sell => m.amount > Decimal::ZERO,
                                TradeSide::Buy => m.amount < Decimal::ZERO,
                            }
                    })
            });
        let (rows, cash) = match &settlement {
            Some(cash) => (vec![row.index, cash.index], cash.row.amount),
            None => (vec![row.index], None),
        };
        emit(pool, &row, &leg, &rows, cash);
    }
    for row in pool.open_of(RowKind::FreeUnits) {
        let Some(mut leg) = leg(&row) else { continue };
        if leg.side != TradeSide::Buy {
            continue;
        }
        leg.price = Decimal::ZERO;
        emit(pool, &row, &leg, &[row.index], None);
    }
}

struct Leg {
    side: TradeSide,
    quantity: Decimal,
    price: Decimal,
    currency: Currency,
}

fn leg(row: &PoolRow) -> Option<Leg> {
    static PATTERN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?i)^[^:]+:\s*(Koop|Buy|Verkoop|Sell)\s+([\d.]+(?:,\d+)?)\s*@\s*([\d.]+(?:,\d+)?)\s*([A-Z]{3})\s*$",
        )
        .expect("valid pattern")
    });
    if row.row.order_id.is_some() || !is_isin(&row.row.isin) {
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

/// Emits `rows` as a Trade of `leg`, settled for `cash` (the signed cash
/// settlement) or, without one, for nothing.
fn emit(pool: &mut Pool, row: &PoolRow, leg: &Leg, rows: &[usize], cash: Option<Money>) {
    let (gross, price) = match cash {
        Some(cash) => {
            let gross = cash.amount.abs();
            (gross, (gross / leg.quantity).round_dp(6).normalize())
        }
        // Nothing settled is nothing received, whatever the stated price (a
        // bond's is in percent of nominal, not per unit).
        None => (Decimal::ZERO, leg.price),
    };
    let settled = cash.unwrap_or(Money::new(Decimal::ZERO, leg.currency));
    let time = NaiveTime::parse_from_str(&row.row.time, "%H:%M").unwrap_or_default();
    let transaction_type = match leg.side {
        TradeSide::Buy => TransactionType::Buy,
        TradeSide::Sell => TransactionType::Sell,
    };
    let mut draft = Draft::new(pool, transaction_type, rows);
    draft.amount = Some(settled);
    draft.details = TransactionDetails::Trade(Trade {
        side: leg.side,
        quantity: leg.quantity,
        price: Money::new(price, leg.currency),
        gross: Money::new(gross, leg.currency),
        fees: Money::new(Decimal::ZERO, leg.currency),
        fx_rate: None,
        settled,
        executed_at: row.row.booked_on.and_time(time),
    });
    pool.emit(draft);
}
