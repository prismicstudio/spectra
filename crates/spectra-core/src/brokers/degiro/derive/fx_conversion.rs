//! FX Conversions: an FX credit/debit pair without an Order Id that no other
//! grouping rule consumed (Trades take pairs with an Order Id; Dividends take
//! the automatic pairs that settle them).

use super::{Pool, PoolRow};
use crate::brokers::degiro::rules::RowKind;
use crate::{Decimal, FxConversion, Money, TransactionDetails, TransactionType};

pub(super) fn group(pool: &mut Pool) {
    for pair in open_pairs(pool) {
        let mut draft = super::Draft::new(
            pool,
            TransactionType::FxConversion,
            &[pair.debit.index, pair.credit.index],
        );
        draft.details = TransactionDetails::FxConversion(FxConversion {
            sold: pair.sold(),
            bought: pair.bought(),
            rate: pair.debit.row.fx.or(pair.credit.row.fx),
        });
        pool.emit(draft);
    }
}

/// A `Valuta Debitering` (money leaving one currency) and `Valuta
/// Creditering` (arriving in another) booked at the same moment.
#[derive(Debug, Clone)]
pub(super) struct FxPair {
    pub debit: PoolRow,
    pub credit: PoolRow,
}

impl FxPair {
    /// What left the Account, as a positive amount.
    pub fn sold(&self) -> Money {
        let debit = self.debit.row.amount.expect("pairs have amounts");
        Money::new(-debit.amount, debit.currency)
    }

    pub fn bought(&self) -> Money {
        self.credit.row.amount.expect("pairs have amounts")
    }
}

/// Open FX pairs without an Order Id, oldest first. Legs are told apart by
/// sign, not label: DEGIRO occasionally labels both legs `Valuta Debitering`.
pub(super) fn open_pairs(pool: &Pool) -> Vec<FxPair> {
    let mut legs = pool.open_of(RowKind::FxDebit);
    legs.extend(pool.open_of(RowKind::FxCredit));
    legs.sort_by_key(|r| r.index);
    let credits: Vec<&PoolRow> = legs
        .iter()
        .filter(|r| r.row.amount.is_some_and(|m| m.amount > Decimal::ZERO))
        .collect();
    let mut used = Vec::new();
    let mut pairs = Vec::new();
    for debit in &legs {
        let Some(sold) = debit.row.amount.filter(|m| m.amount < Decimal::ZERO) else {
            continue;
        };
        if debit.row.order_id.is_some() {
            continue;
        }
        let credit = credits.iter().find(|c| {
            !used.contains(&c.index)
                && c.row.order_id.is_none()
                && c.row.booked_on == debit.row.booked_on
                && c.row.time == debit.row.time
                && c.row
                    .amount
                    .is_some_and(|m| m.amount > Decimal::ZERO && m.currency != sold.currency)
        });
        if let Some(&credit) = credit {
            used.push(credit.index);
            pairs.push(FxPair {
                debit: debit.clone(),
                credit: credit.clone(),
            });
        }
    }
    pairs.sort_by_key(|p| (p.debit.row.booked_on, p.debit.row.time.clone()));
    pairs
}
