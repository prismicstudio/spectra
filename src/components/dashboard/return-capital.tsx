import { formatMoney } from "@/api/money"
import { portfolioSummary, type PortfolioSummary } from "@/api/portfolio"
import { LabelValueList, LabelValueRow } from "@/components/ui/label-value-list"
import { Skeleton } from "@/components/ui/skeleton"
import { useMarketBound } from "@/hooks/use-market-bound"
import { LoadError, Notice } from "@/components/status-message"

import { Amount, FiguresPending, SignedAmount } from "./figures"

const loadSummary = () => portfolioSummary()

/**
 * Dashboard widget: where the total return comes from and where the capital
 * sits, as two statement-style label/value lists.
 */
export function ReturnAndCapital() {
  const { data, error, pending } = useMarketBound(loadSummary)

  if (error) return <LoadError what="the Portfolio summary" error={error} />
  if (!data) return <ListsSkeleton />
  return (
    <FiguresPending value={pending}>
      <div className="flex flex-col gap-8">
        <ReturnList summary={data} pending={pending} />
        <CapitalList summary={data} />
      </div>
    </FiguresPending>
  )
}

function ReturnList({
  summary,
  pending,
}: {
  summary: PortfolioSummary
  /** Missing exchange rates may still arrive. */
  pending: boolean
}) {
  const r = summary.totalReturn
  return (
    <LabelValueList
      title="Return, all time"
      footer={
        summary.uncosted.length > 0 &&
        !pending && (
          <Notice className="mt-2">
            Realized P/L needs an exchange rate for the cost of:{" "}
            {summary.uncosted.map((i) => i.name).join(", ")}
          </Notice>
        )
      }
    >
      <LabelValueRow label="Unrealized P/L">
        <SignedAmount money={r.unrealizedPl} />
      </LabelValueRow>
      <LabelValueRow label="Realized P/L">
        <SignedAmount money={r.realizedPl} />
      </LabelValueRow>
      <LabelValueRow label="Net Dividends">
        <SignedAmount money={r.netDividends} />
      </LabelValueRow>
      <LabelValueRow label="Interest">
        <SignedAmount money={r.interest} />
      </LabelValueRow>
      <LabelValueRow label="Fees">
        <SignedAmount money={r.fees} negate />
      </LabelValueRow>
      <LabelValueRow label="Total" total>
        <SignedAmount money={r.total} />
      </LabelValueRow>
    </LabelValueList>
  )
}

function CapitalList({ summary }: { summary: PortfolioSummary }) {
  return (
    <LabelValueList title="Capital">
      <LabelValueRow label="Net invested">
        <Amount money={summary.netInvested} />
      </LabelValueRow>
      <LabelValueRow label="Holdings">
        <Amount money={summary.holdingsValue} />
      </LabelValueRow>
      {summary.cash.length === 0 ? (
        <LabelValueRow label="Cash">
          <span className="text-muted-foreground">None</span>
        </LabelValueRow>
      ) : (
        summary.cash.map((c) => (
          <LabelValueRow
            key={c.balance.currency}
            label={`Cash ${c.balance.currency}`}
          >
            {formatMoney(c.balance)}
          </LabelValueRow>
        ))
      )}
      <LabelValueRow label={`Net Dividends ${new Date().getFullYear()}`}>
        <Amount money={summary.netDividendsThisYear} />
      </LabelValueRow>
    </LabelValueList>
  )
}

function ListsSkeleton() {
  return (
    <div className="flex flex-col gap-8" aria-busy>
      {[6, 4].map((rows, list) => (
        <div key={list}>
          <Skeleton className="mb-3 h-4 w-20" />
          {Array.from({ length: rows }, (_, i) => (
            <div key={i} className="flex h-8 items-center justify-between">
              <Skeleton className="h-3.5 w-24" />
              <Skeleton className="h-3.5 w-16" />
            </div>
          ))}
        </div>
      ))}
    </div>
  )
}
