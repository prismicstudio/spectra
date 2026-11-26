-- Euro reference rates (ADR 0006): units of `currency` per 1 EUR on the
-- publication day `date`. Append-only; other days use the last earlier rate.
-- (Base Currency and Offline Mode live in `settings`, migration 0006.)
CREATE TABLE fx_rates (
    currency   TEXT NOT NULL,
    date       TEXT NOT NULL, -- ISO date
    rate       TEXT NOT NULL, -- decimal string
    source     TEXT NOT NULL,
    fetched_at TEXT NOT NULL, -- RFC 3339 UTC
    PRIMARY KEY (currency, date)
);
