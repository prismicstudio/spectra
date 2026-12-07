//! Corporate Actions. DEGIRO books a split or ISIN change as a pair of rows
//! without Order Id: the old units going out and the new units (possibly of
//! a new Instrument) coming in. Phrasings vary (`SPLIT AANPASSING: 10 X @
//! 45,5 EUR (ISIN)`, `STOCK SPLIT: Buy 40 X@11,375 EUR`, `ISIN CHANGE: …`,
//! `WIJZIGING ISIN: Verkoop 5 @ 22,795 EUR`, `PRODUCTWIJZIGING: Koop …`),
//! with or without the product name before the `@`; some carry a
//! Buy/Sell word, some only a signed amount (negative = units in, like a
//! Buy), some neither. Amounts, when present, cancel out.
//!
//! Pairing is per booking date: an out and an in row of the same ISIN first,
//! then rows of the same ISIN whose direction is unknown, then — if exactly
//! two rows are left that day — those two (an ISIN change, or a split pair
//! that spans two ISINs). Anything unpaired stays Unclassified.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use regex::Regex;

use super::{Draft, Pool, PoolRow, is_isin};
use crate::brokers::degiro::format::parse_number;
use crate::brokers::degiro::rules::RowKind;
use crate::{
    CorporateAction, CorporateActionLeg, Decimal, InstrumentRef, Money, TransactionDetails,
    TransactionType,
};

pub(super) fn group(pool: &mut Pool) {
    let mut by_date: BTreeMap<NaiveDate, Vec<Leg>> = BTreeMap::new();
    for row in pool.open_of(RowKind::CorporateAction) {
        if row.row.order_id.is_some() {
            continue;
        }
        if let Some(leg) = leg(&row) {
            by_date.entry(row.row.booked_on).or_default().push(leg);
        }
    }
    for legs in by_date.into_values() {
        for (from, to, direction_known) in pairs(legs) {
            let mut draft = Draft::new(
                pool,
                TransactionType::CorporateAction,
                &[from.index, to.index],
            );
            draft.instrument = Some(to.instrument.clone());
            draft.amount = None;
            draft.details = TransactionDetails::CorporateAction(CorporateAction {
                from: from.into_leg(),
                effective_at: to.at,
                to: to.into_leg(),
                direction_known,
            });
            pool.emit(draft);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    In,
    Out,
}

/// One parsed corporate-action row.
#[derive(Debug, Clone)]
struct Leg {
    index: usize,
    instrument: InstrumentRef,
    quantity: Decimal,
    side: Option<Side>,
    amount: Option<Money>,
    at: NaiveDateTime,
}

impl Leg {
    fn into_leg(self) -> CorporateActionLeg {
        CorporateActionLeg {
            instrument: self.instrument,
            quantity: self.quantity,
        }
    }
}

fn leg(row: &PoolRow) -> Option<Leg> {
    static PATTERN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?i)^[^:]+:\s*(?:(Koop|Buy|Verkoop|Sell)\s+)?([\d.]+(?:,\d+)?)(?:\s+(.+?))?\s*@\s*[\d.]+(?:,\d+)?\s*[A-Z]{3}(?:\s*\(([A-Z0-9]{12})\))?\s*$",
        )
        .expect("valid pattern")
    });
    let r = &row.row;
    let captures = PATTERN.captures(r.description.trim())?;
    let quantity = parse_number(&captures[2]).filter(|q| *q > Decimal::ZERO)?;
    let named = captures.get(4).map(|m| m.as_str().to_uppercase());
    let isin = match named {
        Some(isin) if is_isin(&isin) => isin,
        _ if is_isin(&r.isin) => r.isin.clone(),
        _ => return None,
    };
    let name = if isin == r.isin && !r.product.is_empty() {
        r.product.clone()
    } else {
        captures
            .get(3)
            .map_or_else(|| r.product.clone(), |m| m.as_str().to_owned())
    };
    let amount = r.amount.filter(|m| !m.amount.is_zero());
    let side = match captures.get(1).map(|m| m.as_str().to_lowercase()) {
        Some(word) if word == "koop" || word == "buy" => Some(Side::In),
        Some(_) => Some(Side::Out),
        None => amount.map(|m| {
            if m.amount.is_sign_negative() {
                Side::In
            } else {
                Side::Out
            }
        }),
    };
    let time = NaiveTime::parse_from_str(&r.time, "%H:%M").unwrap_or_default();
    Some(Leg {
        index: row.index,
        instrument: InstrumentRef { isin, name },
        quantity,
        side,
        amount,
        at: r.booked_on.and_time(time),
    })
}

/// Pairs one day's legs into (from, to, direction known).
fn pairs(mut legs: Vec<Leg>) -> Vec<(Leg, Leg, bool)> {
    let mut found = Vec::new();
    // An out and an in leg of the same Instrument; then same-Instrument legs
    // where at most one says its direction.
    for strict in [true, false] {
        let mut i = 0;
        while i < legs.len() {
            let partner = (0..legs.len()).find(|&j| {
                j != i
                    && legs[j].instrument.isin == legs[i].instrument.isin
                    && compatible(&legs[i], &legs[j])
                    && (!strict
                        || (legs[i].side == Some(Side::Out) && legs[j].side == Some(Side::In)))
            });
            match partner {
                Some(j) => {
                    let (a, b) = take_two(&mut legs, i, j);
                    found.push(orient(a, b));
                    i = 0;
                }
                None => i += 1,
            }
        }
    }
    if legs.len() == 2 && compatible(&legs[0], &legs[1]) {
        let (a, b) = take_two(&mut legs, 0, 1);
        found.push(orient(a, b));
    }
    found
}

/// Whether two legs can be the two sides of one Corporate Action.
fn compatible(a: &Leg, b: &Leg) -> bool {
    let sides_fit = match (a.side, b.side) {
        (Some(x), Some(y)) => x != y,
        _ => true,
    };
    let amounts_cancel = match (a.amount, b.amount) {
        (Some(x), Some(y)) => x.currency == y.currency && (x.amount + y.amount).is_zero(),
        (None, None) => true,
        _ => false,
    };
    sides_fit && amounts_cancel
}

fn take_two(legs: &mut Vec<Leg>, i: usize, j: usize) -> (Leg, Leg) {
    let (first, second) = if i > j { (i, j) } else { (j, i) };
    let a = legs.remove(first);
    let b = legs.remove(second);
    (a, b)
}

/// (from, to, direction known). Without any direction the older row (later
/// in the newest-first file) is provisionally `from`.
fn orient(a: Leg, b: Leg) -> (Leg, Leg, bool) {
    match (a.side, b.side) {
        (Some(Side::Out), _) | (_, Some(Side::In)) => (a, b, true),
        (Some(Side::In), _) | (_, Some(Side::Out)) => (b, a, true),
        (None, None) if a.index > b.index => (a, b, false),
        (None, None) => (b, a, false),
    }
}
