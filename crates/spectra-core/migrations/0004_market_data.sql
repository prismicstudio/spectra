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
    UNIQUE (isin, exchange, ticker)
);

-- Daily closes, append-only.
CREATE TABLE prices (
    listing_id INTEGER NOT NULL REFERENCES listings (id) ON DELETE CASCADE,
    date       TEXT    NOT NULL, -- exchange-local ISO date
    close      TEXT    NOT NULL, -- decimal string, major currency units
    currency   TEXT    NOT NULL,
    source     TEXT    NOT NULL,
    fetched_at TEXT    NOT NULL,
    PRIMARY KEY (listing_id, date)
);

-- Refresh bookkeeping, e.g. `prices_refreshed_on`.
CREATE TABLE market_state (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
