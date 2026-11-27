-- Whether a stored close was split-adjusted by its provider as of its
-- `fetched_at` (Yahoo divides closes before a split by its ratio; EODHD's
-- closes are raw). The value history scales such closes back to the
-- quantity held on their date.
ALTER TABLE prices ADD COLUMN split_adjusted INTEGER NOT NULL DEFAULT 0;

UPDATE prices SET split_adjusted = 1 WHERE source = 'Yahoo';
