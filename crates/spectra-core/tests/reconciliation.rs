//! Opt-in reconciliation against real DEGIRO exports.
//!
//! The maintainer's own exports hold personal financial data, so they live in
//! the gitignored `reference/` directory at the workspace root (or wherever
//! `SPECTRA_REFERENCE_DIR` points) and are never committed. Every test here
//! passes with a skip message when they are absent, so CI never needs them.
//!
//! Expected files:
//! - `Account-NL.csv`: DEGIRO Account export with Dutch headers.
//! - `Account-EN.csv`: the same account exported with English headers (a
//!   subset of the NL date range).
//! - `expected-holdings.toml` (optional): the open positions the maintainer
//!   sees at the broker; see `tests/fixtures/reconciliation/expected-holdings.example.toml`.
//!
//! Output is aggregate only (counts, Transaction Types, redacted description
//! patterns), never amounts, ISINs or names, so it is safe to paste in a PR.
//!
//! Run: `SPECTRA_REFERENCE_DIR=/path/to/reference cargo test -p spectra-core --test reconciliation -- --nocapture`

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::str::FromStr;

use spectra_core::{
    Account, Decimal, DividendQuery, HoldingQuery, ImportFile, ImportReport, NaiveDate, Spectra,
    Transaction, TransactionQuery, TransactionType,
};

const NL_FILE: &str = "Account-NL.csv";
const EN_FILE: &str = "Account-EN.csv";
const EXPECTED_HOLDINGS_FILE: &str = "expected-holdings.toml";

fn reference_dir() -> PathBuf {
    match std::env::var_os("SPECTRA_REFERENCE_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../reference"),
    }
}

/// The reference file, or `None` (after printing why) when it is absent.
fn reference_file(name: &str) -> Option<PathBuf> {
    let path = reference_dir().join(name);
    if path.is_file() {
        Some(path)
    } else {
        println!(
            "skipped: {} not found (set SPECTRA_REFERENCE_DIR to run the reconciliation)",
            path.display()
        );
        None
    }
}

fn read(path: &PathBuf) -> ImportFile {
    ImportFile::read(path).unwrap()
}

/// Imports the NL export into a fresh Account.
fn imported_nl() -> Option<(Spectra, Account, ImportReport, PathBuf)> {
    let nl = reference_file(NL_FILE)?;
    let spectra = Spectra::open_in_memory().unwrap();
    let account = spectra.create_account("DEGIRO").unwrap();
    let report = spectra.commit_import(account.id, &read(&nl)).unwrap();
    Some((spectra, account, report, nl))
}

fn transactions(spectra: &Spectra) -> Vec<Transaction> {
    spectra
        .list_transactions(&TransactionQuery {
            types: TransactionType::ALL.to_vec(),
            ..TransactionQuery::default()
        })
        .unwrap()
}

/// What identifies a Transaction across re-derivations (ids are not stable),
/// with its Raw Rows by content.
fn ledger(spectra: &Spectra) -> Vec<String> {
    transactions(spectra)
        .into_iter()
        .map(|t| {
            let rows: Vec<Vec<String>> = spectra
                .raw_rows(&t.raw_row_ids)
                .unwrap()
                .into_iter()
                .map(|r| r.cells)
                .collect();
            format!(
                "{} {} {:?} {:?} {} {:?} {:?}",
                t.date, t.transaction_type, t.amount, t.instrument, t.description, t.details, rows
            )
        })
        .collect()
}

/// A description with every digit run replaced by `#`, so printed patterns
/// carry no quantities, prices or amounts.
fn redacted(description: &str) -> String {
    let mut out = String::new();
    let mut in_digits = false;
    for c in description.chars() {
        if c.is_ascii_digit() {
            if !in_digits {
                out.push('#');
            }
            in_digits = true;
        } else if in_digits && (c == ',' || c == '.') {
            // part of a number
        } else {
            in_digits = false;
            out.push(c);
        }
    }
    out
}

#[test]
fn importing_nl_then_en_adds_no_rows_and_changes_no_transactions() {
    let Some((spectra, account, nl_report, _)) = imported_nl() else {
        return;
    };
    let Some(en) = reference_file(EN_FILE) else {
        return;
    };
    let before = ledger(&spectra);

    let en_report = spectra.commit_import(account.id, &read(&en)).unwrap();

    println!(
        "NL: {} rows, {} new; EN: {} rows, {} new, {} duplicates",
        nl_report.total_rows,
        nl_report.new_rows,
        en_report.total_rows,
        en_report.new_rows,
        en_report.duplicate_rows
    );
    assert_eq!(nl_report.duplicate_rows, 0, "NL has no rows twice");
    assert_eq!(nl_report.new_rows, nl_report.total_rows);
    assert_eq!(
        en_report.duplicate_rows, en_report.total_rows,
        "every EN row is already there from NL"
    );
    assert_eq!(en_report.new_rows, 0);
    assert_eq!(ledger(&spectra), before, "identical Transactions");
}

#[test]
fn importing_en_then_nl_gives_the_same_transactions_as_nl_alone() {
    let Some((nl_only, _, _, nl)) = imported_nl() else {
        return;
    };
    let Some(en) = reference_file(EN_FILE) else {
        return;
    };
    let spectra = Spectra::open_in_memory().unwrap();
    let account = spectra.create_account("DEGIRO").unwrap();

    spectra.commit_import(account.id, &read(&en)).unwrap();
    let report = spectra.commit_import(account.id, &read(&nl)).unwrap();

    println!(
        "EN then NL: NL adds {} rows, {} duplicates",
        report.new_rows, report.duplicate_rows
    );
    let mut combined = ledger(&spectra);
    let mut alone = ledger(&nl_only);
    combined.sort();
    alone.sort();
    assert_eq!(combined, alone);
}

#[test]
fn every_raw_row_lands_in_exactly_one_transaction() {
    let Some((spectra, _, report, _)) = imported_nl() else {
        return;
    };
    let transactions = transactions(&spectra);

    let mut seen = BTreeSet::new();
    let mut repeated = 0;
    for id in transactions.iter().flat_map(|t| &t.raw_row_ids) {
        if !seen.insert(*id) {
            repeated += 1;
        }
    }

    let mut by_type: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut unclassified: BTreeMap<String, usize> = BTreeMap::new();
    for t in &transactions {
        let entry = by_type.entry(t.transaction_type.to_string()).or_default();
        entry.0 += 1;
        entry.1 += t.raw_row_ids.len();
        if t.transaction_type == TransactionType::Unclassified {
            for row in spectra.raw_rows(&t.raw_row_ids).unwrap() {
                let description = row.cells.get(5).cloned().unwrap_or_default();
                *unclassified.entry(redacted(&description)).or_default() += 1;
            }
        }
    }
    println!(
        "{} rows in {} Transactions",
        report.total_rows,
        transactions.len()
    );
    for (kind, (count, rows)) in &by_type {
        println!("  {kind}: {count} Transactions, {rows} rows");
    }
    println!(
        "Unclassified rows: {}",
        unclassified.values().sum::<usize>()
    );
    for (pattern, rows) in &unclassified {
        println!("  {rows}x {pattern}");
    }

    assert_eq!(repeated, 0, "no Raw Row in two Transactions");
    assert_eq!(seen.len(), report.total_rows, "no Raw Row left out");
}

/// `[holdings]` maps ISIN to quantity (string or number) for every open
/// position; any Holding not listed must be closed.
fn expected_holdings(path: &PathBuf) -> BTreeMap<String, Decimal> {
    let text = std::fs::read_to_string(path).unwrap();
    let table: toml::Table = text.parse().unwrap();
    let holdings = table
        .get("holdings")
        .and_then(|h| h.as_table())
        .expect("expected-holdings.toml needs a [holdings] table");
    holdings
        .iter()
        .map(|(isin, quantity)| {
            let quantity = match quantity {
                toml::Value::String(s) => Decimal::from_str(s).unwrap(),
                toml::Value::Integer(i) => Decimal::from(*i),
                other => panic!("quantity for an ISIN must be a string or integer, got {other}"),
            };
            (isin.clone(), quantity)
        })
        .collect()
}

#[test]
fn holdings_match_the_maintainers_expected_positions() {
    let Some(expected_path) = reference_file(EXPECTED_HOLDINGS_FILE) else {
        return;
    };
    let Some((spectra, account, _, _)) = imported_nl() else {
        return;
    };
    let expected = expected_holdings(&expected_path);

    let actual: BTreeMap<String, Decimal> = spectra
        .list_holdings(&HoldingQuery {
            account: Some(account.id),
            include_closed: false,
        })
        .unwrap()
        .into_iter()
        .map(|h| (h.instrument.isin, h.quantity))
        .collect();

    let mismatched = expected
        .keys()
        .chain(actual.keys())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|isin| expected.get(*isin) != actual.get(*isin))
        .count();
    println!(
        "Holdings: {} expected, {} open, {} mismatched",
        expected.len(),
        actual.len(),
        mismatched
    );
    assert_eq!(actual, expected);
}

/// Sums column `amount` of the export's rows with exactly this description,
/// per currency, straight from the CSV (independently of the adapter).
fn export_totals(path: &PathBuf, description: &str) -> HashMap<String, Decimal> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_path(path)
        .unwrap();
    let mut totals: HashMap<String, Decimal> = HashMap::new();
    for record in reader.records() {
        let record = record.unwrap();
        if &record[5] != description {
            continue;
        }
        let amount = Decimal::from_str(&record[8].replace(',', ".")).unwrap();
        *totals.entry(record[7].to_string()).or_default() += amount;
    }
    totals
}

#[test]
fn dividend_totals_equal_the_dividend_rows_of_the_export() {
    let Some((spectra, account, _, nl)) = imported_nl() else {
        return;
    };
    let gross_rows = export_totals(&nl, "Dividend");
    let tax_rows = export_totals(&nl, "Dividendbelasting");

    let summary = spectra
        .dividend_summary(&DividendQuery {
            account: Some(account.id),
            today: NaiveDate::from_ymd_opt(2100, 1, 1).unwrap(),
        })
        .unwrap();
    let gross: HashMap<String, Decimal> = summary
        .all_time
        .iter()
        .map(|a| (a.gross.currency.to_string(), a.gross.amount))
        .collect();
    let tax: HashMap<String, Decimal> = summary
        .all_time
        .iter()
        .filter(|a| !a.withholding_tax.amount.is_zero())
        .map(|a| {
            (
                a.withholding_tax.currency.to_string(),
                -a.withholding_tax.amount,
            )
        })
        .collect();

    println!(
        "Dividends: {} currencies, gross {}, tax {}",
        gross_rows.len(),
        if gross == gross_rows {
            "equal"
        } else {
            "DIFFER"
        },
        if tax == tax_rows { "equal" } else { "DIFFER" }
    );
    assert_eq!(gross, gross_rows, "gross Dividends per currency");
    assert_eq!(tax, tax_rows, "Withholding Tax per currency");
}
