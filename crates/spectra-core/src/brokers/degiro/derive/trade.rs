//! Trades. DEGIRO writes one order as several rows sharing an Order Id: one
//! or more trade rows (`Koop 10 @ 45,5 EUR`; several for partial fills), a
//! fee row and, for a foreign-currency order, an FX credit/debit pair. The
//! FX rate sits on the foreign-currency leg, quoted as foreign units per one
//! unit of the settlement currency; the other leg is the settled amount.

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;

use super::{Draft, Pool, PoolRow};
use crate::brokers::degiro::format::parse_number;
use crate::brokers::degiro::rules::RowKind;
use crate::{Currency, Decimal, Money, Trade, TradeSide, TransactionDetails, TransactionType};

pub(super) fn group(pool: &mut Pool) {
    let mut orders: Vec<(String, Vec<PoolRow>)> = Vec::new();
    let mut by_id: HashMap<String, usize> = HashMap::new();
    for row in pool.open() {
        let Some(order_id) = &row.row.order_id else {
            continue;
        };
        let slot = *by_id.entry(order_id.clone()).or_insert_with(|| {
            orders.push((order_id.clone(), Vec::new()));
            orders.len() - 1
        });
        orders[slot].1.push(row.clone());
    }
    for (_, rows) in orders {
        if let Some(draft) = trade_draft(pool, &rows) {
            pool.emit(draft);
            // Accrued interest bought or sold with a bond is interest, not
            // part of the bond's cost or proceeds (unless settled through
            // FX, see `trade_draft`).
            for accrued in rows.iter().filter(|r| r.kind == RowKind::AccruedInterest) {
                if pool.is_open(accrued.index) {
                    pool.group(TransactionType::Interest, &[accrued.index]);
                }
            }
        }
    }
}

/// One fill: `Koop 10 @ 45,5 EUR`; quantities may group thousands
/// with dots (`Koop 1.281 @ 0,382 EUR`).
struct Fill {
    side: TradeSide,
    quantity: Decimal,
    price: Decimal,
    amount: Money,
}

fn fill(row: &PoolRow) -> Option<Fill> {
    static TRADE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?i)^(Koop|Buy|Verkoop|Sell) ([\d.]+(?:,\d+)?) @ ([\d.]+(?:,\d+)?) ([A-Z]{3})$",
        )
        .expect("valid pattern")
    });
    let captures = TRADE.captures(row.row.description.trim())?;
    let side = match row.kind {
        RowKind::Buy => TradeSide::Buy,
        RowKind::Sell => TradeSide::Sell,
        _ => return None,
    };
    let amount = row.row.amount?;
    let currency = Currency::new(&captures[4]).ok()?;
    (amount.currency == currency).then_some(())?;
    Some(Fill {
        side,
        quantity: parse_number(&captures[2])?,
        price: parse_number(&captures[3])?,
        amount,
    })
}

/// The Trade made of one order's rows, or `None` if they do not form one
/// (then the rows stay Unclassified for the user to review).
fn trade_draft(pool: &Pool, rows: &[PoolRow]) -> Option<Draft> {
    let fills: Vec<(usize, Fill)> = rows
        .iter()
        .filter(|r| matches!(r.kind, RowKind::Buy | RowKind::Sell))
        .map(|r| fill(r).map(|f| (r.index, f)))
        .collect::<Option<_>>()?;
    let (_, first) = fills.first()?;
    let side = first.side;
    let currency = first.amount.currency;
    if fills
        .iter()
        .any(|(_, f)| f.side != side || f.amount.currency != currency)
    {
        return None;
    }
    let fees: Vec<&PoolRow> = rows
        .iter()
        .filter(|r| r.kind == RowKind::TransactionFee && r.row.amount.is_some())
        .collect();
    let fx: Vec<&PoolRow> = rows
        .iter()
        .filter(|r| {
            matches!(r.kind, RowKind::FxCredit | RowKind::FxDebit) && r.row.amount.is_some()
        })
        .collect();

    let fx_rate = fx.iter().find_map(|r| r.row.fx);
    let settlement = fx
        .iter()
        .find(|r| r.row.fx.is_none())
        .and_then(|r| r.row.amount)
        .map_or(currency, |m| m.currency);
    let fee_currency = fees
        .first()
        .and_then(|r| r.row.amount)
        .map_or(settlement, |m| m.currency);
    if fees
        .iter()
        .any(|r| r.row.amount.is_some_and(|m| m.currency != fee_currency))
    {
        return None;
    }

    let quantity: Decimal = fills.iter().map(|(_, f)| f.quantity).sum();
    let gross: Decimal = fills.iter().map(|(_, f)| f.amount.amount.abs()).sum();
    let price = if fills.iter().all(|(_, f)| f.price == first.price) {
        first.price
    } else {
        (gross / quantity).round_dp(6).normalize()
    };
    let fee_total: Decimal = fees
        .iter()
        .filter_map(|r| r.row.amount)
        .map(|m| -m.amount)
        .sum();

    let mut indices: Vec<usize> = fills.iter().map(|(i, _)| *i).collect();
    indices.extend(fees.iter().map(|r| r.index));
    indices.extend(fx.iter().map(|r| r.index));
    // Accrued interest in another currency than the settlement is settled
    // through the order's FX legs: it stays part of the Trade, as booking it
    // apart as well would count it twice.
    indices.extend(
        rows.iter()
            .filter(|r| r.kind == RowKind::AccruedInterest)
            .filter(|r| r.row.amount.is_some_and(|m| m.currency != settlement))
            .map(|r| r.index),
    );
    let settled: Decimal = indices
        .iter()
        .filter_map(|&i| pool.row(i).row.amount)
        .filter(|m| m.currency == settlement)
        .map(|m| m.amount)
        .sum();
    let primary = &pool.row(indices[0]).row;
    let executed_at = primary
        .booked_on
        .and_time(chrono::NaiveTime::parse_from_str(&primary.time, "%H:%M").unwrap_or_default());

    let transaction_type = match side {
        TradeSide::Buy => TransactionType::Buy,
        TradeSide::Sell => TransactionType::Sell,
    };
    let settled = Money::new(settled, settlement);
    let mut draft = Draft::new(pool, transaction_type, &indices);
    draft.amount = Some(settled);
    draft.details = TransactionDetails::Trade(Trade {
        side,
        quantity,
        price: Money::new(price, currency),
        gross: Money::new(gross, currency),
        fees: Money::new(fee_total, fee_currency),
        fx_rate,
        settled,
        executed_at,
    });
    Some(draft)
}
