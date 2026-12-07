import { useEffect, useId, useMemo } from "react"
import { Area, AreaChart, CartesianGrid, Line, XAxis, YAxis } from "recharts"

import { portfolioReturns, valueHistory } from "@/api/portfolio"
import {
  ChartContainer,
  ChartTooltip,
  ChartTooltipContent,
  type ChartConfig,
} from "@/components/ui/chart"
import { SegmentedControl } from "@/components/ui/segmented-control"
import { Skeleton } from "@/components/ui/skeleton"
import { useMarketBound } from "@/hooks/use-market-bound"
import {
  periodOf,
  rangeItems,
  setDashboardRange,
  useDashboardRange,
} from "@/lib/period"
import {
  currencyFormat,
  longDate,
  parseIso,
  shortDate,
} from "@/lib/chart-format"
import { chartRows, type ChartRow } from "./chart-range"
import { LoadError } from "@/components/status-message"
import { EstimatedDialog } from "./estimated-dialog"

const chartConfig = {
  value: { label: "Portfolio value", color: "var(--chart-1)" },
  estimate: { label: "Estimated value", color: "var(--tx-unclassified)" },
  netInvested: { label: "Net invested", color: "var(--chart-3)" },
} satisfies ChartConfig

const loadHistory = () => valueHistory()
const loadReturns = () => portfolioReturns()

/**
 * Dashboard widget: daily Portfolio value as a filled area against net
 * invested capital (Deposits − Withdrawals) as a dashed step line. Its range
 * selector also sets the Period Return in the headline; ranges longer than
 * the history are disabled.
 */
export function ValueChart() {
  const range = useDashboardRange()
  const { data, error, pending } = useMarketBound(loadHistory)
  const { data: returns } = useMarketBound(loadReturns)
  const period = periodOf(returns?.returns, range)
  const items = useMemo(() => rangeItems(returns?.returns, true), [returns])
  // A range that no longer fits the history (e.g. after deleting an
  // Import) falls back to All.
  useEffect(() => {
    if (period?.clamped && range !== "All") setDashboardRange("All")
  }, [period, range])
  const rows = useMemo(
    () => (data ? chartRows(data.points, period?.from) : []),
    [data, period]
  )
  const hasEstimate = rows.some((r) => r.estimate !== null)
  // Days without a value may still be filled by the refresh.
  const hasGap = data?.points.some((p) => p.value === null) ?? false
  const currency = data?.baseCurrency ?? "EUR"
  const axis = useMemo(() => currencyFormat(currency, 0), [currency])
  const exact = useMemo(() => currencyFormat(currency, 2), [currency])
  const fillId = `value-fill-${useId().replace(/:/g, "")}`

  return (
    <div className="flex flex-col">
      <div className="mb-4 flex flex-wrap items-start justify-between gap-x-4 gap-y-2">
        <div>
          <h2 className="text-sm font-medium">Value and net invested</h2>
          <p className="mt-0.5 flex flex-wrap items-center gap-x-3 text-[13px] text-muted-foreground">
            <span>Daily, in {data?.baseCurrency ?? "the Base Currency"}</span>
            <span className="flex items-center gap-1.5">
              <span className="h-0.5 w-3 rounded-full bg-chart-1" aria-hidden />
              Value
            </span>
            <span className="flex items-center gap-1.5">
              <span
                className="w-3 border-t-[1.5px] border-dashed border-chart-3"
                aria-hidden
              />
              Net invested
            </span>
          </p>
        </div>
        <SegmentedControl
          items={items}
          value={range}
          onValueChange={setDashboardRange}
          aria-label="Range"
        />
      </div>
      {error ? (
        <LoadError what="the value history" error={error} />
      ) : !data || (pending && hasGap) ? (
        // Days without a price may still be filled by the refresh.
        <Skeleton className="h-72 w-full" aria-busy />
      ) : rows.length === 0 ? (
        <div className="flex h-72 items-center justify-center rounded-md border border-dashed text-[13px] text-muted-foreground">
          Nothing in this range yet.
        </div>
      ) : (
        <>
          <ChartContainer
            config={chartConfig}
            className="aspect-auto h-72 w-full"
          >
            <AreaChart data={rows} margin={{ left: 0, right: 0, top: 8 }}>
              <defs>
                <linearGradient id={fillId} x1="0" y1="0" x2="0" y2="1">
                  <stop
                    offset="0%"
                    stopColor="var(--color-value)"
                    stopOpacity={0.18}
                  />
                  <stop
                    offset="100%"
                    stopColor="var(--color-value)"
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
                width={72}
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
                    formatter={(value, name, item) =>
                      // One value row per day: the exact one, or else the
                      // estimate.
                      (name === "estimate" &&
                        (item.payload as ChartRow).value !== null) ||
                      (name === "value" &&
                        value == null &&
                        (item.payload as ChartRow).estimate !== null) ? null : (
                        <TooltipRow
                          label={
                            chartConfig[name as keyof typeof chartConfig]
                              ?.label ?? String(name)
                          }
                          color={item.color}
                          value={
                            value == null
                              ? "Unknown"
                              : exact.format(Number(value))
                          }
                        />
                      )
                    }
                  />
                }
              />
              <Area
                dataKey="value"
                type="monotone"
                stroke="var(--color-value)"
                strokeWidth={1.75}
                fill={`url(#${fillId})`}
                connectNulls={false}
                isAnimationActive={false}
              />
              {hasEstimate && (
                <Line
                  dataKey="estimate"
                  type="monotone"
                  stroke="var(--color-estimate)"
                  strokeWidth={1.75}
                  strokeDasharray="4 3"
                  dot={false}
                  connectNulls={false}
                  isAnimationActive={false}
                />
              )}
              <Line
                dataKey="netInvested"
                type="stepAfter"
                stroke="var(--color-netInvested)"
                strokeWidth={1.25}
                strokeDasharray="3 3"
                dot={false}
                isAnimationActive={false}
              />
            </AreaChart>
          </ChartContainer>
          {(hasEstimate || rows.some((r) => r.value === null)) && (
            <EstimatedDialog
              spans={data.estimated.filter(
                (s) =>
                  s.to >= rows[0].date && s.from <= rows[rows.length - 1].date
              )}
              className="mt-3"
            />
          )}
        </>
      )}
    </div>
  )
}

export function TooltipRow({
  label,
  color,
  value,
}: {
  label: string
  color: string | undefined
  value: string
}) {
  return (
    <div className="flex w-full items-center gap-2">
      <span
        className="h-2.5 w-1 shrink-0 rounded-[2px]"
        style={{ backgroundColor: color }}
        aria-hidden
      />
      <span className="flex-1 text-muted-foreground">{label}</span>
      <span className="font-medium text-foreground">{value}</span>
    </div>
  )
}
