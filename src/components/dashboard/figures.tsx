import { createContext, useContext } from "react"
import { cn } from "cn"

import { formatMoney, signTone, type Money } from "@/api/money"

/**
 * Whether the figures inside may still arrive: market data is being
 * refreshed or reloaded (see `useMarketBound`'s `pending`).
 */
export const FiguresPending = createContext(false)

/**
 * A figure the core can't compute: a placeholder while it may still arrive
 * (`FiguresPending`), else "Unknown". `className` sizes the placeholder.
 */
export function Unknown({ className }: { className?: string }) {
  if (useContext(FiguresPending)) {
    return (
      <span
        data-slot="skeleton"
        aria-busy
        aria-label="Loading"
        className={cn(
          "inline-block h-[1em] w-16 animate-pulse rounded-md bg-muted align-middle",
          className
        )}
      />
    )
  }
  return <span className="text-muted-foreground">Unknown</span>
}

export function Amount({ money }: { money: Money | null }) {
  return money ? formatMoney(money) : <Unknown />
}

/** A gain/loss, toned and with an explicit "+" above zero. */
export function SignedAmount({
  money,
  negate = false,
  className,
}: {
  money: Money | null
  /** Show a positive cost (Fees) as a loss. */
  negate?: boolean
  className?: string
}) {
  if (!money) return <Unknown />
  const n = Number(money.amount)
  if (negate) {
    if (n === 0) return formatMoney(money)
    return <span className={className}>−{formatMoney(money)}</span>
  }
  return (
    <span className={cn(signTone(money.amount), className)}>
      {n > 0 ? "+" : ""}
      {formatMoney(money)}
    </span>
  )
}
