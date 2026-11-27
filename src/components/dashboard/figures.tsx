import { cn } from "cn"

import { formatMoney, signTone, type Money } from "@/api/money"

/** A figure the core can't compute yet. */
export function Unknown() {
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
