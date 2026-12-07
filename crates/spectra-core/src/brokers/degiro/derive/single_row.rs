//! The last step: every row no grouping rule took becomes its own Transaction.

use super::{Pool, PoolRow};
use crate::brokers::degiro::rules::RowKind;
use crate::{Decimal, TransactionType};

pub(super) fn group(pool: &mut Pool) {
    let rest: Vec<_> = pool.open().map(|r| (r.index, single_row_type(r))).collect();
    for (index, transaction_type) in rest {
        pool.group(transaction_type, &[index]);
    }
}

/// The Transaction Type of a row standing on its own.
fn single_row_type(row: &PoolRow) -> TransactionType {
    use TransactionType::*;
    let amount = row.row.amount.map(|m| m.amount).unwrap_or_default();
    let negative = amount < Decimal::ZERO;
    let positive = amount > Decimal::ZERO;
    // Rows sharing an Order Id belong to a Trade; never let one stand alone.
    if row.row.order_id.is_some() {
        return Unclassified;
    }
    match row.kind {
        RowKind::Deposit if positive => Deposit,
        RowKind::Interest => Interest,
        RowKind::StandaloneFee | RowKind::TransactionFee if negative => Fee,
        RowKind::PaymentReservation
        | RowKind::CashSweep
        | RowKind::CashAccountTransfer
        | RowKind::MoneyMarketConversion => Internal,
        RowKind::WithdrawalPayout | RowKind::WithdrawalProcessed if negative => Withdrawal,
        _ => Unclassified,
    }
}
