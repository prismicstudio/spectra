/**
 * PROTOTYPE (throwaway): fake core responses so the Dashboard renders in a
 * plain browser (`bun dev`) for screenshots. Inside Tauri it does nothing:
 * the real core answers. Figures are invented.
 */
import { mockIPC } from "@tauri-apps/api/mocks"

const eur = (amount: number) => ({ amount: amount.toFixed(2), currency: "EUR" })

const HOLDINGS = [
  [
    "IE00B3RBWM25",
    "Vanguard FTSE All-World UCITS ETF",
    "VWRL",
    17420.5,
    2310.2,
  ],
  ["US67066G1040", "NVIDIA Corporation", "NVDA", 9884.1, 4120.75],
  ["IE00B4L5Y983", "iShares Core MSCI World UCITS ETF", "IWDA", 7310.0, 960.4],
  ["NL0010273215", "ASML Holding", "ASML", 4290.6, -312.9],
  ["US7561091049", "Realty Income Corporation", "O", 2614.3, -88.15],
  ["GB00B10RZP78", "Unilever", "ULVR", 1988.0, 145.6],
  ["NL0011794037", "Ahold Delhaize", "AD", 1120.45, 64.3],
] as const

const total = HOLDINGS.reduce((sum, h) => sum + h[3], 0)

function holdings() {
  return HOLDINGS.map(([isin, name, ticker, value, pl], i) => ({
    accountId: 1,
    instrument: { isin, name },
    quantity: String(Math.round(value / (40 + i * 23))),
    closed: false,
    trading: null,
    base: {
      averageCost: eur((value - pl) / Math.round(value / (40 + i * 23))),
      costValue: eur(value - pl),
      realizedPl: eur(0),
    },
    quantityWarning: false,
    previousIsins: [],
    valuation: {
      exchange: "XAMS",
      ticker,
      price: {
        close: eur(40 + i * 23),
        date: "2026-11-26",
        source: "yahoo",
        fetchedAt: "2026-11-27T08:00:00Z",
        stale: false,
      },
      marketValue: eur(value),
      unrealizedPl: eur(pl),
      unrealizedPlPct: ((pl / (value - pl)) * 100).toFixed(2),
      weight: ((value / total) * 100).toFixed(2),
      base: {
        marketValue: eur(value),
        unrealizedPl: eur(pl),
        unrealizedPlPct: ((pl / (value - pl)) * 100).toFixed(2),
      },
    },
  }))
}

function valueHistory() {
  const points = []
  const start = new Date(2023, 2, 6)
  const end = new Date(2026, 10, 27)
  let invested = 5000
  let value = 5000
  let seed = 7
  const rand = () => {
    seed = (seed * 16807) % 2147483647
    return seed / 2147483647
  }
  for (let d = new Date(start); d <= end; d.setDate(d.getDate() + 1)) {
    if (d.getDate() === 1) {
      invested += 900
      value += 900
    }
    value *= 1 + (rand() - 0.47) * 0.018
    const pad = (n: number) => String(n).padStart(2, "0")
    points.push({
      date: `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`,
      value: eur(value),
      netInvested: eur(invested),
    })
  }
  // Land on the summary's value.
  const scale = (total + 1240.6) / value
  const last = points.length - 1
  points.forEach((p, i) => {
    const k = 1 + ((scale - 1) * i) / last
    p.value = eur(Number(p.value.amount) * k)
  })
  return { baseCurrency: "EUR", points }
}

const ALLOCATIONS: Record<string, [string | null, string, number][]> = {
  currency: [
    ["EUR", "EUR", 0.38],
    ["USD", "USD", 0.47],
    ["GBP", "GBP", 0.15],
  ],
  assetType: [
    ["etf", "ETF", 0.55],
    ["stock", "Stock", 0.45],
  ],
  domicile: [
    ["IE", "IE", 0.55],
    ["US", "US", 0.28],
    ["NL", "NL", 0.12],
    ["GB", "GB", 0.05],
  ],
  sector: [
    ["Diversified", "Diversified", 0.55],
    ["Technology", "Technology", 0.32],
    ["Real Estate", "Real Estate", 0.06],
    ["Consumer Staples", "Consumer Staples", 0.07],
  ],
}

function allocation(dimension: string) {
  const slices =
    dimension === "holding"
      ? HOLDINGS.map(([isin, name, , value]) => ({
          key: isin,
          label: name,
          value: eur(value),
          percent: ((value / total) * 100).toFixed(2),
        }))
      : (ALLOCATIONS[dimension] ?? []).map(([key, label, share]) => ({
          key,
          label,
          value: eur(total * share),
          percent: (share * 100).toFixed(2),
        }))
  return {
    dimension,
    baseCurrency: "EUR",
    total: eur(total),
    slices,
    unvalued: [],
  }
}

const summary = {
  baseCurrency: "EUR",
  value: eur(total + 1240.6),
  holdingsValue: eur(total),
  unpriced: [],
  uncosted: [],
  cash: [
    { balance: eur(1144.81), base: eur(1144.81) },
    { balance: { amount: "104.12", currency: "USD" }, base: eur(95.79) },
  ],
  cashValue: eur(1240.6),
  netInvested: eur(38900),
  netDividendsThisYear: eur(612.44),
  totalReturn: {
    unrealizedPl: eur(7200.2),
    realizedPl: eur(1388.15),
    netDividends: eur(1702.9),
    interest: eur(41.07),
    fees: eur(96.5),
    total: eur(10235.82),
    totalPct: "26.31",
  },
}

export function installMockIpc() {
  if (!import.meta.env.DEV || "__TAURI_INTERNALS__" in window) return
  mockIPC((cmd, payload) => {
    const args = payload as { query?: { dimension?: string } } | undefined
    switch (cmd) {
      case "list_imports":
        return [
          {
            id: 1,
            accountId: 1,
            broker: "DEGIRO",
            exportKind: "account",
            fileName: "Account.csv",
            importedAt: "2026-11-24T10:00:00Z",
            newRows: 370,
          },
        ]
      case "refresh_market_data":
        return {
          skipped: true,
          offline: false,
          resolved: [],
          unresolved: [],
          pricesAdded: 0,
          ratesAdded: 0,
          failures: [],
          disabledSources: [],
        }
      case "portfolio_summary":
        return summary
      case "value_history":
        return valueHistory()
      case "allocation":
        return allocation(args?.query?.dimension ?? "holding")
      case "list_holdings":
        return holdings()
      default:
        if (cmd.startsWith("plugin:")) return null
        throw { kind: "internal", message: `Not mocked: ${cmd}` }
    }
  })
}
