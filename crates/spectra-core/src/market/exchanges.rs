//! The exchanges Spectra can price, keyed by OpenFIGI exchange code, with
//! the Yahoo symbol suffix, the EODHD exchange code and the venue's home
//! currency.
//!
//! OpenFIGI's mapping results carry no currency, so a Listing's currency
//! starts as the venue's home currency from this table, or unknown where a
//! venue quotes one Instrument in several currencies (London, SIX). The price
//! provider's reported currency replaces it once prices are fetched.

use crate::Currency;

pub(crate) struct Exchange {
    /// OpenFIGI / Bloomberg exchange code.
    pub code: &'static str,
    /// Appended to the ticker to form the Yahoo symbol.
    pub yahoo_suffix: &'static str,
    /// EODHD exchange code (`{TICKER}.{CODE}`). `LSE`, `XETRA`, `PA` and `US`
    /// are documented by EODHD; the others follow its exchange list.
    pub eodhd: &'static str,
    pub currency: Option<&'static str>,
}

const fn venue(
    code: &'static str,
    yahoo_suffix: &'static str,
    eodhd: &'static str,
    currency: &'static str,
) -> Exchange {
    Exchange {
        code,
        yahoo_suffix,
        eodhd,
        currency: Some(currency),
    }
}

const fn multi(code: &'static str, yahoo_suffix: &'static str, eodhd: &'static str) -> Exchange {
    Exchange {
        code,
        yahoo_suffix,
        eodhd,
        currency: None,
    }
}

pub(crate) const EXCHANGES: &[Exchange] = &[
    venue("US", "", "US", "USD"),
    venue("NA", ".AS", "AS", "EUR"),
    venue("GY", ".DE", "XETRA", "EUR"),
    venue("GR", ".DE", "XETRA", "EUR"),
    venue("FP", ".PA", "PA", "EUR"),
    venue("BB", ".BR", "BR", "EUR"),
    venue("IM", ".MI", "MI", "EUR"),
    venue("SM", ".MC", "MC", "EUR"),
    venue("ID", ".IR", "IR", "EUR"),
    venue("PL", ".LS", "LS", "EUR"),
    venue("AV", ".VI", "VI", "EUR"),
    venue("FH", ".HE", "HE", "EUR"),
    venue("SS", ".ST", "ST", "SEK"),
    venue("DC", ".CO", "CO", "DKK"),
    venue("NO", ".OL", "OL", "NOK"),
    venue("CN", ".TO", "TO", "CAD"),
    multi("LN", ".L", "LSE"),
    multi("SE", ".SW", "SW"),
    multi("SW", ".SW", "SW"),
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
        "CA" => &["CN"],
        "IE" | "LU" => &["NA", "GY", "GR"],
        _ => &[],
    }
}

/// Yahoo chart symbol for a Listing, e.g. `IWDA` on `NA` → `IWDA.AS`,
/// `BRK/B` on `US` → `BRK-B`. `None` for an exchange Spectra cannot price.
pub(crate) fn yahoo_symbol(exchange_code: &str, ticker: &str) -> Option<String> {
    let suffix = exchange(exchange_code)?.yahoo_suffix;
    Some(format!(
        "{}{suffix}",
        ticker.trim().replace(['/', ' '], "-")
    ))
}

/// EODHD symbol and currency for a Listing, e.g. `IWDA` on `NA` →
/// (`IWDA.AS`, EUR). `None` for an exchange without a single home currency
/// (EODHD's EOD rows carry no currency) or one Spectra cannot price.
pub(crate) fn eodhd_symbol(exchange_code: &str, ticker: &str) -> Option<(String, Currency)> {
    let exchange = exchange(exchange_code)?;
    let currency = Currency::new(exchange.currency?).ok()?;
    Some((
        format!(
            "{}.{}",
            ticker.trim().replace(['/', ' '], "-"),
            exchange.eodhd
        ),
        currency,
    ))
}
