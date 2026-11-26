# Paid features are compile-time Extensions in a separate repository

Premium features (first: upcoming-dividend forecast) live outside this repository as Extensions. The public crates expose an `Extension` trait (registers Tauri commands, owns its own migrations and tables, reads the ledger, Holdings and dividends through the core's public API), and the frontend exposes matching registries (routes, navigation items, dashboard widgets). A private repository builds its own app binary that depends on the public crates and registers its Extensions; the open-source build registers none. The core never contains "pro" branches, only the registry.

## Considered Options

- Runtime plugins (dylib/WASM loaded from disk): no stable Rust ABI, sandboxing and versioning burden.
- Sidecar process over IPC: second runtime to ship and keep in sync.

## Consequences

- The core's public API is a contract for Extensions; breaking it breaks the paid build.
- Extensions must namespace their tables and never write core tables.
