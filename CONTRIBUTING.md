# Contributing to Spectra

Thanks for helping. This guide covers the setup, the checks every pull request
must pass, the conventions, and the Contributor License Agreement.

## Contributor License Agreement

Spectra is licensed AGPL-3.0. Outside contributions require accepting the
[Contributor License Agreement](CLA.md), which grants the maintainer the right
to relicense your contribution (you keep your copyright). The reasons are in
[ADR 0004](docs/adr/0004-agpl-license.md).

You do not have to do anything up front. On your first pull request the
maintainer asks you to accept the CLA in a comment. One acceptance covers all
later pull requests.

## Setup

Requirements:

- [Rust](https://rustup.rs/) stable, with `clippy` and `rustfmt`
- [Bun](https://bun.sh/) 1.4.5 or newer (the only supported package manager;
  `npm`, `pnpm` and `yarn` installs are refused, so there is only one lockfile)
- The [Tauri v2 system prerequisites](https://v2.tauri.app/start/prerequisites/)
  for your OS. On Debian/Ubuntu:
  `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev patchelf`

```sh
bun install
bun run tauri dev
```

## Project layout

- `crates/spectra-core/`: the Tauri-free Rust core. It owns Broker Adapters,
  classification, the ledger, Holdings and dividend calculations, persistence
  and market data, behind the `Spectra` facade. To add a broker, read
  [Writing a Broker Adapter](docs/broker-adapters.md).
- `src-tauri/`: the desktop app crate. Tauri commands are one-line delegations
  to the core facade.
- `src/`: the React frontend. It only renders view models from the core and
  computes no financial values.

The Cargo workspace lives at the repository root, so build output goes to
`target/`.

## Checks

CI runs these on every pull request; run them locally before pushing:

```sh
bun run typecheck
bun run lint
bun run build                 # builds dist/, which the Tauri crate embeds
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

`bun run build` must run once before the Cargo commands, because the Tauri
crate embeds the built frontend at compile time.

The core test suite needs no network: tests run against an in-memory SQLite
database through the `Spectra` facade (`crates/spectra-core/tests/`). Add tests
there, at the facade level, rather than against internal modules.

Format TypeScript with `bun run format` (Prettier) and Rust with
`cargo fmt --all`.

## Conventions

- **Vocabulary.** Use the terms defined in [GLOSSARY.md](GLOSSARY.md) (Account,
  Import, Raw Row, Transaction, Holding, and so on) in code, UI text, issues and
  pull requests, and avoid the listed alternatives.
- **Decisions.** Architecture decisions are recorded in [docs/adr](docs/adr).
  Respect them; if a change needs to go against one, propose a new ADR in your
  pull request.
- **Money** uses exact decimals with a currency code, never floating point.
- **Migrations** are append-only: add a new numbered file under
  `crates/spectra-core/migrations/`, never edit one that has been released.
- **Commits** follow [Conventional Commits](https://www.conventionalcommits.org/)
  (`feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `chore:`, `ci:` ...).
- **History** stays linear: rebase your branch onto `main` instead of merging
  `main` into it.

## Test data and privacy

Never commit real broker exports or anything derived from them. Test fixtures
must be synthetic: invented amounts, Order Ids and balances. When reporting a
misclassified row, use the "Misclassified import row" issue template, which
explains how to anonymise rows.

## Releasing (maintainers)

The git tag is the only place a version lives. `Cargo.toml`, `package.json`
and `src-tauri/tauri.conf.json` keep a `0.0.0` placeholder; do not bump them.

1. Tag the commit on `main` and push the tag:
   - release: `git tag v0.1.0 && git push origin v0.1.0`
   - release candidate: `git tag v0.1.0-rc.1 && git push origin v0.1.0-rc.1`
2. The Release workflow writes the tag's version into the app, builds Windows,
   macOS (universal) and Linux installers, and attaches them to a **draft**
   GitHub Release named after the tag. Tags with a suffix after `-` (such as
   `-rc.1`) are marked as pre-releases.
3. The builds sign their updater bundles with the updater key, and once every
   build has succeeded the workflow attaches `latest.json` (the updater
   manifest, with the release notes) and publishes the release. Installed apps
   offer it on their next launch, unless it is a pre-release (ADR 0008).

The updater key lives in the repository secrets `TAURI_SIGNING_PRIVATE_KEY`
and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`; its public half is in
`src-tauri/tauri.conf.json`. Losing the key means installed apps can never
verify an update again, so keep a backup outside GitHub. Local builds skip
the updater bundles; `--config src-tauri/tauri.updater.conf.json` turns them
on and then needs the key.

Local builds (`bun run tauri dev` / `build`) report version `0.0.0`. Builds are
unsigned for now.
