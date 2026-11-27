import type { ReactNode } from "react"
import { cn } from "cn"

/**
 * One group of settings on the sheet: its title and a sentence of context on
 * the left, the controls on the right; sections are divided by hairlines.
 */
export function SettingsSection({
  title,
  description,
  children,
}: {
  title: ReactNode
  description?: ReactNode
  children: ReactNode
}) {
  return (
    <section className="grid gap-x-12 gap-y-4 border-t px-sheet py-section-lg first:border-t-0 lg:grid-cols-[240px_minmax(0,1fr)]">
      <header>
        <h2 className="text-sm font-medium">{title}</h2>
        {description ? (
          <p className="mt-1 text-[13px] leading-relaxed text-pretty text-muted-foreground">
            {description}
          </p>
        ) : null}
      </header>
      <div className="flex max-w-2xl min-w-0 flex-col gap-4">{children}</div>
    </section>
  )
}

/** A list of setting rows divided by dashed hairlines, like a label/value list. */
export function SettingRows({ children }: { children: ReactNode }) {
  return <div className="flex flex-col">{children}</div>
}

/**
 * A setting: its name and an optional hint on the left, its control on the
 * right. Wraps the control under the label when space runs out.
 */
export function SettingRow({
  label,
  hint,
  children,
  className,
}: {
  label: ReactNode
  hint?: ReactNode
  /** The control. */
  children: ReactNode
  className?: string
}) {
  return (
    <div
      className={cn(
        "flex flex-wrap items-center justify-between gap-x-8 gap-y-2 border-b border-dashed py-3 first:pt-0 last:border-b-0 last:pb-0",
        className
      )}
    >
      <div className="min-w-48 flex-1">
        <div className="text-[13px] font-medium">{label}</div>
        {hint ? (
          <p className="mt-0.5 text-xs leading-relaxed text-pretty text-muted-foreground">
            {hint}
          </p>
        ) : null}
      </div>
      <div className="flex shrink-0 flex-wrap items-center gap-2">
        {children}
      </div>
    </div>
  )
}

/** Rows of things the user manages (Accounts, Imports), divided by hairlines. */
export function ItemList({ children }: { children: ReactNode }) {
  return <ul className="flex flex-col divide-y border-y">{children}</ul>
}
