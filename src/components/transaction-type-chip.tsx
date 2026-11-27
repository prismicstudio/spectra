import type { CSSProperties } from "react"
import { cn } from "cn"
import { TriangleAlertIcon } from "lucide-react"

import {
  transactionTypeColors,
  transactionTypeLabels,
  type TransactionType,
} from "@/api/transactions"

/**
 * A Transaction Type as a coloured dot plus its label, on a faint tint of the
 * type's colour. Unclassified is a solid warning chip instead, so rows waiting
 * for an Override stand out.
 */
export function TransactionTypeChip({
  type,
  className,
}: {
  type: TransactionType
  className?: string
}) {
  const label = transactionTypeLabels[type]

  if (type === "unclassified") {
    return (
      <span
        className={cn(
          "inline-flex h-5 w-fit shrink-0 items-center gap-1 rounded-full bg-tx-unclassified pr-2 pl-1.5 text-xs font-medium whitespace-nowrap text-tx-unclassified-foreground",
          className
        )}
      >
        <TriangleAlertIcon aria-hidden className="size-3" />
        {label}
      </span>
    )
  }

  return (
    <span
      style={{ "--chip": transactionTypeColors[type] } as CSSProperties}
      className={cn(
        "inline-flex h-5 w-fit shrink-0 items-center gap-1.5 rounded-full bg-(--chip)/14 pr-2 pl-1.5 text-xs font-medium whitespace-nowrap text-foreground",
        className
      )}
    >
      <span
        aria-hidden
        className="size-1.5 shrink-0 rounded-full bg-(--chip)"
      />
      {label}
    </span>
  )
}
