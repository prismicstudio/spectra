import type { ReactNode } from "react"
import { CircleAlertIcon, TriangleAlertIcon } from "lucide-react"
import { cn } from "cn"

/**
 * Something failed: a short summary in the negative colour, optionally the
 * core's message after it in muted text. For a whole screen pass a padding
 * class such as `p-6`.
 */
export function ErrorMessage({
  children,
  detail,
  className,
}: {
  /** What failed, e.g. "Could not load Accounts." */
  children: ReactNode
  /** The underlying message, shown muted. */
  detail?: ReactNode
  className?: string
}) {
  return (
    <p
      role="alert"
      className={cn("flex items-start gap-1.5 text-[13px]", className)}
    >
      <CircleAlertIcon
        aria-hidden
        className="mt-0.5 size-3.5 shrink-0 text-destructive"
      />
      <span>
        <span className="text-destructive">{children}</span>
        {detail ? (
          <>
            {" "}
            <span className="text-muted-foreground">{detail}</span>
          </>
        ) : null}
      </span>
    </p>
  )
}

/** Data is on its way: a quiet muted line. */
export function LoadingMessage({
  children = "Loading…",
  className,
}: {
  children?: ReactNode
  className?: string
}) {
  return (
    <p
      role="status"
      className={cn("text-[13px] text-muted-foreground", className)}
    >
      {children}
    </p>
  )
}

/** A part of a screen that failed to load: "Could not load {what}." */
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
    <ErrorMessage detail={error.message} className={className}>
      Could not load {what}.
    </ErrorMessage>
  )
}

/**
 * A note under a figure, e.g. which Holdings it leaves out. Quiet by
 * default; `danger` uses the Unclassified warning colour for a figure that
 * is incomplete.
 */
export function Notice({
  children,
  tone = "quiet",
  className,
}: {
  children: ReactNode
  tone?: "quiet" | "danger"
  className?: string
}) {
  return (
    <p
      role={tone === "danger" ? "alert" : undefined}
      className={cn(
        "flex items-start gap-1.5 text-xs",
        tone === "danger"
          ? "w-fit rounded-md bg-tx-unclassified px-2.5 py-1.5 font-medium text-tx-unclassified-foreground"
          : "text-muted-foreground",
        className
      )}
    >
      <TriangleAlertIcon className="mt-px size-3.5 shrink-0" aria-hidden />
      <span>{children}</span>
    </p>
  )
}
