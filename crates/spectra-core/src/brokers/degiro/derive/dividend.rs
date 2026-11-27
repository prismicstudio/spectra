//! Dividends. A `Dividend` row pairs with the `Dividendbelasting` row of the
//! same Instrument, value date and currency (its Withholding Tax). Tax rows
//! without a Dividend stay Dividend Tax.
//!
//! A Dividend paid in a foreign currency is settled by an automatic FX pair
//! without Order Id, Product or ISIN, booked a day or more later, which may
//! cover several Dividends across Instruments (see [`settle`]).

use rust_decimal::RoundingStrategy;

use super::fx_conversion::{self, FxPair};
use super::{Draft, Pool, PoolRow};
use crate::brokers::degiro::rules::RowKind;
use crate::{Decimal, Dividend, Money, TransactionDetails, TransactionType};

/// One Dividend being assembled from its rows.
struct Plan {
    dividend: PoolRow,
    tax: Option<PoolRow>,
    net: Money,
    settled: Option<Money>,
    /// The settling FX pair's rows; on the newest Dividend it settles.
    fx_rows: Vec<usize>,
}

pub(super) fn group(pool: &mut Pool) {
    let mut plans = pair_taxes(pool);
    settle(pool, &mut plans);
    for plan in plans {
        let draft = draft(pool, plan);
        pool.emit(draft);
    }
    for tax in pool.open_of(RowKind::DividendTax) {
        pool.group(TransactionType::DividendTax, &[tax.index]);
    }
}

fn pair_taxes(pool: &Pool) -> Vec<Plan> {
    let taxes = pool.open_of(RowKind::DividendTax);
    let mut plans: Vec<Plan> = Vec::new();
    for dividend in pool.open_of(RowKind::Dividend) {
        let Some(gross) = dividend.row.amount else {
            continue;
        };
        let tax = taxes
            .iter()
            .find(|t| {
                !plans
                    .iter()
                    .any(|p| p.tax.as_ref().is_some_and(|pt| pt.index == t.index))
                    && t.row.isin == dividend.row.isin
                    && t.row.value_date == dividend.row.value_date
                    && t.row.amount.is_some_and(|m| m.currency == gross.currency)
            })
            .cloned();
        let withheld = tax_withheld(tax.as_ref());
        plans.push(Plan {
            net: Money::new(gross.amount - withheld, gross.currency),
            dividend,
            tax,
            settled: None,
            fx_rows: Vec::new(),
        });
    }
    plans.sort_by_key(|p| (p.dividend.row.booked_on, p.dividend.row.time.clone()));
    plans
}

/// Each automatic FX pair, oldest first, settles the not-yet-settled
/// Dividends in the currency it sells, booked before it, whose Net Dividends
/// sum exactly to the amount sold: the oldest-first window that ends at the
/// pair. The bought amount is split pro rata to the Net Dividends (cents,
/// remainder to the newest). Pairs that settle nothing are FX Conversions.
fn settle(pool: &Pool, plans: &mut [Plan]) {
    for pair in fx_conversion::open_pairs(pool) {
        let sold = pair.sold();
        let pair_at = (pair.debit.row.booked_on, pair.debit.row.time.as_str());
        let candidates: Vec<usize> = (0..plans.len())
            .filter(|&i| {
                let p = &plans[i];
                p.settled.is_none()
                    && p.net.currency == sold.currency
                    && (p.dividend.row.booked_on, p.dividend.row.time.as_str()) < pair_at
            })
            .collect();
        let window = (0..candidates.len())
            .map(|start| &candidates[start..])
            .find(|window| {
                window.iter().map(|&i| plans[i].net.amount).sum::<Decimal>() == sold.amount
            });
        if let Some(window) = window {
            allocate(plans, window, &pair);
        }
    }
}

fn allocate(plans: &mut [Plan], window: &[usize], pair: &FxPair) {
    let bought = pair.bought();
    let total_net: Decimal = window.iter().map(|&i| plans[i].net.amount).sum();
    let mut remaining = bought.amount;
    for (n, &i) in window.iter().enumerate() {
        let share = if n + 1 == window.len() {
            remaining
        } else {
            (bought.amount * plans[i].net.amount / total_net)
                .round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
        };
        remaining -= share;
        plans[i].settled = Some(Money::new(share, bought.currency));
    }
    let newest = *window.last().expect("windows are not empty");
    plans[newest].fx_rows = vec![pair.debit.index, pair.credit.index];
}

fn tax_withheld(tax: Option<&PoolRow>) -> Decimal {
    tax.and_then(|t| t.row.amount)
        .map_or(Decimal::ZERO, |m| -m.amount)
}

fn draft(pool: &Pool, plan: Plan) -> Draft {
    let gross = plan.dividend.row.amount.expect("dividends with an amount");
    let mut rows = vec![plan.dividend.index];
    rows.extend(plan.tax.as_ref().map(|t| t.index));
    rows.extend(plan.fx_rows);
    let mut draft = Draft::new(pool, TransactionType::Dividend, &rows);
    // The cash it brought in: settled where the broker converted it.
    draft.amount = Some(plan.settled.unwrap_or(plan.net));
    draft.details = TransactionDetails::Dividend(Dividend {
        gross,
        withholding_tax: Money::new(tax_withheld(plan.tax.as_ref()), gross.currency),
        net: plan.net,
        settled: plan.settled,
    });
    draft
}
