import type { ReactNode } from "react"
import { cn } from "cn"

/**
 * A titled list of label/value rows that reads like a statement: muted
 * labels left, figures right, dashed hairlines between rows. Use
 * `LabelValueRow total` for a closing sum.
 */
export function LabelValueList({
  title,
  children,
  footer,
  className,
}: {
  title?: ReactNode
  children: ReactNode
  /** Notes under the list, e.g. why a figure is missing. */
  footer?: ReactNode
  className?: string
}) {
  return (
    <section className={className}>
      {title && <h2 className="mb-2 text-sm font-medium">{title}</h2>}
      <dl className="text-[13px]">{children}</dl>
      {footer}
    </section>
  )
}

export function LabelValueRow({
  label,
  children,
  total = false,
  className,
}: {
  label: ReactNode
  /** The value; tone it with a class such as `signTone(...)` from `@/api/money`. */
  children: ReactNode
  /** A sum closing the list: solid rule above, label and value in medium. */
  total?: boolean
  className?: string
}) {
  return (
    <div
      className={cn(
        "flex min-h-8 items-center justify-between gap-4 border-b border-dashed last:border-b-0",
        total && "mt-1 border-t border-b-0 border-solid pt-1 font-medium",
        className
      )}
    >
      <dt className={cn("min-w-0 truncate", !total && "text-muted-foreground")}>
        {label}
      </dt>
      <dd className="text-right whitespace-nowrap">{children}</dd>
    </div>
  )
}
