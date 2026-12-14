# Extensions

An **Extension** is a separately built feature module compiled into an app
that depends on Spectra's public crates and frontend (ADR 0005). Paid features
ship this way from a separate, private repository. This repository provides
only the seam: the open-source app registers **no** Extensions and has no
paid-feature code paths.

The seam has three halves, and core's own features go through the same ones:

| Layer    | Seam                                                        | Core uses it for                  |
| -------- | ----------------------------------------------------------- | --------------------------------- |
| Core     | `spectra_core::Extension` + `Spectra::open_with`            | `migrations::CORE` (`core`)       |
| Tauri    | `spectra_lib::SpectraApp`, `AppExtension`, `command_set!`   | the core command set              |
| Frontend | `renderSpectra(extensions)` with a `UiContribution` each    | `coreUi` in `src/screens/index.ts` |

Everything named in this document is the **contract**. Changing it breaks the
paid build, so treat changes like a public API change: deliberate, noted in
the changelog, and preferably additive.

## Core: `spectra_core::Extension`

```rust
use spectra_core::extension::{Extension, Migration};

pub struct Forecast;

impl Extension for Forecast {
    fn id(&self) -> &'static str {
        "forecast"
    }

    fn migrations(&self) -> &'static [Migration] {
        &[Migration {
            version: 1,
            name: "forecasts",
            sql: "CREATE TABLE forecast_entries (isin TEXT NOT NULL, ex_date TEXT NOT NULL);",
        }]
    }
}
```

- **Id**: lowercase ASCII letters, digits and `_`, starting with a letter; not
  `core`; unique. It is both the migration namespace and the table prefix, so
  it never changes once shipped. Invalid or duplicate ids make
  `Spectra::open_with` fail with `Error::Invalid`.
- **Migrations**: applied after the core's, each in its own transaction, and
  recorded as `(namespace = id, version)` in `schema_migrations`. Same rules as
  core: append only, never edit a shipped migration. Every object a migration
  creates or alters must be named `<id>_*`; the database refuses anything
  else (including `ALTER TABLE` on core tables) and opening fails with
  `Error::Invalid`. Restoring a backup made without the Extension applies its
  migrations to the restored data.
- **Reading the core**: through the `Spectra` facade's public operations only
  (`list_accounts`, `list_transactions`, `list_holdings`, `dividend_summary`,
  `holding_detail`, `portfolio_summary`, `fx_rates`, `settings`, ...) and the
  view-model types re-exported from `spectra_core`. Core tables are not part
  of the contract.
- **Own data**: `Spectra::extension_db(id, |db| ...)` runs a closure on the
  `rusqlite::Connection` (use the re-exported `spectra_core::rusqlite`). Inside
  it, statements may read and write only `<id>_*` tables; touching a core table
  fails with `Error::Invalid`. The scope ends with the closure.
- **Deleting all data** (Settings) empties Extension tables too, keeping their
  schema.

Open the facade with Extensions via `Spectra::open_with(path, extensions)` or,
in tests, `Spectra::open_in_memory_with(extensions)`.

## Tauri: `spectra_lib::SpectraApp`

The app crate (`spectra`, lib `spectra_lib`) composes the app. The open-source
`spectra_lib::run()` is `SpectraApp::new().run()`.

```rust
use spectra_lib::{AppExtension, CommandResult, Core, SpectraApp, command_set};
use tauri::State;

#[tauri::command]
fn forecast_upcoming(core: State<'_, Core>) -> CommandResult<Vec<Upcoming>> {
    core.with_mut(|spectra| {
        let holdings = spectra.list_holdings(&Default::default())?;
        spectra.extension_db("forecast", |db| upcoming(db, &holdings))
    })
}

fn main() {
    SpectraApp::new()
        .extension(AppExtension::new(Forecast).commands(command_set![forecast_upcoming]))
        .run();
}
```

- `Core` is the managed facade state; `Core::with` / `Core::with_mut` run a
  closure on `Spectra` and map `spectra_core::Error` to the `CommandError`
  shape (`{kind, message}`) the frontend expects.
- `command_set![a, b]` takes `#[tauri::command]` functions by name (no paths).
  Extension and core commands share one namespace: prefix Extension commands
  with the Extension id. Registering a name twice panics when the app starts.
- `SpectraApp::run()` adds the standard plugins (log, opener, dialog, external
  navigation), the updater and its commands (ADR 0008), and opens `spectra.db`
  in the app-data directory.
  `SpectraApp::configure(builder)` adds only the facade state and commands to a
  builder you control (used by the tests with Tauri's mock runtime);
  `open_with(..)` replaces how the facade is opened.

## Frontend: `UiContribution`

Core and every Extension contribute UI as one `UiContribution`
(`src/app/registry.ts`):

```ts
import type { UiContribution } from "@/app/registry"

export const forecastUi: UiContribution = {
  id: "forecast",
  routes: [{ path: "forecast", title: "Forecast", component: ForecastScreen }],
  navigation: [
    { path: "forecast", title: "Forecast", icon: CalendarIcon, group: "main", order: 45 },
  ],
  dashboardWidgets: [{ id: "forecast.upcoming", component: UpcomingCard, order: 25 }],
}
```

- **Routes**: path without leading slash, hash-routed, title shown in the
  header. Paths must be unique across contributions. An optional `actions`
  component is shown at the end of the header (e.g. the screen's main button).
- **Navigation**: sidebar entries in group `main` or `footer`, sorted by
  `order`; core uses multiples of 10, so Extensions slot in between. Each item
  must link to a registered route.
- **Dashboard widgets**: self-loading components laid out on the Dashboard by
  `order` (core: summary 10, value chart 20, Return and Capital 30). Ids are
  unique; prefix them with the Extension id. Each widget gets a padded section
  divided from the next by a hairline, so render content, not a card. Its
  optional `placement` is `full` (default, whole width), or `main` / `side`
  for the wide and the 340px column of a shared row on wide windows (core's
  value chart and Return and Capital pair up this way). Pairing follows
  `order`, not adjacency: each `side` widget takes the side column of the
  first `main` widget whose side column is still free, and `full` widgets
  between them don't break a pair. So give an Extension's `side` widgets an
  `order` above 30: one ordered before core's Return and Capital would take
  its place beside the value chart and push Return and Capital down next to
  an empty column. A `main` widget left without a `side` widget keeps its
  side column empty. Follow core's
  widgets: load with `useMarketBound` so they refresh with market data.
- Call Extension commands with `command(name, zodSchema, args)` from
  `src/lib/ipc.ts`, as core's API wrappers in `src/api/` do.
- `renderSpectra(extensions)` (`src/app/render.tsx`) mounts the app with core's
  UI plus the given contributions; the open-source `src/main.tsx` passes `[]`.

## Composing a paid app in a separate repository

The private repository builds its own binary and bundle; this repository never
references it.

1. **Bring in the public sources** at a pinned revision, e.g. as a git
   submodule at `spectra/` (the frontend is consumed as source, not a package).
2. **Rust**: a workspace with the Extension crate(s) and an app crate depending
   on the public crates by path (or git + `rev`):

   ```toml
   [dependencies]
   spectra-core = { path = "spectra/crates/spectra-core" }
   spectra = { path = "spectra/src-tauri" }   # lib: spectra_lib
   tauri = { version = "2" }
   ```

   Its `main.rs` builds `SpectraApp::new().extension(..).run()` as above. It
   has its own `tauri.conf.json` (product name, identifier, bundle, updater)
   and `capabilities/` (copy the public ones and add what the Extensions need).
3. **Frontend**: a Vite config whose `@` alias points at `spectra/src` and an
   entry that registers the Extensions' UI:

   ```ts
   // paid/src/main.tsx
   import { renderSpectra } from "@/app/render"
   import { forecastUi } from "./forecast/ui"

   renderSpectra([forecastUi])
   ```

   Extension UI imports public components and helpers (`@/components/...`,
   `@/lib/ipc`) the same way core screens do. Install the public
   `package.json` dependencies (Bun).
4. **Tests**: drive the Extension at the facade seam with
   `Spectra::open_in_memory_with(vec![Box::new(Forecast)])`, and its commands
   through `SpectraApp::configure(tauri::test::mock_builder())` like
   `src-tauri/tests/extension.rs` does here.

The test-only Extensions in `crates/spectra-core/tests/extensions.rs` and
`src-tauri/tests/extension.rs` are the executable version of this contract.
