//! The exchanges Spectra can price, keyed by OpenFIGI exchange code, with
//! the Yahoo symbol suffix and the venue's home currency.
//!
//! OpenFIGI's mapping results carry no currency, so a Listing's currency
//! starts as the venue's home currency from this table, or unknown where a
//! venue quotes one Instrument in several currencies (London, SIX). The price
//! provider's reported currency replaces it once prices are fetched.

use crate::Currency;

pub(crate) struct Exchange {
    /// OpenFIGI / Bloomberg exchange code.
    pub code: &'static str,
    /// Appended to the ticker to form the Yahoo symbol, most likely first.
    /// Some codes cover more than one Yahoo venue: OpenFIGI's `GR` tickers
    /// trade on Xetra (`.DE`) or only in Frankfurt (`.F`), and its `CN`
    /// covers both the TSX (`.TO`) and the TSX Venture (`.V`).
    pub yahoo_suffixes: &'static [&'static str],
    pub currency: Option<&'static str>,
}

const fn venue(
    code: &'static str,
    yahoo_suffixes: &'static [&'static str],
    currency: &'static str,
) -> Exchange {
    Exchange {
        code,
        yahoo_suffixes,
        currency: Some(currency),
    }
}

const fn multi(code: &'static str, yahoo_suffixes: &'static [&'static str]) -> Exchange {
    Exchange {
        code,
        yahoo_suffixes,
        currency: None,
    }
}

/// In order of preference where nothing else decides between Listings:
/// primary and most liquid venues first, Germany's composite `GR` and the
/// regional Frankfurt floor last.
pub(crate) const EXCHANGES: &[Exchange] = &[
    venue("US", &[""], "USD"),
    venue("NA", &[".AS"], "EUR"),
    venue("GY", &[".DE"], "EUR"),
    venue("FP", &[".PA"], "EUR"),
    venue("BB", &[".BR"], "EUR"),
    venue("IM", &[".MI"], "EUR"),
    venue("SM", &[".MC"], "EUR"),
    venue("ID", &[".IR"], "EUR"),
    venue("PL", &[".LS"], "EUR"),
    venue("AV", &[".VI"], "EUR"),
    venue("FH", &[".HE"], "EUR"),
    venue("SS", &[".ST"], "SEK"),
    venue("DC", &[".CO"], "DKK"),
    venue("NO", &[".OL"], "NOK"),
    venue("CN", &[".TO", ".V"], "CAD"),
    venue("CV", &[".V"], "CAD"),
    multi("LN", &[".L"]),
    multi("SE", &[".SW"]),
    multi("SW", &[".SW"]),
    venue("GR", &[".DE", ".F"], "EUR"),
    venue("GF", &[".F"], "EUR"),
];

pub(crate) fn exchange(code: &str) -> Option<&'static Exchange> {
    EXCHANGES.iter().find(|e| e.code == code)
}

pub(crate) fn home_currency(code: &str) -> Option<Currency> {
    exchange(code)?.currency.and_then(|c| Currency::new(c).ok())
}

/// Preferred exchanges for an ISIN's country, most preferred first.
/// Fund domiciles (IE, LU) have no meaningful home exchange; their EUR
/// listings are most liquid in Amsterdam and Germany.
pub(crate) fn home_exchanges(isin: &str) -> &'static [&'static str] {
    match isin.get(..2).unwrap_or_default() {
        "NL" => &["NA"],
        "DE" => &["GY", "GR"],
        "FR" => &["FP"],
        "BE" => &["BB"],
        "IT" => &["IM"],
        "ES" => &["SM"],
        "PT" => &["PL"],
        "AT" => &["AV"],
        "FI" => &["FH"],
        "SE" => &["SS"],
        "DK" => &["DC"],
        "NO" => &["NO"],
        "GB" => &["LN"],
        "CH" => &["SE", "SW"],
        "US" => &["US"],
        "CA" => &["CN", "CV"],
        "IE" | "LU" => &["NA", "GY", "GR"],
        _ => &[],
    }
}

/// Preference rank of an exchange (lower is preferred); unknown last.
pub(crate) fn preference(code: &str) -> usize {
    EXCHANGES
        .iter()
        .position(|e| e.code == code)
        .unwrap_or(EXCHANGES.len())
}

/// Yahoo chart symbols for a Listing, most likely first, e.g. `IWDA` on
/// `NA` → `IWDA.AS`, `BRK/B` on `US` → `BRK-B`. Empty for an exchange
/// Spectra cannot price.
pub(crate) fn yahoo_symbols(exchange_code: &str, ticker: &str) -> Vec<String> {
    let ticker = ticker.trim().replace(['/', ' '], "-");
    exchange(exchange_code).map_or_else(Vec::new, |e| {
        e.yahoo_suffixes
            .iter()
            .map(|suffix| format!("{ticker}{suffix}"))
            .collect()
    })
}
