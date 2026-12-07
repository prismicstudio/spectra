import { useEffect, useId, useState } from "react"
import {
  Area,
  AreaChart,
  CartesianGrid,
  ReferenceDot,
  ReferenceLine,
  XAxis,
  YAxis,
} from "recharts"

import {
  fetchPriceHistory,
  priceHistory,
  type HoldingDetail,
  type PriceHistory,
} from "@/api/holding-detail"
import { z } from "zod"

import {
  formatMoney,
  formatPercent,
  MoneySchema,
  signTone,
  type Money,
} from "@/api/money"
import {
  transactionTypeColors,
  transactionTypeLabels,
} from "@/api/transactions"
import type { PeriodRange } from "@/api/portfolio"
import { SignedAmount } from "@/components/dashboard/figures"
import { TooltipRow } from "@/components/dashboard/value-chart"
import { Notice } from "@/components/status-message"
import {
  ChartContainer,
  ChartTooltip,
  ChartTooltipContent,
  type ChartConfig,
} from "@/components/ui/chart"
import { SegmentedControl } from "@/components/ui/segmented-control"
import { Skeleton } from "@/components/ui/skeleton"
import { useMarketData } from "@/hooks/use-market-data"
import {
  currencyFormat,
  longDate,
  parseIso,
  shortDate,
} from "@/lib/chart-format"
import {
  DEFAULT_RANGE,
  describePeriod,
  periodOf,
  rangeItems,
  seriesStart,
} from "@/lib/period"
import { EstimatedChip } from "@/components/estimated-chip"

const chartConfig = {
  close: { label: "Close", color: "var(--chart-1)" },
} satisfies ChartConfig

interface Row {
  date: string
  close: number
  /** Buys and Sells shown on this day's close. */
  trades?: TradeNote[]
}

interface TradeNote {
  side: "buy" | "sell"
  /** The Trade's own date; differs from the row's on a non-trading day. */
  date: string
  quantity: string
  price: Money
}

interface Marker {
  date: string
  close: number
  side: "buy" | "sell"
}

const Y_AXIS_WIDTH = 80

/** How far from a marker, in pixels, hovering still shows its Trades. */
const HOVER_REACH_PX = 8

const TradeDetailsSchema = z.object({
  kind: z.literal("trade"),
  quantity: z.string(),
  price: MoneySchema,
})

type FetchState =
  | { status: "fetching" }
  | { status: "done" }
  | { status: "offline" }
  | { status: "failed"; message: string }

/**
 * The Holding's price chart: the chosen Listing's closes, split-adjusted, in
 * its trading currency, with a marker per Buy and Sell and the Average Cost
 * while open. Its range selector also sets the Holding's Period Return. The
 * history from before the Instrument was held is fetched the first time the
 * page opens.
 */
export function PriceChart({ detail }: { detail: HoldingDetail }) {
  const isin = detail.holding.instrument.isin
  const [range, setRange] = useState<PeriodRange>(DEFAULT_RANGE)
  const [history, setHistory] = useState<PriceHistory>()
  const [fetchState, setFetchState] = useState<FetchState>({
    status: "fetching",
  })
  const { version } = useMarketData()

  // Stored closes now, and again after every refresh and history fetch.
  const [loads, setLoads] = useState(0)
  useEffect(() => {
    let cancelled = false
    priceHistory(isin).then(
      (loaded) => !cancelled && setHistory(loaded),
      () => {}
    )
    return () => {
      cancelled = true
    }
  }, [isin, version, loads])

  useEffect(() => {
    // Starts as "fetching"; the component is keyed by ISIN.
    let cancelled = false
    fetchPriceHistory(isin).then(
      (report) => {
        if (cancelled) return
        if (report.offline) setFetchState({ status: "offline" })
        else if (report.failure)
          setFetchState({ status: "failed", message: report.failure })
        else setFetchState({ status: "done" })
        if (report.added > 0) setLoads((n) => n + 1)
      },
      (error: Error) =>
        !cancelled &&
        setFetchState({ status: "failed", message: error.message })
    )
    return () => {
      cancelled = true
    }
  }, [isin])

  const period = periodOf(detail.returns, range)
  const start = seriesStart(detail.returns)
  // All shows the whole price history; the return is since the first buy.
  const from = range === "All" ? undefined : period?.from
  const rows: Row[] = (history?.closes ?? [])
    .filter((c) => !from || c.date >= from)
    .map((c) => ({ date: c.date, close: Number(c.close) }))
  const markers = placeTrades(detail, rows)
  const averageCost = detail.holding.closed
    ? undefined
    : detail.holding.trading?.averageCost
  const showAverage =
    averageCost !== undefined && averageCost.currency === history?.currency
  const currency = history?.currency ?? "EUR"
  const axis = currencyFormat(currency, 2)
  const fillId = `price-fill-${useId().replace(/:/g, "")}`
  const items = rangeItems(detail.returns, false)
  // The plot's width, so hovering near a marker shows its Trades too: over
  // years of closes one pixel covers several days.
  const [width, setWidth] = useState(0)
  const measure = (node: HTMLDivElement | null) => {
    if (!node) return
    const observer = new ResizeObserver(([entry]) =>
      setWidth(entry.contentRect.width)
    )
    observer.observe(node)
    return () => observer.disconnect()
  }
  const reach = Math.ceil(
    (rows.length / Math.max(width - Y_AXIS_WIDTH, 1)) * HOVER_REACH_PX
  )

  return (
    <section className="flex flex-col border-t px-sheet py-6">
      <div className="mb-4 flex flex-wrap items-start justify-between gap-x-4 gap-y-2">
        <div>
          <h2 className="text-sm font-medium">Price</h2>
          <p className="mt-0.5 flex flex-wrap items-center gap-x-3 text-[13px] text-muted-foreground">
            <span>
              Daily close
              {history?.ticker
                ? ` of ${history.ticker} (${history.exchange})`
                : ""}
              {history?.currency ? `, in ${history.currency}` : ""}
            </span>
            {markers.length > 0 ? (
              <>
                <Legend className="bg-tx-buy" label="Buy" />
                <Legend className="bg-tx-sell" label="Sell" />
              </>
            ) : null}
            {showAverage ? (
              <span className="flex items-center gap-1.5">
                <span
                  className="w-3 border-t-[1.5px] border-dashed border-muted-foreground"
                  aria-hidden
                />
                Average Cost
              </span>
            ) : null}
          </p>
        </div>
        <SegmentedControl
          items={items}
          value={range}
          onValueChange={setRange}
          aria-label="Range"
        />
      </div>

      {period ? (
        <p className="mb-3 flex flex-wrap items-baseline gap-x-2 text-[13px]">
          <span className="text-muted-foreground">Return</span>
          <span className="text-[15px] font-medium">
            <SignedAmount money={period.gain} />
            {period.twrPct !== null && (
              <span
                className={signTone(period.twrPct)}
                title="Time-Weighted Return: leaves out when you bought or sold"
              >
                {" "}
                ({formatPercent(period.twrPct, { signed: true })})
              </span>
            )}
          </span>
          {start ? (
            <span className="text-muted-foreground">
              {describePeriod(period, { start, since: "first buy" })}
            </span>
          ) : null}
          {period.estimated && <EstimatedChip />}
        </p>
      ) : null}

      {history === undefined ? (
        <Skeleton className="h-64 w-full" aria-busy />
      ) : rows.length === 0 ? (
        <div className="flex h-64 items-center justify-center rounded-md border border-dashed text-[13px] text-muted-foreground">
          {fetchState.status === "fetching"
            ? "Fetching the price history…"
            : "No prices in this range."}
        </div>
      ) : (
        <ChartContainer
          ref={measure}
          config={chartConfig}
          className="aspect-auto h-64 w-full"
        >
          <AreaChart data={rows} margin={{ left: 0, right: 0, top: 8 }}>
            <defs>
              <linearGradient id={fillId} x1="0" y1="0" x2="0" y2="1">
                <stop
                  offset="0%"
                  stopColor="var(--color-close)"
                  stopOpacity={0.16}
                />
                <stop
                  offset="100%"
                  stopColor="var(--color-close)"
                  stopOpacity={0}
                />
              </linearGradient>
            </defs>
            <CartesianGrid vertical={false} strokeDasharray="2 4" />
            <XAxis
              dataKey="date"
              tickLine={false}
              axisLine={false}
              minTickGap={48}
              tickFormatter={(d: string) => shortDate.format(parseIso(d))}
            />
            <YAxis
              tickLine={false}
              axisLine={false}
              width={Y_AXIS_WIDTH}
              domain={["auto", "auto"]}
              tickFormatter={(v: number) => axis.format(v)}
            />
            <ChartTooltip
              content={
                <ChartTooltipContent
                  indicator="line"
                  labelFormatter={(label) =>
                    longDate.format(parseIso(String(label)))
                  }
                  formatter={(value, _name, item) => {
                    const row = item.payload as Row
                    return (
                      <div className="flex w-full flex-col gap-1">
                        <TooltipRow
                          label="Close"
                          color={item.color}
                          value={axis.format(Number(value))}
                        />
                        {tradesNear(rows, row.date, reach).map((trade, i) => (
                          <TooltipRow
                            key={i}
                            label={tradeLabel(trade, row.date)}
                            color={transactionTypeColors[trade.side]}
                            value={formatMoney(trade.price)}
                          />
                        ))}
                      </div>
                    )
                  }}
                />
              }
            />
            <Area
              dataKey="close"
              type="monotone"
              stroke="var(--color-close)"
              strokeWidth={1.5}
              fill={`url(#${fillId})`}
              isAnimationActive={false}
            />
            {showAverage ? (
              <ReferenceLine
                y={Number(averageCost.amount)}
                stroke="var(--muted-foreground)"
                strokeDasharray="4 4"
                strokeWidth={1}
                ifOverflow="extendDomain"
              />
            ) : null}
            {markers.map((m) => (
              <ReferenceDot
                key={`${m.side}-${m.date}`}
                x={m.date}
                y={m.close}
                r={4}
                fill={transactionTypeColors[m.side]}
                stroke="var(--background)"
                strokeWidth={1.5}
              />
            ))}
          </AreaChart>
        </ChartContainer>
      )}

      {fetchState.status === "offline" && history && !history.complete ? (
        <Notice className="mt-3">
          Offline Mode: showing stored prices only; the history from before you
          bought it is not fetched.
        </Notice>
      ) : fetchState.status === "failed" ? (
        <Notice className="mt-3">
          Could not fetch the price history ({fetchState.message}); showing
          stored prices.
        </Notice>
      ) : null}
    </section>
  )
}

function Legend({ className, label }: { className: string; label: string }) {
  return (
    <span className="flex items-center gap-1.5">
      <span className={`size-2 rounded-full ${className}`} aria-hidden />
      {label}
    </span>
  )
}

/**
 * A marker per day with a Buy or Sell, on the close shown for that day (the
 * last close on or before it), within the rows shown. Each Trade is also
 * noted on its row, for the tooltip.
 */
function placeTrades(detail: HoldingDetail, rows: Row[]): Marker[] {
  if (rows.length === 0) return []
  const markers = new Map<string, Marker>()
  // Oldest first, so a day's Trades read in order.
  for (const t of [...detail.transactions].reverse()) {
    if (t.transactionType !== "buy" && t.transactionType !== "sell") continue
    if (t.date < rows[0].date) continue
    const row = rows[lastOnOrBefore(rows, t.date)]
    if (!row) continue
    markers.set(`${t.transactionType}-${row.date}`, {
      date: row.date,
      close: row.close,
      side: t.transactionType,
    })
    const details = TradeDetailsSchema.safeParse(t.details)
    if (details.success) {
      row.trades = [
        ...(row.trades ?? []),
        {
          side: t.transactionType,
          date: t.date,
          quantity: details.data.quantity,
          price: details.data.price,
        },
      ]
    }
  }
  return [...markers.values()]
}

/** The Trades noted within `reach` rows of the row dated `date`. */
function tradesNear(rows: readonly Row[], date: string, reach: number) {
  const at = lastOnOrBefore(rows, date)
  return rows
    .slice(Math.max(at - reach, 0), at + reach + 1)
    .flatMap((row) => row.trades ?? [])
}

const quantityFormat = new Intl.NumberFormat(undefined, {
  maximumFractionDigits: 20,
})

/** "Buy 10 @", or "Sell 5 on 14 Mar @" when traded on a non-trading day. */
function tradeLabel(trade: TradeNote, rowDate: string) {
  const quantity = quantityFormat.format(
    trade.quantity as Intl.StringNumericLiteral
  )
  const on =
    trade.date === rowDate
      ? ""
      : ` on ${shortDate.format(parseIso(trade.date))}`
  return `${transactionTypeLabels[trade.side]} ${quantity}${on} @`
}

/** Index of the last row dated on or before `date` (rows oldest first). */
function lastOnOrBefore(rows: readonly Row[], date: string) {
  let low = 0
  let high = rows.length - 1
  let found = -1
  while (low <= high) {
    const mid = (low + high) >> 1
    if (rows[mid].date <= date) {
      found = mid
      low = mid + 1
    } else {
      high = mid - 1
    }
  }
  return found
}
