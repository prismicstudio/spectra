import { Link } from "react-router"
import { cn } from "cn"
import { ChevronRightIcon, TriangleAlertIcon } from "lucide-react"

import type { UnpricedSpan } from "@/api/portfolio"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog"
import { longDate, parseIso } from "@/lib/chart-format"

/**
 * The value chart's gap warning as a button: it opens a dialog listing the
 * Holdings that left days without a value, when, and why, each linking to
 * its Holding detail (where another Listing can be picked).
 */
export function UnpricedDialog({
  spans,
  className,
}: {
  spans: readonly UnpricedSpan[]
  className?: string
}) {
  const count = spans.length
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
          The dashed line is the known value: on those days{" "}
          {count === 1 ? "a Holding" : count > 1 ? `${count} Holdings` : "cash"}{" "}
          had no price or exchange rate, so {count > 1 ? "they are" : "it is"}{" "}
          left out.{" "}
          <span className="underline underline-offset-2">Show which</span>
        </span>
      </DialogTrigger>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Holdings without a value</DialogTitle>
          <DialogDescription>
            On these days the chart shows the known value, leaving these
            Holdings out. Open a Holding to pick another Listing to price it.
          </DialogDescription>
        </DialogHeader>
        {count === 0 && (
          <p className="text-sm text-muted-foreground">
            Every Holding had a price; an exchange rate for cash in another
            currency was missing.
          </p>
        )}
        <ul className="-mx-2 flex max-h-[60vh] flex-col overflow-y-auto">
          {spans.map((span) => (
            <li key={span.instrument.isin}>
              <Link
                to={`/holdings/${encodeURIComponent(span.holdingIsin)}`}
                className="flex items-center gap-3 rounded-md px-2 py-2 hover:bg-muted"
              >
                <span className="min-w-0 flex-1">
                  <span className="block truncate text-sm font-medium">
                    {span.instrument.name}
                  </span>
                  <span className="block text-xs text-muted-foreground">
                    {span.instrument.isin} ·{" "}
                    {span.missingRate ? "No exchange rate" : "No price"} ·{" "}
                    {period(span)}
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
      </DialogContent>
    </Dialog>
  )
}

function period(span: UnpricedSpan) {
  const from = longDate.format(parseIso(span.from))
  const days = span.days === 1 ? "1 day" : `${span.days} days`
  if (span.from === span.to) return `${from}`
  return `${from} – ${longDate.format(parseIso(span.to))} (${days})`
}
