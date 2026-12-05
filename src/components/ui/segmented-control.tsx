import { Toggle } from "@base-ui/react/toggle"
import { ToggleGroup } from "@base-ui/react/toggle-group"
import { cn } from "cn"

export interface SegmentedItem<T extends string> {
  value: T
  label: string
  /** Shown but not selectable, with `title` saying why. */
  disabled?: boolean
  title?: string
}

/**
 * A compact single-choice switch (range, dimension, currency...). Arrow keys
 * move between options; one option is always selected.
 *
 * - `track` (default): options on a muted track, the selected one raised.
 *   For small switches beside data, like a chart range.
 * - `pills`: loose options, the selected one tinted. For a row of wider
 *   choices, like an allocation dimension.
 */
export function SegmentedControl<T extends string>({
  items,
  value,
  onValueChange,
  variant = "track",
  className,
  "aria-label": ariaLabel,
}: {
  items: readonly SegmentedItem<T>[]
  value: T
  onValueChange: (value: T) => void
  variant?: "track" | "pills"
  className?: string
  "aria-label": string
}) {
  return (
    <ToggleGroup
      value={[value]}
      onValueChange={(next: string[]) => {
        // Pressing the selected option would clear it; keep it selected.
        if (next[0]) onValueChange(next[0] as T)
      }}
      aria-label={ariaLabel}
      className={cn(
        "flex w-fit flex-wrap items-center",
        variant === "track"
          ? "rounded-md bg-secondary p-0.5 text-[12.5px]"
          : "gap-1 text-[13px]",
        className
      )}
    >
      {items.map((item) => (
        <Toggle
          key={item.value}
          value={item.value}
          disabled={item.disabled}
          title={item.title}
          className={cn(
            "whitespace-nowrap text-muted-foreground transition-colors outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/60 data-pressed:font-medium data-pressed:text-foreground data-disabled:cursor-default data-disabled:opacity-40 data-disabled:hover:text-muted-foreground",
            variant === "track"
              ? "h-6 rounded-[5px] px-2.5 data-pressed:bg-background data-pressed:shadow-[0_0_0_1px_var(--border)]"
              : "h-7 rounded-md px-2.5 data-pressed:bg-secondary"
          )}
        >
          {item.label}
        </Toggle>
      ))}
    </ToggleGroup>
  )
}
