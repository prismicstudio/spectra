-- The user's own tags on an Instrument, keyed by ISIN. Kept apart from the
-- market-data cache (`instruments`) so a refresh never writes them and an
-- Instrument can be tagged before (or without) any Listing resolution.
CREATE TABLE instrument_tags (
    isin   TEXT PRIMARY KEY,
    sector TEXT NOT NULL      -- free text, trimmed, never empty
);
