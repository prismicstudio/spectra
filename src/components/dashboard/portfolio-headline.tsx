import { formatMoney, formatPercent, signTone } from "@/api/money"
import { portfolioSummary } from "@/api/portfolio"
import { Skeleton } from "@/components/ui/skeleton"
import { useMarketBound } from "@/hooks/use-market-bound"
import { LoadError, Notice } from "@/components/status-message"

import { FiguresPending, SignedAmount, Unknown } from "./figures"
import { SpectrumBar } from "./spectrum-bar"

const loadSummary = () => portfolioSummary()

/**
 * Dashboard widget: the Portfolio value set large, the total return beside
 * it, and the whole allocation as one spectrum bar underneath.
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
              ) : (
                <Unknown className="h-11 w-64 align-baseline" />
              )}
            </span>
            <span className="text-[15px] font-medium">
              <SignedAmount money={data.totalReturn.total} />
              {data.totalReturn.totalPct !== null && (
                <span className={signTone(data.totalReturn.totalPct)}>
                  {" "}
                  ({formatPercent(data.totalReturn.totalPct, { signed: true })})
                </span>
              )}
            </span>
            <span className="text-[13px] text-muted-foreground">
              total return
            </span>
          </div>
          {data.unpriced.length > 0 && !pending && (
            <Notice className="mt-3">
              No price or exchange rate yet:{" "}
              {data.unpriced.map((i) => i.name).join(", ")}
            </Notice>
          )}
        </FiguresPending>
      )}
    </div>
  )
}
