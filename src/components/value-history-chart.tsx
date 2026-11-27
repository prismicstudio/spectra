import { useMemo, useState } from "react"
import { CartesianGrid, Line, LineChart, XAxis, YAxis } from "recharts"

import { valueHistory, type ValuePoint } from "@/api/portfolio"
import {
  Card,
  CardAction,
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
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { useMarketBound } from "@/hooks/use-market-bound"

const RANGES = ["1M", "6M", "YTD", "1Y", "All"] as const
type Range = (typeof RANGES)[number]

const chartConfig = {
  value: { label: "Portfolio value", color: "var(--chart-1)" },
  netInvested: { label: "Net invested", color: "var(--chart-3)" },
} satisfies ChartConfig

const loadHistory = () => valueHistory()

/** ISO date `months` before today (`YTD`: 1 January). */
function rangeStart(range: Range, today: Date): string | undefined {
  const pad = (n: number) => String(n).padStart(2, "0")
  const iso = (d: Date) =>
    `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`
  switch (range) {
    case "All":
      return undefined
    case "YTD":
      return `${today.getFullYear()}-01-01`
    default: {
      const months = { "1M": 1, "6M": 6, "1Y": 12 }[range]
      const start = new Date(today)
      start.setMonth(start.getMonth() - months)
      return iso(start)
    }
  }
}

function rows(points: ValuePoint[], from: string | undefined) {
  return points
    .filter((p) => !from || p.date >= from)
    .map((p) => ({
      date: p.date,
      // Null stays null: the line breaks over a gap instead of dropping to 0.
      value: p.value ? Number(p.value.amount) : null,
      netInvested: p.netInvested ? Number(p.netInvested.amount) : null,
    }))
}

const dateFormat = new Intl.DateTimeFormat(undefined, {
  day: "numeric",
  month: "short",
  year: "2-digit",
})

function formatDate(iso: string) {
  const [y, m, d] = iso.split("-").map(Number)
  return dateFormat.format(new Date(y, m - 1, d))
}

/** Whole units in the Base Currency, for axis ticks. */
function axisFormat(currency: string | undefined) {
  try {
    return new Intl.NumberFormat(undefined, {
      style: "currency",
      currency: currency ?? "EUR",
      maximumFractionDigits: 0,
    })
  } catch {
    return new Intl.NumberFormat(undefined, { maximumFractionDigits: 0 })
  }
}

/**
 * Dashboard section: daily Portfolio value against net invested capital
 * (Deposits − Withdrawals) since the first Transaction.
 */
export function ValueHistoryChart() {
  const [range, setRange] = useState<Range>("1Y")
  const { data, error } = useMarketBound(loadHistory)
  const chartRows = useMemo(
    () => (data ? rows(data.points, rangeStart(range, new Date())) : []),
    [data, range]
  )
  const hasGap = chartRows.some((r) => r.value === null)
  const baseCurrency = data?.baseCurrency
  const money = useMemo(() => axisFormat(baseCurrency), [baseCurrency])

  return (
    <Card>
      <CardHeader>
        <CardTitle>Value vs net invested</CardTitle>
        <CardDescription>
          Daily, in {data?.baseCurrency ?? "the Base Currency"}
        </CardDescription>
        <CardAction>
          <ToggleGroup
            value={[range]}
            onValueChange={(value: string[]) =>
              value[0] && setRange(value[0] as Range)
            }
            variant="outline"
            size="sm"
            aria-label="Range"
          >
            {RANGES.map((r) => (
              <ToggleGroupItem key={r} value={r}>
                {r}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
        </CardAction>
      </CardHeader>
      <CardContent>
        {error ? (
          <p className="text-sm text-destructive">
            Could not load the value history: {error.message}
          </p>
        ) : !data ? (
          <p className="text-sm text-muted-foreground">Loading…</p>
        ) : chartRows.length === 0 ? (
          <p className="text-sm text-muted-foreground">
            Nothing in this range yet.
          </p>
        ) : (
          <>
            <ChartContainer
              config={chartConfig}
              className="aspect-auto h-72 w-full"
            >
              <LineChart data={chartRows}>
                <CartesianGrid vertical={false} />
                <XAxis
                  dataKey="date"
                  tickLine={false}
                  axisLine={false}
                  minTickGap={32}
                  tickFormatter={formatDate}
                />
                <YAxis
                  tickLine={false}
                  axisLine={false}
                  width={72}
                  tickFormatter={(v: number) => money.format(v)}
                  domain={["auto", "auto"]}
                />
                <ChartTooltip
                  content={
                    <ChartTooltipContent
                      labelFormatter={(label) => formatDate(String(label))}
                    />
                  }
                />
                <ChartLegend content={<ChartLegendContent />} />
                <Line
                  dataKey="value"
                  type="linear"
                  stroke="var(--color-value)"
                  strokeWidth={2}
                  dot={false}
                  connectNulls={false}
                  isAnimationActive={false}
                />
                <Line
                  dataKey="netInvested"
                  type="stepAfter"
                  stroke="var(--color-netInvested)"
                  strokeWidth={2}
                  strokeDasharray="4 4"
                  dot={false}
                  isAnimationActive={false}
                />
              </LineChart>
            </ChartContainer>
            {hasGap && (
              <p className="mt-2 text-xs text-muted-foreground">
                Gaps are days when a Holding had no price or exchange rate
                yet.
              </p>
            )}
          </>
        )}
      </CardContent>
    </Card>
  )
}
