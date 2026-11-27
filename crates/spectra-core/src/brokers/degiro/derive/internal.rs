//! Cash plumbing that never changes the investor's position: iDEAL
//! reservation +/− pairs, and flatexDEGIRO transfers with their cash sweep.

use std::sync::LazyLock;

use regex::Regex;

use super::{Draft, Pool};
use crate::brokers::degiro::format::parse_number;
use crate::brokers::degiro::rules::RowKind;
use crate::{Currency, Decimal, Money, TransactionType};

pub(super) fn group(pool: &mut Pool) {
    reservation_pairs(pool);
    sweeps_with_transfers(pool);
}

/// `Reservation iDEAL` +X on day D is released by `Reservation iDEAL` −X a
/// day or two later (next to the `iDEAL Deposit`). Pairs each release with
/// the latest earlier open reservation of the same amount.
fn reservation_pairs(pool: &mut Pool) {
    let mut reservations = pool.open_of(RowKind::PaymentReservation);
    reservations.sort_by_key(|r| (r.row.booked_on, r.row.time.clone()));
    for release in reservations
        .iter()
        .filter(|r| r.row.amount.is_some_and(|m| m.amount < Decimal::ZERO))
    {
        let amount = release.row.amount.expect("filtered on amount");
        let reservation = reservations.iter().rev().find(|r| {
            pool.is_open(r.index)
                && r.row.booked_on <= release.row.booked_on
                && r.row
                    .amount
                    .is_some_and(|m| m.currency == amount.currency && m.amount == -amount.amount)
        });
        if let Some(reservation) = reservation {
            pool.group(
                TransactionType::Internal,
                &[reservation.index, release.index],
            );
        }
    }
}

/// Every flatexDEGIRO transfer row has a cash sweep row at the same date and
/// time. A transfer without one stands alone, with the amount from its
/// description (its amount cells are empty).
fn sweeps_with_transfers(pool: &mut Pool) {
    let sweeps = pool.open_of(RowKind::CashSweep);
    for transfer in pool.open_of(RowKind::CashAccountTransfer) {
        let sweep = sweeps.iter().find(|s| {
            pool.is_open(s.index)
                && s.row.booked_on == transfer.row.booked_on
                && s.row.time == transfer.row.time
        });
        if let Some(sweep) = sweep {
            pool.group(TransactionType::Internal, &[sweep.index, transfer.index]);
        } else {
            let mut draft = Draft::new(pool, TransactionType::Internal, &[transfer.index]);
            draft.amount = draft
                .amount
                .or_else(|| transfer_amount(&transfer.row.description));
            pool.emit(draft);
        }
    }
}

/// `Overboeking van … 1.234,56 EUR` is money arriving (+), `naar …` leaving (−).
fn transfer_amount(description: &str) -> Option<Money> {
    static AMOUNT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b(van|from|naar|to)\b.*?([\d.]+(?:,\d+)?) ([A-Z]{3})$")
            .expect("valid pattern")
    });
    let captures = AMOUNT.captures(description)?;
    let amount = parse_number(&captures[2])?;
    let incoming = matches!(captures[1].to_ascii_lowercase().as_str(), "van" | "from");
    Some(Money::new(
        if incoming { amount } else { -amount },
        Currency::new(&captures[3]).ok()?,
    ))
}
