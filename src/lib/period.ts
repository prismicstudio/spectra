import { useSyncExternalStore } from "react"

import {
  PERIOD_RANGES,
  type PeriodRange,
  type PeriodReturn,
} from "@/api/portfolio"
import type { SegmentedItem } from "@/components/ui/segmented-control"
import { longDate, parseIso } from "@/lib/chart-format"

export const DEFAULT_RANGE: PeriodRange = "All"

const weekday = new Intl.DateTimeFormat(undefined, { weekday: "short" })

const rangeWords: Record<Exclude<PeriodRange, "1D" | "All">, string> = {
  "1W": "past week",
  "1M": "past month",
  "3M": "past 3 months",
  "6M": "past 6 months",
  YTD: "this year",
  "1Y": "past year",
  "3Y": "past 3 years",
  "5Y": "past 5 years",
}

/**
 * What a Period Return covers, in words: "since Thu close" for 1D, "past
 * month", or for All and a range longer than the history the series'
 * `start`, e.g. "since 14 Mar 2024", or with `since = "first buy"` "since
 * first buy, 14 Mar 2024".
 */
export function describePeriod(
  period: PeriodReturn,
  { start, since }: { start: string; since?: string }
): string {
  if (period.range === "1D") {
    return `since ${weekday.format(parseIso(period.from))} close`
  }
  if (period.range === "All" || period.clamped) {
    const date = longDate.format(parseIso(start))
    return since ? `since ${since}, ${date}` : `since ${date}`
  }
  return rangeWords[period.range]
}

/** The first day of the series the returns were measured over. */
export function seriesStart(returns: readonly PeriodReturn[]) {
  const all = returns.find((r) => r.range === "All")
  if (!all) return undefined
  const day = parseIso(all.from)
  day.setDate(day.getDate() + 1)
  const pad = (n: number) => String(n).padStart(2, "0")
  return `${day.getFullYear()}-${pad(day.getMonth() + 1)}-${pad(day.getDate())}`
}

/**
 * Range selector items; with `disableClamped`, a range longer than the
 * history (other than All) is shown but not selectable.
 */
export function rangeItems(
  returns: readonly PeriodReturn[] | undefined,
  disableClamped: boolean
): SegmentedItem<PeriodRange>[] {
  return PERIOD_RANGES.map((range) => {
    const clamped =
      disableClamped &&
      range !== "All" &&
      returns?.find((r) => r.range === range)?.clamped === true
    return {
      value: range,
      label: range,
      disabled: clamped,
      title: clamped ? "Longer than your history" : undefined,
    }
  })
}

/** The return of `range`, if loaded. */
export function periodOf(
  returns: readonly PeriodReturn[] | undefined,
  range: PeriodRange
) {
  return returns?.find((r) => r.range === range)
}

// The Dashboard's range, shared by its value chart and its headline.
let dashboardRange: PeriodRange = DEFAULT_RANGE
const listeners = new Set<() => void>()

export function setDashboardRange(range: PeriodRange) {
  dashboardRange = range
  listeners.forEach((listener) => listener())
}

/** The range selected on the Dashboard (default All). */
export function useDashboardRange(): PeriodRange {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    () => dashboardRange
  )
}
