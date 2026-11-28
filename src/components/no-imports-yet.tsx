import { FileUpIcon, LockIcon } from "lucide-react"
import { Link } from "react-router"
import { cn } from "cn"

import { EmptyState } from "@/components/empty-state"
import { Button } from "@/components/ui/button"
import { importFlowHref } from "@/lib/import-target"

/** Shown wherever there is nothing to display until the first Import. */
export function NoImportsYet() {
  return (
    <EmptyState
      illustration={<UnlitSpectrum />}
      title="Import your first broker export"
      description="Spectra builds your Holdings, Transactions and Dividends from your broker's export. Import one and your Portfolio appears here."
      action={
        <Button nativeButton={false} render={<Link to={importFlowHref()} />}>
          <FileUpIcon />
          Import an export
        </Button>
      }
      footnote={
        <>
          <LockIcon aria-hidden className="size-3" />
          Your data stays on this computer.
        </>
      }
    />
  )
}

/** Uneven widths, like an allocation waiting for its Holdings. */
const SEGMENTS = [
  { grow: 28, colour: "bg-spectrum-1" },
  { grow: 19, colour: "bg-spectrum-2" },
  { grow: 14, colour: "bg-spectrum-3" },
  { grow: 11, colour: "bg-spectrum-4" },
  { grow: 9, colour: "bg-spectrum-5" },
  { grow: 8, colour: "bg-spectrum-6" },
  { grow: 7, colour: "bg-spectrum-7" },
  { grow: 6, colour: "bg-spectrum-8" },
]

/** The Dashboard's spectrum bar, faded: a hint of what an Import fills in. */
function UnlitSpectrum() {
  return (
    <div
      aria-hidden
      className="flex h-2.5 w-56 gap-[3px] opacity-45 dark:opacity-60"
    >
      {SEGMENTS.map((segment, i) => (
        <span
          key={segment.colour}
          style={{ flexGrow: segment.grow }}
          className={cn(
            "rounded-[3px]",
            segment.colour,
            i === 0 && "rounded-l-full",
            i === SEGMENTS.length - 1 && "rounded-r-full"
          )}
        />
      ))}
    </div>
  )
}
