import { useEffect, useMemo, useState } from "react"
import { Bar, BarChart, CartesianGrid, XAxis, YAxis } from "recharts"

import {
  dividendSummary,
  type BaseDividendAmounts,
  type DividendAmounts,
  type DividendPeriod,
  type DividendSummary,
} from "@/api/dividends"
import { formatMoney, formatPercent, type Money } from "@/api/money"
import { RequiresImports } from "@/components/requires-imports"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import {
  ChartContainer,
  ChartLegend,
  ChartLegendContent,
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
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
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
      <p className="p-6 text-sm text-destructive">
        Could not load Dividends: {loadError.message}
      </p>
    )
  }
  if (summary === undefined) return null
  if (summary.allTime.length === 0) {
    return (
      <p className="p-6 text-sm text-muted-foreground">
        No Dividends in your Imports yet.
      </p>
    )
  }

  return (
    <div className="flex flex-col gap-4 p-4 lg:p-6">
      <div className="grid gap-4 md:grid-cols-3">
        <TotalsCard
          title="This year"
          amounts={summary.thisYear}
          base={summary.thisYearBase}
          baseCurrency={summary.baseCurrency}
        />
        <TotalsCard
          title="Last year"
          amounts={summary.lastYear}
          base={summary.lastYearBase}
          baseCurrency={summary.baseCurrency}
        />
        <TotalsCard
          title="All time"
          amounts={summary.allTime}
          base={summary.allTimeBase}
          baseCurrency={summary.baseCurrency}
        />
      </div>
      <DividendChart summary={summary} />
      <InstrumentTable summary={summary} />
    </div>
  )
}

/**
 * Net Dividends in the Base Currency (each at the ECB rate of its date),
 * with the amounts per original currency below.
 */
function TotalsCard({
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
    <Card>
      <CardHeader>
        <CardDescription>
          {title} · net in {baseCurrency}
        </CardDescription>
        {amounts.length === 0 ? (
          <CardTitle className="text-2xl text-muted-foreground">None</CardTitle>
        ) : base ? (
          <CardTitle className="text-2xl font-semibold tabular-nums">
            {formatMoney(base.net)}
          </CardTitle>
        ) : (
          <CardTitle
            className="text-2xl text-muted-foreground"
            title="An exchange rate is missing; refresh market data (or leave Offline Mode)."
          >
            —
          </CardTitle>
        )}
        {base && amounts.length > 0 ? (
          <span className="text-xs text-muted-foreground tabular-nums">
            Gross {formatMoney(base.gross)} · Withholding Tax{" "}
            {formatMoney(base.withholdingTax)}
          </span>
        ) : null}
      </CardHeader>
      <CardContent className="flex flex-col gap-1 text-xs text-muted-foreground">
        {amounts.map((a) => (
          <div key={a.net.currency} className="tabular-nums">
            Paid in {a.net.currency}: net {formatMoney(a.net)} · gross{" "}
            {formatMoney(a.gross)} · Withholding Tax{" "}
            {formatMoney(a.withholdingTax)}
            <Settled settled={a.settled} />
          </div>
        ))}
      </CardContent>
    </Card>
  )
}

function Settled({ settled }: { settled: Money[] }) {
  if (settled.length === 0) return null
  return <> · settled {settled.map(formatMoney).join(" + ")}</>
}

const chartConfig = {
  net: { label: "Net Dividend", color: "var(--chart-2)" },
  withholdingTax: { label: "Withholding Tax", color: "var(--chart-4)" },
} satisfies ChartConfig

type Granularity = "month" | "year"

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
    <Card>
      <CardHeader className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <CardTitle>Dividends per {granularity}</CardTitle>
          <CardDescription>
            Net Dividend and Withholding Tax in {currency}, the currency paid
          </CardDescription>
        </div>
        <div className="flex gap-2">
          {currencies.length > 1 && (
            <ToggleGroup
              value={[currency]}
              onValueChange={(value: string[]) =>
                value[0] && setCurrency(value[0])
              }
              variant="outline"
              size="sm"
            >
              {currencies.map((c) => (
                <ToggleGroupItem key={c} value={c}>
                  {c}
                </ToggleGroupItem>
              ))}
            </ToggleGroup>
          )}
          <ToggleGroup
            value={[granularity]}
            onValueChange={(value: string[]) =>
              value[0] && setGranularity(value[0] as Granularity)
            }
            variant="outline"
            size="sm"
          >
            <ToggleGroupItem value="month">Month</ToggleGroupItem>
            <ToggleGroupItem value="year">Year</ToggleGroupItem>
          </ToggleGroup>
        </div>
      </CardHeader>
      <CardContent>
        <ChartContainer
          config={chartConfig}
          className="aspect-auto h-72 w-full"
        >
          <BarChart data={data}>
            <CartesianGrid vertical={false} />
            <XAxis dataKey="period" tickLine={false} axisLine={false} />
            <YAxis tickLine={false} axisLine={false} width={48} />
            <ChartTooltip content={<ChartTooltipContent />} />
            <ChartLegend content={<ChartLegendContent />} />
            <Bar dataKey="net" stackId="dividend" fill="var(--color-net)" />
            <Bar
              dataKey="withholdingTax"
              stackId="dividend"
              fill="var(--color-withholdingTax)"
              radius={[4, 4, 0, 0]}
            />
          </BarChart>
        </ChartContainer>
      </CardContent>
    </Card>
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
    <div className="overflow-hidden rounded-lg border">
      <Table>
        <TableHeader className="bg-muted">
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
              <TableCell className="text-right tabular-nums">
                {row.dividends}
              </TableCell>
              <TableCell className="tabular-nums">{row.lastPaid}</TableCell>
              <MoneyCell values={row.amounts.map((a) => a.gross)} />
              <MoneyCell values={row.amounts.map((a) => a.withholdingTax)} />
              <MoneyCell values={row.amounts.map((a) => a.net)} />
              <MoneyCell values={row.amounts.flatMap((a) => a.settled)} />
              <MoneyCell values={row.base ? [row.base.net] : []} />
              <TableCell
                className="text-right tabular-nums"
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
    </div>
  )
}

function MoneyCell({ values }: { values: Money[] }) {
  return (
    <TableCell className="text-right tabular-nums">
      {values.map((m) => (
        <div key={m.currency}>{formatMoney(m)}</div>
      ))}
    </TableCell>
  )
}
