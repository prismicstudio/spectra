import { formatMoney, formatPercent, signTone } from "@/api/money"
import { portfolioReturns, portfolioSummary } from "@/api/portfolio"
import { Skeleton } from "@/components/ui/skeleton"
import { useMarketBound } from "@/hooks/use-market-bound"
import {
  describePeriod,
  periodOf,
  seriesStart,
  useDashboardRange,
} from "@/lib/period"
import { EstimatedChip } from "@/components/estimated-chip"
import { LoadError, Notice } from "@/components/status-message"

import { FiguresPending, SignedAmount, Unknown } from "./figures"
import { SpectrumBar } from "./spectrum-bar"

const loadSummary = () => portfolioSummary()
const loadReturns = () => portfolioReturns()

/**
 * Dashboard widget: the Portfolio value set large, the Period Return of the
 * range selected on the value chart beside it, and the whole allocation as
 * one spectrum bar underneath.
 */
export function PortfolioHeadline() {
  return (
    <div className="flex flex-col gap-8">
      <ValueHeadline />
      <SpectrumBar />
    </div>
  )
}

function ValueHeadline() {
  const { data, error, pending } = useMarketBound(loadSummary)
  const { data: returns } = useMarketBound(loadReturns)
  const range = useDashboardRange()
  const period = periodOf(returns?.returns, range)
  const start = returns ? seriesStart(returns.returns) : undefined

  if (error) {
    return <LoadError what="the Portfolio value" error={error} />
  }

  return (
    <div>
      <p className="text-[13px] text-muted-foreground">Portfolio value</p>
      {!data ? (
        <div className="mt-1 flex items-baseline gap-4" aria-busy>
          <Skeleton className="h-11 w-64" />
          <Skeleton className="h-4 w-40" />
        </div>
      ) : (
        <FiguresPending value={pending}>
          <div className="mt-1 flex flex-wrap items-baseline gap-x-4 gap-y-1">
            <span className="text-[44px] leading-none font-semibold tracking-[-0.03em]">
              {data.value ? (
                formatMoney(data.value)
              ) : data.knownValue && data.unpriced.length > 0 && !pending ? (
                <span title="Leaves out Holdings without a price">
                  {formatMoney(data.knownValue)}
                  <span className="ml-3 inline-flex h-6 items-center rounded-full bg-tx-unclassified px-2.5 align-middle text-xs font-medium tracking-normal text-tx-unclassified-foreground">
                    Partial
                  </span>
                </span>
              ) : (
                <Unknown className="h-11 w-64 align-baseline" />
              )}
            </span>
            {period ? (
              <>
                <span className="text-[15px] font-medium">
                  <SignedAmount money={period.gain} />
                  {period.twrPct !== null && (
                    <span
                      className={signTone(period.twrPct)}
                      title="Time-Weighted Return: leaves out when you added or withdrew money"
                    >
                      {" "}
                      ({formatPercent(period.twrPct, { signed: true })})
                    </span>
                  )}
                </span>
                <span className="text-[13px] text-muted-foreground">
                  {start ? describePeriod(period, { start }) : null}
                </span>
                {period.estimated && <EstimatedChip />}
              </>
            ) : (
              <Skeleton className="h-4 w-40" />
            )}
          </div>
          {data.unpriced.length > 0 && !pending && (
            <Notice tone="danger" className="mt-3">
              {data.knownValue
                ? "Leaves out Holdings without a price or exchange rate: "
                : "No price or exchange rate yet: "}
              {data.unpriced.map((i) => i.name).join(", ")}. Pick another
              Listing on the Holding to price it.
            </Notice>
          )}
        </FiguresPending>
      )}
    </div>
  )
}
