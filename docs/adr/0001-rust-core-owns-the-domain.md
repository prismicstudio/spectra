# Rust core crate owns the domain; Tauri and React stay thin

All domain logic (Broker Adapters, classification, the Transaction ledger, Holdings and dividend math, persistence, market-data providers) lives in a Tauri-free Rust workspace crate, `spectra-core`. The Tauri app only exposes commands that call into it, and the React frontend only renders the view models it returns. This gives one test seam (the core's public API, exercised with export fixtures), lets the core be reused by a CLI or other front-ends, and keeps financial arithmetic in one language with exact decimal types.

## Considered Options

- Parsing and calculations in TypeScript: faster UI iteration, but splits the domain across two languages and makes the SQLite layer a second source of truth.
