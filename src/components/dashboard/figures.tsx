import type { ReactNode } from "react"
import { CircleAlertIcon, TriangleAlertIcon } from "lucide-react"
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

/** A quiet note under a figure, e.g. which Holdings it leaves out. */
export function Notice({
  children,
  className,
}: {
  children: ReactNode
  className?: string
}) {
  return (
    <p
      className={cn(
        "flex items-start gap-1.5 text-xs text-muted-foreground",
        className
      )}
    >
      <TriangleAlertIcon className="mt-px size-3.5 shrink-0" aria-hidden />
      <span>{children}</span>
    </p>
  )
}

/** A widget part that failed to load. */
export function LoadError({
  what,
  error,
  className,
}: {
  what: string
  error: Error
  className?: string
}) {
  return (
    <p
      role="alert"
      className={cn("flex items-start gap-1.5 text-[13px]", className)}
    >
      <CircleAlertIcon
        className="mt-0.5 size-3.5 shrink-0 text-destructive"
        aria-hidden
      />
      <span>
        <span className="text-destructive">Could not load {what}.</span>{" "}
        <span className="text-muted-foreground">{error.message}</span>
      </span>
    </p>
  )
}
