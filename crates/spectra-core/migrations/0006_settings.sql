-- User settings as key/value pairs, e.g. the user's own EODHD API key
-- (stored locally only, ADR 0006) and the price-provider order.
CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
