//! Holdings: positions replayed from an Account's Trades, with Average Cost
//! tracked in the Instrument's trading currency and in the Base Currency
//! (the amounts actually settled, fees included).
//!
//! Each Trade becomes a [`Movement`] booked through [`cost_basis::book`],
//! once per currency ([`Ledger`]). Portfolio Holdings sum the Account ones.

mod cost_basis;

use std::collections::BTreeMap;

use rust_decimal::RoundingStrategy;
use serde::{Deserialize, Serialize};

use cost_basis::{CostBasisMethod, Movement, Position};

use crate::{
    AccountId, Currency, Decimal, InstrumentRef, Money, Result, Spectra, Trade, TradeSide,
    Transaction, TransactionDetails, TransactionQuery, TransactionType,
};

/// Filter for [`Spectra::list_holdings`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HoldingQuery {
    /// One Account's Holdings, or `None` for the Portfolio (all Accounts combined).
    pub account: Option<AccountId>,
    /// Include Holdings that were fully sold.
    pub include_closed: bool,
}

/// Cost figures of a Holding in one currency.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CostBasis {
    /// Cost per unit held (4 decimals); zero when closed.
    pub average_cost: Money,
    /// Average Cost × quantity (cents).
    pub cost_value: Money,
    /// Gains and losses locked in by Sells (cents).
    pub realized_pl: Money,
}

/// View model of a Holding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Holding {
    /// `None` for a Portfolio Holding.
    pub account_id: Option<AccountId>,
    pub instrument: InstrumentRef,
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
    /// Fully sold: no units left.
    pub closed: bool,
    /// In the trading currency; `None` if Trades used several currencies or
    /// fees could not be converted.
    pub trading: Option<CostBasis>,
    /// In the Base Currency (settled amounts); `None` if settled in several currencies.
    pub base: Option<CostBasis>,
}

impl Spectra {
    /// Holdings of one Account or of the Portfolio, ordered by Instrument name.
    pub fn list_holdings(&self, query: &HoldingQuery) -> Result<Vec<Holding>> {
        let trades = self.list_transactions(&TransactionQuery {
            account: query.account,
            types: vec![TransactionType::Buy, TransactionType::Sell],
            ..TransactionQuery::default()
        })?;
        let mut books = replay(CostBasisMethod::default(), trades);
        if query.account.is_none() {
            books = combine(books);
        }
        let mut holdings: Vec<Holding> = books.into_values().map(Book::holding).collect();
        holdings.retain(|h| query.include_closed || !h.closed);
        holdings.sort_by(|a, b| {
            (
                a.instrument.name.to_lowercase(),
                &a.instrument.isin,
                a.account_id.map(|id| id.0),
            )
                .cmp(&(
                    b.instrument.name.to_lowercase(),
                    &b.instrument.isin,
                    b.account_id.map(|id| id.0),
                ))
        });
        Ok(holdings)
    }
}

/// Position, cost and Realized P/L in one currency. `None` once the
/// currency became ambiguous.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Ledger {
    currency: Currency,
    position: Position,
    realized: Decimal,
}

impl Ledger {
    fn cost_basis(&self) -> CostBasis {
        let money = |amount: Decimal, dp: u32| {
            Money::new(
                amount
                    .round_dp_with_strategy(dp, RoundingStrategy::MidpointAwayFromZero)
                    .normalize(),
                self.currency,
            )
        };
        CostBasis {
            average_cost: money(self.position.average_cost(), 4),
            cost_value: money(self.position.cost, 2),
            realized_pl: money(self.realized, 2),
        }
    }
}

/// (Account id, ISIN); no Account for the Portfolio.
type Key = (Option<i64>, String);

/// Holding state while replaying.
#[derive(Debug, Clone)]
struct Book {
    account: Option<AccountId>,
    instrument: InstrumentRef,
    quantity: Decimal,
    trading: Option<Ledger>,
    base: Option<Ledger>,
}

impl Book {
    fn holding(self) -> Holding {
        Holding {
            account_id: self.account,
            instrument: self.instrument,
            quantity: self.quantity.normalize(),
            closed: self.quantity.is_zero(),
            trading: self.trading.map(|l| l.cost_basis()),
            base: self.base.map(|l| l.cost_basis()),
        }
    }
}

/// Books every Trade in execution order, keyed by (Account, ISIN).
fn replay(method: CostBasisMethod, transactions: Vec<Transaction>) -> BTreeMap<Key, Book> {
    let mut trades: Vec<(Transaction, Trade)> = transactions
        .into_iter()
        .filter_map(|t| match (&t.details, &t.instrument) {
            (TransactionDetails::Trade(trade), Some(_)) => {
                let trade = trade.clone();
                Some((t, trade))
            }
            _ => None,
        })
        .collect();
    trades.sort_by_key(|(t, trade)| (trade.executed_at, t.id.0));

    let mut books: BTreeMap<Key, Book> = BTreeMap::new();
    for (transaction, trade) in trades {
        let instrument = transaction.instrument.expect("filtered on Instrument");
        let book = books
            .entry((Some(transaction.account_id.0), instrument.isin.clone()))
            .or_insert_with(|| Book {
                account: Some(transaction.account_id),
                instrument: instrument.clone(),
                quantity: Decimal::ZERO,
                trading: Some(empty(trade.gross.currency)),
                base: Some(empty(trade.settled.currency)),
            });
        book.instrument = instrument;
        book.quantity += match trade.side {
            TradeSide::Buy => trade.quantity,
            TradeSide::Sell => -trade.quantity,
        };
        book.trading = book.trading.and_then(|ledger| {
            let cash = trading_cash(&trade)?;
            post(method, ledger, &trade, cash)
        });
        book.base = book
            .base
            .and_then(|ledger| post(method, ledger, &trade, trade.settled));
    }
    books
}

fn empty(currency: Currency) -> Ledger {
    Ledger {
        currency,
        position: Position::default(),
        realized: Decimal::ZERO,
    }
}

/// Books one Trade whose signed net cash in the ledger's currency is `cash`.
fn post(method: CostBasisMethod, mut ledger: Ledger, trade: &Trade, cash: Money) -> Option<Ledger> {
    if cash.currency != ledger.currency {
        return None;
    }
    let movement = match trade.side {
        TradeSide::Buy => Movement::Acquire {
            quantity: trade.quantity,
            cost: -cash.amount,
        },
        TradeSide::Sell => Movement::Dispose {
            quantity: trade.quantity,
            proceeds: cash.amount,
        },
    };
    ledger.realized += cost_basis::book(method, &mut ledger.position, movement);
    Some(ledger)
}

/// Signed net cash of a Trade in its trading currency: gross with fees
/// converted at the Trade's FX rate. `None` if the fees cannot be converted.
fn trading_cash(trade: &Trade) -> Option<Money> {
    let currency = trade.gross.currency;
    let fees = if trade.fees.currency == currency || trade.fees.amount.is_zero() {
        trade.fees.amount
    } else if trade.fees.currency == trade.settled.currency {
        trade.fees.amount * trade.fx_rate?
    } else {
        return None;
    };
    let amount = match trade.side {
        TradeSide::Buy => -(trade.gross.amount + fees),
        TradeSide::Sell => trade.gross.amount - fees,
    };
    Some(Money::new(amount, currency))
}

/// Portfolio Holdings: Account Holdings of the same Instrument summed.
fn combine(books: BTreeMap<Key, Book>) -> BTreeMap<Key, Book> {
    let mut combined: BTreeMap<Key, Book> = BTreeMap::new();
    for ((_, isin), book) in books {
        match combined.get_mut(&(None, isin.clone())) {
            None => {
                combined.insert(
                    (None, isin),
                    Book {
                        account: None,
                        ..book
                    },
                );
            }
            Some(total) => {
                total.quantity += book.quantity;
                total.trading = add(total.trading, book.trading);
                total.base = add(total.base, book.base);
            }
        }
    }
    combined
}

fn add(a: Option<Ledger>, b: Option<Ledger>) -> Option<Ledger> {
    let (mut a, b) = (a?, b?);
    if a.currency != b.currency {
        return None;
    }
    a.position.quantity += b.position.quantity;
    a.position.cost += b.position.cost;
    a.realized += b.realized;
    Some(a)
}
