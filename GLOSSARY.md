# Spectra

Open-source, local-first desktop tracker for a retail investor's portfolio and dividends, built from broker exports.

## Sources

**Broker**:
A firm holding the investor's securities and cash, whose exports Spectra reads (e.g. DEGIRO).
_Avoid_: Exchange, platform

**Account**:
One investor's account at one Broker; every Import lands in exactly one Account. Its Broker is fixed by its first Import and never changes; afterwards it rejects Imports from any other Broker.
_Avoid_: Profile, user

**Portfolio**:
The aggregate of all Accounts, valued in the Base Currency.
_Avoid_: Wallet

**Base Currency**:
The currency the Portfolio is reported in; amounts keep their original currency and are converted for display.
_Avoid_: Home currency, reporting currency

**Broker Adapter**:
The broker-specific translator from an export file into Raw Rows and Transactions.
_Avoid_: Importer, parser, connector

**Import**:
One upload of one export file into one Account.
_Avoid_: Sync, upload

**Raw Row**:
A line of a broker export, stored verbatim, from which Transactions are derived.
_Avoid_: Record, line item

**Fingerprint**:
The identity of a Raw Row that makes re-importing overlapping exports idempotent.
_Avoid_: Hash, row id

**Classification Rule**:
A pattern mapping a broker's free-text description to a Transaction Type.

**Override**:
A user's manual Transaction Type for a Raw Row, which wins over Classification Rules.

## Ledger

**Transaction**:
A normalized, broker-independent economic event in an Account, derived from one or more Raw Rows.
_Avoid_: Mutation, movement, entry

**Transaction Type**:
The kind of a Transaction: Buy, Sell, Dividend, Dividend Tax, Fee, Deposit, Withdrawal, Interest, FX Conversion, Corporate Action, Internal or Unclassified.

**Trade**:
A Buy or Sell of an Instrument, including its fees and any currency conversion.
_Avoid_: Order, deal

**Corporate Action**:
An issuer-driven change to a Holding's quantity or Instrument (stock split, reverse split, ISIN change) that preserves its total cost and involves no cash.
_Avoid_: Split (as the general term), product change

**Internal**:
A Transaction Type for cash plumbing inside the broker (cash sweeps, money-market transfers, payment reservations, a booking and its reversal) that never changes the investor's position.
_Avoid_: Ignored, noise

**Unclassified**:
A Transaction Type for a Raw Row no Classification Rule matched; it waits for an Override.
_Avoid_: Unknown, other

## Holdings

**Instrument**:
A security identified by its ISIN, independent of where it trades.
_Avoid_: Product, stock, asset, security

**Listing**:
An Instrument on a specific exchange with its own ticker and trading currency.
_Avoid_: Symbol, quote

**Holding**:
The current position in one Instrument within an Account: quantity and Average Cost.
_Avoid_: Position, asset

**Average Cost**:
Total purchase cost including fees divided by quantity held; sells reduce quantity but not the per-unit cost.
_Avoid_: Cost basis, GAK

**Realized P/L**:
Gain or loss locked in by a Sell, measured against Average Cost.
_Avoid_: Profit

**Unrealized P/L**:
Current market value of a Holding minus its Average Cost times quantity.

**Total Return**:
Everything the investment has earned since its first Transaction: Unrealized and Realized P/L, Net Dividends and Interest, less Fees.
_Avoid_: Performance, profit

**Known Value**:
The Portfolio value counting only the Holdings that have a price and exchange rate, plus cash; shown, marked partial, while some Holding is unpriced. Never used for returns.
_Avoid_: Estimated value

**Estimated**:
A value or Period Return that rests on days without an exact value: a closed Holding without any market data valued at its trade prices, or a Holding without a price left out.
_Avoid_: Approximate, partial (for returns)

**Period Return**:
The gain over a chosen period: the change in market value minus the net capital added during it; Total Return is the Period Return over all time.
_Avoid_: Performance, profit

**Time-Weighted Return**:
A Period Return as a percentage that leaves out the effect of when capital was added or withdrawn, so periods and investments can be compared.
_Avoid_: TWR (in the UI), performance percentage

## Dividends

**Gross Dividend**:
Dividend amount before Withholding Tax.

**Withholding Tax**:
Tax deducted at source by the Instrument's country before the Dividend reaches the Account.
_Avoid_: Dividend tax (except as the Transaction Type name), bronbelasting

**Net Dividend**:
Gross Dividend minus Withholding Tax: the cash actually received.

**Yield on Cost**:
Trailing twelve months of Gross Dividends of a Holding divided by its Average Cost times quantity.

## Product

**Extension**:
A separately built feature module that plugs into Spectra's core and UI registries; paid features ship as Extensions.
_Avoid_: Plugin, add-on, module

**Offline Mode**:
A setting under which Spectra makes no network requests and works from stored data only.
