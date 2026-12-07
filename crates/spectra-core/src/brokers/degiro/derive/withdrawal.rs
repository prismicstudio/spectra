//! Withdrawals. DEGIRO writes one withdrawal as three rows:
//! `Processed Flatex Withdrawal` −X, later `Processed Flatex Withdrawal` +X and
//! `flatex terugstorting` −X. The later two usually follow on the same or the
//! next day, but can take a week. The −/+ pair cancels out and is Internal;
//! the payout row is the Withdrawal (left to `single_row`).

use chrono::Days;

use super::Pool;
use crate::brokers::degiro::rules::RowKind;
use crate::{Decimal, TransactionType};

/// The most days between the −X and the +X `Processed Flatex Withdrawal`.
const MAX_DAYS: u64 = 14;

pub(super) fn group(pool: &mut Pool) {
    let processed = pool.open_of(RowKind::WithdrawalProcessed);
    for negative in processed.iter().filter(|r| is_negative(r)) {
        let amount = negative.row.amount.expect("negative rows have an amount");
        let positive = processed.iter().find(|p| {
            pool.is_open(p.index)
                && (negative.row.booked_on..=negative.row.booked_on + Days::new(MAX_DAYS))
                    .contains(&p.row.booked_on)
                && p.row
                    .amount
                    .is_some_and(|m| m.currency == amount.currency && m.amount == -amount.amount)
        });
        if let Some(positive) = positive {
            pool.group(TransactionType::Internal, &[negative.index, positive.index]);
        }
    }
}

fn is_negative(row: &super::PoolRow) -> bool {
    row.row.amount.is_some_and(|m| m.amount < Decimal::ZERO)
}
