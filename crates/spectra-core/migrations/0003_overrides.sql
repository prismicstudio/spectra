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
