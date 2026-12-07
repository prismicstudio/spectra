import { Link } from "react-router"
import { ChevronRightIcon, TriangleAlertIcon } from "lucide-react"
import { cn } from "cn"

import type { EstimateReason, EstimatedSpan } from "@/api/portfolio"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog"
import { longDate, parseIso } from "@/lib/chart-format"

const reasons: Record<EstimateReason, string> = {
  noPrice: "Left out: no price",
  noRate: "Left out: no exchange rate",
  tradePrice: "At trade price: no market data",
}

/**
 * The value chart's warning that some days are not exact, as a button: it
 * opens a dialog listing the Holdings behind those days, why and when,
 * each linking to its Holding detail (where another Listing can be picked).
 */
export function EstimatedDialog({
  spans,
  className,
}: {
  spans: readonly EstimatedSpan[]
  className?: string
}) {
  return (
    <Dialog>
      <DialogTrigger
        className={cn(
          "flex w-fit cursor-pointer items-start gap-1.5 rounded-md bg-tx-unclassified px-2.5 py-1.5 text-left text-xs font-medium text-tx-unclassified-foreground outline-none hover:brightness-95 focus-visible:ring-2 focus-visible:ring-ring",
          className
        )}
      >
        <TriangleAlertIcon className="mt-px size-3.5 shrink-0" aria-hidden />
        <span>
          Some days are estimated or incomplete (dashed).{" "}
          <span className="underline underline-offset-2">Show which</span>
        </span>
      </DialogTrigger>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Estimated or incomplete days</DialogTitle>
          <DialogDescription>
            On these days a Holding had no market price. A Holding you still own
            is left out of the value; one you sold since is valued at its own
            trade price. Returns over these days are estimates too.
          </DialogDescription>
        </DialogHeader>
        {spans.length === 0 ? (
          <p className="text-sm text-muted-foreground">
            Every Holding had a price; an exchange rate for cash in another
            currency was missing.
          </p>
        ) : (
          <ul className="-mx-2 flex max-h-[60vh] flex-col overflow-y-auto">
            {spans.map((span) => (
              <li key={`${span.instrument.isin}-${span.reason}`}>
                <Link
                  to={`/holdings/${encodeURIComponent(span.holdingIsin)}`}
                  className="flex items-center gap-3 rounded-md px-2 py-2 hover:bg-muted"
                >
                  <span className="min-w-0 flex-1">
                    <span className="block truncate text-sm font-medium">
                      {span.instrument.name}
                    </span>
                    <span className="block text-xs text-muted-foreground">
                      {reasons[span.reason]} · {period(span)}
                    </span>
                  </span>
                  <ChevronRightIcon
                    className="size-4 shrink-0 text-muted-foreground"
                    aria-hidden
                  />
                </Link>
              </li>
            ))}
          </ul>
        )}
      </DialogContent>
    </Dialog>
  )
}

function period(span: EstimatedSpan) {
  const from = longDate.format(parseIso(span.from))
  if (span.from === span.to) return from
  const days = span.days === 1 ? "1 day" : `${span.days} days`
  return `${from} – ${longDate.format(parseIso(span.to))} (${days})`
}
