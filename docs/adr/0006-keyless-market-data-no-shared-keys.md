# Keyless market data only; never ship a shared API key or proxy

The app works on first launch without any API key: OpenFIGI (Listing resolution), Yahoo's unofficial chart endpoint (prices, price history, dividend history) and ECB reference rates (FX), all behind provider traits. Spectra never embeds a shared key or runs a relay server, because keyed providers' terms forbid redistribution and a proxy would break local-first. Yahoo's terms are a grey area and the endpoint may break or rate-limit an IP, which is why it sits behind a swappable trait. See `docs/research/market-data-sources.md`.

## Considered Options

- **The user's own EODHD key as an optional price provider** (built, then removed): an official, stable source with personal-use terms. In practice the free plan (20 calls a day, one year of history) ran out on a portfolio of more than about 20 Holdings and could not backfill older Trades; it skipped multi-currency venues (London, SIX); its raw closes mixed with Yahoo's split-adjusted ones; and the key sat in plain text in the database and its backups. Its only real benefit was insurance against Yahoo breaking, which the provider trait already gives at the cost of building a replacement when needed. If Yahoo becomes unusable, a keyed provider comes back as a new decision, not by restoring this one.
