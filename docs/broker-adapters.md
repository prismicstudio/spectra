# Writing a Broker Adapter

A Broker Adapter turns one broker's export file into Raw Rows and derives
Transactions from them. Everything else (Fingerprints, duplicate detection,
Overrides, persistence, the import report, Holdings, Dividends) is written
once, in the core, for every broker. This guide shows where an adapter plugs
in, using the DEGIRO adapter as the worked example.

Read [GLOSSARY.md](../GLOSSARY.md) first; the terms below (Raw Row,
Fingerprint, Classification Rule, Override, Transaction Type, Internal,
Unclassified ...) are used exactly as defined there. The storage model is
[ADR 0002](adr/0002-raw-rows-and-derived-transactions.md).

## Where things live

| Path                                               | What                                                                    |
| -------------------------------------------------- | ----------------------------------------------------------------------- |
| `crates/spectra-core/src/adapter.rs`               | The `BrokerAdapter` trait and the `ADAPTERS` registry                   |
| `crates/spectra-core/src/import/`                  | Broker-independent import: detection loop, Fingerprints, dedupe, report |
| `crates/spectra-core/src/transactions.rs`          | `TransactionType`, `TransactionDetails`, `DerivedTransaction`           |
| `crates/spectra-core/src/brokers/<broker>/`        | One directory per adapter                                               |
| `crates/spectra-core/src/brokers/degiro/format.rs` | Columns, header aliases per language, number and date parsing           |
| `crates/spectra-core/src/brokers/degiro/rules.rs`  | The Classification Rule table                                           |
| `crates/spectra-core/src/brokers/degiro/derive/`   | Grouping rules: rows to Transactions                                    |
| `crates/spectra-core/tests/`                       | Facade-level tests and synthetic fixtures                               |
| `crates/spectra-core/tests/reconciliation.rs`      | Opt-in check against real exports (never committed)                     |

## The trait

```rust
pub trait BrokerAdapter: Sync {
    fn id(&self) -> &'static str;          // stored with each Import; never change it
    fn broker(&self) -> &'static str;      // display name
    fn rules_version(&self) -> u32;        // bump when derivation changes
    fn columns(&self) -> &'static [&'static str]; // display names of ParsedRow::cells
    fn detect(&self, file: &ImportFile) -> Detection;
    fn parse(&self, file: &ImportFile) -> Result<ParsedFile>;
    fn derive(&self, rows: &[AdapterRow<'_>]) -> Result<Vec<DerivedTransaction>>;
}
```

Register the adapter by adding it to `ADAPTERS` in `adapter.rs` and its module
to `brokers/mod.rs`. Adapters are compiled in (see
[ADR 0005](adr/0005-compile-time-extension-seam.md)); there is no runtime
plugin loading.

### `detect`

Called for every adapter in `ADAPTERS` order until one does not answer
`NotMine`. Return:

- `Detection::NotMine` when the file is not this broker's, so the next adapter
  gets a look. Be strict: a false `Accepted` hides every later adapter.
- `Detection::Accepted { export_kind }` for an export you import.
- `Detection::Rejected(message)` for this broker's export of a kind Spectra
  cannot use. The message is shown to the user, so say which export to
  download instead (DEGIRO rejects its Portfolio and Transactions exports and
  explains how to get the Account statement).

### `parse`

Returns `ParsedFile { export_kind, rows, warnings }`. Each `ParsedRow` holds:

- `cells`: the row's values **verbatim**, in the adapter's **canonical column
  order**. If the broker exports headers in several languages, map them to one
  order (DEGIRO: `HEADER_ALIASES` in `format.rs`) so the same row exported in
  Dutch or English has identical cells. Cells feed the Fingerprint, so this is
  what makes an NL export and an EN export of the same account deduplicate.
- `booked_on`: the booking date, for the import report.

Fail the whole file with `Error::Invalid("line N: ...")` on a malformed row;
use `warnings` for things the user should check but that did not stop the
import (DEGIRO warns when it read an unknown header language by position).
Parse with a real CSV reader, strip a UTF-8 BOM, skip blank lines.

Do not change what an existing adapter puts in `cells` once released: stored
Raw Rows and their Fingerprints would no longer match re-imports.

### `derive`

Receives **all** of an Account's Raw Rows for this adapter (stored plus the
ones being imported), each as `AdapterRow { cells, override_type }`, and
returns `DerivedTransaction`s. The contract:

- Every input index appears in exactly one `DerivedTransaction::rows`. A row
  you cannot place becomes its own `Unclassified` Transaction; never drop it.
- Row order is the order rows were stored and carries no meaning. Group by
  content (dates, times, Order Ids, ISINs, amounts), not by position.
- `override_type`, when set, wins over every Classification Rule.
- Derivation is a pure function of the rows and Overrides: the core wipes and
  re-derives the whole Account on every Import, Override and `rederive`.
- Derivation is also versioned: `rules_version` is stored with the
  Transactions it derived. **Bump it in any change that would derive
  different Transactions from the same Raw Rows** (a Classification Rule, a
  grouping rule, a details field). When a database is opened or restored
  with Transactions derived under other versions, every Account is
  re-derived, so a rule fix reaches existing data without a re-import.

A `DerivedTransaction` has `date` (value date where the broker gives one),
`transaction_type`, `instrument` (`InstrumentRef { isin, name }`), `amount`
(net cash effect in one currency, or `None`), `description` (the broker's own
text, for review), `details` and `rows`. `details` is a `TransactionDetails`
variant that later features read:

| Transaction Type | `details`                                                                            |
| ---------------- | ------------------------------------------------------------------------------------ |
| Buy, Sell        | `Trade(Trade { side, quantity, price, gross, fees, fx_rate, settled, executed_at })` |
| Dividend         | `Dividend(Dividend { gross, withholding_tax, net, settled })`                        |
| FX Conversion    | `FxConversion(FxConversion { sold, bought, rate })`                                  |
| Corporate Action | `CorporateAction(CorporateAction { from, to, direction_known, effective_at })`       |
| everything else  | `None`                                                                               |

Holdings replay Buy, Sell and Corporate Action details; Dividend reporting
reads Dividend details. A Trade's `amount` is its `settled` amount (fees
included, Base Currency); a Dividend's is `settled` if it was converted, else
`net`. If your adapter emits a Buy without `Trade` details, Holdings ignore it.

## Classification Rules

A Classification Rule maps a broker's free-text description to what a row is.
DEGIRO keeps them as one data table in `rules.rs`:

```rust
pub(super) const CLASSIFICATION_RULES: &[(&str, RowKind)] = &[
    (r"^(Koop|Buy) \d+ @ ", RowKind::Buy),
    (r"^(Valuta Creditering|FX Credit)$", RowKind::FxCredit),
    (r"^(Dividendbelasting|Dividend Tax)$", RowKind::DividendTax),
    (r"^Dividend$", RowKind::Dividend),
    // ...
];
```

- Patterns are case-insensitive regexes on the trimmed description; the
  **first match wins**, so put specific patterns before general ones
  (`Dividend Tax` before `Dividend`).
- One table covers every language: add a phrasing as an alternative in the
  existing pattern, not as a new code path. Supporting a newly reported
  phrasing should be a one-line data change plus a test.
- A rule yields a `RowKind` (what one row is), not yet a Transaction Type.
  A row kind can end up in different Transaction Types depending on its
  neighbours (an FX credit is part of a Trade, a Dividend or an FX
  Conversion).
- No match gives `RowKind::Unknown`, which ends up `Unclassified` and appears
  on the review list. Prefer Unclassified over a guess: an event Spectra
  cannot value correctly (DEGIRO: mergers with cash, spin-offs, rights issues)
  deliberately matches no rule.

A new broker does not have to copy this structure, but keep the property
reviewers rely on: rules are a table, readable without following control flow.

## Grouping rules

Many economic events span several rows (DEGIRO: a USD buy is a trade row, a
fee row and an FX credit/debit pair sharing an Order Id). DEGIRO derives in
three steps (`derive/mod.rs`):

1. Parse and classify every row into a `Pool`.
2. Run `GROUPING_RULES` in order. Each is a `fn(&mut Pool)` that takes the rows
   it recognises out of the pool as Transactions.
3. `single_row::group` turns each leftover row into a one-row Transaction by
   its kind and sign, or `Unclassified`. Any leftover row with an Order Id is
   Unclassified: it belonged to a Trade that could not be assembled.

Current order, and why:

| Rule               | Takes                                                                                     |
| ------------------ | ----------------------------------------------------------------------------------------- |
| `overridden`       | Rows with an Override, each as its own Transaction of that type (first, so Overrides win) |
| `withdrawal`       | The cancelling `Processed Flatex Withdrawal` −/+ pair (Internal)                          |
| `internal`         | iDEAL reservation pairs, cash sweep plus bank transfer pairs (Internal)                   |
| `corporate_action` | Split and ISIN-change legs, paired per booking date                                       |
| `trade`            | Rows sharing an Order Id, including their FX pair (before Dividends and FX Conversions)   |
| `dividend`         | Dividend plus tax by ISIN, value date and currency; automatic FX pairs that settle them   |
| `fx_conversion`    | Remaining FX credit/debit pairs without an Order Id, same date and time                   |

Overrides are per row: an overridden row becomes its own Transaction and is
no longer available to any other grouping rule. Overriding one row of a
multi-row event (say, the fee row of a Trade) therefore splits that event:
the remaining rows are grouped without it, or end up Unclassified if they no
longer form a Trade. This is deliberate (the user said what that row is) and
mostly moot, since Overrides are meant for Unclassified rows, which are not
part of a grouped event to begin with.

Corporate Action legs without a Buy/Sell word but with a signed amount take
their direction from the sign: a negative amount is read as units coming in,
like the cash leg of a Buy. This matches the ISIN-change rows seen so far but
has not been confirmed for split rows; when the direction stays unknown,
Holdings take as `from` the side matching the quantity held.

Pool API for a rule: `open()` and `open_of(kind)` list rows not yet taken,
`is_open(i)`, `row(i)`, then either `group(type, &[indices])` with the
defaults of `Draft::new` (first row's value date, first real ISIN, summed
amount if one currency, distinct descriptions joined with `·`) or build a
`Draft`, adjust it (details, amount) and `emit(draft)`. Taking a row twice
panics.

To add a grouping: create `derive/<name>.rs` with
`pub(super) fn group(pool: &mut Pool)`, add `mod <name>;` and one entry in
`GROUPING_RULES` where it should get first pick.

Lessons from real DEGIRO exports that apply to most brokers:

- Do not assume related rows share a date. DEGIRO books the automatic FX
  conversion of foreign Dividends days later, as one pair covering several
  Dividends of several Instruments; it is matched by exact amount.
- A broker's running balance column is not reliable enough to derive anything
  from; keep it for display.
- Cash plumbing (sweeps to a bank account, payment reservations, a
  withdrawal booked out and back in) must net to zero as Internal, or Deposits
  and Withdrawals are overstated.

## Tests and fixtures

Test at the facade (`Spectra::open_in_memory()`), never against adapter
internals: import a file with `commit_import` and assert on
`list_transactions`, `list_holdings`, `dividend_summary` or the
`ImportReport`. The adapter's module layout can then change freely.

Helpers in `crates/spectra-core/tests/common/mod.rs`:

- `workspace()`: an in-memory `Spectra` with one Account.
- `nl_export(&[rows])` / `export(header, &[rows])`: an export file from
  inline CSV rows, one test, one event.
- `NL_EXPORT`, `EN_EXPORT`, `DIVIDENDS_EXPORT`: whole sample files from
  `tests/fixtures/degiro/`.

Fixture conventions:

- **Synthetic only.** Never commit a real export or anything derived from it
  (amounts, Order Ids, balances, positions, account names). Invent values.
- Use fake Instruments with valid ISIN check digits (DEGIRO fixtures use
  `NL0000000016`, `US0000000028`, `US0000000069`, `IE0000000038`; spare:
  `IE0000000046`, `NL0000000057`) and Order Ids like
  `00000000-0000-4000-8000-00000000000N`.
- Reproduce the broker's file shape exactly: header row, column count,
  quoting, decimal separator, row order (DEGIRO: newest first), trailing empty
  cells. Cover each header language the adapter claims to support, and both
  description languages if they can differ from the header language.
- Keep amounts internally consistent (trade amount = quantity × price, FX legs
  matching the rate) so tests catch derivation bugs, not fixture typos.
- Rows the reference data never shows (identical duplicate rows, corporate
  actions, unusual currencies) still need hand-written fixtures.

Tests a new adapter should have, mirroring `tests/degiro.rs`, `tests/import.rs`
and friends: each row kind classifies as expected, multi-row events group into
one Transaction, the other header language produces identical Transactions and
deduplicates, re-importing the same file adds no rows, unrelated or wrong
exports are rejected with a helpful message, and the sample export accounts for
every row with a known count of Unclassified rows.

### Reconciling against your own export

`tests/reconciliation.rs` imports real exports and checks that nothing is lost
or double-counted: importing the NL and then the EN export adds no rows and
changes no Transactions, every Raw Row is in exactly one Transaction (and the
Unclassified count is printed), Holdings quantities match what the broker
shows, and Dividend totals equal the Dividend rows of the file. It reads
`Account-NL.csv`, `Account-EN.csv` and the optional
`expected-holdings.toml` (template:
`tests/fixtures/reconciliation/expected-holdings.example.toml`) from the
gitignored `reference/` directory, or from `SPECTRA_REFERENCE_DIR`, and passes
with a "skipped" message when they are absent:

```sh
SPECTRA_REFERENCE_DIR=/path/to/reference \
  cargo test -p spectra-core --test reconciliation -- --nocapture
```

Its output is aggregate only (row counts per Transaction Type, Unclassified
descriptions with digits redacted), so it can be quoted in a pull request.
When it fails, reproduce the shape of the offending rows in a synthetic
fixture, fix the adapter test-first, and only then re-run the reconciliation.

### Fake providers

No test may reach the network. Market-data providers (`ListingResolver`,
`PriceProvider`, `FxProvider` in `market/mod.rs`) are injected into the facade
with `Spectra::with_providers(Providers::none().with_...)`, and
`spectra_core::market::fake` has in-memory fakes for each: `FakeResolver`
(Listings per ISIN), `FakePrices` (closes per exchange and ticker; call
`.split_adjusted()` to behave like Yahoo) and `FakeFx` (euro rates per
currency and date). Each records the calls it received and can be told to
fail with a `ProviderError`. Tests of a real provider's parsing replay
recorded responses from `tests/fixtures/market/` through `RecordedHttp`, an
`HttpClient` that serves canned responses in order. Live checks against the
real services are `#[ignore]`d (`tests/market_live.rs`).

## Checklist for a new broker

1. `brokers/<broker>/` with a type implementing `BrokerAdapter`; add it to
   `brokers/mod.rs` and `ADAPTERS`.
2. A stable `id`, a `rules_version` starting at 1, canonical columns and
   their display names.
3. `detect` that is strict about `Accepted` and explains `Rejected`.
4. A Classification Rule table; unknown descriptions stay Unclassified.
5. Grouping so every row lands in exactly one Transaction, with `Trade` and
   `Dividend` details where they apply.
6. Synthetic fixtures and facade-level tests as above.
7. A row in the README's supported-brokers table and export instructions.
