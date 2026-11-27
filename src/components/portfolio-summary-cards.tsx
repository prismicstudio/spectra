import type { ReactNode } from "react"
import { TriangleAlertIcon } from "lucide-react"

import { formatMoney, type Money } from "@/api/money"
import { portfolioSummary, type PortfolioSummary } from "@/api/portfolio"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import { useMarketBound } from "@/hooks/use-market-bound"
import { cn } from "@/lib/utils"

const loadSummary = () => portfolioSummary()

/**
 * Dashboard cards: Portfolio value, total return, Net Dividends this year
 * and cash per currency, all in the Base Currency.
 */
export function PortfolioSummaryCards() {
  const { data, error } = useMarketBound(loadSummary)

  if (error) {
    return (
      <p className="text-sm text-destructive">
        Could not load the Portfolio summary: {error.message}
      </p>
    )
  }
  if (!data) {
    return <p className="text-sm text-muted-foreground">Loading…</p>
  }
  return (
    <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
      <ValueCard summary={data} />
      <TotalReturnCard summary={data} />
      <DividendsCard summary={data} />
      <CashCard summary={data} />
    </div>
  )
}

function Unknown() {
  return <span className="text-muted-foreground">Unknown</span>
}

function amount(money: Money | null) {
  return money ? formatMoney(money) : <Unknown />
}

function signed(money: Money | null) {
  if (!money) return <Unknown />
  const n = Number(money.amount)
  return (
    <span
      className={cn(
        n > 0 && "text-emerald-600 dark:text-emerald-400",
        n < 0 && "text-red-600 dark:text-red-400"
      )}
    >
      {n > 0 ? "+" : ""}
      {formatMoney(money)}
    </span>
  )
}

function percent(pct: string) {
  const n = Number(pct)
  return `${n > 0 ? "+" : ""}${n.toLocaleString(undefined, {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  })}%`
}

function SummaryCard({
  label,
  value,
  children,
}: {
  label: string
  value: ReactNode
  children?: ReactNode
}) {
  return (
    <Card>
      <CardHeader>
        <CardDescription>{label}</CardDescription>
        <CardTitle className="text-2xl font-semibold tabular-nums">
          {value}
        </CardTitle>
      </CardHeader>
      {children && (
        <CardContent className="flex flex-col gap-1 text-xs text-muted-foreground">
          {children}
        </CardContent>
      )}
    </Card>
  )
}

function Line({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex justify-between gap-2">
      <span>{label}</span>
      <span className="tabular-nums">{children}</span>
    </div>
  )
}

function ValueCard({ summary }: { summary: PortfolioSummary }) {
  return (
    <SummaryCard label="Portfolio value" value={amount(summary.value)}>
      <Line label="Holdings">{amount(summary.holdingsValue)}</Line>
      <Line label="Cash">{amount(summary.cashValue)}</Line>
      <Line label="Net invested">{amount(summary.netInvested)}</Line>
      {summary.unpriced.length > 0 && (
        <p className="mt-1 flex items-start gap-1.5">
          <TriangleAlertIcon className="mt-px size-3.5 shrink-0" />
          No price or exchange rate yet:{" "}
          {summary.unpriced.map((i) => i.name).join(", ")}
        </p>
      )}
    </SummaryCard>
  )
}

function TotalReturnCard({ summary }: { summary: PortfolioSummary }) {
  const r = summary.totalReturn
  return (
    <SummaryCard
      label="Total return"
      value={
        <>
          {signed(r.total)}
          {r.totalPct !== null && (
            <span className="ml-2 text-base font-medium text-muted-foreground">
              {percent(r.totalPct)}
            </span>
          )}
        </>
      }
    >
      <Line label="Unrealized P/L">{signed(r.unrealizedPl)}</Line>
      <Line label="Realized P/L">{signed(r.realizedPl)}</Line>
      <Line label="Net Dividends">{signed(r.netDividends)}</Line>
      <Line label="Interest">{signed(r.interest)}</Line>
      <Line label="Fees">
        {r.fees ? `−${formatMoney(r.fees)}` : <Unknown />}
      </Line>
      {summary.uncosted.length > 0 && (
        <p className="mt-1 flex items-start gap-1.5">
          <TriangleAlertIcon className="mt-px size-3.5 shrink-0" />
          Realized P/L needs an exchange rate for the cost of:{" "}
          {summary.uncosted.map((i) => i.name).join(", ")}
        </p>
      )}
    </SummaryCard>
  )
}

function DividendsCard({ summary }: { summary: PortfolioSummary }) {
  return (
    <SummaryCard
      label={`Net Dividends ${new Date().getFullYear()}`}
      value={amount(summary.netDividendsThisYear)}
    >
      <span>Year to date, after Withholding Tax</span>
    </SummaryCard>
  )
}

function CashCard({ summary }: { summary: PortfolioSummary }) {
  return (
    <SummaryCard label="Cash" value={amount(summary.cashValue)}>
      {summary.cash.length === 0 ? (
        <span>No cash</span>
      ) : (
        summary.cash.map((c) => (
          <Line key={c.balance.currency} label={c.balance.currency}>
            {formatMoney(c.balance)}
          </Line>
        ))
      )}
    </SummaryCard>
  )
}
