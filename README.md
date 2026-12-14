<p align="center">
  <img src="docs/assets/banner.svg" alt="Spectra" width="100%">
</p>

<h1 align="center">Spectra - local-first DEGIRO portfolio and dividend tracker</h1>

<p align="center">
  <a href="https://github.com/prismicstudio/spectra/releases"><strong>Download</strong></a>
  &nbsp;·&nbsp;
  <a href="https://github.com/prismicstudio/spectra/discussions">Discussions</a>
  &nbsp;·&nbsp;
  <a href="https://github.com/prismicstudio/spectra/issues">Report a bug</a>
</p>

Spectra is an open-source, **local-first** desktop app that tracks your
investment portfolio and dividends from your broker's own exports. It reads
the files your broker already gives you, keeps everything in a database file
on your machine, and shows your Holdings, Transactions, dividends, performance
and allocation.

<p align="center">
  <img src="docs/assets/screenshots/dashboard.png" alt="The Spectra Dashboard: portfolio value, allocation by Holding, value and net invested over time, and total return" width="100%">
</p>

<table>
  <tr>
    <td width="50%"><a href="docs/assets/screenshots/holdings.png"><img src="docs/assets/screenshots/holdings.png" alt="Holdings"></a></td>
    <td width="50%"><a href="docs/assets/screenshots/holding.png"><img src="docs/assets/screenshots/holding.png" alt="A Holding with its price chart"></a></td>
  </tr>
  <tr align="center">
    <td>Holdings</td>
    <td>A Holding, with its price chart</td>
  </tr>
  <tr>
    <td width="50%"><a href="docs/assets/screenshots/transactions.png"><img src="docs/assets/screenshots/transactions.png" alt="Transactions"></a></td>
    <td width="50%"><a href="docs/assets/screenshots/dividends.png"><img src="docs/assets/screenshots/dividends.png" alt="Dividends"></a></td>
  </tr>
  <tr align="center">
    <td>Transactions</td>
    <td>Dividends</td>
  </tr>
</table>

> **Status: early development.** Spectra is working towards its first release
> (the MVP described below). Not everything listed here is implemented yet;
> see the [open issues](https://github.com/prismicstudio/spectra/issues) for
> progress.

## Why Spectra

Hosted portfolio trackers ask you to hand over your full transaction history
and pay a subscription for what is, at its core, arithmetic over your own
broker exports. Free alternatives often import DEGIRO poorly: DEGIRO's account
export has no transaction-type column, so tools that do not read the free-text
description misread trades, dividends, withholding tax and currency
conversions, and drop stock splits.

Spectra reads every row, groups the rows DEGIRO writes for one trade or
dividend into a single Transaction, and never silently drops a row: anything
it cannot classify lands in a review list where you choose the type yourself.

## Local-first and private

- **Your data stays on your machine.** Everything is stored in a single SQLite
  file in your operating system's app-data directory.
- **No telemetry without your consent.** Spectra collects no usage data unless
  you opt in.
- **Market data without accounts or keys.** Prices and exchange rates come from
  keyless public sources. Only instrument identifiers (ISINs, tickers),
  currencies and dates are sent, never your quantities, amounts or account
  details.
- **Update checks you can turn off.** On launch Spectra asks GitHub whether a
  new version exists; nothing about you or your Portfolio is sent. Turn it off
  under Settings > Updates.
- **Offline Mode** blocks every network request. The app keeps working with the
  last known prices.
- **Open source** under the [AGPL-3.0](LICENSE), so you can check all of the
  above yourself.

## What it does (MVP scope)

- Import a broker export with a preview: rows per Transaction Type, new versus
  already-imported rows and the date range. Re-importing an overlapping export
  only adds the new rows, so you can always simply export "everything".
- Classify rows into Buy, Sell, Dividend, Dividend Tax, Fee, Deposit,
  Withdrawal, Interest, FX Conversion, Corporate Action and Internal, with a
  review list for anything Unclassified and manual Overrides that survive
  future imports.
- Holdings with Average Cost, market value and Unrealized P/L in your Base
  Currency, a Transactions ledger, dividends per month and year with
  Withholding Tax, a Dashboard with total return, and allocation by Holding,
  currency, asset type, domicile and sector.
- Multiple Accounts, aggregated into one Portfolio.
- Backup, restore and delete-all-data.

## Supported brokers

| Broker | Export                            | Status      |
| ------ | --------------------------------- | ----------- |
| DEGIRO | Account statement (`Account.csv`) | In progress |

The DEGIRO import recognises the column headers in any export language, and
reads the descriptions whether they are written in Dutch or English.

Want your broker supported? Each broker is a self-contained Broker Adapter in
the Rust core; see [Writing a Broker Adapter](docs/broker-adapters.md). Opening an issue with
an anonymised sample of the export is a great first step.

## Exporting from DEGIRO

Spectra needs DEGIRO's **Account statement** export, the one that lists every
cash movement (trades, fees, dividends, deposits and currency conversions). The
_Transactions_ and _Portfolio_ exports do not contain enough information and
are rejected with an explanation.

1. Log in to DEGIRO in a web browser.
2. Open the **Account statement** overview (in the Inbox / Activity area,
   depending on your DEGIRO version; the Dutch interface calls it
   _Rekeningoverzicht_).
3. Set the start date to the day you opened your account and the end date to
   today. Exporting everything every time is fine: rows you already imported
   are recognised and skipped.
4. Choose **Export** and pick **CSV**. You get a file such as `Account.csv`.
5. In Spectra, open **Import**, choose the Account it belongs to and select the
   file.

The export contains your full cash history. Keep it private, and remove
amounts and Order Ids before sharing any part of it (for example in an issue).

## Install

Download the installer for Windows, macOS (universal: Apple Silicon and Intel)
or Linux from the
**[Releases page](https://github.com/prismicstudio/spectra/releases)**.

| Platform | File                                     |
| -------- | ---------------------------------------- |
| Windows  | `.exe` installer, or the `-portable.exe` |
| macOS    | `-universal.dmg`                         |
| Linux    | `.AppImage` or `.deb`                    |

The builds are **not code-signed** yet, so your operating system warns on first
launch:

- **Windows**: in the SmartScreen dialog choose _More info_ then _Run anyway_.
  The portable executable needs the Microsoft Edge WebView2 Runtime, which
  Windows 10 and 11 normally ship with.
- **macOS**: drag Spectra to Applications, then right-click it and choose
  _Open_ (or allow it under _System Settings > Privacy & Security_). If macOS
  says the app is damaged, run
  `xattr -dr com.apple.quarantine /Applications/Spectra.app`.
- **Linux**: make the AppImage executable (`chmod +x Spectra-*.AppImage`) or
  install the `.deb` with `sudo apt install ./Spectra-*.deb`.

Once installed, Spectra offers new versions itself and installs them after
checking their signature. The `.deb` package and the Windows portable
executable cannot replace themselves: for those, Spectra links to the new
release to download.

## Build from source

Requirements:

- [Rust](https://rustup.rs/) (stable)
- [Bun](https://bun.sh/) 1.4.5 or newer. Bun is the only supported package
  manager; `npm`, `pnpm` and `yarn` installs are refused.
- The [Tauri v2 system prerequisites](https://v2.tauri.app/start/prerequisites/)
  for your OS (on Linux: `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`,
  `libayatana-appindicator3-dev`, `librsvg2-dev`, `patchelf`).

```sh
git clone https://github.com/prismicstudio/spectra.git
cd spectra
bun install
bun run tauri dev     # run the app in development mode
bun run tauri build   # build installers into target/release/bundle/
```

To run the checks and tests, see [CONTRIBUTING.md](CONTRIBUTING.md).

## Questions and ideas

Ask questions, share ideas and vote on what comes next in
[Discussions](https://github.com/prismicstudio/spectra/discussions). Bugs and
misclassified import rows go to
[Issues](https://github.com/prismicstudio/spectra/issues).

## Contributing

Contributions are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) for setup,
test commands and conventions. Outside contributions require signing the
[Contributor License Agreement](CLA.md); the maintainer asks you to accept it
on your first pull request.

## License

Spectra is licensed under the
[GNU Affero General Public License v3.0](LICENSE) (AGPL-3.0-only). The reasons,
and why contributions need a CLA, are in
[ADR 0004](docs/adr/0004-agpl-license.md).
