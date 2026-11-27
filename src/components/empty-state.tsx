import type { ReactNode } from "react"
import type { LucideIcon } from "lucide-react"

/**
 * A screen with nothing to show yet, centred on the sheet: a quiet mark, a
 * short title, one or two sentences in the interface's voice and the action
 * that fills it. Pass `illustration` instead of `icon` for a custom mark.
 */
export function EmptyState({
  icon: Icon,
  illustration,
  title,
  description,
  action,
  footnote,
}: {
  icon?: LucideIcon
  illustration?: ReactNode
  title: string
  description: ReactNode
  /** The way out: usually one primary button, optionally a secondary one. */
  action?: ReactNode
  /** A muted line under the action, e.g. a reassurance. */
  footnote?: ReactNode
}) {
  return (
    <div className="flex flex-1 flex-col items-center justify-center px-sheet py-16 text-center">
      {illustration ??
        (Icon ? (
          <div className="flex size-10 items-center justify-center rounded-lg border bg-background shadow-xs">
            <Icon aria-hidden className="size-[18px] text-muted-foreground" />
          </div>
        ) : null)}
      <h2 className="mt-5 text-[17px] font-semibold tracking-tight">{title}</h2>
      <p className="mt-1.5 max-w-sm text-[13.5px] leading-relaxed text-pretty text-muted-foreground">
        {description}
      </p>
      {action ? (
        <div className="mt-5 flex flex-wrap justify-center gap-2">{action}</div>
      ) : null}
      {footnote ? (
        <p className="mt-4 flex items-center gap-1.5 text-xs text-muted-foreground">
          {footnote}
        </p>
      ) : null}
    </div>
  )
}
