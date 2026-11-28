import { useEffect, useMemo, useState } from "react"
import { cn } from "cn"

import {
  allocation as loadAllocation,
  type Allocation,
  type AllocationDimension,
} from "@/api/allocation"
import { formatMoney, formatPercent } from "@/api/money"
import { SegmentedControl } from "@/components/ui/segmented-control"
import { Skeleton } from "@/components/ui/skeleton"
import { useMarketData } from "@/hooks/use-market-data"
import { awaitingMarketData } from "@/lib/market-pending"
import { DIMENSIONS, sliceColors, sliceLabel } from "./allocation"
import { LoadError, Notice } from "@/components/status-message"

/**
 * The Portfolio's market value by Holding, currency, asset type, domicile or
 * sector as one stacked bar, with a legend. Hovering a segment highlights
 * its legend entry and the other way round.
 */
export function SpectrumBar() {
  const [dimension, setDimension] = useState<AllocationDimension>("holding")
  const [loaded, setLoaded] = useState<Allocation>()
  const [loadedVersion, setLoadedVersion] = useState(0)
  const [error, setError] = useState<Error>()
  const market = useMarketData()

  useEffect(() => {
    let cancelled = false
    const version = market.version
    loadAllocation(dimension).then(
      (result) => {
        if (cancelled) return
        setLoaded(result)
        setLoadedVersion(version)
        setError(undefined)
      },
      (failure: Error) => !cancelled && setError(failure)
    )
    return () => {
      cancelled = true
    }
  }, [dimension, market.version])

  // While another dimension loads, the previous one stays up, dimmed.
  const stale = loaded !== undefined && loaded.dimension !== dimension
  // No priced Holdings yet, but the refresh in flight may price them.
  const awaitingPrices =
    loaded?.slices.length === 0 && awaitingMarketData(market, loadedVersion)

  return (
    <div>
      <div className="mb-3 flex flex-wrap items-center gap-x-4 gap-y-2">
        <span className="text-[13px] text-muted-foreground">Allocation by</span>
        <SegmentedControl
          variant="pills"
          items={DIMENSIONS}
          value={dimension}
          onValueChange={setDimension}
          aria-label="Allocation dimension"
        />
      </div>
      {error ? (
        <LoadError what="the allocation" error={error} />
      ) : !loaded || awaitingPrices ? (
        <div aria-busy>
          <Skeleton className="h-3.5 w-full rounded-full" />
          <div className="mt-4 flex gap-6">
            <Skeleton className="h-4 w-40" />
            <Skeleton className="h-4 w-32" />
            <Skeleton className="h-4 w-36" />
          </div>
        </div>
      ) : (
        <div
          className={cn("transition-opacity", stale && "opacity-50")}
          aria-busy={stale}
        >
          {loaded.slices.length === 0 ? (
            <>
              <div className="h-3.5 w-full rounded-full bg-muted" />
              <p className="mt-4 text-[13px] text-muted-foreground">
                No priced Holdings yet. Refresh prices to see the allocation.
              </p>
            </>
          ) : (
            <Bar key={loaded.dimension} allocation={loaded} />
          )}
          {loaded.unvalued.length > 0 && (
            <Notice className="mt-4">
              Not included, no price or exchange rate yet:{" "}
              {loaded.unvalued.map((i) => i.name).join(", ")}
            </Notice>
          )}
        </div>
      )}
    </div>
  )
}

function Bar({ allocation }: { allocation: Allocation }) {
  const { dimension, slices } = allocation
  const [hover, setHover] = useState<number | null>(null)
  const rows = useMemo(() => {
    const colors = sliceColors(slices)
    return slices.map((slice, i) => ({
      key: slice.key ?? "\0unknown",
      label: sliceLabel(dimension, slice),
      slice,
      color: colors[i],
    }))
  }, [dimension, slices])
  const dimmed = (i: number) => hover !== null && hover !== i

  return (
    <>
      <div
        className="flex h-3.5 w-full gap-[3px]"
        onMouseLeave={() => setHover(null)}
        aria-hidden
      >
        {rows.map((r, i) => (
          <span
            key={r.key}
            onMouseEnter={() => setHover(i)}
            title={`${r.label}: ${formatMoney(r.slice.value)}`}
            className={cn(
              "h-full min-w-0.5 rounded-[3px] transition-opacity first:rounded-l-full last:rounded-r-full",
              dimmed(i) && "opacity-25"
            )}
            style={{
              flexGrow: Number(r.slice.percent),
              flexBasis: 0,
              backgroundColor: r.color,
            }}
          />
        ))}
      </div>
      <ul
        aria-label="Allocation legend"
        className="mt-4 grid grid-cols-[repeat(auto-fill,minmax(220px,1fr))] gap-x-6 gap-y-2 text-[13px]"
        onMouseLeave={() => setHover(null)}
      >
        {rows.map((r, i) => (
          <li
            key={r.key}
            onMouseEnter={() => setHover(i)}
            className={cn(
              "flex items-center gap-2 transition-opacity",
              dimmed(i) && "opacity-40"
            )}
          >
            <span
              className="size-2 shrink-0 rounded-full"
              style={{ backgroundColor: r.color }}
              aria-hidden
            />
            <span
              className={cn(
                "min-w-0 flex-1 truncate",
                r.slice.key === null && "text-muted-foreground"
              )}
              title={r.label}
            >
              {r.label}
            </span>
            <span className="text-muted-foreground">
              {formatPercent(r.slice.percent)}
            </span>
          </li>
        ))}
      </ul>
    </>
  )
}
