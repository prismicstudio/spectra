//! Bookings DEGIRO reversed: two rows of one Instrument on one day with the
//! same description and amounts that cancel out (`ADR/GDR Externe Kosten`
//! −0,01 and +0,01; `Kapitaalsuitkering` −0,95 and +0,95). The pair moves no
//! cash, so it is Internal. Only kinds that could otherwise stand alone as
//! something misleading are paired, never rows with an Order Id.

use super::{Pool, PoolRow};
use crate::brokers::degiro::rules::RowKind;
use crate::{Decimal, TransactionType};

const KINDS: &[RowKind] = &[
    RowKind::StandaloneFee,
    RowKind::CapitalReturn,
    RowKind::CashSettlement,
    RowKind::Unknown,
];

pub(super) fn group(pool: &mut Pool) {
    let candidates: Vec<PoolRow> = pool
        .open()
        .filter(|r| KINDS.contains(&r.kind) && r.row.order_id.is_none() && !r.row.isin.is_empty())
        .cloned()
        .collect();
    for (i, a) in candidates.iter().enumerate() {
        if !pool.is_open(a.index) {
            continue;
        }
        let partner = candidates[i + 1..]
            .iter()
            .find(|b| pool.is_open(b.index) && reverses(a, b));
        if let Some(b) = partner {
            pool.group(TransactionType::Internal, &[a.index, b.index]);
        }
    }
}

fn reverses(a: &PoolRow, b: &PoolRow) -> bool {
    let (Some(x), Some(y)) = (a.row.amount, b.row.amount) else {
        return false;
    };
    a.kind == b.kind
        && a.row.isin == b.row.isin
        && a.row.booked_on == b.row.booked_on
        && a.row.description.trim() == b.row.description.trim()
        && x.currency == y.currency
        && !x.amount.is_zero()
        && x.amount + y.amount == Decimal::ZERO
}
