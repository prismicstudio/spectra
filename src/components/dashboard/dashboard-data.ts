import type { AllocationDimension, AllocationSlice } from "@/api/allocation"
import type { ValuePoint } from "@/api/portfolio"

/** The allocation dimensions, in the order the switch shows them. */
export const DIMENSIONS: { value: AllocationDimension; label: string }[] = [
  { value: "holding", label: "Holding" },
  { value: "currency", label: "Currency" },
  { value: "assetType", label: "Asset type" },
  { value: "domicile", label: "Domicile" },
  { value: "sector", label: "Sector" },
]

const SPECTRUM_SIZE = 8
/** The untagged / unknown bucket: neutral, so it never reads as a category. */
const UNKNOWN_COLOR = "var(--muted-foreground)"

/**
 * One colour per slice (slices arrive largest first): the spectrum tokens in
 * order, starting again past the eighth, and neutral for the unknown bucket.
 * The unknown bucket doesn't use up a hue.
 */
export function sliceColors(slices: readonly AllocationSlice[]): string[] {
  let hue = 0
  return slices.map((slice) => {
    if (slice.key === null) return UNKNOWN_COLOR
    return `var(--spectrum-${(hue++ % SPECTRUM_SIZE) + 1})`
  })
}

const regionNames = (() => {
  try {
    return new Intl.DisplayNames(undefined, { type: "region" })
  } catch {
    return undefined
  }
})()

/** Display text of a slice; domicile codes become country names. */
export function sliceLabel(
  dimension: AllocationDimension,
  slice: AllocationSlice
) {
  if (dimension !== "domicile" || !slice.key) return slice.label
  let name: string | undefined
  try {
    name = regionNames?.of(slice.key)
  } catch {
    name = undefined
  }
  return name && name !== slice.key ? `${name} (${slice.key})` : slice.key
}

export const RANGES = ["1M", "6M", "YTD", "1Y", "All"] as const
export type Range = (typeof RANGES)[number]

/** First ISO date shown for `range` (`YTD`: 1 January; `All`: none). */
export function rangeStart(range: Range, today: Date): string | undefined {
  const pad = (n: number) => String(n).padStart(2, "0")
  const iso = (d: Date) =>
    `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`
  switch (range) {
    case "All":
      return undefined
    case "YTD":
      return `${today.getFullYear()}-01-01`
    default: {
      const months = { "1M": 1, "6M": 6, "1Y": 12 }[range]
      const start = new Date(today)
      start.setMonth(start.getMonth() - months)
      return iso(start)
    }
  }
}

export interface ChartRow {
  date: string
  value: number | null
  netInvested: number | null
}

/** Chart rows from `from` on. Null stays null: the chart breaks over a gap. */
export function chartRows(
  points: readonly ValuePoint[],
  from: string | undefined
): ChartRow[] {
  return points
    .filter((p) => !from || p.date >= from)
    .map((p) => ({
      date: p.date,
      value: p.value ? Number(p.value.amount) : null,
      netInvested: p.netInvested ? Number(p.netInvested.amount) : null,
    }))
}
