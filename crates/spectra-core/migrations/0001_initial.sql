-- The core schema. The migration history was reset to this one migration
-- before the first release; later changes are new migrations after it.

-- An investor's account at one Broker.
CREATE TABLE accounts (
    id     INTEGER PRIMARY KEY,
    name   TEXT    NOT NULL UNIQUE COLLATE NOCASE,
    -- The BrokerAdapter::id of its first Import, e.g. 'degiro'. NULL until
    -- then; never changed after (ADR 0007).
    broker TEXT
);

-- One upload of one export file into one Account.
CREATE TABLE imports (
    id          INTEGER PRIMARY KEY,
    account_id  INTEGER NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    adapter     TEXT    NOT NULL, -- BrokerAdapter::id, e.g. 'degiro'
    export_kind TEXT    NOT NULL,
    file_name   TEXT    NOT NULL,
    imported_at TEXT    NOT NULL DEFAULT CURRENT_TIMESTAMP
);

-- A line of a broker export, stored verbatim (ADR 0002). Cells are a JSON array
-- of strings in the adapter's canonical column order, values unchanged.
CREATE TABLE raw_rows (
    id          INTEGER PRIMARY KEY,
    import_id   INTEGER NOT NULL REFERENCES imports (id) ON DELETE CASCADE,
    account_id  INTEGER NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    row_number  INTEGER NOT NULL, -- 1-based position among the file's data rows
    booked_on   TEXT    NOT NULL, -- ISO date
    cells       TEXT    NOT NULL,
    fingerprint TEXT    NOT NULL,
    UNIQUE (account_id, fingerprint)
);

-- Derived and disposable: rebuilt per Account from Raw Rows (plus Overrides).
CREATE TABLE transactions (
    id              INTEGER PRIMARY KEY,
    account_id      INTEGER NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    date            TEXT    NOT NULL, -- ISO date (value date where present)
    type            TEXT    NOT NULL, -- TransactionType::as_str
    isin            TEXT,
    instrument_name TEXT,
    amount          TEXT,             -- decimal string
    currency        TEXT,
    description     TEXT    NOT NULL,
    details         TEXT    NOT NULL  -- JSON TransactionDetails
);
CREATE INDEX transactions_by_account_date ON transactions (account_id, date);

-- Every Raw Row belongs to exactly one Transaction.
CREATE TABLE transaction_rows (
    transaction_id INTEGER NOT NULL REFERENCES transactions (id) ON DELETE CASCADE,
    raw_row_id     INTEGER NOT NULL UNIQUE REFERENCES raw_rows (id) ON DELETE CASCADE,
    PRIMARY KEY (transaction_id, raw_row_id)
);

-- A user's manual Transaction Type for a Raw Row (an Override), keyed by the
-- row's Fingerprint so it survives re-imports and re-derivation, and can be
-- set during an Import's preview before the row is stored. Deleting the
-- Raw Row's Import must delete its Overrides explicitly.
CREATE TABLE overrides (
    account_id       INTEGER NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    fingerprint      TEXT    NOT NULL,
    transaction_type TEXT    NOT NULL, -- TransactionType::as_str
    PRIMARY KEY (account_id, fingerprint)
);

-- Market data cache (ADR 0006). Everything fetched records its source and
-- fetch time. User choices live in their own columns that a refresh never
-- writes (`instruments.override_listing_id`).

-- An Instrument the Listing resolver has answered for. A row without
-- Listings means no provider knows the ISIN; it is not asked again
-- automatically. A failed (unavailable) resolution leaves no row.
CREATE TABLE instruments (
    isin                TEXT PRIMARY KEY,
    asset_type          TEXT,             -- AssetType::as_str
    source              TEXT NOT NULL,
    resolved_at         TEXT NOT NULL,    -- RFC 3339 UTC
    listing_id          INTEGER REFERENCES listings (id), -- automatic choice
    override_listing_id INTEGER REFERENCES listings (id)  -- the user's choice
);

-- Candidate Listings of an Instrument. Kept on re-resolution (prices refer
-- to them); upserted by (isin, exchange, ticker).
CREATE TABLE listings (
    id          INTEGER PRIMARY KEY,
    isin        TEXT    NOT NULL REFERENCES instruments (isin) ON DELETE CASCADE,
    exchange    TEXT    NOT NULL, -- OpenFIGI exchange code
    ticker      TEXT    NOT NULL,
    name        TEXT,
    currency    TEXT,             -- NULL until known
    source      TEXT    NOT NULL,
    fetched_at  TEXT    NOT NULL,
    price_error TEXT,             -- last price fetch failed: why; NULL when it succeeded
    -- The earliest day a successful fetch asked the closes from: stored
    -- closes are complete from then on, even where the provider has no close
    -- on that day (a weekend or holiday). NULL until fetched.
    closes_from TEXT,
    -- The latest day a successful fetch asked the closes up to, capped at the
    -- day before the fetch (a day's close may not be published yet on that
    -- day): stored closes are complete up to then. A closed Holding whose
    -- close date it reaches is not fetched again. NULL until fetched.
    closes_to   TEXT,
    UNIQUE (isin, exchange, ticker)
);

-- Daily closes. A refresh adds new days and replaces the latest stored one
-- (it may have been a live bar). Closes come split-adjusted by the provider
-- as of `fetched_at`: the value history scales a close from before a later
-- split back to the quantity held on its date.
CREATE TABLE prices (
    listing_id INTEGER NOT NULL REFERENCES listings (id) ON DELETE CASCADE,
    date       TEXT    NOT NULL, -- exchange-local ISO date
    close      TEXT    NOT NULL, -- decimal string, major currency units
    currency   TEXT    NOT NULL,
    source     TEXT    NOT NULL,
    fetched_at TEXT    NOT NULL, -- RFC 3339 UTC
    PRIMARY KEY (listing_id, date)
);

-- Refresh bookkeeping, e.g. `prices_refreshed_on`.
CREATE TABLE market_state (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

-- Euro reference rates (ADR 0006): units of `currency` per 1 EUR on the
-- publication day `date`. Append-only; other days use the last earlier rate.
CREATE TABLE fx_rates (
    currency   TEXT NOT NULL,
    date       TEXT NOT NULL, -- ISO date
    rate       TEXT NOT NULL, -- decimal string
    source     TEXT NOT NULL,
    fetched_at TEXT NOT NULL, -- RFC 3339 UTC
    PRIMARY KEY (currency, date)
);

-- The user's own tags on an Instrument, keyed by ISIN. Kept apart from the
-- market-data cache (`instruments`) so a refresh never writes them and an
-- Instrument can be tagged before (or without) any Listing resolution.
CREATE TABLE instrument_tags (
    isin   TEXT PRIMARY KEY,
    sector TEXT NOT NULL      -- free text, trimmed, never empty
);

-- Settings as key/value pairs: the Base Currency, Offline Mode and internal
-- state such as the derivation rules version. A missing key means the
-- default.
CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
