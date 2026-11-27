import { Link } from "react-router"
import { TriangleAlertIcon } from "lucide-react"
import { cn } from "cn"

/**
 * Flags a Holding whose quantity may be off because an Unclassified row
 * concerns its Instrument. Styled like the Unclassified chip and links to
 * the Transactions review.
 */
export function QuantityWarning({ className }: { className?: string }) {
  return (
    <Link
      to="/transactions"
      title="An unclassified row concerns this Instrument. Review it under Transactions."
      className={cn(
        "inline-flex h-5 w-fit items-center gap-1 rounded-full bg-tx-unclassified pr-2 pl-1.5 text-xs font-medium whitespace-nowrap text-tx-unclassified-foreground outline-none hover:underline focus-visible:ring-2 focus-visible:ring-ring/60",
        className
      )}
    >
      <TriangleAlertIcon aria-hidden className="size-3" />
      Quantities may be wrong
    </Link>
  )
}
