# Store Raw Rows verbatim; derive Transactions from them

Every Import stores the broker's rows unchanged as Raw Rows (with a Fingerprint for idempotent re-import), and Transactions are a derived layer rebuilt from Raw Rows plus user Overrides. Broker exports are messy (DEGIRO splits one Trade over several rows, and its descriptions are free text), so Classification Rules will keep improving; keeping the raw layer means a rule fix or a new Override re-derives history without asking the user to re-upload, and nothing is ever silently dropped.

## Consequences

- Transactions must be treated as disposable and reproducible: user intent lives in Overrides on Raw Rows, never as edits to Transactions.
