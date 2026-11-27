import { useEffect, useMemo, useState } from "react"
import { TriangleAlertIcon } from "lucide-react"
import { Cell, Pie, PieChart } from "recharts"

import {
  allocation as loadAllocation,
  type Allocation,
  type AllocationDimension,
  type AllocationSlice,
} from "@/api/allocation"
import { formatMoney } from "@/api/money"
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
  ChartTooltip,
  type ChartConfig,
} from "@/components/ui/chart"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { useMarketData } from "@/hooks/use-market-data"

const DIMENSIONS: { value: AllocationDimension; label: string }[] = [
  { value: "holding", label: "Holding" },
  { value: "currency", label: "Currency" },
  { value: "assetType", label: "Asset type" },
  { value: "domicile", label: "Domicile" },
  { value: "sector", label: "Sector" },
]

/** Distinct categorical hues, readable on light and dark backgrounds. */
const PALETTE = [
  "oklch(0.62 0.15 250)",
  "oklch(0.70 0.15 160)",
  "oklch(0.75 0.15 75)",
  "oklch(0.63 0.19 25)",
  "oklch(0.60 0.16 300)",
  "oklch(0.72 0.12 200)",
  "oklch(0.68 0.16 130)",
  "oklch(0.66 0.17 350)",
]
/** Slices past the palette, and the unknown bucket, share a neutral tone. */
const REST = "var(--muted-foreground)"

const regionNames = (() => {
  try {
    return new Intl.DisplayNames(undefined, { type: "region" })
  } catch {
    return undefined
  }
})()

/** Display text of a slice; domicile codes become country names. */
function sliceLabel(dimension: AllocationDimension, slice: AllocationSlice) {
  if (dimension !== "domicile" || !slice.key) return slice.label
  let name: string | undefined
  try {
    name = regionNames?.of(slice.key)
  } catch {
    name = undefined
  }
  return name && name !== slice.key ? `${name} (${slice.key})` : slice.key
}

function colorOf(index: number, slice: AllocationSlice) {
  return slice.key === null ? REST : (PALETTE[index] ?? REST)
}

function formatPercent(percent: string) {
  return `${Number(percent).toLocaleString(undefined, {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  })}%`
}

/**
 * Dashboard section: the Portfolio's market value in the Base Currency by
 * Holding, currency, asset type, domicile or sector tag.
 */
export function AllocationSection() {
  const [dimension, setDimension] = useState<AllocationDimension>("holding")
  const [loaded, setLoaded] = useState<Allocation>()
  const [error, setError] = useState<Error>()
  const market = useMarketData()

  useEffect(() => {
    let cancelled = false
    loadAllocation(dimension).then(
      (result) => {
        if (cancelled) return
        setLoaded(result)
        setError(undefined)
      },
      (failure: Error) => !cancelled && setError(failure)
    )
    return () => {
      cancelled = true
    }
  }, [dimension, market.version])

  const data = loaded?.dimension === dimension ? loaded : undefined

  return (
    <Card>
      <CardHeader>
        <CardTitle>Allocation</CardTitle>
        <CardDescription>
          Market value
          {data ? ` in ${data.baseCurrency}` : ""} by{" "}
          {DIMENSIONS.find((d) => d.value === dimension)?.label.toLowerCase()}
          {dimension === "domicile" ? " (country of the ISIN)" : ""}
        </CardDescription>
        <CardAction>
          <ToggleGroup
            value={[dimension]}
            onValueChange={(value: string[]) =>
              value[0] && setDimension(value[0] as AllocationDimension)
            }
            variant="outline"
            size="sm"
            aria-label="Allocation dimension"
            className="flex-wrap"
          >
            {DIMENSIONS.map((d) => (
              <ToggleGroupItem key={d.value} value={d.value}>
                {d.label}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
        </CardAction>
      </CardHeader>
      <CardContent>
        {error ? (
          <p className="text-sm text-destructive">
            Could not load the allocation: {error.message}
          </p>
        ) : !data ? (
          <p className="text-sm text-muted-foreground">Loading…</p>
        ) : data.slices.length === 0 ? (
          <p className="text-sm text-muted-foreground">
            No priced Holdings yet. Refresh prices to see the allocation.
          </p>
        ) : (
          <AllocationChart allocation={data} />
        )}
        {data && data.unvalued.length > 0 && (
          <p className="mt-4 flex items-start gap-2 text-sm text-muted-foreground">
            <TriangleAlertIcon className="mt-0.5 size-4 shrink-0" />
            Not included, no price or exchange rate yet:{" "}
            {data.unvalued.map((i) => i.name).join(", ")}
          </p>
        )}
      </CardContent>
    </Card>
  )
}

function AllocationChart({ allocation }: { allocation: Allocation }) {
  const { dimension, slices } = allocation
  const rows = useMemo(
    () =>
      slices.map((slice, index) => ({
        id: `slice-${index}`,
        label: sliceLabel(dimension, slice),
        value: Number(slice.value.amount),
        slice,
        color: colorOf(index, slice),
      })),
    [dimension, slices]
  )
  const config = useMemo<ChartConfig>(
    () =>
      Object.fromEntries(
        rows.map((r) => [r.id, { label: r.label, color: r.color }])
      ),
    [rows]
  )

  return (
    <div className="grid items-center gap-6 md:grid-cols-[minmax(0,240px)_1fr]">
      <ChartContainer
        config={config}
        className="mx-auto aspect-square w-full max-w-60"
      >
        <PieChart>
          <ChartTooltip
            content={({ active, payload }) => {
              const row = payload?.[0]?.payload as
                (typeof rows)[number] | undefined
              if (!active || !row) return null
              return (
                <div className="rounded-lg border bg-background px-2.5 py-1.5 text-xs shadow-xl">
                  <div className="font-medium">{row.label}</div>
                  <div className="text-muted-foreground tabular-nums">
                    {formatMoney(row.slice.value)} ·{" "}
                    {formatPercent(row.slice.percent)}
                  </div>
                </div>
              )
            }}
          />
          <Pie
            data={rows}
            dataKey="value"
            nameKey="label"
            innerRadius="58%"
            outerRadius="100%"
            stroke="var(--background)"
            strokeWidth={2}
            isAnimationActive={false}
          >
            {rows.map((r) => (
              <Cell key={r.id} fill={r.color} />
            ))}
          </Pie>
        </PieChart>
      </ChartContainer>
      <ul className="flex flex-col gap-1.5 text-sm" aria-label="Legend">
        {rows.map((r) => (
          <li key={r.id} className="flex items-center gap-2">
            <span
              className="size-2.5 shrink-0 rounded-sm"
              style={{ backgroundColor: r.color }}
              aria-hidden
            />
            <span className="min-w-0 flex-1 truncate" title={r.label}>
              {r.label}
            </span>
            <span className="text-muted-foreground tabular-nums">
              {formatMoney(r.slice.value)}
            </span>
            <span className="w-16 text-right font-medium tabular-nums">
              {formatPercent(r.slice.percent)}
            </span>
          </li>
        ))}
        {allocation.total && (
          <li className="mt-1 flex items-center gap-2 border-t pt-2 font-medium">
            <span className="flex-1">Total</span>
            <span className="tabular-nums">
              {formatMoney(allocation.total)}
            </span>
            <span className="w-16 text-right tabular-nums">100%</span>
          </li>
        )}
      </ul>
    </div>
  )
}
