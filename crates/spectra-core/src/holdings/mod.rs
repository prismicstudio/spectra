//! Holdings: replayed from an Account's Trades and Corporate
//! Actions, with Average Cost tracked in the Instrument's trading currency
//! and in the Base Currency (the amounts actually settled, fees included,
//! converted at the reference rate of the Trade date).
//!
//! Each Trade or Corporate Action becomes a [`Change`] booked through
//! [`cost_method::book`], once per currency ([`Ledger`]). An ISIN change moves
//! the whole Holding (cost and Realized P/L) to the new Instrument.
//! Portfolio Holdings sum the Account ones. A Holding whose Instrument has
//! Unclassified Transactions carries a quantity warning: an unrecognised
//! row may have changed it.

mod cost_method;

use std::collections::{BTreeMap, BTreeSet};

use rust_decimal::RoundingStrategy;
use serde::{Deserialize, Serialize};

use cost_method::{Change, CostMethod, Held};

use crate::market::{FxRates, Valuation};
use crate::{
    AccountId, CorporateAction, Currency, Decimal, InstrumentRef, Money, Result, Spectra, Trade,
    TradeSide, Transaction, TransactionDetails, TransactionQuery, TransactionType,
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
pub struct HoldingCost {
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
    pub trading: Option<HoldingCost>,
    /// In the Base Currency (settled amounts at each Trade date's reference
    /// rate); `None` while a rate is missing.
    pub base: Option<HoldingCost>,
    /// An Unclassified Transaction concerns this Instrument (or an ISIN it
    /// had before), so the quantity may be wrong until it is reviewed.
    pub quantity_warning: bool,
    /// ISINs this Holding was known by before ISIN changes, oldest first.
    pub previous_isins: Vec<String>,
    /// Market value at the latest close of the chosen Listing, in the
    /// trading currency and the Base Currency; `None` while unpriced or closed.
    pub valuation: Option<Valuation>,
}

impl Spectra {
    /// Holdings of one Account or of the Portfolio, ordered by Instrument name.
    pub fn list_holdings(&self, query: &HoldingQuery) -> Result<Vec<Holding>> {
        let transactions = self.list_transactions(&TransactionQuery {
            account: query.account,
            types: vec![
                TransactionType::Buy,
                TransactionType::Sell,
                TransactionType::CorporateAction,
                TransactionType::Unclassified,
            ],
            ..TransactionQuery::default()
        })?;
        let unclassified: BTreeSet<Key> = transactions
            .iter()
            .filter(|t| t.transaction_type == TransactionType::Unclassified)
            .filter_map(|t| Some((Some(t.account_id.0), t.instrument.as_ref()?.isin.clone())))
            .collect();
        let rates = self.fx_rates()?;
        let to_base = ToBase {
            currency: self.base_currency()?,
            rates: &rates,
        };
        let (mut books, _) = replay(
            CostMethod::default(),
            &to_base,
            transactions,
            &mut |_, _| {},
        );
        for (key, book) in &mut books {
            book.quantity_warning = std::iter::once(&key.1)
                .chain(&book.previous_isins)
                .any(|isin| unclassified.contains(&(key.0, isin.clone())));
        }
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
        self.value_holdings(&mut holdings, &to_base)?;
        Ok(holdings)
    }
}

/// Units held per ISIN after a day that changed them.
pub(crate) type Quantities = BTreeMap<String, Decimal>;

/// Quantities after each day that changed them, oldest first.
pub(crate) type Timeline = Vec<(chrono::NaiveDate, Quantities)>;

/// A Corporate Action that changed the number of units: `ratio` units of
/// `isin` (the Instrument after it) for each unit held before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Split {
    pub date: chrono::NaiveDate,
    pub isin: String,
    pub ratio: Decimal,
}

impl Spectra {
    /// The quantity held of each Instrument (one Account's, or summed over
    /// the Portfolio) after every day a Trade or Corporate Action changed
    /// it, oldest first, and the splits among those Corporate Actions.
    /// Instruments not held are left out.
    pub(crate) fn quantity_timeline(
        &self,
        account: Option<AccountId>,
        to_base: &ToBase<'_>,
    ) -> Result<(Timeline, Vec<Split>)> {
        let transactions = self.list_transactions(&TransactionQuery {
            account,
            types: vec![
                TransactionType::Buy,
                TransactionType::Sell,
                TransactionType::CorporateAction,
            ],
            ..TransactionQuery::default()
        })?;
        let mut timeline = Timeline::new();
        let (_, mut splits) = replay(
            CostMethod::default(),
            to_base,
            transactions,
            &mut |day, books| {
                let mut held = Quantities::new();
                for ((_, isin), book) in books {
                    if !book.quantity.is_zero() {
                        *held.entry(isin.clone()).or_default() += book.quantity;
                    }
                }
                match timeline.last_mut() {
                    Some((last, quantities)) if *last == day => *quantities = held,
                    _ => timeline.push((day, held)),
                }
            },
        );
        // Every Account holding the Instrument books the same split.
        splits.dedup();
        Ok((timeline, splits))
    }
}

/// Converts into the Base Currency at the reference rate of a date.
pub(crate) struct ToBase<'a> {
    pub currency: Currency,
    pub rates: &'a FxRates,
}

impl ToBase<'_> {
    pub fn convert(&self, money: Money, on: chrono::NaiveDate) -> Option<Money> {
        self.rates.convert(money, self.currency, on)
    }

    pub fn convert_latest(&self, money: Money) -> Option<Money> {
        self.rates.convert_latest(money, self.currency)
    }
}

/// Quantity, cost and Realized P/L in one currency. `None` once the
/// currency became ambiguous.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Ledger {
    currency: Currency,
    held: Held,
    realized: Decimal,
}

impl Ledger {
    fn cost(&self) -> HoldingCost {
        let money = |amount: Decimal, dp: u32| {
            Money::new(
                amount
                    .round_dp_with_strategy(dp, RoundingStrategy::MidpointAwayFromZero)
                    .normalize(),
                self.currency,
            )
        };
        HoldingCost {
            average_cost: money(self.held.average_cost(), 4),
            cost_value: money(self.held.cost, 2),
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
    quantity_warning: bool,
    previous_isins: Vec<String>,
}

impl Book {
    fn holding(self) -> Holding {
        Holding {
            account_id: self.account,
            instrument: self.instrument,
            quantity: self.quantity.normalize(),
            closed: self.quantity.is_zero(),
            trading: self.trading.map(|l| l.cost()),
            base: self.base.map(|l| l.cost()),
            quantity_warning: self.quantity_warning,
            previous_isins: self.previous_isins,
            valuation: None,
        }
    }
}

/// What changes a Holding, in the order it happened.
enum Event {
    Trade(Trade),
    CorporateAction(CorporateAction),
}

/// Books every Trade and Corporate Action in execution order, keyed by
/// (Account, ISIN). `observe` sees the books after each event, with the
/// day it happened. Also returns the splits booked, in order.
fn replay(
    method: CostMethod,
    to_base: &ToBase<'_>,
    transactions: Vec<Transaction>,
    observe: &mut dyn FnMut(chrono::NaiveDate, &BTreeMap<Key, Book>),
) -> (BTreeMap<Key, Book>, Vec<Split>) {
    let mut events: Vec<(Transaction, Event)> = transactions
        .into_iter()
        .filter_map(|t| {
            let event = match (&t.details, &t.instrument) {
                (TransactionDetails::Trade(trade), Some(_)) => Event::Trade(trade.clone()),
                (TransactionDetails::CorporateAction(action), _) => {
                    Event::CorporateAction(action.clone())
                }
                _ => return None,
            };
            Some((t, event))
        })
        .collect();
    events.sort_by_key(|(t, event)| {
        let at = match event {
            Event::Trade(trade) => trade.executed_at,
            Event::CorporateAction(action) => action.effective_at,
        };
        (at, t.id.0)
    });

    let mut books: BTreeMap<Key, Book> = BTreeMap::new();
    let mut splits = Vec::new();
    for (transaction, event) in events {
        let day = match event {
            Event::Trade(trade) => {
                let day = trade.executed_at.date();
                book_trade(method, to_base, &mut books, transaction, &trade);
                day
            }
            Event::CorporateAction(action) => {
                let day = action.effective_at.date();
                splits.extend(book_corporate_action(
                    method,
                    &mut books,
                    transaction.account_id,
                    action,
                ));
                day
            }
        };
        observe(day, &books);
    }
    (books, splits)
}

fn book_trade(
    method: CostMethod,
    to_base: &ToBase<'_>,
    books: &mut BTreeMap<Key, Book>,
    transaction: Transaction,
    trade: &Trade,
) {
    let instrument = transaction.instrument.expect("filtered on Instrument");
    let book = books
        .entry((Some(transaction.account_id.0), instrument.isin.clone()))
        .or_insert_with(|| Book {
            account: Some(transaction.account_id),
            instrument: instrument.clone(),
            quantity: Decimal::ZERO,
            trading: Some(empty(trade.gross.currency)),
            base: Some(empty(to_base.currency)),
            quantity_warning: false,
            previous_isins: Vec::new(),
        });
    book.instrument = instrument;
    book.quantity += match trade.side {
        TradeSide::Buy => trade.quantity,
        TradeSide::Sell => -trade.quantity,
    };
    book.trading = book.trading.and_then(|ledger| {
        let cash = trading_cash(trade, to_base)?;
        post(method, ledger, trade, cash)
    });
    book.base = book.base.and_then(|ledger| {
        let cash = to_base.convert(settled_cash(trade, to_base)?, trade.executed_at.date())?;
        post(method, ledger, trade, cash)
    });
}

/// Replaces the `from` units by the `to` units at unchanged total cost,
/// moving the Holding to the `to` Instrument when the ISIN changed. A
/// Corporate Action on nothing held changes nothing. Returns the split it
/// was, if it changed the number of units.
fn book_corporate_action(
    method: CostMethod,
    books: &mut BTreeMap<Key, Book>,
    account: AccountId,
    mut action: CorporateAction,
) -> Option<Split> {
    let held = |isin: &str, books: &BTreeMap<Key, Book>| {
        books
            .get(&(Some(account.0), isin.to_owned()))
            .map(|b| b.quantity)
    };
    if !action.direction_known
        && held(&action.from.instrument.isin, books) != Some(action.from.quantity)
        && held(&action.to.instrument.isin, books) == Some(action.to.quantity)
    {
        std::mem::swap(&mut action.from, &mut action.to);
    }
    let mut book = books.remove(&(Some(account.0), action.from.instrument.isin.clone()))?;
    // A Corporate Action into a new ISIN that covers only part of the units
    // (a reverse split whose fractional remainder DEGIRO settles in cash
    // separately) moves only that part; the rest stays on the old ISIN.
    if action.from.instrument.isin != action.to.instrument.isin
        && !action.from.quantity.is_zero()
        && book.quantity > action.from.quantity
    {
        let moved = carve(method, &mut book, action.from.quantity);
        books.insert((Some(account.0), book.instrument.isin.clone()), book);
        book = moved;
    }
    let split = (action.from.quantity != action.to.quantity && !action.from.quantity.is_zero())
        .then(|| Split {
            date: action.effective_at.date(),
            isin: action.to.instrument.isin.clone(),
            ratio: action.to.quantity / action.from.quantity,
        });
    let quantity = book.quantity - action.from.quantity + action.to.quantity;
    let requantify = |ledger: Option<Ledger>| {
        ledger.map(|mut ledger| {
            cost_method::book(method, &mut ledger.held, Change::Requantify { quantity });
            ledger
        })
    };
    book.quantity = quantity;
    book.trading = requantify(book.trading);
    book.base = requantify(book.base);
    if action.from.instrument.isin != action.to.instrument.isin {
        book.previous_isins.push(action.from.instrument.isin);
    }
    book.instrument = action.to.instrument;
    let key = (Some(account.0), book.instrument.isin.clone());
    match books.remove(&key) {
        Some(existing) => {
            books.insert(key, merge(existing, book));
        }
        None => {
            books.insert(key, book);
        }
    }
    split
}

/// Takes `quantity` units out of `book` at their share of its cost, as a
/// Book of their own; no Realized P/L.
fn carve(method: CostMethod, book: &mut Book, quantity: Decimal) -> Book {
    let mut moved = book.clone();
    moved.quantity = quantity;
    book.quantity -= quantity;
    let take = |ledger: &mut Option<Ledger>| {
        ledger.as_mut().map(|ledger| {
            let before = ledger.held.cost;
            cost_method::book(
                method,
                &mut ledger.held,
                Change::Dispose {
                    quantity,
                    proceeds: Decimal::ZERO,
                },
            );
            Ledger {
                currency: ledger.currency,
                held: Held {
                    quantity,
                    cost: before - ledger.held.cost,
                },
                realized: Decimal::ZERO,
            }
        })
    };
    moved.trading = take(&mut book.trading);
    moved.base = take(&mut book.base);
    moved
}

/// Two Holdings of the same Instrument as one.
fn merge(mut total: Book, book: Book) -> Book {
    total.instrument = book.instrument;
    total.quantity += book.quantity;
    total.trading = add(total.trading, book.trading);
    total.base = add(total.base, book.base);
    total.quantity_warning |= book.quantity_warning;
    for isin in book.previous_isins {
        if !total.previous_isins.contains(&isin) {
            total.previous_isins.push(isin);
        }
    }
    total
}

fn empty(currency: Currency) -> Ledger {
    Ledger {
        currency,
        held: Held::default(),
        realized: Decimal::ZERO,
    }
}

/// Books one Trade whose signed net cash in the ledger's currency is `cash`.
fn post(method: CostMethod, mut ledger: Ledger, trade: &Trade, cash: Money) -> Option<Ledger> {
    if cash.currency != ledger.currency {
        return None;
    }
    let change = match trade.side {
        TradeSide::Buy => Change::Acquire {
            quantity: trade.quantity,
            cost: -cash.amount,
        },
        TradeSide::Sell => Change::Dispose {
            quantity: trade.quantity,
            proceeds: cash.amount,
        },
    };
    ledger.realized += cost_method::book(method, &mut ledger.held, change);
    Some(ledger)
}

/// Signed net cash of a Trade in its trading currency: gross with fees
/// converted. `None` if the fees cannot be converted.
fn trading_cash(trade: &Trade, to_base: &ToBase<'_>) -> Option<Money> {
    let currency = trade.gross.currency;
    let fees = fees_in(trade, currency, to_base)?;
    let amount = match trade.side {
        TradeSide::Buy => -(trade.gross.amount + fees),
        TradeSide::Sell => trade.gross.amount - fees,
    };
    Some(Money::new(amount, currency))
}

/// Signed net cash of a Trade in its settlement currency, fees included even
/// when they were charged in another currency (and so are not in
/// [`Trade::settled`]). `None` if those fees cannot be converted.
fn settled_cash(trade: &Trade, to_base: &ToBase<'_>) -> Option<Money> {
    let currency = trade.settled.currency;
    if trade.fees.currency == currency {
        return Some(trade.settled);
    }
    let fees = fees_in(trade, currency, to_base)?;
    Some(Money::new(trade.settled.amount - fees, currency))
}

/// A Trade's fees (positive) in `currency`: at the Trade's own FX rate when
/// it converts between the two, else at the reference rate of the Trade date.
fn fees_in(trade: &Trade, currency: Currency, to_base: &ToBase<'_>) -> Option<Decimal> {
    let fees = trade.fees;
    if fees.currency == currency || fees.amount.is_zero() {
        return Some(fees.amount);
    }
    let (trading, settlement) = (trade.gross.currency, trade.settled.currency);
    match trade.fx_rate {
        Some(rate) if fees.currency == settlement && currency == trading => {
            Some(fees.amount * rate)
        }
        Some(rate) if fees.currency == trading && currency == settlement && !rate.is_zero() => {
            Some(fees.amount / rate)
        }
        _ => to_base
            .rates
            .convert(fees, currency, trade.executed_at.date())
            .map(|m| m.amount),
    }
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
                let instrument = total.instrument.clone();
                let merged = merge(total.clone(), book);
                *total = Book {
                    instrument,
                    ..merged
                };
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
    a.held.quantity += b.held.quantity;
    a.held.cost += b.held.cost;
    a.realized += b.realized;
    Some(a)
}
