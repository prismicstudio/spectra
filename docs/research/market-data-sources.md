# Market data sources for spectra

Retrieved: 2026-11-26. Every claim cites a URL. Lines starting **[live probe]** come from a `curl` request made on 2026-11-26 from a desktop (non-browser) client. They show how an endpoint behaved that day, not how it is documented. **[unverified]** marks claims we could not confirm against a primary source.

Context: spectra is a local-first Tauri v2 desktop app with a Rust backend. The first import is the DEGIRO Account CSV, which carries ISIN, product name, currency and amounts but no ticker. The target user is a Dutch retail investor. All network calls run from Rust, so browser CORS does not apply. A web build or a call made from the webview would hit CORS: Yahoo and Stooq send no permissive CORS headers [unverified].

## 0. What the app needs

| Need | Why | Must have | Nice to have |
|---|---|---|---|
| ISIN → listing (ticker + exchange) | DEGIRO rows only carry an ISIN; every price API is keyed by ticker | yes | |
| EOD price, current + history | portfolio value, performance | yes | intraday |
| FX (EUR base) | multi-currency holdings | yes | |
| Dividend history | ex-date, amount | yes (DEGIRO CSV already has cash received) | pay date |
| Dividend calendar / forecast | upcoming income | nice | declared amounts |
| WHT rates | net forecast, reclaim hints | nice (actual WHT is in the CSV) | |
| Metadata | allocation by type, sector, country | yes (type) | ETF look-through |

## 1. ISIN → ticker / exchange

| Source | Auth | Free limits | EU coverage | Terms for an OSS app | Notes |
|---|---|---|---|---|---|
| **OpenFIGI** `/v3/mapping` | Key optional (`X-OPENFIGI-APIKEY`) [docs](https://www.openfigi.com/api/documentation) | No key: 25 req/min with 10 jobs/req. Free key: 250 req/min with 100 jobs/req. `/v3/search`: 5/min without a key, 20/min with one [docs](https://www.openfigi.com/api/documentation) | Full. For ASML (NL0010273215) it returns 174 listings across NA, GY, GR, US, LO, ... **[live probe]** | FIGIs are public domain, and commercial use and redistribution are allowed. Security descriptions are not clearly covered by that grant. No warranty [ToS](https://www.openfigi.com/docs/terms-of-service) | Filter with `exchCode` or `micCode` (one or the other, not both) [docs](https://www.openfigi.com/api/documentation). `{"idType":"ID_ISIN","idValue":"NL0010273215","micCode":"XAMS"}` returns one row, ticker `ASML` with exchCode `NA` **[live probe]**. 1,114 exchCode values exist [values](https://api.openfigi.com/v3/mapping/values/exchCode) **[live probe]** |
| Yahoo `/v1/finance/search?q=<ISIN>` | none (unofficial) | Undocumented. yfinance defines `YFRateLimitError` [src](https://github.com/ranaroussi/yfinance/blob/main/yfinance/exceptions.py) | Returns only one "best" listing, which may not be the one you hold. IE00B3RBWM25 returned `VWRD.L` (LSE, USD), not `VWRL.AS` **[live probe]** | See Yahoo row in §2 | yfinance's `get_ticker_by_isin` uses this with `max_results=1` [src](https://github.com/ranaroussi/yfinance/blob/main/yfinance/utils.py). Good as a fallback, unreliable as the primary resolver |
| EODHD search | Free key needed. The demo token does not work for search [docs](https://eodhd.com/financial-apis/search-api-for-stocks-etfs-mutual-funds-and-indices) | Free plan: 20 calls/day [pricing](https://eodhd.com/pricing) | Accepts an ISIN. Returns Code, Exchange, ISIN, Type, Currency, Country and isPrimary [docs](https://eodhd.com/financial-apis/search-api-for-stocks-etfs-mutual-funds-and-indices) | Bring your own key (BYO), see §2 | |
| Alpha Vantage `SYMBOL_SEARCH` | Free key | 25 req/day [support](https://www.alphavantage.co/support/) | Keyword search, not ISIN search [docs](https://www.alphavantage.co/documentation/) | | Not useful for ISINs |

**Listing selection.** One ISIN maps to many listings. Pick the listing in this order:
1. The exchange the user actually trades on, if the import provides it. The DEGIRO *Transactions* export has a venue column; the Account CSV does not [unverified].
2. Otherwise, the listing whose trading currency matches the CSV row currency, on the issuer's home exchange.
3. Let the user override the choice, and persist it.

**exchCode → Yahoo suffix map** (a static table we bundle). Yahoo suffixes come from [Yahoo help](https://help.yahoo.com/kb/SLN2310.html). The OpenFIGI codes are confirmed present in the [values list](https://api.openfigi.com/v3/mapping/values/exchCode) **[live probe]**. The pairing between the two columns is our own mapping:

| Venue | OpenFIGI exchCode | Yahoo suffix | EODHD code |
|---|---|---|---|
| Euronext Amsterdam | NA | .AS | AS [unverified] |
| Xetra | GY | .DE | XETRA [unverified] |
| Euronext Paris | FP | .PA | PA [unverified] |
| Euronext Brussels | BB | .BR | BR [unverified] |
| Borsa Italiana | IM | .MI | MI [unverified] |
| BME Madrid | SM | .MC | MC [unverified] |
| London SE | LN | .L | LSE ([docs](https://eodhd.com/financial-apis/search-api-for-stocks-etfs-mutual-funds-and-indices) uses "LSE") |
| SIX Swiss | SE / SW | .SW | SW [unverified] |
| Stockholm / Copenhagen / Helsinki / Oslo | SS / DC / FH / NO | .ST / .CO / .HE / .OL | [unverified] |
| US composite | US | (none) | US |

## 2. Prices (current + historical)

| Source | Auth | Free limits | EU / ETF coverage | Terms for an OSS app | Stability | Desktop fit |
|---|---|---|---|---|---|---|
| **Yahoo Finance** `/v8/finance/chart/{sym}` (unofficial) | No key. The chart endpoint works without a crumb **[live probe]**. yfinance's comment: "chart API works without its [fc.yahoo.com] cookie" [src](https://github.com/ranaroussi/yfinance/blob/main/yfinance/data.py) | Undocumented, enforced with 429s ([`YFRateLimitError`](https://github.com/ranaroussi/yfinance/blob/main/yfinance/exceptions.py)) | Good. `IWDA.AS` and `VWRL.AS` returned EUR, AMS, `instrumentType: ETF` **[live probe]**. Delay is 15 min for AS/DE/PA, 20 for .L/.MI, 30 for .SW [help](https://help.yahoo.com/kb/SLN2310.html) | Grey area. The Yahoo API ToS grants a revocable licence, bans deriving income from the APIs, and requires removing non-storable data within 24 h [ToS](https://legal.yahoo.com/us/en/yahoo/terms/product-atos/apiforydn/index.html). yfinance says it is "intended for personal use only" [README](https://github.com/ranaroussi/yfinance/blob/main/README.md) | Fragile. yfinance needs cookie, crumb and EU consent-page handling, plus `curl_cffi` Chrome TLS impersonation to avoid blocks [data.py](https://github.com/ranaroussi/yfinance/blob/main/yfinance/data.py), [_http.py](https://github.com/ranaroussi/yfinance/blob/main/yfinance/_http.py) | OK. Each user's machine makes its own personal-use requests, and there is no shared server. Treat it as best-effort |
| **Stooq** CSV `/q/d/l/?s=asml.nl` | none | n/a | Historically wide EU coverage [unverified] | No API ToS found | **Broken for non-browser clients.** On 2026-11-26 it returned a JavaScript SHA-256 proof-of-work challenge instead of CSV **[live probe]**. `/db/h/` returned an empty page to the fetcher | **Not viable** |
| **EODHD** | API token | Free: 20 calls/day, 1 year of EOD history, dividends and splits included. 1 call per EOD request. Cheapest paid plan is €19.99/mo (EOD All-World) [pricing](https://eodhd.com/pricing) | Global (dataset labelled "Global") [pricing](https://eodhd.com/pricing) | A Non-Professional user may use the data "solely in a personal capacity". Redistributing or displaying it to others is prohibited, and account access may not be shared [T&C](https://eodhd.com/financial-apis/terms-conditions) | Official, stable | **Best BYO-key upgrade.** Each user's own key keeps use personal. Never ship a shared key |
| Alpha Vantage | Free key | 25 req/day. `outputsize=full` is premium-only, so free keys get 100 points [support](https://www.alphavantage.co/support/), [docs](https://www.alphavantage.co/documentation/) | Suffixes such as `.LON`, `.DEX` (Xetra), `.TRT`. No Amsterdam example [docs](https://www.alphavantage.co/documentation/) | "unlimited API requests for verified open-source or educational projects" [support](https://www.alphavantage.co/support/). We could not parse the ToS PDF [unverified] | Official | Weak for EU history on the free tier. Optional BYO key |
| Twelve Data | Key | Basic: 8 credits/min, 800/day. Dividends and fundamentals are "No" on Basic. Grow plan is $29/mo [pricing](https://twelvedata.com/pricing) | Basic lists "3 markets" without naming them. EU real-time is listed under Pro [pricing](https://twelvedata.com/pricing). Whether Euronext EOD is on Basic is [unverified] | Free-tier data may not be used commercially (§2.3(l)), redistribution needs authorisation (§2.2(e)), and credentials may not be shared (§2.3(m)) [terms](https://twelvedata.com/terms) | Official | Low value |
| Financial Modeling Prep | Key | Basic: 250 calls/day, EOD. Starter has "US Coverage", Premium adds UK/CA, and only Ultimate ($99+/mo) has "Global Coverage". Corporate calendars start at Premium [pricing](https://site.financialmodelingprep.com/pricing-plans) | Not EU on free or cheap tiers | "Displaying or redistributing data ... requires a specific Data Display and Licensing Agreement" [pricing](https://site.financialmodelingprep.com/pricing-plans) | Official | Not suitable |
| Marketstack | Key | Free: 100 req/month, EOD only, 1 year of history, dividends and splits, HTTPS. Basic is $9.99/mo for 10k req [pricing](https://marketstack.com/pricing) | "70 Stock Exchanges". Euronext and Xetra are not confirmed [pricing](https://marketstack.com/pricing) | not reviewed | Official | 100/month is too low for daily refresh |
| Finnhub | Key | The pricing page did not render for us [pricing](https://finnhub.io/pricing) | [unverified] | [unverified] | | Not evaluated |

## 3. FX rates

| Source | Auth | Limits | Coverage | Terms | Notes |
|---|---|---|---|---|---|
| **ECB euro reference rates** (static files) | none | n/a (static files) | 29 currencies vs EUR. Published around 16:00 CET on TARGET working days. RUB is suspended [ECB](https://www.ecb.europa.eu/stats/policy_and_exchange_rates/euro_reference_exchange_rates/html/index.en.html) | Free reuse if "the ECB must be cited as the source" and the data appears accurately [disclaimer](https://www.ecb.europa.eu/services/disclaimer/html/index.en.html). Rates are "for information purposes only" [ECB](https://www.ecb.europa.eu/stats/policy_and_exchange_rates/euro_reference_exchange_rates/html/index.en.html) | `eurofxref-hist.zip` holds the full history in one download, `eurofxref-daily.xml` the latest day, and `eurofxref-hist-90d.xml` the last 90 days [ECB](https://www.ecb.europa.eu/stats/policy_and_exchange_rates/euro_reference_exchange_rates/html/index.en.html). Ideal for local-first: seed once, then fetch the daily delta. The ECB Data Portal API returned 503 to our fetch [unverified] |
| **Frankfurter** | none, "You don't need an API key" | No daily or monthly caps, only rate limiting against abuse [docs](https://frankfurter.dev/docs/) | v2 API at `api.frankfurter.dev/v2/`: 219 currencies from many central banks, with ECB as one provider (`/v2/providers/ecb/rates`). History back to 1948 for USD [docs](https://frankfurter.dev/docs/) | Code is MIT. "Frankfurter doesn't own the rates", so each provider's terms apply [license](https://frankfurter.dev/license/) | Convenient JSON. Self-hostable through Docker [docs](https://frankfurter.dev/docs/) |

Recommendation: use the ECB files as the default because they come from the source and carry no third-party dependency. Frankfurter is the fallback for currencies the ECB does not cover.

## 4. Dividend history and calendar

| Source | History | Ex-date | Pay date | Upcoming / declared | Auth / terms |
|---|---|---|---|---|---|
| **DEGIRO CSV (import)** | Cash actually received, plus WHT rows | no | booking date ≈ pay date | no | local. The column and row semantics (e.g. "Dividend", "Dividendbelasting") need checking against a real export [unverified] |
| **Yahoo chart** `events=div` (yfinance also adds `splits,capitalGains`) | yes, per-share amount in listing currency | yes (`date`) | no | no | Keyless. `VWRL.AS` returned dividends {0.426409, 0.42819} **[live probe]**. Endpoint source [history.py](https://github.com/ranaroussi/yfinance/blob/main/yfinance/scrapers/history.py) |
| Yahoo `quoteSummary?modules=calendarEvents` | n/a | next ex-date | next pay date | next event only | **Needs a crumb**: returned `"Invalid Crumb"` without one **[live probe]**. yfinance obtains it from `/v1/test/getcrumb` after cookie consent [data.py](https://github.com/ranaroussi/yfinance/blob/main/yfinance/data.py), [quote.py](https://github.com/ranaroussi/yfinance/blob/main/yfinance/scrapers/quote.py). Most fragile path |
| **EODHD** `/api/div/{SYM}` | yes | `date` = ex-date | `paymentDate` (mostly present for UK/EU; record date almost always null) | No: it describes itself as "history, not schedule". Upcoming events come from the Calendar API [docs](https://eodhd.com/financial-apis/api-splits-dividends) | Free plan includes dividends but not the calendar [pricing](https://eodhd.com/pricing). Returns both `value` (adjusted) and `unadjustedValue`, plus a `currency` field (LSE pays in GBP while quoting in GBX) [docs](https://eodhd.com/financial-apis/api-splits-dividends) |
| Alpha Vantage `DIVIDENDS` | yes | yes | yes [unverified field list] | "historical and future (declared) dividend distributions" [docs](https://www.alphavantage.co/documentation/) | Free key, 25/day. EU symbol coverage [unverified] |
| FMP dividend calendar | | | | | Premium tier and up only [pricing](https://site.financialmodelingprep.com/pricing-plans) |
| Twelve Data | | | | | Dividends are "No" on Basic [pricing](https://twelvedata.com/pricing) |

**Forecast:** no free, keyless source gives a reliable forward schedule for EU ISINs. The plan is to compute the forecast locally:
1. Infer the payment frequency from ex-date spacing.
2. Project the last amount (or the trailing-twelve-month (TTM) average) forward.
3. Replace projections with declared values whenever a provider supplies them (Yahoo calendarEvents best-effort, Alpha Vantage or EODHD with the user's key).

## 5. Dividend withholding tax (NL resident, portfolio holding)

**No machine-readable official source was found.** PwC Tax Summaries publishes HTML tables only, and the Dutch Belastingdienst (tax authority) publishes guidance as PDFs and HTML. **Ship a bundled static table** (versioned JSON with a `source_url` and `as_of` per row) and let the user override rates.

| Source country | Domestic rate (non-resident individual) | NL-treaty portfolio rate | Source |
|---|---|---|---|
| NL | 15% | n/a (domestic) | [PwC NL](https://taxsummaries.pwc.com/netherlands/corporate/withholding-taxes) |
| US | 30% | 15% (W-8BEN given to the withholding agent) | [PwC US](https://taxsummaries.pwc.com/united-states/corporate/withholding-taxes), [IRS W-8BEN](https://www.irs.gov/forms-pubs/about-form-w-8-ben) |
| DE | 25% + 5.5% solidarity surcharge (≈26.375%) | 15% (row "5/10/15"; 15% is the portfolio rate per the conditions in note 4, inferred) | [PwC DE](https://taxsummaries.pwc.com/germany/corporate/withholding-taxes) |
| FR | 12.8% for individuals | 15% (row "5/15"). Domestic 12.8% is below the treaty cap, so 12.8% applies [inferred] | [PwC FR](https://taxsummaries.pwc.com/france/corporate/withholding-taxes) |
| CH | 35% | 15% (refund route) | [PwC CH](https://taxsummaries.pwc.com/switzerland/corporate/withholding-taxes) |
| BE | 30% | 15% (row "5/15") | [PwC BE](https://taxsummaries.pwc.com/belgium/corporate/withholding-taxes) |
| UK | 0% (REIT PIDs 20%) | 0% | [PwC UK](https://taxsummaries.pwc.com/united-kingdom/corporate/withholding-taxes) |
| IE | 25%; EU-resident individuals exempt with a declaration. Irish UCITS ETFs: "collective investment funds" exemption, details [unverified] | 0% with declaration | [PwC IE](https://taxsummaries.pwc.com/ireland/corporate/withholding-taxes) |

Rows to add before shipping: ES, IT, DK, SE, NO, FI, CA, AU, JP, all from the matching PwC country pages.

Dutch-side treatment: in the income tax return, only Dutch dividend tax is fully creditable. Foreign WHT is relieved up to 15% against box 3, and anything above that must be reclaimed in the source country ([Belastingdienst 2025 "te verrekenen belasting"](https://www.belastingdienst.nl/wps/wcm/connect/fisin/fisin2025/te_verrekenen_belasting), [Belastingdienst aftrek voorkoming dubbele belasting PDF](https://download.belastingdienst.nl/belastingdienst/docs/aftrek_voorkoming_dubbele_belasting_ib2621t31fd.pdf)). The details are [unverified]: the summary came from a search snippet, so read both documents in full before encoding the rules. UX implication: show "excess WHT reclaimable" as `max(0, withheld − treaty rate)`.

## 6. Security metadata (allocation)

| Field | Keyless source | BYO-key source |
|---|---|---|
| Asset type (stock vs ETF) | OpenFIGI `securityType` (`Common Stock`, `ETP`) and `marketSector` [docs](https://www.openfigi.com/api/documentation) **[live probe]**. Yahoo chart `meta.instrumentType` (`ETF`) **[live probe]** | EODHD search `Type` [docs](https://eodhd.com/financial-apis/search-api-for-stocks-etfs-mutual-funds-and-indices) |
| Sector / industry (stocks) | Yahoo search result has `sector` and `industry` (ASML: Technology / Semiconductor Equipment) **[live probe]** | Alpha Vantage `OVERVIEW` (Sector, Country) [docs](https://www.alphavantage.co/documentation/) |
| Country | ISIN prefix = issuer's country of registration. For ETFs this is the fund domicile (IE, LU), not the exposure. EODHD search `Country` [docs](https://eodhd.com/financial-apis/search-api-for-stocks-etfs-mutual-funds-and-indices) | |
| ETF look-through (sector / country weights, holdings) | Yahoo `quoteSummary` `topHoldings` / `fundProfile` (needs a crumb) [funds.py](https://github.com/ranaroussi/yfinance/blob/main/yfinance/scrapers/funds.py) | Alpha Vantage `ETF_PROFILE` (holdings and sector allocation) [docs](https://www.alphavantage.co/documentation/). FMP holdings are Ultimate-only [pricing](https://site.financialmodelingprep.com/pricing-plans) |

Allow manual overrides for all metadata. Users of portfolio trackers commonly classify their own ETFs.

## 7. Recommended default stack

> **Superseded for prices:** Spectra uses keyless sources only. The optional EODHD price provider recommended below was built and then removed; see ADR 0006 for why. The table is kept as research.

| Need | Default (keyless) | Optional user key | Fallback |
|---|---|---|---|
| ISIN → listing | OpenFIGI (keyless; a free OpenFIGI key raises limits 10×) | EODHD search | Yahoo search; manual entry |
| Prices | Yahoo chart (best-effort, personal use on the user's machine) | EODHD (recommended upgrade) | Alpha Vantage; manual price entry |
| FX | ECB eurofxref files | none needed | Frankfurter |
| Dividend history | DEGIRO import (truth for cash) + Yahoo chart events (per-share history) | EODHD `/div` (pay dates, currency) | |
| Dividend forecast | Local projection from history | Alpha Vantage `DIVIDENDS` (declared) | Yahoo calendarEvents (crumb, best-effort) |
| WHT | Bundled static JSON table | n/a | user override |
| Metadata | OpenFIGI type + Yahoo search sector | Alpha Vantage `OVERVIEW` / `ETF_PROFILE` | manual |

Rules:
- Never ship a shared API key, because EODHD and Twelve Data prohibit sharing credentials.
- Keys live in the OS keychain, e.g. via the Tauri stronghold plugin or the `keyring` crate.
- All provider traffic is a direct call from the user's machine, with no spectra-run proxy. That keeps it personal use and avoids redistribution.

## 8. Rust trait seam (sketch)

```rust
pub struct Isin(String);              // validated ISO 6166
pub struct Mic(String);               // ISO 10383, e.g. "XAMS"
pub struct Listing { pub isin: Isin, pub mic: Option<Mic>, pub figi_exch: Option<String>,
                     pub ticker: String, pub currency: Currency, pub name: Option<String> }
pub struct ProviderSymbol { pub provider: ProviderId, pub symbol: String } // e.g. yahoo "ASML.AS"
pub struct Bar { pub date: NaiveDate, pub close: Decimal, pub adj_close: Option<Decimal> }
pub struct Quote { pub price: Decimal, pub currency: Currency, pub as_of: DateTime<Utc>, pub delayed: bool }
pub struct DividendEvent { pub ex_date: NaiveDate, pub pay_date: Option<NaiveDate>,
                           pub amount: Decimal, pub currency: Currency, pub status: DivStatus /* Paid|Declared|Projected */ }
pub struct SecurityMeta { pub asset_type: AssetType, pub sector: Option<String>,
                          pub country: Option<CountryCode>, pub domicile: Option<CountryCode> }

pub struct Fetched<T> { pub data: T, pub source: ProviderId, pub fetched_at: DateTime<Utc> }

#[async_trait]
pub trait SymbolResolver: Send + Sync {
    async fn listings(&self, isin: &Isin) -> Result<Fetched<Vec<Listing>>, ProviderError>;
}
#[async_trait]
pub trait PriceProvider: Send + Sync {
    fn symbol_for(&self, l: &Listing) -> Option<ProviderSymbol>;   // exchCode->suffix map lives here
    async fn latest(&self, s: &ProviderSymbol) -> Result<Fetched<Quote>, ProviderError>;
    async fn history(&self, s: &ProviderSymbol, from: NaiveDate, to: NaiveDate)
        -> Result<Fetched<Vec<Bar>>, ProviderError>;
}
#[async_trait]
pub trait FxProvider: Send + Sync {
    async fn rates(&self, base: Currency, from: NaiveDate, to: NaiveDate)
        -> Result<Fetched<Vec<(NaiveDate, Currency, Decimal)>>, ProviderError>;
}
#[async_trait]
pub trait DividendProvider: Send + Sync {
    async fn dividends(&self, s: &ProviderSymbol, from: NaiveDate, to: Option<NaiveDate>)
        -> Result<Fetched<Vec<DividendEvent>>, ProviderError>;   // to=None => include declared
}
#[async_trait]
pub trait MetadataProvider: Send + Sync {
    async fn metadata(&self, l: &Listing) -> Result<Fetched<SecurityMeta>, ProviderError>;
}
pub trait WithholdingTable { fn rate(&self, source: CountryCode, residence: CountryCode, at: NaiveDate) -> Option<Decimal>; }

pub enum ProviderError { RateLimited { retry_after: Option<Duration> }, NotFound, Auth, Unavailable, Parse(String) }
```

Design notes:
- A `ProviderChain<T>` wraps an ordered `Vec<Arc<dyn T>>`. It falls through on `NotFound`, `Unavailable` or `RateLimited`, and stops on `Auth`.
- Each adapter owns a token-bucket limiter sized to the documented limits. For OpenFIGI that is 25 req/min without a key (`/v3/mapping`).
- The domain layer never sees provider symbols. It deals only with `Isin` and `Listing`.
- Adapters are thin: map, call, parse. Test them with recorded fixtures. The unofficial Yahoo endpoints get a contract test that may fail without blocking CI.
- `Projected` dividends come from a pure local `DividendForecaster`, not from a provider.

## 9. Caching and offline (local-first)

| Data | Store | Refresh | Offline behaviour |
|---|---|---|---|
| ISIN → Listing (+ user override) | SQLite `listing`, permanent | On first sight of an ISIN; re-resolve on user request | Fully offline after the first resolve |
| EOD bars | SQLite `price_bar(listing_id, date)` append-only | Fetch only `max(date)+1 .. today`, at most once per trading day per listing | Charts from cache, with a "last updated" stamp |
| Latest quote | `price_latest` with `fetched_at` | TTL about 15 min during market hours, otherwise once | Show the stale value with its age |
| FX | `fx_rate(date, ccy)` seeded from `eurofxref-hist.zip` | Daily after 16:00 CET (ECB publish time) | Use the last known rate; forward-fill weekends and holidays |
| Dividends | `dividend_event` with `source` and `status` | Weekly per holding; declared events daily near the ex-date | Projections are computed locally |
| Metadata | `security_meta` + `user_override` | Monthly | Fully offline |
| WHT table | Bundled JSON in the app binary | With app releases | Fully offline |

Further rules:
- Store `source` and `fetched_at` on every row so the UI can show provenance.
- Keep provider data and user-entered data in separate columns, so a refresh never clobbers an override.
- Refresh runs in the background: a Tokio task with jittered scheduling and exponential backoff on 429.
- An "Offline mode" toggle disables all network calls.
- Yahoo's API ToS has a 24 h removal clause for "non-storable" data [ToS](https://legal.yahoo.com/us/en/yahoo/terms/product-atos/apiforydn/index.html). Whether chart data counts as non-storable is [unverified]. This is a further reason to keep Yahoo optional and replaceable.

## 10. Open questions for the product owner

1. Yahoo as the keyless default: are we comfortable with its grey-area ToS and breakage risk? The alternative is to require a free EODHD or Alpha Vantage key at onboarding, at the cost of a worse first run.
2. Is 1 year of history on the EODHD free plan acceptable, or do we treat EODHD as a "paid tier, €19.99/mo, user's choice" option?
3. Should we apply for Alpha Vantage's "verified open-source" unlimited tier? We need to check whether it covers end users or only the project's own key.
4. Listing choice: auto-pick by currency + home exchange and let the user confirm, or always ask?
5. Do we import the DEGIRO Transactions CSV too? It would give the execution venue and make ISIN → listing exact [unverified].
6. Forecast UX: show projected (unconfirmed) dividends visually distinct from declared ones?
7. WHT scope: NL residents only at first, or a residence-country parameter from day one (the table key is `(source, residence)`)?
8. ETF look-through (country/sector exposure) in v1, or allocation by fund only?
9. Should spectra ever run a shared proxy or cache server? Recommended: no, because of redistribution clauses in every keyed provider's terms.
