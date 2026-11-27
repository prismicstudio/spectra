import { useEffect, useMemo, useState } from "react"
import { HandCoinsIcon } from "lucide-react"
import { Bar, BarChart, CartesianGrid, XAxis, YAxis } from "recharts"

import {
  dividendSummary,
  type BaseDividendAmounts,
  type DividendAmounts,
  type DividendPeriod,
  type DividendSummary,
} from "@/api/dividends"
import { formatMoney, formatPercent, type Money } from "@/api/money"
import { LoadError } from "@/components/dashboard/figures"
import { EmptyState } from "@/components/empty-state"
import { RequiresImports } from "@/components/requires-imports"
import {
  ChartContainer,
  ChartTooltip,
  ChartTooltipContent,
  type ChartConfig,
} from "@/components/ui/chart"
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table"
import { SegmentedControl } from "@/components/ui/segmented-control"
import { Skeleton } from "@/components/ui/skeleton"
import { useMarketData } from "@/hooks/use-market-data"

export function DividendsScreen() {
  return (
    <RequiresImports>
      <Dividends />
    </RequiresImports>
  )
}

function Dividends() {
  const [summary, setSummary] = useState<DividendSummary>()
  const [loadError, setLoadError] = useState<Error>()
  const market = useMarketData()

  useEffect(() => {
    let cancelled = false
    dividendSummary().then(
      (loaded) => !cancelled && setSummary(loaded),
      (error: Error) => !cancelled && setLoadError(error)
    )
    return () => {
      cancelled = true
    }
  }, [market.version])

  if (loadError) {
    return (
      <LoadError what="Dividends" error={loadError} className="px-8 py-6" />
    )
  }
  if (summary === undefined) return <DividendsSkeleton />
  if (summary.allTime.length === 0) {
    return (
      <EmptyState
        icon={HandCoinsIcon}
        title="No Dividends yet"
        description="Dividends show up here once an Import contains a Dividend payment."
      />
    )
  }

  return (
    <div className="flex flex-col">
      <section
        aria-label="Totals"
        className="grid divide-y border-b md:grid-cols-3 md:divide-x md:divide-y-0"
      >
        <Totals
          title="This year"
          amounts={summary.thisYear}
          base={summary.thisYearBase}
          baseCurrency={summary.baseCurrency}
        />
        <Totals
          title="Last year"
          amounts={summary.lastYear}
          base={summary.lastYearBase}
          baseCurrency={summary.baseCurrency}
        />
        <Totals
          title="All time"
          amounts={summary.allTime}
          base={summary.allTimeBase}
          baseCurrency={summary.baseCurrency}
        />
      </section>
      <DividendChart summary={summary} />
      <InstrumentTable summary={summary} />
    </div>
  )
}

/** Placeholder shapes of the totals, chart and table while loading. */
function DividendsSkeleton() {
  return (
    <div aria-busy className="flex flex-col">
      <div className="grid gap-6 border-b px-8 py-6 md:grid-cols-3">
        {[0, 1, 2].map((i) => (
          <div key={i} className="flex flex-col gap-2">
            <Skeleton className="h-4 w-28" />
            <Skeleton className="h-8 w-36" />
          </div>
        ))}
      </div>
      <div className="border-b px-8 py-6">
        <Skeleton className="h-72 w-full" />
      </div>
    </div>
  )
}

/**
 * Net Dividends in the Base Currency (each at the ECB rate of its date),
 * with the amounts per original currency below.
 */
function Totals({
  title,
  amounts,
  base,
  baseCurrency,
}: {
  title: string
  amounts: DividendAmounts[]
  base: BaseDividendAmounts | null
  baseCurrency: string
}) {
  return (
    <div className="flex min-w-0 flex-col px-8 py-6">
      <h2 className="text-[13px] text-muted-foreground">
        {title} · net in {baseCurrency}
      </h2>
      {amounts.length === 0 ? (
        <p className="mt-1 text-[28px] leading-tight font-semibold tracking-tight text-muted-foreground">
          None
        </p>
      ) : base ? (
        <p className="mt-1 text-[28px] leading-tight font-semibold tracking-tight">
          {formatMoney(base.net)}
        </p>
      ) : (
        <p
          className="mt-1 text-[28px] leading-tight font-semibold tracking-tight text-muted-foreground"
          title="An exchange rate is missing; refresh market data (or leave Offline Mode)."
        >
          —
        </p>
      )}
      {base && amounts.length > 0 ? (
        <p className="mt-1 text-xs text-muted-foreground">
          Gross {formatMoney(base.gross)} · Withholding Tax{" "}
          {formatMoney(base.withholdingTax)}
        </p>
      ) : null}
      {amounts.length > 0 ? (
        <ul className="mt-3 flex flex-col gap-1 border-t border-dashed pt-3 text-xs text-muted-foreground">
          {amounts.map((a) => (
            <li key={a.net.currency}>
              Paid in {a.net.currency}: net {formatMoney(a.net)} · gross{" "}
              {formatMoney(a.gross)} · Withholding Tax{" "}
              {formatMoney(a.withholdingTax)}
              <Settled settled={a.settled} />
            </li>
          ))}
        </ul>
      ) : null}
    </div>
  )
}

function Settled({ settled }: { settled: Money[] }) {
  if (settled.length === 0) return null
  return <> · settled {settled.map(formatMoney).join(" + ")}</>
}

const chartConfig = {
  net: { label: "Net Dividend", color: "var(--positive)" },
  withholdingTax: { label: "Withholding Tax", color: "var(--spectrum-7)" },
} satisfies ChartConfig

type Granularity = "month" | "year"

const GRANULARITIES = [
  { value: "month", label: "Month" },
  { value: "year", label: "Year" },
] as const satisfies readonly { value: Granularity; label: string }[]

/** Edge-to-edge on the sheet, first and last columns aligned with the sections. */
const SHEET_TABLE = "[&_tr>*:first-child]:pl-8 [&_tr>*:last-child]:pr-8"

function DividendChart({ summary }: { summary: DividendSummary }) {
  const currencies = summary.allTime.map((a) => a.net.currency)
  const [currency, setCurrency] = useState(currencies[0])
  const [granularity, setGranularity] = useState<Granularity>("month")

  const data = useMemo(
    () =>
      chartData(
        granularity === "month" ? summary.byMonth : summary.byYear,
        granularity,
        currency
      ),
    [summary, granularity, currency]
  )

  return (
    <section className="border-b px-8 py-6">
      <div className="mb-4 flex flex-wrap items-start justify-between gap-x-4 gap-y-2">
        <div>
          <h2 className="text-sm font-medium">Dividends per {granularity}</h2>
          <p className="mt-0.5 flex flex-wrap items-center gap-x-3 text-[13px] text-muted-foreground">
            <span>In {currency}, the currency paid</span>
            <LegendSwatch {...chartConfig.net} />
            <LegendSwatch {...chartConfig.withholdingTax} />
          </p>
        </div>
        <div className="flex flex-wrap gap-2">
          {currencies.length > 1 && (
            <SegmentedControl
              items={currencies.map((c) => ({ value: c, label: c }))}
              value={currency}
              onValueChange={setCurrency}
              aria-label="Currency"
            />
          )}
          <SegmentedControl
            items={GRANULARITIES}
            value={granularity}
            onValueChange={setGranularity}
            aria-label="Period"
          />
        </div>
      </div>
      <ChartContainer config={chartConfig} className="aspect-auto h-72 w-full">
        <BarChart data={data} margin={{ left: 0, right: 0, top: 8 }}>
          <CartesianGrid vertical={false} strokeDasharray="2 4" />
          <XAxis
            dataKey="period"
            tickLine={false}
            axisLine={false}
            minTickGap={24}
          />
          <YAxis tickLine={false} axisLine={false} width={48} />
          <ChartTooltip
            cursor={{ fill: "var(--muted)" }}
            content={<ChartTooltipContent />}
          />
          <Bar
            dataKey="net"
            stackId="dividend"
            fill="var(--color-net)"
            isAnimationActive={false}
          />
          <Bar
            dataKey="withholdingTax"
            stackId="dividend"
            fill="var(--color-withholdingTax)"
            radius={[3, 3, 0, 0]}
            isAnimationActive={false}
          />
        </BarChart>
      </ChartContainer>
    </section>
  )
}

function LegendSwatch({ label, color }: { label: string; color: string }) {
  return (
    <span className="flex items-center gap-1.5">
      <span
        aria-hidden
        style={{ backgroundColor: color }}
        className="size-2 rounded-[2px]"
      />
      {label}
    </span>
  )
}

/**
 * Chart rows for one currency, with empty periods filled in between the
 * first and the last. Numbers are for drawing only; totals stay exact.
 */
function chartData(
  periods: DividendPeriod[],
  granularity: Granularity,
  currency: string
) {
  const byPeriod = new Map(
    periods.map((p) => [
      p.period,
      p.amounts.find((a) => a.net.currency === currency),
    ])
  )
  const keys = periods.map((p) => p.period)
  if (keys.length === 0) return []
  const all = periodRange(keys[0], keys[keys.length - 1], granularity)
  return all.map((period) => {
    const amounts = byPeriod.get(period)
    return {
      period,
      net: amounts ? Number(amounts.net.amount) : 0,
      withholdingTax: amounts ? Number(amounts.withholdingTax.amount) : 0,
    }
  })
}

function periodRange(first: string, last: string, granularity: Granularity) {
  const result: string[] = []
  if (granularity === "year") {
    for (let y = Number(first); y <= Number(last); y++) result.push(String(y))
    return result
  }
  let [year, month] = first.split("-").map(Number)
  const [lastYear, lastMonth] = last.split("-").map(Number)
  while (year < lastYear || (year === lastYear && month <= lastMonth)) {
    result.push(`${year}-${String(month).padStart(2, "0")}`)
    month += 1
    if (month > 12) {
      month = 1
      year += 1
    }
  }
  return result
}

function InstrumentTable({ summary }: { summary: DividendSummary }) {
  return (
    <section aria-labelledby="by-instrument" className="pt-6 pb-2">
      <h2 id="by-instrument" className="mb-2 px-8 text-sm font-medium">
        By Instrument
      </h2>
      <Table className={SHEET_TABLE}>
        <TableHeader>
          <TableRow>
            <TableHead>Instrument</TableHead>
            <TableHead className="text-right">Dividends</TableHead>
            <TableHead>Last paid</TableHead>
            <TableHead className="text-right">Gross</TableHead>
            <TableHead className="text-right">Withholding Tax</TableHead>
            <TableHead className="text-right">Net</TableHead>
            <TableHead className="text-right">Settled</TableHead>
            <TableHead className="text-right">
              Net in {summary.baseCurrency}
            </TableHead>
            <TableHead className="text-right">Yield on Cost</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          {summary.byInstrument.map((row) => (
            <TableRow key={row.instrument.isin}>
              <TableCell>
                <div className="flex flex-col">
                  <span>{row.instrument.name}</span>
                  <span className="text-xs text-muted-foreground">
                    {row.instrument.isin}
                  </span>
                </div>
              </TableCell>
              <TableCell className="text-right">{row.dividends}</TableCell>
              <TableCell className="text-muted-foreground">
                {row.lastPaid}
              </TableCell>
              <MoneyCell values={row.amounts.map((a) => a.gross)} />
              <MoneyCell values={row.amounts.map((a) => a.withholdingTax)} />
              <MoneyCell values={row.amounts.map((a) => a.net)} />
              <MoneyCell values={row.amounts.flatMap((a) => a.settled)} />
              <MoneyCell values={row.base ? [row.base.net] : []} />
              <TableCell
                className="text-right"
                title={
                  row.yieldOnCost
                    ? `${formatMoney(row.yieldOnCost.trailingGross)} gross, last 12 months`
                    : undefined
                }
              >
                {formatPercent(row.yieldOnCost?.percent) ?? "—"}
              </TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </section>
  )
}

function MoneyCell({ values }: { values: Money[] }) {
  return (
    <TableCell className="text-right">
      {values.map((m) => (
        <div key={m.currency}>{formatMoney(m)}</div>
      ))}
    </TableCell>
  )
}
