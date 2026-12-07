//! The Portfolio at a glance: its value (Holdings plus cash), net invested
//! capital, total return and its parts, and a daily value history, all in
//! the Base Currency.
//!
//! One [`ToBase`] per query. Flows (Deposits, Withdrawals, Interest, Fees)
//! convert at the rate of their date; positions (Holdings, cash) at the
//! latest rate in the summary and at each day's rate in the history. A
//! figure that needs a missing price or rate is `None`, never zero.

use std::collections::{BTreeMap, HashMap};

use chrono::{Days, NaiveDate};
use rust_decimal::RoundingStrategy;
use serde::{Deserialize, Serialize};

use crate::holdings::ToBase;
use crate::period::{PeriodReturn, SeriesDay, period_returns};
use crate::{
    AccountId, Currency, Decimal, DividendQuery, HoldingQuery, InstrumentRef, Money, Result,
    Spectra, Transaction, TransactionDetails, TransactionQuery, TransactionType,
};

/// Filter for [`Spectra::portfolio_summary`] and [`Spectra::value_history`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortfolioQuery {
    /// One Account, or `None` for the Portfolio.
    pub account: Option<AccountId>,
    /// "This year" is relative to it; the history ends on it.
    pub today: NaiveDate,
}

/// Cash in one currency, derived from every Transaction except Internal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CashBalance {
    pub balance: Money,
    /// At the latest rate (cents); `None` without one.
    pub base: Option<Money>,
}

/// Total return and its parts, in the Base Currency (cents). Each part is
/// `None` while a price or rate it needs is missing, and so is the total.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TotalReturn {
    /// Of the open Holdings, against their Base-Currency cost.
    pub unrealized_pl: Option<Money>,
    /// Of every Holding, open or closed.
    pub realized_pl: Option<Money>,
    /// All-time Net Dividends, each at the rate of its date, less any
    /// Dividend Tax booked apart from a Dividend.
    pub net_dividends: Option<Money>,
    pub interest: Option<Money>,
    /// Standalone Fees as a positive cost (Trade fees are part of cost).
    pub fees: Option<Money>,
    /// Unrealized + Realized P/L + Net Dividends + Interest − Fees.
    pub total: Option<Money>,
    /// Total as a percentage of net invested capital (2 decimals); `None`
    /// unless both are known and net invested capital is positive.
    #[serde(with = "rust_decimal::serde::str_option")]
    pub total_pct: Option<Decimal>,
}

/// The Dashboard's essentials.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortfolioSummary {
    pub base_currency: Currency,
    /// Holdings value + cash value.
    pub value: Option<Money>,
    /// The priced Holdings + cash value: what is known while some Holdings
    /// are [`unpriced`](Self::unpriced) (then `value` is `None`); equal to
    /// `value` otherwise. `None` without the rates the cash needs.
    pub known_value: Option<Money>,
    /// Market value of the open Holdings at the latest closes and rates.
    pub holdings_value: Option<Money>,
    /// Open Holdings without a price or rate, which leave the value unknown.
    pub unpriced: Vec<InstrumentRef>,
    /// Holdings (open or closed) without a Base-Currency cost, for want of
    /// a rate, which leave Realized P/L unknown.
    pub uncosted: Vec<InstrumentRef>,
    /// Per currency, by code.
    pub cash: Vec<CashBalance>,
    pub cash_value: Option<Money>,
    /// Deposits − Withdrawals, each at the rate of its date.
    pub net_invested: Option<Money>,
    pub net_dividends_this_year: Option<Money>,
    pub total_return: TotalReturn,
}

/// The Portfolio's value per day since its first Transaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValueHistory {
    pub base_currency: Currency,
    /// One per calendar day, oldest first.
    pub points: Vec<ValuePoint>,
    /// The Holdings that left days without an exact value, by first such
    /// day.
    pub estimated: Vec<EstimatedSpan>,
}

/// Why a Holding's value on a day is not exact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum EstimateReason {
    /// No close: left out of the value (which is unknown that day).
    NoPrice,
    /// A close but no exchange rate: left out likewise.
    NoRate,
    /// No market data at all for a closed Holding: valued at its last
    /// trade price.
    TradePrice,
}

/// A Holding that had no exact value on some days it was held.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstimatedSpan {
    pub instrument: InstrumentRef,
    /// The ISIN of the Holding it is part of now (it differs after an ISIN
    /// change), to open its detail.
    pub holding_isin: String,
    pub reason: EstimateReason,
    /// The first and last such day; days between may be exact.
    pub from: NaiveDate,
    pub to: NaiveDate,
    /// How many such days.
    pub days: u32,
}

/// The Period Return of the Portfolio over every range.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodReturns {
    pub base_currency: Currency,
    /// One per [`PeriodRange`](crate::PeriodRange), in its order.
    pub returns: Vec<PeriodReturn>,
}

/// One day of [`ValueHistory`] (cents).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValuePoint {
    pub date: NaiveDate,
    /// Holdings at that day's last known close and rate, plus cash at that
    /// day's rate. `None` (a gap) while something held has no close yet or
    /// a rate is missing.
    pub value: Option<Money>,
    /// Like `value`, leaving out Holdings without a close or rate that day;
    /// equal to `value` when nothing is left out. Only for display: Period
    /// Returns use `value`.
    pub known_value: Option<Money>,
    /// `value` counts some Holding at its trade price (no market data).
    pub estimated: bool,
    /// Deposits − Withdrawals up to and including that day.
    pub net_invested: Option<Money>,
}

impl Spectra {
    /// Value, cash, net invested capital and total return of the Portfolio
    /// (or one Account).
    pub fn portfolio_summary(&self, query: &PortfolioQuery) -> Result<PortfolioSummary> {
        let rates = self.fx_rates()?;
        let to_base = ToBase {
            currency: self.base_currency()?,
            rates: &rates,
        };
        let base = to_base.currency;
        let transactions = self.list_transactions(&TransactionQuery {
            account: query.account,
            ..TransactionQuery::default()
        })?;
        let holdings = self.list_holdings(&HoldingQuery {
            account: query.account,
            include_closed: true,
        })?;
        let dividends = self.dividend_summary(&DividendQuery {
            account: query.account,
            today: query.today,
        })?;

        let open: Vec<_> = holdings.iter().filter(|h| !h.closed).collect();
        let base_valuation = |h: &crate::Holding| h.valuation.as_ref()?.base.clone();
        let unpriced = open
            .iter()
            .filter(|h| base_valuation(h).is_none())
            .map(|h| h.instrument.clone())
            .collect();
        let holdings_value = total(
            base,
            open.iter().map(|h| Some(base_valuation(h)?.market_value)),
        );
        let unrealized_pl = total(base, open.iter().map(|h| base_valuation(h)?.unrealized_pl));
        let uncosted = holdings
            .iter()
            .filter(|h| h.base.is_none())
            .map(|h| h.instrument.clone())
            .collect();
        let realized_pl = total(
            base,
            holdings.iter().map(|h| Some(h.base.as_ref()?.realized_pl)),
        );

        let cash: Vec<CashBalance> = cash_balances(&transactions)
            .into_iter()
            .map(|balance| CashBalance {
                balance,
                base: to_base.convert_latest(balance).map(cents),
            })
            .collect();
        let cash_value = total(base, cash.iter().map(|c| c.base));
        let value = total(base, [holdings_value, cash_value]);
        let priced_value = total(
            base,
            open.iter()
                .filter_map(|h| Some(Some(base_valuation(h)?.market_value))),
        );
        let known_value = total(base, [priced_value, cash_value]);

        let flows = |types: &[TransactionType]| {
            total(
                base,
                transactions
                    .iter()
                    .filter(|t| types.contains(&t.transaction_type))
                    .filter_map(|t| t.amount.map(|a| to_base.convert(a, t.date))),
            )
        };
        let net_invested = flows(&[TransactionType::Deposit, TransactionType::Withdrawal]);
        let interest = flows(&[TransactionType::Interest]);
        let fees = flows(&[TransactionType::Fee]).map(|f| Money::new(-f.amount, base));
        // Dividend Tax the broker booked apart from any Dividend (e.g. a
        // later correction) still reduces what the Dividends brought in.
        let unpaired_tax = flows(&[TransactionType::DividendTax]);
        let net_dividends = total(base, [dividends.all_time_base.map(|d| d.net), unpaired_tax]);

        let total_return = total(
            base,
            [
                unrealized_pl,
                realized_pl,
                net_dividends,
                interest,
                fees.map(|f| Money::new(-f.amount, base)),
            ],
        );
        let total_pct = total_return
            .zip(net_invested)
            .filter(|(_, n)| n.amount > Decimal::ZERO)
            .map(|(t, n)| round(t.amount / n.amount * Decimal::ONE_HUNDRED));

        Ok(PortfolioSummary {
            base_currency: base,
            value,
            known_value,
            holdings_value,
            unpriced,
            uncosted,
            cash,
            cash_value,
            net_invested,
            net_dividends_this_year: dividends.this_year_base.map(|d| d.net),
            total_return: TotalReturn {
                unrealized_pl,
                realized_pl,
                net_dividends,
                interest,
                fees,
                total: total_return,
                total_pct,
            },
        })
    }

    /// The daily value of the Portfolio (or one Account) and its net
    /// invested capital, from the first Transaction up to `today`.
    /// Quantities are replayed per day; Holdings are valued at the last
    /// close on or before each day (carried over non-trading days) of the
    /// chosen Listing, and everything at that day's rate.
    pub fn value_history(&self, query: &PortfolioQuery) -> Result<ValueHistory> {
        let rates = self.fx_rates()?;
        let to_base = ToBase {
            currency: self.base_currency()?,
            rates: &rates,
        };
        let base = to_base.currency;
        let mut transactions = self.list_transactions(&TransactionQuery {
            account: query.account,
            to: Some(query.today),
            ..TransactionQuery::default()
        })?;
        transactions.reverse();
        let mut points = Vec::new();
        let Some(first) = transactions.first().map(|t| t.date) else {
            return Ok(ValueHistory {
                base_currency: base,
                points,
                estimated: Vec::new(),
            });
        };

        let (timeline, splits) = self.quantity_timeline(query.account, &to_base)?;
        let closes = self.close_history()?;
        let successor = self.successor_isins(query.account)?;
        let book = CloseBook {
            trade_prices: fallback_trade_prices(&transactions, &timeline, &closes, &successor),
            closes,
            successor,
            splits,
        };

        // The latest name of each ISIN, for the Holdings left unpriced.
        let names: HashMap<String, InstrumentRef> = transactions
            .iter()
            .filter_map(|t| t.instrument.clone())
            .map(|i| (i.isin.clone(), i))
            .collect();
        let mut spans: BTreeMap<(String, EstimateReason), EstimatedSpan> = BTreeMap::new();
        let mut flows = transactions.iter().peekable();
        let mut changes = timeline.iter().peekable();
        let mut held = &crate::holdings::Quantities::new();
        let mut cash: BTreeMap<Currency, Decimal> = BTreeMap::new();
        let mut net_invested = Some(Decimal::ZERO);
        let mut day = first;
        while day <= query.today {
            while let Some(t) = flows.next_if(|t| t.date <= day) {
                for money in cash_effect(t) {
                    *cash.entry(money.currency).or_default() += money.amount;
                }
                if matches!(
                    t.transaction_type,
                    TransactionType::Deposit | TransactionType::Withdrawal
                ) && let Some(amount) = t.amount
                {
                    net_invested = net_invested
                        .zip(to_base.convert(amount, t.date))
                        .map(|(n, a)| n + a.amount);
                }
            }
            while let Some((_, quantities)) = changes.next_if(|(d, _)| *d <= day) {
                held = quantities;
            }
            let mut estimated = false;
            let holdings: Vec<Option<Money>> = held
                .iter()
                .map(|(isin, quantity)| {
                    let quote = book.quote_on(isin, day);
                    let value = quote.and_then(|(close, _)| {
                        to_base.convert(Money::new(close.amount * quantity, close.currency), day)
                    });
                    let reason = match (quote, value) {
                        (None, _) => Some(EstimateReason::NoPrice),
                        (Some(_), None) => Some(EstimateReason::NoRate),
                        (Some((_, true)), Some(_)) => Some(EstimateReason::TradePrice),
                        (Some((_, false)), Some(_)) => None,
                    };
                    if let Some(reason) = reason {
                        estimated |= reason == EstimateReason::TradePrice;
                        let span = spans
                            .entry((isin.clone(), reason))
                            .or_insert(EstimatedSpan {
                                instrument: names.get(isin).cloned().unwrap_or(InstrumentRef {
                                    isin: isin.clone(),
                                    name: isin.clone(),
                                }),
                                holding_isin: book.successor.get(isin).unwrap_or(isin).clone(),
                                reason,
                                from: day,
                                to: day,
                                days: 0,
                            });
                        span.to = day;
                        span.days += 1;
                    }
                    value
                })
                .collect();
            let cash: Vec<Option<Money>> = cash
                .iter()
                .map(|(&currency, &amount)| to_base.convert(Money::new(amount, currency), day))
                .collect();
            let known = holdings.iter().flatten().map(|m| Some(*m));
            points.push(ValuePoint {
                date: day,
                value: total(base, holdings.iter().chain(&cash).copied()),
                known_value: total(base, known.chain(cash.iter().copied())),
                estimated,
                net_invested: net_invested.map(|n| cents(Money::new(n, base))),
            });
            day = day + Days::new(1);
        }
        let mut estimated: Vec<EstimatedSpan> = spans.into_values().collect();
        estimated.sort_by(|a, b| (a.from, &a.instrument.name).cmp(&(b.from, &b.instrument.name)));
        Ok(ValueHistory {
            base_currency: base,
            points,
            estimated,
        })
    }

    /// The Period Return of the Portfolio (or one Account) over every range,
    /// from its value history: capital added is net invested capital.
    pub fn portfolio_returns(&self, query: &PortfolioQuery) -> Result<PeriodReturns> {
        let history = self.value_history(query)?;
        let days: Vec<SeriesDay> = history
            .points
            .iter()
            .map(|p| SeriesDay {
                date: p.date,
                value: p.value.map(|v| v.amount),
                capital: p.net_invested.map(|n| n.amount),
                estimated: p.estimated,
            })
            .collect();
        Ok(PeriodReturns {
            base_currency: history.base_currency,
            returns: period_returns(&days, history.base_currency),
        })
    }

    /// The daily market value of one Holding (its current ISIN and the ISINs
    /// it had before) and the capital put into it, in the Base Currency, from
    /// its first Trade up to `today`. Capital is what its Trades cost minus
    /// what they brought in and the Net Dividends it paid.
    pub(crate) fn holding_series(
        &self,
        account: Option<AccountId>,
        isins: &[&str],
        transactions: &[Transaction],
        today: NaiveDate,
        to_base: &ToBase<'_>,
    ) -> Result<Vec<SeriesDay>> {
        let mut flows: Vec<(NaiveDate, Option<Decimal>)> = transactions
            .iter()
            .filter_map(|t| {
                let added = match &t.details {
                    TransactionDetails::Trade(_) => cash_effect(t)
                        .into_iter()
                        .map(|m| to_base.convert(m, t.date).map(|b| -b.amount))
                        .sum::<Option<Decimal>>(),
                    TransactionDetails::Dividend(d) => {
                        crate::dividends::dividend_in_base(d, t.date, to_base)
                            .map(|b| -b.net.amount)
                    }
                    _ => return None,
                };
                Some((t.date, added))
            })
            .collect();
        flows.sort_by_key(|(date, _)| *date);
        let first_trade = transactions
            .iter()
            .filter(|t| matches!(t.details, TransactionDetails::Trade(_)))
            .map(|t| t.date)
            .min();
        let Some(first) = first_trade else {
            return Ok(Vec::new());
        };

        let (timeline, splits) = self.quantity_timeline(account, to_base)?;
        let closes = self.close_history()?;
        let successor = self.successor_isins(account)?;
        let book = CloseBook {
            trade_prices: fallback_trade_prices(transactions, &timeline, &closes, &successor),
            closes,
            successor,
            splits,
        };
        let mut flows = flows.into_iter().peekable();
        let mut changes = timeline.iter().peekable();
        let empty = crate::holdings::Quantities::new();
        let mut held = &empty;
        let mut capital = Some(Decimal::ZERO);
        let mut days = Vec::new();
        let mut day = first;
        while day <= today {
            while let Some((_, added)) = flows.next_if(|(d, _)| *d <= day) {
                capital = capital.zip(added).map(|(c, a)| c + a);
            }
            while let Some((_, quantities)) = changes.next_if(|(d, _)| *d <= day) {
                held = quantities;
            }
            let mut estimated = false;
            let value = isins
                .iter()
                .filter_map(|isin| Some((*isin, *held.get(*isin)?)))
                .map(|(isin, quantity)| {
                    let (close, by_trade) = book.quote_on(&isin.to_string(), day)?;
                    estimated |= by_trade;
                    to_base
                        .convert(Money::new(close.amount * quantity, close.currency), day)
                        .map(|m| m.amount)
                })
                .sum::<Option<Decimal>>();
            days.push(SeriesDay {
                date: day,
                value,
                capital,
                estimated,
            });
            day = day + Days::new(1);
        }
        Ok(days)
    }

    /// Every stored close of each Instrument's chosen Listing, by ISIN.
    pub(crate) fn close_history(
        &self,
    ) -> Result<HashMap<String, BTreeMap<NaiveDate, StoredClose>>> {
        let mut statement = self.conn.prepare_cached(
            "SELECT i.isin, p.date, p.close, p.currency, substr(p.fetched_at, 1, 10)
             FROM instruments i
             JOIN prices p ON p.listing_id = COALESCE(i.override_listing_id, i.listing_id)",
        )?;
        let rows = statement.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
            ))
        })?;
        let mut closes: HashMap<String, BTreeMap<NaiveDate, StoredClose>> = HashMap::new();
        for row in rows {
            let (isin, date, close, currency, adjusted_on) = row?;
            let (Ok(date), Ok(close), Ok(currency), Ok(adjusted_on)) = (
                date.parse::<NaiveDate>(),
                close.parse::<Decimal>(),
                Currency::new(&currency),
                adjusted_on.parse::<NaiveDate>(),
            ) else {
                continue;
            };
            closes.entry(isin).or_default().insert(
                date,
                StoredClose {
                    money: Money::new(close, currency),
                    adjusted_on,
                },
            );
        }
        Ok(closes)
    }

    /// The current ISIN of every ISIN an Instrument had before an ISIN
    /// change: prices are fetched under the current one.
    fn successor_isins(&self, account: Option<AccountId>) -> Result<HashMap<String, String>> {
        Ok(self
            .list_holdings(&HoldingQuery {
                account,
                include_closed: true,
            })?
            .into_iter()
            .flat_map(|h| {
                let current = h.instrument.isin;
                h.previous_isins
                    .into_iter()
                    .map(move |previous| (previous, current.clone()))
            })
            .collect())
    }
}

/// A cached close and the (UTC) date it was fetched: providers split-adjust
/// closes, so it reflects the splits up to then.
pub(crate) struct StoredClose {
    pub money: Money,
    pub adjusted_on: NaiveDate,
}

/// The stored closes with what is needed to value a unit held on a day.
pub(crate) struct CloseBook {
    pub closes: HashMap<String, BTreeMap<NaiveDate, StoredClose>>,
    /// The current ISIN of each ISIN an Instrument had before.
    pub successor: HashMap<String, String>,
    pub splits: Vec<crate::holdings::Split>,
    /// Trade prices of closed Holdings without a single stored close (a
    /// delisted share, a bond no source prices), to value the days held.
    pub trade_prices: HashMap<String, BTreeMap<NaiveDate, Money>>,
}

impl CloseBook {
    /// The close per unit held of `isin` on `day`, and whether it is a trade
    /// price (see [`trade_prices`](Self::trade_prices)) rather than a market
    /// close.
    pub fn quote_on(&self, isin: &String, day: NaiveDate) -> Option<(Money, bool)> {
        self.market_close_on(isin, day)
            .map(|close| (close, false))
            .or_else(|| Some((self.trade_price_on(isin, day)?, true)))
    }

    /// The last market close on or before `day`: a split-adjusted close
    /// from before a split is multiplied back by the ratio of each split
    /// between its date and when it was fetched.
    fn market_close_on(&self, isin: &String, day: NaiveDate) -> Option<Money> {
        let isins = [Some(isin), self.successor.get(isin)];
        let (date, close) = isins
            .into_iter()
            .flatten()
            .find_map(|isin| self.closes.get(isin)?.range(..=day).next_back())?;
        let mut amount = close.money.amount;
        for split in &self.splits {
            if isins.contains(&Some(&split.isin))
                && *date < split.date
                && split.date <= close.adjusted_on
            {
                amount *= split.ratio;
            }
        }
        Some(Money::new(amount, close.money.currency))
    }

    /// The last trade price of `isin` on or before `day`, per unit held
    /// that day (divided by the ratio of each split since the trade).
    fn trade_price_on(&self, isin: &String, day: NaiveDate) -> Option<Money> {
        // After an ISIN change the units may carry no Trades of their own:
        // the ISINs they had before (see `successor`) price them then.
        let predecessors = self
            .successor
            .iter()
            .filter(|(_, next)| *next == isin)
            .map(|(previous, _)| previous);
        let (date, price) = std::iter::once(isin)
            .chain(predecessors)
            .filter_map(|i| self.trade_prices.get(i)?.range(..=day).next_back())
            .max_by_key(|(date, _)| **date)?;
        let isins = [Some(isin), self.successor.get(isin)];
        let mut amount = price.amount;
        for split in &self.splits {
            if isins.contains(&Some(&split.isin))
                && *date < split.date
                && split.date <= day
                && !split.ratio.is_zero()
            {
                amount /= split.ratio;
            }
        }
        Some(Money::new(amount, price.currency))
    }
}

/// [`CloseBook::trade_prices`]: per ISIN no longer held at the end of
/// `timeline` and without stored closes (nor its successor's), what each
/// Trade paid per unit (gross / quantity) by date (the last of a day wins).
pub(crate) fn fallback_trade_prices(
    transactions: &[Transaction],
    timeline: &crate::holdings::Timeline,
    closes: &HashMap<String, BTreeMap<NaiveDate, StoredClose>>,
    successor: &HashMap<String, String>,
) -> HashMap<String, BTreeMap<NaiveDate, Money>> {
    let still_held = |isin: &str| {
        timeline
            .last()
            .and_then(|(_, q)| q.get(isin))
            .is_some_and(|q| !q.is_zero())
    };
    let priced = |isin: &String| {
        closes.contains_key(isin)
            || successor
                .get(isin)
                .is_some_and(|next| closes.contains_key(next))
    };
    let mut prices: HashMap<String, BTreeMap<NaiveDate, Money>> = HashMap::new();
    let mut trades: Vec<_> = transactions
        .iter()
        .filter_map(|t| match (&t.instrument, &t.details) {
            // What was paid per unit, not the quoted price: a bond is quoted
            // in percent of its nominal value (`Koop 1.000 @ 105,9 EUR`
            // costs 1.059,00).
            (Some(instrument), TransactionDetails::Trade(trade)) if !trade.quantity.is_zero() => {
                let per_unit = trade.gross.amount / trade.quantity;
                Some((
                    &instrument.isin,
                    trade.executed_at,
                    Money::new(per_unit, trade.gross.currency),
                ))
            }
            _ => None,
        })
        .collect();
    trades.sort_by_key(|(_, at, _)| *at);
    for (isin, at, price) in trades {
        if !still_held(isin) && !priced(isin) && !price.amount.is_zero() {
            prices
                .entry(isin.clone())
                .or_default()
                .insert(at.date(), price);
        }
    }
    prices
}

/// The signed cash a Transaction moved, per currency. Internal plumbing
/// and Corporate Actions move none. A Trade settles `settled`, plus its
/// fees when they were charged in another currency.
pub(crate) fn cash_effect(t: &Transaction) -> Vec<Money> {
    match (&t.transaction_type, &t.details) {
        (TransactionType::Internal | TransactionType::CorporateAction, _) => Vec::new(),
        (_, TransactionDetails::Trade(trade)) => {
            let mut effect = vec![trade.settled];
            if trade.fees.currency != trade.settled.currency && !trade.fees.amount.is_zero() {
                effect.push(Money::new(-trade.fees.amount, trade.fees.currency));
            }
            effect
        }
        (_, TransactionDetails::FxConversion(fx)) => {
            vec![Money::new(-fx.sold.amount, fx.sold.currency), fx.bought]
        }
        _ => t.amount.into_iter().collect(),
    }
}

/// Cash per currency, by code, from every Transaction except Internal.
fn cash_balances(transactions: &[Transaction]) -> Vec<Money> {
    let mut balances: BTreeMap<Currency, Decimal> = BTreeMap::new();
    for t in transactions {
        for money in cash_effect(t) {
            *balances.entry(money.currency).or_default() += money.amount;
        }
    }
    balances
        .into_iter()
        .map(|(currency, amount)| Money::new(amount.normalize(), currency))
        .collect()
}

/// The sum in `base` (cents), or `None` if any part is unknown.
fn total(base: Currency, parts: impl IntoIterator<Item = Option<Money>>) -> Option<Money> {
    let mut sum = Decimal::ZERO;
    for part in parts {
        sum += part?.amount;
    }
    Some(cents(Money::new(sum, base)))
}

fn cents(money: Money) -> Money {
    Money::new(round(money.amount), money.currency)
}

fn round(amount: Decimal) -> Decimal {
    amount
        .round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
        .normalize()
}
