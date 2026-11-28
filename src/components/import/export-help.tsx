import type { ReactNode } from "react"
import { cn } from "cn"

const exportSteps: ReactNode[] = [
  "Log in to DEGIRO on the web.",
  <>
    Open <strong className="font-medium">Inbox → Account statement</strong>{" "}
    (Dutch: <em>Postvak → Rekeningoverzicht</em>).
  </>,
  "Set the start date before your first deposit and the end date to today.",
  <>
    Click <strong className="font-medium">Export</strong> and choose{" "}
    <strong className="font-medium">CSV</strong>. Import the downloaded{" "}
    <code className="font-mono text-xs">Account.csv</code> here.
  </>,
]

/** How to produce an export Spectra reads: DEGIRO's Account statement. */
export function ExportHelp({ className }: { className?: string }) {
  return (
    <aside className={cn(className)}>
      <h2 className="text-sm font-medium">How to export from DEGIRO</h2>
      <p className="mt-1 text-[13px] leading-relaxed text-pretty text-muted-foreground">
        Spectra reads DEGIRO's Account statement, in any language. The
        Transactions and Portfolio exports miss dividends, deposits and fees, so
        they are not accepted.
      </p>
      <ol className="mt-5 flex flex-col gap-3 text-[13px] leading-relaxed">
        {exportSteps.map((step, i) => (
          <li key={i} className="flex gap-3">
            <span
              aria-hidden
              className="mt-px flex size-5 shrink-0 items-center justify-center rounded-full bg-secondary text-[11px] font-medium text-muted-foreground"
            >
              {i + 1}
            </span>
            <span className="min-w-0">{step}</span>
          </li>
        ))}
      </ol>
    </aside>
  )
}
