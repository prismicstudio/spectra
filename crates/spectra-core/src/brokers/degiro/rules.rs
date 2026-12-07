//! Classification Rules: one language-agnostic table mapping DEGIRO's
//! free-text description to what a row is. Patterns are tried in order and
//! cover every known phrasing in every language; supporting a new phrasing
//! is a data change here, not a code change.
//!
//! A [`RowKind`] says what one row is. Grouping rules (see `derive`) then
//! turn rows into Transactions, possibly several rows per Transaction.

use std::sync::LazyLock;

use regex::{Regex, RegexBuilder};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum RowKind {
    /// Trade row of a Buy: `Koop 10 @ 45,5 EUR`.
    Buy,
    /// Trade row of a Sell: `Verkoop 5 @ 130 USD`.
    Sell,
    /// Broker/third-party costs; part of a Trade when it has an Order Id.
    TransactionFee,
    FxCredit,
    FxDebit,
    Dividend,
    DividendTax,
    Deposit,
    /// iDEAL payment reservation; comes as a +/− pair around a Deposit.
    PaymentReservation,
    /// Cash sweep to/from the flatexDEGIRO bank account.
    CashSweep,
    /// flatexDEGIRO bank transfer; amount only in the description.
    CashAccountTransfer,
    Interest,
    /// `Processed Flatex Withdrawal`; part of the withdrawal sequence.
    WithdrawalProcessed,
    /// `flatex terugstorting`: the money leaving the Account.
    WithdrawalPayout,
    /// Standalone costs such as the yearly exchange connection fee.
    StandaloneFee,
    /// One side of a split or ISIN change (`SPLIT AANPASSING: …`,
    /// `STOCK SPLIT: …`, `ISIN CHANGE: …`, `WIJZIGING ISIN: …`,
    /// `PRODUCTWIJZIGING: …`); pairs into a Corporate Action.
    CorporateAction,
    /// Accrued interest settled with a bond Trade (same Order Id); booked
    /// as Interest beside the Trade.
    AccruedInterest,
    /// A delisting leg (`DELISTING: Verkoop 12 @ 0 USD`); with a cash
    /// settlement of the same day it is a Trade at the settled price.
    Delisting,
    /// An IPO allocation on DEGIRO's placeholder product (`BEURSGANG: Koop
    /// 13 @ 0 EUR`), carrying the cost; with the product change to the
    /// listed Instrument it is a Buy.
    IpoAllocation,
    /// Units received for nothing (`SPIN-OFF: Koop 1 @ 0 USD`,
    /// `STOCK DIVIDEND: …`): a Buy at zero cost.
    FreeUnits,
    /// Cash for units that ended (`Contante Verrekening Aandelen`).
    CashSettlement,
    /// Return of capital (`Kapitaalsuitkering`). Only a booking and its
    /// reversal are classified (as Internal); a lone one stays Unclassified.
    CapitalReturn,
    /// Units of DEGIRO's former money market cash fund
    /// (`Conversie geldmarktfonds: Koop 0,000552 @ …`); cash plumbing.
    MoneyMarketConversion,
    /// No rule matched.
    Unknown,
}

/// The Classification Rule table: (case-insensitive regex on the
/// description, kind). First match wins, so put specific patterns first.
pub(super) const CLASSIFICATION_RULES: &[(&str, RowKind)] = &[
    (r"^(Koop|Buy) [\d.]+(,\d+)? @ ", RowKind::Buy),
    (r"^(Verkoop|Sell) [\d.]+(,\d+)? @ ", RowKind::Sell),
    (
        r"^DEGIRO (Transactiekosten en/of kosten van derden|Transaction and/or third party fees)$",
        RowKind::TransactionFee,
    ),
    (r"^(Valuta Creditering|FX Credit)$", RowKind::FxCredit),
    (r"^(Valuta Debitering|FX Debit)$", RowKind::FxDebit),
    (r"^(Dividendbelasting|Dividend Tax)$", RowKind::DividendTax),
    (r"^Dividend$", RowKind::Dividend),
    (r"^iDEAL (Deposit|storting)$", RowKind::Deposit),
    (
        r"^(Reservation iDEAL|iDEAL Reservation)$",
        RowKind::PaymentReservation,
    ),
    (r"^Degiro Cash Sweep Transfer$", RowKind::CashSweep),
    (
        r"^(Overboeking (van|naar) uw geldrekening|Transfer (from|to) your Cash Account) (bij|at) flatexDEGIRO Bank",
        RowKind::CashAccountTransfer,
    ),
    (r"^Flatex Interest( Income)?$", RowKind::Interest),
    // Debit interest on a negative balance (and the occasional credit).
    (r"^(Rente|DEGIRO Debit Interest)$", RowKind::Interest),
    // Bond coupons; the row carries the bond's ISIN.
    (r"^Coupon$", RowKind::Interest),
    (r"^(Inkomsten uit )?Securities Lending\b", RowKind::Interest),
    (
        r"^(DEGIRO Geldmarktfondsen Compensatie|Money Market Fund Compensation|Koersverandering geldmarktfonds|Money Market fund price change)\b",
        RowKind::Interest,
    ),
    (
        r"^(Meegekochte Rente|Accrued Interest)$",
        RowKind::AccruedInterest,
    ),
    (
        r"^(Conversie geldmarktfonds|Money Market fund conversion)\s*:",
        RowKind::MoneyMarketConversion,
    ),
    (
        r"^Processed Flatex Withdrawal$",
        RowKind::WithdrawalProcessed,
    ),
    (
        r"^flatex (terugstorting|refund)$",
        RowKind::WithdrawalPayout,
    ),
    (
        r"^DEGIRO (Aansluitingskosten|Exchange Connection Fee)\b",
        RowKind::StandaloneFee,
    ),
    (
        r"^(ADR/GDR (Externe Kosten|Pass-Through Fee)|DEGIRO Corporate Action Kosten|Corporate Action Costs)$",
        RowKind::StandaloneFee,
    ),
    // Taxes on a trade carry its Order Id and join its fees; without one
    // they stand alone as a Fee.
    (
        r"^(Transactiebelasting|\w+ Transaction Tax|Stamp Duty|London/Dublin Stamp Duty)\b",
        RowKind::TransactionFee,
    ),
    (r"^(DELISTING|DESLISTAMIENTO)\s*:", RowKind::Delisting),
    (r"^(SPIN-OFF|STOCK DIVIDEND)\s*:", RowKind::FreeUnits),
    (r"^(BEURSGANG|IPO)\s*:", RowKind::IpoAllocation),
    (
        r"^(Contante Verrekening Aandelen|Corporate Action Cash Settlement Stock)$",
        RowKind::CashSettlement,
    ),
    (
        r"^(Kapitaalsuitkering|Capital Return)$",
        RowKind::CapitalReturn,
    ),
    // Mergers with cash (`FUSIE`, `MERGER:`) and rights issues deliberately
    // match nothing: they stay Unclassified.
    (
        r"^(SPLIT AANPASSING|STOCK SPLIT|ISIN CHANGE|WIJZIGING ISIN|PRODUCTWIJZIGING|PRODUCT CHANGE)\s*:",
        RowKind::CorporateAction,
    ),
];

static COMPILED: LazyLock<Vec<(Regex, RowKind)>> = LazyLock::new(|| {
    CLASSIFICATION_RULES
        .iter()
        .map(|(pattern, kind)| {
            let regex = RegexBuilder::new(pattern)
                .case_insensitive(true)
                .build()
                .expect("Classification Rule patterns are valid");
            (regex, *kind)
        })
        .collect()
});

pub(super) fn classify(description: &str) -> RowKind {
    let description = description.trim();
    COMPILED
        .iter()
        .find(|(regex, _)| regex.is_match(description))
        .map_or(RowKind::Unknown, |(_, kind)| *kind)
}
