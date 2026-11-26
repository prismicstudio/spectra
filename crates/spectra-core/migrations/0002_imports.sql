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
