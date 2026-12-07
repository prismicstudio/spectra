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
    (r"^Flatex Interest Income$", RowKind::Interest),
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
    // Mergers with cash (`FUSIE`, `MERGER:`), spin-offs, rights issues and
    // delistings deliberately match nothing: they stay Unclassified.
    (
        r"^(SPLIT AANPASSING|STOCK SPLIT|ISIN CHANGE|WIJZIGING ISIN|PRODUCTWIJZIGING|PRODUCT CHANGE):",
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
