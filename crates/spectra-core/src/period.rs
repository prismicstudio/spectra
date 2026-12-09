//! Period Returns (GLOSSARY): the gain over a chosen range of days, in money
//! and as a Time-Weighted Return, from a daily series of value and capital
//! added. The Portfolio's series comes from its value history; a Holding's
//! from its daily market value and the capital put into it.

use chrono::{Datelike, Days, Months, NaiveDate};
use rust_decimal::RoundingStrategy;
use serde::{Deserialize, Serialize};

use crate::{Currency, Decimal, Money};

/// A range of days ending today, as offered by the range selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PeriodRange {
    /// The latest move: the last day the value changed, against the day
    /// before it (on a weekend: Friday against Thursday).
    #[serde(rename = "1D")]
    Day,
    #[serde(rename = "1W")]
    Week,
    #[serde(rename = "1M")]
    Month,
    #[serde(rename = "3M")]
    ThreeMonths,
    #[serde(rename = "6M")]
    SixMonths,
    /// Since the end of last year.
    #[serde(rename = "YTD")]
    YearToDate,
    #[serde(rename = "1Y")]
    Year,
    #[serde(rename = "3Y")]
    ThreeYears,
    #[serde(rename = "5Y")]
    FiveYears,
    /// Since the first day of the series.
    #[serde(rename = "All")]
    All,
}

impl PeriodRange {
    pub const ALL: [PeriodRange; 10] = [
        Self::Day,
        Self::Week,
        Self::Month,
        Self::ThreeMonths,
        Self::SixMonths,
        Self::YearToDate,
        Self::Year,
        Self::ThreeYears,
        Self::FiveYears,
        Self::All,
    ];

    /// The day whose closing value a range ending `today` starts from;
    /// `None` for [`PeriodRange::Day`] and [`PeriodRange::All`], which
    /// depend on the series.
    fn calendar_start(self, today: NaiveDate) -> Option<NaiveDate> {
        let months = |n| today.checked_sub_months(Months::new(n));
        match self {
            Self::Day | Self::All => None,
            Self::Week => today.checked_sub_days(Days::new(7)),
            Self::Month => months(1),
            Self::ThreeMonths => months(3),
            Self::SixMonths => months(6),
            Self::YearToDate => NaiveDate::from_ymd_opt(today.year() - 1, 12, 31),
            Self::Year => months(12),
            Self::ThreeYears => months(36),
            Self::FiveYears => months(60),
        }
    }
}

/// The Period Return over one range.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodReturn {
    pub range: PeriodRange,
    /// The day before the first day of the range: the return is measured
    /// from its closing value, unless `clamped`.
    pub from: NaiveDate,
    /// The last day of the range: today, or for 1D the day of the latest
    /// move.
    pub to: NaiveDate,
    /// The range reaches back before the series began: the return is
    /// measured from the series' start instead (as over All).
    pub clamped: bool,
    /// Change in value minus capital added over the range, in the Base
    /// Currency (cents); `None` while a value or rate it needs is missing.
    pub gain: Option<Money>,
    /// Time-Weighted Return in percent (2 decimals); `None` while a value
    /// or rate it needs is missing, or when nothing was invested.
    #[serde(with = "rust_decimal::serde::str_option")]
    pub twr_pct: Option<Decimal>,
    /// Some day in the range had no exact value: a Holding was valued at
    /// its trade price, or left out (and the return bridged over the day).
    pub estimated: bool,
}

/// One day of a series: the value at the day's close and the capital added
/// up to and including that day, in the Base Currency. `None` is unknown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SeriesDay {
    pub date: NaiveDate,
    pub value: Option<Decimal>,
    pub capital: Option<Decimal>,
    /// The value is not exact: some Holding was valued at its trade price.
    /// (A `None` value counts as not exact too.)
    pub estimated: bool,
}

/// The Period Return of every range over `days` (one per calendar day,
/// oldest first, ending today). Before the first day, value and capital
/// are zero.
pub(crate) fn period_returns(days: &[SeriesDay], base: Currency) -> Vec<PeriodReturn> {
    let (Some(first), Some(last)) = (days.first(), days.last()) else {
        return Vec::new();
    };
    let before_first = first.date - Days::new(1);
    PeriodRange::ALL
        .into_iter()
        .map(|range| {
            let (start, end) = match range {
                PeriodRange::Day => latest_move(days),
                PeriodRange::All => (before_first, days.len() - 1),
                _ => (
                    range.calendar_start(last.date).unwrap_or(before_first),
                    days.len() - 1,
                ),
            };
            measure(days, range, start, before_first, end, base)
        })
        .collect()
}

/// The start day and end index of the latest move: the last day whose
/// value differs from the day before.
fn latest_move(days: &[SeriesDay]) -> (NaiveDate, usize) {
    let end = (1..days.len())
        .rev()
        .find(|&i| days[i].value.is_some() && days[i].value != days[i - 1].value)
        .unwrap_or(days.len() - 1);
    (days[end].date - Days::new(1), end)
}

fn measure(
    days: &[SeriesDay],
    range: PeriodRange,
    from: NaiveDate,
    before_first: NaiveDate,
    end: usize,
    base: Currency,
) -> PeriodReturn {
    let clamped = from < before_first;
    let start = from.max(before_first);
    let zero = SeriesDay {
        date: start,
        value: Some(Decimal::ZERO),
        capital: Some(Decimal::ZERO),
        estimated: false,
    };
    let start_day = days
        .iter()
        .find(|d| d.date == start)
        .copied()
        .unwrap_or(zero);
    let end_day = days[end];
    let gain = (|| {
        let change = end_day.value? - start_day.value?;
        let added = end_day.capital? - start_day.capital?;
        Some(cents(Money::new(change - added, base)))
    })();
    let within = days[..=end].iter().filter(|d| d.date > start);
    let estimated = std::iter::once(&start_day)
        .chain(within.clone())
        .any(|d| d.estimated || d.value.is_none());
    PeriodReturn {
        range,
        from,
        to: end_day.date,
        clamped,
        gain,
        twr_pct: end_day.value.and_then(|_| time_weighted(start_day, within)),
        estimated,
    }
}

/// Chains each day's return, so capital added or withdrawn does not count
/// as return. Capital added counts from the start of the day, capital
/// withdrawn until its end: a day's return is `(value + withdrawn) / (value
/// the day before + added)`. A deposit onto a near-empty Portfolio is so
/// measured against the money actually invested that day, not against the
/// cents left over the day before. Days with an unknown value are bridged:
/// the next known day is measured against the last known one, with the
/// capital added in between. Days with nothing invested contribute nothing.
fn time_weighted<'a>(
    start: SeriesDay,
    days: impl Iterator<Item = &'a SeriesDay>,
) -> Option<Decimal> {
    let mut previous_value = start.value?;
    let mut previous_capital = start.capital?;
    let mut added = Decimal::ZERO;
    let mut growth = Decimal::ONE;
    let mut invested = false;
    for day in days {
        let capital = day.capital?;
        added += capital - previous_capital;
        previous_capital = capital;
        let Some(value) = day.value else { continue };
        let invested_today = previous_value + added.max(Decimal::ZERO);
        if invested_today > Decimal::ZERO {
            growth *= (value - added.min(Decimal::ZERO)) / invested_today;
            invested = true;
        }
        previous_value = value;
        added = Decimal::ZERO;
    }
    invested.then(|| {
        ((growth - Decimal::ONE) * Decimal::ONE_HUNDRED)
            .round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
            .normalize()
    })
}

fn cents(money: Money) -> Money {
    Money::new(
        money
            .amount
            .round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
            .normalize(),
        money.currency,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    fn series(start: &str, rows: &[(Option<i64>, i64)]) -> Vec<SeriesDay> {
        let start = date(start);
        rows.iter()
            .enumerate()
            .map(|(i, (value, capital))| SeriesDay {
                date: start + Days::new(i as u64),
                value: value.map(Decimal::from),
                capital: Some(Decimal::from(*capital)),
                estimated: false,
            })
            .collect()
    }

    fn of(returns: &[PeriodReturn], range: PeriodRange) -> &PeriodReturn {
        returns.iter().find(|r| r.range == range).unwrap()
    }

    fn eur() -> Currency {
        Currency::new("EUR").unwrap()
    }

    #[test]
    fn a_deposit_is_not_return_and_does_not_distort_the_percentage() {
        // 100 grows 10%, then 1000 is deposited, then everything grows 10%.
        let days = series(
            "2026-01-01",
            &[
                (Some(100), 100),
                (Some(110), 100),
                (Some(1110), 1100),
                (Some(1221), 1100),
            ],
        );
        let returns = period_returns(&days, eur());
        let all = of(&returns, PeriodRange::All);
        assert_eq!(all.gain.unwrap().amount, Decimal::from(121));
        assert_eq!(all.twr_pct, Some(Decimal::from(21)));
        assert!(!all.clamped);
    }

    #[test]
    fn a_deposit_after_the_portfolio_was_emptied_is_measured_against_itself() {
        // All but one cent is withdrawn, then 1000 is deposited and loses
        // 0.5%: the cent left over must not magnify that loss.
        let cents = |n: i64| Some(Decimal::new(n, 2));
        let days: Vec<SeriesDay> = [
            (cents(10_000), cents(10_000)),
            (cents(1), cents(1)),
            (cents(99_501), cents(100_001)),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (value, capital))| SeriesDay {
            date: date("2026-01-01") + Days::new(i as u64),
            value,
            capital,
            estimated: false,
        })
        .collect();
        let all = of(&period_returns(&days, eur()), PeriodRange::All).clone();
        assert_eq!(all.twr_pct, Some(Decimal::new(-5, 1)));
    }

    #[test]
    fn withdrawing_everything_is_not_a_loss() {
        let days = series(
            "2026-01-01",
            &[(Some(100), 100), (Some(110), 100), (Some(0), -10)],
        );
        let all = of(&period_returns(&days, eur()), PeriodRange::All).clone();
        assert_eq!(all.twr_pct, Some(Decimal::from(10)));
    }

    #[test]
    fn a_range_longer_than_the_series_is_clamped_to_its_start() {
        let days = series("2026-01-01", &[(Some(100), 100), (Some(120), 100)]);
        let returns = period_returns(&days, eur());
        let year = of(&returns, PeriodRange::Year);
        assert!(year.clamped);
        assert_eq!(year.from, date("2025-01-02"));
        assert_eq!(year.gain.unwrap().amount, Decimal::from(20));
    }

    #[test]
    fn one_day_is_the_latest_move() {
        // Thu 100, Fri 105, Sat and Sun unchanged.
        let days = series(
            "2026-12-03",
            &[
                (Some(100), 100),
                (Some(105), 100),
                (Some(105), 100),
                (Some(105), 100),
            ],
        );
        let day = period_returns(&days, eur())
            .into_iter()
            .find(|r| r.range == PeriodRange::Day)
            .unwrap();
        assert_eq!((day.from, day.to), (date("2026-12-03"), date("2026-12-04")));
        assert_eq!(day.gain.unwrap().amount, Decimal::from(5));
        assert_eq!(day.twr_pct, Some(Decimal::from(5)));
    }

    #[test]
    fn unknown_days_are_bridged_but_an_unknown_end_is_unknown() {
        let days = series(
            "2026-01-01",
            &[(Some(100), 100), (None, 100), (Some(110), 100)],
        );
        let all = of(&period_returns(&days, eur()), PeriodRange::All).clone();
        assert_eq!(all.twr_pct, Some(Decimal::from(10)));

        let days = series("2026-01-01", &[(Some(100), 100), (None, 100)]);
        let all = of(&period_returns(&days, eur()), PeriodRange::All).clone();
        assert_eq!((all.gain, all.twr_pct), (None, None));
    }

    #[test]
    fn year_to_date_starts_from_the_last_day_of_last_year() {
        let days = series(
            "2025-12-30",
            &[(Some(100), 100), (Some(100), 100), (Some(90), 100)],
        );
        let ytd = of(&period_returns(&days, eur()), PeriodRange::YearToDate).clone();
        assert_eq!(ytd.from, date("2025-12-31"));
        assert_eq!(ytd.gain.unwrap().amount, Decimal::from(-10));
        assert_eq!(ytd.twr_pct, Some(Decimal::from(-10)));
    }
}
